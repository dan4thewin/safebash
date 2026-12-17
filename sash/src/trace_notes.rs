//! Trial DD#138: `NB` trace notes and the `--trace` descriptor.
//!
//! A note is admitted only when compiling natively with `--trace`, and only
//! as a standalone statement directly in a body. That placement is what lets
//! [`strip`] remove notes exactly when the embedded IR is prepared without
//! them. Under `--trace` the runtime owns [`TRACE_FD`], so a source that names
//! it is refused.

use crate::diagnostic::Diagnostic;
use crate::ir::{Body, ExprKind, Program, Statement, StmtKind, StructuralChildMut};

/// The descriptor the `--trace` runtime writes its records to.
pub(crate) const TRACE_FD: i64 = 99;

/// Whether `stmt` is itself an `NB` command.
pub(crate) fn is_note(stmt: &Statement) -> bool {
    matches!(&stmt.kind, StmtKind::Command(c)
        if matches!(&c.name.kind, ExprKind::Literal(name) if name == "NB"))
}

/// Admission of notes and of [`TRACE_FD`]. `trace` is native `--trace`.
pub(crate) fn check(program: &Program, trace: bool) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for body in program.bodies() {
        crate::ir::walk_stmt_tree(body, &mut |stmt| check_statement(stmt, trace, &mut diags));
    }
    diags
}

fn check_statement(stmt: &Statement, trace: bool, diags: &mut Vec<Diagnostic>) {
    if is_note(stmt) && !trace {
        diags.push(Diagnostic::error_span(
            stmt.span,
            "SB5110",
            "NB is a trace note and requires native compilation with --trace".to_string(),
        ));
    }
    diags.extend(inline_notes(stmt).map(|child| {
        Diagnostic::error_span(
            child.span,
            "SB5111",
            "NB must be a statement of its own, not part of a list, pipeline, \
             redirect, `-`, `!` or `return`"
                .to_string(),
        )
    }));
    if trace && crate::ir::statement_referenced_fds(stmt).contains(&TRACE_FD) {
        diags.push(trace_fd_diagnostic(stmt));
    }
}

fn inline_notes(stmt: &Statement) -> impl Iterator<Item = &Statement> {
    inline_children(stmt)
        .into_iter()
        .filter(|child| is_note(child))
}

fn trace_fd_diagnostic(stmt: &Statement) -> Diagnostic {
    Diagnostic::error_span(
        stmt.span,
        "SB5112",
        format!("fd {TRACE_FD} belongs to the --trace runtime and cannot be used by the program"),
    )
}

/// Statements held inline by `stmt` rather than in a body of their own.
///
/// **Total over `StmtKind` on purpose — do not add a wildcard.**
fn inline_children(stmt: &Statement) -> Vec<&Statement> {
    match &stmt.kind {
        StmtKind::Pipeline(p) => p.commands.iter().collect(),
        StmtKind::Redirected(r) => vec![r.body.as_ref()],
        StmtKind::List(l) => vec![l.left.as_ref(), l.right.as_ref()],
        StmtKind::Suppressed(inner)
        | StmtKind::Negated(inner)
        | StmtKind::ReturnProducer(inner) => {
            vec![inner.as_ref()]
        }
        StmtKind::Assignment(_)
        | StmtKind::Declaration(_)
        | StmtKind::Command(_)
        | StmtKind::If(_)
        | StmtKind::While(_)
        | StmtKind::CFor(_)
        | StmtKind::For(_)
        | StmtKind::Case(_)
        | StmtKind::Function(_)
        | StmtKind::Group(_)
        | StmtKind::ArithTest(_) => vec![],
    }
}

/// Remove every note, for the embedded IR (DG's interim choice, trial
/// DD#138). [`check`] has already confined notes to body statements.
pub(crate) fn strip(program: &mut Program) {
    for body in program.bodies_mut() {
        strip_body(body);
    }
}

fn strip_body(body: &mut Body) {
    body.retain(|stmt| !is_note(stmt));
    for stmt in body.iter_mut() {
        strip_within(stmt);
    }
}

fn strip_within(stmt: &mut Statement) {
    // SB5113 refuses a note anywhere in a capture, so this removes nothing;
    // it keeps the walk total over what a statement holds.
    for capture in stmt.captures_mut() {
        strip_within(capture.producer_mut().statement_mut());
    }
    for child in stmt.structural_children_mut() {
        match child {
            StructuralChildMut::Body(body) => strip_body(body),
            StructuralChildMut::Inline(stmts) => stmts.iter_mut().for_each(strip_within),
        }
    }
}

/// Whether the program contains any note.
pub(crate) fn has_notes(program: &Program) -> bool {
    let mut found = false;
    for body in program.bodies() {
        crate::ir::walk_stmt_tree(body, &mut |stmt| found |= is_note(stmt));
    }
    found
}
