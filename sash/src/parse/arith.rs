//! Arithmetic expression parsing: Pratt parser for $(( )) and (( )).
//!
//! Produces structured `ir::ArithExpr` nodes with correct precedence.
//! Handles: binary ops (15 levels), unary prefix/postfix, ternary,
//! assignment, compound assignment, comma, and DD#58 sexpr calls.
//!
//! Three-phase design:
//!   1. `tokenize_arith` — source string → ATok stream
//!   2. `ArithParser::parse_expr` — Pratt parser with binding power table
//!   3. `classify_arith_expr` + `lower_arith_command` — classify and lower
//!      to IR statements (mutation vs. comparison vs. test)
//!
//! SECURITY: SB5007 enforcement starts here:
//!   - `reject_prefix_incdec` — prefix ++/-- always rejected
//!   - `reject_nested_mutation` — e.g. `x = y++` rejected
//!   - Mutation in expression context ($(())) rejected at parse time

use super::expr::keyword_to_str;
use super::lexer::{FnNames, Scanner, Tok};
use crate::diagnostic::Diagnostic;
use crate::ir::*;

/// Create a parse error diagnostic for arithmetic expressions.
fn arith_error(span: Span, message: String) -> Diagnostic {
    Diagnostic::error_at(span.line, span.col, "SB4020", message)
}

/// DD#111: `$$`/`$?`/`$!` are sugar, not variables. Inside `$(( ))` the
/// intrinsic's arith spelling is the sexpr call, so they desugar to exactly
/// what `(getpid)` parses to — `resolve_nullary_sexpr` then routes each to its
/// lowering. Anything else is a real `$name` operand and stays one.
fn dollar_var_atom(name: String, span: Span) -> ArithExpr {
    match crate::parse::expr::magic_sugar_intrinsic(&name) {
        Some(intrinsic) => ArithExpr::new(
            ArithExprKind::FuncCall {
                name: intrinsic.to_string(),
                args: vec![],
            },
            span,
        ),
        None => ArithExpr::new(ArithExprKind::DollarVar(name), span),
    }
}

/// Create a parse error for an out-of-range integer literal (SB4026).
/// Decimal magnitude > i64::MAX, or a hex/octal bit-pattern wider than
/// 64 bits, is rejected at compile time (Policy A / DD#25).
fn arith_range_error(span: Span, literal: &str) -> Diagnostic {
    Diagnostic::error_at(
        span.line,
        span.col,
        "SB4026",
        format!("integer literal out of range: {literal}"),
    )
}

/// Create a parse error for a malformed / unsupported numeric literal (SB4035,
/// DD#72): a leading-zero integer (use `0o…` for octal or drop the zero), a
/// bash arbitrary-base literal `base#digits` (use `0x`/`0o`/`0b`), or an
/// invalid prefix digit (`0o8`). Distinct from SB4026 (out of range). A
/// backtick reaching here is SB5076 instead (DD#67), with arithmetic advice.
fn arith_bad_literal_error(span: Span, literal: &str) -> Diagnostic {
    let (code, message) = match literal {
        // A stray `[` / `]` reaching the numeric-literal path means a subscript
        // did not form — an unbalanced `$a[1`, a misplaced `1[2]`. All three cell
        // spellings read here now (DG 2026-10-04), so name them rather than emit a
        // generic numeric-literal message about a bracket.
        "[" | "]" => (
            "SB4035",
            format!(
                "stray `{literal}` in arithmetic — a cell read needs a balanced \
                 subscript: `a[i]` (bare), `$a[i]`, or `${{a[i]}}`"
            ),
        ),
        // A `$` that starts no variable (`scan_arith_dollar`). `$(` is a nested
        // `$( … )` / `$(( … ))`, which is not an operand; the advice names forms
        // that work (`int n=$(f)` does not for a string-producing `f`: SB4030).
        "$(" => (
            "SB4035",
            "a nested `$( … )` or `$(( … ))` is not an arithmetic operand — \
             capture it into a variable first (a string capture converts with a \
             disposition, `${s:-0}`), call an int function as `(f)` (DD#58), \
             and group with plain `( … )`"
                .to_string(),
        ),
        "$" => (
            "SB4035",
            "stray `$` in arithmetic — a variable is `$name`, `${name}` or bare `name`".to_string(),
        ),
        // A backtick (DD#67 dropped the form). The word-level advice, `$(...)`,
        // would only lead to the `$(` refusal above, so this names what works.
        "`" => (
            "SB5076",
            "sash has no backtick command substitution, and a `$( … )` is not an \
             arithmetic operand either — capture the output into a variable first \
             (a string capture converts with a disposition, `${s:-0}`), or call an \
             int function as `(f)` (DD#58)"
                .to_string(),
        ),
        _ => (
            "SB4035",
            format!(
                "invalid numeric literal '{literal}' — use 0x/0o/0b prefixes; \
                 leading-zero octal and base#digits are not supported"
            ),
        ),
    };
    Diagnostic::error_at(span.line, span.col, code, message)
}

// ── Public API ─────────────────────────────────────────────────────────

/// Parse arithmetic expansion: content between $(( and ))
/// Returns an Expr with Arithmetic kind.
pub fn parse_arith_expansion(scanner: &mut Scanner, span: Span) -> Result<Expr, Diagnostic> {
    let content = collect_arith_content(scanner, span)?;
    let expr = parse_arith_str(&content, span, scanner.fn_names())?;
    // SB5007: reject mutations inside $(( )). The prefix form is already gone
    // — `parse_arith_str` rejects it for every caller.
    if let Some(brief) = expansion_mutation_brief(&expr) {
        return Err(arith_error(
            span,
            format!(
                "mutation of {brief} not allowed in $(( )) expression context — \
                 use (( )) statement instead"
            ),
        ));
    }
    Ok(Expr::new(ExprKind::Arithmetic(Box::new(expr)), span))
}

/// The target of a **top-level** `$(( … ))` mutation, or `None`.
///
/// Names the target rather than quoting the expression, matching every other
/// mutation diagnostic (DG, 2026-09-23). Quoting is what let `$(( x *= 2 ))`
/// be reported with an operator the author never wrote: a renderer that had
/// grown a `CompoundAssign` arm elsewhere had not grown one here.
///
/// Top-level only, so **not** `ir::mutation_target_in` — that one descends.
/// A nested mutation is `validate::check_arith_value_mutation`'s to report;
/// `$(( … ))` never passes through `reject_nested_mutation`, which serves the
/// statement slots.
///
/// `SubscriptAssign` is deliberately **not** a mutation for this gate: saying
/// nothing lets through the specific "an assignment or `++`/`--` inside
/// `$(( … ))` can't take effect" that `check_arith_value_mutation` raises for
/// `$(( a[0] -= 2 ))`.
fn expansion_mutation_brief(expr: &crate::ir::ArithExpr) -> Option<String> {
    use crate::ir::ArithExpr;
    match expr {
        ArithExpr {
            kind: ArithExprKind::Assign { var, .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::CompoundAssign { var, .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::PostIncDec { var, .. },
            ..
        } => Some(crate::ir::mutation_target_brief(var, false)),
        _ => None,
    }
}

/// Parse an arithmetic command: (( expr )) as a statement.
/// Returns a structured ArithExpr for the caller to classify and lower.
pub fn parse_arith_command(scanner: &mut Scanner, span: Span) -> Result<ArithExpr, Diagnostic> {
    let content = collect_arith_content(scanner, span)?;
    parse_arith_slot(&content, span, scanner.fn_names())
}

/// Reject prefix ++/-- anywhere in an arithmetic expression.
///
/// Delegates the descent to `ArithExpr::children()` rather than re-deriving
/// the shape. The hand-rolled walk this replaces recursed through `BinOp`,
/// `Assign`, `CompoundAssign`, `Comma` and `Paren` and ended in `_ => Ok(())`,
/// so a prefix form inside a **ternary branch**, a **unary operand**, or the
/// **value of a subscript assignment** was never seen:
///
/// ```text
/// (( 1 ? ++x : 0 ))     (( y = -(++x) ))     (( a[0] = ++i ))
/// ```
///
/// All ten such shapes survived parsing and then hit one of the downstream
/// `PREFIX_INCDEC_INVARIANT` ICEs — an internal-error crash for a form the
/// language simply forbids. The invariant says no pass after the parser can
/// receive a `PreIncDec`; this function is what has to make that true, and a
/// partial walk cannot.
///
/// This is the *third* partial re-derivation of a tree walk found in this
/// file. `reject_nested_mutation` directly below documents the second, with
/// the same remedy: ask the canonical whole-tree helper. `children()` is total
/// over `ArithExpr`, so a new variant forces a decision here instead of
/// silently defaulting to "contains nothing".
fn reject_prefix_incdec(
    expr: &crate::ir::ArithExpr,
    span: crate::ir::Span,
) -> Result<(), Diagnostic> {
    use crate::ir::ArithExpr;
    if let ArithExpr {
        kind: ArithExprKind::PreIncDec { var, inc },
        ..
    } = expr
    {
        return Err(prefix_incdec_error(var, *inc, span));
    }
    for child in expr.children() {
        reject_prefix_incdec(child, span)?;
    }
    Ok(())
}

/// SB4020 for `++x` / `--x`, naming the variable and both allowed rewrites.
fn prefix_incdec_error(var: &str, inc: bool, span: crate::ir::Span) -> Diagnostic {
    let op = if inc { "++" } else { "--" };
    let compound = if inc { "+=" } else { "-=" };
    arith_error(
        span,
        format!(
            "prefix {op}{var} is not allowed — use postfix ({var}{op}) or \
             (( {var} {compound} 1 )) instead"
        ),
    )
}

/// SB4020 for a write used as an operand: `(( n = (m += 1) ))`,
/// `(( a[i++] = 1 ))`, `(( 1 + (a=1) ))`.
///
/// DD#31 rules 2 and 4: a write supplies no value, and parentheses do not give
/// it one. The message names the target (DG, 2026-09-23) and where a write
/// belongs: a `(( … ))` statement of its own. It used to say "use (( ))
/// statement instead" to an author already writing one
/// (`bug-sb4020-advice-for-nested-mutation`).
///
/// It deliberately says nothing about order. "First" is right for `=` and
/// `op=`, whose value would be the new one, but wrong for `y++`, whose value
/// would be the old one (`(( x = y++ ))` means `(( x = y ))` then `(( y++ ))`),
/// and wrong for a write in a `?:` arm or under `&&`/`||`, which only some
/// evaluations perform. Only the author knows which was meant (journal 729).
///
/// The parser (an assignment's value or index, `reject_nested_mutation`) and
/// validate (a test statement's operands, `validate_arith_as_statement`) share
/// this one constructor, so one construct reports one sentence whichever pass
/// meets it.
pub(crate) fn reject_mutation_operand(operand: &ArithExpr, span: Span) -> Result<(), Diagnostic> {
    crate::ir::mutation_target_in(operand).map_or(Ok(()), |target| {
        Err(arith_error(
            span,
            format!(
                "mutation of {target} cannot supply a value — perform it as its \
                 own `(( … ))` statement"
            ),
        ))
    })
}

/// Reject a write used as a value in an arithmetic statement or attest
/// predicate: in an assignment's value (`(( x = y++ ))`), or in a cell
/// assignment's index (`(( a[i++] = 1 ))`), at any depth.
///
/// **Total over `ArithExpr` on purpose — do not add a wildcard.**
///
/// Each arm says what its node holds:
///   - an assignment's value and a cell assignment's index are operands, so
///     any write anywhere in them is rejected, through the canonical
///     whole-tree `ir::mutation_target_in`;
///   - a comma part and a parenthesis are statement positions, so they recurse;
///   - a test's operands (`BinOp`, `UnaryOp`, `Ternary`, a call's arguments,
///     a cell read's index) are not judged here. Whether that test stands as a
///     statement (SB4020) or a condition (SB5007) is validate's to tell, and
///     `validate_arith_as_statement` reports it through the same constructor.
///
/// History. A local copy of the predicate used to stop at `BinOp` and `Paren`
/// and to omit `SubscriptAssign`, so `(( c = n + (v[0] = 3) ))` parsed clean.
/// An `attest` predicate is an `ExprKind::Arithmetic` that DD#93 exempts from
/// `check_arith_value_mutation`, so this is its only gate, and the write
/// reached the `unreachable!()` in `transform::expr_handlers` (journal 344).
/// The index arm was missing too: `(( a[i++] = 1 ))` fell through to
/// `check_arith_value_mutation`, whose message names a `$(( … ))` its author
/// never wrote (journal 729).
fn reject_nested_mutation(
    expr: &crate::ir::ArithExpr,
    span: crate::ir::Span,
) -> Result<(), Diagnostic> {
    match &expr.kind {
        ArithExprKind::Assign { value, .. } | ArithExprKind::CompoundAssign { value, .. } => {
            reject_mutation_operand(value, span)
        }
        ArithExprKind::SubscriptAssign { index, value, .. } => {
            reject_mutation_operand(index, span)?;
            reject_mutation_operand(value, span)
        }
        ArithExprKind::Comma(parts) => parts
            .iter()
            .try_for_each(|part| reject_nested_mutation(part, span)),
        ArithExprKind::Paren(inner) => reject_nested_mutation(inner, span),
        ArithExprKind::PreIncDec { .. } => unreachable!("{}", crate::ir::PREFIX_INCDEC_INVARIANT),
        ArithExprKind::PostIncDec { .. }
        | ArithExprKind::Literal(_)
        | ArithExprKind::Var(_)
        | ArithExprKind::DollarVar(_)
        | ArithExprKind::BinOp { .. }
        | ArithExprKind::UnaryOp { .. }
        | ArithExprKind::Ternary { .. }
        | ArithExprKind::FuncCall { .. }
        | ArithExprKind::Expansion(_)
        | ArithExprKind::Subscript { .. } => Ok(()),
    }
}

/// Parse an arithmetic string (already extracted from delimiters).
/// This is the entry point for the Pratt parser.
///
/// The first of `parse`'s two passes parses no arithmetic: a call cannot be
/// told from grouping before every function name is known (DD#58 rule 9). It
/// gets `0`, which every caller accepts, so the first pass reports no error
/// that the second would not report too.
pub(super) fn parse_arith_str(
    input: &str,
    span: Span,
    names: &FnNames,
) -> Result<ArithExpr, Diagnostic> {
    let trimmed = input.trim();
    if trimmed.is_empty() || names.is_collecting() {
        return Ok(ArithExpr::new(ArithExprKind::Literal(0), span));
    }
    let (tokens, spans) = tokenize_arith(trimmed);
    // A run of nothing but *terminators* is a legitimately empty expression —
    // `$(( ; ))` is the spelling that reaches here. (The C-style `for (( ;; ))`
    // header does *not*: it splits into three empty slots, each of which takes
    // the `trimmed.is_empty()` return above.) Returning 0 for it here is what
    // lets an EOF in *operand* position below be a hard error.
    // A `,` is a separator and owes an expression on each side, so `,,` is an
    // error rather than an empty expression (DD#94).
    if tokens.iter().all(|t| matches!(t, ATok::Sep)) {
        return Ok(ArithExpr::new(ArithExprKind::Literal(0), span));
    }
    let mut parser = ArithParser {
        tokens,
        spans,
        src: trimmed,
        pos: 0,
        span,
        names,
    };
    let expr = parser.parse_expr(0)?;
    let result = parser.fold_sequence(expr)?;
    reject_trailing_token(&parser, span)?;
    // The single funnel. Every route into arithmetic lands here, so rejecting
    // the prefix form at this one point is what makes
    // `ir::PREFIX_INCDEC_INVARIANT` true for every pass downstream. It used to
    // sit in the two *entry points* instead, which two callers bypass
    // (`emit_string_part` for a `$(( … ))` inside a double-quoted string, and
    // the bare-subscript index re-parse) — so `"$(( ++x ))"` survived to
    // validate and was caught only by riding along in the generic
    // mutation arm, giving a vaguer message than the identical unquoted
    // construct.
    reject_prefix_incdec(&result, span)?;
    Ok(result)
}

/// DD#72: after a full parse, any leftover token is a hard error (not a silent
/// tail). A malformed literal (`BadLit`, e.g. a stray `#`) gives SB4035; any
/// other trailing token is an SB4020 syntax error.
fn reject_trailing_token(parser: &ArithParser, span: Span) -> Result<(), Diagnostic> {
    match parser.peek() {
        Some(ATok::BadLit(s)) => Err(arith_bad_literal_error(span, s)),
        Some(_) => Err(arith_error(
            span,
            "unexpected token after arithmetic expression".to_string(),
        )),
        None => Ok(()),
    }
}

/// Classify an arithmetic expression as mutation vs. comparison/test.
///
/// **Total over `ArithExpr` on purpose — do not add a wildcard.**
///
/// `Paren` answers what its content answers: DD#31 rule 4, parentheses do not
/// give a write a result. It used to fall into a catch-all `Test`, so
/// `(( (a=1) ))` became a *test* whose store the transform hoisted in front of
/// it. The hoisted store took effect, but the statement then took its status
/// from the assigned value (`(( (a=0) ))` failed), the hoist reordered
/// evaluation (`(( x + (x=-1) ))` added the new `x`), and every rule keyed on
/// an assignment statement (redirect, pipeline stage, `&`, a condition's
/// comma parts) answered for a test instead (journal 729).
pub fn classify_arith_expr(expr: &ArithExpr) -> ArithKind {
    match &expr.kind {
        ArithExprKind::PreIncDec { .. } => unreachable!("{}", crate::ir::PREFIX_INCDEC_INVARIANT),
        ArithExprKind::Assign { .. }
        | ArithExprKind::CompoundAssign { .. }
        | ArithExprKind::PostIncDec { .. }
        | ArithExprKind::SubscriptAssign { .. } => ArithKind::Mutation,
        ArithExprKind::Paren(inner) => classify_arith_expr(inner),
        // A comma with any mutation part is a mutation: `lower_arith_command`
        // splits it into statements.
        ArithExprKind::Comma(parts) => {
            if parts
                .iter()
                .any(|part| classify_arith_expr(part) == ArithKind::Mutation)
            {
                ArithKind::Mutation
            } else {
                ArithKind::Test
            }
        }
        ArithExprKind::BinOp { op, .. } => binop_kind(*op),
        ArithExprKind::Literal(_)
        | ArithExprKind::Var(_)
        | ArithExprKind::DollarVar(_)
        | ArithExprKind::UnaryOp { .. }
        | ArithExprKind::Ternary { .. }
        | ArithExprKind::FuncCall { .. }
        | ArithExprKind::Expansion(_)
        | ArithExprKind::Subscript { .. } => ArithKind::Test,
    }
}

/// Whether a binary operator yields a comparison (a truth value a condition
/// consumes) or a calculation.
///
/// **Total over `IrArithOp` on purpose — do not add a wildcard.** A new
/// comparison operator must not become a calculation by default.
fn binop_kind(op: IrArithOp) -> ArithKind {
    match op {
        IrArithOp::Eq
        | IrArithOp::Ne
        | IrArithOp::Lt
        | IrArithOp::Le
        | IrArithOp::Gt
        | IrArithOp::Ge
        | IrArithOp::And
        | IrArithOp::Or => ArithKind::Comparison,
        IrArithOp::Add
        | IrArithOp::Sub
        | IrArithOp::Mul
        | IrArithOp::Div
        | IrArithOp::Mod
        | IrArithOp::Pow
        | IrArithOp::Shl
        | IrArithOp::Shr
        | IrArithOp::BitAnd
        | IrArithOp::BitOr
        | IrArithOp::BitXor => ArithKind::Test,
    }
}

/// DD#31: whether an arithmetic expression is a truth value, which is what a
/// condition must be (`if (( n != 0 ))`, never `if (( n ))`). A truth value is
/// a comparison, or `&&`, `||` and `!` over truth values; a ternary is one
/// when its selector and both arms are, and a parenthesis when its content
/// is. A comma never arrives: its callers check the prelude and classify the
/// final part (`arith_comma_value` in `validate.rs`).
///
/// **Total over `ArithExpr` on purpose — do not add a wildcard.** A new
/// variant must not become a truth value by default.
pub fn is_arith_boolean(expr: &ArithExpr) -> bool {
    match &expr.kind {
        ArithExprKind::PreIncDec { .. } => unreachable!("{}", crate::ir::PREFIX_INCDEC_INVARIANT),
        // `fold_sequence` builds a comma only at the top of an expression;
        // parentheses hold one `parse_expr`, so `(( (a, b) ))` is SB4020.
        // Answering here would skip the nested comma's prelude check.
        ArithExprKind::Comma(_) => unreachable!(
            "a comma stands only at the top of an arithmetic expression, \
             where `arith_comma_value` classifies its final part"
        ),
        ArithExprKind::BinOp {
            left,
            op: IrArithOp::And | IrArithOp::Or,
            right,
        } => [left.as_ref(), right.as_ref()]
            .into_iter()
            .all(is_arith_boolean),
        ArithExprKind::BinOp { op, .. } => binop_kind(*op) == ArithKind::Comparison,
        ArithExprKind::UnaryOp {
            op: IrUnaryArithOp::Not,
            operand,
        } => is_arith_boolean(operand),
        ArithExprKind::Ternary {
            cond,
            true_val,
            false_val,
        } => [cond.as_ref(), true_val.as_ref(), false_val.as_ref()]
            .into_iter()
            .all(is_arith_boolean),
        ArithExprKind::Paren(inner) => is_arith_boolean(inner),
        ArithExprKind::UnaryOp {
            op: IrUnaryArithOp::Neg | IrUnaryArithOp::Pos | IrUnaryArithOp::BitNot,
            ..
        }
        | ArithExprKind::Literal(_)
        | ArithExprKind::Var(_)
        | ArithExprKind::DollarVar(_)
        | ArithExprKind::FuncCall { .. }
        | ArithExprKind::Expansion(_)
        | ArithExprKind::Subscript { .. }
        | ArithExprKind::Assign { .. }
        | ArithExprKind::CompoundAssign { .. }
        | ArithExprKind::PostIncDec { .. }
        | ArithExprKind::SubscriptAssign { .. } => false,
    }
}

/// Parse one arithmetic *statement* slot and apply the rules every such
/// context shares: no prefix `++`/`--` (DD#31 — "Only postfix `x++` and
/// `x--`. No prefix forms."), and no nested mutation.
///
/// `(( … ))` and all three slots of a C-style `for` header are the same kind
/// of context and must answer to the same rules. They did not: the `for`
/// header called `parse_arith_str` directly and then **discarded the Err**,
/// so a typo in a header was not a diagnostic but a silently different
/// program — see `lower_c_style_for`.
pub fn parse_arith_slot(text: &str, span: Span, names: &FnNames) -> Result<ArithExpr, Diagnostic> {
    let expr = parse_arith_str(text, span, names)?;
    reject_nested_mutation(&expr, span)?;
    Ok(expr)
}

/// Lower an arithmetic command (( expr )) to an IR Statement.
pub fn lower_arith_command(expr: ArithExpr, span: Span) -> Statement {
    let kind = classify_arith_expr(&expr);
    match kind {
        ArithKind::Mutation => lower_arith_mutation_structured(&expr, span),
        ArithKind::Comparison | ArithKind::Test => lower_arith_test_structured(&expr, span),
    }
}

/// Retain a C-style for loop and its separately parsed header clauses.
///
/// Every slot **propagates** its parse error. It used to swallow all three
/// with `if let Ok(...)`, which did not merely lose a diagnostic — it built a
/// different program. A malformed condition fell back to `true_cmd`, so
/// `for (( i=0; i <* 3; i++ ))` compiled to an infinite loop; a malformed
/// update was dropped, so the counter never advanced (also an infinite loop);
/// a malformed init was dropped, so the loop silently started from the
/// variable's default. The identical typo in a bare `(( … ))` has always been
/// a hard SB4020.
pub fn lower_c_style_for(
    init: &str,
    cond: &str,
    update: &str,
    body: Body,
    span: Span,
    names: &FnNames,
) -> Result<Statement, Diagnostic> {
    Ok(Statement::new(
        StmtKind::CFor(CFor {
            init: (c_for_clause(init, span, names)?),
            condition: (c_for_clause(cond, span, names)?),
            update: (c_for_clause(update, span, names)?),
            body: (body),
        }),
        span,
    ))
}

fn c_for_clause(text: &str, span: Span, names: &FnNames) -> Result<Body, Diagnostic> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(Body::default());
    }
    // Keep DD31's mutation/comma lowering identical in every arithmetic slot.
    Ok(Body::new(
        vec![lower_arith_command(
            parse_arith_slot(text, span, names)?,
            span,
        )],
        span,
    ))
}

#[derive(Debug, Clone, PartialEq)]
pub enum ArithKind {
    Mutation,
    Comparison,
    Test,
}

// ── Arithmetic tokenizer ──────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
enum ATok {
    Num(i64),
    /// An out-of-range integer literal (raw text retained for the
    /// diagnostic). Rejected with SB4026 when the parser consumes it,
    /// except the `-9223372036854775808` (i64::MIN) case folded by the
    /// unary-neg peephole in `parse_unary`.
    BadNum(String),
    /// A malformed / unsupported numeric literal (DD#72): a leading-zero
    /// integer (`010`), a bash arbitrary-base literal (`16#ff`), an invalid
    /// prefix digit (`0o8`), or an unknown byte in the arith stream. Rejected
    /// with SB4035 when consumed. Distinct from `BadNum` (out-of-range, SB4026).
    BadLit(String),
    Var(String),
    DollarVar(String),
    /// Bare cell, rvalue+lvalue: an arithmetic array index or a wholly quoted
    /// map key. Carries the name and raw index text.
    BareSubscript(String, String),
    /// A cell or operator-bearing `${...}` inside `$(( ))`. Carries its raw body; the
    /// parser routes it through the real parameter-expansion parser and wraps
    /// the result as `ArithExpr::Expansion` (DD#77). Before this, such bodies
    /// fell through to a bogus `DollarVar("var:OP…")` → undefined → silent 0
    /// (bug-arith-param-expansion-operator-zero).
    ParamExpansion(String),
    UnterminatedBrace(String),
    // Operators (ordered by length for tokenization)
    PlusPlus,
    MinusMinus,
    StarStar,  // **
    LtLt,      // <<
    GtGt,      // >>
    LtEq,      // <=
    GtEq,      // >=
    EqEq,      // ==
    BangEq,    // !=
    AmpAmp,    // &&
    PipePipe,  // ||
    PlusEq,    // +=
    MinusEq,   // -=
    StarEq,    // *=
    SlashEq,   // /=
    PercentEq, // %=
    AmpEq,     // &=
    PipeEq,    // |=
    CaretEq,   // ^=
    LtLtEq,    // <<=
    GtGtEq,    // >>=
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Lt,
    Gt,
    Amp,
    Pipe,
    Caret,
    Tilde,
    Bang,
    Eq, // = (assignment)
    Question,
    Colon,
    Comma,
    /// DD#94: a sequence *terminator* — a newline (after a complete
    /// sub-expression) or a `;`. Unlike `,` it tolerates emptiness: a run of
    /// them is trivia, and one may be swallowed by a pending operator.
    Sep,
    LParen,
    RParen,
}

/// The source spelling of an arith token, for diagnostics.
///
/// User-facing messages must name what the user *wrote*. Before this existed,
/// SB4020 formatted the token with `{:?}` and told people
/// `expected an operand in arithmetic expression, found Amp` — an internal
/// variant name for a character they had typed as `&`. The match is total so
/// a new `ATok` is a compile error here rather than another leaked name.
///
/// **Total over `ATok` on purpose — do not add a wildcard.**
fn atok_to_text(tok: &ATok) -> String {
    match tok {
        ATok::Num(n) => n.to_string(),
        ATok::BadNum(s) | ATok::BadLit(s) | ATok::Var(s) | ATok::UnterminatedBrace(s) => s.clone(),
        ATok::DollarVar(name) => format!("${name}"),
        ATok::BareSubscript(name, index) => format!("{name}[{index}]"),
        ATok::ParamExpansion(body) => format!("${{{body}}}"),
        ATok::PlusPlus => "++".to_string(),
        ATok::MinusMinus => "--".to_string(),
        ATok::StarStar => "**".to_string(),
        ATok::LtLt => "<<".to_string(),
        ATok::GtGt => ">>".to_string(),
        ATok::LtEq => "<=".to_string(),
        ATok::GtEq => ">=".to_string(),
        ATok::EqEq => "==".to_string(),
        ATok::BangEq => "!=".to_string(),
        ATok::AmpAmp => "&&".to_string(),
        ATok::PipePipe => "||".to_string(),
        ATok::PlusEq => "+=".to_string(),
        ATok::MinusEq => "-=".to_string(),
        ATok::StarEq => "*=".to_string(),
        ATok::SlashEq => "/=".to_string(),
        ATok::PercentEq => "%=".to_string(),
        ATok::AmpEq => "&=".to_string(),
        ATok::PipeEq => "|=".to_string(),
        ATok::CaretEq => "^=".to_string(),
        ATok::LtLtEq => "<<=".to_string(),
        ATok::GtGtEq => ">>=".to_string(),
        ATok::Plus => "+".to_string(),
        ATok::Minus => "-".to_string(),
        ATok::Star => "*".to_string(),
        ATok::Slash => "/".to_string(),
        ATok::Percent => "%".to_string(),
        ATok::Lt => "<".to_string(),
        ATok::Gt => ">".to_string(),
        ATok::Amp => "&".to_string(),
        ATok::Pipe => "|".to_string(),
        ATok::Caret => "^".to_string(),
        ATok::Tilde => "~".to_string(),
        ATok::Bang => "!".to_string(),
        ATok::Eq => "=".to_string(),
        ATok::Question => "?".to_string(),
        ATok::Colon => ":".to_string(),
        ATok::Comma => ",".to_string(),
        // DD#94: a newline or `;`. Both spell the same role; `;` is the one
        // that can be shown inline without mangling the message.
        ATok::Sep => ";".to_string(),
        ATok::LParen => "(".to_string(),
        ATok::RParen => ")".to_string(),
    }
}

/// The tokens of `input`, and the byte range each one occupies in it. A call's
/// arguments are told apart by whitespace (DD#58 rule 9), which tokenizing
/// discards, so the ranges keep it: two tokens are glued when one ends where
/// the next begins.
fn tokenize_arith(input: &str) -> (Vec<ATok>, Vec<(usize, usize)>) {
    let bytes = input.as_bytes();
    let mut tokens = Vec::new();
    let mut spans = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let next = push_arith_token(input, bytes, i, &mut tokens);
        if spans.len() < tokens.len() {
            spans.push((i, next));
        }
        i = next;
    }
    (tokens, spans)
}

/// One step of [`tokenize_arith`]: push at most one token and return the index
/// just past what was consumed.
fn push_arith_token(input: &str, bytes: &[u8], i: usize, tokens: &mut Vec<ATok>) -> usize {
    // DD#94: a newline or `;` is a sequence separator. Whether it actually
    // separates or merely continues the expression is settled in the parser —
    // an operand position skips separators (so `1 +` ⏎ `2` is one expression),
    // while a complete sub-expression ends at one.
    if bytes[i] == b'\n' || bytes[i] == b';' {
        tokens.push(ATok::Sep);
        return i + 1;
    }
    if bytes[i].is_ascii_whitespace() {
        return i + 1;
    }
    if let Some((tok, ni)) = next_arith_token(input, bytes, i) {
        tokens.push(tok);
        return ni;
    }
    // Unknown byte (DD#72): a hard error, not a silent skip. Emit a BadLit
    // spanning the byte so the parser rejects it (SB4035).
    let ch = input[i..].chars().next().unwrap_or('?');
    tokens.push(ATok::BadLit(ch.to_string()));
    i + ch.len_utf8()
}

/// Recognise one non-whitespace token starting at `bytes[i]`. Returns
/// the token and the byte index just past it, or None if no rule matches.
fn next_arith_token(input: &str, bytes: &[u8], i: usize) -> Option<(ATok, usize)> {
    if bytes[i].is_ascii_digit() {
        return Some(scan_arith_number(input, bytes, i));
    }
    if bytes[i] == b'$' {
        return Some(scan_arith_dollar(input, bytes, i));
    }
    if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
        return Some(scan_arith_ident(input, bytes, i));
    }
    match_arith_operator(bytes, i)
}

/// Longest-match operator dispatch: 3-byte → 2-byte → 1-byte.
fn match_arith_operator(bytes: &[u8], i: usize) -> Option<(ATok, usize)> {
    if i + 3 <= bytes.len() {
        if let Some(t) = match_arith_op3(&bytes[i..i + 3]) {
            return Some((t, i + 3));
        }
    }
    if i + 2 <= bytes.len() {
        if let Some(t) = match_arith_op2(&bytes[i..i + 2]) {
            return Some((t, i + 2));
        }
    }
    match_arith_op1(bytes[i]).map(|t| (t, i + 1))
}

/// Parse a COMPLETE DD#72 integer-literal string to its value. The shared
/// authority for the arith literal grammar used outside the tokenizer — the
/// type-check D4 `${s:-N}` arith-default validation and the arith `:-` default
/// lowering both call this so "what is a valid arith literal" is defined once.
///
/// Grammar (must match the whole trimmed string): optional leading `-`, then a
/// decimal integer (no leading zero except `0`) or a `0x`/`0o`/`0b`-prefixed
/// radix literal. Rejects (returns `None`) leading-zero octal (`010`), bash
/// `base#digits`, empty digit spans, interpolations, and anything non-literal.
pub fn parse_dd72_literal(s: &str) -> Option<i64> {
    let s = s.trim();
    let (neg, body) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s),
    };
    let Some(radix) = radix_prefix(body.as_bytes()) else {
        return parse_dd72_decimal(s, body);
    };
    let mag = parse_dd72_radix(&body[2..], radix)?;
    Some(if neg { mag.wrapping_neg() } else { mag })
}

fn parse_dd72_radix(digits: &str, radix: u32) -> Option<i64> {
    if digits.is_empty() || !digits.bytes().all(|b| (b as char).is_digit(radix)) {
        return None;
    }
    u64::from_str_radix(digits, radix).ok().map(|v| v as i64)
}

/// Validate the unsigned spelling, but parse the sign with the digits:
/// i64::MIN's positive magnitude is not itself representable.
fn parse_dd72_decimal(literal: &str, body: &str) -> Option<i64> {
    let bytes = body.as_bytes();
    if body.is_empty() || !bytes.iter().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if body.len() > 1 && bytes[0] == b'0' {
        return None;
    }
    literal.parse::<i64>().ok()
}

/// The radix for a `0x`/`0o`/`0b` prefix (case-insensitive), or `None`.
fn radix_prefix(bytes: &[u8]) -> Option<u32> {
    if bytes.len() >= 2 && bytes[0] == b'0' {
        return match bytes[1] {
            b'x' | b'X' => Some(16),
            b'o' | b'O' => Some(8),
            b'b' | b'B' => Some(2),
            _ => None,
        };
    }
    None
}

/// Scan a number literal at `bytes[i..]` (DD#72). Accepts decimal and the
/// modern prefixes `0x`/`0o`/`0b`. A leading-zero integer (`010`) or a bash
/// arbitrary-base literal (`16#ff`) is a malformed literal (`BadLit` → SB4035).
fn scan_arith_number(input: &str, bytes: &[u8], i: usize) -> (ATok, usize) {
    if bytes[i] == b'0' && i + 1 < bytes.len() {
        match bytes[i + 1] {
            b'x' | b'X' => return scan_radix_literal(input, bytes, i, 16),
            b'o' | b'O' => return scan_radix_literal(input, bytes, i, 8),
            b'b' | b'B' => return scan_radix_literal(input, bytes, i, 2),
            // Leading-zero integer (`010`, `08`): C-octal creep — rejected.
            d if d.is_ascii_digit() => {
                let end = scan_decimal_digits(bytes, i);
                return (ATok::BadLit(input[i..end].to_string()), end);
            }
            _ => {}
        }
    }
    let digits_end = scan_decimal_digits(bytes, i);
    // Note: a bash arbitrary-base literal `base#digits` (`16#ff`) never reaches
    // here as a contiguous run — `collect_arith_content` tokenizes the body with
    // the logos lexer (which emits `#` as its own token) and rejoins with spaces,
    // so `16#ff` arrives as `16 # ff`. The lone `#` is rejected as an unknown byte
    // by `tokenize_arith`'s fallback (SB4035). (DD#72 dropped base#.)
    scan_decimal_literal(input, i, digits_end)
}

/// Scan a `0x`/`0o`/`0b` prefixed literal (radix 16/8/2). The alphanumeric run
/// after the two-byte prefix is the digit span; an empty or invalid-digit span
/// is a `BadLit` (SB4035); an in-range value is `Num`; out of 64 bits is
/// `BadNum` (SB4026). `0xFFFFFFFFFFFFFFFF` == -1 (bash bit-pattern parity).
fn scan_radix_literal(input: &str, bytes: &[u8], start: usize, radix: u32) -> (ATok, usize) {
    let digit_start = start + 2;
    let mut j = digit_start;
    while j < bytes.len() && bytes[j].is_ascii_alphanumeric() {
        j += 1;
    }
    let digits = &input[digit_start..j];
    let valid = !digits.is_empty() && digits.bytes().all(|b| (b as char).is_digit(radix));
    if !valid {
        return (ATok::BadLit(input[start..j].to_string()), j);
    }
    match u64::from_str_radix(digits, radix) {
        Ok(v) => (ATok::Num(v as i64), j),
        Err(_) => (ATok::BadNum(input[start..j].to_string()), j),
    }
}

fn scan_decimal_digits(bytes: &[u8], start: usize) -> usize {
    let mut j = start;
    while j < bytes.len() && bytes[j].is_ascii_digit() {
        j += 1;
    }
    j
}

fn scan_decimal_literal(input: &str, start: usize, end: usize) -> (ATok, usize) {
    let text = &input[start..end];
    // Decimal magnitude must fit i64 (Policy A: out of range -> SB4026).
    // The i64::MIN case `-9223372036854775808` is handled by the unary-neg
    // peephole in parse_unary, which folds `-<BadNum(9223372036854775808)>`.
    let tok = match text.parse::<i64>() {
        Ok(v) => ATok::Num(v),
        Err(_) => ATok::BadNum(text.to_string()),
    };
    (tok, end)
}

/// Scan a `$`-prefixed variable: `$name` or `${name}`. Returns the
/// token and the byte index just past it.
fn scan_arith_dollar(input: &str, bytes: &[u8], i: usize) -> (ATok, usize) {
    let j = i + 1; // skip '$'
    match bytes.get(j).copied() {
        Some(b'{') => scan_arith_braced_var(input, bytes, j + 1),
        // Special single-char vars: $#, $?, $$, $!, $@, $* (none are
        // ascii-alphanumeric, so the identifier scan would miss them and leave
        // the sigil char stray). Positionals $1..$9 are digits, handled by the
        // alphanumeric scan in scan_arith_named_var.
        Some(c @ (b'#' | b'?' | b'$' | b'!' | b'@' | b'*')) => {
            (ATok::DollarVar((c as char).to_string()), j + 1)
        }
        Some(c) if c.is_ascii_alphanumeric() || c == b'_' => scan_arith_named_var(input, bytes, j),
        // A `$` that starts no variable is a stray byte (DD#72). It used to scan
        // as a read of the variable called `` — `$(( $ + 1 ))` printed 1, and a
        // nested `$(f)` / `$((…))` got a generic "unexpected token" about the
        // `(` after it. Only the `$` is consumed: the `(` still scans as itself,
        // so the token stream stays balanced; the literal names what `$` opened.
        Some(b'(') => (ATok::BadLit("$(".to_string()), j),
        _ => (ATok::BadLit("$".to_string()), j),
    }
}

/// Scan a braced `${name}` body starting just past the `{`.
///
/// The end of the body comes from the *shared* balanced scanner, not from the
/// first `}`: a body may contain a nested `${ … }` of its own (`${a[${i}]}`),
/// and stopping early truncated it to `a[${i`, so the trailing `]` lexed as a
/// stray and the read died with SB4035 — while the three other spellings of
/// that same read all accepted it. An unbalanced body is an error token, never
/// a valid variable read with its missing closer silently supplied.
fn scan_arith_braced_var(input: &str, bytes: &[u8], start: usize) -> (ATok, usize) {
    match crate::parse::expr::balanced_close(bytes, start - 1) {
        Some(close) => (braced_body_token(&input[start..close]), close + 1),
        None => (
            ATok::UnterminatedBrace(input[start - 2..].to_string()),
            bytes.len(),
        ),
    }
}

/// Classify a `${…}` body inside `$(( ))`. A `${#…}` length body is retired
/// (DD#75 §4, amended): it is not recognized here, so it falls through to the
/// parameter-expansion path and the real parser rejects it (`$(len x)` /
/// `(len x)` is the sole length spelling). A bare `${name}` is a var read.
fn braced_body_token(body: &str) -> ATok {
    // A plain identifier stays a simple var read (the working path).
    if is_bare_ident(body) {
        return ATok::DollarVar(body.to_string());
    }
    // Cells and operators share the normal parser, including their key words.
    ATok::ParamExpansion(body.to_string())
}

/// True for a non-empty run of `[A-Za-z0-9_]` — a bare variable name.
fn is_bare_ident(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Scan a bare `$name` (alphanumeric/`_`, including positional digits).
fn scan_arith_named_var(input: &str, bytes: &[u8], start: usize) -> (ATok, usize) {
    let mut j = start;
    while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
        j += 1;
    }
    (ATok::DollarVar(input[start..j].to_string()), j)
}

/// Scan a bare identifier: starts alpha/`_`, continues alphanumeric/`_`.
fn scan_arith_ident(input: &str, bytes: &[u8], i: usize) -> (ATok, usize) {
    let start = i;
    let mut j = i;
    while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
        j += 1;
    }
    let name = input[start..j].to_string();
    if j < bytes.len() && bytes[j] == b'[' {
        if let Some(end) = scan_balanced_brackets(bytes, j) {
            let index = input[j + 1..end - 1].to_string();
            return (ATok::BareSubscript(name, index), end);
        }
    }
    (ATok::Var(name), j)
}

/// From the `[` at `open`, return the byte index just past the matching `]` for
/// the balanced `[ … ]` run (handles nesting like `a[b[0]]`). `None` if
/// unbalanced or empty (`a[]`).
fn scan_balanced_brackets(bytes: &[u8], open: usize) -> Option<usize> {
    let close = super::expr::balanced_subscript_close(bytes, open)?;
    (close > open + 1).then_some(close + 1)
}

fn parse_bare_subscript_index(
    index: &str,
    span: Span,
    names: &FnNames,
) -> Result<ArithExpr, Diagnostic> {
    let trimmed = index.trim();
    if !trimmed.starts_with(['"', '\'']) && !trimmed.starts_with("$'") {
        return parse_arith_str(index, span, names);
    }
    let origin = super::lexer::Origin::Within(span.line, span.col);
    let word = super::expr::parse_subscript_index(index, span, origin, names)?;
    let index = ArithExpr::new(ArithExprKind::Expansion(Box::new(word)), span);
    if index.quoted_subscript_key().is_none() {
        return Err(Diagnostic::error_span(
            span,
            "SB4041",
            "a bare map cell in arithmetic requires one wholly quoted string key".to_string(),
        ));
    }
    Ok(index)
}

/// Match a three-byte arithmetic operator: `<<=` or `>>=`.
fn match_arith_op3(s: &[u8]) -> Option<ATok> {
    match s {
        b"<<=" => Some(ATok::LtLtEq),
        b">>=" => Some(ATok::GtGtEq),
        _ => None,
    }
}

/// Match a two-byte arithmetic operator (compound assignment, comparison,
/// shift, increment/decrement, logical-and/or, exponent).
fn match_arith_op2(s: &[u8]) -> Option<ATok> {
    match s {
        b"++" => Some(ATok::PlusPlus),
        b"--" => Some(ATok::MinusMinus),
        b"**" => Some(ATok::StarStar),
        b"<<" => Some(ATok::LtLt),
        b">>" => Some(ATok::GtGt),
        b"<=" => Some(ATok::LtEq),
        b">=" => Some(ATok::GtEq),
        b"==" => Some(ATok::EqEq),
        b"!=" => Some(ATok::BangEq),
        b"&&" => Some(ATok::AmpAmp),
        b"||" => Some(ATok::PipePipe),
        b"+=" => Some(ATok::PlusEq),
        b"-=" => Some(ATok::MinusEq),
        b"*=" => Some(ATok::StarEq),
        b"/=" => Some(ATok::SlashEq),
        b"%=" => Some(ATok::PercentEq),
        b"&=" => Some(ATok::AmpEq),
        b"|=" => Some(ATok::PipeEq),
        b"^=" => Some(ATok::CaretEq),
        _ => None,
    }
}

/// Match a single-byte arithmetic operator.
fn match_arith_op1(b: u8) -> Option<ATok> {
    match b {
        b'+' => Some(ATok::Plus),
        b'-' => Some(ATok::Minus),
        b'*' => Some(ATok::Star),
        b'/' => Some(ATok::Slash),
        b'%' => Some(ATok::Percent),
        b'<' => Some(ATok::Lt),
        b'>' => Some(ATok::Gt),
        b'&' => Some(ATok::Amp),
        b'|' => Some(ATok::Pipe),
        b'^' => Some(ATok::Caret),
        b'~' => Some(ATok::Tilde),
        b'!' => Some(ATok::Bang),
        b'=' => Some(ATok::Eq),
        b'?' => Some(ATok::Question),
        b':' => Some(ATok::Colon),
        b',' => Some(ATok::Comma),
        b'(' => Some(ATok::LParen),
        b')' => Some(ATok::RParen),
        _ => None,
    }
}

// ── Pratt parser ──────────────────────────────────────────────────────

struct ArithParser<'a> {
    tokens: Vec<ATok>,
    /// Each token's byte range in `src`, parallel to `tokens`.
    spans: Vec<(usize, usize)>,
    src: &'a str,
    pos: usize,
    span: Span,
    /// The program's function names, which decide whether a paren group is a
    /// call (DD#58 rule 9).
    names: &'a FnNames,
}

impl ArithParser<'_> {
    fn peek(&self) -> Option<&ATok> {
        self.tokens.get(self.pos)
    }

    fn advance(&mut self) -> Option<&ATok> {
        let tok = self.tokens.get(self.pos);
        self.pos += 1;
        tok
    }

    fn expect(&mut self, expected: &ATok) -> Result<(), Diagnostic> {
        if self.peek() == Some(expected) {
            self.advance();
            Ok(())
        } else {
            Err(arith_error(
                self.span,
                format!(
                    "expected `{}` in arithmetic expression",
                    atok_to_text(expected)
                ),
            ))
        }
    }

    /// Parse an expression with given minimum binding power.
    fn parse_expr(&mut self, min_bp: u8) -> Result<ArithExpr, Diagnostic> {
        let mut lhs = self.parse_prefix()?;
        loop {
            lhs = match self.parse_expr_tail(lhs, min_bp)? {
                std::ops::ControlFlow::Continue(next) => next,
                std::ops::ControlFlow::Break(value) => return Ok(value),
            };
        }
    }

    fn parse_expr_tail(
        &mut self,
        lhs: ArithExpr,
        min_bp: u8,
    ) -> Result<std::ops::ControlFlow<ArithExpr, ArithExpr>, Diagnostic> {
        use std::ops::ControlFlow::{Break, Continue};
        if let Some(next) = self.try_postfix(&lhs) {
            return Ok(Continue(next));
        }
        if let Some(next) = self.try_assignment(&lhs)? {
            return Ok(Continue(next));
        }
        if self.peek() == Some(&ATok::Question) {
            return self.parse_ternary_tail(lhs, min_bp);
        }
        let Some((op, (l_bp, r_bp))) = self.peek().and_then(binary_op_for) else {
            return Ok(Break(lhs));
        };
        if l_bp < min_bp {
            return Ok(Break(lhs));
        }
        self.advance();
        let rhs = self.parse_expr(r_bp)?;
        Ok(Continue(ArithExpr::new(
            ArithExprKind::BinOp {
                left: Box::new(lhs),
                op,
                right: Box::new(rhs),
            },
            self.span,
        )))
    }

    fn parse_ternary_tail(
        &mut self,
        lhs: ArithExpr,
        min_bp: u8,
    ) -> Result<std::ops::ControlFlow<ArithExpr, ArithExpr>, Diagnostic> {
        if min_bp > 2 {
            return Ok(std::ops::ControlFlow::Break(lhs));
        }
        self.advance();
        let true_val = self.parse_expr(0)?;
        self.expect(&ATok::Colon)?;
        let false_val = self.parse_expr(2)?; // right-associative
        Ok(std::ops::ControlFlow::Continue(ArithExpr::new(
            ArithExprKind::Ternary {
                cond: Box::new(lhs),
                true_val: Box::new(true_val),
                false_val: Box::new(false_val),
            },
            self.span,
        )))
    }

    /// Handle `var++` and `var--` postfix. Returns the new LHS if consumed.
    fn try_postfix(&mut self, lhs: &ArithExpr) -> Option<ArithExpr> {
        let (inc, op) = match self.peek()? {
            ATok::PlusPlus => (true, IrArithOp::Add),
            ATok::MinusMinus => (false, IrArithOp::Sub),
            _ => return None,
        };
        let kind = match &lhs.kind {
            ArithExprKind::Var(name) => ArithExprKind::PostIncDec {
                var: name.clone(),
                inc,
            },
            // arith-subscript model B (Stage 2): `a[i]++` / `a[i]--` → a
            // subscript assign of `a[i] ± 1`.
            ArithExprKind::Subscript { name, index } => ArithExprKind::SubscriptAssign {
                name: name.clone(),
                index: index.clone(),
                op: Some(op),
                value: Box::new(ArithExpr::new(ArithExprKind::Literal(1), self.span)),
            },
            _ => return None,
        };
        self.advance();
        Some(ArithExpr::new(kind, self.span))
    }

    /// Handle assignment operators (`=`, `+=`, `-=`, ...). Returns the new
    /// LHS if an assignment was consumed; `None` if the next token isn't an
    /// assignment operator or LHS isn't an assignable (scalar var or bare
    /// subscript).
    fn try_assignment(&mut self, lhs: &ArithExpr) -> Result<Option<ArithExpr>, Diagnostic> {
        let Some(tok) = self.peek() else {
            return Ok(None);
        };
        let assign_op = match assign_op_for(tok) {
            Some(op) => op,
            None => return Ok(None),
        };
        match lhs {
            ArithExpr {
                kind: ArithExprKind::Var(name),
                ..
            } => {
                let name = name.clone();
                self.advance();
                let rhs = self.parse_expr(1)?; // right-associative
                Ok(Some(match assign_op {
                    None => ArithExpr::new(
                        ArithExprKind::Assign {
                            var: name,
                            value: Box::new(rhs),
                        },
                        self.span,
                    ),
                    Some(op) => ArithExpr::new(
                        ArithExprKind::CompoundAssign {
                            var: name,
                            op,
                            value: Box::new(rhs),
                        },
                        self.span,
                    ),
                }))
            }
            // arith-subscript model B (Stage 2): `a[i] = …` / `a[i] op= …`.
            ArithExpr {
                kind: ArithExprKind::Subscript { name, index },
                ..
            } => {
                let (name, index) = (name.clone(), index.clone());
                self.advance();
                let rhs = self.parse_expr(1)?;
                Ok(Some(ArithExpr::new(
                    ArithExprKind::SubscriptAssign {
                        name,
                        index,
                        op: assign_op,
                        value: Box::new(rhs),
                    },
                    self.span,
                )))
            }
            _ => Ok(None),
        }
    }

    /// DD#94: consume a run of *terminators* (`;` / newline).
    ///
    /// A terminator says "that one is done", so repeating it terminates
    /// nothing twice and a run of them is trivia — blank lines, and a
    /// newline swallowed by a pending operator. `,` is deliberately **not**
    /// included: it is a separator, which asserts an expression on each
    /// side, and an empty side is a contradiction (see `fold_sequence`).
    fn skip_terminators(&mut self) {
        while matches!(self.peek(), Some(ATok::Sep)) {
            self.advance();
        }
    }

    /// DD#94: fold a run of separator-delimited expressions into a sequence
    /// (value = last), generalising the old comma-only fold. A separator is
    /// *required* between expressions, so `(( 1 2 ))` stays the "unexpected
    /// token" error it is today rather than silently becoming a sequence. A
    /// trailing terminator (`(( a=1 ⏎ ))`) simply ends the block.
    ///
    /// `,` separates and `;` / newline terminate, and the two differ in how
    /// they treat emptiness: a run of terminators is trivia, while a comma
    /// owes a non-empty expression on its far side. So `(( a=1 ⏎ , b=2 ))`
    /// is fine — the newline is trivia and both sides of the comma are real
    /// — but `(( 1 ,, 2 ))` and `(( 1, ))` are errors, as in bash.
    /// Consume one element boundary, and report whether an expression follows.
    ///
    /// A run of terminators is trivia, so it ends the sequence if nothing
    /// comes after it. A comma is a separator and owes an expression on its
    /// far side even at the end of the block: `(( 1, ))` is not a trailing
    /// terminator, it is a missing operand, so this says an expression
    /// follows and lets the operand parser produce the diagnostic.
    fn take_separator(&mut self) -> bool {
        self.skip_terminators();
        if matches!(self.peek(), Some(ATok::Comma)) {
            self.advance();
            self.skip_terminators();
            return true;
        }
        self.peek().is_some()
    }

    fn fold_sequence(&mut self, first: ArithExpr) -> Result<ArithExpr, Diagnostic> {
        let mut exprs = vec![first];
        while matches!(self.peek(), Some(ATok::Sep) | Some(ATok::Comma)) && self.take_separator() {
            exprs.push(self.parse_expr(0)?);
        }
        if exprs.len() == 1 {
            return Ok(exprs.pop().unwrap());
        }
        Ok(ArithExpr::new(ArithExprKind::Comma(exprs), self.span))
    }

    fn parse_prefix(&mut self) -> Result<ArithExpr, Diagnostic> {
        // DD#94: an operand is still owed here — a binary operator or `=` is
        // pending — so a *terminator* is a line continuation, not a break.
        // A `,` is not: it separates, and `1 + , 2` is a missing operand.
        self.skip_terminators();
        match self.peek().cloned() {
            Some(ATok::PlusPlus) => self.parse_pre_incdec(true),
            Some(ATok::MinusMinus) => self.parse_pre_incdec(false),
            Some(ATok::Minus) => self.parse_unary(IrUnaryArithOp::Neg),
            Some(ATok::Plus) => self.parse_unary(IrUnaryArithOp::Pos),
            Some(ATok::Bang) => self.parse_unary(IrUnaryArithOp::Not),
            Some(ATok::Tilde) => self.parse_unary(IrUnaryArithOp::BitNot),
            _ => self.parse_prefix_atom(),
        }
    }

    /// The braced/subscript atom forms — `${#name}` length, `${a[i]}`/`${m[k]}`
    /// value-import, bare `a[i]` (model B), and `${var:OP…}` (DD#77). Returns
    /// `None` if `tok` is not one of these (the caller handles the rest). Split
    /// out of `parse_prefix_atom` to keep the dispatcher small.
    fn parse_expansion_atom(&mut self, tok: &ATok) -> Option<Result<ArithExpr, Diagnostic>> {
        match tok {
            ATok::BareSubscript(name, idx) => {
                self.advance();
                Some(
                    parse_bare_subscript_index(idx, self.span, self.names).map(|index| {
                        ArithExpr::new(
                            ArithExprKind::Subscript {
                                name: name.clone(),
                                index: Box::new(index),
                            },
                            self.span,
                        )
                    }),
                )
            }
            ATok::ParamExpansion(body) => {
                // `${var:OP…}` — parse the body with the real parameter-expansion
                // parser and import the result as an rvalue value (DD#77). The
                // arithmetic lexer rebuilt `body` from its tokens, so nothing
                // inside it maps back to a column: it reports the expression's.
                self.advance();
                let origin = super::lexer::Origin::Within(self.span.line, self.span.col);
                Some(
                    crate::parse::expr::parse_parameter_expansion(
                        body, self.span, origin, self.names,
                    )
                    .map(|expr| {
                        ArithExpr::new(ArithExprKind::Expansion(Box::new(expr)), self.span)
                    }),
                )
            }
            _ => None,
        }
    }

    /// A bare word in arithmetic that names something the compiler owns is a
    /// **nullary call**, not a variable read: `$(( getpid ))` is `(getpid)`,
    /// exactly as `$(( f ))` already calls a nullary `-> int` function.
    ///
    /// DD#125 is what makes this unambiguous — a compiler-owned name cannot
    /// be bound (SB5092), so a surviving *read* of one can only mean the
    /// intrinsic. Emitting the very node the sexpr form produces is the
    /// point: validate, `type_check` and the transform each see one shape,
    /// so a bare `echo` reports the same SB4030 as `(echo)` and a bare `len`
    /// the same SB4045 arity error. Teaching three passes to special-case
    /// `ArithExpr::Var` separately would have been three lists for one
    /// question, which is exactly how the sexpr denotation rule rotted.
    ///
    /// The lookahead is load-bearing. An assignment target or a `++`/`--`
    /// operand is not a read, and `try_assignment`/`try_postfix` match on
    /// `Var`; leaving those as `Var` keeps `(( getpid = 5 ))` on SB5092
    /// rather than a parse error about a stray `=`.
    fn bare_word_atom(&self, name: String) -> ArithExpr {
        let assignable = match self.peek() {
            Some(tok) => {
                assign_op_for(tok).is_some() || matches!(tok, ATok::PlusPlus | ATok::MinusMinus)
            }
            None => false,
        };
        if !assignable && crate::resolve::arith_denotation(&name).is_some() {
            return ArithExpr::new(ArithExprKind::FuncCall { name, args: vec![] }, self.span);
        }
        ArithExpr::new(ArithExprKind::Var(name), self.span)
    }

    /// Atoms and operands: literals, variables, parenthesised forms. An
    /// out-of-range `BadNum` is rejected here (SB4026); the `-i64::MIN`
    /// case is folded earlier by the unary-neg peephole in `parse_unary`.
    fn parse_prefix_atom(&mut self) -> Result<ArithExpr, Diagnostic> {
        let tok = self.peek().cloned();
        if let Some(result) = tok.as_ref().and_then(|tok| self.parse_expansion_atom(tok)) {
            return result;
        }
        match tok {
            Some(ATok::Num(n)) => {
                self.advance();
                Ok(ArithExpr::new(ArithExprKind::Literal(n), self.span))
            }
            Some(ATok::Var(name)) => {
                self.advance();
                Ok(self.bare_word_atom(name))
            }
            Some(ATok::DollarVar(name)) => {
                self.advance();
                Ok(dollar_var_atom(name, self.span))
            }
            Some(ATok::LParen) => self.parse_lparen_form(),
            Some(ATok::BadNum(s)) => {
                self.advance();
                Err(arith_range_error(self.span, &s))
            }
            Some(ATok::BadLit(s)) => {
                self.advance();
                Err(arith_bad_literal_error(self.span, &s))
            }
            Some(tok @ ATok::UnterminatedBrace(_)) => Err(Diagnostic::error_at(
                self.span.line,
                self.span.col,
                "SB4057",
                format!(
                    "unterminated `${{` in arithmetic: `{}` — expected `}}`",
                    atok_to_text(&tok)
                ),
            )),
            // An operand is owed here. Recovering silently to 0 turned a
            // malformed expression into a *wrong answer* rather than an error:
            // `$(( 1 +* 2 ))` became 0 and `$(( 1 + ))` became 1, both of which
            // bash rejects outright. Both cases are now a hard SB4020.
            Some(tok) => Err(arith_error(
                self.span,
                format!(
                    "expected an operand in arithmetic expression, found `{}`",
                    atok_to_text(&tok)
                ),
            )),
            None => Err(arith_error(
                self.span,
                "arithmetic expression ends where an operand is expected".to_string(),
            )),
        }
    }

    /// `++var` / `--var` — pre-increment or pre-decrement. The
    /// `++`/`--` token is at `self.pos`; consumes both it and the
    /// following `Var`.
    fn parse_pre_incdec(&mut self, inc: bool) -> Result<ArithExpr, Diagnostic> {
        self.advance();
        let Some(ATok::Var(name)) = self.peek().cloned() else {
            let op = if inc { "++" } else { "--" };
            return Err(arith_error(
                self.span,
                format!("expected variable after {op}"),
            ));
        };
        self.advance();
        Ok(ArithExpr::new(
            ArithExprKind::PreIncDec { var: name, inc },
            self.span,
        ))
    }

    /// `-x` / `+x` / `!x` / `~x` — unary arithmetic. The operator
    /// token is at `self.pos`; consumes it and parses the operand at
    /// precedence 25 (binds tighter than any binary).
    fn parse_unary(&mut self, op: IrUnaryArithOp) -> Result<ArithExpr, Diagnostic> {
        self.advance();
        // i64::MIN peephole (Policy A): the bare literal 9223372036854775808
        // is i64::MAX+1 (out of range as BadNum), but `-9223372036854775808`
        // is the valid i64::MIN. Fold it here so i64::MIN is expressible as
        // an arith literal (matches bash; the arith lexer splits the `-`).
        if matches!((op, self.peek()),
            (IrUnaryArithOp::Neg, Some(ATok::BadNum(s))) if s == "9223372036854775808")
        {
            self.advance();
            return Ok(ArithExpr::new(ArithExprKind::Literal(i64::MIN), self.span));
        }
        let operand = self.parse_expr(25)?;
        Ok(ArithExpr::new(
            ArithExprKind::UnaryOp {
                op,
                operand: Box::new(operand),
            },
            self.span,
        ))
    }

    /// `(...)` — a DD#58 call `(name args...)` or ordinary grouping. The
    /// opening `(` is at `self.pos`; consumes through the matching `)`.
    fn parse_lparen_form(&mut self) -> Result<ArithExpr, Diagnostic> {
        self.advance();
        if let Some(call) = self.try_parse_sexpr()? {
            return Ok(call);
        }
        let expr = self.parse_expr(0)?;
        self.expect(&ATok::RParen)?;
        Ok(ArithExpr::new(
            ArithExprKind::Paren(Box::new(expr)),
            self.span,
        ))
    }

    /// DD#58 rule 9: the first token decides. A group that starts with the
    /// name of a function or an intrinsic is a call, whatever follows, so
    /// `(f - 1)` is a malformed call rather than a subtraction; `((f) - 1)` is
    /// the subtraction. A group that starts with any other name is grouping,
    /// unless grouping cannot mean it: `(x)`, or `x` written beside an
    /// operand. Those stay calls, so validation names the unknown function
    /// (SB5011). A group owes its content, so a terminator before the name is
    /// DD#94 trivia, a `;` as much as a line break: `(; f 1)` is `(f 1)`.
    fn try_parse_sexpr(&mut self) -> Result<Option<ArithExpr>, Diagnostic> {
        self.skip_terminators();
        let Some(ATok::Var(name)) = self.peek().cloned() else {
            return Ok(None);
        };
        let callee = self.names.is_callee(&name);
        if !callee && !self.opens_unknown_call() {
            return Ok(None);
        }
        self.advance();
        if callee && self.runs_on() {
            return Err(self.name_glue_error(&name));
        }
        let args = self.parse_call_args(&name)?;
        self.expect(&ATok::RParen)?;
        Ok(Some(ArithExpr::new(
            ArithExprKind::FuncCall { name, args },
            self.span,
        )))
    }

    /// Whether a group that starts with a name that is not a function is
    /// still a call: the name alone, or the name beside an operand.
    fn opens_unknown_call(&self) -> bool {
        self.tokens
            .get(self.pos + 1)
            .is_some_and(|tok| *tok == ATok::RParen || is_operand_start(tok))
    }

    /// Whether the token at `pos` is written against the one before it and
    /// continues the same word. A `)`, a separator or a `,` may touch anything
    /// without joining it.
    fn runs_on(&self) -> bool {
        self.glued(self.pos) && !matches!(self.peek(), Some(ATok::RParen | ATok::Sep | ATok::Comma))
    }

    /// Whether token `i` is written against token `i - 1`. Tokenizing drops
    /// whitespace; the byte ranges keep it.
    fn glued(&self, i: usize) -> bool {
        i > 0 && i < self.spans.len() && self.spans[i].0 == self.spans[i - 1].1
    }

    /// SB4020: a call's name runs into what follows it, as in `(f-1)` or
    /// `(f$x)`. Whitespace separates a call's name and its arguments.
    fn name_glue_error(&self, name: &str) -> Diagnostic {
        let next = atok_to_text(&self.tokens[self.pos]);
        arith_error(
            self.span,
            format!(
                "in a call, the function name is followed by a space or `)`, but \
                 `{name}` is followed by `{next}` — write `({name} ARG …)` to call \
                 it, or `(({name}) …)` to use its result"
            ),
        )
    }

    /// A call's arguments, up to its `)`. The name is the token before `pos`.
    fn parse_call_args(&mut self, name: &str) -> Result<Vec<ArithExpr>, Diagnostic> {
        let call_start = self.pos - 1;
        let mut args = Vec::new();
        while self.at_call_arg(name)? {
            args.push(self.parse_call_arg(name, call_start, args.len())?);
        }
        Ok(args)
    }

    /// Skip line breaks between arguments, and report whether another
    /// argument follows. Whitespace separates arguments; `;` and `,` do not.
    fn at_call_arg(&mut self, name: &str) -> Result<bool, Diagnostic> {
        while self.peek() == Some(&ATok::Sep) && !self.at_semicolon() {
            self.advance();
        }
        match self.peek() {
            None | Some(ATok::RParen) => Ok(false),
            Some(ATok::Sep) => Err(arith_error(
                self.span,
                format!(
                    "`;` cannot separate call arguments — separate them with \
                     spaces: `({name} ARG ARG …)`"
                ),
            )),
            Some(ATok::Comma) => Err(arith_error(
                self.span,
                format!(
                    "call arguments are separated by spaces, not `,` — write \
                     `({name} ARG ARG …)`"
                ),
            )),
            Some(_) => Ok(true),
        }
    }

    /// Whether the separator at `pos` was written as `;` rather than as a
    /// newline.
    fn at_semicolon(&self) -> bool {
        self.spans
            .get(self.pos)
            .is_some_and(|&(start, _)| self.src.as_bytes()[start] == b';')
    }

    /// One call argument, which is one value (DD#58 rule 9): an operand, or a
    /// number with its `-` written against it. Anything more is an
    /// expression, and an expression argument is parenthesized: `(f (n-1))`.
    /// `nargs` counts the arguments before this one.
    fn parse_call_arg(
        &mut self,
        name: &str,
        call_start: usize,
        nargs: usize,
    ) -> Result<ArithExpr, Diagnostic> {
        let start = self.pos;
        let arg = match self.peek() {
            Some(ATok::Minus) if self.signed_literal_follows() => {
                self.parse_unary(IrUnaryArithOp::Neg)?
            }
            Some(tok) if is_operand_start(tok) => self.parse_prefix_atom()?,
            _ => return Err(self.call_arg_error(name, call_start, nargs)),
        };
        if self.runs_on() {
            return Err(self.not_one_value(name, nargs, start, self.pos));
        }
        Ok(arg)
    }

    /// Whether the `-` at `pos` is the sign of a number written against it.
    fn signed_literal_follows(&self) -> bool {
        self.glued(self.pos + 1)
            && matches!(
                self.tokens.get(self.pos + 1),
                Some(ATok::Num(_) | ATok::BadNum(_) | ATok::BadLit(_))
            )
    }

    /// SB4020 at a token that cannot start an argument. Written against what
    /// follows it, it starts an expression (`(f -x)`); standing alone, it is
    /// an operator where an argument belongs (`(f - 1)`), or where the call
    /// is already complete (`(random % 6)`).
    fn call_arg_error(&self, name: &str, call_start: usize, nargs: usize) -> Diagnostic {
        if let Some(complete) = self.complete_call_error(name, call_start, nargs) {
            return complete;
        }
        if self.word_end(self.pos) > self.pos + 1 {
            return self.not_one_value(name, nargs, self.pos, self.pos);
        }
        if let Some(complaint) = word_operand_complaint(name, nargs) {
            return self.word_operand_error(complaint);
        }
        let tok = &self.tokens[self.pos];
        arith_error(
            self.span,
            format!(
                "expected an argument for `{name}`, found `{}` — an argument is a \
                 number, a variable or a parenthesized expression{}",
                atok_to_text(tok),
                result_hint(name, tok, nargs == 0)
            ),
        )
    }

    /// SB4020 at a binary operator after an intrinsic call that takes no more
    /// arguments, as in `(random % 6)` or `(strlen $s + 1)`: the operator was
    /// meant for the call's result. `None` for any other token, and for a call
    /// that could take another argument, which includes every user function;
    /// its arity is not known while parsing.
    fn complete_call_error(
        &self,
        name: &str,
        call_start: usize,
        nargs: usize,
    ) -> Option<Diagnostic> {
        let arity = crate::ssa::value_intrinsic_arity(name)?;
        let tok = &self.tokens[self.pos];
        if nargs < *arity.end() || binary_op_for(tok).is_none() {
            return None;
        }
        let call = self.src[self.spans[call_start].0..self.spans[self.pos - 1].1].trim_end();
        Some(arith_error(
            self.span,
            format!(
                "`{name}` takes {}, so `{}` cannot follow `{call}` in the call — to \
                 use its result, write `(({call}) {} …)`",
                crate::ssa::arity_phrase(&arity),
                atok_to_text(tok),
                atok_to_text(tok)
            ),
        ))
    }

    /// SB4045 for an operand of `len` or `strlen` that is not one word: the
    /// complaint validation gives the same operand in parentheses.
    fn word_operand_error(&self, complaint: &str) -> Diagnostic {
        Diagnostic::error_at(
            self.span.line,
            self.span.col,
            "SB4045",
            complaint.to_string(),
        )
    }

    /// SB4020: the source word from token `start` is more than one value.
    /// `trigger` is where it stopped being one: an operand there means two
    /// values written together; anything else means an expression. An operand
    /// of `len` or `strlen` is one word, never an expression (DD#58 rule 9),
    /// so it gets SB4045 instead.
    fn not_one_value(&self, name: &str, nargs: usize, start: usize, trigger: usize) -> Diagnostic {
        if let Some(complaint) = word_operand_complaint(name, nargs) {
            return self.word_operand_error(complaint);
        }
        let end = self.word_end(start);
        let word = &self.src[self.spans[start].0..self.spans[end - 1].1];
        let advice = if self.tokens[start..end].iter().any(is_write_token) {
            "an assignment or `++`/`--` cannot supply an argument".to_string()
        } else if is_operand_start(&self.tokens[trigger]) {
            "separate arguments with spaces".to_string()
        } else {
            format!("wrap an expression in parentheses: `({word})`")
        };
        arith_error(
            self.span,
            format!("call argument `{word}` is not a single value — {advice}"),
        )
    }

    /// The end (exclusive) of the source word that starts at token `start`:
    /// the tokens written against it, and anything inside parentheses it
    /// opens.
    fn word_end(&self, start: usize) -> usize {
        let mut depth = word_depth_after(&self.tokens[start], 0).unwrap_or(0);
        let mut end = start + 1;
        while let Some(next) = self.word_step(end, depth) {
            depth = next;
            end += 1;
        }
        end
    }

    /// The parenthesis depth after token `i` if it continues the word, or
    /// `None` where the word ends.
    fn word_step(&self, i: usize, depth: usize) -> Option<usize> {
        if depth == 0 && !self.glued(i) {
            return None;
        }
        word_depth_after(self.tokens.get(i)?, depth)
    }
}

/// Whether `tok` begins an operand. A call argument is one (DD#58 rule 9), and
/// a name that is not a function still opens a call when written beside one.
///
/// The subscript and parameter-expansion forms are operands. Leaving them out
/// once made SB4035 recommend `${a[i]}` and then SB4020 reject it inside
/// `(strlen …)`.
///
/// A malformed operand (`BadLit`, `BadNum`, `UnterminatedBrace`) is included so
/// that it raises its own diagnostic, as it does in every other operand
/// position (DD#72), rather than a complaint about the call. The set equals
/// `parse_prefix_atom`'s operand arms.
fn is_operand_start(tok: &ATok) -> bool {
    matches!(
        tok,
        ATok::Num(_)
            | ATok::Var(_)
            | ATok::DollarVar(_)
            | ATok::LParen
            | ATok::BareSubscript(_, _)
            | ATok::ParamExpansion(_)
            | ATok::BadLit(_)
            | ATok::BadNum(_)
            | ATok::UnterminatedBrace(_)
    )
}

/// Whether `tok` writes: `++`, `--` or an assignment operator.
fn is_write_token(tok: &ATok) -> bool {
    matches!(tok, ATok::PlusPlus | ATok::MinusMinus) || assign_op_for(tok).is_some()
}

/// The parenthesis depth after `tok` in a call argument's source word, or
/// `None` where the word ends: at a `)` it did not open, or at a separator or
/// a `,` outside its parentheses.
fn word_depth_after(tok: &ATok, depth: usize) -> Option<usize> {
    match tok {
        ATok::LParen => Some(depth + 1),
        ATok::RParen => depth.checked_sub(1),
        ATok::Sep | ATok::Comma if depth == 0 => None,
        _ => Some(depth),
    }
}

/// SB4045's complaint for the operand position of `len` or `strlen`, which
/// takes one word; `None` for any other callee, and for a later argument,
/// which is an arity mistake rather than an operand one.
fn word_operand_complaint(name: &str, nargs: usize) -> Option<&'static str> {
    if nargs > 0 {
        return None;
    }
    crate::ssa::word_operand_complaint(name)
}

/// For `(f - 1)`: an operator in place of a call's first argument may have
/// been meant for the call's result.
fn result_hint(name: &str, tok: &ATok, first: bool) -> String {
    if !first || binary_op_for(tok).is_none() {
        return String::new();
    }
    format!(
        "; to use the result of `{name}`, write `(({name}) {} …)`",
        atok_to_text(tok)
    )
}

// ── Lowering helpers ──────────────────────────────────────────────────

/// Map a token to its binary operator + Pratt binding power.
/// Returned tuple is `(op, (left_bp, right_bp))`.
fn binary_op_for(tok: &ATok) -> Option<(IrArithOp, (u8, u8))> {
    Some(match tok {
        ATok::PipePipe => (IrArithOp::Or, (3, 4)),
        ATok::AmpAmp => (IrArithOp::And, (5, 6)),
        ATok::Pipe => (IrArithOp::BitOr, (7, 8)),
        ATok::Caret => (IrArithOp::BitXor, (9, 10)),
        ATok::Amp => (IrArithOp::BitAnd, (11, 12)),
        ATok::EqEq => (IrArithOp::Eq, (13, 14)),
        ATok::BangEq => (IrArithOp::Ne, (13, 14)),
        ATok::Lt => (IrArithOp::Lt, (15, 16)),
        ATok::LtEq => (IrArithOp::Le, (15, 16)),
        ATok::Gt => (IrArithOp::Gt, (15, 16)),
        ATok::GtEq => (IrArithOp::Ge, (15, 16)),
        ATok::LtLt => (IrArithOp::Shl, (17, 18)),
        ATok::GtGt => (IrArithOp::Shr, (17, 18)),
        ATok::Plus => (IrArithOp::Add, (19, 20)),
        ATok::Minus => (IrArithOp::Sub, (19, 20)),
        ATok::Star => (IrArithOp::Mul, (21, 22)),
        ATok::Slash => (IrArithOp::Div, (21, 22)),
        ATok::Percent => (IrArithOp::Mod, (21, 22)),
        ATok::StarStar => (IrArithOp::Pow, (24, 23)), // right-associative
        _ => return None,
    })
}

/// Map a token to its assignment operator. The outer Option distinguishes
/// "not an assignment" from "is an assignment". The inner Option is the
/// compound operator: `None` for plain `=`, `Some(op)` for `+=`, `*=`, etc.
fn assign_op_for(tok: &ATok) -> Option<Option<IrArithOp>> {
    Some(match tok {
        ATok::Eq => None,
        ATok::PlusEq => Some(IrArithOp::Add),
        ATok::MinusEq => Some(IrArithOp::Sub),
        ATok::StarEq => Some(IrArithOp::Mul),
        ATok::SlashEq => Some(IrArithOp::Div),
        ATok::PercentEq => Some(IrArithOp::Mod),
        ATok::AmpEq => Some(IrArithOp::BitAnd),
        ATok::PipeEq => Some(IrArithOp::BitOr),
        ATok::CaretEq => Some(IrArithOp::BitXor),
        ATok::LtLtEq => Some(IrArithOp::Shl),
        ATok::GtGtEq => Some(IrArithOp::Shr),
        _ => return None,
    })
}

fn arith_assign_stmt(
    name: &str,
    index: Option<Expr>,
    op: AssignOp,
    value: ArithExpr,
    span: Span,
) -> Statement {
    Statement::new(
        StmtKind::Assignment(Assignment {
            name: name.to_string(),
            index,
            op,
            value: Expr::new(ExprKind::Arithmetic(Box::new(value)), span),
        }),
        span,
    )
}

/// `v op= e` and `v++` are both a read of the variable combined with an
/// operand, so they share one shape.
fn binop_on_var(var: &str, op: IrArithOp, right: Box<ArithExpr>) -> ArithExpr {
    ArithExpr::generated(ArithExprKind::BinOp {
        left: Box::new(ArithExpr::generated(ArithExprKind::Var(var.to_string()))),
        op,
        right,
    })
}

/// Lower a mutating arithmetic expression to a Statement.
///
/// **Total over `ArithExpr` on purpose — do not add a wildcard.**
/// `lower_arith_command` routes only `ArithKind::Mutation` here, and
/// `classify_arith_expr` answers `Mutation` for exactly the seven variants
/// handled below. Naming the other nine makes a *new* `ArithExpr` variant a
/// compile error here rather than a silent one: the arm used to be `_ =>`
/// lowering any unexpected shape to `ArithTest`, which evaluates its operand
/// and discards it — a mutation that quietly stopped mutating.
fn lower_arith_mutation_structured(expr: &ArithExpr, span: Span) -> Statement {
    match expr {
        ArithExpr {
            kind: ArithExprKind::Assign { var, value },
            ..
        } => arith_assign_stmt(var, None, AssignOp::Set, (**value).clone(), span),
        ArithExpr {
            kind: ArithExprKind::CompoundAssign { var, op, value },
            ..
        } => arith_assign_stmt(
            var,
            None,
            AssignOp::Set,
            binop_on_var(var, *op, value.clone()),
            span,
        ),
        ArithExpr {
            kind: ArithExprKind::PreIncDec { .. },
            ..
        } => unreachable!("{}", crate::ir::PREFIX_INCDEC_INVARIANT),
        ArithExpr {
            kind: ArithExprKind::PostIncDec { var, inc },
            ..
        } => {
            let op = if *inc { IrArithOp::Add } else { IrArithOp::Sub };
            let step = Box::new(ArithExpr::new(ArithExprKind::Literal(1), span));
            arith_assign_stmt(var, None, AssignOp::Set, binop_on_var(var, op, step), span)
        }
        // Keep the operation until lowering can evaluate and retain the key
        // once. Expanding it to `a[i] = a[i] op v` evaluates `i` twice.
        ArithExpr {
            kind:
                ArithExprKind::SubscriptAssign {
                    name,
                    index,
                    op,
                    value,
                },
            ..
        } => arith_assign_stmt(
            name,
            Some(arith_subscript_index(index, span)),
            op.map_or(AssignOp::Set, AssignOp::Arith),
            (**value).clone(),
            span,
        ),
        ArithExpr {
            kind: ArithExprKind::Comma(exprs),
            ..
        } => arith_comma_group(exprs, span),
        // DD#31 rule 4: parentheses do not give a write a result, so
        // `(( (a=1) ))` is the statement `(( a=1 ))`.
        ArithExpr {
            kind: ArithExprKind::Paren(inner),
            ..
        } => lower_arith_mutation_structured(inner, span),
        ArithExpr {
            kind: ArithExprKind::Literal(_),
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::Var(_),
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::DollarVar(_),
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
            kind: ArithExprKind::FuncCall { .. },
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::Expansion(_),
            ..
        }
        | ArithExpr {
            kind: ArithExprKind::Subscript { .. },
            ..
        } => unreachable!(
            "classify_arith_expr answers Mutation only for Assign, CompoundAssign, \
             PostIncDec, PreIncDec, SubscriptAssign, Comma and a Paren around one, \
             and lower_arith_command routes only Mutation here: {expr:?}"
        ),
    }
}

/// Each part of `(( a=1, b=2 ))` lowers as its own `(( … ))` command.
fn arith_comma_group(exprs: &[ArithExpr], span: Span) -> Statement {
    let stmts: Vec<Statement> = exprs
        .iter()
        .map(|e| lower_arith_command(e.clone(), span))
        .collect();
    Statement::new(
        StmtKind::Group(Group {
            body: stmts.into(),
            origin: GroupOrigin::ArithComma,
        }),
        span,
    )
}

fn arith_subscript_index(index: &ArithExpr, span: Span) -> Expr {
    index
        .quoted_subscript_key()
        .cloned()
        .unwrap_or_else(|| Expr::new(ExprKind::Arithmetic(Box::new(index.clone())), span))
}

/// Lower a test/comparison arithmetic expression to a Statement.
fn lower_arith_test_structured(expr: &ArithExpr, span: Span) -> Statement {
    Statement::new(StmtKind::ArithTest(Box::new(expr.clone())), span)
}

// ── Content collection ────────────────────────────────────────────────

/// Collect raw arithmetic content as a string (for C-style for loops
/// where we need to split on `;` before parsing).
pub fn collect_arith_content_raw(scanner: &mut Scanner, span: Span) -> Result<String, Diagnostic> {
    collect_arith_content(scanner, span)
}

/// Collect raw content between the opening (( or $(( and closing )).
/// Respects nesting of (( )) and ( ).
fn collect_arith_content(scanner: &mut Scanner, span: Span) -> Result<String, Diagnostic> {
    let collected = scan_arith_content(scanner);
    if !collected.closed {
        return Err(arith_error(
            span,
            "unterminated arithmetic — expected `))`. Note a `#` comment runs to \
             the end of its line, so a `))` after one is part of the comment"
                .to_string(),
        ));
    }
    Ok(collected.content)
}

pub(super) struct CollectedArith {
    pub content: String,
    pub closed: bool,
}

/// Shared by ordinary arithmetic and the scanner's double-quoted interpolation.
/// Closing parentheses stay individual: in `)))`, the first may close a group
/// and the remaining two close the arithmetic construct.
/// Preserve physical token adjacency: a shell token boundary can split `!=`.
/// Preserve every gap too, as one space: a call's arguments are told apart by
/// whitespace (DD#58 rule 9), so `(f (a))` must not collapse to `(f(a))`.
pub(super) fn scan_arith_content(scanner: &mut Scanner) -> CollectedArith {
    let mut content = String::new();
    let mut depth = 2i32;

    // Scan the body in arithmetic mode so `<<` lexes as left-shift, not a
    // heredoc (bug-arith-left-shift-heredoc). Set before the first peek so
    // the leading content token is tokenized in arith mode.
    scanner.enter_arith();
    while !scanner.at_eof() {
        let tok = scanner.peek().clone();
        push_gap(scanner, &mut content);
        if step_arith_collect(scanner, &tok.token, &mut content, &mut depth) {
            break;
        }
    }
    scanner.exit_arith();

    CollectedArith {
        content,
        closed: depth == 0,
    }
}

/// Push a gap before the next token as one space, if it keeps one.
fn push_gap(scanner: &mut Scanner, content: &mut String) {
    if keeps_gap(content) && !scanner.next_is_adjacent() {
        content.push(' ');
    }
}

/// Whether a gap before the next token is kept: not at the start, where it
/// has nothing to separate, nor after another gap.
fn keeps_gap(content: &str) -> bool {
    !content.is_empty() && !content.ends_with(char::is_whitespace)
}

/// One iteration of collect_arith_content. Mutates `content` and `depth`;
/// returns true when the outer `))` delimiter has been consumed.
fn step_arith_collect(
    scanner: &mut Scanner,
    tok: &Tok,
    content: &mut String,
    depth: &mut i32,
) -> bool {
    match tok {
        Tok::DblParen => step_open_paren(scanner, content, depth, "(("),
        Tok::DollarDblParen => step_open_paren(scanner, content, depth, "$(("),
        Tok::LParen => {
            *depth += 1;
            content.push('(');
            scanner.next();
            false
        }
        Tok::RParen => step_rparen(scanner, content, depth),
        _ => step_default_token(scanner, tok, content),
    }
}

/// Opening `((` or `$((` — increment depth, append the text.
fn step_open_paren(
    scanner: &mut Scanner,
    content: &mut String,
    depth: &mut i32,
    text: &str,
) -> bool {
    *depth += 2;
    content.push_str(text);
    scanner.next();
    false
}

/// Close an inner group, or consume the two adjacent outer closes.
/// An unmatched single close stays in the text for the arithmetic diagnostic.
fn step_rparen(scanner: &mut Scanner, content: &mut String, depth: &mut i32) -> bool {
    scanner.next();
    if *depth > 2 {
        *depth -= 1;
    } else if scanner.next_is_adjacent() && matches!(scanner.peek().token, Tok::RParen) {
        scanner.next();
        *depth = 0;
        return true;
    }
    content.push(')');
    false
}

fn step_default_token(scanner: &mut Scanner, tok: &Tok, content: &mut String) -> bool {
    let text = match tok {
        Tok::SingleQuoted(_) | Tok::DoubleQuoted(_) | Tok::AnsiCQuoted(_) | Tok::Backtick => {
            let span = scanner.peek().span;
            scanner.source_slice(span.start, span.end).to_string()
        }
        _ => tok_to_text(tok),
    };
    content.push_str(&text);
    scanner.next();
    false
}

/// Convert a token back to source text for arithmetic content collection.
///
/// The match is deliberately exhaustive (DD#116, totality). It used to end in
/// `_ => String::new()`, which silently *deleted* 35 of the 59 token kinds
/// from the collected text: the re-lexer never saw them, so `(( x = 1 done ))`
/// collapsed to `x = 1` and compiled, where bash reports a syntax error. A new
/// `Tok` variant must be a compile error here, not another silent drop.
///
/// Only two renderings are empty, and both are deliberate: a comment is
/// trivia (DD#94 — comments are trivia inside `(( ))`, a deliberate
/// divergence from bash), and `Eof` has no source text. Neither token
/// actually reaches here today — the scanner strips comments and the collect
/// loop stops at EOF — but both arms state the *specified* rule rather than
/// the shape the current scanner happens to deliver (DD#116, property 3).
///
/// Quoted tokens retain their original source in `step_default_token`:
/// rebuilding decoded parts would lose interpolation or decode C escapes twice.
/// So does a backtick, whose token holds no text.
///
/// **Total over `Tok` on purpose — do not add a wildcard.**
fn tok_to_text(tok: &Tok) -> String {
    match tok {
        // Keywords. The spellings live in `keyword_to_str`, the single
        // reserved-word list. This arm enumerates the variants so a new
        // keyword is still a compile error here, but it must not restate the
        // text: the one time that list was duplicated the two copies drifted,
        // `Tok::Str` went missing from both, and the bare word `str` failed to
        // lower in every word context (journal 347).
        Tok::If
        | Tok::Then
        | Tok::Else
        | Tok::Elif
        | Tok::Fi
        | Tok::While
        | Tok::Until
        | Tok::Do
        | Tok::Done
        | Tok::For
        | Tok::In
        | Tok::Case
        | Tok::Esac
        | Tok::Fn
        | Tok::Function
        | Tok::Str
        | Tok::Int
        | Tok::Const
        | Tok::Array
        | Tok::Map
        | Tok::Attest
        | Tok::End
        | Tok::Exit
        | Tok::Err => keyword_to_str(tok)
            .expect("every variant in this arm is in keyword_to_str's domain")
            .to_string(),
        // Operators and punctuation.
        Tok::Pipe => "|".to_string(),
        Tok::AndAnd => "&&".to_string(),
        Tok::OrOr => "||".to_string(),
        Tok::Amp => "&".to_string(),
        Tok::Semi => ";".to_string(),
        // DD#94: newlines are separators inside `(( ))`, so the raw
        // collector must preserve them for the arith re-lexer.
        Tok::Newline => "\n".to_string(),
        Tok::LBrace => "{".to_string(),
        Tok::RBrace => "}".to_string(),
        // Parens never arrive here. `step_arith_collect` intercepts all four
        // *before* `step_default_token` (the sole caller of this function),
        // because rendering them is depth-sensitive: `))` emits nothing when
        // it closes the expression, rather than being content.
        // A plain spelling here would be a second,
        // already-disagreeing answer to that question (DD#116, rival). The
        // arms stay so a new token is still a compile error (property 2).
        Tok::LParen | Tok::RParen | Tok::DollarDblParen | Tok::DblParen => {
            unreachable!("paren tokens are handled by step_arith_collect, not tok_to_text")
        }
        Tok::Bang => "!".to_string(),
        Tok::Dash => "-".to_string(),
        Tok::DblBracketOpen => "[[".to_string(),
        Tok::DblBracketClose => "]]".to_string(),
        // Assignment.
        Tok::Eq => "=".to_string(),
        Tok::PlusAssign => "+=".to_string(),
        // Redirects.
        Tok::HereString => "<<<".to_string(),
        Tok::DblGt => ">>".to_string(),
        Tok::GtAmp => ">&".to_string(),
        Tok::LtAmp => "<&".to_string(),
        Tok::LtGt => "<>".to_string(),
        Tok::AmpGt => "&>".to_string(),
        Tok::Gt => ">".to_string(),
        Tok::Lt => "<".to_string(),
        // Terminators. `for (( ;; ))` reaches the arith parser through this
        // arm, as a run of bare separators.
        Tok::DblSemi => ";;".to_string(),
        // Literals and values.
        Tok::Word(w) => w.clone(),
        Tok::SingleQuoted(_) | Tok::DoubleQuoted(_) | Tok::AnsiCQuoted(_) => {
            unreachable!("quoted tokens retain their source in step_default_token")
        }
        // Its source reaches the arithmetic lexer, which refuses the backtick
        // itself (SB5076, `arith_bad_literal_error`).
        Tok::Backtick => {
            unreachable!("a backtick retains its source in step_default_token")
        }
        // Expansions.
        Tok::Dollar(v) => format!("${}", v),
        Tok::DollarBrace(c) => format!("${{{}}}", c),
        Tok::DollarParen => "$(".to_string(),
        // Deliberately empty: trivia, and end-of-input.
        Tok::Comment(_) => String::new(),
        Tok::Eof => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_text_for_trivia_and_end_is_empty() {
        assert_eq!(tok_to_text(&Tok::Comment("not expression text".into())), "");
        assert_eq!(tok_to_text(&Tok::Eof), "");
    }

    // The scanner's deferred lexical error masks this raw API's result at the CLI.
    #[test]
    fn raw_arithmetic_rejects_an_unterminated_braced_operand() {
        for input in ["${x", "1 + ${x", "${x:-${y}"] {
            let diagnostic =
                parse_arith_str(input, Span::new(7, 11), &FnNames::default()).unwrap_err();
            assert_eq!(diagnostic.code, "SB4057");
            assert!(diagnostic
                .message
                .contains("unterminated `${` in arithmetic:"));
            assert!(diagnostic.message.contains("expected `}`"));
            assert_eq!((diagnostic.line, diagnostic.col), (7, 11));
        }
    }

    /// `++x`. `reject_prefix_incdec` raises SB4020 at both arith entry
    /// points, so `ArithExpr::PreIncDec` never reaches a later pass. These
    /// call the three accessors in this file directly with the node the parser
    /// would never hand them. A test that stops panicking means the parser
    /// has a hole.
    fn prefix_incdec() -> ArithExpr {
        ArithExpr::generated(ArithExprKind::PreIncDec {
            var: "x".into(),
            inc: true,
        })
    }

    #[test]
    #[should_panic(expected = "prefix ++/-- never survives the parser")]
    fn classify_arith_expr_rejects_prefix_incdec() {
        let _ = classify_arith_expr(&prefix_incdec());
    }

    #[test]
    #[should_panic(expected = "prefix ++/-- never survives the parser")]
    fn lower_arith_mutation_structured_rejects_prefix_incdec() {
        let _ = lower_arith_mutation_structured(&prefix_incdec(), Span::new(1, 1));
    }

    /// `parse_arith_slot` runs `parse_arith_str`, whose whole-tree
    /// `reject_prefix_incdec` returns first, so the nested-mutation check
    /// never meets one.
    #[test]
    #[should_panic(expected = "prefix ++/-- never survives the parser")]
    fn reject_nested_mutation_rejects_prefix_incdec() {
        let _ = reject_nested_mutation(&prefix_incdec(), Span::new(1, 1));
    }

    #[test]
    #[should_panic(expected = "prefix ++/-- never survives the parser")]
    fn is_arith_boolean_rejects_prefix_incdec() {
        let _ = is_arith_boolean(&prefix_incdec());
    }

    /// `(( (n > 5, n > 0) ))` is SB4020, and a condition's top-level comma
    /// reaches the classifier only as its final part. A test that stops
    /// panicking means a nested comma parses, and its prelude goes unchecked.
    #[test]
    #[should_panic(expected = "a comma stands only at the top of an arithmetic expression")]
    fn is_arith_boolean_rejects_a_comma() {
        let comparison = |op| {
            ArithExpr::generated(ArithExprKind::BinOp {
                left: Box::new(ArithExpr::generated(ArithExprKind::Var("n".into()))),
                op,
                right: Box::new(ArithExpr::generated(ArithExprKind::Literal(0))),
            })
        };
        let comma =
            ArithExprKind::Comma(vec![comparison(IrArithOp::Gt), comparison(IrArithOp::Lt)]);
        let _ = is_arith_boolean(&ArithExpr::generated(ArithExprKind::Paren(Box::new(
            ArithExpr::generated(comma),
        ))));
    }

    /// `lower_arith_command` routes only `ArithKind::Mutation` into
    /// `lower_arith_mutation_structured`. These are the non-mutation shapes:
    /// `classify_arith_expr` answers `Comparison` or `Test` for every one, so
    /// none can arrive. The arm used to be `_ =>`, silently lowering them to
    /// `ArithTest` — a mutation that evaluates its operand and discards it. A
    /// test that stops panicking means the classifier and the lowering have
    /// drifted apart. A `Paren` around a non-mutation reaches the same ICE
    /// through the lowering's own recursion, as its classification does.
    #[test]
    fn lower_arith_mutation_rejects_every_non_mutation_shape() {
        let shapes = [
            ArithExpr::generated(ArithExprKind::Literal(1)),
            ArithExpr::generated(ArithExprKind::Var("x".into())),
            ArithExpr::generated(ArithExprKind::DollarVar("x".into())),
            ArithExpr::generated(ArithExprKind::BinOp {
                left: Box::new(ArithExpr::generated(ArithExprKind::Literal(1))),
                op: IrArithOp::Add,
                right: Box::new(ArithExpr::generated(ArithExprKind::Literal(2))),
            }),
            ArithExpr::generated(ArithExprKind::Paren(Box::new(ArithExpr::generated(
                ArithExprKind::Literal(1),
            )))),
            ArithExpr::generated(ArithExprKind::Subscript {
                name: "a".into(),
                index: Box::new(ArithExpr::generated(ArithExprKind::Literal(0))),
            }),
            ArithExpr::generated(ArithExprKind::FuncCall {
                name: "f".into(),
                args: vec![],
            }),
            ArithExpr::generated(ArithExprKind::Ternary {
                cond: Box::new(ArithExpr::generated(ArithExprKind::Literal(1))),
                true_val: Box::new(ArithExpr::generated(ArithExprKind::Literal(2))),
                false_val: Box::new(ArithExpr::generated(ArithExprKind::Literal(3))),
            }),
        ];
        for shape in shapes {
            assert_ne!(
                classify_arith_expr(&shape),
                ArithKind::Mutation,
                "{shape:?} must not classify as a mutation"
            );
            let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                lower_arith_mutation_structured(&shape, Span::new(1, 1))
            }));
            let err = caught.expect_err("a non-mutation shape must ICE here");
            let msg = err
                .downcast_ref::<&'static str>()
                .map(|s| (*s).to_string())
                .or_else(|| err.downcast_ref::<String>().cloned())
                .expect("ICE payload is a string");
            assert!(
                msg.contains("classify_arith_expr answers Mutation only"),
                "ICE must name the invariant that guarantees it, got: {msg}"
            );
        }
    }

    /// `step_arith_collect` intercepts all four paren tokens before
    /// `step_default_token` — the sole caller of `tok_to_text` — because
    /// rendering them is depth-sensitive. A spelling here would be a second,
    /// already-disagreeing answer (DD#116, rival). The quoted tokens and the
    /// backtick are taken from source by `step_default_token` itself.
    #[test]
    fn tok_to_text_rejects_intercepted_tokens() {
        for tok in [
            Tok::LParen,
            Tok::RParen,
            Tok::DollarDblParen,
            Tok::DblParen,
            Tok::SingleQuoted("key".into()),
            Tok::DoubleQuoted(Vec::new()),
            Tok::AnsiCQuoted("key".into()),
            Tok::Backtick,
        ] {
            let caught = std::panic::catch_unwind(|| tok_to_text(&tok));
            assert!(caught.is_err(), "{tok:?} should be unreachable here");
        }
    }

    /// The operand and prefix-operator spellings, which neither caller of
    /// `atok_to_text` can currently reach.
    ///
    /// `expect` renders the token it *wanted*, and it is only ever called with
    /// `Colon` or `RParen`. The other caller is `parse_prefix_atom`'s
    /// fallthrough, which sees only what no earlier arm took: `parse_prefix`
    /// consumes the six prefix operators, `skip_terminators` eats every `Sep`,
    /// `parse_expansion_atom` takes the three expansion forms, and the match's
    /// own arms take `Num`/`Var`/`DollarVar`/`LParen`/`BadNum`/`BadLit`.
    ///
    /// That is a property of these two callers, not an invariant any pass
    /// enforces, so these arms are *correct and unexercised* rather than
    /// unreachable by construction — a third caller would need every one. The
    /// spellings are pinned here instead of being deleted or made to ICE.
    ///
    /// The `{:?}` assertion is the one this function exists for: SB4020 used
    /// to format the token with `Debug` and tell people
    /// `found Amp` for a `&` they had typed.
    #[test]
    fn atok_to_text_spells_the_operand_and_prefix_tokens() {
        let cases: [(ATok, &str); 15] = [
            (ATok::Num(42), "42"),
            (
                ATok::BadNum("99999999999999999999".into()),
                "99999999999999999999",
            ),
            (ATok::BadLit("08".into()), "08"),
            (ATok::Var("x".into()), "x"),
            (ATok::DollarVar("x".into()), "$x"),
            (ATok::BareSubscript("a".into(), "0".into()), "a[0]"),
            (ATok::ParamExpansion("x:-7".into()), "${x:-7}"),
            (ATok::PlusPlus, "++"),
            (ATok::MinusMinus, "--"),
            (ATok::Plus, "+"),
            (ATok::Minus, "-"),
            (ATok::Tilde, "~"),
            (ATok::Bang, "!"),
            (ATok::Sep, ";"),
            (ATok::LParen, "("),
        ];
        for (tok, want) in cases {
            let got = atok_to_text(&tok);
            assert_eq!(got, want, "{tok:?} must render as its source spelling");
            assert_ne!(
                got,
                format!("{tok:?}"),
                "a diagnostic must never leak the Rust variant name"
            );
        }
    }
}
