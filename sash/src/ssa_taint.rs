//! SSA taint verification pass.
//!
//! SECURITY: This is the final taint gate before codegen. It operates on
//! the SSA (after all transformations) and verifies that no tainted value
//! reaches a position where it would be executed or written unsanitized.
//!
//! This is the "airbag" — a post-transform safety check that verifies
//! the CST taint analyzer didn't miss anything. If this pass finds a
//! tainted value in a sensitive position, it's an Internal Compiler Error
//! (the CST analyzer should have caught it first).
//!
//! A reviewer should verify:
//! 1. Every SsaInst that USES a value checks taint (not just the ones that define)
//! 2. The taint propagation rules match the CST analyzer's rules
//! 3. `attest` is the ONLY way to move from Tainted → Clean

use crate::bindings::SourceNames;
use crate::ssa::*;
/// tainted value reaching a use site, that's a bug in the CST analyzer.
///
/// The pass walks all SSA instructions and classifies each VarRef version
/// as tainted or clean based on how it was defined:
///   - getenv, argv, read, external cmdsub → tainted
///   - literal, user func, known-safe builtin → clean
///   - attest target → clean (attest source stays tainted)
///   - phi → tainted if any incoming is tainted (conservative)
///   - copy of tainted → tainted
///   - arithmetic on tainted → tainted
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Taint {
    Clean,
    Tainted,
}

/// Run the SSA taint verification pass. Returns a list of error messages
/// (each is a compiler ICE — the CST pass should have caught these).
pub fn verify_ssa_taint(program: &SsaProgram) -> Vec<String> {
    let mut taint: HashMap<String, Taint> = HashMap::new();
    let mut errors = Vec::new();

    seed_clean_specials(&mut taint);
    let pass = Pass {
        program,
        user_functions: collect_user_functions(program),
        diverging: collect_diverging_blocks(program),
    };
    let main_view = check_process(&pass, program.entry, taint, &mut errors);
    if !program.handlers.is_empty() {
        check_handlers(&pass, &main_view, &mut errors);
    }
    errors
}

fn check_handlers(pass: &Pass<'_>, main: &HashMap<String, Taint>, errors: &mut Vec<String>) {
    let program = pass.program;
    let main_states = terminal_states(program, program.entry, main, &HashSet::new());
    let mut potential = main_states.potential;
    if let Some(handler) = program.handlers.get(&crate::ir::HandlerKind::Exit) {
        let view = check_handler(pass, handler, &main_states.exits, errors);
        potential
            .extend(terminal_states(program, handler.block, &view, &main_states.exits).potential);
    }
    if let Some(handler) = program.handlers.get(&crate::ir::HandlerKind::Err) {
        check_handler(pass, handler, &potential, errors);
    }
}

fn check_handler(
    pass: &Pass<'_>,
    handler: &HandlerEntry,
    incoming: &HashSet<String>,
    errors: &mut Vec<String>,
) -> HashMap<String, Taint> {
    let mut view = HashMap::new();
    seed_clean_specials(&mut view);
    for (name, input) in &handler.inputs {
        view.insert(var_key(input), taint_of_flag(incoming.contains(name)));
    }
    let view = check_process(pass, handler.block, view, errors);
    check_inherited_attests(pass, handler.block, incoming, &view, errors);
    view
}

fn check_inherited_attests(
    pass: &Pass<'_>,
    root: BlockId,
    incoming: &HashSet<String>,
    view: &HashMap<String, Taint>,
    errors: &mut Vec<String>,
) {
    let mut states = HashMap::from([(root, incoming.clone())]);
    let mut pending = VecDeque::from([root]);
    let mut violations = std::collections::BTreeSet::new();
    while let Some(id) = pending.pop_front() {
        let block = pass.program.block(id);
        let mut inherited = states[&id].clone();
        let failure = inherited_attest_block(pass, block, view, &mut inherited, &mut violations);
        propagate_inherited(
            block,
            &inherited,
            failure.as_ref(),
            &mut states,
            &mut pending,
        );
    }
    errors.extend(violations.into_iter().map(|name| format!(
        "tainted inherited input `{name}` cannot be attested without a fresh acquisition (SSA taint backstop)"
    )));
}

fn inherited_attest_block(
    pass: &Pass<'_>,
    block: &BasicBlock,
    view: &HashMap<String, Taint>,
    inherited: &mut HashSet<String>,
    violations: &mut std::collections::BTreeSet<String>,
) -> Option<HashSet<String>> {
    let mut failure = None;
    for (index, inst) in crate::terminal::live_insts(block).iter().enumerate() {
        if block.checked_failure_at(index).is_some() {
            failure = Some(inherited.clone());
        }
        inherited_attest_inst(pass, inst, view, inherited, violations);
    }
    failure
}

fn inherited_attest_inst(
    pass: &Pass<'_>,
    inst: &SsaInst,
    view: &HashMap<String, Taint>,
    inherited: &mut HashSet<String>,
    violations: &mut std::collections::BTreeSet<String>,
) {
    if let SsaInst::AttemptStart { inputs, .. } = inst {
        inherited.extend(
            inputs
                .iter()
                .filter(|input| is_tainted(view, input))
                .map(|input| input.name.clone()),
        );
    }
    record_inherited_attest(inst, inherited, violations);
    if let Some(target) = fresh_acquisition(inst, view, &pass.user_functions) {
        inherited.remove(&target.name);
    }
}

fn record_inherited_attest(
    inst: &SsaInst,
    inherited: &HashSet<String>,
    violations: &mut std::collections::BTreeSet<String>,
) {
    match inst {
        SsaInst::Attest { source, .. }
        | SsaInst::AttestRetag { source, .. }
        | SsaInst::AttestAll { source, .. }
            if inherited.contains(&source.name) =>
        {
            violations.insert(var_key(source));
        }
        _ => {}
    }
}

fn propagate_inherited(
    block: &BasicBlock,
    inherited: &HashSet<String>,
    failure: Option<&HashSet<String>>,
    states: &mut HashMap<BlockId, HashSet<String>>,
    pending: &mut VecDeque<BlockId>,
) {
    for next in crate::terminal::live_successors(block) {
        let inherited = block.checked_edge_state(next, inherited, failure);
        let previous = states.get(&next).cloned();
        states
            .entry(next)
            .or_default()
            .extend(inherited.iter().cloned());
        if states.get(&next) != previous.as_ref() {
            pending.push_back(next);
        }
    }
}

#[derive(Default)]
struct TerminalStates {
    exits: HashSet<String>,
    potential: HashSet<String>,
    signals: HashMap<crate::ir::Span, HashSet<String>>,
}

#[derive(Clone, Default, PartialEq, Eq)]
struct TerminalFlow {
    tainted: HashSet<String>,
    signals: crate::signals::PendingSignals,
}

impl TerminalFlow {
    fn extend(&mut self, other: &Self) {
        self.tainted.extend(other.tainted.iter().cloned());
        self.signals.extend(&other.signals);
    }

    fn record_signal(&self, dispatch: bool, span: crate::ir::Span, result: &mut TerminalStates) {
        if dispatch {
            result
                .signals
                .entry(span)
                .or_default()
                .extend(self.tainted.iter().cloned());
            result.exits.extend(self.tainted.iter().cloned());
        }
    }

    fn enter(&mut self, program: &SsaProgram, block: &BasicBlock, view: &HashMap<String, Taint>) {
        for phi in &block.phis {
            update_global_state(program, &phi.target, view, &mut self.tainted);
        }
    }

    fn merge_at(&self, next: BlockId, states: &mut HashMap<BlockId, Self>) -> bool {
        match states.get_mut(&next) {
            Some(old) => {
                let before = old.clone();
                old.extend(self);
                *old != before
            }
            None => {
                states.insert(next, self.clone());
                true
            }
        }
    }

    fn propagate(
        &self,
        block: &BasicBlock,
        states: &mut HashMap<BlockId, Self>,
        pending: &mut VecDeque<BlockId>,
    ) {
        for next in block.terminator.successors() {
            if self.merge_at(next, states) {
                pending.push_back(next);
            }
        }
    }

    fn record_definition(
        &mut self,
        program: &SsaProgram,
        inst: &SsaInst,
        view: &HashMap<String, Taint>,
        result: &mut TerminalStates,
    ) {
        let Some(target) = instruction_target(inst) else {
            return;
        };
        update_global_state(program, target, view, &mut self.tainted);
        if self.tainted.contains(&target.name) {
            result.potential.insert(target.name.clone());
        }
    }

    fn explicit_exit(&self, inst: &SsaInst, result: &mut TerminalStates) -> bool {
        let SsaInst::Command {
            kind: kind @ (BuiltinCmd::Exit | BuiltinCmd::Fail),
            ..
        } = inst
        else {
            return false;
        };
        if *kind == BuiltinCmd::Exit {
            result.exits.extend(self.tainted.iter().cloned());
        }
        true
    }

    fn instruction(
        &mut self,
        program: &SsaProgram,
        inst: &SsaInst,
        view: &HashMap<String, Taint>,
        poll: Option<(crate::ir::Span, bool)>,
        result: &mut TerminalStates,
    ) -> bool {
        if let Some((span, deferred)) = poll {
            let dispatch = self.signals.before(inst, deferred);
            self.record_signal(dispatch, span, result);
        }
        self.record_definition(program, inst, view, result);
        if let Some((span, deferred)) = poll {
            let dispatch = self.signals.after(inst, deferred);
            self.record_signal(dispatch, span, result);
        }
        !self.explicit_exit(inst, result)
    }
}

pub(crate) fn signal_entries(program: &SsaProgram) -> Vec<(crate::ir::Span, HashSet<String>)> {
    if program.exiting_signals.is_empty() {
        return Vec::new();
    }
    let classified = classify_main(program);
    let result = terminal_states(program, program.entry, &classified.values, &HashSet::new());
    let mut entries: Vec<_> = result.signals.into_iter().collect();
    entries.sort_by_key(|(span, _)| (span.line, span.col));
    entries
}

/// Follow completed global definitions, not the largest version number.
/// An explicit exit stops this path even when lowering left dead successors.
fn terminal_states(
    program: &SsaProgram,
    root: BlockId,
    view: &HashMap<String, Taint>,
    initial: &HashSet<String>,
) -> TerminalStates {
    let mut states = HashMap::from([(
        root,
        TerminalFlow {
            tainted: initial.clone(),
            ..TerminalFlow::default()
        },
    )]);
    let mut pending = VecDeque::from([root]);
    let mut result = TerminalStates::default();
    while let Some(id) = pending.pop_front() {
        let block = program.block(id);
        let mut state = states[&id].clone();
        state.enter(program, block, view);
        let falls = terminal_block(
            program,
            block,
            view,
            &mut state,
            &mut result,
            root == program.entry,
        );
        if !falls {
            continue;
        }
        state.propagate(block, &mut states, &mut pending);
    }
    result
}

fn terminal_block(
    program: &SsaProgram,
    block: &BasicBlock,
    view: &HashMap<String, Taint>,
    state: &mut TerminalFlow,
    result: &mut TerminalStates,
    signals: bool,
) -> bool {
    let mut origin = block.origin;
    for (index, inst) in block.insts.iter().enumerate() {
        let span = terminal_inst_span(program, inst, &mut origin);
        let deferred = block.signal_deferred.contains(&index);
        if !state.instruction(
            program,
            inst,
            view,
            signals.then_some((span, deferred)),
            result,
        ) {
            return false;
        }
    }
    if matches!(block.terminator, Terminator::Return) {
        result.exits.extend(state.tainted.iter().cloned());
    }
    true
}

fn terminal_inst_span(
    program: &SsaProgram,
    inst: &SsaInst,
    origin: &mut Option<usize>,
) -> crate::ir::Span {
    if let SsaInst::SourceOrigin(next, _) = inst {
        *origin = *next;
    }
    origin.map_or(crate::ir::Span::new(1, 1), |id| program.origins[id].span)
}

fn update_global_state(
    program: &SsaProgram,
    target: &VarRef,
    view: &HashMap<String, Taint>,
    state: &mut HashSet<String>,
) {
    if !program.globals.contains_key(&target.name) {
        return;
    }
    if is_tainted(view, target) {
        state.insert(target.name.clone());
    } else {
        state.remove(&target.name);
    }
}

struct Pass<'a> {
    program: &'a SsaProgram,
    user_functions: std::collections::HashSet<String>,
    diverging: std::collections::HashSet<BlockId>,
}

pub(crate) struct Classification {
    values: HashMap<String, Taint>,
    functions: HashSet<String>,
}

impl Classification {
    pub(crate) fn tainted(&self, var: &VarRef) -> bool {
        is_tainted(&self.values, var)
    }

    pub(crate) fn acquisition<'a>(&self, inst: &'a SsaInst) -> Option<&'a VarRef> {
        fresh_acquisition(inst, &self.values, &self.functions)
    }
}

fn fresh_acquisition<'a>(
    inst: &'a SsaInst,
    view: &HashMap<String, Taint>,
    functions: &HashSet<String>,
) -> Option<&'a VarRef> {
    if matches!(
        inst,
        SsaInst::RecoverGlobal { .. }
            | SsaInst::CollectionPublish {
                append_to: Some(_),
                ..
            }
    ) {
        return None;
    }
    let (target, value, _) = definition_taint(inst, view, functions)?;
    (value == Taint::Tainted).then_some(target)
}

pub(crate) fn classify_main(program: &SsaProgram) -> Classification {
    let pass = Pass {
        program,
        user_functions: collect_user_functions(program),
        diverging: collect_diverging_blocks(program),
    };
    let mut values = HashMap::new();
    seed_clean_specials(&mut values);
    classify_process_defs(
        &pass,
        &program.process_blocks(&[program.entry]),
        &mut values,
    );
    Classification {
        values,
        functions: pass.user_functions,
    }
}

/// Classify definitions, then check uses in one process. Each child inherits
/// a copy; its definitions cannot affect its parent or siblings.
///
/// Definitions converge before uses are checked, including forward phi inputs.
/// Collection reads retain their reaching versions. Unlowered redirect operands
/// still use the completed-parent name view, including definitions after a fork.
fn check_process(
    pass: &Pass<'_>,
    root: BlockId,
    mut view: HashMap<String, Taint>,
    errors: &mut Vec<String>,
) -> HashMap<String, Taint> {
    let program = pass.program;
    let blocks = program.process_blocks(&[root]);
    classify_process_defs(pass, &blocks, &mut view);
    check_process_uses(pass, root, &blocks, &view, errors);
    let roots = blocks
        .iter()
        .flat_map(|&id| program.spawned_by(program.block(id)));
    for root in roots {
        check_process(pass, root, view.clone(), errors);
    }
    view
}

fn check_process_uses(
    pass: &Pass<'_>,
    root: BlockId,
    blocks: &[BlockId],
    view: &HashMap<String, Taint>,
    errors: &mut Vec<String>,
) {
    let program = pass.program;
    let has_attempts = blocks
        .iter()
        .flat_map(|&id| &program.block(id).insts)
        .any(|inst| matches!(inst, SsaInst::AttemptStart { .. }));
    if has_attempts {
        check_attempt_uses(pass, root, view, errors);
        return;
    }
    for &id in blocks {
        check_block_uses(program.block(id), view, errors, &program.source_names);
    }
}

#[derive(Clone, PartialEq)]
struct TaintOutcomes([Option<HashMap<String, Taint>>; 2]);

impl TaintOutcomes {
    fn new(view: HashMap<String, Taint>) -> Self {
        Self([Some(view.clone()), Some(view)])
    }

    fn merge(&mut self, other: &Self) {
        for (target, source) in self.0.iter_mut().zip(&other.0) {
            if let Some(source) = source {
                merge_taint_view(target, source);
            }
        }
    }

    fn reset(&mut self, truth: Option<bool>) {
        let mut combined = None;
        for view in self.0.iter().flatten() {
            merge_taint_view(&mut combined, view);
        }
        self.0 = [combined.clone(), combined];
        if let Some(truth) = truth {
            self.0[usize::from(!truth)] = None;
        }
    }

    fn edge(&self, truth: Option<bool>) -> Option<Self> {
        let mut result = self.clone();
        if let Some(truth) = truth {
            result.0[usize::from(!truth)] = None;
        }
        result.0.iter().any(Option::is_some).then_some(result)
    }

    fn instruction(&mut self, pass: &Pass<'_>, inst: &SsaInst) {
        for view in self.0.iter_mut().flatten() {
            classify_inst_def(
                inst,
                view,
                &pass.user_functions,
                &pass.program.taint_predecessors,
            );
        }
        match inst {
            SsaInst::Command {
                kind: BuiltinCmd::NegateTestResult | BuiltinCmd::InvertBranch,
                ..
            } => self.0.swap(0, 1),
            SsaInst::AttemptEnd { failed: true } => self.reset(Some(false)),
            _ if sets_condition_status(inst) => self.reset(None),
            _ => {}
        }
    }

    fn phis(&mut self, block: &BasicBlock, previous: BlockId) {
        for view in self.0.iter_mut().flatten() {
            let values: Vec<_> = block
                .phis
                .iter()
                .map(|phi| {
                    let source = phi
                        .sources
                        .iter()
                        .find_map(|(id, source)| (*id == previous).then_some(source))
                        .unwrap_or_else(|| {
                            panic!(
                                "a live phi in block {} has no source for predecessor {previous}: {phi:?}",
                                block.id
                            )
                        });
                    let tainted = is_tainted(view, source);
                    (var_key(&phi.target), taint_of_flag(tainted))
                })
                .collect();
            view.extend(values);
        }
    }
}

fn merge_taint_view(target: &mut Option<HashMap<String, Taint>>, source: &HashMap<String, Taint>) {
    let Some(target) = target else {
        *target = Some(source.clone());
        return;
    };
    for (name, taint) in source {
        if *taint == Taint::Tainted {
            target.insert(name.clone(), *taint);
        } else {
            target.entry(name.clone()).or_insert(*taint);
        }
    }
}

/// A recovered false outcome must not contaminate the normal call's true edge.
/// Track verdicts through the caller join, applying phis on their actual incoming edge.
fn check_attempt_uses(
    pass: &Pass<'_>,
    root: BlockId,
    view: &HashMap<String, Taint>,
    errors: &mut Vec<String>,
) {
    let mut inputs = HashMap::from([(root, TaintOutcomes::new(view.clone()))]);
    let mut pending = VecDeque::from([root]);
    while let Some(id) = pending.pop_front() {
        let block = pass.program.block(id);
        let (normal, failure) = taint_outcomes(pass, block, inputs[&id].clone());
        propagate_taint_outcomes(
            pass.program,
            block,
            &normal,
            failure.as_ref(),
            &mut inputs,
            &mut pending,
        );
    }
    let mut found = Vec::new();
    for (id, flow) in inputs {
        check_outcome_uses(pass, pass.program.block(id), flow, &mut found);
    }
    found.sort();
    found.dedup();
    errors.extend(found);
}

fn check_outcome_uses(
    pass: &Pass<'_>,
    block: &BasicBlock,
    mut flow: TaintOutcomes,
    errors: &mut Vec<String>,
) {
    for inst in crate::terminal::live_insts(block) {
        for view in flow.0.iter().flatten() {
            check_inst_uses(inst, view, errors, &pass.program.source_names);
        }
        flow.instruction(pass, inst);
    }
}

fn taint_outcomes(
    pass: &Pass<'_>,
    block: &BasicBlock,
    mut flow: TaintOutcomes,
) -> (TaintOutcomes, Option<TaintOutcomes>) {
    let mut failure = None;
    for (index, inst) in crate::terminal::live_insts(block).iter().enumerate() {
        if block.checked_failure_at(index).is_some() {
            failure = Some(flow.clone());
        }
        flow.instruction(pass, inst);
    }
    (flow, failure)
}

fn propagate_taint_outcomes(
    program: &SsaProgram,
    block: &BasicBlock,
    normal: &TaintOutcomes,
    failure: Option<&TaintOutcomes>,
    inputs: &mut HashMap<BlockId, TaintOutcomes>,
    pending: &mut VecDeque<BlockId>,
) {
    for next in crate::terminal::live_successors(block) {
        let flow = block.checked_edge_state(next, normal, failure);
        for truth in block.terminator.edge_outcomes(next) {
            let Some(mut edge) = flow.edge(truth) else {
                continue;
            };
            edge.phis(program.block(next), block.id);
            enqueue_taint_outcome(next, edge, inputs, pending);
        }
    }
}

fn enqueue_taint_outcome(
    next: BlockId,
    edge: TaintOutcomes,
    inputs: &mut HashMap<BlockId, TaintOutcomes>,
    pending: &mut VecDeque<BlockId>,
) {
    let previous = inputs.get(&next).cloned();
    match inputs.get_mut(&next) {
        Some(input) => input.merge(&edge),
        None => {
            inputs.insert(next, edge);
        }
    }
    if inputs.get(&next) != previous.as_ref() {
        pending.push_back(next);
    }
}

fn classify_process_defs(pass: &Pass<'_>, blocks: &[BlockId], view: &mut HashMap<String, Taint>) {
    let reachable = blocks.iter().copied().collect();
    let mut definitions = HashMap::new();
    classify_process_pass(pass, blocks, &reachable, &mut definitions);
    // Start local definitions at the least state; inherited definitions stay intact.
    view.extend(definitions.into_keys().map(|key| (key, Taint::Clean)));
    loop {
        let previous = view.clone();
        classify_process_pass(pass, blocks, &reachable, view);
        if *view == previous {
            break;
        }
    }
}

fn classify_process_pass(
    pass: &Pass<'_>,
    blocks: &[BlockId],
    reachable: &std::collections::HashSet<BlockId>,
    view: &mut HashMap<String, Taint>,
) {
    for &id in blocks {
        classify_block_defs(
            pass.program.block(id),
            view,
            &pass.user_functions,
            &pass.diverging,
            &pass.program.taint_predecessors,
            reachable,
        );
    }
}

/// DD#121 R2: blocks whose state never arrives anywhere, because they exit.
///
/// The front end's `merge_paths` already drops a diverting path's out-state —
/// "A path that does not fall through (`exit` / `return` / `break` /
/// `continue`) is exempt". The SSA CFG does not model `exit` as a terminator,
/// so the block still appears as a phi predecessor and its (still-tainted)
/// version was unioned in. That made the backstop reject
/// `if attest x …; then :; else exit 1; fi` — a form DD#121's own table names
/// as legal — and **a backstop false positive is a user-facing ICE**.
///
/// Conservative in the same direction as `block_falls_through`: only an
/// `exit` as the block's final instruction counts. `return`/`break`/`continue`
/// are already structural in the SSA CFG and need nothing here.
fn collect_diverging_blocks(
    program: &SsaProgram,
) -> std::collections::HashSet<crate::ssa::BlockId> {
    program
        .blocks
        .values()
        .filter(|b| {
            matches!(
                b.last_operation(),
                Some(SsaInst::Command {
                    kind: crate::ssa::BuiltinCmd::Exit | crate::ssa::BuiltinCmd::Fail,
                    ..
                })
            )
        })
        .map(|b| b.id)
        .collect()
}

/// Seed the taint map with clean entries for positional params and the
/// surviving sugar specials.
///
/// Special variables are inherently clean — they aren't external data.
/// In sash there are no magic variables: PID and friends are intrinsics.
/// Only `?` (status) and `!` (getcpid) survive as slots, and only because
/// both are compiler-managed *state* that the intrinsic reads — `?` is
/// scoped per DD#55. `#` (argc) and `0` (argv 0) are process metadata — clean.
///
/// `$` is deliberately absent. `getpid` is stateless, so it lowers as an
/// intrinsic and no slot by that name is ever created; seeding one would be
/// seeding a variable that cannot exist.
///
/// Positional params at version 0 are clean — either program argv
/// (which the CST pass gates) or function args (clean by DD#24).
fn seed_clean_specials(taint: &mut HashMap<String, Taint>) {
    for sv in &["?", "!", "#", "0"] {
        taint.insert(format!("{}_0", sv), Taint::Clean);
    }
    for i in 1..=9 {
        taint.insert(format!("{}_0", i), Taint::Clean);
    }
    taint.insert("@_0".to_string(), Taint::Clean);
    taint.insert("*_0".to_string(), Taint::Clean);
}

fn collect_user_functions(program: &SsaProgram) -> std::collections::HashSet<String> {
    let mut user_functions = std::collections::HashSet::new();
    for block in program.blocks.values() {
        if let Some(name) = block.label.strip_prefix("fn_") {
            user_functions.insert(name.to_string());
        }
    }
    user_functions
}

/// Phase-1 per-block driver: process phi nodes, then dispatch each
/// instruction to `classify_inst_def`.
fn classify_block_defs(
    block: &BasicBlock,
    taint: &mut HashMap<String, Taint>,
    user_functions: &std::collections::HashSet<String>,
    diverging: &std::collections::HashSet<crate::ssa::BlockId>,
    predecessors: &HashMap<VarRef, VarRef>,
    reachable: &std::collections::HashSet<BlockId>,
) {
    for phi in &block.phis {
        let t = phi_taint(phi, taint, diverging, reachable);
        taint.insert(var_key(&phi.target), t);
    }
    for inst in &block.insts {
        classify_inst_def(inst, taint, user_functions, predecessors);
    }
}

fn phi_taint(
    phi: &crate::ssa::PhiNode,
    taint: &HashMap<String, Taint>,
    diverging: &std::collections::HashSet<BlockId>,
    reachable: &std::collections::HashSet<BlockId>,
) -> Taint {
    // A returned or unreachable predecessor never reaches this merge.
    taint_of_flag(phi.sources.iter().any(|(bid, vref)| {
        reachable.contains(bid) && !diverging.contains(bid) && is_tainted(taint, vref)
    }))
}

/// Classify the VarRef(s) defined by one instruction. Instructions that
/// define nothing (Command, Test, Pipeline, …) are no-ops.
fn classify_inst_def(
    inst: &SsaInst,
    taint: &mut HashMap<String, Taint>,
    user_functions: &std::collections::HashSet<String>,
    predecessors: &HashMap<VarRef, VarRef>,
) {
    let Some((target, value, preserves)) = definition_taint(inst, taint, user_functions) else {
        return;
    };
    if preserves {
        classify_write(target, value, taint, predecessors);
    } else {
        taint.insert(var_key(target), value);
    }
}

/// Value provenance is separate from the outstanding obligation retained by a write.
/// Total over instructions; do not add a wildcard.
fn definition_taint<'a>(
    inst: &'a SsaInst,
    taint: &HashMap<String, Taint>,
    user_functions: &HashSet<String>,
) -> Option<(&'a VarRef, Taint, bool)> {
    let (value, preserves) = match inst {
        SsaInst::RecoverGlobal { sources, .. } => (
            taint_of_flag(sources.iter().any(|source| is_tainted(taint, source))),
            false,
        ),
        SsaInst::LifetimeStart { .. } => (Taint::Clean, false),
        SsaInst::CollectionPublish {
            source, append_to, ..
        } => (
            taint_of_flag(
                is_tainted(taint, source)
                    || append_to.as_ref().is_some_and(|old| is_tainted(taint, old)),
            ),
            true,
        ),
        SsaInst::Assign { value, .. } => (value_is_tainted(value, taint, user_functions), true),
        SsaInst::Attest { .. } | SsaInst::AttestRetag { .. } => (Taint::Clean, false),
        SsaInst::ReadLine { target, .. } | SsaInst::ReadArray { target, .. } => {
            // DD#127: kernel-read bytes are tainted, including builtin pipes.
            return Some((target, Taint::Tainted, false));
        }
        SsaInst::CaptureEnd { buffered, .. } => (taint_of_flag(!buffered), true),
        SsaInst::Pipeline { capture, .. } => {
            return capture
                .target()
                .map(|target| (target, Taint::Tainted, false));
        }
        SsaInst::ArgvFill { .. } => (Taint::Tainted, false),
        SsaInst::KeysFill { .. } | SsaInst::GlobFill { .. } | SsaInst::SliceFill { .. } => {
            (Taint::Clean, true)
        }
        SsaInst::SplitValue { source, .. } => {
            (value_is_tainted(source, taint, user_functions), true)
        }
        SsaInst::MapFromArray {
            source, taint_off, ..
        } => (map_fill_taint(source, *taint_off, taint), true),
        SsaInst::Command { .. }
        | SsaInst::AttemptStart { .. }
        | SsaInst::AttemptEnd { .. }
        | SsaInst::Test(..)
        | SsaInst::SubscriptAssign { .. }
        | SsaInst::ArrayAppend { .. }
        | SsaInst::MatchInto { .. }
        | SsaInst::CaptureStart { .. }
        | SsaInst::AttestAll { .. }
        | SsaInst::RedirectPush { .. }
        | SsaInst::PipelineFinish { .. }
        | SsaInst::RedirectPop { .. }
        | SsaInst::SourceOrigin(..) => return None,
    };
    Some((
        instruction_target(inst).expect("a defining instruction has a target"),
        value,
        preserves,
    ))
}

fn classify_write(
    target: &VarRef,
    value: Taint,
    taint: &mut HashMap<String, Taint>,
    predecessors: &HashMap<VarRef, VarRef>,
) {
    let previous = predecessors
        .get(target)
        .and_then(|previous| taint.get(&var_key(previous)));
    let unresolved = value == Taint::Tainted || previous == Some(&Taint::Tainted);
    taint.insert(var_key(target), taint_of_flag(unresolved));
}

/// Phase-2 per-block driver: dispatch each instruction to `check_inst_uses`.
fn check_block_uses(
    block: &BasicBlock,
    taint: &HashMap<String, Taint>,
    errors: &mut Vec<String>,
    names: &SourceNames,
) {
    for inst in &block.insts {
        check_inst_uses(inst, taint, errors, names);
    }
}

/// Phase 2: any instruction reading a tainted value in a position that
/// would produce output, execute an external, escape to a file descriptor,
/// or enter an index expression is an ICE.
///
/// The enumeration of read positions is **not** here: it is
/// [`SsaInst::taint_reads`], which is total over `SsaInst` with no wildcard.
/// This function only decides what to do with each one. The hand-written
/// four-arm match that used to live here ended in `_ => {}` and is how
/// `SsaInst::Test` and `SsaInst::RedirectPush` escaped the backstop for the
/// whole life of the pass.
fn check_inst_uses(
    inst: &SsaInst,
    taint: &HashMap<String, Taint>,
    errors: &mut Vec<String>,
    names: &SourceNames,
) {
    for (read, context) in inst.taint_reads() {
        match read {
            TaintRead::Value(v) => check_value_use(v, taint, errors, &context, names),
            TaintRead::RedirectTarget(e) => {
                check_redirect_target(e, taint, errors, &context, names)
            }
            TaintRead::Binding(array) => check_tainted_array(array, &context, taint, errors, names),
        }
    }
}

/// A redirect target rides through SSA as an unlowered `ir::Expr` — there is
/// no `SsaValue` to check — so its variable reads are resolved by NAME.
///
/// `taint_of_name` takes the highest classified version, so this is
/// deliberately imprecise in the permissive direction: a variable attested
/// *after* the redirect reads clean here. The front-end pass is the precise
/// one and reports with a span; this is the backstop that makes the position
/// non-silent rather than a second opinion.
fn check_redirect_target(
    target: &crate::ir::Expr,
    taint: &HashMap<String, Taint>,
    errors: &mut Vec<String>,
    context: &str,
    source_names: &SourceNames,
) {
    let mut names: Vec<String> = Vec::new();
    crate::ir::walk_expr_tree(target, &mut |e| collect_expr_var_name(e, &mut names));
    for name in names {
        if taint_of_name(taint, &name) == Taint::Tainted {
            errors.push(format!(
                "tainted variable ${} used as {} without attest (SSA taint backstop)",
                source_names.original(&name),
                source_names.restore(context)
            ));
        }
    }
}

/// The variable this expression node names, if any. Called once per node by
/// `walk_expr_tree`, so it must not recurse itself. Names are cloned because
/// `walk_expr_tree`'s callback takes its node under an anonymous lifetime.
///
/// **Total over `ExprKind` on purpose — do not add a wildcard.**
pub(crate) fn collect_expr_var_name(e: &crate::ir::Expr, out: &mut Vec<String>) {
    use crate::ir::ExprKind;
    match &e.kind {
        ExprKind::SimpleExpansion(name) => out.push(name.clone()),
        ExprKind::ParameterExpansion(pe) => {
            // DD#91: `${x:!}` is a per-read taint override. The author has
            // explicitly forced this read; preserve that override here.
            if !pe.taint_off {
                out.push(pe.name.clone());
            }
        }
        ExprKind::Subscript { name, .. } => out.push(name.clone()),
        // Composites: `walk_expr_tree` visits their children for us.
        ExprKind::DoubleQuoted(_)
        | ExprKind::Concat(_)
        | ExprKind::Array(_)
        | ExprKind::AssocArray(_)
        | ExprKind::SlurpFile(_)
        | ExprKind::Arithmetic(_)
        | ExprKind::Test(_)
        | ExprKind::CommandSubstitution(_) => {}
        // Leaves with no variable read.
        ExprKind::Literal(_) | ExprKind::SingleQuoted(_) => {}
    }
}

fn var_key(vref: &VarRef) -> String {
    format!("{}_{}", vref.name, vref.version)
}

fn is_tainted(taint: &HashMap<String, Taint>, vref: &VarRef) -> bool {
    match taint.get(&var_key(vref)) {
        Some(&Taint::Tainted) => true,
        Some(&Taint::Clean) => false,
        None => false, // DD#53: unknown vars are empty strings, not tainted
    }
}

/// Taint of an array referenced by bare name (no version). Array reads
/// resolve to the latest SSA version at runtime, so we report the taint
/// of the highest-numbered classified version of `name`. Used for
/// subscript / table-iteration reads (DD#61).
fn taint_of_name(taint: &HashMap<String, Taint>, name: &str) -> Taint {
    let prefix = format!("{}_", name);
    let mut best: Option<(u32, Taint)> = None;
    for (k, t) in taint {
        if let Some(ver) = k.strip_prefix(&prefix).and_then(|v| v.parse::<u32>().ok()) {
            if best.is_none_or(|(bv, _)| ver >= bv) {
                best = Some((ver, *t));
            }
        }
    }
    best.map(|(_, t)| t).unwrap_or(Taint::Clean)
}

fn value_is_tainted(
    value: &SsaValue,
    taint: &HashMap<String, Taint>,
    user_functions: &std::collections::HashSet<String>,
) -> Taint {
    match value {
        // Always-clean leaves: pure-computation values that the
        // lowerer guarantees do not carry external input.
        SsaValue::Literal(_)
        | SsaValue::Expr(_)
        | SsaValue::FuncCall { .. }
        | SsaValue::IntFuncCall { .. } => Taint::Clean,

        // Collection reads inherit the version selected at their use site.
        SsaValue::Subscript { array, .. }
        | SsaValue::TableValue { array, .. }
        | SsaValue::TableKey { array, .. } => taint_of_var(taint, array),

        // DD#91: `${x:~}` carries the source's taint; the `:!` spelling
        // (taint_off) forces the read → classified Clean without validation.
        SsaValue::ElideEmpty { source, taint_off } => {
            elide_taint(source, *taint_off, taint, user_functions)
        }
        // DD#91: `${x:!}` — a sanctioned per-use bypass, so Clean regardless of
        // the source. The CST pass has already allowed it; this keeps the
        // backstop in agreement instead of overriding the author.
        SsaValue::Trusted { .. } => Taint::Clean,
        // DD#91: `@{a:!DISP}` (disposition.taint_off) is a forced
        // splat read → classified Clean; any other splat inherits the array's
        // taint.
        SsaValue::ArraySplat {
            array, disposition, ..
        } => splat_taint(array, disposition, taint, user_functions),

        // Always-tainted: program argv is external input by construction, and
        // `$(<file)` is the contents of a file, which is external input in
        // exactly the same sense. A capture producer never arrives here:
        // `lift_int_func_calls` lowers each one into a `CaptureEnd` temp, whose
        // taint follows its buffer (DD#127), and both backends ICE on one left
        // unlifted. Tainted is the fail-closed answer, not the producer's.
        //
        // The slurp case must be asserted here rather than inherited. It used
        // to desugar to `$(cat file)` and so was tainted only as a *side
        // effect* of being an external-command capture. Lowering it to a direct
        // read leaves that path, and note what is NOT wanted: the child value
        // is the *path*, so falling through to the any-tainted composite rule
        // below would make `$(<f.txt)` — a literal path — read CLEAN. That is a
        // hole straight through the taint model, which is why this variant is
        // listed explicitly and why the match is exhaustive.
        SsaValue::ArgvIndex(_) | SsaValue::CmdSubstProducer { .. } | SsaValue::SlurpFile(_) => {
            Taint::Tainted
        }

        // Var-rooted: taint inherited from the named variable's status.
        SsaValue::Var(vref) | SsaValue::ArithExpr { var: vref, .. } => taint_of_var(taint, vref),

        // DD#24 exempts `len`'s collection cardinality, not element reads.
        // Propagation and sink checks must agree on that exemption.
        SsaValue::ParamExpansion {
            var: vref,
            operator,
            ..
        } => param_expansion_taint(vref, operator, taint),

        SsaValue::TableJoin { array, separator } => {
            join_taint(array, separator, taint, user_functions)
        }

        // Any-tainted composites: tainted iff any owned sub-value is tainted.
        // `child_values()` yields exactly the taint-carrying operands, so the
        // array/assoc/arith/regex/case/ternary and DD#65 `:-` default all reduce
        // to the same rule (`default_value_taint` is `any_tainted([src,def])`).
        SsaValue::Concat(_)
        | SsaValue::IndexedArray(_)
        | SsaValue::AssocArray(_)
        | SsaValue::ArithBinOp { .. }
        | SsaValue::RegexReplace { .. }
        | SsaValue::RegexMatch { .. }
        | SsaValue::CaseConvert { .. }
        | SsaValue::StrLen { .. }
        | SsaValue::Ternary { .. }
        | SsaValue::DefaultValue { .. } => any_tainted(value.child_values(), taint, user_functions),

        // Wrapped-value taint: an int cell's taint is its wrapped value's
        // (DD#76), and `${…:?msg}` yields the source (the message only prints on
        // the abort path, which exits), so its taint is exactly the source's —
        // the source being a plain var (scalar) or a cell read (`${a[i]:?…}`).
        SsaValue::IntCell(inner)
        | SsaValue::RequireValue { source: inner, .. }
        | SsaValue::Substring { source: inner, .. } => {
            value_is_tainted(inner, taint, user_functions)
        }

        SsaValue::CmdSubst { argv, .. } => cmd_subst_taint(argv, user_functions),
    }
}

/// DD#84/#91: taint of `${x:~}` / `${x:!}`. The `:!` spelling (`taint_off`) is a
/// per-read taint override → Clean; `:~` carries the source's taint.
fn elide_taint(
    source: &SsaValue,
    taint_off: bool,
    taint: &HashMap<String, Taint>,
    user_functions: &std::collections::HashSet<String>,
) -> Taint {
    if taint_off {
        Taint::Clean
    } else {
        value_is_tainted(source, taint, user_functions)
    }
}

/// DD#99/#91: taint of `map m = @{a:DISP}`. The map is as tainted as its
/// source array's reaching version,
/// unless the `!` spelling forces the read, which answers Clean exactly
/// as `splat_taint` does for `@a:!`.
///
/// Unlike `splat_taint` this needs no word carve-out. A splat's `:-WORD` is a
/// value the splat can yield, so `!` must not override its taint; a map fill's
/// `:-KEY` and `:?MSG` are literals (SB4070), so neither can carry taint in
/// the first place.
fn map_fill_taint(source: &VarRef, taint_off: bool, taint: &HashMap<String, Taint>) -> Taint {
    if taint_off {
        Taint::Clean
    } else {
        taint_of_var(taint, source)
    }
}

/// DD#61/#91: taint of an `@array` splat. `@a:!` (`disposition.taint_off`) is a
/// per-read taint override for the ARRAY's own read; any other
/// splat inherits the array's taint.
///
/// The `:-WORD` default is a value the splat can yield, so its taint counts
/// too. `!` does not cover it: DD#91 scopes the override to its own subject's read,
/// and the word is an unrelated expression. Ignoring it meant
/// `array b=( @{a:-$tainted} )` classified `b` CLEAN — measured, and masked
/// only by the front-end pass (SB5021).
///
/// A `:?` word is an abort MESSAGE, not a value. The abort path exits, so it
/// yields nothing and contributes no taint — exactly as `RequireValue`'s
/// message does not.
fn splat_taint(
    array: &VarRef,
    disposition: &Option<crate::ssa::ArraySplatDisposition>,
    taint: &HashMap<String, Taint>,
    user_functions: &std::collections::HashSet<String>,
) -> Taint {
    let vouched = disposition.as_ref().is_some_and(|d| d.taint_off);
    if !vouched && taint_of_var(taint, array) == Taint::Tainted {
        return Taint::Tainted;
    }
    disposition
        .as_ref()
        .map_or(Taint::Clean, |d| splat_word_taint(d, taint, user_functions))
}

/// The taint a splat inherits from its own `:-WORD` default. A `:?` word is an
/// abort MESSAGE and a wordless `@{a:-}` has only a placeholder, so neither
/// yields a value and neither contributes taint.
fn splat_word_taint(
    d: &crate::ssa::ArraySplatDisposition,
    taint: &HashMap<String, Taint>,
    user_functions: &std::collections::HashSet<String>,
) -> Taint {
    if d.has_word && !d.abort {
        value_is_tainted(&d.word, taint, user_functions)
    } else {
        Taint::Clean
    }
}

/// Lift `is_tainted` (which returns bool) to the Taint enum used
/// here, with DD#53 semantics for unknown vars (treated as Clean).
fn taint_of_var(taint: &HashMap<String, Taint>, vref: &VarRef) -> Taint {
    if is_tainted(taint, vref) {
        Taint::Tainted
    } else {
        Taint::Clean
    }
}

/// `Taint::Tainted` if any of `values` is tainted, else `Taint::Clean`.
fn any_tainted<'a>(
    values: impl IntoIterator<Item = &'a SsaValue>,
    taint: &HashMap<String, Taint>,
    user_functions: &std::collections::HashSet<String>,
) -> Taint {
    if values
        .into_iter()
        .any(|v| value_is_tainted(v, taint, user_functions) == Taint::Tainted)
    {
        Taint::Tainted
    } else {
        Taint::Clean
    }
}

/// Compute the taint of an intrinsic command-substitution carrier.
///
/// - `getenv` / `argv` / `arg` — external input, always tainted.
/// - Pure generators (`argc`, `epochseconds`, `random`, `getpid`, `getcwd`,
///   …) and `len` (cardinality only, DD#24-exempt) — always clean.
///
/// An output builtin (`echo`, `write`, `:`) lowers as a capture producer, not
/// this carrier (DD#139). External captures define tainted Pipeline targets; a
/// basename such as `/bin/echo` must never acquire builtin pass-through
/// semantics here.
/// User-function carriers violate lowering; other malformed carriers stay
/// conservatively tainted until the backend refuses them.
fn cmd_subst_taint(argv: &[SsaValue], user_functions: &std::collections::HashSet<String>) -> Taint {
    // INVARIANT: the head is always a `Literal`, and argv is never empty.
    // SB5011 rejects a non-literal command name ("a command name must be a
    // literal path") in every position, and SB4045 rejects a zero-argument
    // argv; the two producers that don't go through `build_argv`
    // (`resolve_nullary_sexpr`, `lower_for_argv_slice`) hard-code a
    // `Literal` head. This returned `Taint::Tainted` until 2026-10-04 —
    // fail-closed, and the right *value* if it were ever reached, but an
    // unverified claim about a pass that is the actual defense. Probed
    // 2026-10-04: `$($c)` and `$("$c")` are both SB5011.
    let Some(SsaValue::Literal(cmd)) = argv.first() else {
        unreachable!("SB5011 guarantees a literal command head, SB4045 a non-empty argv");
    };
    match cmd.as_str() {
        "getenv" | "argv" | "arg" => Taint::Tainted,
        // DD#126: `wait` yields a pid the kernel assigned to a process this
        // program forked — compiler-managed, like `getpid`, not input.
        "len" | "strlen" | "epochseconds" | "epochuseconds" | "random" | "argc" | "getpid"
        | "getppid" | "waitstatus" | "getcpid" | "getcwd" | "status" | "signum" | "wait"
        | "mkdtemp" => Taint::Clean,
        _ => {
            // Only a BARE name can be a user function: DD#23 resolution
            // rewrites an external head to an absolute path and nothing else
            // acquires a slash, so `cmd` is already the name to look up.
            //
            // Do NOT fall back to the basename. `/bin/cat` alongside a user
            // function named `cat` would match and be classified Clean — a
            // real execve laundered by a name collision, contrary to the
            // external-input contract.
            //
            // The `cmd` test is never true: a user-function capture is
            // lowered elsewhere and never reaches this arm, so the `Clean`
            // this used to return was an answer nothing could ask for. It
            // became an ICE on 2026-10-04. Measured, not assumed — the arm
            // was made to panic and eight capture spellings were run against
            // it: `$(f)`, `$(- f)`, `$(f 2>&1)` and `$(strlen "$(f)")` all
            // compile without reaching it, and `$(f x)`, `$(f | cat)`,
            // `if o=$(f)` and `for x in $(f)` are rejected upstream
            // (SB5043 / SB5020 / SB4025 / SB5009).
            if user_functions.contains(cmd.as_str()) {
                unreachable!(
                    "a user-function capture is lowered before SSA taint, not as CmdSubst"
                );
            }
            Taint::Tainted
        }
    }
}

/// Five `SsaValue` shapes are built *only* as the value of an `SsaInst::Assign`
/// — `ArithExpr`/`ArgvIndex`/`TableValue`/`TableKey` at the eight loop-lowering
/// sites in `transform/pipelines.rs`, and `AssocArray` from
/// `parse::parse_array_literal`, which only the two assignment parsers call.
/// `Assign` never reports its value as a `taint_reads` operand — only the
/// filesystem inputs nested inside it, a mkdtemp parent or a `$(<…)` path (see
/// `SsaInst::taint_reads` in `ssa.rs`). Those are lowered from source words,
/// which cannot produce any of the five, so none of them can reach this walk.
///
/// They are therefore unreachable *by construction*, not merely unexercised:
/// opening a route needs a change to the compiler's own source, so this can
/// only ever fire in the tree of whoever opened it. An untested "correct"
/// recursion arm would instead let that route open in silence — the same shape
/// as the `_ => {}` that let `SsaInst::Test` and `RedirectPush` escape this
/// pass for its whole life, and silence is the one failure mode a taint
/// reporter cannot afford.
///
/// `value_is_tainted` keeps real arms for all five: it is the *derivation*
/// half and is reached for `Assign` values. That asymmetry is the subject of
/// `notes/tasks/ssa-taint-full-backstop.md`.
const ASSIGN_ONLY_VALUE: &str = "ICE: an Assign-only SsaValue reached check_value_use — \
     a new read route was opened without extending the taint reporter";

/// Report every tainted read inside one value used at a sink.
///
/// **Total over `SsaValue` on purpose — do not add a wildcard.** The `_ => {}`
/// this replaced covered 8 of the 30 variants; the other 22 read as clean
/// whatever they held. The arms are grouped to mirror `value_is_tainted`
/// above, which has always been exhaustive — the two are the derivation and
/// the reporting half of one model and should be read side by side.
///
/// The recursion is written out rather than delegated to
/// `SsaValue::child_values()`. That getter is now total too, so the original
/// reason (it ended in a wildcard) is gone — but the arms here are not a
/// uniform "visit every child": `Trusted` stops, `ElideEmpty`
/// descends only without a forced read, and five shapes are an ICE.
/// Delegating would flatten those decisions into one.
fn check_value_use(
    value: &SsaValue,
    taint: &HashMap<String, Taint>,
    errors: &mut Vec<String>,
    context: &str,
    names: &SourceNames,
) {
    match value {
        // ── Var-rooted reads ────────────────────────────────────────────
        SsaValue::Var(vref) => check_tainted_var(vref, "", context, taint, errors, names),
        SsaValue::ParamExpansion { var, operator, .. } => {
            check_param_expansion_use(var, operator, taint, errors, context, names)
        }

        // ── Unreachable by construction (see `ASSIGN_ONLY_VALUE`) ───────
        SsaValue::ArithExpr { .. }
        | SsaValue::ArgvIndex(_)
        | SsaValue::TableValue { .. }
        | SsaValue::TableKey { .. }
        | SsaValue::AssocArray(_) => unreachable!("{ASSIGN_ONLY_VALUE}"),

        // ── Collection reads at their reaching version (DD#61) ─────────
        SsaValue::Subscript { array, index, .. } => {
            check_tainted_array(array, context, taint, errors, names);
            check_value_use(index, taint, errors, context, names);
        }
        SsaValue::TableJoin { array, separator } => {
            check_tainted_var(array, " in join", context, taint, errors, names);
            check_value_use(separator, taint, errors, context, names);
        }
        SsaValue::ArraySplat {
            array, disposition, ..
        } => check_splat_use(array, disposition, taint, errors, context, names),

        // ── DD#91 forced reads: explicit per-read taint overrides ──────
        SsaValue::Trusted { .. }
        | SsaValue::ElideEmpty {
            taint_off: true, ..
        } => {}

        // ── Leaves with no read ─────────────────────────────────────────
        SsaValue::Literal(_) | SsaValue::Expr(_) => {}

        // The producer is an `ir::Statement`, not a value. The transform lifts
        // it into a capture temp and lowers it as an ordinary statement before
        // this pass runs, so its reads are walked as that statement's.
        // Listed explicitly so it stays visible.
        SsaValue::CmdSubstProducer { .. } => {}

        // ── Composites: every child is a read at the same sink ──────────
        // `SlurpFile`'s child is the PATH — `$(<$h)` reads a tainted filename,
        // which is an escape even though the slurp's own taint is asserted
        // rather than inherited (see `value_is_tainted`).
        SsaValue::SlurpFile(inner)
        | SsaValue::IntCell(inner)
        | SsaValue::StrLen { subject: inner }
        | SsaValue::ElideEmpty {
            source: inner,
            taint_off: false,
        }
        | SsaValue::CaseConvert { subject: inner, .. }
        | SsaValue::Substring { source: inner, .. } => {
            check_value_use(inner, taint, errors, context, names)
        }
        SsaValue::Concat(parts) | SsaValue::IndexedArray(parts) => {
            check_each(parts, taint, errors, context, names)
        }
        SsaValue::CmdSubst { argv: args, .. }
        | SsaValue::FuncCall { args, .. }
        | SsaValue::IntFuncCall { args, .. } => check_each(args, taint, errors, context, names),
        SsaValue::ArithBinOp { left, right, .. }
        | SsaValue::RegexMatch {
            subject: left,
            pattern: right,
            ..
        }
        | SsaValue::DefaultValue {
            source: left,
            default: right,
            ..
        }
        | SsaValue::RequireValue {
            source: left,
            message: right,
            ..
        } => {
            check_value_use(left, taint, errors, context, names);
            check_value_use(right, taint, errors, context, names);
        }
        SsaValue::RegexReplace {
            subject,
            pattern,
            replacement,
            ..
        } => {
            check_value_use(subject, taint, errors, context, names);
            check_value_use(pattern, taint, errors, context, names);
            check_value_use(replacement, taint, errors, context, names);
        }
        SsaValue::Ternary {
            cond,
            true_val,
            false_val,
        } => {
            check_value_use(cond, taint, errors, context, names);
            check_value_use(true_val, taint, errors, context, names);
            check_value_use(false_val, taint, errors, context, names);
        }
    }
}

/// DD#24: `len a` exposes only collection cardinality, not element data,
/// so it is clean even on a tainted array. DD#102's `strlen` reads a value
/// and has no such exemption.
///
/// Shared by both taint sides on purpose. `check_param_expansion_use` gates a
/// sink and `value_is_tainted` gates propagation; when only the former knew
/// the rule, `n=$(len a)` on a tainted array made `n` tainted while the
/// direct `echo $(len a)` passed.
fn is_measurement_op(operator: &str) -> bool {
    operator == "arrlen"
}

/// The propagation half of the DD#24 rule above: collection cardinality is
/// Clean regardless of the variable's status.
fn param_expansion_taint(var: &VarRef, operator: &str, taint: &HashMap<String, Taint>) -> Taint {
    if is_measurement_op(operator) {
        Taint::Clean
    } else {
        taint_of_var(taint, var)
    }
}

/// A join exposes the collection's element data, which DD#24's cardinality
/// exemption does not cover, and its separator, an ordinary value operand.
fn join_taint(
    array: &VarRef,
    separator: &SsaValue,
    taint: &HashMap<String, Taint>,
    user_functions: &std::collections::HashSet<String>,
) -> Taint {
    match taint_of_var(taint, array) {
        Taint::Tainted => Taint::Tainted,
        Taint::Clean => value_is_tainted(separator, taint, user_functions),
    }
}

/// Lift the capture's actual kernel-read path to taint, independently of
/// the front-end source analysis.
fn taint_of_flag(tainted: bool) -> Taint {
    if tainted {
        Taint::Tainted
    } else {
        Taint::Clean
    }
}

fn check_param_expansion_use(
    var: &VarRef,
    operator: &str,
    taint: &HashMap<String, Taint>,
    errors: &mut Vec<String>,
    context: &str,
    names: &SourceNames,
) {
    if !is_measurement_op(operator) {
        check_tainted_var(var, " in param expansion", context, taint, errors, names);
    }
}

/// DD#91: `@{a:!DISP}` is a forced splat read, matching
/// `splat_taint`. The disposition WORD is still checked either way — `!`
/// overrides only the splat's own taint guard, not the guards on reads
/// inside its default.
fn check_splat_use(
    array: &VarRef,
    disposition: &Option<crate::ssa::ArraySplatDisposition>,
    taint: &HashMap<String, Taint>,
    errors: &mut Vec<String>,
    context: &str,
    names: &SourceNames,
) {
    if !disposition.as_ref().is_some_and(|d| d.taint_off) {
        check_tainted_array(array, context, taint, errors, names);
    }
    // `has_word` false means `@{a:-}` / `@{a:~}` — the `word` field is a
    // placeholder, not something the program wrote. A `:?` message IS read
    // (it reaches stderr on the abort path), so `abort` is not excluded here.
    if let Some(d) = disposition.as_ref().filter(|d| d.has_word) {
        check_value_use(&d.word, taint, errors, context, names);
    }
}

/// Every value in one list, reported under a shared context.
fn check_each(
    values: &[SsaValue],
    taint: &HashMap<String, Taint>,
    errors: &mut Vec<String>,
    context: &str,
    names: &SourceNames,
) {
    for v in values {
        check_value_use(v, taint, errors, context, names);
    }
}

/// Emit the backstop ICE if `vref` is tainted at a use site. `where_` is
/// an optional clause (e.g. " in arithmetic") describing the position.
fn check_tainted_var(
    vref: &VarRef,
    where_: &str,
    context: &str,
    taint: &HashMap<String, Taint>,
    errors: &mut Vec<String>,
    names: &SourceNames,
) {
    if is_tainted(taint, vref) {
        // Restore the binding before adding its version: the joined token
        // can equal a different binding's qualified base name.
        errors.push(format!(
            "tainted variable {}_{} used{} as {} without attest (SSA taint backstop)",
            names.original(&vref.name),
            vref.version,
            where_,
            names.restore(context)
        ));
    }
}

/// Emit the backstop ICE if array `array` is tainted at a subscript read.
fn check_tainted_array(
    array: &VarRef,
    context: &str,
    taint: &HashMap<String, Taint>,
    errors: &mut Vec<String>,
    names: &SourceNames,
) {
    if taint_of_var(taint, array) == Taint::Tainted {
        errors.push(format!(
            "tainted array {}[...] used as {} without attest (SSA taint backstop)",
            names.original(&array.name),
            names.restore(context)
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::{Expr, ExprKind, ParameterExpansion, Span, VarType};

    fn vref(name: &str) -> VarRef {
        VarRef {
            name: name.to_string(),
            version: 1,
            var_type: VarType::String,
        }
    }

    fn tainted(name: &str) -> HashMap<String, Taint> {
        HashMap::from([(format!("{}_1", name), Taint::Tainted)])
    }

    fn e(kind: ExprKind) -> Expr {
        Expr::new(kind, Span::new(1, 1))
    }

    fn names_read_by(kind: ExprKind) -> Vec<String> {
        let mut out = Vec::new();
        collect_expr_var_name(&e(kind), &mut out);
        out
    }

    fn errors_for(value: &SsaValue, taint: &HashMap<String, Taint>) -> Vec<String> {
        let mut errors = Vec::new();
        check_value_use(value, taint, &mut errors, "a sink", &SourceNames::default());
        errors
    }

    // Source validation rejects this shape; SSA must catch a lowering regression.
    #[test]
    fn strlen_backstop_rejects_an_unchecked_subject() {
        let value = SsaValue::StrLen {
            subject: Box::new(SsaValue::Var(vref("v"))),
        };
        assert_eq!(
            errors_for(&value, &tainted("v")),
            ["tainted variable v_1 used as a sink without attest (SSA taint backstop)"]
        );
    }

    fn pexp(name: &str, taint_off: bool) -> ExprKind {
        ExprKind::ParameterExpansion(ParameterExpansion {
            name: name.to_string(),
            operator: Some(":?".to_string()),
            operand: Some(Box::new(e(ExprKind::Literal("no".to_string())))),
            index: None,
            taint_off,
        })
    }

    // `collect_expr_var_name` is total over `ExprKind`, but its only caller
    // walks a REDIRECT TARGET, and `spill_scalar_redirect_targets` rewrites
    // every `${…}` and `$a[i]` target into a synthetic scalar plus a bare
    // `SimpleExpansion` before the SSA exists. Measured: one instrumented
    // compile of `/bin/echo hi > ${f:?no}` reaches the `SimpleExpansion` arm
    // and no other, and `> ${a[0]:?no}` does the same.
    //
    // Nothing is lost by the spill — the temp's own taint is derived from the
    // spilled value by `classify_inst_def`, so a tainted `${f:?no}` is still
    // rejected, via the temp's name. That makes these two arms correct and
    // unreachable from any source text, which is exactly the case a unit test
    // exists for (same shape as `every_expr_kind_renders` in
    // `transform/expressions.rs`). Pinned, not deleted: the match is total on
    // purpose, and a future target form that skips the spill must find the
    // right answer already here.
    #[test]
    fn redirect_target_forms_resolve_the_name_they_read() {
        assert_eq!(names_read_by(ExprKind::SimpleExpansion("f".into())), ["f"]);
        assert_eq!(
            names_read_by(ExprKind::Subscript {
                name: "a".into(),
                index: Box::new(e(ExprKind::Literal("0".into()))),
            }),
            ["a"]
        );
        assert_eq!(names_read_by(pexp("f", false)), ["f"]);
        // DD#91: `${f:!?no}` forces this read. Naming it here would
        // make the backstop reject a program the front end deliberately allows.
        assert!(names_read_by(pexp("f", true)).is_empty());
    }

    // These five `SsaValue` shapes are built **only** as the value of an
    // `SsaInst::Assign` — `ArgvIndex` and `TableValue`/`TableKey` by the
    // for-loop binding lowerings, `AssocArray` by a map literal, and
    // `ArithExpr` by those loops' index increments. `SsaInst::taint_reads`
    // returns no reads for `Assign` (a value there propagates into its target,
    // where `classify_inst_def` owns it), so none of them can reach
    // `check_value_use` from source.
    //
    // Each test asserts the ICE, and the ICE *is* the claim: this shape is
    // still unreachable. The day one stops panicking, a read route was opened
    // in another file and the reporter needs an arm written deliberately, with
    // specs — which is the whole reason these are not silent recursion arms.
    #[test]
    #[should_panic(expected = "Assign-only SsaValue")]
    fn arith_expr_cannot_reach_the_value_walk() {
        errors_for(
            &SsaValue::ArithExpr {
                var: vref("v"),
                op: ArithOp::Add,
                operand: 1,
            },
            &tainted("v"),
        );
    }

    #[test]
    #[should_panic(expected = "Assign-only SsaValue")]
    fn argv_index_cannot_reach_the_value_walk() {
        errors_for(&SsaValue::ArgvIndex(vref("v")), &tainted("v"));
    }

    #[test]
    #[should_panic(expected = "Assign-only SsaValue")]
    fn table_value_cannot_reach_the_value_walk() {
        errors_for(
            &SsaValue::TableValue {
                array: vref("m"),
                index: vref("i"),
                is_integer_value: false,
            },
            &tainted("m_1"),
        );
    }

    #[test]
    #[should_panic(expected = "Assign-only SsaValue")]
    fn table_key_cannot_reach_the_value_walk() {
        errors_for(
            &SsaValue::TableKey {
                array: vref("m"),
                index: vref("i"),
            },
            &tainted("m_1"),
        );
    }

    #[test]
    #[should_panic(expected = "Assign-only SsaValue")]
    fn assoc_array_cannot_reach_the_value_walk() {
        errors_for(
            &SsaValue::AssocArray(vec![("k".into(), SsaValue::Var(vref("v")))]),
            &tainted("v"),
        );
    }

    // `CmdSubstProducer`'s producer is an `ir::Statement`, which
    // `lift_int_func_calls` lowers as an ordinary statement, where this pass
    // walks its reads. Pinned so that "reports nothing" from the value itself
    // stays a deliberate answer rather than an accident of the lift ordering.
    #[test]
    fn a_capture_producer_reports_nothing_from_the_value_walk() {
        assert!(errors_for(&crate::ssa::sample_capture_producer(), &tainted("v")).is_empty());
    }

    // Both guards in `cmd_subst_taint`'s head resolution. SB5011 rewrites or
    // rejects every non-literal head and a user-function capture is lowered
    // before SSA taint, so neither is reachable from source — both were made
    // to panic and probed in 2026-10-04 to confirm it. They answered
    // `Tainted` and `Clean` until then; per DG's ruling an ICE is a
    // regression guard, never the sole defense, so the answer became the
    // panic and the pass that enforces the invariant stayed the defense.
    #[test]
    fn cmd_subst_head_resolution_ices() {
        let fns = std::collections::HashSet::from(["f".to_string()]);

        for (what, argv) in [
            ("no head at all", Vec::new()),
            ("a non-literal head", vec![SsaValue::Var(vref("c"))]),
            ("a user-function head", vec![SsaValue::Literal("f".into())]),
        ] {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                cmd_subst_taint(&argv, &fns)
            }));
            assert!(r.is_err(), "{what} must ICE, not return a taint");
        }

        // Malformed external carriers still fail closed before backend refusal.
        for name in ["/bin/cat", "/bin/echo", "/bin/getpid", "/tmp/status"] {
            assert_eq!(
                cmd_subst_taint(&[SsaValue::Literal(name.into())], &fns),
                Taint::Tainted,
                "{name}"
            );
        }
    }
}
