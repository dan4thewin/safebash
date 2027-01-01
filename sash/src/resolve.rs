//! DD#23: compile-time command resolution, hoisted ahead of the front-end.
//!
//! This pass walks the IR and replaces every *external* command head with
//! its resolved absolute path BEFORE the front-end checks (validate / taint
//! / type-check) run, so the taint pass classifies on the real exec form
//! (`/usr/bin/cat`, not bare `cat`). An external that cannot be resolved is
//! a FATAL compile error (SB5011, shared with `validate::check_commands`)
//! instead of the old runtime "bare command passed to sash_exec". It reaches
//! `$( … )` bodies through `Statement::cmdsub_bodies_mut`, the mutable twin of
//! the walk `check_commands` uses, so the two passes see the same heads.
//!
//! Left untouched: already-absolute paths, builtins (`BuiltinCmd::from_name`
//! != `Other`), compiler intrinsics that appear as command-substitution
//! heads (`$(getenv …)`, `$(argv …)`, …), and user-function calls.
//!
//! Resolution honors `--sysroot=<dir>` and `--sysroot=<image.squashfs>` via
//! `resolve_command_path` and `crate::sysroot`, which resolves a path inside
//! either root as the kernel would with that root mounted at `/`.
//!
//! Every path a program runs is listed in its manifest, so each must read as
//! what it is (DD#23): `executed_path_fault` refuses one that does not, by
//! SB5117 where the source spells it and SB5011 where a PATH search finds it.

use crate::diagnostic::Diagnostic;
use crate::ir::*;
use crate::legible;
use crate::ssa::BuiltinCmd;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};

#[derive(Debug, Default, Clone)]
pub(crate) struct ResolvedCommands {
    pub(crate) external_deps: BTreeSet<String>,
    pub(crate) exec_targets: HashMap<NodeId, ExecTarget>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExecTarget {
    pub(crate) source: NodeSource,
    pub(crate) path: String,
}

/// What a name the compiler owns denotes in **arithmetic** — as a DD#58
/// sexpr callee `(name …)` or a bare word in `$(( … ))`.
///
/// Arithmetic is the one context where a compiler name is not a command but
/// an *operand*, so every such name has to answer for itself here. Nothing
/// made them: the arith type rule carried a hand-written deny-list of string
/// intrinsics and treated every other compiler name as a valid int producer.
/// Nineteen names were therefore accepted and lowered as reads of an unset
/// variable — `$(( (echo) ))`, `(cd)`, `(read)`, `(break)` and the rest were
/// each a silent `0`. Five of the nineteen (`write`, `readline`, `mapfile`,
/// `attest`, `matchall`) were `BuiltinCmd` variants added *after* the
/// deny-list was written, which is the failure a deny-list guarantees.
///
/// This table is keyed on the `BuiltinCmd` enum instead, so a new builtin
/// does not compile until someone says what it denotes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ArithDenotation {
    /// Yields an i64 — legal as an arithmetic operand.
    Int,
    /// Yields a string — it belongs in a `$( )` capture, not in `$(( ))`.
    Str,
    /// Denotes no value at all: a statement.
    Statement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CommandTarget {
    Builtin(BuiltinCmd),
    Intrinsic(ArithDenotation),
    Function,
    External,
}

pub(crate) fn command_target(name: &str, is_function: &dyn Fn(&str) -> bool) -> CommandTarget {
    let builtin = BuiltinCmd::from_name(name);
    if builtin != BuiltinCmd::Other {
        return CommandTarget::Builtin(builtin);
    }
    if let Some(denotation) = arith_denotation(name) {
        return CommandTarget::Intrinsic(denotation);
    }
    if is_function(name) {
        CommandTarget::Function
    } else {
        CommandTarget::External
    }
}

/// Names that are NOT PATH-resolved externals even though `from_name`
/// returns `Other` for them: compiler intrinsics that surface as command
/// or command-substitution heads, each with what it denotes in arithmetic.
/// Kept in sync with the intrinsic set in `ssa_taint::cmd_subst_taint`.
///
/// `argv`, `len`, `strlen`, `keys` and `join` were listed here too, in
/// contradiction of the sentence above — `from_name` recognizes all five.
/// The duplication was harmless while every reader asked only "is this name
/// the compiler's", because both spellings answer yes; it became a hazard
/// the moment a name had to carry a *denotation*, which two tables can
/// disagree about. All five are classified once, on the `BuiltinCmd` side.
const INTRINSICS: &[(&str, ArithDenotation)] = &[
    ("getenv", ArithDenotation::Str),
    ("mkdtemp", ArithDenotation::Str),
    ("arg", ArithDenotation::Str),
    ("argc", ArithDenotation::Int),
    ("status", ArithDenotation::Int),
    ("epochseconds", ArithDenotation::Int),
    ("epochuseconds", ArithDenotation::Int),
    ("random", ArithDenotation::Int),
    ("getpid", ArithDenotation::Int),
    ("getppid", ArithDenotation::Int),
    ("getcpid", ArithDenotation::Int),
    ("waitstatus", ArithDenotation::Int),
    ("getcwd", ArithDenotation::Str),
    ("signum", ArithDenotation::Int),
];

/// What each [`BuiltinCmd`] denotes in arithmetic.
///
/// **Total over `BuiltinCmd` on purpose — do not add a wildcard.** The
/// classification a new builtin needs is exactly the one the old deny-list
/// let it skip.
///
/// `Other` is a real answer, not a hole: it means "not the compiler's name",
/// which is how a plain variable (`$(( (x) ))` is grouping, not a call) and a
/// user function reach their own resolution.
fn builtin_denotation(k: BuiltinCmd) -> Option<ArithDenotation> {
    use ArithDenotation::{Int, Statement, Str};
    use BuiltinCmd as B;
    Some(match k {
        B::Len | B::Strlen => Int,
        // DD#126: `wait` yields a *pid* — the reaped child, or -1 for "no
        // children". It is the one int-valued name here that also has an
        // effect, which is why it stays out of `VALUE_ONLY_INTRINSICS`:
        // `- wait` is a legal statement, where `- len s` is not.
        B::Wait => Int,
        B::Keys
        | B::Join
        | B::Sub
        | B::Gsub
        | B::Match
        | B::Toupper
        | B::Tolower
        | B::Basename
        | B::Dirname => Str,
        B::Echo
        | B::Write
        | B::Test
        | B::Noop
        | B::Exit
        | B::Fail
        | B::Exec
        | B::Cd
        | B::Close
        | B::Attest
        | B::Read
        | B::Mapfile
        | B::Argv
        | B::Slice
        | B::Glob
        | B::Rglob
        | B::Break
        | B::Continue
        | B::Return
        | B::Signal
        | B::Unset
        | B::Nb
        | B::MatchAll => Statement,
        // The compiler-internal opcodes. `from_name` cannot produce one (it
        // classifies only names a user can write), so this arm is a totality
        // arm — it names its variants rather than using `_` so that a new
        // opcode is a compile error here. `Statement` is nonetheless the
        // right answer if the route ever opened: an opcode is not a value.
        B::NegateTestResult
        | B::InvertBranch
        | B::SetTestFromStatus
        | B::SetTestFromPipe
        | B::LetExit
        | B::TestValue
        | B::StoreBgPid
        | B::TrapSignal
        | B::SignalFlag
        | B::SignalCheckpoint
        | B::TableDelete
        | B::TableDeleteIdx => Statement,
        B::Other => return None,
    })
}

/// What `name` denotes in arithmetic, or `None` when the compiler does not
/// own the name — a user function or a plain variable, which the caller
/// resolves from its own tables.
pub(crate) fn arith_denotation(name: &str) -> Option<ArithDenotation> {
    builtin_denotation(BuiltinCmd::from_name(name))
        .or_else(|| INTRINSICS.iter().find(|(n, _)| *n == name).map(|(_, d)| *d))
}

/// Visit the **value calls** a statement evaluates where it runs: each call
/// of an `-> int` function (`is_value_fn`) whose body is inlined into the
/// statement's own context, so that body's stdout and its execs land wherever
/// the statement's output goes (DD#58 Option C).
///
/// Value syntax is `$(g …)`, `$(- g …)`, `$(( (g …) ))` and a bare
/// `$(( g ))`, together with every such call in the arguments of a value call
/// or of a value intrinsic — a name whose [`arith_denotation`] is `Int` or
/// `Str` (`strlen`, `join`, `getenv`, `wait`, …), whose arguments are
/// evaluated before the call. Any other `$( … )` is a **capture**: a string
/// function, an output builtin, an external, a pipeline or a redirected
/// command (DD#139). It runs its whole producer, arguments included, inside
/// the capture, so a value call there writes to the capture rather than here.
/// `keys` denotes `Str` but is captured as a statement; the difference is
/// unobservable because its operand is a bare name (SB5062).
///
/// Does not descend into child statements: a caller that recurses over
/// structural bodies reaches theirs.
pub(crate) fn walk_value_calls(
    stmt: &Statement,
    is_value_fn: &dyn Fn(&str) -> bool,
    visit: &mut dyn FnMut(&str),
) {
    walk_own_exprs(stmt, &mut |e| value_calls_at(e, is_value_fn, visit));
    if let StmtKind::ArithTest(a) = &stmt.kind {
        arith_value_calls(a, is_value_fn, visit);
    }
}

/// [`walk_value_calls`] for one expression — an argument about to be
/// evaluated.
pub(crate) fn walk_expr_value_calls(
    expr: &Expr,
    is_value_fn: &dyn Fn(&str) -> bool,
    visit: &mut dyn FnMut(&str),
) {
    walk_expr_tree(expr, &mut |e| value_calls_at(e, is_value_fn, visit));
}

/// [`walk_value_calls`] without its `$( … )` arm: only the arithmetic value
/// calls in `stmt`'s own expressions and its `(( ))` test. For a caller that
/// walks capture producers as statements, and so meets `$(g …)` as the command
/// `g` inside the producer rather than here.
pub(crate) fn walk_arith_value_calls(
    stmt: &Statement,
    is_value_fn: &dyn Fn(&str) -> bool,
    visit: &mut dyn FnMut(&str),
) {
    walk_arith_call_sites(stmt, is_value_fn, &mut |_, name| visit(name));
}

/// The source occurrences behind [`walk_arith_value_calls`], without name
/// deduplication. Intrinsic literal/name operands are not calls.
pub(crate) fn walk_arith_call_sites(
    stmt: &Statement,
    is_value_fn: &dyn Fn(&str) -> bool,
    visit: &mut dyn FnMut(&ArithExpr, &str),
) {
    walk_arith_operation_sites(stmt, is_value_fn, &mut |node, name, target| {
        if target == CommandTarget::Function {
            visit(node, name);
        }
    });
}

/// Interpreted arithmetic invocations, including compiler-owned operations.
/// Grouped variables and intrinsic literal/name operands are not calls.
pub(crate) fn walk_arith_operation_sites(
    stmt: &Statement,
    is_value_fn: &dyn Fn(&str) -> bool,
    visit: &mut dyn FnMut(&ArithExpr, &str, CommandTarget),
) {
    walk_own_arith_values(stmt, &mut |node| {
        if let Some((name, target)) = arith_operation_target(node, is_value_fn) {
            visit(node, name, target);
        }
    });
}

/// [`walk_arith_value_calls`] for one expression.
pub(crate) fn walk_expr_arith_value_calls(
    expr: &Expr,
    is_value_fn: &dyn Fn(&str) -> bool,
    visit: &mut dyn FnMut(&str),
) {
    walk_expr_tree(expr, &mut |e| arith_value_calls_at(e, is_value_fn, visit));
}

fn arith_value_calls_at(e: &Expr, is_value_fn: &dyn Fn(&str) -> bool, visit: &mut dyn FnMut(&str)) {
    if let ExprKind::Arithmetic(a) = &e.kind {
        arith_value_calls(a, is_value_fn, visit);
    }
}

/// Whether a `$( … )` headed by `head` evaluates its arguments where it stands
/// — a value call or a value intrinsic. Any other head is a capture, which
/// evaluates its arguments inside itself. The one classification
/// [`walk_value_calls`] and the transform's value lowering both consult.
pub(crate) fn evaluates_args_in_place(head: &str, is_value_fn: &dyn Fn(&str) -> bool) -> bool {
    is_value_fn(head)
        || matches!(
            arith_denotation(head),
            Some(ArithDenotation::Int | ArithDenotation::Str)
        )
}

/// The value calls in one arithmetic tree: a sexpr `(g …)` or a bare `g`
/// (the transform's `var_to_ssa`). The operands of `(len …)` / `(strlen …)`
/// are not arithmetic: they are rebuilt as command words
/// (`intrinsic_operand_kind`), so a bare `g` there is a name, and an embedded
/// `${…}` is an `Expr` the expression walk reaches.
fn arith_value_calls(
    a: &ArithExpr,
    is_value_fn: &dyn Fn(&str) -> bool,
    visit: &mut dyn FnMut(&str),
) {
    arith_call_sites(a, is_value_fn, &mut |_, name| visit(name));
}

fn arith_call_sites(
    a: &ArithExpr,
    is_value_fn: &dyn Fn(&str) -> bool,
    visit: &mut dyn FnMut(&ArithExpr, &str),
) {
    arith_operation_sites(a, is_value_fn, &mut |node, name, target| {
        if target == CommandTarget::Function {
            visit(node, name);
        }
    });
}

pub(crate) fn arith_operation_sites(
    a: &ArithExpr,
    is_value_fn: &dyn Fn(&str) -> bool,
    visit: &mut dyn FnMut(&ArithExpr, &str, CommandTarget),
) {
    walk_arith_value_nodes(a, &mut |node| {
        if let Some((name, target)) = arith_operation_target(node, is_value_fn) {
            visit(node, name, target);
        }
    });
}

pub(crate) fn arith_operation_target<'a>(
    node: &'a ArithExpr,
    is_value_fn: &dyn Fn(&str) -> bool,
) -> Option<(&'a str, CommandTarget)> {
    let name = match &node.kind {
        ArithExprKind::FuncCall { name, .. } => name,
        ArithExprKind::Var(name) if is_value_fn(name) => name,
        _ => return None,
    };
    let target = command_target(name, is_value_fn);
    (target != CommandTarget::External).then_some((name, target))
}

/// One `$( … )`: a value command's calls — those in its arguments, which are
/// evaluated first, then its own — or none for a capture
/// ([`evaluates_args_in_place`]), whose calls belong to its producer.
fn substitution_value_calls(
    producer: &Producer,
    is_value_fn: &dyn Fn(&str) -> bool,
    visit: &mut dyn FnMut(&str),
) {
    let Some((command, head)) = in_place_command(producer, is_value_fn) else {
        return;
    };
    for arg in &command.args {
        walk_expr_value_calls(arg, is_value_fn, visit);
    }
    if is_value_fn(head) {
        visit(head);
    }
}

/// The command a `$( … )` runs where it stands, with its head — a value call
/// or a value intrinsic ([`evaluates_args_in_place`]) — or `None` for a
/// capture, whose producer runs inside it.
pub(crate) fn in_place_command<'a>(
    producer: &'a Producer,
    is_value_fn: &dyn Fn(&str) -> bool,
) -> Option<(&'a Command, &'a str)> {
    let command = producer.value_command()?;
    let ExprKind::Literal(head) = &command.name.kind else {
        return None;
    };
    evaluates_args_in_place(head, is_value_fn).then_some((command, head.as_str()))
}

/// One node of [`walk_value_calls`]. `walk_expr_tree` supplies the descent
/// and stops at a `$( … )`, so only the two nodes that evaluate answer here.
///
/// **Total over `ExprKind` on purpose — do not add a wildcard.**
fn value_calls_at(e: &Expr, is_value_fn: &dyn Fn(&str) -> bool, visit: &mut dyn FnMut(&str)) {
    match &e.kind {
        ExprKind::Arithmetic(a) => arith_value_calls(a, is_value_fn, visit),
        ExprKind::CommandSubstitution(capture) => {
            substitution_value_calls(capture.producer(), is_value_fn, visit)
        }
        ExprKind::Literal(_)
        | ExprKind::SingleQuoted(_)
        | ExprKind::SimpleExpansion(_)
        | ExprKind::DoubleQuoted(_)
        | ExprKind::Concat(_)
        | ExprKind::Array(_)
        | ExprKind::AssocArray(_)
        | ExprKind::ParameterExpansion(_)
        | ExprKind::Test(_)
        | ExprKind::Subscript { .. }
        | ExprKind::SlurpFile(_) => {}
    }
}

/// True when `name` is a compiler intrinsic whose value is an i64. The one
/// predicate behind both "is `$(name)` int-typed" (`type_check`) and "may
/// `(name …)` appear in `$(( ))`" — they are the same question, and asking
/// it twice from two lists is what let the second answer rot.
pub(crate) fn is_int_valued_intrinsic(name: &str) -> bool {
    arith_denotation(name) == Some(ArithDenotation::Int)
}

/// True for any sash-native intrinsic — the `BuiltinCmd` set plus the
/// command-head-only names in [`INTRINSICS`]. The single source of truth for
/// "is this name the compiler's, rather than a PATH lookup or a user
/// function"; `validate` uses it to decide whether an arith sexpr `(name …)`
/// names anything at all.
///
/// Deliberately *not* the predicate for "may this appear in arithmetic" —
/// that is [`arith_denotation`]. Owning a name and denoting a value are
/// different questions about it.
pub(crate) fn is_intrinsic(name: &str) -> bool {
    arith_denotation(name).is_some()
}

/// SB4046: may a *literal* command head carry a trailing redirect?
///
/// The name-level authority, and the one the parser must ask.
/// [`BuiltinCmd::may_take_redirect`] answers only for the enum, and
/// `from_name` collapses every name outside it to [`BuiltinCmd::Other`] —
/// which means "not the compiler's name" for an external or a user function,
/// and *also* for all twelve names in [`INTRINSICS`]. Keying the gate on the
/// enum alone therefore let `$(getcwd 2>/dev/null)` past while rejecting
/// `$(len a 2>/dev/null)`, and the two are the same kind of thing: a value
/// producer, writing to no descriptor.
///
/// That is the hazard [`INTRINSICS`]'s own doc names — two tables agree on
/// "is this name the compiler's" and diverge the moment a name has to carry a
/// property. The join belongs here, where both tables are in scope, rather
/// than at a call site that can only see one.
pub(crate) fn head_may_take_redirect(name: &str) -> bool {
    let kind = BuiltinCmd::from_name(name);
    if matches!(kind, BuiltinCmd::Other) {
        return !is_intrinsic(name);
    }
    kind.may_take_redirect()
}

/// Reserved parser words. Structural keywords, including `in` and `do`,
/// have position-independent tokens. `expect_word` admits eight continuing
/// or closing keywords as names, so those reach SB5092; opening keywords
/// instead fail to parse with SB4014. Command-like entries such as `return`
/// remain `Word` tokens but are still reserved.
/// Kept in sync with `parse::lexer::classify_word_token`.
const KEYWORDS: &[&str] = &[
    "if", "then", "else", "elif", "fi", "while", "until", "do", "done", "for", "in", "case",
    "esac", "fn", "function", "str", "int", "const", "array", "map", "attest", "signal", "END",
    "EXIT", "ERR", "return", "break", "continue",
];

/// DD#125: is `name` the compiler's, rather than the user's to bind?
///
/// A name the compiler already understands may not be introduced as a
/// variable, collection, loop variable, read target, or function. The rule
/// exists because sash resolves a bare name differently in three positions
/// — an arith sexpr, a `$( )` word, and a bare arithmetic operand — and
/// without reservation the same name in one program resolved to two
/// different things: `fn getpid -> int { return 42 }` gave the intrinsic's
/// pid in `$(( (getpid) ))` and `42` in `$(getpid)`.
///
/// Reserving makes a bare word in arithmetic unambiguous, which is what
/// lets `$(( wait ))` / `$(( getpid ))` name the intrinsic (DD#125).
pub(crate) fn is_reserved_name(name: &str) -> bool {
    KEYWORDS.contains(&name) || is_intrinsic(name)
}

/// DD#125: why a *read* of a reserved name names nothing the author could
/// have bound, and what to write instead. `None` when the name is theirs.
///
/// SB5031's advice — "assign it first, or write `${x:-DEFAULT}`" — is advice
/// SB5092 forbids the author from taking. `echo $getpid` sent them to
/// `int getpid=…`, which is rejected *because* the compiler owns the name.
/// A rule satisfiable only by breaking another rule is a dead end, so the
/// read side has to answer for itself. The reservation created this the
/// moment it landed: before DD#125, `int getpid=5` was legal and SB5031's
/// advice worked.
pub(crate) fn reserved_read_advice(name: &str) -> Option<String> {
    match arith_denotation(name) {
        Some(ArithDenotation::Int) => Some(format!(
            "`{name}` is a sash intrinsic, not a variable — write `$({name})`, \
             or a bare `{name}` inside `$(( … ))`"
        )),
        Some(ArithDenotation::Str) => Some(format!(
            "`{name}` is a sash intrinsic, not a variable — capture it with \
             `$({name} …)`"
        )),
        Some(ArithDenotation::Statement) => Some(format!(
            "`{name}` is a sash command, not a variable — it denotes no value"
        )),
        None if KEYWORDS.contains(&name) => {
            Some(format!("`{name}` is a sash keyword, not a variable"))
        }
        None => None,
    }
}

/// True for the two intrinsics whose `$( )` denotes a **collection**: `argv`
/// yields the positional list, `keys` a map's keys. Every other intrinsic —
/// and every real command — yields a single value.
///
/// Stated in the positive because that is the exception set. The predicate
/// used to be spelled the other way round (`is_scalar_value_intrinsic`), which
/// made the `$( )` for-in rule allow-by-default: a name that was not a scalar
/// intrinsic fell through as a collection, so every external command, builtin,
/// pipeline and user function was treated as an iterable "line stream". There
/// is no such thing in sash's value model — DD#28 eliminates word splitting,
/// so a capture is one value however many lines it holds.
pub(crate) fn is_collection_intrinsic(name: &str) -> bool {
    name == "argv" || name == "keys"
}

/// Resolve command heads and retain external dependencies and exec targets.
pub(crate) fn resolve_commands(program: &mut Program) -> (ResolvedCommands, Vec<Diagnostic>) {
    let funcs = program.function_defs().map(|f| f.name.clone()).collect();

    let mut resolved = ResolvedCommands::default();
    let mut diags = Vec::new();
    for body in program.bodies_mut() {
        resolve_stmts(body, &funcs, &mut resolved, &mut diags);
    }
    (resolved, diags)
}

/// Where a DD#23 PATH search ended.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum PathSearch {
    /// The first runnable match.
    Found(String),
    /// No absolute PATH directory holds a runnable match.
    Missing,
    /// The name cannot end a path a program runs, so it is not searched for.
    BadName(PathFault),
    /// The first runnable match is at a path no program may run. A later
    /// match would be a different program from the one the shell finds, so
    /// the search does not go on to one.
    Refused(OsString, PathFault),
}

impl PathSearch {
    /// The search's answer when `path` is the first runnable match.
    fn first_match(path: OsString) -> PathSearch {
        match path.into_string() {
            Err(path) => PathSearch::Refused(path, PathFault::NotUtf8),
            Ok(text) => match executed_path_fault(&text) {
                Some(fault) => PathSearch::Refused(text.into(), fault),
                None => PathSearch::Found(text),
            },
        }
    }
}

#[cfg(test)]
impl PathSearch {
    /// The match a program can run, if any.
    pub(crate) fn found(self) -> Option<String> {
        match self {
            PathSearch::Found(path) => Some(path),
            PathSearch::Missing | PathSearch::BadName(_) | PathSearch::Refused(..) => None,
        }
    }
}

/// DD#23: search PATH (honoring `--sysroot`, including a `.squashfs` image)
/// for `name`, returning its absolute path. A candidate that is present but
/// not executable does not win the search — the shell's own rule, and the one
/// that keeps resolution from baking in a path that can only fail at `exec`.
///
/// PATH is read as bytes, as the kernel reads it. Read as a string, a PATH
/// holding one directory that is not UTF-8 was no PATH at all, and every
/// external command was "not found" (journal 738).
///
/// A directory contributes its plain spelling, so PATH's `/usr/bin/` and
/// `/usr//bin` both find `/usr/bin/NAME`, the path the manifest records.
pub(crate) fn resolve_command_path(name: &str) -> PathSearch {
    if let Some(fault) = executed_path_fault(name) {
        return PathSearch::BadName(fault);
    }
    let sysroot = crate::sysroot::get_sysroot();
    let path_var = std::env::var_os("PATH").unwrap_or_default();
    // DD#23: only search absolute PATH dirs. A relative dir (`.`, `..`, an
    // empty entry = cwd) would yield a path that binds to the runtime cwd —
    // the "search ambiguity" DD#23 forbids. A command found only via such a
    // dir stays unresolved (→ SB5011).
    for dir in path_var
        .as_bytes()
        .split(|&b| b == b':')
        .filter(|dir| dir.starts_with(b"/"))
    {
        let target_path =
            OsString::from_vec([plain_components(dir).as_slice(), b"/", name.as_bytes()].concat());
        if resolved_path_executable(&sysroot, &target_path) {
            return PathSearch::first_match(target_path);
        }
    }
    PathSearch::Missing
}

/// Does the resolution root hold a program at `target_path`? A present but
/// unrunnable entry — a directory, a device node, a mode-0444 file — answers
/// no, so a PATH search keeps looking rather than resolving to something that
/// can only fail at `exec` time.
fn resolved_path_executable(sysroot: &Option<OsString>, target_path: &OsStr) -> bool {
    crate::sysroot::root_path_facts(sysroot, target_path).is_ok_and(|f| f.is_executable())
}

/// Why a name or path cannot be one a program runs, whatever the resolution
/// root holds there (DD#23). Its manifest lists every path a program runs, and
/// each must read as what it is: plain text, in one spelling, saying where
/// it leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PathFault {
    /// Not UTF-8. Only a PATH search finds one; source text is UTF-8.
    NotUtf8,
    /// A character a reader cannot see for what it is.
    Char(char, legible::Class),
    /// A space at the very end, which no listing shows.
    TrailingSpace,
    /// A `..` component, which the kernel takes from wherever a symlink
    /// before it leads rather than from the text.
    DotDot,
    /// An empty component, as `//` spells one.
    DoubleSlash,
    /// A `.` component.
    Dot,
    /// A `/` at the end.
    TrailingSlash,
}

impl PathFault {
    /// The fault, as a clause about the path.
    fn why(self) -> String {
        match self {
            PathFault::NotUtf8 => "is not valid UTF-8".to_string(),
            PathFault::Char(c, class) => format!("holds {}", legible::describe(c, class)),
            PathFault::TrailingSpace => "ends in a space".to_string(),
            PathFault::DotDot => "holds a `..` component".to_string(),
            PathFault::DoubleSlash => "holds an empty component (`//`)".to_string(),
            PathFault::Dot => "holds a `.` component".to_string(),
            PathFault::TrailingSlash => "ends in `/`".to_string(),
        }
    }

    /// Why the fault matters.
    fn reason(self) -> &'static str {
        match self {
            PathFault::NotUtf8 | PathFault::Char(..) | PathFault::TrailingSpace => {
                "a program's manifest lists the paths it runs, so each must read as what it is"
            }
            PathFault::DotDot => {
                "the kernel takes `..` from wherever a symlink before it leads, not from the text"
            }
            PathFault::DoubleSlash | PathFault::Dot | PathFault::TrailingSlash => {
                "a program's manifest lists each path it runs in one spelling"
            }
        }
    }

    /// What to write instead of `path`, which the source spells.
    fn fix(self, path: &str) -> String {
        match self {
            PathFault::NotUtf8 | PathFault::Char(..) | PathFault::TrailingSpace => {
                "give the program a plain path, such as a symlink to it with a plain name"
                    .to_string()
            }
            PathFault::DotDot => "write the path without it".to_string(),
            PathFault::DoubleSlash | PathFault::Dot | PathFault::TrailingSlash => {
                format!("write '{}'", canonical(path))
            }
        }
    }
}

/// The fault that keeps `path` — a command name, or a path a program would
/// run — from being one a program may run, or `None` if it has none.
///
/// The spelling rules apply only to a path: a bare name is not one until a
/// PATH search places it under a directory.
pub(crate) fn executed_path_fault(path: &str) -> Option<PathFault> {
    if let Some((c, class)) = legible::first_unseen(path) {
        return Some(PathFault::Char(c, class));
    }
    if path.ends_with(' ') {
        return Some(PathFault::TrailingSpace);
    }
    if !path.contains('/') {
        return None;
    }
    shape_fault(path)
}

/// The first spelling fault in a path, in priority order. `..` comes first
/// because no rewrite of the text removes it; the rest all have the one fix
/// `canonical` gives. `path` holds a `/`.
fn shape_fault(path: &str) -> Option<PathFault> {
    let parts: Vec<&str> = path.split('/').collect();
    // The parts between the first `/` and the last: an empty one there is a
    // `//`, where the empty first and last parts are the leading `/` and a
    // trailing one.
    let interior = &parts[1..parts.len() - 1];
    [
        (parts.contains(&".."), PathFault::DotDot),
        (interior.contains(&""), PathFault::DoubleSlash),
        (parts.contains(&"."), PathFault::Dot),
        (
            path.len() > 1 && path.ends_with('/'),
            PathFault::TrailingSlash,
        ),
    ]
    .into_iter()
    .find_map(|(hit, fault)| hit.then_some(fault))
}

/// `path` without its empty and `.` components, each one it keeps written
/// after a `/`; empty for the root. `..` is kept, because only the walk can
/// say where it leads.
fn plain_components(path: &[u8]) -> Vec<u8> {
    let mut plain = Vec::with_capacity(path.len());
    for part in path
        .split(|&b| b == b'/')
        .filter(|part| !part.is_empty() && *part != b".")
    {
        plain.push(b'/');
        plain.extend_from_slice(part);
    }
    plain
}

/// The one spelling of an absolute `path` that holds no `..`: what SB5117
/// tells the source to write.
fn canonical(path: &str) -> String {
    match plain_components(path.as_bytes()) {
        plain if plain.is_empty() => "/".to_string(),
        // Split at `/` alone, so UTF-8 in is UTF-8 out.
        plain => String::from_utf8_lossy(&plain).into_owned(),
    }
}

/// SB5117: the source spells a command name or path no program may run.
/// `what` names the position.
fn path_fault_diag(what: &str, path: &str, fault: PathFault, span: Span) -> Diagnostic {
    Diagnostic::error_span(
        span,
        "SB5117",
        format!(
            "{what} '{}' {} — {}; {}",
            legible::escape(path),
            fault.why(),
            fault.reason(),
            fault.fix(path)
        ),
    )
}

/// The advice for a command name that names nothing. `validate` gives it, and
/// so does `resolve_command`'s backstop; one constant keeps them one message.
pub(crate) const MISSING_COMMAND_ADVICE: &str =
    "use an absolute path or a command on PATH, or define it as a function";

/// The same advice for an `exec` target, which cannot name a function.
const MISSING_EXEC_TARGET_ADVICE: &str = "use an absolute path or a command on PATH";

/// Why a PATH search for `name` gives a program nothing to run, or the path
/// it found. `what` names the position, as each message does; `missing` is
/// the advice for a name not found, which differs by position.
fn searched(
    what: &str,
    name: &str,
    search: PathSearch,
    missing: &str,
    span: Span,
) -> Result<String, Diagnostic> {
    let message = match search {
        PathSearch::Found(path) => return Ok(path),
        PathSearch::BadName(fault) => return Err(path_fault_diag(what, name, fault, span)),
        PathSearch::Refused(path, fault) => format!(
            "{what} '{}' is found at '{}', which {} — {}; put a directory with a plain \
             path that holds it earlier in PATH",
            legible::escape(name),
            legible::escape(&path.to_string_lossy()),
            fault.why(),
            fault.reason()
        ),
        PathSearch::Missing => format!("{what} '{}' not found — {missing}", legible::escape(name)),
    };
    Err(Diagnostic::error_span(span, "SB5011", message))
}

/// Why the resolution root cannot run `path`, phrased as a diagnostic clause,
/// or `None` if it can. An absolute head skips the PATH search but is held to
/// the same standard: DD#23 resolves command paths at compile time, and the
/// compiler already knows whether the program is there and runnable.
///
/// **Total over `FileKind` and `PathMiss` on purpose — do not add a
/// wildcard.** Each variant is a different answer to "why can this not run",
/// and the whole value of SB5095 over a runtime 127 is that it names which.
pub(crate) fn command_path_fault(path: &str) -> Option<String> {
    let sysroot = crate::sysroot::get_sysroot();
    let facts = match crate::sysroot::root_path_facts(&sysroot, OsStr::new(path)) {
        Ok(f) => f,
        Err(crate::sysroot::PathMiss::Absent) => return Some("no such file".to_string()),
        // The kernel's ELOOP: a loop and a chain that merely runs long read
        // the same, so the clause must be true of both.
        Err(crate::sysroot::PathMiss::LinkLoop) => {
            return Some("its symlinks loop or chain past the kernel's 40-link limit".to_string())
        }
    };
    match facts.kind {
        crate::sysroot::FileKind::Directory => return Some("it is a directory".to_string()),
        crate::sysroot::FileKind::Other => return Some("it is not a regular file".to_string()),
        crate::sysroot::FileKind::Regular => {}
    }
    if facts.mode & 0o111 == 0 {
        return Some(format!(
            "mode {:04o} grants no execute permission",
            facts.mode
        ));
    }
    None
}

/// True if `name` is a true external command head that must be resolved to
/// an absolute path (not a path already, not a builtin, not an intrinsic,
/// not a user function).
fn is_resolvable_external(name: &str, funcs: &HashSet<String>) -> bool {
    // No `name.is_empty()` arm, for the same reason as `is_external_looking`'s:
    // **SB4074 rejects an empty command name at parse** (DG, 2026-10-11), and
    // `''` was the only spelling that produced a zero-length `Literal` head, so
    // the case cannot arrive. `qhead.10`-`qhead.12` pin the parse rejection.
    //
    // This comment has now been wrong twice, both times the same way: it
    // asserted a conclusion ("an empty name cannot get here", then "it can,
    // and SB5011 reports it") drawn from a measurement or a spec that a later
    // commit invalidated, and nothing re-read it. Pin a claim to the rule that
    // guarantees it, not to the observation that happened to agree.
    //
    // The `/` branch below is cold for a different reason and is NOT padding.
    // The sole caller, `resolve_command`, tests `name.contains('/')` four lines
    // before calling here and returns — a path head is judged by DD#23, not
    // searched. But `false` is the *right answer* for that shape (a name with a
    // slash is not a PATH search), so the branch stays: deleting it would leave
    // a silently wrong answer waiting for a second caller. An `unreachable!()`
    // is ruled out by the same rule that ruled it out next door — it would
    // re-ask the caller's own question of the same string.
    if name.contains('/') {
        return false;
    }
    command_target(name, &|name| funcs.contains(name)) == CommandTarget::External
}

/// A command head that is (or resolves to) an EXTERNAL program — i.e. NOT a
/// sash intrinsic and NOT a language builtin. An absolute path (`/bin/x`) or a
/// bare name that is neither an intrinsic nor a builtin qualifies. Unlike
/// [`is_resolvable_external`] this does NOT consult the function table, so a
/// user function's bare name also passes here — callers that must exclude user
/// functions (which have the function table) do so themselves. Used by the
/// capture-condition check (DD#88), which runs in `validate` BEFORE resolution
/// (names are still bare) and defers the user-function exclusion to the
/// transform.
///
/// Like its sibling, this has no `is_empty` arm, and now for the same reason:
/// **SB4074 rejects an empty command name at parse** (DG, 2026-10-11 — an
/// empty name is a syntax error, since it can denote neither an intrinsic nor
/// an external). `''` was the only spelling that produced a zero-length
/// `ExprKind::Literal` head, and the sole caller matches on `Literal`, so the
/// case cannot arrive.
///
/// The arm that stood here is deliberately not replaced by an `unreachable!`.
/// It would ask the parser's own question — "is this name empty?" — of the
/// same string the parser already judged, and a backstop that re-asks the gate
/// on the same data catches nothing the gate does not (DG's rule). `qhead.10`
/// -`qhead.12` pin the parse rejection instead.
pub(crate) fn is_external_looking(name: &str) -> bool {
    if name.contains('/') {
        return true;
    }
    !is_intrinsic(name)
}

fn resolve_stmts(
    stmts: &mut [Statement],
    funcs: &HashSet<String>,
    resolved: &mut ResolvedCommands,
    diags: &mut Vec<Diagnostic>,
) {
    for stmt in stmts {
        resolve_stmt(stmt, funcs, resolved, diags);
    }
}

fn resolve_stmt(
    stmt: &mut Statement,
    funcs: &HashSet<String>,
    resolved: &mut ResolvedCommands,
    diags: &mut Vec<Diagnostic>,
) {
    // A capture's producer is a statement like any other (DD#139). The shared
    // twin of the checkers' walk reaches every one this statement owns, so a
    // head `validate` judged is a head this pass resolves. A private copy of
    // that walk once stopped short of a parameter-expansion index, `$(( … ))`
    // and a `(( … ))` condition, and left the heads there bare.
    for body in stmt.cmdsub_bodies_mut() {
        resolve_stmts(body, funcs, resolved, diags);
    }
    if let StmtKind::Command(c) = &mut stmt.kind {
        resolve_source_command(c, stmt.source, funcs, resolved, diags);
    }
    for body in stmt.structural_bodies_mut() {
        resolve_stmts(body, funcs, resolved, diags);
    }
}

fn resolve_source_command(
    c: &mut Command,
    source: NodeSource,
    funcs: &HashSet<String>,
    resolved: &mut ResolvedCommands,
    diags: &mut Vec<Diagnostic>,
) {
    let exec = matches!(&c.name.kind, ExprKind::Literal(name) if name == "exec");
    let target = if exec {
        c.args.first().map(resolve_exec_target).transpose()
    } else {
        resolve_command(c, funcs)
    };
    let path = match target {
        Ok(Some(path)) => path,
        Ok(None) => return,
        Err(diag) => {
            diags.push(diag);
            return;
        }
    };
    if let (true, Some(id)) = (exec, source.id) {
        resolved.exec_targets.insert(
            id,
            ExecTarget {
                source,
                path: path.clone(),
            },
        );
    }
    resolved.external_deps.insert(path);
}

/// Resolve a command's head if it is a plain external literal. The `$( … )`
/// bodies in its head and arguments are [`resolve_stmt`]'s, reached through
/// the shared walk before this runs.
fn resolve_command(c: &mut Command, funcs: &HashSet<String>) -> Result<Option<String>, Diagnostic> {
    // The `else` is unreachable, and measurably so: 8221 commands reached here
    // during a full sweep and not one had a non-`Literal` head. `validate`
    // rejects those with SB5011 ("a command name must be a literal path"), and
    // it runs in `run_structural_checks`, which exits before `resolve_commands`
    // is called at all. That ordering is deliberate (see the comment on the two
    // calls in `cli_main`), so this stays a plain `return` rather than an
    // assertion: the guarantee lives in a different pass, and an ICE here would
    // encode a cross-pass ordering that this file cannot enforce.
    let ExprKind::Literal(name) = &c.name.kind else {
        return Ok(None);
    };
    // A head that already carries a path is not a search, so it never reaches
    // `resolve_command_path`; DD#23 judges it on its own terms.
    if name.contains('/') {
        check_path("command path", name, c.name.span)?;
        return Ok(Some(name.clone()));
    }
    if !is_resolvable_external(name, funcs) {
        return Ok(None);
    }
    // A `Missing` search is cold here, and unreachable by construction:
    // `validate` only blesses a bare name through `BUILTINS` (every entry an
    // intrinsic, so `is_resolvable_external` already returned above — pinned
    // by `every_builtin_name_is_an_intrinsic`), a declared function
    // (likewise), or `is_valid_command`'s PATH search, which calls *this same*
    // `resolve_command_path` and blesses every answer but `Missing`, so that
    // SB5117 and SB5011 here can say why a name it found cannot be used.
    //
    // It stays a diagnostic rather than an `unreachable!()` because it is the
    // graceful backstop for exactly the drift that put `kill` in `BUILTINS`
    // without an implementation: a name `validate` calls a builtin that this
    // file does not know. That is an orthogonal question to the one the unit
    // test asks, and reporting it is strictly better than crashing on it.
    let abs = searched(
        "command",
        name,
        resolve_command_path(name),
        MISSING_COMMAND_ADVICE,
        c.name.span,
    )?;
    c.source_name = Some(name.clone());
    c.name.kind = ExprKind::Literal(abs.clone());
    Ok(Some(abs))
}

/// DD#23 on a command head or `exec` target that spells out a path. `what`
/// names the position, as `command_path_diag`'s messages do.
///
/// A **relative** one (`./x`, `../x`, `a/b`) binds to the runtime cwd — the
/// "search ambiguity" DD#23 forbids — and is SB5051. An `exec` target used
/// to be told it was "not found", though nothing had looked for it.
///
/// An **absolute** one skips the PATH search, which is how it became the one
/// spelling of "this program is not here" that nobody checked: a bare name is
/// SB5011 and a relative one SB5051, both at compile time, while the path the
/// author was most explicit about compiled clean and failed at `exec`. SB5095
/// closes that, and names which fault it found.
fn check_path(what: &str, name: &str, span: Span) -> Result<(), Diagnostic> {
    if !name.starts_with('/') {
        return Err(Diagnostic::error_span(
            span,
            "SB5051",
            format!(
                "relative external path '{}' — DD#23 requires an absolute path (starting with '/')",
                legible::escape(name)
            ),
        ));
    }
    command_path_diag(what, name, span).map_or(Ok(()), Err)
}

/// Exec always selects an external program, including builtin spellings.
pub(crate) fn resolve_exec_target(target: &Expr) -> Result<String, Diagnostic> {
    let ExprKind::Literal(name) = &target.kind else {
        return Err(Diagnostic::error_span(
            target.span,
            "SB5011",
            "an `exec` target must be a literal path — a variable or expansion \
             can't be resolved at compile time; use the literal path, or \
             `/usr/bin/env` for a runtime tool"
                .to_string(),
        ));
    };
    if name.contains('/') {
        check_path("`exec` target", name, target.span)?;
        return Ok(name.clone());
    }
    searched(
        "`exec` target",
        name,
        resolve_command_path(name),
        MISSING_EXEC_TARGET_ADVICE,
        target.span,
    )
}

/// The SB5117 or SB5095 diagnostic for `path`, or `None` if a program may run
/// it and the resolution root can. The single authority for both rules,
/// shared by the command-head pass here and `validate`'s `exec`-target check:
/// two positions, one standard, and no second implementation to drift from
/// this one.
///
/// `what` names the position: a command path, or an `exec` target.
pub(crate) fn command_path_diag(what: &str, path: &str, span: Span) -> Option<Diagnostic> {
    if let Some(fault) = executed_path_fault(path) {
        return Some(path_fault_diag(what, path, fault, span));
    }
    let why = command_path_fault(path)?;
    // `executed_path_fault` passed it, so it holds nothing to escape.
    Some(Diagnostic::error_span(
        span,
        "SB5095",
        format!("{what} '{path}' is not an executable program — {why}"),
    ))
}

/// Two arms of [`resolve_command`] that no *program* can reach, because an
/// earlier pass rejects the shape — so under DG's coverage rule they are the
/// unit-test half, not exempt work. Neither is an `unreachable!()`: both are
/// deliberate graceful degradation, and the comments at the sites explain
/// why. A unit test is the only artefact that can execute them, and the only
/// one that fails if the degradation stops degrading gracefully.
#[cfg(test)]
mod shadowed_arm_tests {
    use super::*;

    #[test]
    fn internal_builtin_denotations_are_statements() {
        for kind in [
            BuiltinCmd::NegateTestResult,
            BuiltinCmd::InvertBranch,
            BuiltinCmd::SetTestFromStatus,
            BuiltinCmd::SetTestFromPipe,
            BuiltinCmd::LetExit,
            BuiltinCmd::TestValue,
            BuiltinCmd::StoreBgPid,
            BuiltinCmd::TrapSignal,
            BuiltinCmd::SignalFlag,
            BuiltinCmd::SignalCheckpoint,
            BuiltinCmd::TableDelete,
            BuiltinCmd::TableDeleteIdx,
        ] {
            assert_eq!(
                builtin_denotation(kind),
                Some(ArithDenotation::Statement),
                "{kind:?}"
            );
        }
    }

    #[test]
    fn path_heads_are_not_candidates_for_path_resolution() {
        let funcs = HashSet::new();
        for name in ["/bin/true", "./true", "bin/true"] {
            assert!(!is_resolvable_external(name, &funcs), "{name}");
        }
    }

    fn cmd(kind: ExprKind) -> Command {
        Command {
            source_name: None,
            best_effort: false,
            name: Expr::new(kind, Span::new(1, 1)),
            args: vec![],
        }
    }

    /// A non-`Literal` head returns early, leaving the command untouched.
    /// `validate` raises SB5011 for these in `run_structural_checks`, which
    /// exits before this pass runs at all, so the `else` is cross-pass
    /// unreachable. The claim under test is that it *degrades* — resolves
    /// nothing and says nothing — rather than resolving something wrong.
    #[test]
    fn a_non_literal_head_is_left_alone_and_undiagnosed() {
        let funcs = HashSet::new();
        let mut c = cmd(ExprKind::SingleQuoted("cat".into()));
        let target = resolve_command(&mut c, &funcs).unwrap();
        assert!(
            target.is_none(),
            "the early return must not diagnose: validate owns SB5011 for \
             non-literal heads, and a second one here would double-report"
        );
        assert!(
            matches!(&c.name.kind, ExprKind::SingleQuoted(s) if s == "cat"),
            "the head must be left exactly as found, not resolved"
        );
    }

    /// A bare name that `is_resolvable_external` accepts but
    /// `resolve_command_path` cannot find. Unreachable by construction —
    /// `validate` only blesses a bare name via `BUILTINS` (all intrinsics,
    /// so the guard above returns first), a declared function (likewise), or
    /// `is_valid_command`'s PATH search, which calls this same resolver. It is
    /// kept as the backstop for exactly the drift that once put `kill` in
    /// `BUILTINS` with no implementation. If this test stops producing SB5011,
    /// that backstop is gone.
    #[test]
    fn an_unresolvable_bare_external_reports_sb5011_rather_than_crashing() {
        let funcs = HashSet::new();
        let name = "sash_no_such_command_zq7";
        assert!(
            is_resolvable_external(name, &funcs),
            "test premise: the name must get past the guard above, or this \
             exercises the guard instead of the arm it targets"
        );
        assert_eq!(
            resolve_command_path(name),
            PathSearch::Missing,
            "test premise: the name must not resolve on PATH or in the sysroot"
        );
        let mut c = cmd(ExprKind::Literal(name.into()));
        let diag = resolve_command(&mut c, &funcs).unwrap_err();
        assert_eq!(diag.code, "SB5011");
        assert!(
            diag.message.contains(name),
            "the diagnostic must name the command it could not find, got: {}",
            diag.message
        );
    }
}
