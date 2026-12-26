//! Parse-time diagnostics with SB* error codes.

use crate::diagnostic::Diagnostic;
use crate::ir::Span;

/// Create an error diagnostic from a span.
pub fn parse_error(span: Span, code: &'static str, message: String) -> Diagnostic {
    Diagnostic {
        line: span.line,
        col: span.col,
        code,
        message,
    }
}

/// SB5076 for a [`Tok::Backtick`](super::lexer::Tok::Backtick) at `span`:
/// DD#67 dropped backtick command substitution, in every position.
pub fn backtick_error(span: Span) -> Diagnostic {
    parse_error(
        span,
        "SB5076",
        "sash has no backtick command substitution — use $(...)".to_string(),
    )
}
