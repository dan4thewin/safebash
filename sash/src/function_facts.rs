//! Shared source-function result and scalar-signature analysis.

use std::collections::{HashMap, HashSet};

use crate::ir::*;

#[derive(Debug, Clone, Default)]
pub(crate) struct FunctionFacts {
    pub(crate) classes: HashMap<String, FnClass>,
    pub(crate) exits: HashMap<String, ExitSummary>,
    pub(crate) scalars: HashMap<String, ScalarSignature>,
}

#[derive(Debug, Clone)]
pub(crate) struct ScalarSignature {
    /// DD#141: the named parameters, which bind the leading scalar actuals.
    /// `arity` and `defects` describe the rest, which `args` holds.
    pub(crate) params: Vec<String>,
    pub(crate) arity: Arity,
    pub(crate) defects: Vec<ArityDefect>,
}

impl ScalarSignature {
    /// The number of scalar actuals a call passes: the named parameters' plus
    /// the rest's (DD#141 rule 3).
    pub(crate) fn call_arity(&self) -> Arity {
        let named = self.params.len();
        match self.arity {
            Arity::Fixed { min, max } => Arity::Fixed {
                min: min + named,
                max: max + named,
            },
            Arity::Variadic { floor } => Arity::Variadic {
                floor: floor + named,
            },
        }
    }
}

impl FunctionFacts {
    pub(crate) fn new(program: &Program) -> Self {
        let known = program.function_defs().map(|f| f.name.clone()).collect();
        let exits = function_exits(program, &known);
        let classes = classify(&exits, Absent::Unknown);
        let scalars = program
            .function_defs()
            .map(|f| {
                let (arity, defects) = analyze_arity(&f.body);
                let params = f.params.iter().map(|p| p.name.clone()).collect();
                (
                    f.name.clone(),
                    ScalarSignature {
                        params,
                        arity,
                        defects,
                    },
                )
            })
            .collect();
        Self {
            classes,
            exits,
            scalars,
        }
    }
}

/// DD#55: what a call of a user function hands back to its caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FnClass {
    /// No result: bare return, fall-through, or void forwarding.
    Void,
    /// A status the caller must handle or discard.
    Status,
    /// An `-> int` function's int.
    Int,
}

/// DD#55: what one function definition's own exits decide about its class.
#[derive(Debug, Clone)]
pub(crate) enum ExitSummary {
    /// An `-> int` definition.
    Int,
    /// Some exit hands back a status of its own.
    Status,
    /// Every other exit is void, so the class is that of the functions these
    /// `return g` exits hand the result to: void when there are none.
    Returns(Vec<String>),
}

// ── DD#81 Part B: function-call arity from `args` usage ──────────────────

/// A function's inferred call signature (DD#81 Part B).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Arity {
    /// Reads only literal indices (`$N`, `${args[k]}`) — no whole-args access.
    /// The call must pass `min..=max` args. `min < max` when trailing args are
    /// optional (DD#84: read only via `:-`/`:~`); `min == max` when every read
    /// index is required.
    Fixed { min: usize, max: usize },
    /// Uses whole `args` or a dynamic index. Takes at least `floor` (the
    /// highest required literal index + 1, if any); counting alone does not.
    Variadic { floor: usize },
}

/// A structural defect in a fixed-arity `args` signature (DD#81 rule (a) +
/// DD#84), emitted at the function definition.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ArityDefect {
    /// SB5044 — index `i` in `0..max` is never read (a hole).
    Hole(usize),
    /// SB5047 — index `i` is read both bare (required) and via a disposition
    /// (`:-`/`:~`, optional).
    Mixed(usize),
    /// SB5048 — a required index `i` follows an optional one (DD#84: optional
    /// args must be trailing).
    RequiredAfterOptional(usize),
}

#[derive(Default)]
struct ArgSig {
    /// 0-based `args` indices read *bare* (`$N`, `${args[k]}`, `${args[k]:?}`)
    /// — required.
    required: std::collections::BTreeSet<usize>,
    /// 0-based indices read only via a `:-`/`:~` disposition (DD#84) —
    /// candidate optional.
    optional: std::collections::BTreeSet<usize>,
    /// Whole-args access → variadic.
    variadic: bool,
}

/// Infer a function's arity from how its body reads `args`, plus any structural
/// defects (DD#81 rule (a) contiguity + DD#84 mixing / optional-trailing).
///
/// The traversal is the shared one: [`crate::ir::walk_scoped_stmts`] reaches
/// every nested body, including each `$( … )` body, and
/// [`crate::ir::walk_own_exprs`] hands over each statement's own expression
/// trees once. A private copy of that recursion ended in `_ => {}` and never
/// saw a positional read in a redirect target, a map literal, a dispatch
/// pattern, an assignment or subscript index, or `$(<$1)`, so a function
/// reading `$1` only there was reported as taking no arguments.
pub(crate) fn analyze_arity(body: &[Statement]) -> (Arity, Vec<ArityDefect>) {
    let mut sig = ArgSig::default();
    crate::ir::walk_scoped_stmts(body, "", &mut |stmt, in_fn| {
        // A nested function has its own `args` scope.
        if in_fn.is_empty() {
            sig_scan_own(stmt, &mut sig);
        }
    });
    if sig.variadic {
        return (
            Arity::Variadic {
                floor: variadic_floor(&sig),
            },
            vec![],
        );
    }
    fixed_arity(&sig)
}

/// DD#84: only *required* indices set a variadic function's floor.
///
/// An index read solely through a `:-`/`:~` disposition is optional, and stays
/// optional when the function is also variadic. Chaining `optional` in here
/// made a whole-argument access (then `: @args`, now `array _=(@args)`)
/// silently promote it back to required, so DD#81's documented way to accept
/// a variable number rejected a call that the same body without it accepted.
fn variadic_floor(sig: &ArgSig) -> usize {
    sig.required.iter().max().map(|m| m + 1).unwrap_or(0)
}

/// The fixed-arity half: the `[min, max]` range plus DD#81 rule (a)
/// contiguity and DD#84 mixing defects.
fn fixed_arity(sig: &ArgSig) -> (Arity, Vec<ArityDefect>) {
    let mut defects = Vec::new();
    // SB5047 — an index read both bare and via a disposition.
    for &i in sig.required.intersection(&sig.optional) {
        defects.push(ArityDefect::Mixed(i));
    }
    let all: std::collections::BTreeSet<usize> =
        sig.required.union(&sig.optional).copied().collect();
    let max = all.iter().max().map(|m| m + 1).unwrap_or(0);
    // SB5044 — contiguity: every index in `0..max` must be read.
    if let Some(hole) = (0..max).find(|i| !all.contains(i)) {
        defects.push(ArityDefect::Hole(hole));
    }
    let min = fixed_min(sig, max, &mut defects);
    (Arity::Fixed { min, max }, defects)
}

/// DD#84 — optional args are trailing: `min` is the first optional-only index,
/// and every required index must be below it. (A mixed index counts as
/// required for the range math — it errors via SB5047 regardless.)
fn fixed_min(sig: &ArgSig, max: usize, defects: &mut Vec<ArityDefect>) -> usize {
    let opt_only: std::collections::BTreeSet<usize> =
        sig.optional.difference(&sig.required).copied().collect();
    let Some(&lowest_opt) = opt_only.iter().next() else {
        return max;
    };
    if let Some(&bad) = sig.required.iter().find(|&&r| r > lowest_opt) {
        defects.push(ArityDefect::RequiredAfterOptional(bad));
    }
    lowest_opt
}

/// One statement's own contribution to the signature: its expressions, the
/// external `@args` rule, and a `(( … ))` statement's bare positional reads.
fn sig_scan_own(stmt: &Statement, sig: &mut ArgSig) {
    crate::ir::walk_own_exprs(stmt, &mut |e| sig_record_expr(e, sig));
    if matches!(&stmt.kind, StmtKind::Command(c)
        if c.slice_operands().is_some_and(|(source, _, _)|
            matches!(&source.kind, ExprKind::Literal(name) if name == "args")))
    {
        sig.variadic = true;
    }
    // DD#81: a bare @args into an external requires at least one argument;
    // builtins and for-in handle an empty array themselves.
    if splats_args_into_external(stmt) {
        sig.required.insert(0);
    }
    // A `(( … ))` statement or condition: its `${…}` expansions came through
    // `walk_own_exprs`; its bare `$N` reads are `ArithExpr` nodes.
    if let StmtKind::ArithTest(a) = &stmt.kind {
        sig_record_arith_names(a, sig);
    }
}

/// An external command handed a bare `@args` splat (DD#81).
fn splats_args_into_external(stmt: &Statement) -> bool {
    matches!(&stmt.kind, StmtKind::Command(c)
        if is_external_head(&c.name) && c.args.iter().any(is_bare_args_splat))
}

/// An external command head: post-DD#23 resolution it is an absolute path
/// (`/usr/bin/tool`). Builtins, intrinsics, and user functions keep bare names.
fn is_external_head(name: &Expr) -> bool {
    matches!(&name.kind, ExprKind::Literal(s) if s.starts_with('/'))
}

/// A bare `@args` splat (operator `arrvals`, name `args`) — the whole-args
/// splat, unquoted or as a single-part `"${args[@]}"`.
fn is_bare_args_splat(arg: &Expr) -> bool {
    match &arg.kind {
        ExprKind::ParameterExpansion(pe) => {
            pe.operator.as_deref() == Some("arrvals") && pe.name == "args"
        }
        ExprKind::DoubleQuoted(parts) if parts.len() == 1 => is_bare_args_splat(&parts[0]),
        _ => false,
    }
}

/// Record one expression node's `args` reads. The walk hands over every node
/// of every expression tree once, so this looks at the node alone and never
/// recurses: a container's parts, a `${…}`'s index and operand, and the
/// `${…}` inside arithmetic all arrive as nodes of their own.
///
/// **Total over `ExprKind` on purpose — do not add a wildcard.** The private
/// scanner this replaced ended in `_ => {}`, and its missing arms were how a
/// function reading `$1` came to be reported as taking no arguments.
fn sig_record_expr(expr: &Expr, sig: &mut ArgSig) {
    match &expr.kind {
        ExprKind::SimpleExpansion(name) => sig_record_name(name, sig),
        ExprKind::ParameterExpansion(pe) => sig_record_pexp_subject(pe, sig),
        ExprKind::Subscript { name, index } if name == "args" => {
            sig_record_index(index, sig, false);
        }
        // The body is a statement body the walk reaches on its own; only a
        // whole-args fold is a property of the substitution itself.
        ExprKind::CommandSubstitution(capture) if cmdsub_reads_whole_args(capture.producer()) => {
            sig.variadic = true;
        }
        ExprKind::Arithmetic(a) => sig_record_arith_names(a, sig),
        // Another collection's cell, a substitution that does not fold the
        // whole of `args`, and the nodes with no read of their own.
        ExprKind::Subscript { .. }
        | ExprKind::CommandSubstitution(_)
        | ExprKind::Literal(_)
        | ExprKind::SingleQuoted(_)
        | ExprKind::DoubleQuoted(_)
        | ExprKind::Concat(_)
        | ExprKind::Array(_)
        | ExprKind::AssocArray(_)
        | ExprKind::Test(_)
        | ExprKind::SlurpFile(_) => {}
    }
}

/// Record the subject of a `${…}` expansion into the arg signature: an
/// `args[i]` cell, a positional `${N}`, whole-args (`${args[@]}` → variadic),
/// or an ordinary name (not an arg → ignored).
///
/// `${args[k]:OP}` is an indexed cell; `@args` (no cell index) is whole-args.
/// `${N}` behaves like `$N` — and a positional `${N:-}`/`${N:~}` reads index
/// N-1 *optionally* (DD#84), exactly like `${args[N-1]:-}`. (`${#args}`/`${#}`
/// are retired surfaces — SB4038/SB4034.)
fn sig_record_pexp_subject(pe: &ParameterExpansion, sig: &mut ArgSig) {
    // DD#84: `:-` / `:~` make the read optional; any other disposition — or
    // none — is a required read.
    let optional = matches!(pe.operator.as_deref(), Some(":-") | Some(":~"));
    match (pe.name.as_str(), pe.index.as_deref()) {
        ("args", Some(idx)) => sig_record_index(idx, sig, optional),
        ("args", None) => sig.variadic = true,
        (name, _) => match positional_index_1_9(name) {
            Some(n) => sig_record_positional(n, optional, sig),
            None => sig_record_name(name, sig),
        },
    }
}

/// A positional name `"1".."9"` → its 1-based value; any other name → `None`.
fn positional_index_1_9(name: &str) -> Option<usize> {
    name.parse::<usize>().ok().filter(|n| (1..=9).contains(n))
}

/// Record a positional `$N` (1..=9 → 0-based index N-1) as optional or required.
fn sig_record_positional(n: usize, optional: bool, sig: &mut ArgSig) {
    if optional {
        sig.optional.insert(n - 1);
    } else {
        sig.required.insert(n - 1);
    }
}

/// `$N` / `${N}` (1..9) → 0-based index. `$@` is rejected by SB5045.
/// A bare `$N` is a *required* read.
///
/// `$#` is deliberately **not** here (DD#81 addendum 2026-09-28). It observes
/// the argument *count* without accessing an argument, so it says nothing
/// about arity — see `cmdsub_reads_whole_args`.
fn sig_record_name(name: &str, sig: &mut ArgSig) {
    if let Some(n) = positional_index_1_9(name) {
        sig_record_positional(n, false, sig);
    }
}

/// A `${args[K]}` index: a literal → a fixed index (recorded as optional or
/// required per `optional`); anything dynamic → variadic.
fn sig_record_index(idx: &Expr, sig: &mut ArgSig, optional: bool) {
    let ExprKind::Literal(s) = &idx.kind else {
        sig.variadic = true;
        return;
    };
    let n = s.parse::<usize>().unwrap_or_else(|_| {
        unreachable!("a malformed literal args index must not erase the function's arity ceiling")
    });
    if optional {
        sig.optional.insert(n);
    } else {
        sig.required.insert(n);
    }
}

/// `$(join args)` — a whole-args *fold*: it reads every element, so the callee
/// can use any number and is variadic.
///
/// `$(keys args)` is **not** here although DD#81 once listed it: `args` is an
/// indexed array and `keys` refuses every indexed array (SB4030, spec 75.100),
/// so no accepted program contains it and an answer for it would only
/// advertise a rejected spelling.
///
/// `$(len args)` is deliberately **absent** (DD#81 addendum 2026-09-28, DG):
/// it reads the argument *count*, not any argument. In a real variadic
/// function it is only the loop bound — the access inside the loop
/// (`${args[$i]}`, a dynamic index) is what marks the function variadic.
/// Without such an access the count is vacuous, so it must not silently
/// erase the arity ceiling. `$#` is the same rule, in `sig_record_name`.
/// A function that genuinely wants its own count reads the whole array:
/// `fn n { array _=(@args); echo $# }` (DD#81/DD#98).
///
/// Suppression changes checking, not what runs (DD#55): `$(- join args)` reads
/// every argument exactly as `$(join args)` does, so the command is found
/// through the shared wrapper peel rather than a bare `StmtKind::Command`.
fn cmdsub_reads_whole_args(producer: &Producer) -> bool {
    producer.value_command().is_some_and(|c| {
        matches!(&c.name.kind, ExprKind::Literal(n) if n == "join")
            && c.args
                .iter()
                .any(|a| matches!(&a.kind, ExprKind::Literal(x) if x == "args"))
    })
}

/// Record an arithmetic tree's bare positional reads at every node, through
/// [`ArithExpr::children`] — which includes a sexpr call's arguments, so
/// `(strlen $1)` reads index 0. An `Expansion` holds an `Expr` the walk
/// already handed to [`sig_record_expr`], disposition-bearing cells included.
/// Bare `args[k]` is a string-cell type error (DD#77), not another signature.
/// Total over `ArithExpr`; do not add a wildcard.
fn sig_record_arith_names(a: &ArithExpr, sig: &mut ArgSig) {
    match a {
        ArithExpr {
            kind: ArithExprKind::Var(name),
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::DollarVar(name),
            ..
        } => sig_record_name(name, sig),
        ArithExpr {
            kind: ArithExprKind::Expansion(_),
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::Literal(_),
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::Assign { .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::CompoundAssign { .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::PostIncDec { .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::PreIncDec { .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::Subscript { .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::SubscriptAssign { .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::BinOp { .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::UnaryOp { .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::Ternary { .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::Comma(_),
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::FuncCall { .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::Paren(_),
            ..
        } => {}
    }
    for child in a.children() {
        sig_record_arith_names(child, sig);
    }
}

/// Every way a function body hands its caller a result: the `return` commands
/// (`values`, as [`maybe_collect_return`] reads them) and the statements a
/// `return <producer>` returns the status of (`producers`, DD#74).
pub(crate) struct ReturnSites<'a> {
    pub(crate) values: Vec<Option<&'a Expr>>,
    pub(crate) producers: Vec<&'a Statement>,
}

pub(crate) fn collect_return_sites(stmts: &[Statement]) -> ReturnSites<'_> {
    let mut sites = ReturnSites {
        values: Vec::new(),
        producers: Vec::new(),
    };
    collect_return_sites_inner(stmts, &mut sites);
    sites
}

fn collect_return_sites_inner<'a>(stmts: &'a [Statement], sites: &mut ReturnSites<'a>) {
    for stmt in stmts {
        collect_return_site(stmt, sites);
        if crate::validate::stmt_always_returns(stmt) {
            break;
        }
    }
}

/// **Total over `StmtKind` on purpose — do not add a wildcard.**
fn collect_return_site<'a>(stmt: &'a Statement, sites: &mut ReturnSites<'a>) {
    match &stmt.kind {
        StmtKind::Command(c) => maybe_collect_return(c, &mut sites.values),
        // Nested function definitions have their own returns.
        StmtKind::Function(_) => {}
        StmtKind::ReturnProducer(inner) => {
            sites.producers.push(inner);
            collect_return_sites_bodies(stmt, sites);
        }
        StmtKind::If(i) => collect_if_returns(i, sites),
        StmtKind::While(w) => {
            collect_conditional_returns(&w.condition, &w.body, sites);
        }
        StmtKind::CFor(f) => collect_c_for_returns(f, sites),
        StmtKind::List(l) if matches!(l.op, ListOp::And | ListOp::Or) => {
            collect_short_circuit_returns(l, sites);
        }
        StmtKind::Assignment(_)
        | StmtKind::Declaration(_)
        | StmtKind::Pipeline(_)
        | StmtKind::For(_)
        | StmtKind::Case(_)
        | StmtKind::Redirected(_)
        | StmtKind::List(_)
        | StmtKind::Group(_)
        | StmtKind::Suppressed(_)
        | StmtKind::Negated(_)
        | StmtKind::ArithTest(_) => collect_return_sites_bodies(stmt, sites),
    }
}

fn collect_c_for_returns<'a>(f: &'a CFor, sites: &mut ReturnSites<'a>) {
    for body in [&f.init, &f.condition, &f.body, &f.update] {
        collect_return_sites_inner(body, sites);
        if crate::validate::body_always_returns(body) {
            break;
        }
    }
}

fn collect_short_circuit_returns<'a>(list: &'a List, sites: &mut ReturnSites<'a>) {
    collect_return_site(&list.left, sites);
    if !crate::validate::stmt_always_returns(&list.left) {
        collect_return_site(&list.right, sites);
    }
}

fn collect_if_returns<'a>(i: &'a If, sites: &mut ReturnSites<'a>) {
    if !collect_conditional_returns(&i.condition, &i.then_body, sites) {
        return;
    }
    if !i
        .elif_clauses
        .iter()
        .all(|e| collect_conditional_returns(&e.condition, &e.body, sites))
    {
        return;
    }
    if let Some(body) = &i.else_body {
        collect_return_sites_inner(body, sites);
    }
}

fn collect_conditional_returns<'a>(
    condition: &'a [Statement],
    body: &'a [Statement],
    sites: &mut ReturnSites<'a>,
) -> bool {
    collect_return_sites_inner(condition, sites);
    if crate::validate::body_always_returns(condition) {
        return false;
    }
    collect_return_sites_inner(body, sites);
    true
}

/// The nested-body half of [`collect_return_sites_inner`]. `structural_bodies`,
/// not `child_bodies`: a capture's producer is no `return` (SB5113, DD#139),
/// and what it produces is the capture's value, never the function's result.
fn collect_return_sites_bodies<'a>(stmt: &'a Statement, sites: &mut ReturnSites<'a>) {
    for body in stmt.structural_bodies() {
        collect_return_sites_inner(body, sites);
    }
}

/// What a `return <producer>` hands back, for deciding whether its function
/// has a result (DD#55).
pub(crate) enum ProducerStatus<'a> {
    /// `return f …` inside `f`: the loop's back edge (DD#27), so the result is
    /// whatever the function's other returns give.
    SelfTail,
    /// Process termination does not hand a result to the caller.
    Terminates,
    /// A call of another user function, which hands back that function's
    /// result: nothing when it is void.
    Calls(&'a str),
    /// Anything else — an external, `[[ … ]]`, `(( … ))`, a pipeline, a
    /// negation — yields a status the caller can see.
    Status,
}

pub(crate) fn classify_producer<'a>(
    producer: &'a Statement,
    function: &str,
    is_function: impl Fn(&str) -> bool,
) -> ProducerStatus<'a> {
    if let StmtKind::Redirected(r) = &producer.kind {
        return classify_producer(&r.body, function, is_function);
    }
    let StmtKind::Command(c) = &producer.kind else {
        return ProducerStatus::Status;
    };
    let head = literal_command_name(&c.name);
    match head {
        "exit" | "fail" => ProducerStatus::Terminates,
        _ if head == function => ProducerStatus::SelfTail,
        _ if is_function(head) => ProducerStatus::Calls(head),
        _ => ProducerStatus::Status,
    }
}

/// DD#55: what one definition's own exits decide. An `-> int` function always
/// has a result; any other has a status when some exit can hand back one — a
/// `return` with an operand, or a status-producing `return
/// <producer>` — and otherwise has the class of the functions its `return g`
/// exits hand the result to. `is_function` names every function the program
/// defines, so a `return g` is recorded whichever definition of `g` is in
/// force where the result is decided.
pub(crate) fn exit_summary(f: &Function, is_function: impl Fn(&str) -> bool) -> ExitSummary {
    if f.return_type == VarType::Int {
        return ExitSummary::Int;
    }
    returned_callees(&f.name, &f.body, is_function)
        .map_or(ExitSummary::Status, ExitSummary::Returns)
}

/// The functions a non-int definition's `return g` exits hand the result to,
/// or `None` when some exit already yields a status.
fn returned_callees(
    name: &str,
    body: &[Statement],
    is_function: impl Fn(&str) -> bool,
) -> Option<Vec<String>> {
    let sites = collect_return_sites(body);
    let mut callees = Vec::new();
    for producer in sites.producers {
        match classify_producer(producer, name, &is_function) {
            ProducerStatus::SelfTail | ProducerStatus::Terminates => {}
            ProducerStatus::Calls(g) => callees.push(g.to_string()),
            ProducerStatus::Status => return None,
        }
    }
    sites.values.iter().all(Option::is_none).then_some(callees)
}

/// What a `return g` into a name with no exit summary runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Absent {
    /// An external command, so the exit yields a status: the in-force view,
    /// where `g` is not defined yet.
    Status,
    /// Some definition of a redefined `g`, so the caller's class is unknown:
    /// the static view, which has no call site to pick one.
    Unknown,
}

/// The functions a `return g` exit hands the result to, per undecided name.
type Undecided<'a> = Vec<(&'a str, &'a [String])>;

/// DD#55: each function's class from its exits. A least fixpoint over the
/// `return g` edges: a function that hands its result to a non-void one has a
/// status, and what never reaches one is void, so a cycle that reaches no
/// status stays void (SB5037 rejects the cycle anyway) and the answer does not
/// depend on the order of the definitions. A function whose class `absent`
/// leaves unknown gets none.
pub(crate) fn classify(
    exits: &HashMap<String, ExitSummary>,
    absent: Absent,
) -> HashMap<String, FnClass> {
    let (mut classes, mut undecided) = seed_classes(exits);
    while let Some(i) = undecided.iter().position(|(_, callees)| {
        callees
            .iter()
            .any(|g| hands_back_result(g, &classes, exits, absent))
    }) {
        classes.insert(undecided.swap_remove(i).0.to_string(), FnClass::Status);
    }
    if absent == Absent::Unknown {
        drop_unknown(&mut undecided, exits);
    }
    let void = undecided
        .into_iter()
        .map(|(name, _)| (name.to_string(), FnClass::Void));
    classes.extend(void);
    classes
}

/// The classes the exits decide outright, and the functions whose class is
/// that of the ones they hand the result to.
fn seed_classes(exits: &HashMap<String, ExitSummary>) -> (HashMap<String, FnClass>, Undecided<'_>) {
    let mut classes = HashMap::new();
    let mut undecided = Vec::new();
    for (name, summary) in exits {
        let class = match summary {
            ExitSummary::Int => FnClass::Int,
            ExitSummary::Status => FnClass::Status,
            ExitSummary::Returns(callees) => {
                undecided.push((name.as_str(), callees.as_slice()));
                continue;
            }
        };
        classes.insert(name.clone(), class);
    }
    (classes, undecided)
}

/// Whether a `return g` exit can hand back a result: `g` is non-void, or it
/// has no exit summary and runs an external command.
fn hands_back_result(
    g: &str,
    classes: &HashMap<String, FnClass>,
    exits: &HashMap<String, ExitSummary>,
    absent: Absent,
) -> bool {
    classes.contains_key(g) || (absent == Absent::Status && !exits.contains_key(g))
}

/// [`Absent::Unknown`]: drop each function that is not yet a status and hands
/// its result to a name with no exit summary, or to a function dropped
/// already: its result cannot yet be classified.
fn drop_unknown(undecided: &mut Undecided<'_>, exits: &HashMap<String, ExitSummary>) {
    let mut unknown = HashSet::new();
    while let Some(i) = undecided.iter().position(|(_, callees)| {
        callees
            .iter()
            .any(|g| !exits.contains_key(g) || unknown.contains(g.as_str()))
    }) {
        unknown.insert(undecided.swap_remove(i).0);
    }
}

/// DD#55: classes for templates, including uncalled bodies. The early DD#86
/// guard has already established one source definition per name.
pub(crate) fn static_classes(
    program: &Program,
    known: &HashSet<String>,
) -> HashMap<String, FnClass> {
    classify(&function_exits(program, known), Absent::Unknown)
}

fn function_exits(program: &Program, known: &HashSet<String>) -> HashMap<String, ExitSummary> {
    program
        .function_defs()
        .map(|f| (f.name.clone(), exit_summary(f, |n| known.contains(n))))
        .collect()
}

/// Operand presence, not its rendered text, distinguishes a value from void.
fn maybe_collect_return<'a>(c: &'a Command, returns: &mut Vec<Option<&'a Expr>>) {
    if literal_command_name(&c.name) != "return" {
        return;
    }
    returns.push(c.args.first());
}

fn literal_command_name(name: &Expr) -> &str {
    match &name.kind {
        ExprKind::Literal(s) => s.as_str(),
        _ => "",
    }
}

#[cfg(test)]
mod invariant_tests {
    use super::*;

    fn lit(s: &str) -> Expr {
        Expr::literal(s, Span::new(1, 1))
    }

    #[test]
    fn nested_function_arguments_and_returns_belong_to_the_nested_scope() {
        let span = Span::new(1, 1);
        let nested = Statement::new(
            StmtKind::Function(Function {
                name: "inner".to_string(),
                params: Vec::new(),
                return_type: VarType::String,
                body: (vec![
                    Statement::command(
                        lit("echo"),
                        vec![Expr::new(ExprKind::SimpleExpansion("9".to_string()), span)],
                        span,
                    ),
                    Statement::command(lit("return"), vec![lit("7")], span),
                ])
                .into(),
            }),
            span,
        );
        let body = vec![
            nested,
            Statement::command(
                lit(":"),
                vec![Expr::new(ExprKind::SimpleExpansion("1".to_string()), span)],
                span,
            ),
            Statement::command(lit("return"), vec![lit("0")], span),
        ];
        assert_eq!(
            analyze_arity(&body),
            (Arity::Fixed { min: 1, max: 1 }, vec![])
        );
        assert_eq!(
            collect_return_sites(&body)
                .values
                .iter()
                .map(|v| v.map(|e| literal_command_name(e).to_string()))
                .collect::<Vec<_>>(),
            vec![Some("0".to_string())]
        );
    }

    #[test]
    fn nonliteral_command_head_is_not_a_literal_return() {
        let span = Span::new(1, 1);
        let command = Command {
            source_name: None,
            best_effort: false,
            name: Expr::new(ExprKind::SimpleExpansion("return_name".to_string()), span),
            args: vec![lit("7")],
        };
        let mut returns = Vec::new();
        maybe_collect_return(&command, &mut returns);
        assert!(returns.is_empty());
    }

    #[test]
    #[should_panic(expected = "a malformed literal args index must not erase")]
    fn malformed_literal_index_cannot_make_a_signature_variadic() {
        sig_record_index(&lit("not_an_index"), &mut ArgSig::default(), false);
    }
}
