//! DD#139: a `$( … )` capture is a string assignment from one producer.
//!
//! [`check`] refuses every other shape with one located diagnostic naming its
//! repair (SB5113). [`convert`] then gives each capture the one-producer
//! carrier, [`Capture::Producer`], so no later pass can hold a refused shape.

use std::collections::HashSet;

use crate::diagnostic::Diagnostic;
use crate::ir::{
    is_plain_identifier, walk_own_exprs, walk_stmt_tree, Capture, Command, Expr, ExprKind,
    GroupOrigin, ListOp, Producer, Program, Span, Statement, StmtKind,
};
use crate::ssa::{BuiltinCmd, CaptureRole};

/// SB5113 for every capture that holds anything but one producer.
pub(crate) fn check(program: &Program) -> Vec<Diagnostic> {
    let functions = function_names(program);
    let mut diags = Vec::new();
    for body in program.bodies() {
        walk_stmt_tree(body, &mut |stmt| {
            walk_own_exprs(stmt, &mut |expr| {
                diags.extend(capture_refusal(expr, &functions))
            });
        });
    }
    diags
}

/// SB5113 for `expr`, if it is a capture [`refusal`] refuses.
fn capture_refusal(expr: &Expr, functions: &HashSet<String>) -> Option<Diagnostic> {
    let ExprKind::CommandSubstitution(capture) = &expr.kind else {
        return None;
    };
    let refusal = refusal(capture.statements(), Some(functions))?;
    Some(Diagnostic::error_span(
        refusal.at.unwrap_or(expr.span),
        "SB5113",
        refusal.message,
    ))
}

/// Give every capture the one-producer carrier. Runs once, after [`check`]
/// has passed, on a program fresh from the parser.
pub(crate) fn convert(program: &mut Program) {
    for body in program.bodies_mut() {
        convert_statements(body);
    }
}

fn convert_statements(stmts: &mut [Statement]) {
    for stmt in stmts {
        convert_statement(stmt);
    }
}

/// One statement's captures, then the statements of its structural bodies.
fn convert_statement(stmt: &mut Statement) {
    for capture in stmt.captures_mut() {
        convert_capture(capture);
    }
    for body in stmt.structural_bodies_mut() {
        convert_statements(body);
    }
}

/// One capture, after every capture its statements hold.
fn convert_capture(capture: &mut Capture) {
    convert_statements(capture.statements_mut());
    let Capture::Parsed(body) = capture else {
        unreachable!("a capture is converted once, through the statement that owns it");
    };
    let mut statement = match <[Statement; 1]>::try_from(std::mem::take(&mut body.kind)) {
        Ok([statement]) => statement,
        Err(statements) => unreachable!(
            "SB5113 refuses a capture of {} statements before conversion",
            statements.len()
        ),
    };
    *capture = Capture::Producer(match take_isolation(&mut statement) {
        Some(exec) => Producer::isolated(statement, exec),
        None => Producer::new(statement),
    });
}

/// DD#139 rule 6: rewrite `exec f …`, beneath the producer's marks and
/// redirect, to the ordinary call `f …`, and return the `exec` word. Rule 7
/// has already refused an `exec` whose operand names no function. One whose
/// operand is not a name is left as written, for [`assert_producer`] to
/// refuse the `exec` head.
fn take_isolation(statement: &mut Statement) -> Option<Expr> {
    let c = statement.producer_command_mut()?;
    let ExprKind::Literal(name) = &c.name.kind else {
        return None;
    };
    if BuiltinCmd::from_name(name) != BuiltinCmd::Exec
        || !matches!(
            c.args.first(),
            Some(Expr {
                kind: ExprKind::Literal(_),
                ..
            })
        )
    {
        return None;
    }
    let call = c.args.remove(0);
    Some(std::mem::replace(&mut c.name, call))
}

/// [`convert`]'s step for one capture the parser's constructor built, for a
/// unit test that pins that constructor against a later pass's recogniser.
#[cfg(test)]
pub(crate) fn converted(mut expr: crate::ir::Expr) -> crate::ir::Expr {
    let ExprKind::CommandSubstitution(capture) = &mut expr.kind else {
        panic!("not a capture: {expr:?}");
    };
    convert_capture(capture);
    expr
}

/// [`crate::parse::parse`], then [`check`] and [`convert`], for a unit test
/// that drives a later pass directly: the program the driver hands that pass.
/// Panics on a capture SB5113 refuses.
#[cfg(test)]
pub(crate) fn parse_converted(source: &str) -> Result<(Program, Vec<Diagnostic>), Vec<Diagnostic>> {
    let (mut program, diagnostics) = crate::parse::parse(source)?;
    let refusals = check(&program);
    assert!(
        refusals.is_empty(),
        "SB5113 refuses a test capture: {refusals:?}"
    );
    convert(&mut program);
    Ok((program, diagnostics))
}

/// Every capture in `stmt`'s tree, as its own source and its producer's, for
/// a unit test that asks where each one resolved.
#[cfg(test)]
pub(crate) fn capture_sources(
    stmt: &Statement,
) -> Vec<(crate::ir::NodeSource, crate::ir::NodeSource)> {
    let mut sources = Vec::new();
    crate::ir::walk_all_exprs(stmt, &mut |expr| {
        if let ExprKind::CommandSubstitution(capture) = &expr.kind {
            sources.push((expr.source, capture.producer().statement().source));
        }
    });
    sources
}

/// ICE unless `stmt` is a producer [`check`] allows. [`Producer::new`] calls
/// it, so a producer built after the check, by a desugar, is held to it too.
///
/// [`convert`] rewrites `exec f …` to the call it isolates
/// ([`Producer::isolated`]), so no producer has an `exec` head: it refuses
/// every one.
pub(crate) fn assert_producer(stmt: &Statement) {
    if let Some(refusal) = producer_refusal(stmt, None) {
        panic!(
            "a capture carrier holds a shape SB5113 refuses: {}",
            refusal.message
        );
    }
}

/// Every function the program defines, wherever it is defined, for rule 7's
/// test of `$(exec NAME)`. A misplaced definition still names a function; its
/// own rule reports the placement.
fn function_names(program: &Program) -> HashSet<String> {
    let mut functions = HashSet::new();
    for body in program.bodies() {
        walk_stmt_tree(body, &mut |stmt| {
            if let StmtKind::Function(f) = &stmt.kind {
                functions.insert(f.name.clone());
            }
        });
    }
    functions
}

/// Why a capture is refused, and where.
struct Refusal {
    /// The refused statement, or `None` for the capture itself.
    at: Option<Span>,
    message: String,
}

impl Refusal {
    fn capture(message: String) -> Self {
        Self { at: None, message }
    }

    fn at(stmt: &Statement, message: String) -> Self {
        Self {
            at: Some(stmt.span),
            message,
        }
    }
}

/// DD#139 rules 1-3 and rule 7's `exec` head: what is wrong with a capture
/// holding `stmts`, if anything. `functions` is `None` for
/// [`assert_producer`], after [`convert`] has rewritten every `exec` head
/// away, so an `exec` head is refused outright.
fn refusal(stmts: &[Statement], functions: Option<&HashSet<String>>) -> Option<Refusal> {
    match stmts {
        [] => Some(Refusal::capture(
            "an empty capture produces no value — write `\"\"`".to_string(),
        )),
        [stmt] => producer_refusal(stmt, functions),
        [_, _, ..] => Some(Refusal::capture(hoist("a statement list"))),
    }
}

/// The one statement a capture holds, or one stage of its pipeline. A `-` or
/// `!` and attached redirects keep their meanings (rule 1), so the statement
/// beneath them is the one judged.
///
/// **Total over `StmtKind` on purpose — do not add a wildcard.** A new
/// statement form must say whether it is a producer.
fn producer_refusal(stmt: &Statement, functions: Option<&HashSet<String>>) -> Option<Refusal> {
    let stmt = stmt.stage_body();
    let what = match &stmt.kind {
        // A one-stage pipeline is a `!` prefix (DD#70). A refused stage that
        // reaches this pass is a last-stage reader or loop: SB4022 refuses
        // every other in-process stage at parse time.
        StmtKind::Pipeline(p) => {
            return p
                .commands
                .iter()
                .find_map(|stage| producer_refusal(stage, functions))
        }
        StmtKind::Command(c) => return command_refusal(stmt, c, functions),
        StmtKind::ArithTest(_) => return Some(Refusal::at(stmt, statement_builtin("(( ))"))),
        StmtKind::Group(g) => match g.origin {
            GroupOrigin::ArithComma => return Some(Refusal::at(stmt, statement_builtin("(( ))"))),
            GroupOrigin::Braced => {
                unreachable!("SB4082 refuses every source `{{ … }}` group at parse")
            }
        },
        StmtKind::ReturnProducer(_) => return Some(Refusal::at(stmt, statement_builtin("return"))),
        StmtKind::Assignment(_) => "an assignment",
        StmtKind::Declaration(_) => "a declaration",
        StmtKind::List(l) => match l.op {
            ListOp::And => "a `&&` list",
            ListOp::Or => "a `||` list",
            ListOp::Background => "a background job",
        },
        StmtKind::If(_) => crate::ir::IF_NOUN,
        StmtKind::While(_) | StmtKind::For(_) | StmtKind::CFor(_) => "a loop",
        StmtKind::Case(_) => "a `[[ … { … } ]]` dispatch",
        StmtKind::Function(_) => "a function definition",
        // `stage_body` returns only from beneath these.
        StmtKind::Suppressed(_) | StmtKind::Negated(_) | StmtKind::Redirected(_) => {
            unreachable!("`Statement::stage_body` peels `-`, `!` and redirects")
        }
    };
    Some(Refusal::at(stmt, hoist(what)))
}

/// Rule 3's builtin table, through [`BuiltinCmd::capture_role`].
fn command_refusal(
    stmt: &Statement,
    c: &Command,
    functions: Option<&HashSet<String>>,
) -> Option<Refusal> {
    // A dynamic head names no builtin; its own rules judge it.
    let ExprKind::Literal(name) = &c.name.kind else {
        return None;
    };
    match BuiltinCmd::from_name(name).capture_role() {
        CaptureRole::Producer | CaptureRole::Retired => None,
        CaptureRole::Statement => {
            let label = if name == "[[" { "[[ ]]" } else { name };
            Some(Refusal::at(stmt, statement_builtin(label)))
        }
        CaptureRole::Argv => argv_refusal(stmt, c),
        CaptureRole::Exec => exec_refusal(stmt, c, functions),
    }
}

/// DD#60's fills, `argv a` and `argv N a`. The value forms `$(argv)` and
/// `$(argv N)` are producers; any other one-operand spelling is SB5063's to
/// report, and three or more operands SB4045's.
fn argv_refusal(stmt: &Statement, c: &Command) -> Option<Refusal> {
    let fill = match c.args.as_slice() {
        [target] => matches!(&target.kind, ExprKind::Literal(name) if is_plain_identifier(name)),
        [_, _] => true,
        _ => false,
    };
    fill.then(|| {
        Refusal::at(
            stmt,
            "`argv` with a target produces no captured value; run it as a statement".to_string(),
        )
    })
}

/// Rule 7: a capture headed by `exec` isolates a user-function call
/// (rule 6), so its operand must name a function.
fn exec_refusal(
    stmt: &Statement,
    c: &Command,
    functions: Option<&HashSet<String>>,
) -> Option<Refusal> {
    let Some(operand) = c.args.first() else {
        return Some(Refusal::at(stmt, statement_builtin("exec")));
    };
    // `assert_producer` passes no function set: by then `convert` has
    // rewritten every `exec` head away.
    let Some(functions) = functions else {
        return Some(Refusal::at(
            stmt,
            "an `exec` head survived its rewrite to an isolated call".to_string(),
        ));
    };
    let message = match &operand.kind {
        ExprKind::Literal(name) if functions.contains(name) => return None,
        ExprKind::Literal(name) => format!(
            "`$(exec …)` isolates a user-function call; `{name}` is not a function — \
             capture the command directly"
        ),
        _ => "`$(exec …)` isolates a user-function call, so its operand must be a function's \
              name — capture the command directly"
            .to_string(),
    };
    Some(Refusal::at(stmt, message))
}

/// Rule 2's repair, for a compound or several statements.
fn hoist(what: &str) -> String {
    format!(
        "a capture holds one producer, not {what} — move this into a function; capture `$(f)` \
         to share its effects or `$(exec f)` to isolate them"
    )
}

/// Rule 3's repair, for a lone refused builtin.
fn statement_builtin(name: &str) -> String {
    format!("`{name}` produces no captured value; run it as a statement")
}

#[cfg(test)]
mod invariant_tests {
    use super::*;

    fn parsed(src: &str) -> Program {
        crate::parse::parse(src)
            .unwrap_or_else(|d| panic!("{src}: {d:?}"))
            .0
    }

    /// The carrier's own guard: a refused shape built after the check, by a
    /// desugar, cannot become a producer.
    #[test]
    #[should_panic(
        expected = "a capture carrier holds a shape SB5113 refuses: a capture holds \
                               one producer, not an assignment"
    )]
    fn producer_refuses_an_assignment() {
        let mut program = parsed("x=1");
        Producer::new(program.statements.kind.remove(0));
    }

    /// The first capture in `program`'s main list, in walk order.
    fn first_capture(program: &Program) -> &Capture {
        let mut found = None;
        for stmt in &program.statements.kind {
            crate::ir::walk_all_exprs(stmt, &mut |expr| {
                if let (None, ExprKind::CommandSubstitution(capture)) = (&found, &expr.kind) {
                    found = Some(capture);
                }
            });
        }
        found.expect("a capture")
    }

    /// Rule 6's rewrite, beneath each mark and redirect a producer keeps:
    /// every pass sees the call `f a`, and `written` restores exactly the
    /// statement parsed, `exec` and `f` with their own sources.
    #[test]
    fn isolation_rewrites_to_the_call_and_back() {
        for producer in [
            "exec f a",
            "- exec f a",
            "! exec f a",
            "exec f a 2>/dev/null",
        ] {
            let program = parsed(&format!("fn f {{ echo hi; }}\nx=$({producer})"));
            assert!(check(&program).is_empty(), "{producer}");
            let [before] = first_capture(&program).statements() else {
                panic!("{producer}: one statement");
            };
            let mut converted = program.clone();
            convert(&mut converted);
            let after = first_capture(&converted).producer();
            let call = after.isolated_call().expect("an isolated call");
            assert!(
                matches!(&call.name.kind, ExprKind::Literal(n) if n == "f")
                    && matches!(call.args.as_slice(), [Expr { kind: ExprKind::Literal(a), .. }] if a == "a"),
                "{producer}: {call:?}"
            );
            assert_eq!(&after.written(), before, "{producer}");
        }
    }

    /// An `exec` whose operand is not a name is left to the carrier, which
    /// refuses the head (SB5113 rule 7 refuses it first in a real program).
    #[test]
    #[should_panic(
        expected = "a capture carrier holds a shape SB5113 refuses: an `exec` head \
                               survived its rewrite to an isolated call"
    )]
    fn producer_refuses_a_surviving_exec_head() {
        convert(&mut parsed("x=$(exec \"$g\")"));
    }

    #[test]
    #[should_panic(expected = "a capture is converted once")]
    fn convert_runs_once() {
        let mut program = parsed("x=$(echo a)");
        convert(&mut program);
        convert(&mut program);
    }

    #[test]
    #[should_panic(expected = "`from_name` never yields a compiler-internal opcode")]
    fn internal_opcodes_have_no_capture_role() {
        BuiltinCmd::LetExit.capture_role();
    }

    /// SB4082 refuses a source group wherever it stands, before this pass, so
    /// only a parser that stopped doing so could hand one over as a producer.
    #[test]
    #[should_panic(expected = "SB4082 refuses every source `{ … }` group at parse")]
    fn a_source_group_never_reaches_a_capture() {
        let span = Span::new(1, 1);
        let group = Statement::new(
            StmtKind::Group(crate::ir::Group {
                body: (vec![]).into(),
                origin: GroupOrigin::Braced,
            }),
            span,
        );
        producer_refusal(&group, None);
    }
}
