//! IR-based validation rules.
//!
//! Walks the parsed IR and rejects unsafe constructs. This is the
//! second-pass gate (after parse-time rejections in parse/).
//!
//! Two independent analyses:
//!   1. **Structural validation** — walks IR checking rule violations:
//!      SB5001 (export), SB5006 (globs), SB5007 (arith mutations),
//!      SB5009 (word splitting), SB5011 (command resolution),
//!      SB5012 ($? state machine), SB5017/5018 (bash/env names read unset),
//!      SB5019 (numeric test ops), SB5023 (regex validation)
//!   2. **Taint tracking** (`check_taint`) — forward dataflow:
//!      sources (getenv, argv, external commands, stdin read) →
//!      propagation → use-site rejection → attest removes taint
//!
//! SECURITY: This module + parse/ are the complete validation surface.
//! Together they guarantee: no tainted data reaches execution without
//! attest, no dynamic dispatch, no unknown commands, no read of a bash
//! name before the program sets it.
//!
//! Trust model:
//!   - Parser guarantees: only recognized syntax reaches IR
//!   - Validator guarantees: only safe *semantics* reach transform/codegen
//!   - If both pass with zero diagnostics, the program is in the safe subset

use crate::diagnostic::Diagnostic;
use crate::ir::*;
use crate::regex_validate::Syntax;
use crate::ssa::arity_phrase;
use std::collections::{BTreeMap, HashMap};
use std::ops::RangeInclusive;

mod name_flow;

// ── Entry point ────────────────────────────────────────────────────

/// Run all validation rules on a parsed program.
/// Returns diagnostics for any violations found.
/// Per-block checks. Split out of `validate` for the complexity gate.
///
/// `index` is the body order: 0 is main, followed by the optional handlers.
fn validate_block(
    block: &[Statement],
    index: usize,
    cx: &CmdCx,
    diags: &mut Vec<Diagnostic>,
    syntax: Syntax,
) {
    for stmt in block {
        validate_stmt_ctx(stmt, diags, false, syntax);
    }
    check_commands(block, cx, diags); // SB5011: command resolution

    // SB5012: a terminal handler is entered because of a
    // triggering status, so `$?` is available as its first action; the
    // top-level block starts with no status.
    let seed = if index == 0 {
        StatusState::Undefined
    } else {
        StatusState::Available
    };
    check_dollar_question(block, seed, diags);
    check_regex_replacements(block, diags); // SB4033: sub/gsub replacement escape
}

pub(crate) fn validate(program: &Program, syntax: Syntax) -> Vec<Diagnostic> {
    let mut diags = crate::transform::AttemptSites::new(program).diagnostics;

    // Only `statements` admits definitions.
    let blocks: Vec<&[Statement]> = program.bodies().collect();

    // Include misplaced definitions for diagnostics before the placement check.
    let mut functions = HashSet::new();
    for &block in &blocks {
        collect_functions(block, &mut functions);
    }

    let scope = KeysScope::main(program);
    let cx = CmdCx {
        funcs: &functions,
        scope: &scope,
    };
    for (i, &block) in blocks.iter().enumerate() {
        validate_block(block, i, &cx, &mut diags, syntax);
    }
    // SB4037 (DD#74): a function used as a predicate must `return` on every path
    check_predicate_definite_return(program, &functions, &mut diags);
    // SB5049 (DD#86): no shadowing — a typed declaration inside a function of a
    // top-level global name is a redeclaration error.
    check_no_shadow(program, &mut diags);
    // SB5049 (DD#86): and no second declaration of a name within one scope.
    check_redeclaration(program, &mut diags);
    // SB5071 (DD#86): a `fn` definition is legal only at the top level.
    check_fn_placement(program, &mut diags);
    // SB5072 (DD#86): a `const` binding inside a loop body.
    check_const_in_loop(&blocks, &mut diags);
    for &block in &blocks {
        check_block_value_rules(block, &mut diags);
    }
    diags
}

/// SB4045 (a fixed-arity value-intrinsic called via `$( )` with the wrong
/// number of arguments) and the `$(( … ))` value-mutation rule (SB4020), over
/// one block.
fn check_block_value_rules(block: &[Statement], diags: &mut Vec<Diagnostic>) {
    for stmt in block {
        check_stmt_value_rules(stmt, diags);
    }
}

pub(crate) fn check_binding_facts(
    program: &Program,
    names: &crate::bindings::SourceNames,
) -> (crate::bindings::BindingFacts, Vec<Diagnostic>) {
    let (consts, mut diagnostics) = check_const_writes(program);
    diagnostics.extend(check_param_writes(program, names));
    let (scratch, scratch_errors) = check_scratch_bindings(program, names);
    diagnostics.extend(scratch_errors);
    (
        crate::bindings::BindingFacts {
            consts,
            scratch,
            err_imports: None,
        },
        diagnostics,
    )
}

/// SB4044 (DD#141 rule 8): a named parameter is immutable, through any
/// channel a const is. A body that wants a different value copies the
/// parameter into a local.
///
/// Parameters are not added to [`BindingFacts`]' consts: a self-tail call
/// rebinds them, and lowering asserts a const is never redefined.
///
/// Bound names are unique program-wide, so one set covers every function.
fn check_param_writes(program: &Program, names: &crate::bindings::SourceNames) -> Vec<Diagnostic> {
    let params = live_param_names(program, names);
    let mut diags = Vec::new();
    if params.is_empty() {
        return diags;
    }
    for block in program_blocks(program) {
        walk_stmt_tree(block, &mut |stmt| {
            flag_param_writes(stmt, &params, &mut diags)
        });
    }
    diags
}

/// The bound names of every parameter that is not a `_` discard.
fn live_param_names<'p>(
    program: &'p Program,
    names: &crate::bindings::SourceNames,
) -> HashSet<&'p str> {
    program
        .function_defs()
        .flat_map(|f| &f.params)
        .filter(|p| !is_discard_binder(names.original(&p.name)))
        .map(|p| p.name.as_str())
        .collect()
}

fn flag_param_writes(stmt: &Statement, params: &HashSet<&str>, diags: &mut Vec<Diagnostic>) {
    let mut hits = std::collections::BTreeSet::new();
    stmt_written_names(stmt, &mut |name| {
        if params.contains(name) {
            hits.insert(name.to_string());
        }
    });
    for name in hits {
        diags.push(Diagnostic::error_span(
            stmt.span,
            "SB4044",
            format!(
                "parameter `{name}` cannot be written — a named parameter is immutable \
                 (DD#141 rule 8). Copy it into a local variable and change that"
            ),
        ));
    }
}

/// SB4044: a `const`/`readonly` variable cannot be reassigned, through any
/// channel.
///
/// Runs in the semantic batch, over the program `bindings::resolve` returns,
/// where every local already carries its scope's qualified name. One
/// program-wide set of consts is therefore exact: a function's `const x` says
/// nothing about another function's `x` or a sibling capture's, and a write
/// is caught whether it comes before or after the declaration in the text
/// (DD#86: a binding does not depend on textual order). Hence two walks — the
/// second sees every const.
///
/// `VersionState::define` asserts what this establishes; it is not a second
/// way to report it.
fn check_const_writes(program: &Program) -> (BTreeMap<String, NodeSource>, Vec<Diagnostic>) {
    let mut consts = BTreeMap::new();
    for block in program_blocks(program) {
        walk_stmt_tree(block, &mut |s| collect_const_bindings(s, &mut consts));
    }
    let mut diags = Vec::new();
    for block in program_blocks(program) {
        walk_stmt_tree(block, &mut |s| flag_const_writes(s, &consts, &mut diags));
    }
    (consts, diags)
}

fn collect_const_bindings(stmt: &Statement, consts: &mut BTreeMap<String, NodeSource>) {
    let StmtKind::Declaration(d) = &stmt.kind else {
        return;
    };
    if d.keyword == DeclKeyword::Readonly {
        consts.extend(d.assignments.iter().map(|a| (a.name.clone(), a.source)));
    }
}

/// One SB4044 per const that `stmt` writes, at `stmt` — the innermost
/// statement that writes it. Sorted, so a statement that binds two reports
/// them in a fixed order.
fn flag_const_writes(
    stmt: &Statement,
    consts: &BTreeMap<String, NodeSource>,
    diags: &mut Vec<Diagnostic>,
) {
    let mut hits = std::collections::BTreeSet::new();
    stmt_written_names(stmt, &mut |name| {
        if consts.contains_key(name) {
            hits.insert(name.to_string());
        }
    });
    for name in hits {
        diags.push(const_reassign_diag(stmt.span, &name));
    }
}

/// Every name `stmt` itself writes — not those of the statements nested in it,
/// which a statement walk reaches on its own.
///
/// Statement-level arithmetic (`(( x=5 ))`, `(( x++ ))`) is an `Assignment` by
/// the time it gets here, and an arithmetic *test* that writes is SB5007's or
/// SB4020's, so an `ArithTest` normally binds nothing; it still answers. A
/// declaration is the binding itself, and a second one is SB5049's
/// redeclaration. Unset targets are writes, not new bindings. An attest retag
/// validates unchanged bytes, not a write; its arithmetic conversion target
/// is still a real binding.
///
/// Total over `StmtKind`; do not add a wildcard.
fn stmt_written_names(stmt: &Statement, f: &mut impl FnMut(&str)) {
    match &stmt.kind {
        StmtKind::Assignment(a) => f(&a.name),
        StmtKind::For(fr) => f(&fr.variable),
        StmtKind::ArithTest(e) => walk_arith_var_writes(e, f),
        StmtKind::Command(c) => {
            for name in command_written_names(c) {
                f(&name);
            }
        }
        StmtKind::Declaration(_)
        | StmtKind::Pipeline(_)
        | StmtKind::If(_)
        | StmtKind::While(_)
        | StmtKind::CFor(_)
        | StmtKind::Case(_)
        | StmtKind::Function(_)
        | StmtKind::Redirected(_)
        | StmtKind::List(_)
        | StmtKind::Group(_)
        | StmtKind::Suppressed(_)
        | StmtKind::Negated(_)
        | StmtKind::ReturnProducer(_) => {}
    }
}

fn command_written_names(c: &Command) -> HashSet<String> {
    let mut names = HashSet::new();
    command_bound_names(c, &mut names);
    if expr_literal_str(&c.name) == "unset" {
        names.extend(
            crate::ir::unset_targets(c)
                .into_iter()
                .flatten()
                .map(|target| target.name.to_string()),
        );
    }
    names
}

/// The scalar an `attest` re-tags: `v` in `attest v [[ … ]]`, and SOURCE in
/// DD#93's `attest SOURCE (( TARGET = SOURCE ))`. Each binds a new version of
/// the name, carrying the verdict. TARGET is [`attest_convert_target`]'s.
fn attest_retag_target(c: &Command) -> Option<&str> {
    if expr_literal_str(&c.name) != "attest" {
        return None;
    }
    match classify_attest(&c.args)?.0 {
        AttestForm::Scalar { var } => Some(var),
        AttestForm::Indexed { .. } | AttestForm::Map { .. } => None,
    }
}

pub(crate) fn check_scratch_bindings(
    program: &Program,
    names: &crate::bindings::SourceNames,
) -> (crate::scratch::Bindings, Vec<Diagnostic>) {
    let (bindings, mut diags) = crate::scratch::collect(program, names);
    let usage = slot_usage_map(program);
    let mut census = take_census(program);
    let reads = function_global_reads(program, &usage, &census);
    for body in program.bodies() {
        walk_stmt_tree(body, &mut |stmt| {
            check_scratch_statement(
                stmt,
                names,
                &bindings,
                &usage,
                &reads,
                &mut census,
                &mut diags,
            );
        });
    }
    (bindings, diags)
}

fn check_scratch_statement(
    stmt: &Statement,
    names: &crate::bindings::SourceNames,
    bindings: &crate::scratch::Bindings,
    usage: &HashMap<String, SlotUse>,
    reads: &CollectionGlobalUses,
    census: &mut Census,
    diags: &mut Vec<Diagnostic>,
) {
    check_scratch_mutations(stmt, names, diags);
    check_scratch_call(stmt, bindings, usage, diags);
    check_scratch_prefixes(stmt, bindings, usage, reads, census, diags);
    for construction in crate::scratch::constructions(stmt)
        .into_iter()
        .filter(|construction| bindings.contains(&construction.name))
    {
        check_scratch_initializer(&construction, stmt.span, usage, reads, census, diags);
    }
}

fn check_scratch_mutations(
    stmt: &Statement,
    names: &crate::bindings::SourceNames,
    diags: &mut Vec<Diagnostic>,
) {
    let constructors: HashSet<_> = crate::scratch::constructions(stmt)
        .into_iter()
        .map(|construction| construction.name)
        .collect();
    let mut writes = HashSet::new();
    stmt_written_names(stmt, &mut |name| {
        writes.insert(name.to_string());
    });
    let mut writes: Vec<_> = writes.into_iter().collect();
    writes.sort();
    for name in writes.into_iter().filter(|name| {
        crate::scratch::source_name(names.original(name)) && !constructors.contains(name)
    }) {
        diags.push(Diagnostic::error_span(
            stmt.span,
            "SB5103",
            format!(
                "cannot modify immutable scratch `{name}`; \
                 introduce it with a whole-value construction instead"
            ),
        ));
    }
}

fn check_scratch_call(
    stmt: &Statement,
    bindings: &crate::scratch::Bindings,
    usage: &HashMap<String, SlotUse>,
    diags: &mut Vec<Diagnostic>,
) {
    let StmtKind::Command(command) = &stmt.kind else {
        return;
    };
    let name = expr_literal_str(&command.name);
    let Some(callee) = usage.get(name) else {
        return;
    };
    for ((slot, binding), written) in collection_args(&command.args)
        .into_iter()
        .enumerate()
        .zip(callee.writes)
    {
        if written && bindings.contains(&binding) {
            diags.push(Diagnostic::error_span(
                stmt.span,
                "SB5103",
                format!(
                    "cannot modify immutable scratch `{binding}` through \
                     collection slot `{}` of `{name}`; \
                     construct a new result with a different name",
                    collection_slot_name(slot),
                ),
            ));
        }
    }
}

fn function_global_reads(
    program: &Program,
    usage: &HashMap<String, SlotUse>,
    census: &Census,
) -> CollectionGlobalUses {
    let globals = crate::bindings::global_names(program);
    let mut direct = CollectionGlobalUses::new();
    for (f, span) in program.statements.iter().filter_map(as_function_def) {
        let mut reads = HashSet::new();
        collect_reads(&f.body, &mut reads);
        collect_slot_arg_reads(&f.body, usage, &mut reads);
        direct.entry(f.name.clone()).or_default().extend(
            reads
                .into_iter()
                .filter(|name| globals.contains(name))
                .map(|name| {
                    (
                        name,
                        GlobalAccess {
                            function: f.name.clone(),
                            span,
                        },
                    )
                }),
        );
    }
    direct
        .keys()
        .map(|name| {
            (
                name.clone(),
                reachable_global_accesses(name, &direct, &census.callees),
            )
        })
        .collect()
}

fn check_scratch_initializer(
    construction: &crate::scratch::Construction<'_>,
    span: Span,
    usage: &HashMap<String, SlotUse>,
    globals: &CollectionGlobalUses,
    census: &mut Census,
    diags: &mut Vec<Diagnostic>,
) {
    let Some(initializer) = construction.initializer(span) else {
        return;
    };
    check_scratch_reads(
        &construction.name,
        std::slice::from_ref(&initializer),
        span,
        usage,
        globals,
        census,
        diags,
    );
}

fn check_scratch_prefixes(
    stmt: &Statement,
    bindings: &crate::scratch::Bindings,
    usage: &HashMap<String, SlotUse>,
    globals: &CollectionGlobalUses,
    census: &mut Census,
    diags: &mut Vec<Diagnostic>,
) {
    let (constructors, inputs) = match &stmt.kind {
        StmtKind::Redirected(r) => (
            crate::scratch::constructions(r.body.stage_marks().0),
            vec![crate::scratch::redirect_initializer(r, stmt.span)],
        ),
        StmtKind::Pipeline(p) => {
            let Some((reader, producers)) = p.commands.split_last() else {
                return;
            };
            (
                crate::scratch::reader_constructions(reader),
                producers.to_vec(),
            )
        }
        _ => return,
    };
    for construction in constructors {
        if bindings.contains(&construction.name) {
            check_scratch_reads(
                &construction.name,
                &inputs,
                stmt.span,
                usage,
                globals,
                census,
                diags,
            );
        }
    }
}

fn check_scratch_reads(
    name: &str,
    initializer: &[Statement],
    span: Span,
    usage: &HashMap<String, SlotUse>,
    globals: &CollectionGlobalUses,
    census: &mut Census,
    diags: &mut Vec<Diagnostic>,
) {
    let mut reads = HashSet::new();
    collect_reads(initializer, &mut reads);
    collect_slot_arg_reads(initializer, usage, &mut reads);
    for sites in census.fns.values_mut() {
        sites.calls.clear();
    }
    crate::ir::walk_scoped_stmts(initializer, "", &mut |stmt, owner| {
        census.record_stmt(stmt, owner);
    });
    for (name, _) in census
        .fns
        .iter()
        .filter(|(_, sites)| !sites.calls.is_empty())
    {
        reads.extend(globals[name].keys().cloned());
    }
    if reads.contains(name) {
        diags.push(Diagnostic::error_span(
            span,
            "SB5104",
            format!(
                "initializer for scratch `{name}` reads its own target, directly or through a helper; \
                 construct the value from a different binding"
            ),
        ));
    }
}

/// SB5071 (DD#86): a `fn` definition is legal only as a **top-level**
/// statement.
///
/// DD#86 makes scope positional and gives control flow no scope of its own, so
/// a function name is global wherever the definition is written. Anywhere but
/// the top level the definition is therefore hoisted, and its placement
/// suggests a scope — or a condition — that the language does not have:
///
/// ```text
/// if [[ 1 = 2 ]] { fn f { echo A } }
/// f                   # sash printed A; bash: `f: command not found`
/// ```
///
/// The branch never runs and `f` is still defined. The same divergence appears
/// for `false && fn f {…}` and for a `fn` used as a pipeline stage (bash runs
/// the stage in a subshell, so the definition does not survive). It was also
/// the last taint bypass: `check_taint` defers the functions it finds in the
/// *top-level statement list*, so one hidden inside control flow kept the old
/// definition-point walk and could read a global tainted later.
///
/// Nesting inside another function's body is rejected for the same reason
/// rather than a weaker one — spec 18.3 pinned that such a function is an
/// ordinary global, i.e. the placement never meant anything there either.
fn check_fn_placement(program: &Program, diags: &mut Vec<Diagnostic>) {
    for stmt in &program.statements {
        flag_fns_below(stmt, diags);
    }
    for (_, body) in program.handlers() {
        flag_nested_fns(body, diags);
    }
}

/// Everything strictly below a top-level statement — including a top-level
/// `fn`'s own body, which is why nesting inside a function is caught too.
fn flag_fns_below(stmt: &Statement, diags: &mut Vec<Diagnostic>) {
    for body in stmt.child_bodies() {
        flag_nested_fns(body, diags);
    }
}

fn flag_nested_fns(stmts: &[Statement], diags: &mut Vec<Diagnostic>) {
    crate::ir::walk_stmt_tree(stmts, &mut |s| {
        let StmtKind::Function(f) = &s.kind else {
            return;
        };
        diags.push(Diagnostic::error_span(
            s.span,
            "SB5071",
            format!(
                "`fn {}` is not at the top level. A function name is global \
                 wherever it is written, so this definition is hoisted and its \
                 placement means nothing — but it reads as though the function \
                 were scoped or conditional. Move `fn {}` to the top level.",
                f.name, f.name
            ),
        ));
    });
}

/// SB5072 (DD#86): a `const` binding inside a loop body.
///
/// DD#86 rejected loop-variable auto-scoping, so a loop body introduces no
/// scope: the binding is one binding in the enclosing scope, re-executed. A
/// `const` re-executed is a const reassigned. Both loop kinds are covered —
/// `for` because the static form unrolls into genuinely repeated bindings,
/// `while` because the body is re-entered.
///
/// The rule also keeps lowering sound: `lower_loop` lowers a body twice (the
/// first pass is discarded) and the static `for` unrolls one, so a `const` in
/// either would be defined twice, which `VersionState::define` asserts never
/// happens.
fn check_const_in_loop(blocks: &[&[Statement]], diags: &mut Vec<Diagnostic>) {
    for &block in blocks {
        scan_for_loops(block, diags);
    }
}

fn scan_for_loops(stmts: &[Statement], diags: &mut Vec<Diagnostic>) {
    for stmt in stmts {
        if let Some(body) = loop_body(stmt) {
            flag_const_decls(body, diags);
        }
        for body in stmt.child_bodies() {
            scan_for_loops(body, diags);
        }
    }
}

/// The body of a loop statement — the region that is re-executed.
fn loop_body(stmt: &Statement) -> Option<&[Statement]> {
    match &stmt.kind {
        StmtKind::While(w) => Some(&w.body),
        StmtKind::CFor(f) => Some(&f.body),
        StmtKind::For(f) => Some(&f.body),
        _ => None,
    }
}

fn flag_const_decls(stmts: &[Statement], diags: &mut Vec<Diagnostic>) {
    crate::ir::walk_stmt_tree(stmts, &mut |s| {
        let StmtKind::Declaration(d) = &s.kind else {
            return;
        };
        if d.keyword != DeclKeyword::Readonly {
            return;
        }
        for a in d
            .assignments
            .iter()
            .filter(|a| !crate::scratch::source_name(&a.name))
        {
            diags.push(Diagnostic::error_span(
                s.span,
                "SB5072",
                format!(
                    "`const {}` is inside a loop body. A loop body introduces \
                     no scope (DD#86), so this is one binding re-executed on \
                     every iteration — a `const` reassigned. Declare it before \
                     the loop, or drop `const`.",
                    a.name
                ),
            ));
        }
    });
}

fn const_reassign_diag(span: Span, name: &str) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB4044",
        format!(
            "readonly variable `{name}` cannot be reassigned — a `const`/`readonly` \
             binding is immutable"
        ),
    )
}

/// SB5049 (DD#86, same-scope): a *typed* declaration (`str`/`int`/`array`/
/// `map`/`const`) of a name already declared in the **same** scope.
///
/// The companion rule to `check_no_shadow`, which handles a function's
/// declaration of a global. Together they say: one name, one declaration, per
/// scope. What stays legal is what lives in a genuinely different scope — two
/// sibling functions may each declare `str x`, and a `for` variable is not a
/// `Declaration` at all, so repeating `for x` is untouched.
///
/// This deliberately fires on a re-declaration that matches the original type
/// (`str x` twice), one that *changes* it (`str x` then `int x`), and one that
/// *acquires* `const` — all three were accepted before, and the latter two
/// silently changed a variable's contract.
///
/// A capture's producer is scanned in place, with its enclosing scope's maps:
/// a capture is no scope (DD#139). SB5113 leaves a producer nothing to
/// declare, and a fill there is refused on its own (SB4045).
fn check_redeclaration(program: &Program, diags: &mut Vec<Diagnostic>) {
    // Handler declarations belong to the same global scope as main.
    let mut seen = Seen::new();
    let mut bound: HashMap<String, Span> = HashMap::new();
    for body in program.bodies() {
        scan_scope_redecl(body, &mut seen, &mut bound, diags);
    }
}

/// The declarations one scope has seen, by name.
type Seen = HashMap<String, Declared>;

/// What first declared a name in a scope. A second declaration's advice
/// depends on it: a variable can simply be assigned instead, but a `const`
/// or a named parameter cannot be written at all.
#[derive(Clone, Copy)]
enum Declared {
    Variable(Span),
    Const(Span),
    Parameter(Span),
}

impl Declared {
    fn of(d: &Declaration, span: Span) -> Self {
        match d.keyword {
            DeclKeyword::Readonly => Declared::Const(span),
            DeclKeyword::Declare | DeclKeyword::Export => Declared::Variable(span),
        }
    }
}

/// DD#86 (SB5082): record a name introduced WITHOUT a declaration — a bare
/// assignment, a reader or fill target, an attest conversion, or a `for`
/// header. Only the first introduction counts, and a name already declared is
/// not an introduction.
fn note_binding(name: &str, span: Span, seen: &Seen, bound: &mut HashMap<String, Span>) {
    if is_discard_binder(name) || seen.contains_key(name) || bound.contains_key(name) {
        return;
    }
    bound.insert(name.to_string(), span);
}

/// Walk one scope. Control-flow bodies and capture producers are part of the
/// enclosing scope (sash has no block scope, and a capture is none), so they
/// share `seen`; a function body is a new scope and gets a fresh map.
fn scan_scope_redecl(
    stmts: &[Statement],
    seen: &mut Seen,
    bound: &mut HashMap<String, Span>,
    diags: &mut Vec<Diagnostic>,
) {
    for stmt in stmts {
        scan_stmt_redecl(stmt, seen, bound, diags);
    }
}

fn scan_stmt_redecl(
    stmt: &Statement,
    seen: &mut Seen,
    bound: &mut HashMap<String, Span>,
    diags: &mut Vec<Diagnostic>,
) {
    // A function body is a new scope, so it starts from its own parameters
    // and its names never reach the caller's.
    if let StmtKind::Function(f) = &stmt.kind {
        let (mut inner_seen, mut inner_bound) = (param_decls(f, diags), HashMap::new());
        scan_scope_redecl(&f.body, &mut inner_seen, &mut inner_bound, diags);
        return;
    }
    match &stmt.kind {
        StmtKind::Declaration(d) => flag_redecl(d, stmt.span, seen, bound, diags),
        // Non-declaration bindings fix the name's type too (DD#86).
        StmtKind::Assignment(a) if a.index.is_none() => {
            note_binding(&a.name, stmt.span, seen, bound)
        }
        StmtKind::For(f) => note_binding(&f.variable, stmt.span, seen, bound),
        StmtKind::ArithTest(e) => note_arith_bindings(e, stmt.span, seen, bound),
        StmtKind::Command(c) => note_command_bindings(c, stmt.span, seen, bound),
        _ => {}
    }
    for body in stmt.child_bodies() {
        scan_scope_redecl(body, seen, bound, diags);
    }
}

/// Every name the command binds, from the one shared list: reader and fill
/// targets as well as an attest conversion's.
fn note_command_bindings(c: &Command, span: Span, seen: &Seen, bound: &mut HashMap<String, Span>) {
    let mut targets = HashSet::new();
    command_bound_names(c, &mut targets);
    for target in &targets {
        note_binding(target, span, seen, bound);
    }
}

fn note_arith_bindings(e: &ArithExpr, span: Span, seen: &Seen, bound: &mut HashMap<String, Span>) {
    crate::ir::walk_arith_var_writes(e, &mut |name| note_binding(name, span, seen, bound));
}

/// A function's named parameters, which its body's scope starts from
/// (DD#141 rule 8). A name may appear once in the list; `_` discards an
/// actual and is no name, so it may repeat.
fn param_decls(f: &Function, diags: &mut Vec<Diagnostic>) -> Seen {
    let mut seen = Seen::new();
    for p in f.params.iter().filter(|p| !is_discard_binder(&p.name)) {
        if seen.contains_key(&p.name) {
            diags.push(Diagnostic::error_span(
                p.span,
                "SB5049",
                format!(
                    "parameter `{}` appears twice in `{}`'s parameter list — each \
                     parameter needs its own name (DD#86, DD#141 rule 8)",
                    p.name, f.name
                ),
            ));
        } else {
            seen.insert(p.name.clone(), Declared::Parameter(p.span));
        }
    }
    seen
}

fn flag_redecl(
    d: &Declaration,
    span: Span,
    seen: &mut Seen,
    bound: &mut HashMap<String, Span>,
    diags: &mut Vec<Diagnostic>,
) {
    for a in d.assignments.iter().filter(|a| !is_discard_binder(&a.name)) {
        match (seen.get(&a.name), bound.get(&a.name)) {
            (Some(prev), _) => diags.push(redecl_diag(span, &a.name, *prev)),
            (None, Some(prev)) => diags.push(late_decl_diag(span, &a.name, prev.line)),
            (None, None) => {
                seen.insert(a.name.clone(), Declared::of(d, span));
            }
        }
    }
}

/// SB5082 (DD#86): a typed declaration of a name that an earlier binding
/// already introduced. Declarations are collected program-wide, so the
/// declaration used to reach BACKWARDS and retype every earlier read —
/// `x=hello; echo "$x"; int x=7` printed `0`, a value the program never wrote.
fn late_decl_diag(span: Span, name: &str, prev_line: usize) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5082",
        format!(
            "`{name}` was already introduced by an earlier binding (line \
             {prev_line}) — a variable does not change type (DD#86), and this \
             declaration would retype every read above it. Declare `{name}` \
             before its first use, or rename this one"
        ),
    )
}

/// A second declaration of a name in one scope. The advice follows what the
/// first one was: only a variable can take the intended value by assignment.
fn redecl_diag(span: Span, name: &str, prev: Declared) -> Diagnostic {
    let (what, at, advice) = match prev {
        Declared::Variable(at) => (
            "already declared in this scope",
            at,
            format!("Assign to the existing variable with a bare `{name} = …`, or rename this one"),
        ),
        Declared::Const(at) => (
            "already declared in this scope",
            at,
            "It is a `const`, so it cannot be assigned either; rename this one".to_string(),
        ),
        Declared::Parameter(at) => (
            "a parameter of this function",
            at,
            "A parameter cannot be written (DD#141 rule 8); rename this variable".to_string(),
        ),
    };
    Diagnostic::error_span(
        span,
        "SB5049",
        format!(
            "`{name}` is {what} (line {}) — sash has one declaration per name per \
             scope (DD#86). {advice}",
            at.line
        ),
    )
}

/// SB5049 (DD#86): no shadowing. Every name introduced at top level is a
/// **global** — the binding resolver's own set, so a reader target or loop
/// variable counts exactly as a declaration does. A *typed* re-declaration
/// (`str`/`int`/`array`/`map`/`const`) of that name inside a function is a
/// redeclaration error — there is no way to create a local that shadows a
/// global, and the resolver binds such a declaration to the global. A *bare*
/// assignment inside a function writes the global (allowed, and not flagged
/// here).
fn check_no_shadow(program: &Program, diags: &mut Vec<Diagnostic>) {
    let globals = crate::bindings::global_names(program);
    for body in program.bodies() {
        scan_fn_shadow(body, &globals, diags);
    }
}

/// Walk to each function body and scan it for typed declarations that shadow a
/// global. A named parameter is a declaration of its function's scope too
/// (DD#141 rule 8).
fn scan_fn_shadow(stmts: &[Statement], globals: &HashSet<String>, diags: &mut Vec<Diagnostic>) {
    for stmt in stmts {
        scan_stmt_shadow(stmt, globals, diags);
    }
}

fn scan_stmt_shadow(stmt: &Statement, globals: &HashSet<String>, diags: &mut Vec<Diagnostic>) {
    match &stmt.kind {
        StmtKind::Function(f) => {
            let shadows = f
                .params
                .iter()
                .filter(|p| !is_discard_binder(&p.name) && globals.contains(&p.name));
            diags.extend(shadows.map(|p| param_shadow_diag(p.span, &p.name)));
            scan_body_shadow(&f.body, globals, diags)
        }
        _ => {
            for body in stmt.child_bodies() {
                scan_fn_shadow(body, globals, diags);
            }
        }
    }
}

/// Flag every typed declaration in a function body (recursively, including
/// nested functions and control-flow bodies) whose name is a top-level global.
fn scan_body_shadow(stmts: &[Statement], globals: &HashSet<String>, diags: &mut Vec<Diagnostic>) {
    for stmt in stmts {
        if let StmtKind::Declaration(d) = &stmt.kind {
            flag_shadow_decl(d, stmt.span, globals, diags);
        }
        for body in stmt.child_bodies() {
            scan_body_shadow(body, globals, diags);
        }
    }
}

fn flag_shadow_decl(
    d: &Declaration,
    span: Span,
    globals: &HashSet<String>,
    diags: &mut Vec<Diagnostic>,
) {
    for a in &d.assignments {
        if !is_discard_binder(&a.name) && globals.contains(&a.name) {
            diags.push(shadow_diag(span, &a.name));
        }
    }
}

fn shadow_diag(span: Span, name: &str) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5049",
        format!(
            "cannot redeclare global `{name}` inside a function — sash has no variable \
             shadowing (DD#86). Write the global with a bare assignment `{name} = …`, or \
             rename this local so it does not collide with the top-level `{name}`"
        ),
    )
}

/// A parameter cannot become the global it names: the actual would have to
/// write the global, and a parameter is private (DD#141 rule 8).
fn param_shadow_diag(span: Span, name: &str) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5049",
        format!(
            "parameter `{name}` would shadow the global `{name}` — sash has no \
             variable shadowing (DD#86, DD#141 rule 8). Rename the parameter"
        ),
    )
}

/// SB4045: a value-intrinsic (`len`, `sub`, `toupper`, …) invoked via `$( )`
/// with the wrong argument count. Without this, a strict-arity intrinsic
/// (`sub`, `match`, …) whose arity check fails falls through to a bare external
/// command and aborts at runtime ("bare command passed to sash_exec"); a
/// lenient one (`len`) silently ignores extra args. This makes arity a uniform
/// compile-time error.
///
/// A call this arity check admits then meets DD#55 R3
/// ([`inert_capture_discard`]), so a count it rejects draws only SB4045.
/// `arg` and `join` count their operands in later rules (SB5036, SB5040);
/// a lookup's verdict depends on its count and is judged only in its two
/// forms, while `$(- join)` is reported for its `-` first.
fn check_cmdsub_arity(expr: &Expr, diags: &mut Vec<Diagnostic>) {
    let ExprKind::CommandSubstitution(capture) = &expr.kind else {
        return;
    };
    let Some(c) = capture.producer().value_command() else {
        return;
    };
    let ExprKind::Literal(name) = &c.name.kind else {
        return;
    };
    match crate::ssa::value_intrinsic_arity(name) {
        Some(arity) if !arity.contains(&c.args.len()) => {
            diags.push(cmdsub_arity_diag(name, &arity, c.args.len(), c.name.span));
        }
        _ => diags.extend(inert_capture_discard(
            capture.producer().statement(),
            name,
            c,
        )),
    }
}

/// SB4076 (DD#55 R3): `$(- c)`, where the capture consumes `c`'s only result
/// ([`crate::ssa::capture_value_only`]). Located at the `-`, in every placement
/// the capture itself may take.
fn inert_capture_discard(stmt: &Statement, name: &str, c: &Command) -> Option<Diagnostic> {
    use crate::ssa::IntrinsicVerdict;
    if !matches!(stmt.kind, StmtKind::Suppressed(_))
        || !crate::ssa::capture_value_only(name, c.args.len())
    {
        return None;
    }
    let call = crate::transform::expr_handlers::call_spelling(name, c);
    let what = if crate::ssa::intrinsic_verdict(name, 1) == Some(IntrinsicVerdict::Presence) {
        format!("a defaulted `{name}` lookup returns only text")
    } else {
        format!("`{name}` returns only its value")
    };
    Some(Diagnostic::error_span(
        stmt.span,
        "SB4076",
        format!(
            "{what}, which the capture consumes, so `-` has nothing to discard — \
             use `$({call})` without `-`"
        ),
    ))
}

/// The SB4045 text for a value intrinsic called inside `$( )`.
///
/// Two names are both a value intrinsic and a legal statement, and the generic
/// "exact arity" sentence denies the second form exists for either:
///
/// - `$(- match S P)` captures text and discards the boolean; `match S P ARR` fills `ARR`.
/// - `$(keys m)` splats the keys; `keys m k` snapshots them into `k` (DD#75).
///
/// For `match` the misdirection was costly: the repair a reader infers from
/// the generic text is to consume the status (`|| :`), which once compiled and
/// silently captured the empty string. A capture now holds one producer, so
/// SB5113 refuses that list (DD#139) — but a refusal is not the repair either.
/// So each gets text steering to the repair that is actually right.
///
/// The rest (`sub`, `gsub`, `len`, `strlen`) require capture — a bare statement
/// draws SB5073 — so the generic sentence is accurate for them.
fn cmdsub_arity_diag(
    name: &str,
    arity: &RangeInclusive<usize>,
    got: usize,
    span: Span,
) -> Diagnostic {
    if name == "keys" && got == 2 {
        return Diagnostic::error_span(
            span,
            "SB4045",
            "`keys` in `$( )` is the splat form and takes `m` — got 2 \
             arguments. `keys m k` is the statement form: it snapshots the \
             keys into array `k` and produces no output, so `$( )` would \
             capture the empty string. Run it as its own statement, then use \
             `k`"
            .to_string(),
        );
    }
    if name == "match" && got == 3 {
        return Diagnostic::error_span(
            span,
            "SB4045",
            "`match` in `$( )` is the capturing form and takes `S P` — got 3 \
             arguments. `match S P ARR` is the statement form: it fills `ARR` and \
             yields a status, so `$( )` would capture the empty string. Drop `ARR` \
             and use `x=$(- match S P)` to capture text and discard the boolean, \
             or handle both with a capture-condition. To fill `ARR`, use the \
             statement form outside `$( )`"
                .to_string(),
        );
    }
    Diagnostic::error_span(
        span,
        "SB4045",
        format!(
            "`{name}` expects {} but got {got} — a value intrinsic must be \
             called with its exact arity",
            arity_phrase(arity),
        ),
    )
}

/// SB4045 for the sexpr spelling: `(len a)` / `(strlen $s)` inside `$(( … ))`
/// must have the arity and the operand shape the transform can lower.
///
/// Both were silently 0. The transform rebuilds a `Command` from the sexpr
/// args and hands it to the ordinary intrinsic builder; when the rebuild
/// fails it falls back to the *user* int-function path, which finds no body
/// for a name like `strlen` and yields 0. `$(strlen a b)` has reported SB4045
/// all along — only `$(( (strlen a b) ))` was quiet, and the same mistake must
/// not answer to two different codes depending on spelling.
fn check_arith_sexpr_arity(expr: &Expr, diags: &mut Vec<Diagnostic>) {
    let ExprKind::Arithmetic(a) = &expr.kind else {
        return;
    };
    check_arith_const_faults(a, expr.span, diags);
    check_arith_intrinsic_calls(a, expr.span, diags);
}

/// SB4045 for every value-intrinsic call in one arithmetic tree. Shared by the
/// `$(( … ))` value and the `(( … ))` statement, condition and `for` slots:
/// only the value was checked, so `if (( (strlen a b) > 0 ))` reached the
/// transform's arity ICE.
fn check_arith_intrinsic_calls(a: &ArithExpr, span: Span, diags: &mut Vec<Diagnostic>) {
    walk_arith_funccalls(a, &mut |name, args| {
        if let Some(complaint) = arith_intrinsic_complaint(name, args) {
            diags.push(Diagnostic::error_span(span, "SB4045", complaint));
        }
    });
}

/// SB5077 / SB5084: an arithmetic fault the constant folder can prove.
///
/// DD#25 (amended): every arithmetic fault aborts. One that only the
/// *runtime* can see (`int z = 0; $(( 1 / z ))` — there is no
/// const-propagation through variables) aborts there; one the folder can
/// prove is a compile-time error instead, because the compiler already knows
/// the program cannot run. Scope is exactly what the folder proves: literals
/// and operators over literals, through parens.
///
/// Both faults are properties of **the expression as written**, so a proven
/// fault in a ternary branch that would never be taken is still an error —
/// this is not reachability analysis. That was already SB5077's behaviour
/// (`(( x ? 1 : 5 / 0 ))`); the shift check inherits it rather than choosing
/// it, which is the point of sharing one walk.
fn check_arith_const_faults(a: &ArithExpr, span: Span, diags: &mut Vec<Diagnostic>) {
    walk_arith_binops(a, &mut |op, right| {
        if let Some((code, msg)) = const_arith_fault(op, right) {
            diags.push(Diagnostic::error_span(span, code, msg));
        }
    });
}

/// The `(code, message)` for a binary operator whose right operand the folder
/// proves is a fault, or `None` when the operator cannot fault this way or the
/// operand is not provable.
///
/// A compound assignment needs no arm of its own: the parser desugars
/// `x <<= -1` into `Assign { value: BinOp { op: Shl, … } }`, so it arrives
/// here as an ordinary `BinOp`.
fn const_arith_fault(op: IrArithOp, right: &ArithExpr) -> Option<(&'static str, String)> {
    let n = const_eval_arith(right)?;
    let by_zero = |what: &str| {
        Some((
            "SB5077",
            format!("{what} by zero — this program cannot run"),
        ))
    };
    match op {
        IrArithOp::Div if n == 0 => by_zero("division"),
        IrArithOp::Mod if n == 0 => by_zero("modulo"),
        IrArithOp::Shl | IrArithOp::Shr if n < 0 => Some((
            "SB5084",
            format!("negative shift count {n} — this program cannot run"),
        )),
        _ => None,
    }
}

/// Invoke `f(op, right)` for each binary operator in an `ArithExpr` tree.
fn walk_arith_binops(a: &ArithExpr, f: &mut impl FnMut(IrArithOp, &ArithExpr)) {
    match a {
        ArithExpr {
            kind: ArithExprKind::BinOp { left, op, right },
            ..
        } => {
            f(*op, right);
            walk_arith_binops(left, f);
            walk_arith_binops(right, f);
        }
        ArithExpr {
            kind: ArithExprKind::UnaryOp { operand, .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::Paren(operand),
            ..
        } => walk_arith_binops(operand, f),
        ArithExpr {
            kind: ArithExprKind::Assign { value, .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::CompoundAssign { value, .. },
            ..
        } => walk_arith_binops(value, f),
        ArithExpr {
            kind:
                ArithExprKind::Ternary {
                    cond,
                    true_val,
                    false_val,
                },
            ..
        } => {
            walk_arith_binops(cond, f);
            walk_arith_binops(true_val, f);
            walk_arith_binops(false_val, f);
        }
        ArithExpr {
            kind: ArithExprKind::Comma(exprs),
            ..
        } => {
            for e in exprs {
                walk_arith_binops(e, f);
            }
        }
        _ => {}
    }
}

/// Evaluate an `ArithExpr` to a constant, or `None` when it is not
/// compile-time provable.
///
/// The operator semantics are the transform's own `fold_arith_op`, not a
/// second copy — the two must agree about what "the folder proves" means, and
/// sharing the function is the only way to guarantee that. Only the tree walk
/// is local, and it is deliberately the weaker half: anything it declines
/// (variables, expansions, calls) simply reaches the runtime trap, which is
/// still correct, just later.
fn const_eval_arith(a: &ArithExpr) -> Option<i64> {
    use crate::transform::expr_handlers::{fold_arith_op, fold_unary_op, ir_op_to_ssa};
    match a {
        ArithExpr {
            kind: ArithExprKind::Literal(n),
            ..
        } => Some(*n),
        ArithExpr {
            kind: ArithExprKind::Paren(inner),
            ..
        } => const_eval_arith(inner),
        ArithExpr {
            kind: ArithExprKind::BinOp { left, op, right },
            ..
        } => {
            let l = const_eval_arith(left)?;
            let r = const_eval_arith(right)?;
            fold_arith_op(l, r, ir_op_to_ssa(*op))
        }
        // `-x`/`+x`/`!x`/`~x` over a constant is still a constant. Omitting
        // this arm is what let `$(( 5 / (1 + -1) ))` reach the runtime while
        // `$(( 5 / (2 - 2) ))` was SB5077. `UnaryOp` carries no side effect —
        // `x++`/`++x` are separate `PostIncDec`/`PreIncDec` variants, which
        // stay unevaluable here.
        ArithExpr {
            kind: ArithExprKind::UnaryOp { op, operand },
            ..
        } => {
            let v = const_eval_arith(operand)?;
            fold_unary_op(v, *op)
        }
        _ => None,
    }
}

/// The SB4045 complaint for one arith sexpr call, or `None` if it is fine.
///
/// Arity comes from `value_intrinsic_arity`, the same table the `$( )`
/// spelling uses, so `(getpid x)` and `$(getpid x)` cannot answer differently
/// — the sexpr side used to hard-code `len`/`strlen` and let every other
/// intrinsic through with any argument count, which for a nullary one meant
/// falling into the user-int-func path and yielding a silent 0.
///
/// The *operand shape* check is narrower than the arity check on purpose. It
/// asks whether `reconstruct_intrinsic_command` can rebuild the operand as a
/// command argument, which is the question only for the intrinsics that take
/// a **name** (`len a`, `strlen $s`). `wait`'s operand is an ordinary
/// arithmetic value lowered by `arith_to_ssa`, so no shape is out of bounds.
fn arith_intrinsic_complaint(name: &str, args: &[ArithExpr]) -> Option<String> {
    let arity = crate::ssa::value_intrinsic_arity(name)?;
    if !arity.contains(&args.len()) {
        return Some(format!(
            "`{name}` expects {} but got {} — a value intrinsic must be \
             called with its exact arity",
            arity_phrase(&arity),
            args.len()
        ));
    }
    arith_operand_shape_complaint(name, args)
}

/// The operand-shape half of `arith_intrinsic_complaint`, for a call whose
/// arity is already right. Only `len` and `strlen` take a word.
fn arith_operand_shape_complaint(name: &str, args: &[ArithExpr]) -> Option<String> {
    let complaint = crate::ssa::word_operand_complaint(name)?;
    (!arith_intrinsic_operand_ok(&args[0])).then(|| complaint.to_string())
}

/// The operand shapes the transform's `reconstruct_intrinsic_command` rebuilds
/// — asked of the transform itself, so the two cannot drift. This used to be a
/// hand-kept copy of `intrinsic_operand_kind`'s match, Paren recursion and all.
fn arith_intrinsic_operand_ok(a: &ArithExpr) -> bool {
    crate::transform::expr_handlers::intrinsic_operand_kind(a).is_some()
}

/// Does this sexpr argument rebuild to a **literal**, rather than to something
/// that reads a variable?
///
/// Includes the [`is_scalar_operand_intrinsic`] discipline: the same
/// `ArithExpr::Var("a")` rebuilds to `ExprKind::Literal("a")` for both `len`
/// and `strlen`, but it *names a collection* to `len` and *is* the
/// one-character string `"a"` to `strlen`. The shape is shared; the discipline
/// is not.
pub(crate) fn sexpr_arg_is_literal_operand(name: &str, a: &ArithExpr) -> bool {
    is_scalar_operand_intrinsic(name)
        && matches!(
            crate::transform::expr_handlers::intrinsic_operand_kind(a),
            Some(ExprKind::Literal(_))
        )
}

/// The arguments of an arith sexpr `(name args…)`, as reads.
///
/// DD#102 split the int intrinsics into two operand disciplines, and this is
/// one of the places the split has to be re-asked. `len` takes a collection
/// **name**, so `(len a)` reads `a`. `strlen` takes a **value**, so the bare
/// `a` in `(strlen a)` is the one-character string `"a"` and reads nothing —
/// exactly as `$(strlen a)` does, and exactly as `intrinsic_operand_kind`
/// already lowers it.
///
/// Walking every argument as a read regardless is the *pre*-DD#102 model, in
/// which every int intrinsic resolved a name. It had both failure directions:
///
/// - a false positive, `(strlen nosuch)` → SB5031, which DD#102 explicitly
///   retires — "an unknown bare word is a string literal, not a missing
///   variable, so there is nothing to report" — while the word form
///   `$(strlen nosuch)` happily answers 6;
/// - a false negative, because this sink also feeds SB5050: the bare word was
///   credited with a *phantom read*, so `str s=x; echo $(( (strlen s) ))` hid
///   a dead variable that `$(strlen s)` reports.
///
/// `is_scalar_operand_intrinsic` is the canonical list of the value-taking
/// family, shared with SB5070 — which had this very fault, keyed on the family
/// `strlen` had just left, and was repaired on 2026-09-17. Keying off that list
/// rather than naming `strlen` here is what stops a third copy from drifting.
fn check_sexpr_arg_reads(
    name: &str,
    args: &[crate::ir::ArithExpr],
    span: Span,
    known: &HashSet<String>,
    sink: &mut ReadSink,
) {
    for a in args {
        match (name, &a.kind) {
            _ if sexpr_arg_is_literal_operand(name, a) => {}
            // `len` takes a collection *name*: the bare word in `(len f)` is
            // never a nullary call, so it is recorded as the read it is — even
            // when it names a function, which `check_arith_reads` would take
            // for a call and leave to reach the backend (B80).
            ("len", ArithExprKind::Var(operand)) => sink.record(operand, span, known),
            // A compiler-owned callee that yields no int makes the whole form
            // SB4030's, and its bare word means what it means in the word form
            // — the environment name in `(getenv HOME)`, the literal in
            // `(echo x)` — not an arithmetic variable. Read-checked, it put a
            // read rule ahead of the form's own: `(getenv HOME)` was told to
            // "use $(getenv HOME)", and `(echo x)`'s `x` was "assigned
            // nowhere". Dead-var still counts it. A user function is not one
            // of these: DD#58 gives its operands their arithmetic meaning.
            (_, ArithExprKind::Var(operand)) if yields_no_int(name) => sink.collect_only(operand),
            _ => check_arith_reads(a, span, known, sink),
        }
    }
}

/// A compiler-owned sexpr callee that is not an int producer, whose form
/// type_check rejects for the callee alone (SB4030).
fn yields_no_int(name: &str) -> bool {
    use crate::resolve::ArithDenotation as D;
    matches!(
        crate::resolve::arith_denotation(name),
        Some(D::Str | D::Statement)
    )
}

/// SB5070: an array splat in a *scalar* operand of a value intrinsic.
///
/// DD#22/#69 give a splat one argument per element, and `sub`/`gsub`/
/// `toupper`/`tolower`/`basename`/`dirname`/`match` take scalar strings. The
/// splat was instead collapsing to a single joined argument, so
/// `$(gsub @a ":" "-")` silently behaved as `$(gsub "$(join a)" ":" "-")` —
/// arity checked out because the splat is one *syntactic* argument. DD#75
/// makes `$(join a SEP)` the explicit way to ask for a joined string, so the
/// message names it.
///
/// `len`, `join` and `keys` take a collection by name as their first operand,
/// where a splat is SB5062's (`keys @a` is SB5025). `join`'s separator is a
/// value (DD#106), so it is scanned like `rglob`'s directory. `strlen` is
/// **not** in the by-name group — DD#102 made it take a value like `toupper`
/// — so `strlen @a` was the one silent join left.
fn check_cmdsub_splat_operand(
    expr: &Expr,
    collections: &HashSet<String>,
    diags: &mut Vec<Diagnostic>,
) {
    let ExprKind::CommandSubstitution(capture) = &expr.kind else {
        return;
    };
    let producer = capture.producer();
    let Some(c) = producer.value_command() else {
        return;
    };
    let suppressed = matches!(producer.statement().kind, StmtKind::Suppressed(_));
    check_command_splat_operand(c, collections, SplatSite::Capture { suppressed }, diags);
}

/// Where a scalar-operand command stands, which only picks the syntax
/// SB5070's remedy is written in.
#[derive(Clone, Copy)]
enum SplatSite {
    /// `if match S @a`, `cd @a`: the remedy is the bare command.
    Statement,
    /// A `$( )` value. `suppressed` keeps the user's `-`, which a two-result
    /// command needs there (SB4018).
    Capture { suppressed: bool },
}

/// The operand scan shared by both positions a scalar-operand command can
/// occupy.
///
/// Keying this on the `$( )` *syntax* rather than on the command is what let
/// `if match S @a` through: `match` is legal both as a `$( )` value and as a
/// DD#70 must-consume boolean statement, and only the first was scanned. The
/// splat then reached `lower_value` as a scalar and ICEd. `cd` is
/// statement-only and so was never scanned at all.
fn check_command_splat_operand(
    c: &Command,
    collections: &HashSet<String>,
    site: SplatSite,
    diags: &mut Vec<Diagnostic>,
) {
    let ExprKind::Literal(name) = &c.name.kind else {
        return;
    };
    let (first, args) = match name.as_str() {
        "rglob" | "join" => (1, c.args.get(1..2).unwrap_or_default()),
        _ if is_scalar_operand_intrinsic(name) => (0, &c.args[..]),
        _ => return,
    };
    for (index, arg) in (first..).zip(args) {
        let Some(collection) = splat_collection_name(&arg.kind) else {
            continue;
        };
        if !splat_subject_is_collection(collection, collections) {
            continue;
        }
        let remedy = splat_join_remedy(name, collection, index, c.args.len(), site);
        diags.push(Diagnostic::error_span(
            arg.span,
            "SB5070",
            format!(
                "`{name}` takes a string, but `@{collection}` is an array splat — one \
                 argument per element (DD#69), not a joined string. To operate on the \
                 joined text write `{remedy}`; to operate \
                 on each element, loop over `@{collection}`"
            ),
        ));
    }
}

/// The `join` rewrite SB5070 advises, spelled in the caller's syntax: wrapped
/// in `$( )` for the value form, with its `-` if written, and bare for the
/// statement form. The joined text stands at the splat's own position, with a
/// `…` for the arguments written before it and one for any after it (`cd`
/// takes none).
fn splat_join_remedy(
    name: &str,
    collection: &str,
    index: usize,
    nargs: usize,
    site: SplatSite,
) -> String {
    site.spell(format!(
        "{name}{} \"$(join {collection} SEP)\"{}",
        elided_arguments(index > 0),
        elided_arguments(index + 1 < nargs)
    ))
}

/// The `…` a remedy writes for arguments it leaves as they were.
fn elided_arguments(present: bool) -> &'static str {
    if present {
        " …"
    } else {
        ""
    }
}

impl SplatSite {
    /// `command` as written at this site.
    fn spell(self, command: String) -> String {
        match self {
            Self::Statement => command,
            Self::Capture { suppressed: false } => format!("$({command})"),
            Self::Capture { suppressed: true } => format!("$(- {command})"),
        }
    }
}

/// SB5070 in both positions: the `$( … )` value form and the statement form
/// (`cd @a`, `if match S @a`).
///
/// It runs on the bound program, so whether a subject is a collection is
/// decided per lexical identity. A union of source spellings let a function's
/// local `array s` make a sibling function's scalar `@s` an "array splat", and
/// the advised `join s SEP` was itself rejected; SB5079 is that program's
/// diagnostic (journal 701).
pub fn check_collection_splat_operands(program: &Program) -> Vec<Diagnostic> {
    let collections = program_subscriptable_names(program);
    let mut diags = Vec::new();
    for block in program.bodies() {
        check_splat_operands_in(block, None, &collections, &mut diags);
    }
    diags
}

/// Every statement of a body, of its function and control-flow bodies, and
/// every `$( … )` producer. `value` is the enclosing capture's value command, which
/// [`check_cmdsub_splat_operand`] scans with the value form's remedy; only that
/// command is left out of the statement scan, so nothing is reported twice.
/// Any other producer (DD#139) — a function call, an external, a pipeline's
/// stages — is scanned as an ordinary statement; leaving capture bodies
/// unscanned once let a splat inside one reach native lowering and ICE there
/// (journal 701).
fn check_splat_operands_in(
    stmts: &[Statement],
    value: Option<&Command>,
    collections: &HashSet<String>,
    diags: &mut Vec<Diagnostic>,
) {
    for stmt in stmts {
        check_stmt_splat_operands(stmt, value, collections, diags);
    }
}

fn check_stmt_splat_operands(
    stmt: &Statement,
    value: Option<&Command>,
    collections: &HashSet<String>,
    diags: &mut Vec<Diagnostic>,
) {
    if let Some(c) = statement_form_command(stmt, value) {
        check_command_splat_operand(c, collections, SplatSite::Statement, diags);
    }
    crate::ir::walk_own_exprs(stmt, &mut |e| {
        check_cmdsub_splat_operand(e, collections, diags);
    });
    for body in stmt.structural_bodies() {
        check_splat_operands_in(body, value, collections, diags);
    }
    for capture in stmt.captures() {
        let producer = capture.producer();
        check_stmt_splat_operands(
            producer.statement(),
            producer.value_command(),
            collections,
            diags,
        );
    }
}

/// A statement's command, unless it is the capture value command that the
/// `$( … )` form scans instead.
fn statement_form_command<'a>(stmt: &'a Statement, value: Option<&Command>) -> Option<&'a Command> {
    let StmtKind::Command(c) = &stmt.kind else {
        return None;
    };
    (!value.is_some_and(|v| std::ptr::eq(v, c))).then_some(c)
}

/// Whether a splat subject is a collection, and so SB5070's to claim. The
/// DD#100 slots and `args` are collections with no declaration in scope, as in
/// `subscript_subject_is_scalar`.
fn splat_subject_is_collection(name: &str, collections: &HashSet<String>) -> bool {
    collections.contains(name) || is_collection_slot(name) || name == "args"
}

/// The commands whose operands are lowered as **scalar values**, so an array
/// splat in one is never right. `len` / `join` / `keys` are the
/// collection-by-name intrinsics and are deliberately absent; `join`'s
/// separator has its own arm in [`check_command_splat_operand`].
///
/// This is one list for both positions on purpose. `match` is legal as a
/// `$( )` value *and* as a DD#70 boolean statement; `cd` is statement-only.
/// Keeping a second list for the statement half is exactly how the two drift.
///
/// `strlen` belongs here and was missing until 2026-09-17. SB5070 predates
/// DD#102, which moved `strlen` from the name-taking family to the
/// value-taking one — "strlen should behave like toupper" — and this
/// list, keyed on the family `strlen` had just left, was not updated with it.
/// `type_check.rs::string_operand_slots` already grouped it with `toupper`.
fn is_scalar_operand_intrinsic(name: &str) -> bool {
    matches!(
        name,
        "sub" | "gsub" | "toupper" | "tolower" | "strlen" | "basename" | "dirname" | "match" | "cd"
    )
}

/// SB4037 (DD#74): a function used in a boolean context must supply its
/// status via an explicit `return` on every path.
fn check_predicate_definite_return(
    program: &Program,
    functions: &HashSet<String>,
    diags: &mut Vec<Diagnostic>,
) {
    let mut predicate_uses = HashSet::new();
    for body in program.bodies() {
        collect_predicate_uses(body, functions, &mut predicate_uses);
    }
    if predicate_uses.is_empty() {
        return;
    }
    let fn_defs: Vec<_> = program
        .statements
        .iter()
        .filter_map(as_function_def)
        .map(|(f, span)| (f.name.as_str(), span, f.body.as_slice()))
        .collect();
    report_non_returning_predicates(&fn_defs, &predicate_uses, diags);
}

/// SB4037: emit a diagnostic for each predicate-used function whose body does
/// not `return` on every path.
fn report_non_returning_predicates(
    fn_defs: &[(&str, Span, &[Statement])],
    predicate_uses: &HashSet<String>,
    diags: &mut Vec<Diagnostic>,
) {
    for (name, span, body) in fn_defs {
        if predicate_uses.contains(*name) && !body_always_returns(body) {
            diags.push(Diagnostic::error_span(
                *span,
                "SB4037",
                format!(
                    "function `{name}` is used as a predicate but does not `return` on every \
                     path — a function in a boolean context must end each path with an explicit \
                     `return` (a command, `[[ … ]]`, `(( … ))`, or a status code)"
                ),
            ));
        }
    }
}

// ── Statement-level validation ─────────────────────────────────────

fn validate_stmt_ctx(
    stmt: &Statement,
    diags: &mut Vec<Diagnostic>,
    in_condition: bool,
    syntax: Syntax,
) {
    check_slice_result_use(stmt, in_condition, diags);
    match &stmt.kind {
        StmtKind::Command(c) => validate_command(c, stmt.span, diags, syntax),
        StmtKind::Declaration(d) => validate_declaration_stmt(d, stmt.span, in_condition, diags),
        StmtKind::Assignment(a) => validate_assignment_stmt(a, stmt.span, in_condition, diags),
        StmtKind::If(i) => validate_if(i, diags, syntax),
        StmtKind::While(w) => validate_loop(w.loop_parts(), diags, syntax),
        StmtKind::CFor(f) => validate_loop(f.loop_parts(stmt.span), diags, syntax),
        StmtKind::For(f) => validate_for(f, diags, syntax),
        StmtKind::Group(g) => validate_group(g, in_condition, diags, syntax),
        StmtKind::ArithTest(expr) => {
            // SB5007: check arithmetic in context
            validate_arith_context(expr, stmt.span, in_condition, diags);
        }
        StmtKind::Case(c) => {
            check_vacuous_dispatch(c, diags);
            check_dispatch_regex_patterns(c, diags, syntax);
            validate_nested(stmt, in_condition, diags, syntax);
        }
        // Wrappers (List, Pipeline, Subshell, Suppressed, Redirected) and
        // reset-context constructs (Function, Case) — see `validate_nested`.
        _ => validate_nested(stmt, in_condition, diags, syntax),
    }
    // Validate the expressions this statement owns. The walk is deliberately
    // NON-recursive: this function already visits every nested statement (via
    // `validate_nested` / the `If`/`While`/`For`/`Group` arms), so a deep walk
    // here would re-validate every nested expression once per enclosing level
    // and emit each diagnostic depth+1 times (journal 308).
    walk_own_exprs_in_stmt(stmt, &mut |expr, span| validate_expr(expr, span, diags));
    // A capture's producer (DD#139) gets the same validation as a statement
    // written in place. This has to live here rather than in
    // `validate_nested`, because the arms that do NOT reach `validate_nested`
    // — `Command`, `Declaration`, `Assignment`, `ArithTest` — are exactly the
    // ones that most often carry a substitution. `in_condition` resets to
    // false: the producer runs for its output, and the enclosing statement's
    // condition context does not reach it.
    for body in stmt.cmdsub_bodies() {
        validate_children(body, false, diags, syntax);
    }
}

fn check_slice_result_use(stmt: &Statement, in_condition: bool, diags: &mut Vec<Diagnostic>) {
    let (body, suppressed, negated) = stmt.stage_marks();
    let StmtKind::Command(c) = &body.kind else {
        return;
    };
    if expr_literal_str(&c.name) != "slice" {
        return;
    }
    let code = match (suppressed, in_condition || negated) {
        (true, _) => "SB4076",
        (false, true) => "SB4025",
        (false, false) => return,
    };
    diags.push(Diagnostic::error_span(
        stmt.span,
        code,
        "`slice` fills its destination but has no result to test, return or discard".to_string(),
    ));
}

/// DD#70/#71: a typed declaration is a value binding, not a boolean/exit
/// status, so it cannot serve as a condition. Mirrors `validate_assignment_stmt`.
fn validate_declaration_stmt(
    d: &Declaration,
    span: Span,
    in_condition: bool,
    diags: &mut Vec<Diagnostic>,
) {
    if in_condition {
        let is_capture = d
            .assignments
            .iter()
            .any(|a| a.value.as_ref().is_some_and(value_is_capture));
        diags.push(nonstatus_in_condition_diag(
            span,
            "a declaration",
            is_capture,
        ));
    }
    validate_declaration(d, diags);
}

/// Recurse into a wrapper statement's children with the correct condition
/// context. DD#70/#71: the left operand of `&&`/`||` and the operand of `!`
/// are boolean contexts; other wrappers forward `in_condition`; resetters
/// (Function, Case) drop it (via `forwards_condition`).
fn validate_nested(
    stmt: &Statement,
    in_condition: bool,
    diags: &mut Vec<Diagnostic>,
    syntax: Syntax,
) {
    check_lookup_binding_suppression(stmt, diags);
    match &stmt.kind {
        StmtKind::List(l) => {
            let left_cond = matches!(l.op, ListOp::And | ListOp::Or) || in_condition;
            validate_stmt_ctx(&l.left, diags, left_cond, syntax);
            validate_stmt_ctx(&l.right, diags, in_condition, syntax);
            return;
        }
        StmtKind::Pipeline(p) if p.negated => {
            validate_children(&p.commands, true, diags, syntax);
            return;
        }
        // DD#74: `return <producer>` — validate the producer as a condition
        // (a `[[ ]]`/`(( ))`/command status producer, consumed by the return).
        StmtKind::ReturnProducer(inner) => {
            validate_stmt_ctx(inner, diags, true, syntax);
            return;
        }
        _ => {}
    }
    let inner = forwards_condition(stmt) && in_condition;
    // `structural_bodies`, not `child_bodies`: `validate_stmt_ctx`
    // walks the `$( … )` bodies of EVERY statement, wrapper or not.
    // Taking them here too would validate a wrapper's substitution
    // twice and print each of its diagnostics twice.
    for body in stmt.structural_bodies() {
        validate_children(body, inner, diags, syntax);
    }
}

fn validate_children(
    stmts: &[Statement],
    in_condition: bool,
    diags: &mut Vec<Diagnostic>,
    syntax: Syntax,
) {
    for s in stmts {
        validate_stmt_ctx(s, diags, in_condition, syntax);
    }
}

fn check_lookup_binding_suppression(stmt: &Statement, diags: &mut Vec<Diagnostic>) {
    let StmtKind::Suppressed(inner) = &stmt.kind else {
        return;
    };
    if prefixes_lookup_binding(inner) {
        diags.push(Diagnostic::error_span(
            stmt.span,
            "SB4076",
            "`-` cannot discard a binding's result — put it inside a bare lookup \
             capture (`x=$(- arg N)` or `x=$(- getenv NAME)`); a defaulted lookup \
             has no status to discard"
                .to_string(),
        ));
    }
}

fn prefixes_lookup_binding(stmt: &Statement) -> bool {
    match &stmt.stage_body().kind {
        StmtKind::List(list) => prefixes_lookup_binding(&list.left),
        StmtKind::Assignment(_) => {
            let mut found = false;
            crate::ir::walk_all_exprs(stmt, &mut |expr| {
                found |= matches!(
                    &expr.kind,
                    ExprKind::CommandSubstitution(capture)
                        if capture.producer().value_command()
                            .is_some_and(|c| matches!(expr_literal_str(&c.name), "arg" | "getenv"))
                );
            });
            found
        }
        _ => false,
    }
}

/// True for wrapping StmtKinds whose validation context is the
/// same as the wrapper itself: Pipeline, Subshell, Suppressed,
/// Redirected, List. Group is *not* listed here because DD#31
/// requires a per-call inspection; it has its own dedicated arm.
/// Function and Case are *not* listed because their bodies must
/// be validated outside of condition context regardless of the
/// wrapper's own context.
fn forwards_condition(stmt: &Statement) -> bool {
    matches!(
        &stmt.kind,
        StmtKind::Pipeline(_)
            | StmtKind::Suppressed(_)
            | StmtKind::Redirected(_)
            | StmtKind::List(_)
    )
}

fn validate_assignment_stmt(
    a: &Assignment,
    span: Span,
    in_condition: bool,
    diags: &mut Vec<Diagnostic>,
) {
    // SB5007: arithmetic assignment in condition context.
    // The DD#31 comma pattern is handled at the Group level.
    //
    // Names the target and claims no operator: lowering does not preserve
    // the mutation's exact spelling. (This used to
    // call `assign_brief`, which claimed `=` for `x++` and dropped the
    // subscript from `a[0] -= 2`.) The nested form reports identically, via
    // `mutation_target_in` — same message for `if (( x = 5 ))` either way.
    if in_condition && matches!(&a.value.kind, ExprKind::Arithmetic(_)) {
        diags.push(Diagnostic::error_span(
            span,
            "SB5007",
            format!(
                "mutation of {} not allowed in condition (( )) expression context — \
                 use (( )) statement instead",
                crate::ir::mutation_target_brief(&a.name, a.index.is_some())
            ),
        ));
    } else if in_condition && !is_capture_condition_rhs(&a.value) {
        // DD#70/#71: a (non-arith) assignment is a value binding, not a
        // boolean/exit-status — it cannot be a condition. EXCEPTION: a single
        // external `$(cmd)` RHS is the capture-condition form (`if x=$(cmd)`) —
        // the command's status is the condition, its stdout captured into the
        // target (handled in transform::try_capture_condition).
        diags.push(nonstatus_in_condition_diag(
            span,
            "an assignment",
            value_is_capture(&a.value),
        ));
    }
}

/// True when an assignment RHS is the DD#88 capture-condition form
/// (`if x=$(cmd)` / `while x=$(cmd)`), where the command's exit status is the
/// condition and its stdout is captured into the target.
///
/// Qualifying shapes: a single external `$(cmd)`, an all-external pipeline
/// `$(a | b)`, an isolated call `$(exec f)` (DD139 rule 6: the child's status),
/// bare `$(arg N)` / `$(getenv NAME)` (DD101 lookup status),
/// `$(mkdtemp)` / `$(getcwd)` (DD130 rule 7 operational status), or a regex
/// text/boolean capture (DD132). Defaulted lookups and source-discarded
/// results do not qualify, nor does an isolated call's discarded or negated
/// status. Nor do concatenations or literal RHSs.
///
/// Redirects are peeled and not judged here. Whether a redirect leaves the
/// capture with a writer is a property of **every** capture, not of this one
/// position, so it is asked once by [`check_capture_has_writer`].
///
/// `validate` runs BEFORE command resolution, so a bare user-function name
/// passes the external test here; the transform, which has the function table,
/// rejects the residual `$(user_fn)` capture-condition.
fn is_capture_condition_rhs(value: &Expr) -> bool {
    let ExprKind::CommandSubstitution(capture) = &value.kind else {
        return false;
    };
    let producer = capture.producer();
    let stmt = producer.statement();
    if producer.is_isolated() {
        return !producer.status_consumed();
    }
    match &stmt.stage_body().kind {
        StmtKind::Command(c) => {
            is_external_command_head(c) || is_intrinsic_capture_condition(stmt, c)
        }
        // `$(a | b)` — every stage must be an external command.
        StmtKind::Pipeline(p) => {
            p.commands.len() > 1 && p.commands.iter().all(stmt_is_external_command)
        }
        _ => false,
    }
}

fn is_intrinsic_capture_condition(stmt: &Statement, c: &crate::ir::Command) -> bool {
    let ExprKind::Literal(name) = &c.name.kind else {
        return false;
    };
    if matches!(stmt.kind, StmtKind::Suppressed(_)) {
        return false;
    }
    match crate::ssa::intrinsic_verdict(name, c.args.len()) {
        Some(crate::ssa::IntrinsicVerdict::Presence) => true,
        Some(crate::ssa::IntrinsicVerdict::Match | crate::ssa::IntrinsicVerdict::Operation) => {
            crate::ssa::value_intrinsic_arity(name)
                .is_some_and(|arity| arity.contains(&c.args.len()))
        }
        None => false,
    }
}

/// A command whose head is (or resolves to) an external program. `validate`
/// runs BEFORE command resolution, so the name is still bare — use the
/// resolution-time external test (excludes intrinsics + builtins) rather than a
/// post-resolution `/` check. A user function's bare name also passes here (the
/// function table isn't available in `validate`); the transform rejects the
/// `$(user_fn)` capture-condition case (DD#88).
fn is_external_command_head(c: &crate::ir::Command) -> bool {
    matches!(&c.name.kind, ExprKind::Literal(n) if crate::resolve::is_external_looking(n))
}

/// A pipeline stage (peeling `-`/`!`, and any redirect) that is a single
/// external command. The redirect peel matters: `$(a | b 2>f)` is a pipeline
/// of two external commands, and refusing to look past the stage's redirect
/// would make it disagree with `is_capture_condition_rhs`, which peels one off
/// a bare command through the same [`Statement::stage_body`]. Whether a stage
/// redirect *steals the capture* is a separate question, asked of the last
/// stage only (`ir::redirects_preserve_capture`).
fn stmt_is_external_command(stmt: &Statement) -> bool {
    matches!(&stmt.stage_body().kind, StmtKind::Command(c) if is_external_command_head(c))
}

/// DD#70/#71 dual (SB4025): a value binding (assignment / declaration) used
/// where a boolean or exit status is consumed (an `if`/`while`/`until`
/// condition, the left of `&&`/`||`, or the operand of `!`). When the bound
/// value is a command substitution the generic "sequence it" advice is wrong
/// (a failed `$(…)` aborts before any follow-up check), so give honest,
/// capture-specific guidance instead.
fn nonstatus_in_condition_diag(span: Span, what: &str, is_capture: bool) -> Diagnostic {
    let advice = if is_capture {
        format!(
            "{what} captures a value, but a capture-condition needs a status or boolean — a \
             single external command (`if x=$(cmd) {{ … }}`), an isolated call `$(exec f)`, \
             a bare `$(arg N)` or `$(getenv NAME)` lookup, `$(mkdtemp)`, `$(getcwd)`, \
             or a `match`/`sub`/`gsub` capture. Use a direct untyped binding with an available result, not a typed declaration, \
             discarded status, value-only intrinsic or concatenation. Bind it, then test: \
             `x=…; if [[ … ]]`."
        )
    } else {
        format!(
            "{what} is a value binding, not a boolean or exit status — it cannot be used as a \
             condition; sequence it instead (e.g. `x=foo; if …`)"
        )
    };
    Diagnostic::error_span(span, "SB4025", advice)
}

/// True when an assignment/declaration value is (or contains) a command
/// substitution — `out=$(cmd)`, `out="$(cmd)"`, etc.
fn value_is_capture(expr: &Expr) -> bool {
    let mut found = false;
    crate::ir::walk_expr_tree(expr, &mut |e| {
        if matches!(e.kind, ExprKind::CommandSubstitution(_)) {
            found = true;
        }
    });
    found
}

fn validate_if(i: &If, diags: &mut Vec<Diagnostic>, syntax: Syntax) {
    validate_children(&i.condition, true, diags, syntax);
    validate_children(&i.then_body, false, diags, syntax);
    for elif in &i.elif_clauses {
        validate_children(&elif.condition, true, diags, syntax);
        validate_children(&elif.body, false, diags, syntax);
    }
    if let Some(ref else_body) = i.else_body {
        validate_children(else_body, false, diags, syntax);
    }
}

fn validate_loop(w: LoopParts<'_>, diags: &mut Vec<Diagnostic>, syntax: Syntax) {
    check_loop_read_condition(&w.condition, w.until, diags);
    for (body, in_condition) in [
        (w.init, false),
        (w.condition.as_ref(), true),
        (w.body, false),
        (w.update, false),
    ] {
        for s in body {
            validate_stmt_ctx(s, diags, in_condition, syntax);
        }
    }
}

/// SB5069 (DD#99): a loop whose condition is a `read`.
///
/// `read` fills its target from the *whole* stream, so there is no second
/// read for the loop to make — `while read ARR` spins forever on an empty
/// array rather than iterating. The two-argument form (`read $s ARR`) splits
/// a value already in hand, which cannot change between iterations either.
/// `readline v` is the iteration form, and the message names it.
fn check_loop_read_condition(condition: &[Statement], until: bool, diags: &mut Vec<Diagnostic>) {
    let keyword = if until { "until" } else { "while" };
    for stmt in condition {
        let Some(span) = first_read_span(stmt) else {
            continue;
        };
        diags.push(Diagnostic::error_span(
            span,
            "SB5069",
            format!(
                "`{keyword} read …` never terminates — `read` consumes the \
                 whole stream, so the loop has no second read to make. \
                 To iterate one line at a time use `{keyword} readline v`."
            ),
        ));
    }
}

/// The span of the first `read` anywhere inside `stmt`, so the pipeline form
/// (`tr … | read ARR`) is caught as well as the bare one.
fn first_read_span(stmt: &Statement) -> Option<Span> {
    let mut found = None;
    crate::ir::walk_stmt_tree(std::slice::from_ref(stmt), &mut |s| {
        if found.is_none() && is_read_command(s) {
            found = Some(s.span);
        }
    });
    found
}

/// The DD#99 `read` builtin as a statement — the array form (`read ARR`) or
/// the split form (`read $s ARR`). Retired spellings (flags, multi-target)
/// are SB5057's business and are reported there.
fn is_read_command(stmt: &Statement) -> bool {
    let StmtKind::Command(c) = &stmt.kind else {
        return false;
    };
    matches!(&c.name.kind, ExprKind::Literal(n) if n == "read")
}

fn validate_for(f: &For, diags: &mut Vec<Diagnostic>, syntax: Syntax) {
    // Check glob patterns and unquoted expansions in for-loop words
    for w in &f.words {
        check_glob_list_word(w, diags);
        check_for_word(w, diags);
    }
    for s in &f.body {
        validate_stmt_ctx(s, diags, false, syntax);
    }
}

/// Check one for-in source word: glob metacharacters (SB5006) and a source
/// that denotes a single scalar rather than a collection (SB5009).
/// `$@` / `$*` are array splats (handled by the positional/splat passes),
/// not scalars, so they are exempt.
fn check_for_word(w: &Expr, diags: &mut Vec<Diagnostic>) {
    check_unquoted_glob(w, diags);
    if let Some(spelling) = for_source_scalar(w) {
        diags.push(Diagnostic::error_span(
            w.span,
            "SB5009",
            format!(
                "{spelling} in a for-loop is a single scalar, not a collection \
                 — word splitting is eliminated by design, so this could only \
                 ever run one iteration; iterate an array instead \
                 (`for NAME in @ARRAY`), stream a command's output a line at a \
                 time with `CMD | while readline NAME {{ … }}`, split a value \
                 into an array with `if matchall $VALUE '[^ ]+' ARRAY {{ … }}` \
                 (or `read $VALUE ARRAY` on NUL boundaries), or use the value \
                 directly without a loop"
            ),
        ));
    }
}

/// Does this for-in source word denote a **single scalar value** rather than a
/// collection? Returns the spelling to name in the diagnostic.
///
/// DD#28 eliminates word splitting, so a scalar source could only ever run one
/// iteration — the loop is a wrapper around a value the author already holds.
/// **Quoting is not the discriminator.** `"$v"` is as much a scalar as `$v`,
/// yet only the bare form was rejected, so quoting a scalar *granted* the
/// iteration that quoting a collection (`"${a[@]}"`, SB5026) denies.
///
/// Literal words are not scalars in this sense: `for v in a b` is a list, and
/// the one-element `for v in a` is its legitimate degenerate case.
///
/// **Total over `ExprKind` on purpose — do not add a wildcard.** The rule this
/// replaces was keyed on `SimpleExpansion` alone; every other spelling of a
/// scalar fell through, and `$(getcwd)` fell all the way past lowering to a
/// bare `sash_exec` that aborted the compiled program at runtime.
fn for_source_scalar(w: &Expr) -> Option<String> {
    match &w.kind {
        // A word list, of any length — not a scalar.
        ExprKind::Literal(_) | ExprKind::SingleQuoted(_) => None,
        ExprKind::SimpleExpansion(v) => for_source_scalar_simple(v),
        ExprKind::DoubleQuoted(parts) => for_source_scalar_parts(parts, "a quoted concatenation"),
        ExprKind::Concat(parts) => for_source_scalar_parts(parts, "a concatenation"),
        ExprKind::ParameterExpansion(pe) => for_source_scalar_param(pe),
        // One element of an array is a scalar.
        ExprKind::Subscript { name, .. } => Some(format!("`${{{name}[…]}}`")),
        // `$(( … ))` is a number.
        ExprKind::Arithmetic(_) => Some("an arithmetic expansion".to_string()),
        ExprKind::CommandSubstitution(capture) => {
            for_source_scalar_cmdsubst(capture.producer().statement())
        }
        // `$(<file)` is a capture too — the whole file as one value. It used to
        // be exempted as "a stream of lines, like an external command", which
        // was the same line-stream mistake: it already ran exactly one
        // iteration binding the entire file, newlines and all.
        ExprKind::SlurpFile(_) => Some("`$(< …)`".to_string()),
        // Collection literals and a test are not scalar sources; neither is a
        // legal for-in word, and each is rejected by its own rule.
        ExprKind::Array(_) | ExprKind::AssocArray(_) | ExprKind::Test(_) => None,
    }
}

/// `$@` / `$*` are the positional splat; any other name is a scalar variable.
fn for_source_scalar_simple(var: &str) -> Option<String> {
    match var {
        "@" | "*" => None,
        _ => Some(format!("`${var}`")),
    }
}

/// A parameter expansion is a collection only when it carries a splat
/// operator — the `arrvals*` family is the `@a` splat and its dispositions.
/// Every other operator (`:-`, `:?`, `#`, `%`, …) yields one string.
fn for_source_scalar_param(pe: &ParameterExpansion) -> Option<String> {
    let splat = pe
        .operator
        .as_deref()
        .is_some_and(|op| op.starts_with("arrvals") || op.starts_with("arrkeys"));
    match (splat, pe.name.as_str()) {
        (true, _) | (_, "@") | (_, "*") => None,
        _ => Some(format!("`${{{}}}`", pe.name)),
    }
}

/// A quoted or concatenated word is one value built from parts. All-literal
/// parts are a literal word (`"@g"` is the text `@g`); anything else is a
/// scalar. A single part delegates, so `"$@"` and `"${a[@]}"` stay collections
/// — the quoted splat is SB5026's to report, not this rule's.
fn for_source_scalar_parts(parts: &[Expr], joined: &str) -> Option<String> {
    if parts
        .iter()
        .all(|p| matches!(p.kind, ExprKind::Literal(_) | ExprKind::SingleQuoted(_)))
    {
        return None;
    }
    match parts {
        [one] => for_source_scalar(one),
        _ => Some(joined.to_string()),
    }
}

/// A `$( )` for-in source is a **capture** — one scalar value, exactly as
/// `v=$( … )` binds one — so it is a scalar source unless it denotes a
/// collection. Only two intrinsics do: `$(argv …)` and `$(keys m)`.
///
/// **Deny-by-default on purpose.** This rule used to allow by default and
/// reject only [`crate::resolve::is_scalar_value_intrinsic`], so everything
/// else — every external command, builtin, pipeline, statement sequence and
/// user function — fell through the bottom and was lowered as an iterable
/// "line stream". There is no line stream in sash's value model: splitting a
/// capture on newlines is word splitting by another name, which DD#28
/// eliminates. The old lowering also miscompiled three ways (2026-10-02):
/// `$(a; b)` became the pipeline `a | b` so only `b`'s output survived,
/// a `$(a | b)` stage was silently dropped and the loop ran zero times, and
/// `$(f)` on a user function reached `sash_exec` as a bare name and aborted
/// the compiled program at runtime.
///
/// This is the same hole DD#111 found from the other side, and the reason the
/// polarity is now stated as an exception list rather than a rejection list.
fn for_source_scalar_cmdsubst(producer: &Statement) -> Option<String> {
    // `$(argv …)` and `$(keys m)` are the only captures that denote a
    // collection, and each is a legitimate for-in source as a producer.
    if stmt_is_collection_intrinsic(producer) {
        return None;
    }
    let capture = || Some("a command substitution".to_string());
    let StmtKind::Command(c) = &producer.stage_body().kind else {
        return capture();
    };
    let ExprKind::Literal(name) = &c.name.kind else {
        return capture();
    };
    Some(format!("`$({name})`"))
}

/// A capture's producer that is a bare `argv` / `keys` command — the two
/// intrinsics whose capture denotes a collection rather than one value.
/// Looks through `-`, so `$(- argv 1)` is recognised; a redirect never
/// reaches it, because every intrinsic refuses one at parse time (SB4046).
fn stmt_is_collection_intrinsic(stmt: &Statement) -> bool {
    crate::ir::value_command(stmt)
        .is_some_and(|c| crate::resolve::is_collection_intrinsic(expr_literal_str(&c.name)))
}

/// DD#31: a comma expression like `(a=1, x<5)` desugars to a
/// Group whose body is a sequence of mutations followed by a
/// final ArithTest. In condition context, the mutations must
/// validate as *non*-condition (they're statements), while the
/// trailing ArithTest validates as condition. Outside that
/// shape, forward `in_condition` unchanged to every body
/// statement.
fn validate_group(g: &Group, in_condition: bool, diags: &mut Vec<Diagnostic>, syntax: Syntax) {
    let is_comma_pattern = in_condition
        && g.body
            .last()
            .is_some_and(|s| matches!(s.kind, StmtKind::ArithTest(_)));
    if !is_comma_pattern {
        validate_children(&g.body, in_condition, diags, syntax);
        return;
    }
    let last = g.body.len() - 1;
    for (i, s) in g.body.iter().enumerate() {
        validate_stmt_ctx(s, diags, i == last, syntax);
    }
}

// ── SB5001/SB5002/SB4001: command-level rejections ─────────────

fn validate_command(c: &Command, span: Span, diags: &mut Vec<Diagnostic>, syntax: Syntax) {
    let name = expr_literal_str(&c.name);

    check_trap(name, span, diags);
    check_signal(name, c, span, diags);
    check_test_constructs(name, c, span, diags, syntax);
    check_attest_convert_names(name, c, span, diags);
    check_regex_operand(name, c, diags, syntax);
    check_inline_glob(c, diags);
    check_glob_command(name, c, span, diags);
}

/// SB5053/SB5054 (DD#93 Part D): the shape rules for an arith attest predicate.
///
/// SB5054 — a `(( … ))` an attest carries must be `(( TARGET = EXPR ))` with
/// `EXPR` referencing the attested name. A near-miss used to fall through to
/// the generic command path and reach the value lowering as a mutation, which
/// panicked (`unreachable!` in `expr_handlers`); it is a clean error now.
///
/// SB5053 — the names must be distinct. Same-name in-place retype
/// (`attest s (( s = s ))`) is deliberately deferred: the source is a string
/// and the target an int, and collapsing them would retype a live name
/// mid-statement.
fn check_attest_convert_names(name: &str, c: &Command, span: Span, diags: &mut Vec<Diagnostic>) {
    if name != "attest" {
        return;
    }
    let Some((AttestForm::Scalar { var }, AttestPredicate::ArithConvert { target, .. })) =
        classify_attest(&c.args)
    else {
        // Carries a `(( … ))` but does not decode as the form.
        if let Some(miss) = attest_arith_near_miss(c) {
            diags.push(Diagnostic::error_span(span, "SB5054", miss.message()));
        }
        return;
    };
    if var == target {
        diags.push(Diagnostic::error_span(
            span,
            "SB5053",
            format!(
                "attest `(( {target} = {var} ))` needs distinct names — the source is \
                 a string and the target an int; use a different target name"
            ),
        ));
    }
}

/// DD#69 (globs are array sugar): an unquoted `*` glob in command-argument
/// position is a compile error. A glob must go through an array literal
/// (`array a=(*)`) and splat (`@a`) — there is no inline glob expansion.
/// Quoted `"*"` is a literal asterisk and is unaffected.
fn check_inline_glob(c: &Command, diags: &mut Vec<Diagnostic>) {
    let args = match expr_literal_str(&c.name) {
        "glob" => return,
        "rglob" => &c.args[..c.args.len().min(2)],
        "exec" => &c.args[c.args.len().min(1)..],
        _ => &c.args,
    };
    for arg in args {
        if arg_has_unquoted_star(&arg.kind) {
            diags.push(Diagnostic::error_span(
                arg.span,
                "SB5029",
                "inline `*` glob is not allowed in command arguments — use an \
                 array: `array a=(*); … @a` (or quote \"*\" for a literal \
                 asterisk)"
                    .to_string(),
            ));
        }
    }
}

/// True if the word is an unquoted literal (or concatenation with a
/// literal part) containing `*` — i.e. an inline glob attempt.
fn arg_has_unquoted_star(kind: &ExprKind) -> bool {
    match kind {
        ExprKind::Literal(s) => s.contains('*'),
        ExprKind::Concat(parts) => parts
            .iter()
            .any(|p| matches!(&p.kind, ExprKind::Literal(s) if s.contains('*'))),
        _ => false,
    }
}

fn check_glob_command(name: &str, c: &Command, span: Span, diags: &mut Vec<Diagnostic>) {
    let (minimum, message) = match name {
        "rglob" => (
            3,
            "`rglob` expects an array target, a directory and at least one pattern: \
             `rglob ARRAY DIRECTORY REGEX...`",
        ),
        "glob" => (
            2,
            "`glob` expects an array target and at least one pattern: `glob ARRAY PATTERN...`",
        ),
        _ => return,
    };
    if c.args.len() < minimum {
        diags.push(Diagnostic::error_span(span, "SB4045", message.to_string()));
    }
    if name != "glob" {
        return;
    }
    for pattern in c.args.iter().skip(1) {
        let Some(text) = static_pattern_text(pattern) else {
            continue;
        };
        check_glob_pattern(&text, pattern.span, diags);
    }
}

fn check_glob_pattern(pattern: &str, span: Span, diags: &mut Vec<Diagnostic>) {
    if let Err(reason) = crate::glob_pattern::split(pattern.as_bytes()) {
        diags.push(Diagnostic::error_span(span, "SB5006", reason.to_string()));
    }
}

fn check_glob_list_word(word: &Expr, diags: &mut Vec<Diagnostic>) {
    if let Some(pattern) = word.literal_glob() {
        check_glob_pattern(pattern, word.span, diags);
    } else if arg_has_unquoted_star(&word.kind) {
        diags.push(Diagnostic::error_span(
            word.span,
            "SB5029",
            "only a bare literal list word expands a glob; use `glob ARRAY PATTERN...` \
             for a constructed pattern, or quote the star for literal data"
                .to_string(),
        ));
    }
}

fn heredoc_diag(span: Span) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5002",
        "sash has no heredocs or here-strings — pipe the data instead: \
         `printf '…' | consumer` or `echo $x | consumer`"
            .to_string(),
    )
}

/// SB5002: a heredoc, as the command name or any argument, anywhere.
///
/// It runs alone, before every other check. A heredoc leaks its body lines
/// into the token stream as bare commands and its `__HEREDOC__` marker into a
/// command head, so a later check would report that cascade instead: SB5011
/// naming the internal sentinel, or SB5113 on a capture the body lines turned
/// into a statement list.
pub(crate) fn check_heredocs(program: &Program) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for body in program.bodies() {
        walk_stmt_tree(body, &mut |stmt| diags.extend(heredoc_in(stmt)));
    }
    diags
}

/// SB5002 for `stmt`, if it is a command that holds a heredoc's marker.
fn heredoc_in(stmt: &Statement) -> Option<Diagnostic> {
    let StmtKind::Command(c) = &stmt.kind else {
        return None;
    };
    let marker = |e: &Expr| matches!(&e.kind, ExprKind::Literal(s) if s == "__HEREDOC__");
    (marker(&c.name) || c.args.iter().any(marker)).then(|| heredoc_diag(stmt.span))
}

/// SB4001: reject dynamic-execution builtins.
fn check_dynexec(name: &str, span: Span, diags: &mut Vec<Diagnostic>) -> bool {
    if name == "eval" || name == "source" || name == "." || name == "command" {
        diags.push(Diagnostic::error_span(
            span,
            "SB4001",
            format!(
                "`{name}` is rejected — sash forbids dynamic command execution; a program's \
                 behavior is fixed at compile time and there is no runtime interpreter to run \
                 constructed code"
            ),
        ));
    } else if name == "coproc" {
        diags.push(Diagnostic::error_span(
            span,
            "SB4001",
            "sash has no `coproc` — asynchronous coprocesses are outside its model".to_string(),
        ));
    } else {
        return false;
    }
    true
}

/// SB4043 (DD#56): `trap` is not part of native sash. The signal model is the
/// `signal N {IGN,DFL,FLAG,EXIT}` builtin plus the `EXIT { }` handler; the
/// converter rewrites bash `trap` to those. Reject a hand-written `trap`,
/// pointing at the native forms.
fn check_trap(name: &str, span: Span, diags: &mut Vec<Diagnostic>) {
    if name == "trap" {
        diags.push(Diagnostic::error_span(
            span,
            "SB4043",
            "`trap` is not part of sash — use the `signal` builtin \
             (`signal N IGN|DFL|FLAG|EXIT`) and `EXIT { }` (DD#56/DD#128); \
             the converter rewrites bash `trap` to these"
                .to_string(),
        ));
    }
}

/// The dispositions `signal` accepts (DD#56).
const SIGNAL_DISPOSITIONS: [&str; 4] = ["IGN", "DFL", "FLAG", "EXIT"];

/// A signal the kernel will actually let a program catch or ignore. 9 (KILL)
/// and 19 (STOP) are excluded by the kernel itself, so registering a
/// disposition for either is a promise the program cannot keep.
fn catchable_signum(n: i64) -> bool {
    (1..=64).contains(&n) && n != 9 && n != 19
}

/// SB4059/SB4060/SB4061/SB4062 (DD#56): the shape rules for `signal`.
///
/// Every malformed spelling used to compile clean and silently do nothing.
/// `handle_signal` gated on `args.len() >= 2`, parsed the number with
/// `unwrap_or(0)`, tested `signum > 0`, and matched the disposition with a
/// bare `_ => {}` — four silent drops in one function. `signal TERM IGN`, the
/// bash spelling and the one `check_trap`'s own message all but invites, was a
/// no-op; so were `signal 2`, `signal 2 BOGUS`, `signal 9 IGN` and
/// `signal $n EXIT`.
fn check_signal(name: &str, c: &Command, span: Span, diags: &mut Vec<Diagnostic>) {
    if name != "signal" {
        return;
    }
    if c.args.len() != 2 {
        diags.push(Diagnostic::error_span(
            span,
            "SB4059",
            format!(
                "`signal` takes exactly two arguments, a number and a \
                 disposition (`signal N IGN|DFL|FLAG|EXIT`, DD#56) — found {}",
                c.args.len()
            ),
        ));
        return;
    }
    check_signum_arg(&c.args[0], diags);
    check_disposition_arg(&c.args[1], diags);
}

/// SB4060/SB4061: the number a `signal` declaration names.
fn check_signum_arg(arg: &Expr, diags: &mut Vec<Diagnostic>) {
    if !matches!(arg.kind, ExprKind::Literal(_)) {
        diags.push(Diagnostic::error_span(
            arg.span,
            "SB4060",
            "a `signal` number must be an integer literal, not an expansion — \
             the compiler resolves the `EXIT` check-point set at compile time, \
             so it has to know the number then (DD#56)"
                .to_string(),
        ));
        return;
    }
    let text = expr_literal_str(arg);
    match text.parse::<i64>() {
        Ok(n) if catchable_signum(n) => {}
        Ok(n) => diags.push(Diagnostic::error_span(
            arg.span,
            "SB4061",
            format!(
                "signal {n} cannot be caught or ignored — `signal` accepts 1-64 \
                 apart from 9 (KILL) and 19 (STOP), which the kernel never \
                 delivers to a handler (DD#56)"
            ),
        )),
        Err(_) => diags.push(Diagnostic::error_span(
            arg.span,
            "SB4060",
            format!(
                "`{text}` is not a signal number — sash does not know signal \
                 names (DD#56); write the number, or define a GPP macro for it \
                 (`#define TERM 15`)"
            ),
        )),
    }
}

/// SB4062: the disposition a `signal` declaration names.
fn check_disposition_arg(arg: &Expr, diags: &mut Vec<Diagnostic>) {
    let text = expr_literal_str(arg);
    if SIGNAL_DISPOSITIONS.contains(&text) {
        return;
    }
    let shown = if matches!(arg.kind, ExprKind::Literal(_)) {
        format!("`{text}`")
    } else {
        "an expansion".to_string()
    };
    diags.push(Diagnostic::error_span(
        arg.span,
        "SB4062",
        format!(
            "{shown} is not a signal disposition — `signal` takes one of IGN, \
             DFL, FLAG or EXIT (DD#56)"
        ),
    ));
}

/// SB5019/SB5023: numeric test ops + literal regex validation inside `[[ ]]`.
fn check_test_constructs(
    name: &str,
    c: &Command,
    span: Span,
    diags: &mut Vec<Diagnostic>,
    syntax: Syntax,
) {
    // `attest` carries its predicate as a `Test` arg exactly like `[[ ]]`, so
    // the same operator rules have to apply to both. Without `attest` here,
    // `attest x [[ -v $x ]]` (and the DD#93 Part B shorthand `attest x -v`)
    // slipped past SB5028 and reached codegen, which has no lowering for
    // -v/-o/-R and panics — a user-reachable ICE.
    if name != "[[" && name != "attest" {
        return;
    }
    for arg in &c.args {
        let ExprKind::Test(test) = &arg.kind else {
            continue;
        };
        check_unsupported_test_ops(test, diags);
        check_vacuous_test(test, diags);
        check_test_regex_patterns(test, span, diags, syntax);
    }
}

fn validate_declaration(d: &Declaration, diags: &mut Vec<Diagnostic>) {
    // SB4064: the initializer's shape must match the declared kind.
    check_decl_value_shape(d, diags);
    // SB4031 (DD#33): a map literal must use the `[key]=value` form.
    if d.flags.iter().any(|f| f == "-A") {
        for a in &d.assignments {
            reject_flat_map_literal(a, diags);
        }
    }
    // SB4026 (Policy A): an `int`/`const` initializer that is a decimal
    // literal must fit i64. (Arith literals are range-checked in the arith
    // parser; this is the non-arith `int x=NNN` path. i64::MIN works because
    // the `-` is part of the literal here, unlike in arithmetic.)
    if matches!(d.var_type, VarType::Int) {
        check_int_literal_range(d, diags);
    }
}

/// SB4064: a declaration's initializer must have the shape of the kind being
/// declared — a collection literal for `array`/`map`, and anything but one for
/// a scalar.
///
/// Nothing checked this before 2026-09-22, in either direction, and both
/// directions were broken:
///
/// * `array a=x` (and `array a=""`, `map m=v`, `array a=$(echo x)`) stored a
///   *scalar* into a collection slot. It compiled clean and **segfaulted** on
///   the first read; `len a` returned uninitialised memory rather than
///   faulting. bash reads `declare -a a=x` as `a[0]=x`, but sash has no
///   implicit one-element promotion, so the value simply never matched the
///   slot.
/// * `str s=(x)` accepted an array literal into a scalar and silently produced
///   the empty string (bash yields `x`).
///
/// A named-array splat passes, because it is the DD#99 map-from-array form
/// (`map m=@{a:-}`) and [`check_declaration_splats`] owns every declaration
/// whose value is one. Any other parameter expansion is a scalar value, judged
/// here exactly as `$y` is.
fn check_decl_value_shape(d: &Declaration, diags: &mut Vec<Diagnostic>) {
    let kind = decl_target_kind(d);
    for a in &d.assignments {
        if let Some(diag) = decl_shape_diag(a, kind) {
            diags.push(diag);
        }
    }
}

/// What kind of thing an assignment's value denotes.
///
/// `Splat` is a named-array splat (`@a`, `@{a:…}`) and nothing else. It is
/// none of the literals: `map m=@{a:-}` is the DD#99 fill-from-array form,
/// whose rules are [`check_declaration_splats`]'s on a declaration and
/// `assignment_splat_diag`'s on a statement, so it passes through here
/// untouched.
///
/// Every other parameter expansion is a `Scalar`. `${y}`, `${y:-z}` and
/// `${y:!}` each yield one string, exactly as `$y` does. They used to be
/// classified by their AST variant instead, as `Splat`, so `array a=${y:-z}`
/// passed both SB4064 and SB5090, compiled clean, and `len a` read
/// uninitialised memory (journal 702).
///
/// An array literal and a map literal are **separate** shapes. Folding them
/// into one `Collection` was DD#117's own blind spot: `array a=([b]=2)` and
/// `map m=(x y)` each matched "collection into collection" and passed, and the
/// first silently produced an empty array.
enum InitShape {
    ArrayLit,
    AssocLit,
    Scalar,
    Splat,
}

fn init_shape(value: &Expr) -> InitShape {
    match &value.kind {
        ExprKind::Array(_) => InitShape::ArrayLit,
        ExprKind::AssocArray(_) => InitShape::AssocLit,
        _ if is_named_array_splat(value) => InitShape::Splat,
        _ => InitShape::Scalar,
    }
}

/// The kind a name holds: what its declaration introduced.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TargetKind {
    Array,
    Map,
    Scalar,
}

/// The kind a declaration introduces, read from its flags.
fn decl_target_kind(d: &Declaration) -> TargetKind {
    if d.flags.iter().any(|f| f == "-A") {
        TargetKind::Map
    } else if d.flags.iter().any(|f| f == "-a") {
        TargetKind::Array
    } else {
        TargetKind::Scalar
    }
}

/// A collection declaration's head as written, through its `=`: `array x=`,
/// `int array x=`, `map y=` or `int map y=`, the only four (DD#76).
fn collection_decl_head(d: &Declaration, name: &str) -> String {
    let int = if d.var_type == VarType::Int {
        "int "
    } else {
        ""
    };
    let structure = if decl_target_kind(d) == TargetKind::Map {
        "map"
    } else {
        "array"
    };
    format!("{int}{structure} {name}=")
}

/// The sentence for a value whose shape contradicts its target's kind, or
/// `None` when the two agree.
///
/// Shared by the declaration rule (SB4064) and the statement rule (SB5090), so
/// that `array a=x` and a later `a=x` cannot drift apart. They are one mistake
/// written in two places, and DD#117 only ever reached the first.
///
/// `lhs` is the assignment's head as written (`a=`, `a+=`), so the advice
/// keeps the author's operator.
///
/// **Total over `(TargetKind, InitShape)` on purpose — do not add a wildcard.**
/// The pair is the whole rule; a `_` arm here is a silent accept.
fn shape_mismatch_msg(name: &str, lhs: &str, kind: TargetKind, value: &Expr) -> Option<String> {
    match (kind, init_shape(value)) {
        (TargetKind::Array, InitShape::Scalar) => Some(format!(
            "`{name}` is an array, so its value must be a `( … )` literal — a \
             scalar does not become a one-element collection in sash; write \
             `{lhs}({})` if that is what you meant",
            decl_value_brief(value),
        )),
        (TargetKind::Array, InitShape::AssocLit) => Some(format!(
            "`{name}` is an array, so its value must be a `( … )` list of \
             elements — `([key]=value)` pairs need a `map`"
        )),
        (TargetKind::Map, InitShape::Scalar) => Some(format!(
            "`{name}` is a map, so its value must be a `([key]=value)` literal \
             — a scalar does not become a one-element collection in sash"
        )),
        (TargetKind::Map, InitShape::ArrayLit) => Some(format!(
            "`{name}` is a map, so its value must be a `([key]=value)` literal \
             — a flat `( … )` list carries no keys"
        )),
        (TargetKind::Scalar, InitShape::ArrayLit | InitShape::AssocLit) => Some(format!(
            "`{name}` is a scalar, so its value cannot be a `( … )` collection \
             literal — declare it with `array` or `map` to hold several values"
        )),
        (TargetKind::Array, InitShape::ArrayLit)
        | (TargetKind::Map, InitShape::AssocLit)
        | (TargetKind::Scalar, InitShape::Scalar)
        | (TargetKind::Array, InitShape::Splat)
        | (TargetKind::Map, InitShape::Splat)
        | (TargetKind::Scalar, InitShape::Splat) => None,
    }
}

/// `Some(diag)` when the initializer's shape contradicts the declared kind.
fn decl_shape_diag(a: &DeclAssignment, kind: TargetKind) -> Option<Diagnostic> {
    let value = a.value.as_ref()?;
    // `array a=$(argv …)` and `array k=$(keys m)` are splats, not scalars, and
    // SB5025 says something SB4064 cannot: name the out-param fill (`argv a`,
    // `keys m k`). SB4064's own advice — "write `a=(…)`" — is actively wrong
    // there, because `array a=($(argv 1))` is rejected in turn (SB5021/SB5025).
    // SB4064 runs in an earlier phase that exits before SB5025's, so deferring
    // is what keeps the better diagnostic reachable at all. A keys operand
    // that is not a bare name is deferred too: SB5062 names that mistake.
    if kind != TargetKind::Scalar && is_array_splat_source(value) {
        return None;
    }
    // `map m=(x y)` is SB4031's (DD#33), which names the `[key]=value` form the
    // author has to write. It runs in this same phase, so reporting both would
    // double up on a single mistake.
    if kind == TargetKind::Map && matches!(init_shape(value), InitShape::ArrayLit) {
        return None;
    }
    let msg = shape_mismatch_msg(&a.name, &format!("{}=", a.name), kind, value)?;
    Some(Diagnostic::error_span(value.span, "SB4064", msg))
}

/// How to echo a rejected scalar initializer back in the SB4064 hint. A plain
/// literal is quoted as written; anything else is named by shape, since
/// splicing a command substitution into the hint would suggest it is valid
/// inside the parentheses when its own rules still apply.
fn decl_value_brief(value: &Expr) -> String {
    match &value.kind {
        ExprKind::Literal(s) if !s.is_empty() => s.clone(),
        _ => "…".to_string(),
    }
}

/// SB5090/SB5091: an assignment's value must have the shape of the target's
/// kind, and a map has no append position.
///
/// This is DD#117's rule one statement later. DD#117 settled the *declaration*
/// (`array a=x` is SB4064) and explicitly left append "available as a
/// statement, once the name is declared" — but gave the statement no shape
/// rule at all, and nothing else had one either. The same mistake a line down
/// was still a segfault:
///
/// ```text
/// array a=(x)
/// a=y            # scalar into a collection slot → SIGSEGV, len a == 0
/// a+=$(echo hi)  # likewise
/// map m=([k]=1)
/// m=(y)          # silently emptied the map
/// m+=([j]=2)     # reached codegen as an ICE
/// ```
///
/// Fifteen spellings were wrong: seven faulted, seven wrote nothing and said
/// nothing, one ICEd. They survived because every one of them is a spelling no
/// spec had ever written — the same reason DD#117's cases survived.
///
/// A map is rejected for `+=` (SB5091) rather than given bash's merge
/// semantics. DG, 2026-10-08: favour clarity over compatibility — a map has no
/// end to append to, and `m[key]=value` says what the author means.
pub fn check_assign_value_shape(program: &Program) -> Vec<Diagnostic> {
    let mut kinds = HashMap::new();
    let mut filled = HashSet::new();
    for block in program_blocks(program) {
        crate::type_check::collect_collection_kinds(block, &mut kinds);
        collect_auto_collection_targets(block, &mut filled);
    }
    let mut diags = Vec::new();
    let mut visit = |stmt: &Statement| diags.extend(statement_shape_diag(stmt, &kinds, &filled));
    for block in program_blocks(program) {
        crate::ir::walk_stmt_tree(block, &mut visit);
    }
    diags
}

/// `check_assign_value_shape`'s judgment of one statement, given the
/// program's declared collection kinds and its fill targets.
fn statement_shape_diag(
    stmt: &Statement,
    kinds: &HashMap<String, bool>,
    filled: &HashSet<String>,
) -> Option<Diagnostic> {
    let StmtKind::Assignment(a) = &stmt.kind else {
        return None;
    };
    // Slots need the type checker's per-function signature. A fill target
    // needs its binding order: `keys m b; b=x` writes a scalar into the
    // array `keys` made, while `b=x; keys m b` is a type change at the
    // fill (DD#86). Only the type checker knows which bound `b` first.
    if is_collection_slot(&a.name) || (filled.contains(&a.name) && !kinds.contains_key(&a.name)) {
        return None;
    }
    let is_map = |name: &str| kinds.get(name) == Some(&true);
    assign_shape_diag(a, kinds.get(&a.name).copied(), is_map)
}

/// `Some(diag)` when a statement assignment's value contradicts the target's
/// checked kind, including the current function's collection-slot signature.
/// `is_map` answers for a splat's source, which SB5061 words differently.
pub(crate) fn assign_shape_diag(
    a: &Assignment,
    collection: Option<bool>,
    is_map: impl Fn(&str) -> bool,
) -> Option<Diagnostic> {
    // `a[i]=v` assigns to a *cell*, and a scalar is exactly what belongs
    // there. The kind of the collection says nothing about the cell's value.
    if a.index.is_some() {
        return None;
    }
    let kind = assign_target_kind(collection);
    match (kind, &a.op, named_splat(&a.value)) {
        (TargetKind::Map, AssignOp::Append, _) => Some(map_append_diag(a)),
        (_, _, Some(pe)) => assignment_splat_diag(a, pe, kind, is_map),
        _ if assign_shape_deferred(kind, &a.value) => None,
        _ => shape_mismatch_msg(&a.name, &assign_lhs(a), kind, &a.value)
            .map(|msg| Diagnostic::error_span(a.value.span, "SB5090", msg)),
    }
}

/// The head of a statement assignment as written: `name=` or `name+=`.
fn assign_lhs(a: &Assignment) -> String {
    match a.op {
        AssignOp::Append => format!("{}+=", a.name),
        AssignOp::Set | AssignOp::Arith(_) => format!("{}=", a.name),
    }
}

/// The kind a name holds. A name absent from the program's collection
/// declarations is a scalar; SB5049 rejects a name that is both.
fn assign_target_kind(collection: Option<bool>) -> TargetKind {
    match collection {
        Some(true) => TargetKind::Map,
        Some(false) => TargetKind::Array,
        None => TargetKind::Scalar,
    }
}

/// A named splat as the whole value of a statement assignment. A map takes
/// one that states its odd-count disposition (DD#99, SB5058), and so does a
/// slot whose kind is unknown because its function is never called. An array
/// never takes one (SB5061), and a scalar holds one string (SB5025).
fn assignment_splat_diag(
    a: &Assignment,
    pe: &ParameterExpansion,
    kind: TargetKind,
    is_map: impl Fn(&str) -> bool,
) -> Option<Diagnostic> {
    match (kind, &a.op) {
        (TargetKind::Array, AssignOp::Set | AssignOp::Append) => Some(array_from_splat_diag(
            a.value.span,
            &assign_lhs(a),
            pe,
            is_map(&pe.name),
        )),
        (TargetKind::Map, AssignOp::Set) => map_splat_disposition_diag(a, pe),
        (TargetKind::Scalar, AssignOp::Set) if is_collection_slot(&a.name) => {
            map_splat_disposition_diag(a, pe)
        }
        _ => Some(named_splat_scalar_diag(a.value.span)),
    }
}

/// SB5058 when a map-building splat states no disposition.
fn map_splat_disposition_diag(a: &Assignment, pe: &ParameterExpansion) -> Option<Diagnostic> {
    (pe.operator.as_deref() == Some("arrvals"))
        .then(|| map_disposition_diag(a.value.span, &pe.name, &a.name))
}

/// Shapes SB5090 leaves to a diagnostic that says more than it can.
fn assign_shape_deferred(kind: TargetKind, value: &Expr) -> bool {
    // A scalar given a collection literal is SB5055's: it names the
    // declaration the author is missing, not the shape they wrote.
    if kind == TargetKind::Scalar {
        return true;
    }
    // SB5025 owns argv and keys splats and names their out-param fills.
    is_array_splat_source(value)
}

/// SB5091: `+=` on a map. DG, 2026-10-08 — a map has no end to append to, and
/// `m[key]=value` is the spelling that already works.
fn map_append_diag(a: &Assignment) -> Diagnostic {
    Diagnostic::error_span(
        a.value.span,
        "SB5091",
        format!(
            "`{name}` is a map, which has no append position — assign to a \
             key instead: `{name}[key]=value`",
            name = a.name,
        ),
    )
}

/// SB4026: reject an out-of-range decimal literal assigned to an int var.
fn check_int_literal_range(d: &Declaration, diags: &mut Vec<Diagnostic>) {
    for a in &d.assignments {
        let Some(value) = &a.value else {
            continue;
        };
        let ExprKind::Literal(s) = &value.kind else {
            continue;
        };
        if int_literal_out_of_range(s) {
            diags.push(Diagnostic::error_span(
                value.span,
                "SB4026",
                format!("integer literal out of range: {s}"),
            ));
        }
    }
}

/// True when `s` is a decimal integer literal (optional leading `-`,
/// then ASCII digits) whose magnitude does not fit i64. Non-integer
/// strings (identifiers, hex like `0xFF`, empty) are NOT flagged here.
fn int_literal_out_of_range(s: &str) -> bool {
    let body = s.strip_prefix('-').unwrap_or(s);
    !body.is_empty() && body.bytes().all(|b| b.is_ascii_digit()) && s.parse::<i64>().is_err()
}

/// SB4031 (DD#33): a flat `(a 1 b 2)` list parses as an indexed-array
/// literal, silently building an N-element array instead of a map — so a
/// `map` whose initializer is a non-empty plain `Array` is rejected. The
/// `[key]=value` form parses as `AssocArray` and an empty `()` is allowed.
fn reject_flat_map_literal(a: &DeclAssignment, diags: &mut Vec<Diagnostic>) {
    let Some(value) = &a.value else {
        return;
    };
    let ExprKind::Array(elems) = &value.kind else {
        return;
    };
    if elems.is_empty() {
        return;
    }
    diags.push(Diagnostic::error_span(
        value.span,
        "SB4031",
        format!(
            "map `{}` must use the [key]=value form \
             (e.g. `map {}=([k]=v …)`) — a flat list is not a map literal",
            a.name, a.name,
        ),
    ));
}

fn validate_expr(expr: &Expr, _parent_span: Span, diags: &mut Vec<Diagnostic>) {
    match &expr.kind {
        ExprKind::Array(elems) => {
            check_retired_regex_filter(elems, diags);
            for word in elems {
                check_glob_list_word(word, diags);
            }
        }
        ExprKind::CommandSubstitution(capture) => {
            check_capture_has_writer(capture.producer().statement(), expr.span, diags)
        }
        _ => {}
    }
}

/// SB4075 (DD#88, DG 2026-10-12): a `$( … )` capture must still have something
/// writing to it.
///
/// Inside a substitution the body starts with fd 1 attached to the capture
/// pipe. A redirect can move that pipe around, and the capture is only
/// meaningful while *some* fd still holds it:
///
/// - `$(cmd 2>/dev/null)` — fd 1 untouched, the capture reads stdout. Fine.
/// - `$(cmd 2>&1 >f)` — fd 2 takes the pipe, then fd 1 goes to the file, so
///   the capture reads *stderr*. That is the whole point of the idiom, and it
///   is the case DG named when settling the rule. Fine.
/// - `$(cmd >f)` — the pipe is abandoned, so the capture is unconditionally
///   empty. **Rejected**, as is `$(cmd >f 2>&1)` (fd 2 dups the file, not the
///   pipe) and `$(cmd &>f)`, which the parser desugars to a plain `>f`.
///
/// Scoped to the whole language rather than to the capture-condition that
/// exposed it: an abandoned capture is nonsense wherever it is written, and
/// `a=$(cmd >f)` is the same mistake as `if a=$(cmd >f)`.
///
/// The capture's one producer (DD#139) is the only writer it can have, so it
/// is the only statement asked.
fn check_capture_has_writer(producer: &Statement, span: Span, diags: &mut Vec<Diagnostic>) {
    if stmt_can_write_capture(producer, Vec::new()) {
        return;
    }
    diags.push(Diagnostic::error_span(
        span,
        "SB4075",
        "this redirect sends the command's output somewhere else, leaving the `$( … )` capture \
         with nothing to read — it could only ever produce the empty string. Run the command on \
         its own if you want the redirect (`cmd >file`), or keep the capture fed by redirecting \
         the other stream into it (`$(cmd 2>&1 >file)`)"
            .to_string(),
    ));
}

/// Could this statement still write to the enclosing `$( … )`'s capture, given
/// the redirects `applied` already in force?
///
/// **Total over `StmtKind` on purpose — do not add a wildcard.** The `true`
/// arms are not a catch-all: each one is a claim that the form either writes
/// the capture directly or hides its writer somewhere this walk does not look,
/// and a new statement form has to make that claim for itself rather than
/// inheriting a silent "no".
fn stmt_can_write_capture<'a>(
    stmt: &'a Statement,
    mut applied: Vec<&'a crate::ir::Redirect>,
) -> bool {
    let (body, redirects) = stmt.stage_body_and_redirects();
    applied.extend(redirects);
    match &body.kind {
        StmtKind::Command(_) => crate::ir::redirects_preserve_capture(applied),
        // A pipeline's capture is written by its LAST stage. An earlier stage's
        // `>f` steals its own stdout from the next pipe, not from us.
        StmtKind::Pipeline(p) => match p.commands.last() {
            Some(last) => stmt_can_write_capture(last, applied),
            None => true,
        },
        // A `true` here once answered for a last stage's `!`, which the old
        // private peel did not look through, so `$(a | ! b >f)` escaped SB4075.
        StmtKind::Suppressed(_) | StmtKind::Negated(_) | StmtKind::Redirected(_) => {
            unreachable!("`stage_body_and_redirects` peels `-`, `!` and redirects")
        }
        // Writers hidden inside a body this walk does not enter. A redirect on
        // one branch says nothing about the others, and SB4021 already rejects
        // a redirect on the compound itself — so never claim the capture is
        // abandoned on their account.
        StmtKind::If(_)
        | StmtKind::While(_)
        | StmtKind::CFor(_)
        | StmtKind::For(_)
        | StmtKind::Case(_)
        | StmtKind::Group(_)
        | StmtKind::List(_)
        | StmtKind::ReturnProducer(_) => true,
        // No output of their own, so they neither feed nor abandon a capture.
        // `true` keeps them from being read as "the capture is dead": a body
        // of `$(x=1)` is an empty capture for reasons that are not this rule's.
        StmtKind::Assignment(_)
        | StmtKind::Declaration(_)
        | StmtKind::Function(_)
        | StmtKind::ArithTest(_) => true,
    }
}

/// SB5075 (DD#108): the `arr=(GLOB =~ 're')` regex-filter shorthand is retired.
///
/// It was a list literal whose meaning depended on its own contents, which is
/// the one thing a list must never be. `(* =~ re)` filtered; `(x =~ y)` was a
/// plain three-element array; `(* =~ a b)` silently became a four-element one,
/// with no diagnostic for the difference. Quoting could not disambiguate it
/// either — `(* =~ re)`, `(* '=~' re)`, `('*' =~ re)` and `("*" =~ re)` all
/// desugared identically — so making quotes the escape would have meant
/// letting quotes change a list's *arity and meaning* rather than a value.
/// That is precisely the bash misfeature the subset exists to avoid.
///
/// The loop expresses it directly and, unlike the shorthand, names what it
/// matches, so there is no basename-versus-path ambiguity to resolve.
///
/// A **quoted** `=~` stays legal: it is an ordinary string element, and the
/// message names it as the escape.
fn check_retired_regex_filter(elems: &[Expr], diags: &mut Vec<Diagnostic>) {
    for e in elems {
        if !matches!(&e.kind, ExprKind::Literal(s) if s == "=~") {
            continue;
        }
        diags.push(Diagnostic::error_span(
            e.span,
            "SB5075",
            "the `arr=(GLOB =~ 're')` regex-filter shorthand is retired — \
             build the array with a loop, which also names what it matches: \
             `array a; for f in GLOB { if [[ $f =~ 're' ]] { a += ($f) } }`. \
             For a literal `=~` element, quote it: `arr=(x '=~' y)`."
                .to_string(),
        ));
    }
}

// ── SB5017/5018: bash names read before the program sets them ───────
//
// DG (journal 744): a name bash gives a meaning is an ordinary name in sash.
// A program that sets one may use it like any other variable; reading one it
// never sets, as a bash script would, is refused rather than read as empty.
// DG (journal 745): so is a read the set does not precede on every path —
// `str PATH=/foo/bar:$PATH` reads PATH before setting it. `name_flow` decides.

/// SB5017: names bash defines itself, each with any meaning note and the
/// alternative its diagnostic offers.
const BASH_VARS: &[(&str, &str, &str)] = &[
    ("RANDOM", "", "Use $(random) for a random number"),
    ("BASH_VERSION", "", ""),
    ("BASH_SOURCE", "", ""),
    ("BASH_LINENO", "", ""),
    ("FUNCNAME", "", ""),
    ("GROUPS", "", ""),
    ("DIRSTACK", "", ""),
    ("PIPESTATUS", "", ""),
    ("SHELLOPTS", "", ""),
    ("BASHOPTS", "", ""),
    ("MACHTYPE", "", ""),
    ("OSTYPE", "", ""),
    ("HOSTTYPE", "", ""),
    (
        "HOSTNAME",
        "",
        "Read the environment's with $(getenv HOSTNAME)",
    ),
    ("SECONDS", "", ""),
    (
        "EPOCHSECONDS",
        "",
        "Use $(epochseconds) for the current time",
    ),
    ("EPOCHREALTIME", "", ""),
    ("SRANDOM", "", "Use $(random) for a random number"),
    ("IFS", " (word splitting is eliminated by design)", ""),
];

const REJECTED_POSITIONAL: &[(&str, &str)] = &[("0", "$0 is not available in sash — use $(arg 0)")];

/// SB5018: names bash imports from the environment, each with the alternative
/// its diagnostic offers when `$(getenv NAME)` is not the whole answer.
const ENV_VARS: &[(&str, &str)] = &[
    ("HOME", ""),
    ("PATH", ""),
    ("USER", ""),
    ("SHELL", ""),
    ("TERM", ""),
    ("LANG", ""),
    ("LC_ALL", ""),
    ("LC_CTYPE", ""),
    ("DISPLAY", ""),
    ("XDG_RUNTIME_DIR", ""),
    ("TMPDIR", ""),
    ("EDITOR", ""),
    ("VISUAL", ""),
    ("PAGER", ""),
    ("LOGNAME", ""),
    ("MAIL", ""),
    (
        "PWD",
        "Use $(getcwd) for the current directory or $(getenv PWD) for the inherited value",
    ),
    ("OLDPWD", ""),
];

/// How bash would have treated a name sash gives no meaning.
enum BashName {
    /// SB5017: bash defines it itself.
    Shell {
        note: &'static str,
        alt: &'static str,
    },
    /// SB5018: bash imports it from the environment.
    Env { alt: &'static str },
}

impl BashName {
    /// A refused read of `name`: its code, what bash would have done that
    /// sash does not, and sash's own spelling, if any.
    fn refusal(self, name: &str) -> (&'static str, String, String) {
        match self {
            BashName::Shell { note, alt } => (
                "SB5017",
                format!("sash gives {name} no special meaning{note}"),
                alt.to_string(),
            ),
            BashName::Env { alt } => (
                "SB5018",
                format!("sash does not import {name} from the environment"),
                match alt {
                    "" => format!("Read it with $(getenv {name})"),
                    alt => alt.to_string(),
                },
            ),
        }
    }
}

fn bash_name(name: &str) -> Option<BashName> {
    if let Some(&(_, note, alt)) = BASH_VARS.iter().find(|(bash, ..)| *bash == name) {
        return Some(BashName::Shell { note, alt });
    }
    ENV_VARS
        .iter()
        .find(|(env, _)| *env == name)
        .map(|&(_, alt)| BashName::Env { alt })
}

/// SB5017/SB5018: the diagnostic for a read of `name` the program has not
/// set, if bash would have supplied it — a bash or environment name, or `$0`.
/// `set_later` says the read's scope does set it, just not first on every
/// path reaching the read (journal 745). `name_flow` asks this of every read.
fn rejected_read_diag(name: &str, span: Span, set_later: bool) -> Option<Diagnostic> {
    if let Some((_, msg)) = REJECTED_POSITIONAL
        .iter()
        .find(|(rejected, _)| *rejected == name)
    {
        return Some(Diagnostic::error_span(span, "SB5017", msg.to_string()));
    }
    let (code, meaning, alt) = bash_name(name)?.refusal(name);
    let (fact, when) = read_timing(set_later);
    let advice = match alt.as_str() {
        "" => format!("Assign {name} {when} to use it as an ordinary variable"),
        alt => format!("{alt}, or assign {name} {when} to use it as an ordinary variable"),
    };
    Some(Diagnostic::error_span(
        span,
        code,
        format!("'${name}' {fact} — unlike bash, {meaning}. {advice}"),
    ))
}

/// What a refused read says about the set its scope makes, and where its
/// advice puts the assignment.
fn read_timing(set_later: bool) -> (&'static str, &'static str) {
    if set_later {
        (
            "can be read here before it is assigned",
            "on every path before this read",
        )
    } else {
        ("is assigned nowhere", "first")
    }
}

/// SB5050's note for a dead write to a bash name: bash would have given the
/// write an effect that a sash write does not have.
fn bash_write_note(name: &str) -> Option<String> {
    Some(match bash_name(name)? {
        BashName::Shell { note, .. } => format!(
            "Unlike bash, sash gives {name} no special meaning{note}, so the write has no \
             other effect"
        ),
        BashName::Env { .. } => format!(
            "Unlike bash, assigning {name} does not change the environment of the commands \
             sash runs; use /usr/bin/env {name}=… CMD for that (DD#53)"
        ),
    })
}

/// SB5017/SB5018's sink: a read of a name set on every path to it is its own
/// variable's, and a function's name is SB4019's (Flag mode), whose advice is
/// takeable. `scope` holds `name_flow`'s bit for each bash name the read's
/// scope sets anywhere, which decides how a refusal reads.
struct RejectedReads<'a> {
    diags: &'a mut Vec<Diagnostic>,
    scope: name_flow::Names,
}

impl RejectedReads<'_> {
    fn flag(
        &mut self,
        name: &str,
        span: Span,
        known: &HashSet<String>,
        funcs: &HashMap<String, VarType>,
    ) {
        if known.contains(name) || funcs.contains_key(name) {
            return;
        }
        let set_later = (name_flow::bit_of(name) & self.scope) != 0;
        self.diags.extend(rejected_read_diag(name, span, set_later));
    }
}

// ── Helpers ─────────────────────────────────────────────────────────

fn expr_literal_str(expr: &Expr) -> &str {
    match &expr.kind {
        ExprKind::Literal(s) => s.as_str(),
        _ => "",
    }
}

/// Check if an expression tree references a specific variable name.
fn expr_references_var(expr: &Expr, var: &str) -> bool {
    match &expr.kind {
        ExprKind::SimpleExpansion(v) => v == var,
        ExprKind::ParameterExpansion(pe) => pe.name == var,
        ExprKind::DoubleQuoted(parts) => parts.iter().any(|p| expr_references_var(p, var)),
        ExprKind::Concat(parts) => parts.iter().any(|p| expr_references_var(p, var)),
        ExprKind::Test(t) => test_references_var(t, var),
        ExprKind::Subscript { name, .. } => name == var,
        _ => false,
    }
}

fn test_references_var(test: &TestExpr, var: &str) -> bool {
    match test {
        // For binary tests, variable MUST be the LHS
        TestExpr {
            kind: TestExprKind::Binary { left, .. },
            ..
        } => expr_references_var(left, var),
        TestExpr {
            kind: TestExprKind::Unary { operand, .. },
            ..
        } => expr_references_var(operand, var),
        TestExpr {
            kind: TestExprKind::Not(inner),
            ..
        } => test_references_var(inner, var),
        TestExpr {
            kind: TestExprKind::And(l, r),
            ..
        }
        | TestExpr {
            kind: TestExprKind::Or(l, r),
            ..
        } => test_references_var(l, var) || test_references_var(r, var),
    }
}

/// Check every test's regex-pattern operand, including DD132's forced-read
/// prohibition and SB5023's static syntax validation.
///
/// Every `=~` in the test is checked, not just a lone top-level one: under
/// `&&`, `||` or `!` the check used to be skipped, so `[[ $x =~ a && $x =~ ( ]]`
/// compiled and died at runtime with `regexp error`.
fn check_test_regex_patterns(
    test: &TestExpr,
    span: Span,
    diags: &mut Vec<Diagnostic>,
    syntax: Syntax,
) {
    match test {
        TestExpr {
            kind: TestExprKind::Binary { op, right, .. },
            ..
        } => {
            if op == "=~" {
                check_regex_pattern(right, "invalid regex pattern", span, diags, syntax);
            }
        }
        TestExpr {
            kind: TestExprKind::Unary { .. },
            ..
        } => {}
        TestExpr {
            kind: TestExprKind::Not(inner),
            ..
        } => check_test_regex_patterns(inner, span, diags, syntax),
        TestExpr {
            kind: TestExprKind::And(l, r),
            ..
        }
        | TestExpr {
            kind: TestExprKind::Or(l, r),
            ..
        } => {
            check_test_regex_patterns(l, span, diags, syntax);
            check_test_regex_patterns(r, span, diags, syntax);
        }
    }
}

/// Check the regex operand of `sub`/`gsub`/`match`/`matchall` (DD#39/DD132).
/// The runtime compiles all of them with the same engine as `=~`, so a static
/// pattern that cannot compile is a compile error here too — it used to
/// compile and die at runtime with `regexp error`. The `${x:s/…}` sugar, every
/// edit of a `,` chain, and the `x =~ s/…` statement all desugar to `sub`/
/// `gsub` and reach this as their captures' producers.
fn check_regex_operand(name: &str, c: &Command, diags: &mut Vec<Diagnostic>, syntax: Syntax) {
    let (patterns, what) = match name {
        "rglob" => (c.args.get(2..), "invalid regex pattern"),
        "sub" | "gsub" => (c.args.get(1..2), "invalid regex in substitution"),
        "match" | "matchall" => (c.args.get(1..2), "invalid regex pattern"),
        _ => return,
    };
    for re in patterns.unwrap_or_default() {
        check_regex_pattern(re, what, re.span, diags, syntax);
    }
}

/// A regex dispatch's patterns obey the same rules as `[[ =~ ]]` operands.
fn check_dispatch_regex_patterns(c: &Case, diags: &mut Vec<Diagnostic>, syntax: Syntax) {
    if c.op != "=~" {
        return;
    }
    for p in c.items.iter().flat_map(|it| &it.patterns) {
        check_regex_pattern(p, "invalid regex pattern", p.span, diags, syntax);
    }
}

fn check_regex_pattern(
    expr: &Expr,
    what: &str,
    span: Span,
    diags: &mut Vec<Diagnostic>,
    syntax: Syntax,
) {
    if let Some(at) = trusted_pattern_read(expr) {
        diags.push(Diagnostic::error_span(
            at,
            "SB5105",
            "a regex-pattern operand cannot contain a trusted (`:!`) read; \
             validate an immutable candidate with `r?` and use it without `:!`"
                .to_string(),
        ));
        return;
    }
    let Some(pattern) = static_pattern_text(expr) else {
        return;
    };
    if let Err(msg) = syntax.validate(&pattern) {
        diags.push(Diagnostic::error_span(
            span,
            "SB5023",
            format!("{what}: {msg}"),
        ));
    }
}

fn static_pattern_text(expr: &Expr) -> Option<String> {
    let word = match &expr.kind {
        ExprKind::ParameterExpansion(pe) if pe.operator.as_deref() == Some("arrvals_default") => {
            pe.operand.as_deref()
        }
        _ => Some(expr),
    };
    word.and_then(static_word_text)
}

fn trusted_pattern_read(expr: &Expr) -> Option<Span> {
    let mut found = None;
    crate::ir::walk_expr_tree(expr, &mut |part| {
        found = found.or(expansion_is_trusted(part).then_some(part.span));
        if let ExprKind::CommandSubstitution(capture) = &part.kind {
            found = found.or_else(|| trusted_pattern_producer_read(capture.producer()));
        }
    });
    found
}

// walk_expr_tree stops at captures; walk_all_exprs owns the producer's own.
fn trusted_pattern_producer_read(producer: &Producer) -> Option<Span> {
    let mut found = None;
    crate::ir::walk_all_exprs(producer.statement(), &mut |part| {
        found = found.or(expansion_is_trusted(part).then_some(part.span));
    });
    found
}

/// The decoded constant string, or `None` if any part is a runtime expansion.
fn static_word_text(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Literal(s) | ExprKind::SingleQuoted(s) => Some(s.clone()),
        ExprKind::DoubleQuoted(parts) | ExprKind::Concat(parts) => {
            let mut out = String::new();
            for p in parts {
                out.push_str(&static_word_text(p)?);
            }
            Some(out)
        }
        _ => None,
    }
}

/// A `[[ ]]` unary operator the parser accepts (is_unary_test_op) but sash does
/// not implement — codegen (tests.rs) handles only -n/-z/-i and the file
/// tests. These must be rejected here (SB5028) before codegen ICEs on
/// them. Returns the user-facing hint for the operator, or None if supported.
///   -v  DD#62: an unset/empty variable is just the empty string
///   -o  shell-option state — sash has no shell options
///   -R  nameref state — sash has no namerefs
///   -t  DG 2026-09-26: retired. It was the sole *int*-typed unary test, so it
///       sat alone against a family of string and file predicates, and it is an
///       interactivity question a compiled static binary has little business
///       asking. A `terminal?` predicate was considered and dropped as YAGNI:
///       sash arithmetic has no unary predicates at all, so it would have been
///       the first of its kind, and `[[ ]]` is already the predicate context.
fn unsupported_unary_test_hint(op: &str) -> Option<&'static str> {
    match op {
        "-v" => Some("use -n to test for a non-empty value"),
        "-o" => Some("shell-option tests are unsupported"),
        "-R" => Some("namerefs are unsupported"),
        "-t" => Some("terminal tests are unsupported"),
        _ => None,
    }
}

/// SB5019/SB5028: reject operators that are not supported in `[[ ]]`
/// (numeric comparisons → `(( ))`; `-v`/`-o`/`-R` → no analogue).
fn check_unsupported_test_ops(test: &TestExpr, diags: &mut Vec<Diagnostic>) {
    match &test.kind {
        TestExprKind::Unary { op, operand } => {
            if let Some(hint) = unsupported_unary_test_hint(op) {
                diags.push(Diagnostic::error_span(
                    operand.span,
                    "SB5028",
                    format!("sash has no `[[ {} ]]` — {}", op, hint),
                ));
            }
        }
        TestExprKind::Binary { left, op, .. } => {
            check_numeric_test_op(op, left.span, diags);
        }
        TestExprKind::Not(inner) => check_unsupported_test_ops(inner, diags),
        TestExprKind::And(l, r) | TestExprKind::Or(l, r) => {
            check_unsupported_test_ops(l, diags);
            check_unsupported_test_ops(r, diags);
        }
    }
}

fn check_numeric_test_op(op: &str, span: Span, diags: &mut Vec<Diagnostic>) {
    const NUMERIC_OPS: &[&str] = &["-gt", "-lt", "-ge", "-le", "-eq", "-ne"];
    if NUMERIC_OPS.contains(&op) {
        diags.push(Diagnostic::error_span(
            span,
            "SB5019",
            format!(
                "'{}' is a numeric operator — use (( )) for arithmetic comparisons, not [[ ]]",
                op
            ),
        ));
    }
}

/// Whether a word can be empty, decided from the source text alone.
///
/// This is deliberately **syntactic**: it does not const-propagate, so
/// `str s=foo` followed by `[[ -n $s ]]` is `Unknown`. That is what makes the
/// rewrite out of a vacuous test — `[[ -n foo ]]` → `str s=foo; [[ -n $s ]]` —
/// a legal one, and it keeps the rule predictable: whether a test is vacuous
/// depends only on how the test itself is written (DD#118).
#[derive(PartialEq, Clone, Copy)]
enum Emptiness {
    Always,
    Never,
    Unknown,
}

fn word_emptiness(e: &Expr) -> Emptiness {
    match &e.kind {
        ExprKind::Literal(s) | ExprKind::SingleQuoted(s) => {
            if s.is_empty() {
                Emptiness::Always
            } else {
                Emptiness::Never
            }
        }
        // `$(( … ))` always renders at least one digit.
        ExprKind::Arithmetic(_) => Emptiness::Never,
        ExprKind::DoubleQuoted(parts) | ExprKind::Concat(parts) => parts_emptiness(parts),
        _ => Emptiness::Unknown,
    }
}

fn parts_emptiness(parts: &[Expr]) -> Emptiness {
    if parts.iter().any(|p| word_emptiness(p) == Emptiness::Never) {
        Emptiness::Never
    } else if parts.iter().all(|p| word_emptiness(p) == Emptiness::Always) {
        Emptiness::Always
    } else {
        Emptiness::Unknown
    }
}

/// Whether a word's whole value is fixed by the source text.
fn is_static_word(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Literal(_) | ExprKind::SingleQuoted(_) => true,
        ExprKind::DoubleQuoted(parts) | ExprKind::Concat(parts) => parts.iter().all(is_static_word),
        _ => false,
    }
}

/// `Some(answer)` when `-n`/`-z` on this operand can only ever give one answer.
fn vacuous_emptiness_answer(op: &str, operand: &Expr) -> Option<bool> {
    match (op, word_emptiness(operand)) {
        ("-n", Emptiness::Never) | ("-z", Emptiness::Always) => Some(true),
        ("-n", Emptiness::Always) | ("-z", Emptiness::Never) => Some(false),
        _ => None,
    }
}

/// SB5086 (DD#118): reject a test whose result is fixed at compile time.
///
/// Two shapes qualify. `-n`/`-z` on a word whose emptiness the source text
/// already settles (`[[ -n foo ]]`, and the glued `[[ $x=y ]]` that reads as
/// one never-empty word). And a comparison whose operands are both fixed by
/// the source text (`[[ foo == foo ]]`). File tests are excluded: their answer
/// depends on the filesystem, not the source.
fn check_vacuous_test(test: &TestExpr, diags: &mut Vec<Diagnostic>) {
    match test {
        TestExpr {
            kind: TestExprKind::Unary { op, operand },
            ..
        } => check_vacuous_unary(op, operand, diags),
        TestExpr {
            kind: TestExprKind::Binary { left, op, right },
            ..
        } => check_vacuous_binary(left, op, right, diags),
        TestExpr {
            kind: TestExprKind::Not(inner),
            ..
        } => check_vacuous_test(inner, diags),
        TestExpr {
            kind: TestExprKind::And(l, r),
            ..
        }
        | TestExpr {
            kind: TestExprKind::Or(l, r),
            ..
        } => {
            check_vacuous_test(l, diags);
            check_vacuous_test(r, diags);
        }
    }
}

fn check_vacuous_unary(op: &str, operand: &Expr, diags: &mut Vec<Diagnostic>) {
    if let Some(answer) = vacuous_emptiness_answer(op, operand) {
        diags.push(Diagnostic::error_span(
            operand.span,
            "SB5086",
            format!(
                "this test is always {answer} — the source text already settles \
                 whether the word is empty; test a variable instead"
            ),
        ));
    }
}

fn check_vacuous_binary(left: &Expr, op: &str, right: &Expr, diags: &mut Vec<Diagnostic>) {
    const STATIC_OPS: &[&str] = &["==", "!=", "=~", "<", ">"];
    if STATIC_OPS.contains(&op) && is_static_word(left) && is_static_word(right) {
        diags.push(Diagnostic::error_span(
            left.span,
            "SB5086",
            format!(
                "this comparison is decided at compile time — both operands of \
                 `{op}` are fixed by the source text; compare a variable instead"
            ),
        ));
    }
}

/// SB5086 (DD#118): the DD#66 dispatch form is a test too, so the same rule
/// applies — a dispatch whose subject and every pattern are fixed by the
/// source text picks its arm at compile time.
fn check_vacuous_dispatch(c: &Case, diags: &mut Vec<Diagnostic>) {
    let patterns_static = c
        .items
        .iter()
        .all(|it| it.patterns.iter().all(is_static_word));
    if !is_static_word(&c.value) || !patterns_static {
        return;
    }
    diags.push(Diagnostic::error_span(
        c.value.span,
        "SB5086",
        "this dispatch is decided at compile time — its subject and every pattern \
         are fixed by the source text; dispatch on a variable instead"
            .to_string(),
    ));
}

// ── SB5007: arithmetic context validation ───────────────────────
//
// Rules:
//   - In condition (if/while): mutations are rejected
//   - As bare statement: comparisons are rejected (no-op), and a write used
//     as an operand is rejected (SB4020)
//   - Prefix ++/-- always rejected (use postfix or explicit)
//   - DD#31: comma expressions allowed if non-final=mutation, final=comparison

/// SB5007: validate arithmetic expression in context.
fn validate_arith_context(
    expr: &ArithExpr,
    span: Span,
    in_condition: bool,
    diags: &mut Vec<Diagnostic>,
) {
    use crate::parse::classify_arith_expr;

    // No prefix `++`/`--` arm here: one cannot arrive. `reject_prefix_incdec`
    // rejects it (SB4020) in both parse entry points — `parse_arith_slot` for
    // `(( … ))` and every C-style `for` slot, `parse_arith_expansion` for
    // `$(( … ))`. Past that there is no second line of defence by design:
    // every downstream `PreIncDec` arm is an `unreachable!`
    // (`ir::PREFIX_INCDEC_INVARIANT`), because the old arrangement — riding
    // along in `PostIncDec`'s arm — meant a regression in the rejection would
    // silently lower `++x` into `x = x + 1` rather than fail. `x++` is
    // allowed and `++x` is not, so they do not share a fate.
    // Specs cov.23 / cov.163-165 / 31.6 pin the parser's rejection.
    let kind = classify_arith_expr(expr);
    check_arith_const_faults(expr, span, diags);
    check_arith_intrinsic_calls(expr, span, diags);
    if in_condition {
        validate_arith_in_condition(expr, span, diags);
    } else {
        validate_arith_as_statement(expr, kind, span, diags);
    }
}

/// In condition context (`if (( … ))`, `while (( … ))`, etc.):
/// DD#31 permits comma expressions whose non-final parts are
/// mutations and final part is a comparison. Outside that shape,
/// any mutation — top-level or embedded — is rejected (SB5007).
fn validate_arith_in_condition(expr: &ArithExpr, span: Span, diags: &mut Vec<Diagnostic>) {
    if let ArithExpr {
        kind: ArithExprKind::Comma(exprs),
        ..
    } = expr
    {
        validate_arith_comma_in_condition(exprs, span, diags);
        return;
    }
    // A condition is a pure test: a mutation embedded in it — under an
    // operator (`while (( (i=i+1) <= 3 ))`) or in a call's argument — is
    // rejected here. A top-level one, parenthesised or not (`if (( x=5 ))`,
    // `if (( (a=2) ))`), never arrives: `lower_arith_command` made it an
    // assignment statement, and `validate_assignment_stmt` gives it this same
    // SB5007. The statement form `(( … ))` is where a write belongs.
    //
    // The message names the mutation's *target*, not the expression around it
    // (DG, 2026-09-23). Quoting the expression said `mutation ...` for
    // `while (( (i=i+1) <= 3 ))` — eliding the very thing being rejected — and
    // made the parenthesised and decomposed forms of one program report
    // differently. `mutation_target_in` answers "is there one" and "which" at
    // once, so the two cannot disagree.
    if let Some(target) = crate::ir::mutation_target_in(expr) {
        diags.push(Diagnostic::error_span(
            span,
            "SB5007",
            format!(
                "mutation of {} not allowed in condition (( )) expression context — \
                 use (( )) statement instead",
                target
            ),
        ));
    }
}

/// DD#31 comma expression in condition context: every non-final part must be
/// a mutation.
///
/// No part that arrives here is itself a mutation, parenthesised or not. A
/// comma with such a part classifies as `ArithKind::Mutation`
/// (`classify_arith_expr`), and `lower_arith_command` splits it into a `Group`
/// of statements before validation runs. DD#31's other half, "the final part
/// must be a comparison", is then enforced on the decomposed form by
/// `validate_assignment_stmt` (SB5007, mutation-in-condition), identically for
/// `if`, `while`, `until`, and a C-style `for` header. A second check for it
/// here used to be reachable only from the `for` header, which was the one
/// context that skipped the decomposition; that was a bug, and closing it made
/// this the only site that still reports the *non-final* half.
///
/// So every non-final part here is an error, and the mutation test below is a
/// tautology given that precondition. It is kept because it states the rule
/// DD#31 actually specifies rather than the shape the current pass ordering
/// happens to deliver. A part may still hold a write as an operand
/// (`if (( 1 + (a=1), a > 0 ))`); the non-final error is reported for it.
///
/// Empty comma lists are no-ops.
fn validate_arith_comma_in_condition(exprs: &[ArithExpr], span: Span, diags: &mut Vec<Diagnostic>) {
    use crate::parse::{classify_arith_expr, ArithKind};

    let Some((_last, init)) = exprs.split_last() else {
        return;
    };
    for e in init {
        if classify_arith_expr(e) != ArithKind::Mutation {
            let desc = crate::ir::arith_brief(e);
            diags.push(Diagnostic::error_span(
                span,
                "SB5007",
                format!("non-final comma expression {} must be a mutation", desc),
            ));
        }
    }
}

/// As a bare statement (`(( … ))` standalone): a comparison is a
/// no-op (the program does nothing with the boolean); flag it (SB5007).
///
/// A test statement holds no write of its own: `classify_arith_expr` sends a
/// top-level write, parenthesised or not, to the assignment path, so any write
/// found here is an operand (`(( 1 + (a=1) ))`, `(( -(a=1) ))`,
/// `(( b && (a=1) ))`) and supplies no value — SB4020, DD#31 rules 2 and 4,
/// in the parser's own words. These used to be hoisted in front of the test
/// (journal 729).
fn validate_arith_as_statement(
    expr: &ArithExpr,
    kind: crate::parse::ArithKind,
    span: Span,
    diags: &mut Vec<Diagnostic>,
) {
    use crate::parse::ArithKind;

    if kind == ArithKind::Comparison {
        let desc = crate::ir::arith_brief(expr);
        diags.push(Diagnostic::error_span(
            span,
            "SB5007",
            format!(
                "comparison {} as bare statement has no effect — \
                 use in if/while condition",
                desc
            ),
        ));
    }
    if let Err(diag) = crate::parse::reject_mutation_operand(expr, span) {
        diags.push(diag);
    }
}

/// DD#93 Part D: the int name an `attest SOURCE (( TARGET = SOURCE ))` binds,
/// if the command is that form. The attest introduces TARGET, so scope
/// collection must see it.
pub fn attest_convert_target(c: &Command) -> Option<&str> {
    if expr_literal_str(&c.name) != "attest" {
        return None;
    }
    match classify_attest(&c.args)? {
        (_, AttestPredicate::ArithConvert { target, .. }) => Some(target),
        _ => None,
    }
}

/// Why an `attest … (( … ))` fails to decode as the DD#93 Part D form.
enum ArithNearMiss<'a> {
    /// Scalar lead: the shape is right but the RHS never reads the attested
    /// name, so the conversion proves nothing about it.
    Scalar(&'a str),
    /// A attest-all lead (`attest e in a (( … ))`, `attest k v in m (( … ))`).
    /// DD#93 Part D is scalar-only — there is no per-element conversion form.
    AttestAll,
}

impl ArithNearMiss<'_> {
    fn message(&self) -> String {
        match self {
            Self::Scalar(attested) => format!(
                "attest's `(( … ))` must be `(( TARGET = EXPR ))` where EXPR reads \
                 ${attested} — otherwise the attest proves nothing about it"
            ),
            Self::AttestAll => "attest-all takes a `[[ … ]]` predicate — the \
                 `(( TARGET = EXPR ))` conversion form is scalar-only"
                .to_string(),
        }
    }
}

/// DD#113: an `attest … (( … ))` whose arithmetic does not decode as the DD#93
/// Part D form. Every lead arity reaches a diagnostic — a attest-all lead used
/// to fall through to the generic command path and exec a bare `attest`.
///
/// DD#116: a `if classify_attest(&c.args).is_some() { return None }` guard was
/// deleted here (2026-10-03) as a *rival* — the sole caller reaches this only
/// on the `else` of its own `classify_attest`, so re-asking could only ever
/// answer `None`, and an execution probe over the whole spec suite confirmed it
/// never fired.
fn attest_arith_near_miss(c: &Command) -> Option<ArithNearMiss<'_>> {
    let last = c.args.last()?;
    if !matches!(&last.kind, ExprKind::Arithmetic(_)) {
        return None;
    }
    match &c.args[..c.args.len() - 1] {
        // `attest x (( … ))` — the form, with an RHS reading the wrong name.
        [only] => match &only.kind {
            ExprKind::Literal(s) => Some(ArithNearMiss::Scalar(s)),
            _ => None,
        },
        // DD#116: unreachable by construction. `parse_attest` raises SB4014
        // ("expected variable name after 'attest'") before an `attest (( … ))`
        // with no name can be built, so reaching here means the parser's
        // guarantee broke. The old `None` was the *silent* answer to that —
        // it waved the command on to the generic path, which is how a bare
        // `attest` came to exec in the first place.
        [] => unreachable!("SB4014 rejects an `attest` with no name before its predicate"),
        // Two or more names: a attest-all carrying the scalar-only form.
        _ => Some(ArithNearMiss::AttestAll),
    }
}

/// An attest's `(( … ))` predicate is not a `$(( … ))` rvalue. The parser
/// constructs literal lead names; every malformed arithmetic predicate is
/// rejected by `check_attest_convert_names` (SB5054), not by rvalue rules.
pub fn attest_arith_predicate(stmt: &Statement) -> Option<(&Expr, &Command)> {
    let StmtKind::Command(c) = &stmt.kind else {
        return None;
    };
    if expr_literal_str(&c.name) != "attest" {
        return None;
    }
    let last = c.args.last()?;
    matches!(&last.kind, ExprKind::Arithmetic(_)).then_some((last, c))
}

/// Every attest arith predicate and its command, including nested bodies and
/// conditions. Type checking needs the command's canonical subject to exempt
/// that source alone; the value-mutation rule exempts the whole predicate.
pub fn attest_arith_predicates(stmt: &Statement) -> HashMap<*const Expr, &Command> {
    let mut out = HashMap::new();
    collect_attest_arith_predicates(stmt, &mut out);
    out
}

fn collect_attest_arith_predicates<'a>(
    stmt: &'a Statement,
    out: &mut HashMap<*const Expr, &'a Command>,
) {
    if let Some((predicate, command)) = attest_arith_predicate(stmt) {
        out.insert(predicate as *const Expr, command);
    }
    for body in stmt.child_bodies() {
        for s in body {
            collect_attest_arith_predicates(s, out);
        }
    }
}

/// Per-statement expression rules: `$( )` intrinsic arity (SB4045) and the
/// `$(( … ))` value-mutation rule (SB4020).
///
/// DD#93 Part D: an attest's `(( TARGET = SOURCE ))` predicate is an
/// assignment by design — the conversion IS the validation, and the transform
/// emits the store — so it is not a `$(( … ))` rvalue and SB4020 must not see
/// it. Collected recursively, since `if attest n (( c = n ))` nests one inside
/// an `If`.
fn check_stmt_value_rules(stmt: &Statement, diags: &mut Vec<Diagnostic>) {
    let attest_preds = attest_arith_predicates(stmt);
    walk_all_exprs(stmt, &mut |expr| {
        check_cmdsub_arity(expr, diags);
        check_arith_sexpr_arity(expr, diags);
        if !attest_preds.contains_key(&(expr as *const Expr)) {
            check_arith_value_mutation(expr, diags);
        }
    });
}

/// SB4020 (bug #3): an arithmetic mutation inside a `$(( … ))` **value** can't
/// take effect — the value path is side-effect-free — so reject any embedded
/// assignment / `++` / `--` and direct the user to a standalone `(( … ))`
/// statement. (A `(( … ))` *statement* or condition is a `StmtKind::ArithTest`,
/// not an `ExprKind::Arithmetic`: a write as its operand is
/// `validate_arith_as_statement`'s SB4020, or `validate_arith_in_condition`'s
/// SB5007.)
fn check_arith_value_mutation(expr: &Expr, diags: &mut Vec<Diagnostic>) {
    if let ExprKind::Arithmetic(a) = &expr.kind {
        if arith_has_mutation(a) {
            diags.push(Diagnostic::error_span(
                expr.span,
                "SB4020",
                "an assignment or `++`/`--` inside `$(( … ))` can't take effect — \
                 perform it in a separate `(( … ))` statement"
                    .to_string(),
            ));
        }
    }
}

/// SB5006: check for ? and [...] glob in unquoted expressions
fn check_unquoted_glob(expr: &Expr, diags: &mut Vec<Diagnostic>) {
    match &expr.kind {
        ExprKind::Literal(s) => check_glob_chars_in_literal(s, expr.span, diags),
        ExprKind::Concat(parts) => {
            for p in parts {
                if let ExprKind::Literal(s) = &p.kind {
                    check_glob_chars_in_literal(s, p.span, diags);
                }
            }
        }
        _ => {}
    }
}

/// SB5006: flag `?` / `[…]` in one literal string (sash globs are `*`-only).
fn check_glob_chars_in_literal(s: &str, span: Span, diags: &mut Vec<Diagnostic>) {
    if s.contains('?') {
        diags.push(Diagnostic::error_span(
            span,
            "SB5006",
            format!("sash has only `*` globs — `?` is omitted: {}", s),
        ));
    } else if s.contains('[') && s.contains(']') {
        diags.push(Diagnostic::error_span(
            span,
            "SB5006",
            format!("sash has only `*` globs — `[…]` is omitted: {}", s),
        ));
    }
}

/// Walk all expressions in a statement, passing each to the callback.
fn walk_exprs_in_stmt(stmt: &Statement, f: &mut impl FnMut(&Expr, Span)) {
    crate::ir::walk_all_exprs(stmt, &mut |expr| f(expr, expr.span));
}

/// Walk only the expressions this statement owns directly — see
/// [`crate::ir::walk_own_exprs`]. For passes that do their own statement
/// recursion.
fn walk_own_exprs_in_stmt(stmt: &Statement, f: &mut impl FnMut(&Expr, Span)) {
    crate::ir::walk_own_exprs(stmt, &mut |expr| f(expr, expr.span));
}

// ── SB5012: $? availability state machine ─────────────────────
//
// Unavailable states retain whether status was absent, discarded, consumed or scoped away.
// In || branches: inherited status available only for first statement.
// SECURITY: prevents use-after-consume and uninitialized $? reads.

/// Availability and the reason a status became unavailable.
#[derive(Clone, Copy, PartialEq)]
enum StatusState {
    Undefined,
    Available,
    Discarded,
    Consumed,
    ScopeEnded,
}

impl StatusState {
    fn unavailable_reason(self) -> Option<&'static str> {
        match self {
            Self::Undefined => Some("no preceding command"),
            Self::Available => None,
            Self::Discarded => Some("the preceding result was explicitly discarded"),
            Self::Consumed => Some("the available status has already been consumed"),
            Self::ScopeEnded => Some("the preceding handling scope has ended"),
        }
    }
}

/// DD#126: a compiler-managed value that a single statement produces as a
/// *side* output, separate from its status.
#[derive(Clone, Copy, PartialEq)]
enum Latch {
    /// The pid of a job this statement backgrounded — `$(getcpid)` / `$!`.
    ChildPid,
    /// The exit status of the child this statement reaped — `$(waitstatus)`.
    WaitStatus,
}

/// Whether a latch written by the *immediately preceding* statement is still
/// readable. Both latches are single-slot and silently overwritten, so a read
/// one statement too late is a wrong answer rather than an error — which is
/// exactly what `$!` did before this rule existed
/// (`notes/tasks/bug-bg-pid-slot-unavailable.md`).
///
/// One enum, not two, because no statement both backgrounds a job and reaps
/// one: at most one latch can be fresh.
#[derive(Clone, Copy, PartialEq)]
enum LatchState {
    Stale,
    Fresh(Latch),
}

/// What the statement about to be checked may read: the `$?` availability
/// state and the compiler-managed latch, walked together by one walker so the
/// two cannot drift (`notes/journal/456-the-copy-that-never-got-the-fix.md`).
#[derive(Clone, Copy)]
struct FlowState {
    status: StatusState,
    latch: LatchState,
}

impl FlowState {
    fn new(status: StatusState) -> Self {
        FlowState {
            status,
            latch: LatchState::Stale,
        }
    }

    /// After a catching construct (`if`/`while`/`for`/`case`, or a `&&`/`||`
    /// list): which branch ran is not known, so nothing survives.
    fn end_construct(&mut self) {
        self.status = StatusState::ScopeEnded;
        self.latch = LatchState::Stale;
    }
}

/// Check $? usage across a statement list.
fn check_dollar_question(stmts: &[Statement], seed: StatusState, diags: &mut Vec<Diagnostic>) {
    let mut state = FlowState::new(seed);
    for stmt in stmts {
        check_dq_stmt(stmt, &mut state, diags);
    }
}

fn check_dq_stmt(stmt: &Statement, state: &mut FlowState, diags: &mut Vec<Diagnostic>) {
    match &stmt.kind {
        StmtKind::List(l) => check_dq_list(l, state, diags),
        StmtKind::Group(g) => {
            check_dq_group(g, state, diags);
            // A group is braces, not a catching construct: its last statement
            // owns the latch on the way out, so do not overwrite it below.
            return;
        }
        StmtKind::Function(f) => check_dq_function(f, diags),
        StmtKind::If(i) => check_dq_if(i, state, diags),
        StmtKind::While(w) => check_dq_loop(w.loop_parts(), state, diags),
        StmtKind::CFor(f) => check_dq_loop(f.loop_parts(stmt.span), state, diags),
        StmtKind::For(f) => check_dq_for(f, state, diags),
        StmtKind::Case(c) => check_dq_case(c, state, diags),
        _ => check_dq_leaf(stmt, state, diags),
    }
    state.latch = latch_after(stmt, state.latch);
}

fn check_dq_group(g: &crate::ir::Group, state: &mut FlowState, diags: &mut Vec<Diagnostic>) {
    for stmt in &g.body {
        check_dq_stmt(stmt, state, diags);
    }
}

/// What a statement leaves the latch in — **the single authority**, applied
/// above to every statement shape there is.
///
/// It has to be structural rather than a transition inside [`check_dq_list`],
/// because `- cmd &` is `Suppressed(List(Background, …))` — the suppression
/// wraps the whole list — and so never reaches that arm at all. Answering it
/// in two places is how the first cut rejected `- cmd & ; int p=$!`.
///
/// Trial DD#138: a trace note leaves the incoming latch as it was.
fn latch_after(stmt: &Statement, incoming: LatchState) -> LatchState {
    if crate::trace_notes::is_note(stmt) {
        incoming
    } else if stmt_backgrounds_job(stmt) {
        LatchState::Fresh(Latch::ChildPid)
    } else if stmt_reaps_child(stmt) {
        LatchState::Fresh(Latch::WaitStatus)
    } else {
        LatchState::Stale
    }
}

/// Does this statement background a job? `cmd &` is a `ListOp::Background`
/// list; `- cmd &` wraps that list in the suppression.
fn stmt_backgrounds_job(stmt: &Statement) -> bool {
    match &stmt.kind {
        StmtKind::Suppressed(inner) => stmt_backgrounds_job(inner),
        StmtKind::Redirected(r) => stmt_backgrounds_job(&r.body),
        StmtKind::List(l) => l.op == crate::ir::ListOp::Background,
        _ => false,
    }
}

/// `a && b` / `a || b`: left runs normally, right is a branch so
/// inherited $? is available only for the first statement.
fn check_dq_list(l: &crate::ir::List, state: &mut FlowState, diags: &mut Vec<Diagnostic>) {
    check_dq_stmt(&l.left, state, diags);
    let mut branch_state = FlowState {
        status: StatusState::Available,
        latch: state.latch,
    };
    check_dq_stmt_branch(&l.right, &mut branch_state, diags);
    state.end_construct();
}

/// A function body is checked in a fresh status context — the caller's `$?`
/// state does not flow in.
///
/// Terminal handlers are seeded with [`StatusState::Available`] by
/// [`validate`], because each is
/// ENTERED because of a triggering status (an abort's exit code, `exit N`, a
/// signal `128+n`, or the last command's status on normal exit). That status is
/// available as the block's FIRST action, so `EXIT { echo "exited $?" }` is valid.
fn check_dq_function(f: &crate::ir::Function, diags: &mut Vec<Diagnostic>) {
    let mut fn_state = FlowState::new(StatusState::Undefined);
    for s in &f.body {
        check_dq_stmt(s, &mut fn_state, diags);
    }
}

/// `if … then … (elif …)* (else …)? fi`: walk the condition with
/// the inherited state, then each branch body with the
/// first-statement-only rule. After the construct, state is
/// undefined regardless of which branch ran.
fn check_dq_if(i: &crate::ir::If, state: &mut FlowState, diags: &mut Vec<Diagnostic>) {
    for s in &i.condition {
        check_dq_stmt(s, state, diags);
    }
    check_dq_body_branch(&i.then_body, *state, diags);
    for elif in &i.elif_clauses {
        let mut es = *state;
        for s in &elif.condition {
            check_dq_stmt(s, &mut es, diags);
        }
        check_dq_body_branch(&elif.body, es, diags);
    }
    if let Some(ref eb) = i.else_body {
        check_dq_body_branch(eb, *state, diags);
    }
    state.end_construct();
}

/// The condition uses inherited state; the body and update start from it.
/// After the loop, status and process latches are out of scope.
fn check_dq_loop(w: LoopParts<'_>, state: &mut FlowState, diags: &mut Vec<Diagnostic>) {
    for s in w.init.iter().chain(w.condition.iter()) {
        check_dq_stmt(s, state, diags);
    }
    let mut bs = *state;
    for s in w.body.iter().chain(w.update) {
        check_dq_stmt(s, &mut bs, diags);
    }
    state.end_construct();
}

/// `for x in … do … done`: word list does not consume $? (literal/
/// expansion only). Body re-reads inherited state fresh for each
/// iteration. After the loop, state is undefined — for is a
/// catching construct (caught/uncaught model).
fn check_dq_for(f: &crate::ir::For, state: &mut FlowState, diags: &mut Vec<Diagnostic>) {
    let mut bs = *state;
    for s in &f.body {
        check_dq_stmt(s, &mut bs, diags);
    }
    state.end_construct();
}

/// `case word in pat) body ;; … esac`: scrutinee does not consume
/// $? (it's a word). Each arm body re-reads inherited state fresh.
/// After the case, state is undefined — case is a catching construct.
fn check_dq_case(c: &crate::ir::Case, state: &mut FlowState, diags: &mut Vec<Diagnostic>) {
    for item in &c.items {
        let mut bs = *state;
        for s in &item.body {
            check_dq_stmt(s, &mut bs, diags);
        }
    }
    state.end_construct();
}

/// Default arm: a leaf-ish statement (Command, Pipeline, etc.).
/// Two responsibilities: (1) if it consumes `$?`, raise SB5012
/// when the status is unavailable; (2) update state to reflect
/// what this statement does (sets, consumes, or neither).
fn check_dq_leaf(stmt: &Statement, state: &mut FlowState, diags: &mut Vec<Diagnostic>) {
    if stmt_uses_status(stmt) {
        if let Some(reason) = state.status.unavailable_reason() {
            emit_status_unavailable(stmt, reason, diags);
        }
        state.status = StatusState::Consumed;
    }
    // Reads are checked against the *incoming* latch, before this statement's
    // own transition, so `- /bin/x & ; - wait $!` reads a fresh `$!` and only
    // then latches the status it reaped.
    check_latch_reads(stmt, state.latch, diags);
    if let Some(next) = leaf_status_after(stmt) {
        state.status = next;
    }
}

/// SB5094: a latch read is legal only in the statement immediately after the
/// one that wrote it.
fn check_latch_reads(stmt: &Statement, latch: LatchState, diags: &mut Vec<Diagnostic>) {
    let mut reads = Vec::new();
    find_latch_reads(stmt, &mut reads);
    for (span, want) in reads {
        if latch != LatchState::Fresh(want) {
            diags.push(Diagnostic::error_span(
                span,
                "SB5094",
                latch_unavailable_msg(want),
            ));
        }
    }
}

/// Total over `Latch` on purpose — do not add a wildcard.
fn latch_unavailable_msg(want: Latch) -> String {
    match want {
        Latch::ChildPid => {
            "$(getcpid) is not available here — it reads the pid of a job \
             backgrounded by the immediately preceding statement (the punctuation sugar \
             $! reads the same value)"
        }
        Latch::WaitStatus => {
            "$(waitstatus) is not available here — it reads the status of \
             the child reaped by the immediately preceding statement"
        }
    }
    .to_string()
}

/// Collect the span and kind of every latch read in `stmt`. Mirrors
/// [`find_status_reads`]: both intrinsics are `$( )` heads after the DD#111
/// desugar, and both can also appear as an arithmetic sexpr.
fn find_latch_reads(stmt: &Statement, out: &mut Vec<(Span, Latch)>) {
    for (name, which) in LATCH_INTRINSICS {
        find_one_latch_read(stmt, name, which, out);
    }
}

/// The canonical spelling of each latch reader. `$!` is parser-level
/// punctuation sugar for `$(getcpid)` (DD#111), so only the long form appears
/// here — and the diagnostics name the long form for the same reason.
const LATCH_INTRINSICS: [(&str, Latch); 2] = [
    ("getcpid", Latch::ChildPid),
    ("waitstatus", Latch::WaitStatus),
];

fn find_one_latch_read(stmt: &Statement, name: &str, which: Latch, out: &mut Vec<(Span, Latch)>) {
    walk_exprs_in_stmt(stmt, &mut |expr, _| {
        if expr_calls_intrinsic(expr, name, false) {
            out.push((expr.span, which));
        }
    });
    if arith_test_names_intrinsic(stmt, name) {
        out.push((stmt.span, which));
    }
}

/// What a leaf statement leaves `$?` in, or `None` for a statement that says
/// nothing about it (so the inherited state survives).
fn leaf_status_after(stmt: &Statement) -> Option<StatusState> {
    // A redirect says where the output goes, not what becomes of the status:
    // `cmd >f` ran a command and set `$?` exactly as `cmd` did. Peel it before
    // asking anything else.
    //
    // Every other statement-shape predicate in this file already does
    // (`stmt_backgrounds_job`, `stmt_reaps_child`), and `stmt_backgrounds_job`
    // carries a doc recording the identical fault being fixed for `$!`. This
    // one was missed, so `/bin/echo hi >f` followed by `$?` drew a false
    // SB5012 claiming there was "no preceding command" — the message naming
    // the one thing that had demonstrably just happened.
    //
    // Suppression is *not* peeled, and DD#55 says so outright: "`$?` is not
    // available after `- cmd` — reading `$?` after `-` is a compile error.
    // You said you don't care; you don't get to inspect it." It names
    // `- cmd; return $?` as a compile error specifically (spec 55.15).
    //
    // DD#21 only lists `-` as one of three dispositions, from which this
    // follows but is not stated. Cite the rule that states it.
    if let StmtKind::Redirected(r) = &stmt.kind {
        return leaf_status_after(&r.body);
    }
    if discards_status(stmt) {
        return Some(StatusState::Discarded);
    }
    if is_command_like(stmt)
        || is_assignment_from_arith(stmt)
        || capture_assignment_sets_status(stmt)
    {
        return Some(StatusState::Available);
    }
    None
}

/// DD#126: does this statement reap a child, in any spelling?
///
/// `wait` is the one command whose status output is not `$?`: it returns a
/// *pid*, and the reaped child's status goes to the `$(waitstatus)` latch. So
/// `- wait` is an ordinary suppression — the *pid* is what is discarded — and
/// this predicate's one job is to say the latch is now fresh, in every
/// spelling: a capture (`int p=$(wait)`) and an arithmetic `(( wait > 0 ))`
/// are neither of them a `StmtKind::Command`.
fn stmt_reaps_child(stmt: &Statement) -> bool {
    match &stmt.kind {
        StmtKind::Suppressed(inner) => stmt_reaps_child(inner),
        StmtKind::Redirected(r) => stmt_reaps_child(&r.body),
        StmtKind::Command(c) => expr_literal_str(&c.name) == "wait",
        _ => {
            let mut found = arith_test_names_intrinsic(stmt, "wait");
            walk_own_exprs_in_stmt(stmt, &mut |e, _| found |= expr_calls_wait(e));
            found
        }
    }
}

/// A capture-condition assignment (`x=$(external cmd)`) runs a command and sets
/// `$?`, so — like a plain command — it makes the status available as the first
/// expression of a handling branch (`if x=$(cmd) { … } else { echo $? }`).
/// So does an isolated call (DD#139 rule 6) whose own `-` or `!` keeps it from
/// being a condition: the child's status is in `$?`, as `x=$(- cmd)`'s is.
fn capture_assignment_sets_status(stmt: &Statement) -> bool {
    let StmtKind::Assignment(a) = &stmt.kind else {
        return false;
    };
    is_capture_condition_rhs(&a.value)
        || matches!(&a.value.kind, ExprKind::CommandSubstitution(c) if c.producer().is_isolated())
}

/// Emit an SB5012 at every `$?` / `$(status)` in `stmt`.
fn emit_status_unavailable(stmt: &Statement, reason: &str, diags: &mut Vec<Diagnostic>) {
    let mut spans = Vec::new();
    find_status_reads(stmt, &mut spans);
    for span in spans {
        diags.push(Diagnostic::error_span(
            span,
            "SB5012",
            format!(
                "$(status) is not available here — {reason} \
                 (the punctuation sugar $? reads the same value)"
            ),
        ));
    }
}

/// Collect the span of every status read in `stmt` — `$(status)`, `$?`, and
/// the arithmetic sexpr `(status)`.
///
/// **This is the AST-level half of SB5012 and it is load-bearing.** Until the
/// DD#111 desugar this matched `SimpleExpansion("?")`, which covered
/// `$(status)` only because the parser folded the intrinsic into that node.
/// Reversing that fold without moving this would leave the walk finding
/// nothing, and the availability state machine below would go **silently
/// vacuous** — every spec still passing, and SB5012 simply never raised again.
/// `crate::ir::intrinsic_call_name` is the recogniser; its round-trip test
/// pins it to the constructor.
///
/// **Two node types carry a status read, not one.** `walk_all_exprs` visits
/// `Expr`s, and an arithmetic `(status)` is an `ArithExpr::FuncCall` — a
/// different type, structurally invisible to an `Expr` walk however thorough.
/// `$(( $? ))` and `$(( (status) ))` were both accepted with no preceding
/// command while `"$?"` and `"$(status)"` were correctly rejected. The
/// arithmetic tree has no per-node span, so the enclosing `$(( … ))` carries
/// the diagnostic — and carries it **once**, however many reads it holds,
/// because repeating one span would print the same line twice.
fn expr_reads_status(expr: &Expr) -> bool {
    expr_calls_intrinsic(expr, "status", false)
}

/// DD#126: `$(wait)` or `$(wait $p)`, or `wait` inside `$(( … ))`.
fn expr_calls_wait(expr: &Expr) -> bool {
    expr_calls_intrinsic(expr, "wait", true)
}

/// Does `expr` name intrinsic `want` — as a `$( )` head or inside `$(( … ))`?
///
/// Two node types carry such a call, not one, which is the point of the doc
/// above: `walk_all_exprs` visits `Expr`s, and `(status)` in arithmetic is an
/// `ArithExpr::FuncCall`, a different type that an `Expr` walk cannot see
/// however thorough. One walker answers it for `status` (SB5012) and for
/// `wait` (DD#126 status availability) so the two cannot drift.
///
/// `with_args` is the one place they genuinely differ. SB5012 wants the DD#111
/// nullary shape exactly — `intrinsic_call_name`'s doc records that
/// `$(status 5)` is SB4045, a different thing from a status read — while
/// `$(wait $p)` is an ordinary `wait`.
fn expr_calls_intrinsic(expr: &Expr, want: &str, with_args: bool) -> bool {
    let head = match &expr.kind {
        ExprKind::CommandSubstitution(capture) if with_args => capture
            .producer()
            .value_command()
            .map(|c| expr_literal_str(&c.name)),
        _ => crate::ir::intrinsic_call_name(expr),
    };
    if head == Some(want) {
        return true;
    }
    let ExprKind::Arithmetic(a) = &expr.kind else {
        return false;
    };
    let mut found = false;
    walk_arith_funccalls(a, &mut |name, _| found |= name == want);
    found
}

fn find_status_reads(stmt: &Statement, spans: &mut Vec<Span>) {
    walk_exprs_in_stmt(stmt, &mut |expr, _| {
        if expr_reads_status(expr) {
            spans.push(expr.span);
        }
    });
    if arith_test_names_intrinsic(stmt, "status") {
        spans.push(stmt.span);
    }
}

/// Does the `(( … ))` *statement* form name intrinsic `want`?
///
/// **A `(( … ))` statement is structurally invisible to an `Expr` walk.** Its
/// children hang off an `ArithExpr`, and `Statement::direct_exprs` yields
/// nothing at all for `StmtKind::ArithTest` — deliberately, so the passes that
/// want `ArithExpr` nodes walk the arith tree themselves. Every check that
/// asks "does this statement name intrinsic X" therefore has to ask the arith
/// tree separately, and two of them were not:
///
/// * `if (( (status) == 0 )) { … }` read `$?` with no preceding command and
///   raised **no SB5012** — the `$(( … ))` *expression* form was caught, the
///   statement form was not;
/// * `while (( wait > 0 )) { int s=$(waitstatus) }` did not register as a
///   reap, so the drain loop DD#126 exists for could not read its own status.
///
/// The arith tree has no per-node span, so the enclosing statement carries the
/// diagnostic — once, however many reads it holds.
fn arith_test_names_intrinsic(stmt: &Statement, want: &str) -> bool {
    let StmtKind::ArithTest(a) = &stmt.kind else {
        return false;
    };
    let mut found = false;
    walk_arith_funccalls(a, &mut |name, _| found |= name == want);
    found
}

fn stmt_uses_status(stmt: &Statement) -> bool {
    let mut spans = Vec::new();
    find_status_reads(stmt, &mut spans);
    !spans.is_empty()
}

/// `- cmd` discards its result, and so does a pipeline whose every stage is
/// `-`: its aggregate covers no stage, so `$?` after `- a | - b` would read
/// a status nobody produced. A partially suppressed pipeline keeps the
/// aggregate over its other stages.
fn discards_status(stmt: &Statement) -> bool {
    match &stmt.kind {
        StmtKind::Suppressed(_) => true,
        StmtKind::Pipeline(p) => !p.has_unsuppressed_stage(),
        _ => false,
    }
}

/// A trace note (trial DD#138) is a command that leaves status untouched; its
/// own reads are still checked like any statement's.
fn is_command_like(stmt: &Statement) -> bool {
    !crate::trace_notes::is_note(stmt)
        && matches!(
            &stmt.kind,
            StmtKind::Command(_)
                | StmtKind::Pipeline(_)
                | StmtKind::List(_)
                | StmtKind::ArithTest(_)
        )
}

fn is_assignment_from_arith(stmt: &Statement) -> bool {
    if let StmtKind::Assignment(a) = &stmt.kind {
        matches!(&a.value.kind, ExprKind::Arithmetic(_))
    } else {
        false
    }
}

/// In || branches, status is available only for the first statement.
/// In handling branches (||, if/else), inherited status available for first statement only.
/// After that, the inherited status is gone.
fn check_dq_stmt_branch(stmt: &Statement, state: &mut FlowState, diags: &mut Vec<Diagnostic>) {
    match &stmt.kind {
        StmtKind::Group(g) => {
            check_dq_body_branch(&g.body, *state, diags);
            state.end_construct();
        }
        _ => {
            // Single statement branch: normal check
            check_dq_stmt(stmt, state, diags);
        }
    }
}

/// Apply first-statement-only rule to a body (Vec<Statement>).
fn check_dq_body_branch(stmts: &[Statement], state: FlowState, diags: &mut Vec<Diagnostic>) {
    // Trial DD#138: a trace note leaves status untouched, so notes ahead of
    // the first real statement do not end the handling position.
    let first = stmts
        .iter()
        .position(|s| !crate::trace_notes::is_note(s))
        .unwrap_or(stmts.len());
    let mut first_state = state;
    for (i, s) in stmts.iter().enumerate() {
        if i <= first {
            check_dq_stmt(s, &mut first_state, diags);
        } else {
            // After first statement, inherited status is consumed
            let mut inner = FlowState::new(StatusState::Consumed);
            check_dq_stmt(s, &mut inner, diags);
        }
    }
}

// ── SB5011: Command resolution ─────────────────────────────────

const BUILTINS: &[&str] = &[
    // Output
    "echo",
    "write",
    // Trace note (trial DD#138); admission is `trace_notes::check`.
    "NB",
    // Control flow
    ":",
    "exit",
    "fail",
    "return",
    "break",
    "continue",
    // Input
    "read",
    "readline",
    "mapfile",
    "readarray",
    // Taint
    "attest",
    "getenv",
    // Positional/args
    "argv",
    "argc",
    "arg",
    // Variables
    "unset",
    // Test
    "[[",
    // Process/signal
    "signal",
    "exec",
    "wait",
    "signum",
    // Filesystem
    "cd",
    "close",
    "mkdtemp",
    "glob",
    "rglob",
    // Introspection
    "status",
    "getpid",
    "getppid",
    "getcpid",
    "waitstatus",
    "getcwd",
    "epochseconds",
    "epochuseconds",
    // Regex (DD#63): match/matchall are boolean commands (sub/gsub are
    // value-only). `matchall` fills its out-array with every match.
    "match",
    "matchall",
    // Value-only intrinsics. They are listed here for exactly one reason: a
    // name in BUILTINS is never PATH-resolved. Leaving them out made the safe
    // set host-dependent — `join`, `basename` and `dirname` have coreutils
    // twins and silently exec'd them in statement position, while the rest
    // escaped only because no binary of that name happened to be installed.
    // VALUE_ONLY_INTRINSICS below then makes statement position SB5073.
    //
    // "Never PATH-resolved" is a claim about a *different* list: `resolve`
    // gates on `is_intrinsic`, not on this one, so it holds only while every
    // name here is also an intrinsic. `kill` was the one that was not, and it
    // exec'd `/usr/bin/kill` for its whole life. `every_builtin_name_is_an_intrinsic`
    // now enforces the subset relation.
    "len",
    "strlen",
    "keys",
    "slice",
    "join",
    "sub",
    "gsub",
    "toupper",
    "tolower",
    "basename",
    "dirname",
    "random",
];

/// Intrinsics that are **value-producing only**: they are legal as a `$( )`
/// head and nowhere else. They stay in `BUILTINS` above so they are never
/// PATH-resolved (a machine with a real `getenv` on PATH must not silently
/// exec it). This list is what makes a *statement-position* use an error
/// (SB5073) instead of falling through to `sash_exec` and aborting at runtime
/// with `sash: bug: bare command passed to sash_exec`.
///
/// `argv` and `keys` are deliberately absent — DD#60's `argv [N] a` and
/// DD#75's `keys m k` are out-param forms, and an out-param form is a legal
/// statement. So are `match`/`matchall`, which are boolean commands with
/// out-array forms. Each of the three has its own form check instead
/// (`check_keys_form`, `argv_form_diag`, `match_arity_diag`), because for them
/// it is the *spelling* that is or is not a statement, not the name.
///
/// The remaining value intrinsics (`len`, `keys`, `join`, `toupper`, `random`,
/// …) used to be absent from `BUILTINS` on the theory that they "already get
/// SB5011 in statement position". That was false: SB5011 only fires when no
/// PATH binary matches, so `join`, `basename` and `dirname` silently exec'd
/// their coreutils twins, and the others were safe only by accident of what
/// was installed. They are now in both lists.
const VALUE_ONLY_INTRINSICS: &[&str] = &[
    "getenv",
    "mkdtemp",
    "status",
    "getpid",
    "getppid",
    "getcpid",
    "waitstatus",
    "getcwd",
    "epochseconds",
    "epochuseconds",
    "argc",
    "arg",
    "signum",
    "len",
    "strlen",
    "join",
    "sub",
    "gsub",
    "toupper",
    "tolower",
    "basename",
    "dirname",
    "random",
];

fn collect_functions(stmts: &[Statement], funcs: &mut HashSet<String>) {
    for stmt in stmts {
        if let StmtKind::Function(f) = &stmt.kind {
            funcs.insert(f.name.clone());
        }
        for body in stmt.child_bodies() {
            collect_functions(body, funcs);
        }
    }
}

// ── DD#74: predicate functions must definite-return ────────────────
//
// A function used in a *boolean context* (an if/elif/while/until
// condition, a `! f` negation, or a `&&`/`||` operand) is a predicate:
// its truth value is its exit status, which — per DD#74 — must come
// from an explicit `return` on every path. Falling off the end (an
// implicit trailing-command status) is a compile error; the trailing
// command would abort-on-fail rather than yield a status.

/// Collect the names of functions used in a boolean context.
fn collect_predicate_uses(stmts: &[Statement], funcs: &HashSet<String>, out: &mut HashSet<String>) {
    walk_stmt_tree(stmts, &mut |stmt| {
        stmt.for_each_introduced_predicate_call(&mut |_, c| mark_predicate_call(c, funcs, out));
    });
}

/// Record `c` as a predicate use if it calls a known function.
fn mark_predicate_call(c: &Command, funcs: &HashSet<String>, out: &mut HashSet<String>) {
    let name = expr_literal_str(&c.name);
    if !name.is_empty() && funcs.contains(name) {
        out.insert(name.to_string());
    }
}

/// Does every path leave this body by returning or terminating the process?
pub(crate) fn body_always_returns(stmts: &[Statement]) -> bool {
    stmts.iter().any(stmt_always_returns)
}

pub(crate) fn stmt_always_returns(stmt: &Statement) -> bool {
    stmt_always_ends(stmt, &|_| false)
}

fn body_always_ends(stmts: &[Statement], call_ends: &impl Fn(&Command) -> bool) -> bool {
    stmts.iter().any(|stmt| stmt_always_ends(stmt, call_ends))
}

fn stmt_always_ends(stmt: &Statement, call_ends: &impl Fn(&Command) -> bool) -> bool {
    match &stmt.kind {
        StmtKind::ReturnProducer(_) => true,
        StmtKind::Command(c) => {
            matches!(expr_literal_str(&c.name), "return" | "exit" | "fail") || call_ends(c)
        }
        StmtKind::If(i) => if_always_returns(i, call_ends),
        StmtKind::While(w) => body_always_ends(&w.condition, call_ends),
        StmtKind::CFor(f) => {
            body_always_ends(&f.init, call_ends) || body_always_ends(&f.condition, call_ends)
        }
        StmtKind::Group(g) => body_always_ends(&g.body, call_ends),
        StmtKind::Redirected(r) => stmt_always_ends(&r.body, call_ends),
        StmtKind::Suppressed(inner) | StmtKind::Negated(inner) => {
            stmt_always_ends(inner, call_ends)
        }
        StmtKind::Case(c) => case_always_returns(c, call_ends),
        StmtKind::List(l) if matches!(l.op, ListOp::And | ListOp::Or) => {
            stmt_always_ends(&l.left, call_ends)
        }
        _ => false,
    }
}

fn if_always_returns(i: &If, call_ends: &impl Fn(&Command) -> bool) -> bool {
    let otherwise = i
        .else_body
        .as_ref()
        .is_some_and(|eb| body_always_ends(eb, call_ends));
    let otherwise = i.elif_clauses.iter().rev().fold(otherwise, |rest, e| {
        conditional_paths_return(&e.condition, &e.body, rest, call_ends)
    });
    conditional_paths_return(&i.condition, &i.then_body, otherwise, call_ends)
}

fn conditional_paths_return(
    condition: &[Statement],
    body: &[Statement],
    otherwise: bool,
    call_ends: &impl Fn(&Command) -> bool,
) -> bool {
    body_always_ends(condition, call_ends) || (body_always_ends(body, call_ends) && otherwise)
}

/// A dispatch (`case`) definite-returns iff it has a default arm and
/// every arm body definite-returns.
fn case_always_returns(c: &Case, call_ends: &impl Fn(&Command) -> bool) -> bool {
    c.items.iter().any(|it| it.is_default)
        && c.items
            .iter()
            .all(|it| body_always_ends(&it.body, call_ends))
}

/// What command checking knows besides the command itself: the functions a
/// head may name, and the scope the command sits in.
struct CmdCx<'a> {
    funcs: &'a HashSet<String>,
    scope: &'a KeysScope<'a>,
}

impl CmdCx<'_> {
    fn within<'b>(&'b self, scope: &'b KeysScope<'b>) -> CmdCx<'b> {
        CmdCx {
            funcs: self.funcs,
            scope,
        }
    }
}

/// Which names a scope can see, and the kind each was introduced with, for
/// the advice SB5073 gives about a `keys` operand: a repair that quotes the
/// operand back is advice only if that operand can have keys.
///
/// Validation runs before binding resolution, so a name here is still its
/// source spelling, and one spelling can be a map in one function and an array
/// in its sibling. This rebuilds the resolver's scopes from the rules it
/// shares ([`crate::bindings::global_names`], [`crate::bindings::owned_names`]
/// and [`crate::bindings::predicate_binders`]): a scope answers for the names
/// it owns and defers the rest to its parent.
struct KeysScope<'p> {
    parent: Option<&'p KeysScope<'p>>,
    /// The names this scope owns, each with the kind it is introduced with.
    own: HashMap<String, TargetKind>,
    /// Inside a function body, where `A`–`E` are its collection slots and
    /// `args` is its argument array.
    in_function: bool,
}

impl<'p> KeysScope<'p> {
    /// Main and the handlers, which share the global scope.
    fn main(program: &Program) -> Self {
        let mut kinds = HashMap::new();
        for body in program.bodies() {
            collect_region_kinds(body, &mut kinds);
        }
        KeysScope {
            parent: None,
            own: with_kinds(crate::bindings::global_names(program), &kinds),
            in_function: false,
        }
    }

    /// A function body, which owns the names it introduces that its parent
    /// cannot see.
    fn body(parent: &'p KeysScope<'p>, body: &[Statement], in_function: bool) -> Self {
        let mut kinds = HashMap::new();
        collect_region_kinds(body, &mut kinds);
        let owned = crate::bindings::owned_names(body, |name| parent.kind(name).is_some());
        KeysScope {
            parent: Some(parent),
            own: with_kinds(owned, &kinds),
            in_function,
        }
    }

    /// One command's `attest` predicate binders, which shadow an enclosing
    /// binding. Each holds an element or a key, never a collection.
    fn predicate(parent: &'p KeysScope<'p>, binders: Vec<String>) -> Self {
        KeysScope {
            parent: Some(parent),
            own: binders
                .into_iter()
                .map(|binder| (binder, TargetKind::Scalar))
                .collect(),
            in_function: parent.in_function,
        }
    }

    /// Main's scope, which a function body's parent is wherever the
    /// definition is written — the resolver's rule.
    fn root(&self) -> &KeysScope<'p> {
        match self.parent {
            Some(parent) => parent.root(),
            None => self,
        }
    }

    /// The kind `name` is introduced with, or `None` if no scope in view
    /// introduces it.
    fn kind(&self, name: &str) -> Option<TargetKind> {
        match self.own.get(name) {
            Some(kind) => Some(*kind),
            None => self.parent.and_then(|parent| parent.kind(name)),
        }
    }

    /// What the bare `keys` operand `name` is here. A slot's kind is its
    /// callers' to decide, which type checking infers.
    fn keys_operand(&self, name: &str) -> KeysOperand {
        if self.in_function && is_collection_slot(name) {
            return KeysOperand::Slot;
        }
        let indexed = match self.kind(name) {
            Some(TargetKind::Map) => return KeysOperand::Map,
            Some(TargetKind::Array) => true,
            Some(TargetKind::Scalar) | None => self.in_function && name == "args",
        };
        KeysOperand::NotMap(crate::type_check::keys_non_map_reason(name, indexed))
    }
}

/// `names`, each with its kind from `kinds`: a name no declaration or fill
/// introduces is a scalar.
fn with_kinds(
    names: impl IntoIterator<Item = String>,
    kinds: &HashMap<String, TargetKind>,
) -> HashMap<String, TargetKind> {
    names
        .into_iter()
        .map(|name| {
            let kind = kinds.get(&name).copied().unwrap_or(TargetKind::Scalar);
            (name, kind)
        })
        .collect()
}

fn check_commands(stmts: &[Statement], cx: &CmdCx, diags: &mut Vec<Diagnostic>) {
    for stmt in stmts {
        check_cmd_in_stmt(stmt, cx, diags);
    }
}

/// A capture's producer (DD#139), checked like any other statement.
///
/// It used to get `check_cmdsub_heads`, which carried over the
/// head-must-be-literal rule and **nothing else**: everything keyed on *which*
/// command it is stayed behind. `$(mapfile -m q)` slipped past its DD#99
/// retirement, and `$(close abc)` reached a transform that had been promised a
/// validated argument and panicked on it. SB5113 now refuses a statement-only
/// builtin as a producer, and every rule keyed on the command still applies.
///
/// One exemption, carried by [`CmdPos`]: a value intrinsic is legal as a
/// producer, because that is the shape `transform` resolves into the value it
/// produces.
fn check_cmdsub_body(stmts: &[Statement], cx: &CmdCx, diags: &mut Vec<Diagnostic>) {
    for stmt in stmts {
        check_cmd_at(stmt, cx, CmdPos::Producer, diags);
    }
}

/// Where a command sits, for the one rule that depends on it: a value
/// intrinsic (`getenv`, `status`, `argc`, …) produces a value and is legal
/// only where something takes it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CmdPos {
    /// An ordinary statement — top level, a function body, a loop body. A
    /// value intrinsic here would discard its value.
    Statement,
    /// A capture's producer (DD#139). A value intrinsic is exactly right
    /// here; this is the shape that resolves into a value.
    Producer,
}

/// SB5073 for a value intrinsic outside the one position that takes its value.
///
/// Every name here is scalar-valued; the capture advice explicitly discards
/// a regex operation's separate boolean. The two **collection**
/// intrinsics are not in `VALUE_ONLY_INTRINSICS` and do not reach this
/// function; `keys` once was, and inherited a suggestion SB5025 rejects in as
/// many words. If a collection-valued name is ever added to that list, it
/// needs its own wording, not this one.
fn value_intrinsic_diag(name: &str, c: &Command, pos: CmdPos) -> Option<Diagnostic> {
    let capture = value_intrinsic_capture_spelling(name, c);
    let complaint = match pos {
        CmdPos::Producer => return None,
        CmdPos::Statement => format!(
            "`{name}` is a value intrinsic — it produces a value and is only \
             valid inside a command substitution, e.g. `{capture}`. \
             A bare statement would discard the value"
        ),
    };
    Some(Diagnostic::error_span(c.name.span, "SB5073", complaint))
}

fn value_intrinsic_capture_spelling(name: &str, c: &Command) -> String {
    let ellipsis = if c.args.is_empty() { "" } else { " …" };
    let discard = match crate::ssa::intrinsic_verdict(name, c.args.len())
        .and_then(crate::ssa::IntrinsicVerdict::required_use)
    {
        Some(_) => "- ",
        None => "",
    };
    format!("x=$({discard}{name}{ellipsis})")
}

fn check_cmd_in_stmt(stmt: &Statement, cx: &CmdCx, diags: &mut Vec<Diagnostic>) {
    check_cmd_at(stmt, cx, CmdPos::Statement, diags);
}

/// One statement's worth of command checking: the bodies of any command
/// substitutions in its expressions, its own head, and its child bodies.
///
/// DD#23 applies to a command substitution's head too. `$c hi` in statement
/// position was rejected while `$($c hi)` was accepted, then aborted at
/// runtime in native ("bare command passed to sash_exec") and silently
/// captured the empty string in c.
///
/// `pos` is the *statement's own* position. A nested body — an `if` arm, a
/// loop body — is never itself a substitution however short it is, so it
/// passes `CmdPos::Statement` down.
fn check_cmd_at(stmt: &Statement, cx: &CmdCx, pos: CmdPos, diags: &mut Vec<Diagnostic>) {
    if let StmtKind::Suppressed(inner) = &stmt.kind {
        check_cmd_at(inner, cx, pos, diags);
        return;
    }
    check_stmt_captures(stmt, cx, diags);
    let StmtKind::Command(c) = &stmt.kind else {
        return check_stmt_bodies(stmt, cx, diags);
    };
    // DD#23: a command name must be resolvable at compile time. A variable or
    // other expansion (`$x foo`) is a runtime-chosen command — reject it here
    // rather than letting it reach `sash_exec` at runtime.
    if !matches!(&c.name.kind, ExprKind::Literal(_)) {
        diags.push(bad_command_head_diag(&c.name));
        return;
    }
    check_command_head(expr_literal_str(&c.name), c, stmt, cx, pos, diags);
}

/// The capture producers in one statement's own expressions. A capture is no
/// scope (DD#139), so each producer sees the statement's scope — including,
/// for an `attest` command, the predicate binders that shadow an enclosing
/// binding for the whole command, as the resolver scopes them.
fn check_stmt_captures(stmt: &Statement, cx: &CmdCx, diags: &mut Vec<Diagnostic>) {
    let bodies = stmt.cmdsub_bodies();
    if bodies.is_empty() {
        return;
    }
    let binders = match &stmt.kind {
        StmtKind::Command(c) => crate::bindings::predicate_binders(c),
        _ => Vec::new(),
    };
    let predicate = KeysScope::predicate(cx.scope, binders);
    for body in bodies {
        check_cmdsub_body(body, &cx.within(&predicate), diags);
    }
}

/// The bodies a statement's own syntax names. A function body's parent scope
/// is main's wherever the definition is written: SB5071 rejects one anywhere
/// but the top level, and its commands are checked all the same.
fn check_stmt_bodies(stmt: &Statement, cx: &CmdCx, diags: &mut Vec<Diagnostic>) {
    if let StmtKind::Function(f) = &stmt.kind {
        let scope = KeysScope::body(cx.scope.root(), &f.body, true);
        return check_commands(&f.body, &cx.within(&scope), diags);
    }
    for body in stmt.structural_bodies() {
        check_commands(body, cx, diags);
    }
}

/// SB5011 for a command head that is not a literal. Two very different words
/// arrive here, and they want different explanations.
///
/// The arm was written for the DD#23 case — `$x foo`, a runtime-chosen command
/// — but a word that *looks* like an assignment and whose target is not a valid
/// identifier also lands here, because the `=` splits it into a `Concat` and so
/// it is not a `Literal` either. Telling the author of `a-b=1` that "a variable
/// or expansion can't be resolved at compile time" names a cause the line does
/// not have: there is no variable and no expansion in it.
///
/// The same fault once had a *third* shape, and this comment named it without
/// fixing it. Six quoted constants — `""`, `"echo"`, `"/bin/echo"`, `"ec"ho`,
/// `ec"ho"`, `'ec'ho` — reached the general message below and were told the
/// identical untruth. DG, 2026-10-11: "why would `\"\"` as a command use a
/// different error from `\'\'`?" They are now decided in the parser by
/// `normalize_command_head`. The claim below was still false of unquoted
/// constants until journal 740: a `$\X` piece (`ech$\\o`), a literal `$`
/// (`echo$`) and a leading `=` (`=1`) reached it too. The parser now judges
/// every constant head that is not one bare word, except the malformed
/// assignment answered here.
///
/// So the general message's stated reason is true of everything that still
/// receives it: whatever reaches it is either a malformed assignment target
/// (handled above) or a head containing a genuine expansion. Pinned by
/// `spec/errors.sh` qhead.20-21, which assert both sides of that — an
/// unquoted `Concat` keeps the assignment message, and an interpolating head
/// keeps this one — and by qhead.36-46, the unquoted constants.
fn bad_command_head_diag(name: &Expr) -> Diagnostic {
    if let Some(target) = malformed_assignment_target(&name.kind) {
        return Diagnostic::error_span(
            name.span,
            "SB5011",
            format!(
                "`{target}` is not a valid variable name, so this is neither an \
                 assignment nor a runnable command — a name is letters, digits \
                 and `_`, and cannot start with a digit"
            ),
        );
    }
    Diagnostic::error_span(
        name.span,
        "SB5011",
        "a command name must be a literal path — a variable or expansion \
         can't be resolved at compile time; use the literal path, \
         single-quote it if it contains a space, or `/usr/bin/env` for a \
         runtime tool"
            .to_string(),
    )
}

/// The intended target of a word that looks like an assignment: literal text,
/// then an unquoted `=`. `a-b=1` parses as a command whose name is
/// `Concat([Literal("a-b"), Literal("="), Literal("1")])`, so the target is the
/// literal run before the `=`.
///
/// An expansion to the *left* of the `=` (`9x[$i]=1`) returns `None` — that word
/// really does contain an expansion, so the dynamic-head wording fits it.
///
/// `normalize_command_head` asks the same question, so the parser leaves this
/// reading to the assignment message whatever the value's quoting (`9x="y"`).
pub(crate) fn malformed_assignment_target(kind: &ExprKind) -> Option<String> {
    let ExprKind::Concat(parts) = kind else {
        return None;
    };
    let mut target = String::new();
    for part in parts {
        match &part.kind {
            ExprKind::Literal(text) if text == "=" => {
                return (!target.is_empty()).then_some(target);
            }
            ExprKind::Literal(text) => target.push_str(text),
            _ => return None,
        }
    }
    None
}

/// Name-keyed half of `check_cmd_in_stmt`: everything that depends on *which*
/// command this is, once the head is known to be a literal.
fn check_command_head(
    name: &str,
    c: &Command,
    stmt: &Statement,
    cx: &CmdCx,
    pos: CmdPos,
    diags: &mut Vec<Diagnostic>,
) {
    if check_dynexec(name, stmt.span, diags) {
        return;
    }
    match name {
        // DD#14: `exec` replaces the running program (or manipulates its fds).
        // Its target — the first argument, for the replace form — must be
        // resolvable at compile time exactly like a command head; the fd-only
        // form (`exec >file`) has no target. (The `exec` head itself is a
        // BUILTIN, so it passes the resolvability check below.)
        "exec" => return check_exec_target(c, diags),
        // DD#14 fd-manipulation: `close N` closes a file descriptor. Its single
        // argument must be a literal non-negative fd number — the same
        // discipline as a `N>&M` dup target (no dynamic/variable fd).
        "close" => return check_close_arg(c, diags),
        // DD#53: `cd DIR` takes exactly one directory. The environment is a
        // separate namespace, so there is no `$HOME` to fall back on.
        "cd" => return check_cd_arg(c, diags),
        // DD#75 §3: `keys` has two forms — the `$(keys m)` splat and the
        // `keys m k` out-param fill — so which position is legal depends on
        // the spelling, not on the name. It cannot be in
        // `VALUE_ONLY_INTRINSICS` for the same reason `argv` cannot.
        "keys" => return diags.extend(keys_form_diag(c, pos, cx.scope)),
        "slice" => return diags.extend(slice_form_diag(c)),
        // A value-producing intrinsic (`$(getenv NAME)`, `$(status)`, …) is
        // legal only as a command-substitution head. In statement position its
        // value has nowhere to go, and it used to fall through to `sash_exec`
        // and abort at runtime on an internal assertion.
        n if VALUE_ONLY_INTRINSICS.contains(&n) => {
            diags.extend(value_intrinsic_diag(name, c, pos));
            return;
        }
        _ => {}
    }
    if is_valid_command(name, cx.funcs) {
        return;
    }
    diags.push(Diagnostic::error_span(
        stmt.span,
        "SB5011",
        format!(
            "command '{}' not found — {}",
            crate::legible::escape(name),
            crate::resolve::MISSING_COMMAND_ADVICE
        ),
    ));
}

/// DD#14: `close N` — the single argument must be a literal non-negative
/// file-descriptor number (`close 3`). A variable/expansion fd is a
/// runtime-chosen descriptor (rejected, like a dynamic exec target), and
/// zero or multiple args is a misuse. SB4052.
fn check_close_arg(c: &Command, diags: &mut Vec<Diagnostic>) {
    if c.args.len() != 1 {
        diags.push(Diagnostic::error_span(
            c.name.span,
            "SB4052",
            "`close` takes exactly one argument: a file-descriptor number (e.g. `close 3`)"
                .to_string(),
        ));
        return;
    }
    let arg = &c.args[0];
    let is_fd = matches!(&arg.kind,
        ExprKind::Literal(s) if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
            && s.parse::<i32>().is_ok());
    if !is_fd {
        diags.push(Diagnostic::error_span(
            arg.span,
            "SB4052",
            "`close` needs a literal file-descriptor number in 0..2147483647 (e.g. `close 3`) — \
             not a variable or expression"
                .to_string(),
        ));
    }
}

/// DD#53: `cd DIR` — exactly one argument. Sash variables and the environment
/// are separate namespaces, so there is no `$HOME` for a bare `cd` to fall back
/// on. Both backends used to answer the misuse silently: a bare `cd` set
/// `$? = 0` without moving (bash goes to `$HOME`), and a second argument was
/// dropped without a word. The fd sibling `close` has always been strict here.
/// Unlike `close`, the argument need not be a literal — `cd $dir` is a path,
/// not a runtime-chosen descriptor. SB4066.
fn check_cd_arg(c: &Command, diags: &mut Vec<Diagnostic>) {
    if c.args.len() != 1 {
        diags.push(Diagnostic::error_span(
            c.name.span,
            "SB4066",
            "`cd` takes exactly one argument: a directory (e.g. `cd /tmp`)".to_string(),
        ));
    }
}

/// DD#14: validate the target of `exec CMD args…` (the replace form). `CMD`
/// (the first argument) must be a literal, compile-time-resolvable **external**
/// command — the same discipline as a command head (DD#23), since `exec`
/// replaces the process image with it. A variable/expansion target is a
/// runtime-chosen command (SB5011); an unresolvable one is not-found (SB5011).
/// The fd-only form (`exec > file`, no target argument) is allowed.
fn check_exec_target(c: &Command, diags: &mut Vec<Diagnostic>) {
    if let Some(target) = c.args.first() {
        diags.extend(crate::resolve::resolve_exec_target(target).err());
    }
}

/// replacement surface currently implemented (the `s///` sugar desugars
/// to it). A dynamic (interpolated) replacement is not statically
/// checkable and is skipped.
fn check_regex_replacements(stmts: &[Statement], diags: &mut Vec<Diagnostic>) {
    for stmt in stmts {
        walk_exprs_in_stmt(stmt, &mut |expr, span| {
            if let ExprKind::CommandSubstitution(capture) = &expr.kind {
                check_replacement_in_stmt(capture.producer().statement(), span, diags);
            }
        });
    }
}

fn check_replacement_in_stmt(stmt: &Statement, span: Span, diags: &mut Vec<Diagnostic>) {
    let Some(c) = crate::ir::value_command(stmt) else {
        return;
    };
    let name = expr_literal_str(&c.name);
    if (name != "sub" && name != "gsub") || c.args.len() != 3 {
        return;
    }
    let Some(rep) = static_replacement_str(&c.args[2]) else {
        return; // interpolated replacement — not statically checkable
    };
    if let Some(bad) = invalid_replacement_escape(&rep) {
        diags.push(Diagnostic::error_span(
            span,
            "SB4033",
            format!(
                "invalid escape `\\{}` in a {} replacement — only \\0–\\9 (backrefs) and \\\\ (literal backslash) are allowed",
                bad, name
            ),
        ));
    }
}

/// Extract the replacement's static byte string, or `None` if any part is
/// interpolated (dynamic). `'…'`/`"…"`/concatenation of literals collapse
/// to their bytes (DD#64: backslash is verbatim in both quote styles).
fn static_replacement_str(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Literal(s) | ExprKind::SingleQuoted(s) => Some(s.clone()),
        ExprKind::DoubleQuoted(parts) | ExprKind::Concat(parts) => {
            let mut out = String::new();
            for p in parts {
                match &p.kind {
                    ExprKind::Literal(s) | ExprKind::SingleQuoted(s) => out.push_str(s),
                    _ => return None,
                }
            }
            Some(out)
        }
        _ => None,
    }
}

/// Returns a description of the first invalid `\`-escape in a replacement,
/// or `None` if every escape is a valid `\0`–`\9` / `\\`.
fn invalid_replacement_escape(rep: &str) -> Option<String> {
    let b = rep.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' {
            match b.get(i + 1) {
                Some(&c) if c.is_ascii_digit() || c == b'\\' => i += 2,
                Some(&c) => return Some((c as char).to_string()),
                None => return Some("<end of replacement>".to_string()),
            }
        } else {
            i += 1;
        }
    }
    None
}

fn is_valid_command(name: &str, funcs: &HashSet<String>) -> bool {
    // Absolute path: always valid
    if name.starts_with('/') {
        return true;
    }
    // Relative path (`./x`, `foo/bar`): not runnable, but let `resolve` own
    // the DD#23 rejection (SB5051) so every position reports the same
    // diagnostic — don't preempt it with a generic SB5011 "not found" here.
    if name.contains('/') {
        return true;
    }
    // Builtin
    if BUILTINS.contains(&name) {
        return true;
    }
    // Declared function
    if funcs.contains(name) {
        return true;
    }
    // No `*` arm. It used to pass any bare name containing a star, on the
    // assumption that a glob head expands at runtime. DD#39 makes the glob
    // star-only, and DG (2026-10-10) scoped it to array context: in command
    // position `*` is an ordinary filename byte, so `ech*` names a program
    // that does not exist and must be rejected rather than quietly falling
    // through to the PATH search for `echo`.
    //
    // PATH-resolvable. The search takes the name whatever it holds, since
    // `/` was judged above. It once skipped a name holding `$` as a "special
    // character", but a literal head holding one is a constant name by now:
    // the parser judges its spelling (SB5096), and an expansion is SB5011.
    // So `'$'` was reported "not found" while it stood on PATH (DD#23 rules
    // 9-10).
    //
    // Shared, sysroot-aware resolution (DD#23): honors --sysroot=<dir> and
    // --sysroot=<image.squashfs> so a cross-compile target's commands aren't
    // rejected just because they're absent from the build host's PATH. A name
    // no program may run (SB5117), or a first match at a path no program may
    // run (SB5011), counts as found: `resolve` says why it cannot be used,
    // which "not found" here would hide.
    !matches!(
        crate::resolve::resolve_command_path(name),
        crate::resolve::PathSearch::Missing
    )
}

// ── Taint tracking (SB5020) ───────────────────────────────────────
//
// Forward dataflow analysis: track which variables hold tainted data.
// A variable is tainted if its value came from:
//   - $(getenv NAME), $(argv N)  — external input
//   - kernel-backed captures    — bytes read from a pipe or memfd
//   - read from any fd          — including compiler-generated pipes
// A variable is clean if:
//   - assigned from literals, arithmetic, clean variables
//   - compiler-owned buffer copies (including buffered captures)
//   - function parameters ($1-$9) inside function bodies
//   - attest explicitly removes taint after validation
//
// SECURITY: This is definition-based, NOT name-based. There is no
// "clean list" of variable names. Taint flows through assignment.

use crate::output_taint::{
    redirect_reads_new_input, stage_runs_in_parent, OutputPaths, OutputTaint, Site,
};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::collections::HashSet;

/// Run taint analysis: track which variables hold tainted data,
/// reject any use of tainted variables outside attest expressions.
///
/// DD#127: summarize each function independently of its callers. The empty
/// entry measures its own taint; singleton global/slot entries measure inherited
/// flows and conditional diagnostics. Calls apply these summaries in source
/// order. No function may leave its own taint in a global or slot (SB5067).
/// A function whose output reaches two or more acquisitions owns that output
/// and must attest its own acquisition (SB5100).
///
/// DD#100 slots are mapped to the actual collection identities at each call.
/// Positional arguments are checked at the call (DD#46).
#[derive(Default)]
pub(crate) struct TaintAnalysis {
    pub(crate) diagnostics: Vec<Diagnostic>,
    /// DD#122's faults found by the output-site census: a displaced or unread
    /// pipe into a pipeline stage (SB4078, SB4079). They are not a taint
    /// question, so `--no-taint` keeps them; `prepare_program` reports
    /// them after the type check and the transform.
    pub(crate) pipe_faults: Vec<Diagnostic>,
    pub(crate) signal_pairs: HashSet<(Span, Span)>,
    pub(crate) output: OutputTaint,
    pub(crate) function_summaries: HashMap<String, FnSummary>,
    pub(crate) input_observations: InputObservations,
    exit_reads: std::collections::BTreeMap<String, Vec<Diagnostic>>,
    sources: HashMap<String, (Span, String)>,
}

impl TaintAnalysis {
    pub(crate) fn check_signal_entries(
        &self,
        entries: &[(Span, HashSet<String>)],
    ) -> Vec<Diagnostic> {
        let main = TerminalLog {
            sources: self.sources.clone(),
            exits: entries
                .iter()
                .map(|(span, names)| TerminalEntry {
                    span: *span,
                    via: "a signal checkpoint".to_string(),
                    state: Tainted {
                        names: names.clone(),
                        ..Tainted::default()
                    },
                })
                .collect(),
        };
        let mut diags = Vec::new();
        report_exit_requirements(&self.exit_reads, &main, &mut diags);
        diags
    }
}

/// Actual ownership queries, not complete value taint or runtime reachability.
/// Keep distinct observed contexts instead of overwriting or unioning them.
pub(crate) type InputObservations = RefCell<BTreeMap<NodeId, Vec<InputObservation>>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InputObservation {
    pub(crate) source: NodeSource,
    pub(crate) kind: InputObservationKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum InputObservationKind {
    Output {
        site: OutputQuerySite,
        paths: OutputPaths,
        stdin: Origins,
        origins: Origins,
    },
    Reader {
        input: ReaderInput,
        target: String,
        origins: Origins,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OutputQuerySite {
    Capture,
    PipelineStage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReaderInput {
    Arguments,
    Stdin,
    Pipeline,
}

pub(crate) fn check_taint(
    program: &Program,
    scratch_bindings: &crate::scratch::Bindings,
    discards: &HashSet<String>,
) -> TaintAnalysis {
    let mut tainted = Tainted::default();
    let mut diags = Vec::new();
    let map_names = collect_map_names(program);
    let mut interface = crate::bindings::global_names(program);
    interface.extend((0..MAX_COLLECTION_SLOTS).map(collection_slot_name));
    let census = take_census(program);
    let mut analysis = TaintAnalysis {
        output: OutputTaint::new(program),
        ..TaintAnalysis::default()
    };
    let (output_sites, pipe_faults) = analysis.output.output_sites(program);
    analysis.pipe_faults = pipe_faults;
    let empty = HashMap::new();
    let input = Origins::new();
    let scratch = BodyCx::default();
    let signal_pairs = RefCell::new(HashSet::new());
    let attempts = crate::transform::AttemptSites::new(program);
    let base = SlotCx {
        scratch: scratch_bindings,
        discards,
        probing: false,
        map_names: &map_names,
        interface: &interface,
        fns: &census.fns,
        output: &analysis.output,
        output_sites: &output_sites,
        input_observations: &analysis.input_observations,
        summaries: &empty,
        fname: "",
        body: &scratch,
        log: None,
        stdin: &input,
        pipe_reader: None,
        failed_attests: &[],
        terminal_live: program.handlers().next().is_some(),
        signal_pairs: &signal_pairs,
        attempts: &attempts,
        attempting: false,
        handled: false,
        flow_live: true,
        condition_abort: None,
    };
    analysis.function_summaries = build_summaries(program, &census, &base);
    let cx = SlotCx {
        summaries: &analysis.function_summaries,
        ..base
    };
    taint_block(
        &program.statements,
        &mut tainted,
        &JustTainted::new(),
        &cx,
        &mut diags,
    );
    let mut terminals = scratch.terminals.take();
    if block_falls_through(&program.statements) {
        terminals.exits.push(TerminalEntry {
            span: program
                .statements
                .last()
                .map_or(Span::new(1, 1), |s| s.span),
            via: "normal fall-through".to_string(),
            state: tainted,
        });
    }
    let exit_reads = check_terminal_bodies(program, &terminals, &cx, &mut diags);
    for (f, span) in program.statements.iter().filter_map(as_function_def) {
        diags.extend(check_function_def(f, span, &cx));
    }
    analysis.diagnostics = diags;
    analysis.signal_pairs = signal_pairs.into_inner();
    analysis.exit_reads = exit_reads;
    analysis.sources = terminals.sources;
    analysis
}

struct HandlerRequirements {
    diags: Vec<Diagnostic>,
    reads: std::collections::BTreeMap<String, Vec<Diagnostic>>,
    sources: HashMap<String, (Span, String)>,
}

fn handler_requirements(body: &[Statement], cx: &SlotCx) -> HandlerRequirements {
    let (base, _) = walk_scope(body, "", &Tainted::default(), cx);
    let mut reads = std::collections::BTreeMap::new();
    for name in cx.interface.iter().filter(|name| !is_collection_slot(name)) {
        let mut entry = Tainted::default();
        entry.replace(name, Origins::from([TaintOrigin::Incoming]));
        let (walk, _) = walk_scope(body, "", &entry, cx);
        let inherited = inherited_attest_requirements(&walk, name, "handler");
        let mut required = diag_difference(walk.diags, &base.diags);
        required.extend(inherited);
        if !required.is_empty() {
            reads.insert(name.clone(), required);
        }
    }
    HandlerRequirements {
        diags: base.diags,
        reads,
        sources: base.terminals.sources,
    }
}

fn inherited_attest_requirements(walk: &BodyWalk, name: &str, body: &str) -> Vec<Diagnostic> {
    walk.ownership_reads(&TaintOrigin::Incoming)
        .into_iter()
        .filter(|site| {
            !walk
                .diags
                .iter()
                .any(|diag| diag.code == "SB5088" && diag.line == site.line && diag.col == site.col)
        })
        .map(|site| {
            Diagnostic::error_at(
                site.line,
                site.col,
                "SB5088",
                format!("attest of inherited `{name}` requires a fresh acquisition in this {body}"),
            )
        })
        .collect()
}

fn check_terminal_bodies(
    program: &Program,
    main: &TerminalLog,
    cx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) -> std::collections::BTreeMap<String, Vec<Diagnostic>> {
    let mut sources = main.sources.clone();
    let mut exit_reads = std::collections::BTreeMap::new();
    if let Some(body) = &program.exit_block {
        let requirements = handler_requirements(body, cx);
        report_exit_requirements(&requirements.reads, main, diags);
        exit_reads = requirements.reads;
        diags.extend(requirements.diags);
        for (name, site) in requirements.sources {
            sources.entry(name).or_insert(site);
        }
    }
    if let Some(body) = &program.err_block {
        report_err_requirements(handler_requirements(body, cx), &sources, diags);
    }
    exit_reads
}

fn report_err_requirements(
    requirements: HandlerRequirements,
    sources: &HashMap<String, (Span, String)>,
    diags: &mut Vec<Diagnostic>,
) {
    for (name, reads) in requirements.reads {
        let Some((source, via)) = sources.get(&name) else {
            continue;
        };
        for read in reads {
            diags.push(Diagnostic::error_at(
                read.line,
                read.col,
                read.code,
                format!(
                    "ERR incoming `{name}` may be tainted by {via} at {}:{}; \
                     inherited data requires `:!`: {}",
                    source.line, source.col, read.message
                ),
            ));
        }
    }
    diags.extend(requirements.diags);
}

fn report_exit_requirements(
    requirements: &std::collections::BTreeMap<String, Vec<Diagnostic>>,
    main: &TerminalLog,
    diags: &mut Vec<Diagnostic>,
) {
    for entry in &main.exits {
        report_exit_entry(requirements, &main.sources, entry, diags);
    }
}

fn report_exit_entry(
    requirements: &std::collections::BTreeMap<String, Vec<Diagnostic>>,
    sources: &HashMap<String, (Span, String)>,
    entry: &TerminalEntry,
    diags: &mut Vec<Diagnostic>,
) {
    for (name, reads) in requirements
        .iter()
        .filter(|(name, _)| entry.state.contains(*name))
    {
        let source = sources.get(name).map_or_else(
            || "incoming taint".to_string(),
            |(span, via)| format!("{via} at {}:{}", span.line, span.col),
        );
        for read in reads {
            diags.push(Diagnostic::error_span(
                entry.span,
                read.code,
                format!(
                    "{} enters EXIT with unresolved `{name}` ({source}); \
                     EXIT requires it at {}:{}: {}",
                    entry.via, read.line, read.col, read.message
                ),
            ));
        }
    }
}

/// DD#121 R1: the names the *immediately preceding* sibling statement tainted.
///
/// An `attest` clears taint only for a subject in this set, which is what makes
/// the whole set grow-only: an insert and its matching removal are always one
/// statement apart in one block, so nothing observes the taint in between and
/// no removal can cross a block boundary or a branch merge.
#[derive(Clone, Default)]
struct JustTainted {
    names: HashSet<String>,
    sites: HashMap<String, HashSet<Span>>,
}

impl std::ops::Deref for JustTainted {
    type Target = HashSet<String>;
    fn deref(&self) -> &Self::Target {
        &self.names
    }
}

impl JustTainted {
    fn new() -> Self {
        Self::default()
    }

    fn from_source(names: HashSet<String>, span: Span) -> Self {
        let sites = names
            .iter()
            .map(|name| (name.clone(), HashSet::from([span])))
            .collect();
        Self { names, sites }
    }

    fn extend(&mut self, other: Self) {
        self.names.extend(other.names);
        for (name, sites) in other.sites {
            self.sites.entry(name).or_default().extend(sites);
        }
    }

    fn retain_fresh(&mut self, state: &Tainted) {
        self.names
            .retain(|name| !state.origins(name).contains(&TaintOrigin::Unrefreshed));
        self.sites.retain(|name, _| self.names.contains(name));
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum TaintOrigin {
    Shared(String),
    Abandoned(String),
    Unrefreshed,
    Incoming,
    Stdin,
}

pub(crate) type Origins = BTreeSet<TaintOrigin>;

/// DD#128 rule 9: why a tainted name may not yet be written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Pending {
    /// A successful acquisition at this statement, not yet disposed of.
    At(Span),
    /// A function input that arrived unresolved, not yet disposed of.
    Incoming,
}

/// Read checks need only the name set. Mutations also maintain ownership;
/// there is deliberately no mutable dereference to the underlying set.
#[derive(Clone, Default, PartialEq, Eq)]
struct Tainted {
    names: HashSet<String>,
    origins: HashMap<String, Origins>,
    /// DD#128 rule 9: the undisposed acquisitions each name may hold. Its keys
    /// are always a subset of `names`.
    pending: HashMap<String, HashSet<Pending>>,
}

impl std::ops::Deref for Tainted {
    type Target = HashSet<String>;

    fn deref(&self) -> &Self::Target {
        &self.names
    }
}

impl Tainted {
    fn insert(&mut self, name: String) {
        self.names.insert(name);
    }

    fn add_origins(&mut self, name: &str, origins: Origins) {
        if !origins.is_empty() {
            self.origins
                .entry(name.to_string())
                .or_default()
                .extend(origins);
        }
    }

    fn replace(&mut self, name: &str, origins: Origins) {
        self.remove(name);
        self.insert(name.to_string());
        self.add_origins(name, origins);
    }

    fn remove(&mut self, name: &str) {
        self.names.remove(name);
        self.origins.remove(name);
        self.pending.remove(name);
    }

    fn retain(&mut self, keep: impl FnMut(&String) -> bool) {
        self.names.retain(keep);
        self.origins.retain(|name, _| self.names.contains(name));
        self.pending.retain(|name, _| self.names.contains(name));
    }

    fn origins(&self, name: &str) -> Origins {
        self.origins.get(name).cloned().unwrap_or_default()
    }

    fn extend(&mut self, other: Self) {
        self.names.extend(other.names);
        for (name, origins) in other.origins {
            self.add_origins(&name, origins);
        }
        for (name, sites) in other.pending {
            self.pending.entry(name).or_default().extend(sites);
        }
    }

    fn is_subset(&self, other: &Self) -> bool {
        self.names.is_subset(&other.names)
            && self
                .origins
                .iter()
                .all(|(name, origins)| origins.is_subset(&other.origins(name)))
            && self.pending.iter().all(|(name, sites)| {
                sites
                    .iter()
                    .all(|site| other.pending.get(name).is_some_and(|o| o.contains(site)))
            })
    }

    /// DD#128 rule 9: the acquisition `name` just made at `span` must be
    /// disposed of before `name` is written again.
    fn acquire(&mut self, name: &str, span: Span) {
        self.mark_pending(name, Pending::At(span));
    }

    /// A function input arrives unresolved: the body must dispose of it before
    /// writing it.
    fn acquire_incoming(&mut self, name: &str) {
        self.mark_pending(name, Pending::Incoming);
    }

    fn mark_pending(&mut self, name: &str, why: Pending) {
        if self.names.contains(name) {
            self.pending.insert(name.to_string(), HashSet::from([why]));
        }
    }

    fn discharge(&mut self, name: &str) {
        self.pending.remove(name);
    }

    fn discharge_all<'n>(&mut self, names: impl IntoIterator<Item = &'n String>) {
        for name in names {
            self.discharge(name);
        }
    }

    fn is_pending(&self, name: &str) -> bool {
        self.pending.contains_key(name)
    }

    /// Whether `name` still holds an input that arrived unresolved.
    fn holds_incoming(&self, name: &str) -> bool {
        self.pending
            .get(name)
            .is_some_and(|sites| sites.contains(&Pending::Incoming))
    }

    /// Add what `name` owes, when it is tainted; a set is never left empty.
    fn add_pending(&mut self, name: &str, sites: &[Pending]) {
        if self.names.contains(name) && !sites.is_empty() {
            let owed = self.pending.entry(name.to_string()).or_default();
            owed.extend(sites.iter().copied());
        }
    }

    /// The undisposed acquisitions `name` may hold, in source order; an
    /// unresolved arrival sorts first.
    fn pending_sites(&self, name: &str) -> Vec<Pending> {
        let mut sites: Vec<Pending> = self
            .pending
            .get(name)
            .into_iter()
            .flatten()
            .copied()
            .collect();
        sites.sort_by_key(|site| match site {
            Pending::Incoming => (0, 0, 0),
            Pending::At(span) => (1, span.line, span.col),
        });
        sites
    }

    /// Take the disposals a walk from this state made: a name it left no
    /// longer pending was attested, consumed or written on its failure edge.
    fn adopt_disposals(&mut self, after: &Tainted) {
        self.pending
            .retain(|name, _| after.pending.contains_key(name));
    }
}

/// One step of a DD#121 block walk: run `stmt`, then report the names it taints
/// — the `just` set the *next* statement's attest is allowed to clear.
fn taint_step(
    stmt: &Statement,
    tainted: &mut Tainted,
    just: &JustTainted,
    cx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) -> JustTainted {
    let snap = cx.log.map(|log| (log, log.bump(), tainted.clone()));
    taint_stmt(stmt, tainted, just, cx, diags);
    if cx.probing {
        return JustTainted::new();
    }
    let mut taints = stmt_taints(stmt, cx);
    taints.retain_fresh(tainted);
    if cx.terminal_live {
        record_terminal_sources(stmt.span, &taints, cx);
    }
    if let Some((log, mark, before)) = snap {
        log_sites(log, mark, stmt, &before, tainted, &taints, cx.interface);
    }
    taints
}

fn record_terminal_sources(span: Span, taints: &JustTainted, cx: &SlotCx) {
    let mut terminals = cx.body.terminals.borrow_mut();
    for name in taints.intersection(cx.interface) {
        terminals
            .sources
            .entry(name.clone())
            .or_insert_with(|| (span, "acquisition".to_string()));
    }
}

/// DD#121: the names `stmt` itself taints.
///
/// Deliberately NOT the difference the statement made to the incoming set. A
/// name that is already tainted makes no difference to it, yet a second
/// `argv a` is still the operation that taints `a` and the attest below it is
/// still adjacent. So the effect is measured against an empty set.
///
/// Every statement kind is measured, not just the leaves. R1 is a locality
/// rule, not the soundness mechanism — the per-path merge is what makes a
/// removal unobservable elsewhere — so "the statement above taints it" is the
/// whole test, whatever shape that statement has. `h=$(getenv X) || h=DEF` is
/// one statement and does taint `h`.
fn stmt_taints(stmt: &Statement, cx: &SlotCx) -> JustTainted {
    let scratch = BodyCx::default();
    let probe_cx = SlotCx {
        probing: true,
        log: None,
        body: &scratch,
        condition_abort: None,
        ..*cx
    };
    let mut probe = Tainted::default();
    let mut discard = Vec::new();
    taint_stmt(
        stmt,
        &mut probe,
        &JustTainted::new(),
        &probe_cx,
        &mut discard,
    );
    JustTainted::from_source(probe.names, stmt.span)
}

/// Walk a block of statements in order, threading DD#121's adjacency set.
///
/// `initial_just` is empty for a nested body — a body cannot attest something
/// tainted outside it — and the caller's `just` for the two positions that are
/// syntactically adjacent to the preceding statement: an `if` condition and the
/// left operand of `&&`/`||`. That is what lets `argv a` be followed by
/// `if attest v in a [[ … ]]`.
fn taint_block(
    stmts: &[Statement],
    tainted: &mut Tainted,
    initial_just: &JustTainted,
    cx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) -> JustTainted {
    let mut just = initial_just.clone();
    let mut terminal_live = cx.terminal_live;
    let mut flow_live = cx.flow_live;
    for (index, stmt) in stmts.iter().enumerate() {
        let last = index + 1 == stmts.len();
        let inner = SlotCx {
            terminal_live,
            flow_live,
            handled: cx.handled && last,
            condition_abort: cx.condition_abort.filter(|_| last),
            ..*cx
        };
        just = taint_step(stmt, tainted, &just, &inner, diags);
        let continues = taint_falls_through(std::slice::from_ref(stmt), &inner);
        terminal_live &= continues;
        flow_live &= continues;
    }
    just
}

/// DD#121: a loop body runs 0..n times, so a name tainted late in the body is
/// tainted at the *top* of the next iteration. One pass would miss that, so the
/// entry state is driven to a fixpoint before the real walk.
///
/// Names and origins are finite, and joining a back edge into the head is
/// monotone. Probes retain the enclosing depth but discard every outward
/// effect; diagnostics and source sites come from the final stable walk.
fn loop_entry_fixpoint(
    entry: &Tainted,
    cx: &SlotCx,
    mut back_edge: impl FnMut(&Tainted, &SlotCx, &mut Vec<Diagnostic>) -> Tainted,
) -> Tainted {
    let frame = BodyCx {
        loops: RefCell::new(vec![LoopExits::default(); cx.body.loops.borrow().len()]),
        ..BodyCx::default()
    };
    let probe_cx = SlotCx {
        body: &frame,
        log: None,
        ..*cx
    };
    let mut head = entry.clone();
    loop {
        let next = back_edge(&head, &probe_cx, &mut Vec::new());
        if next.is_subset(&head) {
            return head;
        }
        head.extend(next);
    }
}

// ── DD#46 / DD#60: top-level positional rejection (SB5024) ────────
//
// `$@`, `$*`, `$1..$N`, `$#` are function-local — they refer to the
// nearest enclosing call's arguments, never to program argv. At top
// level they are a compile error directing to the argv/arg/argc
// builtins. Inside a function body they are clean and accepted (the
// caller's args are statically visible). `$0` is handled separately by
// REJECTED_POSITIONAL (SB5017) because it is unsupported everywhere,
// not just at top level.

/// Reject top-level positional parameters, directing to the DD#60 builtins.
/// DD#84: `${…:~}` (elide) is legal only in an *elidable position* — a direct
/// argument of a command / builtin, or a direct element of an array literal —
/// where dropping the token is well-defined. Anywhere a value is required (a
/// scalar assignment RHS, a `[[ ]]` operand, a subscript index, nested inside a
/// concatenation / double-quote) it is rejected: SB5046. `:~` never yields a
/// value, so a non-list position has no meaning (use `:-` for a default).
pub fn check_elide_positions(program: &Program) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for stmt in program.bodies().flatten() {
        check_elide_stmt(stmt, &mut diags);
    }
    diags
}

fn check_elide_stmt(stmt: &Statement, diags: &mut Vec<Diagnostic>) {
    // A command's direct args are elidable; its name is not.
    match &stmt.kind {
        StmtKind::Command(c) => {
            check_elide_expr(&c.name, false, diags);
            let name = expr_literal_str(&c.name);
            for (index, a) in c.args.iter().enumerate() {
                check_elide_expr(a, command_arg_elidable(name, index), diags);
            }
        }
        _ => stmt.direct_exprs(&mut |e| check_elide_expr(e, false, diags)),
    }
    // A bare `(( … ))` holds an `ArithExpr` directly, which `direct_exprs`
    // cannot surface (same shape as walk_param_names_in).
    if let StmtKind::ArithTest(a) = &stmt.kind {
        check_elide_arith(a, diags);
    }
    check_elide_children(stmt, diags);
}

/// DD#84: is this command's argument list an **elidable** position — one
/// where `${x:~}` may contribute zero tokens?
///
/// The DD names three elidable positions, "a position where a token is one
/// of a *sequence* and dropping it is well-defined":
///
///   1. an external / command argument list (`ls ${args[0]:~} rest`);
///   2. a `sash`-**varargs** builtin arg list (`echo ${x:~}`);
///   3. an array literal element — not a command, handled by the expression
///      walk rather than here.
///
/// So for a command the question is exactly "is this a fixed-arity builtin?",
/// and [`crate::ssa::BuiltinCmd::from_name`] is the canonical answer. A name
/// it does not recognise is an external program or a user function call —
/// both are (1).
///
/// **This is an allowlist, and it is total on purpose — do not add a
/// wildcard.** It used to read `!matches!(name, "readline" | "read")`, which
/// was never a design: those two were the exceptions that had been
/// *reported*, each appended after it panicked codegen. Eleven more were
/// still open (`cd`, `match`, `sub`, `gsub`, `toupper`, `tolower`, `strlen`,
/// `basename`, `dirname`, `return`, `exec`), and the same list had already
/// been patched twice before — once for arithmetic, once for `read`. Under a
/// denylist a newly added builtin is elidable by default and its failure mode
/// is an ICE; under this one it is non-elidable until someone decides
/// otherwise, and the arms below make that a decision the compiler will not
/// let anyone skip.
fn command_arg_elidable(name: &str, index: usize) -> bool {
    use crate::ssa::BuiltinCmd as B;
    match B::from_name(name) {
        // (1) An external program or a user function call: `from_name` knows
        // neither, so both arrive as `Other`.
        B::Other => true,

        // (2) Varargs output builtins and command-bearing exec.
        // DD136 rejects source noop operands separately.
        B::Echo | B::Write | B::Exec | B::Noop | B::Nb => true,
        B::Glob => index >= 1,
        B::Rglob => index >= 2,

        // Fixed-arity builtins. Dropping an argument here does not shorten a
        // list, it SHIFTS the roles — `read ${u:~} f` becomes `read f` and
        // reads stdin instead, a different input source chosen silently. That
        // is the DD#69 hazard, so the slot is non-elidable and SB5046 says so.
        B::Cd
        | B::Read
        | B::Mapfile
        | B::Argv
        | B::Slice
        | B::Unset
        | B::Wait
        | B::Close
        | B::Signal
        | B::Exit
        | B::Fail
        | B::Return
        | B::Break
        | B::Continue => false,

        // Value-producing intrinsics: every one has a fixed arity in
        // `ssa::value_intrinsic_arity`, or (`join`, `matchall`) a fixed first
        // role followed by a collection, which is not a free-form list either.
        B::Len
        | B::Strlen
        | B::Keys
        | B::Join
        | B::Sub
        | B::Gsub
        | B::Match
        | B::MatchAll
        | B::Toupper
        | B::Tolower
        | B::Basename
        | B::Dirname => false,

        // `[[ … ]]` and its attest form. DD#84 lists a `[[ … ]]` operand
        // among the NON-elidable positions by name: an operand that vanished
        // would change which test is being run, not shorten a list.
        B::Test | B::Attest => false,

        // Compiler-internal sigils. The transform synthesises these; a user
        // cannot write one, so no `:~` can reach their arguments. `false` is
        // the answer that stays correct if that ever changes.
        B::NegateTestResult
        | B::SetTestFromStatus
        | B::SetTestFromPipe
        | B::LetExit
        | B::TestValue
        | B::StoreBgPid
        | B::TrapSignal
        | B::SignalFlag
        | B::SignalCheckpoint
        | B::TableDelete
        | B::TableDeleteIdx => false,
    }
}

/// Recurse into a statement's nested bodies.
fn check_elide_children(stmt: &Statement, diags: &mut Vec<Diagnostic>) {
    for body in stmt.child_bodies() {
        check_elide_stmt_seq(body, diags);
    }
}

/// Arithmetic is a value context: an imported `${…}` there can never be
/// elided, so every embedded expansion is checked non-elidable. Without this
/// the walk stopped at the `ArithExpr` boundary and `(( y = ${x:~} ))` reached
/// codegen, where lowering a scalar `ElideEmpty` panics. Roots only:
/// `check_elide_expr` recurses itself, so the descending walk reported a
/// nested `$(( ${m[${x:~}]:-0} ))` elide twice.
fn check_elide_arith(a: &crate::ir::ArithExpr, diags: &mut Vec<Diagnostic>) {
    crate::ir::walk_arith_expansion_roots(a, &mut |e| check_elide_expr(e, false, diags));
}

/// **Total over `ExprKind` on purpose — do not add a wildcard.** The `_` this
/// replaced skipped a `$(<…)` path, so `$(<${x:~})` reached lowering and
/// panicked there instead of meeting SB5046.
fn check_elide_expr(expr: &Expr, elidable: bool, diags: &mut Vec<Diagnostic>) {
    match &expr.kind {
        ExprKind::ParameterExpansion(pe) => check_elide_pexp(pe, expr.span, elidable, diags),
        // Array-literal elements are elidable; every other sub-expr is not.
        ExprKind::Array(elems) => check_elide_seq(elems, true, diags),
        ExprKind::DoubleQuoted(parts) | ExprKind::Concat(parts) => {
            check_elide_seq(parts, false, diags)
        }
        ExprKind::AssocArray(pairs) => check_elide_pairs(pairs, diags),
        ExprKind::Subscript { index, .. } => check_elide_expr(index, false, diags),
        // A slurp path names one file, so it needs a value.
        ExprKind::SlurpFile(path) => check_elide_expr(path, false, diags),
        // A `[[ … ]]` test arrives as a command arg (elidable=true above), but
        // its operands are value positions — reset to non-elidable.
        ExprKind::Test(t) => check_elide_test(t, diags),
        // `$(( … ))` in value position — its operands are value positions too.
        ExprKind::Arithmetic(a) => check_elide_arith(a, diags),
        // Statement recursion reaches a capture's producer (`child_bodies`).
        ExprKind::CommandSubstitution(_) => {}
        ExprKind::Literal(_) | ExprKind::SingleQuoted(_) | ExprKind::SimpleExpansion(_) => {}
    }
}

fn check_elide_seq(parts: &[Expr], elidable: bool, diags: &mut Vec<Diagnostic>) {
    for p in parts {
        check_elide_expr(p, elidable, diags);
    }
}

fn check_elide_pairs(pairs: &[(String, Expr)], diags: &mut Vec<Diagnostic>) {
    for (_, v) in pairs {
        check_elide_expr(v, false, diags);
    }
}

fn check_elide_stmt_seq(stmts: &[Statement], diags: &mut Vec<Diagnostic>) {
    for s in stmts {
        check_elide_stmt(s, diags);
    }
}

/// Render the expansion the way the author wrote it.
///
/// DD#91's 2026-09-09 addendum split `!` out of the operator into its own
/// flag, so `pe.operator` alone spells `${x:~}` for someone who actually
/// wrote `${x:!~}` — quoting a different expansion back at them.
fn elide_sigil(pe: &ParameterExpansion) -> String {
    let op = pe.operator.as_deref().unwrap_or(":~");
    if pe.taint_off {
        format!(":!{}", op.trim_start_matches(':'))
    } else {
        op.to_string()
    }
}

/// What to suggest to an author whose `:~`/`:!~` landed in a value position.
///
/// The `!` has to survive the rewrite. Advising plain `${x:-DEFAULT}` for a
/// `:!~` drops the taint override, so following it trades SB5046 for
/// SB5020 — the forced read is exactly what the advice removed.
fn elide_advice(taint_off: bool, name: &str) -> String {
    if taint_off {
        return format!(
            "use `${{{name}:!-DEFAULT}}` for an empty/default value — keep the \
             `!`, or the subject's taint comes back"
        );
    }
    format!("use `${{{name}:-DEFAULT}}` for an empty/default value")
}

fn check_elide_pexp(
    pe: &ParameterExpansion,
    span: Span,
    elidable: bool,
    diags: &mut Vec<Diagnostic>,
) {
    if pe.operator.as_deref() == Some(":~") && !elidable {
        // `:!` alone never reaches here: the addendum made it a flag, so its
        // operator is `None` and it is legal in every position a bare
        // expansion is. Only the elide (`:~`, `:!~`) is position-restricted.
        let sigil = elide_sigil(pe);
        // Name the three positions DD#84 actually lists. Saying just "an
        // argument list" is the loose reading that put the allow-by-default
        // bug in `command_args_elidable` in the first place: a fixed-arity
        // builtin's argument is a command argument too, so an author whose
        // `read ${x:!~} f` was rejected was being told that the very position
        // they had used was the valid one.
        let advice = elide_advice(pe.taint_off, &pe.name);
        diags.push(Diagnostic::error_span(
            span,
            "SB5046",
            format!(
                "`${{{}{}}}` (elide) is only valid in a VARIADIC list position — \
                 the argument list of an external command, a user function, or \
                 `echo`/`write`/`exec`, or an array literal element — where \
                 dropping the token merely shortens the list. A fixed-arity \
                 builtin takes a value in each slot, not one of a list, so \
                 eliding would shift the remaining arguments into the wrong \
                 roles. Here a value is required; {}.",
                pe.name, sigil, advice
            ),
        ));
    }
    if let Some(op) = &pe.operand {
        check_elide_expr(op, false, diags);
    }
    if let Some(idx) = &pe.index {
        check_elide_expr(idx, false, diags);
    }
}

fn check_elide_test(t: &TestExpr, diags: &mut Vec<Diagnostic>) {
    match t {
        TestExpr {
            kind: TestExprKind::Unary { operand, .. },
            ..
        } => check_elide_expr(operand, false, diags),
        TestExpr {
            kind: TestExprKind::Binary { left, right, .. },
            ..
        } => {
            check_elide_expr(left, false, diags);
            check_elide_expr(right, false, diags);
        }
        TestExpr {
            kind: TestExprKind::Not(inner),
            ..
        } => check_elide_test(inner, diags),
        TestExpr {
            kind: TestExprKind::And(l, r),
            ..
        }
        | TestExpr {
            kind: TestExprKind::Or(l, r),
            ..
        } => {
            check_elide_test(l, diags);
            check_elide_test(r, diags);
        }
    }
}

pub fn check_positionals(
    program: &Program,
    names: &crate::bindings::SourceNames,
) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    // A function body's positionals are its caller's arguments; a read where
    // no function encloses it names nothing. A function that names its
    // parameters reads its actuals by name (DD#141 rule 4).
    walk_program_param_names(program, &mut |name, span, function| match function {
        None => flag_positional(name, span, &mut diags),
        Some(f) if f.is_named() => flag_named_positional(name, span, f, names, &mut diags),
        Some(_) => {}
    });
    diags
}

/// Every parameter name the program reads — `$name`, `${name…}` and an
/// arithmetic `$name` — with the function that encloses the read, if any.
/// SB5024, SB5045 and SB5115 all ask exactly that. A function body switches the context; a
/// `$( … )` producer is a statement in the same context, which `child_bodies`
/// yields.
///
/// One walk for both rules. Each used to carry its own copy of the expression
/// traversal, and the copies drifted: SB5024's skipped a cell's index and a
/// `$(<…)` path, so a top-level `${m[$1]:?…}` or `$(<$1)` reached codegen and
/// ICEd; SB5045's skipped the path, so a top-level `$(<$@)` compiled and read
/// an empty file name.
fn walk_program_param_names(program: &Program, f: &mut impl FnMut(&str, Span, Option<&Function>)) {
    for stmt in program.bodies().flatten() {
        walk_param_names_in(stmt, None, f);
    }
}

fn walk_param_names_in<'p>(
    stmt: &'p Statement,
    function: Option<&'p Function>,
    f: &mut impl FnMut(&str, Span, Option<&Function>),
) {
    if let StmtKind::Function(func) = &stmt.kind {
        walk_param_names_seq(&func.body, Some(func), f);
        return;
    }
    stmt_own_param_names(stmt, &mut |name, span| f(name, span, function));
    for body in stmt.child_bodies() {
        walk_param_names_seq(body, function, f);
    }
}

fn walk_param_names_seq<'p>(
    stmts: &'p [Statement],
    function: Option<&'p Function>,
    f: &mut impl FnMut(&str, Span, Option<&Function>),
) {
    for s in stmts {
        walk_param_names_in(s, function, f);
    }
}

/// The parameter names `stmt` reads itself, not those of its child bodies.
fn stmt_own_param_names(stmt: &Statement, own: &mut impl FnMut(&str, Span)) {
    crate::ir::walk_own_exprs(stmt, &mut |e| own_param_names(e, &mut *own));
    // A `(( … ))` statement or condition: its `${…}` expansions came through
    // `walk_own_exprs`; its bare `$N` reads are `ArithExpr` nodes.
    if let StmtKind::ArithTest(a) = &stmt.kind {
        arith_param_names(a, stmt.span, own);
    }
}

/// One expression node's own parameter names. The walk hands over every node
/// once — a container's parts, a `${…}`'s index and operand, a `$(<…)` path
/// and each `${…}` inside arithmetic arrive as nodes of their own — so this
/// looks at the node alone and never recurses.
///
/// **Total over `ExprKind` on purpose — do not add a wildcard.**
fn own_param_names(expr: &Expr, f: &mut impl FnMut(&str, Span)) {
    match &expr.kind {
        ExprKind::SimpleExpansion(name) => f(name, expr.span),
        ExprKind::ParameterExpansion(pe) => f(&pe.name, expr.span),
        ExprKind::Arithmetic(a) => arith_param_names(a, expr.span, f),
        ExprKind::Literal(_)
        | ExprKind::SingleQuoted(_)
        | ExprKind::DoubleQuoted(_)
        | ExprKind::Concat(_)
        | ExprKind::Array(_)
        | ExprKind::AssocArray(_)
        | ExprKind::Subscript { .. }
        | ExprKind::Test(_)
        | ExprKind::CommandSubstitution(_)
        | ExprKind::SlurpFile(_) => {}
    }
}

/// An arithmetic tree's `$name` reads, at every node through
/// [`ArithExpr::children`], a sexpr's arguments included. A bare word or an
/// lvalue is not a parameter read, and an embedded `${…}` is an `Expr` the
/// expression walk hands over itself. The diagnostic keeps the enclosing span.
fn arith_param_names(a: &ArithExpr, span: Span, f: &mut impl FnMut(&str, Span)) {
    crate::ir::walk_arith_nodes(a, &mut |n| {
        if let ArithExprKind::DollarVar(name) = &n.kind {
            f(name, span);
        }
    });
}

/// Emit SB5024 if `name` is a function-local scalar positional form (`$1`..`$N`
/// or `$#`). `$0` is excluded — it is rejected everywhere by
/// REJECTED_POSITIONAL (SB5017). `$@`/`$*` are not handled here — they are not
/// in the language and are rejected everywhere by `check_dollar_at` (SB5045).
fn flag_positional(name: &str, span: Span, diags: &mut Vec<Diagnostic>) {
    let directive = if name == "#" {
        "$# is function-local — use $(argc) at top level \
         (C argc; subtract 1 for the user-arg count)"
            .to_string()
    } else if is_positional_digits(name) {
        format!(
            "${} is function-local — use $(arg {}) at top level",
            name, name
        )
    } else {
        return;
    };
    diags.push(Diagnostic::error_span(span, "SB5024", directive));
}

/// `$1`..`$N`. `$0` is SB5017's everywhere.
fn is_positional_digits(name: &str) -> bool {
    name != "0" && !name.is_empty() && name.bytes().all(|b| b.is_ascii_digit())
}

/// SB5115 (DD#141 rule 4): a function that names its parameters reads each
/// of their actuals by name and the rest through `args`, never by position.
/// `$@`/`$*` are SB5045's everywhere.
fn flag_named_positional(
    name: &str,
    span: Span,
    f: &Function,
    names: &crate::bindings::SourceNames,
    diags: &mut Vec<Diagnostic>,
) {
    let advice = if name == "#" {
        "`$(len args)` counts the actuals after the named parameters".to_string()
    } else if is_positional_digits(name) {
        positional_advice(name, &f.params, names)
    } else {
        return;
    };
    diags.push(Diagnostic::error_span(
        span,
        "SB5115",
        format!(
            "`${name}` reads an actual by position, but '{}' names its parameters \
             (DD#141 rule 4) — {advice}",
            f.name
        ),
    ));
}

/// Where `$digits` lives in a function with named parameters `params`.
fn positional_advice(
    digits: &str,
    params: &[Param],
    names: &crate::bindings::SourceNames,
) -> String {
    let Some(index) = digits.parse::<usize>().ok().and_then(|n| n.checked_sub(1)) else {
        return "the actuals after the named parameters are `args`".to_string();
    };
    match params.get(index).map(|p| names.original(&p.name)) {
        Some(source) if is_discard_binder(source) => {
            "its `_` parameter discards that actual; name the parameter to read it".to_string()
        }
        Some(source) => format!("that actual is the parameter `{source}`; read it by name"),
        None => format!("that actual is `${{args[{}]}}`", index - params.len()),
    }
}

/// DD#75 §5: the implicit `args` array (and its cells/splat) is function-local,
/// exactly like `$1`/`$@`/`$#`. A top-level `@args` / `${args[i]}` / `$args`
/// reference is rejected — the process command line is `$(argv)`/`$(arg N)`.
fn args_toplevel_diag(span: Span) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5024",
        "`args` is the function-local argument array — it does not exist at \
         top level; use $(argv) / $(arg N) / $(argc) for the process command line"
            .to_string(),
    )
}

/// SB5065 / SB5024: `A`..`E` and `args` name what a named function's caller
/// supplies, so where no function encloses them — top level, a top-level
/// capture or predicate, an EXIT/ERR handler — they name nothing. The resolver
/// records each such occurrence (`unbound_inputs`) in every position it
/// resolves: expansions, arithmetic operands, builtin operands and targets,
/// and collection arguments. Left unreported, a top-level `$(join A)` ICE'd in
/// codegen and a top-level `unset A` or `$(( A + 1 ))` compiled in silence.
///
/// A write of `args` is SB5052's (`check_args_immutable`), so it is not
/// reported twice.
pub(crate) fn check_unbound_inputs(names: &crate::bindings::SourceNames) -> Vec<Diagnostic> {
    let diags = names
        .unbound_inputs
        .iter()
        .filter_map(|input| {
            if is_collection_slot(&input.name) {
                Some(slot_toplevel_diag(&input.name, input.span))
            } else {
                (!writes_binding(input.role)).then(|| args_toplevel_diag(input.span))
            }
        })
        .collect();
    dedup_identical(diags)
}

/// Does an occurrence in this role write the name rather than read it?
fn writes_binding(role: crate::bindings::BindingRole) -> bool {
    use crate::bindings::BindingRole::*;
    match role {
        Target | AttestSubject | PredicateBinder => true,
        Value | Container | CollectionArgument { .. } => false,
    }
}

// ── DD#75/DD#81: `$@` is dropped inside a function — use `@args` ──────────

/// Reject `$@` / `$*` (and `${@}` / `${*}`) **everywhere** (SB5045). Neither is
/// part of the language: both are `$`-sigil forms that *splat*/join, which
/// DD#75 §4 assigns solely to `@` ("`@` is the sole splat"). The suggested
/// replacement is context-sensitive — inside a function the args are `@args`
/// (splat) / `$(join args)` (joined); at top level they are `$(argv 1)` (the
/// user-arg splat) / `$(arg N)` (one). `$1`/`$#` are genuinely scalar, so they
/// stay function-local (SB5024) rather than being rejected outright.
pub fn check_dollar_at(program: &Program) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    // Main and handlers have no function positionals, so `$@` there is the
    // top-level reject and the advice points at `$(argv 1)` rather than
    // `@args`.
    walk_program_param_names(program, &mut |name, span, function| {
        if name == "@" || name == "*" {
            dollar_at_diag(span, name, function.is_some(), &mut diags);
        }
    });
    diags
}

fn dollar_at_diag(span: Span, sigil: &str, in_fn: bool, diags: &mut Vec<Diagnostic>) {
    let hint = if in_fn {
        "use `@args` (the splat), or `$(join args)` for a joined string"
    } else {
        "at top level use `$(argv 1)` (the user-arg splat), or `$(arg N)` for one"
    };
    diags.push(Diagnostic::error_span(
        span,
        "SB5045",
        format!("sash has no `${sigil}` — {hint}"),
    ));
}

//
// `$(argv)` / `$(argv N)` / `$(keys m)` are array-returning splats. They are
// legal only as the sole source of a for-in header. Every other appearance is
// SB5025, including the whole value of a collection declaration: a command
// substitution does not yield an array, so `array a=$(argv …)` and
// `array k=$(keys m)` are told the out-param fill that snapshots the same
// sequence (DD#60's 2026-06-17 revision, DD#75's 2026-10-02 addendum). Quoting
// any array splat ("${a[@]}" / "$a[@]" / "$(argv)") is SB5026 (DD#22:
// quotes always yield a single string). A for-in header that mixes a
// tainted argv splat with any other word is SB5027.

/// Reject misuse of array splats and quoted splats.
pub fn check_argv_splat(
    program: &Program,
    names: &crate::bindings::SourceNames,
) -> Vec<Diagnostic> {
    let mut cx = SplatCx::new(program, names);
    for stmt in program.bodies().flatten() {
        check_argv_splat_stmt(stmt, &mut cx);
    }
    cx.diags
}

/// What the argv-splat walker knows beyond one expression. A `keys` repair
/// quotes its operand back, and is advice only if that operand can have keys,
/// so the walker carries the program's collection kinds. The program is bound,
/// so it also carries the source names a local's spelling restores to. SB5062
/// quotes a sigilled `keys` operand back on the same terms, and carries one too.
struct SplatCx<'a> {
    diags: Vec<Diagnostic>,
    /// Every declared collection → whether it is a map.
    kinds: HashMap<String, bool>,
    /// The arrays a bulk fill creates, which no declaration names.
    filled: HashSet<String>,
    names: &'a crate::bindings::SourceNames,
    /// Inside a function body, where `A`–`E` are its collection slots.
    in_function: bool,
}

impl<'a> SplatCx<'a> {
    fn new(program: &Program, names: &'a crate::bindings::SourceNames) -> Self {
        let mut kinds = HashMap::new();
        let mut filled = HashSet::new();
        for block in program_blocks(program) {
            crate::type_check::collect_collection_kinds(block, &mut kinds);
            collect_auto_collection_targets(block, &mut filled);
        }
        SplatCx {
            diags: Vec::new(),
            kinds,
            filled,
            names,
            in_function: false,
        }
    }

    /// What the bare `keys` operand `name` is, as far as validation can tell.
    /// A slot's kind is its callers' to decide, which type checking infers.
    fn keys_operand(&self, name: &str) -> KeysOperand {
        if self.kinds.get(name) == Some(&true) {
            return KeysOperand::Map;
        }
        if self.in_function && crate::ir::is_collection_slot(name) {
            return KeysOperand::Slot;
        }
        KeysOperand::NotMap(crate::type_check::keys_non_map_reason(
            name,
            self.is_indexed(name),
        ))
    }

    /// Whether `name` is an indexed array: declared as one, created by a
    /// bulk fill, or a function's own argument array.
    fn is_indexed(&self, name: &str) -> bool {
        self.kinds.get(name) == Some(&false)
            || self.filled.contains(name)
            || (self.in_function && name == "args")
    }
}

/// What a bare `keys` operand names, and so what a `keys` repair may say.
enum KeysOperand {
    /// A declared map: the repairs hold as written.
    Map,
    /// A function's collection slot: the repairs hold if each call passes a map.
    Slot,
    /// Anything else, whose `keys` would itself be SB4030 — with the reason.
    NotMap(String),
}

/// The condition a `keys` repair carries for the collection slot `name`.
fn slot_condition(name: &str) -> String {
    format!(" — {}", slot_requirement(name))
}

/// What each call must pass as the collection slot `name` for a `keys` repair
/// on it to hold.
fn slot_requirement(name: &str) -> String {
    format!("`keys` needs a map, so each call must pass one as `{name}`")
}

fn check_argv_splat_stmt(stmt: &Statement, cx: &mut SplatCx) {
    match &stmt.kind {
        StmtKind::For(f) => check_for_header_splat(f, cx),
        StmtKind::Declaration(d) => check_argv_splat_decl(d, cx),
        StmtKind::Assignment(a) => check_argv_splat_assignment(a, cx),
        StmtKind::Command(c) => {
            check_echo_splat(c, &mut cx.diags);
            check_external_splat(c, &mut cx.diags);
            stmt.direct_exprs(&mut |e| check_argv_splat_expr(e, cx));
        }
        // A redirect target is a single path, so it is a scalar position. This
        // was unchecked: `> @a` compiled and then misdirected — with one
        // element it silently became the target, with two it wrote nowhere.
        StmtKind::Redirected(r) => check_redirect_target_splats(r, cx),
        // A bare `(( … ))` holds an `ArithExpr` directly, which `direct_exprs`
        // cannot surface (same shape as `check_elide_stmt`).
        StmtKind::ArithTest(a) => check_arith_splats(a, cx),
        _ => stmt.direct_exprs(&mut |e| check_argv_splat_expr(e, cx)),
    }
    // Every arm recurses: `check_argv_splat_expr` stops at a capture, whose
    // producer is reached only through `child_bodies`. Arms that returned
    // early let `y=$(cmd "$(argv 1)")` through to the transform's ICE.
    check_argv_splat_children(stmt, cx);
}

/// Every redirect target of a redirected statement, in scalar position.
fn check_redirect_target_splats(r: &crate::ir::Redirected, cx: &mut SplatCx) {
    for redir in &r.redirects {
        check_scalar_position_splat(&redir.target, cx);
    }
}

/// Recurse into a statement's nested bodies.
fn check_argv_splat_children(stmt: &Statement, cx: &mut SplatCx) {
    let outer = cx.in_function;
    cx.in_function |= matches!(stmt.kind, StmtKind::Function(_));
    for body in stmt.child_bodies() {
        check_argv_splat_body(body, cx);
    }
    cx.in_function = outer;
}

fn check_argv_splat_body(stmts: &[Statement], cx: &mut SplatCx) {
    for s in stmts {
        check_argv_splat_stmt(s, cx);
    }
}

/// DD#69: a bare `@a` array splat (no empty-disposition) passed to an
/// EXTERNAL command is SB5032 — an empty array would silently run the
/// command with too few args. Require `@{a:-WORD}` / `@{a:?WORD}`. Builtins
/// and for-in are exempt (this only runs for external command statements).
/// DD#92 addendum (DG 2026-09-05): reject every write to the immutable, always-
/// clean function-argument array `args` (SB5052). Run as its own pass over the
/// program and both handlers, like the other `check_*` gates.
pub fn check_args_immutable(program: &Program) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for stmt in program.bodies().flatten() {
        check_args_immutable_stmt(stmt, &mut diags);
    }
    diags
}

/// DD#92 addendum (DG 2026-09-05): the function-argument array `args` is
/// **immutable and always clean**. A tainted value can never be *passed* as an
/// argument (passing is a use-site read → SB5020), so the args a function
/// receives are unconditionally clean; to keep that a true invariant, `args`
/// cannot be written. Reject every write to it — an assignment (`args=…` /
/// `args[i]=…`), a bulk fill (`read -a args` / `argv … args` / `mapfile args`),
/// a declaration (`array args=…`), or a attest-all (`attest … in args`, which is
/// meaningless since `args` can't be tainted). SB5052. Use a local array.
fn check_args_immutable_stmt(stmt: &Statement, diags: &mut Vec<Diagnostic>) {
    match &stmt.kind {
        StmtKind::Assignment(a) if a.name == "args" => push_args_write(stmt.span, diags),
        StmtKind::Declaration(d) if d.assignments.iter().any(|a| a.name == "args") => {
            push_args_write(stmt.span, diags)
        }
        StmtKind::Command(c) if command_writes_args(c) => push_args_write(stmt.span, diags),
        _ => {}
    }
    for body in stmt.child_bodies() {
        for s in body {
            check_args_immutable_stmt(s, diags);
        }
    }
}

/// True if `c` is a builtin that writes the `args` array: `read -a args`,
/// `read [SRC] args`, `readline args`, `argv … args`, `keys m args`,
/// `mapfile/readarray args`, or `attest … in args`.
///
/// Every out-param form belongs here. `args` is immutable (DD#92) whatever the
/// *source* of the bytes — DD#75's `keys m args` writes keys the program put
/// there itself rather than anything external, and is rejected all the same.
fn command_writes_args(c: &Command) -> bool {
    match expr_literal_str(&c.name) {
        // DD#99: the target is the last argument for both arities
        // (`read ARRAY` and `read SRC ARRAY`), and `readline`'s only
        // one. DD#63 `match S P ARR` / `matchall S P ARR` are bulk fills
        // too, with the same trailing target.
        "read" | "readline" => c.args.last().map(expr_literal_str) == Some("args"),
        "match" | "matchall" => {
            c.args.len() == 3 && c.args.last().map(expr_literal_str) == Some("args")
        }
        "argv" => argv_target_name(&c.args) == Some("args"),
        "glob" | "rglob" => c.args.first().map(expr_literal_str) == Some("args"),
        // DD#75: `keys m k` — the target is the second argument. One argument
        // is the `$(keys m)` splat, which writes nothing.
        "keys" => c.args.len() == 2 && c.args.last().map(expr_literal_str) == Some("args"),
        "slice" => c
            .slice_operands()
            .is_some_and(|(_, _, destination)| expr_literal_str(destination) == "args"),
        "attest" => attest_array_target(&c.args) == Some("args"),
        "unset" => crate::ir::unset_targets(c)
            .is_some_and(|targets| targets.iter().any(|target| target.name == "args")),
        _ => false,
    }
}

/// The target array of `argv [N] a` — the last positional (non-flag) arg.
fn argv_target_name(args: &[Expr]) -> Option<&str> {
    args.iter()
        .map(expr_literal_str)
        .rfind(|s| !s.starts_with('-'))
}

/// The array/map name of a `attest x in a` / `attest k v in m` (the taint-clearing
/// subject), or `None` for the scalar `attest v` form.
fn attest_array_target(args: &[Expr]) -> Option<&str> {
    match classify_attest(args)?.0 {
        AttestForm::Indexed { array, .. } => Some(array),
        AttestForm::Map { map, .. } => Some(map),
        AttestForm::Scalar { .. } => None,
    }
}

fn push_args_write(span: Span, diags: &mut Vec<Diagnostic>) {
    diags.push(Diagnostic::error_span(
        span,
        "SB5052",
        "`args` is the function's immutable argument array — it can't be written \
         (assigned, filled via read/argv/mapfile, declared, or attested). Function \
         args are always clean: a tainted value can't be passed as an argument \
         (passing is a read). Use a differently named local array."
            .to_string(),
    ))
}

fn check_external_splat(c: &Command, diags: &mut Vec<Diagnostic>) {
    // Post-resolution (DD#23) an external command's head is an absolute path;
    // builtins, user functions and intrinsics keep bare names and are exempt
    // (DD#69: the rule is external-only).
    if !expr_literal_str(&c.name).starts_with('/') {
        return;
    }
    for arg in &c.args {
        if let Some(d) = external_splat_diag(arg) {
            diags.push(d);
        }
    }
}

/// SB5032 for a bare `@a` splat into an external command, or `None` when the arg
/// is not such a splat or is the exempt `@args` (DD#92: arity-guaranteed ≥1).
fn external_splat_diag(arg: &Expr) -> Option<Diagnostic> {
    // A bare `@args` splat is allowed: it implies the function takes ≥1 argument
    // (the arity analysis records a required index 0, so a 0-arg call is SB5042
    // and the splat is provably non-empty). Only `@args` (the function args)
    // earns this; a general `@a` keeps SB5032 — DD#69 has no static-non-empty
    // exemption, and only `args` carries an arity guarantee.
    if bare_arrvals_splat_name(&arg.kind)? == "args" {
        return None;
    }
    Some(Diagnostic::error_span(
        arg.span,
        "SB5032",
        "a bare `@a` array splat into an external command is unsafe — an \
         empty array would run it with too few arguments. State the empty \
         case: `@{a:-WORD}` (empty → the single arg WORD) or `@{a:?WORD}` \
         (empty → abort with WORD)"
            .to_string(),
    ))
}

/// The array name behind a **bare** `@a` splat — operator exactly `arrvals`,
/// i.e. WITHOUT a `@{a:-…}` / `@{a:?…}` disposition — or `None`. Doubles as the
/// "is this a bare splat?" test. Two callers: SB5032 singles out `@args` (the
/// function args, which carries an arity guarantee) from a general `@a`, and
/// SB5058 requires `map t = @a` to state its odd-count disposition.
///
/// No `DoubleQuoted` case, for the reason given on [`splat_collection_name`].
fn bare_arrvals_splat_name(kind: &ExprKind) -> Option<&str> {
    let ExprKind::ParameterExpansion(pe) = kind else {
        return None;
    };
    (pe.operator.as_deref() == Some("arrvals")).then_some(pe.name.as_str())
}

/// DD#60 revision, DD#75 addendum 2026-10-02: `array a=$(argv …)` and
/// `array k=$(keys m)` are not snapshots — a command substitution does not
/// yield an array. [`collection_decl_splat_diag`] rejects them with the
/// out-param fill that is; every other assignment value (and subscript
/// index) is checked for splat misuse.
fn check_argv_splat_decl(d: &Declaration, cx: &mut SplatCx) {
    for a in &d.assignments {
        let Some(value) = &a.value else {
            continue;
        };
        match collection_decl_splat_diag(d, &a.name, value, cx) {
            Some(diag) => cx.diags.push(diag),
            None => check_argv_splat_expr(value, cx),
        }
    }
}

/// The out-param fill that snapshots what an `argv` or `keys` splat yields.
struct SplatFill<'a> {
    /// The fill without its target, as the splat was written: `argv`,
    /// `argv N` or `keys m`.
    command: String,
    /// The array the DDs' own examples fill: `argv a`, `keys m k`.
    array: &'static str,
    /// A `keys` fill's operand, which has keys to fill only if it is a map.
    keys: Option<&'a str>,
}

/// The fill for `$(argv)`, `$(argv N)` or `$(keys m)`. `None` for any other
/// value, and for a keys operand that is not a bare map name: that program
/// can never work, and SB5062 names why.
fn splat_fill(value: &Expr) -> Option<SplatFill<'_>> {
    if let Some(c) = argv_splat_command(value) {
        let command = match c.args.first() {
            Some(index) => format!("argv {}", expr_literal_str(index)),
            None => "argv".to_string(),
        };
        return Some(SplatFill {
            command,
            array: "a",
            keys: None,
        });
    }
    let map = keys_splat_map_name(keys_splat_command(value)?)?;
    Some(SplatFill {
        command: format!("keys {map}"),
        array: "k",
        keys: Some(map),
    })
}

/// SB5025 for an `argv`/`keys` splat as the whole value of a collection
/// declaration, quoted back as written. `None` for a scalar declaration,
/// whose splat is the ordinary scalar-position SB5025, and for any value
/// [`splat_fill`] does not render.
///
/// The repair depends on the declared kind ([`decl_fill_repair`]) and on what
/// a `keys` operand is: a map's repair is advised as written, a slot's on
/// condition that each call passes a map, and any other name's not at all —
/// its `keys` would itself be SB4030, so the message says why instead.
fn collection_decl_splat_diag(
    d: &Declaration,
    name: &str,
    value: &Expr,
    cx: &SplatCx,
) -> Option<Diagnostic> {
    let fill = splat_fill(value)?;
    let (lead, repair) = decl_fill_repair(d, name, &fill, cx.names)?;
    let tail = match fill.keys.map(|map| (map, cx.keys_operand(map))) {
        None | Some((_, KeysOperand::Map)) => repair,
        Some((map, KeysOperand::Slot)) => format!("{repair}{}", slot_condition(map)),
        Some((_, KeysOperand::NotMap(reason))) => {
            format!("; in any form, `keys` needs a map: {reason}")
        }
    };
    let written = format!("{}$({})", collection_decl_head(d, name), fill.command);
    Some(Diagnostic::error_span(
        value.span,
        "SB5025",
        format!("`{written}` {lead}{tail}"),
    ))
}

/// What a [`collection_decl_splat_diag`] says by declared kind — why the value
/// is not that collection, and its repair — because the fill suits only one.
/// `None` for a scalar declaration.
///
/// * A string array is declared, then filled: `array x; keys m x`. Keeping
///   the declaration is what keeps the meaning ([`snapshot_declaration`]).
/// * An int array cannot take the fill's string elements (SB4030).
/// * A map takes no bulk fill at all (SB4030). A string map converts an
///   indexed array pairwise (DD#99); that conversion yields strings, so an
///   int map is built from pairs or cells instead.
fn decl_fill_repair(
    d: &Declaration,
    name: &str,
    fill: &SplatFill,
    names: &crate::bindings::SourceNames,
) -> Option<(&'static str, String)> {
    const ARRAY: &str = "is not an array snapshot — a command substitution does not yield an array";
    const MAP: &str = "is not a map — a command substitution does not yield a collection";
    let (command, array) = (&fill.command, fill.array);
    Some(match (decl_target_kind(d), d.var_type == VarType::Int) {
        (TargetKind::Scalar, _) => return None,
        (TargetKind::Array, false) => (
            ARRAY,
            format!(
                "; use the out-param form: `{}{command} {name}`",
                snapshot_declaration(name, names)
            ),
        ),
        (TargetKind::Array, true) => (
            ARRAY,
            format!(
                ", and the out-param form `{command} {array}` fills a string \
                 array; fill one and convert its elements explicitly"
            ),
        ),
        (TargetKind::Map, false) => (
            MAP,
            format!(
                "; fill an indexed array with `{command} {array}` and convert it \
                 pairwise (DD#99): `map {name}=@{{{array}:-EXTRA}}`"
            ),
        ),
        (TargetKind::Map, true) => (
            MAP,
            format!(
                ", and an int map is built from `([key]=value)` pairs or by \
                 assigning its cells: `{name}[key]=value`"
            ),
        ),
    })
}

/// The declaration a snapshot fill keeps: `array x; ` before `keys m x`. A
/// fill appends to an ordinary array (DD131), so in a loop a bare `keys m x`
/// would accumulate where the declaration started each pass empty. A scratch
/// name is the exception: the fill itself constructs it, and declaring it as
/// well is a second construction site (SB5103).
///
/// The scratch test reads the name as written. This program is bound, so a
/// function's local `x` has a qualified spelling beginning `__` here, which
/// the test took for a scratch name: inside a function the advice dropped the
/// declaration.
fn snapshot_declaration(name: &str, names: &crate::bindings::SourceNames) -> String {
    if crate::scratch::source_name(names.original(name)) {
        String::new()
    } else {
        format!("array {name}; ")
    }
}

/// Validate a for-in header: reject quoted splats (SB5026), and require a
/// splat to be the header's sole source (SB5027 — DD#60's no-mixing, DD#69
/// rule 5). The splat word itself is an allowed source and is not flagged
/// SB5025.
fn check_for_header_splat(f: &For, cx: &mut SplatCx) {
    let mut first_splat = None;
    for w in &f.words {
        let label = check_for_source_word(w, cx);
        first_splat = first_splat.or(label.map(|label| (w.span, label)));
    }
    let Some((span, label)) = first_splat.filter(|_| f.words.len() > 1) else {
        return;
    };
    cx.diags.push(Diagnostic::error_span(
        span,
        "SB5027",
        format!(
            "a for-in over `{label}` must use `{label}` as its sole source — it \
             cannot be mixed with other words or sources"
        ),
    ));
}

/// Validate one for-in source word, returning the spelling of a splat source
/// so the caller can enforce the sole-source rule (SB5027).
fn check_for_source_word(w: &Expr, cx: &mut SplatCx) -> Option<String> {
    if let Some(label) = for_splat_source_label(w) {
        return Some(label);
    }
    if is_disposition_splat(w) {
        // DD#69 addendum: the empty-disposition is command-argument-only;
        // a for-in source is the bare `@a` (its own zero-match handling).
        cx.diags.push(disposition_position_diag(w.span));
    } else if let Some((text, advice)) = quoted_at_splat_text(w) {
        cx.diags.push(quoted_at_splat_diag(w.span, &text, &advice));
    } else {
        // Catches a quoted splat word (SB5026) and any nested misuse.
        check_argv_splat_expr(w, cx);
    }
    None
}

/// The spelling of a splat that is legal as a for-in source, as SB5027 quotes
/// it back: `$(argv)`, `$(argv N)`, `$(keys m)`, `@a` or `@{a:!}`. `None` for
/// any other word, including the dispositioned and quoted splats, which have
/// their own diagnostics (SB5034, SB5026).
fn for_splat_source_label(w: &Expr) -> Option<String> {
    if let Some(fill) = splat_fill(w) {
        return Some(format!("$({})", fill.command));
    }
    // A keys operand that is not a bare map name is SB5062's to report.
    if keys_splat_command(w).is_some() {
        return Some("$(keys …)".to_string());
    }
    bare_named_splat_label(w)
}

/// `@a` / `@{a:!}` — a named splat with no disposition, the only named form a
/// for-in header accepts.
fn bare_named_splat_label(w: &Expr) -> Option<String> {
    let ExprKind::ParameterExpansion(pe) = &w.kind else {
        return None;
    };
    (pe.operator.as_deref() == Some("arrvals")).then(|| advised_splat(&pe.name, pe.taint_off))
}

/// Whole-name splat assignments are checked with the target's collection kind.
/// A cell value or index is still scalar, independent of that kind.
fn check_argv_splat_assignment(a: &Assignment, cx: &mut SplatCx) {
    if !is_named_array_splat(&a.value) {
        check_argv_splat_expr(&a.value, cx);
    } else if a.index.is_some() {
        cx.diags.push(named_splat_scalar_diag(a.value.span));
    }
    match &a.index {
        Some(idx) if is_named_array_splat(idx) => cx.diags.push(named_splat_scalar_diag(idx.span)),
        Some(idx) => check_argv_splat_expr(idx, cx),
        None => {}
    }
}

/// SB5025 for a named-array splat used where a scalar is expected (DD#69
/// addendum / DD#60 context rule extended to the native `@a` form).
fn named_splat_scalar_diag(span: Span) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5025",
        "an array splat `@a` is not a scalar — use it as a command \
         argument, a for-in source or a dispositioned array-to-map conversion; \
         use `$(join a)` for a joined string, \
         or `${a[i]}` for a single element"
            .to_string(),
    )
}

/// A dispositioned array splat `@{a:-WORD}` / `@{a:?WORD}` / `@{a:!}` (operator
/// `arrvals_default` / `arrvals_abort`) — distinct from the bare `@a`
/// (`arrvals`), which is a valid for-in source. `@{a:!…}` carries its
/// disposition in the operator like any other, so the `!` modifier does not
/// appear here.
fn is_disposition_splat(expr: &Expr) -> bool {
    matches!(&expr.kind, ExprKind::ParameterExpansion(pe)
        if matches!(pe.operator.as_deref(),
            Some("arrvals_default") | Some("arrvals_abort")))
}

/// SB5034 for a `@{a:…}` empty-disposition used outside a command argument
/// (DD#69 addendum): for-in header, scalar, test, arith.
fn disposition_position_diag(span: Span) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5034",
        "the `@{a:-…}` / `@{a:?…}` empty-disposition is only valid on a splat \
         passed as a command argument — a for-in source uses the bare `@a` \
         (it has its own zero-match handling)"
            .to_string(),
    )
}

/// SB5026 for a quoted splat leaf — `"@a"` / `"$(argv)"`. Split out of
/// [`argv_splat_self_diag`] to keep that dispatch flat.
fn quoted_splat_self_diag(expr: &Expr) -> Option<Diagnostic> {
    let ExprKind::DoubleQuoted(parts) = &expr.kind else {
        return None;
    };
    if parts.len() == 1 && is_splat_form(&parts[0]) {
        return Some(quoted_splat_diag(expr.span));
    }
    None
}

/// SB5025 for a bare `$(argv)` splat outside a for-in source. Unlike the
/// `keys` sibling this needs no rendering: `argv` takes no operand, so the
/// fixed text is accurate for every program that reaches it.
fn argv_splat_diag(span: Span) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5025",
        "$(argv) is an array splat — it is valid only as the sole source of \
         a for-in loop; snapshot into an array with `argv a` (or `argv N a` \
         to start at argument N), or use $(arg N) for a single argument"
            .to_string(),
    )
}

/// SB5026 (quoted splat) or SB5025 (bare argv splat in a non-splat context)
/// for `expr` itself — `None` if `expr` is not a splat leaf.
fn argv_splat_self_diag(expr: &Expr, cx: &SplatCx) -> Option<Diagnostic> {
    if let Some(diag) = quoted_splat_self_diag(expr) {
        return Some(diag);
    }
    if is_argv_splat_expr(expr) {
        return Some(argv_splat_diag(expr.span));
    }
    if let Some(c) = keys_splat_command(expr) {
        return keys_splat_diag(expr.span, c, cx);
    }
    None
}

/// The map name in `$(keys config)`. `keys` resolves its operand as a bare
/// map name (DD#75 §3), so a plain identifier is the only spelling that can
/// ever be valid — and the only one this diagnostic may quote, because it
/// quotes it back as *advice*. Every other spelling is SB5062's to report;
/// paraphrasing one here would suggest a `for` line that is itself rejected.
///
/// Takes the `Command` rather than the `Expr` on purpose. This used to
/// re-derive it: destructure `CommandSubstitution`, unwrap `Redirected`, match
/// `StmtKind::Command` — a private fork of the shared `stmt_command` (retired
/// by journal 720), whose doc said it was shared so that "a second unwrap that
/// forgot `Redirected`" could not diverge. The fork did unwrap it, but it
/// also kept `stmts.first()`, the spelling [`sole_cmdsub_command`] was *fixed
/// away from* when `$(argv; /usr/bin/touch f)` turned out to compile clean and
/// silently discard the `touch`. Its caller's guard masked the difference, so
/// the copy was wrong and harmless at once — which is how a fork survives.
fn keys_splat_map_name(c: &Command) -> Option<&str> {
    let operand = c.args.first()?;
    // SB5062 accepts exactly the `Bare` form, and every other spelling is its
    // to report — including literals that are no name at all (`keys 1`,
    // `keys m[a]`). Deriving from its classification keeps the two in step.
    if !matches!(classify_operand(operand), OperandForm::Bare) {
        return None;
    }
    match &operand.kind {
        ExprKind::Literal(name) => Some(name),
        _ => None,
    }
}

/// SB5025 for a `$(keys m)` splat outside a for-in source. `None` when the
/// operand is not a bare map name — that program has a more fundamental
/// error, and SB5062 names it.
///
/// For a map it names both repairs, as SB5073's `keys` wordings do (DD#75
/// addendum 2026-10-02), and as the `argv` sibling names `argv a`: the for-in
/// that iterates the keys, and the out-param fill that snapshots them. A
/// slot's repairs hold only if each call passes a map. Any other name's would
/// both be SB4030, so it is told the position rule and why `keys` cannot work.
fn keys_splat_diag(span: Span, c: &Command, cx: &SplatCx) -> Option<Diagnostic> {
    let map = keys_splat_map_name(c)?;
    let repairs = || {
        format!(
            "`$(keys {map})` is an array splat — it is valid only as the sole \
             source of a for-in loop (`for k in $(keys {map})`); it cannot be \
             joined into a scalar or passed as a command argument. To snapshot \
             the keys into an array, use the out-param form `keys {map} k`"
        )
    };
    let message = match cx.keys_operand(map) {
        KeysOperand::Map => repairs(),
        KeysOperand::Slot => format!("{}{}", repairs(), slot_condition(map)),
        KeysOperand::NotMap(reason) => format!(
            "`$(keys {map})` is an array splat — it is valid only as the sole \
             source of a for-in loop; it cannot be joined into a scalar or \
             passed as a command argument. In any form, `keys` needs a map: \
             {reason}"
        ),
    };
    Some(Diagnostic::error_span(span, "SB5025", message))
}

/// Walk an expression, flagging quoted splats (SB5026) and bare argv splats
/// in a non-splat context (SB5025).
///
/// **Total over `ExprKind` on purpose — do not add a wildcard.** The `_` this
/// replaced skipped `$(<…)` paths and `$(( … ))` operands, and indices were
/// walked as list positions: `$(<$(argv 1))` panicked in lowering, while
/// `$(<@a)` and `${m[@a]}` silently joined the array into one path or key.
fn check_argv_splat_expr(expr: &Expr, cx: &mut SplatCx) {
    if let Some(diag) = argv_splat_self_diag(expr, cx) {
        cx.diags.push(diag);
        return;
    }
    match &expr.kind {
        ExprKind::Concat(parts) => check_concat_splat_seq(parts, cx),
        ExprKind::DoubleQuoted(parts) | ExprKind::Array(parts) => check_argv_splat_seq(parts, cx),
        ExprKind::AssocArray(pairs) => check_pair_value_splats(pairs, cx),
        ExprKind::Subscript { index, .. } => check_scalar_position_splat(index, cx),
        ExprKind::ParameterExpansion(pe) => {
            check_scalar_position_opt(pe.index.as_deref(), cx);
            check_scalar_position_opt(pe.operand.as_deref(), cx);
        }
        ExprKind::SlurpFile(path) => check_scalar_position_splat(path, cx),
        ExprKind::Test(t) => check_argv_splat_test(t, cx),
        ExprKind::Arithmetic(a) => check_arith_splats(a, cx),
        // Statement recursion reaches a capture's producer (`child_bodies`).
        ExprKind::CommandSubstitution(_) => {}
        ExprKind::Literal(_) | ExprKind::SingleQuoted(_) | ExprKind::SimpleExpansion(_) => {}
    }
}

/// Every `${…}` operand of an arithmetic expression is one value. Roots only:
/// `check_scalar_position_splat` recurses itself.
fn check_arith_splats(a: &crate::ir::ArithExpr, cx: &mut SplatCx) {
    crate::ir::walk_arith_expansion_roots(a, &mut |e| check_scalar_position_splat(e, cx));
}

/// A map literal's pair value is one cell, so it is a scalar position. It was
/// walked like a list element, where a named splat is legal, so `([k]=@s)`
/// silently stored the joined text and `([k]=@{s:-z})` reached a lowering
/// that has no answer for it.
fn check_pair_value_splats(pairs: &[(String, Expr)], cx: &mut SplatCx) {
    for (_, v) in pairs {
        check_scalar_position_splat(v, cx);
    }
}

fn check_argv_splat_seq<'a>(exprs: impl IntoIterator<Item = &'a Expr>, cx: &mut SplatCx) {
    for e in exprs {
        check_argv_splat_expr(e, cx);
    }
}

/// Every part of a `Concat` is a scalar position: the word has other text glued
/// to the splat. `$(argv)y` and `$(keys m)y` were already SB5025 ("it cannot be
/// joined into a scalar"); the named-array family was the one splat form still
/// silent, and it did not merely mis-report — `@{a:-x}y` on `a=(p q)` emitted a
/// single `p qy` where bash emits two arguments, `p` and `qy`. DG ruled the
/// form out rather than implementing bash's attach-to-the-last-element shape.
fn check_concat_splat_seq(parts: &[Expr], cx: &mut SplatCx) {
    for p in parts {
        if is_named_array_splat(p) {
            cx.diags.push(joined_splat_diag(p.span));
        } else {
            check_argv_splat_expr(p, cx);
        }
    }
}

/// The SB5083 "splat joined to adjacent text" diagnostic.
fn joined_splat_diag(span: Span) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5083",
        "an array splat cannot be joined to adjacent text — it would collapse \
         the array into a single argument; give the splat a word of its own, \
         or use `$(join a)` for a joined string"
            .to_string(),
    )
}

fn check_scalar_position_opt(expr: Option<&Expr>, cx: &mut SplatCx) {
    if let Some(e) = expr {
        check_scalar_position_splat(e, cx);
    }
}

/// A scalar position (a `[[ ]]` operand, a redirect target, a subscript index,
/// a `$(<…)` path, an arithmetic operand): a named-array splat there is
/// SB5025, exactly as it is on an assignment RHS (DD#69 rule 5). Only the
/// assignment path used to check this, so the others accepted `@a` and then
/// did the wrong thing silently.
fn check_scalar_position_splat(e: &Expr, cx: &mut SplatCx) {
    if is_named_array_splat(e) {
        cx.diags.push(named_splat_scalar_diag(e.span));
    } else {
        check_argv_splat_expr(e, cx);
    }
}

fn check_argv_splat_test(t: &TestExpr, cx: &mut SplatCx) {
    match t {
        TestExpr {
            kind: TestExprKind::Unary { operand, .. },
            ..
        } => check_scalar_position_splat(operand, cx),
        TestExpr {
            kind: TestExprKind::Binary { left, right, .. },
            ..
        } => {
            check_scalar_position_splat(left, cx);
            check_scalar_position_splat(right, cx);
        }
        TestExpr {
            kind: TestExprKind::Not(inner),
            ..
        } => check_argv_splat_test(inner, cx),
        TestExpr {
            kind: TestExprKind::And(l, r),
            ..
        }
        | TestExpr {
            kind: TestExprKind::Or(l, r),
            ..
        } => {
            check_argv_splat_test(l, cx);
            check_argv_splat_test(r, cx);
        }
    }
}

fn quoted_splat_diag(span: Span) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5026",
        "quoting an array splat is not allowed — quotes yield a single string; \
         use the bare form (@arr or $(argv)), `$(join arr SEP)` for a joined \
         string, or single quotes ('@arr') if you really meant the literal text"
            .to_string(),
    )
}

/// The `@…` text of a for-in source word that is a DOUBLE-QUOTED literal
/// looking like a splat — `"@g"` or `"@{g:-x}"`.
///
/// Inside double quotes `@` is not an expansion sigil, so the parser yields a
/// plain `Literal` and no splat node ever exists (`--emit-ir` shows
/// `DoubleQuoted([Literal "@g"])`). Every other way of quoting a splat is
/// already diagnosed — `"${g[@]}"` is SB4038, `"$(keys m)"` and `"$(argv)"`
/// are SB5025/SB5026 — so this spelling was the one silent hole, and it is the
/// most natural one to write.
///
/// Purely syntactic: no symbol table is consulted, so `g` need not resolve. In
/// a for-in source that is the right call — a loop over the single constant
/// string `@g` is not something anyone writes on purpose, and it is the
/// POSITION that makes the intent obvious (DG, 2026-09-30). Elsewhere (a
/// command argument, say) `"@g"` is ordinary literal text, matches bash, and
/// stays legal.
fn quoted_at_splat_text(w: &Expr) -> Option<(String, String)> {
    let text = double_quoted_literal(w)?;
    let (name, vouched) = split_at_splat(text.strip_prefix('@')?)?;
    Some((text.to_string(), advised_splat(name, vouched)))
}

/// The text of a word that is a double-quoted string of exactly one literal
/// part, i.e. `"…"` containing no expansion at all.
fn double_quoted_literal(w: &Expr) -> Option<&str> {
    let ExprKind::DoubleQuoted(parts) = &w.kind else {
        return None;
    };
    let [part] = parts.as_slice() else {
        return None;
    };
    match &part.kind {
        ExprKind::Literal(text) => Some(text.as_str()),
        _ => None,
    }
}

/// Split the text after a leading `@` into its collection name and whether a
/// `:!` taint-override modifier follows. `None` if the name is not an identifier,
/// which keeps `"@"`, `"@{}"`, `"a@b"` and `"@g h"` out of the diagnostic.
fn split_at_splat(rest: &str) -> Option<(&str, bool)> {
    let (name, ops) = match rest.strip_prefix('{').and_then(|b| b.strip_suffix('}')) {
        Some(braced) => match braced.find(':') {
            Some(i) => (&braced[..i], &braced[i + 1..]),
            None => (braced, ""),
        },
        None => (rest, ""),
    };
    let is_name = !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_');
    is_name.then(|| (name, ops.starts_with('!')))
}

/// The splat spelling to advise, which must itself be legal in a for-in
/// source. That source rejects the empty-disposition outright (SB5034, DD#69
/// addendum), so advising `@{g:-x}` back would hand the author a form that
/// fails on the next compile. The bare `@name` is always valid; `:!` is a
/// taint MODIFIER rather than a disposition (DD#91) and is legal here, so it
/// is the one operator worth carrying over.
fn advised_splat(name: &str, vouched: bool) -> String {
    if vouched {
        format!("@{{{name}:!}}")
    } else {
        format!("@{name}")
    }
}

/// SB5026 for a double-quoted `"@a"` in a for-in source.
fn quoted_at_splat_diag(span: Span, text: &str, advice: &str) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5026",
        format!(
            "`\"{text}\"` is quoted, so it is the literal text {text} — not an \
             array splat, and this loop would run exactly once. Inside double \
             quotes `@` is not an expansion. Write `{advice}` for the splat, or \
             '{text}' if you really meant the literal"
        ),
    )
}

/// `$(argv)` / `$(argv N)` — the array-splat command substitution.
///
/// DD#60 gives `argv` two shapes and they collide at one argument: the splat
/// `$(argv 1)` and the out-param fill `argv a`. An index is a bare
/// non-negative decimal literal (SB5085) and a fill target is a bare *name*
/// (SB5063 rejects `argv 1`), so the argument itself discriminates; two
/// arguments is always the fill. Matching on the command *name* alone read
/// `$(argv 0 b; …)` — a legal fill statement — as a misplaced splat and
/// answered SB5025, whose advice is to write `argv N a`: the form the author
/// had already written.
fn is_argv_splat_expr(expr: &Expr) -> bool {
    argv_splat_command(expr).is_some()
}

/// The `argv` command of a `$(argv)` / `$(argv N)` splat. Like
/// [`keys_splat_command`], the predicate is defined in terms of it, so the
/// SB5027 rendering cannot drift from what [`is_argv_splat_expr`] accepts.
fn argv_splat_command(expr: &Expr) -> Option<&Command> {
    let ExprKind::CommandSubstitution(capture) = &expr.kind else {
        return None;
    };
    sole_cmdsub_command(capture, "argv").filter(|c| argv_command_is_splat(c))
}

/// `argv` / `argv N` — the splat spelling, as opposed to DD#60's out-param
/// fill `argv a` / `argv N a`. See [`is_argv_splat_expr`] for why the
/// argument is what tells them apart.
pub(crate) fn argv_command_is_splat(c: &Command) -> bool {
    match c.args.as_slice() {
        [] => true,
        [index] => is_bare_index_literal(index),
        _ => false,
    }
}

/// `$(keys m)` — the map-keys array-splat command substitution. Like
/// `$(argv)`, it is legal only as a for-in sole source; SB5025 elsewhere
/// (DD#75 §3 — closes the memory-unsafe silent-join / garbage bypass where
/// keys slipped past the argv-only context guard).
///
/// **One argument.** The two-argument `keys m k` is the DD#75 out-param fill,
/// a statement; reading it as a splat here would make `for x in $(keys m k)`
/// iterate a fill that produces no value.
fn is_keys_splat_expr(expr: &Expr) -> bool {
    keys_splat_command(expr).is_some()
}

/// The `keys` command of a `$(keys m)` splat, or `None` if `expr` is not one.
///
/// The extractor is the authority and [`is_keys_splat_expr`] is defined in
/// terms of it, so the predicate and the thing it predicates cannot drift
/// apart. They did: the diagnostic re-derived the command with its own
/// traversal, which answered a question this one had already answered.
fn keys_splat_command(expr: &Expr) -> Option<&Command> {
    let ExprKind::CommandSubstitution(capture) = &expr.kind else {
        return None;
    };
    sole_cmdsub_command(capture, "keys").filter(|c| c.args.len() == 1)
}

/// An array-returning command-sub splat legal as a for-in source:
/// `$(argv …)` or `$(keys m)`.
fn is_array_splat_source(expr: &Expr) -> bool {
    is_argv_splat_expr(expr) || is_keys_splat_expr(expr)
}

/// DD#69 §3: `echo` join-and-prints its arguments, so a named-array splat
/// there would flatten the array (DD#22) and reintroduce word-splitting
/// downstream. Reject `echo @a` with SB5030, directing to the explicit
/// `echo $(join a)` — the *name*, not the splat: DD#100 removed the splat
/// spelling from `join`, and `$(join @a)` is now SB5062. This advice still
/// said `@a` after that change, so following it swapped one error for
/// another.
fn check_echo_splat(c: &Command, diags: &mut Vec<Diagnostic>) {
    // Unreachable `else`, for the same reason as `resolve::resolve_command`:
    // `check_argv_splat` runs from `run_semantic_checks`, which is reached only
    // after `run_structural_checks` has passed, and a non-`Literal` command
    // head is SB5011 there. 8125 commands, zero non-literal heads.
    let ExprKind::Literal(name) = &c.name.kind else {
        return;
    };
    if name != "echo" && name != "write" {
        return;
    }
    for arg in &c.args {
        if is_named_array_splat(arg) {
            diags.push(Diagnostic::error_span(
                arg.span,
                "SB5030",
                "`echo` joins its arguments into one output stream, so an array \
                 splat there would flatten the array. Use an explicit \
                 join: `echo $(join a)`"
                    .to_string(),
            ));
        }
    }
}

/// `@a` / `${a[@]}` / `$a[@]` — a named-array value/key splat. Unlike
/// [`is_splat_form`] this excludes `$(argv)` (already SB5025).
fn is_named_array_splat(expr: &Expr) -> bool {
    named_splat(expr).is_some()
}

/// A bare splat form: `$(argv …)`, an `arrvals` parameter expansion
/// (`@a` / `${a[@]}` / `$a[@]`), or `$(keys a)`.
fn is_splat_form(expr: &Expr) -> bool {
    is_array_splat_source(expr) || is_named_array_splat(expr)
}

/// A named-array value splat operator: `arrvals`, or any dispositioned /
/// per-element `arrvals_*` form — `@{a:?}`, `@{a:-WORD}`, `@{a^^}`, etc.
/// (the parser encodes all of these as `arrvals_<op>`).
/// Recognizing the `arrvals_*` family here is what keeps a dispositioned
/// splat from slipping past the splat guards (SB5030 / SB5026) into a
/// scalar value lowering (which ICEs).
fn is_arrvals_splat_op(op: Option<&str>) -> bool {
    matches!(op, Some("arrvals")) || matches!(op, Some(s) if s.starts_with("arrvals_"))
}

/// The command a capture's producer runs, when it invokes `name`.
///
/// The producer, never the first of several statements: `stmts.first()` was
/// once the test, and `transform` resolves a splat substitution only when it
/// *is* the whole capture, so `for x in $(argv; /usr/bin/touch f)` compiled
/// clean, iterated the program arguments, and never ran the `touch`. SB5113
/// now refuses that capture outright (DD#139).
fn sole_cmdsub_command<'a>(capture: &'a Capture, name: &str) -> Option<&'a Command> {
    let c = capture.producer().value_command()?;
    (expr_literal_str(&c.name) == name).then_some(c)
}

fn taint_stmt(
    stmt: &Statement,
    tainted: &mut Tainted,
    just: &JustTainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    if sx.attempting || !sx.attempts.contains(stmt) {
        taint_stmt_inner(stmt, tainted, just, sx, diags);
        return;
    }
    if let Some(failed) = taint_attempt(stmt, tainted, just, sx, diags) {
        merge_condition_failure(tainted, failed, sx);
    }
}

fn merge_condition_failure(tainted: &mut Tainted, failed: Tainted, sx: &SlotCx) {
    match sx.condition_abort {
        Some(out) => merge_abort(&mut out.borrow_mut(), failed),
        None => tainted.extend(failed),
    }
}

fn taint_attempt(
    stmt: &Statement,
    tainted: &mut Tainted,
    just: &JustTainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) -> Option<Tainted> {
    for name in tainted.names.clone() {
        tainted.add_origins(&name, Origins::from([TaintOrigin::Unrefreshed]));
    }
    let frame = BodyCx::default();
    let inner = SlotCx {
        body: &frame,
        attempting: true,
        condition_abort: None,
        ..*sx
    };
    taint_stmt_inner(stmt, tainted, just, &inner, diags);
    sx.body
        .ownership
        .borrow_mut()
        .extend(frame.ownership.take());
    sx.body.terminals.borrow_mut().merge(frame.terminals.take());
    let mut failed = frame.aborts.take()?;
    if let StmtKind::Assignment(a) = &stmt.kind {
        taint_assignment(a, stmt.span, &mut failed, sx, diags);
        // Not discharged here (DD#128 rule 9): a condition step's failure edge
        // disposes of the name itself (`failed_acquisitions`), and on every
        // other route this state merges with the success path's, which holds
        // the same acquisition.
    }
    if !sx.probing {
        report_abandoned_ownership(stmt.span, &failed, sx, diags);
    }
    Some(failed)
}

fn report_abandoned_ownership(
    span: Span,
    failed: &Tainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    let names: BTreeSet<_> = failed.intersection(sx.interface).collect();
    for name in names {
        for origin in failed.origins(name) {
            let TaintOrigin::Abandoned(owner) = origin else {
                continue;
            };
            diags.push(Diagnostic::error_span(
                span,
                "SB5067",
                format!(
                    "ERR attempt can expose unresolved taint in '{name}' from \
                     function '{owner}': a recoverable abort there, including a \
                     failed attest, leaves its own acquisition unresolved. Fill a \
                     local in '{owner}', attest that, and assign the clean value \
                     to '{name}' (DD#127)"
                ),
            ));
        }
    }
}

fn taint_stmt_inner(
    stmt: &Statement,
    tainted: &mut Tainted,
    just: &JustTainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    // A redirect's targets expand after its call's words, so
    // `taint_redirected` takes their inputs itself, in that order.
    if !matches!(stmt.kind, StmtKind::Redirected(_)) {
        taint_statement_inputs(stmt, tainted, sx, diags);
    }
    match &stmt.kind {
        StmtKind::Assignment(a) => taint_checked_assignment(a, stmt.span, tainted, sx, diags),
        StmtKind::Declaration(d) => taint_declaration(d, stmt.span, tainted, sx, diags),
        StmtKind::Command(c) => taint_command(c, stmt.span, tainted, just, sx, diags),
        StmtKind::Function(_) => {}
        StmtKind::Pipeline(p) => taint_pipeline(p, tainted, sx, diags),
        StmtKind::Redirected(r) => taint_redirected(stmt, r, tainted, just, sx, diags),
        StmtKind::Case(c) => taint_case_arms(c, tainted, sx, diags),
        StmtKind::For(f) => taint_for(f, stmt.span, tainted, sx, diags),
        // DD#121: alternative paths clone the set
        // per path and unions at the merge, so a removal on one path cannot be
        // seen by a sibling path or by anything after the construct.
        StmtKind::If(i) => taint_if(i, stmt.span, tainted, just, sx, diags),
        StmtKind::While(w) => taint_loop(w.loop_parts(), tainted, just, sx, diags),
        StmtKind::CFor(f) => taint_loop(f.loop_parts(stmt.span), tainted, just, sx, diags),
        StmtKind::List(l) => taint_list(l, stmt.span, tainted, just, sx, diags),
        // `(( … ))` as a statement or an `if`/`while` condition. It has no
        // child bodies, so the `_` arm below walked nothing and every read
        // inside the condition went unchecked — `if (( ${x:-0} > 5 ))` reached
        // the SSA backstop (an ICE-shaped message naming `__arith_test_1`)
        // instead of a located SB5020. Same omission as the `$(( … ))` rvalue.
        StmtKind::ArithTest(a) => check_arith_taint(a, tainted, sx.output, diags),
        StmtKind::ReturnProducer(inner) => taint_return_producer(inner, tainted, just, sx, diags),
        StmtKind::Suppressed(inner) | StmtKind::Negated(inner) => {
            let inner_cx = SlotCx {
                handled: true,
                ..*sx
            };
            taint_stmt(inner, tainted, just, &inner_cx, diags);
        }
        _ => taint_child_bodies(stmt, tainted, just, sx, diags),
    }
}

fn taint_statement_inputs(
    stmt: &Statement,
    tainted: &mut Tainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    // A capture runs before the statement that consumes its output, so its
    // producer is walked against the set from before the statement's effect:
    // in `y=$(/bin/echo "$y")` the producer reads the `y` held before, not the
    // one the assignment writes. Declarations interleave initializer evaluation
    // with binding; for words are evaluated at each loop head.
    tainted.discharge_all(&consumed_names(stmt));
    if !matches!(stmt.kind, StmtKind::Declaration(_) | StmtKind::For(_)) {
        for construction in crate::scratch::constructions(stmt) {
            sx.restart_scratch(&construction.name, tainted);
        }
        taint_cmdsub_bodies(stmt, tainted, sx, diags);
        taint_arith_calls(stmt, tainted, sx, diags);
    }
}

/// DD#128 rule 9: the bindings a statement's own words consume — a forced read
/// (`${x:!}`, of any cell or splat of it) or a count (`len x`, `(len x)`). A
/// capture's producer is a statement of its own; what it consumes reaches the
/// enclosing state through [`Tainted::adopt_disposals`].
fn consumed_names(stmt: &Statement) -> HashSet<String> {
    let mut names = HashSet::new();
    crate::ir::walk_own_exprs(stmt, &mut |expr| names.extend(forced_read_name(expr)));
    crate::ir::walk_own_arith_roots(stmt, &mut |root| {
        walk_arith_funccalls(root, &mut |name, args| {
            names.extend(arith_len_operand(name, args));
        });
    });
    if let StmtKind::Command(c) = &stmt.kind {
        names.extend(len_command_operand(c));
    }
    names
}

fn forced_read_name(expr: &Expr) -> Option<String> {
    let ExprKind::ParameterExpansion(pe) = &expr.kind else {
        return None;
    };
    pe.taint_off.then(|| pe.name.clone())
}

fn arith_len_operand(name: &str, args: &[ArithExpr]) -> Option<String> {
    if name != "len" {
        return None;
    }
    let operand = crate::transform::expr_handlers::intrinsic_operand_kind(args.first()?)?;
    len_operand_word(&operand)
}

fn len_command_operand(c: &Command) -> Option<String> {
    if expr_literal_str(&c.name) != "len" {
        return None;
    }
    len_operand_name(c)
}

/// Taint-check every capture producer `stmt` owns directly.
///
/// A producer (DD#139) is taint-checked like any other statement — every read
/// in it, at any depth, by the same transfer functions a top-level statement
/// gets. This is the single place a producer is walked: the expression checks
/// see a `$( )` only as a value (a bare source used directly is SB5020) and
/// leave its reads to this walk. `taint_stmt` calls it before a statement's
/// own effect, because the capture runs first. Declarations and for heads
/// evaluate their expressions directly.
fn taint_cmdsub_bodies(
    stmt: &Statement,
    tainted: &mut Tainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    let handled = sx.handled
        && matches!(&stmt.kind, StmtKind::Assignment(a) if is_capture_condition_rhs(&a.value));
    let inner = SlotCx {
        handled,
        condition_abort: sx.condition_abort.filter(|_| handled),
        ..*sx
    };
    taint_capture_bodies(stmt.captures(), tainted, &inner, diags);
}

/// A capture's producer runs in place (DD#139), so its effects on the
/// enclosing state persist, as any statement's do. Union is conservative for
/// a capture in a lazy operand: it may not run, so its kills cannot clear the
/// enclosing state. An isolated call runs in a forked child instead
/// ([`taint_isolated`]).
fn taint_capture_bodies(
    captures: Vec<&Capture>,
    tainted: &mut Tainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    for capture in captures {
        let producer = capture.producer();
        if producer.is_isolated() {
            taint_isolated(producer, tainted, sx, diags);
        } else {
            taint_capture_body(capture.statements(), tainted, sx, diags);
        }
    }
}

/// `$(exec f …)` (DD#139 rule 6): the call runs in a forked child, as a
/// background job does, so nothing it writes comes back, but what it consumes
/// (DD#128 rule 9) has been consumed. Only its text and its status return, and
/// the parent checks the status, unless the producer's `-` or `!` or a capture
/// condition consumes it, after the child has run.
fn taint_isolated(
    producer: &Producer,
    tainted: &mut Tainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    taint_discarded(producer.statement(), tainted, sx, diags);
    if !sx.handled && !producer.status_consumed() {
        sx.record_abort(tainted);
    }
}

/// One producer, walked in a frame of its own so that its effects merge as a
/// union. The frame is unnamed, as the anonymous capture body it replaces was,
/// so a call there to the enclosing function applies that function's summary.
/// A producer can be no reader, replacement or `unset` (SB5113), so it has no
/// use for the enclosing pipe reader or failed attests.
fn taint_capture_body(
    body: &[Statement],
    tainted: &mut Tainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    let frame = BodyCx::default();
    let inner = SlotCx {
        fname: "",
        body: &frame,
        pipe_reader: None,
        failed_attests: &[],
        ..*sx
    };
    let mut body_tainted = tainted.clone();
    taint_block(body, &mut body_tainted, &JustTainted::new(), &inner, diags);
    if taint_falls_through(body, &inner) {
        tainted.adopt_disposals(&body_tainted);
        tainted.extend(body_tainted);
    }
    tainted.extend(frame.returns.take());
    sx.body
        .ownership
        .borrow_mut()
        .extend(frame.ownership.take());
    sx.body.terminals.borrow_mut().merge(frame.terminals.take());
    if let Some(aborted) = frame.aborts.take() {
        sx.record_abort(&aborted);
    }
}

fn taint_child_bodies(
    stmt: &Statement,
    tainted: &mut Tainted,
    just: &JustTainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    // `structural_bodies`, not `child_bodies`: a capture's producer is walked
    // by `taint_cmdsub_bodies`, before the statement that owns it. Taking it
    // here too would check every read in it twice.
    //
    // DD#121: the branching shapes have their own arms in `taint_stmt`, so
    // everything reaching here is a transparent single-statement wrapper
    // (`Group`, `Suppressed`, `Negated`) — the wrapped
    // statement sits in the caller's sequence, so the adjacency set passes
    // straight through rather than resetting.
    for body in stmt.structural_bodies() {
        taint_block(body, tainted, just, sx, diags);
    }
}

fn taint_condition_block(
    stmts: &[Statement],
    entry: &Tainted,
    just: &JustTainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) -> (Tainted, Tainted) {
    let (last, prefix) = stmts
        .split_last()
        .expect("a validated condition has a final producer");
    let mut state = entry.clone();
    let prefix_cx = SlotCx {
        handled: false,
        condition_abort: None,
        ..*sx
    };
    let lead = taint_block(prefix, &mut state, just, &prefix_cx, diags);
    let last_cx = SlotCx {
        flow_live: sx.flow_live && taint_falls_through(prefix, sx),
        ..*sx
    };
    taint_condition(last, &state, &lead, &last_cx, diags)
}

fn taint_condition(
    stmt: &Statement,
    entry: &Tainted,
    just: &JustTainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) -> (Tainted, Tainted) {
    match &stmt.kind {
        StmtKind::Pipeline(p) if p.commands.len() == 1 => {
            let (yes, no) = taint_condition(&p.commands[0], entry, just, sx, diags);
            if p.negated {
                (no, yes)
            } else {
                (yes, no)
            }
        }
        StmtKind::Negated(inner) => {
            let (yes, no) = taint_condition(inner, entry, just, sx, diags);
            (no, yes)
        }
        StmtKind::List(l) if l.op != ListOp::Background => {
            taint_condition_list(l, entry, just, sx, diags)
        }
        _ => taint_condition_step(stmt, entry, just, sx, diags),
    }
}

fn taint_condition_step(
    stmt: &Statement,
    entry: &Tainted,
    just: &JustTainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) -> (Tainted, Tainted) {
    let aborted = RefCell::new(None);
    let inner = SlotCx {
        handled: true,
        condition_abort: Some(&aborted),
        ..*sx
    };
    let mut yes = entry.clone();
    taint_step(stmt, &mut yes, just, &inner, diags);
    let mut no = yes.clone();
    if !sx.attempts.contains(stmt) {
        no.extend(undisposed_entry(entry, &yes));
    }
    if let Some(failed) = aborted.into_inner() {
        no.extend(failed);
    }
    // DD#128 rule 9: this edge is the failure of the step's own acquisitions.
    no.discharge_all(&failed_acquisitions(stmt));
    (yes, no)
}

/// The entry state a failure edge may resume from, less what the step disposed
/// of before it could fail: a name the step leaves tainted but no longer owes
/// was consumed by it. A name it resolved keeps what it owed on entry — a
/// failed attest disposes of nothing.
fn undisposed_entry(entry: &Tainted, after: &Tainted) -> Tainted {
    let mut state = entry.clone();
    state
        .pending
        .retain(|name, _| after.is_pending(name) || !after.contains(name));
    state
}

/// DD#128 rule 9: the names a condition step acquires into itself, whose
/// failure is the step's — `x=$(cmd)` or `readline x` failing is that
/// acquisition failing, and a pipeline's failure is its reader's (see
/// [`failing_stage`]). A helper's acquisitions are not among them, since it
/// can fail after they succeed; nor are those of a list or a negation, whose
/// failure can follow their success. A group or declaration is never a
/// condition (SB4027, SB4025), nor is any other compound an operand that
/// reaches here, so those arms answer with nothing: a failure edge that
/// disposes of nothing refuses more, never less.
///
/// Total over `StmtKind`; do not add a wildcard.
fn failed_acquisitions(stmt: &Statement) -> HashSet<String> {
    match &stmt.kind {
        StmtKind::Redirected(r) => failed_acquisitions(&r.body),
        StmtKind::Suppressed(inner) => failed_acquisitions(inner),
        StmtKind::Pipeline(p) => failing_stage(p)
            .map(failed_acquisitions)
            .unwrap_or_default(),
        StmtKind::Assignment(_) | StmtKind::Command(_) => own_written_names(stmt),
        StmtKind::Group(_)
        | StmtKind::Declaration(_)
        | StmtKind::For(_)
        | StmtKind::ArithTest(_)
        | StmtKind::If(_)
        | StmtKind::While(_)
        | StmtKind::CFor(_)
        | StmtKind::Case(_)
        | StmtKind::Function(_)
        | StmtKind::List(_)
        | StmtKind::Negated(_)
        | StmtKind::ReturnProducer(_) => HashSet::new(),
    }
}

/// The stage whose acquisitions a pipeline's failure disposes of: its last,
/// when that runs in this shell, whichever stage failed (DD#55). The reader
/// cannot redirect its own input (SB4022), so what it acquired came from the
/// pipe, from the production that failed, just as a failed capture's value
/// does (DG, 2026-12-14). A negated reader (`a | ! readline x`) disposes of
/// nothing, because its success fails the pipeline: see the `Negated` arm of
/// [`failed_acquisitions`].
///
/// Only a multi-stage pipeline reaches here: `taint_condition` unwraps a
/// single stage, swapping the edges of `! cmd`, and SB4040 rejects `!` on a
/// multi-stage pipeline at parse. A negated pipeline's failure edge would be
/// its reader's success, where disposing of the reader's acquisition is
/// permissive, so its arrival is a regression rather than a case to answer.
fn failing_stage(p: &Pipeline) -> Option<&Statement> {
    assert!(
        !p.negated,
        "taint_condition swaps the edges of `! cmd`, and SB4040 rejects `!` on a \
         multi-stage pipeline, so no negated pipeline reaches a failure edge"
    );
    let (last, before) = p.commands.split_last()?;
    stage_runs_in_parent(&p.commands, before.len()).then_some(last)
}

fn own_written_names(stmt: &Statement) -> HashSet<String> {
    let mut names = HashSet::new();
    stmt_written_names(stmt, &mut |name| {
        names.insert(name.to_string());
    });
    names
}

fn taint_condition_list(
    list: &List,
    entry: &Tainted,
    just: &JustTainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) -> (Tainted, Tainted) {
    let (mut yes, mut no) = taint_condition(&list.left, entry, just, sx, diags);
    if list.op == ListOp::And {
        let (right_yes, right_no) =
            taint_condition(&list.right, &yes, &JustTainted::new(), sx, diags);
        no.extend(right_no);
        (right_yes, no)
    } else {
        let (right_yes, right_no) =
            taint_condition(&list.right, &no, &JustTainted::new(), sx, diags);
        yes.extend(right_yes);
        (yes, right_no)
    }
}

/// DD#121: `if` / `elif` / `else`, with the branch-scoped cleanliness DD#24's
/// 2026-09-01 amendment specified and the validator never implemented.
///
/// Each guarded body is walked against a *clone* taken after its own condition
/// ran, so a caught attest's removal is visible only inside the branch it
/// guards. The fall-through state carries the *union* of the pre-condition set
/// and the condition's output, which re-establishes the subject's taint on the
/// failing path — the attest did not pass, so it vouched for nothing.
/// The merge is the union of every path, which is monotone and therefore safe
/// under loops and nesting.
fn taint_if(
    i: &If,
    span: Span,
    tainted: &mut Tainted,
    just: &JustTainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    let mut fall = tainted.clone();
    // (out-state, does this path reach the merge?)
    let mut paths: Vec<(Tainted, bool)> = Vec::new();
    let mut lead = just.clone();
    let mut else_lead = JustTainted::new();
    let mut failed_attests = sx.failed_attests.to_vec();

    let arms = std::iter::once((&i.condition, &i.then_body))
        .chain(i.elif_clauses.iter().map(|e| (&e.condition, &e.body)));
    for (cond, body) in arms {
        let arm_cx = SlotCx {
            failed_attests: &failed_attests,
            ..*sx
        };
        let (mut body_out, failed) = taint_condition_block(cond, &fall, &lead, &arm_cx, diags);
        // Both branches follow their condition's acquisition, but an abandoned
        // path must not borrow adjacency from a source it never reached.
        else_lead = block_taints(cond, &arm_cx);
        let mut body_lead = else_lead.clone();
        body_lead.retain_fresh(&body_out);
        taint_block(body, &mut body_out, &body_lead, &arm_cx, diags);
        paths.push((body_out, taint_falls_through(body, sx)));
        fall = failed;
        else_lead.retain_fresh(&fall);
        failed_attests.extend(
            condition_attest(cond)
                .and_then(attest_subject)
                .map(str::to_string),
        );
        // Only the leading condition is adjacent to the preceding statement.
        lead = JustTainted::new();
    }

    match &i.else_body {
        Some(eb) => {
            let mut else_out = fall.clone();
            let failure_cx = SlotCx {
                failed_attests: &failed_attests,
                ..*sx
            };
            taint_block(eb, &mut else_out, &else_lead, &failure_cx, diags);
            paths.push((else_out, taint_falls_through(eb, sx)));
        }
        None => paths.push((fall, true)),
    }

    if let Some(c) = condition_attest(&i.condition) {
        check_caught_resolution(
            &attest_clear_names(c),
            span,
            &paths,
            i.else_body.is_some(),
            sx.scratch,
            diags,
        );
    }

    merge_paths(&paths, tainted);
}

/// DD#121: the merge of a branching construct is the union of the out-states of
/// the paths that reach it. A path that diverts (`exit` / `return` / `break` /
/// `continue`) contributes nothing, because its state never arrives.
fn merge_paths(paths: &[(Tainted, bool)], tainted: &mut Tainted) {
    let mut merged: Option<Tainted> = None;
    for (out, _) in paths.iter().filter(|(_, f)| *f) {
        match merged {
            None => merged = Some(out.clone()),
            Some(ref mut m) => m.extend(out.clone()),
        }
    }
    if let Some(m) = merged {
        *tainted = m;
    }
}

/// DD#121 R2: does this block reach the merge?
///
/// Deliberately conservative — anything it cannot prove diverts is treated as
/// falling through, which rejects rather than admits.
/// Does this block reach the statement after it? DD#121 R2: "A path that does
/// not fall through — `exit`, `return`, `break`, `continue` — is exempt."
///
/// Shared with `transform::control_flow`, which needs the same answer to decide
/// whether a diverting `else` is a predecessor of the attest merge. **Do not
/// fork it** — a private duplicate of a shared walker has already cost this
/// project a P1 (journal 456).
///
/// Looks through a trailing `{ … }`: the group is not a scope (journal 453),
/// it is only a way to put several statements where one is expected, so
/// `|| { echo bad >&2; exit 1; }` diverts exactly as `|| exit 1` does. DG
/// (2026-10-02) raised this as the two spellings not being handled
/// identically, which they now are — on the `||` right operand *and* on an
/// `else { … }` body, both of which route through here.
///
/// Still syntactic beyond that: a trailing `if` that diverts on every arm
/// reads as falling through. Widening it means deciding divergence for
/// arbitrary control flow, which is a different question.
pub(crate) fn block_falls_through(stmts: &[Statement]) -> bool {
    if body_always_returns(stmts) {
        return false;
    }
    match stmts.last().map(|s| &s.kind) {
        Some(StmtKind::Command(c)) => !matches!(
            expr_literal_str(&c.name),
            "exit" | "fail" | "return" | "break" | "continue"
        ),
        Some(StmtKind::Group(g)) => block_falls_through(&g.body),
        _ => true,
    }
}

fn taint_falls_through(stmts: &[Statement], cx: &SlotCx) -> bool {
    block_falls_through(stmts)
        && !body_always_ends(stmts, &|command| {
            cx.summaries
                .get(expr_literal_str(&command.name))
                .is_some_and(|summary| {
                    !summary.returns
                        && !(cx.attempts.calls.contains(&command.name.span)
                            && summary.aborted.is_some())
                })
        })
}

/// DD#121: the caught attest at the head of an `if` condition, if the condition
/// is exactly that one command. A multi-statement condition is not a caught
/// gate — the attest in it is not the thing being branched on.
fn condition_attest(cond: &[Statement]) -> Option<&Command> {
    let [only] = cond else {
        return None;
    };
    crate::ir::caught_attest(only)
        .filter(|caught| !caught.negated)
        .map(|caught| caught.command)
}

/// DD#121: every name an `attest` clears, across the DD#24 scalar, DD#61
/// indexed/map and DD#93 Part D arith-convert forms. Empty for a command that
/// is not a well-formed attest.
fn attest_clear_names(c: &Command) -> Vec<&str> {
    if expr_literal_str(&c.name) != "attest" {
        return Vec::new();
    }
    let Some((form, pred)) = classify_attest(&c.args) else {
        return Vec::new();
    };
    // DD#93 Part D declassifies the source string *and* the int it binds.
    let arith_target = match (&form, &pred) {
        (AttestForm::Scalar { .. }, AttestPredicate::ArithConvert { target, .. }) => Some(*target),
        _ => None,
    };
    let mut names = match form {
        AttestForm::Scalar { var } => vec![var],
        AttestForm::Indexed { array, .. } => vec![array],
        AttestForm::Map { map, .. } => vec![map],
    };
    names.extend(arith_target);
    names
}

pub(crate) fn attest_subject(c: &Command) -> Option<&str> {
    attest_clear_names(c).first().copied()
}

/// DD#121 R2: a caught attest must leave its subject clean on every path that
/// falls through to the merge.
///
/// `else :` does not qualify — it falls through and resolves nothing. The two
/// things that do: reassign the subject from something clean (`else v=0`,
/// `|| v=8080`), or leave the branch (`else exit 1`).
fn check_caught_resolution(
    names: &[&str],
    span: Span,
    paths: &[(Tainted, bool)],
    has_else: bool,
    scratch: &crate::scratch::Bindings,
    diags: &mut Vec<Diagnostic>,
) {
    let Some(subject) = names.first() else {
        return;
    };
    if !has_else && !scratch.contains(subject) {
        diags.push(Diagnostic::error_span(
            span,
            "SB5089",
            format!(
                "caught attest of '{subject}' has no failure branch — on failure it falls \
                 through with '{subject}' still tainted. Add `else {subject}=DEFAULT`, \
                 `else exit 1`, or drop the catch and write a bare `attest` (which aborts)"
            ),
        ));
        return;
    }
    if let Some(n) = names
        .iter()
        .filter(|n| !scratch.contains(n))
        .find(|n| paths.iter().any(|(out, falls)| *falls && out.contains(**n)))
    {
        diags.push(Diagnostic::error_span(span, "SB5089", unresolved_msg(n)));
    }
}

fn unresolved_msg(n: &str) -> String {
    format!(
        "caught attest of '{n}': a branch falls through to the merge with '{n}' still \
         tainted. Resolve it there (`{n}=DEFAULT`) or leave the branch \
         (`exit` / `return` / `break` / `continue`)"
    )
}

/// The body may run zero times, but the condition still runs on that path.
fn taint_loop(
    w: LoopParts<'_>,
    tainted: &mut Tainted,
    just: &JustTainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    let prefix = SlotCx {
        handled: false,
        condition_abort: None,
        ..*sx
    };
    taint_block(w.init, tainted, just, &prefix, diags);
    let continues = taint_falls_through(w.init, sx);
    let sx = SlotCx {
        flow_live: sx.flow_live && continues,
        terminal_live: sx.terminal_live && continues,
        ..*sx
    };
    // `while readline v { attest v … }`: the condition is the statement
    // immediately above the body, so what it taints is adjacent to the body's
    // first statement.
    let lead = block_taints(&w.condition, &sx);
    let head = loop_entry_fixpoint(tainted, &sx, |head, cx, diags| {
        while_pass(&w, head, &lead, cx, diags).0
    });
    *tainted = while_pass(&w, &head, &lead, &sx, diags).1;
}

fn while_pass(
    w: &LoopParts<'_>,
    head: &Tainted,
    lead: &JustTainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) -> (Tainted, Tainted) {
    let body_cx = SlotCx {
        handled: sx.handled && w.update.is_empty(),
        condition_abort: sx.condition_abort.filter(|_| w.update.is_empty()),
        ..*sx
    };
    let ((failed, body), exits) = sx.body.in_loop(|| {
        let (mut body, mut failed) =
            taint_condition_block(&w.condition, head, &JustTainted::new(), sx, diags);
        if w.until {
            std::mem::swap(&mut body, &mut failed);
        }
        let mut body_lead = lead.clone();
        body_lead.retain_fresh(&body);
        taint_block(w.body, &mut body, &body_lead, &body_cx, diags);
        (failed, body)
    });
    let next = match loop_back_edge(w.body, body, exits.continues, sx) {
        Some(mut next) => {
            taint_block(w.update, &mut next, &JustTainted::new(), sx, diags);
            next
        }
        None => Tainted::default(),
    };
    let mut exit = exits.breaks;
    exit.extend(failed);
    (next, exit)
}

fn loop_back_edge(
    body: &[Statement],
    body_state: Tainted,
    mut continues: Option<Tainted>,
    sx: &SlotCx,
) -> Option<Tainted> {
    if taint_falls_through(body, sx) {
        continues.get_or_insert_default().extend(body_state);
    }
    continues
}

/// The union of what every statement in a block taints — the `just` set a
/// nested body inherits from the condition that heads it.
fn block_taints(stmts: &[Statement], cx: &SlotCx) -> JustTainted {
    let mut out = JustTainted::new();
    for s in stmts {
        out.extend(stmt_taints(s, cx));
    }
    out
}

/// DD#121: `&&` / `||`. The right operand runs on only one outcome of the left,
/// so it is walked against a clone and unioned at the merge. For `||` the left
/// is a *failing* gate, so the right starts from the pre-attest state.
///
/// A background job runs in a child: check its reads, but discard its effects.
fn taint_list(
    l: &List,
    span: Span,
    tainted: &mut Tainted,
    just: &JustTainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    if let Some((caught, _)) = l.caught_attest_if() {
        taint_if(&caught, span, tainted, just, sx, diags);
    } else {
        taint_uncaught_list(l, tainted, just, sx, diags);
    }
}

fn taint_uncaught_list(
    l: &List,
    tainted: &mut Tainted,
    just: &JustTainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    if matches!(l.op, ListOp::Background) {
        taint_discarded(&l.left, tainted, sx, diags);
        taint_block(
            std::slice::from_ref(l.right.as_ref()),
            tainted,
            &JustTainted::new(),
            sx,
            diags,
        );
        return;
    }
    let (yes, no) = taint_condition(&l.left, tainted, just, sx, diags);
    let (untaken, mut right) = if matches!(l.op, ListOp::Or) {
        (yes, no)
    } else {
        (no, yes)
    };
    *tainted = untaken;
    taint_block(
        std::slice::from_ref(l.right.as_ref()),
        &mut right,
        &JustTainted::new(),
        sx,
        diags,
    );
    // DD#121 R2: the right operand is a branch like any other, so if it diverts
    // (`exit` / `return` / `break` / `continue`) its out-state never arrives at
    // the merge — the same rule `merge_paths` applies to a diverting `else`.
    if taint_falls_through(std::slice::from_ref(l.right.as_ref()), sx) {
        tainted.extend(right);
    }
}

/// DD#60/DD#61: track the taint of a for-loop variable.
///
/// - A direct tainted **source** splat (`for x in $(argv)`) binds each
///   element to the loop var *from the source* — assignment-from-source, so
///   the loop var is tainted and a per-iteration body `attest x` is valid
///   (DD#60 Q5). Seeding the taint here makes an unattested body use a clean
///   SB5020 instead of an SSA-backstop ICE.
/// - Iterating a stored tainted **array** (`for x in @a` where `a` is
///   tainted) is a read of a stored variable — DD#61 rejects it; the array
///   must be attest-all'd first. Emitted as SB5020 directing to attest-all.
/// - A clean source adds no taint, and rebinding cannot resolve taint, even
///   for `for x in a b c` (DD#128): a rebind over an undisposed acquisition is
///   SB5114, and one over a disposed acquisition keeps its taint.
fn taint_for(f: &For, span: Span, tainted: &mut Tainted, sx: &SlotCx, diags: &mut Vec<Diagnostic>) {
    let head = loop_entry_fixpoint(tainted, sx, |head, cx, diags| {
        for_pass(f, span, head, cx, diags).0
    });
    *tainted = for_pass(f, span, &head, sx, diags).1;
}

fn for_pass(
    f: &For,
    span: Span,
    head: &Tainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) -> (Tainted, Tainted) {
    let mut words = head.clone();
    taint_for_words(&f.words, &mut words, sx, diags);
    check_overwrite([f.variable.as_str()], span, &words, sx, diags);
    let mut body = words.clone();
    // Rebinding cannot change the zero-trip path.
    sx.restart_scratch(&f.variable, &mut body);
    body.discharge(&f.variable);
    let from_source = f.words.iter().any(|word| is_taint_source(word, sx.output));
    let mut lead = JustTainted::new();
    if from_source {
        let origins = f
            .words
            .iter()
            .flat_map(|word| source_origins(word, sx))
            .collect();
        body.replace(&f.variable, origins);
        body.acquire(&f.variable, span);
        lead = JustTainted::from_source(HashSet::from([f.variable.clone()]), span);
    }
    let (_, exits) = sx
        .body
        .in_loop(|| taint_block(&f.body, &mut body, &lead, sx, diags));
    let next = loop_back_edge(&f.body, body, exits.continues, sx).unwrap_or_default();
    let mut exit = exits.breaks;
    exit.extend(words);
    (next, exit)
}

/// The iterated words of a `for`: a stored tainted array is a rejected read,
/// and so is a bare source used as a word. The reads inside a `$(keys m)` are
/// checked where its body is walked.
fn taint_for_words(
    words: &[Expr],
    tainted: &mut Tainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    for w in words {
        taint_capture_bodies(w.captures(), tainted, sx, diags);
        taint_expr_arith_calls(w, w.span, tainted, sx, diags);
        record_glob_abort(std::slice::from_ref(w), tainted, sx);
        reject_tainted_array_iter(w, tainted, diags);
        if let ExprKind::CommandSubstitution(capture) = &w.kind {
            check_bare_cmdsub_taint(w, capture, sx.output, diags);
        }
    }
}

fn record_glob_abort(words: &[Expr], tainted: &Tainted, sx: &SlotCx) {
    if words.iter().any(|word| word.literal_glob().is_some()) {
        sx.record_abort(tainted);
    }
}

/// DD#61: `for x in @a` where `a` is a stored tainted array is a read of a
/// stored variable — rejected; the array must be attest-all'd first.
fn reject_tainted_array_iter(w: &Expr, tainted: &HashSet<String>, diags: &mut Vec<Diagnostic>) {
    let Some(arr) = splat_array_name(w) else {
        return;
    };
    if expansion_is_trusted(w) {
        return;
    }
    if tainted.contains(arr) {
        diags.push(Diagnostic::error_span(
            w.span,
            "SB5020",
            format!(
                "iterating tainted array '{arr}' without attest — attest-all \
                 it first: `attest x in {arr} [[ … ]]`"
            ),
        ));
    }
}

/// DD#91: the independent `!` taint override on a scalar, cell or splat.
///
/// Deliberately separate from `splat_array_name`, which answers a purely
/// structural question ("is this word a value splat, and of what?"). Folding
/// the check in there would make a *policy* answer look structural, and the
/// addendum exists precisely because `!` was once conflated with a
/// disposition: the retired `arrvals_trust` operator coupled elision and forced
/// reads, making the override inherit elision's position restriction. `!` is
/// a modifier, so a forced splat read is legal wherever a bare one is — including
/// here, as a `for`-in source.
fn expansion_is_trusted(w: &Expr) -> bool {
    matches!(&w.kind, ExprKind::ParameterExpansion(pe) if pe.taint_off)
}

/// The named array of a value-splat for-word (`@a`), if the word is one.
/// Key iteration is spelled `$(keys m)` (DD#75 §3) and is classified by
/// `detect_array_iter`'s command-substitution arm, not by an operator.
fn splat_array_name(w: &Expr) -> Option<&str> {
    if let ExprKind::ParameterExpansion(pe) = &w.kind {
        if pe.operator.as_deref() == Some("arrvals") {
            return Some(&pe.name);
        }
    }
    None
}

/// Apply taint rules to an assignment.
///
/// DD#61: a tainted value may not enter an array through program syntax
/// (array/map literal, `+=` append of a literal, or `a[i]=` subscript
/// assign). Such introductions are rejected (SB5021), not quarantined —
/// tainted arrays come only from bulk external reads (read -a / mapfile).
/// Scalar assignment from a tainted source follows the normal flow:
/// the scalar becomes tainted.
/// A declaration's initializers taint exactly as the equivalent plain
/// assignments do; a bare declaration binds no value and taints nothing.
fn taint_declaration(
    d: &Declaration,
    span: Span,
    tainted: &mut Tainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    // Evaluated, then bound, before the next initializer — so a later
    // binding's capture reads the taint an earlier one left.
    for a in &d.assignments {
        sx.restart_scratch(&a.name, tainted);
        taint_declared_binding(a, span, tainted, sx, diags);
    }
}

/// One binding of a declaration: its initializer is evaluated, the write is
/// checked (DD#128 rule 9), then the value is bound. A bare binding writes a
/// meaningful zero, so it is checked too, and leaves nothing pending.
fn taint_declared_binding(
    a: &crate::ir::DeclAssignment,
    span: Span,
    tainted: &mut Tainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    let eq = a.as_assignment();
    if let Some(eq) = &eq {
        taint_capture_bodies(eq.value.captures(), tainted, sx, diags);
        taint_expr_arith_calls(&eq.value, span, tainted, sx, diags);
    }
    check_overwrite([a.name.as_str()], span, tainted, sx, diags);
    match eq {
        Some(eq) => taint_assignment(&eq, span, tainted, sx, diags),
        None => tainted.discharge(&a.name),
    }
}

/// An assignment statement: refuse the write (DD#128 rule 9), then apply it.
fn taint_checked_assignment(
    a: &Assignment,
    span: Span,
    tainted: &mut Tainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    check_overwrite([a.name.as_str()], span, tainted, sx, diags);
    taint_assignment(a, span, tainted, sx, diags);
}

/// DD#128 rule 9: refuse a write to a binding holding an acquisition nothing
/// has disposed of; an append counts (DG, 2026-12-14).
/// `_` and scratch bindings hold nothing to lose, and a caught attest's failure
/// branch is where rule 8 lets its subject be replaced.
fn check_overwrite<'n>(
    names: impl IntoIterator<Item = &'n str>,
    span: Span,
    state: &Tainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    if sx.probing {
        return;
    }
    let mut refused: Vec<&str> = names
        .into_iter()
        .filter(|name| state.is_pending(name) && !overwrite_exempt(name, sx))
        .collect();
    refused.sort_unstable();
    for name in refused {
        diags.push(overwrite_diag(name, span, &state.pending_sites(name)));
    }
}

/// `sx.discards` holds every `_` binder's bound spelling: resolution renames
/// each one to a fresh local (DD#98), so the source spelling never arrives.
fn overwrite_exempt(name: &str, sx: &SlotCx) -> bool {
    sx.discards.contains(name)
        || sx.scratch.contains(name)
        || sx.failed_attests.iter().any(|subject| subject == name)
}

fn overwrite_diag(name: &str, span: Span, sites: &[Pending]) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5114",
        format!(
            "write to '{name}' while it holds an acquisition nothing has disposed of \
             ({}) (DD#128). Attest it, consume it with a forced read (`:!`) or `len`, \
             or write it only where that acquisition failed or in a caught attest's \
             failure branch",
            pending_text(sites, span)
        ),
    )
}

/// Where each undisposed acquisition was made, seen from a write at `here`: a
/// statement holding its own acquisition is overwriting an earlier iteration's.
fn pending_text(sites: &[Pending], here: Span) -> String {
    let held: Vec<String> = sites
        .iter()
        .map(|site| match site {
            Pending::Incoming => "it arrived unresolved".to_string(),
            Pending::At(at) if *at == here => "acquired here on an earlier iteration".to_string(),
            Pending::At(at) => format!("acquired at {}:{}", at.line, at.col),
        })
        .collect();
    held.join("; ")
}

fn taint_assignment(
    a: &Assignment,
    span: Span,
    tainted: &mut Tainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    // DD#24 lists `arr[$x]=v` as a use-site of `x`: the index is read to
    // decide which cell to write, whichever assignment form follows.
    if let Some(idx) = &a.index {
        check_expr_taint(idx, tainted, sx.output, diags);
    }
    if taint_array_literal_assignment(a, tainted, sx, diags) {
        return;
    }
    // `a[i]=value` — subscript assignment into an array slot.
    if a.index.is_some() {
        reject_tainted_into_array(
            &a.value,
            &a.name,
            sx.is_map(&a.name),
            matches!(a.op, AssignOp::Arith(_)),
            tainted,
            sx.output,
            diags,
        );
        return;
    }
    taint_scalar_assignment(a, span, tainted, sx, diags);
}

/// The scalar (or string `+=`) case of an assignment.
///
/// DD#24 (journal 036 "No propagation"): there is NO taint flow inside the
/// program. Reading a stored tainted variable in the RHS is a rejected read
/// (`x=$1` is a compile error), uniform with every other read site. The
/// sanctioned way to obtain external data is assignment *from a source*
/// (`z=$(getenv X)`), which taints the target instead of being rejected.
fn taint_scalar_assignment(
    a: &Assignment,
    span: Span,
    tainted: &mut Tainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    // The RHS is read before the target is written: in `y="$y$(/bin/echo b)"`
    // the `$y` is the value `y` held before — clean here — and only the result
    // comes from a source.
    reject_scalar_rhs_read(&a.value, tainted, sx.output, diags);
    let from_source = is_taint_source(&a.value, sx.output);
    match (a.op == AssignOp::Set, from_source) {
        (true, true) => {
            tainted.replace(&a.name, source_origins(&a.value, sx));
            tainted.acquire(&a.name, span);
        }
        (true, false) => sx.replace_clean(&a.name, tainted),
        (false, true) => {
            tainted.insert(a.name.clone());
            tainted.add_origins(&a.name, source_origins(&a.value, sx));
            tainted.acquire(&a.name, span);
        }
        (false, false) => {}
    }
}

/// DD#24: reject every read of a stored tainted variable in a scalar assignment
/// RHS (`z=$y`, `z="$y"`, `z=${y}`, `z=${x:-$y}`) — no propagation. A *source*
/// command substitution in value position (`z=$(getenv X)`, `z="$(getenv X)b"`)
/// is the sanctioned assignment-from-source and is NOT rejected here; a source
/// or tainted read in a `:-` *default* (a read position, DD#78) or in a
/// `$(<…)` slurp's path is.
fn reject_scalar_rhs_read(
    expr: &Expr,
    tainted: &HashSet<String>,
    output: &OutputTaint,
    diags: &mut Vec<Diagnostic>,
) {
    match &expr.kind {
        ExprKind::SimpleExpansion(var) => push_taint_use(
            tainted,
            var,
            expr.span,
            format!(
                "tainted variable ${var} can't be copied — DD#24 has no taint \
                 propagation; `attest {var} [[ … ]]` at the source, then read it"
            ),
            diags,
        ),
        // `${y}` / `${x:-$y}` — the name read, plus (DD#78) the `:-` default as a
        // read position (rejects a tainted var or a tainted source there).
        ExprKind::ParameterExpansion(pe) => {
            check_param_expansion_taint(pe, expr.span, tainted, output, diags)
        }
        // DD#24: the container AND the index are both reads — `arr[$x]` is
        // listed as a use-site of `x`, position-uniformly.
        ExprKind::Subscript { name, index } => {
            push_taint_use(
                tainted,
                name,
                expr.span,
                format!(
                    "tainted array ${{{name}[…]}} can't be copied — DD#24 has no \
                     taint propagation; attest it first"
                ),
                diags,
            );
            // A read position, not a value position — so it is checked with
            // the read walker. `reject_scalar_rhs_read` is the *value* walker:
            // it treats a bare `$(getenv X)` as sanctioned assignment-from-
            // source, which is right for the RHS itself and wrong for an
            // index. That left `z=${b[$(getenv N)]}` clean while the same
            // expression as a command argument was SB5020.
            check_expr_taint(index, tainted, output, diags);
        }
        ExprKind::DoubleQuoted(parts) | ExprKind::Concat(parts) => {
            for p in parts {
                reject_scalar_rhs_read(p, tainted, output, diags);
            }
        }
        // `int n=$(( ${x:-0} ))` — an arithmetic RHS is a copy like any other.
        // Missing here, the read was not rejected and the *target* silently
        // became tainted instead, so `attest n [[ … ]]` then declassified a
        // value that was never vouched for: laundering with a receipt. The
        // arithmetic disposition converts (DD#77); only `attest s (( n = s ))`
        // converts *and* declassifies (DD#93 Part D).
        ExprKind::Arithmetic(a) => {
            walk_arith_taint_operands(a, &mut |e| {
                reject_scalar_rhs_read(e, tainted, output, diags)
            });
        }
        // `y=$(<FILE)` is assignment-from-source for the CONTENTS, exactly
        // like `$(cat FILE)`, so `is_taint_source` taints the target. The PATH
        // is not a value: it names the file to open, a read position as it is
        // in `cat <FILE`, so it is checked with the read walker. Grouped with
        // the no-ops below, `y=$(<$t)` opened a file named by the environment
        // without an attest — a slurp has no body for `taint_cmdsub_bodies`
        // to walk, so nothing else ever looked at the path.
        ExprKind::SlurpFile(path) => check_expr_taint(path, tainted, output, diags),
        // Nothing to reject, for four different reasons:
        //   `Literal`/`SingleQuoted` — no expansion, so no read.
        //   `Array`/`AssocArray` — never reach here;
        //     `taint_array_literal_assignment` handles them (SB5021) and
        //     returns before this call.
        //   `CommandSubstitution` — a `$( )` in value position is the
        //     sanctioned assignment-from-source: a source taints the target
        //     (`is_taint_source`), and the reads in its body are checked where
        //     the body is walked (`taint_cmdsub_bodies`).
        //   `Test` — not a value-producing RHS form; reads inside a test are
        //     checked by `check_test_taint` where tests actually occur.
        // Grouped rather than split one-per-variant only to keep the arm count
        // under the complexity gate — the guard is the absence of a wildcard.
        ExprKind::Literal(_)
        | ExprKind::SingleQuoted(_)
        | ExprKind::Array(_)
        | ExprKind::AssocArray(_)
        | ExprKind::CommandSubstitution(_)
        | ExprKind::Test(_) => {}
    }
}

/// DD#61: an array/assoc-array literal RHS rejects tainted elements (external
/// data enters arrays only via read/mapfile). Returns true if `a`'s RHS was such
/// a literal (and was handled).
fn taint_array_literal_assignment(
    a: &Assignment,
    tainted: &mut Tainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) -> bool {
    match &a.value.kind {
        ExprKind::Array(elems) => {
            record_glob_abort(elems, tainted, sx);
            let is_map = sx.is_map(&a.name);
            reject_tainted_elements(elems.iter(), &a.name, is_map, tainted, sx.output, diags);
        }
        ExprKind::AssocArray(pairs) => {
            reject_tainted_elements(
                pairs.iter().map(|(_k, v)| v),
                &a.name,
                true,
                tainted,
                sx.output,
                diags,
            );
        }
        _ => return false,
    }
    if a.index.is_none() && a.op == AssignOp::Set {
        sx.replace_clean(&a.name, tainted);
    }
    true
}

/// Reject every tainted element of a container literal, for either shape.
fn reject_tainted_elements<'a>(
    elems: impl Iterator<Item = &'a Expr>,
    name: &str,
    is_map: bool,
    tainted: &HashSet<String>,
    output: &OutputTaint,
    diags: &mut Vec<Diagnostic>,
) {
    for e in elems {
        reject_tainted_into_array(e, name, is_map, false, tainted, output, diags);
    }
}

/// DD#61: reject a tainted value being placed into a collection element.
fn reject_tainted_into_array(
    e: &Expr,
    name: &str,
    is_map: bool,
    reads_target: bool,
    tainted: &HashSet<String>,
    output: &OutputTaint,
    diags: &mut Vec<Diagnostic>,
) {
    if is_taint_source(e, output)
        || expr_uses_tainted(e, tainted)
        || (reads_target && tainted.contains(name))
    {
        diags.push(Diagnostic::error_span(
            e.span,
            "SB5021",
            tainted_into_collection_msg(name, is_map),
        ));
    }
    // A subscript index inside the value is a read position (SB5020), which
    // `expr_uses_tainted` above does not report. A read inside a `$( )`
    // element (`a[i]=$(join b)`) is one too, checked where the body is walked.
    check_value_index_reads(e, tainted, output, diags);
}

/// SB5021's advice, spelled for the kind of collection actually being filled.
///
/// DD#99 retired `mapfile`/`read -a`: an array now takes external data through
/// `read ARR`, and a map has no bulk read of its own at all — it is built from
/// an already-vouched-for array with `map m = @{ARR:DISP}` (DD#99 stage 4).
/// Naming the wrong route here sends the reader after a command that no longer
/// exists, so the message follows the declared kind.
fn tainted_into_collection_msg(name: &str, is_map: bool) -> String {
    let (kind, route) = if is_map {
        (
            "map",
            "a map is built from a vouched-for array: `read ARR`, then \
             `attest x in ARR [[ … ]]`, then `map m = @{ARR:DISP}`",
        )
    } else {
        ("array", "external data enters an array via `read ARR`")
    };
    format!(
        "tainted value cannot be placed in {kind} '{name}' — {route}; \
         or attest a scalar first and assign the clean value"
    )
}

/// DD#127: every pipe reader introduces taint, regardless of its producers.
/// Non-final stages run in children; their reads count, but their writes do not.
fn taint_pipeline(
    p: &crate::ir::Pipeline,
    tainted: &mut Tainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    if let [stmt] = p.commands.as_slice() {
        let inner = SlotCx {
            handled: sx.handled || p.negated,
            ..*sx
        };
        taint_stmt(stmt, tainted, &JustTainted::new(), &inner, diags);
        return;
    }
    taint_multi_stage_pipeline(p, tainted, sx, diags);
}

fn taint_multi_stage_pipeline(
    p: &crate::ir::Pipeline,
    tainted: &mut Tainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    let checked = !sx.handled && p.has_unsuppressed_stage();
    if checked {
        sx.record_abort(tainted);
    }
    taint_pipeline_stages(&p.commands, tainted, sx, diags);
    if checked {
        sx.record_abort(tainted);
    }
}

/// Each stage's output already carries its upstream's when the stage passes
/// its stdin on, so the next stage reads only that output.
fn taint_pipeline_stages(
    stages: &[Statement],
    tainted: &mut Tainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    let mut upstream = Origins::new();
    for (i, s) in stages.iter().enumerate() {
        let in_parent = stage_runs_in_parent(stages, i);
        let stage = pipe_stage_context(sx, &upstream, i, in_parent);
        taint_stage(s, in_parent, tainted, &stage, diags);
        let output = output_origins(
            std::slice::from_ref(s),
            s.source,
            OutputQuerySite::PipelineStage,
            &stage,
        );
        upstream = output;
    }
}

fn pipe_stage_context<'a>(
    cx: &SlotCx<'a>,
    upstream: &'a Origins,
    index: usize,
    in_parent: bool,
) -> SlotCx<'a> {
    let input = if index == 0 { cx.stdin } else { upstream };
    SlotCx {
        stdin: if in_parent { cx.stdin } else { input },
        pipe_reader: in_parent.then_some(input),
        ..*cx
    }
}

fn taint_stage(
    stmt: &Statement,
    in_parent: bool,
    tainted: &mut Tainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    if in_parent {
        taint_stmt(stmt, tainted, &JustTainted::new(), sx, diags);
    } else {
        taint_discarded(stmt, tainted, sx, diags);
    }
}

/// A forked stage or background job: its writes stay in the child, but what it
/// consumes (DD#128 rule 9) has been consumed.
fn taint_discarded(
    stmt: &Statement,
    tainted: &mut Tainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    let frame = BodyCx::default();
    let inner = SlotCx {
        body: &frame,
        log: None,
        pipe_reader: None,
        failed_attests: &[],
        terminal_live: false,
        condition_abort: None,
        ..*sx
    };
    let mut child = tainted.clone();
    taint_stmt(stmt, &mut child, &JustTainted::new(), &inner, diags);
    tainted.adopt_disposals(&child);
    sx.body
        .ownership
        .borrow_mut()
        .extend(frame.ownership.take());
}

/// Taint a redirected statement. A redirect target is a read position, so a
/// tainted target (`echo > $t`) is checked like any other read.
fn taint_redirected(
    stmt: &Statement,
    r: &crate::ir::Redirected,
    tainted: &mut Tainted,
    just: &JustTainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    let input = Origins::new();
    let inner = beneath(sx, &r.redirects, &input);
    let outer = Targets {
        stmt,
        redirects: &r.redirects,
    };
    if taint_redirected_call(&r.body, outer, tainted, just, sx, &inner, diags) {
        return;
    }
    taint_redirect_inputs(outer, tainted, !sx.handled, sx, diags);
    taint_stmt(&r.body, tainted, just, &inner, diags);
}

/// `cx` beneath `redirects`: an explicit input open is a new source, `input`,
/// and other redirects keep the stdin given. Neither keeps the pipe reader.
/// The census's `Feed::beneath`.
fn beneath<'a>(cx: &SlotCx<'a>, redirects: &[Redirect], input: &'a Origins) -> SlotCx<'a> {
    SlotCx {
        stdin: if redirect_reads_new_input(redirects) {
            input
        } else {
            cx.stdin
        },
        pipe_reader: None,
        ..*cx
    }
}

/// A redirected statement, whose targets are its own inputs, and its
/// redirects.
#[derive(Clone, Copy)]
struct Targets<'a> {
    stmt: &'a Statement,
    redirects: &'a [Redirect],
}

fn taint_redirected_call(
    stmt: &Statement,
    outer: Targets,
    tainted: &mut Tainted,
    just: &JustTainted,
    before: &SlotCx,
    after: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) -> bool {
    let (body, suppressed, negated) = stmt.stage_marks();
    let call_cx = SlotCx {
        handled: after.handled || suppressed || negated,
        ..*after
    };
    if taint_redirected_command(body, outer, tainted, just, before, &call_cx, diags) {
        return true;
    }
    let StmtKind::ReturnProducer(inner) = &body.kind else {
        return false;
    };
    let handled = SlotCx {
        handled: true,
        ..call_cx
    };
    if !taint_redirected_call(inner, outer, tainted, just, before, &handled, diags) {
        return false;
    }
    record_exit(tainted, is_self_tail_producer(inner, after.fname), after);
    true
}

/// A redirected call: its words expand before its targets, so a helper a
/// target calls (`> ${paths[$(index)]}`) writes after the words' `${x:!}`
/// (DD#128 rule 9), and a helper a word calls writes before a target's.
fn taint_redirected_command(
    body: &Statement,
    outer: Targets,
    tainted: &mut Tainted,
    just: &JustTainted,
    before: &SlotCx,
    after: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) -> bool {
    let StmtKind::Command(c) = &body.kind else {
        return false;
    };
    taint_statement_inputs(body, tainted, before, diags);
    let recoverable = !after.handled || (after.attempting && after.attempts.contains(body));
    taint_redirect_inputs(outer, tainted, recoverable, before, diags);
    let skipped = tainted.clone();
    taint_command(c, body.span, tainted, just, after, diags);
    if !recoverable {
        merge_condition_failure(tainted, skipped, after);
    }
    true
}

/// A redirected statement's own inputs, its targets: their disposals
/// ([`consumed_names`]), then each target's captures and value calls beneath
/// the redirects before it (DD#86), so a producer after `< FILE` reads that
/// file rather than the stdin given; then each target as a read.
fn taint_redirect_inputs(
    outer: Targets,
    tainted: &mut Tainted,
    recoverable: bool,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    tainted.discharge_all(&consumed_names(outer.stmt));
    let input = Origins::new();
    for (index, redirect) in outer.redirects.iter().enumerate() {
        let before = beneath(sx, &outer.redirects[..index], &input);
        taint_target_inputs(&redirect.target, outer.stmt.span, tainted, &before, diags);
    }
    outer
        .stmt
        .direct_exprs(&mut |target| check_expr_taint(target, tainted, sx.output, diags));
    if recoverable {
        sx.record_abort(tainted);
    }
}

/// One target's captures and value calls, walked as a statement's are
/// ([`taint_cmdsub_bodies`], [`taint_arith_calls`]): a producer in a target
/// is no capture condition.
fn taint_target_inputs(
    target: &Expr,
    span: Span,
    tainted: &mut Tainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    let producers = SlotCx {
        handled: false,
        condition_abort: None,
        ..*sx
    };
    taint_capture_bodies(target.captures(), tainted, &producers, diags);
    taint_expr_arith_calls(target, span, tainted, sx, diags);
}

/// Taint a dispatch's subject, its patterns and each arm body. A pattern is
/// a test operand like the subject (DD#66): `[[ $s == "$t" { … } ]]` reads
/// `t` exactly as the boolean form `[[ $s == "$t" ]]` does. A pattern's
/// capture producer is walked with the statement's other captures
/// ([`taint_cmdsub_bodies`]) before dispatch, and the effects are unioned
/// (DD#127). Every operand sees every capture's possible effect, conservatively
/// over-approximating whichever pattern order runs.
fn taint_case_arms(
    c: &crate::ir::Case,
    tainted: &mut Tainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    check_expr_taint(&c.value, tainted, sx.output, diags);
    for pattern in c.items.iter().flat_map(|item| &item.patterns) {
        check_expr_taint(pattern, tainted, sx.output, diags);
    }
    // DD#121: the arms are alternative paths. No arm need match, so the
    // pre-state is itself a path to the merge.
    let mut paths: Vec<(Tainted, bool)> = vec![(tainted.clone(), true)];
    for item in &c.items {
        let mut out = tainted.clone();
        taint_block(&item.body, &mut out, &JustTainted::new(), sx, diags);
        paths.push((out, taint_falls_through(&item.body, sx)));
    }
    merge_paths(&paths, tainted);
}

/// Taint analysis for a command statement: read/mapfile/attest + general taint checking.
fn taint_command(
    c: &Command,
    span: Span,
    tainted: &mut Tainted,
    just: &JustTainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    let name = expr_literal_str(&c.name);
    if command_can_abort(name, sx.handled) {
        sx.record_abort(tainted);
    }
    let written = command_written_names(c);
    check_overwrite(written.iter().map(String::as_str), span, tainted, sx, diags);
    if name == "attest" {
        taint_attest(c, span, tainted, just, sx, diags);
        return; // Don't check args of attest for taint
    }
    // The words are read before the command runs, so they are checked against
    // the set before its effect: `f "${g[0]}" =g` reads the `g` that held
    // before `f` fills it.
    check_command_reads(c, tainted, sx.output, diags);
    if name == "unset" {
        resolve_unset_replacement(c, tainted, sx);
    }
    taint_call(c, name, span, tainted, sx, diags);
    if let Some(target) = tainted_read_target(c) {
        taint_reader_target(c, target, span, tainted, sx);
    }
}

/// Source-level failure inventory, independent of the checked SSA inventory.
fn command_can_abort(name: &str, handled: bool) -> bool {
    use crate::ssa::BuiltinCmd;
    match BuiltinCmd::from_name(name) {
        BuiltinCmd::Fail | BuiltinCmd::Slice => true,
        BuiltinCmd::Other => {
            !handled && (name.starts_with('/') || matches!(name, "mkdtemp" | "getcwd"))
        }
        BuiltinCmd::Echo
        | BuiltinCmd::Write
        | BuiltinCmd::Cd
        | BuiltinCmd::Close
        | BuiltinCmd::Attest
        | BuiltinCmd::Glob
        | BuiltinCmd::Rglob => !handled,
        BuiltinCmd::NegateTestResult
        | BuiltinCmd::SetTestFromStatus
        | BuiltinCmd::SetTestFromPipe
        | BuiltinCmd::LetExit
        | BuiltinCmd::TestValue
        | BuiltinCmd::StoreBgPid
        | BuiltinCmd::TrapSignal
        | BuiltinCmd::SignalFlag
        | BuiltinCmd::SignalCheckpoint
        | BuiltinCmd::TableDelete
        | BuiltinCmd::TableDeleteIdx
        | BuiltinCmd::Test
        | BuiltinCmd::Noop
        | BuiltinCmd::Nb
        | BuiltinCmd::Exit
        | BuiltinCmd::Exec
        | BuiltinCmd::Wait
        | BuiltinCmd::Read
        | BuiltinCmd::Mapfile
        | BuiltinCmd::Argv
        | BuiltinCmd::Break
        | BuiltinCmd::Continue
        | BuiltinCmd::Return
        | BuiltinCmd::Signal
        | BuiltinCmd::Unset
        | BuiltinCmd::Len
        | BuiltinCmd::Strlen
        | BuiltinCmd::Keys
        | BuiltinCmd::Join
        | BuiltinCmd::Sub
        | BuiltinCmd::Gsub
        | BuiltinCmd::Match
        | BuiltinCmd::MatchAll
        | BuiltinCmd::Toupper
        | BuiltinCmd::Tolower
        | BuiltinCmd::Basename
        | BuiltinCmd::Dirname => false,
    }
}

fn taint_reader_target(c: &Command, target: &str, span: Span, tainted: &mut Tainted, sx: &SlotCx) {
    let name = expr_literal_str(&c.name);
    let (input, origins) = reader_origins(name, sx);
    sx.record_input(
        c.name.source,
        InputObservationKind::Reader {
            input,
            target: target.to_string(),
            origins: origins.clone(),
        },
    );
    if name == "readline" {
        tainted.replace(target, origins);
    } else {
        tainted.insert(target.to_string());
        tainted.add_origins(target, origins);
    }
    tainted.acquire(target, span);
}

fn reader_origins(name: &str, cx: &SlotCx) -> (ReaderInput, Origins) {
    if name == "argv" {
        return (ReaderInput::Arguments, Origins::new());
    }
    match cx.pipe_reader {
        Some(origins) => (ReaderInput::Pipeline, origins.clone()),
        None => (ReaderInput::Stdin, cx.stdin.clone()),
    }
}

fn resolve_unset_replacement(c: &Command, tainted: &mut Tainted, sx: &SlotCx) {
    // SB5063 diagnoses invalid targets after this analysis.
    let Some(targets) = crate::ir::unset_targets(c) else {
        return;
    };
    for target in targets {
        if target.index.is_none() {
            sx.replace_clean(target.name, tainted);
        }
    }
}

/// The reads a command makes before it runs: its words, and the collections a
/// reader takes whole.
fn check_command_reads(
    c: &Command,
    tainted: &HashSet<String>,
    output: &OutputTaint,
    diags: &mut Vec<Diagnostic>,
) {
    check_expr_taint(&c.name, tainted, output, diags);
    for arg in c.value_args() {
        check_expr_taint(arg, tainted, output, diags);
    }
    check_collection_reader_taint(c, tainted, diags);
}

/// `read VAR` / `mapfile VAR`: mark the rightmost non-flag argument
/// as the variable being assigned, so it becomes tainted.
///
/// DD#99: `read ARRAY` reads stdin — external, so its target is tainted by
/// definition. `read SRC ARRAY` splits `SRC`, which the program already
/// holds ([`Command::is_value_split`]). The source is an ordinary read,
/// checked like every other read by the arg walk; DD#24's "no propagation"
/// then makes the result clean, exactly as `x=$y` is clean when `y` is.
/// Tainting the target regardless made a clean split unusable and pushed the
/// author toward a reflexive `attest` — laundering by habit, which is worse
/// than the taint it worked around.
fn tainted_read_target(c: &Command) -> Option<&str> {
    let name = expr_literal_str(&c.name);
    match name {
        "argv" if argv_command_is_splat(c) => return None,
        "read" if c.is_value_split() => return None,
        "read" | "readline" | "mapfile" | "argv" => {}
        _ => return None,
    }
    c.args
        .iter()
        .rev()
        .map(expr_literal_str)
        .find(|s| !s.starts_with('-') && !s.is_empty())
}

/// [`tainted_read_target`] for a reader of its input — stdin or a pipe — that
/// a DD#127 output producer can feed. `argv` reads the arguments instead.
pub(crate) fn input_read_target(c: &Command) -> Option<&str> {
    tainted_read_target(c).filter(|_| expr_literal_str(&c.name) != "argv")
}

/// The names a predicate may read while still tainted: the attested
/// variable, or the attest-all binders.
fn attest_exempt_names<'a>(form: &AttestForm<'a>) -> Vec<&'a str> {
    match form {
        AttestForm::Scalar { var } => vec![var],
        AttestForm::Indexed { binder, .. } => vec![binder],
        AttestForm::Map { key, val, .. } => vec![key, val],
    }
}

/// SB5020 (DG 2026-09-07): a predicate may read the attested name(s) — they are
/// tainted by definition, that is exactly what is being vouched for — but every
/// OTHER read must be clean.
///
/// For a `[[ ]]` predicate only a boolean escapes, so an unvouched read is
/// merely influence over the gate; for the DD#93 Part D arith form the
/// predicate's *value* is bound to the clean target, so an unchecked read would
/// launder tainted data outright. Both are rejected: a declassification should
/// not turn on data the author has not vouched for.
fn check_attest_predicate_reads(
    form: &AttestForm,
    pred: &AttestPredicate,
    span: Span,
    tainted: &HashSet<String>,
    output: &OutputTaint,
    diags: &mut Vec<Diagnostic>,
) {
    // No early return when nothing else is tainted: the predicate may still
    // read a taint SOURCE inline (`[[ $x == $(getenv Y) ]]`), which vouches
    // for nothing.
    let mut others = tainted.clone();
    for name in attest_exempt_names(form) {
        others.remove(name);
    }
    match pred {
        AttestPredicate::Test(test) => check_test_taint(test, &others, output, diags),
        AttestPredicate::ArithConvert { value, .. } => {
            check_arith_convert_reads(value, span, &others, output, diags)
        }
    }
}

/// The reads in a DD#93 Part D conversion's value. Its bare names are the
/// form's own operands — a bare string is SB4030 anywhere else, which is why
/// [`check_arith_taint`] has no arm for one — reported at the attest; and its
/// `${…}` imports are reads like any other, each at its own span. Walking
/// only the bare names let `attest s (( n = ${t:-0} + s ))` through the front
/// end with a tainted `t`, leaving it to the unlocated SSA backstop.
fn check_arith_convert_reads(
    value: &ArithExpr,
    span: Span,
    others: &HashSet<String>,
    output: &OutputTaint,
    diags: &mut Vec<Diagnostic>,
) {
    crate::ir::walk_arith_var_reads(value, &mut |name| {
        let msg = format!("tainted variable ${name} used without attest");
        push_taint_use(others, name, span, msg, diags)
    });
    check_arith_taint(value, others, output, diags);
}

/// SB5098 (DD#24): an `attest` predicate tests values; it does not run code.
///
/// DD#24 confines the predicate to string comparisons, regex matches and file
/// tests, with "no external commands". The predicate is also the one place
/// the attested name may be read while still tainted, so code run there
/// would receive the unvetted value: `[[ $x == $(/bin/echo $x) ]]` hands it
/// to an external, `[[ $x == $(f $x) ]]` to a function body free to exec it.
///
/// The rule is strict (DG 2026-10-31). A `[[ ]]` predicate holds no `$( … )`
/// of any kind — not `echo`, not a value intrinsic, not `getenv`, whose value
/// is itself tainted, and not the `${…:s/…/…/}` sugar, which DD#63 makes the
/// same `$(sub …)` call — no `$(<file)`, whose contents are tainted too, and
/// no `$(( … ))`, at any depth: an index or a `${…}` operand counts. A DD#93
/// Part D conversion is arithmetic by construction, so there the rule is that
/// its value calls nothing: no sexpr call of an intrinsic or a function (a
/// `(name)` naming neither is grouping around a read), no bare int-function
/// name, and the same rule again inside each `${…}` it imports (in practice
/// only the sugar can put code there: every other `${…}` spelling that holds
/// code is rejected by its own rule).
///
/// A shape check, so it runs under `--no-taint` too. The transform lowers a
/// predicate's operands in place and has no point at which to run a body:
/// before this rule a body, a function, an external or a statement builtin
/// there reached one of the backends' "should have been lifted" ICEs, which
/// now stand behind it, and a `getenv` or `$(<file)` comparand blessed
/// whatever the attacker supplied.
pub fn check_attest_predicate_code(program: &Program) -> Vec<Diagnostic> {
    let functions: HashSet<&str> = program.function_defs().map(|f| f.name.as_str()).collect();
    let mut found = Vec::new();
    for block in program_blocks(program) {
        crate::ir::walk_stmt_tree(block, &mut |stmt| {
            predicate_code(stmt, &functions, &mut found)
        });
    }
    found
        .into_iter()
        .map(|(span, what)| {
            Diagnostic::error_span(
                span,
                "SB5098",
                format!(
                    "attest predicate must not run code, but {what} — test the attested name \
                     with comparisons, regex matches and file tests only, and bind any other \
                     operand to a variable before the statement that taints the name"
                ),
            )
        })
        .collect()
}

/// Every piece of code a decodable `attest` statement's predicate would run,
/// each with the span of the expression that runs it.
fn predicate_code(stmt: &Statement, functions: &HashSet<&str>, found: &mut Vec<(Span, String)>) {
    let StmtKind::Command(c) = &stmt.kind else {
        return;
    };
    if expr_literal_str(&c.name) != "attest" {
        return;
    }
    let (Some((_, pred)), Some(last)) = (classify_attest(&c.args), c.args.last()) else {
        return;
    };
    match pred {
        AttestPredicate::Test(_) => {
            walk_expr_tree(last, &mut |e| predicate_node(e, functions, found))
        }
        AttestPredicate::ArithConvert { value, .. } => {
            convert_code(value, last.span, functions, found)
        }
    }
}

/// One node of a `[[ ]]` predicate. `walk_expr_tree` supplies the descent,
/// so a banned node nested inside another is reported at its own span too.
///
/// **Total over `ExprKind` on purpose — do not add a wildcard.**
fn predicate_node(e: &Expr, functions: &HashSet<&str>, found: &mut Vec<(Span, String)>) {
    let what = match &e.kind {
        ExprKind::CommandSubstitution(capture) => {
            capture_in_predicate(capture.producer(), functions)
        }
        ExprKind::SlurpFile(_) => "`$(<…)` reads a file".to_string(),
        ExprKind::Arithmetic(_) => "`$(( … ))` evaluates arithmetic".to_string(),
        ExprKind::Literal(_)
        | ExprKind::SingleQuoted(_)
        | ExprKind::SimpleExpansion(_)
        | ExprKind::DoubleQuoted(_)
        | ExprKind::Concat(_)
        | ExprKind::Array(_)
        | ExprKind::AssocArray(_)
        | ExprKind::ParameterExpansion(_)
        | ExprKind::Test(_)
        | ExprKind::Subscript { .. } => return,
    };
    found.push((e.span, what));
}

/// What a `$( … )` in a predicate would run.
fn capture_in_predicate(producer: &Producer, functions: &HashSet<&str>) -> String {
    const NOT_PLAIN: &str = "`$( … )` runs something other than one plain command";
    // The head beneath any `-` and redirect: `$(f 2>e)` still calls `f`.
    let head = match &producer.statement().stage_body().kind {
        StmtKind::Command(c) => Some(expr_literal_str(&c.name)),
        _ => None,
    };
    if matches!(producer.statement().kind, StmtKind::Suppressed(_))
        && !matches!(head, Some("sub" | "gsub"))
    {
        return "`$(- …)` is a suppressed capture".to_string();
    }
    let Some(head) = head else {
        return NOT_PLAIN.to_string();
    };
    if functions.contains(head) {
        return format!("`$({head} …)` calls function `{head}`");
    }
    format!("`$({head} …)` runs `{head}`{}", sub_sugar_note(head))
}

/// DD#63: the `s///` sugar desugars to a `sub` / `gsub` call and leaves no
/// mark, so name both spellings rather than only the one the user may not
/// have written.
fn sub_sugar_note(head: &str) -> &'static str {
    match head {
        "sub" => " (a `${…:s/…/…/}` expansion is that call)",
        "gsub" => " (a `${…:s/…/…/g}` expansion is that call)",
        _ => "",
    }
}

/// The calls in a DD#93 Part D conversion's value, reported at the
/// predicate, and the code in each `${…}` it imports, at its own span. A
/// sexpr's operands are not walked: those of `(len …)` / `(strlen …)` are
/// command words, not calls, and the sexpr is reported already.
fn convert_code(
    value: &ArithExpr,
    span: Span,
    functions: &HashSet<&str>,
    found: &mut Vec<(Span, String)>,
) {
    crate::ir::walk_arith_nodes_pruned(value, &mut |node| {
        let Some((what, descend)) = arith_call(node, functions) else {
            return true;
        };
        found.push((span, what));
        descend
    });
    crate::ir::walk_arith_expansion_roots(value, &mut |root| {
        walk_expr_tree(root, &mut |e| predicate_node(e, functions, found))
    });
}

/// The call one node of a Part D value makes, if any, and whether
/// [`convert_code`]'s walk descends past it.
fn arith_call(node: &ArithExpr, functions: &HashSet<&str>) -> Option<(String, bool)> {
    let (name, descend) = match node {
        // DD#58: the parser makes every `(name)` a sexpr. One that names
        // neither an intrinsic nor a function is grouping around a read
        // (`resolve_nullary_sexpr`, `ReadSink::is_sexpr_callee`), and one with
        // arguments that names neither is SB5011's.
        ArithExpr {
            kind: ArithExprKind::FuncCall { name, .. },
            ..
        } if crate::resolve::is_intrinsic(name) || functions.contains(name.as_str()) => {
            (name, false)
        }
        ArithExpr {
            kind: ArithExprKind::Var(name),
            ..
        } if functions.contains(name.as_str()) => (name, true),
        _ => return None,
    };
    let what = if functions.contains(name.as_str()) {
        format!("its arithmetic calls function `{name}`")
    } else {
        format!("its arithmetic calls `{name}`")
    };
    Some((what, descend))
}

/// DD#121 R1: an `attest` must immediately follow the statement that tainted
/// its subject.
///
/// Attesting a name that is already clean stays harmless — that is a no-op, not
/// a bypass. The gate fires only when the subject is tainted *and* the taint
/// came from somewhere other than the statement directly above.
fn check_adjacency(
    names: &[&str],
    span: Span,
    tainted: &HashSet<String>,
    just: &JustTainted,
    diags: &mut Vec<Diagnostic>,
) {
    for n in names {
        if tainted.contains(*n) && !just.contains(*n) {
            diags.push(Diagnostic::error_span(
                span,
                "SB5088",
                format!(
                    "attest of '{n}' is not adjacent to the operation that tainted it. \
                     Move it to immediately after the statement that taints '{n}', or read \
                     the value with ${{{n}:!}} to take it on trust"
                ),
            ));
        }
    }
}

/// `attest` taint handling for all three forms (DD#24 scalar, DD#61
/// indexed array and map). Removes taint from the attested entity if the
/// predicate validates the required name(s); otherwise emits SB5020.
///
/// - Scalar `attest v [[…]]`: predicate must reference `$v` (on the LHS).
/// - Indexed `attest x in a [[…]]`: predicate must reference the binder
///   `$x`; clears taint on `a`.
/// - Map `attest k v in m [[…]]`: predicate must reference BOTH binders
///   `$k` and `$v` (a key escaping unvalidated would be unsound); clears
///   taint on `m`.
fn taint_attest(
    c: &Command,
    span: Span,
    tainted: &mut Tainted,
    just: &JustTainted,
    sx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    let Some((form, pred)) = classify_attest(&c.args) else {
        return;
    };
    check_adjacency(&attest_clear_names(c), span, tainted, just, diags);
    record_signal_pairs(c, span, just, sx);
    check_attest_ownership(&form, span, tainted, sx, diags);
    // The attested name(s) are tainted by definition — vouching for them is the
    // point — but any OTHER tainted read in the predicate is rejected.
    check_attest_predicate_reads(&form, &pred, span, tainted, sx.output, diags);
    // DD#93 Part D: the conversion IS the predicate. It validates the source by
    // construction (it can only succeed on a valid, representable i64), so
    // there is no reference check to make — and it declassifies BOTH the
    // source string and the int it binds.
    if let (AttestForm::Scalar { var }, AttestPredicate::ArithConvert { target, .. }) =
        (&form, &pred)
    {
        tainted.remove(var);
        tainted.remove(target);
        return;
    }
    let AttestPredicate::Test(test) = pred else {
        return;
    };
    // Each form reduces to: the binder name(s) the predicate must validate,
    // the name whose taint clears on success, and the diagnostic otherwise.
    let (binders, clear, msg) = attest_validation(form);
    // DD#98: a `_` binder is discarded, so there is nothing to validate about
    // it — that is the whole point of writing `_` instead of a name.
    if binders
        .iter()
        .all(|b| crate::ir::is_discard_binder(b) || test_references_var(test, b))
    {
        tainted.remove(clear);
    } else {
        diags.push(Diagnostic::error_span(span, "SB5020", msg));
    }
}

fn record_signal_pairs(c: &Command, span: Span, just: &JustTainted, sx: &SlotCx) {
    if sx.probing {
        return;
    }
    let mut pairs = sx.signal_pairs.borrow_mut();
    for name in attest_clear_names(c) {
        pairs.extend(
            just.sites
                .get(name)
                .into_iter()
                .flatten()
                .map(|source| (*source, span)),
        );
    }
}

fn attest_validation(form: AttestForm<'_>) -> (Vec<&str>, &str, String) {
    match form {
        AttestForm::Scalar { var } => (
            vec![var],
            var,
            format!("attest condition must validate ${var} — condition doesn't reference the variable"),
        ),
        AttestForm::Indexed { binder, array } => (
            vec![binder],
            array,
            format!("attest-all condition must validate each element ${binder} on the left of the test"),
        ),
        AttestForm::Map { key, val, map } => (
            vec![key, val],
            map,
            format!("map attest-all must validate both the key ${key} and value ${val} on the left of a test"),
        ),
    }
}

fn check_attest_ownership(
    form: &AttestForm,
    span: Span,
    tainted: &Tainted,
    cx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    let subject = match form {
        AttestForm::Scalar { var } => var,
        AttestForm::Indexed { array, .. } => array,
        AttestForm::Map { map, .. } => map,
    };
    let location = if cx.fname.is_empty() {
        "here".to_string()
    } else {
        format!("in `{}`", cx.fname)
    };
    let site = Diagnostic::error_span(
        span,
        "SB5100",
        format!("attest of '{subject}' {location} is outside its shared output producer"),
    );
    report_output_ownership(&tainted.origins(subject), &site, cx, diags);
}

fn report_output_ownership(
    origins: &Origins,
    site: &Diagnostic,
    cx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    for origin in origins {
        match origin {
            TaintOrigin::Shared(name) => {
                let sites: Vec<_> = cx
                    .shared_output_sites(name)
                    .expect("an owned output path names a function whose output it owns")
                    .iter()
                    .map(Site::to_string)
                    .collect();
                let mut diag = site.clone();
                diag.message = format!(
                    "{}: `{name}` is shared (its output reaches the acquisitions \
                     at {}). Capture and attest inside `{name}`, then export \
                     through a compiler-owned buffer (DD#127). Kernel reads \
                     remain tainted; use `:!` at the use site to take the \
                     result on trust",
                    site.message,
                    sites.join(", ")
                );
                diags.push(diag);
            }
            TaintOrigin::Incoming
            | TaintOrigin::Stdin
            | TaintOrigin::Abandoned(_)
            | TaintOrigin::Unrefreshed => {
                cx.body.defer_ownership(origin, site);
            }
        }
    }
}

fn source_origins(expr: &Expr, cx: &SlotCx) -> Origins {
    let mut origins = Origins::new();
    crate::ir::walk_expr_tree(expr, &mut |node| {
        let ExprKind::CommandSubstitution(capture) = &node.kind else {
            return;
        };
        let producer = capture.producer();
        if cx.output.capture(node.source, producer) {
            origins.extend(output_origins(
                std::slice::from_ref(producer.statement()),
                node.source,
                OutputQuerySite::Capture,
                cx,
            ));
        }
    });
    origins
}

fn output_origins(
    body: &[Statement],
    source: NodeSource,
    site: OutputQuerySite,
    cx: &SlotCx,
) -> Origins {
    let paths = cx.output.paths(body, &|name| {
        cx.summaries.get(name).map(|summary| summary.stdout.clone())
    });
    let mut origins: Origins = paths
        .owners
        .iter()
        .cloned()
        .map(TaintOrigin::Shared)
        .collect();
    if paths.stdin {
        origins.extend(cx.stdin.iter().cloned());
    }
    cx.record_input(
        source,
        InputObservationKind::Output {
            site,
            paths,
            stdin: cx.stdin.clone(),
            origins: origins.clone(),
        },
    );
    origins
}

/// Check if an expression is a taint source.
///
/// Recurses into string concatenation, double-quoted parts, and array /
/// map literals so an embedded `$(getenv …)` / `$(argv …)` / external
/// command substitution is detected wherever it appears (DD#61).
///
/// **Total over `ExprKind` on purpose — do not add a wildcard.** This is read
/// as a *pair* with [`expr_uses_tainted`]: `reject_tainted_into_array` asks
/// `is_taint_source(e) || expr_uses_tainted(e, tainted)`, so between them the
/// two must cover the whole tree. They did not. `expr_uses_tainted` was made
/// total after three leaks; this one kept its `_ => false`, and wherever the
/// twin descended and this did not, a *source* was invisible to both — this
/// never arrived, and the twin arrives asking a different question (its
/// `CommandSubstitution` arm deliberately answers `false`).
///
/// ```text
/// str x=""
/// array a=(q)
/// a[0]=${x:-$(</etc/passwd)}      # compiled clean — no SB5021, no backstop
/// echo "${a[0]}"                  # …and printed the file
/// ```
///
/// A tainted *variable* in that identical position (`${x:-$t}`) was SB5021
/// throughout, which is what made this a hole rather than a policy.
fn is_taint_source(expr: &Expr, output: &OutputTaint) -> bool {
    match &expr.kind {
        ExprKind::CommandSubstitution(capture) => output.capture(expr.source, capture.producer()),
        ExprKind::DoubleQuoted(parts) | ExprKind::Concat(parts) | ExprKind::Array(parts) => {
            parts.iter().any(|part| is_taint_source(part, output))
        }
        ExprKind::AssocArray(pairs) => pairs.iter().any(|(_, v)| is_taint_source(v, output)),
        // `$(<file)` — file contents are external input. This is the IR-level
        // twin of the `ssa_taint.rs` rule; it earns the SPANNED SB5020 at the
        // use site. Without it the value is still caught (the SSA backstop
        // fires) but only as an unspanned "SSA taint backstop" message, which
        // is a worse diagnostic for the same program.
        ExprKind::SlurpFile(_) => output.file_read(expr.source),
        // A source in the index or default remains a source here. Like
        // `pexp_uses_tainted`, this is used by `reject_tainted_into_array`;
        // both must visit the same children without extending the override flag.
        ExprKind::ParameterExpansion(pe) => {
            // `!` (DD#91) forces the read of `pe.name`'s stored value, not
            // a *source* materialised in the index or default: in
            // `${x:!-$(getenv HOME)}` nobody asked to bypass the getenv. So
            // `taint_off` is deliberately not consulted here.
            pe.index
                .as_deref()
                .is_some_and(|e| is_taint_source(e, output))
                || pe
                    .operand
                    .as_deref()
                    .is_some_and(|e| is_taint_source(e, output))
        }
        // `$(( … ))` reaches its word operands, like
        // [`arith_uses_tainted`]. No source can reach one today (a bare
        // `$(( $(getenv X) ))` is SB4020 at parse), but see the note above
        // about wildcards staying harmless.
        ExprKind::Arithmetic(a) => arith_is_taint_source(a, output),
        // A subscript's *index* is a read position, not part of the value that
        // flows in: `z=${b[$(getenv N)]}` stores `b`'s element, never the env
        // var. Answering `true` would taint `z` with data it does not receive.
        // The index read is `check_expr_taint`'s question (SB5020).
        ExprKind::Subscript { .. } => false,
        // `[[ … ]]` yields a status, never external data. Not reachable in a
        // value position today (SB4014 at parse); spelled out for totality.
        ExprKind::Test(_) => false,
        // Whether a *variable* holds tainted data is `expr_uses_tainted`'s
        // question, not this one; text is text.
        ExprKind::SimpleExpansion(_) | ExprKind::Literal(_) | ExprKind::SingleQuoted(_) => false,
    }
}

/// `$(( … ))` reaches its word operands; the source-side
/// twin of [`arith_uses_tainted`].
fn arith_is_taint_source(arith: &ArithExpr, output: &OutputTaint) -> bool {
    let mut found = false;
    walk_arith_taint_operands(arith, &mut |e| {
        found = found || is_taint_source(e, output);
    });
    found
}

/// A command substitution that yields a tainted **scalar** used directly
/// at a read site (command argument, quoted interpolation) is rejected by
/// the use-site taint check — DD#24 admits only assignment-from-source or
/// a `attest` predicate. This covers `$(getenv …)`, `$(arg N)`, and
/// external `$(/abs …)`. `$(argv …)` is deliberately excluded: it is an
/// array splat governed by the splat-context check (SB5025), not a scalar.
fn cmdsub_is_scalar_taint_source(expr: &Expr, capture: &Capture, output: &OutputTaint) -> bool {
    let producer = capture.producer();
    // A splat-spelled `argv` is an array splat (SB5025 elsewhere), not a
    // scalar source — don't double-diagnose it.
    if is_argv_splat_stmt(producer.statement()) {
        return false;
    }
    output.capture(expr.source, producer)
}

/// The `${…}` arm of [`expr_uses_tainted`], split out to keep that dispatcher
/// under the complexity gate.
fn pexp_uses_tainted(pe: &ParameterExpansion, tainted: &HashSet<String>) -> bool {
    // DD#91: the `!` modifier is a per-read taint override — the forced read
    // does NOT propagate source taint. It is a flag, not an operator, so
    // it applies to every combination (`:!`, `:!~`, `:!-W`, `:!?M`) without
    // enumerating them.
    // DD#78: a `:-` default is part of the expansion's value, so a tainted read
    // inside it taints the result too (correct propagation — without this,
    // `z=${x:-$tainted}` left `z` clean).
    //
    // `taint_off` scopes to the stored value only, not the index or operand
    // walks: each nested expansion carries its own flag, which is what
    // makes `${x:!-${y:!}}` the spelling that forces both reads.
    (!pe.taint_off && tainted.contains(pe.name.as_str()))
        || pe
            .index
            .as_deref()
            .is_some_and(|i| expr_uses_tainted(i, tainted))
        || pe
            .operand
            .as_deref()
            .is_some_and(|o| expr_uses_tainted(o, tainted))
}

/// Check if an expression uses any tainted variable.
///
/// **Total over `ExprKind` on purpose — do not add a wildcard.** This is the
/// predicate behind SB5021, and it had a `_ => false` that swallowed
/// `ExprKind::Arithmetic`. The consequence was a working taint oracle:
///
/// ```text
/// str h=$(getenv SECRET)
/// array z=($(( ${h:-0} )))            # compiled clean — no SB5021, no SB5020
/// if [[ ${z[0]} == 4242 ]] { … }      # …and read the secret back out
/// ```
///
/// `z` was never entered into the tainted set, so every later check saw a
/// clean array. `echo "${z[0]}"` was caught by the SSA backstop (a bare
/// message, no code, no span); a `[[ ]]` operand is not a command argument,
/// so that route ran. A genuinely tainted array — `read arr` — is SB5020 in
/// the same position, which is what made this a hole rather than a policy.
///
/// This is the *same enum variant* journal 400 fixed in `check_expr_taint`.
/// Making one walker total does nothing for its siblings, which is the whole
/// argument for spelling every variant out here rather than trusting a
/// wildcard to stay harmless.
fn expr_uses_tainted(expr: &Expr, tainted: &HashSet<String>) -> bool {
    match &expr.kind {
        ExprKind::SimpleExpansion(var) => tainted.contains(var.as_str()),
        ExprKind::ParameterExpansion(pe) => pexp_uses_tainted(pe, tainted),
        ExprKind::Subscript { name, index } => {
            tainted.contains(name.as_str()) || expr_uses_tainted(index, tainted)
        }
        ExprKind::DoubleQuoted(parts) | ExprKind::Concat(parts) | ExprKind::Array(parts) => {
            parts.iter().any(|p| expr_uses_tainted(p, tainted))
        }
        ExprKind::AssocArray(pairs) => pairs.iter().any(|(_, v)| expr_uses_tainted(v, tainted)),
        // A disposition *converts*; it does not declassify (DD#24 §Quarantine,
        // DD#93 Part D). `$(( ${h:-0} ))` reads `h`.
        ExprKind::Arithmetic(a) => arith_uses_tainted(a, tainted),
        // The *filename* is a read. The slurped contents are handled by
        // `is_taint_source`, which the sole caller checks first.
        ExprKind::SlurpFile(f) => expr_uses_tainted(f, tainted),
        ExprKind::Test(_) => unreachable!("{TEST_IS_STATEMENT_ONLY}"),
        // No reads by construction — text is text.
        ExprKind::Literal(_) | ExprKind::SingleQuoted(_) => false,
        // Deliberately not descended: a read inside a `$( )` is a *use site*
        // (SB5020), not a value flowing into a collection (SB5021), and it is
        // checked where the body is walked (`taint_cmdsub_bodies`); the caller
        // runs `check_value_index_reads` for an element's indexes. Answering
        // `true` here would report the wrong diagnostic.
        ExprKind::CommandSubstitution(_) => false,
    }
}

/// `$(( … ))` reaches its word reads; mirrors
/// [`check_arith_taint`], which is the diagnostic-emitting twin of this.
fn arith_uses_tainted(arith: &ArithExpr, tainted: &HashSet<String>) -> bool {
    let mut found = false;
    walk_arith_taint_operands(arith, &mut |e| {
        found = found || expr_uses_tainted(e, tainted);
    });
    found
}

/// `ExprKind::Test` is built only by `parse_test_command` and `parse_attest`,
/// both of which yield a *statement*. It can therefore never occupy any
/// position this predicate is asked about: a collection element
/// (`array a=( [[ -n $t ]] )` is SB4014 at parse), a disposition operand
/// (`${h:-[[ -n x ]]}` is literal text, DD#90 rule 5), a quoted/concat part,
/// a subscript index, a slurp filename, or an arithmetic expansion root.
///
/// Unreachable *by construction*, so it ICEs rather than answering silently —
/// opening a route needs a language change, which cannot happen without
/// someone editing the parser and seeing this fire in their own sweep.
/// [`check_test_taint`] is the hot, diagnostic-emitting twin, reached from
/// [`check_expr_taint`] on the `[[ … ]]` statement itself; it stays.
const TEST_IS_STATEMENT_ONLY: &str = "ICE: an ExprKind::Test reached expr_uses_tainted — \
     `[[ … ]]` became an expression without extending the SB5021 predicate";

/// Check an expression for tainted variable use, emitting diagnostics.
/// Check one expression for reads of tainted variables (DD#24).
///
/// **Total over `ExprKind` on purpose — do not add a wildcard.** This match had a `_ => {}` and it
/// leaked three times: `[[ … ]]` operands, `$(<file)`, and `$(( … ))` — each
/// a silent escape rather than a compile error, and the last one a taint
/// bypass that shipped. A new variant must now be classified here explicitly,
/// even if the classification is "no reads". Do not reintroduce the wildcard.
fn check_expr_taint(
    expr: &Expr,
    tainted: &HashSet<String>,
    output: &OutputTaint,
    diags: &mut Vec<Diagnostic>,
) {
    match &expr.kind {
        ExprKind::SimpleExpansion(var) => push_taint_use(
            tainted,
            var,
            expr.span,
            format!("tainted variable ${} used without attest", var),
            diags,
        ),
        ExprKind::ParameterExpansion(pe) => {
            check_param_expansion_taint(pe, expr.span, tainted, output, diags)
        }
        // DD#24: `arr[$x]` is a use-site of `x` as well as of `arr`.
        ExprKind::Subscript { name, index } => {
            push_taint_use(
                tainted,
                name,
                expr.span,
                format!("tainted array ${{{}[...]}} used without attest", name),
                diags,
            );
            check_expr_taint(index, tainted, output, diags);
        }
        ExprKind::DoubleQuoted(parts) | ExprKind::Concat(parts) => {
            check_parts_taint(parts, tainted, output, diags)
        }
        // DD#24: a bare scalar source ($(getenv …)/$(arg N)) used directly at
        // a read site is a use of external data without attest — rejected.
        // The reads *inside* the substitution (`$(join a ,)` where `a` is
        // tainted) are checked where its body is walked, by the same transfer
        // functions as any statement (`taint_cmdsub_bodies`).
        ExprKind::CommandSubstitution(capture) => {
            check_bare_cmdsub_taint(expr, capture, output, diags)
        }
        // `[[ … ]]` test operands are read positions — a tainted variable or a
        // tainted read inside a `$( )` operand is a use without attest. These
        // were previously unchecked (the arm was missing).
        ExprKind::Test(t) => check_test_taint(t, tainted, output, diags),
        // `$(<file)` at a read site is a bare use of external data, exactly
        // like `$(getenv X)`. It was covered for free while the form desugared
        // to `$(cat file)` (an external capture); lowering it to a direct read
        // left that path, and the `_` fall-through below made
        // `[[ $(<f) = x ]]` silently LEGAL. Reinstated explicitly.
        ExprKind::SlurpFile(_) => diags.push(Diagnostic::error_span(
            expr.span,
            "SB5020",
            "tainted file contents `$(<…)` used without attest — assign it \
             to a variable and attest before use"
                .to_string(),
        )),
        // DD#24 §Quarantine names `${x:op}` "in any expression" as a read, and
        // `$(( … ))` is an expression. Without this arm a tainted variable was
        // laundered outright: `echo "$(( ${x:-0} ))"` compiled clean — no
        // SB5020, and no SSA backstop either, because the lone-leaf value never
        // became a tainted int. A disposition *converts*; it does not
        // declassify. DD#93 Part D is the form that does both, and it is
        // spelled `attest s (( n = s ))` precisely so the declassification
        // stays greppable. The same DD's addendum already rejects this exact
        // laundering *inside* an attest predicate ("z would be laundered into
        // clean y", SB5020) — it cannot be legal outside one.
        ExprKind::Arithmetic(a) => check_arith_taint(a, tainted, output, diags),
        // Nothing to check, for two different reasons. `Literal`/`SingleQuoted`
        // have no expansion at all — text is text. `Array`/`AssocArray` *are*
        // read positions, but a tainted element is rejected at the
        // *assignment* by `reject_tainted_into_array` (SB5021), which names the
        // collection and is the better diagnostic; recursing here would
        // double-report. An `${…}` subscript *index* still arrives through the
        // `Subscript` arm above. Grouped rather than split one-per-variant only
        // to keep the arm count under the complexity gate — the guard is the
        // absence of a wildcard, not the number of arms.
        ExprKind::Literal(_)
        | ExprKind::SingleQuoted(_)
        | ExprKind::Array(_)
        | ExprKind::AssocArray(_) => {}
    }
}

/// [`check_expr_taint`] on each part of a quoted or concatenated word. Its own
/// function so that the dispatcher above has no nesting.
fn check_parts_taint(
    parts: &[Expr],
    tainted: &HashSet<String>,
    output: &OutputTaint,
    diags: &mut Vec<Diagnostic>,
) {
    for p in parts {
        check_expr_taint(p, tainted, output, diags);
    }
}

/// Visit embedded expressions and scalar intrinsic word operands once each.
/// DD#102's `(strlen $s)` reads a string without a disposition; `(strlen s)`
/// is literal text. Reuse lowering's reconstruction rather than classifying
/// those operands again. `len` retains its separate cardinality exemption.
///
/// Outside word operands, a bare string is SB4030 (DD#77) and an int cannot
/// acquire taint: its source construction or ordinary read is rejected first.
fn walk_arith_taint_operands(arith: &ArithExpr, f: &mut impl FnMut(&Expr)) {
    crate::ir::walk_arith_nodes_pruned(arith, &mut |node| {
        if let ArithExprKind::Expansion(expr) = &node.kind {
            f(expr);
            return false;
        }
        let ArithExprKind::FuncCall { name, args } = &node.kind else {
            return true;
        };
        if !is_scalar_operand_intrinsic(name) {
            return true;
        }
        visit_intrinsic_taint_operands(args, f);
        false
    });
}

fn visit_intrinsic_taint_operands(args: &[ArithExpr], f: &mut impl FnMut(&Expr)) {
    for arg in args {
        // SB4045 rejects operands that cannot be reconstructed.
        let Some(kind) = crate::transform::expr_handlers::intrinsic_operand_kind(arg) else {
            continue;
        };
        f(&Expr {
            kind,
            span: arg.span,
            source: arg.source,
        });
    }
}

/// DD#24: reads inside `$(( … ))` / `(( … ))` are use-sites like any other.
fn check_arith_taint(
    arith: &ArithExpr,
    tainted: &HashSet<String>,
    output: &OutputTaint,
    diags: &mut Vec<Diagnostic>,
) {
    walk_arith_taint_operands(arith, &mut |e| check_expr_taint(e, tainted, output, diags));
}

/// Taint-check the operands of a `[[ … ]]` test — each is a read position.
///
/// Mirrors [`check_arith_taint`] exactly: the shared walker visits each
/// operand *root* and `check_expr_taint` does its own descent, so nothing is
/// reported twice. Do not reach for `ir::walk_test_exprs` here — that one
/// visits every node of every operand, which would double-report.
fn check_test_taint(
    t: &TestExpr,
    tainted: &HashSet<String>,
    output: &OutputTaint,
    diags: &mut Vec<Diagnostic>,
) {
    crate::ir::walk_test_operands(t, &mut |e| check_expr_taint(e, tainted, output, diags));
}

fn push_taint_use(
    tainted: &HashSet<String>,
    name: &str,
    span: Span,
    msg: String,
    diags: &mut Vec<Diagnostic>,
) {
    if tainted.contains(name) {
        diags.push(Diagnostic::error_span(span, "SB5020", msg));
    }
}

/// Taint-check a parameter expansion: the var itself, plus (DD#78) a `:-`
/// default's operand, which is a read position — a tainted read there is a use
/// without attest, like `echo $tainted`.
///
/// **No operator's operand is walked**, because none of them can be tainted:
/// every parameter-expansion operand is now a literal. The disposition
/// defaults (`:-`, `:?`) became literals on 2026-09-30 (SB4070); the pattern
/// operators always were (DD#65).
///
/// That is a property of the *parse*, not an assumption, and it is the whole
/// reason this function is short. It has been wrong once: `${var:?MESSAGE}`
/// briefly interpolated, and the missing arm turned a wrong-but-safe SB5050
/// into a live taint escape — an abort message goes to stderr, so the value
/// left the program. If any operand is ever made to interpolate again, this
/// gate must grow an arm for it **in the same commit**. See
/// `parse_disposition_literal` for why they are literal.
fn check_param_expansion_taint(
    pe: &ParameterExpansion,
    span: Span,
    tainted: &HashSet<String>,
    output: &OutputTaint,
    diags: &mut Vec<Diagnostic>,
) {
    // DD#91: the `!` modifier forces the subject read past its taint guard,
    // without validating the data or clearing the binding's taint.
    // Keyed on the flag, so every combination is covered.
    if !pe.taint_off {
        push_taint_use(
            tainted,
            &pe.name,
            span,
            format!("tainted variable ${{{} ...}} used without attest", pe.name),
            diags,
        );
    }
    if let Some(index) = pe.index.as_deref() {
        check_expr_taint(index, tainted, output, diags);
    }
}

/// Check the read positions inside a value-position expression bound for a
/// collection (array element, subscript value) — the subscript indexes, where
/// even a bare source is a read (SB5020). Descends the concat/quote/array
/// structure to reach a nested index. A `$( )` value is the sanctioned
/// assignment-from-source, and the reads in its body are checked where the body
/// is walked ([`taint_cmdsub_bodies`]).
fn check_value_index_reads(
    expr: &Expr,
    tainted: &HashSet<String>,
    output: &OutputTaint,
    diags: &mut Vec<Diagnostic>,
) {
    match &expr.kind {
        ExprKind::DoubleQuoted(parts) | ExprKind::Concat(parts) | ExprKind::Array(parts) => {
            parts_value_index_reads(parts.iter(), tainted, output, diags)
        }
        ExprKind::AssocArray(pairs) => {
            parts_value_index_reads(pairs.iter().map(|(_, v)| v), tainted, output, diags)
        }
        // A subscript *index* is a read position sitting inside a value
        // position, so it gets the read walker: `a[0]=${b[$(getenv N)]}`
        // stores `b`'s element, but it reads the env var to choose which.
        // `reject_scalar_rhs_read` makes the same call for the scalar form.
        ExprKind::Subscript { index, .. } => check_expr_taint(index, tainted, output, diags),
        // `${x:-…}` — the default is a value position (DD#78), the index is a
        // read position, and `!` overrides neither of the *inner* reads.
        ExprKind::ParameterExpansion(pe) => pexp_value_index_reads(pe, tainted, output, diags),
        // `$(( … ))` reaches its word operands.
        ExprKind::Arithmetic(a) => arith_value_index_reads(a, tainted, output, diags),
        // Nothing to descend: a bare variable read is `expr_uses_tainted`'s
        // question, a `$( )` body is walked as statements, `$(<f)` has no
        // index, `[[ … ]]` cannot appear in a value position (SB4014 at parse),
        // and text is text. Spelled out rather than left to a wildcard — this
        // walker is read as one of the three that must jointly cover a value
        // expression, and the other two both leaked through exactly such a
        // wildcard.
        ExprKind::SimpleExpansion(_)
        | ExprKind::CommandSubstitution(_)
        | ExprKind::SlurpFile(_)
        | ExprKind::Test(_)
        | ExprKind::Literal(_)
        | ExprKind::SingleQuoted(_) => {}
    }
}

/// [`check_value_index_reads`] over each part of a word or each element or
/// value of a collection literal.
fn parts_value_index_reads<'a>(
    parts: impl Iterator<Item = &'a Expr>,
    tainted: &HashSet<String>,
    output: &OutputTaint,
    diags: &mut Vec<Diagnostic>,
) {
    for p in parts {
        check_value_index_reads(p, tainted, output, diags);
    }
}

/// The `${…}` arm of [`check_value_index_reads`], split out to keep that
/// dispatcher under the complexity gate — as [`pexp_uses_tainted`] is for
/// [`expr_uses_tainted`].
fn pexp_value_index_reads(
    pe: &ParameterExpansion,
    tainted: &HashSet<String>,
    output: &OutputTaint,
    diags: &mut Vec<Diagnostic>,
) {
    if let Some(idx) = pe.index.as_deref() {
        check_expr_taint(idx, tainted, output, diags);
    }
    if let Some(operand) = pe.operand.as_deref() {
        check_value_index_reads(operand, tainted, output, diags);
    }
}

/// The `$(( … ))` arm of [`check_value_index_reads`]; the read-checking
/// sibling of [`arith_uses_tainted`] and [`arith_is_taint_source`].
fn arith_value_index_reads(
    arith: &ArithExpr,
    tainted: &HashSet<String>,
    output: &OutputTaint,
    diags: &mut Vec<Diagnostic>,
) {
    walk_arith_taint_operands(arith, &mut |e| {
        check_value_index_reads(e, tainted, output, diags);
    });
}

/// A collection reader that exposes tainted *element data* via a bare
/// argument literal: `join a` (the joined element values). Per DD#24 that is a
/// read of tainted elements — if the array is tainted (e.g. an `argv` snapshot
/// without attest-all) this is a use without attest (SB5020). The name is a
/// bare literal, so the generic `check_expr_taint` path (which only flags
/// variable-expansion reads like `@a`/`${a[i]}`) doesn't catch it. `len` is
/// exempt — it exposes only cardinality, not element data.
///
/// **`keys` is deliberately absent.** It had an arm here, and that arm was
/// wrong in every program that could reach it. DD#93 closed every route to a
/// tainted map at *construction* ("there is no program in which the 2-binder
/// form clears taint"), so no map reaching `keys` is ever tainted. What the
/// arm actually caught was a tainted **array** — where `keys` is already a
/// DD#75 §3 type error — and it reported "keys of tainted map 'a'", calling an
/// indexed array a map, preempting the correct SB4030, and advising an
/// `attest k v in a` that is itself rejected. It also masked the SB4030 for a
/// bulk fill into a map, because this pass runs before `type_check`.
fn check_collection_reader_taint(
    c: &Command,
    tainted: &HashSet<String>,
    diags: &mut Vec<Diagnostic>,
) {
    let ExprKind::Literal(cmd) = &c.name.kind else {
        return;
    };
    if !matches!(cmd.as_str(), "join" | "slice") {
        return;
    }
    let Some(arg) = c.args.first() else {
        return;
    };
    let ExprKind::Literal(name) = &arg.kind else {
        return;
    };
    let msg = format!(
        "{cmd} of tainted collection '{name}' without attest — attest-all \
         it first: `attest … in {name} [[ … ]]`"
    );
    push_taint_use(tainted, name, arg.span, msg, diags);
}

fn check_bare_cmdsub_taint(
    expr: &Expr,
    capture: &Capture,
    output: &OutputTaint,
    diags: &mut Vec<Diagnostic>,
) {
    if cmdsub_is_scalar_taint_source(expr, capture, output) {
        diags.push(Diagnostic::error_span(
            expr.span,
            "SB5020",
            "tainted command substitution used without attest — assign it \
             to a variable and attest before use"
                .to_string(),
        ));
    }
}

// ── SB5031: reject a scalar read of a name introduced nowhere (typo) ──
//
// DD#62 Model B (DG 2026-07-08): scalar zero values are meaningful
// (untyped → "", int → 0), so a KNOWN-but-maybe-unset read yields the zero
// value and is allowed. The only rejection is the typo: a scalar read whose
// name is introduced nowhere in scope. This is a single-pass scope-
// membership check (a "may"/union analysis), NOT definite-assignment
// dataflow — no branch intersection, no zero-trip-loop modeling.

/// Names introduced in a scope: assignment LHS, int/array/map/const
/// declaration names, `for` loop variables, and read/mapfile targets.
/// Descends structural bodies (same scope), not functions or captures.
pub(crate) fn collect_scope_names(stmts: &[Statement], set: &mut HashSet<String>) {
    walk_scope_region(stmts, &mut |stmt| insert_stmt_scope_names(stmt, set));
}

/// Visit every statement of one scope's region: `stmts` and the bodies their
/// own syntax names (sash has no block scope), but not a function body, which
/// is a scope of its own (DD#86). A capture is no scope (DD#139), but its
/// producer binds no name in a valid program (SB5113, and SB4045 for a fill),
/// so the region does not reach into one either.
fn walk_scope_region<'a>(stmts: &'a [Statement], f: &mut impl FnMut(&'a Statement)) {
    for stmt in stmts {
        f(stmt);
        for body in region_bodies(stmt) {
            walk_scope_region(body, f);
        }
    }
}

/// The bodies that continue `stmt`'s scope region: its structural bodies,
/// unless it is a function definition, whose body is a scope of its own.
fn region_bodies(stmt: &Statement) -> Vec<&[Statement]> {
    if matches!(stmt.kind, StmtKind::Function(_)) {
        return Vec::new();
    }
    stmt.structural_bodies()
}

/// The names one statement introduces in its own right; its bodies are
/// [`walk_scope_region`]'s to visit.
///
/// Total over `StmtKind`; do not add a wildcard.
fn insert_stmt_scope_names(stmt: &Statement, set: &mut HashSet<String>) {
    match &stmt.kind {
        StmtKind::Assignment(a) => {
            set.insert(a.name.clone());
        }
        StmtKind::Declaration(d) => insert_decl_names(d, set),
        StmtKind::For(f) => {
            set.insert(f.variable.clone());
        }
        StmtKind::Command(c) => command_bound_names(c, set),
        StmtKind::Function(_)
        | StmtKind::Pipeline(_)
        | StmtKind::If(_)
        | StmtKind::While(_)
        | StmtKind::CFor(_)
        | StmtKind::Case(_)
        | StmtKind::List(_)
        | StmtKind::Group(_)
        | StmtKind::Redirected(_)
        | StmtKind::Suppressed(_)
        | StmtKind::Negated(_)
        | StmtKind::ReturnProducer(_)
        | StmtKind::ArithTest(_) => {}
    }
}

fn insert_decl_names(d: &Declaration, set: &mut HashSet<String>) {
    for a in &d.assignments {
        set.insert(a.name.clone());
    }
}

/// The collection kind each name in one scope's region is introduced with: a
/// declaration's keyword (`Scalar` for a scalar declaration), else an indexed
/// array for a bulk fill's target ([`insert_auto_collection_target`]). A name
/// it omits is no collection either. The region is [`collect_scope_names`]',
/// so a kind is read from the same statements that make the name visible.
fn collect_region_kinds(stmts: &[Statement], kinds: &mut HashMap<String, TargetKind>) {
    let mut filled = HashSet::new();
    walk_scope_region(stmts, &mut |stmt| {
        insert_decl_kinds(&stmt.kind, kinds);
        insert_auto_collection_target(&stmt.kind, &mut filled);
    });
    for name in filled {
        kinds.entry(name).or_insert(TargetKind::Array);
    }
}

fn insert_decl_kinds(kind: &StmtKind, kinds: &mut HashMap<String, TargetKind>) {
    let StmtKind::Declaration(d) = kind else {
        return;
    };
    let kind = decl_target_kind(d);
    kinds.extend(d.assignments.iter().map(|a| (a.name.clone(), kind)));
}

/// Every name a command binds: [`collect_read_targets`]' out-params and
/// DD#93 Part D's attest-convert TARGET. The one list, shared by scope
/// collection, SB5092 and SB4044.
pub(crate) fn command_bound_names(c: &Command, set: &mut HashSet<String>) {
    collect_read_targets(c, set);
    set.extend(attest_convert_target(c).map(str::to_string));
}

/// `readline x` / `read [SRC] a` introduce their last literal argument name.
/// DD#60 `argv [N] ARR` snapshots the argv (slice) into the array named by
/// its LAST argument.
fn collect_read_targets(c: &Command, set: &mut HashSet<String>) {
    let name = expr_literal_str(&c.name);
    match name {
        "read" | "readline" => insert_last_target_arg(&c.args, set),
        // DD#99: `read [SRC] ARRAY` — only the last arg is a binding.
        // DD#63: `match S P ARR` / `matchall S P ARR` fill ARR, so they
        // introduce it — the same bulk-fill precedent as argv / read. The
        // two-arg `match S P` is the boolean form and binds nothing.
        "matchall" | "match" if c.args.len() == 3 => insert_last_target_arg(&c.args, set),
        "argv" => insert_last_literal_arg(&c.args, set),
        "glob" | "rglob" => insert_last_literal_arg(&c.args[..c.args.len().min(1)], set),
        // DD#75: `keys m k` snapshots the map's keys into the array named
        // last. One argument is the `$(keys m)` splat, which binds nothing.
        "keys" if c.args.len() == 2 => insert_last_literal_arg(&c.args, set),
        "slice" if c.slice_operands().is_some() => insert_last_literal_arg(&c.args, set),
        _ => {}
    }
}

fn insert_last_target_arg(args: &[Expr], set: &mut HashSet<String>) {
    if let Some(last) = args.last() {
        insert_read_target_arg(last, set);
    }
}

fn insert_last_literal_arg(args: &[Expr], set: &mut HashSet<String>) {
    if let Some(ExprKind::Literal(s)) = args.last().map(|a| &a.kind) {
        set.insert(s.clone());
    }
}

/// A literal argument to `read`/`readline` names a variable the command
/// introduces.
///
/// There is no flag filter here: DD#99 gave the read family **no flags at
/// all** (NUL is the only separator, and there is nothing to configure). A
/// leading `-` is therefore just an unusual variable name, and `read -a arr
/// -d :` is a four-argument `read`, rejected on arity by SB5057. The filter
/// this used to carry described bash's `read`, not sash's.
fn insert_read_target_arg(arg: &Expr, set: &mut HashSet<String>) {
    if let ExprKind::Literal(s) = &arg.kind {
        set.insert(s.clone());
    }
}

/// Names handled by other rules (their own diagnostics) — skip so the typo
/// check never double-diagnoses. An unset bash name needs no entry: the
/// structural batch's `check_rejected_reads` refuses every read of one that
/// is not set on every path to it first, and a set one is an ordinary
/// variable.
fn handled_elsewhere(name: &str) -> bool {
    // DD#100: `A`..`E` are bound by the caller, never assigned in scope.
    // SB5065 owns them (in-scope inside a function, rejected at top level).
    is_collection_slot(name)
        // DD#75 §5: so is `args`, and SB5024 rejects it outside a function.
        || name == "args"
}

/// DD#62 Model B: reject a scalar read of a name introduced nowhere in
/// scope. Reads = `SimpleExpansion` and bare `ParameterExpansion` (no
/// operator — `${x:-…}` is the explicit opt-out). Subscripts are container
/// reads (out of scope); their index is still checked.
pub fn check_undeclared_reads(program: &Program) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    // The program's own scope; inside a function `check_function_scope` adds
    // that body's names to it.
    let globals = crate::bindings::global_names(program);
    // DD#58: function names stay out of `globals` — a function is not a
    // variable. The sink tells a bare arithmetic call (`$(( g ))`) from a read.
    let funcs = function_returns(program);
    let mut sink = ReadSink {
        mode: SinkMode::Flag(&mut diags),
        funcs: &funcs,
    };
    for body in program.bodies() {
        check_reads_in_scope(body, &globals, &mut sink);
    }
    dedup_identical(diags)
}

/// DD#100: which collection slots a function touches. A slot is bound by the
/// caller, so `=foo` at a call site is a read of `foo` exactly when the callee
/// reads that slot, and a write exactly when it writes it. Without this the
/// dead-variable gate (SB5050) saw only the `=foo` token and reported every
/// collection argument as never-read — which made Part A's own example
/// uncompilable.
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct SlotUse {
    reads: [bool; MAX_COLLECTION_SLOTS],
    writes: [bool; MAX_COLLECTION_SLOTS],
}

impl SlotUse {
    /// How many collection arguments a call must supply: one past the highest
    /// slot the function touches.
    fn arity(&self) -> usize {
        (0..MAX_COLLECTION_SLOTS)
            .rev()
            .find(|&i| self.reads[i] || self.writes[i])
            .map_or(0, |i| i + 1)
    }
}

/// `A`..`E` → 0..4.
fn slot_index(name: &str) -> Option<usize> {
    is_collection_slot(name).then(|| (name.as_bytes()[0] - b'A') as usize)
}

/// Every function body in the program, keyed by name.
fn function_bodies(program: &Program) -> Vec<(&str, &[Statement])> {
    let mut out = Vec::new();
    for block in program_blocks(program) {
        push_function_bodies(block, &mut out);
    }
    out
}

fn push_function_bodies<'a>(stmts: &'a [Statement], out: &mut Vec<(&'a str, &'a [Statement])>) {
    for stmt in stmts {
        if let StmtKind::Function(f) = &stmt.kind {
            out.push((f.name.as_str(), f.body.as_slice()));
        }
        for body in stmt.child_bodies() {
            push_function_bodies(body, out);
        }
    }
}

/// Slot usage per function, including slots forwarded through a call
/// (`fn g { f =A }` makes `g` a user of `A` iff `f` uses its first slot).
/// Recursion is rejected (SB5037), so the fixpoint converges.
pub(crate) fn slot_usage_map(program: &Program) -> HashMap<String, SlotUse> {
    let bodies = function_bodies(program);
    let mut map: HashMap<String, SlotUse> = bodies
        .iter()
        .map(|(n, b)| (n.to_string(), direct_slot_use(b)))
        .collect();
    for _ in 0..bodies.len() {
        if !slot_use_round(&bodies, &mut map) {
            break;
        }
    }
    map
}

/// One forwarding round: fold each body's forwarded slots into its own usage.
fn slot_use_round(bodies: &[(&str, &[Statement])], map: &mut HashMap<String, SlotUse>) -> bool {
    let mut changed = false;
    for (name, body) in bodies {
        let mut u = map[*name];
        propagate_slot_calls(body, map, &mut u);
        if u != map[*name] {
            map.insert(name.to_string(), u);
            changed = true;
        }
    }
    changed
}

/// The slots a body reads or mutates, using the shared source enumerators.
/// Declaration inventories omit unset and writes inside expression bodies.
fn direct_slot_use(body: &[Statement]) -> SlotUse {
    let mut reads = HashSet::new();
    collect_reads(body, &mut reads);
    let mut u = SlotUse::default();
    for (i, flag) in u.reads.iter_mut().enumerate() {
        *flag = reads.contains(&collection_slot_name(i));
    }
    walk_stmt_tree(body, &mut |stmt| {
        stmt_written_names(stmt, &mut |name| {
            if let Some(slot) = slot_index(name) {
                u.writes[slot] = true;
            }
        });
    });
    u
}

/// Fold in the slots this body forwards to other functions.
fn propagate_slot_calls(stmts: &[Statement], map: &HashMap<String, SlotUse>, u: &mut SlotUse) {
    for stmt in stmts {
        if let StmtKind::Command(c) = &stmt.kind {
            fold_forwarded_slots(c, map, u);
        }
        for body in stmt.child_bodies() {
            propagate_slot_calls(body, map, u);
        }
    }
}

fn fold_forwarded_slots(c: &Command, map: &HashMap<String, SlotUse>, u: &mut SlotUse) {
    let Some(callee) = map.get(expr_literal_str(&c.name)) else {
        return;
    };
    for (j, passed) in collection_args(&c.args).into_iter().enumerate() {
        let (Some(here), true) = (slot_index(&passed), j < MAX_COLLECTION_SLOTS) else {
            continue;
        };
        u.reads[here] |= callee.reads[j];
        u.writes[here] |= callee.writes[j];
    }
}

// ── SB5116: reject a function that no call reaches ──────────────────
//
// DD#86: the function analogue of SB5050. A function must be reached by a
// chain of calls from the top level, EXIT or ERR. Call sites count wherever
// they are written, so a call under `if false` reaches; a function's call to
// itself does not, so a self-tail-call island is unreached. Every unreached
// function is reported, so a helper of an unreached function is named too.

/// SB5116 (DD#86): reject each function that no call reaches.
pub(crate) fn check_uncalled_functions(program: &Program) -> Vec<Diagnostic> {
    let census = take_census(program);
    let reached = census.reached();
    program
        .function_def_sites()
        .filter(|(f, _, _)| !reached.contains(f.name.as_str()))
        .map(|(f, span, _)| uncalled_fn_diag(span, &f.name, &census))
        .collect()
}

fn uncalled_fn_diag(span: Span, name: &str, census: &Census) -> Diagnostic {
    let callers = census.callers_of(name);
    let (finding, advice) = if callers.is_empty() {
        never_called(name, census.self_calls.contains(name))
    } else {
        called_only_by_unreached(name, &callers)
    };
    Diagnostic::error_span(
        span,
        "SB5116",
        format!(
            "{finding} — every function must be reached by calls from the top level, \
             EXIT or ERR (DD#86). {advice}"
        ),
    )
}

/// SB5116's finding and advice for a function no other function calls.
fn never_called(name: &str, by_itself: bool) -> (String, String) {
    let except = if by_itself { " except by itself" } else { "" };
    (
        format!("function `{name}` is never called{except}"),
        format!("Call `{name}`, or remove it"),
    )
}

/// SB5116's finding and advice for a function only unreached functions call.
fn called_only_by_unreached(name: &str, callers: &BTreeSet<&str>) -> (String, String) {
    let names: Vec<_> = callers.iter().map(|c| format!("`{c}`")).collect();
    let which = if callers.len() == 1 {
        "which is never reached itself"
    } else {
        "which are never reached themselves"
    };
    (
        format!(
            "function `{name}` is called only by {}, {which}",
            names.join(", ")
        ),
        format!("Call `{name}` from a reached function, or remove it"),
    )
}

// ── SB5050: reject a variable assigned but never read (dead variable) ──
//
// DD#86: the dual of SB5031. Every variable must appear in both a write and a
// read. A **global** (a top-level introduction) is dead if it is read nowhere
// in the program (a global may be read from any function); a **function-local**
// is dead if it is read nowhere within its function. This is the safety net
// for a misspelled write target (a stray local stranded on the write side).
//
// A `for` loop variable and a `read`/`mapfile` target are ordinary
// writes and ARE checked (DG 2026-09-02): an unused loop variable or a
// discarded read field is dead. Reads are recognised by the SB5031 enumerator
// (`ReadSink::Collect`) plus the value-fn bare operands, so the check never
// false-positives; the escape hatch for a deliberately-unused write is to
// read it with `: $v` (an established acknowledgment, DD#81 arity).

/// SB5050 (DD#86): reject an assigned-but-never-read variable.
pub(crate) fn check_dead_variables(
    program: &Program,
    names: &crate::bindings::SourceNames,
) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    let usage = slot_usage_map(program);
    check_dead_globals(program, &usage, names, &mut diags);
    check_dead_locals(program, &usage, names, &mut diags);
    diags
}

/// DD#100: `f =foo` is a read of `foo` exactly when `f` reads the slot it
/// lands in. The token itself is not a read (Part E — it passes identity, not
/// values), so without this the gate reported every collection argument as
/// never-read. Writes are deliberately NOT added: a collection must be
/// declared before it can be passed, and the declaration is already a write,
/// so an out-parameter that nobody reads still fires — which is the behaviour
/// Part E specifies.
fn collect_slot_arg_reads(
    stmts: &[Statement],
    usage: &HashMap<String, SlotUse>,
    reads: &mut HashSet<String>,
) {
    // DD#100: a call inside `$( … )` is still a call, so `s=$(f =q)` is a
    // read of `q` on exactly the same terms. `walk_stmt_tree` reaches a
    // capture's producer through `child_bodies()`, like any nested body.
    walk_stmt_tree(stmts, &mut |stmt| {
        if let StmtKind::Command(c) = &stmt.kind {
            push_slot_arg_reads(c, usage, reads);
        }
    });
}

fn push_slot_arg_reads(c: &Command, usage: &HashMap<String, SlotUse>, reads: &mut HashSet<String>) {
    let Some(callee) = usage.get(expr_literal_str(&c.name)) else {
        return;
    };
    for (j, passed) in collection_args(&c.args).into_iter().enumerate() {
        if j < MAX_COLLECTION_SLOTS && callee.reads[j] {
            reads.insert(passed);
        }
    }
}

/// A top-level (global) write is dead iff it is read nowhere in the whole
/// program (a global may be read from any function).
fn check_dead_globals(
    program: &Program,
    usage: &HashMap<String, SlotUse>,
    names: &crate::bindings::SourceNames,
    diags: &mut Vec<Diagnostic>,
) {
    let mut reads = HashSet::new();
    let mut writes = Vec::new();
    for block in program_blocks(program) {
        collect_reads(block, &mut reads);
        collect_slot_arg_reads(block, usage, &mut reads);
        collect_writes(block, &mut writes);
    }
    report_dead(&writes, |n| !reads.contains(n), names, diags);
}

/// Each function-local write (a name that is not a top-level global) is dead
/// iff it is read nowhere within that function.
fn check_dead_locals(
    program: &Program,
    usage: &HashMap<String, SlotUse>,
    names: &crate::bindings::SourceNames,
    diags: &mut Vec<Diagnostic>,
) {
    let mut globals = HashSet::new();
    for block in program_blocks(program) {
        collect_scope_names(block, &mut globals);
    }
    for block in program_blocks(program) {
        check_dead_in_functions(block, &globals, usage, names, diags);
    }
}

fn program_blocks(program: &Program) -> Vec<&[Statement]> {
    program.bodies().collect()
}

/// Emit SB5050 for each write whose name `is_dead`, de-duplicating by name.
fn report_dead(
    writes: &[(String, Span)],
    is_dead: impl Fn(&str) -> bool,
    names: &crate::bindings::SourceNames,
    diags: &mut Vec<Diagnostic>,
) {
    let mut reported: HashSet<String> = HashSet::new();
    for (name, span) in writes {
        if !exempt_from_dead_check(names.original(name))
            && is_dead(name)
            && reported.insert(name.clone())
        {
            diags.push(dead_var_diag(*span, name, names.original(name)));
        }
    }
}

/// Names SB5050 must not claim are dead.
///
/// `_` (DD#98) is bound in order to be discarded — being unread is the point.
/// The reserved `args` is immutable, so ANY write to it is SB5052 whether or
/// not it is read; claiming "dead variable" first gives the author the wrong
/// reason and implies that adding a read would fix it. This pass runs before
/// the transform's, so it has to yield.
fn exempt_from_dead_check(name: &str) -> bool {
    crate::ir::is_discard_binder(name)
        || name == "args"
        // DD#100: a write through a collection slot lands on the CALLER's
        // collection, so whether it is dead is decided in the caller's scope
        // where the real name lives. Filling a slot is the out-parameter form
        // Part E exists for, and the callee never reads it back.
        || is_collection_slot(name)
}

/// Find each function body and flag its dead function-locals.
fn check_dead_in_functions(
    stmts: &[Statement],
    globals: &HashSet<String>,
    usage: &HashMap<String, SlotUse>,
    names: &crate::bindings::SourceNames,
    diags: &mut Vec<Diagnostic>,
) {
    walk_stmt_tree(stmts, &mut |stmt| {
        if let StmtKind::Function(f) = &stmt.kind {
            check_fn_dead(f, globals, usage, names, diags);
        }
    });
}

/// A write in a function to a non-global name is dead iff it is read nowhere in
/// the function body. A named parameter is written by every call, so it is
/// dead on the same terms (DD#141 rule 8).
fn check_fn_dead(
    f: &Function,
    globals: &HashSet<String>,
    usage: &HashMap<String, SlotUse>,
    names: &crate::bindings::SourceNames,
    diags: &mut Vec<Diagnostic>,
) {
    let body = &f.body;
    let mut fn_reads = HashSet::new();
    collect_reads(body, &mut fn_reads);
    collect_slot_arg_reads(body, usage, &mut fn_reads);
    let unread = f
        .params
        .iter()
        .filter(|p| !is_discard_binder(names.original(&p.name)) && !fn_reads.contains(&p.name));
    diags.extend(unread.map(|p| unread_param_diag(p.span, &p.name)));
    let mut writes = Vec::new();
    collect_writes(body, &mut writes);
    report_dead(
        &writes,
        |n| !globals.contains(n) && !fn_reads.contains(n),
        names,
        diags,
    );
}

fn unread_param_diag(span: Span, name: &str) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5050",
        format!(
            "parameter `{name}` is never read — every variable must be read somewhere \
             (DD#86). Read `{name}`, or name the parameter `_` to discard its actual \
             (DD#98, DD#141 rule 8)"
        ),
    )
}

/// Collect `(write-name, span)` for each assignment / typed declaration /
/// read-target / `for` variable in `stmts`. Descends control-flow bodies (same
/// scope) but NOT nested function bodies (each its own scope).
fn collect_writes(stmts: &[Statement], out: &mut Vec<(String, Span)>) {
    for stmt in stmts {
        match &stmt.kind {
            StmtKind::Assignment(a) => out.push((a.name.clone(), stmt.span)),
            StmtKind::Declaration(d) => push_decl_writes(d, stmt.span, out),
            StmtKind::Command(c) => push_read_target_writes(c, stmt.span, out),
            StmtKind::For(f) => {
                // DD#86 (DG 2026-09-02): a `for` variable is an ordinary
                // variable — an unused loop variable is dead.
                out.push((f.variable.clone(), stmt.span));
                collect_writes(&f.body, out);
            }
            StmtKind::Function(_) => {} // separate scope
            _ => {
                for body in stmt.child_bodies() {
                    collect_writes(body, out);
                }
            }
        }
    }
}

fn push_decl_writes(d: &Declaration, span: Span, out: &mut Vec<(String, Span)>) {
    for a in &d.assignments {
        out.push((a.name.clone(), span));
    }
}

fn push_read_target_writes(c: &Command, span: Span, out: &mut Vec<(String, Span)>) {
    let mut targets = HashSet::new();
    collect_read_targets(c, &mut targets);
    for n in targets {
        out.push((n, span));
    }
}

/// Collect every variable *read* in `stmts` into `set`, reusing the exact
/// SB5031 read-enumerator (`check_reads_in_scope` in `Collect` mode) so
/// dead-var and SB5031 can never disagree on what a read is. `known` is
/// irrelevant in collect mode (a scope-agnostic superset is what we want),
/// so an empty set is passed.
///
/// The enumerator does not recognise the bare *collection-name* operand of a
/// value builtin (`len a` / `join a` / `keys m`) — those are the asymmetric
/// case tracked in `notes/tasks/bare-collection-name-operand-asymmetry.md` —
/// so `collect_value_fn_operands` adds them.
fn collect_reads(stmts: &[Statement], set: &mut HashSet<String>) {
    let empty = HashSet::new();
    let no_funcs = HashMap::new();
    let mut sink = ReadSink {
        mode: SinkMode::Collect(set),
        funcs: &no_funcs,
    };
    check_reads_in_scope(stmts, &empty, &mut sink);
    collect_value_fn_operands(stmts, set);
}

/// A bare collection-name operand to `len`/`join`/`keys` is a read of that
/// collection (`len a` reads `a`). Record it for every command, including those
/// inside a `$( )` capture. Reuses the type checker's canonical name accessor.
fn collect_value_fn_operands(stmts: &[Statement], set: &mut HashSet<String>) {
    walk_stmt_tree(stmts, &mut |stmt| {
        if let StmtKind::Command(c) = &stmt.kind {
            record_value_fn_operand(c, set);
        }
    });
}

fn record_value_fn_operand(c: &Command, set: &mut HashSet<String>) {
    let name = expr_literal_str(&c.name);
    // DD#102: `strlen` is absent here because its operand is a value, not a
    // name — `strlen s` reads no variable `s`, and `strlen $s` is an ordinary
    // expansion the generic scan already records.
    if name == "len" {
        record_len_operand(c, set);
    } else if matches!(name, "join" | "keys" | "slice") {
        record_collection_operand(c, set);
    }
}

/// `len X` reads the bare-name operand `X` (a collection or a string).
fn record_len_operand(c: &Command, set: &mut HashSet<String>) {
    if let Some(n) = len_operand_name(c) {
        set.insert(n);
    }
}

/// `join X` / `keys X` read the bare collection name `X` (or `@X` splat).
fn record_collection_operand(c: &Command, set: &mut HashSet<String>) {
    let n = c
        .args
        .first()
        .map(crate::type_check::expr_to_name)
        .filter(|s| !s.is_empty());
    if let Some(n) = n {
        set.insert(n);
    }
}

/// `name` is the bound spelling the message quotes, which restoration maps
/// back; `source` is the author's, which decides the closing note.
fn dead_var_diag(span: Span, name: &str, source: &str) -> Diagnostic {
    let note = match bash_write_note(source) {
        Some(note) => format!(". {note}"),
        None => " (a stray write is usually a misspelled target)".to_string(),
    };
    Diagnostic::error_span(
        span,
        "SB5050",
        format!(
            "variable `{name}` is assigned but never read (dead variable) — every variable \
             must be read somewhere (DD#86). Remove the assignment, or read `{name}`{note}"
        ),
    )
}

// ── SB5039: reject `len <undefined>` (DD#75 §2) ──────────────────────
//
// `len <name>` dispatches on the operand's type; a name introduced nowhere
// reads a non-existent slot and silently yields 0. Reject it as a typo. The
// valid operand names are the scope introductions (`collect_scope_names`:
// declarations incl. `array`/`map`, assignments, `for` variables, `read`/
// `mapfile` targets) plus the implicit `args` array inside a function body.
// This reuses the SB5031 scope machinery, so a loop variable (`for e in @a; do
// $(len e); done`) is correctly accepted — the gap that made a type_check-side
// reject unsafe. Only a bare-identifier operand is checked; a subscript cell
// (`len a[0]`), a `$`-expansion, or a `$(…)` operand resolve elsewhere.

/// DD#75 §2: reject `len <name>` whose name is introduced nowhere in scope.
pub fn check_len_operands(program: &Program) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    let mut globals = HashSet::new();
    for body in program.bodies() {
        collect_scope_names(body, &mut globals);
    }
    let funcs: HashSet<&str> = program.function_defs().map(|f| f.name.as_str()).collect();
    for body in program.bodies() {
        check_len_in_scope(body, &globals, &funcs, &mut diags);
    }
    diags
}

/// `$(join …)` form: arity (SB5040).
///
/// A collection and an optional separator. `$(join)` (0 args) previously
/// reached the transform and **panicked the compiler** (`ICE: join requires
/// at least one argument`); more than 2 args silently dropped the extras.
/// Rejecting both here guarantees the transform's arity.
///
/// The separator is an ordinary string value (DD#106); the rules for any value
/// operand apply to it (SB5020, SB5070, SB4030). SB5074, which required a
/// literal because the SSA operand was once a compile-time `String`, is retired.
pub fn check_join_form(program: &Program) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for stmt in program.bodies().flatten() {
        crate::ir::walk_all_exprs(stmt, &mut |e| flag_join_arity(e, &mut diags));
    }
    diags
}

/// The `join` command inside a `$( )`, if this expression is one.
fn join_call(expr: &Expr) -> Option<&Command> {
    let ExprKind::CommandSubstitution(capture) = &expr.kind else {
        return None;
    };
    sole_cmdsub_command(capture, "join")
}

fn flag_join_arity(expr: &Expr, diags: &mut Vec<Diagnostic>) {
    let Some(c) = join_call(expr) else {
        return;
    };
    if c.args.is_empty() || c.args.len() > 2 {
        diags.push(Diagnostic::error_span(
            expr.span,
            "SB5040",
            format!(
                "`join` takes a collection and an optional separator \
                 (`$(join arr)` or `$(join arr SEP)`) — got {} argument(s)",
                c.args.len()
            ),
        ));
    }
}

/// How a `len` / `join` / `keys` operand is spelled. These builtins resolve
/// their operand as a variable **name**, not a value, so only a plain
/// identifier carries meaning.
enum OperandForm {
    /// A bare identifier: `a`
    Bare,
    /// A `$`-sigil expansion of an identifier: `$a`
    Dollar(String),
    /// An arrvals splat: `@a`
    Splat(String),
    /// Not a name — a quoted string, a subscript cell, a `$( )`, arithmetic, …
    Other,
}

fn classify_operand(expr: &Expr) -> OperandForm {
    match &expr.kind {
        ExprKind::ParameterExpansion(pe) if pe.operator.as_deref() == Some("arrvals") => {
            OperandForm::Splat(pe.name.clone())
        }
        ExprKind::Literal(s) if is_plain_identifier(s) => OperandForm::Bare,
        ExprKind::SimpleExpansion(s) if is_plain_identifier(s) => OperandForm::Dollar(s.clone()),
        _ => OperandForm::Other,
    }
}

/// SB5064: a collection read through the scalar `$name` sigil.
///
/// `$a` for a collection `a` is an error (DG 2026-09-11). It was neither
/// rejected nor meaningful: in every value context it silently expanded to
/// **nothing** (`echo $a`, `str x=$a`, `echo $m` all produced empty), while
/// the `len` operand slot resolved the same spelling as the collection
/// *name* — `len $a` on a three-element array returned `3`. Two different
/// wrong answers for one spelling, neither of them an error.
///
/// This is the dual of `bug-scalar-subscript-segfault` (`${s[0]}` on a
/// scalar): both are the expansion form disagreeing with the variable's
/// type. Use `@a` for the values, `${a[i]}` for one element, or
/// `$(len a)` / `$(join a SEP)`.
///
/// Every scalar spelling counts, not only `$a`: `${a}`, `${a:-d}`, `${a:?m}`,
/// `${a:~}`, `${a:off:len}` and `${a:!}` are the same read. They escaped while
/// only `$a` was checked — `${a:-d}` answered the default for a full array, and
/// `/bin/echo ${a}` handed the table pointer to `execve` as a C string.
///
/// A function's inputs are collections too. `A`..`E` and `args` have no
/// declaration, so they are recognized by the identity the resolver gave the
/// occurrence (DD#86), not by name: `$A` and `$args` printed nothing.
pub fn check_collection_scalar_read(
    program: &Program,
    names: &crate::bindings::SourceNames,
) -> Vec<Diagnostic> {
    let mut collections = HashSet::new();
    let mut auto = HashSet::new();
    let mut scalars = HashSet::new();
    for block in program_blocks(program) {
        collect_collection_names(block, &mut collections);
        collect_auto_collection_targets(block, &mut auto);
        collect_scalar_bindings(block, &mut scalars);
    }
    // An auto-declared collection counts, unless the same name is also bound
    // as a scalar — that program is a DD#86 type change, and type-checking
    // reports it against the offending `read`/`argv` rather than against an
    // earlier read that is correct as written.
    collections.extend(auto.into_iter().filter(|n| !scalars.contains(n)));
    let cx = ScalarReadCx {
        collections: &collections,
        names,
    };
    let mut diags = Vec::new();
    for stmt in program.bodies().flatten() {
        crate::ir::walk_all_exprs(stmt, &mut |e| {
            flag_collection_scalar_read(e, &cx, &mut diags);
        });
    }
    diags
}

struct ScalarReadCx<'a> {
    collections: &'a HashSet<String>,
    names: &'a crate::bindings::SourceNames,
}

impl ScalarReadCx<'_> {
    /// Is `name`, read at `source`, a collection?
    fn is_collection(&self, name: &str, source: NodeSource) -> bool {
        self.collections.contains(name)
            || source
                .id
                .and_then(|id| self.names.references.get(&id))
                .is_some_and(|used| is_input_collection(&used.binding, name))
    }
}

/// A function input that is a collection: a slot, or `args` itself. The other
/// argument names (`$1`, `$#`, `$@`) are scalars or the positional splat.
fn is_input_collection(binding: &crate::bindings::BindingRef, name: &str) -> bool {
    match binding {
        crate::bindings::BindingRef::Slot { .. } => true,
        crate::bindings::BindingRef::Arguments(_) => name == "args",
        crate::bindings::BindingRef::Ordinary(_) => false,
    }
}

/// `${name…}` reading `name` as a scalar: not a splat (`@name` and its
/// dispositions) and not a cell subject (`${a[i]:-d}`).
fn is_scalar_sigil_read(pe: &ParameterExpansion) -> bool {
    pe.index.is_none() && !is_splat_expansion(pe)
}

/// SB5068: a subscript whose subject is not a collection.
///
/// The exact dual of SB5064 (`$a` on a collection): there the sigil was scalar
/// and the variable a collection; here the subject is a scalar and the
/// expansion a container read. `${s[0]}` was neither supported nor rejected —
/// it lowered to a table read, so the generated code dereferenced a scalar's
/// `char*` as a `SashTable*`. One type mistake, seven measured outcomes: a
/// **segfault** for a string subject in each of six spellings (read, dynamic
/// index, `[[ ]]` operand, arithmetic operand, loop variable, subscript
/// assignment) and a **compiler ICE** for an `int` one.
///
/// A name introduced nowhere is left to SB5031 — an undefined variable is a
/// different mistake with its own diagnostic.
///
/// "Introduced" is the resolver's binding set, not a scope enumeration of this
/// pass's own. A name bound by an attest predicate is a local of that scope
/// (DD#86), as one first introduced inside a `$( … )` capture was before
/// DD#139, and an enumeration of the top level and function bodies alone
/// missed both: the subscript reached codegen and read a scalar as a table
/// there (journal 701). The program is bound, so every local carries its own
/// identity and one program-wide set is exact.
pub fn check_scalar_subscript(
    program: &Program,
    names: &crate::bindings::SourceNames,
) -> Vec<Diagnostic> {
    let subscriptable = program_subscriptable_names(program);
    let mut diags = Vec::new();
    // `walk_stmt_tree` already enters function bodies and capture producers,
    // so each statement is visited — and each subject reported — once.
    for block in program.bodies() {
        crate::ir::walk_stmt_tree(block, &mut |stmt| {
            flag_scalar_subscripts(stmt, &subscriptable, names, &mut diags);
        });
    }
    diags
}

/// Every name the program may subscript or splat. `walk_stmt_tree` reaches
/// function bodies, so the union covers their declarations too; a capture's
/// producer declares nothing (SB5113, DD#139).
fn program_subscriptable_names(program: &Program) -> HashSet<String> {
    let mut subscriptable = HashSet::new();
    for block in program.bodies() {
        collect_subscriptable_names(block, &mut subscriptable);
    }
    subscriptable
}

/// Names a subscript may legitimately address: `-a`/`-A` declarations, plus the
/// bulk-fill targets (`read`/`mapfile`/`matchall`/`argv`), which introduce a
/// collection with no declaration at all — `argv g` then `${g[1]}` is valid.
/// `readline v` fills a *scalar* but is collected too; over-approximating here
/// costs a missed diagnostic, never a rejected working program.
fn collect_subscriptable_names(stmts: &[Statement], set: &mut HashSet<String>) {
    crate::ir::walk_stmt_tree(stmts, &mut |stmt| {
        insert_collection_decl(&stmt.kind, set);
        if let StmtKind::Command(c) = &stmt.kind {
            collect_read_targets(c, set);
        }
    });
}

fn flag_scalar_subscripts(
    stmt: &Statement,
    subscriptable: &HashSet<String>,
    names: &crate::bindings::SourceNames,
    diags: &mut Vec<Diagnostic>,
) {
    let mut subjects = Vec::new();
    subscript_subjects(stmt, &mut subjects);
    diags.extend(
        subjects
            .iter()
            .filter(|(n, _)| subscript_subject_is_scalar(n, subscriptable, names))
            .map(|(n, span)| scalar_subscript_diag(n, *span)),
    );
}

/// Every subscript *subject* in a statement, with the span to report it at.
/// Three walk sites, because the faces are not all reachable from one:
/// owned expressions (including imports inside arithmetic tests), the
/// assignment lvalue (`s[0]=x` — the subject is a statement field, present in
/// no expression), and bare arithmetic subscripts (whose walker deliberately
/// skips those imports).
fn subscript_subjects(stmt: &Statement, out: &mut Vec<(String, Span)>) {
    match &stmt.kind {
        StmtKind::Assignment(a) if a.index.is_some() => out.push((a.name.clone(), stmt.span)),
        StmtKind::ArithTest(arith) => push_arith_subjects(arith, stmt.span, out),
        _ => {}
    }
    crate::ir::walk_own_exprs(stmt, &mut |e| push_expr_subject(e, out));
}

fn push_expr_subject(expr: &Expr, out: &mut Vec<(String, Span)>) {
    match &expr.kind {
        ExprKind::Subscript { name, .. } => out.push((name.clone(), expr.span)),
        ExprKind::ParameterExpansion(pe) if pe.index.is_some() => {
            out.push((pe.name.clone(), expr.span));
        }
        ExprKind::Arithmetic(a) => push_arith_subjects(a, expr.span, out),
        _ => {}
    }
}

fn push_arith_subjects(a: &crate::ir::ArithExpr, span: Span, out: &mut Vec<(String, Span)>) {
    crate::ir::walk_arith_subscripts(a, &mut |n, _| out.push((n.to_string(), span)));
}

/// `args` and the DD#100 slots `A`..`E` are collections with no declaration in
/// scope; a name with no binding is introduced nowhere and belongs to SB5031,
/// not here.
fn subscript_subject_is_scalar(
    name: &str,
    subscriptable: &HashSet<String>,
    names: &crate::bindings::SourceNames,
) -> bool {
    names.bindings.contains_key(name)
        && !subscriptable.contains(name)
        && !is_collection_slot(name)
        && name != "args"
}

fn scalar_subscript_diag(name: &str, span: Span) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5068",
        format!(
            "`{name}` is a scalar, so `{name}[…]` has no element to address — \
             declare it with `array {name}` / `map {name}` to subscript it, or \
             drop the subscript to use its value"
        ),
    )
}

/// SB5079: a splat whose subject is not a collection.
///
/// The same type mistake as SB5068, one operation over. `@name` lowers to a
/// collection traversal, so a scalar subject makes the generated code read a
/// `char*` as a `SashTable*`. Measured faces: a **segfault** for a string
/// subject in each of three spellings (`for x in @s`, `strlen @s`, and a splat
/// argument to a user function) and a **compiler ICE** for an `int` one.
///
/// Unlike the subscript case, an unintroduced name is **not** already covered.
/// SB5031 enumerates scalar *reads*, and a splat is not one, so `@nosuch`
/// reached codegen and ICE'd there too. It is rejected here under SB5031's own
/// code, matching `splat_not_subscriptable_diag`, which already reports a
/// splat misuse that way.
///
/// Introduction is `check_scalar_subscript`'s, and so is the walk: each
/// statement's own expressions through `ir::walk_own_exprs`, which includes
/// the imports inside a `(( … ))` test. This walk was `direct_exprs` composed
/// with `walk_expr_tree` by hand, which yields nothing for an `ArithTest`, so
/// `(( ${m[@s]:-0} > 1 ))` compiled clean and segfaulted while the `$(( … ))`
/// spelling was rejected. Journal 710 made the same repair to the subscript
/// walk (journal 726).
pub fn check_scalar_splat(
    program: &Program,
    names: &crate::bindings::SourceNames,
) -> Vec<Diagnostic> {
    let splattable = program_subscriptable_names(program);
    let mut diags = Vec::new();
    for block in program.bodies() {
        crate::ir::walk_stmt_tree(block, &mut |stmt| {
            crate::ir::walk_own_exprs(stmt, &mut |x| {
                flag_scalar_splat(x, &splattable, names, &mut diags);
            });
        });
    }
    diags
}

fn flag_scalar_splat(
    expr: &Expr,
    splattable: &HashSet<String>,
    names: &crate::bindings::SourceNames,
    diags: &mut Vec<Diagnostic>,
) {
    let Some(name) = splat_subject(expr) else {
        return;
    };
    if subscript_subject_is_scalar(name, splattable, names) {
        diags.push(scalar_splat_diag(name, expr.span));
    }
}

/// The variable a `@name` splat traverses, in any of its dispositions (`@a`,
/// `@{a:-d}`, `@{a:?m}`). `@`/`*` are the positional splat — a different
/// construct, with its own rules.
fn splat_subject(expr: &Expr) -> Option<&str> {
    let ExprKind::ParameterExpansion(pe) = &expr.kind else {
        return None;
    };
    is_splat_expansion(pe).then_some(pe.name.as_str())
}

/// Is this expansion an `@name` splat (in any disposition)? `@`/`*` are the
/// positional splat — a different construct, with its own rules.
fn is_splat_expansion(pe: &ParameterExpansion) -> bool {
    pe.operator
        .as_deref()
        .is_some_and(|op| op.starts_with("arrvals"))
        && pe.name != "@"
        && pe.name != "*"
}

fn scalar_splat_diag(name: &str, span: Span) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5079",
        format!(
            "`{name}` is a scalar, so `@{name}` has nothing to splat — declare \
             it with `array {name}` / `map {name}` to splat it, or write \
             `${name}` to use its value"
        ),
    )
}

fn undefined_splat_diag(name: &str, span: Span) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5031",
        format!(
            "`@{name}` splats `{name}`, which is introduced nowhere — declare \
             it with `array {name}` / `map {name}`, or correct the spelling"
        ),
    )
}

/// Every `-a`/`-A` declaration name in the program, including inside function
/// bodies and control-flow bodies.
fn collect_collection_names(stmts: &[Statement], set: &mut HashSet<String>) {
    for stmt in stmts {
        insert_collection_decl(&stmt.kind, set);
        for body in stmt.child_bodies() {
            collect_collection_names(body, set);
        }
    }
}

/// The collection a builtin **auto-declares**, for the callers that need to
/// know a name is a collection rather than that it is merely introduced.
///
/// `type_check.rs` registers exactly these into `env.collections`
/// (`register_collection_target`) per DD#60/DD#61/DD#63, but
/// [`collect_collection_names`] walks only `-a`/`-A` declarations. Two
/// collection sets that disagreed, and SB5064 — the guard written for `$a` on
/// a collection — consulted the incomplete one. `argv x` followed by
/// `/bin/echo $x` therefore passed a `SashTable*` to `execve` as a C string,
/// which printed a live heap address (`sash_argv_guard` is handed the scalar
/// length 0, so it validated nothing).
///
/// Deliberately *narrower* than [`collect_read_targets`], which answers "what
/// names does this command introduce" and so includes `readline` — that one
/// binds a **scalar**, and listing it here would make `$x` after `readline x`
/// a spurious SB5064.
fn collect_auto_collection_targets(stmts: &[Statement], set: &mut HashSet<String>) {
    for stmt in stmts {
        insert_auto_collection_target(&stmt.kind, set);
        for body in stmt.child_bodies() {
            collect_auto_collection_targets(body, set);
        }
    }
}

fn insert_auto_collection_target(kind: &StmtKind, set: &mut HashSet<String>) {
    let StmtKind::Command(c) = kind else {
        return;
    };
    match expr_literal_str(&c.name) {
        // DD#99: `read [SRC] ARRAY` — the target is always the last arg.
        "read" => insert_last_target_arg(&c.args, set),
        // DD#63: `match S P ARR` / `matchall S P ARR` fill the trailing array.
        // Two-arg `match S P` is the boolean form and binds nothing.
        "match" | "matchall" if c.args.len() == 3 => insert_last_target_arg(&c.args, set),
        // DD#60: `argv [N] ARR` snapshots into the array named last.
        "argv" => insert_last_literal_arg(&c.args, set),
        "glob" | "rglob" => insert_last_literal_arg(&c.args[..c.args.len().min(1)], set),
        // DD#75: `keys m k` likewise. One argument is the splat form.
        "keys" if c.args.len() == 2 => insert_last_literal_arg(&c.args, set),
        "slice" if c.slice_operands().is_some() => insert_last_literal_arg(&c.args, set),
        _ => {}
    }
}

/// Names bound as **scalars** — a non-collection declaration, a bare
/// assignment, or a `for` header (DD#86: all three fix the name's type at its
/// first introduction).
///
/// Used only to keep an auto-declared collection from retroactively turning an
/// earlier, legitimate scalar read into SB5064. `x=safe; /bin/echo $x; read x`
/// is rejected either way — it rebinds `x`'s type, which DD#86 forbids — but
/// the fault is the `read`, and blaming line 2 sends the reader to a line that
/// is correct as written. Type-checking owns that message
/// (`register_collection_target`); this only declines to preempt it with a
/// worse one.
///
/// An explicit `-a`/`-A` declaration is deliberately NOT filtered this way:
/// there the keyword is authoritative, so `array a=(1); a=x; echo $a` must
/// keep reporting SB5064 as it always has.
///
/// A bare assignment of a `( … )` literal binds a collection, not a scalar, so
/// it does not count either. Counting it let `keys m b; b=(y z); echo $b`
/// escape SB5064 and print an empty line (journal 702).
fn collect_scalar_bindings(stmts: &[Statement], set: &mut HashSet<String>) {
    for stmt in stmts {
        insert_scalar_binding(&stmt.kind, set);
        for body in stmt.child_bodies() {
            collect_scalar_bindings(body, set);
        }
    }
}

fn insert_scalar_binding(kind: &StmtKind, set: &mut HashSet<String>) {
    match kind {
        StmtKind::Declaration(d) if !is_collection_flags(&d.flags) => {
            for a in &d.assignments {
                set.insert(a.name.clone());
            }
        }
        // `a[i]=v` writes an element and `a=( … )` binds a collection, so
        // neither binds a scalar.
        StmtKind::Assignment(a)
            if a.index.is_none()
                && !matches!(
                    init_shape(&a.value),
                    InitShape::ArrayLit | InitShape::AssocLit
                ) =>
        {
            set.insert(a.name.clone());
        }
        StmtKind::For(f) => {
            set.insert(f.variable.clone());
        }
        // DD#99: `readline` binds a scalar; `read` does not.
        StmtKind::Command(c) if expr_literal_str(&c.name) == "readline" => {
            insert_last_target_arg(&c.args, set);
        }
        _ => {}
    }
}

fn insert_collection_decl(kind: &StmtKind, set: &mut HashSet<String>) {
    let StmtKind::Declaration(d) = kind else {
        return;
    };
    if !is_collection_flags(&d.flags) {
        return;
    }
    for a in &d.assignments {
        set.insert(a.name.clone());
    }
}

fn is_collection_flags(flags: &[String]) -> bool {
    flags.iter().any(|f| f == "-a" || f == "-A")
}

fn flag_collection_scalar_read(expr: &Expr, cx: &ScalarReadCx, diags: &mut Vec<Diagnostic>) {
    match &expr.kind {
        ExprKind::SimpleExpansion(name) if cx.is_collection(name, expr.source) => {
            diags.push(collection_scalar_read_diag(
                &format!("${name}"),
                name,
                expr.span,
            ));
        }
        ExprKind::ParameterExpansion(pe)
            if is_scalar_sigil_read(pe) && cx.is_collection(&pe.name, expr.source) =>
        {
            let spelled = match pe.operator {
                None => format!("${{{}}}", pe.name),
                Some(_) => format!("${{{}…}}", pe.name),
            };
            diags.push(collection_scalar_read_diag(&spelled, &pe.name, expr.span));
        }
        ExprKind::Arithmetic(a) => {
            flag_collection_arith_args(a, expr.span, cx, diags);
        }
        _ => {}
    }
}

/// SB5064 applies inside a DD#58 arith sexpr operand too: `(strlen $a)` reads
/// the collection `a` through the scalar sigil exactly as `$(strlen $a)` does.
/// `walk_all_exprs` reaches the `Arithmetic` node but not the `ArithExpr` tree
/// inside it, so the sexpr operand slot was the one place left where `$a` on a
/// collection was neither rejected nor meaningful — `(strlen $a)` silently
/// answered `0`, and `(f $a)` on a user int function ran the call with a
/// missing operand. A collection in an int-operand position is type_check's
/// SB4030 — `$(( q + 1 ))`, and `(f q)` or `(wait q)`, whose arguments are int
/// operands — but that pass runs after this one, and a `len`/`strlen` operand
/// is not an int operand at all. So the `$a` spelling is reported here, once,
/// in every call's argument slot.
fn flag_collection_arith_args(
    a: &ArithExpr,
    span: Span,
    cx: &ScalarReadCx,
    diags: &mut Vec<Diagnostic>,
) {
    walk_arith_funccalls(a, &mut |_, args| {
        let read = args.iter().filter_map(|arg| collection_dollar_var(arg, cx));
        diags.extend(read.map(|name| collection_scalar_read_diag(&format!("${name}"), name, span)));
    });
}

/// `name` when `arg` is `$name` and `name` is a collection.
fn collection_dollar_var<'a>(arg: &'a ArithExpr, cx: &ScalarReadCx) -> Option<&'a str> {
    let ArithExpr {
        kind: ArithExprKind::DollarVar(name),
        source,
        ..
    } = arg
    else {
        return None;
    };
    cx.is_collection(name, *source).then_some(name.as_str())
}

/// `spelled` is the read as written: `$a`, `${a}` or `${a…}`.
fn collection_scalar_read_diag(spelled: &str, name: &str, span: Span) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5064",
        format!(
            "`{spelled}` reads the collection `{name}` with the scalar sigil, which \
             is neither the collection nor element 0 — use `@{name}` for its values, \
             `${{{name}[i]}}` for one element, or `$(len {name})` / `$(join {name} SEP)`"
        ),
    )
}

/// SB5066: the call-site rules for collection arguments (DD#100).
///
/// - **Part C — scalars first.** A scalar after a collection is rejected, so
///   source position equals `args` index and `$1` is the first word as in bash.
/// - **Part B — at most five.** A sixth collection argument has no slot.
/// - **The name must be a collection.** `=s` on a scalar, or on a name that is
///   introduced nowhere, has nothing to bind.
/// - **Enough collections for the callee.** A slot the body uses but the call
///   never fills read as an empty collection: `$(len A)` silently returned 0.
/// - **SB5099 — no aliases.** Slots have distinct identities and do not overlap
///   globals accessed by the callee or anything it calls.
///
/// The sigil is only meaningful at a **user-function** call. `echo =a` stays a
/// plain word printing `=a` (spec `scope.sh` 86.21–86.24), and builtins take
/// bare names (Part D).
pub fn check_collection_args(program: &Program) -> Vec<Diagnostic> {
    let mut funcs = HashSet::new();
    let mut colls = HashSet::new();
    for block in program_blocks(program) {
        collect_functions(block, &mut funcs);
        collect_collection_names(block, &mut colls);
        collect_bulk_targets(block, &mut colls);
    }
    let usage = slot_usage_map(program);
    let global_uses = collection_global_uses(program, &funcs);
    let mut diags = Vec::new();
    let cx = CallArgCx {
        funcs: &funcs,
        int_funcs: program
            .function_defs()
            .filter(|f| f.return_type == VarType::Int)
            .map(|f| f.name.clone())
            .collect(),
        named_funcs: program
            .function_defs()
            .filter(|f| f.is_named())
            .map(|f| f.name.clone())
            .collect(),
        colls: &colls,
        usage: &usage,
        global_uses: &global_uses,
    };
    for block in program_blocks(program) {
        check_call_args_in(block, &cx, false, &mut diags);
    }
    diags
}

struct CallArgCx<'a> {
    funcs: &'a HashSet<String>,
    int_funcs: HashSet<String>,
    named_funcs: HashSet<String>,
    colls: &'a HashSet<String>,
    usage: &'a HashMap<String, SlotUse>,
    global_uses: &'a CollectionGlobalUses,
}

#[derive(Clone)]
struct GlobalAccess {
    function: String,
    span: Span,
}

type CollectionGlobalUses = HashMap<String, BTreeMap<String, GlobalAccess>>;

/// DD135: an ERR-only declaration is not private if ordinary execution or EXIT
/// names it, including through a helper or an otherwise-unused collection slot.
pub(crate) fn err_imports(program: &Program) -> HashSet<String> {
    let globals = crate::bindings::global_names(program);
    let funcs = program.function_defs().map(|f| f.name.clone()).collect();
    let uses = collection_global_uses(program, &funcs);
    let mut census = take_census(program);
    for sites in census.fns.values_mut() {
        sites.calls.clear();
    }
    let mut imports = HashSet::new();
    let mut root_uses = BTreeMap::new();
    let roots = std::iter::once(program.statements.as_slice()).chain(
        program
            .handlers()
            .filter(|(kind, _)| *kind != HandlerKind::Err)
            .map(|(_, body)| body),
    );
    for body in roots {
        collect_scope_names(body, &mut imports);
        crate::ir::walk_scoped_stmts(body, "", &mut |stmt, owner| {
            record_root_access(stmt, owner, &globals, &funcs, &mut root_uses, &mut census);
        });
    }
    imports.extend(root_uses.into_keys());
    imports.extend(
        census
            .fns
            .iter()
            .filter(|(_, sites)| !sites.calls.is_empty())
            .flat_map(|(name, _)| uses[name].keys().cloned()),
    );
    imports
}

fn record_root_access(
    stmt: &Statement,
    owner: &str,
    globals: &HashSet<String>,
    funcs: &HashSet<String>,
    uses: &mut BTreeMap<String, GlobalAccess>,
    census: &mut Census,
) {
    if !owner.is_empty() || matches!(stmt.kind, StmtKind::Function(_)) {
        return;
    }
    record_global_accesses(stmt, "", globals, funcs, uses);
    census.record_stmt(stmt, "");
}

/// DD#100's non-aliasing contract is static and independent of taint.
/// Resolved local names cannot collide with globals. Each function's footprint
/// includes every definition and every reachable callee, without call contexts.
fn collection_global_uses(program: &Program, funcs: &HashSet<String>) -> CollectionGlobalUses {
    let globals = crate::bindings::global_names(program);
    let mut direct = CollectionGlobalUses::new();
    for f in program.function_defs() {
        let uses = direct.entry(f.name.clone()).or_default();
        walk_stmt_tree(&f.body, &mut |stmt| {
            record_global_accesses(stmt, &f.name, &globals, funcs, uses);
        });
    }
    let census = take_census(program);
    direct
        .keys()
        .map(|name| {
            (
                name.clone(),
                reachable_global_accesses(name, &direct, &census.callees),
            )
        })
        .collect()
}

fn record_global_accesses(
    stmt: &Statement,
    function: &str,
    globals: &HashSet<String>,
    funcs: &HashSet<String>,
    uses: &mut BTreeMap<String, GlobalAccess>,
) {
    let mut names = HashSet::new();
    collect_reads(std::slice::from_ref(stmt), &mut names);
    stmt_written_names(stmt, &mut |name| {
        names.insert(name.to_string());
    });
    if let StmtKind::Command(c) = &stmt.kind {
        names.extend(attest_retag_target(c).map(str::to_string));
        collection_identity_uses(c, funcs, &mut names);
    }
    for name in names.intersection(globals) {
        uses.insert(
            name.clone(),
            GlobalAccess {
                function: function.to_string(),
                span: stmt.span,
            },
        );
    }
}

/// Identity forwarding and removal need not read a value, but still name the
/// collection. An external or builtin's `=name` argument remains a literal.
fn collection_identity_uses(c: &Command, funcs: &HashSet<String>, names: &mut HashSet<String>) {
    let head = expr_literal_str(&c.name);
    if funcs.contains(head) {
        names.extend(collection_args(&c.args));
    }
    if head == "unset" {
        names.extend(
            crate::ir::unset_targets(c)
                .into_iter()
                .flatten()
                .map(|target| target.name.to_string()),
        );
    }
}

fn reachable_global_accesses(
    name: &str,
    direct: &CollectionGlobalUses,
    callees: &HashMap<String, BTreeSet<String>>,
) -> BTreeMap<String, GlobalAccess> {
    let mut uses = BTreeMap::new();
    let mut seen = HashSet::new();
    let mut pending = vec![name];
    while let Some(current) = pending.pop() {
        if !seen.insert(current) {
            continue;
        }
        uses.extend(direct[current].clone());
        pending.extend(
            callees
                .get(current)
                .into_iter()
                .flatten()
                .map(String::as_str),
        );
    }
    uses
}

/// Bulk-fill targets (`read a`, `argv N a`, `mapfile a`, `matchall … a`)
/// introduce a collection without an `array` keyword, so they count as
/// declarations for "is this name a collection".
fn collect_bulk_targets(stmts: &[Statement], set: &mut HashSet<String>) {
    for stmt in stmts {
        if let StmtKind::Command(c) = &stmt.kind {
            collect_read_targets(c, set);
        }
        for body in stmt.child_bodies() {
            collect_bulk_targets(body, set);
        }
    }
}

/// `in_function`: whether a named function encloses `stmts`, so that `args`
/// is bound.
fn check_call_args_in(
    stmts: &[Statement],
    cx: &CallArgCx,
    in_function: bool,
    diags: &mut Vec<Diagnostic>,
) {
    for stmt in stmts {
        check_stmt_call_args(stmt, cx, in_function, diags);
        // DD#100: a call inside `$( … )` is still a call — `child_bodies()`
        // yields a capture's producer, so the ordinary recursion reaches it.
        let in_function = in_function || matches!(stmt.kind, StmtKind::Function(_));
        for body in stmt.child_bodies() {
            check_call_args_in(body, cx, in_function, diags);
        }
    }
}

fn check_stmt_call_args(
    stmt: &Statement,
    cx: &CallArgCx,
    in_function: bool,
    diags: &mut Vec<Diagnostic>,
) {
    if let StmtKind::Command(c) = &stmt.kind {
        check_one_call_args(c, stmt.span, cx, in_function, diags);
    }
    crate::resolve::walk_arith_call_sites(
        stmt,
        &|name| cx.int_funcs.contains(name),
        &mut |node, name| check_slot_arity(name, 0, node.span, true, cx, diags),
    );
}

fn check_one_call_args(
    c: &Command,
    span: Span,
    cx: &CallArgCx,
    in_function: bool,
    diags: &mut Vec<Diagnostic>,
) {
    let fname = expr_literal_str(&c.name);
    if !cx.funcs.contains(fname) {
        return; // not a user-function call — `=a` is an ordinary word
    }
    check_scalars_first(c, span, cx.named_funcs.contains(fname), diags);
    let passed = collection_args(&c.args);
    check_slot_count(fname, passed.len(), span, diags);
    for name in &passed {
        check_slot_operand(name, span, cx, in_function, diags);
    }
    check_slot_arity(fname, passed.len(), span, false, cx, diags);
    check_distinct_slots(fname, &passed, span, diags);
    check_slot_global_overlap(fname, &passed, span, &cx.global_uses[fname], diags);
}

fn check_distinct_slots(fname: &str, passed: &[String], span: Span, diags: &mut Vec<Diagnostic>) {
    let mut first = HashMap::new();
    for (index, name) in passed.iter().enumerate() {
        let previous = *first.entry(name).or_insert(index);
        if previous != index {
            diags.push(Diagnostic::error_span(
                span,
                "SB5099",
                format!(
                    "`{fname}` passes collection `{name}` more than once \
                     (collection arguments {} and {}); slots must have distinct \
                     identities (DD#100)",
                    previous + 1,
                    index + 1,
                ),
            ));
        }
    }
}

fn check_slot_global_overlap(
    fname: &str,
    passed: &[String],
    span: Span,
    uses: &BTreeMap<String, GlobalAccess>,
    diags: &mut Vec<Diagnostic>,
) {
    for name in passed {
        if let Some(access) = uses.get(name) {
            diags.push(Diagnostic::error_span(
                span,
                "SB5099",
                format!(
                    "`{fname}` is passed collection `{name}` but also accesses \
                     global `{name}` in `{}` at {}:{}; use only the slot or a \
                     forwarded slot throughout the call (DD#100)",
                    access.function, access.span.line, access.span.col,
                ),
            ));
        }
    }
}

/// Part C: every collection argument comes after every scalar one. A `named`
/// callee binds its leading scalars to its parameters (DD#141 rule 3), so its
/// source positions are not `args` indices.
fn check_scalars_first(c: &Command, span: Span, named: bool, diags: &mut Vec<Diagnostic>) {
    let why = if named {
        "the call's leading words bind its named parameters and the rest are \
         its `args` (DD#141 rule 3)"
    } else {
        "a call's source position is its `args` index"
    };
    if let Some(before) = collection_before_scalar(&c.args) {
        diags.push(Diagnostic::error_span(
            span,
            "SB5066",
            format!(
                "a scalar argument follows the collection argument \
                 `={before}` — list the scalars first (DD#100 Part C), so \
                 that {why}"
            ),
        ));
    }
}

/// The latest collection argument before the first scalar that follows one.
fn collection_before_scalar(args: &[Expr]) -> Option<String> {
    let mut seen = None;
    for arg in args {
        match collection_arg_name(arg) {
            Some(n) => seen = Some(n),
            None if seen.is_some() => return seen,
            None => {}
        }
    }
    None
}

fn check_slot_count(fname: &str, passed: usize, span: Span, diags: &mut Vec<Diagnostic>) {
    if passed <= MAX_COLLECTION_SLOTS {
        return;
    }
    diags.push(Diagnostic::error_span(
        span,
        "SB5066",
        format!(
            "`{fname}` is passed {passed} collections, but a function has only \
             {MAX_COLLECTION_SLOTS} slots (`A`..`E`)"
        ),
    ));
}

/// The passed name must be a collection: a declared/filled one, or a slot the
/// enclosing function itself received (`fn g { f =A }`).
///
/// `args` is neither. Outside a function it names nothing, which SB5024
/// (`check_unbound_inputs`) reports; inside one it cannot be declared, so the
/// general advice below would be untakeable.
fn check_slot_operand(
    name: &str,
    span: Span,
    cx: &CallArgCx,
    in_function: bool,
    diags: &mut Vec<Diagnostic>,
) {
    if name == "args" {
        diags.extend(args_slot_operand_diag(span, in_function));
        return;
    }
    if cx.colls.contains(name)
        || is_collection_slot(name)
        || read_sink_answers(name, cx.funcs.contains(name))
    {
        return;
    }
    diags.push(Diagnostic::error_span(
        span,
        "SB5066",
        format!(
            "`={name}` passes a collection, but `{name}` is not one — declare it \
             `array {name}=(…)` / `map {name}=(…)`, or pass a scalar as an \
             ordinary argument"
        ),
    ));
}

/// `=args` inside a function passes its own argument array, which no slot
/// receives; a top-level `=args` is SB5024's, so this says nothing there.
fn args_slot_operand_diag(span: Span, in_function: bool) -> Option<Diagnostic> {
    in_function.then(|| {
        Diagnostic::error_span(
            span,
            "SB5066",
            "`=args` passes the function's own argument array, which is not a \
             collection argument — copy it into one (`array a=(@args)`) and pass `=a`"
                .to_string(),
        )
    })
}

/// A slot the callee uses must actually be filled — an unbound slot read as an
/// empty collection, so `$(len A)` silently returned 0.
fn check_slot_arity(
    fname: &str,
    passed: usize,
    span: Span,
    arithmetic: bool,
    cx: &CallArgCx,
    diags: &mut Vec<Diagnostic>,
) {
    let Some(u) = cx.usage.get(fname) else { return };
    let needed = u.arity();
    if passed >= needed {
        return;
    }
    let advice = if arithmetic {
        "capture the call with its collection arguments in `$(...)` first, \
         then use the integer in arithmetic"
    } else {
        "pass it with `=name`"
    };
    diags.push(Diagnostic::error_span(
        span,
        "SB5066",
        format!(
            "`{fname}` uses collection slot `{}` but this call passes {passed} \
             collection{} — {advice}",
            collection_slot_name(needed - 1),
            if passed == 1 { "" } else { "s" }
        ),
    ));
}

/// Static summary facts and the current body's return and diagnostic state.
#[derive(Clone, Copy)]
struct SlotCx<'a> {
    scratch: &'a crate::scratch::Bindings,
    /// DD#98 `_` binders, by their bound spellings.
    discards: &'a HashSet<String>,
    map_names: &'a HashSet<String>,
    interface: &'a HashSet<String>,
    fns: &'a HashMap<String, CallSites>,
    output: &'a crate::output_taint::OutputTaint,
    output_sites: &'a HashMap<String, BTreeSet<Site>>,
    input_observations: &'a InputObservations,
    summaries: &'a HashMap<String, FnSummary>,
    fname: &'a str,
    body: &'a BodyCx,
    log: Option<&'a SiteLog>,
    stdin: &'a Origins,
    pipe_reader: Option<&'a Origins>,
    failed_attests: &'a [String],
    terminal_live: bool,
    signal_pairs: &'a RefCell<HashSet<(Span, Span)>>,
    attempts: &'a crate::transform::AttemptSites,
    attempting: bool,
    handled: bool,
    flow_live: bool,
    condition_abort: Option<&'a RefCell<Option<Tainted>>>,
    /// Set while `stmt_taints` is measuring one statement's taint effect. It
    /// suppresses the nested measurement, which would otherwise double the
    /// walk at every level of nesting.
    probing: bool,
}

impl SlotCx<'_> {
    fn record_input(&self, source: NodeSource, kind: InputObservationKind) {
        let Some(id) = source.id else {
            return;
        };
        let observation = InputObservation { source, kind };
        let mut sites = self.input_observations.borrow_mut();
        let contexts = sites.entry(id).or_default();
        if !contexts.contains(&observation) {
            contexts.push(observation);
        }
    }

    fn record_abort(&self, tainted: &Tainted) {
        if self.flow_live {
            merge_abort(&mut self.body.aborts.borrow_mut(), tainted.clone());
        }
    }

    fn restart_scratch(&self, name: &str, tainted: &mut Tainted) {
        if self.scratch.contains(name) {
            tainted.remove(name);
        }
    }

    /// A clean write over the whole binding. What it overwrote is gone, so a
    /// refused write (DD#128 rule 9) is reported once, not again at each later
    /// write; in a caught attest's failure branch it resolves the subject.
    fn replace_clean(&self, name: &str, tainted: &mut Tainted) {
        tainted.discharge(name);
        if self.failed_attests.iter().any(|subject| subject == name) {
            tainted.remove(name);
        }
    }

    /// Whether `name` was declared as a map (`map m` / `declare -A m`).
    fn is_map(&self, name: &str) -> bool {
        self.map_names.contains(name)
    }

    /// The acquisitions `name`'s own output reaches, when they are two or
    /// more: an attest at each could judge it differently, so the function
    /// owns its output (DD#127, SB5100).
    fn shared_output_sites(&self, name: &str) -> Option<&BTreeSet<Site>> {
        self.output_sites.get(name).filter(|sites| sites.len() > 1)
    }
}

/// The names declared as maps anywhere in the program (DD#61 `map m`).
fn collect_map_names(program: &Program) -> HashSet<String> {
    let mut kinds = HashMap::new();
    for block in program_blocks(program) {
        crate::type_check::collect_collection_kinds(block, &mut kinds);
    }
    kinds
        .into_iter()
        .filter(|(_, is_map)| *is_map)
        .map(|(name, _)| name)
        .collect()
}

// ── DD#127: global/slot taint across function boundaries ─────────

#[derive(Default)]
struct CallSites {
    calls: Vec<Span>,
    int_fn: bool,
}

#[derive(Default)]
struct Census {
    fns: HashMap<String, CallSites>,
    callees: HashMap<String, BTreeSet<String>>,
    /// The functions called from the top level, EXIT or ERR.
    roots: BTreeSet<String>,
    /// The functions whose bodies call themselves, which `callees` omits.
    self_calls: BTreeSet<String>,
}

impl Census {
    fn record_call(&mut self, owner: &str, name: &str, span: Span) {
        if owner == name {
            self.self_calls.insert(name.to_string());
            return;
        }
        let Some(sites) = self.fns.get_mut(name) else {
            return;
        };
        sites.calls.push(span);
        let called = if owner.is_empty() {
            &mut self.roots
        } else {
            self.callees.entry(owner.to_string()).or_default()
        };
        called.insert(name.to_string());
    }

    /// The functions a chain of calls reaches from the top level, EXIT or ERR.
    fn reached(&self) -> HashSet<&str> {
        let mut reached = HashSet::new();
        let mut pending: Vec<&str> = self.roots.iter().map(String::as_str).collect();
        while let Some(name) = pending.pop() {
            if reached.insert(name) {
                pending.extend(
                    self.callees
                        .get(name)
                        .into_iter()
                        .flatten()
                        .map(String::as_str),
                );
            }
        }
        reached
    }

    /// The functions whose bodies call `name`, in name order.
    fn callers_of(&self, name: &str) -> BTreeSet<&str> {
        self.callees
            .iter()
            .filter(|(_, called)| called.contains(name))
            .map(|(owner, _)| owner.as_str())
            .collect()
    }

    fn record_stmt(&mut self, stmt: &Statement, owner: &str) {
        if let StmtKind::Command(c) = &stmt.kind {
            self.record_call(owner, expr_literal_str(&c.name), stmt.span);
        }
        let mut names = Vec::new();
        crate::resolve::walk_arith_value_calls(
            stmt,
            &|name| is_int_fn(name, &self.fns),
            &mut |name| names.push(name.to_string()),
        );
        for name in names {
            self.record_call(owner, &name, stmt.span);
        }
    }
}

fn take_census(program: &Program) -> Census {
    let mut census = Census::default();
    for f in program.function_defs() {
        let sites = census.fns.entry(f.name.clone()).or_default();
        sites.int_fn |= matches!(f.return_type, VarType::Int);
    }
    for block in program_blocks(program) {
        crate::ir::walk_scoped_stmts(block, "", &mut |stmt, owner| {
            census.record_stmt(stmt, owner);
        });
    }
    census
}

fn is_int_fn(name: &str, fns: &HashMap<String, CallSites>) -> bool {
    fns.get(name).is_some_and(|sites| sites.int_fn)
}

#[derive(Default)]
struct TaintEffects {
    gens: Tainted,
    flows: HashMap<String, HashSet<String>>,
    origin_flows: HashMap<String, HashSet<String>>,
    /// DD#128 rule 9: the outputs still holding each input's undisposed
    /// acquisition — the callee neither disposed of it nor replaced it.
    pending_flows: HashMap<String, HashSet<String>>,
}

impl TaintEffects {
    fn new(mut gens: Tainted, interface: &HashSet<String>) -> Self {
        gens.retain(|name| interface.contains(name));
        Self {
            gens,
            ..Self::default()
        }
    }

    fn record_input(&mut self, name: &str, state: &Tainted, interface: &HashSet<String>) {
        self.flows.insert(
            name.to_string(),
            state
                .intersection(interface)
                .filter(|out| out.as_str() == name || !self.gens.contains(*out))
                .cloned()
                .collect(),
        );
        self.origin_flows.insert(
            name.to_string(),
            state
                .intersection(interface)
                .filter(|out| state.origins(out).contains(&TaintOrigin::Incoming))
                .cloned()
                .collect(),
        );
        self.pending_flows.insert(
            name.to_string(),
            state
                .intersection(interface)
                .filter(|out| state.holds_incoming(out))
                .cloned()
                .collect(),
        );
    }

    fn merge(&mut self, other: Self) {
        self.gens.extend(other.gens);
        merge_keyed(&mut self.flows, other.flows);
        merge_keyed(&mut self.origin_flows, other.origin_flows);
        merge_keyed(&mut self.pending_flows, other.pending_flows);
    }
}

/// Union two per-name maps, name by name.
fn merge_keyed<C, T>(target: &mut HashMap<String, C>, other: HashMap<String, C>)
where
    C: Default + Extend<T> + IntoIterator<Item = T>,
{
    for (name, items) in other {
        target.entry(name).or_default().extend(items);
    }
}

fn merge_abort(target: &mut Option<Tainted>, state: Tainted) {
    match target {
        Some(old) => old.extend(state),
        None => *target = Some(state),
    }
}

#[derive(Default)]
pub(crate) struct FnSummary {
    returns: bool,
    normal: TaintEffects,
    aborted: Option<TaintEffects>,
    reads: HashMap<String, Vec<Diagnostic>>,
    /// DD#128 rule 9: the writes over each input that arrived undisposed.
    /// Relayed only where the actual still owes its acquisition; a disposed
    /// one may be written.
    overwrites: HashMap<String, Vec<Diagnostic>>,
    origin_reads: HashMap<String, Vec<Diagnostic>>,
    stdin_reads: Vec<Diagnostic>,
    pub(crate) stdout: OutputPaths,
    terminals: TerminalLog,
    exit_flows: HashMap<String, Vec<TerminalEntry>>,
}

impl FnSummary {
    fn merge(&mut self, other: Self) {
        self.returns |= other.returns;
        self.normal.merge(other.normal);
        match (&mut self.aborted, other.aborted) {
            (Some(old), Some(aborted)) => old.merge(aborted),
            (target @ None, Some(aborted)) => *target = Some(aborted),
            (_, None) => {}
        }
        merge_keyed(&mut self.reads, other.reads);
        merge_keyed(&mut self.overwrites, other.overwrites);
        merge_keyed(&mut self.origin_reads, other.origin_reads);
        self.stdin_reads.extend(other.stdin_reads);
        self.stdout.extend(other.stdout);
        self.terminals.merge(other.terminals);
        merge_keyed(&mut self.exit_flows, other.exit_flows);
    }

    fn own_abandoned_taint(&mut self, owner: &str) {
        let Some(aborted) = &mut self.aborted else {
            return;
        };
        for name in aborted.gens.names.clone() {
            aborted.gens.add_origins(
                &name,
                Origins::from([TaintOrigin::Abandoned(owner.to_string())]),
            );
        }
    }
}

#[derive(Default)]
struct BodyCx {
    returns: RefCell<Tainted>,
    returned: Cell<bool>,
    aborts: RefCell<Option<Tainted>>,
    back_edges: RefCell<Tainted>,
    loops: RefCell<Vec<LoopExits>>,
    ownership: RefCell<Vec<(TaintOrigin, Diagnostic)>>,
    terminals: RefCell<TerminalLog>,
}

#[derive(Clone)]
struct TerminalEntry {
    span: Span,
    via: String,
    state: Tainted,
}

#[derive(Default)]
struct TerminalLog {
    sources: HashMap<String, (Span, String)>,
    exits: Vec<TerminalEntry>,
}

impl TerminalLog {
    fn merge(&mut self, other: Self) {
        for (name, site) in other.sources {
            self.sources.entry(name).or_insert(site);
        }
        for entry in other.exits {
            self.merge_entry(entry);
        }
    }

    fn merge_entry(&mut self, entry: TerminalEntry) {
        if let Some(old) = self
            .exits
            .iter_mut()
            .find(|old| old.span == entry.span && old.via == entry.via)
        {
            old.state.extend(entry.state);
        } else {
            self.exits.push(entry);
        }
    }
}

#[derive(Clone, Default)]
struct LoopExits {
    breaks: Tainted,
    continues: Option<Tainted>,
}

impl BodyCx {
    fn in_loop<T>(&self, walk: impl FnOnce() -> T) -> (T, LoopExits) {
        self.loops.borrow_mut().push(LoopExits::default());
        let result = walk();
        let exits = self
            .loops
            .borrow_mut()
            .pop()
            .expect("taint loop scopes must remain balanced");
        (result, exits)
    }

    fn defer_ownership(&self, origin: &TaintOrigin, site: &Diagnostic) {
        let obligation = (origin.clone(), site.clone());
        let mut pending = self.ownership.borrow_mut();
        if !pending.contains(&obligation) {
            pending.push(obligation);
        }
    }
}

#[derive(Default)]
struct SiteLog {
    next: Cell<usize>,
    last: RefCell<HashMap<String, (usize, Span, String)>>,
}

impl SiteLog {
    fn bump(&self) -> usize {
        let mark = self.next.get();
        self.next.set(mark + 1);
        mark
    }

    fn record(&self, name: &str, mark: usize, span: Span, via: &str) {
        let mut sites = self.last.borrow_mut();
        if sites.get(name).is_none_or(|old| old.0 <= mark) {
            sites.insert(name.to_string(), (mark, span, via.to_string()));
        }
    }

    fn site(&self, name: &str, fallback: Span) -> (Span, String) {
        self.last
            .borrow()
            .get(name)
            .map(|(_, span, via)| (*span, via.clone()))
            .unwrap_or_else(|| (fallback, "this statement".to_string()))
    }
}

struct BodyWalk {
    exit: Tainted,
    returns: bool,
    aborted: Option<Tainted>,
    diags: Vec<Diagnostic>,
    log: SiteLog,
    ownership: Vec<(TaintOrigin, Diagnostic)>,
    terminals: TerminalLog,
}

impl BodyWalk {
    fn ownership_reads(&self, origin: &TaintOrigin) -> Vec<Diagnostic> {
        self.ownership
            .iter()
            .filter(|(source, _)| source == origin)
            .map(|(_, diag)| diag.clone())
            .collect()
    }
}

struct SummaryBuilder<'a> {
    defs: HashMap<&'a str, Vec<&'a Function>>,
    callees: &'a HashMap<String, BTreeSet<String>>,
    base: SlotCx<'a>,
    done: HashMap<String, FnSummary>,
    started: HashSet<String>,
}

impl SummaryBuilder<'_> {
    fn build(&mut self, name: &str) {
        if self.done.contains_key(name) || !self.started.insert(name.to_string()) {
            return;
        }
        let callees: Vec<_> = self
            .callees
            .get(name)
            .into_iter()
            .flatten()
            .cloned()
            .collect();
        for callee in callees {
            self.build(&callee);
        }
        let mut summary = FnSummary::default();
        let cx = SlotCx {
            summaries: &self.done,
            ..self.base
        };
        for f in &self.defs[name] {
            summary.merge(summarise_def(f, &cx));
        }
        self.done.insert(name.to_string(), summary);
    }
}

fn build_summaries(
    program: &Program,
    census: &Census,
    base: &SlotCx,
) -> HashMap<String, FnSummary> {
    let mut builder = SummaryBuilder {
        defs: HashMap::new(),
        callees: &census.callees,
        base: *base,
        done: HashMap::new(),
        started: HashSet::new(),
    };
    for f in program.function_defs() {
        builder.defs.entry(&f.name).or_default().push(f);
    }
    let names: BTreeSet<_> = builder.defs.keys().copied().collect();
    for name in names {
        builder.build(name);
    }
    builder.done
}

fn summarise_def(f: &Function, cx: &SlotCx) -> FnSummary {
    let base = walk_body(f, Tainted::default(), cx);
    let mut stdout = cx.output.paths(&f.body, &|name| {
        cx.summaries.get(name).map(|summary| summary.stdout.clone())
    });
    if cx.shared_output_sites(&f.name).is_some() {
        stdout.owned_by(&f.name);
    }
    let mut summary = FnSummary {
        returns: base.returns,
        normal: TaintEffects::new(base.exit.clone(), cx.interface),
        aborted: base
            .aborted
            .clone()
            .map(|state| TaintEffects::new(state, cx.interface)),
        stdin_reads: base.ownership_reads(&TaintOrigin::Stdin),
        stdout,
        ..FnSummary::default()
    };
    summary.terminals = base.terminals;
    let names: BTreeSet<_> = cx.interface.iter().collect();
    for name in names {
        summarise_input(f, cx, name, &base.diags, &mut summary);
    }
    summary.own_abandoned_taint(&f.name);
    summary
}

fn summarise_input(
    f: &Function,
    cx: &SlotCx,
    name: &str,
    base_diags: &[Diagnostic],
    summary: &mut FnSummary,
) {
    let mut entry = Tainted::default();
    entry.replace(name, Origins::from([TaintOrigin::Incoming]));
    entry.acquire_incoming(name);
    let walk = walk_body(f, entry, cx);
    summary.normal.record_input(name, &walk.exit, cx.interface);
    if let Some(aborted) = &mut summary.aborted {
        aborted.record_input(
            name,
            walk.aborted
                .as_ref()
                .expect("taint inputs cannot remove an abnormal control-flow path"),
            cx.interface,
        );
    }
    summary.origin_reads.insert(
        name.to_string(),
        walk.ownership_reads(&TaintOrigin::Incoming),
    );
    let mut reads = inherited_attest_requirements(&walk, name, "body");
    let (overwrites, others): (Vec<_>, Vec<_>) = diag_difference(walk.diags, base_diags)
        .into_iter()
        .partition(|diag| diag.code == "SB5114");
    reads.extend(others);
    summary.reads.insert(name.to_string(), reads);
    summary.overwrites.insert(name.to_string(), overwrites);
    summary
        .exit_flows
        .insert(name.to_string(), walk.terminals.exits);
}

fn walk_body(f: &Function, mut entry: Tainted, cx: &SlotCx) -> BodyWalk {
    loop {
        let (walk, back) = walk_scope(&f.body, &f.name, &entry, cx);
        if back.is_subset(&entry) {
            return walk;
        }
        entry.extend(back);
    }
}

fn walk_scope(
    stmts: &[Statement],
    fname: &str,
    entry: &Tainted,
    cx: &SlotCx,
) -> (BodyWalk, Tainted) {
    let body = BodyCx::default();
    let log = SiteLog::default();
    let input = Origins::from([TaintOrigin::Stdin]);
    let inner = SlotCx {
        fname,
        body: &body,
        log: Some(&log),
        probing: false,
        stdin: &input,
        pipe_reader: None,
        failed_attests: &[],
        handled: false,
        attempting: false,
        condition_abort: None,
        flow_live: true,
        ..*cx
    };
    let mut tainted = entry.clone();
    let mut diags = Vec::new();
    taint_block(stmts, &mut tainted, &JustTainted::new(), &inner, &mut diags);
    let mut exit = body.returns.take();
    let falls_through = taint_falls_through(stmts, &inner);
    if falls_through {
        exit.extend(tainted);
    }
    (
        BodyWalk {
            exit,
            returns: falls_through || body.returned.get(),
            aborted: body.aborts.take(),
            diags,
            log,
            ownership: body.ownership.take(),
            terminals: body.terminals.take(),
        },
        body.back_edges.take(),
    )
}

fn diag_difference(diags: Vec<Diagnostic>, baseline: &[Diagnostic]) -> Vec<Diagnostic> {
    let mut remaining: Vec<_> = baseline.iter().collect();
    diags
        .into_iter()
        .filter(|diag| match remaining.iter().position(|old| *old == diag) {
            Some(i) => {
                remaining.remove(i);
                false
            }
            None => true,
        })
        .collect()
}

fn as_function_def(stmt: &Statement) -> Option<(&Function, Span)> {
    match &stmt.kind {
        StmtKind::Function(f) => Some((f, stmt.span)),
        _ => None,
    }
}

fn check_function_def(f: &Function, span: Span, cx: &SlotCx) -> Vec<Diagnostic> {
    let base = walk_body(f, Tainted::default(), cx);
    let mut diags = base.diags.clone();
    report_escaping_taint(f, span, &base, cx, &mut diags);
    diags.sort_by(|a, b| (a.line, a.col, &a.message).cmp(&(b.line, b.col, &b.message)));
    diags
}

/// DD#127: a function attests its own taint before it returns. Only the
/// output it writes can leave untrusted; no global or slot carries it out.
fn report_escaping_taint(
    f: &Function,
    span: Span,
    walk: &BodyWalk,
    cx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    let names: BTreeSet<_> = walk.exit.intersection(cx.interface).collect();
    for name in names {
        let (site, via) = walk.log.site(name, span);
        diags.push(escaping_taint_diag(site, &f.name, name, &via));
    }
}

fn log_sites(
    log: &SiteLog,
    mark: usize,
    stmt: &Statement,
    before: &HashSet<String>,
    after: &HashSet<String>,
    taints: &JustTainted,
    interface: &HashSet<String>,
) {
    let via = site_via(stmt);
    for name in after.intersection(interface) {
        if taints.contains(name) || !before.contains(name) {
            log.record(name, mark, stmt.span, &via);
        }
    }
}

fn site_via(stmt: &Statement) -> String {
    match &stmt.stage_body().kind {
        StmtKind::ReturnProducer(inner) => site_via(inner),
        StmtKind::Command(c) => match expr_literal_str(&c.name) {
            "" => "this statement".to_string(),
            name => format!("`{name}`"),
        },
        StmtKind::Assignment(_) | StmtKind::Declaration(_) => "an assignment".to_string(),
        StmtKind::Pipeline(p) => p
            .commands
            .last()
            .map(site_via)
            .unwrap_or_else(|| "this statement".to_string()),
        StmtKind::For(_) => "a `for` binder".to_string(),
        _ => "this statement".to_string(),
    }
}

fn taint_call(
    c: &Command,
    name: &str,
    span: Span,
    tainted: &mut Tainted,
    cx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    match name {
        "exit" if cx.terminal_live => {
            let mut state = tainted.clone();
            state.retain(|name| cx.interface.contains(name));
            cx.body.terminals.borrow_mut().merge_entry(TerminalEntry {
                span,
                via: "explicit exit".to_string(),
                state,
            });
        }
        "return" => record_exit(tainted, is_self_tail_return(c, cx), cx),
        "break" | "continue" => record_loop_exit(c, name, span, tainted, cx),
        _ if cx.fns.contains_key(name) => {
            apply_call(name, &collection_args(&c.args), span, tainted, cx, diags);
        }
        _ => {}
    }
}

fn is_self_tail_return(c: &Command, cx: &SlotCx) -> bool {
    let [arg] = c.args.as_slice() else {
        return false;
    };
    let ExprKind::Arithmetic(arith) = &arg.kind else {
        return false;
    };
    is_int_fn(cx.fname, cx.fns) && arith_calls_self(arith, cx.fname)
}

fn arith_calls_self(mut arith: &ArithExpr, name: &str) -> bool {
    while let ArithExpr {
        kind: ArithExprKind::Paren(inner),
        ..
    } = arith
    {
        arith = inner;
    }
    match arith {
        ArithExpr {
            kind: ArithExprKind::FuncCall { name: callee, .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::Var(callee),
            ..
        } => callee == name,
        _ => false,
    }
}

fn record_exit(tainted: &Tainted, self_tail: bool, cx: &SlotCx) {
    if !cx.flow_live {
        return;
    }
    let target = if self_tail {
        &cx.body.back_edges
    } else {
        cx.body.returned.set(true);
        &cx.body.returns
    };
    target.borrow_mut().extend(tainted.clone());
}

fn record_loop_exit(c: &Command, name: &str, span: Span, tainted: &Tainted, cx: &SlotCx) {
    // SB5097 is emitted later in the same validation batch.
    if !cx.flow_live || loop_count_diag(name, c, span).is_some() {
        return;
    }
    let mut loops = cx.body.loops.borrow_mut();
    let levels = c.args.first().map(expr_literal_str);
    let Some(i) = crate::ir::loop_jump_index(levels, loops.len()) else {
        return;
    };
    let target = if name == "break" {
        &mut loops[i].breaks
    } else {
        loops[i].continues.get_or_insert_default()
    };
    target.extend(tainted.clone());
}

fn taint_return_producer(
    inner: &Statement,
    tainted: &mut Tainted,
    just: &JustTainted,
    cx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    let handled = SlotCx {
        handled: true,
        ..*cx
    };
    taint_block(std::slice::from_ref(inner), tainted, just, &handled, diags);
    if taint_falls_through(std::slice::from_ref(inner), cx) {
        record_exit(tainted, is_self_tail_producer(inner, cx.fname), cx);
    }
}

fn is_self_tail_producer(inner: &Statement, fname: &str) -> bool {
    let StmtKind::Command(c) = &inner.kind else {
        return false;
    };
    !fname.is_empty() && expr_literal_str(&c.name) == fname && collection_args(&c.args).is_empty()
}

fn apply_call(
    name: &str,
    passed: &[String],
    span: Span,
    tainted: &mut Tainted,
    cx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    let Some(summary) = cx.summaries.get(name).filter(|_| name != cx.fname) else {
        return;
    };
    let bindings = summary_bindings(summary, passed);
    let arrived = bindings
        .iter()
        .filter(|&(_, &actual)| tainted.contains(actual))
        .map(|(&formal, _)| formal.to_string())
        .collect();
    if !cx.probing {
        relay_reads(name, span, &arrived, summary, &bindings, diags);
        relay_overwrites(name, span, tainted, summary, &bindings, diags);
        relay_ownership(name, span, tainted, &bindings, cx, diags);
        if cx.terminal_live {
            apply_terminal_effects(name, span, summary, &bindings, &arrived, cx);
        }
    }
    if let Some(aborted) = &summary.aborted {
        let mut prefix = tainted.clone();
        apply_summary_effects(aborted, &bindings, &arrived, Some(cx.stdin), &mut prefix);
        cx.record_abort(&prefix);
    }
    apply_summary_effects(&summary.normal, &bindings, &arrived, None, tainted);
}

fn apply_terminal_effects(
    name: &str,
    span: Span,
    summary: &FnSummary,
    bindings: &SummaryBindings,
    arrived: &BTreeSet<String>,
    cx: &SlotCx,
) {
    let mut log = cx.body.terminals.borrow_mut();
    let via = format!("call to `{name}` at {}:{}", span.line, span.col);
    for (formal, (source, origin)) in &summary.terminals.sources {
        if let Some(actual) = bindings.get(formal.as_str()) {
            log.sources
                .entry((*actual).to_string())
                .or_insert_with(|| (*source, format!("{via}: {origin}")));
        }
    }
    let inherited = arrived
        .iter()
        .filter_map(|name| summary.exit_flows.get(name))
        .flatten();
    for entry in summary.terminals.exits.iter().chain(inherited) {
        let mut state = Tainted::default();
        extend_mapped_taint(&mut state, &entry.state, bindings);
        log.merge_entry(TerminalEntry {
            span: entry.span,
            via: format!("{via}: {}", entry.via),
            state,
        });
    }
}

type SummaryBindings<'a> = HashMap<&'a str, &'a str>;

/// DD#100 forbids accessing a passed global by name in the callee. Exclude its
/// unused identity flow: otherwise it would undo cleanup through the slot.
/// Command-call arity is checked separately; tolerate missing arguments here.
fn summary_bindings<'a>(summary: &'a FnSummary, passed: &'a [String]) -> SummaryBindings<'a> {
    summary
        .normal
        .flows
        .keys()
        .filter_map(|name| {
            let actual = match slot_index(name) {
                Some(index) => passed.get(index).map(String::as_str),
                None => (!passed.contains(name)).then_some(name.as_str()),
            }?;
            Some((name.as_str(), actual))
        })
        .collect()
}

/// A normal return carries none of the callee's own taint: SB5067 rejects
/// that at the definition. An abort can strand it, so the abort path passes
/// the call's stdin as `abandoned` and adds that taint, which
/// `own_abandoned_taint` has marked as the callee's.
fn apply_summary_effects(
    summary: &TaintEffects,
    bindings: &SummaryBindings,
    arrived: &BTreeSet<String>,
    abandoned: Option<&Origins>,
    tainted: &mut Tainted,
) {
    let before = tainted.clone();
    let replaced: HashSet<_> = bindings.values().copied().collect();
    tainted.retain(|name| !replaced.contains(name.as_str()));
    for name in arrived {
        extend_mapped_taint(tainted, &summary.flows[name], bindings);
    }
    if let Some(input) = abandoned {
        extend_mapped_taint(tainted, &summary.gens, bindings);
        extend_generator_origins(tainted, summary, bindings, input);
    }
    for name in arrived {
        let origins = before.origins(bindings[name.as_str()]);
        extend_mapped_origins(tainted, &summary.origin_flows[name], &origins, bindings);
    }
    extend_mapped_pending(tainted, summary, arrived, &before, bindings);
}

/// DD#128 rule 9: what each actual owed before the call, it still owes through
/// every output that holds its input undisposed.
fn extend_mapped_pending(
    tainted: &mut Tainted,
    summary: &TaintEffects,
    arrived: &BTreeSet<String>,
    before: &Tainted,
    bindings: &SummaryBindings,
) {
    for name in arrived {
        let owed = before.pending_sites(bindings[name.as_str()]);
        let outs = summary.pending_flows[name].iter();
        for actual in outs.filter_map(|out| bindings.get(out.as_str())) {
            tainted.add_pending(actual, &owed);
        }
    }
}

fn extend_mapped_taint(tainted: &mut Tainted, names: &HashSet<String>, bindings: &SummaryBindings) {
    for name in names {
        if let Some(actual) = bindings.get(name.as_str()) {
            tainted.insert(actual.to_string());
        }
    }
}

fn extend_generator_origins(
    tainted: &mut Tainted,
    summary: &TaintEffects,
    bindings: &SummaryBindings,
    input: &Origins,
) {
    let mapped =
        summary.gens.origins.iter().filter_map(|(name, origins)| {
            bindings.get(name.as_str()).map(|actual| (*actual, origins))
        });
    for (actual, origins) in mapped {
        let mut exported = origins.clone();
        if exported.remove(&TaintOrigin::Stdin) {
            exported.extend(input.iter().cloned());
        }
        tainted.add_origins(actual, exported);
    }
}

fn extend_mapped_origins(
    tainted: &mut Tainted,
    names: &HashSet<String>,
    origins: &Origins,
    bindings: &SummaryBindings,
) {
    for actual in names.iter().filter_map(|name| bindings.get(name.as_str())) {
        if tainted.contains(*actual) {
            tainted.add_origins(actual, origins.clone());
        }
    }
}

fn relay_ownership(
    callee: &str,
    span: Span,
    tainted: &Tainted,
    bindings: &SummaryBindings,
    cx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    let summary = &cx.summaries[callee];
    let names: BTreeSet<_> = bindings.keys().copied().collect();
    for name in names {
        relay_owned_reads(
            callee,
            span,
            &summary.origin_reads[name],
            &tainted.origins(bindings[name]),
            cx,
            diags,
        );
    }
    relay_owned_reads(callee, span, &summary.stdin_reads, cx.stdin, cx, diags);
}

fn relay_owned_reads(
    callee: &str,
    span: Span,
    reads: &[Diagnostic],
    origins: &Origins,
    cx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    for site in reads {
        let relayed = Diagnostic::error_span(
            span,
            site.code,
            format!(
                "`{callee}`, called here, reports at {}:{}: {}",
                site.line, site.col, site.message
            ),
        );
        report_output_ownership(origins, &relayed, cx, diags);
    }
}

fn relay_reads(
    fname: &str,
    span: Span,
    arrived: &BTreeSet<String>,
    summary: &FnSummary,
    bindings: &SummaryBindings,
    diags: &mut Vec<Diagnostic>,
) {
    for name in arrived {
        let reads = summary.reads.get(name).into_iter().flatten();
        let held = format!("`{}` tainted", bindings[name.as_str()]);
        diags.extend(reads.map(|diag| relayed(fname, span, &held, diag)));
    }
}

/// DD#128 rule 9: a callee's writes over an input are refused at each call
/// whose actual still owes an acquisition.
fn relay_overwrites(
    fname: &str,
    span: Span,
    tainted: &Tainted,
    summary: &FnSummary,
    bindings: &SummaryBindings,
    diags: &mut Vec<Diagnostic>,
) {
    let owing: BTreeMap<_, _> = bindings
        .iter()
        .filter(|&(_, &actual)| tainted.is_pending(actual))
        .collect();
    for (formal, actual) in owing {
        let writes = summary.overwrites.get(*formal).into_iter().flatten();
        let held = format!(
            "`{actual}` undisposed ({})",
            pending_text(&tainted.pending_sites(actual), span)
        );
        diags.extend(writes.map(|diag| relayed(fname, span, &held, diag)));
    }
}

fn relayed(fname: &str, span: Span, held: &str, diag: &Diagnostic) -> Diagnostic {
    Diagnostic::error_span(
        span,
        diag.code,
        format!(
            "`{fname}`, called here with {held}, reports at {}:{}: {}",
            diag.line, diag.col, diag.message
        ),
    )
}

fn taint_arith_calls(
    stmt: &Statement,
    tainted: &mut Tainted,
    cx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    crate::resolve::walk_arith_value_calls(stmt, &|name| is_int_fn(name, cx.fns), &mut |name| {
        taint_value_call(name, stmt.span, tainted, cx, diags)
    });
}

fn taint_expr_arith_calls(
    expr: &Expr,
    span: Span,
    tainted: &mut Tainted,
    cx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    crate::resolve::walk_expr_arith_value_calls(
        expr,
        &|name| is_int_fn(name, cx.fns),
        &mut |name| taint_value_call(name, span, tainted, cx, diags),
    );
}

/// A value call may be skipped, and an earlier operand may read its entry
/// state. Without an ordered expression walk, only its taints may escape.
fn taint_value_call(
    name: &str,
    span: Span,
    tainted: &mut Tainted,
    cx: &SlotCx,
    diags: &mut Vec<Diagnostic>,
) {
    let mut after = tainted.clone();
    apply_call(name, &[], span, &mut after, cx, diags);
    tainted.extend(after);
}

fn escaping_taint_diag(span: Span, fname: &str, target: &str, via: &str) -> Diagnostic {
    let kind = if is_collection_slot(target) {
        "collection slot"
    } else {
        "global"
    };
    Diagnostic::error_span(
        span,
        "SB5067",
        format!(
            "`{fname}` leaves the {kind} `{target}` tainted via {via} — \
             taint may not escape a function body (DD#127), so that a reader \
             can see where external data enters. Attest it here, in the \
             statement immediately below (`attest … [[ … ]]`), or fill a \
             local, attest that, and assign the clean value to `{target}`"
        ),
    )
}

// ── DD#100: collection parameters — `=name` at the call site, `A`..`E` in
// the callee ────────────────────────────────────────────────────────────────

/// SB5065: `A`..`E` are the reserved collection-parameter slots (DD#100).
///
/// They copy the `args` precedent (DD#75 §5 / DD#81): compiler-managed,
/// per-function, never declarable as a user variable. Two rules:
///
/// - **Top level has no slots.** A slot names a collection the *caller*
///   passed, so outside a function it names nothing — rejected exactly as
///   `args`/`$1` are (SB5024). Left to fall through, a top-level slot read
///   reached SB5039 ("introduced nowhere … declare it"), whose advice can't
///   be followed because declaring it is itself an error.
/// - **A slot's identity can't be rebound.** Declarations and scalar
///   replacements are forbidden. Well-typed collection assignments, cell
///   writes and fillers update the caller's collection through that identity.
///
/// The first rule is `check_unbound_inputs`', from the resolver's record of
/// every slot occurrence outside a function; this pass owns the second.
pub fn check_collection_slots(program: &Program) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for block in program_blocks(program) {
        crate::ir::walk_scoped_stmts(block, "", &mut |stmt, in_fn| {
            if !in_fn.is_empty() {
                slot_rebind(stmt, &mut diags);
            }
        });
    }
    diags
}

/// Collection-valued assignments inside functions need their inferred kinds.
fn slot_rebind(stmt: &Statement, diags: &mut Vec<Diagnostic>) {
    match &stmt.kind {
        StmtKind::Assignment(a) => {
            diags.extend(slot_assignment_rebind_diag(a, stmt.span));
        }
        // A declaration never carries an index, so every name it binds is a
        // whole-name rebind of the slot.
        StmtKind::Declaration(d) => {
            for a in &d.assignments {
                flag_slot_rebind(&a.name, stmt.span, diags);
            }
        }
        _ => {}
    }
}

fn slot_assignment_rebind_diag(a: &Assignment, span: Span) -> Option<Diagnostic> {
    if !is_collection_slot(&a.name) {
        return None;
    }
    if a.index.is_some()
        || matches!(a.value.kind, ExprKind::Array(_) | ExprKind::AssocArray(_))
        || is_named_array_splat(&a.value)
    {
        return None;
    }
    Some(slot_rebind_diag(&a.name, span))
}

/// A declaration always attempts to rebind a slot's identity.
fn flag_slot_rebind(name: &str, span: Span, diags: &mut Vec<Diagnostic>) {
    if is_collection_slot(name) {
        diags.push(slot_rebind_diag(name, span));
    }
}

fn slot_rebind_diag(name: &str, span: Span) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5065",
        format!(
            "`{name}` is a reserved collection-parameter slot — it names the \
             collection a caller passed as `={{name}}`, so it can't be declared or \
             replaced with a scalar. Use a well-typed collection assignment, \
             `{name}[i]=…` or `read {name}`, or \
             use a differently named local"
        ),
    )
}

fn slot_toplevel_diag(name: &str, span: Span) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5065",
        format!(
            "`{name}` is a function-local collection-parameter slot — it does not \
             exist at top level, where there is no caller to have passed a \
             collection. Name the collection directly"
        ),
    )
}

/// SB5062: `len` / `join` / `keys` resolve their operand as a variable NAME.
/// Any other spelling was rendered by `expr_to_string` — a source-text
/// formatter, quotes and all — and the resulting text looked up as if it were
/// a name. (`expr_to_string` has since been narrowed to `literal_name_of`,
/// which ICEs rather than render — but the rule is what keeps it unreached.)
/// That silently found nothing (`len "$s"` read as **0**, `join "a"`
/// as empty, and the operand was not even counted as a read) or produced a
/// bogus name that crashed codegen (`keys @m` → `ICE: undefined arrlen:
/// ${marrvals}`). Accept only what each builtin can actually resolve.
///
/// The accepted sets differ per builtin because their resolutions differ, not
/// by preference: `keys` needs the map itself, and a splat or `$m` carries
/// values, which have no keys.
///
/// Every command is checked, in every body and position. Only the head of a
/// `$( … )` used to be, which missed the `keys m k` fill form wherever it
/// stood: `keys @m k` reached type check with no name at all, and `keys 1 k`
/// was called "not a map" rather than not a name.
///
/// A `keys` repair that quotes the operand back is advice only if that operand
/// can have keys, on the terms SB5025 and SB5073 give a bare one: a map gets
/// the repair, a function's slot gets it with the condition its calls must
/// meet, and any other name gets only the reason. The program is bound, so
/// [`SplatCx`]'s program-wide kinds answer for every local by its own binding.
pub fn check_operand_spelling(
    program: &Program,
    names: &crate::bindings::SourceNames,
) -> Vec<Diagnostic> {
    let mut cx = SplatCx::new(program, names);
    for body in program.bodies() {
        crate::ir::walk_scoped_stmts(body, "", &mut |stmt, in_fn| {
            cx.in_function = !in_fn.is_empty();
            if let StmtKind::Command(c) = &stmt.kind {
                flag_operand_spelling(c, &mut cx);
            }
            crate::ir::walk_own_arith_roots(stmt, &mut |a| flag_sexpr_operand_spelling(a, &mut cx));
        });
    }
    cx.diags
}

/// The sexpr spelling answers to the same rule as the command. The transform
/// lowers `(len X)` by rebuilding the `Command` `len X` and handing it to the
/// ordinary builder, so this rebuilds it with the transform's own function, as
/// type check's `check_sexpr_intrinsic_operands` does. Only the command was
/// checked: `(len $1)`, `(len 3)` and `(len ${a[0]})` reached lowering and
/// ICEd, where `$(len $1)` was SB5062.
fn flag_sexpr_operand_spelling(a: &ArithExpr, cx: &mut SplatCx) {
    use crate::transform::expr_handlers::{is_arith_int_intrinsic, reconstruct_intrinsic_command};
    walk_arith_funccalls(a, &mut |name, args| {
        if !is_arith_int_intrinsic(name) {
            return;
        }
        let Some(mut cmd) = reconstruct_intrinsic_command(name, args) else {
            return;
        };
        // A rebuilt operand has no position; an arith node's is its root's.
        for (arg, from) in cmd.args.iter_mut().zip(args) {
            arg.span = from.span;
        }
        flag_operand_spelling(&cmd, cx);
    });
}

fn flag_operand_spelling(c: &Command, cx: &mut SplatCx) {
    let builtin = expr_literal_str(&c.name);
    let Some(arg) = c.args.first() else {
        return;
    };
    let Some(advice) = operand_spelling_advice(builtin, classify_operand(arg), c, cx) else {
        return;
    };
    cx.diags.push(Diagnostic::error_span(
        arg.span,
        "SB5062",
        format!(
            "`{builtin}` resolves its operand as a variable name, and does not \
             resolve this spelling{advice}"
        ),
    ));
}

/// What SB5062 says after its complaint: the spelling to use instead, or, for
/// a `keys` operand that can have no keys in any spelling, why not.
fn operand_spelling_advice(
    builtin: &str,
    form: OperandForm,
    c: &Command,
    cx: &SplatCx,
) -> Option<String> {
    let advice = match (builtin, form) {
        // `len $a` is no name either, but SB5064 (a collection) or SB4030 (a
        // scalar) reports it with the specific repair.
        ("len", OperandForm::Other) => "a collection name (`len a`)".to_string(),
        ("join", OperandForm::Dollar(n)) => {
            format!("a collection name (`join {n} SEP`) — a builtin takes the name")
        }
        // DD#100 Part D: a builtin's name operand takes a bare name and no
        // splat. `join @a SEP` and `join a SEP` were exact synonyms, and
        // likewise `len @a` / `len a` — the sigil asked for values that were
        // then immediately re-joined or re-counted. One spelling per question.
        ("join", OperandForm::Splat(n)) => {
            format!("a collection name (`join {n} SEP`) — a builtin takes the name, not a splat")
        }
        ("len", OperandForm::Splat(n)) => {
            format!("a collection name (`len {n}`) — a builtin takes the name, not a splat")
        }
        ("join", OperandForm::Other) => "a collection name (`join a SEP`)".to_string(),
        ("keys", form) => return keys_spelling_advice(c, form, cx),
        _ => return None,
    };
    Some(format!(". Use {advice}"))
}

/// The repair for a `keys` operand that is not a bare name, in the form the
/// author wrote (`keys m` or `keys m k`), with why the spelling has no keys.
/// A spelling that names nothing gets the template `m`, never the author's
/// text quoted back as if it were one. A name is quoted back only as SB5025
/// and SB5073 would quote it bare: a slot's repair carries its condition, and
/// a name with no keys in any spelling gets no repair, since `keys NAME` would
/// be SB4030 as written.
fn keys_spelling_advice(c: &Command, form: OperandForm, cx: &SplatCx) -> Option<String> {
    let (map, why, operand) = match form {
        OperandForm::Bare => return None,
        OperandForm::Splat(n) => {
            let operand = cx.keys_operand(&n);
            let why = " — a splat carries values, which have no keys".to_string();
            (n, why, operand)
        }
        OperandForm::Dollar(n) => {
            let why = format!(" — `${n}` expands to a value, which has no keys");
            let operand = cx.keys_operand(&n);
            (n, why, operand)
        }
        OperandForm::Other => ("m".to_string(), String::new(), KeysOperand::Map),
    };
    let target = keys_spelling_target(c);
    let repair = format!(". Use a bare map name (`keys {map}{target}`){why}");
    Some(match operand {
        KeysOperand::Map => repair,
        KeysOperand::Slot => format!("{repair}. {}", slot_requirement(&map)),
        KeysOperand::NotMap(reason) => format!("{why}. In any form, `keys` needs a map: {reason}"),
    })
}

/// The out-param target of a `keys` repair: the author's own name, the
/// template `k` for one that is no name, or nothing for the splat form.
fn keys_spelling_target(c: &Command) -> String {
    c.args.get(1).map_or(String::new(), |t| {
        let t = expr_literal_str(t);
        format!(" {}", if is_plain_identifier(t) { t } else { "k" })
    })
}

// ── SB5063: a fill target is a binding, not a value ─────────────────
//
// `argv [N] a`, `match`/`matchall S P a` write INTO a named array, and
// `unset a` unbinds one. A quoted or
// sigilled operand in that slot is not a name, so the write landed nowhere:
// the array silently kept its previous contents, and because both are
// tainted sources, the attest obligation vanished along with the write.
// DD#99 already enforces this for `read`/`readline` (SB5057); these two
// slots were simply never covered.

/// SB5063: reject a fill target that is not a bare name.
pub fn check_fill_target(program: &Program) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for block in program_blocks(program) {
        check_fill_target_in(block, &mut diags);
    }
    diags
}

fn check_fill_target_in(stmts: &[Statement], diags: &mut Vec<Diagnostic>) {
    for stmt in stmts {
        check_fill_target_stmt(stmt, diags);
    }
}

/// One statement's worth of [`check_fill_target_in`].
fn check_fill_target_stmt(stmt: &Statement, diags: &mut Vec<Diagnostic>) {
    if let StmtKind::Command(c) = &stmt.kind {
        flag_fill_target(c, stmt.span, diags);
    }
    for body in stmt.structural_bodies() {
        check_fill_target_in(body, diags);
    }
    for body in stmt.cmdsub_bodies() {
        check_fill_target_body(body, diags);
    }
}

/// DD#60 gives `argv` two shapes that collide at one argument: the splat
/// EXPRESSION `$(argv N)`, whose `N` is an index, and the fill STATEMENT
/// `argv N name`, whose second word is an out-param. A body that is the splat
/// is not walked, or its index reads as a fill target and earns a spurious
/// SB5063 on the canonical `for x in $(argv 1)`.
fn check_fill_target_body(body: &[Statement], diags: &mut Vec<Diagnostic>) {
    if !cmdsub_is_argv_splat(body) {
        check_fill_target_in(body, diags);
    }
}

/// Static target names, or an empty string for an invalid target operand.
fn fill_target_spec(c: &Command) -> Option<Vec<&str>> {
    let spec = match expr_literal_str(&c.name) {
        "argv" => argv_target_name(&c.args).into_iter().collect(),
        "glob" | "rglob" => c.args.first().map(expr_literal_str).into_iter().collect(),
        // DD#75: `keys m k` — the out-array is the second argument. One
        // argument is the splat and has no target.
        "keys" if c.args.len() == 2 => last_arg_target(c),
        "slice" if c.slice_operands().is_some() => last_arg_target(c),
        // DD#63: the out-array is the third argument. `match S P` is the
        // two-arg boolean form and has no target at all, and a wrong arity
        // is SB4045's to report — do not preempt it.
        "match" | "matchall" if c.args.len() == 3 => last_arg_target(c),
        "unset" => c
            .args
            .iter()
            .map(|arg| crate::ir::unset_target(arg).map_or("", |target| target.name))
            .collect(),
        _ => return None,
    };
    Some(spec)
}

/// The trailing word, as the sole target.
fn last_arg_target(c: &Command) -> Vec<&str> {
    c.args.last().map(expr_literal_str).into_iter().collect()
}

fn flag_fill_target(c: &Command, span: Span, diags: &mut Vec<Diagnostic>) {
    let Some(targets) = fill_target_spec(c) else {
        return;
    };
    let builtin = expr_literal_str(&c.name);
    for target in targets {
        if !is_plain_identifier(target) {
            diags.push(fill_target_diag(builtin, span));
        }
    }
}

fn fill_target_diag(builtin: &str, span: Span) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5063",
        format!(
            "`{builtin}`'s target must be a bare name — it is a binding, not a \
             value. A quoted or sigilled target names nothing, so the operation \
             is silently discarded"
        ),
    )
}

fn check_len_in_scope(
    stmts: &[Statement],
    known: &HashSet<String>,
    funcs: &HashSet<&str>,
    diags: &mut Vec<Diagnostic>,
) {
    for stmt in stmts {
        if let StmtKind::Function(f) = &stmt.kind {
            // A new scope: the function's own introductions + enclosing names.
            let mut fn_known = known.clone();
            collect_scope_names(&f.body, &mut fn_known);
            check_len_in_scope(&f.body, &fn_known, funcs, diags);
            continue;
        }
        check_len_in_stmt(stmt, known, funcs, diags);
    }
}

/// One non-function statement's `$(len …)` operands, then its child bodies,
/// which share its scope. `walk_own_exprs`, not `direct_exprs`: the latter
/// yields nothing for a `(( … ))` test, so `(( ${a[$(len nosuch)]:-0} > 1 ))`
/// reached codegen unchecked and ICE'd there (journal 726).
fn check_len_in_stmt(
    stmt: &Statement,
    known: &HashSet<String>,
    funcs: &HashSet<&str>,
    diags: &mut Vec<Diagnostic>,
) {
    crate::ir::walk_own_exprs(stmt, &mut |sub| flag_len_cmdsub(sub, known, funcs, diags));
    for body in stmt.child_bodies() {
        check_len_in_scope(body, known, funcs, diags);
    }
}

/// If `expr` is a `$(len NAME)` command substitution, check its operand.
fn flag_len_cmdsub(
    expr: &Expr,
    known: &HashSet<String>,
    funcs: &HashSet<&str>,
    diags: &mut Vec<Diagnostic>,
) {
    let Some((builtin, name)) = len_cmdsub_operand(expr) else {
        return;
    };
    // Both `args` (the implicit array) and `A`–`E` (caller-bound slots) exist
    // only inside a function, so neither is ever "introduced" in a body.
    // Outside one they name nothing, which `check_unbound_inputs` reports.
    if name == "args" || is_collection_slot(&name) {
        return;
    }
    if known.contains(&name) || read_sink_answers(&name, funcs.contains(name.as_str())) {
        return;
    }
    diags.push(Diagnostic::error_span(
        expr.span,
        "SB5039",
        format!(
            "`{builtin} {name}` — `{name}` is introduced nowhere (not a variable, array, \
             map, loop variable, or `args`); this reads as 0. Declare it, or fix the typo"
        ),
    ));
}

/// The builtin name and its bare-identifier operand, for a `$(len NAME)`
/// command substitution: it resolves the operand as a name and reads 0 from a
/// slot that does not exist. DD#102 moved `strlen` to a value operand, where
/// an unknown bare word is a string literal rather than a missing variable.
fn len_cmdsub_operand(expr: &Expr) -> Option<(String, String)> {
    let ExprKind::CommandSubstitution(capture) = &expr.kind else {
        return None;
    };
    let c = capture.producer().value_command()?;
    let builtin = expr_literal_str(&c.name);
    if builtin != "len" {
        return None;
    }
    // subscript cell / expansion / cmdsub operand — resolved elsewhere
    Some((builtin.to_string(), len_operand_name(c)?))
}

/// The bare-identifier operand of `len`: a plain word (`len a`) or a splat
/// (`len @a`). `None` for a subscript cell, a `$`-expansion, a `$(…)`, or a
/// non-identifier — those are not name-membership-checkable here.
fn len_operand_name(c: &Command) -> Option<String> {
    len_operand_word(&c.args.first()?.kind)
}

/// [`len_operand_name`] for one operand word, shared with the arithmetic
/// spelling `(len NAME)` once its operand is rebuilt as a word.
fn len_operand_word(word: &ExprKind) -> Option<String> {
    let name = match word {
        ExprKind::ParameterExpansion(pe) if pe.operator.as_deref() == Some("arrvals") => {
            pe.name.clone()
        }
        ExprKind::Literal(s) => s.clone(),
        _ => return None,
    };
    is_plain_identifier(&name).then_some(name)
}

/// Read-recognition sink shared by SB5031 (flag an undeclared read), the
/// SB5050 dead-variable check (collect every read), SB5056 (a read of `_`) and
/// SB5017/SB5018 (a read of a bash name before the program sets it). The one
/// traversal below drives a single `record` per variable read; the sink
/// decides what to do — so the passes can never diverge on "what counts as a
/// read".
enum SinkMode<'a> {
    /// SB5031: flag a read whose name is not in the current scope's `known`.
    Flag(&'a mut Vec<Diagnostic>),
    /// SB5050: collect every read name (scope-agnostic superset).
    Collect(&'a mut HashSet<String>),
    /// SB5056 runs on source names before each discard receives its own identity.
    Discard(&'a mut Vec<Diagnostic>),
    /// SB5017/SB5018 also run on source names, before binding gives a local
    /// its own identity. `known` holds the bash names set on every path to
    /// the read, which are ordinary variables; any other is refused whatever
    /// the operator, since `${HOME:-x}` is exactly how a bash script reads it
    /// (journals 744 and 745).
    Rejected(RejectedReads<'a>),
}

struct ReadSink<'a> {
    mode: SinkMode<'a>,
    /// Program-wide function names and return types, kept apart from `known`:
    /// a function is callable and a variable is not. A bare arithmetic word
    /// naming one is a nullary call, a read of one is SB4019 (DD#58), and
    /// DD#103's with-args rule needs to know what is callable. Empty in
    /// `Collect` mode, where every branch records the name and the distinction
    /// cannot matter (the same reasoning that lets `collect_reads` pass an
    /// empty `known`).
    funcs: &'a HashMap<String, VarType>,
}

impl ReadSink<'_> {
    fn record(&mut self, name: &str, span: Span, known: &HashSet<String>) {
        self.record_param(name, span, known, false);
    }

    /// DD#103: is `name` a legal *callee* for an arith sexpr `(name …)`?
    fn is_sexpr_callee(&self, name: &str) -> bool {
        crate::resolve::is_intrinsic(name) || self.funcs.contains_key(name)
    }

    /// Record a name only for dead-var (Collect mode); a no-op for SB5031
    /// (Flag mode). Used where the name might be a variable but is not a read
    /// SB5031 should flag — e.g. a DD#58 arith sexpr `(name …)`, whose name may
    /// be a variable (`(x)`), a user function (`(f)`), or an intrinsic
    /// (`(random)`, `(len m)`); only the first is a variable read, and SB5031
    /// must not flag the intrinsic/function names.
    fn collect_only(&mut self, name: &str) {
        if let SinkMode::Collect(set) = &mut self.mode {
            set.insert(name.to_string());
        }
    }

    fn separately_checked(&mut self, name: &str, span: Span) {
        self.collect_only(name);
        if let SinkMode::Discard(diags) = &mut self.mode {
            flag_discard_name(name, span, diags);
        }
    }

    /// A collection operand — `len`/`join NAME`, `attest … in NAME`, `=NAME`.
    /// In Flag mode a genuinely unintroduced operand stays with its
    /// position's own rule (SB5039, SB4030, SB5066), whose wording names the
    /// position. Each of those advises declaring the name, and declaring a
    /// function's or a reserved name is itself an error (SB4019, SB5092), so
    /// those two get the verdict `$x` and `@a` get (DD#58, DD#125). A bash
    /// name not yet set is SB5017/SB5018 here, as in every read.
    /// Collect and Discard reach these operands by their own routes.
    fn flag_operand_name(&mut self, name: &str, span: Span, known: &HashSet<String>) {
        match &mut self.mode {
            SinkMode::Flag(diags) => match classify_read(name, span, known, self.funcs) {
                ReadVerdict::Reserved(d) | ReadVerdict::Function(d) => diags.push(d),
                ReadVerdict::Silent | ReadVerdict::Undefined => {}
            },
            SinkMode::Rejected(r) => r.flag(name, span, known, self.funcs),
            SinkMode::Collect(_) | SinkMode::Discard(_) => {}
        }
    }

    /// SB5011: an arith sexpr `(name args…)` that carries arguments is
    /// unambiguously a *call*, never `(x)` grouping, so its callee must be an
    /// intrinsic or a user function (DD#58: `(add 3 4)`). A name that is
    /// neither — an undefined name, or a variable — names nothing callable.
    /// It used to lower to `IntFuncCall`, find no user body, and yield a
    /// silent 0.
    ///
    /// This text once said a sexpr "can only call" an intrinsic, on the
    /// strength of a user call with arguments not parsing there (SB4014). It
    /// parses and runs, so the message denied a form the language has.
    fn flag_unknown_sexpr_callee(&mut self, name: &str, span: Span) {
        if let SinkMode::Flag(diags) = &mut self.mode {
            diags.push(Diagnostic::error_span(
                span,
                "SB5011",
                format!(
                    "'{name}' is neither a sash intrinsic nor a function — an \
                     arithmetic sexpr `({name} …)` can only call one of those. \
                     Capture an external command first: `x=$(/path/to/{name} …)`, \
                     then use `x` in `$(( … ))`"
                ),
            ));
        }
    }

    /// Record a variable read. `opt_out` marks a parameter expansion carrying an
    /// operator (`${x:-…}`, `@a`, `${x:s/…/…/}`): SB5031 treats it as the
    /// explicit "intentional default / transform" opt-out and does NOT flag it,
    /// but dead-var still counts it as a read of the variable.
    /// Record an `@name` splat read.
    ///
    /// DD#69: a splat's disposition covers the **empty** case, not the
    /// **undeclared** one — `@{a:-z}` still requires `a` to be a collection in
    /// scope. So unlike `${x:-…}`, a splat's operator is not SB5031's opt-out,
    /// and it reports with the splat's own wording: "write `${a:-DEFAULT}`" is
    /// not advice that makes sense for an array.
    ///
    /// This lives here, on the one scope-aware traversal, rather than in the
    /// program-wide union `check_scalar_splat` used to carry. That union was
    /// wrong in both directions: it rejected an array declared and splatted
    /// inside the same `$( )` body, and it accepted a function-local array
    /// splatted at top level, which then ran (DD#86 makes that name local).
    ///
    /// `args` and the DD#100 slots are bound by the caller and introduced
    /// nowhere; `handled_elsewhere` covers them.
    fn record_splat(&mut self, name: &str, span: Span, known: &HashSet<String>) {
        match &mut self.mode {
            SinkMode::Discard(diags) => flag_discard_name(name, span, diags),
            SinkMode::Rejected(r) => r.flag(name, span, known, self.funcs),
            SinkMode::Collect(set) => {
                set.insert(name.to_string());
            }
            SinkMode::Flag(diags) => match classify_read(name, span, known, self.funcs) {
                ReadVerdict::Silent => {}
                ReadVerdict::Reserved(d) | ReadVerdict::Function(d) => diags.push(d),
                ReadVerdict::Undefined => diags.push(undefined_splat_diag(name, span)),
            },
        }
    }

    fn record_param(&mut self, name: &str, span: Span, known: &HashSet<String>, opt_out: bool) {
        match &mut self.mode {
            SinkMode::Discard(diags) => flag_discard_name(name, span, diags),
            // No opt-out: `${HOME:-x}` before HOME is set is a bash script's
            // read of the environment, which sash does not provide.
            SinkMode::Rejected(r) => r.flag(name, span, known, self.funcs),
            SinkMode::Collect(set) => {
                set.insert(name.to_string());
            }
            SinkMode::Flag(diags) => match classify_read(name, span, known, self.funcs) {
                ReadVerdict::Silent => {}
                ReadVerdict::Reserved(d) | ReadVerdict::Function(d) => diags.push(d),
                // The `${x:-…}` opt-out applies only here, and only to a name
                // that is genuinely the author's — see `ReadVerdict::Reserved`.
                ReadVerdict::Undefined if !opt_out => diags.push(undefined_scalar_diag(name, span)),
                ReadVerdict::Undefined => {}
            },
        }
    }

    /// `name+=…` reads `name` first. SB5031 and SB5050 count the append as
    /// the write it also is; SB5056 and SB5017/SB5018 see the read.
    fn record_append(&mut self, name: &str, span: Span, known: &HashSet<String>) {
        match &mut self.mode {
            SinkMode::Discard(diags) => flag_discard_name(name, span, diags),
            SinkMode::Rejected(r) => r.flag(name, span, known, self.funcs),
            SinkMode::Flag(_) | SinkMode::Collect(_) => {}
        }
    }
}

/// What a read of an unintroduced name should produce, before the caller adds
/// its own wording. The scalar sink (`$x`) and the splat sink (`@a`) carried
/// near-identical guard lists and then both had to grow the same DD#125
/// branch; a shared classifier is what stops the third copy from drifting.
enum ReadVerdict {
    /// Not a diagnosable read: not a plain identifier, compiler-managed, or
    /// already in scope.
    Silent,
    /// DD#125: the compiler owns the name, so neither sink's advice is
    /// takeable — SB5093 answers with advice that is.
    Reserved(Diagnostic),
    /// DD#58: the name is a user function's. It has no variable to read, and
    /// the naming guard forbids binding one, so — as for `Reserved` — SB5031's
    /// advice is not takeable and `${f:-…}` is no opt-out.
    Function(Diagnostic),
    /// The author's own name, genuinely unintroduced — the caller's rule.
    Undefined,
}

/// Classify one read. The reserved and function checks sit *after* the scope
/// guards (a name the program declared is the naming guard's to report, once)
/// and *before* any opt-out: `${getpid:-5}` is not an intentional default, it
/// is a read of a name that can never be bound, and it quietly produced the
/// default.
fn classify_read(
    name: &str,
    span: Span,
    known: &HashSet<String>,
    funcs: &HashMap<String, VarType>,
) -> ReadVerdict {
    if !is_plain_identifier(name) || handled_elsewhere(name) || known.contains(name) {
        return ReadVerdict::Silent;
    }
    if let Some(&ret) = funcs.get(name) {
        return ReadVerdict::Function(function_read_diag(name, ret, span));
    }
    match crate::resolve::reserved_read_advice(name) {
        Some(advice) => ReadVerdict::Reserved(Diagnostic::error_span(span, "SB5093", advice)),
        None => ReadVerdict::Undefined,
    }
}

/// SB4019 (DD#58): a read of a function's name, with the spellings that do
/// call it. Before this, `$f` / `${f:-d}` / `$(( $f ))` read a variable that
/// does not exist and `${f[0]}` / `@f` / `$(( f[0] ))` / `(len f)` reached
/// the backend and ICEd.
fn function_read_diag(name: &str, ret: VarType, span: Span) -> Diagnostic {
    let bare = match ret {
        VarType::Int => format!(", or a bare `{name}` inside `$(( … ))`"),
        VarType::String => String::new(),
    };
    Diagnostic::error_span(
        span,
        "SB4019",
        format!("`{name}` is a function, not a variable — call it with `$({name})`{bare}"),
    )
}

/// The function table a `ReadSink` consults: each name and its return type.
fn function_returns(program: &Program) -> HashMap<String, VarType> {
    program
        .function_defs()
        .map(|f| (f.name.clone(), f.return_type))
        .collect()
}

/// SB5031: a scalar read of a name nothing introduces.
fn undefined_scalar_diag(name: &str, span: Span) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5031",
        format!(
            "'${}' is assigned nowhere (possible typo) — assign it first, \
             or write ${{{}:-DEFAULT}} for an intentional default",
            name, name
        ),
    )
}

fn check_reads_in_scope(stmts: &[Statement], known: &HashSet<String>, sink: &mut ReadSink) {
    for stmt in stmts {
        match &stmt.kind {
            StmtKind::Function(f) => check_function_scope(f, known, sink),
            // `attest` with a decodable form is handled specially (below);
            // a non-attest / malformed one falls through to the default arm.
            StmtKind::Command(c) if try_check_attest_stmt(c, known, sink) => {}
            _ => check_stmt_exprs_and_bodies(stmt, known, sink),
        }
    }
}

/// A nested function is a new scope: its own introductions plus the
/// enclosing (global) names it can see.
fn check_function_scope(f: &Function, known: &HashSet<String>, sink: &mut ReadSink) {
    let mut fn_known = HashSet::new();
    collect_scope_names(&f.body, &mut fn_known);
    fn_known.extend(known.iter().cloned());
    // DD#141: a named parameter is bound by every call.
    fn_known.extend(f.params.iter().map(|p| p.name.clone()));
    // DD#75 §5: the implicit positional array `args` is in scope in every
    // function body (`$(( args[i] ))` / `${args[i]}`). Without this, the bare
    // arith cell read `$(( args[0] ))` was an SB5031 false positive
    // (arith-args-subscript-codegen).
    fn_known.insert("args".to_string());
    // DD#100: the collection-parameter slots are bound by the caller, so they
    // are in scope in every function body without being introduced in it.
    for i in 0..MAX_COLLECTION_SLOTS {
        fn_known.insert(collection_slot_name(i));
    }
    check_reads_in_scope(&f.body, &fn_known, sink);
}

/// `attest ARR in VAR [[ …$VAR… ]]` (and the map form) introduce
/// predicate-local binder variable(s): check the test with them added,
/// and don't treat the binder/array literals as reads. Returns `true`
/// when the statement was a decodable attest (and has been checked).
fn try_check_attest_stmt(c: &Command, known: &HashSet<String>, sink: &mut ReadSink) -> bool {
    if expr_literal_str(&c.name) != "attest" {
        return false;
    }
    let Some((form, pred)) = crate::ir::classify_attest(&c.args) else {
        return false;
    };
    let attest_known = attest_scope(&form, known, c.name.span, sink);
    match pred {
        crate::ir::AttestPredicate::Test(test) => check_test_reads(test, &attest_known, sink),
        // DD#93 Part D: the conversion reads the attested source and every other
        // name its RHS mentions (`(( y = x + k ))` reads `k` too, or `k` would
        // look like a dead variable). The target is a definition, introduced by
        // the attest itself, and `check_arith_reads` only descends into an
        // `Assign`'s value, so it never sees the target.
        //
        // This must use the same collector as a plain `(( … ))` statement
        // (`check_stmt_exprs_and_bodies`). It used to hand-roll a collect-only
        // walk over `ir::walk_arith_var_reads`, which answers a *different*
        // question — DD#77 D1's "which bare int operands cross from string?" —
        // and so deliberately skips a subscript's subject name and a sexpr
        // callee name, and never checks definedness at all. Three defects fell
        // out of that one substitution: `(( c = n + v[d] ))` and
        // `(( c = n + (d) ))` reported a false SB5050 against a variable the
        // predicate plainly reads; an *undefined* name (`(( c = n + zz ))`)
        // raised nothing and silently read as 0, against DG's rule that an
        // unrecognized symbol in arithmetic is an error; and an undefined
        // *array* (`(( c = n + vv[0] ))`) reached codegen and ICEd.
        crate::ir::AttestPredicate::ArithConvert { value, .. } => {
            if let crate::ir::AttestForm::Scalar { var } = form {
                sink.separately_checked(var, c.name.span);
            }
            check_arith_reads(value, c.name.span, &attest_known, sink);
        }
    }
    true
}

fn attest_scope(
    form: &crate::ir::AttestForm<'_>,
    known: &HashSet<String>,
    span: Span,
    sink: &mut ReadSink,
) -> HashSet<String> {
    let mut attest_known = known.clone();
    match form {
        crate::ir::AttestForm::Indexed { binder, array } => {
            attest_known.insert(binder.to_string());
            sink.separately_checked(array, span);
            sink.flag_operand_name(array, span, known);
        }
        crate::ir::AttestForm::Map { key, val, map } => {
            attest_known.insert(key.to_string());
            attest_known.insert(val.to_string());
            sink.separately_checked(map, span);
            sink.flag_operand_name(map, span, known);
        }
        crate::ir::AttestForm::Scalar { .. } => {}
    }
    attest_known
}

/// Default statement handling: check its own expressions, then recurse
/// into any control-flow child bodies (same scope).
fn check_stmt_exprs_and_bodies(stmt: &Statement, known: &HashSet<String>, sink: &mut ReadSink) {
    check_stmt_own_reads(stmt, known, sink);
    // `structural_bodies`, not `child_bodies`: a capture's producer is reached
    // from `check_expr_reads`, through the capture expression. Taking it here
    // as well would check every read in the producer twice.
    for body in stmt.structural_bodies() {
        check_reads_in_scope(body, known, sink);
    }
}

/// The reads `stmt` makes itself, before any body it holds runs — a decodable
/// `attest` through its own scope, as [`check_reads_in_scope`] checks it.
/// `name_flow` checks one statement at a time, each against what is set on
/// every path reaching it, and walks the bodies itself.
fn check_stmt_reads_here(stmt: &Statement, known: &HashSet<String>, sink: &mut ReadSink) {
    match &stmt.kind {
        StmtKind::Command(c) if try_check_attest_stmt(c, known, sink) => {}
        _ => check_stmt_own_reads(stmt, known, sink),
    }
}

fn check_stmt_own_reads(stmt: &Statement, known: &HashSet<String>, sink: &mut ReadSink) {
    if let StmtKind::Command(c) = &stmt.kind {
        check_discard_command(c, sink);
        flag_collection_operands(c, known, sink);
    }
    if let StmtKind::Assignment(a) = &stmt.kind {
        check_assignment_reads(a, stmt.span, known, sink);
    }
    stmt.direct_exprs(&mut |e| check_expr_reads(e, known, sink));
    // A `(( … ))` statement / condition holds its reads in an `ArithExpr` tree,
    // not a direct `Expr` (`direct_exprs` returns nothing for it) — walk it so
    // a bare `(( x > 0 ))` read is seen (by both SB5031 and dead-var).
    if let StmtKind::ArithTest(a) = &stmt.kind {
        check_arith_reads(a, stmt.span, known, sink);
    }
}

fn check_assignment_reads(
    assignment: &Assignment,
    span: Span,
    known: &HashSet<String>,
    sink: &mut ReadSink,
) {
    match &assignment.op {
        AssignOp::Arith(_) => sink.record(&assignment.name, span, known),
        AssignOp::Append => sink.record_append(&assignment.name, span, known),
        AssignOp::Set => {}
    }
}

/// A command's collection operands, for `ReadSink::flag_operand_name`.
fn flag_collection_operands(c: &Command, known: &HashSet<String>, sink: &mut ReadSink) {
    for (name, span) in collection_operands(c, sink.funcs) {
        sink.flag_operand_name(&name, span, known);
    }
    if let (SinkMode::Rejected(r), Some((name, span))) = (&mut sink.mode, own_rule_operand(c)) {
        r.flag(&name, span, known, sink.funcs);
    }
}

/// The bare source name `keys` and `slice` read. SB5017/SB5018 reject an
/// unset bash name here as in every read; Flag mode leaves a function's or a
/// reserved name to their own SB4030, which states a fact and advises nothing
/// impossible (journal 695).
fn own_rule_operand(c: &Command) -> Option<(String, Span)> {
    if !matches!(expr_literal_str(&c.name), "keys" | "slice") {
        return None;
    }
    c.args.first().and_then(bare_name_operand)
}

/// The bare name `len`/`join` takes, and each `=NAME` at a user-function
/// call. A sigilled operand (`$f`, `@f`) is an expansion the generic scan
/// classifies.
fn collection_operands(c: &Command, funcs: &HashMap<String, VarType>) -> Vec<(String, Span)> {
    let callee = expr_literal_str(&c.name);
    if matches!(callee, "len" | "join") {
        c.args
            .first()
            .and_then(bare_name_operand)
            .into_iter()
            .collect()
    } else if funcs.contains_key(callee) {
        c.args
            .iter()
            .filter_map(|a| crate::ir::collection_arg_name(a).map(|n| (n, a.span)))
            .collect()
    } else {
        Vec::new()
    }
}

fn bare_name_operand(a: &Expr) -> Option<(String, Span)> {
    match &a.kind {
        ExprKind::Literal(s) if is_plain_identifier(s) => Some((s.clone(), a.span)),
        _ => None,
    }
}

/// A name `ReadSink::flag_operand_name` answers wherever it is read: a
/// function's (SB4019, DD#58) or a reserved one (SB5093, DD#125). A positional
/// rule whose advice is "declare it" stands down for both, since declaring
/// either is itself an error.
fn read_sink_answers(name: &str, is_function: bool) -> bool {
    is_function || crate::resolve::reserved_read_advice(name).is_some()
}

fn check_discard_command(c: &Command, sink: &mut ReadSink) {
    let SinkMode::Discard(diags) = &mut sink.mode else {
        return;
    };
    let mut reads = HashSet::new();
    record_value_fn_operand(c, &mut reads);
    if sink.funcs.contains_key(expr_literal_str(&c.name)) {
        reads.extend(collection_args(&c.args));
    }
    for name in reads {
        flag_discard_name(&name, c.name.span, diags);
    }
}

fn check_expr_reads(expr: &Expr, known: &HashSet<String>, sink: &mut ReadSink) {
    match &expr.kind {
        ExprKind::SimpleExpansion(name) => sink.record(name, expr.span, known),
        ExprKind::ParameterExpansion(pe) => check_param_expansion_reads(pe, expr.span, known, sink),
        ExprKind::Subscript { name, index } => {
            check_subscript_reads(name, index, expr.span, known, sink)
        }
        ExprKind::CommandSubstitution(capture) => check_cmdsub_reads(capture, known, sink),
        ExprKind::DoubleQuoted(parts) | ExprKind::Concat(parts) | ExprKind::Array(parts) => {
            check_exprs(parts, known, sink)
        }
        ExprKind::AssocArray(pairs) => check_assoc_values(pairs, known, sink),
        ExprKind::Test(t) => check_test_reads(t, known, sink),
        // B2 (DD arith-subscript / SB5031-consistency): a bare name *read* in
        // arithmetic that is assigned nowhere is a typo, exactly like `$x`
        // outside arith. `(( i++ ))` / `(( x = … ))` lower to an assignment
        // (their name is collected as in-scope), so anything you assign is fine;
        // a pure read (`$(( y + 1 ))`, the index `i` in `a[i]`) is not.
        ExprKind::Arithmetic(a) => check_arith_reads(a, expr.span, known, sink),
        // `$(<$f)` — the path is a read of `f`. Without this arm the `_`
        // fall-through made it invisible, so SB5050 called `f` a dead variable
        // and SB5031 would have missed a typo'd path.
        ExprKind::SlurpFile(path) => check_expr_reads(path, known, sink),
        _ => {}
    }
}

/// The collection name is itself a read — flag an undeclared one so it
/// reports SB5031 rather than ICE-ing at codegen (`undefined array`).
/// `args` is function-local: a top-level `${args[i]}` is reported by SB5024
/// (`check_unbound_inputs`; skipped here to avoid a double), and inside a
/// function it is already in scope.
fn check_subscript_reads(
    name: &str,
    index: &Expr,
    span: Span,
    known: &HashSet<String>,
    sink: &mut ReadSink,
) {
    if name != "args" {
        sink.record(name, span, known);
    }
    check_expr_reads(index, known, sink);
}

fn check_arith_reads(
    a: &crate::ir::ArithExpr,
    span: Span,
    known: &HashSet<String>,
    sink: &mut ReadSink,
) {
    use crate::ir::ArithExprKind::*;
    match &a.kind {
        // DD#58: a bare word naming a function is a nullary call, not a read.
        // An int function yields its value; a string one is type_check's
        // SB4030, the same answer as `(f)`. `$f` is still a read (SB4019).
        Var(name) if sink.funcs.contains_key(name) => sink.separately_checked(name, span),
        Var(name) | DollarVar(name) => sink.record(name, span, known),
        // A bare int-array cell read: the array name is read, and the index is
        // a read position too.
        Subscript { name, index } => {
            sink.record(name, span, known);
            check_arith_reads(index, span, known, sink);
        }
        SubscriptAssign { .. } => unreachable!(
            "SB4020 rejects an assignment inside `$(( … ))` or as a `(( … ))` \
             statement's operand, SB5007 one in a condition, and a top-level \
             `(( a[i] = 7 ))` is lowered to an assignment statement — so no \
             SubscriptAssign reaches the read walker. A correct-looking \
             recursion here would be an unverified claim: nothing exercises \
             it, so if the route ever opened it would open in silence, which \
             for a read walker is the worst outcome."
        ),
        // DD#58 sexpr: a bare `(name …)` parses as a `FuncCall`; the name may be
        // a variable read (`$(( (x) ))`), a user function (`$((f))`), or an
        // intrinsic (`(random)`, `(len m)`).
        //
        // DG's rule: an unrecognized symbol in arithmetic context is an error
        // (an assignment target is the only exception). Every other spelling of
        // an undefined read — `$(( zz ))`, `$zz`, `${zz}`, `zz[0]`, `a[zz]` —
        // already reports SB5031; this node was the sole hole, because it
        // blanket-`collect_only`'d the name on the grounds that it *might* be an
        // intrinsic. Decide instead:
        //
        //   an intrinsic or a user function → a real callee, not a variable
        //                                read. Record for dead-var only, and
        //                                leave arity/type to SB4045 / SB4030.
        //   nullary, neither             → the transform resolves it as a
        //                                variable read (`resolve_nullary_sexpr`),
        //                                so it is one → SB5031 when undefined.
        //   with args, neither           → unambiguously a call, to something
        //                                that is not callable → SB5011.
        FuncCall { name, args } => {
            check_sexpr_reads(name, args, span, known, sink);
        }
        // `${…}` import — normal-parse rvalue, checked by the ordinary path.
        Expansion(inner) => check_expr_reads(inner, known, sink),
        _ => check_arith_compound(a, span, known, sink),
    }
}

fn check_sexpr_reads(
    name: &str,
    args: &[ArithExpr],
    span: Span,
    known: &HashSet<String>,
    sink: &mut ReadSink,
) {
    if sink.is_sexpr_callee(name) {
        sink.collect_only(name);
    } else if args.is_empty() {
        sink.record(name, span, known);
    } else {
        sink.collect_only(name);
        sink.flag_unknown_sexpr_callee(name, span);
    }
    check_sexpr_arg_reads(name, args, span, known, sink);
}

/// The structural (non-leaf, non-name) arith arms: recurse into operands.
fn check_arith_compound(
    a: &crate::ir::ArithExpr,
    span: Span,
    known: &HashSet<String>,
    sink: &mut ReadSink,
) {
    use crate::ir::ArithExprKind::*;
    match &a.kind {
        BinOp { left, right, .. } => {
            check_arith_reads(left, span, known, sink);
            check_arith_reads(right, span, known, sink);
        }
        UnaryOp { operand, .. } | Paren(operand) => check_arith_reads(operand, span, known, sink),
        Ternary {
            cond,
            true_val,
            false_val,
        } => {
            check_arith_reads(cond, span, known, sink);
            check_arith_reads(true_val, span, known, sink);
            check_arith_reads(false_val, span, known, sink);
        }
        Comma(exprs) => check_arith_each(exprs, span, known, sink),
        Assign { value, .. } | CompoundAssign { value, .. } => {
            check_arith_reads(value, span, known, sink)
        }
        // Leaf/name arms are handled by check_arith_reads; the rest are no-ops.
        _ => {}
    }
}

fn check_arith_each(
    exprs: &[crate::ir::ArithExpr],
    span: Span,
    known: &HashSet<String>,
    sink: &mut ReadSink,
) {
    for e in exprs {
        check_arith_reads(e, span, known, sink);
    }
}

/// A bare `${x}` (no operator) is a read; `${x:-…}` and friends are the
/// explicit opt-out. Any operand (default word etc.) is itself checked.
fn check_param_expansion_reads(
    pe: &ParameterExpansion,
    span: Span,
    known: &HashSet<String>,
    sink: &mut ReadSink,
) {
    // Bare `${x}` is a read SB5031 flags; `${x:-…}`/`@a`/`${x:s/…/…/}` carry an
    // operator — SB5031's opt-out, but a real read for dead-var.
    if is_splat_expansion(pe) {
        sink.record_splat(&pe.name, span, known);
    } else {
        sink.record_param(&pe.name, span, known, pe.operator.is_some());
    }
    if let Some(index) = pe.index.as_deref() {
        check_expr_reads(index, known, sink);
    }
    if let Some(ref operand) = pe.operand {
        check_expr_reads(operand, known, sink);
    }
}

/// A capture's producer reads in the enclosing scope: a capture is no scope
/// (DD#139), and its producer introduces no name — SB5113 and SB4045 have
/// refused every one that would, before this semantic check runs.
fn check_cmdsub_reads(capture: &Capture, known: &HashSet<String>, sink: &mut ReadSink) {
    let producer = std::slice::from_ref(capture.producer().statement());
    check_reads_in_scope(producer, known, sink);
}

fn check_exprs(parts: &[Expr], known: &HashSet<String>, sink: &mut ReadSink) {
    for p in parts {
        check_expr_reads(p, known, sink);
    }
}

fn check_assoc_values(pairs: &[(String, Expr)], known: &HashSet<String>, sink: &mut ReadSink) {
    for (_, v) in pairs {
        check_expr_reads(v, known, sink);
    }
}

fn check_test_reads(test: &TestExpr, known: &HashSet<String>, sink: &mut ReadSink) {
    match test {
        TestExpr {
            kind: TestExprKind::Unary { operand, .. },
            ..
        } => check_expr_reads(operand, known, sink),
        TestExpr {
            kind: TestExprKind::Binary { left, right, .. },
            ..
        } => {
            check_expr_reads(left, known, sink);
            check_expr_reads(right, known, sink);
        }
        TestExpr {
            kind: TestExprKind::Not(inner),
            ..
        } => check_test_reads(inner, known, sink),
        TestExpr {
            kind: TestExprKind::And(l, r),
            ..
        }
        | TestExpr {
            kind: TestExprKind::Or(l, r),
            ..
        } => {
            check_test_reads(l, known, sink);
            check_test_reads(r, known, sink);
        }
    }
}

/// DD#63: a `${var:s/…}` payload missing a mandatory `/` field delimiter is
/// parsed as an `s_malformed` sentinel (the `${…}` value path cannot itself
/// raise a parse diagnostic). Reject it here — SB4032. The `var =~ s/…`
/// mutation form raises the same code directly at parse time (its path is
/// `Result`-returning).
pub fn check_malformed_sed(program: &Program) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for stmt in program.bodies().flatten() {
        crate::ir::walk_all_exprs(stmt, &mut |e| {
            flag_malformed_sed(e, &mut diags);
            flag_malformed_trust(e, &mut diags);
        });
    }
    diags
}

/// DD#91: `${x:!JUNK}` — `!` followed by something that is not a disposition.
/// The parser cannot raise here (the `${…}` value path is not `Result`-
/// returning), so it carries a `trust_malformed` sentinel. Rejecting matters:
/// silently degrading to a forced bare `${x}` read would grant the taint bypass
/// while dropping whatever the author actually asked for.
fn flag_malformed_trust(e: &Expr, diags: &mut Vec<Diagnostic>) {
    let ExprKind::ParameterExpansion(pe) = &e.kind else {
        return;
    };
    if pe.operator.as_deref() != Some("trust_malformed") {
        return;
    }
    diags.push(Diagnostic::error_span(
        e.span,
        "SB4051",
        format!(
            "`${{{}:!…}}` — `!` is the taint-off modifier and must be followed \
             by a disposition (`-WORD`, `?MSG`, `~`) or by nothing. `${{{}:!}}` \
             is the value, trusted.",
            pe.name, pe.name
        ),
    ));
}

fn flag_malformed_sed(e: &Expr, diags: &mut Vec<Diagnostic>) {
    let ExprKind::ParameterExpansion(pe) = &e.kind else {
        return;
    };
    if pe.operator.as_deref() == Some("s_malformed") {
        diags.push(Diagnostic::error_span(
            e.span,
            "SB4032",
            "malformed `${…:s/…}` substitution — expected s/RE/SUB/[flags] \
             with three `/` delimiters"
                .to_string(),
        ));
    }
}

/// Positional splats are not subscriptable. The parser owns DD#80's operand-word
/// grammar; the type checker owns the collection's key type.
pub fn check_subscript_index(program: &Program) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for stmt in program.bodies().flatten() {
        crate::ir::walk_all_exprs(stmt, &mut |e| {
            if let Some(d) = splat_not_subscriptable_diag(e) {
                diags.push(d);
            }
        });
    }
    diags
}

/// `$@[i]` / `$*[i]` — the positional splat isn't subscriptable (`$@[0]` reached
/// codegen as a subscript on an "array" named `@` and ICE'd). Returns the SB5031
/// reject, or `None` for any other subscript name.
fn splat_not_subscriptable_diag(e: &Expr) -> Option<Diagnostic> {
    let ExprKind::Subscript { name, .. } = &e.kind else {
        return None;
    };
    if name != "@" && name != "*" {
        return None;
    }
    Some(Diagnostic::error_span(
        e.span,
        "SB5031",
        format!(
            "`${name}` (the positional splat) isn't subscriptable — use `$1`..`$N`, \
             or `${{args[i]}}` for a dynamic index inside a function"
        ),
    ))
}

/// Enforce `arg`'s index and arity requirements (DD#60).
pub fn check_arg_calls(program: &Program) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for stmt in program.bodies().flatten() {
        crate::ir::walk_all_exprs(stmt, &mut |e| {
            flag_arg_call(e, &mut diags);
        });
    }
    diags
}

fn flag_arg_call(e: &Expr, diags: &mut Vec<Diagnostic>) {
    let ExprKind::CommandSubstitution(capture) = &e.kind else {
        return;
    };
    let Some(c) = capture.producer().value_command() else {
        return;
    };
    if expr_literal_str(&c.name) != "arg" {
        return;
    }
    if let Some(d) = arg_index_diag(e, c) {
        diags.push(d);
    }
}

/// Arity / index diagnostics for `$(arg …)`: wrong argument count (SB5036) or a
/// statically-negative literal index (SB5038, DD#60). `None` when the index is
/// acceptable.
fn arg_index_diag(e: &Expr, c: &Command) -> Option<Diagnostic> {
    if c.args.is_empty() || c.args.len() > 2 {
        return Some(Diagnostic::error_span(
            e.span,
            "SB5036",
            "`arg` takes an index and an optional default — `$(arg N)` or \
             `$(arg N DEFAULT)`"
                .to_string(),
        ));
    }
    // DD#60: negative indices are rejected at compile time — no negative
    // indexing in v1. A negative *literal* index (`$(arg -1)`, `$(arg -1 D)`)
    // is a typo guard caught here; a dynamic negative index stays a runtime
    // concern (`sash_argv_get` aborts).
    if c.args.first().is_some_and(is_negative_int_literal) {
        return Some(Diagnostic::error_span(
            c.args[0].span,
            "SB5038",
            "`arg` index must not be negative — DD#60 rejects negative \
             indexing (no counting from the end in v1)"
                .to_string(),
        ));
    }
    // A literal index that is not a plain non-negative integer is a typo, and
    // a silent one: the runtime parses the index by taking leading digits, so
    // `$(arg 1x)` reads argument 1 and `$(arg abc)` reads argument 0 — the
    // program name — with a successful exit. Invalid indices are not absent
    // arguments. A computed index (`$(arg $i)`) must be integer-valued and
    // retains its runtime negative-index check.
    if c.args.first().is_some_and(is_nonnumeric_index_literal) {
        let s = expr_literal_str(&c.args[0]);
        return Some(Diagnostic::error_span(
            c.args[0].span,
            "SB5078",
            format!(
                "`arg` index must be a non-negative integer — `{s}` is not one, and \
             would be read as an index by taking its leading digits (`$(arg 1x)` \
             means argument 1, `$(arg abc)` means argument 0). Use a literal \
             index, or an expansion for a computed one"
            ),
        ));
    }
    None
}

/// A statically-negative integer literal (`-1`, `-42`) — the index form DD#60
/// rejects at compile time. `-` followed by ASCII digits, nothing else.
pub(crate) fn is_negative_int_literal(e: &Expr) -> bool {
    let s = expr_literal_str(e);
    matches!(s.strip_prefix('-'), Some(rest) if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
}

/// A literal index that is not a plain non-negative integer (`abc`, `1x`, `-`,
/// `+1`). Non-literals return `false` — `expr_literal_str` yields `""` for an
/// expansion, and a computed index is a runtime concern, not a typo.
///
/// Runs *after* [`is_negative_int_literal`], so `-1` keeps its own DD#60
/// diagnostic and only the genuinely malformed spellings land here.
fn is_nonnumeric_index_literal(e: &Expr) -> bool {
    let s = expr_literal_str(e);
    !s.is_empty() && !s.bytes().all(|b| b.is_ascii_digit())
}

// ── SB5056 (DD#98): `_` is write-only — every read of it is rejected ──
//
// This is what makes the taint exemption safe rather than a laundering hole:
// if `_` were both taint-exempt and readable, `read _ x; y=$_` would move a
// tainted value into a clean one. Nothing can observe `_`, so nothing needs to
// attest it.

/// SB5056: reject any read of the don't-care binder `_`.
pub fn check_discard_reads(program: &Program) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    let funcs = function_returns(program);
    let mut sink = ReadSink {
        mode: SinkMode::Discard(&mut diags),
        funcs: &funcs,
    };
    for block in program.bodies() {
        check_reads_in_scope(block, &HashSet::new(), &mut sink);
    }
    diags
}

/// SB5017/SB5018: reject every read of a bash name before the program sets
/// it — in a word, in arithmetic, as a subscript's subject, and as the bare
/// operand of `len`, `join`, `keys`, `slice`, `attest … in` or `=NAME`.
///
/// The rule used to live in `validate_expr`, which sees only a word's
/// `$name` / `${name…}`, while `handled_elsewhere` silenced SB5031 for the
/// same names: every other read channel ran with nothing checking it. An
/// arithmetic read was empty or 0, and `len HOME` or `${HOME[0]}` ICEd.
/// Journal 152 found the braced-word instance of that shape, and that fix
/// added a second word channel rather than reaching the others.
///
/// Like SB5056, this runs on source names, before bindings, and after
/// `validate()`'s batch: the read walk relies on its SB4020 to keep an
/// assignment out of `$(( … ))`, and on SB5071 to keep every function
/// definition at the top of the program.
///
/// DG (journal 744): sash gives these names no meaning, so a program that
/// sets one has an ordinary variable. A read of a function's name stays
/// SB4019's, whose advice can be taken. DG (journal 745): the set must come
/// first — `str PATH=/foo/bar:$PATH` reads PATH before it sets it, so the
/// read is refused as a read of a name set nowhere is. `name_flow` decides
/// which sets reach each read; the read walk is SB5031's.
pub fn check_rejected_reads(program: &Program) -> Vec<Diagnostic> {
    name_flow::check(program)
}

fn flag_discard_name(name: &str, span: Span, diags: &mut Vec<Diagnostic>) {
    if is_discard_binder(name) {
        diags.push(discard_read_diag(span, name));
    }
}

/// The SB5056 diagnostic, shared by the expansion and arithmetic paths.
fn discard_read_diag(span: Span, name: &str) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5056",
        format!(
            "`{name}` is the don't-care binder — its value cannot be read. It \
             exists to bind and discard (so it is exempt from the dead-variable \
             gate and needs no attest); if you need the value, bind it to a \
             named variable instead"
        ),
    )
}

// ── SB5057 (DD#99): `readline` takes exactly one bare target, no flags ──
//
// `readline` is the line-terminated scalar read. It is a distinct construct,
// not a flag surface: the splitting forms are `read` (NUL fields into an
// array) and `map m = @{a:DISP}`. Keeping it flagless is the point of DD#99.

/// SB5057: reject a `readline` that is not exactly `readline NAME`.
pub fn check_readline_arity(program: &Program) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for block in program_blocks(program) {
        check_readline_in(block, &mut diags);
    }
    diags
}

fn check_readline_in(stmts: &[Statement], diags: &mut Vec<Diagnostic>) {
    for stmt in stmts {
        check_readline_stmt(stmt, diags);
    }
}

fn check_readline_stmt(stmt: &Statement, diags: &mut Vec<Diagnostic>) {
    if let StmtKind::Command(c) = &stmt.kind {
        let n = expr_literal_str(&c.name);
        if n == "readline" || n == "read" {
            check_one_readline(n, c, stmt.span, diags);
        }
    }
    for body in stmt.child_bodies() {
        check_readline_in(body, diags);
    }
}

/// One `readline` command: exactly one argument, a bare identifier.
fn check_one_readline(name: &str, c: &Command, span: Span, diags: &mut Vec<Diagnostic>) {
    let words: Vec<String> = c
        .args
        .iter()
        .map(expr_literal_str)
        .map(str::to_string)
        .collect();
    if let Some(flag) = words.iter().find(|w| w.starts_with('-')) {
        diags.push(readline_diag(
            span,
            &format!("`{name}` takes no flags — got `{flag}`"),
        ));
        return;
    }
    // `readline NAME`; `read [SRC] ARRAY` — the two-arg form splits a value
    // (DD#99). The TARGET is a binding, so it is always the bare last word.
    let max = if name == "read" { 2 } else { 1 };
    if words.is_empty() || words.len() > max {
        diags.push(readline_diag(
            span,
            &arity_complaint(name, max, words.len()),
        ));
        return;
    }
    if let Some(complaint) = sigil_complaint(name, &words) {
        diags.push(readline_diag(span, &complaint));
    }
}

/// DD#99's sigil rule at a read call: the TARGET is a binding (bare name), and
/// a two-arg `read`'s SOURCE is a value (sigilled). `read f g` is two
/// bindings and means nothing.
fn sigil_complaint(name: &str, words: &[String]) -> Option<String> {
    if !is_plain_identifier(words.last()?) {
        return Some(format!(
            "`{name}`'s target must be a bare name — it is a binding, not a value"
        ));
    }
    if words.len() == 2 && is_plain_identifier(&words[0]) {
        return Some(format!(
            "`{name}`'s source must be a value (`${}`), not a bare name — a bare \
             name is a binding",
            words[0]
        ));
    }
    None
}

/// The arity half of the SB5057 message.
fn arity_complaint(name: &str, max: usize, got: usize) -> String {
    let shape = if max == 2 {
        "a target name, optionally preceded by a source value"
    } else {
        "exactly one target name"
    };
    format!("`{name}` takes {shape} — got {got}")
}

fn readline_diag(span: Span, what: &str) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5057",
        format!(
            "{what}. `readline NAME` reads one line into one scalar and \
             `read ARRAY` reads NUL-separated fields into an array; for a \
             map use `map m = @{{a:DISP}}`"
        ),
    )
}

// ── SB5058 / SB5061 (DD#99): a named splat as a whole declaration value ──
//
// `map m = @{a:DISP}` consumes the array PAIRWISE. An odd count leaves a
// trailing element with no partner, and — exactly as DD#69 requires of an
// external-command splat whose array may be empty — the splat site must say
// what happens. A silently mis-paired map is the same shape of hazard as a
// silently-empty argument list.
//
// That is the only declaration a bare splat value belongs to. On an array it
// is SB5061, and on a scalar it is SB5025 like every other scalar position.

/// SB5058 / SB5061 / SB5025: a declaration whose value is a named splat.
///
/// Until journal 702 every declaration that was not a `map` got SB5061's
/// array text, so `str x=@s` was told about `array x = @s` and advised to
/// iterate a map it never named.
pub fn check_declaration_splats(program: &Program) -> Vec<Diagnostic> {
    let mut kinds = HashMap::new();
    for block in program_blocks(program) {
        crate::type_check::collect_collection_kinds(block, &mut kinds);
    }
    let mut diags = Vec::new();
    let mut visit = |stmt: &Statement| {
        let StmtKind::Declaration(d) = &stmt.kind else {
            return;
        };
        for a in &d.assignments {
            diags.extend(declaration_splat_diag(d, a, stmt.span, &kinds));
        }
    };
    for block in program_blocks(program) {
        crate::ir::walk_stmt_tree(block, &mut visit);
    }
    diags
}

fn declaration_splat_diag(
    d: &Declaration,
    a: &DeclAssignment,
    span: Span,
    kinds: &HashMap<String, bool>,
) -> Option<Diagnostic> {
    let value = a.value.as_ref()?;
    let pe = named_splat(value)?;
    match decl_target_kind(d) {
        TargetKind::Map => (pe.operator.as_deref() == Some("arrvals"))
            .then(|| map_disposition_diag(span, &pe.name, &a.name)),
        TargetKind::Array => {
            let lhs = collection_decl_head(d, &a.name);
            let source_is_map = kinds.get(&pe.name) == Some(&true);
            Some(array_from_splat_diag(span, &lhs, pe, source_is_map))
        }
        TargetKind::Scalar => Some(named_splat_scalar_diag(value.span)),
    }
}

/// The named-array splat an expression is — `@a`, `@{a:!}`, `@{a:-WORD}`,
/// `@{a:?…}` or `@{a:~}` — or `None`.
fn named_splat(expr: &Expr) -> Option<&ParameterExpansion> {
    let ExprKind::ParameterExpansion(pe) = &expr.kind else {
        return None;
    };
    is_arrvals_splat_op(pe.operator.as_deref()).then_some(pe)
}

/// The subject of ANY `@name` splat (with or without a disposition).
pub(crate) fn any_splat_source(value: &Expr) -> Option<&str> {
    named_splat(value).map(|pe| pe.name.as_str())
}

/// SB5061: a named splat as the whole value of an array, quoted back with
/// `lhs`, the assignment's head as written.
///
/// A bare splat value is how a map is built (DD#99), so on an array it is
/// never what was meant. From an array source the elements belong inside the
/// list, which is the advice. From a map source it is a different mistake:
/// DD#75 rejects assigning a map to an array, so `(@m)` is not advised.
fn array_from_splat_diag(
    span: Span,
    lhs: &str,
    pe: &ParameterExpansion,
    source_is_map: bool,
) -> Diagnostic {
    let splat = splat_spelling(pe);
    let message = if source_is_map {
        format!(
            "`{lhs}{splat}` — `{src}` is a map, and assigning a map to an array \
             is rejected (DD#75): it reads as the inverse of building a map \
             from an array (DD#99) but is not one, because `@{src}` splats only \
             the values. Traverse the map explicitly: `for k in $(keys {src})` \
             for its keys, or `for v in @{src}` for its values",
            src = pe.name,
        )
    } else {
        format!(
            "`{lhs}{splat}` — an array's value is a `( … )` list, and a bare \
             splat as the whole value is how a map is built from an array \
             (DD#99), not an array. To take its elements, write the splat \
             inside the list: `{lhs}({splat})`"
        )
    };
    Diagnostic::error_span(span, "SB5061", message)
}

/// A named splat as the author can write it. The brace-less `@a:~` is lexed
/// into the braced word, so the braced spelling is the canonical one.
///
/// Parsing leaves exactly three splat operators: every other `arrvals_<op>`
/// is a per-element transform (SB4034) or a retired bracket form (SB4038),
/// and a parse rejection is fatal. Reaching the last arm means that gate let
/// one through.
fn splat_spelling(pe: &ParameterExpansion) -> String {
    let name = &pe.name;
    let bang = if pe.taint_off { "!" } else { "" };
    match (pe.operator.as_deref(), pe.operand.as_deref()) {
        (Some("arrvals"), _) => advised_splat(name, pe.taint_off),
        (Some("arrvals_default"), None) => format!("@{{{name}:{bang}~}}"),
        (Some("arrvals_default"), Some(word)) => {
            format!("@{{{name}:{bang}-{}}}", disposition_word(word))
        }
        (Some("arrvals_abort"), None) => format!("@{{{name}:{bang}?}}"),
        // `@{a:?}` is the wordless abort, so an empty message needs its quotes.
        (Some("arrvals_abort"), Some(word)) if disposition_word(word).is_empty() => {
            format!("@{{{name}:{bang}?''}}")
        }
        (Some("arrvals_abort"), Some(word)) => {
            format!("@{{{name}:{bang}?{}}}", disposition_word(word))
        }
        (op, _) => unreachable!(
            "splat operator {op:?} reached validation; SB4034/SB4038 reject it at parse"
        ),
    }
}

/// A disposition WORD as written. Parsing strips one pair of enclosing single
/// quotes, and a `$` is only legal inside them (SB4070), so either case needs
/// the quotes restored.
fn disposition_word(word: &Expr) -> String {
    let ExprKind::Literal(text) = &word.kind else {
        unreachable!("a splat disposition WORD is parsed as a literal");
    };
    let quoted = text.len() >= 2 && text.starts_with('\'') && text.ends_with('\'');
    if quoted || text.contains('$') {
        format!("'{text}'")
    } else {
        text.clone()
    }
}

fn map_disposition_diag(span: Span, source: &str, target: &str) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5058",
        format!(
            "`{target} = @{source}` must state what happens to an odd \
             element count — the array is consumed pairwise. Use \
             `@{{{source}:-KEY}}` (the trailing element becomes the value of \
             KEY), `@{{{source}:?MSG}}` (abort), or `@{{{source}:~}}` (discard \
             it)"
        ),
    )
}

// ── SB5059 (DD#99): `echo -n` is retired — the spelling is `write` ──
//
// `echo` terminates its output, `write` does not; neither takes a flag. This
// is DD#60/#75's "distinct constructs over flags" applied to the last flag
// `echo` had. The transform still synthesises `echo -n` when desugaring
// `write`, which is fine: this check runs on the SOURCE, before the transform.

/// SB5059: reject a source-level `echo -n`.
pub fn check_echo_no_flags(program: &Program) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for block in program_blocks(program) {
        check_echo_flags_in(block, &mut diags);
    }
    diags
}

fn check_echo_flags_in(stmts: &[Statement], diags: &mut Vec<Diagnostic>) {
    for stmt in stmts {
        check_echo_flags_stmt(stmt, diags);
    }
}

fn check_echo_flags_stmt(stmt: &Statement, diags: &mut Vec<Diagnostic>) {
    if let StmtKind::Command(c) = &stmt.kind {
        if expr_literal_str(&c.name) == "echo" && expr_literal_str_at(&c.args, 0) == "-n" {
            diags.push(Diagnostic::error_span(
                stmt.span,
                "SB5059",
                "`echo -n` is retired — write `write` instead. `echo` ends its \
                 output with a newline and `write` does not; neither takes a flag"
                    .to_string(),
            ));
        }
    }
    for body in stmt.child_bodies() {
        check_echo_flags_in(body, diags);
    }
}

/// The literal text of `args[i]`, or "" when absent or non-literal.
fn expr_literal_str_at(args: &[Expr], i: usize) -> &str {
    args.get(i).map(expr_literal_str).unwrap_or("")
}

/// DD#63: `match S P` (boolean / `$( )` value) or `match S P ARR` (captures),
/// and `matchall S P ARR` (every match — the out-array is mandatory, since
/// "all matches" has no single value to be).
///
/// Any other count used to be accepted in silence: the 3-arg out-array
/// lowering declined the shape, the 2-arg boolean lowering picked it up and
/// ignored the surplus, and the command reported a SUCCESS it had not
/// checked — so `if match S P g h` took the then-branch with `g` empty.
pub fn check_match_arity(program: &Program) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for block in program_blocks(program) {
        check_match_arity_in(block, &mut diags);
    }
    diags
}

fn check_match_arity_in(stmts: &[Statement], diags: &mut Vec<Diagnostic>) {
    for stmt in stmts {
        check_match_arity_stmt(stmt, diags);
    }
}

fn check_match_arity_stmt(stmt: &Statement, diags: &mut Vec<Diagnostic>) {
    if let StmtKind::Command(c) = &stmt.kind {
        diags.extend(command_name_arity_diags(c, stmt.span));
    }
    for body in stmt.child_bodies() {
        check_match_arity_in(body, diags);
    }
}

/// The per-command checks this walk carries, each keyed on the command name
/// and each returning at most one diagnostic. Collected rather than pushed so
/// that adding a check does not deepen the walk above.
fn command_name_arity_diags(c: &crate::ir::Command, span: Span) -> Vec<Diagnostic> {
    let name = expr_literal_str(&c.name);
    let mut out = Vec::new();
    out.extend(match_arity_diag(name, c.args.len(), span));
    out.extend(retired_bulk_read_diag(name, span));
    out.extend(wait_arity_diag(name, c.args.len(), span));
    out.extend(termination_arity_diag(name, c.args.len(), span));
    out
}

fn termination_arity_diag(name: &str, got: usize, span: Span) -> Option<Diagnostic> {
    if !matches!(name, "exit" | "fail") || got <= 1 {
        return None;
    }
    Some(Diagnostic::error_span(
        span,
        "SB4045",
        format!("`{name}` expects at most one integer status but got {got} arguments"),
    ))
}

/// DD#126: `- wait` or `- wait PID`, and nothing else.
///
/// `check_cmdsub_arity` and `check_arith_sexpr_arity` cover the two *value*
/// spellings off `value_intrinsic_arity`; this is the statement spelling,
/// which neither sees. Without it `- wait 1 2` compiled and the surplus was
/// discarded in silence — the same shape as the `match S P g h` above.
fn wait_arity_diag(name: &str, got: usize, span: Span) -> Option<Diagnostic> {
    if name != "wait" {
        return None;
    }
    let arity = crate::ssa::value_intrinsic_arity("wait")?;
    if arity.contains(&got) {
        return None;
    }
    Some(Diagnostic::error_span(
        span,
        "SB4045",
        format!(
            "`wait` expects {} but got {got} — `wait` reaps any child, \
             `wait PID` reaps that one",
            arity_phrase(&arity)
        ),
    ))
}

/// DD#99 stage 6: `mapfile` / `readarray` are retired. Point at the
/// replacement rather than letting them fall through to SB5011 "command not
/// found", which would send the author looking for a missing binary.
fn retired_bulk_read_diag(name: &str, span: Span) -> Option<Diagnostic> {
    if !matches!(name, "mapfile" | "readarray") {
        return None;
    }
    Some(Diagnostic::error_span(
        span,
        "SB5060",
        format!(
            "`{name}` is retired (DD#99). To split a file into lines use \
             `matchall $s \"[^\\x0a]+\" ARR` on its contents, or read \
             NUL-separated fields with `tr '\\n' '\\0' < f | read ARR`; \
             for a map, pair the array with `map m = @{{ARR:DISP}}`."
        ),
    ))
}

// ── SB4045/SB5085: the `argv [N] a` out-param form (DD#60) ───────────
//
// `argv` was the one fill builtin with no shape check. Its lowering
// (`transform::stmt_handlers::handle_argv`) returned `None` for any shape it
// could not lower, and `None` there means "not a builtin" — so the statement
// became an ordinary command named `argv`, compiled clean, and died at
// runtime with `sash: bug: bare command passed to sash_exec`. Eight spellings
// reached it, including `argv "1" a`: the index was read with `expr_to_string`,
// a *display* renderer that kept the quotes, so `"1"` never parsed as 1.
//
// (That renderer is now `literal_name_of`, which ICEs on a non-literal
// rather than rendering one; this rule is what keeps it unreached.)
//
// The target is `flag_fill_target`'s (SB5063); this covers arity and index.

/// SB4045/SB5085: every `argv` statement has a lowerable shape.
pub fn check_argv_form(program: &Program) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for block in program_blocks(program) {
        check_argv_form_in(block, &mut diags);
    }
    diags
}

fn check_argv_form_in(stmts: &[Statement], diags: &mut Vec<Diagnostic>) {
    for stmt in stmts {
        check_argv_form_stmt(stmt, diags);
    }
}

fn check_argv_form_stmt(stmt: &Statement, diags: &mut Vec<Diagnostic>) {
    if let StmtKind::Command(c) = &stmt.kind {
        diags.extend(argv_form_diag(c, stmt.span));
    }
    for body in stmt.structural_bodies() {
        check_argv_form_in(body, diags);
    }
    // A producer takes the `$(argv)` splat exemption, so it needs
    // `check_argv_form_cmdsub` rather than the plain recursion.
    for body in stmt.cmdsub_bodies() {
        check_argv_form_cmdsub(body, diags);
    }
}

/// `argv` as a capture's producer.
///
/// The splat `$(argv)` / `$(argv N)` is an **expression**, and `transform`
/// resolves it as a capture's producer (DD#139), so it is exempt from the
/// statement shape check. The fill `argv a` / `argv N a` is a statement, and
/// SB5113 refuses it as a producer.
///
/// `argv` cannot simply join `VALUE_ONLY_INTRINSICS` the way `keys` did —
/// statement position is exactly where DD#60's out-param fill lives. It is the
/// splat *spelling* that is not a statement.
fn check_argv_form_cmdsub(stmts: &[Statement], diags: &mut Vec<Diagnostic>) {
    if !cmdsub_is_argv_splat(stmts) {
        check_argv_form_in(stmts, diags);
    }
}

/// This capture's producer is the splat spelling `argv` / `argv N`, so the
/// capture is an *expression* and its producer no statement at all.
///
/// Shared, because two passes need the same exemption and they disagreed once
/// already: `check_fill_target_in` read the `N` of `$(argv 1)` as a fill
/// target and rejected the canonical `for x in $(argv 1)` with SB5063. DD#60
/// gives the splat and the out-param fill the same spelling at one argument —
/// `is_argv_splat_stmt` is the discriminator, and every pass that walks into a
/// body has to consult it rather than re-deciding.
fn cmdsub_is_argv_splat(stmts: &[Statement]) -> bool {
    matches!(stmts, [stmt] if is_argv_splat_stmt(stmt))
}

/// A statement that is the splat spelling `argv` / `argv N`.
fn is_argv_splat_stmt(stmt: &Statement) -> bool {
    let Some(c) = crate::ir::value_command(stmt) else {
        return false;
    };
    expr_literal_str(&c.name) == "argv" && argv_command_is_splat(c)
}

/// The complaint for one `argv` command, or `None` if its shape is lowerable.
fn argv_form_diag(c: &Command, span: Span) -> Option<Diagnostic> {
    if expr_literal_str(&c.name) != "argv" {
        return None;
    }
    match c.args.len() {
        1 => None,
        2 => argv_index_diag(&c.args[0], span),
        n => Some(Diagnostic::error_span(
            span,
            "SB4045",
            format!(
                "`argv` takes `a` (every argument) or `N a` (arguments from \
                 N) — got {n} argument(s)"
            ),
        )),
    }
}

/// The index of `argv N a` must be a **bare** non-negative decimal literal
/// that fits `i64`. `ArgvFill` carries a constant start, so a quoted (`"1"`),
/// sigilled (`$n`) or bracketed (`[1]`) spelling names no index at all — the
/// same rule, and the same reason, as SB5063 for the target.
///
/// A compile-time-constant start is the **rule**, not a gap awaiting a fix
/// (DG, 2026-09-22): both alternatives the message names were measured to
/// compile and run, and between them they cover what a runtime start would
/// buy. The advice is deliberately generic — it reads correctly both for the
/// user who merely over-quoted a literal and for the user who wanted `$n`.
fn argv_index_diag(index: &Expr, span: Span) -> Option<Diagnostic> {
    if is_bare_index_literal(index) {
        return None;
    }
    Some(Diagnostic::error_span(
        span,
        "SB5085",
        "`argv N a`'s index must be a bare non-negative integer literal that \
         fits a 64-bit integer — the fill start is fixed at compile time. For \
         a start that varies at run time, fill the whole array (`argv a`) and \
         index it (`${a[$n]}`), or loop over `for x in $(argv)` and skip the \
         ones you do not want"
            .to_string(),
    ))
}

/// A bare non-negative decimal literal that fits `i64` — the only spelling of
/// an `argv` start index. Shared by [`argv_index_diag`] (which rejects every
/// other spelling of the fill start) and [`argv_command_is_splat`] (which uses
/// it to tell `$(argv 1)` from `argv a`); they must agree, or a spelling one
/// rejects becomes an array name to the other.
fn is_bare_index_literal(index: &Expr) -> bool {
    let text = expr_literal_str(index);
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()) && text.parse::<i64>().is_ok()
}

/// The complaint for one `keys` command, or `None` if its shape is legal here.
///
/// DD#75 §3 gives `keys` two forms, and unlike `argv`'s they are told apart by
/// **arity alone** — no splat/fill discriminator is needed:
///
/// - `keys m k` (two arguments) is the out-param fill. It is a statement, and
///   legal wherever a statement is.
/// - `$(keys m)` (one argument) is the array splat. It is an *expression*, and
///   `transform` resolves it only as the producer of a `$( … )` that sources a
///   for-in loop.
///
/// The one-argument form in any other position is SB5073, with the same
/// meaning it had when `keys` was in `VALUE_ONLY_INTRINSICS`: a value form
/// where its value has nowhere to go. It left that list because the list keys
/// off the *name*, and `keys` now has a spelling that is a legal statement.
///
/// The wording names **both** repairs. An earlier one named only the for-in
/// form, because at the time that was the only thing an author could do with a
/// map's keys; `keys m k` is usually what someone writing `keys m` as a
/// statement actually meant.
///
/// Both repairs quote the operand back, so they are advice only when it can
/// have keys: [`keys_form_repairs`] asks the scope what the operand is.
fn keys_form_diag(c: &Command, pos: CmdPos, scope: &KeysScope) -> Option<Diagnostic> {
    let complaint = match (c.args.len(), pos) {
        // The out-param fill: a statement, legal in any statement position.
        (2, _) | (1, CmdPos::Producer) => return None,
        (1, CmdPos::Statement) => {
            "`keys` splats a collection — it produces a sequence of values, \
             not a statement, and a bare statement would discard them"
        }
        (n, _) => {
            return Some(Diagnostic::error_span(
                c.name.span,
                "SB4045",
                format!(
                    "`keys` takes `m` (splat the keys of map m, as the source \
                     of a for-in loop) or `m k` (snapshot them into array k) \
                     — got {n} argument(s)"
                ),
            ))
        }
    };
    let repairs = keys_form_repairs(&c.args[0], scope);
    Some(Diagnostic::error_span(
        c.name.span,
        "SB5073",
        format!("{complaint}{repairs}"),
    ))
}

/// What follows SB5073's complaint about a misplaced `keys` splat: both
/// repairs for a map, the same with a slot's condition, or — for a name that
/// has no keys — why not, since both repairs would be SB4030 as written.
///
/// SB5073 stops compilation before SB5062 could report a sigilled operand, so
/// `keys @m` and `keys $m` are judged, and repaired, as the name they spell.
/// An operand that is no name at all gets the template `m`, as SB5062's
/// advice does, never the author's text quoted back as if it were one.
fn keys_form_repairs(operand: &Expr, scope: &KeysScope) -> String {
    let (map, operand) = match classify_operand(operand) {
        OperandForm::Bare => {
            let name = expr_literal_str(operand);
            (name.to_string(), scope.keys_operand(name))
        }
        OperandForm::Splat(name) | OperandForm::Dollar(name) => {
            let operand = scope.keys_operand(&name);
            (name, operand)
        }
        OperandForm::Other => ("m".to_string(), KeysOperand::Map),
    };
    let repairs = format!(
        ". To snapshot the keys into an array, name it: `keys {map} k`. To \
         iterate them, `for k in $(keys {map})`"
    );
    match operand {
        KeysOperand::Map => repairs,
        KeysOperand::Slot => format!("{repairs}{}", slot_condition(&map)),
        KeysOperand::NotMap(reason) => format!(". In any form, `keys` needs a map: {reason}"),
    }
}

fn slice_form_diag(c: &Command) -> Option<Diagnostic> {
    let Some((source, _, _)) = c.slice_operands() else {
        return Some(Diagnostic::error_span(
            c.name.span,
            "SB4045",
            "`slice` takes SOURCE START [COUNT] DEST".to_string(),
        ));
    };
    if !is_plain_identifier(expr_literal_str(source)) {
        return Some(Diagnostic::error_span(
            source.span,
            "SB5062",
            "`slice` takes a bare indexed-array source name, not a value or splat".to_string(),
        ));
    }
    None
}

fn match_arity_diag(name: &str, n: usize, span: Span) -> Option<Diagnostic> {
    let complaint = match name {
        "match" if n != 2 && n != 3 => {
            format!("`match` takes `S P` (boolean) or `S P ARR` (captures) — got {n} arguments")
        }
        "matchall" if n != 3 => format!(
            "`matchall` takes `S P ARR` — got {n} arguments. The out-array is \
             required: every match is appended, so there is no single value to \
             return"
        ),
        _ => return None,
    };
    Some(Diagnostic::error_span(span, "SB4045", complaint))
}

/// SB5080 (DD#100 Part B): the collection-slot names `A`–`E` and the
/// function-argument array `args` are **reserved**, "rejected as user
/// variables at top level and inside functions". A `for` variable and an
/// `attest` predicate binder (DD#61) introduce a user variable, but neither is
/// a *declaration*, so neither the DD#86 shadowing gate (which DD#86
/// explicitly exempts for-variables from) nor the SB5052 write gate saw them.
/// Without this, `for A in @B { … }` inside a function gives one name two
/// simultaneous meanings: `$A` reads the loop variable while `len A` /
/// `join A` / `${A[0]}` read the slot. An attest binder splits the same way:
/// `attest A in a [[ $A == x ]]` judges each element, then `len A` reads the
/// slot. `bindings::local_name` excludes both names, so neither is localised.
///
/// Both binders are literal words read off a well-formed node, so this runs
/// with the naming guards before every semantic check (`ReservedScope`).
pub fn check_reserved_input_binders(program: &Program) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for stmt in program.bodies().flatten() {
        check_reserved_input_binders_stmt(stmt, &mut diags);
    }
    diags
}

fn check_reserved_input_binders_stmt(stmt: &Statement, diags: &mut Vec<Diagnostic>) {
    diags.extend(reserved_input_binders(stmt));
    for s in stmt.child_bodies().into_iter().flatten() {
        check_reserved_input_binders_stmt(s, diags);
    }
}

/// The diagnostics for this statement's own binders: a `for` header's
/// variable, an attest-all predicate's binders, or a function's named
/// parameters (DD#141 rule 8).
fn reserved_input_binders(stmt: &Statement) -> Vec<Diagnostic> {
    match &stmt.kind {
        StmtKind::For(f) => reserved_binder_diag(&f.variable, ReservedBinder::For, stmt.span)
            .into_iter()
            .collect(),
        StmtKind::Command(c) => attest_predicate_binders(c)
            .into_iter()
            .filter_map(|b| reserved_binder_diag(b, ReservedBinder::Attest, stmt.span))
            .collect(),
        StmtKind::Function(f) => f
            .params
            .iter()
            .filter_map(|p| reserved_binder_diag(&p.name, ReservedBinder::Parameter, p.span))
            .collect(),
        _ => Vec::new(),
    }
}

/// The binder forms SB5080 names, so its message says which to rename.
#[derive(Clone, Copy)]
enum ReservedBinder {
    For,
    Attest,
    Parameter,
}

impl ReservedBinder {
    fn what(self) -> &'static str {
        match self {
            ReservedBinder::For => "a `for` variable",
            ReservedBinder::Attest => "an `attest` binder",
            ReservedBinder::Parameter => "a parameter",
        }
    }

    fn noun(self) -> &'static str {
        match self {
            ReservedBinder::For => "loop variable",
            ReservedBinder::Attest => "binder",
            ReservedBinder::Parameter => "parameter",
        }
    }

    /// Why `args` cannot be this binder. A loop variable or binder would
    /// write it; a parameter would take the name of the actuals it leaves.
    fn args_reason(self) -> &'static str {
        match self {
            ReservedBinder::For | ReservedBinder::Attest => "it is immutable",
            ReservedBinder::Parameter => {
                "it holds the actuals after the named parameters (DD#141 rule 3)"
            }
        }
    }
}

/// The SB5080 diagnostic for a binder that takes a reserved name, or `None`
/// when the name is the user's to use.
fn reserved_binder_diag(name: &str, form: ReservedBinder, span: Span) -> Option<Diagnostic> {
    let (what, noun) = (form.what(), form.noun());
    let msg = if is_collection_slot(name) {
        format!(
            "`{name}` is a reserved collection-slot name (DD#100) and cannot be \
             {what} — inside a function `${name}` would read the {noun} while \
             `len {name}` read the slot. Rename the {noun}"
        )
    } else if name == "args" {
        format!(
            "`args` is the reserved function-argument array (DD#92) and cannot be \
             {what} — {}. Rename the {noun}",
            form.args_reason()
        )
    } else {
        return None;
    };
    Some(Diagnostic::error_span(span, "SB5080", msg))
}

/// Which half of the naming guard (DD#125, and DD#58's function names) to
/// check. The two run in different phases, and the split is not cosmetic.
///
/// `Bindings` reads a name straight off a well-formed node (an assignment
/// LHS, a declaration, a `for` variable, a `fn` name), so nothing can
/// mis-extract it — it is safe to run as the very first gate, and it has to,
/// because a naming violation is logically prior to every semantic check.
///
/// `CommandTargets` reads a name out of a *command*, through an extractor
/// that an earlier check may already have rejected the shape of: `read -a
/// arr -d :` is SB5057, and `collect_read_targets` hands back the `-d`
/// flag's argument `:`. Run early, that masks the arity error and asks the
/// author to rename a delimiter.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ReservedScope {
    Bindings,
    CommandTargets,
}

pub fn check_duplicate_function_definitions(program: &Program) -> Vec<Diagnostic> {
    let mut first_sites: HashMap<&str, Span> = HashMap::new();
    let mut diags = Vec::new();
    for (function, span, _) in program.function_def_sites() {
        if let Some(first) = first_sites.get(function.name.as_str()) {
            diags.push(Diagnostic::error_span(
                span,
                "SB5109",
                format!(
                    "duplicate function definition `{}`; first defined at {}:{} (DD#86 permits one definition per name)",
                    function.name, first.line, first.col
                ),
            ));
        } else {
            first_sites.insert(&function.name, span);
        }
    }
    diags
}

/// DD#125 / DD#58: a name that already means something is not the user's to
/// bind. Walks every site that *introduces* a name — the same set
/// `collect_scope_names` enumerates (assignment LHS, declarations, `for`
/// variables, read/`argv`/`match`/`keys` out-params, DD#93 attest-convert
/// targets) plus `fn` names and DD#61 attest predicate binders — and rejects:
///
/// - a **reserved** name with SB5092. Without this, `is_reserved_name`'s three
///   resolution positions disagree: `fn getpid -> int { return 42 }` yielded
///   the *intrinsic* in `$(( (getpid) ))` and `42` in `$(getpid)`, in one
///   program. Reserving is also what makes a bare arithmetic word
///   unambiguous, so `$(( wait ))` can name the intrinsic rather than an
///   undeclared variable.
/// - a user **function's** name with SB4019 (DD#58, "Name collision"). A bare
///   arithmetic word resolves to the function, so `int f=3` beside `fn f`
///   meant the function in `$(( f ))` and the variable in `$f`. Every binder
///   form and every scope is covered: the check used to live in the
///   transform's plain-assignment handler, which saw neither a declaration
///   nor a `for`/`read`/attest binder.
///
/// `names` restores a bound program's local names (`__{owner}_{name}`) to the
/// spelling the author wrote. The structural batch checks the source program
/// and passes the identity (`SourceNames::default()`).
pub(crate) fn check_reserved_names(
    program: &Program,
    scope: ReservedScope,
    names: &crate::bindings::SourceNames,
) -> Vec<Diagnostic> {
    let guard = NameGuard {
        scope,
        functions: program.function_defs().map(|f| f.name.as_str()).collect(),
        names,
    };
    let mut diags = Vec::new();
    for stmt in program.bodies().flatten() {
        guard.check_stmt(stmt, &mut diags);
    }
    dedup_identical(diags)
}

/// Drop byte-identical repeats. A pass that reports per occurrence can meet
/// one fact twice at one location: `for (( f = 0; …; f++ ))` binds `f` in two
/// clauses that both carry the loop's span, and the reads in `"$x ${x}"` both
/// carry the word's. A second identical line tells the author nothing.
fn dedup_identical(diags: Vec<Diagnostic>) -> Vec<Diagnostic> {
    let mut unique: Vec<Diagnostic> = Vec::with_capacity(diags.len());
    for d in diags {
        if !unique.contains(&d) {
            unique.push(d);
        }
    }
    unique
}

struct NameGuard<'a> {
    scope: ReservedScope,
    functions: HashSet<&'a str>,
    names: &'a crate::bindings::SourceNames,
}

impl NameGuard<'_> {
    fn check_stmt(&self, stmt: &Statement, diags: &mut Vec<Diagnostic>) {
        let span = stmt.span;
        match (&stmt.kind, self.scope) {
            (StmtKind::Assignment(a), ReservedScope::Bindings) => {
                self.flag(&a.name, "variable", span, diags)
            }
            // `int a=1, b=2` binds both.
            (StmtKind::Declaration(d), ReservedScope::Bindings) => {
                for a in &d.assignments {
                    self.flag(&a.name, "variable", span, diags);
                }
            }
            (StmtKind::For(f), ReservedScope::Bindings) => {
                self.flag(&f.variable, "`for` variable", span, diags)
            }
            // The definition is what the other binders are compared against;
            // a second definition of the same name is SB5109's. Its named
            // parameters are binders like any other (DD#141 rule 8).
            (StmtKind::Function(f), ReservedScope::Bindings) => self.check_function(f, span, diags),
            (StmtKind::Command(c), ReservedScope::CommandTargets) => {
                self.flag_command_bindings(c, span, diags)
            }
            _ => {}
        }
        for s in stmt.child_bodies().into_iter().flatten() {
            self.check_stmt(s, diags);
        }
    }

    fn check_function(&self, f: &Function, span: Span, diags: &mut Vec<Diagnostic>) {
        flag_reserved(&f.name, "function", span, diags);
        for p in &f.params {
            self.flag(&p.name, "parameter", p.span, diags);
        }
    }

    /// Names a *command* introduces: `read`/`readline`/`argv`/`match`/`keys`
    /// out-params, DD#93's attest-convert target, and DD#61's predicate
    /// binders. Sorted, because two bindings in one command would otherwise be
    /// diagnosed in hash order.
    ///
    /// The predicate binders are not in `command_bound_names`: they are local
    /// to the predicate, so scope collection and SB4044 must not see them.
    fn flag_command_bindings(&self, c: &Command, span: Span, diags: &mut Vec<Diagnostic>) {
        let mut set = HashSet::new();
        command_bound_names(c, &mut set);
        let mut targets: Vec<_> = set.into_iter().map(|t| (t, "variable")).collect();
        targets.extend(
            attest_predicate_binders(c)
                .into_iter()
                .map(|b| (b.to_string(), "predicate binder")),
        );
        targets.sort();
        for (name, what) in targets {
            self.flag(&name, what, span, diags);
        }
    }

    /// SB5092 for a reserved name, else SB4019 for a function's. `what` names
    /// the binding form so the message says which one to rename.
    fn flag(&self, name: &str, what: &str, span: Span, diags: &mut Vec<Diagnostic>) {
        let name = self.names.original(name);
        if crate::resolve::is_reserved_name(name) {
            flag_reserved(name, what, span, diags);
        } else if self.functions.contains(name) {
            diags.push(Diagnostic::error_span(
                span,
                "SB4019",
                format!("{what} '{name}' collides with function '{name}' — rename one"),
            ));
        }
    }
}

/// DD#61: the predicate-local binders of an attest-all, `attest x in a [[ … ]]`
/// (one) or `attest k v in m [[ … ]]` (two). A scalar attest binds nothing.
fn attest_predicate_binders(c: &Command) -> Vec<&str> {
    if expr_literal_str(&c.name) != "attest" {
        return Vec::new();
    }
    match crate::ir::classify_attest(&c.args) {
        Some((crate::ir::AttestForm::Indexed { binder, .. }, _)) => vec![binder],
        Some((crate::ir::AttestForm::Map { key, val, .. }, _)) => vec![key, val],
        Some((crate::ir::AttestForm::Scalar { .. }, _)) | None => Vec::new(),
    }
}

/// Push SB5092 when `name` is the compiler's. `what` names the binding form
/// so the message says which one to rename.
fn flag_reserved(name: &str, what: &str, span: Span, diags: &mut Vec<Diagnostic>) {
    if !crate::resolve::is_reserved_name(name) {
        return;
    }
    diags.push(Diagnostic::error_span(
        span,
        "SB5092",
        format!(
            "`{name}` is a name the compiler already understands, so it cannot \
             also be a {what} (DD#125). sash resolves a bare name differently in \
             an arithmetic sexpr, a `$( )` word, and a bare arithmetic operand, \
             so a user binding that shadows one would mean two different things \
             in one program. Rename the {what}"
        ),
    ));
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LoopTransferKind {
    Break,
    Continue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LoopTransfer {
    pub(crate) source: NodeSource,
    pub(crate) target: NodeSource,
    pub(crate) kind: LoopTransferKind,
}

#[derive(Default)]
pub(crate) struct LoopControlAnalysis {
    pub(crate) transfers: HashMap<NodeId, LoopTransfer>,
    pub(crate) diagnostics: Vec<Diagnostic>,
}

/// SB5081: `break`/`continue` outside any enclosing loop. The transform lowers
/// both through `state.loop_stack`, and an empty stack makes them a **silent
/// no-op** — the statement compiles and does nothing. bash warns; sash rejects.
/// A function body starts a fresh context: a `break` lexically inside a
/// function is not inside a loop even when the call site is. So does a
/// capture's producer, which can hold no `break` or `continue` (SB5113,
/// DD#139); before that, a `$( … )` body that inherited the loop let `break`
/// branch out of the open capture, losing every later write.
///
/// SB5097 applies the same principle to the optional loop **count**, which
/// reaches the same no-op by a second route: the transform guards on
/// `n > 0 && depth > 0`, so `continue 0` fell through and did nothing at all
/// while bash fails the builtin ("loop count out of range") and abandons the
/// loop. A count that is not a literal decimal was worse than a no-op — a
/// non-literal `continue $k` crashed the compiler in `literal_name_of`, and a
/// non-numeric `continue abc` silently became `continue 1` via `unwrap_or(1)`.
pub(crate) fn check_loop_control_context(program: &Program) -> LoopControlAnalysis {
    let mut analysis = LoopControlAnalysis::default();
    for stmt in program.bodies().flatten() {
        check_loop_control_stmt(stmt, &mut Vec::new(), &mut analysis);
    }
    analysis
}

fn check_loop_control_stmt(
    stmt: &Statement,
    loops: &mut Vec<NodeSource>,
    analysis: &mut LoopControlAnalysis,
) {
    match &stmt.kind {
        StmtKind::Command(c) => {
            check_loop_control_command(c, stmt, loops, analysis);
            descend_loop_control(stmt, loops, analysis);
        }
        // A loop body is a loop context; a function body resets it.
        StmtKind::For(_) | StmtKind::While(_) => {
            loops.push(stmt.source);
            descend_loop_control(stmt, loops, analysis);
            loops.pop();
        }
        StmtKind::CFor(f) => check_c_for_loop_control(f, stmt.source, loops, analysis),
        StmtKind::Function(f) => {
            check_loop_control_body(&f.body, &mut Vec::new(), analysis);
        }
        _ => descend_loop_control(stmt, loops, analysis),
    }
}

fn check_c_for_loop_control(
    f: &CFor,
    source: NodeSource,
    loops: &mut Vec<NodeSource>,
    analysis: &mut LoopControlAnalysis,
) {
    check_loop_control_body(&f.init, loops, analysis);
    loops.push(source);
    for s in f.condition.iter().chain(&f.body).chain(&f.update) {
        check_loop_control_stmt(s, loops, analysis);
    }
    loops.pop();
}

fn check_loop_control_body(
    body: &[Statement],
    loops: &mut Vec<NodeSource>,
    analysis: &mut LoopControlAnalysis,
) {
    for stmt in body {
        check_loop_control_stmt(stmt, loops, analysis);
    }
}

/// Recurse into every child body: a structural body carries the loop context
/// unchanged, and a capture's producer starts a fresh one. A producer can hold
/// no `break` or `continue` (SB5113), and none reaches through a capture to an
/// enclosing loop.
fn descend_loop_control(
    stmt: &Statement,
    loops: &mut Vec<NodeSource>,
    analysis: &mut LoopControlAnalysis,
) {
    for s in stmt.structural_bodies().into_iter().flatten() {
        check_loop_control_stmt(s, loops, analysis);
    }
    for s in stmt.cmdsub_bodies().into_iter().flatten() {
        check_loop_control_stmt(s, &mut Vec::new(), analysis);
    }
}

fn check_loop_control_command(
    command: &Command,
    stmt: &Statement,
    loops: &[NodeSource],
    analysis: &mut LoopControlAnalysis,
) {
    if let Some(diag) = loop_control_diag(command, stmt.span, !loops.is_empty()) {
        analysis.diagnostics.push(diag);
        return;
    }
    let kind = match expr_literal_str(&command.name) {
        "break" => LoopTransferKind::Break,
        "continue" => LoopTransferKind::Continue,
        _ => return,
    };
    if let Some(id) = stmt.source.id {
        let levels = command.args.first().map(expr_literal_str);
        let index = loop_jump_index(levels, loops.len()).expect("validated enclosing loop");
        analysis.transfers.insert(
            id,
            LoopTransfer {
                source: stmt.source,
                target: loops[index],
                kind,
            },
        );
    }
}

/// The SB5081 diagnostic for a `break`/`continue` with no enclosing loop, and
/// the SB5097 diagnostics for a loop count that cannot mean what it says.
fn loop_control_diag(c: &Command, span: Span, in_loop: bool) -> Option<Diagnostic> {
    let name = expr_literal_str(&c.name);
    if name != "break" && name != "continue" {
        return None;
    }
    if !in_loop {
        return Some(Diagnostic::error_span(
            span,
            "SB5081",
            format!(
                "`{name}` is not inside a loop — it would compile to a silent \
                 no-op. Remove it, or move it into a `for`/`while` body"
            ),
        ));
    }
    loop_count_diag(name, c, span)
}

/// SB5097: the optional loop count on `break`/`continue`.
///
/// The count is read once, at compile time, and selects an entry of the
/// transform's loop stack. Every spelling that cannot do that is rejected here
/// rather than silently reinterpreted:
///
/// - **more than one argument** — bash fails with "too many arguments";
/// - **a non-literal** (`continue $k`) — nothing resolves it at compile time,
///   and it reached `literal_name_of`, whose `unreachable!` says every caller
///   is a constrained name position. This one was not;
/// - **a non-decimal** (`continue abc`) — `parse::<usize>().unwrap_or(1)` made
///   it mean `continue 1`, an answer the source never asked for;
/// - **zero** — `n > 0` is false, so the statement fell through and did
///   nothing. That is SB5081's silent no-op reached by a second route.
///
/// A count *larger* than the nesting depth is **not** an error: the transform
/// clamps with `n.min(depth)` and so does bash, so `continue 9` inside one
/// loop continues that loop in both.
fn loop_count_diag(name: &str, c: &Command, span: Span) -> Option<Diagnostic> {
    if c.args.len() > 1 {
        return Some(Diagnostic::error_span(
            span,
            "SB5097",
            format!(
                "`{name}` takes at most one loop count, got {} arguments",
                c.args.len()
            ),
        ));
    }
    let arg = c.args.first()?;
    let ExprKind::Literal(text) = &arg.kind else {
        return Some(Diagnostic::error_span(
            span,
            "SB5097",
            format!(
                "`{name}` needs a literal loop count — this one is not known \
                 at compile time. Write the number, or restructure the loop"
            ),
        ));
    };
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Some(Diagnostic::error_span(
            span,
            "SB5097",
            format!("`{name}` needs a decimal loop count — `{text}` is not a number"),
        ));
    }
    if text.bytes().all(|b| b == b'0') {
        return Some(Diagnostic::error_span(
            span,
            "SB5097",
            format!(
                "`{name} {text}` would compile to a silent no-op — a loop count \
                 counts enclosing loops, so it starts at 1"
            ),
        ));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(kind: ExprKind) -> Expr {
        Expr::new(kind, Span::new(1, 1))
    }

    fn unary(var: &str) -> TestExpr {
        TestExpr::generated(TestExprKind::Unary {
            op: "-n".to_string(),
            operand: Box::new(e(ExprKind::SimpleExpansion(var.to_string()))),
        })
    }

    #[test]
    fn loop_controls_keep_initializers_and_function_boundaries() {
        let (mut program, _) = crate::parse::parse(
            r#"for outer in outer {
    for ((;;)) {
        break
        continue
        break 2
        continue
    }
    fn inner {
        for word in word {
            break 99
        }
    }
}
"#,
        )
        .unwrap();
        let outer_source = program.statements[0].source;
        let StmtKind::For(outer) = &mut program.statements[0].kind else {
            panic!("expected outer for");
        };
        let inner_source = outer.body[0].source;
        let StmtKind::CFor(inner) = &mut outer.body[0].kind else {
            panic!("expected C-for");
        };
        // These header commands and the nested definition are API-only shapes.
        inner.init.push(inner.body.remove(0));
        inner.condition.clear();
        inner.condition.push(inner.body.remove(0));
        inner.update.push(inner.body.remove(0));
        let expected = [
            (inner.init[0].source, outer_source, LoopTransferKind::Break),
            (
                inner.condition[0].source,
                inner_source,
                LoopTransferKind::Continue,
            ),
            (
                inner.update[0].source,
                outer_source,
                LoopTransferKind::Break,
            ),
            (
                inner.body[0].source,
                inner_source,
                LoopTransferKind::Continue,
            ),
        ];
        let StmtKind::Function(function) = &outer.body[1].kind else {
            panic!("expected nested function");
        };
        let function_loop_source = function.body[0].source;
        let StmtKind::For(function_loop) = &function.body[0].kind else {
            panic!("expected function loop");
        };
        let nested = (
            function_loop.body[0].source,
            function_loop_source,
            LoopTransferKind::Break,
        );
        let analysis = check_loop_control_context(&program);
        assert!(analysis.diagnostics.is_empty());
        assert_eq!(analysis.transfers.len(), 5);
        for (source, target, kind) in expected.into_iter().chain([nested]) {
            assert_eq!(
                analysis.transfers[&source.id.unwrap()],
                LoopTransfer {
                    source,
                    target,
                    kind,
                }
            );
        }
    }

    #[test]
    fn loop_controls_do_not_invent_valid_destinations_or_source_ids() {
        let (mut program, _) = crate::parse::parse(
            "break\ncontinue\nfor item in x {\nbreak 0\ncontinue $n\nbreak 2 3\nbreak\n}\n",
        )
        .unwrap();
        let analysis = check_loop_control_context(&program);
        assert_eq!(
            analysis
                .diagnostics
                .iter()
                .map(|diagnostic| diagnostic.code)
                .collect::<Vec<_>>(),
            ["SB5081", "SB5081", "SB5097", "SB5097", "SB5097"]
        );
        assert_eq!(analysis.transfers.len(), 1);
        let valid = *analysis.transfers.values().next().unwrap();
        assert_eq!(valid.target, program.statements[2].source);

        program.statements[2].source.id = None;
        let analysis = check_loop_control_context(&program);
        assert_eq!(analysis.transfers.len(), 1);
        assert_eq!(
            analysis.transfers[&valid.source.id.unwrap()].target,
            program.statements[2].source
        );
        let StmtKind::For(loop_body) = &mut program.statements[2].kind else {
            panic!("expected for");
        };
        loop_body.body.last_mut().unwrap().source.id = None;
        let analysis = check_loop_control_context(&program);
        assert_eq!(analysis.diagnostics.len(), 5);
        assert!(analysis.transfers.is_empty());
    }

    // `expr_uses_tainted` must stay total over `ExprKind` — a `_ => {}` there
    // leaked three times, once as a taint bypass that shipped — so it has a
    // `Test` arm. That arm is unreachable *by construction*: `ExprKind::Test`
    // is built only by `parse_test_command` and `parse_attest`, both of which
    // yield a *statement*, while every position this predicate is asked about
    // is an operand. `array a=( [[ -n $t ]] )` is SB4014 at parse,
    // `${h:-[[ -n x ]]}` is literal text (DD#90 rule 5), and
    // `array a=( $([[ -n $t ]]) )` is a `CommandSubstitution` the walker
    // deliberately does not descend into.
    //
    // The ICE is the claim, and asserting it is what keeps the claim honest.
    // `[[ ]]` operands ARE read positions — that is `check_test_taint`'s job,
    // and it stays hot — so if `[[ ]]` ever becomes an expression, whoever
    // makes it one has to write this arm knowingly, with specs, rather than
    // inherit an answer nothing ever ran.
    #[test]
    #[should_panic(expected = "ExprKind::Test reached expr_uses_tainted")]
    fn a_test_cannot_reach_the_collection_predicate() {
        expr_uses_tainted(
            &e(ExprKind::Test(unary("t"))),
            &HashSet::from(["t".to_string()]),
        );
    }

    #[test]
    #[should_panic(expected = "SB4014 rejects an `attest` with no name")]
    fn attest_arith_near_miss_rejects_a_nameless_lead() {
        // `attest (( x = 1 ))`. The parser cannot build this — it raises
        // SB4014 on the missing name — so the only way in is to hand the
        // walker the node directly.
        let c = crate::ir::Command {
            source_name: None,
            best_effort: false,
            name: e(ExprKind::Literal("attest".to_string())),
            args: vec![e(ExprKind::Arithmetic(Box::new(
                crate::ir::ArithExpr::generated(crate::ir::ArithExprKind::Literal(1)),
            )))],
        };
        let _ = attest_arith_near_miss(&c);
    }

    /// DD#116: `check_arith_reads`'s `SubscriptAssign` arm is unreachable by
    /// construction — SB4020 rejects an assignment inside `$(( … ))` or as a
    /// `(( … ))` statement's operand, SB5007 one in a condition, and a
    /// top-level `(( a[i] = 7 ))` is lowered to an assignment statement. It
    /// held a correct-looking recursion, which in a *read* walker is the worst
    /// shape to leave cold: nothing exercises it, so if the route ever opened
    /// it would open in silence. That is how `SsaInst::Test` and `RedirectPush`
    /// escaped the SSA taint pass for their whole lives. The panic is the
    /// claim; a test that stops panicking is the finding.
    #[test]
    #[should_panic(expected = "SB4020 rejects an assignment")]
    fn check_arith_reads_rejects_a_subscript_assign() {
        use crate::ir::ArithExpr;
        let funcs = HashMap::new();
        let mut diags = Vec::new();
        let mut sink = ReadSink {
            mode: SinkMode::Flag(&mut diags),
            funcs: &funcs,
        };
        let a = ArithExpr::generated(ArithExprKind::SubscriptAssign {
            name: "a".to_string(),
            index: Box::new(ArithExpr::generated(ArithExprKind::Literal(0))),
            value: Box::new(ArithExpr::generated(ArithExprKind::Literal(7))),
            op: None,
        });
        check_arith_reads(&a, Span::new(1, 1), &HashSet::new(), &mut sink);
    }

    /// `splat_spelling` renders only the three splat operators parsing leaves.
    /// `${a[@]}` is `arrvals_retired` (SB4038) and a per-element form is
    /// `arrvals_<op>` (SB4034); both are parse rejections, which are fatal,
    /// so neither can reach SB5061's renderer. The panic is that claim.
    #[test]
    #[should_panic(expected = "SB4034/SB4038 reject it at parse")]
    fn splat_spelling_rejects_a_retired_splat() {
        let pe = ParameterExpansion {
            name: "a".to_string(),
            operator: Some("arrvals_retired".to_string()),
            operand: None,
            index: None,
            taint_off: false,
        };
        let _ = splat_spelling(&pe);
    }

    /// `failing_stage` sees only multi-stage pipelines: `taint_condition`
    /// unwraps a single stage, swapping the edges of `! cmd`, and SB4040
    /// rejects `!` on a multi-stage pipeline at parse. The panic is that claim.
    #[test]
    #[should_panic(expected = "no negated pipeline reaches a failure edge")]
    fn failing_stage_rejects_a_negated_pipeline() {
        let span = Span::new(1, 1);
        let p = Pipeline {
            commands: vec![Statement::true_cmd(span), Statement::true_cmd(span)],
            negated: true,
        };
        let _ = failing_stage(&p);
    }

    // Typing rejects string-array arithmetic; test the taint pass independently
    // so retaining the operator cannot hide its implicit read from that pass.
    // The forced read disposes of the acquisition, so the write is legal
    // (DD#128 rule 9) and leaves only the read to judge.
    #[test]
    fn arithmetic_cell_updates_preserve_implicit_taint_reads() {
        for (update, expected) in [("= 1", vec![]), ("+= 1", vec!["SB5021"])] {
            let source = format!("array a\nread a\necho \"${{a[0]:!}}\"\n(( a[0] {update} ))");
            let (program, parse_diags) = crate::parse::parse(&source).unwrap();
            assert!(parse_diags.is_empty(), "{parse_diags:?}");
            let codes: Vec<_> = check_taint(
                &program,
                &crate::scratch::Bindings::default(),
                &HashSet::new(),
            )
            .diagnostics
            .into_iter()
            .map(|d| d.code)
            .collect();
            assert_eq!(codes, expected, "{update}");
        }
    }

    /// `BUILTINS` states that a name listed in it "is never PATH-resolved".
    /// Nothing enforces that: the pass which would resolve it gates on
    /// `resolve::is_intrinsic` — `BuiltinCmd` ∪ `INTRINSICS`, a *different*
    /// list. The claim holds only while every `BUILTINS` entry is also an
    /// intrinsic, and no type says so.
    ///
    /// `kill` sat here without being either. `resolve_command` quietly
    /// rewrote the head to `/usr/bin/kill`, despite the builtin list's
    /// promise. It was removed 2026-10-10; this is what stops the next such
    /// entry landing in silence.
    #[test]
    fn every_builtin_name_is_an_intrinsic() {
        let strays: Vec<&str> = BUILTINS
            .iter()
            .copied()
            .filter(|n| !crate::resolve::is_intrinsic(n))
            .collect();
        assert!(
            strays.is_empty(),
            "BUILTINS entries `resolve::is_intrinsic` does not own, so \
             `resolve_command` will PATH-resolve them despite their builtin \
             classification: {strays:?}"
        );
    }

    /// The companion claim, from `VALUE_ONLY_INTRINSICS`' doc: "They stay in
    /// `BUILTINS` above so they are never PATH-resolved (a machine with a
    /// real `getenv` on PATH must not silently exec it)". Same shape of
    /// unenforced subset relation between two hand-maintained lists.
    #[test]
    fn value_only_intrinsics_are_all_builtins() {
        let strays: Vec<&str> = VALUE_ONLY_INTRINSICS
            .iter()
            .copied()
            .filter(|n| !BUILTINS.contains(n))
            .collect();
        assert!(
            strays.is_empty(),
            "value-only intrinsics missing from BUILTINS, so a host with a \
             binary of that name would exec it: {strays:?}"
        );
    }

    /// A map literal containing a taint source or a tainted read.
    fn assoc_with(value: ExprKind) -> Expr {
        e(ExprKind::AssocArray(vec![
            ("k".to_string(), e(ExprKind::Literal("v".to_string()))),
            ("j".to_string(), e(value)),
        ]))
    }

    fn assoc_clean() -> Expr {
        e(ExprKind::AssocArray(vec![(
            "k".to_string(),
            e(ExprKind::Literal("v".to_string())),
        )]))
    }

    /// `$(<f)` — the smallest single-node taint source.
    fn slurp() -> ExprKind {
        ExprKind::SlurpFile(Box::new(e(ExprKind::Literal("f".to_string()))))
    }

    // `is_taint_source`, `expr_uses_tainted` and `check_value_index_reads`
    // each carry an `ExprKind::AssocArray` arm, and all three are cold. A map
    // literal does not reach them: `reject_tainted_into_array` is handed each
    // element VALUE, so the literal is taken apart one level up, and twelve
    // probe programs spelling `map m=([k]=$(getenv X))` every way warmed none
    // of the three (journal 503).
    //
    // Unlike the `ExprKind::Test` arm above, these are ANSWERS rather than
    // ICEs. Nothing forbids a map literal here — it merely does not arrive —
    // and `reject_tainted_into_array` reads the first two as a pair, so an arm
    // that disagreed with its twin would be a taint hole rather than a crash.
    // Each test therefore pins the answer AND a negative, so an arm hard-wired
    // to `true` fails rather than passing half the suite.

    #[test]
    fn a_map_literal_is_a_taint_source_iff_a_value_is() {
        let output = OutputTaint::default();
        assert!(is_taint_source(&assoc_with(slurp()), &output));
        assert!(!is_taint_source(&assoc_clean(), &output));
    }

    #[test]
    fn a_map_literal_uses_taint_iff_a_value_does() {
        let tainted = HashSet::from(["t".to_string()]);
        assert!(expr_uses_tainted(
            &assoc_with(ExprKind::SimpleExpansion("t".to_string())),
            &tainted
        ));
        assert!(!expr_uses_tainted(&assoc_clean(), &tainted));
        // The two must agree about a map literal, which is the whole reason
        // both arms exist: `reject_tainted_into_array` ORs them together.
        assert!(!is_taint_source(
            &assoc_with(ExprKind::SimpleExpansion("t".to_string())),
            &OutputTaint::default(),
        ));
    }

    #[test]
    fn a_map_literal_value_is_descended_for_index_reads() {
        let tainted = HashSet::from(["t".to_string()]);
        // `([j]=${b[$t]})` — the element stores a cell of `b`, but reads
        // tainted `t` to choose which.
        let indexed = ExprKind::Subscript {
            name: "b".to_string(),
            index: Box::new(e(ExprKind::SimpleExpansion("t".to_string()))),
        };

        let mut diags = Vec::new();
        let output = OutputTaint::default();
        check_value_index_reads(&assoc_with(indexed), &tainted, &output, &mut diags);
        assert_eq!(diags.len(), 1, "the element's index is a read site");
        assert_eq!(diags[0].code, "SB5020", "{diags:?}");

        let mut clean = Vec::new();
        check_value_index_reads(&assoc_clean(), &tainted, &output, &mut clean);
        assert!(clean.is_empty(), "a literal element reads nothing");
    }
}
