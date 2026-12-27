//! Code generation: SSA → Cranelift → native object.
//!
//! String representation (Decision #12):
//!   Strings are (ptr, len) where ptr points to len+1 bytes with
//!   ptr[len] == 0. Null terminator always present.
//!
//! Control flow:
//!   SSA blocks map directly to Cranelift blocks.
//!   Branch/Loop terminators become conditional branches.
//!   Test expressions ([[ ]]) compile to inline string comparisons.

use std::collections::HashMap;

use cranelift_codegen::ir::types::I64;
use cranelift_codegen::ir::{Function, InstBuilder, Signature, UserFuncName};
use cranelift_codegen::isa::{CallConv, OwnedTargetIsa};
use cranelift_codegen::verifier::verify_function;
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{default_libcall_names, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};

use crate::ssa::*;

use super::types::InstCtx;

/// Compile an already-built SSA program to a native object file.
///
/// TRUST: this is the only path from SSA to object code, and it is
/// deliberately **not** a path from *source* to object code. It takes the
/// SSA and verbatim artifacts the caller already prepared after validation.
/// There is no second front-end or serialization run that could disagree
/// with the checked capture.
///
/// It used to take `&str` and re-parse, re-type-check and re-transform from
/// scratch — a third full front-end pass per compile, whose result codegen
/// then used while the taint gate had run on a *different* SSA object built
/// from the same source. Nothing forced the two to agree. Its doc comment
/// claimed "the ONLY entry point from validated source to object code" while
/// accepting raw source and calling no validator; the caller enforced that,
/// and a `pub` fn asserting a property it does not check is how the old
/// fail-open test harness looked defensible (journal 348).
///
/// The `catch_unwind` wrapper turns an ICE in codegen into a clean error
/// rather than a stacktrace — codegen should never panic on validated input,
/// so this is now the only way this function can fail.
pub fn compile_to_object(
    ssa: &crate::ssa::SsaProgram,
    embedded: Embedded<'_>,
    isa: OwnedTargetIsa,
) -> Result<Vec<u8>, Vec<String>> {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        compile_ssa(ssa, embedded, isa)
    }));
    match result {
        Ok(obj) => Ok(obj),
        Err(payload) => Err(vec![panic_payload_message(payload)]),
    }
}

/// Decode a `catch_unwind` panic payload into a clean error message.
fn panic_payload_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else if let Some(s) = payload.downcast_ref::<&str>() {
        s.to_string()
    } else {
        "internal compiler error in codegen".to_string()
    }
}

/// The verbatim artifacts a native compile embeds as ELF sections: the
/// source (DD#45) and the manifest (DD#109). Every native compile supplies
/// both, including empty bodies. Binaries do not embed the IR; `--emit-ir`
/// renders it from the source on demand (DD#109).
pub struct Embedded<'a> {
    pub source: &'a str,
    pub manifest: &'a str,
}

/// The section naming, one per line, the artifacts a binary embeds.
/// The linker drops a zero-length section, so an empty source or manifest is
/// absent; the index is what tells extraction that it is empty, not missing.
pub(crate) const ARTIFACT_INDEX: &str = ".sash_artifacts";

pub fn compile_ssa(program: &SsaProgram, embedded: Embedded, isa: OwnedTargetIsa) -> Vec<u8> {
    let obj_builder =
        ObjectBuilder::new(isa, "sash_program", default_libcall_names()).expect("ObjectBuilder");
    let mut module = ObjectModule::new(obj_builder);

    super::setup::define_heap_size(&mut module);
    let externs = super::setup::declare_runtime_functions(&mut module);
    let (literals, space_id, nl_id) = super::setup::intern_literals(&mut module, program);
    let globals = super::setup::define_globals(&mut module, program, literals[""]);
    let mut shared = ProgramEmission {
        program,
        literals,
        globals,
        externs,
        space_id,
        nl_id,
    };
    compile_body(&mut module, &mut shared, None);
    for &kind in program.handlers.keys() {
        compile_body(&mut module, &mut shared, Some(kind));
    }

    let mut product = module.finish();
    embed_artifacts(&mut product, &embedded);
    product.emit().expect("emit object")
}

struct ProgramEmission<'a> {
    program: &'a SsaProgram,
    literals: HashMap<String, cranelift_module::DataId>,
    globals: std::collections::BTreeMap<String, cranelift_module::DataId>,
    externs: super::types::ExternFuncs,
    space_id: cranelift_module::DataId,
    nl_id: cranelift_module::DataId,
}

fn compile_body(
    module: &mut ObjectModule,
    shared: &mut ProgramEmission,
    kind: Option<crate::ir::HandlerKind>,
) {
    let program = shared.program;
    let mut signature = Signature::new(CallConv::SystemV);
    let (name, entry, linkage) = match kind {
        Some(kind) => {
            signature
                .params
                .push(cranelift_codegen::ir::AbiParam::new(I64));
            (
                format!("__sash_{}", kind.name()),
                program.handlers[&kind].block,
                Linkage::Local,
            )
        }
        None => ("main".to_string(), program.entry, Linkage::Export),
    };
    let function = module
        .declare_function(&name, linkage, &signature)
        .expect("declare generated body");
    let reachable = program.reachable_from(&[entry]);
    let mut func =
        Function::with_name_signature(UserFuncName::user(0, function.as_u32()), signature);
    let mut fbc = FunctionBuilderContext::new();
    {
        let mut builder = FunctionBuilder::new(&mut func, &mut fbc);
        let fs = super::setup::allocate_variables(
            &mut builder,
            module,
            program,
            entry,
            &reachable,
            &shared.globals,
        );
        let cl_blocks = fs.cl_blocks;
        let mut vars = fs.vars;
        let test_result_var = fs.test_result_var;
        let exit_status_var = fs.exit_status_var;
        let readers = fs.readers;
        let capture_slots = fs.capture_slots;
        let redirect_slots = fs.redirect_slots;
        if kind.is_some() {
            let status = builder.block_params(cl_blocks[&entry])[0];
            builder.def_var(exit_status_var, status);
        }
        super::setup::reserve_user_fds(&program.user_fds, &mut builder, module, &shared.externs);
        super::setup::init_undeclared_redirect_vars(
            &mut builder,
            module,
            program,
            &mut vars,
            &mut shared.literals,
        );
        emit_all_blocks(EmitCtx {
            builder: &mut builder,
            module,
            program,
            reachable: &reachable,
            cl_blocks: &cl_blocks,
            vars: &mut vars,
            literals: &shared.literals,
            externs: &shared.externs,
            test_result_var,
            exit_status_var,
            readers: &readers,
            capture_slots: &capture_slots,
            redirect_slots: &redirect_slots,
            entry,
            handler: kind.is_some(),
            space_id: shared.space_id,
            nl_id: shared.nl_id,
        });

        builder.seal_all_blocks();
        builder.finalize();
    }

    verify_function(&func, module.isa()).expect("verify function");

    let mut ctx = cranelift_codegen::Context::for_function(func);
    module
        .define_function(function, &mut ctx)
        .expect("define function");
    if let Some(kind) = kind {
        define_handler_callback(module, kind, function);
    }
}

fn define_handler_callback(
    module: &mut ObjectModule,
    kind: crate::ir::HandlerKind,
    function: cranelift_module::FuncId,
) {
    let id = module
        .declare_data(kind.callback_symbol(), Linkage::Export, false, false)
        .expect("declare handler callback");
    let mut data = cranelift_module::DataDescription::new();
    let width = module.target_config().pointer_bytes();
    data.define(vec![0; width as usize].into_boxed_slice());
    data.set_align(width as u64);
    let reference = module.declare_func_in_data(function, &mut data);
    data.write_function_addr(0, reference);
    module
        .define_data(id, &data)
        .expect("define handler callback");
}

/// All the threading compile_ssa needs to hand to per-block / per-
/// terminator emit helpers. Bundled to keep the call sites readable
/// and to make the helpers' signatures bounded.
struct EmitCtx<'a, 'b> {
    builder: &'a mut FunctionBuilder<'b>,
    module: &'a mut ObjectModule,
    program: &'a SsaProgram,
    reachable: &'a std::collections::HashSet<BlockId>,
    cl_blocks: &'a HashMap<BlockId, cranelift_codegen::ir::Block>,
    vars: &'a mut HashMap<String, super::types::VarSlot>,
    literals: &'a HashMap<String, cranelift_module::DataId>,
    externs: &'a super::types::ExternFuncs,
    test_result_var: cranelift_frontend::Variable,
    exit_status_var: cranelift_frontend::Variable,
    readers: &'a std::collections::BTreeMap<u32, super::types::ReaderSlot>,
    capture_slots: &'a [(cranelift_frontend::Variable, cranelift_frontend::Variable)],
    redirect_slots: &'a [Vec<cranelift_frontend::Variable>],
    entry: BlockId,
    handler: bool,
    space_id: cranelift_module::DataId,
    nl_id: cranelift_module::DataId,
}

/// Caught/uncaught $? model: these labels mark the exit/merge
/// blocks of constructs that CATCH inner statuses (if, while, for,
/// case). At the start of these blocks, codegen resets
/// `exit_status_var` to 0 so caught statuses do not leak to any
/// uncaught sink (program exit). See `notes/tasks/bug-while-loop-exit-code.md`.
fn is_catching_construct_exit(label: &str) -> bool {
    matches!(
        label,
        "if.merge"
            | "if_attest.merge"
            | "while.exit"
            | "for.exit"
            | "for_cmd.exit"
            | "for_arr.exit"
            | "for_at.exit"
            | "dispatch.merge"
    )
}

fn emit_all_blocks(mut ctx: EmitCtx) {
    let block_ids: Vec<BlockId> = ctx.program.blocks.keys().copied().collect();
    for &ssa_id in &block_ids {
        let Some(ssa_block) = block_to_emit(&ctx, ssa_id) else {
            continue;
        };
        emit_block(&mut ctx, ssa_block);
    }
}

fn emit_block(ctx: &mut EmitCtx, block: &BasicBlock) {
    if block.id != ctx.entry {
        ctx.builder.switch_to_block(ctx.cl_blocks[&block.id]);
    }
    emit_block_entry_hooks(ctx, &block.label);
    if !emit_block_insts(ctx, block) {
        emit_terminator(ctx, block);
    }
}

/// Unbound function templates have no incoming edge. A reachable one is a
/// lowering regression, not a block that can safely be left unfilled.
fn block_to_emit<'a, 'b>(ctx: &EmitCtx<'a, 'b>, ssa_id: BlockId) -> Option<&'a BasicBlock> {
    if !ctx.reachable.contains(&ssa_id) {
        return None;
    }
    let block = ctx.program.block(ssa_id);
    if block.label.starts_with("fn_") {
        panic!(
            "ICE: unbound function template {} is reachable",
            block.label
        );
    }
    Some(block)
}

/// Per-block entry hooks: actions that must run at the *start* of
/// a Cranelift block (before any SSA instruction) selected by the
/// block's SSA label.
fn emit_block_entry_hooks(ctx: &mut EmitCtx, label: &str) {
    // Caught/uncaught $? model: if/while/for/case CATCH the
    // statuses they contain. On exit from a catching construct,
    // the rc register is reset to 0 so the construct's internal
    // statuses cannot leak to any uncaught sink (program exit).
    // SB5012 already prevents user code from reading $? after
    // these constructs; this is the runtime counterpart.
    if is_catching_construct_exit(label) {
        let zero = ctx.builder.ins().iconst(I64, 0);
        ctx.builder.def_var(ctx.exit_status_var, zero);
    }
    // Phi nodes are no-ops in Cranelift codegen: all SSA versions
    // of the same bash variable share the same Cranelift Variable,
    // so Cranelift's SSA builder handles the merge automatically.
}

/// Emit all instructions in a block; return true if any instruction
/// terminated the block early (e.g. `exit`).
fn emit_block_insts(ctx: &mut EmitCtx, ssa_block: &BasicBlock) -> bool {
    // DD#55: the instruction in condition position has its redirect open(2)
    // failure caught by if/||/while, not aborted; DD#130's other handled
    // contexts reach the guard as a clear `checked` instead.
    // `ssa::condition_inst_index` is shared with emit_c so the two backends
    // cannot disagree about which instruction that is.
    let cond_idx = crate::ssa::condition_inst_index(ssa_block);
    for (idx, inst) in ssa_block
        .insts
        .iter()
        .enumerate()
        .filter(|(_, inst)| !matches!(inst, SsaInst::SourceOrigin(..)))
    {
        let in_condition = cond_idx == Some(idx);
        if inst.emit(
            ctx.builder,
            ctx.module,
            &mut InstCtx {
                vars: ctx.vars,
                literals: ctx.literals,
                externs: ctx.externs,
                space_id: ctx.space_id,
                nl_id: ctx.nl_id,
                test_result_var: ctx.test_result_var,
                exit_status_var: ctx.exit_status_var,
                readers: ctx.readers,
                capture_slots: ctx.capture_slots,
                redirect_slots: ctx.redirect_slots,
                program: ctx.program,
                cl_blocks: ctx.cl_blocks,
                in_condition,
                recovery: ssa_block
                    .checked_failure_at(idx)
                    .map(|failed| ctx.cl_blocks[&failed]),
                signal_deferred: ssa_block.signal_deferred.contains(&idx),
            },
        ) {
            return true;
        }
    }
    false
}

fn emit_terminator(ctx: &mut EmitCtx, ssa_block: &BasicBlock) {
    match &ssa_block.terminator {
        Terminator::Return => emit_return(ctx),
        Terminator::Goto(target) => {
            let target_cl = ctx.cl_blocks[target];
            ctx.builder.ins().jump(target_cl, &[]);
        }
        Terminator::Checked {
            normal,
            failed,
            check_status,
        } => {
            emit_checked_edge(ctx, *normal, *failed, *check_status);
        }
        Terminator::Branch {
            true_block,
            false_block,
            ..
        } => emit_test_branch(ctx, *true_block, *false_block),
        Terminator::Loop {
            body_block,
            exit_block,
            ..
        } => emit_test_branch(ctx, *body_block, *exit_block),
        Terminator::Fork { parent, child } => emit_fork(ctx, *parent, *child),
        Terminator::ChildExit => {
            let status = ctx.builder.use_var(ctx.exit_status_var);
            emit_terminal_call(ctx, ctx.externs.shutdown, status);
        }
    }
}

fn emit_checked_edge(ctx: &mut EmitCtx, normal: Option<BlockId>, failed: BlockId, check: bool) {
    let failed = ctx.cl_blocks[&failed];
    let Some(normal) = normal else {
        ctx.builder.ins().jump(failed, &[]);
        return;
    };
    let normal = ctx.cl_blocks[&normal];
    if check {
        let status = ctx.builder.use_var(ctx.exit_status_var);
        ctx.builder.ins().brif(status, failed, &[], normal, &[]);
    } else {
        ctx.builder.ins().jump(normal, &[]);
    }
}

/// A `Branch` or `Loop` terminator: jump on the test result.
fn emit_test_branch(ctx: &mut EmitCtx, on_true: BlockId, on_false: BlockId) {
    let cond = ctx.builder.use_var(ctx.test_result_var);
    let true_cl = ctx.cl_blocks[&on_true];
    let false_cl = ctx.cl_blocks[&on_false];
    ctx.builder.ins().brif(cond, true_cl, &[], false_cl, &[]);
}

/// A `Fork` terminator: the child (pid 0) continues at `child`, the parent at
/// `parent`. The parent's first instruction reads the pid: it is `$!`, or a
/// negative one is the fork failure that instruction reports.
fn emit_fork(ctx: &mut EmitCtx, parent: BlockId, child: BlockId) {
    let fork = ctx
        .module
        .declare_func_in_func(ctx.externs.fork, ctx.builder.func);
    let call = ctx.builder.ins().call(fork, &[]);
    let pid = ctx.builder.inst_results(call)[0];
    ctx.builder.def_var(ctx.test_result_var, pid);
    let parent_cl = ctx.cl_blocks[&parent];
    let child_cl = ctx.cl_blocks[&child];
    ctx.builder.ins().brif(pid, parent_cl, &[], child_cl, &[]);
}

fn emit_return(ctx: &mut EmitCtx) {
    if ctx.handler {
        ctx.builder.ins().return_(&[]);
        return;
    }
    let status = ctx.builder.use_var(ctx.exit_status_var);
    emit_terminal_call(ctx, ctx.externs.finish, status);
}

fn emit_terminal_call(
    ctx: &mut EmitCtx,
    function: cranelift_module::FuncId,
    status: cranelift_codegen::ir::Value,
) {
    let exit_ref = ctx.module.declare_func_in_func(function, ctx.builder.func);
    ctx.builder.ins().call(exit_ref, &[status]);
    ctx.builder
        .ins()
        .trap(cranelift_codegen::ir::TrapCode::user(1).unwrap());
}

/// DD#45/DD#109: embed the source and the manifest as `.sash_source` /
/// `.sash_manifest` ELF sections (retrievable via `--extract`), plus the
/// [`ARTIFACT_INDEX`] naming them. Both are embedded verbatim: the
/// coercion/rewrite recorder lived in the old CST→IR lowerer and was removed
/// with tree-sitter (commit 73caecf); structural bash→sash-native rewriting
/// now lives in the separate `sash-convert` crate.
///
/// Each is unallocated `SHT_PROGBITS` holding raw text, which ELF tools read
/// as data (`readelf -p`). They were `SHT_NOTE` without note headers, which
/// `readelf -n` reported as corrupt. Either type survives
/// `ld --gc-sections --strip-debug` and GNU `strip`; `llvm-strip` removes
/// either (DD#109).
fn embed_artifacts(product: &mut cranelift_object::ObjectProduct, embedded: &Embedded) {
    let artifacts = [("source", embedded.source), ("manifest", embedded.manifest)];
    let index: String = artifacts
        .iter()
        .map(|(name, _)| format!("{name}\n"))
        .collect();
    let sections = artifacts
        .into_iter()
        .map(|(name, body)| (format!(".sash_{name}"), body))
        .chain([(ARTIFACT_INDEX.to_string(), index.as_str())]);
    for (name, body) in sections {
        let section_id =
            product
                .object
                .add_section(vec![], name.into_bytes(), object::SectionKind::Other);
        product
            .object
            .append_section_data(section_id, body.as_bytes(), 1);
    }
}

#[cfg(test)]
mod tests {
    use super::{compile_to_object, panic_payload_message, Embedded};

    // `panic_payload_message` decodes a caught codegen `catch_unwind` payload.
    // It only runs when a codegen ICE actually fires, which every guard is
    // meant to prevent — so it's covered by unit tests, not the spec suite.
    #[test]
    fn payload_string_is_recovered() {
        let p: Box<dyn std::any::Any + Send> = Box::new(String::from("boom from panic!"));
        assert_eq!(panic_payload_message(p), "boom from panic!");
    }

    #[test]
    fn payload_static_str_is_recovered() {
        let p: Box<dyn std::any::Any + Send> = Box::new("static boom");
        assert_eq!(panic_payload_message(p), "static boom");
    }

    #[test]
    fn payload_other_type_falls_back() {
        // A non-string payload (e.g. an integer) → the generic ICE message.
        let p: Box<dyn std::any::Any + Send> = Box::new(42_i32);
        assert_eq!(
            panic_payload_message(p),
            "internal compiler error in codegen"
        );
    }

    /// The three tests above assert the *decoder*; this one asserts the
    /// *wiring*. Delete the `catch_unwind` in `compile_to_object` and all three
    /// still pass, because nothing above ever calls `compile_to_object` — the
    /// ICE would simply escape as a stacktrace, which is the behaviour the
    /// wrapper exists to prevent. That makes this an orthogonal backstop rather
    /// than a second asking of the same question.
    ///
    /// The shape: an `SsaProgram` whose `entry` names a block that does not
    /// exist. `ir_to_ssa` cannot produce one — every entry comes from
    /// `new_block`, which inserts before it returns the id — so no source
    /// program reaches this and the spec suite never can.
    #[test]
    fn codegen_ice_becomes_an_error_not_a_stacktrace() {
        let embedded = Embedded {
            source: "",
            manifest: "",
        };
        let ssa = crate::ssa::SsaProgram::new();
        assert!(
            ssa.blocks.is_empty() && ssa.entry == 0,
            "entry has no block"
        );

        // Silence the default hook: the panic is expected, and its backtrace
        // on stderr would read as a test failure.
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let isa = crate::native::Target::host().unwrap().isa().unwrap();
        let result = compile_to_object(&ssa, embedded, isa);
        std::panic::set_hook(prev);

        let diags = result.expect_err("codegen must not succeed on a dangling entry");
        assert_eq!(diags.len(), 1, "one diagnostic per caught ICE: {diags:?}");
    }

    #[test]
    fn a_reachable_function_template_is_an_invariant_violation() {
        let embedded = Embedded {
            source: "",
            manifest: "",
        };
        let mut ssa = crate::ssa::SsaProgram::new();
        ssa.new_block("fn_unbound");
        let isa = crate::native::Target::host().unwrap().isa().unwrap();
        let diags = compile_to_object(&ssa, embedded, isa)
            .expect_err("an unbound function template must not be emitted or silently skipped");
        assert_eq!(
            diags,
            ["ICE: unbound function template fn_unbound is reachable"]
        );
    }
}
