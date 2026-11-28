//! [[ ]] test expression code generation.
//!
//! SECURITY: Test expressions compile to inline comparisons. No shell
//! interpretation — [[ $x == $y ]] becomes a direct memcmp.

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::types::{I64, I8};
use cranelift_codegen::ir::{BlockArg, InstBuilder, MemFlags};
use cranelift_frontend::{FunctionBuilder, Variable};
use cranelift_module::Module;
use cranelift_object::ObjectModule;
use std::collections::HashMap;

use super::types::{ExternFuncs, VarSlot};
use super::values::{lower_literal_value, lower_value};
use crate::ssa::{SsaTest, SsaTestRhs, SsaValue};

pub(super) fn emit_string_eq(
    builder: &mut FunctionBuilder,
    a_ptr: cranelift_codegen::ir::Value,
    a_len: cranelift_codegen::ir::Value,
    b_ptr: cranelift_codegen::ir::Value,
    b_len: cranelift_codegen::ir::Value,
) -> cranelift_codegen::ir::Value {
    let result_var = builder.declare_var(I64);
    let zero_init = builder.ins().iconst(I64, 0);
    builder.def_var(result_var, zero_init);

    // If lengths differ, not equal — skip to merge with result=0.
    let len_eq = builder.ins().icmp(IntCC::Equal, a_len, b_len);

    let cmp_block = builder.create_block();
    let ne_block = builder.create_block();
    let eq_block = builder.create_block();
    let merge_block = builder.create_block();

    builder.ins().brif(len_eq, cmp_block, &[], ne_block, &[]);

    // ne_block: result stays 0
    builder.switch_to_block(ne_block);
    builder.seal_block(ne_block);
    builder.ins().jump(merge_block, &[]);

    // cmp_block: byte-by-byte comparison loop
    builder.switch_to_block(cmp_block);
    builder.seal_block(cmp_block);

    let i_var = builder.declare_var(I64);
    let zero_i = builder.ins().iconst(I64, 0);
    builder.def_var(i_var, zero_i);

    let loop_hdr = builder.create_block();
    let loop_body = builder.create_block();
    let loop_ne = builder.create_block();

    builder.ins().jump(loop_hdr, &[]);

    // loop header: check i < len
    builder.switch_to_block(loop_hdr);
    let i_val = builder.use_var(i_var);
    let in_bounds = builder.ins().icmp(IntCC::SignedLessThan, i_val, a_len);
    builder.ins().brif(in_bounds, loop_body, &[], eq_block, &[]);

    // loop body: compare bytes
    builder.switch_to_block(loop_body);
    builder.seal_block(loop_body);
    let a_addr = builder.ins().iadd(a_ptr, i_val);
    let b_addr = builder.ins().iadd(b_ptr, i_val);
    let a_byte = builder.ins().load(I8, MemFlags::new(), a_addr, 0);
    let b_byte = builder.ins().load(I8, MemFlags::new(), b_addr, 0);
    let bytes_eq = builder.ins().icmp(IntCC::Equal, a_byte, b_byte);
    let i_next = builder.ins().iadd_imm(i_val, 1);
    builder.def_var(i_var, i_next);
    builder.ins().brif(bytes_eq, loop_hdr, &[], loop_ne, &[]);

    // loop_ne: bytes differed — result stays 0
    builder.switch_to_block(loop_ne);
    builder.seal_block(loop_ne);
    builder.ins().jump(merge_block, &[]);

    // eq_block: all bytes matched — set result to 1
    builder.switch_to_block(eq_block);
    let one = builder.ins().iconst(I64, 1);
    builder.def_var(result_var, one);
    builder.ins().jump(merge_block, &[]);

    // Seal blocks that have all predecessors known
    builder.seal_block(loop_hdr); // entered from cmp_block and loop_body
    builder.seal_block(eq_block); // entered from loop_hdr only

    // merge_block: read the result variable
    builder.switch_to_block(merge_block);
    builder.seal_block(merge_block);
    builder.use_var(result_var)
}

/// Lower a `[[ ]]` test (operands pre-lowered to `SsaValue`) to a
/// Cranelift i64 value (1=true, 0=false).
#[allow(clippy::too_many_arguments)]
pub(super) fn lower_test_expr(
    test: &SsaTest,
    builder: &mut FunctionBuilder,
    module: &mut ObjectModule,
    vars: &HashMap<String, VarSlot>,
    literals: &HashMap<String, cranelift_module::DataId>,
    externs: &ExternFuncs,
    exit_status_var: Variable,
) -> cranelift_codegen::ir::Value {
    match test {
        SsaTest::Binary { left, op, right } => lower_test_binary(
            left,
            op,
            right,
            builder,
            module,
            vars,
            literals,
            externs,
            exit_status_var,
        ),
        SsaTest::Unary { op, operand } => lower_test_unary(
            op.as_str(),
            operand,
            builder,
            module,
            vars,
            literals,
            externs,
            exit_status_var,
        ),
        SsaTest::Not(inner) => {
            let val = lower_test_expr(
                inner,
                builder,
                module,
                vars,
                literals,
                externs,
                exit_status_var,
            );
            let one = builder.ins().iconst(I64, 1);
            builder.ins().isub(one, val)
        }
        SsaTest::And(a, b) => lower_test_junction(
            true,
            a,
            b,
            builder,
            module,
            vars,
            literals,
            externs,
            exit_status_var,
        ),
        SsaTest::Or(a, b) => lower_test_junction(
            false,
            a,
            b,
            builder,
            module,
            vars,
            literals,
            externs,
            exit_status_var,
        ),
    }
}

/// `&&` / `||` inside a test. The right operand is evaluated only when the
/// left one has not already decided the result: DD#95 holds that the two
/// operators mean the same inside `[[ ]]` as outside it, where they are lazy.
/// An eager `band`/`bor` ran the right operand's runtime work regardless, so
/// an abort there (`${y:?}`, a zero divisor) fired on a test the left operand
/// had already settled. The decided value reaches the merge as a block param.
#[allow(clippy::too_many_arguments)]
fn lower_test_junction(
    is_and: bool,
    left: &SsaTest,
    right: &SsaTest,
    builder: &mut FunctionBuilder,
    module: &mut ObjectModule,
    vars: &HashMap<String, VarSlot>,
    literals: &HashMap<String, cranelift_module::DataId>,
    externs: &ExternFuncs,
    exit_status_var: Variable,
) -> cranelift_codegen::ir::Value {
    let l = lower_test_expr(
        left,
        builder,
        module,
        vars,
        literals,
        externs,
        exit_status_var,
    );
    let rhs_block = builder.create_block();
    let merge_block = builder.create_block();
    let result = builder.append_block_param(merge_block, I64);
    // A false left operand decides `&&` (0); a true one decides `||` (1).
    let decided = [BlockArg::Value(
        builder.ins().iconst(I64, i64::from(!is_and)),
    )];
    if is_and {
        builder.ins().brif(l, rhs_block, &[], merge_block, &decided);
    } else {
        builder.ins().brif(l, merge_block, &decided, rhs_block, &[]);
    }
    builder.switch_to_block(rhs_block);
    builder.seal_block(rhs_block);
    let r = lower_test_expr(
        right,
        builder,
        module,
        vars,
        literals,
        externs,
        exit_status_var,
    );
    builder.ins().jump(merge_block, &[BlockArg::Value(r)]);
    builder.switch_to_block(merge_block);
    builder.seal_block(merge_block);
    result
}

#[allow(clippy::too_many_arguments)]
fn lower_test_unary(
    op: &str,
    operand: &SsaValue,
    builder: &mut FunctionBuilder,
    module: &mut ObjectModule,
    vars: &HashMap<String, VarSlot>,
    literals: &HashMap<String, cranelift_module::DataId>,
    externs: &ExternFuncs,
    exit_status_var: Variable,
) -> cranelift_codegen::ir::Value {
    let (ptr, len) = lower_value(
        operand,
        builder,
        module,
        vars,
        literals,
        externs,
        exit_status_var,
    );
    match op {
        // Implicit -n (bare word in [[ ]]) shares the -n path.
        "-n" | "?" => emit_len_cmp(builder, len, IntCC::SignedGreaterThan),
        "-z" => emit_len_cmp(builder, len, IntCC::Equal),
        // DD#93 Part C: content-shape tests — each is one runtime validator
        // with the same (ptr, len) -> 0/1 shape, so a further class (`a?`,
        // `d?`, …) is one arm here plus one extern.
        "i?" => emit_shape_test(builder, module, externs.is_int, ptr, len),
        "p?" => emit_shape_test(builder, module, externs.is_print, ptr, len),
        "g?" => emit_shape_test(builder, module, externs.is_graph, ptr, len),
        "cpath?" => emit_shape_test(builder, module, externs.is_cpath, ptr, len),
        "0?" => emit_shape_test(builder, module, externs.has_nul, ptr, len),
        "r?" => emit_shape_test(builder, module, externs.is_regex, ptr, len),
        // INVARIANT: the parser's is_unary_test_op gates which operators reach
        // here; each one it accepts is either handled above or is a file test
        // below, except -v/-o/-R/-t which validate rejects
        // (SB5028, unsupported_unary_test_hint). A None here means a
        // parser/codegen drift, not user input.
        other => {
            let code = file_test_op_code(other)
                .unwrap_or_else(|| panic!("ICE: unimplemented unary test operator: {}", other));
            emit_file_test(builder, module, externs, ptr, len, code)
        }
    }
}

/// DD#93 Part C: call a runtime content-shape validator, `(ptr, len) -> 0/1`.
fn emit_shape_test(
    builder: &mut FunctionBuilder,
    module: &mut ObjectModule,
    func: cranelift_module::FuncId,
    ptr: cranelift_codegen::ir::Value,
    len: cranelift_codegen::ir::Value,
) -> cranelift_codegen::ir::Value {
    let func_ref = module.declare_func_in_func(func, builder.func);
    let call = builder.ins().call(func_ref, &[ptr, len]);
    builder.inst_results(call)[0]
}

/// 1 if `len <cc> 0`, else 0. Used for -n, -z, and implicit-? bare-word.
fn emit_len_cmp(
    builder: &mut FunctionBuilder,
    len: cranelift_codegen::ir::Value,
    cc: IntCC,
) -> cranelift_codegen::ir::Value {
    let zero = builder.ins().iconst(I64, 0);
    let cmp = builder.ins().icmp(cc, len, zero);
    builder.ins().uextend(I64, cmp)
}

/// stat(2)-style file test ops → opaque opcode passed to runtime
/// `sash_file_test(ptr, len, op_code)`. Returns None for non-file-test ops.
///
/// Shared with `emit_c::lower_test_unary` so the native and C backends ask
/// the runtime the same question with the same opcode. A second copy of this
/// table is how the two backends silently drift apart.
pub(crate) fn file_test_op_code(op: &str) -> Option<i64> {
    Some(match op {
        "-e" | "-a" => 0, // -a is same as -e
        "-f" => 1,
        "-d" => 2,
        "-r" => 3,
        "-w" => 4,
        "-x" => 5,
        "-s" => 6,
        "-L" | "-h" => 7, // -h is same as -L
        "-c" => 8,
        "-p" => 9,
        "-k" => 10,
        "-b" => 11,
        "-g" => 12,
        "-u" => 13,
        "-G" => 14,
        "-O" => 15,
        "-S" => 16,
        "-N" => 17,
        _ => return None,
    })
}

fn emit_file_test(
    builder: &mut FunctionBuilder,
    module: &mut ObjectModule,
    externs: &ExternFuncs,
    ptr: cranelift_codegen::ir::Value,
    len: cranelift_codegen::ir::Value,
    op_code: i64,
) -> cranelift_codegen::ir::Value {
    let op_val = builder.ins().iconst(I64, op_code);
    let ft_ref = module.declare_func_in_func(externs.file_test, builder.func);
    let call = builder.ins().call(ft_ref, &[ptr, len, op_val]);
    builder.inst_results(call)[0]
}

/// Lower a Binary test's operands to `(l_ptr, l_len, r_ptr, r_len)`.
/// DD#62: operands are pre-lowered `SsaValue`s (the right side may be a
/// literal regex/glob `Pattern`). All comparisons consume `(ptr, len)`.
#[allow(clippy::too_many_arguments)]
fn lower_pair(
    left: &SsaValue,
    right: &SsaTestRhs,
    builder: &mut FunctionBuilder,
    module: &mut ObjectModule,
    vars: &HashMap<String, VarSlot>,
    literals: &HashMap<String, cranelift_module::DataId>,
    externs: &ExternFuncs,
    exit_status_var: Variable,
) -> (
    cranelift_codegen::ir::Value,
    cranelift_codegen::ir::Value,
    cranelift_codegen::ir::Value,
    cranelift_codegen::ir::Value,
) {
    let (l_ptr, l_len) = lower_value(
        left,
        builder,
        module,
        vars,
        literals,
        externs,
        exit_status_var,
    );
    let (r_ptr, r_len) = match right {
        SsaTestRhs::Value(v) => {
            lower_value(v, builder, module, vars, literals, externs, exit_status_var)
        }
        SsaTestRhs::Pattern(p) => lower_literal_value(p, builder, module, literals),
    };
    (l_ptr, l_len, r_ptr, r_len)
}

#[allow(clippy::too_many_arguments)]
fn lower_test_binary(
    left: &SsaValue,
    op: &str,
    right: &SsaTestRhs,
    builder: &mut FunctionBuilder,
    module: &mut ObjectModule,
    vars: &HashMap<String, VarSlot>,
    literals: &HashMap<String, cranelift_module::DataId>,
    externs: &ExternFuncs,
    exit_status_var: Variable,
) -> cranelift_codegen::ir::Value {
    let (l_ptr, l_len, r_ptr, r_len) = lower_pair(
        left,
        right,
        builder,
        module,
        vars,
        literals,
        externs,
        exit_status_var,
    );
    match op {
        // DD#62: `==`/`=` are exact string equality — no glob. Pattern
        // matching is via `=~`.
        "=" | "==" => emit_string_eq(builder, l_ptr, l_len, r_ptr, r_len),
        // DD#62: `!=` is exact string inequality — no glob.
        "!=" => {
            let matched = emit_string_eq(builder, l_ptr, l_len, r_ptr, r_len);
            let one = builder.ins().iconst(I64, 1);
            builder.ins().isub(one, matched)
        }
        // DD#62: `=~` RHS is always a regex — quoting is grouping, not
        // literalization.
        "=~" => {
            let regex_ref = module.declare_func_in_func(externs.regex_match, builder.func);
            let call = builder.ins().call(regex_ref, &[l_ptr, l_len, r_ptr, r_len]);
            builder.inst_results(call)[0]
        }
        ">" | "<" => {
            let strcmp_ref = module.declare_func_in_func(externs.strcmp, builder.func);
            let call = builder
                .ins()
                .call(strcmp_ref, &[l_ptr, l_len, r_ptr, r_len]);
            let cmp_result = builder.inst_results(call)[0];
            let zero = builder.ins().iconst(I64, 0);
            let cc = if op == ">" {
                IntCC::SignedGreaterThan
            } else {
                IntCC::SignedLessThan
            };
            let cmp = builder.ins().icmp(cc, cmp_result, zero);
            builder.ins().uextend(I64, cmp)
        }
        "-nt" => {
            let fn_ref = module.declare_func_in_func(externs.file_newer, builder.func);
            let call = builder.ins().call(fn_ref, &[l_ptr, l_len, r_ptr, r_len]);
            builder.inst_results(call)[0]
        }
        "-ot" => {
            // Swap args: file2 -nt file1.
            let fn_ref = module.declare_func_in_func(externs.file_newer, builder.func);
            let call = builder.ins().call(fn_ref, &[r_ptr, r_len, l_ptr, l_len]);
            builder.inst_results(call)[0]
        }
        "-ef" => {
            let fn_ref = module.declare_func_in_func(externs.file_same_dev, builder.func);
            let call = builder.ins().call(fn_ref, &[l_ptr, l_len, r_ptr, r_len]);
            builder.inst_results(call)[0]
        }
        // `=~`/`==`/`!=`/`<`/`>`/file ops are handled above. Numeric
        // ops (`-eq`/`-lt`/…) never reach codegen: user-written ones are
        // rejected by SB5019, and synthesized loop bounds use the `(( ))`
        // arith path (transform/pipelines.rs::emit_for_bound), not tests.
        other => panic!("ICE: unimplemented test operator: {}", other),
    }
}

#[cfg(test)]
mod invariant_tests {
    use super::*;
    use crate::codegen::entry::{compile_ssa, Embedded};
    use crate::ssa::{SsaInst, SsaProgram, TestOrigin};

    fn assert_test_ice(test: SsaTest, expected: &str) {
        let mut ssa = SsaProgram::new();
        let entry = ssa.new_block("entry");
        ssa.block_mut(entry)
            .insts
            .push(SsaInst::Test(test, TestOrigin::Plain));
        let payload = std::panic::catch_unwind(|| {
            compile_ssa(
                &ssa,
                Embedded {
                    source: "",
                    ir: "",
                    manifest: "",
                },
                false,
                crate::native::Target::host().unwrap().isa().unwrap(),
            )
        })
        .expect_err("an unsupported SSA test must not compile");
        let message = payload
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| payload.downcast_ref::<&str>().copied())
            .expect("the invariant reports its claim");
        assert_eq!(message, expected);
    }

    #[test]
    fn unsupported_unary_operators_are_backend_invariant_violations() {
        for op in ["-v", "-o", "-R", "-t", "unknown"] {
            assert_test_ice(
                SsaTest::Unary {
                    op: op.into(),
                    operand: SsaValue::Literal("operand".into()),
                },
                &format!("ICE: unimplemented unary test operator: {op}"),
            );
        }
    }

    #[test]
    fn unsupported_binary_operators_are_backend_invariant_violations() {
        for op in ["-eq", "-ne", "-lt", "-le", "-gt", "-ge", "unknown"] {
            assert_test_ice(
                SsaTest::Binary {
                    left: SsaValue::Literal("1".into()),
                    op: op.into(),
                    right: SsaTestRhs::Value(SsaValue::Literal("2".into())),
                },
                &format!("ICE: unimplemented test operator: {op}"),
            );
        }
    }
}
