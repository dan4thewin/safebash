//! Entry points for IR → SSA transformation.

use super::statements::lower_stmts;
use crate::ir::*;
use crate::ssa::*;
use std::collections::HashSet;

/// Transform an IR Program into SSA form with type information. `names`
/// gives the authored binding spellings, which runtime messages name (a
/// message-less `:?` reports the variable).
#[allow(clippy::too_many_arguments)]
pub(crate) fn ir_to_ssa_typed(
    program: &Program,
    types: &crate::type_check::CheckedTypes,
    bindings: &crate::bindings::BindingFacts,
    functions: &std::rc::Rc<crate::function_facts::FunctionFacts>,
    globals: &HashSet<String>,
    source_fds: &[i64],
    commands: &std::rc::Rc<crate::resolve::ResolvedCommands>,
    names: &crate::bindings::SourceNames,
) -> (SsaProgram, Vec<String>) {
    let mut ssa = SsaProgram::new();
    ssa.binding_facts = bindings.clone();
    ssa.globals = source_globals(globals, types);
    ssa.user_fds = source_fds.to_vec();
    ssa.source_bindings = types.vars.keys().cloned().collect();
    let params = parameter_names(program);
    ssa.source_bindings.extend(params.iter().cloned());
    ssa.immutable_bindings.extend(
        ssa.binding_facts
            .consts
            .keys()
            .chain(ssa.binding_facts.scratch.sites.keys())
            .cloned()
            .chain(params),
    );
    let mut state = VersionState::with_types(types.vars.clone());
    state.function_facts = std::rc::Rc::clone(functions);
    state.commands = std::rc::Rc::clone(commands);
    state.attempt_calls =
        super::AttemptSites::with_classes(program, functions.classes.clone()).calls;
    state.scratch = bindings.scratch.clone();
    state.source_names = names.clone();
    state.checked_collections = types.collections.clone();
    seed_global_collections(program, &ssa, &mut state);
    reserve_source_names(program, &mut state.reserved_names);

    register_functions(program, &mut state);

    let entry = ssa.new_block("entry");
    ssa.entry = entry;

    let exit = lower_stmts(&program.statements, &mut ssa, &mut state, entry);
    ssa.block_mut(exit).terminator = Terminator::Return;

    for (kind, body) in program.handlers() {
        lower_handler(kind, body, &mut ssa, &mut state);
    }
    super::reader_cleanup::install(&mut ssa, &state.reader_regions);
    ssa.assert_children_disjoint();

    // Copy exiting signals to program for codegen check point insertion
    ssa.exiting_signals = state.exiting_signals.clone();
    ssa.install_signal_checkpoints();
    mark_unchecked_in_conditions(&mut ssa);
    super::attempts::install(&mut ssa);
    ssa.assert_children_disjoint();
    state.flush_expr_diagnostics();
    ssa.taint_predecessors = std::mem::take(&mut state.taint_predecessors);
    ssa.resolutions = std::mem::take(&mut state.resolutions);
    ssa.capture_results = state.capture_results.into_inner();

    // Exact-dedup diagnostics, preserving first-seen order. A function body is
    // lowered both as a standalone template (lower_function_stmt) and at each
    // inline site, so a body-level diagnostic (e.g. the SB5037 recursion
    // reject) is naturally produced more than once for the same cause.
    let mut seen = std::collections::HashSet::new();
    let diags: Vec<String> = state
        .diagnostics
        .iter()
        .filter(|d| seen.insert((*d).clone()))
        .cloned()
        .collect();
    (ssa, diags)
}

/// Every global the checker typed as a collection has a table for the whole
/// program (`source_globals`), so lowering knows its kind before any fill. Only
/// the declarations introduce one up front (DD#97): the checker's provisional
/// bare-literal types do not (SB5055), and a fill introduces its target where
/// it is lowered.
fn seed_global_collections(program: &Program, ssa: &SsaProgram, state: &mut VersionState) {
    for (name, &map) in state
        .checked_collections
        .iter()
        .filter(|(name, _)| ssa.globals.contains_key(*name))
    {
        state.collections.insert(name.clone());
        if map {
            state.assoc_arrays.insert(name.clone());
        }
    }
    let mut declared = std::collections::HashMap::new();
    for body in program.bodies() {
        crate::type_check::collect_collection_kinds(body, &mut declared);
    }
    state.introduced_collections.extend(
        declared
            .into_keys()
            .filter(|name| ssa.globals.contains_key(name)),
    );
}

fn source_globals(
    globals: &HashSet<String>,
    types: &crate::type_check::CheckedTypes,
) -> std::collections::BTreeMap<String, GlobalType> {
    globals
        .iter()
        .map(|name| {
            let var_type = types
                .vars
                .get(name)
                .expect("every source global has a checked type");
            let kind = match (types.collections.contains_key(name), var_type) {
                (true, _) => GlobalType::Table,
                (false, VarType::Int) => GlobalType::Int,
                (false, VarType::String) => GlobalType::String,
            };
            (name.clone(), kind)
        })
        .collect()
}

/// DD#141 rule 8: every named parameter is an immutable source binding, even
/// one that no call types (rule 5), whose body was checked as a string.
fn parameter_names(program: &Program) -> Vec<String> {
    program
        .function_defs()
        .flat_map(|f| f.params.iter().map(|p| p.name.clone()))
        .collect()
}

fn reserve_source_names(program: &Program, names: &mut HashSet<String>) {
    for body in program.bodies() {
        walk_stmt_tree(body, &mut |stmt| reserve_stmt_names(stmt, names));
    }
}

/// Total over statement metadata; do not add a wildcard.
/// The shared walkers reach functions and captures.
fn reserve_stmt_names(stmt: &Statement, names: &mut HashSet<String>) {
    match &stmt.kind {
        StmtKind::Assignment(a) => {
            names.insert(a.name.clone());
        }
        StmtKind::Declaration(d) => {
            names.extend(d.assignments.iter().map(|a| a.name.clone()));
        }
        StmtKind::For(f) => {
            names.insert(f.variable.clone());
        }
        StmtKind::Command(c) => {
            names.extend(crate::validate::attest_convert_target(c).map(str::to_owned));
        }
        // DD#141: a parameter no call types has no checked type to reserve it.
        StmtKind::Function(f) => {
            names.extend(f.params.iter().map(|p| p.name.clone()));
        }
        StmtKind::Pipeline(_)
        | StmtKind::If(_)
        | StmtKind::While(_)
        | StmtKind::CFor(_)
        | StmtKind::Case(_)
        | StmtKind::Redirected(_)
        | StmtKind::List(_)
        | StmtKind::Group(_)
        | StmtKind::Suppressed(_)
        | StmtKind::Negated(_)
        | StmtKind::ArithTest(_)
        | StmtKind::ReturnProducer(_) => {}
    }
    reserve_literal_operands(stmt, names);
}

/// Literal operands cover command binders without duplicating their argument grammar.
fn reserve_literal_operands(stmt: &Statement, names: &mut HashSet<String>) {
    walk_own_exprs(stmt, &mut |expr| {
        if let ExprKind::Literal(name) | ExprKind::SingleQuoted(name) = &expr.kind {
            names.insert(name.clone());
        }
    });
}

/// Pre-register names and integer returns for forward references.
/// Result and signature analyses are retained separately in `function_facts`.
/// Real calls keep the existing definition-in-force availability.
fn register_functions(program: &Program, state: &mut VersionState) {
    for f in program.function_defs() {
        state.known_functions.insert(f.name.clone());
        if f.return_type == VarType::Int {
            state.function_int_typed.insert(f.name.clone());
        }
    }
}

fn lower_handler(
    kind: HandlerKind,
    body: &[Statement],
    ssa: &mut SsaProgram,
    state: &mut VersionState,
) {
    let saved = state.snapshot();
    let inputs = ssa
        .globals
        .keys()
        .map(|name| (name.clone(), state.define_input(name)))
        .collect();
    let block = ssa.new_block(kind.name());
    let end = lower_stmts(body, ssa, state, block);
    ssa.block_mut(end).terminator = Terminator::Return;
    ssa.handlers.insert(kind, HandlerEntry { block, inputs });
    state.restore(&saved);
}

/// DD#55: the instruction whose status a Branch or Loop terminator reads is in
/// condition position, so a nonzero status there is the else / loop-exit path
/// and must not abort. See [`uncheck_last_condition_inst`].
fn mark_unchecked_in_conditions(ssa: &mut SsaProgram) {
    for block in ssa.blocks.values_mut() {
        // `if`/`&&`/`||` conditions end in a Branch; `while`/`until` conditions
        // end in a Loop. In both, the last command is in condition position and
        // must not abort on a nonzero exit (it is the loop-exit / else path).
        if matches!(
            block.terminator,
            Terminator::Branch { .. } | Terminator::Loop { .. }
        ) {
            uncheck_last_condition_inst(&mut block.insts);
        }
    }
}

/// Clear the abort on the instruction in condition position, as
/// [`crate::ssa::condition_operand_index`] defines it — the definition both
/// backends use for the redirect guard, so the two cannot pick different
/// instructions. A command or pipeline aborts on its status; a read aborts
/// only on its attached redirect's failed open (DD#130). A `[[ … ]]`, a
/// `match`, `attest … in` and `$?` never abort, and a redirect scope recorded
/// condition position on itself when it was built: those leave nothing to
/// clear, and they end the search — the command before them is not in
/// condition position and keeps its abort.
pub(super) fn uncheck_last_condition_inst(insts: &mut [SsaInst]) {
    let Some(idx) = crate::ssa::condition_operand_index(insts) else {
        return;
    };
    if let SsaInst::Command { checked, .. }
    | SsaInst::GlobFill { checked, .. }
    | SsaInst::Pipeline { checked, .. }
    | SsaInst::PipelineFinish { checked, .. }
    | SsaInst::ReadLine { checked, .. }
    | SsaInst::ReadArray { checked, .. } = &mut insts[idx]
    {
        *checked = false;
    }
}

#[cfg(test)]
mod invariant_tests {
    use super::*;
    use crate::function_facts::{Arity, ArityDefect, ExitSummary, FunctionFacts};
    use crate::type_check::{CheckedTypes, CollectionType};

    fn checked_source(
        source: &str,
    ) -> (
        Program,
        CheckedTypes,
        std::rc::Rc<crate::resolve::ResolvedCommands>,
    ) {
        let (mut program, diagnostics) = crate::capture::parse_converted(source).unwrap();
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let (commands, diagnostics) = crate::resolve::resolve_commands(&mut program);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let (program, _) = crate::bindings::resolve(&program, source);
        let types = crate::type_check::type_check(&program).unwrap();
        (program, types, std::rc::Rc::new(commands))
    }

    fn lower_with_facts(change: impl FnOnce(&mut FunctionFacts)) -> Vec<String> {
        let (program, types, commands) = checked_source("fn take { echo \"$1\" }\ntake word\n");
        let mut functions = FunctionFacts::new(&program);
        // Contradict the AST to distinguish retained facts from re-analysis.
        change(&mut functions);
        ir_to_ssa_typed(
            &program,
            &types,
            &crate::bindings::BindingFacts::default(),
            &std::rc::Rc::new(functions),
            &crate::bindings::global_names(&program),
            &program_referenced_fds(&program),
            &commands,
            &crate::bindings::SourceNames::default(),
        )
        .1
    }

    #[test]
    fn lowering_uses_retained_scalar_signature_and_defects() {
        let diagnostics = lower_with_facts(|functions| {
            let signature = functions.scalars.get_mut("take").unwrap();
            signature.arity = Arity::Fixed { min: 2, max: 2 };
            signature.defects.push(ArityDefect::Hole(7));
        });
        for code in ["[SB5042]", "[SB5044]"] {
            assert!(
                diagnostics.iter().any(|d| d.contains(code)),
                "{diagnostics:?}"
            );
        }
    }

    #[test]
    fn named_return_checks_use_retained_exit_summaries() {
        let diagnostics = lower_with_facts(|functions| {
            functions.exits.insert("take".into(), ExitSummary::Status);
        });
        for code in ["[SB4037]", "[SB4016]"] {
            assert!(
                diagnostics.iter().any(|d| d.contains(code)),
                "{diagnostics:?}"
            );
        }
    }

    #[test]
    fn checked_collection_signatures_survive_lowering() {
        let (program, types, commands) = checked_source(
            r#"
fn sink { echo "$(len A) $(len B) $(len C) $(len D) $(len E)" }
fn relay { sink =A =B =C =D =E }
fn start {
    int array numbers
    array words
    int map counts
    map names
    array extra
    relay =numbers =words =counts =names =extra
}
start
"#,
        );
        let functions = std::rc::Rc::new(FunctionFacts::new(&program));
        let (_, diagnostics) = ir_to_ssa_typed(
            &program,
            &types,
            &crate::bindings::BindingFacts::default(),
            &functions,
            &crate::bindings::global_names(&program),
            &program_referenced_fds(&program),
            &commands,
            &crate::bindings::SourceNames::default(),
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let slots = [
            (false, VarType::Int),
            (false, VarType::String),
            (true, VarType::Int),
            (true, VarType::String),
            (false, VarType::String),
        ]
        .map(|(is_map, element)| Some(CollectionType { is_map, element }));
        for name in ["sink", "relay"] {
            let signature = &types.slot_signatures[name];
            assert_eq!(signature.arity, 5);
            assert_eq!(signature.slots, slots, "{name}");
        }
    }

    #[test]
    fn checked_collection_signatures_preserve_unknowns() {
        let (_, types, _) = checked_source(
            r#"
fn sink { echo "$(len A)" }
fn dormant { sink =A }
fn zero { : }
zero
"#,
        );
        assert!(!types.slot_signatures.contains_key("dormant"));
        let forwarded = &types.slot_signatures["sink"];
        assert_eq!(forwarded.arity, 1);
        assert_eq!(forwarded.slots, [None; MAX_COLLECTION_SLOTS]);
        let zero = &types.slot_signatures["zero"];
        assert_eq!(zero.arity, 0);
        assert_eq!(zero.slots, [None; MAX_COLLECTION_SLOTS]);
    }
}
