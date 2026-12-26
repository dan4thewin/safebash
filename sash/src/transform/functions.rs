//! Function-related transformations: int-func lifting, inlining, helpers.

use std::collections::HashMap;

use crate::function_facts::{
    classify, classify_producer, collect_return_sites, Absent, ProducerStatus, ReturnSites,
};
use crate::ir::*;
use crate::ssa::*;

use super::statements::lower_stmts;

/// Bind function `name`'s named parameters ([`bind_params`]), then
/// materialize the remaining actuals as its implicit `args` array (DD#75 §5:
/// 0-indexed, read-only) under a FRESH unique name, so nested/recursive calls
/// never collide — no save/restore of the array itself is needed. Records the
/// name as the current positional scope; `$1..$9`/`$@`/`$#` (and a
/// user-written `args`) resolve against it (see
/// `positional_to_value`/`resolve_args_name`).
pub(super) fn setup_callee_args(
    name: &str,
    arg_values: &[SsaValue],
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: BlockId,
) {
    let rest = bind_params(name, arg_values, ssa, state, block);
    state.current_args_name = materialize_args(rest, ssa, state, block).name;
}

/// DD#141 rule 3: bind function `name`'s named parameters to the call's
/// leading scalar actuals in `block`, returning the rest, which become its
/// `args`. Each parameter takes its checked type, so an int actual is copied
/// as an int and never passes through a string. A parameter the call does not
/// supply (an arity error, already reported, or the definition's template)
/// takes its meaningful zero: no lowered body reads a parameter its entry left
/// unbound.
pub(super) fn bind_params<'a>(
    name: &str,
    actuals: &'a [SsaValue],
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: BlockId,
) -> &'a [SsaValue] {
    let params = callee_params(name, state);
    for (index, param) in params.iter().enumerate() {
        let value = actuals
            .get(index)
            .cloned()
            .unwrap_or_else(|| param_zero(param, state));
        let target = state.define(param);
        ssa.block_mut(block)
            .insts
            .push(SsaInst::Assign { target, value });
    }
    &actuals[params.len().min(actuals.len())..]
}

/// The bound names of function `name`'s named parameters, in order.
fn callee_params(name: &str, state: &VersionState) -> Vec<String> {
    state
        .function_facts
        .scalars
        .get(name)
        .expect("every source function has a retained scalar signature")
        .params
        .clone()
}

/// A parameter's meaningful zero (DD#62). No call deciding its type leaves it
/// a string, as the checker reads it.
fn param_zero(param: &str, state: &VersionState) -> SsaValue {
    match state.type_map.get(param) {
        Some(VarType::Int) => SsaValue::Literal("0".to_string()),
        Some(VarType::String) | None => SsaValue::Literal(String::new()),
    }
}

pub(super) fn materialize_args(
    arg_values: &[SsaValue],
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: BlockId,
) -> VarRef {
    let name = state.reserve_temp_name(format!("__args{}", state.args_counter), VarType::String);
    state.args_counter += 1;
    let v = state.define(&name);
    ssa.block_mut(block).insts.push(SsaInst::Assign {
        target: v.clone(),
        value: SsaValue::IndexedArray(arg_values.to_vec()),
    });
    state.collections.insert(name.clone());
    ssa.immutable_bindings.insert(name.clone());
    v
}

/// Retain command words before a redirect index can change their sources.
/// Total over `SsaValue`; do not add a wildcard.
pub(super) fn retain_args(
    args: Vec<SsaValue>,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: BlockId,
) -> Vec<SsaValue> {
    args.into_iter()
        .map(|arg| match arg {
            SsaValue::Literal(_) => arg,
            SsaValue::ArraySplat { .. } => {
                let array = materialize_args(&[arg], ssa, state, block);
                ssa.retained_words.insert(array.name.clone());
                SsaValue::ArraySplat {
                    array,
                    disposition: None,
                    int_cells: false,
                }
            }
            SsaValue::ElideEmpty { source, taint_off } => SsaValue::ElideEmpty {
                source: Box::new(retain_scalar(*source, ssa, state, block)),
                taint_off,
            },
            SsaValue::Expr(_)
            | SsaValue::Var(_)
            | SsaValue::ArgvIndex(_)
            | SsaValue::FuncCall { .. }
            | SsaValue::IntFuncCall { .. }
            | SsaValue::CmdSubst { .. }
            | SsaValue::CmdSubstProducer { .. }
            | SsaValue::SlurpFile(_)
            | SsaValue::ArithExpr { .. }
            | SsaValue::ParamExpansion { .. }
            | SsaValue::Concat(_)
            | SsaValue::ArithBinOp { .. }
            | SsaValue::RegexReplace { .. }
            | SsaValue::RegexMatch { .. }
            | SsaValue::CaseConvert { .. }
            | SsaValue::StrLen { .. }
            | SsaValue::DefaultValue { .. }
            | SsaValue::RequireValue { .. }
            | SsaValue::Substring { .. }
            | SsaValue::Subscript { .. }
            | SsaValue::AssocArray(_)
            | SsaValue::IndexedArray(_)
            | SsaValue::IntCell(_)
            | SsaValue::Ternary { .. }
            | SsaValue::Trusted { .. }
            | SsaValue::TableValue { .. }
            | SsaValue::TableKey { .. }
            | SsaValue::TableJoin { .. } => retain_scalar(arg, ssa, state, block),
        })
        .collect()
}

pub(super) fn retain_scalar(
    value: SsaValue,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: BlockId,
) -> SsaValue {
    let name = state.reserve_temp_name("__redirect_arg".to_string(), VarType::String);
    let target = state.define(&name);
    ssa.block_mut(block).insts.push(SsaInst::Assign {
        target: target.clone(),
        value: SsaValue::Concat(vec![value]),
    });
    SsaValue::Var(target)
}

/// DD#100: bind the callee's collection slots `A`..`E` from the call's
/// `=name` arguments (in call order), returning the caller's bindings for
/// restore. Each passed name is resolved through the *caller's* slots first,
/// so `fn g { f =A }` forwards the collection `g` itself received rather than
/// a slot letter that means nothing in `f`.
pub(super) fn setup_callee_slots(
    names: &[String],
    state: &mut VersionState,
) -> std::collections::HashMap<String, String> {
    let bound: Vec<String> = names
        .iter()
        .map(|n| super::expressions::resolve_args_name(n, state))
        .collect();
    let saved = std::mem::take(&mut state.collection_slots);
    for (i, target) in bound.into_iter().enumerate() {
        state
            .collection_slots
            .insert(crate::ir::collection_slot_name(i), target);
    }
    saved
}

pub(super) fn restore_caller_slots(
    saved: std::collections::HashMap<String, String>,
    state: &mut VersionState,
) {
    state.collection_slots = saved;
}

/// Save the *name* of the current positional scope (a cheap string — the array
/// itself is uniquely named, so nothing in SSA needs saving/restoring).
pub(super) fn save_caller_args(state: &mut VersionState) -> String {
    std::mem::take(&mut state.current_args_name)
}

pub(super) fn restore_caller_args(saved: String, state: &mut VersionState) {
    state.current_args_name = saved;
}

/// DD#86: a `const`/`readonly` declaration inside a function body is a
/// *function-local* — its readonly-ness must not leak into the caller scope.
/// A function body is lowered more than once (a throwaway template at the
/// definition + once per inlined call), so snapshot `readonly_vars` before
/// lowering the body and restore it after. A top-level const remains in the
/// restored set, so global-const enforcement is preserved; a fn-local const
/// is dropped, so re-lowering the same declaration doesn't trip the readonly
/// backstop.
///
/// The same double-lowering hazard applies to the collection sets: an
/// autodeclared bulk-read target (`read -a`/`mapfile`/`argv`) inside a function
/// is registered in `collections`/`assoc_arrays`, which drive
/// `autodeclare_bulk_target`'s dedup. If the template's registration leaked into
/// the inlined call, the inline would skip the table-allocating `Assign` and the
/// runtime read would fill a NULL table (segfault). Snapshot those too so each
/// lowering re-allocates its own table. The introductions a body makes
/// (DD#97) end with it as well, so each lowering judges SB5055 from its
/// caller's introductions alone.
///
/// A call's readers use its stdin, not an enclosing loop's lexical pipe binding.
pub(super) struct FnBodyScope {
    readonly_vars: std::collections::HashSet<String>,
    collections: std::collections::HashSet<String>,
    introduced_collections: std::collections::HashSet<String>,
    assoc_arrays: std::collections::HashSet<String>,
    pipe_reader: Option<i64>,
}

pub(super) fn enter_fn_body_scope(state: &mut VersionState) -> FnBodyScope {
    FnBodyScope {
        readonly_vars: state.readonly_vars.clone(),
        collections: state.collections.clone(),
        introduced_collections: state.introduced_collections.clone(),
        assoc_arrays: state.assoc_arrays.clone(),
        pipe_reader: state.pipe_reader.take(),
    }
}

pub(super) fn exit_fn_body_scope(state: &mut VersionState, saved: FnBodyScope) {
    state.readonly_vars = saved.readonly_vars;
    state.collections = saved.collections;
    state.introduced_collections = saved.introduced_collections;
    state.assoc_arrays = saved.assoc_arrays;
    state.pipe_reader = saved.pipe_reader;
}

/// Apply the same capture lifting the assignment and argument paths use to a
/// `[[ ]]` test's value operands. `test_to_ssa` builds an `SsaTest` from a
/// `&VersionState` alone — it has no block to emit a capture into — so the lift
/// runs here, at the one call site that does. Without it a `$(f)` operand
/// reached codegen as a bare `FuncCall`/`IntFuncCall`/`CmdSubstProducer` and
/// panicked (values.rs:81/85/90) even though `v=$(f)` had always worked.
/// Returns the block to continue in: a capture may open a new one.
///
/// A `-` on the test discards the test's own status, not its operands'
/// (DD#55 2026-10-30), so they are lifted with suppression cleared:
/// `- [[ $(cmd) == x ]]` aborts when `cmd` fails.
pub(super) fn lift_test_captures(
    test: SsaTest,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: &mut BlockId,
) -> SsaTest {
    unsuppressed(state, |state| lift_test_operands(test, ssa, state, block))
}

fn lift_test_operands(
    test: SsaTest,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: &mut BlockId,
) -> SsaTest {
    match test {
        SsaTest::Unary { op, operand } => SsaTest::Unary {
            op,
            operand: lift_int_func_calls(operand, ssa, state, block),
        },
        SsaTest::Binary { left, op, right } => {
            let left = lift_int_func_calls(left, ssa, state, block);
            let right = match right {
                SsaTestRhs::Value(v) => {
                    SsaTestRhs::Value(lift_int_func_calls(v, ssa, state, block))
                }
                // A `=~` pattern is a comptime string, not a value.
                pattern => pattern,
            };
            SsaTest::Binary { left, op, right }
        }
        SsaTest::Not(inner) => {
            SsaTest::Not(Box::new(lift_test_operands(*inner, ssa, state, block)))
        }
        SsaTest::And(a, b) => SsaTest::And(
            Box::new(lift_test_operands(*a, ssa, state, block)),
            Box::new(lift_test_operands(*b, ssa, state, block)),
        ),
        SsaTest::Or(a, b) => SsaTest::Or(
            Box::new(lift_test_operands(*a, ssa, state, block)),
            Box::new(lift_test_operands(*b, ssa, state, block)),
        ),
    }
}

/// Materialize every nested function call / command-substitution capture in a
/// value into the current block, replacing it with a read of the temp it was
/// captured into.
///
/// **Total over `SsaValue` on purpose — do not add a wildcard.** A `FuncCall`,
/// `IntFuncCall` or `CmdSubstProducer` that reaches codegen unlifted is an ICE
/// (`codegen/values.rs`, `emit_c.rs`), so every variant owning a sub-value has
/// to be walked. The `other => other` arm this replaced skipped `IndexedArray`,
/// `AssocArray`, `Subscript`, `DefaultValue` and a dozen more, so
/// `array a=( $(f) )`, `map m=([k]=$(f))`, `${arr[$(g)]}` and `${y:-$(f)}` —
/// every one a valid bash program — crashed the compiler instead of compiling.
pub(super) fn lift_int_func_calls(
    val: SsaValue,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: &mut BlockId,
) -> SsaValue {
    match val {
        // ── the captures this pass exists to materialize ──────────────
        SsaValue::IntFuncCall {
            name,
            args,
            colls,
            source,
        } => {
            let lifted = lift_int_func_args(args, ssa, state, block);
            inline_int_func(&name, &lifted, &colls, source, ssa, state, block)
        }
        SsaValue::FuncCall {
            name,
            args,
            colls,
            capture_source,
        } => {
            let lifted = lift_int_func_args(args, ssa, state, block);
            lift_str_func_call(name, lifted, colls, capture_source, ssa, state, block)
        }
        SsaValue::CmdSubstProducer { source, producer } => {
            if let Some(value) = suppressed_capture_value(source, &producer, state) {
                return lift_suppressed_capture(value, ssa, state, block);
            }
            // A pipeline, a redirected command, an output builtin or an
            // isolated call: capture its stdout into a temp (fresh name from
            // the block count), then use the temp.
            let temp =
                state.reserve_temp_name(format!("__prodcap_{}", ssa.blocks.len()), VarType::String);
            *block = super::stmt_handlers::capture_producer_into(
                &temp, source, &producer, state, ssa, *block,
            );
            SsaValue::Var(state.lookup(&temp))
        }

        // Source defaults are literal (SB4070); walk API values too.
        SsaValue::DefaultValue {
            source,
            default,
            is_integer,
        } => lift_default_value(*source, *default, is_integer, ssa, state, block),

        // ── collections ───────────────────────────────────────────────
        SsaValue::Concat(parts) => lift_concat(parts, ssa, state, block),
        SsaValue::IndexedArray(parts) => lift_glob_list(parts, ssa, state, block),
        SsaValue::CmdSubst {
            argv,
            suppressed,
            capture_source,
        } => lift_cmdsub(argv, suppressed, capture_source, ssa, state, block),
        SsaValue::AssocArray(pairs) => SsaValue::AssocArray(
            pairs
                .into_iter()
                .map(|(k, v)| (k, lift_int_func_calls(v, ssa, state, block)))
                .collect(),
        ),

        // ── single-subject wrappers ───────────────────────────────────
        SsaValue::SlurpFile(path) => SsaValue::SlurpFile(lift_boxed(*path, ssa, state, block)),
        SsaValue::CaseConvert { subject, upper } => SsaValue::CaseConvert {
            subject: lift_boxed(*subject, ssa, state, block),
            upper,
        },
        SsaValue::StrLen { subject } => SsaValue::StrLen {
            subject: lift_boxed(*subject, ssa, state, block),
        },
        SsaValue::ElideEmpty { source, taint_off } => SsaValue::ElideEmpty {
            source: lift_boxed(*source, ssa, state, block),
            taint_off,
        },
        SsaValue::Trusted { source } => SsaValue::Trusted {
            source: lift_boxed(*source, ssa, state, block),
        },
        SsaValue::Substring { source, spec } => SsaValue::Substring {
            source: lift_boxed(*source, ssa, state, block),
            spec,
        },
        SsaValue::IntCell(inner) => SsaValue::IntCell(lift_boxed(*inner, ssa, state, block)),
        SsaValue::Subscript {
            array,
            index,
            is_integer_key,
            is_integer_value,
        } => SsaValue::Subscript {
            array,
            index: lift_boxed(*index, ssa, state, block),
            is_integer_key,
            is_integer_value,
        },
        // The collection operand is a name, read when the join runs — after
        // its separator, the last operand, has been evaluated.
        SsaValue::TableJoin { array, separator } => SsaValue::TableJoin {
            array,
            separator: lift_boxed(*separator, ssa, state, block),
        },
        SsaValue::ArraySplat {
            array,
            disposition,
            int_cells,
        } => SsaValue::ArraySplat {
            array,
            disposition: disposition.map(|d| ArraySplatDisposition {
                word: lift_boxed(*d.word, ssa, state, block),
                has_word: d.has_word,
                abort: d.abort,
                taint_off: d.taint_off,
            }),
            int_cells,
        },

        // ── multi-operand values ──────────────────────────────────────
        SsaValue::ArithBinOp { left, op, right } => {
            lift_arith_binary(*left, op, *right, ssa, state, block)
        }
        SsaValue::Ternary {
            cond,
            true_val,
            false_val,
        } => lift_ternary(*cond, *true_val, *false_val, ssa, state, block),
        SsaValue::RegexMatch {
            subject,
            pattern,
            capture_status,
        } => {
            let subject = lift_boxed(*subject, ssa, state, block);
            let pattern = lift_boxed(*pattern, ssa, state, block);
            SsaValue::RegexMatch {
                subject,
                pattern,
                capture_status,
            }
        }
        SsaValue::RegexReplace {
            subject,
            pattern,
            replacement,
            global,
            capture_status,
        } => {
            let subject = lift_boxed(*subject, ssa, state, block);
            let pattern = lift_boxed(*pattern, ssa, state, block);
            let replacement = lift_boxed(*replacement, ssa, state, block);
            SsaValue::RegexReplace {
                subject,
                pattern,
                replacement,
                global,
                capture_status,
            }
        }
        SsaValue::RequireValue {
            source,
            message,
            subject,
        } => {
            let source = lift_boxed(*source, ssa, state, block);
            let message = lift_boxed(*message, ssa, state, block);
            SsaValue::RequireValue {
                source,
                message,
                subject,
            }
        }

        SsaValue::ParamExpansion {
            ref operator,
            ref operand,
            ..
        } if operator == "glob" => {
            let array = super::statements::private_collection_target(
                "__glob".to_string(),
                VarType::String,
                false,
                ssa,
                state,
                *block,
            );
            let target = state.define_replacement(&array);
            ssa.block_mut(*block).insts.push(SsaInst::GlobFill {
                target: target.clone(),
                directory: None,
                patterns: vec![SsaValue::Literal(operand.clone())],
                checked: true,
            });
            SsaValue::ArraySplat {
                array: target,
                disposition: None,
                int_cells: false,
            }
        }

        // ── leaves: nothing below them to walk ────────────────────────
        v @ (SsaValue::Literal(_)
        | SsaValue::Var(_)
        | SsaValue::Expr(_)
        | SsaValue::ArithExpr { .. }
        | SsaValue::ParamExpansion { .. }
        | SsaValue::ArgvIndex(_)
        | SsaValue::TableValue { .. }
        | SsaValue::TableKey { .. }) => v,
    }
}

fn lift_concat(
    parts: Vec<SsaValue>,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: &mut BlockId,
) -> SsaValue {
    if !parts.iter().any(needs_lift) {
        return SsaValue::Concat(parts);
    }
    let parts = parts
        .into_iter()
        .map(|part| {
            let part = lift_int_func_calls(part, ssa, state, block);
            if matches!(part, SsaValue::Literal(_)) {
                return part;
            }
            let name = state.reserve_temp_name("__wordpart".to_string(), VarType::String);
            let target = state.define(&name);
            ssa.block_mut(*block).insts.push(SsaInst::Assign {
                target: target.clone(),
                value: SsaValue::Concat(vec![part]),
            });
            SsaValue::Var(target)
        })
        .collect();
    SsaValue::Concat(parts)
}

fn lift_arith_binary(
    left: SsaValue,
    op: ArithOp,
    right: SsaValue,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: &mut BlockId,
) -> SsaValue {
    if matches!(op, ArithOp::And | ArithOp::Or) {
        let right = SsaValue::ArithBinOp {
            left: Box::new(right),
            op: ArithOp::Ne,
            right: Box::new(SsaValue::Expr("0".to_string())),
        };
        let (yes, no) = match op {
            ArithOp::And => (right, SsaValue::Expr("0".to_string())),
            ArithOp::Or => (SsaValue::Expr("1".to_string()), right),
            _ => unreachable!(),
        };
        return lift_ternary(left, yes, no, ssa, state, block);
    }
    let mut left = lift_int_func_calls(left, ssa, state, block);
    if needs_lift(&right) {
        left = retain_arith_value(left, ssa, state, *block);
    }
    let right = lift_boxed(right, ssa, state, block);
    SsaValue::ArithBinOp {
        left: Box::new(left),
        op,
        right,
    }
}

pub(super) fn retain_arith_value(
    value: SsaValue,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: BlockId,
) -> SsaValue {
    let name = state.reserve_temp_name("__arith_operand".to_string(), VarType::Int);
    let target = state.define(&name);
    ssa.block_mut(block).insts.push(SsaInst::Assign {
        target: target.clone(),
        value,
    });
    SsaValue::Var(target)
}

fn lift_ternary(
    cond: SsaValue,
    yes: SsaValue,
    no: SsaValue,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: &mut BlockId,
) -> SsaValue {
    let cond = lift_int_func_calls(cond, ssa, state, block);
    ssa.block_mut(*block)
        .insts
        .push(SsaInst::internal(BuiltinCmd::TestValue, vec![cond], false));
    let mut yes_block = ssa.new_block("arith_true");
    let mut no_block = ssa.new_block("arith_false");
    let merge = ssa.new_block("arith_merge");
    ssa.block_mut(*block).terminator = Terminator::Branch {
        condition: "__test_value".to_string(),
        true_block: yes_block,
        false_block: no_block,
    };
    let name = state.reserve_temp_name("__arith_result".to_string(), VarType::Int);
    let before = state.snapshot();
    lift_arith_branch(yes, &name, merge, ssa, state, &mut yes_block);
    let after_yes = state.snapshot();
    state.restore(&before);
    lift_arith_branch(no, &name, merge, ssa, state, &mut no_block);
    let after_no = state.snapshot();
    super::helpers::insert_phis_two_branch(
        state, ssa, merge, yes_block, &after_yes, no_block, &after_no,
    );
    *block = merge;
    SsaValue::Var(state.lookup(&name))
}

fn lift_arith_branch(
    value: SsaValue,
    name: &str,
    merge: BlockId,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: &mut BlockId,
) {
    let value = lift_int_func_calls(value, ssa, state, block);
    let target = state.define(name);
    ssa.block_mut(*block)
        .insts
        .push(SsaInst::Assign { target, value });
    ssa.block_mut(*block).terminator = Terminator::Goto(merge);
}

fn lift_glob_list(
    parts: Vec<SsaValue>,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: &mut BlockId,
) -> SsaValue {
    let has_glob = parts.iter().any(
        |part| matches!(part, SsaValue::ParamExpansion { operator, .. } if operator == "glob"),
    );
    if !has_glob {
        return SsaValue::IndexedArray(lift_each(parts, ssa, state, block));
    }
    let values = parts
        .into_iter()
        .map(|part| {
            let is_private_glob =
                matches!(&part, SsaValue::ParamExpansion { operator, .. } if operator == "glob");
            let part = lift_int_func_calls(part, ssa, state, block);
            if is_private_glob || matches!(part, SsaValue::Literal(_)) {
                return part;
            }
            let name = state.reserve_temp_name("__globword".to_string(), VarType::String);
            state.collections.insert(name.clone());
            let target = state.define(&name);
            ssa.block_mut(*block).insts.push(SsaInst::Assign {
                target: target.clone(),
                value: SsaValue::IndexedArray(vec![part]),
            });
            SsaValue::ArraySplat {
                array: target,
                disposition: None,
                int_cells: false,
            }
        })
        .collect();
    SsaValue::IndexedArray(values)
}

/// Preserve a sole command's value while its prefix scopes that command's
/// own status (see [`lift_suppressed_capture`]); nested argument captures
/// stay checked. A redirected producer stays on ordinary producer capture,
/// and an isolated call (DD#139 rule 6) on its forked child, which is never
/// rebuilt as the in-process call `$(f)`. The rebuilt capture keeps the
/// substitution's identity, `source`.
pub(super) fn suppressed_capture_value(
    source: NodeSource,
    producer: &Producer,
    state: &VersionState,
) -> Option<SsaValue> {
    let stmt = producer.statement();
    if producer.is_isolated() || !matches!(stmt.kind, StmtKind::Suppressed(_)) {
        return None;
    }
    let c = crate::ir::value_command(stmt)?;
    // The rebuilt capture drops the `-`, so it must not be checked again.
    let mut capture = Expr::new(
        ExprKind::CommandSubstitution(Capture::Producer(Producer::new(Statement::command(
            c.name.clone(),
            c.args.clone(),
            stmt.span,
        )))),
        stmt.span,
    );
    capture.source = source;
    Some(super::expr_handlers::capture_value(&capture, state))
}

/// `$(- c)` (DD#55): the `-` discards `c`'s own status and nothing `c`
/// evaluates on the way (DD#55 2026-10-30). An external capture is lifted
/// unchecked, its arguments checked. A producer capture (DD#139) — an output
/// builtin, or a command whose arguments run value calls — is lowered with the
/// counter raised, which its operand lifts clear again. Regex values explicitly
/// discard their boolean; other values are lifted with suppression cleared.
fn lift_suppressed_capture(
    mut value: SsaValue,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: &mut BlockId,
) -> SsaValue {
    if let SsaValue::RegexReplace { capture_status, .. }
    | SsaValue::RegexMatch { capture_status, .. } = &mut value
    {
        *capture_status = false;
    }
    match value {
        SsaValue::CmdSubst {
            argv,
            capture_source,
            ..
        } => lift_cmdsub(argv, true, capture_source, ssa, state, block),
        producer @ SsaValue::CmdSubstProducer { .. } => {
            state.suppressed += 1;
            let lifted = lift_int_func_calls(producer, ssa, state, block);
            state.suppressed -= 1;
            lifted
        }
        other => unsuppressed(state, |state| lift_int_func_calls(other, ssa, state, block)),
    }
}

fn lift_cmdsub(
    argv: Vec<SsaValue>,
    suppressed: bool,
    capture_source: Option<NodeSource>,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: &mut BlockId,
) -> SsaValue {
    if defaulted_lookup(&argv) {
        return unsuppressed(state, |state| {
            lift_input_lookup(argv, suppressed, capture_source, ssa, state, block)
        });
    }
    let mut argv = lift_int_func_args(argv, ssa, state, block);
    if matches!(argv.as_slice(), [SsaValue::Literal(name)] if name == "mkdtemp") {
        argv.push(SsaValue::Literal("/tmp".into()));
    }
    if matches!(argv.first(), Some(SsaValue::Literal(name)) if name == "mkdtemp") {
        let temp = state.reserve_temp_name("__mkdtemp".into(), VarType::String);
        let target = state.define(&temp);
        ssa.block_mut(*block).insts.push(SsaInst::Assign {
            target: target.clone(),
            value: SsaValue::CmdSubst {
                argv,
                suppressed,
                capture_source,
            },
        });
        return SsaValue::Var(target);
    }
    let Some(name) = external_capture_head(&argv).map(str::to_string) else {
        return SsaValue::CmdSubst {
            argv,
            suppressed,
            capture_source,
        };
    };
    let temp = state.reserve_temp_name(
        format!("__extcap_{}", ssa.blocks.len()),
        crate::ir::VarType::String,
    );
    let target = state.define(&temp);
    let source = ssa.capture_source(capture_source);
    state.record_capture_result(capture_source, CaptureResultKind::Stdout);
    ssa.block_mut(*block).insts.push(SsaInst::Pipeline {
        stages: vec![(name, argv.into_iter().skip(1).collect(), vec![])],
        capture: PipelineCapture::Value {
            target: target.clone(),
            source,
        },
        checked: !suppressed && state.suppressed == 0,
        suppressed: vec![],
        negated: vec![],
    });
    SsaValue::Var(target)
}

fn defaulted_lookup(argv: &[SsaValue]) -> bool {
    matches!(argv, [SsaValue::Literal(name), _, _] if matches!(name.as_str(), "arg" | "getenv"))
}

/// Evaluate and retain both operands before the lookup, not merely before
/// choosing its result. A later default capture can mutate the name/index.
fn lift_input_lookup(
    argv: Vec<SsaValue>,
    suppressed: bool,
    capture_source: Option<NodeSource>,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: &mut BlockId,
) -> SsaValue {
    let argv = argv
        .into_iter()
        .map(|arg| {
            let arg = lift_int_func_calls(arg, ssa, state, block);
            if matches!(arg, SsaValue::Literal(_)) {
                return arg;
            }
            retain_scalar(arg, ssa, state, *block)
        })
        .collect();
    retain_scalar(
        SsaValue::CmdSubst {
            argv,
            suppressed,
            capture_source,
        },
        ssa,
        state,
        *block,
    )
}

/// The command an external `$( … )` capture runs: its head, once DD#23 has
/// resolved it to an absolute path. Any other head is an intrinsic, which
/// codegen evaluates in place. Lifting never turns a non-literal head into a
/// literal, so this answers the same before and after the argv is lifted.
fn external_capture_head(argv: &[SsaValue]) -> Option<&str> {
    match argv.first() {
        Some(SsaValue::Literal(name)) if name.starts_with('/') => Some(name),
        _ => None,
    }
}

/// Whether [`lift_int_func_calls`] would materialize anything in `val` — a
/// function call or a capture that codegen cannot evaluate in place. A plain
/// pipeline stage evaluates its arguments where it forks, with no block of its
/// own to lift into, so a stage whose arguments need lifting runs as a forked
/// child instead (`command_pipeline_stage`).
///
/// **Total over `SsaValue` on purpose — do not add a wildcard.** It must
/// answer exactly as [`lift_int_func_calls`] acts: a capture missed here
/// reaches codegen unlifted, which is an ICE. `$(- strlen x)` answers true,
/// because lifting rewrites its body to the intrinsic; the stage then forks a
/// child it could have done without, which costs a fork and nothing more.
pub(super) fn needs_lift(val: &SsaValue) -> bool {
    match val {
        SsaValue::ParamExpansion { operator, .. } if operator == "glob" => true,
        SsaValue::IntFuncCall { .. }
        | SsaValue::FuncCall { .. }
        | SsaValue::CmdSubstProducer { .. }
        | SsaValue::Ternary { .. }
        | SsaValue::ArithBinOp {
            op: ArithOp::And | ArithOp::Or,
            ..
        } => true,
        SsaValue::CmdSubst { argv, .. } => {
            defaulted_lookup(argv)
                || external_capture_head(argv).is_some()
                || matches!(argv.first(), Some(SsaValue::Literal(name)) if name == "mkdtemp")
                || argv.iter().any(needs_lift)
        }
        SsaValue::DefaultValue { .. }
        | SsaValue::Concat(_)
        | SsaValue::IndexedArray(_)
        | SsaValue::AssocArray(_)
        | SsaValue::SlurpFile(_)
        | SsaValue::CaseConvert { .. }
        | SsaValue::StrLen { .. }
        | SsaValue::ElideEmpty { .. }
        | SsaValue::Trusted { .. }
        | SsaValue::Substring { .. }
        | SsaValue::IntCell(_)
        | SsaValue::Subscript { .. }
        | SsaValue::TableJoin { .. }
        | SsaValue::ArraySplat { .. }
        | SsaValue::ArithBinOp { .. }
        | SsaValue::RegexMatch { .. }
        | SsaValue::RegexReplace { .. }
        | SsaValue::RequireValue { .. }
        | SsaValue::Literal(_)
        | SsaValue::Var(_)
        | SsaValue::Expr(_)
        | SsaValue::ArithExpr { .. }
        | SsaValue::ParamExpansion { .. }
        | SsaValue::ArgvIndex(_)
        | SsaValue::TableValue { .. }
        | SsaValue::TableKey { .. } => val.child_values().into_iter().any(needs_lift),
    }
}

fn lift_each(
    vals: Vec<SsaValue>,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: &mut BlockId,
) -> Vec<SsaValue> {
    vals.into_iter()
        .map(|v| lift_int_func_calls(v, ssa, state, block))
        .collect()
}

fn lift_boxed(
    val: SsaValue,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: &mut BlockId,
) -> Box<SsaValue> {
    Box::new(lift_int_func_calls(val, ssa, state, block))
}

/// Option A (string-func-capture-in-arg-ice): a non-int function's `$(f …)`
/// stdout capture in argument position. Reuse the assignment path's
/// capture-inline machinery (CaptureStart/End) to inline the body and capture
/// its stdout into a temp, then use the temp — so it works for runtime output
/// too, not just const-foldable stdout. DD#81: the call's args are carried on
/// `FuncCall` and threaded into the capture so the callee's `args` array is set
/// up (was dropped).
fn lift_str_func_call(
    name: String,
    args: Vec<SsaValue>,
    colls: Vec<String>,
    capture_source: Option<NodeSource>,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: &mut BlockId,
) -> SsaValue {
    let temp = state.reserve_temp_name(format!("__strcap_{name}"), VarType::String);
    *block = super::stmt_handlers::capture_func_into(
        &temp,
        &name,
        (&args, &colls),
        capture_source,
        state,
        ssa,
        *block,
    );
    SsaValue::Var(state.lookup(&temp))
}

/// `${x:-WORD}` / `@{a:-WORD}`: lower to the branchless `DefaultValue` select,
/// which evaluates both arms and picks one.
///
/// Evaluating an untaken arm is only sound because WORD is a **literal**
/// (SB4070, DG 2026-09-30) — it cannot read, call, fork, or advance the PRNG,
/// so "was it taken" is unobservable.
///
/// This function used to be twice this size. When WORD was a full
/// interpolating word it could hold a capture, which must not run on the
/// untaken path, so a capture-bearing default was lowered as real control flow
/// — bind the source to a temp, test it, re-bind from the lifted WORD in the
/// taken block, merge through a phi — while a captureless one kept the cheap
/// select. Two lowerings for one operator, chosen by a predicate on the
/// operand, with the seam invisible in the source. DG dissolved it by making
/// the operand literal: "let's change it to match the `:?` so
/// eager/side-effects are a non-issue."
fn lift_default_value(
    source: SsaValue,
    default: SsaValue,
    is_integer: bool,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: &mut BlockId,
) -> SsaValue {
    let source = lift_int_func_calls(source, ssa, state, block);
    let default = lift_int_func_calls(default, ssa, state, block);
    SsaValue::DefaultValue {
        source: Box::new(source),
        default: Box::new(default),
        is_integer,
    }
}

/// Option C (DD#55): materialize any `IntFuncCall` (produced by `$(f)` /
/// `$((f))` on an `-> int` function) in a command's argument list into a temp
/// variable via [`lift_int_func_calls`]. An `IntFuncCall` that reaches codegen
/// unlifted is an ICE, so every arg-building site that can carry a `$(f)`
/// capture routes its argv through this.
///
/// The operands are lifted with suppression cleared (DD#55 2026-10-30): a
/// `-` on the command discards the command's own status, so `- cmd $(g)`
/// still aborts when `g` fails.
pub(super) fn lift_int_func_args(
    args: Vec<SsaValue>,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: &mut BlockId,
) -> Vec<SsaValue> {
    unsuppressed(state, |state| lift_each(args, ssa, state, block))
}

/// DD#86 left to right over a fixed operand list: lift each operand in
/// source order, retaining it before a later operand's lift can run a
/// capture that mutates its sources. As in [`lift_int_func_args`], the
/// operands are checked even under `-` (DD#55 2026-10-30).
pub(super) fn lift_operands_in_order(
    operands: Vec<SsaValue>,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: &mut BlockId,
) -> Vec<SsaValue> {
    let retain: Vec<bool> = (1..=operands.len())
        .map(|next| operands[next..].iter().any(needs_lift))
        .collect();
    unsuppressed(state, |state| {
        operands
            .into_iter()
            .zip(retain)
            .map(|(operand, retain)| {
                let lifted = lift_int_func_calls(operand, ssa, state, block);
                retain_if(retain, lifted, ssa, state, *block)
            })
            .collect()
    })
}

/// Retain `value` as [`retain_args`] would, when a later operand's lift can
/// change what it read.
fn retain_if(
    retain: bool,
    value: SsaValue,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: BlockId,
) -> SsaValue {
    if !retain {
        return value;
    }
    let [kept]: [SsaValue; 1] = retain_args(vec![value], ssa, state, block)
        .try_into()
        .expect("retain_args keeps one value per argument");
    kept
}

/// Run `lower` with the `-` counter cleared, then restore it. `-` discards
/// one operation's own status (DD#55); what the operation evaluates on the
/// way is checked as it is anywhere else (DD#55 2026-10-30).
pub(super) fn unsuppressed<T>(
    state: &mut VersionState,
    lower: impl FnOnce(&mut VersionState) -> T,
) -> T {
    let saved = std::mem::take(&mut state.suppressed);
    let lowered = lower(state);
    state.suppressed = saved;
    lowered
}

/// DD#27/§5: diagnostic for a rejected recursive call. Functions are inlined
/// (no runtime call stack), so a call cycle can't be inlined — it is rejected,
/// except a direct self tail-call (`return F …`), which lowers to a loop.
pub(super) fn recursion_diagnostic(name: &str) -> String {
    format!(
        "[SB5037] recursive call to '{name}' is not supported — \
         sash inlines functions, so only a direct self tail-call (`return {name} …`) \
         is allowed (it lowers to a loop); rewrite other recursion as a loop"
    )
}

/// DD#27/§5: a call to a function already being inlined is recursion, and
/// unbounded inlining would overflow the compiler. Records SB5037 and answers
/// `true`, so the caller declines the inline. Shared by every route that
/// inlines a body — plain call, `-> int` call and `$( )` capture; the capture
/// route once had no check at all, so `$(f)` inside `f` inlined itself until
/// the compiler's own stack overflowed.
pub(super) fn reject_recursive_call(name: &str, state: &mut VersionState) -> bool {
    let recursive = state.inlining.iter().any(|n| n == name);
    if recursive {
        state.error_at_stmt(recursion_diagnostic(name));
    }
    recursive
}

/// Lower an inlined body of function `name` from `call_block`: `return` and
/// fall-through both reach `restore_block`, and a direct self tail-call
/// (`return name …`) loops back to `call_block` (DD#27/§5). Returns the body's
/// exit block. Shared by the plain call, the `-> int` call and the `$( )`
/// capture of a function, so each route gets the same body context.
///
/// The tail loop is always the callee's own ([`VersionState::enter_tail_loop`]).
///
/// So is the condition context: DD#55 recognises condition position
/// syntactically, and a call in a condition consumes the *call's* status, not
/// the statuses inside its body. Inherited, it unchecked every pipeline, `&&`
/// tail and capture-shaped assignment the body ran, so `if h` swallowed a
/// failure that `h` alone aborts on. The same holds for `-` (DD#55
/// 2026-10-30): `- h` discards only the value `h` returns, so the body runs checked.
pub(super) fn lower_inlined_body(
    name: &str,
    body: &Body,
    call_block: BlockId,
    restore_block: BlockId,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
) -> BlockId {
    let saved_return_target = state.return_target.replace(restore_block);
    let saved_tail = state.enter_tail_loop(name, call_block);
    let saved_context = std::mem::take(&mut state.result_context);
    let saved_suppressed = std::mem::take(&mut state.suppressed);
    let failed_attests = std::mem::take(&mut state.failed_attests);
    let CheckpointKind::CallEntry(invocation) = ssa.checkpoint_sites[&call_block] else {
        unreachable!("an inlined body requires its call-entry checkpoint source");
    };
    let exit_block = lower_body(body, invocation, ssa, state, call_block);
    state.failed_attests = failed_attests;
    state.suppressed = saved_suppressed;
    state.result_context = saved_context;
    state.tail_loop = saved_tail;
    state.return_target = saved_return_target;
    ssa.block_mut(exit_block).terminator = Terminator::Goto(restore_block);
    exit_block
}

pub(super) fn lower_body(
    body: &Body,
    invocation: Option<CallSource>,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: BlockId,
) -> BlockId {
    check_body_returns(body, state);
    let parent = ssa.enter_source(state.stmt_span, Some(body.source), None, false, block);
    let origin = ssa
        .current_origin
        .expect("the body just entered its origin");
    ssa.origins[origin].body = Some(SourceBodyEntry {
        source: ssa.origins[origin]
            .node
            .expect("body entries retain their source metadata"),
        invocation,
    });
    let inherited = initialize_body_locals(body, ssa, state, block, origin);
    let caller_loops = std::mem::take(&mut state.loop_stack);
    let exit = lower_stmts(body, ssa, state, block);
    state.loop_stack = caller_loops;
    state.live_locals = inherited;
    ssa.leave_source(parent, exit);
    exit
}

fn check_body_returns(body: &[Statement], state: &mut VersionState) {
    let name = state
        .tail_loop
        .as_ref()
        .expect("a lowered body is a function's, entered with its own tail loop")
        .func
        .clone();
    let name = name.as_str();
    let Some(expected) = body_class(name, state) else {
        return;
    };
    let sites = collect_return_sites(body);
    if expected != FnClass::Void && body_lacks_result(body, &sites) {
        state.error_at_stmt(format!(
            "[SB4037] function `{}` must supply its {} result on every returning path — bare return and fall-through supply no result",
            name, class_name(expected)
        ));
    }
    check_return_producers(name, &sites.producers, expected, state);
}

fn body_lacks_result(body: &[Statement], sites: &ReturnSites<'_>) -> bool {
    sites.values.iter().any(Option::is_none) || !crate::validate::body_always_returns(body)
}

fn body_class(name: &str, state: &VersionState) -> Option<FnClass> {
    let summary = state
        .function_facts
        .exits
        .get(name)
        .expect("every function body has a retained exit summary")
        .clone();
    let mut exits: HashMap<_, _> = state
        .known_functions
        .iter()
        .filter_map(|n| {
            state
                .call_class(n)
                .map(|class| (n.clone(), class_summary(class)))
        })
        .collect();
    exits.insert(name.to_string(), summary);
    let absent = if state.lowering_fn_template {
        Absent::Unknown
    } else {
        Absent::Status
    };
    let classes = classify(&exits, absent);
    classes.get(name).copied()
}

fn class_summary(class: FnClass) -> ExitSummary {
    match class {
        FnClass::Int => ExitSummary::Int,
        FnClass::Status => ExitSummary::Status,
        FnClass::Void => ExitSummary::Returns(Vec::new()),
    }
}

fn class_name(class: FnClass) -> &'static str {
    match class {
        FnClass::Int => "integer",
        FnClass::Status => "status",
        FnClass::Void => "void",
    }
}

fn check_return_producers(
    name: &str,
    producers: &[&Statement],
    expected: FnClass,
    state: &mut VersionState,
) {
    for producer in producers {
        let actual = producer_class(producer, name, state);
        if let Some(actual) = actual.filter(|actual| *actual != expected) {
            state.error_at_stmt(format!(
                "[SB4030] function `{}` returns {}, but this return producer supplies {} — return kinds do not implicitly convert",
                name, class_name(expected), class_name(actual)
            ));
        }
    }
}

fn producer_class(producer: &Statement, name: &str, state: &VersionState) -> Option<FnClass> {
    match classify_producer(producer, name, |n| state.known_functions.contains(n)) {
        ProducerStatus::SelfTail | ProducerStatus::Terminates => None,
        ProducerStatus::Calls(callee) => state.call_class(callee),
        ProducerStatus::Status => Some(FnClass::Status),
    }
}

fn initialize_body_locals(
    body: &[Statement],
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: BlockId,
    origin: usize,
) -> std::collections::HashSet<String> {
    let mut locals = std::collections::HashSet::new();
    crate::validate::collect_scope_names(body, &mut locals);
    locals.retain(|name| {
        crate::bindings::local_name(name)
            && !ssa.globals.contains_key(name)
            && !state.live_locals.contains(name)
    });
    let inherited = state.live_locals.clone();
    // DD#97: as for globals, a body's declarations introduce its collections
    // up front; a fill-introduced local is introduced where the fill lowers.
    let mut declared = std::collections::HashMap::new();
    crate::type_check::collect_collection_kinds(body, &mut declared);
    let mut locals: Vec<_> = locals.into_iter().collect();
    locals.sort();
    for name in locals {
        if declared.contains_key(&name) {
            state.introduced_collections.insert(name.clone());
        }
        state.live_locals.insert(name.clone());
        let value = local_initial_value(&name, state);
        let target = state.define_initial(&name);
        ssa.private_initializations.insert(target.clone(), origin);
        ssa.block_mut(block)
            .insts
            .push(SsaInst::Assign { target, value });
    }
    inherited
}

fn local_initial_value(name: &str, state: &mut VersionState) -> SsaValue {
    match state.checked_collections.get(name) {
        Some(true) => {
            state.collections.insert(name.to_string());
            state.assoc_arrays.insert(name.to_string());
            SsaValue::AssocArray(Vec::new())
        }
        Some(false) => {
            state.collections.insert(name.to_string());
            SsaValue::IndexedArray(Vec::new())
        }
        None => match state
            .type_map
            .get(name)
            .expect("every source local has a checked type")
        {
            VarType::Int => SsaValue::Literal("0".to_string()),
            VarType::String => SsaValue::Literal(String::new()),
        },
    }
}

/// DD#27/§5: emit a self tail-call as a loop back-edge. Rebinds the current
/// function's named parameters and `args` array from `new_args` (evaluated in
/// the caller-of-the-tail scope, i.e. reading the current iteration's values)
/// and branches to the loop header. Returns a fresh (dead) block for any
/// trailing lowering. Shared by the two `return`-lowering sites (int
/// `$(( (F …) ))` and producer `return F …`).
///
/// Every version of a name shares its one storage slot, so the rebinding is a
/// parallel assignment: each new parameter value is computed into a temporary
/// before any parameter is overwritten, and `args` is rebuilt while the
/// parameters still hold this iteration's values. Otherwise `return f $b $a`
/// would read the `a` it had just written.
pub(super) fn emit_tail_call(
    (func, header, args_name): (&str, usize, &str),
    new_args: Vec<SsaValue>,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    mut block: BlockId,
) -> BlockId {
    let new_args = lift_int_func_args(new_args, ssa, state, &mut block);
    let params = callee_params(func, state);
    let staged: Vec<(String, VarRef)> = params
        .into_iter()
        .enumerate()
        .map(|(index, param)| {
            let value = new_args
                .get(index)
                .cloned()
                .unwrap_or_else(|| param_zero(&param, state));
            let var_type = state
                .type_map
                .get(&param)
                .copied()
                .unwrap_or(VarType::String);
            let temp = state.reserve_temp_name(format!("__tail_{param}"), var_type);
            let target = state.define(&temp);
            ssa.block_mut(block).insts.push(SsaInst::Assign {
                target: target.clone(),
                value,
            });
            (param, target)
        })
        .collect();
    let rest = new_args[staged.len().min(new_args.len())..].to_vec();
    let av = state.define(args_name);
    ssa.block_mut(block).insts.push(SsaInst::Assign {
        target: av,
        value: SsaValue::IndexedArray(rest),
    });
    for (param, temp) in staged {
        let target = state.define(&param);
        ssa.block_mut(block).insts.push(SsaInst::Assign {
            target,
            value: SsaValue::Var(temp),
        });
    }
    ssa.block_mut(block).terminator = Terminator::Goto(header);
    ssa.new_block("after_tail_call")
}

/// Inline a -> int function call, returning an SsaValue::Var pointing
/// to the temp variable holding the return value.
pub(super) fn inline_int_func(
    name: &str,
    args: &[SsaValue],
    colls: &[String],
    source: Option<CallSource>,
    ssa: &mut SsaProgram,
    state: &mut VersionState,
    block: &mut BlockId,
) -> SsaValue {
    let Some(body) = defined_int_function_body(name, state) else {
        return SsaValue::Expr("0".to_string());
    };

    // DD#27/§5: recursion is rejected; a self-tail call is a back edge.
    if reject_recursive_call(name, state) {
        return SsaValue::Literal("0".to_string());
    }
    // DD#81 Part B checks arity at *every* call site; an `-> int` call is one.
    super::cmd_handlers::check_callee_arity(name, args, state);
    state.inlining.push(name.to_string());

    // DD#75 §5: positionals are backed by the `args` array (below), not scalar
    // "1".."9"/"#" vars — save/restore just `args`.
    let saved_args = save_caller_args(state);
    let saved_slots = setup_callee_slots(colls, state);
    let saved_ro = enter_fn_body_scope(state);

    // DD#75 §5: materialize the implicit `args` array (0-indexed), after
    // binding any named parameters (DD#141).
    setup_callee_args(name, args, ssa, state, *block);

    // Save exit status
    let saved_status = state.lookup("?");

    // Inline function body
    let call_block = ssa.new_checkpoint_block(
        &format!("intcall_{}", name),
        CheckpointKind::CallEntry(source),
    );
    ssa.block_mut(*block).terminator = Terminator::Goto(call_block);
    let restore_block = ssa.new_checkpoint_block(
        &format!("intret_{}", name),
        CheckpointKind::CallReturn(source),
    );
    lower_inlined_body(name, &body, call_block, restore_block, ssa, state);

    // The return value is in "?" (set by `return N`)
    let result_ref = state.lookup("?");
    let temp_name = state.reserve_temp_name(format!("__intret_{}", name), VarType::Int);
    let temp_var = state.define(&temp_name);
    ssa.block_mut(restore_block).insts.push(SsaInst::Assign {
        target: temp_var.clone(),
        value: SsaValue::Var(result_ref),
    });

    restore_caller_args(saved_args, state);
    restore_caller_slots(saved_slots, state);
    exit_fn_body_scope(state, saved_ro);

    // Restore exit status
    let status_restore = state.define("?");
    ssa.block_mut(restore_block).insts.push(SsaInst::Assign {
        target: status_restore,
        value: SsaValue::Var(saved_status),
    });

    *block = restore_block;
    state.inlining.pop();
    SsaValue::Var(temp_var)
}

/// DD#81: record a call before its definition so that the later definition
/// reports SB5041. Whole-program return typing alone does not make it defined.
fn defined_int_function_body(name: &str, state: &VersionState) -> Option<Body> {
    let body = state.function_bodies.get(name).cloned();
    if body.is_none() && !state.lowering_fn_template {
        state.externally_used.borrow_mut().insert(name.to_string());
    }
    body
}

#[cfg(test)]
mod invariant_tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    #[should_panic(expected = "string capture requires a registered function body: missing")]
    fn unregistered_function_value_cannot_remain_unlifted() {
        let mut ssa = SsaProgram::new();
        let mut block = ssa.entry;
        let mut state = VersionState::with_types(HashMap::new());
        lift_int_func_calls(
            SsaValue::FuncCall {
                name: "missing".to_string(),
                args: vec![],
                colls: vec![],
                capture_source: None,
            },
            &mut ssa,
            &mut state,
            &mut block,
        );
    }
}
