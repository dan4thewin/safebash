//! Handlers for expression evaluation in the transform.

use super::expressions::{arg_to_value, expr_to_value, literal_name_of};
use crate::ir::*;
use crate::ssa::*;

pub(super) fn handle_command_substitution(expr: &Expr, state: &VersionState) -> SsaValue {
    check_function_capture(expr, state);
    check_intrinsic_capture(expr, state);
    capture_value(expr, state)
}

fn check_intrinsic_capture(expr: &Expr, state: &VersionState) {
    let Some((stmt, name, c)) = single_command_subst(expr) else {
        return;
    };
    let discarded = matches!(stmt.kind, StmtKind::Suppressed(_));
    let call = call_spelling(&name, c);
    let result = intrinsic_verdict(&name, c.args.len()).and_then(IntrinsicVerdict::required_use);
    let what = match (discarded, name.as_str(), result, c.args.len()) {
        (true, "arg" | "getenv", _, 2) => format!(
            "[SB4076] a defaulted `{name}` lookup returns only text, so `-` has nothing \
             to discard — use `$({call})` without `-`"
        ),
        (false, _, Some(result), _) => format!(
            "[SB4018] `{name}` returns text and a {result} — consume the {result} \
             with `if x=$({call}) {{ … }}`, or discard it with `$(- {call})`"
        ),
        _ => return,
    };
    let at = expr.span;
    state
        .expr_diagnostics
        .borrow_mut()
        .push((at, format!("{}:{}: error {what}", at.line, at.col)));
}

/// DD#55: a capture of a user function. The capture binds what the function
/// prints — or, for an `-> int` function, the int it returns — so a status
/// the function returns is dropped unless `$(- f)` discards it, and on a void
/// or `-> int` function `-` has nothing to discard (SB4076). The class is that
/// of the definition the capture runs. A redirected producer is lowered as a
/// statement and checked there. An isolated call (DD#139 rule 6) has no value
/// command: its child's status is the capture's, checked like an external's.
fn check_function_capture(expr: &Expr, state: &VersionState) {
    let ExprKind::CommandSubstitution(capture) = &expr.kind else {
        return;
    };
    let stmt = capture.producer().statement();
    let Some(c) = capture.producer().value_command() else {
        return;
    };
    let ExprKind::Literal(name) = &c.name.kind else {
        return;
    };
    let Some(class) = state.call_class(name) else {
        return;
    };
    let discarded = matches!(stmt.kind, StmtKind::Suppressed(_));
    let call = call_spelling(name, c);
    let what = match (discarded, class) {
        (false, FnClass::Status) => format!(
            "[SB4016] function '{name}' returns a status, which a capture \
             cannot handle — discard it with `$(- {call})`"
        ),
        (true, FnClass::Int) => format!(
            "[SB4076] `$({call})` binds the int that function '{name}' \
             returns, so `-` has nothing to discard — capture it without `-`"
        ),
        (true, FnClass::Void) => format!(
            "[SB4076] function '{name}' returns nothing, so `-` has nothing \
             to discard — call it without `-`"
        ),
        _ => return,
    };
    let at = expr.span;
    let diagnostic = format!("{}:{}: error {what}", at.line, at.col);
    state.expr_diagnostics.borrow_mut().push((at, diagnostic));
}

/// The call as the capture advice spells it back: its arguments, which the
/// advice does not need, elided as `…`.
fn call_spelling(name: &str, c: &Command) -> String {
    if c.args.is_empty() {
        name.to_string()
    } else {
        format!("{name} …")
    }
}

/// Build a capture whose result use is already accounted for. Operand captures
/// still go through `expr_to_value` and retain their own result obligations.
pub(super) fn capture_value(expr: &Expr, state: &VersionState) -> SsaValue {
    let Some((stmt, name, c)) = single_command_subst(expr) else {
        // A pipeline (`$(a | b)`) or a redirected command: carry the producer
        // as a `CmdSubstProducer` to be lifted into a capture temp by
        // `lift_int_func_calls` (like `IntFuncCall`).
        return capture_producer_value(expr);
    };
    if matches!(stmt.kind, StmtKind::Suppressed(_))
        || is_output_builtin(BuiltinCmd::from_name(&name))
        || capture_args_run_value_calls(&name, c, state)
    {
        return capture_producer_value(expr);
    }
    let (value, kind) =
        resolve_single_cmdsubst(&name, c, state, Some(expr.source)).unwrap_or_else(|| {
            (
                SsaValue::CmdSubst {
                    argv: build_argv(c, state),
                    suppressed: false,
                    capture_source: Some(expr.source),
                },
                intrinsic_capture_result(&name),
            )
        });
    state.record_capture_result(Some(expr.source), kind);
    value
}

/// A capture — a string function, `echo`, an external — evaluates its
/// arguments inside itself, so one whose arguments run a value call
/// (`$(h $(( (g) )))`, `$(echo $(g))`, `$(/bin/echo $(strlen $(g)))`) takes
/// the producer path, which lowers the command as a statement inside the
/// capture. The value path evaluates arguments first, where they stand, and an
/// inlined `g` there wrote its stdout past the capture — while the redirected
/// twin (`$(h $(( (g) )) 2>/dev/null)`), already on the producer path, kept it. A value call or
/// value intrinsic evaluates its arguments in place (DD#58 Option C), so it
/// keeps the value path; [`crate::resolve::walk_value_calls`] draws the same
/// line from the same predicate.
fn capture_args_run_value_calls(name: &str, c: &Command, state: &VersionState) -> bool {
    let is_value_fn = |n: &str| state.function_int_typed.contains(n);
    if crate::resolve::evaluates_args_in_place(name, &is_value_fn) {
        return false;
    }
    let mut found = false;
    for arg in &c.args {
        crate::resolve::walk_expr_value_calls(arg, &is_value_fn, &mut |_| found = true);
    }
    found
}

/// The general `$( … )` lowering: carry the producer for `lift_int_func_calls`
/// to materialize into a capture temp. The capture's identity is the
/// substitution's own.
///
/// Only an `ExprKind::CommandSubstitution` can arrive. The sole caller is
/// [`handle_command_substitution`], itself reached only from `expr_to_value`'s
/// fall-through, and that match names every `ExprKind` except
/// `CommandSubstitution` and `Test` — so those two are exactly what the
/// fall-through admits.
///
/// `ExprKind::Test` cannot be the one that arrives: it is built only by
/// `parse_test_command` and `parse_attest`, both of which yield a *statement*,
/// never a value. [`crate::validate`] relies on the same guarantee and ICEs on
/// it (`TEST_IS_STATEMENT_ONLY`).
///
/// So this ICEs rather than answering. The answer it used to give was
/// `SsaValue::Expr("[[ ... ]]")` — an opaque placeholder carrying the *source
/// text* of a test into a value position, which is the shape that let a
/// `join` separator silently become the five characters `"$sep"`. If `[[ … ]]`
/// ever becomes an expression, this lowering has to be written knowingly.
fn capture_producer_value(expr: &Expr) -> SsaValue {
    let ExprKind::CommandSubstitution(capture) = &expr.kind else {
        unreachable!("{CAPTURE_PRODUCER_IS_A_SUBSTITUTION}");
    };
    SsaValue::CmdSubstProducer {
        source: expr.source,
        producer: capture.producer().clone(),
    }
}

const CAPTURE_PRODUCER_IS_A_SUBSTITUTION: &str =
    "ICE: a non-`CommandSubstitution` reached capture_producer_value — `[[ … ]]` \
     became an expression without this lowering being extended";

/// An **output builtin** — `echo`, `write`, `:` (DD#139 rule 3) — yields its
/// value by writing stdout, so its capture is lowered as a statement inside
/// the capture rather than as an exec argv.
///
/// `resolve_single_cmdsubst` returning `None` means "external", and the caller
/// then builds an argv headed by the name. With a builtin's name there, the
/// program compiled clean and printed `sash: bug: bare command passed to
/// sash_exec` into its own output at run time, with the capture exiting 127.
///
/// **Total over `BuiltinCmd` on purpose — do not add a wildcard.** Which side
/// a builtin belongs to is not guessable from its name, and the cost of
/// landing a new one on the wrong side is a runtime ICE printed into the
/// program's own output.
fn is_output_builtin(kind: BuiltinCmd) -> bool {
    match kind {
        BuiltinCmd::Echo | BuiltinCmd::Write | BuiltinCmd::Noop => true,
        // Value intrinsics: `resolve_single_cmdsubst` produces a value for
        // these, which is the whole reason the single-command path exists.
        // `match` is here for its two-argument value form; the DD#63
        // three-argument capture statement is SB4045 inside a `$( )`.
        BuiltinCmd::Len
        | BuiltinCmd::Strlen
        | BuiltinCmd::Join
        | BuiltinCmd::Sub
        | BuiltinCmd::Gsub
        | BuiltinCmd::Match
        | BuiltinCmd::Toupper
        | BuiltinCmd::Tolower
        | BuiltinCmd::Basename
        | BuiltinCmd::Dirname => false,
        // DD#126: `wait` produces a value (the reaped pid), so `$(wait)` and
        // `$(wait $p)` are intrinsic calls, not captures of a statement's
        // stdout. The reap happens in the surrounding body (DD#139).
        BuiltinCmd::Wait => false,
        // Not a builtin at all — an external command or a user function, which
        // is exactly what the argv path is for.
        BuiltinCmd::Other => false,
        // No capture of these reaches the transform: DD#139 refuses the
        // builtins that alter the program, `mapfile` is retired, `exec` is
        // rewritten to the call it isolates (rule 6), and validation refuses
        // the `keys`/`argv` captures everywhere but the for-in heads
        // `control_flow` consumes. That last check still misses a capture
        // nested in a producer's operand, which lands here until
        // bug-splat-check-skips-capture-bodies is fixed.
        // Neither answer is safe: the statement path would run the builtin in
        // the surrounding body, which is the effect DD#139 refuses a capture,
        // and the argv path would exec a bare builtin name.
        BuiltinCmd::Keys
        | BuiltinCmd::Argv
        | BuiltinCmd::Exec
        | BuiltinCmd::Mapfile
        | BuiltinCmd::Slice
        | BuiltinCmd::MatchAll
        | BuiltinCmd::Test
        | BuiltinCmd::Nb
        | BuiltinCmd::Exit
        | BuiltinCmd::Fail
        | BuiltinCmd::Cd
        | BuiltinCmd::Close
        | BuiltinCmd::Attest
        | BuiltinCmd::Read
        | BuiltinCmd::Glob
        | BuiltinCmd::Rglob
        | BuiltinCmd::Break
        | BuiltinCmd::Continue
        | BuiltinCmd::Return
        | BuiltinCmd::Signal
        | BuiltinCmd::Unset => unreachable!(
            "ICE: a capture of {kind:?} reached the transform, and neither answer is safe: \
             the statement path runs it in the surrounding body, the argv path execs a \
             bare builtin name"
        ),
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
        | BuiltinCmd::TableDeleteIdx => {
            unreachable!("`from_name` never yields a compiler-internal opcode")
        }
    }
}

/// Resolve a single-command `$(name …)`: a **defined-so-far** function → capture
/// (DD#81 execution-order gate); a native intrinsic → its value; otherwise
/// record the external use (for the SB5041 collision) and return `None` so the
/// caller emits a plain external `CmdSubst`.
fn resolve_single_cmdsubst(
    name: &str,
    c: &Command,
    state: &VersionState,
    capture_source: Option<NodeSource>,
) -> Option<(SsaValue, CaptureResultKind)> {
    require_intrinsic_arity(name, c.args.len());
    if state.function_bodies.contains_key(name) {
        return Some(func_call_capture(
            name.to_string(),
            c,
            state,
            capture_source,
        ));
    }
    if let Some(v) = try_capture_intrinsic(name, c, state) {
        return Some(v);
    }
    if !state.lowering_fn_template {
        state.externally_used.borrow_mut().insert(name.to_string());
    }
    None
}

fn try_capture_intrinsic(
    name: &str,
    c: &Command,
    state: &VersionState,
) -> Option<(SsaValue, CaptureResultKind)> {
    if let Some(var) = nullary_stateful_slot(name, c) {
        return Some((
            SsaValue::Var(state.lookup(var)),
            CaptureResultKind::Value(VarType::Int),
        ));
    }
    try_native_intrinsic(name, c, state).map(|value| (value, intrinsic_capture_result(name)))
}

fn intrinsic_capture_result(name: &str) -> CaptureResultKind {
    use crate::resolve::ArithDenotation;
    match crate::resolve::arith_denotation(name) {
        Some(ArithDenotation::Int) => CaptureResultKind::Value(VarType::Int),
        Some(ArithDenotation::Str) => CaptureResultKind::Value(VarType::String),
        Some(ArithDenotation::Statement) | None => CaptureResultKind::Stdout,
    }
}

/// The stateful-slot intrinsics (`$(status)`, `$(getcpid)`) resolve to a
/// compiler-managed SSA var — but **only** when written with no arguments.
/// `$(status …)` with arguments is a different thing (SB4045 rejects it:
/// `status` is a value intrinsic of arity 0) and must not be mistaken for a
/// status read.
///
/// **This is what keeps a bare `$(status)` off the external-command path.**
/// `parse::expr::bareword_shortcut_expansion` used to do it, by folding the
/// intrinsic into `SimpleExpansion("?")` at parse. DD#111 reversed that
/// direction, so the job lands here — and it matters, because the quoted form
/// reaches the parser as a content *string* and never passes the unquoted
/// `try_special_word` probe. Before either mechanism existed, `p="$(status)"`
/// survived as a `Command` no backend recognises as a builtin, was dispatched
/// as an external, and the runtime's "bare command passed to sash_exec"
/// complaint was substituted into the program's output with a **0 exit**.
/// Every compile-time check passed, because `status` really is a registered
/// builtin. Spec `55.55` is the guard.
///
/// `getpid` does not need this: being stateless it keeps its own name all the
/// way to the intrinsic tables, so `try_nullary_intrinsic` claims it before
/// anything can mistake it for an external.
fn nullary_stateful_slot(name: &str, c: &Command) -> Option<&'static str> {
    if !c.args.is_empty() {
        return None;
    }
    stateful_intrinsic_slot(name)
}

/// A malformed call must neither become a successful empty value nor escape
/// as an external command. Structural validation has no bypass.
fn require_intrinsic_arity(name: &str, count: usize) {
    if let Some(arity) = value_intrinsic_arity(name) {
        assert!(
            arity.contains(&count),
            "value intrinsic `{name}` argument count {count} is outside {arity:?} after validation"
        );
    }
}

/// `$(f …)` on a known user function. Option C: an `-> int` function
/// *returns* its value, captured as an `IntFuncCall` (identical to `$((f))`,
/// lifted into a temp downstream); any other function's result is its stdout
/// (`FuncCall`).
fn func_call_capture(
    name: String,
    c: &Command,
    state: &VersionState,
    capture_source: Option<NodeSource>,
) -> (SsaValue, CaptureResultKind) {
    // DD#100: split the `=name` collection arguments out before lowering, as
    // `inline_function_call` does — they bind slots rather than contributing to
    // `args`. They ride on the value because the capture is materialized later.
    let (scalar_args, colls) = crate::ir::split_call_args(&c.args);
    let args = scalar_args.iter().map(|a| arg_to_value(a, state)).collect();
    if state.function_int_typed.contains(name.as_str()) {
        (
            SsaValue::IntFuncCall {
                name,
                args,
                colls,
                source: capture_source.map(CallSource::Capture),
            },
            CaptureResultKind::Value(VarType::Int),
        )
    } else {
        (
            SsaValue::FuncCall {
                name,
                args,
                colls,
                capture_source,
            },
            CaptureResultKind::Stdout,
        )
    }
}

/// Extract a capture's value command, retaining its outer suppression wrapper.
/// A redirected command, a pipeline or an isolated call is lowered as a
/// statement instead.
pub(super) fn single_command_subst(expr: &Expr) -> Option<(&Statement, String, &Command)> {
    let ExprKind::CommandSubstitution(capture) = &expr.kind else {
        return None;
    };
    let stmt = capture.producer().statement();
    let c = capture.producer().value_command()?;
    let name = literal_command_head(c).to_string();
    Some((stmt, name, c))
}

/// A dynamic head must not escape as runtime exec argv; declining this value
/// path would instead send it to the ordinary command-capture path.
fn literal_command_head(c: &Command) -> &str {
    let ExprKind::Literal(name) = &c.name.kind else {
        unreachable!("literal command head required before constructing capture argv");
    };
    name
}

/// Native-builtin shortcut for `$(name args…)` — the DD#41 collection
/// intrinsics, the DD#65 string sugar (delegated to
/// `try_string_intrinsic`). Echo needs its original body and resolves above.
/// Returns `None` for any other
/// builtin (or unknown name), letting the caller fall through to the regular
/// `CmdSubst` argv path.
fn try_native_intrinsic(name: &str, c: &Command, state: &VersionState) -> Option<SsaValue> {
    match BuiltinCmd::from_name(name) {
        BuiltinCmd::Len => Some(len_intrinsic(c, state)),
        BuiltinCmd::Strlen => Some(strlen_intrinsic(c, state)),
        // `keys` is not a scalar value intrinsic: a value-context `$(keys m)` is
        // rejected SB5025 in validate, and `for … in $(keys m)` uses the splat
        // path — so it falls through here (was a dead `try_keys_intrinsic`).
        BuiltinCmd::Join => Some(join_intrinsic(c, state)),
        // DD#126: `$(wait)` / `$(wait $p)`. The operand is an ordinary command
        // argument here, so it lowers through `expr_to_value` like any other.
        BuiltinCmd::Wait => Some(wait_value(
            c.args.iter().map(|a| expr_to_value(a, state)).collect(),
        )),
        other => try_string_intrinsic(other, c, state),
    }
}

/// The one shape of the DD#126 `wait` node: `CmdSubst { argv: ["wait", pid?] }`,
/// reusing the word-form carrier the stateless intrinsics already travel in.
///
/// Both backends lower `argv[1]` with their **int** lowering, so the two
/// construction sites may hand it either an arithmetic value (`(wait p)`,
/// where `p` is the variable) or a command argument (`$(wait $p)`). Writing
/// the argv shape once is what keeps those two spellings the same node.
fn wait_value(args: Vec<SsaValue>) -> SsaValue {
    let mut argv = vec![SsaValue::Literal("wait".to_string())];
    argv.extend(args);
    SsaValue::CmdSubst {
        argv,
        suppressed: false,
        capture_source: None,
    }
}

/// DD#65 string sugar: the intrinsics that lower to a `RegexReplace`,
/// `RegexMatch` or `CaseConvert` value rather than touching a collection.
/// Split from `try_native_intrinsic` because the two families share nothing
/// but the dispatch.
fn try_string_intrinsic(cmd: BuiltinCmd, c: &Command, state: &VersionState) -> Option<SsaValue> {
    Some(match cmd {
        BuiltinCmd::Sub => regex_replace_intrinsic(c, state, false),
        BuiltinCmd::Gsub => regex_replace_intrinsic(c, state, true),
        BuiltinCmd::Match => regex_match_intrinsic(c, state),
        BuiltinCmd::Toupper => case_convert_intrinsic(c, state, true),
        BuiltinCmd::Tolower => case_convert_intrinsic(c, state, false),
        BuiltinCmd::Basename => path_sugar_intrinsic(c, state, ".*/"),
        BuiltinCmd::Dirname => path_sugar_intrinsic(c, state, "/[^/]*$"),
        _ => return None,
    })
}

/// DD#65: `$(basename p)` / `$(dirname p)` are **sugar** for a fixed-pattern
/// `sub` — `basename` strips everything up to the last `/` (`.*/` → ``),
/// `dirname` strips the trailing `/component` (`/[^/]*$` → ``). Reuses the
/// `RegexReplace` path (no fork, no taint beyond the operand).
fn path_sugar_intrinsic(c: &Command, state: &VersionState, pattern: &str) -> SsaValue {
    SsaValue::RegexReplace {
        subject: Box::new(expr_to_value(&c.args[0], state)),
        pattern: Box::new(SsaValue::Literal(pattern.to_string())),
        replacement: Box::new(SsaValue::Literal(String::new())),
        global: false,
        capture_status: false,
    }
}

/// DD#65: `$(toupper s)` / `$(tolower s)` → `SsaValue::CaseConvert`. The
/// single operand is an ordinary lowered value (quoting/interpolation are
/// normal argument evaluation).
fn case_convert_intrinsic(c: &Command, state: &VersionState, upper: bool) -> SsaValue {
    SsaValue::CaseConvert {
        subject: Box::new(expr_to_value(&c.args[0], state)),
        upper,
    }
}

/// DD#63: `$(sub S P R)` / `$(gsub S P R)` → `SsaValue::RegexReplace`.
/// The three operands are ordinary lowered values, so quoting and
/// interpolation are just normal argument evaluation.
fn regex_replace_intrinsic(c: &Command, state: &VersionState, global: bool) -> SsaValue {
    SsaValue::RegexReplace {
        subject: Box::new(expr_to_value(&c.args[0], state)),
        pattern: Box::new(expr_to_value(&c.args[1], state)),
        replacement: Box::new(expr_to_value(&c.args[2], state)),
        global,
        capture_status: true,
    }
}

/// DD#63: `$(match S P)` → `SsaValue::RegexMatch` (whole-match capture).
/// The two operands are ordinary lowered values.
fn regex_match_intrinsic(c: &Command, state: &VersionState) -> SsaValue {
    SsaValue::RegexMatch {
        subject: Box::new(expr_to_value(&c.args[0], state)),
        pattern: Box::new(expr_to_value(&c.args[1], state)),
        capture_status: true,
    }
}

/// Build the runtime argv: head followed by every argument lowered
/// to an `SsaValue` (preserves the `expr_to_value` shape that
/// `CmdSubst` expects).
fn build_argv(c: &Command, state: &VersionState) -> Vec<SsaValue> {
    let mut argv = Vec::with_capacity(c.args.len() + 1);
    let head = SsaValue::Literal(literal_command_head(c).to_string());
    argv.push(head);
    for arg in &c.args {
        argv.push(arg_to_value(arg, state));
    }
    argv
}

/// `$(strlen X)` — byte length of an ordinary value operand. Amends DD#75 §2
/// (`len` dispatched on the operand's type, so *bytes* and *elements* shared
/// one spelling) and DD#102 (the operand is a value, not a name).
///
/// The operand is lowered by `expr_to_value` exactly as `toupper`'s is, so
/// quoting and interpolation are normal argument evaluation: `strlen s` is
/// the length of the string `"s"`, `strlen $s` the length of `s`'s value, and
/// `strlen ${a[0]}` the length of that cell.
fn strlen_intrinsic(c: &Command, state: &VersionState) -> SsaValue {
    SsaValue::StrLen {
        subject: Box::new(expr_to_value(&c.args[0], state)),
    }
}

/// The collection NAME a `len` / `join` operand denotes.
///
/// Validate has already fixed the operand to a bare name — every other
/// spelling is rejected, and measured: `len @a`, `join @a ,`, `len @args`,
/// `len @{a:-}`, `len "$s"` and `join $a ,` are SB5062, `len $a` is SB5064.
/// So this reads the name off `literal_name_of` and strips the sigil.
///
/// **There is deliberately no arm for the `@a` splat.** Both call sites used
/// to carry one, as an `unreachable!` citing SB5062 — a duplicate of SB5062's
/// own question about the same `ExprKind` SB5062 had already inspected, which
/// cannot catch a drift the gate would not catch first. Giving it the correct
/// answer instead (`pe.name`, since DD#100 Part D retired `@a` as an exact
/// synonym of the bare name) was no better: the arm stayed unreachable, and an
/// arm handling a rejected spelling tells the next reader that spelling is
/// legitimate (DG, 2026-10-06). The fallback would render `@a` as
/// `${aarrvals}` → `{aarrvals}`, which matches no declared collection; that is
/// unreachable too, and SB5062 is where it is said.
fn collection_operand_name(expr: &Expr) -> String {
    let s = literal_name_of(expr);
    s.strip_prefix('$').unwrap_or(s).to_string()
}

fn len_intrinsic(c: &Command, state: &VersionState) -> SsaValue {
    // `len` counts collections; scalar length is SsaValue::StrLen.
    // Unbound function templates and later-rejected operands also pass here,
    // so absence from `state.collections` is not a scalar-length request.
    let arg = &c.args[0];
    let name = collection_operand_name(arg);
    // DD#75 §5: a user-written `args` names the implicit per-function array.
    let name = super::expressions::resolve_args_name(&name, state);
    let v = state.lookup(&name);
    SsaValue::ParamExpansion {
        var: v,
        operator: "arrlen".to_string(),
        operand: String::new(),
    }
}

fn join_intrinsic(c: &Command, state: &VersionState) -> SsaValue {
    // DD#75: `join arr` → space-separated; `join arr sep` → sep-separated.
    // Array first, separator second (least-surprise, collection-first —
    // consistent with `len`/`keys`).
    let (arr_expr, sep) = if c.args.len() == 2 {
        // INVARIANT: validate::flag_join_separator (SB5074) rejects a
        // non-literal separator before transform. The predecessor of this
        // call fell back to the argument's *source text*, so
        // `$(join a "$sep")` silently joined with the four characters
        // `"$sep"` — a wrong answer, not a crash.
        let Some(sep) = crate::ir::literal_word_text(&c.args[1]) else {
            unreachable!("join separator literal guaranteed by validate::flag_join_separator");
        };
        (&c.args[0], sep)
    } else if c.args.len() == 1 {
        (&c.args[0], " ".to_string())
    } else {
        // INVARIANT: validate::check_join_arity (SB5040) rejects a 0-arg (and
        // >2-arg) `$(join …)` before transform, so this is unreachable.
        unreachable!("join arity guaranteed by validate::check_join_arity");
    };
    // The array operand is a bare name (DD#100; SB5062).
    let arr_name = collection_operand_name(arr_expr);
    let arr_name = super::expressions::resolve_args_name(&arr_name, state);
    let v = state.lookup(&arr_name);
    SsaValue::ParamExpansion {
        var: v,
        operator: "arrjoin".to_string(),
        operand: sep,
    }
}

pub(super) fn handle_structured_arithmetic(
    arith: &ArithExpr,
    expr: &Expr,
    state: &VersionState,
) -> SsaValue {
    let v = arith_to_ssa(arith, expr, state);
    // A `${…}` import is the one arith leaf whose value is a *string*
    // (`${x:-0}`/`${x:?msg}` — DD#77's conversion-with-disposition). Every
    // other position forces the conversion: an operator lowers its operands as
    // ints, and an int assignment types the destination. A lone leaf used as a
    // *value* had neither, so `echo "$(( ${x:-7} ))"` emitted the raw string —
    // `abc` where the disposition says 7, and no abort at all for `:?`, which
    // is defined to abort on a non-integer. Re-entering through the operator
    // path is what "evaluate this as arithmetic" means here; `+ 0` is the
    // identity that says it with the machinery that already exists.
    if matches!(
        strip_arith_parens(arith),
        ArithExpr {
            kind: ArithExprKind::Expansion(_),
            ..
        }
    ) {
        return SsaValue::ArithBinOp {
            left: Box::new(v),
            op: ArithOp::Add,
            right: Box::new(SsaValue::Expr("0".to_string())),
        };
    }
    v
}

/// The arithmetic expression inside any redundant grouping — `(${x:-7})` is
/// the same lone leaf as `${x:-7}` and skipped the conversion identically.
fn strip_arith_parens(arith: &ArithExpr) -> &ArithExpr {
    match arith {
        ArithExpr {
            kind: ArithExprKind::Paren(inner),
            ..
        } => strip_arith_parens(inner),
        other => other,
    }
}

#[allow(clippy::only_used_in_recursion)]
fn arith_to_ssa(arith: &ArithExpr, expr: &Expr, state: &VersionState) -> SsaValue {
    match arith {
        ArithExpr {
            kind: ArithExprKind::Literal(n),
            ..
        } => SsaValue::Expr(n.to_string()),
        ArithExpr {
            kind: ArithExprKind::Var(name),
            ..
        } => super::expressions::positional_to_value(name, state)
            .unwrap_or_else(|| var_to_ssa(name, arith.source, state)),
        ArithExpr {
            kind: ArithExprKind::DollarVar(name),
            ..
        } => super::expressions::positional_to_value(name, state)
            .unwrap_or_else(|| SsaValue::Var(state.lookup(name))),
        ArithExpr {
            kind: ArithExprKind::Expansion(inner),
            ..
        } => canonicalize_numeric_default(expr_to_value(inner, state)),
        ArithExpr {
            kind: ArithExprKind::BinOp { left, op, right },
            ..
        } => binop_to_ssa(left, *op, right, expr, state),
        ArithExpr {
            kind: ArithExprKind::UnaryOp { op, operand },
            ..
        } => unaryop_to_ssa(*op, operand, expr, state),
        // A mutation (`x = …`, `x += …`, `x++`/`x--`, `a[i] = …`) never reaches
        // the value path. A top-level one in a `(( … ))` statement,
        // parenthesised or not, is an assignment statement
        // (`lower_arith_mutation_structured`), and an attest lowers its own
        // `(( TARGET = SOURCE ))`. One used as an operand is rejected first:
        // SB4020 in a `(( … ))` statement, an assignment, an attest or a
        // `$(( … ))` value; SB5007 in a condition. (Bug #3 fork A closed the
        // half-wired value path that used to drop the store silently; a
        // statement's operands were hoisted into stores until journal 729.)
        ArithExpr {
            kind: ArithExprKind::PreIncDec { .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::PostIncDec { .. },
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
            kind: ArithExprKind::SubscriptAssign { .. },
            ..
        } => unreachable!(
            "arith mutation in a value context is rejected before lowering — \
             SB4020 as an operand of a `(( … ))` statement, an assignment or an \
             attest, or in a `$(( … ))` value; SB5007 in a condition"
        ),
        ArithExpr {
            kind:
                ArithExprKind::Ternary {
                    cond,
                    true_val,
                    false_val,
                },
            ..
        } => SsaValue::Ternary {
            cond: Box::new(arith_to_ssa(cond, expr, state)),
            true_val: Box::new(arith_to_ssa(true_val, expr, state)),
            false_val: Box::new(arith_to_ssa(false_val, expr, state)),
        },
        ArithExpr {
            kind: ArithExprKind::Comma(exprs),
            ..
        } => comma_to_ssa(exprs, expr, state),
        ArithExpr {
            kind: ArithExprKind::FuncCall { name, args },
            ..
        } => funccall_to_ssa(name, args, arith.source, expr, state),
        ArithExpr {
            kind: ArithExprKind::Paren(inner),
            ..
        } => arith_to_ssa(inner, expr, state),
        ArithExpr {
            kind: ArithExprKind::Subscript { name, index },
            ..
        } => subscript_read_to_ssa(name, index, expr, state),
    }
}

/// Bare cells share the ordinary read path, with an arithmetic array index or
/// an explicitly quoted map key (DD#79).
fn subscript_read_to_ssa(
    name: &str,
    index: &ArithExpr,
    expr: &Expr,
    state: &VersionState,
) -> SsaValue {
    // Resolve the implicit positional array `args` → the per-inline `__argsN`
    // slot, exactly as the word cell-read path does (`subscript_to_value`).
    // Without this, `$(( args[i] ))` reached codegen with the unresolved name
    // and tripped the defensive `find_array_slot` ICE
    // (arith-args-subscript-codegen); the SB5031 false-positive had masked it.
    let index = match index.quoted_subscript_key() {
        Some(word) => expr_to_value(word, state),
        None => arith_to_ssa(index, expr, state),
    };
    super::expressions::subscript_to_value(name, index, state)
}

/// Normalize a checked DD#72 default for the decimal-only integer lowering.
/// Arithmetic conversions and Int subjects use this; String word defaults do not.
pub(super) fn canonicalize_numeric_default(v: SsaValue) -> SsaValue {
    let SsaValue::DefaultValue {
        source,
        default,
        is_integer,
    } = v
    else {
        return v;
    };
    SsaValue::DefaultValue {
        source,
        default: Box::new(canonical_int_literal(*default)),
        is_integer,
    }
}

/// A checked DD#72 default literal, rewritten as the decimal the integer
/// lowerings read. Also the int splat's `:-` word in an int literal.
pub(super) fn canonical_int_literal(default: SsaValue) -> SsaValue {
    let SsaValue::Literal(default) = default else {
        unreachable!("numeric default must lower to a literal value");
    };
    let default = crate::parse::parse_dd72_literal(&default)
        .expect("numeric default must be a validated DD#72 integer literal");
    SsaValue::Literal(default.to_string())
}

/// In arithmetic context, a bare name is either a known int-typed
/// function (DD#58 nullary call) or a normal variable reference.
fn var_to_ssa(name: &str, source: NodeSource, state: &VersionState) -> SsaValue {
    if state.function_int_typed.contains(name) {
        return SsaValue::IntFuncCall {
            name: name.to_string(),
            args: vec![],
            colls: vec![],
            source: Some(CallSource::Arithmetic(source)),
        };
    }
    SsaValue::Var(state.lookup(name))
}

fn binop_to_ssa(
    left: &ArithExpr,
    op: IrArithOp,
    right: &ArithExpr,
    expr: &Expr,
    state: &VersionState,
) -> SsaValue {
    let l = arith_to_ssa(left, expr, state);
    let r = arith_to_ssa(right, expr, state);
    let ssa_op = ir_op_to_ssa(op);
    if let Some(folded) = try_fold_binop(&l, &r, ssa_op) {
        return folded;
    }
    SsaValue::ArithBinOp {
        left: Box::new(l),
        op: ssa_op,
        right: Box::new(r),
    }
}

/// Constant-fold `int op int` when both sides are `Expr` literals.
fn try_fold_binop(l: &SsaValue, r: &SsaValue, op: ArithOp) -> Option<SsaValue> {
    let (SsaValue::Expr(ls), SsaValue::Expr(rs)) = (l, r) else {
        return None;
    };
    let lv = ls.parse::<i64>().ok()?;
    let rv = rs.parse::<i64>().ok()?;
    Some(SsaValue::Expr(fold_arith_op(lv, rv, op)?.to_string()))
}

fn unaryop_to_ssa(
    op: IrUnaryArithOp,
    operand: &ArithExpr,
    expr: &Expr,
    state: &VersionState,
) -> SsaValue {
    let inner = arith_to_ssa(operand, expr, state);
    if let Some(folded) = try_fold_unop(&inner, op) {
        return folded;
    }
    match op {
        // `-x` → `0 - x`
        IrUnaryArithOp::Neg => SsaValue::ArithBinOp {
            left: Box::new(SsaValue::Expr("0".to_string())),
            op: ArithOp::Sub,
            right: Box::new(inner),
        },
        IrUnaryArithOp::Pos => inner,
        // `~x` → `x ^ -1`
        IrUnaryArithOp::BitNot => SsaValue::ArithBinOp {
            left: Box::new(inner),
            op: ArithOp::BitXor,
            right: Box::new(SsaValue::Expr((-1i64).to_string())),
        },
        // `!x` → `x == 0`
        IrUnaryArithOp::Not => SsaValue::ArithBinOp {
            left: Box::new(inner),
            op: ArithOp::Eq,
            right: Box::new(SsaValue::Expr("0".to_string())),
        },
    }
}

/// Constant-fold a unary arith op when its operand is an `Expr` literal.
fn try_fold_unop(inner: &SsaValue, op: IrUnaryArithOp) -> Option<SsaValue> {
    let SsaValue::Expr(s) = inner else {
        return None;
    };
    let v = s.parse::<i64>().ok()?;
    Some(SsaValue::Expr(fold_unary_op(v, op)?.to_string()))
}

/// The unary counterpart of [`fold_arith_op`]: the *semantics* of `-x`, `+x`,
/// `!x` and `~x` on a known operand, shared with `validate::const_eval_arith`
/// so the two agree about what the folder proves. They did not: validate had
/// no `UnaryOp` arm at all, so `$(( 5 / (1 + -1) ))` reached the runtime while
/// `$(( 5 / (2 - 2) ))` was SB5077 — the same fault, reported at two different
/// times, decided by whether a minus sign appeared.
///
/// `Neg` is checked for the same reason the binary ops are: negating
/// `i64::MIN` overflows, and DD#25 defers an arithmetic fault to the runtime
/// trap rather than folding to a wrapped value.
pub(crate) fn fold_unary_op(v: i64, op: IrUnaryArithOp) -> Option<i64> {
    match op {
        IrUnaryArithOp::Neg => v.checked_neg(),
        IrUnaryArithOp::Pos => Some(v),
        IrUnaryArithOp::BitNot => Some(!v),
        IrUnaryArithOp::Not => Some((v == 0) as i64),
    }
}

fn comma_to_ssa(exprs: &[ArithExpr], expr: &Expr, state: &VersionState) -> SsaValue {
    assert!(
        exprs.len() >= 2,
        "arithmetic comma sequence requires at least two operands"
    );
    arith_to_ssa(&exprs[exprs.len() - 1], expr, state)
}

fn funccall_to_ssa(
    name: &str,
    args: &[ArithExpr],
    source: NodeSource,
    expr: &Expr,
    state: &VersionState,
) -> SsaValue {
    require_intrinsic_arity(name, args.len());
    if let Some(v) = try_arith_wait(name, args, expr, state) {
        return v;
    }
    if let Some(v) = try_arith_int_intrinsic(name, args, state) {
        return v;
    }
    if let Some(v) = resolve_nullary_sexpr(name, args, state) {
        return v;
    }
    let ssa_args: Vec<SsaValue> = args.iter().map(|a| arith_to_ssa(a, expr, state)).collect();
    // DD#100: the arith lexer owns `=`, so `$(( (f =a) ))` is SB4020 — an
    // arith-sexpr call can never carry a collection argument.
    SsaValue::IntFuncCall {
        name: name.to_string(),
        args: ssa_args,
        colls: vec![],
        source: Some(CallSource::Arithmetic(source)),
    }
}

/// DD#126: `(wait)` / `(wait p)` as an arith sexpr. Checked ahead of
/// [`try_arith_int_intrinsic`] because `wait`'s operand is an arithmetic
/// *value*: a bare `p` means the variable, whereas
/// `reconstruct_intrinsic_command` — which the name-taking intrinsics go
/// through — turns that same `ArithExpr::Var("p")` into the *literal* `p`,
/// which is right for `(len a)` and wrong here. `None` → not `wait`.
///
/// Arity is `check_arith_sexpr_arity`'s question, asked off the same
/// `value_intrinsic_arity` table, so this does not re-ask it.
fn try_arith_wait(
    name: &str,
    args: &[ArithExpr],
    expr: &Expr,
    state: &VersionState,
) -> Option<SsaValue> {
    if name != "wait" {
        return None;
    }
    Some(wait_value(
        args.iter().map(|a| arith_to_ssa(a, expr, state)).collect(),
    ))
}

/// DD#58/#75: an int-returning intrinsic with args (e.g. `len`) called as an
/// arith sexpr `(len a)` must EVALUATE the intrinsic — not flow through the
/// user-int-func path (`inline_int_func`), which finds no user body and returns
/// 0. Reconstruct a `Command` from the sexpr args and reuse the normal builder.
/// Only int-returning intrinsics are intercepted; a string intrinsic stays an
/// IntFuncCall (handled elsewhere). `None` → not this case.
fn try_arith_int_intrinsic(
    name: &str,
    args: &[ArithExpr],
    state: &VersionState,
) -> Option<SsaValue> {
    if !is_arith_int_intrinsic(name) {
        return None;
    }
    let cmd = reconstruct_intrinsic_command(name, args)?;
    try_native_intrinsic(name, &cmd, state)
}

/// The two nullary intrinsics that **read a compiler-managed SSA slot**:
/// `status` → `?` and `getcpid` → `!`. Both are *stateful* — the compiler
/// writes the slot (`?` at every statement boundary, a `return`, a `case`
/// no-match and an inlined int function; `!` when a list statement backgrounds
/// a job) and the intrinsic reads whatever is current. There is no way to
/// compute either from scratch, so the slot read **is** the lowering.
///
/// `getpid` is deliberately **not** here. It is stateless — a `getpid(2)` call
/// — so nothing ever defines a `$` slot for it to read. Mapping it to one was
/// a rename, not a lowering: it carried the intrinsic through SSA under a
/// magic-variable name that four codegen special-cases then had to intercept,
/// which is precisely the direction DD#111 forbids. It now flows as
/// `CmdSubst { argv: ["getpid"] }` like its stateless peers
/// (`getppid`/`random`/`argc`/`signum`/`epochseconds`/`epochuseconds`), and the intrinsic
/// tables lower it by name.
///
/// DD#111: variables are not magic in sash. These keyword forms are the real
/// thing and `$?`/`$!` are punctuation sugar the *parser* desugars into them,
/// so both spellings arrive here as the same node. This is the single table
/// both callers share — the word form via `resolve_single_cmdsubst` and the
/// arith sexpr (`$(( (status) ))`) via `resolve_nullary_sexpr`.
///
/// They used to reach the same slot by two unrelated routes: the sexpr through
/// this mapping, the word form through a *parser fold* that rewrote
/// `$(status)` back into `$?`. That is how `$$` came to be String-typed while
/// `$(getpid)` was Int — two spellings of one value that disagreed about its
/// type, the same fault `$!` had before `a875d58`.
pub(crate) fn stateful_intrinsic_slot(name: &str) -> Option<&'static str> {
    match name {
        "status" => Some("?"),
        "getcpid" => Some("!"),
        _ => None,
    }
}

/// Resolve a nullary sexpr atom `(name)`. Returns `None` for a known user
/// `-> int` function (the caller inlines it via `IntFuncCall`).
///
/// DD#58/Option C: a NULLARY int intrinsic — `(getpid)`, `(argc)`, … — must
/// EVALUATE (it was silently 0 via the empty-int-func path); an int producer
/// works in both `$(f)` capture and the `$(( (f) ))` sexpr, and intrinsics
/// must not differ from `len`/user int fns. `status`/`getcpid` are *stateful*
/// and reuse the `?`/`!` slots the compiler writes (native + c lower them
/// directly); every stateless one — `getpid` included — reuses the word-form
/// `CmdSubst` node and codegen computes the i64 (native direct via
/// `int_intrinsic_i64`, C via `int_intrinsic_i64_c`).
///
/// **A stateless intrinsic missing from that list no longer falls through.**
/// It used to: the variable branch below read an unset slot and yielded a
/// silent 0, which is what `getcpid` did invisibly for as long as it was
/// excluded, because `validate` exempts every intrinsic name from the SB5031
/// typo check. The guard below turns that into an ICE at compile time.
///
/// The guard is worth its line because it asks a *different* question from
/// the gates upstream, on different data. `type_check` rejects the `Str` and
/// `Statement` denotations and SB4045 rejects a nullary `(len)`/`(strlen)`;
/// neither looks at this function's name list, so neither can notice an
/// `Int`-denoting intrinsic that was added to `resolve`'s table and never
/// given a lowering here. That is precisely the `getcpid` regression, and
/// it is the one this arm catches.
fn resolve_nullary_sexpr(name: &str, args: &[ArithExpr], state: &VersionState) -> Option<SsaValue> {
    // "Nullary" is this function's own question, so it asks it rather than
    // leaving the caller to guard the call.
    if !args.is_empty() {
        return None;
    }
    if let Some(var) = stateful_intrinsic_slot(name) {
        return Some(SsaValue::Var(state.lookup(var)));
    }
    match name {
        "getpid" | "getppid" | "argc" | "random" | "signum" | "epochseconds" | "epochuseconds"
        | "waitstatus" => Some(SsaValue::CmdSubst {
            argv: vec![SsaValue::Literal(name.to_string())],
            suppressed: false,
            capture_source: None,
        }),
        _ if crate::resolve::arith_denotation(name).is_some() => unreachable!(
            "nullary sexpr `({name})` names a compiler intrinsic with no arith \
             lowering. A non-`Int` denotation is rejected by type_check and a \
             nullary `(len)`/`(strlen)` by SB4045, so `{name}` must be a new \
             `ArithDenotation::Int` entry in `resolve` that was never given an \
             arm here — the silent-0 regression `getcpid` once was."
        ),
        // `(x)` on a plain variable is arithmetic GROUPING, not a call: the
        // arith parser emits `FuncCall` for every `(name)` and defers the
        // decision here (DD#58). A nullary name that is neither an intrinsic
        // nor a known function is a variable reference — return its value.
        // (Was silently 0 via the empty-int-func path: `$(( (x) ))` → 0.)
        _ if !state.known_functions.contains(name) => Some(SsaValue::Var(state.lookup(name))),
        // A known user `-> int` function → None: the caller emits IntFuncCall.
        _ => None,
    }
}

/// Int-returning intrinsics that evaluate as an arith sexpr operand. `len`
/// (element/entry count) and `strlen` (byte length) are the ones in
/// `try_native_intrinsic`; the string intrinsics (join/keys/toupper/…) are
/// not int and are excluded.
pub(crate) fn is_arith_int_intrinsic(name: &str) -> bool {
    name == "len" || name == "strlen"
}

/// Does the sexpr `(name args…)` lower each argument as an arithmetic
/// *value* — an int operand of the expression it sits in? [`funccall_to_ssa`]
/// is the authority this answers for: `wait` ([`try_arith_wait`]) and a user
/// function (the closing `IntFuncCall`) run every argument through
/// `arith_to_ssa`, so `(g s)` converts `s` exactly as `s + 0` would.
///
/// No other compiler name does. `len`/`strlen` rebuild theirs as a command
/// operand ([`try_arith_int_intrinsic`]), and every remaining intrinsic is
/// rejected with arguments before lowering: a `Str`/`Statement` denotation by
/// type_check, an argument to a nullary `Int` one by SB4045. An unknown name
/// answers `true` and is rejected by validate's unknown-callee check, which
/// is the right answer if that rule ever relaxed — it would become a user
/// function. A new `Int` intrinsic that takes a value argument must be added
/// here alongside its `funccall_to_ssa` arm, or its operands go unchecked.
pub(crate) fn sexpr_args_are_int_operands(name: &str) -> bool {
    name == "wait" || !crate::resolve::is_intrinsic(name)
}

/// One arith sexpr operand as the `ExprKind` the intrinsic builder expects.
/// `None` for a shape that cannot be rebuilt — `validate::check_arith_sexpr_arity`
/// (SB4045) rejects those, so this never silently yields a wrong answer.
///
/// The operand of `len` or `strlen` is one word (DD#58 rule 9), so a
/// parenthesized one is refused rather than unwrapped: `(strlen ($s))` once
/// measured `$s`.
///
/// `validate` consumes this directly rather than keeping its own copy of the
/// shape table: `arith_intrinsic_operand_ok` asks which shapes rebuild at all,
/// and `sexpr_arg_is_literal_operand` asks which of them rebuild to a
/// *literal* — the question DD#102 made load-bearing, because a literal
/// operand is not a variable read.
pub(crate) fn intrinsic_operand_kind(a: &ArithExpr) -> Option<ExprKind> {
    Some(match a {
        ArithExpr {
            kind: ArithExprKind::Var(n),
            ..
        } => ExprKind::Literal(n.clone()),
        ArithExpr {
            kind: ArithExprKind::DollarVar(n),
            ..
        } => ExprKind::SimpleExpansion(n.clone()),
        ArithExpr {
            kind: ArithExprKind::Literal(n),
            ..
        } => ExprKind::Literal(n.to_string()),
        // `${a[i]}` / `${m[k]}` — a normal-expansion rvalue imported into
        // arithmetic. `expr_to_value` already lowers the inner `Expr`, so
        // hand it over whole rather than rebuilding it.
        ArithExpr {
            kind: ArithExprKind::Expansion(inner),
            ..
        } => inner.kind.clone(),
        _ => return None,
    })
}

/// Rebuild a `Command` for an int intrinsic from its arith sexpr args, so the
/// normal intrinsic builder can consume it. Only simple name/number operands
/// are supported (`len a`, `len $a`); a complex operand returns `None` (the
/// caller falls back to the IntFuncCall path).
///
/// `Var` and `DollarVar` rebuild to *different* expressions. Both spellings
/// name the same variable to `len`, so collapsing them to one `Literal` was
/// lossless while every int intrinsic resolved a name — but DD#102 gave
/// `strlen` a value operand, where `s` is a one-character string and `$s` is
/// the variable's contents. Flattening made `$(( (strlen $s) ))` measure the
/// name.
pub(crate) fn reconstruct_intrinsic_command(name: &str, args: &[ArithExpr]) -> Option<Command> {
    let mut cmd_args = Vec::with_capacity(args.len());
    for a in args {
        cmd_args.push(Expr {
            kind: intrinsic_operand_kind(a)?,
            span: Span::new(0, 0),
            source: a.source,
        });
    }
    Some(Command {
        source_name: None,
        best_effort: false,
        name: Expr::new(ExprKind::Literal(name.to_string()), Span::new(0, 0)),
        args: cmd_args,
    })
}

/// Convert IR arithmetic op to SSA arithmetic op.
pub(crate) fn ir_op_to_ssa(op: IrArithOp) -> ArithOp {
    match op {
        IrArithOp::Add => ArithOp::Add,
        IrArithOp::Sub => ArithOp::Sub,
        IrArithOp::Mul => ArithOp::Mul,
        IrArithOp::Div => ArithOp::Div,
        IrArithOp::Mod => ArithOp::Mod,
        IrArithOp::Pow => ArithOp::Pow,
        IrArithOp::Eq => ArithOp::Eq,
        IrArithOp::Ne => ArithOp::Ne,
        IrArithOp::Lt => ArithOp::Lt,
        IrArithOp::Le => ArithOp::Le,
        IrArithOp::Gt => ArithOp::Gt,
        IrArithOp::Ge => ArithOp::Ge,
        IrArithOp::And => ArithOp::And,
        IrArithOp::Or => ArithOp::Or,
        IrArithOp::Shl => ArithOp::Shl,
        IrArithOp::Shr => ArithOp::Shr,
        IrArithOp::BitAnd => ArithOp::BitAnd,
        IrArithOp::BitOr => ArithOp::BitOr,
        IrArithOp::BitXor => ArithOp::BitXor,
    }
}

/// Constant-fold `int op int`. Returns `None` when the result is not a
/// safe compile-time constant — a +,-,* overflow, or an out-of-range
/// shift/pow — so the caller falls back to a runtime `ArithBinOp`, where
/// the DD#25 overflow trap (for +,-,*) applies. This keeps a
/// compile-time-known overflow from silently wrapping
/// (bug-runtime-arith-overflow-wraps) without introducing a new
/// compile-time error.
pub(crate) fn fold_arith_op(l: i64, r: i64, op: ArithOp) -> Option<i64> {
    match op {
        ArithOp::Add => l.checked_add(r),
        ArithOp::Sub => l.checked_sub(r),
        ArithOp::Mul => l.checked_mul(r),
        // DD#25: folding DEFERS a compile-time-known arithmetic fault to the
        // runtime rather than substituting a value. Returning Some(0) for a
        // zero divisor broke that — `$(( 1 / 0 ))` was silently 0 while
        // `int z=0; $(( 1 / z ))` reached the runtime and reported "division
        // by 0". Same fault, same value, but the literal spelling lost the
        // diagnostic. `checked_div`/`checked_rem` already answer `None` for a
        // zero divisor (and for the `i64::MIN / -1` overflow), so an explicit
        // `r == 0` arm only restated the callee's contract.
        ArithOp::Div => l.checked_div(r),
        ArithOp::Mod => l.checked_rem(r),
        ArithOp::Eq => Some((l == r) as i64),
        ArithOp::Ne => Some((l != r) as i64),
        ArithOp::Lt => Some((l < r) as i64),
        ArithOp::Le => Some((l <= r) as i64),
        ArithOp::Gt => Some((l > r) as i64),
        ArithOp::Ge => Some((l >= r) as i64),
        ArithOp::And => Some(((l != 0) && (r != 0)) as i64),
        ArithOp::Or => Some(((l != 0) || (r != 0)) as i64),
        // Unbounded non-negative count (DG 2026-09-20), matching `emit_shift`
        // in both backends. A count >= 64 shifts every bit out: `<<` is 0,
        // `>>` saturates to the sign fill (`l >> 63`). A NEGATIVE count
        // declines to fold and defers to the runtime trap, exactly as a
        // proven overflow does — the folder never produces a value the
        // running program would have refused to produce.
        ArithOp::Shl => (r >= 0).then(|| if r >= 64 { 0 } else { l << r }),
        ArithOp::Shr => (r >= 0).then(|| if r >= 64 { l >> 63 } else { l >> r }),
        ArithOp::BitAnd => Some(l & r),
        ArithOp::BitOr => Some(l | r),
        ArithOp::BitXor => Some(l ^ r),
        ArithOp::Pow => u32::try_from(r).ok().and_then(|e| l.checked_pow(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::Span;

    fn lit(s: &str) -> Expr {
        Expr::new(ExprKind::Literal(s.to_string()), Span::new(1, 1))
    }

    fn state() -> VersionState {
        VersionState::with_types(std::collections::HashMap::new())
    }

    /// A `panic!`/`unreachable!` with a literal message carries a
    /// `&'static str` payload; one with format arguments carries a `String`.
    fn ice_text(err: &Box<dyn std::any::Any + Send>) -> String {
        if let Some(s) = err.downcast_ref::<&'static str>() {
            return (*s).to_string();
        }
        err.downcast_ref::<String>()
            .cloned()
            .expect("ICE payload is a string")
    }

    // A splat operand is SB5062 before transform (measured 2026-10-06:
    // `len @a`, `join @a ,`, `len @args`, `len @{a:-}`, `len @{a:~}` and
    // `"$(len @a)"` all raise it, at the one site that raises it). Both
    // handlers used to carry an arm for it; there is deliberately none now,
    // so there is nothing here to assert. See `collection_operand_name`.

    /// `$(join a "$sep")`. SB5074 rejects a non-literal separator; the
    /// predecessor of this guard fell back to the argument's *source text*
    /// and silently joined with the five characters `"$sep"`.
    #[test]
    fn join_non_literal_separator_is_a_loud_ice() {
        let c = Command {
            source_name: None,
            best_effort: false,
            name: lit("join"),
            args: vec![
                lit("a"),
                Expr::new(
                    ExprKind::SimpleExpansion("sep".to_string()),
                    Span::new(1, 1),
                ),
            ],
        };
        let st = state();
        let caught =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| join_intrinsic(&c, &st)));
        let err = caught.expect_err("a non-literal separator reaching join_intrinsic must ICE");
        let msg = ice_text(&err);
        assert!(
            msg.contains("flag_join_separator"),
            "the ICE must name the validation rule that guarantees it: {msg}"
        );
    }

    /// `$(join)`. SB5040 rejects a 0-arg (and >2-arg) join.
    #[test]
    fn join_wrong_arity_is_a_loud_ice() {
        for count in [0, 3] {
            let c = Command {
                source_name: None,
                best_effort: false,
                name: lit("join"),
                args: vec![lit("a"); count],
            };
            let st = state();
            let caught =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| join_intrinsic(&c, &st)));
            let err = caught.expect_err("a malformed join reaching its builder must ICE");
            let msg = ice_text(&err);
            assert!(
                msg.contains("check_join_arity"),
                "the ICE must name the validation rule that guarantees it: {msg}"
            );
        }
    }

    #[test]
    fn malformed_capture_intrinsic_counts_cannot_become_values_or_externals() {
        for name in [
            "status",
            "getpid",
            "getppid",
            "getcwd",
            "epochseconds",
            "epochuseconds",
            "argc",
            "signum",
            "random",
            "waitstatus",
            "getcpid",
            "wait",
            "len",
            "strlen",
            "keys",
            "toupper",
            "tolower",
            "basename",
            "dirname",
            "getenv",
            "match",
            "sub",
            "gsub",
        ] {
            let arity = value_intrinsic_arity(name).unwrap();
            for count in [0, 4].into_iter().filter(|count| !arity.contains(count)) {
                let c = Command {
                    source_name: None,
                    best_effort: false,
                    name: lit(name),
                    args: vec![lit("a"); count],
                };
                let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    resolve_single_cmdsubst(name, &c, &state(), None)
                }));
                let msg = ice_text(&caught.expect_err("malformed intrinsic count must ICE"));
                assert!(
                    msg.contains(name) && msg.contains("argument count"),
                    "{msg}"
                );
            }
        }
    }

    #[test]
    fn malformed_arithmetic_intrinsic_counts_cannot_skip_the_shared_guard() {
        for name in ["wait", "len", "strlen", "status", "getpid"] {
            let args = vec![ArithExpr::generated(ArithExprKind::Literal(1)); 2];
            let host = lit("host");
            let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                funccall_to_ssa(name, &args, host.source, &host, &state())
            }));
            let msg = ice_text(&caught.expect_err("malformed arithmetic intrinsic count must ICE"));
            assert!(
                msg.contains(name) && msg.contains("argument count"),
                "{msg}"
            );
        }
    }

    #[test]
    fn a_nonliteral_capture_head_cannot_become_a_dynamic_argv() {
        let c = Command {
            source_name: None,
            best_effort: false,
            name: Expr::new(
                ExprKind::SimpleExpansion("tool".to_string()),
                Span::new(1, 1),
            ),
            args: vec![],
        };
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            build_argv(&c, &state());
        }));
        let msg = ice_text(&caught.expect_err("a dynamic head cannot leave transform"));
        assert!(msg.contains("literal command head"), "{msg}");
    }

    #[test]
    fn malformed_numeric_defaults_cannot_survive_canonicalization() {
        for default in [
            SsaValue::Literal("word".to_string()),
            SsaValue::Expr("1".to_string()),
        ] {
            let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                canonicalize_numeric_default(SsaValue::DefaultValue {
                    source: Box::new(SsaValue::Literal("2".to_string())),
                    default: Box::new(default),
                    is_integer: false,
                })
            }));
            let msg = ice_text(&caught.expect_err("malformed numeric default must ICE"));
            assert!(msg.contains("numeric default"), "{msg}");
        }
    }

    #[test]
    fn an_arithmetic_comma_sequence_requires_multiple_operands() {
        for count in [0, 1] {
            let operands = vec![ArithExpr::generated(ArithExprKind::Literal(1)); count];
            let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                comma_to_ssa(&operands, &lit("host"), &state())
            }));
            let msg = ice_text(&caught.expect_err("a malformed comma sequence must ICE"));
            assert!(msg.contains("at least two"), "{msg}");
        }
    }

    /// A nullary sexpr `(name)` naming a compiler intrinsic that
    /// `resolve_nullary_sexpr` has no arm for. Unreachable from source —
    /// `type_check` rejects every `Str`/`Statement` denotation and SB4045
    /// rejects a nullary `(len)`/`(strlen)` — so the arm exists to catch a
    /// *regression*: an `ArithDenotation::Int` entry added to `resolve`'s
    /// table and never given a lowering here. That is `getcpid`'s historical
    /// silent 0, and it is invisible without this guard, because the name
    /// falls through to the variable branch and reads an unset slot.
    ///
    /// Both shapes are asserted. `len` is the regression as it would arrive
    /// from an `Int` entry; `getcwd` from a `Str` one that lost its gate.
    #[test]
    fn a_lowering_less_intrinsic_in_a_nullary_sexpr_is_a_loud_ice() {
        for name in ["len", "getcwd"] {
            let st = state();
            let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                resolve_nullary_sexpr(name, &[], &st)
            }));
            let err = caught.expect_err("an intrinsic with no arith lowering must ICE");
            let msg = ice_text(&err);
            assert!(
                msg.contains(name) && msg.contains("getcpid"),
                "the ICE must name the intrinsic and the regression it guards: {msg}"
            );
        }
    }
    /// No capture of a builtin DD#139 refuses, nor of `mapfile`, `exec`,
    /// `keys` or `argv`, reaches the transform, and neither answer
    /// `is_output_builtin` could give is safe: `true` runs the builtin in the
    /// surrounding body, `false` execs its bare name. The ICE is the claim.
    #[test]
    fn a_refused_builtin_capture_cannot_reach_the_transform() {
        let refused = [
            BuiltinCmd::Cd,
            BuiltinCmd::Return,
            BuiltinCmd::Read,
            BuiltinCmd::Keys,
            BuiltinCmd::Argv,
            BuiltinCmd::Exec,
            BuiltinCmd::Mapfile,
        ];
        for kind in refused {
            let err = std::panic::catch_unwind(|| is_output_builtin(kind))
                .expect_err("a refused builtin must ICE");
            let msg = ice_text(&err);
            assert!(
                msg.contains(&format!("{kind:?}")) && msg.contains("neither answer is safe"),
                "the ICE must name the builtin and the consequence: {msg}"
            );
        }
        let err = std::panic::catch_unwind(|| is_output_builtin(BuiltinCmd::LetExit))
            .expect_err("an internal opcode must ICE");
        assert!(ice_text(&err).contains("compiler-internal opcode"));
    }

    /// `$( … )` lowering must only ever meet a `CommandSubstitution`.
    /// `expr_to_value`'s fall-through admits exactly two `ExprKind`s —
    /// `CommandSubstitution` and `Test`, every other variant having its own
    /// arm — and `Test` is built only by `parse_test_command`/`parse_attest`,
    /// both of which yield a statement.
    ///
    /// The ICE is the claim. The arm it replaced answered silently, carrying
    /// the source text `"[[ ... ]]"` into a value position as an opaque
    /// `SsaValue::Expr`; whoever makes `[[ … ]]` an expression has to write
    /// this lowering knowingly rather than inherit a placeholder.
    #[test]
    #[should_panic(expected = "became an expression without this lowering")]
    fn a_test_cannot_reach_the_capture_producer_lowering() {
        capture_producer_value(&Expr::new(
            ExprKind::Test(TestExpr::generated(TestExprKind::Unary {
                op: "-n".to_string(),
                operand: Box::new(lit("t")),
            })),
            Span::new(1, 1),
        ));
    }

    /// Bug #3 fork A: a mutation in a *value* context is rejected before
    /// lowering (SB4020, or SB5007 in a condition), so the value path never
    /// meets one. The half-wired path this replaced silently dropped the
    /// store — the assignment simply did not happen.
    #[test]
    fn an_arith_mutation_cannot_reach_the_value_path() {
        let cases = [
            ArithExpr::generated(ArithExprKind::PreIncDec {
                var: "x".to_string(),
                inc: true,
            }),
            ArithExpr::generated(ArithExprKind::PostIncDec {
                var: "x".to_string(),
                inc: true,
            }),
            ArithExpr::generated(ArithExprKind::Assign {
                var: "x".to_string(),
                value: Box::new(ArithExpr::generated(ArithExprKind::Literal(1))),
            }),
            ArithExpr::generated(ArithExprKind::CompoundAssign {
                var: "x".to_string(),
                op: crate::ir::IrArithOp::Add,
                value: Box::new(ArithExpr::generated(ArithExprKind::Literal(1))),
            }),
            ArithExpr::generated(ArithExprKind::SubscriptAssign {
                name: "a".to_string(),
                index: Box::new(ArithExpr::generated(ArithExprKind::Literal(0))),
                op: None,
                value: Box::new(ArithExpr::generated(ArithExprKind::Literal(1))),
            }),
        ];
        let st = state();
        for a in &cases {
            let host = Expr::new(ExprKind::Arithmetic(Box::new(a.clone())), Span::new(1, 1));
            let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                arith_to_ssa(a, &host, &st)
            }));
            let err = caught.expect_err("a mutation reaching the value path must ICE");
            let msg = ice_text(&err);
            assert!(
                msg.contains("SB4020") || msg.contains("prefix ++/--"),
                "the ICE must name what guarantees it: {msg}"
            );
        }
    }
}
