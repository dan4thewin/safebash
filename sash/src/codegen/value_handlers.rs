//! Extracted handlers for large SsaValue match arms in lower_value.

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::types::I64;
use cranelift_codegen::ir::{InstBuilder, MemFlags, StackSlotData, StackSlotKind};
use cranelift_frontend::{FunctionBuilder, Variable};
use cranelift_module::Module;
use cranelift_object::ObjectModule;
use std::collections::HashMap;

use super::types::{emit_int_to_str, ExternFuncs, VarSlot};
use super::values::{atoi_call, intern_or_declare, lower_value};
use crate::ssa::*;

/// Handle SsaValue::ParamExpansion — ${var:op:operand} forms.
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_param_expansion(
    var: &VarRef,
    operator: &str,
    operand: &str,
    builder: &mut FunctionBuilder,
    module: &mut ObjectModule,
    vars: &HashMap<String, VarSlot>,
    literals: &HashMap<String, cranelift_module::DataId>,
    externs: &ExternFuncs,
    _exit_status_var: Variable,
) -> (cranelift_codegen::ir::Value, cranelift_codegen::ir::Value) {
    let (s_ptr, s_len) = load_var(var, vars, builder);

    match operator {
        "arrlen" => {
            let arr_len = emit_table_len(s_ptr, builder, module, externs);
            emit_int_to_str(builder, module, externs, arr_len)
        }
        // `${a[@]}` in a scalar word: the values joined by one space.
        "arrvals" => {
            let (sep_ptr, sep_len) = space_separator(builder, module, literals);
            emit_table_join(s_ptr, sep_ptr, sep_len, builder, module, externs)
        }
        _ => emit_string_op_expansion(operator, operand, s_ptr, s_len, builder, module, externs),
    }
}

/// Load (str_ptr, str_len) for a var.
///
/// A missing slot is a compiler fault, not an unset variable — see
/// `types::var_slot`, which makes and tests that claim for every caller.
fn load_var(
    var: &VarRef,
    vars: &HashMap<String, VarSlot>,
    builder: &mut FunctionBuilder,
) -> (cranelift_codegen::ir::Value, cranelift_codegen::ir::Value) {
    let sv = super::types::var_slot(vars, &var.display());
    (sv.str_ptr().load(builder), sv.str_len().load(builder))
}

fn emit_table_len(
    s_ptr: cranelift_codegen::ir::Value,
    builder: &mut FunctionBuilder,
    module: &mut ObjectModule,
    externs: &ExternFuncs,
) -> cranelift_codegen::ir::Value {
    let len_ref = module.declare_func_in_func(externs.table_len, builder.func);
    let call = builder.ins().call(len_ref, &[s_ptr]);
    builder.inst_results(call)[0]
}

/// DD#106: `$(join a SEP)`. SEP is lowered first: it is the command's
/// argument, and the collection is read when the join runs.
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_table_join(
    array: &VarRef,
    separator: &SsaValue,
    builder: &mut FunctionBuilder,
    module: &mut ObjectModule,
    vars: &HashMap<String, VarSlot>,
    literals: &HashMap<String, cranelift_module::DataId>,
    externs: &ExternFuncs,
    exit_status_var: Variable,
) -> (cranelift_codegen::ir::Value, cranelift_codegen::ir::Value) {
    let (sep_ptr, sep_len) = lower_value(
        separator,
        builder,
        module,
        vars,
        literals,
        externs,
        exit_status_var,
    );
    let (table_ptr, _) = load_var(array, vars, builder);
    emit_table_join(table_ptr, sep_ptr, sep_len, builder, module, externs)
}

/// `sash_table_join(table, sep, sep_len, &len)`: the values in order.
fn emit_table_join(
    table_ptr: cranelift_codegen::ir::Value,
    sep_ptr: cranelift_codegen::ir::Value,
    sep_len: cranelift_codegen::ir::Value,
    builder: &mut FunctionBuilder,
    module: &mut ObjectModule,
    externs: &ExternFuncs,
) -> (cranelift_codegen::ir::Value, cranelift_codegen::ir::Value) {
    let len_slot =
        builder.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, 8, 3));
    let len_ptr = builder.ins().stack_addr(I64, len_slot, 0);
    let join = module.declare_func_in_func(externs.table_join, builder.func);
    let call = builder
        .ins()
        .call(join, &[table_ptr, sep_ptr, sep_len, len_ptr]);
    let ptr = builder.inst_results(call)[0];
    let len = builder.ins().stack_load(I64, len_slot, 0);
    (ptr, len)
}

/// The single space `${a[@]}` joins with in a scalar word.
fn space_separator(
    builder: &mut FunctionBuilder,
    module: &mut ObjectModule,
    literals: &HashMap<String, cranelift_module::DataId>,
) -> (cranelift_codegen::ir::Value, cranelift_codegen::ir::Value) {
    let sep_data_id = intern_or_declare(literals, " ");
    let sep_gv = module.declare_data_in_func(sep_data_id, builder.func);
    let sep_ptr = builder.ins().global_value(I64, sep_gv);
    let sep_len = builder.ins().iconst(I64, 1);
    (sep_ptr, sep_len)
}

#[allow(clippy::too_many_arguments)]
fn emit_string_op_expansion(
    operator: &str,
    operand: &str,
    s_ptr: cranelift_codegen::ir::Value,
    s_len: cranelift_codegen::ir::Value,
    builder: &mut FunctionBuilder,
    module: &mut ObjectModule,
    externs: &ExternFuncs,
) -> (cranelift_codegen::ir::Value, cranelift_codegen::ir::Value) {
    // DD#65 pruned the `${var:OP}` family: only `substring` (`:off:len`) still
    // reaches codegen as a `ParamExpansion`. `:-` lowers to
    // `SsaValue::DefaultValue`, and `:s/…/` lowers to `SsaValue::RegexReplace`
    // (the `$(sub)`/`$(gsub)` path); every dropped op rejects at parse (SB4034),
    // so a dropped op here is an ICE (fail loud).
    match operator {
        "substring" => emit_substring(operand, s_ptr, s_len, builder, module, externs),
        _ => panic!(
            "ICE: unsupported parameter expansion operator: {}",
            operator
        ),
    }
}

/// ${var:-default} / ${var-default} — use var if set, else default.
pub(crate) fn emit_default_value(
    s_ptr: cranelift_codegen::ir::Value,
    s_len: cranelift_codegen::ir::Value,
    pat_ptr: cranelift_codegen::ir::Value,
    pat_len: cranelift_codegen::ir::Value,
    builder: &mut FunctionBuilder,
    module: &mut ObjectModule,
    externs: &ExternFuncs,
) -> (cranelift_codegen::ir::Value, cranelift_codegen::ir::Value) {
    let func_ref = module.declare_func_in_func(externs.default_value, builder.func);
    let call = builder.ins().call(func_ref, &[s_len]);
    let is_set = builder.inst_results(call)[0];
    let result_ptr = builder.ins().select(is_set, s_ptr, pat_ptr);
    let result_len = builder.ins().select(is_set, s_len, pat_len);
    (result_ptr, result_len)
}

/// ${var:offset} / ${var:offset:length} — substring extraction.
/// Operand is "offset" or "offset:length".
pub(crate) fn emit_substring(
    operand: &str,
    s_ptr: cranelift_codegen::ir::Value,
    s_len: cranelift_codegen::ir::Value,
    builder: &mut FunctionBuilder,
    module: &mut ObjectModule,
    externs: &ExternFuncs,
) -> (cranelift_codegen::ir::Value, cranelift_codegen::ir::Value) {
    let parts: Vec<&str> = operand.split(':').collect();
    let offset_val = substring_part_int(parts[0]);
    let offset = builder.ins().iconst(I64, offset_val);
    let (length, has_length) = if parts.len() > 1 {
        let l = substring_part_int(parts[1]);
        (builder.ins().iconst(I64, l), builder.ins().iconst(I64, 1))
    } else {
        (builder.ins().iconst(I64, 0), builder.ins().iconst(I64, 0))
    };
    let func_ref = module.declare_func_in_func(externs.substring, builder.func);
    let call = builder
        .ins()
        .call(func_ref, &[s_ptr, s_len, offset, length, has_length]);
    let results = builder.inst_results(call);
    (results[0], results[1])
}

/// ${var^} / ${var^^} / ${var,} / ${var,,} — case conversion.
/// Allocates a 4096-byte stack buffer; the runtime writes the
/// converted value and returns the new length.
pub(crate) fn emit_case_conversion(
    upper: bool,
    s_ptr: cranelift_codegen::ir::Value,
    s_len: cranelift_codegen::ir::Value,
    builder: &mut FunctionBuilder,
    module: &mut ObjectModule,
    externs: &ExternFuncs,
) -> (cranelift_codegen::ir::Value, cranelift_codegen::ir::Value) {
    let buf_slot =
        builder.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, 4096, 3));
    let buf_ptr = builder.ins().stack_addr(I64, buf_slot, 0);
    // Only whole-string case conversion exists (`$(toupper …)`/`$(tolower …)` →
    // `SsaValue::CaseConvert { upper }`); the first-char `${var^}`/`${var,}`
    // family was pruned by DD#65, so there is no `^`/`,` producer.
    let func_id = if upper {
        externs.toupper_all
    } else {
        externs.tolower_all
    };
    let func_ref = module.declare_func_in_func(func_id, builder.func);
    let call = builder.ins().call(func_ref, &[s_ptr, s_len, buf_ptr]);
    let result_len = builder.inst_results(call)[0];
    (buf_ptr, result_len)
}

/// Handle SsaValue::CmdSubst — command substitution $(cmd args...).
///
/// External captures have already become pipe-backed Pipeline instructions.
/// Only intrinsic carriers may reach this value dispatcher.
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_cmdsub(
    argv_values: &[SsaValue],
    suppressed: bool,
    builder: &mut FunctionBuilder,
    module: &mut ObjectModule,
    vars: &HashMap<String, VarSlot>,
    literals: &HashMap<String, cranelift_module::DataId>,
    externs: &ExternFuncs,
    exit_status_var: Variable,
) -> (cranelift_codegen::ir::Value, cranelift_codegen::ir::Value) {
    let Some(SsaValue::Literal(name)) = argv_values.first() else {
        panic!("ICE: command substitution with a non-literal head reached codegen")
    };
    match name.as_str() {
        "mkdtemp" => {
            assert_eq!(
                argv_values.len(),
                2,
                "ICE: mkdtemp expects one lowered parent"
            );
            let (parent_ptr, parent_len) = lower_value(
                &argv_values[1],
                builder,
                module,
                vars,
                literals,
                externs,
                exit_status_var,
            );
            return emit_operation(
                externs.mkdtemp,
                &[parent_ptr, parent_len],
                suppressed,
                builder,
                module,
                exit_status_var,
            );
        }
        "getcwd" => {
            assert_eq!(argv_values.len(), 1, "ICE: getcwd takes no operand");
            return emit_operation(
                externs.getcwd,
                &[],
                suppressed,
                builder,
                module,
                exit_status_var,
            );
        }
        _ => {}
    }
    try_native_intrinsic(
        name,
        argv_values,
        builder,
        module,
        vars,
        literals,
        externs,
        exit_status_var,
    )
    .expect("ICE: non-intrinsic command substitution must be lifted to a pipeline")
}

/// DD130 rule 7: an operation intrinsic (`mkdtemp`, `getcwd`) takes its
/// operands, then `checked`, then out-pointers for the length and the status.
/// A checked failure aborts in the runtime; otherwise the status becomes `$?`
/// beside the (empty, on failure) text.
fn emit_operation(
    func_id: cranelift_module::FuncId,
    operands: &[cranelift_codegen::ir::Value],
    suppressed: bool,
    builder: &mut FunctionBuilder,
    module: &mut ObjectModule,
    exit_status_var: Variable,
) -> (cranelift_codegen::ir::Value, cranelift_codegen::ir::Value) {
    let out =
        builder.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, 16, 3));
    let len_addr = builder.ins().stack_addr(I64, out, 0);
    let status_addr = builder.ins().stack_addr(I64, out, 8);
    let checked = builder.ins().iconst(I64, i64::from(!suppressed));
    let func = module.declare_func_in_func(func_id, builder.func);
    let mut args = operands.to_vec();
    args.extend([checked, len_addr, status_addr]);
    let call = builder.ins().call(func, &args);
    let ptr = builder.inst_results(call)[0];
    let len = builder.ins().stack_load(I64, out, 0);
    let status = builder.ins().stack_load(I64, out, 8);
    builder.def_var(exit_status_var, status);
    (ptr, len)
}

/// DD#101: NULL means absent, independently of length. Only bare lookups
/// publish presence; defaults select text without touching the status.
#[allow(clippy::too_many_arguments)]
fn lower_input_lookup(
    name: &str,
    argv_values: &[SsaValue],
    builder: &mut FunctionBuilder,
    module: &mut ObjectModule,
    vars: &HashMap<String, VarSlot>,
    literals: &HashMap<String, cranelift_module::DataId>,
    externs: &ExternFuncs,
    exit_status_var: Variable,
) -> (cranelift_codegen::ir::Value, cranelift_codegen::ir::Value) {
    let (key_ptr, key_len) = lower_value(
        &argv_values[1],
        builder,
        module,
        vars,
        literals,
        externs,
        exit_status_var,
    );
    let out_len_slot =
        builder.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, 8, 3));
    let out_len_addr = builder.ins().stack_addr(I64, out_len_slot, 0);
    let call = if name == "arg" {
        let idx = atoi_call(builder, module, externs, key_ptr, key_len);
        let func = module.declare_func_in_func(externs.argv_get, builder.func);
        builder.ins().call(func, &[idx, out_len_addr])
    } else {
        let func = module.declare_func_in_func(externs.getenv, builder.func);
        builder.ins().call(func, &[key_ptr, key_len, out_len_addr])
    };
    let ptr = builder.inst_results(call)[0];
    let len = builder.ins().stack_load(I64, out_len_slot, 0);
    let absent = builder.ins().icmp_imm(IntCC::Equal, ptr, 0);
    let (default_ptr, default_len) = if let Some(default) = argv_values.get(2) {
        lower_value(
            default,
            builder,
            module,
            vars,
            literals,
            externs,
            exit_status_var,
        )
    } else {
        let status = builder.ins().uextend(I64, absent);
        builder.def_var(exit_status_var, status);
        // A NULL value pointer denotes an integer in collection storage.
        let empty = module.declare_data_in_func(intern_or_declare(literals, ""), builder.func);
        (
            builder.ins().global_value(I64, empty),
            builder.ins().iconst(I64, 0),
        )
    };
    (
        builder.ins().select(absent, default_ptr, ptr),
        builder.ins().select(absent, default_len, len),
    )
}

/// The **string rendering** of a nullary int intrinsic: `$(epochseconds)`,
/// `$(getppid)`, `$(getpid)`, `$(random)`, `$(argc)`, `$(signum)`,
/// `$(waitstatus)`.
///
/// `getcwd`, the one genuinely string-valued nullary intrinsic, is not here:
/// it reports an operation status (DD130 rule 7), so it is lifted and lowered
/// by `handle_cmdsub` beside `mkdtemp`. Every name here is an **int**
/// intrinsic, and this function deliberately does not know how to
/// compute one. It asks `int_intrinsic_i64`, the single producer, and then
/// denotes the conversion with `emit_int_to_str` — the shape the `wait` arm
/// in `try_native_intrinsic` already had, and the one DG asked for
/// (2026-10-10): *"I wouldn't expect the implementation of `wait` itself to
/// be context-aware, I'd expect it to always return an int."*
///
/// Six of these names used to be spelled out here as well, each re-emitting
/// the same call (or the same `global_value`+`load`) that `int_intrinsic_i64`
/// emits, and only then converting. The two copies agreed, but nothing held
/// them together — the same two-lists-one-question shape as the phantom
/// `kill` builtin (journal 489) and the `emit_exec_static_argv` fork of
/// `build_argv_fixed` (journal 441). A name added to `int_intrinsic_i64` is
/// now reachable from string context for free, which is the property whose
/// absence produced those bugs.
///
/// `status` is the one name `int_intrinsic_i64` knows that cannot arrive
/// here: `transform::expr_handlers::nullary_stateful_slot` resolves a bare
/// `$(status)` to the compiler-managed `?` slot, and `wrong_arity_backstop`
/// catches `$(status …)`. It is covered by the delegation rather than
/// excluded, so there is no name the int table knows and this one cannot
/// render — excluding it would mean an `$(status)` that somehow got here
/// fell through to the external-exec path and aborted at runtime.
fn try_nullary_intrinsic(
    name: &str,
    builder: &mut FunctionBuilder,
    module: &mut ObjectModule,
    externs: &ExternFuncs,
    exit_status_var: Variable,
) -> Option<(cranelift_codegen::ir::Value, cranelift_codegen::ir::Value)> {
    let v = int_intrinsic_i64(name, builder, module, externs, exit_status_var)?;
    Some(emit_int_to_str(builder, module, externs, v))
}

/// Compile-time intrinsic dispatch for `$(epochseconds)`, `$(getppid)`,
/// `$(getenv NAME)`, `$(argc)`, `$(signum)`, `$(argv N)`.
/// Returns `Some((ptr, len))` when
/// `name` matches a known intrinsic and the arity check passes; `None`
/// to fall through to the external-command exec path.
#[allow(clippy::too_many_arguments)]
fn try_native_intrinsic(
    name: &str,
    argv_values: &[SsaValue],
    builder: &mut FunctionBuilder,
    module: &mut ObjectModule,
    vars: &HashMap<String, VarSlot>,
    literals: &HashMap<String, cranelift_module::DataId>,
    externs: &ExternFuncs,
    exit_status_var: Variable,
) -> Option<(cranelift_codegen::ir::Value, cranelift_codegen::ir::Value)> {
    if let Some(v) = try_nullary_intrinsic(name, builder, module, externs, exit_status_var) {
        return Some(v);
    }
    match name {
        "arg" | "getenv" if argv_values.len() >= 2 => Some(lower_input_lookup(
            name,
            argv_values,
            builder,
            module,
            vars,
            literals,
            externs,
            exit_status_var,
        )),
        // DD#126: `$(wait)` / `$(wait $p)` — the pid, rendered as a string.
        "wait" => {
            let reaped = emit_wait_value(
                argv_values,
                builder,
                module,
                vars,
                literals,
                externs,
                exit_status_var,
            );
            Some(emit_int_to_str(builder, module, externs, reaped))
        }
        _ => None,
    }
}

/// DD#126: `wait` / `wait $p` as a **value** — the reaped pid, or -1.
///
/// The single native lowering, shared by the three spellings: `$(wait)` (via
/// `try_native_intrinsic`, which stringifies it), `$(( wait ))` and
/// `$(( (wait p) ))` (via `lower_cmdsubst_as_int`, which takes the i64
/// directly), and the `- wait` statement (via `emit_wait`). `argv` is the
/// whole `["wait", pid?]` vector.
///
/// `wait` does **not** touch `$?`. The reaped child's status goes into the
/// runtime's latch, which `$(waitstatus)` reads — so there is nothing here for
/// the two backends to disagree about, which is how they came to disagree
/// about a childless `wait` in the first place.
pub(super) fn emit_wait_value(
    argv: &[SsaValue],
    builder: &mut FunctionBuilder,
    module: &mut ObjectModule,
    vars: &HashMap<String, VarSlot>,
    literals: &HashMap<String, cranelift_module::DataId>,
    externs: &ExternFuncs,
    exit_status_var: Variable,
) -> cranelift_codegen::ir::Value {
    let pid = match argv.get(1) {
        Some(arg) => crate::codegen::values::lower_value_as_int(
            arg,
            builder,
            module,
            vars,
            literals,
            externs,
            exit_status_var,
        ),
        // No argument: wait(2). -1 rather than 0 — `waitpid(0, …)` is "any
        // child in my process group", which is not the same question.
        None => builder.ins().iconst(I64, -1),
    };
    let f = module.declare_func_in_func(externs.wait_any, builder.func);
    let call = builder.ins().call(f, &[pid]);
    builder.inst_results(call)[0]
}

/// Compute a nullary int intrinsic as a **direct i64** (no string round-trip).
/// The single source of truth for the nullary intrinsic's value in *both*
/// contexts: `lower_value_as_int` (arith/int context) calls this directly,
/// and `try_nullary_intrinsic` calls it too and wraps the result in
/// `emit_int_to_str` for string context. Returns `None` for a name with no
/// direct i64 — the string-valued operations (`getcwd`, `mkdtemp`) and every
/// non-intrinsic. Source `status` lowers to its managed slot, but the direct
/// API still snapshots that slot as an i64. DD#58/Option C.
pub(super) fn int_intrinsic_i64(
    name: &str,
    builder: &mut FunctionBuilder,
    module: &mut ObjectModule,
    externs: &ExternFuncs,
    exit_status_var: Variable,
) -> Option<cranelift_codegen::ir::Value> {
    let v = match name {
        "getpid" => {
            let f = module.declare_func_in_func(externs.getpid, builder.func);
            let call = builder.ins().call(f, &[]);
            builder.inst_results(call)[0]
        }
        "getppid" => {
            let f = module.declare_func_in_func(externs.getppid, builder.func);
            let call = builder.ins().call(f, &[]);
            builder.inst_results(call)[0]
        }
        // DD#126: the latch the last `wait` wrote. The runtime owns it, so
        // neither backend has a copy to get wrong.
        "waitstatus" => {
            let f = module.declare_func_in_func(externs.wait_status, builder.func);
            let call = builder.ins().call(f, &[]);
            builder.inst_results(call)[0]
        }
        "random" => {
            let f = module.declare_func_in_func(externs.random, builder.func);
            let call = builder.ins().call(f, &[]);
            builder.inst_results(call)[0]
        }
        // DG (2026-10-10): `sash_epochseconds` returns an i64. It used to
        // return a decimal string, which made this the one `Int`-denoted
        // name with no direct i64 — `int t=$(epochseconds)` rendered the
        // number in the runtime only to `sash_atoi` it straight back.
        "epochseconds" => {
            let f = module.declare_func_in_func(externs.epochseconds, builder.func);
            let call = builder.ins().call(f, &[]);
            builder.inst_results(call)[0]
        }
        "epochuseconds" => {
            let f = module.declare_func_in_func(externs.epochuseconds, builder.func);
            let call = builder.ins().call(f, &[]);
            builder.inst_results(call)[0]
        }
        "argc" => {
            let gv = module.declare_data_in_func(externs.argc, builder.func);
            let base = builder.ins().global_value(I64, gv);
            builder.ins().load(I64, MemFlags::new(), base, 0)
        }
        "signum" => {
            let gv = module.declare_data_in_func(externs.signum, builder.func);
            let base = builder.ins().global_value(I64, gv);
            builder.ins().atomic_load(I64, MemFlags::new(), base)
        }
        "status" => return Some(builder.use_var(exit_status_var)),
        _ => return None,
    };
    Some(v)
}
