//! Recursive descent parser for sash-native syntax.
//!
//! Produces `ir::Program` directly from tokens — no intermediate CST.
//! Parse-time rejections (SB4001–4024) emit diagnostics immediately.
//! Unknown syntax is a hard error; recovery skips to next terminator.
//!
//! SECURITY: This is the parse-time gate. Every rejected construct
//! produces a diagnostic with an SB* code. Unknown syntax is a hard error.
//! No input can reach IR without passing through `parse_statement_here()`.
//!
//! Structure:
//!   - `parse()` — top-level entry: statement loop with error recovery
//!   - Control flow: parse_if, parse_while, parse_for, parse_case
//!   - Declarations: parse_function, parse_declaration
//!   - Commands: parse_simple_or_assignment, parse_command
//!   - Composition: maybe_wrap_redirects (pipes, list ops, redirects)
//!   - Test expressions: parse_test_expr (recursive descent for [[ ]])
//!   - Postfix rejection: SB4021–4024 on compound commands

use super::arith::{
    collect_arith_content_raw, lower_arith_command, lower_c_style_for, parse_arith_command,
};
use super::error::{backtick_error, parse_error};
use super::expr::{
    is_identifier, keyword_to_str, parse_array_literal, parse_assignment_value, parse_expr,
    parse_operand_word, parse_subscript_index, span_from,
};
use super::lexer::{
    advance_line_col, has_bare_spelling, FnNames, JuxtaposedAfter, LexSpan, Origin, Scanner, Tok,
};
use crate::diagnostic::Diagnostic;
use crate::function_facts::FnClass;
use crate::ir::*;
use crate::legible;

fn take_handler(
    scanner: &mut Scanner,
    program: &mut Program,
    kind: HandlerKind,
    spans: &mut std::collections::BTreeMap<HandlerKind, Span>,
    diags: &mut Vec<Diagnostic>,
) {
    let sp = scanner.peek().span;
    let span = span_from(scanner, sp.start);
    let body = match parse_handler_body(scanner, kind) {
        Ok(body) => body,
        Err(d) => {
            diags.push(d);
            recover(scanner);
            return;
        }
    };
    // A handler body gets the main list's rejected-construct check: without
    // it every dropped operator reached codegen as an ICE.
    for stmt in body.iter() {
        check_rejected(stmt, scanner, diags);
    }
    match spans.get(&kind) {
        Some(prev) => diags.push(parse_error(
            span,
            "SB4055",
            format!(
                "a second `{} {{ }}` block — a program has at most one of each \
                 handler. Merge it with the first (line {}).",
                kind.name(),
                prev.line
            ),
        )),
        None => {
            spans.insert(kind, span);
            *program.handler_mut(kind) = Some(body);
        }
    }
}

/// The scanner's own fatal diagnostics, in report-first order.
///
/// Each of these makes the rest of the parse meaningless, so exactly one is
/// reported and the deferred `diags` are dropped. The order is the order of
/// consequence, not of severity: an unterminated quote swallows the source
/// after it, so anything else the parse turned up is downstream of that one
/// mistake and must not be reported alongside it.
pub(super) fn scanner_fatal(scanner: &Scanner) -> Option<Diagnostic> {
    // An unterminated quote / `${` swallows everything after it, so whatever
    // else the parse turned up is downstream of that one mistake. Report it
    // first and alone (SB4057).
    if let Some((open_at, what)) = scanner.unterminated() {
        let (line, col) = scanner.line_col(open_at);
        return Some(parse_error(
            Span::new(line, col),
            "SB4057",
            format!(
                "unterminated {what} — it is never closed before the end of \
                 the source, so everything after it was read as part of it"
            ),
        ));
    }

    // A rejected `$'…'` escape (DD#115: an archaic bash spelling is a
    // loud error, never a silent difference). The escape is resolved in the
    // lexer, so this is the only channel through which it can surface.
    if let Some((at, why)) = scanner.bad_escape() {
        let (line, col) = scanner.line_col(at);
        let why = why.to_string();
        return Some(parse_error(
            Span::new(line, col),
            "SB4063",
            format!("unsupported escape in `$'…'` — {why}"),
        ));
    }

    // A `#` glued to an operator (`echo a;# c`) is a comment in bash and a word
    // here — the rest of the line becomes code, so every later diagnostic is a
    // consequence. Report it first and alone.
    if let Some(at) = scanner.attached_hash() {
        let (line, col) = scanner.line_col(at);
        return Some(parse_error(
            Span::new(line, col),
            "SB4058",
            "a `#` comment must be preceded by a space — this one is glued to \
             the operator before it, so sash reads it as a word, not a comment \
             (bash would comment here; sash requires the space so an interior \
             `#`, as in `a#b` or `16#ff`, can stay part of the word)"
                .to_string(),
        ));
    }

    None
}

/// SB4081 (DD#142): the first character in the source that a reader cannot
/// see for what it is, anywhere — comments and quoted strings included,
/// because a comment or a string is exactly where a bidirectional override
/// hides code that reads differently from how it runs.
fn unseen_source_char(source: &str) -> Option<Diagnostic> {
    let (at, c, class) = source
        .char_indices()
        .find_map(|(at, c)| refused_in_source(c).map(|class| (at, c, class)))?;
    let (line, col) = advance_line_col((1, 1), &source.as_bytes()[..at]);
    Some(parse_error(
        Span::new(line, col),
        "SB4081",
        unseen_source_message(at, c, class),
    ))
}

/// The class SB4081 refuses `c` for. TAB and LF are the two controls a
/// program's text is made of, and LF is its one line break. Other whitespace
/// is seen as space, so it may stand in text; a command name or executed path
/// that holds one is SB5117's business. The line and paragraph separators are
/// whitespace too, but an editor may break the line at one where sash does
/// not, as at a carriage return.
fn refused_in_source(c: char) -> Option<legible::Class> {
    match legible::classify(c)? {
        legible::Class::Control if c == '\t' || c == '\n' => None,
        legible::Class::Whitespace if c != '\u{2028}' && c != '\u{2029}' => None,
        class => Some(class),
    }
}

fn unseen_source_message(at: usize, c: char, class: legible::Class) -> String {
    let what = legible::describe(c, class);
    match (c, at) {
        ('\r', _) => format!(
            "the source holds {what} (a carriage return) — a line ends in LF \
             alone; save the file with LF line endings"
        ),
        ('\u{2028}', _) => line_separator_message(&what, c, "a line separator"),
        ('\u{2029}', _) => line_separator_message(&what, c, "a paragraph separator"),
        ('\u{FEFF}', 0) => format!(
            "the source starts with {what} (a byte-order mark) — UTF-8 needs \
             none, and sash does not skip one; save the file as UTF-8 without \
             a BOM"
        ),
        _ => unseen_char_message(&what, c, class),
    }
}

fn line_separator_message(what: &str, c: char, name: &str) -> String {
    let escape = legible::escape_char(c);
    format!(
        "the source holds {what} ({name}) — a line ends in LF alone, and an \
         editor may break the line here where sash does not; remove it, or \
         write `$'{escape}'` to put one in a string"
    )
}

fn unseen_char_message(what: &str, c: char, class: legible::Class) -> String {
    let escape = legible::escape_char(c);
    if class == legible::Class::Control {
        return format!(
            "the source holds {what} — TAB and LF are the only ones a program's \
             text may hold, because a reader cannot see the rest for what they \
             are; remove it, or write `$'{escape}'` to put one in a string"
        );
    }
    format!(
        "the source holds {what} — it can make the code read differently from \
         how it runs; remove it, or write `$'{escape}'` to put one in a string"
    )
}

pub fn parse(source: &str) -> Result<(Program, Vec<Diagnostic>), Vec<Diagnostic>> {
    // DD#142: a character the reader cannot see makes every later diagnostic
    // about text the reader has not got, so it is reported first and alone.
    if let Some(d) = unseen_source_char(source) {
        return Err(vec![d]);
    }

    // DD#58 rule 9: whether an arithmetic `(name …)` is a call depends on
    // every function the program defines, including one defined after the
    // call, so a first pass that parses no arithmetic finds the names.
    let (_, first, _) = parse_items(source, FnNames::collecting());
    let known: std::collections::BTreeSet<String> =
        first.function_defs().map(|f| f.name.clone()).collect();
    let classes = first_pass_classes(&first, &known);
    let (scanner, mut program, diags) =
        parse_items(source, FnNames::knowing(known.clone(), classes));

    if let Some(d) = scanner_fatal(&scanner) {
        return Err(vec![d]);
    }

    // Every diagnostic is a hard error (see `diagnostic::Diagnostic`), so any
    // at all ends the parse.
    if !diags.is_empty() {
        return Err(diags);
    }

    assert_names_known(&known, &program);
    assert_no_magic_sugar(&program);
    program.identify_source_nodes();
    Ok((program, diags))
}

/// DD#55: each function's class, from the first pass's definitions, for a
/// status slot to tell what a `-` before a call discarded (SB4084). A call
/// may precede the definition it names, so the second pass cannot decide it
/// as it goes. A redefined name gets none: which definition is in force at a
/// call is DD#86's to settle, and it refuses the program.
fn first_pass_classes(
    first: &Program,
    known: &std::collections::BTreeSet<String>,
) -> std::collections::HashMap<String, crate::function_facts::FnClass> {
    let mut seen = std::collections::HashSet::new();
    let redefined: std::collections::HashSet<&str> = first
        .function_defs()
        .map(|f| f.name.as_str())
        .filter(|name| !seen.insert(*name))
        .collect();
    let mut classes =
        crate::function_facts::static_classes(first, &known.iter().cloned().collect());
    classes.retain(|name, _| !redefined.contains(name.as_str()));
    classes
}

/// One pass of [`parse`] over the whole program.
fn parse_items(source: &str, names: FnNames) -> (Scanner, Program, Vec<Diagnostic>) {
    let mut scanner = Scanner::with_origin(source, Origin::START, names);
    let mut program = Program {
        statements: Body::new(Vec::new(), Span::new(1, 1))
            .with_origin(scanner.source_range(0, source.len())),
        exit_block: None,
        err_block: None,
    };
    let mut diags = Vec::new();
    let mut handler_spans = std::collections::BTreeMap::new();

    skip_terminators(&mut scanner);
    while !scanner.at_eof() {
        parse_top_level_item(&mut scanner, &mut program, &mut handler_spans, &mut diags);
        skip_terminators(&mut scanner);
    }
    (scanner, program, diags)
}

/// DD#58 rule 9 invariant: the second pass knew exactly the functions the
/// program defines.
///
/// The first pass differs from the second only in parsing no arithmetic, and
/// no definition can sit inside arithmetic at the top level, so both passes
/// see the same top-level definitions — the only ones SB5071 accepts. Were
/// that to stop being true, a call to a function the second pass did not
/// know would be parsed as ordinary grouping: `(f -1)` silently `f - 1`.
fn assert_names_known(known: &std::collections::BTreeSet<String>, program: &Program) {
    let defined: std::collections::BTreeSet<String> =
        program.function_defs().map(|f| f.name.clone()).collect();
    assert_eq!(
        known, &defined,
        "ICE: the two parse passes saw different top-level functions, so arithmetic \
         calls were parsed without the program's names (DD#58 rule 9)"
    );
}

/// DD#111 invariant: **no magic variable survives parse.** Every `$X`
/// punctuation form is sugar the front end desugars into its intrinsic
/// (`magic_sugar_expansion` / `magic_sugar_intrinsic`), so one of those names
/// surviving downstream means a construction site was missed.
///
/// This exists because a missed site is otherwise *silent*: that one context
/// would keep a magic variable, every spec would still pass, and the checks
/// that look for the intrinsic form — SB5012's `$?` state machine above all —
/// would simply stop seeing reads there. An invariant worth stating is worth
/// failing on, so this panics rather than warns. It cannot fire on user input;
/// only on a compiler bug.
///
/// **Both node types are checked, and that is the point.** The guard once
/// walked `ExprKind` alone, so it proved the property for the word path while
/// the arithmetic lexer kept its own `$$`/`$?`/`$!` scan that produced
/// `ArithExpr::DollarVar` — a different type, structurally invisible here.
/// The miss was exactly the one the paragraph above predicts: `$(( $? ))` read
/// a status SB5012 never saw.
fn assert_no_magic_sugar(program: &Program) {
    let check = |stmt: &Statement| crate::ir::walk_all_exprs(stmt, &mut assert_expr_no_magic_sugar);
    for stmt in program.bodies().flatten() {
        check(stmt);
    }
}

/// The per-expression half of [`assert_no_magic_sugar`] — one arm per node
/// type that can carry a magic name.
fn assert_expr_no_magic_sugar(e: &Expr) {
    match &e.kind {
        ExprKind::SimpleExpansion(n) => assert!(
            super::expr::magic_sugar_expansion(n, e.span).is_none(),
            "ICE: `${}` survived parse as a SimpleExpansion; a construction site is not routed through magic_sugar_expansion (DD#111)",
            n
        ),
        ExprKind::Arithmetic(a) => crate::ir::walk_arith_var_reads(a, &mut |n| {
            assert!(
                super::expr::magic_sugar_intrinsic(n).is_none(),
                "ICE: `${}` survived parse as an ArithExpr::DollarVar; a construction site is not routed through magic_sugar_intrinsic (DD#111)",
                n
            );
        }),
        _ => {}
    }
}

fn parse_top_level_item(
    scanner: &mut Scanner,
    program: &mut Program,
    handler_spans: &mut std::collections::BTreeMap<HandlerKind, Span>,
    diags: &mut Vec<Diagnostic>,
) {
    let handler = match scanner.peek().token {
        Tok::Exit => Some(HandlerKind::Exit),
        Tok::Err => Some(HandlerKind::Err),
        _ => None,
    };
    if let Some(kind) = handler {
        take_handler(scanner, program, kind, handler_spans, diags);
        return;
    }

    match parse_statement_here(scanner) {
        // Constructs parsed only so they can be reported, not accepted.
        Ok(stmt) => {
            check_rejected(&stmt, scanner, diags);
            program.statements.push(stmt);
        }
        Err(d) => {
            diags.push(d);
            recover(scanner); // skip to the next line and keep going
        }
    }
}

fn skip_terminators(scanner: &mut Scanner) {
    while matches!(scanner.peek().token, Tok::Newline | Tok::Semi) {
        scanner.next();
    }
}

fn recover(scanner: &mut Scanner) {
    scanner.mark_recovered();
    // Skip to next newline or semicolon
    loop {
        match scanner.peek().token {
            Tok::Newline | Tok::Semi | Tok::Eof => {
                scanner.next();
                break;
            }
            _ => {
                scanner.next();
            }
        }
    }
}

/// Parse a statement the caller has already established is there. There is
/// no `Option`-returning twin: every caller has already established
/// `!at_eof()`, and handling a `None` they cannot receive is what left
/// `parse_top_level_item` and `parse_body_until` with a cold arm each. (A
/// list operand or pipeline stage, which can be missing, goes through
/// [`parse_list_operand`].)
pub(super) fn parse_statement_here(scanner: &mut Scanner) -> Result<Statement, Diagnostic> {
    let start = scanner.peek().span.start;
    let stmt = parse_statement_inner(scanner)?;
    Ok(stmt.with_origin(scanner.source_since(start)))
}

fn parse_statement_inner(scanner: &mut Scanner) -> Result<Statement, Diagnostic> {
    // A statement-level `-` takes the whole statement, its own fold included
    // (`Reach::Statement`), so it is not folded a second time here. That
    // second fold took whatever followed a trailing `&` into the same
    // statement: `- a & && b` and `- a & || b` compiled, `- a & | b` and
    // `- a & >f` reached an ICE, where `a & && b` is SB4014.
    if at_suppression(scanner) {
        return parse_suppressed(scanner, Reach::Statement);
    }
    let stmt = dispatch_statement(scanner, Reach::Statement)?;
    reject_arith_comma_list_op(&stmt, scanner)?;

    if is_compound(&stmt.kind) {
        return reject_compound_postfix(stmt, scanner);
    }
    let stmt = maybe_wrap_redirects(scanner, stmt)?;
    reject_compound_operand(&stmt, scanner)?;
    Ok(stmt)
}

/// SB4083 for a statement's last `&&`/`||` operand that has no status
/// (DD#143 rule 4): `cmd && for x in a { … }`. A statement's last operand is
/// an action, not a test, so a control transfer may stand there (`cmd ||
/// exit 1`), but a compound is not a command and the block form says the
/// same thing plainly: `cmd && { for x in a { … } }`.
///
/// Only a statement's own list is an action. A header's list and `return`'s
/// producer consume the last operand's status, and their own judges refuse a
/// compound there with advice for the slot ([`condition_list_fault`],
/// [`return_producer_fault`]). A capture consumes its statement's status too,
/// and refuses any list (SB5113, DD#139). The suppressed form `- a && for …`
/// is judged here when its body is parsed, before the `-` wraps it.
fn reject_compound_operand(stmt: &Statement, scanner: &Scanner) -> Result<(), Diagnostic> {
    if scanner.in_header_list() || scanner.in_cmd_sub() {
        return Ok(());
    }
    match compound_operand(stmt, scanner.fn_names()) {
        Some((noun, span, op)) => Err(compound_operand_error(noun, span, op)),
        None => Ok(()),
    }
}

/// The statement-level list's last operand, as its noun and span, with its
/// operator, when it has no status of its own. A trailing `&` backgrounds
/// the whole chain.
fn compound_operand(stmt: &Statement, fns: &FnNames) -> Option<(&'static str, Span, &'static str)> {
    let StmtKind::List(l) = &stmt.kind else {
        return None;
    };
    let op = match l.op {
        ListOp::And => "&&",
        ListOp::Or => "||",
        ListOp::Background => return compound_operand(&l.left, fns),
    };
    // A statement's last operand fills no slot, so its `-`s go unrecorded.
    match slot_fault(&l.right, fns, &mut Vec::new())? {
        SlotFault::NoStatus(noun, span) => Some((noun, span, op)),
        // In the block the pipeline is a statement, and its loop's
        // assignments still land in this process.
        SlotFault::ReaderPipeline(span) => Some((READER_PIPELINE_NOUN, span, op)),
        // An action may leave: `cmd || exit 1`, `cmd || return 1`. Nothing
        // tests its status, so a `-` may discard it: `cmd && - rm f`.
        SlotFault::Transfer(..) | SlotFault::Discarded { .. } => None,
    }
}

fn compound_operand_error(noun: &str, span: Span, op: &str) -> Diagnostic {
    parse_error(
        span,
        "SB4083",
        format!(
            "{noun} can't be an operand of `{op}` — put it inside the block of `cmd {op} {{ … }}`"
        ),
    )
}

/// Record a `{` that stands straight after the chain just parsed, with no
/// `;`, newline or operator between them: `echo a { echo z }`. It opens a
/// group, which SB4082 refuses with advice for what it stood after
/// ([`juxtaposed_after`]). After a closing `}`, `))` or `]]` a group is merely
/// another group. Only a header condition's own list may end at a `{`, which
/// opens its body (DD#68).
fn note_juxtaposed_brace(scanner: &mut Scanner, chain: &Statement) {
    if scanner.in_header_list() || !matches!(scanner.peek().token, Tok::LBrace) {
        return;
    }
    if let Some(after) = juxtaposed_after(chain, scanner.just_closed_arith_command()) {
        let start = scanner.peek().span.start;
        let at = span_from(scanner, start);
        scanner.note_juxtaposed_brace(at, after);
    }
}

/// What a `{` straight after `stmt` stands after, or `None` when `stmt` ends
/// at a closer of its own: a block's `}`, an arithmetic command's `))` or a
/// test's `]]`. A statement written straight after a closer is already a
/// statement of its own (`fn f { a } b`, `(( a = 1 )) b`), so a `{` there was
/// not meant as an argument. `arith_closed` says the chain ended at a `))`,
/// which lowering a mutating `(( … ))` to an assignment erases.
///
/// **Total over `StmtKind` — do not add a wildcard.**
fn juxtaposed_after(stmt: &Statement, arith_closed: bool) -> Option<JuxtaposedAfter> {
    match &stmt.kind {
        StmtKind::If(_)
        | StmtKind::While(_)
        | StmtKind::CFor(_)
        | StmtKind::For(_)
        | StmtKind::Case(_)
        | StmtKind::Function(_)
        | StmtKind::Group(_)
        | StmtKind::ArithTest(_) => None,
        StmtKind::Command(c) if is_bracket_test(c) => None,
        StmtKind::Command(_) | StmtKind::Redirected(_) => Some(JuxtaposedAfter::Words),
        StmtKind::Assignment(_) if arith_closed => None,
        StmtKind::Assignment(_) | StmtKind::Declaration(_) => Some(JuxtaposedAfter::Binding),
        StmtKind::Pipeline(p) => p
            .commands
            .last()
            .and_then(|s| juxtaposed_after(s, arith_closed)),
        StmtKind::List(l) => juxtaposed_after(&l.right, arith_closed),
        StmtKind::Suppressed(inner)
        | StmtKind::Negated(inner)
        | StmtKind::ReturnProducer(inner) => juxtaposed_after(inner, arith_closed),
    }
}

/// How far a leading `-` reaches — the syntactic unit it prefixes, which is
/// decided by where the `-` stands.
///
/// At the head of a statement it parses over the whole statement: its
/// pipeline, its `&&`/`||` list and a trailing `&` (`- cmd &` is
/// `Suppressed(List(Background, …))`, DD#126). The reach is syntactic only.
/// The `-` belongs to the command it stands before ([`dash_target`]), so a
/// head `-` before `&&`/`||` is refused — SB4084 when the operator would test
/// the status it discarded, otherwise the command's own rule (SB4076 for an
/// assignment) — and a pipeline's lands on its first stage. As a list operand
/// or pipeline stage it takes that operand alone. Letting it take the rest of
/// the statement there is what made `a && - b || c` nest to the right, against
/// the left fold, and slip past SB4053 (DD#95), and what made `a && - b &`
/// background `b` alone. After `return` it takes the producer's first operand
/// the same way. Under `!` it takes the single unit `!` negates, which
/// `parse_negated` then rejects (SB4019).
#[derive(Clone, Copy)]
enum Reach {
    Statement,
    Operand,
    Unit,
}

/// Dispatch on the leading token of a statement. Pure routing — each
/// arm calls the corresponding `parse_*` subparser, which is responsible
/// for advancing the scanner.
fn dispatch_statement(scanner: &mut Scanner, reach: Reach) -> Result<Statement, Diagnostic> {
    if let Some(stray) = stray_block_token(scanner) {
        return Err(stray);
    }
    let start = scanner.peek().span.start;
    let tok = scanner.peek().token.clone();
    let span = span_from(scanner, start);
    let stmt = match tok {
        Tok::If => parse_if(scanner),
        Tok::While | Tok::Until => parse_while(scanner),
        Tok::For => parse_for(scanner),
        Tok::Case => Err(case_removed_error(span)),
        Tok::Fn | Tok::Function => parse_function(scanner),
        Tok::Str => parse_declaration(scanner, "str"),
        Tok::Int => parse_declaration(scanner, "int"),
        Tok::Const => parse_declaration(scanner, "const"),
        Tok::Array => parse_declaration(scanner, "array"),
        Tok::Map => parse_declaration(scanner, "map"),
        Tok::End => Err(retired_end_error(span)),
        Tok::Exit | Tok::Err => Err(parse_error(
            span,
            "SB4054",
            format!(
                "`{} {{ }}` must be at program top level, not nested or conditional",
                keyword_to_str(&tok).expect("handler keyword")
            ),
        )),
        Tok::LBrace => parse_group(scanner),
        Tok::DblParen => parse_arith_stmt(scanner),
        Tok::Bang => parse_negated(scanner),
        Tok::Dash => parse_suppressed(scanner, reach),
        Tok::Word(ref w) if w == "-" => parse_suppressed(scanner, reach),
        Tok::DblBracketOpen => parse_test_command(scanner),
        Tok::Attest => parse_attest(scanner),
        Tok::Word(ref w) if w == "return" => parse_return(scanner),
        Tok::Word(_) if is_paren_function(scanner) => parse_paren_function(scanner),
        _ => parse_simple_or_assignment(scanner),
    }?;
    Ok(stmt.with_origin(scanner.source_since(start)))
}

/// SB4072: a token that can only close or continue a block — `}`, or a
/// keyword [`stray_keyword_message`] names — standing where a statement must
/// begin. Every block parser claims its own closers in
/// [`parse_body_until`]'s stop set, and `if`, `while` and `for` claim
/// `then`, `do` and `in` in their headers, so one that reaches a statement
/// head belongs to no block. A keyword used to fall to the ordinary-word
/// path, which named a command `fi` and drew SB5011's advice to define it —
/// advice nobody can take, since SB5092 forbids `fn fi`.
fn stray_block_token(scanner: &mut Scanner) -> Option<Diagnostic> {
    if !matches!(scanner.peek().token, Tok::RBrace) {
        return stray_block_keyword(scanner, 0);
    }
    let start = scanner.peek().span.start;
    Some(parse_error(
        span_from(scanner, start),
        "SB4072",
        "a `}` here closes nothing — a `}` ends the innermost open block only if \
         that block is a `{ … }` one, and never right after a `|`, `&&`, `||` or \
         `!` that still needs a command. For a literal brace, quote it (`'a}b'`)"
            .to_string(),
    ))
}

/// [`stray_block_token`]'s keyword half, for the token `n` ahead: `0` at a
/// statement head, `1` after a `-` ([`parse_suppressed`]).
///
/// Silent once the parser has recovered from an earlier error
/// ([`Scanner::has_recovered`]). Recovery skips to the end of a line, which
/// can drop a block's opener and leave its `fi` or `done` behind, and
/// calling that stray would report the first error twice. The keyword then
/// takes the ordinary-word path it always took, which adds nothing once a
/// parse error exists. A `}` is judged regardless, as it always was, so it
/// still cascades: notes/tasks/bug-parse-error-in-block-cascades-sb4072.md.
fn stray_block_keyword(scanner: &mut Scanner, n: usize) -> Option<Diagnostic> {
    if scanner.has_recovered() {
        return None;
    }
    let tok = scanner.peek_n(n).clone();
    let message = stray_keyword_message(&tok.token)?;
    Some(parse_error(
        span_from(scanner, tok.span.start),
        "SB4072",
        message,
    ))
}

/// What SB4072 says about a block keyword that has no block to close or
/// continue, or `None` for a token that is not one.
fn stray_keyword_message(tok: &Tok) -> Option<String> {
    Some(match tok {
        Tok::Then => "a `then` here continues nothing — a `then` may only follow a \
                      complete `if` or `elif` condition"
            .to_string(),
        Tok::Do => "a `do` here opens nothing — a `do` may only follow a complete \
                    `while`, `until` or `for` header"
            .to_string(),
        Tok::In => "an `in` here continues nothing — an `in` may only follow the loop \
                    variable of a `for` (`for NAME in …`)"
            .to_string(),
        Tok::Fi => "a `fi` here closes nothing — a `fi` ends the innermost open block \
                    only if that block is an `if … then` body (or its `elif … then` or \
                    `else` part), and only as a statement of its own"
            .to_string(),
        Tok::Done => "a `done` here closes nothing — a `done` ends the innermost open \
                      block only if that block is the `do` body of a `while`, `until` \
                      or `for`, and only as a statement of its own"
            .to_string(),
        Tok::Else => "an `else` here continues nothing — an `else` continues the \
                      innermost open block only if that block is an `if … then` or \
                      `elif … then` body, and only as a statement of its own; after a \
                      brace-form body it must follow that body's closing `}` with only \
                      whitespace or comments between them (no `;` or intervening statement)"
            .to_string(),
        Tok::Elif => "an `elif` here continues nothing — an `elif` continues the \
                      innermost open block only if that block is an `if … then` or \
                      `elif … then` body, and only as a statement of its own; after a \
                      brace-form body it must follow that body's closing `}` with only \
                      whitespace or comments between them (no `;` or intervening statement)"
            .to_string(),
        Tok::Esac => format!(
            "an `esac` here closes nothing — sash has no `case`; use the `[[ ]]` \
             dispatch form: {DISPATCH_FORM_EXAMPLES}"
        ),
        _ => return None,
    })
}

/// A composition that may follow a command but not a compound command.
#[derive(Clone, Copy)]
enum Postfix {
    Redirect,
    Pipe,
    ListOp,
    Background,
}

/// The postfix at the cursor, if any; `None` is a statement's end. An
/// fd-tagged redirect (`2>f`) has no operator token, so the token test alone
/// cannot see it. Unchecked, the `2` began a new statement and drew SB5011
/// "command '2' not found".
fn postfix_at(scanner: &mut Scanner) -> Option<Postfix> {
    if binding_fd_word(scanner).is_some() {
        return Some(Postfix::Redirect);
    }
    postfix_after(&scanner.peek().token)
}

/// [`postfix_at`] for a token already in hand.
fn postfix_after(next: &Tok) -> Option<Postfix> {
    if is_redirect_op(next) {
        return Some(Postfix::Redirect);
    }
    match next {
        Tok::Pipe => Some(Postfix::Pipe),
        Tok::AndAnd | Tok::OrOr => Some(Postfix::ListOp),
        Tok::Amp => Some(Postfix::Background),
        _ => None,
    }
}

/// Whether the token at the cursor begins a statement of its own, which a
/// binding list or a declaration may not run into without a separator
/// (DD#71 rule 3, SB4085). A postfix — a redirect, `2>f`, `|`, `&&`, `||`
/// or `&` — belongs to the statement before it, whose owners judge it
/// (SB4046, SB4022, SB4025, SB4024). An enclosing closer ends that
/// statement (`{ a=1 }`, `then a=1 fi`), and a `{`, a stray keyword or a
/// retired spelling has its own diagnostic (SB4082, SB4072, SB4029, SB4054,
/// SB5076).
///
/// **Total over `Tok` on purpose — do not add a wildcard.**
fn begins_statement(scanner: &mut Scanner) -> bool {
    if postfix_at(scanner).is_some() {
        return false;
    }
    match scanner.peek().token {
        Tok::If
        | Tok::While
        | Tok::Until
        | Tok::For
        | Tok::Fn
        | Tok::Function
        | Tok::Str
        | Tok::Int
        | Tok::Const
        | Tok::Array
        | Tok::Map
        | Tok::Attest
        | Tok::Exit
        | Tok::Err
        | Tok::DblParen
        | Tok::Bang
        | Tok::Dash
        | Tok::DblBracketOpen
        | Tok::Eq
        | Tok::PlusAssign
        | Tok::Word(_)
        | Tok::SingleQuoted(_)
        | Tok::DoubleQuoted(_)
        | Tok::AnsiCQuoted(_)
        | Tok::Dollar(_)
        | Tok::DollarBrace(_)
        | Tok::DollarParen
        | Tok::DollarDblParen => true,
        Tok::Then
        | Tok::Else
        | Tok::Elif
        | Tok::Fi
        | Tok::Do
        | Tok::Done
        | Tok::In
        | Tok::Case
        | Tok::Esac
        | Tok::End
        | Tok::Pipe
        | Tok::AndAnd
        | Tok::OrOr
        | Tok::Amp
        | Tok::Semi
        | Tok::Newline
        | Tok::LParen
        | Tok::RParen
        | Tok::LBrace
        | Tok::RBrace
        | Tok::DblBracketClose
        | Tok::HereString
        | Tok::DblGt
        | Tok::GtAmp
        | Tok::LtAmp
        | Tok::LtGt
        | Tok::AmpGt
        | Tok::Gt
        | Tok::Lt
        | Tok::DblSemi
        | Tok::Backtick
        | Tok::Comment(_)
        | Tok::Eof => false,
    }
}

/// Whether the statement at the cursor runs a command, which a binding before
/// it may have been meant as the environment of: a word other than `return`,
/// `-` or a regex mutation's subject, or a quoted or expanded head.
fn starts_command(scanner: &mut Scanner) -> bool {
    match scanner.peek().token.clone() {
        Tok::Word(w) => w != "return" && w != "-" && looks_like_regex_mutation(scanner).is_none(),
        Tok::SingleQuoted(_)
        | Tok::DoubleQuoted(_)
        | Tok::AnsiCQuoted(_)
        | Tok::Dollar(_)
        | Tok::DollarBrace(_)
        | Tok::DollarParen
        | Tok::DollarDblParen => true,
        _ => false,
    }
}

/// SB4085: a statement begun straight after a binding, with no `;` or
/// newline between them (DD#71 rule 3). One binding needs the separator as
/// several do. Unlike bash, a binding is never the environment of a command
/// after it, so before a command the advice names DD#53's `/usr/bin/env`
/// form.
fn unseparated_binding_error(scanner: &mut Scanner, bare: Option<&str>) -> Diagnostic {
    let (span, text) = follower(scanner);
    let why = match bare {
        Some(head) => format!(", because `{head}` with a space after it has an empty value"),
        None => String::new(),
    };
    let env = if starts_command(scanner) {
        "; unlike bash, a binding is not the environment of a command after it — for an \
         external command's environment, write `/usr/bin/env NAME=VALUE CMD` (DD#53)"
    } else {
        ""
    };
    parse_error(
        span,
        "SB4085",
        format!(
            "a binding needs `;` or a newline before the next statement — `{text}` starts one \
             here{why} (DD#71){env}"
        ),
    )
}

/// SB4085 after a declaration. Its list reads every later plain word as a
/// name, so the token that ended it may be an argument of a command whose
/// head the list took as a name; the message says where the list ended, not
/// where a statement began.
fn unseparated_declaration_error(scanner: &mut Scanner) -> Diagnostic {
    let (span, text) = follower(scanner);
    parse_error(
        span,
        "SB4085",
        format!(
            "a declaration's names run to `;` or a newline, and `{text}` cannot be one — end \
             the declaration with `;` or a newline before the next statement (DD#71)"
        ),
    )
}

/// The token at the cursor, as a diagnostic span and its source text.
fn follower(scanner: &mut Scanner) -> (Span, String) {
    let at = scanner.peek().span;
    let text = scanner.source_slice(at.start, at.end).to_string();
    (span_from(scanner, at.start), text)
}

/// SB4021–SB4024 reject all postfix composition on compound commands.
/// Sash idiom: wrap the compound in a function for composition.
fn reject_compound_postfix(
    stmt: Statement,
    scanner: &mut Scanner,
) -> Result<Statement, Diagnostic> {
    match postfix_at(scanner) {
        Some(postfix) => Err(compound_postfix_error(postfix, &stmt)),
        None => Ok(stmt),
    }
}

/// The diagnostic for `postfix` after the compound `stmt`. A source `{ }`
/// group is no compound but a retired spelling, so it is told so (SB4082).
fn compound_postfix_error(postfix: Postfix, stmt: &Statement) -> Diagnostic {
    if is_braced_group(stmt) {
        return group_postfix_error(postfix, stmt.span);
    }
    match postfix {
        Postfix::Redirect => compound_redirect_error(stmt.span),
        Postfix::Pipe => compound_pipe_error(stmt.span),
        Postfix::ListOp => compound_list_op_error(stmt.span),
        Postfix::Background => compound_background_error(stmt.span),
    }
}

/// A `{ … }` group the user wrote.
fn is_braced_group(stmt: &Statement) -> bool {
    matches!(&stmt.kind, StmtKind::Group(g) if g.origin == GroupOrigin::Braced)
}

/// SB4082 — a source `{ … }` group (DD#68). Braces delimit a body and nothing
/// else. A group added neither a scope nor a status of its own, so each use
/// has a plainer spelling, which `advice` names for where the group stands.
fn group_error(span: Span, advice: &str) -> Diagnostic {
    parse_error(
        span,
        "SB4082",
        format!(
            "a `{{ … }}` group isn't a sash command — braces only delimit a body (of an \
             `if`, a loop, a function, or `cmd && {{ … }}` / `cmd || {{ … }}`); {advice}"
        ),
    )
}

/// SB4082 for a postfix on a source group: the composition, written without
/// one.
fn group_postfix_error(postfix: Postfix, span: Span) -> Diagnostic {
    let advice = match postfix {
        Postfix::Redirect => "make the commands a function and redirect its call",
        Postfix::Pipe => "make the commands a function and put its call in the pipeline",
        Postfix::ListOp => "write the commands as statements and test the last: `a; b && c`",
        Postfix::Background => "make the commands a function and background its call",
    };
    group_error(span, advice)
}

/// Where a source `{ … }` group stands with nothing after it, which decides
/// SB4082's advice. A group with a postfix is refused as it is parsed
/// ([`group_postfix_error`]); these are found on the finished statement
/// ([`check_rejected`]), which does not abort it.
#[derive(Clone, Copy)]
enum GroupPlace {
    /// A statement of its own, in any body: `{ a; b }`.
    Statement,
    /// Under a `-`: `- { a; b }`.
    Dash,
    /// Under a `!`: `! { a; b }`.
    Bang,
    /// A capture's producer: `$( { a; b } )`.
    Producer,
    /// Straight after a command's words, wherever that stands:
    /// `echo a { b }` ([`note_juxtaposed_brace`]).
    Juxtaposed,
    /// Straight after a binding: `n=1 { b }`, `int n=1 { b }`.
    AfterBinding,
}

impl GroupPlace {
    fn advice(self) -> &'static str {
        match self {
            GroupPlace::Statement => {
                "a group adds no scope, so write its commands as ordinary statements"
            }
            GroupPlace::Dash => "put the `-` on each command whose failure you mean to discard",
            GroupPlace::Bang => "make the commands a function and negate its call: `! name`",
            GroupPlace::Producer => {
                "a capture holds one producer, so make the commands a function \
                 (`fn name { … }`) and capture its call: `$(name)`"
            }
            GroupPlace::Juxtaposed => {
                "nothing separates this one from the statement before it — quote \
                 the `{` (`'{'`) to pass it as an argument, or end that statement \
                 (`;` or a newline) and write the commands without braces"
            }
            GroupPlace::AfterBinding => {
                "nothing separates this one from the statement before it — end \
                 that statement (`;` or a newline) and write the commands \
                 without braces"
            }
        }
    }
}

/// Where a group among `parent`'s structural children stands.
///
/// **Total over `StmtKind` — do not add a wildcard.** A new kind with a body
/// must say what a group there would have meant.
fn group_place(parent: &Statement) -> GroupPlace {
    match &parent.kind {
        StmtKind::Suppressed(_) => GroupPlace::Dash,
        StmtKind::Negated(_) => GroupPlace::Bang,
        StmtKind::Pipeline(p) if p.negated => GroupPlace::Bang,
        StmtKind::Pipeline(_)
        | StmtKind::Assignment(_)
        | StmtKind::Declaration(_)
        | StmtKind::Command(_)
        | StmtKind::If(_)
        | StmtKind::While(_)
        | StmtKind::CFor(_)
        | StmtKind::For(_)
        | StmtKind::Case(_)
        | StmtKind::Function(_)
        | StmtKind::Redirected(_)
        | StmtKind::List(_)
        | StmtKind::Group(_)
        | StmtKind::ArithTest(_)
        | StmtKind::ReturnProducer(_) => GroupPlace::Statement,
    }
}

/// SB4082 if `stmt` is a source group standing at `place` — or straight after
/// a statement, which overrides where that is.
fn source_group_error(
    stmt: &Statement,
    place: GroupPlace,
    scanner: &Scanner,
) -> Option<Diagnostic> {
    let place = match scanner.juxtaposed_brace(stmt.span) {
        Some(JuxtaposedAfter::Words) => GroupPlace::Juxtaposed,
        Some(JuxtaposedAfter::Binding) => GroupPlace::AfterBinding,
        None => place,
    };
    is_braced_group(stmt).then(|| group_error(stmt.span, place.advice()))
}

/// SB4082 for each source group among `parent`'s immediate children: the
/// statements of its bodies and the producers of its captures.
fn child_group_errors(parent: &Statement, scanner: &Scanner) -> Vec<Diagnostic> {
    let place = group_place(parent);
    let structural = parent
        .structural_bodies()
        .into_iter()
        .flatten()
        .filter_map(|s| source_group_error(s, place, scanner));
    let producers = parent
        .cmdsub_bodies()
        .into_iter()
        .flatten()
        .filter_map(|s| source_group_error(s, GroupPlace::Producer, scanner));
    structural.chain(producers).collect()
}

/// SB4021 — a redirect on a compound command. Keyed on what follows the
/// compound, not on a token: [`reject_compound_postfix`] sees the operator,
/// and [`reject_trailing_redirects`] sees an fd-prefixed `2>f`, which has no
/// operator token of its own.
fn compound_redirect_error(span: Span) -> Diagnostic {
    parse_error(
        span,
        "SB4021",
        "a redirect on a compound command isn't allowed — wrap the compound \
         in a function"
            .to_string(),
    )
}

/// SB4022 — a pipe on a compound command.
fn compound_pipe_error(span: Span) -> Diagnostic {
    parse_error(
        span,
        "SB4022",
        "a pipe on a compound command isn't allowed — wrap the compound in a \
         function"
            .to_string(),
    )
}

/// SB4023 — `&&` / `||` on a compound command.
fn compound_list_op_error(span: Span) -> Diagnostic {
    parse_error(
        span,
        "SB4023",
        "`&&` / `||` on a compound command isn't allowed — wrap the compound \
         in a function"
            .to_string(),
    )
}

/// SB4024 — `&` on a compound command, whether the `&` follows it directly or
/// backgrounds a chain that holds it ([`background_fault`]).
fn compound_background_error(span: Span) -> Diagnostic {
    parse_error(
        span,
        "SB4024",
        "`&` on a compound command isn't allowed — wrap the compound in a \
         function"
            .to_string(),
    )
}

/// Check if a statement kind is a compound command.
///
/// A source `{ … }` group counts, so a postfix on one reaches
/// [`compound_postfix_error`], which refuses the group itself (SB4082).
///
/// A comma with a write, `(( a++, a < 3 ))`, lowers to a group so each part
/// can be its own statement (DD#31), but it is still one arithmetic command:
/// it takes the answers `(( a++ ))` takes, which name it by its write ("a
/// variable assignment"). Read as a compound, it was told to "wrap the
/// compound in a function" for a pipe, a redirect or a `&` that `(( a++ ))`
/// is refused with its own reason.
fn is_compound(kind: &StmtKind) -> bool {
    match kind {
        StmtKind::If(_)
        | StmtKind::While(_)
        | StmtKind::CFor(_)
        | StmtKind::For(_)
        | StmtKind::Case(_) => true,
        StmtKind::Group(g) => match g.origin {
            GroupOrigin::Braced => true,
            GroupOrigin::ArithComma => false,
        },
        _ => false,
    }
}

/// SB4023 for `(( a++, a < 3 )) && …` / `|| …`, the one postfix on the comma
/// group that keeps its compound answer. Whether an `&&`/`||` left operand is
/// a condition position, where DD#31 lets a comma with a write stand, is
/// open (`notes/tasks/bug-arith-comma-classified-compound.md`, question p2):
/// `(( a++ )) && …` is SB5007 there, while `return (( a++, a < 3 )) && …`
/// compiles. Until that is ruled on, the answer stays the one it was.
fn reject_arith_comma_list_op(stmt: &Statement, scanner: &mut Scanner) -> Result<(), Diagnostic> {
    let comma = matches!(&stmt.kind, StmtKind::Group(g) if g.origin == GroupOrigin::ArithComma);
    if comma && matches!(scanner.peek().token, Tok::AndAnd | Tok::OrOr) {
        return Err(compound_list_op_error(stmt.span));
    }
    Ok(())
}

/// Parse a body's statements until a stop token.
fn parse_body_until(scanner: &mut Scanner, stop: &[Tok]) -> Result<Body, Diagnostic> {
    parse_list_until(scanner, stop, false)
}

/// Parse a list of statements until a stop token: a body, or with `header`
/// a control-flow header's own condition list, where a `cmd && { … }` block
/// is refused ([`Scanner::set_header_list`]). The outer setting is restored
/// even when the list fails, because recovery parses on.
fn parse_list_until(scanner: &mut Scanner, stop: &[Tok], header: bool) -> Result<Body, Diagnostic> {
    let outer = scanner.set_header_list(header);
    let list = collect_list_until(scanner, stop);
    scanner.set_header_list(outer);
    list
}

fn collect_list_until(scanner: &mut Scanner, stop: &[Tok]) -> Result<Body, Diagnostic> {
    let start = scanner.peek().span.start;
    let span = span_from(scanner, start);
    let mut stmts = Vec::new();
    loop {
        skip_terminators(scanner);
        if scanner.at_eof() || stop.iter().any(|s| tok_eq(&scanner.peek().token, s)) {
            break;
        }
        stmts.push(parse_statement_here(scanner)?);
    }
    Ok(Body::new(stmts, span).with_origin(scanner.source_since(start)))
}

fn tok_eq(a: &Tok, b: &Tok) -> bool {
    std::mem::discriminant(a) == std::mem::discriminant(b)
}

/// Parse a control-flow header's condition: one status producer (DD#143).
///
/// Every caller is a control-flow *header* (`if`/`elif`/`while`/`until`),
/// so this is also where the header region is marked: inside it a `{`
/// terminates a command's word list unconditionally, because it opens the
/// block body (DD#68). See [`Scanner::enter_header`].
///
/// The statements are parsed as a list, which is what the keyword spellings
/// delimit (`if a; b; then`), and then judged: there must be a condition
/// ([`missing_condition_error`]), and the list must be one producer
/// ([`condition_list_fault`]).
fn parse_compound_list(scanner: &mut Scanner, stop: &[Tok]) -> Result<Body, Diagnostic> {
    scanner.enter_header();
    let result = parse_list_until(scanner, stop, true);
    scanner.exit_header();
    let list = result?;
    if list.is_empty() {
        return Err(missing_condition_error(scanner));
    }
    let mut dashes = Vec::new();
    match condition_list_fault(&list, !scanner.at_eof(), scanner.fn_names(), &mut dashes) {
        Some(fault) => Err(fault),
        None => {
            scanner.note_slot_dashes(dashes, Slot::Condition.consumer());
            Ok(list)
        }
    }
}

/// What is wrong with a header's non-empty condition list, judged in this
/// order for every header and both spellings:
///
/// - its *shape*: no `{ }` group or dispatch anywhere in it
///   ([`condition_shape_fault`]);
/// - a background job last (SB4024): `if A & {` took the branch on the
///   fork's 0 while the child reported `A`'s failure as uncaught, and
///   `while A & {` forked once per iteration. Judged before the list rule so
///   `if a; b & {` keeps the answer it had;
/// - once the header's delimiter is reached, its one producer
///   ([`condition_producer_fault`]). A list that ran to the end of the input
///   is missing its body, which the caller reports: the lines it swallowed
///   are not a condition anyone wrote.
fn condition_list_fault(
    list: &[Statement],
    delimited: bool,
    fns: &FnNames,
    dashes: &mut Vec<Span>,
) -> Option<Diagnostic> {
    list.iter()
        .find_map(condition_shape_fault)
        .or_else(|| background_condition_fault(list))
        .or_else(|| {
            delimited
                .then(|| condition_producer_fault(list, fns, dashes))
                .flatten()
        })
}

/// DD#143 for a delimited condition list: more than one statement is SB4083
/// at the second (`if a; b {` tested `b` alone, and whatever `a` did was
/// hidden in the header); one statement must be a status producer that
/// stays to report ([`slot_fault`]).
fn condition_producer_fault(
    list: &[Statement],
    fns: &FnNames,
    dashes: &mut Vec<Span>,
) -> Option<Diagnostic> {
    list.get(1)
        .map(|second| condition_list_error(second.span))
        .or_else(|| {
            list.first()
                .and_then(|first| slot_fault(first, fns, dashes))
                .map(|f| f.error(Slot::Condition))
        })
}

/// SB4024 for a condition list whose last statement is a background job.
fn background_condition_fault(list: &[Statement]) -> Option<Diagnostic> {
    let last = list.last().filter(|s| is_background_job(s))?;
    Some(background_status_error(last.span, "condition"))
}

/// SB4083 for a header condition of more than one statement, at the second.
fn condition_list_error(span: Span) -> Diagnostic {
    parse_error(
        span,
        "SB4083",
        "a condition is one status producer, not a list of statements — join the \
         tests with `&&`, or move the statements into a function and test its call"
            .to_string(),
    )
}

/// SB4027 — a header with no condition. The brace spelling was already
/// rejected: a `{` straight after the keyword is reported as the `{ }` group
/// condition it most likely opens (`if { a } { b }`). The keyword spellings
/// (`if then`, `elif then`, `while do`, `until do`) compiled, and tested
/// whatever status the previous command had left: `/bin/true; if then echo y;
/// fi` printed `y`.
fn missing_condition_error(scanner: &mut Scanner) -> Diagnostic {
    let next = scanner.peek();
    let is_brace = matches!(next.token, Tok::LBrace);
    let start = next.span.start;
    let span = span_from(scanner, start);
    if is_brace {
        return brace_group_cond_error(span);
    }
    parse_error(
        span,
        "SB4027",
        "this header has no condition — `if`, `elif`, `while` and `until` take the \
         command whose status they test, before the `then`, `do` or `{`"
            .to_string(),
    )
}

/// A shape no control-flow header may hold, wherever it stands in one: a
/// statement of the list, an `&&`/`||` operand, a pipeline stage, or under a
/// `-`, `!` or `return`. A `{ }` group is SB4027 (DD#68) and a `[[ ]]`
/// dispatch SB4028 (DD#66(b)). Judging only the list's own statements let
/// `while - { … }`, `if a && ! { b } { … }`, `if - [[ $x == a { … } ]] { … }`
/// and a keyword `elif { … }; then` through, and the dispatch rule was checked
/// for `if` and `while` but never for either `elif`. (`if a && { b } { … }`
/// is the conditional shorthand, an `if`, which the header list refuses as it
/// parses it: [`and_or_block`].)
///
/// Whether a statement is a dispatch, wrapped or bare, is `dispatch_in`'s call
/// here as at every single-operand position, so no position judges it with a
/// test of its own.
///
/// A nested compound (`if if a { b } { c }`) is not a shape fault here: it
/// has no status, which is [`slot_fault`]'s to judge (DD#143).
///
/// **Total over `StmtKind` — do not add a wildcard.**
fn condition_shape_fault(stmt: &Statement) -> Option<Diagnostic> {
    if let Some(d) = dispatch_in(stmt) {
        return Some(dispatch_stmt_only_error(d.span));
    }
    match &stmt.kind {
        StmtKind::Group(g) => group_condition_fault(g, stmt.span),
        StmtKind::Suppressed(inner)
        | StmtKind::Negated(inner)
        | StmtKind::ReturnProducer(inner) => condition_shape_fault(inner),
        StmtKind::Redirected(r) => condition_shape_fault(&r.body),
        StmtKind::List(l) => {
            condition_shape_fault(&l.left).or_else(|| condition_shape_fault(&l.right))
        }
        StmtKind::Pipeline(p) => p.commands.iter().find_map(condition_shape_fault),
        // A dispatch, wrapped or bare, was `dispatch_in`'s to judge above.
        StmtKind::Case(_)
        | StmtKind::Assignment(_)
        | StmtKind::Declaration(_)
        | StmtKind::Command(_)
        | StmtKind::If(_)
        | StmtKind::While(_)
        | StmtKind::CFor(_)
        | StmtKind::For(_)
        | StmtKind::Function(_)
        | StmtKind::ArithTest(_) => None,
    }
}

/// [`condition_shape_fault`] for a group. Only a group the user braced is a
/// `{ }`. The parser's own groups stand for a mutating `(( a, b ))`, the
/// arithmetic command DD#31 lets a condition hold.
fn group_condition_fault(g: &Group, span: Span) -> Option<Diagnostic> {
    match g.origin {
        GroupOrigin::Braced => Some(brace_group_cond_error(span)),
        GroupOrigin::ArithComma => None,
    }
}

/// A statement that starts a background job. A trailing `&` folds outermost
/// and a redirect cannot attach to a list (SB4046), so the only wrapper that
/// can stand outside it is a statement-level `-`, which takes the whole
/// statement (`- A &`).
fn is_background_job(stmt: &Statement) -> bool {
    match &stmt.kind {
        StmtKind::Suppressed(inner) => is_background_job(inner),
        StmtKind::List(l) => l.op == ListOp::Background,
        _ => false,
    }
}

/// SB4024 — a background job stands where a status is consumed. The job's
/// status is 0 at once, its failure is reported only by the child (DD#55),
/// and its exit is readable only through `$(status)` once reaped (DD#126), so
/// the consumer would act on a status the job never produced. Shared by
/// `return` and the control-flow headers so the sentence exists once.
fn background_status_error(span: Span, consumer: &str) -> Diagnostic {
    parse_error(
        span,
        "SB4024",
        format!(
            "{consumer}: a background job (`… &`) is not a status producer — it has no \
             status until it is reaped; start the job as its own statement"
        ),
    )
}

// ── DD#143: a status slot holds one producer ─────────────────

/// A position whose status a consumer acts on (DD#143 rule 1), named by
/// what the consumer does with it.
#[derive(Clone, Copy)]
enum Slot<'s> {
    /// An `if`/`elif`/`while`/`until` condition.
    Condition,
    /// The operand of a `!`.
    Negation,
    /// `return`'s producer (DD#74).
    Return,
    /// An `&&`/`||` operand with that operator after it.
    Link(&'s str),
}

impl Slot<'_> {
    fn consumer(self) -> String {
        match self {
            Slot::Condition => "the condition to test".to_string(),
            Slot::Negation => "`!` to invert".to_string(),
            Slot::Return => "`return` to pass on".to_string(),
            Slot::Link(op) => format!("`{op}` to test"),
        }
    }
}

/// Why a statement cannot fill a status slot (DD#143 rule 3).
enum SlotFault {
    /// A compound, which has no status of its own, by its noun.
    NoStatus(&'static str, Span),
    /// A pipeline whose last stage is a reader loop (DD#122): the loop runs
    /// in this process, and its status never joins the pipeline's. A
    /// function cannot pass the pipeline's status on either, since `return`'s
    /// producer is a slot too, so the repair is a function holding the loop.
    ReaderPipeline(Span),
    /// A control transfer, which leaves before it has a status, by the name
    /// it was written with.
    Transfer(String, Span),
    /// A status a `-` discarded (DD#55): a consumer cannot take it, and no
    /// replacement stands in for it. Located at the `-`, or at the pipeline
    /// whose every stage is under one. `link` is the operator after the
    /// first command of a `- a || b` list, which the `-` belongs to alone,
    /// so that operator is the consumer it leaves without a status.
    Discarded {
        what: Discard,
        span: Span,
        link: Option<&'static str>,
    },
}

/// What a `-` in a status slot discarded ([`SlotFault::Discarded`]).
enum Discard {
    /// A command's status.
    Command,
    /// The pid `wait` returns, which is no status even before the `-`
    /// (SB4016).
    Wait,
    /// The int an int function returns (DD#55), which is no status even
    /// before the `-` (SB4030): the function's name, and whether the call
    /// passes arguments.
    Int(String, bool),
    /// The status of every stage of a pipeline.
    Pipeline,
}

impl Discard {
    /// SB4084's text for this discard, with no status left for `consumer`.
    fn message(&self, consumer: &str) -> String {
        match self {
            Discard::Command => format!(
                "`-` discards this command's status, leaving none for {consumer} — \
                 handle the status without the `-`"
            ),
            Discard::Wait => format!(
                "`- wait` discards the pid `wait` returns, and a pid is not a status for \
                 {consumer} — test it with `(( (wait) > 0 ))`, and read the child's \
                 outcome with `$(waitstatus)`"
            ),
            Discard::Int(name, args) => {
                let call = if *args {
                    format!("{name} …")
                } else {
                    name.clone()
                };
                format!(
                    "`- {call}` discards the int `{name}` returns, and an int is not a status \
                     for {consumer} — test it with `(( ({call}) != 0 ))`"
                )
            }
            Discard::Pipeline => format!(
                "every stage of this pipeline is under `-`, so it has no status for \
                 {consumer} — keep the `-` off a stage whose status should decide"
            ),
        }
    }
}

impl SlotFault {
    /// SB4083 for this fault in `slot`, or SB4084 for a discarded status.
    fn error(&self, slot: Slot) -> Diagnostic {
        let consumer = slot.consumer();
        let (span, message) = match self {
            SlotFault::Discarded { what, span, link } => {
                let consumer = link.map_or(consumer, |op| Slot::Link(op).consumer());
                return parse_error(*span, "SB4084", what.message(&consumer));
            }
            SlotFault::NoStatus(noun, span) => (
                span,
                format!(
                    "{noun} has no status for {consumer} — move it into a function that \
                     `return`s one, and use the function's call"
                ),
            ),
            SlotFault::ReaderPipeline(span) => (
                span,
                format!(
                    "{READER_PIPELINE_NOUN} has no status for {consumer} — move the loop \
                     into a function and pipe into its call (the call runs in a forked \
                     child, so the loop's assignments are lost)"
                ),
            ),
            SlotFault::Transfer(name, span) => (
                span,
                format!(
                    "`{name}` leaves before it has a status for {consumer} — run it as a \
                     statement of its own"
                ),
            ),
        };
        parse_error(*span, "SB4083", message)
    }
}

/// How a diagnostic names a pipeline whose last stage is a reader loop.
const READER_PIPELINE_NOUN: &str = "a pipeline ending in a loop";

/// Why `stmt` cannot fill a status slot, if it cannot (DD#143). A list or a
/// wrapper is judged by what supplies its status, so a fault anywhere a status
/// is taken from is found.
///
/// The shapes other rules own are not judged twice: a dispatch is SB4028
/// ([`dispatch_in`]), a `{ }` group SB4082 and the comma form `(( a++, a < 3
/// ))` a legal arithmetic command (DD#31), a function definition anywhere but
/// a statement of the main list SB5071, an assignment or declaration SB4025
/// unless DD#88 lets its capture's status stand, and a background job SB4024.
///
/// A `-` discards the status a slot needs (DD#55, SB4084), judged before
/// anything its operand holds, since it stands first. Each `-` passed on the
/// way is added to `dashes`, for the slot's consumer to record: one before a
/// binding is refused later (SB4076), and there the status is the
/// consumer's, so the refusal says to drop the `-` rather than move it into
/// the capture ([`binding_suppression_error`]).
///
/// **Total over `StmtKind` — do not add a wildcard.**
fn slot_fault(stmt: &Statement, fns: &FnNames, dashes: &mut Vec<Span>) -> Option<SlotFault> {
    match &stmt.kind {
        StmtKind::Suppressed(inner) => {
            dashes.push(stmt.span);
            discarded_fault(inner, stmt.span, fns).or_else(|| slot_fault(inner, fns, dashes))
        }
        StmtKind::Negated(inner) => slot_fault(inner, fns, dashes),
        StmtKind::Redirected(r) => slot_fault(&r.body, fns, dashes),
        StmtKind::List(l) => list_slot_fault(l, fns, dashes),
        StmtKind::Pipeline(p) => pipeline_slot_fault(p, stmt.span, fns, dashes),
        StmtKind::If(_) => Some(SlotFault::NoStatus(crate::ir::IF_NOUN, stmt.span)),
        StmtKind::While(_) | StmtKind::CFor(_) | StmtKind::For(_) => {
            Some(SlotFault::NoStatus("a loop", stmt.span))
        }
        StmtKind::Command(_) | StmtKind::ReturnProducer(_) => transfer_fault(stmt),
        StmtKind::Case(_)
        | StmtKind::Function(_)
        | StmtKind::Group(_)
        | StmtKind::Assignment(_)
        | StmtKind::Declaration(_)
        | StmtKind::ArithTest(_) => None,
    }
}

/// [`slot_fault`] for a list. An `&&`/`||` list's status is its operands';
/// a background job's is SB4024's.
fn list_slot_fault(l: &List, fns: &FnNames, dashes: &mut Vec<Span>) -> Option<SlotFault> {
    match l.op {
        ListOp::And | ListOp::Or => {
            slot_fault(&l.left, fns, dashes).or_else(|| slot_fault(&l.right, fns, dashes))
        }
        ListOp::Background => None,
    }
}

/// [`slot_fault`] for a pipeline. A last-stage reader loop has no status
/// (DD#122 rule 5); every other stage is a command once DD#122's stage rules
/// have run (SB4022), and a one-stage `!` pipeline's operand was judged at
/// its `!`.
///
/// A stage's own `-` is no fault: the pipeline's status is its other stages'
/// (`- a | b`). With every stage under one, it has none (DD#55, SB4084) —
/// provided each stage had a status to lose. A stage that has none is refused
/// by a rule of its own, which answers for the pipeline: a value intrinsic
/// (SB5073), an int function (SB4030), a name sash refuses (SB4001, SB4043),
/// `mapfile` (SB5060) and an expansion head (SB5011).
fn pipeline_slot_fault(
    p: &Pipeline,
    span: Span,
    fns: &FnNames,
    dashes: &mut Vec<Span>,
) -> Option<SlotFault> {
    match p.commands.as_slice() {
        [_, .., last] if matches!(last.stage_body().kind, StmtKind::While(_)) => {
            Some(SlotFault::ReaderPipeline(span))
        }
        stages => stages
            .iter()
            .find_map(|stage| slot_fault(stage.stage_marks().0, fns, dashes))
            .or_else(|| {
                (!p.has_unsuppressed_stage() && stages.iter().all(|s| stage_discards(s, fns)))
                    .then_some(SlotFault::Discarded {
                        what: Discard::Pipeline,
                        span,
                        link: None,
                    })
            }),
    }
}

/// Whether a `-` before `stage` would discard a command's status: whether
/// the stage has one of its own ([`discarded`] at [`Seat::Stage`]).
fn stage_discards(stage: &Statement, fns: &FnNames) -> bool {
    matches!(
        discarded(stage.stage_body(), Seat::Stage, fns),
        Some(Discard::Command)
    )
}

/// [`slot_fault`] for the operand of a `-`: the status it discarded, when a
/// slot needed it (DD#55, SB4084). The `-` belongs to the first command of a
/// `- a || b` list alone ([`dash_target`]), whose status was the first
/// operator's to test ([`first_link`]).
fn discarded_fault(inner: &Statement, span: Span, fns: &FnNames) -> Option<SlotFault> {
    Some(SlotFault::Discarded {
        what: discarded(dash_target(inner).stage_body(), Seat::Slot, fns)?,
        span,
        link: first_link(inner),
    })
}

/// Where a `-` stands: before a slot's operand, or before a pipeline stage,
/// which runs in a forked child whose exit status is the stage's own.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Seat {
    Slot,
    Stage,
}

/// What a `-` seated at `seat` discarded from `target`, the statement it
/// stands before beneath its marks and redirect, if `target` had a status to
/// lose.
///
/// Only a command can have one ([`discarded_command`]). A `return` producer
/// leaves before it has one (SB4076), and every other target is refused under
/// a `-` by a rule of its own, which answers for it: a compound or a `[[ ]]`
/// dispatch (SB4014, SB4028), an arithmetic statement (SB4014), a `{ }` group
/// (SB4082), a declaration or definition (`unsuppressible_error`) and an
/// assignment (SB4076); as a pipeline stage, each is SB4022's (DD#122). The
/// marks and redirect `stage_body` peels are named only to keep the match
/// total.
///
/// **Total over `StmtKind` — do not add a wildcard.**
fn discarded(target: &Statement, seat: Seat, fns: &FnNames) -> Option<Discard> {
    match &target.kind {
        StmtKind::Command(c) => {
            let (builtin, name) = head_builtin(target)?;
            discarded_command(c, builtin, name, seat, fns)
        }
        StmtKind::ReturnProducer(_)
        | StmtKind::List(_)
        | StmtKind::Pipeline(_)
        | StmtKind::If(_)
        | StmtKind::While(_)
        | StmtKind::CFor(_)
        | StmtKind::For(_)
        | StmtKind::Case(_)
        | StmtKind::Function(_)
        | StmtKind::Group(_)
        | StmtKind::Assignment(_)
        | StmtKind::Declaration(_)
        | StmtKind::ArithTest(_) => None,
        StmtKind::Suppressed(_) | StmtKind::Negated(_) | StmtKind::Redirected(_) => {
            unreachable!("`stage_body` peels every mark and redirect")
        }
    }
}

/// What a `-` before the command `c`, run as `builtin` under `name`,
/// discarded, if the command had a status to lose (DD#55). A command that
/// has none is left to the rule that says why, rather than reported as
/// having lost one:
///
/// - a control transfer leaves first (SB4076);
/// - a value producer is no statement: a value intrinsic (SB5073), the
///   `keys m` splat (SB5073) and the `argv` splat (SB5063). A `keys` or
///   `argv` of neither form's arity is SB4045's, since no form is evident;
/// - `slice` and `NB` leave the status as it was (SB4076, SB5111),
///   `attest` is no command a `-` takes (SB4014), and `mapfile` is retired
///   (SB5060);
/// - a name sash refuses: dynamic execution (SB4001) and `trap` (SB4043);
/// - a call [`discarded_call`] finds has no status at `seat`.
///
/// `wait` hands back a pid, which no rule inside a `-` reports, so it has
/// its own text. A malformed spelling of a command that has a status, such
/// as `cd` with no directory, keeps SB4084: parsing stops before the later
/// passes judge its arguments.
///
/// **Total over `BuiltinCmd` — do not add a wildcard.** A new builtin must
/// say whether it has a status to discard.
fn discarded_command(
    c: &Command,
    builtin: crate::ssa::BuiltinCmd,
    name: &str,
    seat: Seat,
    fns: &FnNames,
) -> Option<Discard> {
    use crate::ssa::BuiltinCmd as B;
    match builtin {
        B::Echo
        | B::Write
        | B::Test
        | B::Noop
        | B::Exec
        | B::Cd
        | B::Close
        | B::Read
        | B::Glob
        | B::Rglob
        | B::Signal
        | B::Unset
        | B::Match
        | B::MatchAll => Some(Discard::Command),
        B::Wait => Some(Discard::Wait),
        B::Keys => (c.args.len() == 2).then_some(Discard::Command),
        B::Argv => (matches!(c.args.len(), 1 | 2) && !crate::validate::argv_command_is_splat(c))
            .then_some(Discard::Command),
        B::Other => discarded_call(c, name, seat, fns),
        B::Exit
        | B::Fail
        | B::Break
        | B::Continue
        | B::Return
        | B::Slice
        | B::Nb
        | B::Attest
        | B::Mapfile
        | B::Len
        | B::Strlen
        | B::Join
        | B::Sub
        | B::Gsub
        | B::Toupper
        | B::Tolower
        | B::Basename
        | B::Dirname => None,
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
        | B::TableDeleteIdx => {
            unreachable!("`from_name` never yields a compiler-internal opcode")
        }
    }
}

/// [`discarded_command`] for a call of a function or an external, by what
/// it hands back (DD#55). An external has a status, and so does a status
/// function; an int function's int is no status even before the `-`, so it
/// has its own text. A void function has none to discard (SB4076, SB4037)
/// but as a pipeline stage, whose forked child's exit status is one; and a
/// name defined twice is DD#86's to refuse.
///
/// The first pass knows no classes, and judges no call: a fault only it
/// raised would drop the item holding it, so the second pass would meet a
/// definition the first never saw.
fn discarded_call(c: &Command, name: &str, seat: Seat, fns: &FnNames) -> Option<Discard> {
    if fns.is_collecting() || crate::validate::refused_by_name(name) {
        return None;
    }
    match fns.class_of(name) {
        Some(FnClass::Status) => Some(Discard::Command),
        Some(FnClass::Int) => Some(Discard::Int(name.to_string(), !c.args.is_empty())),
        Some(FnClass::Void) => (seat == Seat::Stage).then_some(Discard::Command),
        None => (!fns.defines(name)).then_some(Discard::Command),
    }
}

/// The operator after the first command of an `&&`/`||` list, through a
/// trailing `&`: the leftmost operand's consumer, as the left fold nests it.
fn first_link(stmt: &Statement) -> Option<&'static str> {
    let StmtKind::List(l) = &stmt.kind else {
        return None;
    };
    let op = match l.op {
        ListOp::And => "&&",
        ListOp::Or => "||",
        ListOp::Background => return first_link(&l.left),
    };
    first_link(&l.left).or(Some(op))
}

/// [`slot_fault`] for a command: a control transfer leaves first (DD#55).
fn transfer_fault(stmt: &Statement) -> Option<SlotFault> {
    let (builtin, name) = head_builtin(stmt)?;
    builtin.control_transfer()?;
    Some(SlotFault::Transfer(name.to_string(), stmt.span))
}

// ── if/elif/else/fi ──────────────────────────────────────────

/// DD#68: parse a `{ … }` block body (the `{` is at the cursor).
fn parse_brace_block(scanner: &mut Scanner, span: Span) -> Result<Body, Diagnostic> {
    let start = scanner.peek().span.start;
    expect(scanner, &Tok::LBrace, span, "expected '{' block body")?;
    let body = parse_body_until(scanner, &[Tok::RBrace])?;
    expect(
        scanner,
        &Tok::RBrace,
        span,
        "expected '}' to close the block body",
    )?;
    Ok(body.with_origin(scanner.source_since(start)))
}

/// DD#68: a `{ … }` group cannot be a control-flow condition (it is
/// ambiguous with the brace body), and a condition is one status producer
/// (DD#143).
fn brace_group_cond_error(span: Span) -> Diagnostic {
    parse_error(
        span,
        "SB4027",
        "a `{ }` group cannot be a condition — join the tests with `&&` (e.g. `if a && b { … }`), \
         or move the commands into a function and test its call"
            .to_string(),
    )
}

fn parse_if(scanner: &mut Scanner) -> Result<Statement, Diagnostic> {
    let sp = scanner.peek().span;
    let span = span_from(scanner, sp.start);
    scanner.next(); // consume 'if'

    let condition = parse_compound_list(scanner, &[Tok::Then, Tok::LBrace])?;
    // DD#68: branch on the delimiter — `{` (brace form) or `then` (sugar).
    match scanner.peek().token {
        Tok::LBrace => parse_if_brace(scanner, span, condition),
        Tok::Then => parse_if_keyword(scanner, span, condition),
        _ => Err(parse_error(
            span,
            "SB4027",
            "expected a `{ }` body or `then` after the `if` condition".to_string(),
        )),
    }
}

/// Build the `If` statement both spellings of `if` share, applying the
/// DD#121 negated-attest normalisation on the way through.
///
/// Both `parse_if_keyword` and `parse_if_brace` must go through here: the
/// normalisation is what makes a negated caught attest *unrepresentable*, and
/// a form that is unrepresentable in one spelling but not the other is not
/// normalised at all.
fn make_if(
    span: Span,
    condition: Body,
    then_body: Body,
    elif_clauses: Vec<ElifClause>,
    else_body: Option<Body>,
) -> Statement {
    let mut inner = If {
        condition: (condition),
        then_body: (then_body),
        elif_clauses,
        else_body: (else_body),
    };
    flip_negated_attest(&mut inner);
    Statement::new(StmtKind::If(inner), span)
}

/// Test a condition for `if ! attest …` and, when it matches, replace the
/// negated single-stage pipeline with the bare `attest` command. Returns
/// whether it matched.
///
/// A standalone `! cmd` is a `Pipeline` carrying `negated: true`, *not* a
/// `StmtKind::Negated`, which only ever appears as a stage inside a
/// multi-stage pipeline. Requiring exactly one command is what keeps
/// `! attest … | cmd` (not a caught attest, and SB4022 anyway) out.
///
/// Test and strip are one function on purpose. They used to be two — a `&`
/// predicate and a `&mut` rewriter — each destructuring this same shape, and
/// the rewriter's three "already established" early returns were cold because
/// the predicate had proved them. Two destructurings of one shape can drift,
/// and the drift would have been silent in the worst direction: returning
/// early there leaves the negation in place, so `if ! attest … { A } else { B }`
/// keeps its branches unswapped and the program means the opposite of what it
/// says. Having one destructuring is better than having a second one check the
/// first.
fn take_negated_attest(condition: &mut [Statement]) -> bool {
    let [stmt] = condition else {
        return false;
    };
    let Some(caught) = crate::ir::caught_attest(stmt) else {
        return false;
    };
    if !caught.negated {
        return false;
    }
    *stmt = caught.statement.clone();
    true
}

/// DD#121: rewrite `if ! attest … { A } else { B }` into the equivalent
/// `if attest … { B } else { A }`.
///
/// The branches remain expressed in attest-success order, as in the shared
/// normalization of caught logical lists.
///
/// The swap is only valid once the elif chain is accounted for: the chain
/// hangs off the *unnegated* condition's false arm, so
/// `if !C {A} elif C2 {B} else {D}` is `if C { if C2 {B} else {D} } else {A}`,
/// a nesting rather than a swap. With no `elif` and no `else`, the then-body
/// becomes empty — the attest passing is then simply a no-op, which is what
/// the source says.
fn flip_negated_attest(inner: &mut If) {
    if !take_negated_attest(&mut inner.condition) {
        return;
    }
    let fall_through = negated_fall_through(inner);
    inner.else_body = Some(std::mem::replace(&mut inner.then_body, fall_through));
}

/// The body the rewritten `if` falls through to when the attest *passes* —
/// the source's `elif`/`else` chain.
///
/// With no `elif`, that is just the `else` body (empty when there was none).
/// With one, the chain has to *nest* rather than move across: it hangs off
/// the unnegated condition being false, so `if !C {A} elif C2 {B} else {D}`
/// is `if C { if C2 {B} else {D} } else {A}`. The nested `if` is the first
/// `elif`, so it carries that clause's position.
fn negated_fall_through(inner: &mut If) -> Body {
    let mut rest = std::mem::take(&mut inner.elif_clauses).into_iter();
    let Some(first) = rest.next() else {
        return inner.else_body.take().unwrap_or_default();
    };
    vec![Statement::new(
        StmtKind::If(If {
            condition: (first.condition),
            then_body: (first.body),
            elif_clauses: rest.collect(),
            else_body: (inner.else_body.take()),
        }),
        first.span,
    )]
    .into()
}

/// Consume the `elif` or `else` at the cursor and return its position, so an
/// error about that clause names the clause rather than the `if` that owns it.
fn clause_keyword_span(scanner: &mut Scanner) -> Span {
    let start = scanner.next().span.start;
    span_from(scanner, start)
}

/// The `then … [elif …] [else …] fi` sugar form of `if`.
fn parse_if_keyword(
    scanner: &mut Scanner,
    span: Span,
    condition: Body,
) -> Result<Statement, Diagnostic> {
    expect(scanner, &Tok::Then, span, "expected 'then'")?;
    let then_body = parse_body_until(scanner, &[Tok::Elif, Tok::Else, Tok::Fi])?;

    let mut elif_clauses = Vec::new();
    while matches!(scanner.peek().token, Tok::Elif) {
        let elif_span = clause_keyword_span(scanner);
        let cond = parse_compound_list(scanner, &[Tok::Then])?;
        expect(scanner, &Tok::Then, elif_span, "expected 'then' after elif")?;
        let body = parse_body_until(scanner, &[Tok::Elif, Tok::Else, Tok::Fi])?;
        elif_clauses.push(ElifClause {
            condition: (cond),
            body: (body),
            span: elif_span,
        });
    }

    let else_body = if matches!(scanner.peek().token, Tok::Else) {
        scanner.next();
        Some(parse_body_until(scanner, &[Tok::Fi])?)
    } else {
        None
    };

    expect(scanner, &Tok::Fi, span, "expected 'fi'")?;

    Ok(make_if(span, condition, then_body, elif_clauses, else_body))
}

/// DD#68: the brace form of `if` — `if COND { … } [elif COND { … }]…
/// [else if COND { … }] [else { … }]`. Builds the same `If` IR as the
/// `then/fi` sugar. `else if` desugars to `else` + a nested `if`.
fn parse_if_brace(
    scanner: &mut Scanner,
    span: Span,
    condition: Body,
) -> Result<Statement, Diagnostic> {
    let then_body = parse_brace_block(scanner, span)?;
    let mut elif_clauses = Vec::new();
    let mut else_body = None;
    loop {
        skip_clause_newlines(scanner);
        match scanner.peek().token {
            Tok::Elif => {
                let elif_span = clause_keyword_span(scanner);
                elif_clauses.push(parse_brace_elif(scanner, elif_span)?);
            }
            Tok::Else => {
                let else_span = clause_keyword_span(scanner);
                else_body = Some(parse_brace_else(scanner, else_span)?);
                break;
            }
            _ => break,
        }
    }
    Ok(make_if(span, condition, then_body, elif_clauses, else_body))
}

fn skip_clause_newlines(scanner: &mut Scanner) {
    let mut count = 0;
    while matches!(scanner.peek_n(count).token, Tok::Newline) {
        count += 1;
    }
    if matches!(scanner.peek_n(count).token, Tok::Elif | Tok::Else) {
        for _ in 0..count {
            scanner.next();
        }
    }
}

/// DD#68: one `elif COND { … }` clause of a brace `if` (the `elif` is
/// already consumed, and `span` is its position).
fn parse_brace_elif(scanner: &mut Scanner, span: Span) -> Result<ElifClause, Diagnostic> {
    let cond = parse_compound_list(scanner, &[Tok::LBrace])?;
    let body = parse_brace_block(scanner, span)?;
    Ok(ElifClause {
        condition: (cond),
        body: (body),
        span,
    })
}

/// DD#68: the else clause of a brace `if` (the `else` is already
/// consumed, and `span` is its position). `else if …` → a nested `if`
/// statement; plain `else { … }` → a brace block.
fn parse_brace_else(scanner: &mut Scanner, span: Span) -> Result<Body, Diagnostic> {
    if matches!(scanner.peek().token, Tok::If) {
        // `parse_if` cannot answer "not an `if`" — every arm of its trailing
        // match is an `Err` or ends in a statement — so there is nothing to
        // handle here. This was an `SB4027 "expected \`if\`"` diagnostic for a
        // shape no source can produce.
        let start = scanner.peek().span.start;
        let nested = parse_if(scanner)?.with_origin(scanner.source_since(start));
        Ok(Body::new(vec![nested], span).with_origin(scanner.source_since(start)))
    } else {
        parse_brace_block(scanner, span)
    }
}

// ── while/until ──────────────────────────────────────────────

fn parse_while(scanner: &mut Scanner) -> Result<Statement, Diagnostic> {
    let sp = scanner.peek().span;
    let span = span_from(scanner, sp.start);
    let until = matches!(scanner.peek().token, Tok::Until);
    scanner.next(); // consume 'while' or 'until'

    let condition = parse_compound_list(scanner, &[Tok::Do, Tok::LBrace])?;
    let body = parse_loop_body(scanner, span)?;

    Ok(Statement::new(
        StmtKind::While(While {
            condition: (condition),
            body: (body),
            until,
        }),
        span,
    ))
}

// ── for ──────────────────────────────────────────────────────

fn parse_for(scanner: &mut Scanner) -> Result<Statement, Diagnostic> {
    let sp = scanner.peek().span;
    let span = span_from(scanner, sp.start);
    scanner.next(); // consume 'for'

    // Check for C-style for: for (( init; cond; update ))
    if matches!(scanner.peek().token, Tok::DblParen) {
        return parse_c_style_for(scanner, span);
    }

    // Standard for: for var in words...; do body; done
    let variable = expect_identifier(scanner, span, "expected variable name after 'for'")?;
    let words = parse_for_words(scanner)?;
    let body = parse_loop_body(scanner, span)?;

    Ok(Statement::new(
        StmtKind::For(For {
            variable,
            words,
            body: (body),
        }),
        span,
    ))
}

fn parse_for_words(scanner: &mut Scanner) -> Result<Vec<Expr>, Diagnostic> {
    let in_span = expect_for_in(scanner)?;
    let mut words = Vec::new();
    while !scanner.at_eof()
        && !matches!(
            scanner.peek().token,
            Tok::Semi | Tok::Newline | Tok::Do | Tok::Eof | Tok::LBrace
        )
    {
        words.push(parse_expr(scanner)?);
    }
    if words.is_empty() {
        return Err(parse_error(
            in_span,
            "SB4014",
            "word-list `for` requires at least one source item after `in`".into(),
        ));
    }
    skip_terminators(scanner);
    Ok(words)
}

fn expect_for_in(scanner: &mut Scanner) -> Result<Span, Diagnostic> {
    while matches!(scanner.peek().token, Tok::Newline) {
        scanner.next();
    }
    let start = scanner.peek().span.start;
    let span = span_from(scanner, start);
    match scanner.peek().token {
        Tok::In => {
            scanner.next();
            Ok(span)
        }
        Tok::Semi => Err(parse_error(
            span,
            "SB4014",
            "word-list `for` requires `in`; a semicolon before `in` is not allowed".into(),
        )),
        _ => Err(parse_error(
            span,
            "SB4014",
            "word-list `for` requires `in` before its source items".into(),
        )),
    }
}

/// DD#68: parse a loop body — `{ … }` (brace form) or `do … done` (sugar).
/// Both produce the same source-body carrier.
fn parse_loop_body(scanner: &mut Scanner, span: Span) -> Result<Body, Diagnostic> {
    if matches!(scanner.peek().token, Tok::LBrace) {
        parse_brace_block(scanner, span)
    } else {
        expect(scanner, &Tok::Do, span, "expected a `{ }` body or `do`")?;
        let body = parse_body_until(scanner, &[Tok::Done])?;
        expect(scanner, &Tok::Done, span, "expected 'done'")?;
        Ok(body)
    }
}

fn parse_c_style_for(scanner: &mut Scanner, span: Span) -> Result<Statement, Diagnostic> {
    scanner.next(); // consume ((

    // Collect raw content for init; cond; update — split on ;
    let content = collect_arith_content_raw(scanner, span)?;

    // Split on ';' — should give us 3 parts
    let parts: Vec<&str> = content.splitn(3, ';').collect();
    let init = parts.first().map(|s| s.trim()).unwrap_or("");
    let cond = parts.get(1).map(|s| s.trim()).unwrap_or("");
    let update = parts.get(2).map(|s| s.trim()).unwrap_or("");

    skip_terminators(scanner);
    let body = parse_loop_body(scanner, span)?;

    lower_c_style_for(init, cond, update, body, span, scanner.fn_names())
}

// ── function ─────────────────────────────────────────────────

fn parse_function(scanner: &mut Scanner) -> Result<Statement, Diagnostic> {
    let sp = scanner.peek().span;
    let span = span_from(scanner, sp.start);
    scanner.next(); // consume 'fn' or 'function'

    let name = expect_identifier(scanner, span, "expected function name")?;

    let params = if matches!(scanner.peek().token, Tok::LParen) {
        parse_param_list(scanner)?
    } else {
        Vec::new()
    };
    finish_function_def(scanner, name, params, span)
}

/// DD#67: bash `name() { ... }` function-definition sugar (no `fn`/
/// `function` keyword). Produces the same `Function` IR as `fn name { }`.
/// The leading `name (` shape is recognised by [`is_paren_function`].
fn parse_paren_function(scanner: &mut Scanner) -> Result<Statement, Diagnostic> {
    let sp = scanner.peek().span;
    let span = span_from(scanner, sp.start);
    let name = expect_identifier(scanner, span, "expected function name")?;
    let params = parse_param_list(scanner)?;
    finish_function_def(scanner, name, params, span)
}

/// True if the upcoming tokens begin a bash-style definition: `WORD ( )`, or
/// (DD#141) `WORD (` bare words `)` followed by a return type or the body.
/// A named list must have the definition in view, so `echo (a)` stays a
/// command and keeps its error. `peek()` is the name word.
fn is_paren_function(scanner: &mut Scanner) -> bool {
    if !matches!(scanner.peek_n(1).token, Tok::LParen) {
        return false;
    }
    let mut n = 2;
    while is_param_list_token(&scanner.peek_n(n).token) {
        n += 1;
    }
    matches!(scanner.peek_n(n).token, Tok::RParen) && (n == 2 || follows_named_list(scanner, n + 1))
}

/// Whether token `n`, just past a named list's `)`, continues a definition:
/// a return type, or the body's `{` after any newlines and `;`.
fn follows_named_list(scanner: &mut Scanner, mut n: usize) -> bool {
    if is_return_arrow(scanner, n) {
        return true;
    }
    while matches!(scanner.peek_n(n).token, Tok::Newline | Tok::Semi) {
        n += 1;
    }
    matches!(scanner.peek_n(n).token, Tok::LBrace)
}

/// A token a parameter list may hold: a bare word, a reserved word (so
/// `int`/`str` annotate and other spellings reach SB5092 as names), the
/// `=` of an attempted default, which [`parse_param_item`] explains, or a
/// backtick, which [`param_list_close`] refuses as itself (SB5076).
fn is_param_list_token(tok: &Tok) -> bool {
    matches!(tok, Tok::Word(_) | Tok::Eq | Tok::Backtick) || keyword_to_str(tok).is_some()
}

/// The lexer splits `->` into `-` and `>`, whatever the spacing.
fn is_return_arrow(scanner: &mut Scanner, n: usize) -> bool {
    matches!(&scanner.peek_n(n).token, Tok::Word(w) if w == "-")
        && matches!(scanner.peek_n(n + 1).token, Tok::Gt)
}

/// DD#141: a definition's parenthesized list, with the scanner at `(`. An
/// empty `()` is the positional form and names nothing (rule 1).
///
/// The lexer does not end a word at `,`, so `(int a,str b)` arrives as `int`,
/// `a,str`, `b`. The tokens bound the list and refuse anything but bare
/// words; the parameters are then read from the list's source text.
fn parse_param_list(scanner: &mut Scanner) -> Result<Vec<Param>, Diagnostic> {
    let open = scanner.next().span;
    let close = param_list_close(scanner, open.start)?;
    let text = scanner.source_slice(open.end, close.start).to_string();
    if text.contains('\n') {
        return Err(unclosed_param_list(scanner, open.start));
    }
    if text.trim_matches([' ', '\t']).is_empty() {
        return Ok(Vec::new());
    }
    let mut params = Vec::new();
    let mut offset = open.end;
    for item in text.split(',') {
        params.push(parse_param_item(scanner, item, offset)?);
        offset += item.len() + 1;
    }
    check_param_annotations(&params)?;
    Ok(params)
}

/// Consumes a parameter list's tokens through its `)`, whose span it returns.
fn param_list_close(scanner: &mut Scanner, open: usize) -> Result<LexSpan, Diagnostic> {
    while is_param_list_token(&scanner.peek().token) {
        if matches!(scanner.peek().token, Tok::Backtick) {
            let at = scanner.peek().span.start;
            return Err(backtick_error(span_from(scanner, at)));
        }
        scanner.next();
    }
    let next = scanner.peek().clone();
    match next.token {
        Tok::RParen => {
            scanner.next();
            Ok(next.span)
        }
        Tok::Newline | Tok::Eof => Err(unclosed_param_list(scanner, open)),
        _ => Err(param_list_error(
            scanner,
            next.span.start,
            "a parameter is a bare name, after `int` or `str` when the list is annotated"
                .to_string(),
        )),
    }
}

/// One comma-separated entry of a parameter list, starting at byte `offset`:
/// a name, or `int`/`str` and a name.
fn parse_param_item(scanner: &Scanner, item: &str, offset: usize) -> Result<Param, Diagnostic> {
    if let Some(at) = item.find('=') {
        return Err(param_list_error(
            scanner,
            offset + at,
            "a parameter has no default value; every call supplies each named parameter \
             (DD#141 rule 9)"
                .to_string(),
        ));
    }
    let words = param_words(item, offset);
    let (annotation, rest) = split_annotation(&words);
    match rest {
        [] => Err(empty_param_error(scanner, words.first(), offset)),
        [(at, name)] => {
            let start = words.first().map_or(*at, |(first, _)| *first);
            param(scanner, name, annotation, start, *at)
        }
        [(_, first), (at, second), ..] => Err(extra_word_error(
            scanner,
            annotation.is_some(),
            first,
            *at,
            second,
        )),
    }
}

/// An entry's blank-separated words, each with its byte offset.
fn param_words(item: &str, offset: usize) -> Vec<(usize, &str)> {
    item.split([' ', '\t'])
        .scan(offset, |at, word| {
            let start = *at;
            *at += word.len() + 1;
            Some((start, word))
        })
        .filter(|(_, word)| !word.is_empty())
        .collect()
}

/// Separates a leading `int`/`str` from the words after it.
fn split_annotation<'w, 's>(
    words: &'w [(usize, &'s str)],
) -> (Option<VarType>, &'w [(usize, &'s str)]) {
    match words.split_first() {
        Some(((_, word), rest)) if param_annotation(word).is_some() => {
            (param_annotation(word), rest)
        }
        _ => (None, words),
    }
}

/// An entry with no name: a bare type, or nothing between two commas.
fn empty_param_error(
    scanner: &Scanner,
    first: Option<&(usize, &str)>,
    offset: usize,
) -> Diagnostic {
    match first {
        Some((at, ty)) => param_list_error(
            scanner,
            *at,
            format!("`{ty}` needs a parameter name after it"),
        ),
        None => param_list_error(
            scanner,
            offset,
            "a parameter list has no empty entries; remove the stray `,`".to_string(),
        ),
    }
}

/// An entry with a word after its name: a misplaced type or a missing `,`.
fn extra_word_error(
    scanner: &Scanner,
    annotated: bool,
    first: &str,
    at: usize,
    second: &str,
) -> Diagnostic {
    let message = match param_annotation(second) {
        Some(_) if !annotated => format!(
            "write the type before the name: `{second} {}`",
            first.trim_end_matches(':')
        ),
        _ => format!("missing `,` between parameters `{first}` and `{second}`"),
    };
    param_list_error(scanner, at, message)
}

fn param(
    scanner: &Scanner,
    name: &str,
    annotation: Option<VarType>,
    start: usize,
    at: usize,
) -> Result<Param, Diagnostic> {
    let span = span_from(scanner, at);
    if !is_plain_identifier(name) {
        return Err(invalid_name_error(span, name));
    }
    Ok(Param {
        source: NodeSource {
            id: None,
            origin: scanner.source_range(start, at + name.len()),
        },
        span,
        name: name.to_string(),
        annotation,
    })
}

fn param_annotation(word: &str) -> Option<VarType> {
    match word {
        "int" => Some(VarType::Int),
        "str" => Some(VarType::String),
        _ => None,
    }
}

/// DD#141 rule 2: annotate every parameter or none.
fn check_param_annotations(params: &[Param]) -> Result<(), Diagnostic> {
    let typed = params.iter().find(|p| p.annotation.is_some());
    let untyped = params.iter().find(|p| p.annotation.is_none());
    if let (Some(typed), Some(untyped)) = (typed, untyped) {
        let ty = match typed.annotation {
            Some(VarType::Int) => "int",
            _ => "str",
        };
        return Err(parse_error(
            untyped.span,
            "SB4080",
            format!(
                "annotate every parameter or none: `{}` has no type, but `{}` is `{ty}` \
                 (DD#141 rule 2)",
                untyped.name, typed.name
            ),
        ));
    }
    Ok(())
}

fn unclosed_param_list(scanner: &Scanner, open: usize) -> Diagnostic {
    param_list_error(
        scanner,
        open,
        "a parameter list must close with `)` on the line where it opens".to_string(),
    )
}

fn param_list_error(scanner: &Scanner, offset: usize, message: String) -> Diagnostic {
    parse_error(span_from(scanner, offset), "SB4080", message)
}

/// Shared tail of a function definition: optional `-> type`, then the
/// `{ body }`. `name` and the parameter list (if any) are already consumed.
fn finish_function_def(
    scanner: &mut Scanner,
    name: String,
    params: Vec<Param>,
    span: Span,
) -> Result<Statement, Diagnostic> {
    let return_type = parse_optional_return_type(scanner)?;

    skip_terminators(scanner);
    expect(
        scanner,
        &Tok::LBrace,
        span,
        "expected '{' for function body",
    )?;
    let body = parse_body_until(scanner, &[Tok::RBrace])?;
    expect(scanner, &Tok::RBrace, span, "expected '}'")?;

    Ok(Statement::new(
        StmtKind::Function(Function {
            name,
            params,
            return_type,
            body: (body),
        }),
        span,
    ))
}

/// Consume an optional `-> int` return-type annotation. The lexer always emits
/// `>` as its own token, so the arrow arrives **split** as `-` `>` for every
/// spelling (`->int`, `-> int`, `()  ->  int`, `  ->  int`); there is no single
/// `Word("->")` form to accept.
fn parse_optional_return_type(scanner: &mut Scanner) -> Result<VarType, Diagnostic> {
    if is_return_arrow(scanner, 0) {
        let start = scanner.peek().span.start;
        scanner.next(); // consume -
        scanner.next(); // consume >
        if !matches!(scanner.peek().token, Tok::Int) {
            return Err(parse_error(
                span_from(scanner, start),
                "SB4014",
                "expected 'int' after '->' in function return type".to_string(),
            ));
        }
        scanner.next();
        return Ok(VarType::Int);
    }
    Ok(VarType::String)
}

// ── declarations (int, const, array, map) ────────────────────

fn parse_declaration(scanner: &mut Scanner, keyword: &str) -> Result<Statement, Diagnostic> {
    let sp = scanner.peek().span;
    let span = span_from(scanner, sp.start);
    scanner.next(); // consume keyword

    let (decl_keyword, var_type, flags) = declaration_axes(scanner, keyword);
    let assignments = parse_declaration_assignments(scanner, span)?;
    Ok(Statement::new(
        StmtKind::Declaration(Declaration {
            keyword: decl_keyword,
            var_type,
            flags,
            assignments,
        }),
        span,
    ))
}

/// Resolve a declaration's (keyword, type, structure-flags) axes, consuming any
/// stacked modifier keyword. Handles `const int` and — DD#76 — the top-level
/// `int array` / `int map` stack (DD#35 order: type then structure).
/// const+structure is intentionally left as a compile error (spec 35.2), so it
/// is not stacked here.
fn declaration_axes(scanner: &mut Scanner, keyword: &str) -> (DeclKeyword, VarType, Vec<String>) {
    match (keyword, &scanner.peek().token) {
        ("const", Tok::Int) => {
            scanner.next();
            return (DeclKeyword::Readonly, VarType::Int, vec!["-r".to_string()]);
        }
        ("int", Tok::Array) => {
            scanner.next();
            return (DeclKeyword::Declare, VarType::Int, vec!["-a".to_string()]);
        }
        ("int", Tok::Map) => {
            scanner.next();
            return (DeclKeyword::Declare, VarType::Int, vec!["-A".to_string()]);
        }
        _ => {}
    }
    match keyword {
        "int" => (DeclKeyword::Declare, VarType::Int, vec![]),
        // DD#86: `var name` declares a string, meaningful-zero "" (parallel to
        // `int`). Enables declaring a string global at top level without `=""`.
        "str" => (DeclKeyword::Declare, VarType::String, vec![]),
        "const" => (
            DeclKeyword::Readonly,
            VarType::String,
            vec!["-r".to_string()],
        ),
        "array" => (
            DeclKeyword::Declare,
            VarType::String,
            vec!["-a".to_string()],
        ),
        "map" => (
            DeclKeyword::Declare,
            VarType::String,
            vec!["-A".to_string()],
        ),
        _ => unreachable!("dispatch_statement passes only declaration keywords"),
    }
}

fn parse_declaration_assignments(
    scanner: &mut Scanner,
    span: Span,
) -> Result<Vec<DeclAssignment>, Diagnostic> {
    let mut assignments = Vec::new();
    while declarator_follows(scanner, !assignments.is_empty()) {
        let later = !assignments.is_empty();
        assignments.push(parse_one_decl_assignment(scanner, span, later)?);
    }
    if !assignments.is_empty() && begins_statement(scanner) {
        return Err(unseparated_declaration_error(scanner));
    }
    Ok(assignments)
}

/// Whether a declarator follows. After the first one only a plain word
/// continues the list; a keyword, quote, expansion or test begins the next
/// statement.
fn declarator_follows(scanner: &mut Scanner, later: bool) -> bool {
    !at_declaration_end(scanner) && (!later || continues_declaration(scanner))
}

/// Whether the token at the cursor is a later declarator: a plain word that
/// is not an fd-tagged redirect (`2>f`). Bare declarators stay legal (`str a
/// b`), so no lookup decides whether a word names a command (DD#71).
fn continues_declaration(scanner: &mut Scanner) -> bool {
    matches!(scanner.peek().token, Tok::Word(_)) && postfix_at(scanner).is_none()
}

/// Whether the next token ends a declaration's list of declarators, so it
/// must not be taken as the next declarator name. After the first
/// declarator, [`continues_declaration`] also ends the list at any token
/// that is not a plain word, and a statement begun there is SB4085.
fn at_declaration_end(scanner: &mut Scanner) -> bool {
    scanner.at_eof()
        || matches!(
            scanner.peek().token,
            Tok::Newline
                | Tok::Semi
                | Tok::Eof
                // A brace block's closer terminates the statement exactly as a
                // newline or `;` does, so the declaration list must stop there.
                // Without this, `fn f { str x="a" }` consumed the `}` as a
                // candidate name and reported SB4014 "expected variable name",
                // pointing at a declaration that was already complete. It hit
                // every brace form -- fn, for, if, while, and handlers -- and
                // only when the declaration was the LAST statement in the block,
                // since otherwise a `;` stopped the loop first.
                | Tok::RBrace
                // A `$( )` closer ends the statement for the same reason
                // `}` does. Without this `$( int x=1 )` took the `)` as
                // the next declarator name and reported SB4014 "expected
                // variable name" on a declaration that was complete.
                | Tok::RParen
                // A connector ends the declaration, so the statement gets
                // the verdict an assignment gets (DD#71: a value binding
                // cannot feed a pipe, a background job, or an `&&`/`||`
                // chain) — SB4022, SB4024, SB4025. Taking the connector as
                // the next declarator name reported SB4014 "expected
                // variable name" on `int n=1 | cat`.
                | Tok::Pipe
                | Tok::Amp
                | Tok::AndAnd
                | Tok::OrOr
                // Stop at a trailing redirect so `int x=5 > f` returns a clean
                // Declaration; `reject_trailing_redirects` then rejects the
                // redirect (SB4046) instead of the misleading SB4014 that greedy
                // consumption of `>` used to produce.
                | Tok::Gt
                | Tok::DblGt
                | Tok::Lt
                | Tok::GtAmp
                | Tok::LtAmp
                | Tok::LtGt
                | Tok::AmpGt
                | Tok::HereString
        )
        // A `{` ends the declaration wherever it stands. In a control-flow
        // header it opens the body (DD#68), as it ends a command's words
        // there (`brace_after_word`); taking it as the next declarator name
        // reported SB4014 on `if int n=$(cmd) {`, which DD#88 makes SB4025.
        // Elsewhere it opens a group, which SB4082 refuses with advice about
        // the block, where SB4014 "expected variable name" pointed at a
        // complete declaration (`int n=1 { echo hi }`).
        || matches!(scanner.peek().token, Tok::LBrace)
}

/// Parse one `name`, `name=value`, or `name=(array)` within a declaration
/// list. A scalar value uses `parse_assignment_value` (DD#71 value-word
/// absorb); `=(…)` stays an array literal.
///
/// `name+=value` is rejected (SB4065): a declaration creates a binding, so
/// there is nothing to append to. Before 2026-09-22 it parsed, and for a
/// collection it fed a *scalar* into an array slot — `array a+=(x)` became
/// the string `"(x)"` and segfaulted on the first read.
fn parse_one_decl_assignment(
    scanner: &mut Scanner,
    span: Span,
    later: bool,
) -> Result<DeclAssignment, Diagnostic> {
    let start = scanner.peek().span.start;
    let name = if later {
        later_declarator_name(scanner, span)?
    } else {
        expect_identifier(scanner, span, "expected variable name in declaration")?
    };
    let source = NodeSource {
        id: None,
        origin: scanner.source_since(start),
    };

    if matches!(scanner.peek().token, Tok::Eq) {
        let glued = scanner.next_is_adjacent();
        scanner.next(); // consume =
        let value = parse_binding_value(scanner, start, glued, span)?;
        return Ok(DeclAssignment {
            source,
            name,
            value: Some(value),
        });
    }

    if matches!(scanner.peek().token, Tok::PlusAssign) {
        return Err(parse_error(
            span,
            "SB4065",
            format!(
                "cannot append with `+=` in a declaration: `{name}` is created here, \
                 so there is no previous value. Declare it first, then append."
            ),
        ));
    }

    // Bare declaration: `int x` — no initializer at all.
    Ok(DeclAssignment {
        source,
        name,
        value: None,
    })
}

/// A later declarator's name, which [`continues_declaration`] admits only as
/// a plain word. The list reads every such word as a name, so an invalid one
/// is often a command, or a command's argument, that the declaration ran
/// into; unless an `=` shows it was meant as a declarator, SB4014 says where
/// the list ends.
fn later_declarator_name(scanner: &mut Scanner, span: Span) -> Result<String, Diagnostic> {
    let start = scanner.peek().span.start;
    let name_span = span_from(scanner, start);
    let name = expect_word(scanner, span, "expected variable name in declaration")?;
    if is_plain_identifier(&name) {
        return Ok(name);
    }
    let mut err = invalid_name_error(name_span, &name);
    if !matches!(scanner.peek().token, Tok::Eq | Tok::PlusAssign) {
        err.message.push_str(LATER_DECLARATOR_ADVICE);
    }
    Err(err)
}

/// Advice for a refused later bare declarator, which may be the head of a
/// command the author meant to follow the declaration: its list reads every
/// later plain word as a name (DD#71). Shared by SB4014 here and by the
/// reserved-name checks (SB5092, SB4019) in validation.
pub(crate) const LATER_DECLARATOR_ADVICE: &str = "; a declaration reads each later word as a \
     name until `;` or a newline — end it before a command that follows it";

fn retired_end_error(span: Span) -> Diagnostic {
    parse_error(
        span,
        "SB4054",
        "`END` is removed: use checked `EXIT { }` for orderly termination and \
         `ERR { }` with explicit failure handling for errors. An old END body \
         is not automatically equivalent to either handler (DD128)"
            .to_string(),
    )
}

fn parse_handler_body(scanner: &mut Scanner, kind: HandlerKind) -> Result<Body, Diagnostic> {
    let sp = scanner.peek().span;
    let span = span_from(scanner, sp.start);
    scanner.next();

    skip_terminators(scanner);
    expect(
        scanner,
        &Tok::LBrace,
        span,
        &format!("expected '{{' after {}", kind.name()),
    )?;
    let body = parse_body_until(scanner, &[Tok::RBrace])?;
    expect(scanner, &Tok::RBrace, span, "expected '}'")?;
    Ok(body)
}

// ── group { ... } ────────────────────────────────────────────

fn parse_group(scanner: &mut Scanner) -> Result<Statement, Diagnostic> {
    let sp = scanner.peek().span;
    let span = span_from(scanner, sp.start);
    scanner.next(); // consume '{'

    let body = parse_body_until(scanner, &[Tok::RBrace])?;
    expect(scanner, &Tok::RBrace, span, "expected '}'")?;

    Ok(Statement::new(
        StmtKind::Group(Group {
            body: (body),
            origin: GroupOrigin::Braced,
        }),
        span,
    ))
}

// ── arithmetic (( )) ─────────────────────────────────────────

fn parse_arith_stmt(scanner: &mut Scanner) -> Result<Statement, Diagnostic> {
    let sp = scanner.peek().span;
    let span = span_from(scanner, sp.start);
    scanner.next(); // consume ((

    let expr = parse_arith_command(scanner, span)?;
    scanner.note_arith_command(span);
    let stmt = lower_arith_command(expr, span);
    Ok(stmt)
}

// ── negated command (! cmd) ──────────────────────────────────

/// DD#66(b): a `[[ ]]` dispatch is a statement, never a boolean. The dispatch
/// `stmt` is — itself, or under a `-`, a stage's `!`, a redirect or a `return`
/// — or `None`. Every `Case` is a dispatch now that `case…esac` is removed.
/// Matching only a bare `Case` let `! - [[ … ]]` reach `-`'s SB4019 instead,
/// and an `&&`/`||` operand or a `return` producer was never checked at all.
///
/// This is the one place a dispatch is recognised: `!`, a `return` producer
/// and an `&&`/`||` operand ask it of their operand, and
/// `condition_shape_fault` of every statement a condition holds.
///
/// **Total over `StmtKind` — do not add a wildcard.**
fn dispatch_in(stmt: &Statement) -> Option<&Statement> {
    match &stmt.kind {
        StmtKind::Case(_) => Some(stmt),
        StmtKind::Suppressed(inner)
        | StmtKind::Negated(inner)
        | StmtKind::ReturnProducer(inner) => dispatch_in(inner),
        StmtKind::Redirected(r) => dispatch_in(&r.body),
        StmtKind::Assignment(_)
        | StmtKind::Declaration(_)
        | StmtKind::Command(_)
        | StmtKind::Pipeline(_)
        | StmtKind::If(_)
        | StmtKind::While(_)
        | StmtKind::CFor(_)
        | StmtKind::For(_)
        | StmtKind::Function(_)
        | StmtKind::List(_)
        | StmtKind::Group(_)
        | StmtKind::ArithTest(_) => None,
    }
}

fn dispatch_stmt_only_error(span: Span) -> Diagnostic {
    parse_error(
        span,
        "SB4028",
        "the `[[ ]]` dispatch form is a statement, not a boolean — use it as a \
         standalone statement (or `if BOOLEAN; then DISPATCH; fi`)"
            .to_string(),
    )
}

/// DD#66: `case`/`esac` are removed — the `[[ ]]` dispatch form replaces them.
/// `case` remains a reserved word so its use produces this diagnostic instead
/// of a confusing "unexpected word" error.
fn case_removed_error(span: Span) -> Diagnostic {
    parse_error(
        span,
        "SB4029",
        format!(
            "the `case` construct has been removed — use the `[[ ]]` dispatch \
             form: {DISPATCH_FORM_EXAMPLES}"
        ),
    )
}

/// The two `[[ ]]` dispatch spellings DD#66 offers in place of `case`, shared
/// by SB4029 (a `case`) and SB4072 (a stray `esac`).
const DISPATCH_FORM_EXAMPLES: &str = "`[[ $x == pat { … } other { … } || { … } ]]` \
                                      (exact match) or `[[ $x =~ regex { … } || { … } ]]` \
                                      (regex match)";

/// DD#74: `return` — either the value form (`return N` / `return $?` / bare,
/// the existing command path) or a producer form (`return [[ … ]]` /
/// `return (( … ))` / `return CMD`). The producer's status becomes the
/// function's; it is consumed (never aborts). Disambiguation: `[[`/`((`, or a
/// non-numeric command word after `return`, is a producer; a numeric literal,
/// a `$`-expansion, or end-of-statement is a value.
fn parse_return_producer_head(scanner: &mut Scanner) -> Result<Statement, Diagnostic> {
    match scanner.peek().token {
        Tok::DblBracketOpen => parse_test_command(scanner),
        Tok::DblParen => parse_arith_stmt(scanner),
        // DD#70/#74: `return ! X` — a negated producer. `parse_negated` folds
        // the `!` onto the terminal unit and rejects a non-terminal `!`
        // (`return ! X | Y` → SB4040), instead of the bare-`!` SB4014.
        Tok::Bang => parse_negated(scanner),
        // DD#55: `return - X`, a suppressed producer, whose status is gone
        // before `return` can pass it on (SB4084, `return_producer_fault`).
        // The `-` takes its operand alone, so `return - a | b` passes on
        // `b`'s status and `return - a && b` leaves the `&&` nothing to test.
        ref t if is_dash(t) => parse_suppressed(scanner, Reach::Operand),
        _ => parse_simple_or_assignment(scanner),
    }
}

/// Whether `tok` begins a `return` producer (DD#74) rather than a status
/// value. Out-of-range numerals are still values: SB4030 owns their
/// rejection. A nonnumeral such as `-x` can still name an external producer.
fn starts_return_producer(tok: &Tok) -> bool {
    matches!(tok, Tok::DblBracketOpen | Tok::DblParen | Tok::Bang)
        || matches!(tok, Tok::Word(w) if !is_decimal_numeral(w))
}

/// The SB4014 text for a `return` given no status producer (DD#74).
const RETURN_PRODUCER_TEXT: &str =
    "return: expected a status producer (a command, `[[ … ]]`, or `(( … ))`)";

/// SB4014 — `return` was given something that is neither a status *producer*
/// (DD#74) nor a status *value* ([`parse_return_value_form`]).
fn return_producer_error(span: Span) -> Diagnostic {
    parse_error(span, "SB4014", RETURN_PRODUCER_TEXT.to_string())
}

/// What a folded `return` producer may not be. The conditional shorthand
/// folds into an `if` (`return a && { b }`), which produces no status
/// (SB4014), and a trailing `&` folds outermost, so one test covers `return
/// A &`, `return ! A &` and `return A && B &`: the function would return
/// success for a producer that has not finished (SB4024). Anything else that
/// cannot fill a status slot is DD#143's (SB4083): `return a && for …`.
fn return_producer_fault(
    folded: &Statement,
    span: Span,
    fns: &FnNames,
    dashes: &mut Vec<Span>,
) -> Option<Diagnostic> {
    if matches!(folded.kind, StmtKind::If(_)) {
        return Some(parse_error(
            span,
            "SB4014",
            format!(
                "{RETURN_PRODUCER_TEXT} — `cmd && {{ … }}` and `cmd || {{ … }}` are `if` \
                 statements, which produce no status; put the `return` inside the block"
            ),
        ));
    }
    if is_background_job(folded) {
        return Some(background_status_error(span, "return"));
    }
    slot_fault(folded, fns, dashes).map(|fault| fault.error(Slot::Return))
}

/// The non-producer path: `return`, `return 7`, `return $?`, `return "5"` —
/// a status *value*, parsed as a plain `return` command.
///
/// A reserved word, a `-` before no producer, or `=` is neither a producer nor
/// a value, and this is where they used to be absorbed as an *argument* and
/// dropped: `return if` compiled and yielded 0 where bash reports "numeric
/// argument required" (rc 2), and `return - echo hi` additionally threw the
/// command away without running it. (A `-` before a producer is a suppressed
/// producer, which [`parse_return_producer_head`] takes.) `keyword_to_str` is
/// the canonical reserved-word list (parse/expr.rs), so a keyword added later
/// is covered here without a second list to keep in step.
fn parse_return_value_form(scanner: &mut Scanner, after: &Tok) -> Result<Statement, Diagnostic> {
    if super::expr::keyword_to_str(after).is_some() || matches!(after, Tok::Dash | Tok::Eq) {
        let bad = scanner.peek_n(1).span;
        return Err(return_producer_error(span_from(scanner, bad.start)));
    }
    parse_simple_or_assignment(scanner)
}

/// Whether the `return` at the scanner takes a producer (DD#74), suppressed or
/// not (`return - X`, DD#55), rather than a status value. `after` is the token
/// after `return`.
fn return_takes_producer(scanner: &mut Scanner, after: &Tok) -> bool {
    starts_return_producer(after)
        || (is_dash(after) && starts_return_producer(&scanner.peek_n(2).token))
}

fn parse_return(scanner: &mut Scanner) -> Result<Statement, Diagnostic> {
    let after = scanner.peek_n(1).token.clone();
    if !return_takes_producer(scanner, &after) {
        return parse_return_value_form(scanner, &after);
    }
    let sp = scanner.peek().span;
    let span = span_from(scanner, sp.start);
    scanner.next(); // consume 'return'
    let producer = parse_return_producer_head(scanner)?;
    // DD#66(b): a producer supplies the function's status, so it is a boolean
    // position, and `return [[ $1 == a { … } ]]` compiled. A dispatch further
    // along a composite producer (`return a && [[ … ]]`) is an `&&`/`||`
    // operand, which `parse_and_or_operand` refuses on the way through.
    if let Some(d) = dispatch_in(&producer) {
        return Err(dispatch_stmt_only_error(d.span));
    }
    // DD#74: `return` takes a status *producer*, and a producer can be a
    // composite — `return A | B`, `return A && B`, `return A > f`. The
    // per-kind parse above yields only the first command / `[[ ]]` /
    // `(( ))`; fold any trailing pipeline / `&&`/`||` list / redirect
    // into the producer (the same `maybe_wrap_redirects` a normal
    // statement gets) so the whole composite is consumed by the return,
    // not left as an uncaught pipeline stage after a stage-0 `return`.
    //
    // `parse_return_producer_head` always answers — its catch-all arm is
    // `parse_simple_or_assignment`. The `None => Err(return_producer_error(..))`
    // that stood here was a second, unreachable site for the very message
    // `parse_return_value_form` raises live, so probing the message found
    // the other one and read as proof this arm worked.
    let folded = maybe_wrap_redirects(scanner, producer)?;
    let mut dashes = Vec::new();
    if let Some(fault) = return_producer_fault(&folded, span, scanner.fn_names(), &mut dashes) {
        return Err(fault);
    }
    scanner.note_slot_dashes(dashes, Slot::Return.consumer());
    Ok(Statement::new(
        StmtKind::ReturnProducer(Box::new(folded)),
        span,
    ))
}

fn parse_negated(scanner: &mut Scanner) -> Result<Statement, Diagnostic> {
    let sp = scanner.peek().span;
    let span = span_from(scanner, sp.start);
    scanner.next(); // consume '!'
    skip_terminators(scanner);

    // `!` negates the one unit `dispatch_statement` parses, which never folds
    // `|`/`&&` — a reviewer shouldn't have to know how far `!` reaches (sash
    // is easier to review than bash). The caller's `maybe_wrap_redirects` then
    // folds any trailing `&&`/`||`, so `! X && Y` reassociates to `(!X) && Y`
    // (bash-consistent) instead of `!(X && Y)`. A `-` here takes that unit
    // too, so `! - a | b` meets SB4019 below instead of negating the whole
    // `a | b` it used to swallow.
    //
    // DD#70 names the unit as one command, `[[ ]]` or `(( ))`, and the `!` is
    // a status slot (DD#143): a compound or a control transfer under it is
    // refused below. A source `{ … }` group is no compound but a retired
    // spelling, refused (SB4082) under a `!` as anywhere else.
    let stmt = dispatch_statement(scanner, Reach::Unit)?;
    // DD#66(b): `! [[ dispatch ]]` — the dispatch is statement-only, through
    // a `-` too, so `! - [[ … ]]` names the dispatch rather than the `-`.
    if dispatch_in(&stmt).is_some() {
        return Err(dispatch_stmt_only_error(span));
    }
    // DD#70: `! - cmd` is a composition error, not a must-consume rule — `-`
    // has already discarded the result, so `!` has nothing left to invert.
    // Its mirror `- ! cmd` is SB4019 too, raised where the `-` is parsed
    // (`unsuppressible_error`).
    if matches!(&stmt.kind, StmtKind::Suppressed(_)) {
        return Err(parse_error(
            span,
            "SB4019",
            "`!` cannot negate a `-`-suppressed command — `-` and `!` don't \
             combine on one stage (suppress discards the status; `!` inverts it)"
                .to_string(),
        ));
    }
    // Checked on the unit, before the wrapper below would hide what it is.
    reject_trailing_redirects(scanner, &stmt)?;
    // Reviewability (SB4040): `!` on a pipeline (`! a | b`) is rejected. The
    // operand was parsed by `dispatch_statement`, which never folds `|`, so an
    // already-multi-stage pipeline cannot arrive here — the rest of the
    // pipeline is always still ahead as a trailing `|`. Escape hatch: wrap the
    // pipeline in a function and negate the function.
    if matches!(scanner.peek().token, Tok::Pipe) {
        return Err(negated_pipe_error(&stmt, span));
    }
    let mut dashes = Vec::new();
    if let Some(fault) = slot_fault(&stmt, scanner.fn_names(), &mut dashes) {
        return Err(fault.error(Slot::Negation));
    }
    scanner.note_slot_dashes(dashes, Slot::Negation.consumer());
    // Wrap the single unit in a negated 1-command pipeline.
    Ok(Statement::new(
        StmtKind::Pipeline(Pipeline {
            commands: vec![stmt],
            negated: true,
        }),
        span,
    ))
}

/// SB4040 for `! X | …` — or SB4082 when `X` is a source `{ … }` group,
/// which no pipeline takes, negated or not.
fn negated_pipe_error(stmt: &Statement, span: Span) -> Diagnostic {
    if is_braced_group(stmt) {
        return group_postfix_error(Postfix::Pipe, stmt.span);
    }
    negate_pipeline_error(span)
}

/// SB4040: `!` may only negate the **terminal** segment of a pipeline (DD#70).
/// A `!` on a non-terminal stage (`! a | b`, `a | ! b | c`) is rejected — its
/// status is plumbing, and negating it then folding it into the pipefail
/// aggregate is illegible. `a | ! b` (negating the final stage, which supplies
/// the pipeline's result) is allowed. Escape hatch: wrap in a predicate.
fn negate_pipeline_error(span: Span) -> Diagnostic {
    parse_error(
        span,
        "SB4040",
        "`!` may only negate the final stage of a pipeline (`a | ! b`) — a `!` \
         on an earlier stage negates a plumbing status a reviewer can't trace. \
         Wrap the pipeline in a predicate and negate that: \
         `f() { if a | b; then return 0; fi; return 1 }` then `if ! f; then …`"
            .to_string(),
    )
}

// ── suppressed command (- cmd) ───────────────────────────────

/// Whether the scanner stands on a `-` that suppresses (DD#55) — one a
/// command follows. A `-` before a statement it cannot prefix (`- !`,
/// `- attest`, a declaration) is an error, raised by [`parse_suppressed`]
/// through `dispatch_statement`'s `-` arm. Any other `-` is an ordinary word:
/// `- - a` is a command named `-` (SB5011).
fn at_suppression(scanner: &mut Scanner) -> bool {
    is_dash(&scanner.peek().token) && dash_prefixes_command(scanner)
}

/// A `-`: the lexer's standalone `Dash`, or a word that is `-` alone.
fn is_dash(tok: &Tok) -> bool {
    matches!(tok, Tok::Dash) || matches!(tok, Tok::Word(w) if w == "-")
}

/// Whether the token after the `-` at the scanner begins a command the `-`
/// can prefix: a word, or a compound or test keyword. (`until` was missing,
/// so `- until …` fell to the ordinary-word path and failed at its `((`.)
/// `!` is not one: `- !` is SB4019 — see [`unsuppressible_error`].
///
/// A compound or a control transfer still parses here, and DD#55 refuses it
/// on the finished statement ([`suppression_target_error`]), not at the `-`.
fn dash_prefixes_command(scanner: &mut Scanner) -> bool {
    let next = &scanner.peek_n(1).token;
    next.is_word_like()
        || matches!(
            next,
            Tok::If
                | Tok::While
                | Tok::Until
                | Tok::For
                | Tok::Case
                | Tok::DblBracketOpen
                | Tok::DblParen
                | Tok::LBrace
        )
}

fn parse_suppressed(scanner: &mut Scanner, reach: Reach) -> Result<Statement, Diagnostic> {
    let sp = scanner.peek().span;
    let span = span_from(scanner, sp.start);

    if dash_prefixes_command(scanner) {
        // A word-like token or a compound keyword follows the `-`, so a
        // statement is here by construction and no "nothing here" answer is
        // needed at any reach.
        scanner.next(); // consume '-'
        let stmt = parse_suppressed_body(scanner, reach)?;
        Ok(push_suppression_into_pipeline(stmt, span))
    } else if let Some(err) = unsuppressible_error(&scanner.peek_n(1).token, span) {
        Err(err)
    } else if let Some(err) = stray_block_keyword(scanner, 1) {
        Err(err)
    } else {
        // An ordinary word — `- - a`, or a `-` before a terminator or a
        // redirect — is a command named `-` (SB5011).
        parse_simple_or_assignment(scanner)
    }
}

/// The statements a `-` cannot prefix, each with the reason. They used to
/// fall to the ordinary-word path, which named a command `-` (SB5011) or
/// reported an "expected expression" (SB4014) at the wrong token.
fn unsuppressible_error(next: &Tok, span: Span) -> Option<Diagnostic> {
    let (code, message) = match next {
        // DD#70: `-` and `!` don't combine on one stage, in either order.
        Tok::Bang => (
            "SB4019",
            "`-` cannot suppress a `!`-negated command — `-` and `!` don't combine \
             on one stage (`!` inverts the status; suppress discards it). Write \
             `- cmd` without the `!`"
                .to_string(),
        ),
        // DD#24: a failing attest stops the program or takes a branch.
        Tok::Attest => (
            "SB4014",
            "`-` cannot suppress an `attest` — a failing attest must stop the \
             program or take a branch, never fall through with the value unproven. \
             Catch the failure with `if attest …` or `attest … || …`"
                .to_string(),
        ),
        Tok::Str | Tok::Int | Tok::Const | Tok::Array | Tok::Map => (
            "SB4014",
            "`-` suppresses a command, and a declaration is not one — to discard a \
             failure inside its value, put the `-` in the capture: `$(- cmd)`"
                .to_string(),
        ),
        Tok::Fn | Tok::Function => (
            "SB4014",
            "`-` suppresses a command, and a function definition is not one — drop \
             the `-`"
                .to_string(),
        ),
        Tok::End => return Some(retired_end_error(span)),
        Tok::Exit | Tok::Err => (
            "SB4014",
            "`-` suppresses a command, and a terminal handler is not one — drop the \
             `-`"
            .to_string(),
        ),
        _ => return None,
    };
    Some(parse_error(span, code, message))
}

/// The SB4014 text for a `-` before a compound.
fn compound_suppression_message(compound: &str, example: &str) -> String {
    format!(
        "`-` suppresses one command, and {compound} is a compound — put the `-` on \
         each command inside whose failure you mean to discard: `{example}`"
    )
}

/// A `-` before a group. A source `{ … }` there is SB4082's
/// ([`child_group_errors`]). DD#31's split `(( a++, … ))` is one arithmetic
/// statement.
fn group_suppression_error(span: Span, origin: GroupOrigin) -> Option<Diagnostic> {
    match origin {
        GroupOrigin::Braced => None,
        GroupOrigin::ArithComma => Some(arith_suppression_error(span)),
    }
}

/// DD#31: a `-` has nothing to discard on an arithmetic statement (SB4014).
fn arith_suppression_error(span: Span) -> Diagnostic {
    parse_error(
        span,
        "SB4014",
        "`-` has nothing to discard on an arithmetic statement — a write produces \
         no result, and a comparison must be consumed by a condition (DD#31). \
         Drop the `-`"
            .to_string(),
    )
}

/// DD#55/DD#71: a binding has no status, so a `-` before an assignment has
/// nothing to discard (SB4076). It used to discard the status of the
/// captures in the value, so `- x=$(cmd)` ran as `x=$(- cmd)`, reaching
/// through the binding to a command it did not stand before. The advice
/// points at where a `-` can stand instead, if anywhere: before a captured
/// producer with a status to discard ([`capture_has_status`]), unless a
/// `consumer` takes that status (`if x=$(- cmd) {` is SB4025), so there it
/// is to drop the `-`.
fn binding_suppression_error(
    target: &Statement,
    span: Span,
    consumer: Option<String>,
    fns: &FnNames,
) -> Diagnostic {
    let (mut status, mut lookup) = (false, false);
    crate::ir::walk_all_exprs(target, &mut |expr| {
        if let ExprKind::CommandSubstitution(c) = &expr.kind {
            status |= capture_has_status(c, fns);
            lookup |= is_lookup_capture(c);
        }
    });
    let advice = match (consumer, status) {
        (Some(consumer), true) => {
            let message = format!(
                "`-` cannot discard a binding's result here, where the status is for \
                 {consumer} — drop the `-`"
            );
            return parse_error(span, "SB4076", message);
        }
        (None, _) if lookup => {
            "put it inside a bare lookup capture (`x=$(- arg N)` or `x=$(- getenv \
             NAME)`); a defaulted lookup has no status to discard"
        }
        (None, true) => "put it on the command inside the capture (`x=$(- cmd)`)",
        _ => "a binding has none. Drop the `-`",
    };
    let message = format!("`-` cannot discard a binding's result — {advice}");
    parse_error(span, "SB4076", message)
}

/// Whether a `-` before the one producer of `capture`, as parsed, would have
/// a status to discard (`x=$(- cmd)`), by the rules that judge a `-` there:
/// not if the producer's own `-` or `!` consumes it already
/// ([`Statement::producer_status_consumed`]), nor before a compound or a
/// builtin DD#139 runs only as a statement (SB4014, SB5113), nor before a
/// call whose only result the capture consumes
/// ([`crate::ssa::capture_value_only`]) or a void or int function's (SB4076).
/// A pipeline and a redirected command have no value command
/// ([`crate::ir::value_command`]): the capture reads their output, and their
/// status is one to discard.
fn capture_has_status(capture: &Capture, fns: &FnNames) -> bool {
    let [stmt] = capture.statements() else {
        return false;
    };
    if stmt.producer_status_consumed()
        || !matches!(
            stmt.stage_body().kind,
            StmtKind::Command(_) | StmtKind::Pipeline(_)
        )
    {
        return false;
    }
    let Some(c) = crate::ir::value_command(stmt) else {
        return true;
    };
    let ExprKind::Literal(name) = &c.name.kind else {
        return true;
    };
    crate::ssa::BuiltinCmd::from_name(name).capture_role() != crate::ssa::CaptureRole::Statement
        && !crate::ssa::capture_value_only(name, c.args.len())
        && !matches!(fns.class_of(name), Some(FnClass::Void | FnClass::Int))
}

/// Whether a capture, as parsed, holds only an `arg` or `getenv` lookup
/// (DD#101), bare or defaulted.
fn is_lookup_capture(capture: &Capture) -> bool {
    matches!(capture.statements(), [s] if crate::ir::value_command(s).is_some_and(|c| {
        matches!(&c.name.kind, ExprKind::Literal(n) if n == "arg" || n == "getenv")
    }))
}

/// The SB4076 text for a `-` before a control transfer (DD#55).
fn transfer_suppression_message(word: &str, transfer: crate::ssa::ControlTransfer) -> String {
    use crate::ssa::ControlTransfer as T;
    let why = match transfer {
        T::Return => {
            "a `return` hands its status to the caller, which may discard it at the \
             call (`- f`)"
        }
        T::Termination => "it ends the program, and no prefix makes it resumable",
        T::Loop => "a loop transfer has no failure of its own",
    };
    format!("`-` has nothing to discard on `{word}` — {why}. Drop the `-`")
}

/// DD#55: a `-` prefixes one command. A compound — an `if` (the conditional
/// shorthand `cmd && { … }` included), a loop or a `[[ ]]` dispatch — is not
/// one (SB4014). A control transfer has no failure of its own to discard, and
/// a binding has no status at all (both SB4076). Located at the `-`. A source
/// `{ … }` group under a `-` is SB4082's ([`child_group_errors`]). A command
/// whose status an `&&`/`||` tests cannot have it discarded
/// ([`discarded_list_error`]).
///
/// Judged on the finished statement, from [`check_rejected`], rather than as
/// a fatal error at the `-`. A fatal error inside a `{ }` body aborts the
/// whole top-level statement, and recovery then reports its closing `}` as
/// SB4072 (`bug-parse-error-in-block-cascades-sb4072`). A form another rule
/// already forbids keeps that rule's answer: `! - {` (SB4019), `- if a { b }
/// 2>f` (SB4021), `a | - exit` (SB4022), `- exit &` (SB4024), `- exit 2>f`
/// (SB4046) and `- exit 3 && b` (SB4083) all fail during parsing, before this
/// runs, as does a `-` whose discarded status a slot would consume
/// ([`slot_fault`], SB4084). A slot passes a `-` before a binding, which has
/// no status to discard, and it is refused here. `$(- exit)` is SB5113's,
/// because this walk does not enter a capture.
///
/// An arithmetic statement has no status to discard either (DD#31, SB4014).
/// A mutating `(( … ))` is lowered to the assignment it performs, so the
/// scanner remembers which assignments were written that way.
///
/// Where something takes the status of what the `-` stands before — the
/// first operator of its list, or a status slot it stood in
/// ([`Scanner::slot_dash_consumer`]) — that consumer is named.
fn suppression_target_error(stmt: &Statement, scanner: &Scanner) -> Option<Diagnostic> {
    let StmtKind::Suppressed(inner) = &stmt.kind else {
        return None;
    };
    let consumer = first_link(inner)
        .map(|op| Slot::Link(op).consumer())
        .or_else(|| scanner.slot_dash_consumer(stmt.span).map(str::to_string));
    unsuppressible_target_error(dash_target(inner), stmt.span, consumer, scanner)
        .or_else(|| discarded_list_error(inner, stmt.span, scanner.fn_names()))
}

/// [`suppression_target_error`] for what the `-` stands before, located at
/// the `-`, with whatever takes that statement's status.
///
/// **Total over `StmtKind` — do not add a wildcard.** A new compound must
/// be classified here, not admitted by default.
fn unsuppressible_target_error(
    target: &Statement,
    span: Span,
    consumer: Option<String>,
    scanner: &Scanner,
) -> Option<Diagnostic> {
    let (compound, example) = match &target.kind {
        StmtKind::If(_) => (crate::ir::IF_NOUN, "if … { - cmd }"),
        StmtKind::While(w) if w.until => ("an `until` loop", "until … { - cmd }"),
        StmtKind::While(_) => ("a `while` loop", "while … { - cmd }"),
        StmtKind::For(_) | StmtKind::CFor(_) => ("a `for` loop", "for … { - cmd }"),
        // `dispatch_in` is the one place a dispatch is recognised.
        StmtKind::Case(_)
        | StmtKind::Redirected(_)
        | StmtKind::Suppressed(_)
        | StmtKind::Negated(_) => {
            dispatch_in(target)?;
            ("a `[[ ]]` dispatch", "[[ $x == pat { - cmd } ]]")
        }
        StmtKind::Command(_) | StmtKind::ReturnProducer(_) => {
            let (builtin, name) = head_builtin(target)?;
            let transfer = builtin.control_transfer()?;
            return Some(parse_error(
                span,
                "SB4076",
                transfer_suppression_message(name, transfer),
            ));
        }
        StmtKind::Group(g) => return group_suppression_error(span, g.origin),
        StmtKind::ArithTest(_) => return Some(arith_suppression_error(span)),
        StmtKind::Assignment(_) if scanner.wrote_arith_command(target.span) => {
            return Some(arith_suppression_error(span));
        }
        StmtKind::Assignment(_) => {
            return Some(binding_suppression_error(
                target,
                span,
                consumer,
                scanner.fn_names(),
            ));
        }
        // A statement `-` never reaches here: `dash_target` descends a list,
        // `push_suppression_into_pipeline` moves a pipeline's `-` onto its
        // first stage, and a declaration or definition is refused at the `-`
        // (`unsuppressible_error`).
        StmtKind::Declaration(_)
        | StmtKind::Pipeline(_)
        | StmtKind::Function(_)
        | StmtKind::List(_) => return None,
    };
    Some(parse_error(
        span,
        "SB4014",
        compound_suppression_message(compound, example),
    ))
}

/// DD#55: a head `-` belongs to the first command of an `&&`/`||` list
/// alone, and that command's status is what the first operator tests, so
/// `- a || b` leaves the `||` nothing to test (SB4084). A statement's last
/// operand is an action, whose status nothing tests: `a && - b` stands.
fn discarded_list_error(inner: &Statement, span: Span, fns: &FnNames) -> Option<Diagnostic> {
    let op = first_link(inner)?;
    Some(discarded_fault(inner, span, fns)?.error(Slot::Link(op)))
}

/// The statement a head `-` is written before. The `-` belongs to it alone
/// (DD#55), though it parses over the whole `&&`/`||` list or `&` job
/// ([`Reach`]): `- a && b` stands before `a`, the leftmost operand of the
/// left fold.
fn dash_target(inner: &Statement) -> &Statement {
    match &inner.kind {
        StmtKind::List(l) => dash_target(&l.left),
        _ => inner,
    }
}

/// What a `-` prefixes, by where it stands — see [`Reach`].
fn parse_suppressed_body(scanner: &mut Scanner, reach: Reach) -> Result<Statement, Diagnostic> {
    match reach {
        Reach::Statement => parse_statement_here(scanner),
        Reach::Operand => parse_operand_here(scanner),
        Reach::Unit => dispatch_statement(scanner, Reach::Unit),
    }
}

/// A leading `-` on a pipeline suppresses only the FIRST segment (DD#55),
/// so normalize `Suppressed(Pipeline[s0, s1..])` to
/// `Pipeline[Suppressed(s0), s1..]` — a uniform per-segment representation
/// matching the non-first `cmd1 | - cmd2` form. A `-` on any other statement
/// suppresses that whole statement, as before.
fn push_suppression_into_pipeline(stmt: Statement, span: Span) -> Statement {
    let stmt_span = stmt.span;
    match stmt.kind {
        // `- a | b &`: the `&` backgrounds the pipeline; it does not widen the
        // `-`, which is a per-segment operator (DD#70) and still lands on the
        // first segment. The parent's fork check stays on, as for `a | b &`.
        StmtKind::List(mut l)
            if l.op == ListOp::Background && matches!(&l.left.kind, StmtKind::Pipeline(_)) =>
        {
            l.left = Box::new(push_suppression_into_pipeline(*l.left, span));
            Statement::new(StmtKind::List(l), stmt_span)
        }
        // `- !` is SB4019 before its body is parsed (`unsuppressible_error`),
        // so no body here starts with `!`. Neither answer is safe: pushing the
        // `-` into the stage would build `! - X`, the mirror SB4019, and
        // keeping it outside would compile the rejected `- ! X`.
        StmtKind::Pipeline(ref p) if p.negated => {
            unreachable!("`- !` is SB4019 at parse; no `-` body is a negated pipeline")
        }
        StmtKind::Pipeline(mut p) if !p.commands.is_empty() => {
            let first = p.commands.remove(0);
            let fspan = first.span;
            p.commands.insert(
                0,
                Statement::new(StmtKind::Suppressed(Box::new(first)), fspan),
            );
            Statement::new(StmtKind::Pipeline(p), stmt_span)
        }
        other => Statement::new(
            StmtKind::Suppressed(Box::new(Statement::new(other, stmt_span))),
            span,
        ),
    }
}

// ── [[ test ]] ───────────────────────────────────────────────

fn parse_test_command(scanner: &mut Scanner) -> Result<Statement, Diagnostic> {
    let sp = scanner.peek().span;
    let span = span_from(scanner, sp.start);
    scanner.next(); // consume [[

    let test_expr = parse_test_expr(scanner, span)?;

    // DD#66/#71: dispatch form — a `{`, or (for `==`) additional bare-word
    // patterns, after the first `SUBJECT ==|=~ PATTERN` switches from the
    // boolean test to a multi-way dispatch statement.
    if matches!(scanner.peek().token, Tok::LBrace) || dispatch_multi_follows(&test_expr, scanner) {
        return parse_dispatch(scanner, span, test_expr);
    }

    expect(scanner, &Tok::DblBracketClose, span, "expected ']]'")?;

    Ok(Statement::new(
        StmtKind::Command(Command {
            source_name: None,
            name: Expr::new(ExprKind::Literal("[[".to_string()), span),
            best_effort: false,
            args: vec![Expr::new(ExprKind::Test(test_expr), span)],
        }),
        span,
    ))
}

/// DD#71: multi-exact dispatch signal — a bare word (another pattern)
/// following a `==` binary test, as in `[[ $x == a b { … } ]]`. `=~` (and
/// any other op) require an explicit `{` to enter dispatch; a bare word
/// after them is not a second pattern (a `=~` arm is a single regex).
fn dispatch_multi_follows(test_expr: &TestExpr, scanner: &mut Scanner) -> bool {
    matches!(test_expr, TestExpr { kind: TestExprKind::Binary { op, .. }, .. } if op == "==")
        && scanner.peek().token.is_word_like()
}

/// Collect the patterns of one dispatch arm (up to the arm `{`), starting
/// from `pats` (the first, already-parsed pattern). For `==`, multiple
/// space-separated exact patterns are allowed (first-match-wins within the
/// arm); a `=~` arm is a single regex, so no more are collected.
fn collect_arm_patterns(
    scanner: &mut Scanner,
    mut pats: Vec<Expr>,
    op: &str,
) -> Result<Vec<Expr>, Diagnostic> {
    if op == "==" {
        while !matches!(
            scanner.peek().token,
            Tok::LBrace | Tok::DblBracketClose | Tok::OrOr | Tok::AndAnd | Tok::Newline | Tok::Eof
        ) {
            pats.push(parse_operand_word(scanner)?);
        }
    }
    Ok(pats)
}

/// DD#66: parse the `[[ ]]` dispatch form. The first
/// `SUBJECT (==|=~) PATTERN` was already parsed as `first` (a Binary
/// test); the cursor is at the first arm's `{`. Grammar:
/// `PATTERN { group }` (repeated) then an optional `|| { group }` default,
/// closed by `]]`. Lowers to `ir::Case` carrying the `==`/`=~` op.
/// DD#94: inside `[[ … ]]` a newline is trivia, not a terminator — the
/// construct is delimited by `]]`, so an arm list or a spanned test can be laid
/// out over several lines. Called at the parser's structural points rather than
/// in the scanner, because an arm BODY is an ordinary statement list where
/// newlines still separate statements.
fn skip_test_newlines(scanner: &mut Scanner) {
    while matches!(scanner.peek().token, Tok::Newline) {
        scanner.next();
    }
}

/// The remaining arms of a dispatch, after the first. Stops at `]]`, or at the
/// `|| { … }` default arm (which must be last). DD#94: newlines between arms
/// are trivia.
fn parse_dispatch_arms(
    scanner: &mut Scanner,
    span: Span,
    op: &str,
    items: &mut Vec<CaseItem>,
) -> Result<(), Diagnostic> {
    loop {
        skip_test_newlines(scanner);
        match scanner.peek().token {
            Tok::OrOr => {
                // `|| { group }` — the default arm (must be last). No synthetic
                // `*` pattern: DD#71 makes `*` an ordinary literal, so the
                // default is flagged instead.
                scanner.next();
                skip_test_newlines(scanner);
                items.push(CaseItem {
                    patterns: vec![],
                    body: (parse_brace_block(scanner, span)?),
                    is_default: true,
                });
                return Ok(());
            }
            Tok::DblBracketClose => return Ok(()),
            _ => {
                let first = parse_operand_word(scanner)?;
                let pats = collect_arm_patterns(scanner, vec![first], op)?;
                skip_test_newlines(scanner);
                items.push(CaseItem {
                    patterns: pats,
                    body: (parse_brace_block(scanner, span)?),
                    is_default: false,
                });
            }
        }
    }
}

fn parse_dispatch(
    scanner: &mut Scanner,
    span: Span,
    first: TestExpr,
) -> Result<Statement, Diagnostic> {
    let TestExpr {
        kind: TestExprKind::Binary { left, op, right },
        ..
    } = first
    else {
        return Err(parse_error(
            span,
            "SB4028",
            "the `[[ ]]` dispatch form needs `SUBJECT ==|=~ PATTERN { … }`".to_string(),
        ));
    };
    if op != "==" && op != "=~" {
        return Err(parse_error(
            span,
            "SB4028",
            format!("`[[ ]]` dispatch uses `==` or `=~`, not `{op}`"),
        ));
    }

    let value = *left;
    let first_pats = collect_arm_patterns(scanner, vec![*right], &op)?;
    skip_test_newlines(scanner);
    let mut items = vec![CaseItem {
        patterns: first_pats,
        body: (parse_brace_block(scanner, span)?),
        is_default: false,
    }];

    parse_dispatch_arms(scanner, span, &op, &mut items)?;

    expect(scanner, &Tok::DblBracketClose, span, "expected ']]'")?;

    Ok(Statement::new(
        StmtKind::Case(Case { value, items, op }),
        span,
    ))
}

/// Parse a test expression inside [[ ]].
fn parse_test_expr(scanner: &mut Scanner, span: Span) -> Result<TestExpr, Diagnostic> {
    skip_test_newlines(scanner);
    parse_test_or(scanner, span)
}

fn parse_test_or(scanner: &mut Scanner, span: Span) -> Result<TestExpr, Diagnostic> {
    let start = scanner.peek().span.start;
    let (mut left, mut any_and) = parse_test_and_tracked(scanner, span)?;
    skip_test_newlines(scanner);
    let mut any_or = false;
    while matches!(scanner.peek().token, Tok::OrOr) {
        any_or = true;
        scanner.next();
        skip_test_newlines(scanner);
        let (right, right_and) = parse_test_and_tracked(scanner, span)?;
        any_and |= right_and;
        skip_test_newlines(scanner);
        left = TestExpr::new(TestExprKind::Or(Box::new(left), Box::new(right)), span)
            .with_origin(scanner.source_since(start));
    }
    // DD#95: `&&` and `||` in one test group differently inside and outside
    // `[[ ]]`, so sash refuses to choose — say which you meant with `( )`.
    // A parenthesised operand is a *primary* here, so its own `&&`/`||` are
    // checked independently and never count as mixing at this level.
    if any_or && any_and {
        return Err(parse_error(
            span,
            "SB4053",
            "`&&` and `||` in one `[[ ]]` test are ambiguous — sash does not pick \
             a grouping. Use parentheses to say which you mean: \
             `[[ ( a || b ) && c ]]` or `[[ a || ( b && c ) ]]`"
                .to_string(),
        ));
    }
    Ok(left)
}

/// A `&&` chain, plus whether it actually combined one at this level (DD#95:
/// `false` for a lone primary, including a parenthesised group).
fn parse_test_and_tracked(
    scanner: &mut Scanner,
    span: Span,
) -> Result<(TestExpr, bool), Diagnostic> {
    let start = scanner.peek().span.start;
    let mut left = parse_test_not(scanner, span)?;
    skip_test_newlines(scanner);
    let mut had_and = false;
    while matches!(scanner.peek().token, Tok::AndAnd) {
        had_and = true;
        scanner.next();
        skip_test_newlines(scanner);
        let right = parse_test_not(scanner, span)?;
        skip_test_newlines(scanner);
        left = TestExpr::new(TestExprKind::And(Box::new(left), Box::new(right)), span)
            .with_origin(scanner.source_since(start));
    }
    Ok((left, had_and))
}

fn parse_test_not(scanner: &mut Scanner, span: Span) -> Result<TestExpr, Diagnostic> {
    let start = scanner.peek().span.start;
    if matches!(scanner.peek().token, Tok::Bang) {
        scanner.next();
        let inner = parse_test_primary(scanner, span)?;
        Ok(TestExpr::new(TestExprKind::Not(Box::new(inner)), span)
            .with_origin(scanner.source_since(start)))
    } else {
        parse_test_primary(scanner, span)
    }
}

fn parse_test_primary(scanner: &mut Scanner, span: Span) -> Result<TestExpr, Diagnostic> {
    let start = scanner.peek().span.start;
    let test = parse_test_primary_inner(scanner, span)?;
    Ok(test.with_origin(scanner.source_since(start)))
}

fn parse_test_primary_inner(scanner: &mut Scanner, span: Span) -> Result<TestExpr, Diagnostic> {
    if matches!(scanner.peek().token, Tok::LParen) {
        return parse_test_group(scanner, span);
    }
    if let Some(unary) = try_parse_leading_unary(scanner, span)? {
        return Ok(unary);
    }
    let left = parse_test_operand(scanner, span)?;
    parse_test_binary_tail(left, scanner, span)
}

fn parse_test_group(scanner: &mut Scanner, span: Span) -> Result<TestExpr, Diagnostic> {
    scanner.next();
    let inner = parse_test_expr(scanner, span)?;
    expect(
        scanner,
        &Tok::RParen,
        span,
        "expected ')' in test expression",
    )?;
    Ok(inner)
}

fn try_parse_leading_unary(
    scanner: &mut Scanner,
    span: Span,
) -> Result<Option<TestExpr>, Diagnostic> {
    let Tok::Word(ref w) = scanner.peek().token else {
        return Ok(None);
    };
    // Either a `-X` file/emptiness test, or a DD#93 content-shape test
    // (`i?`/`p?`/`g?`) — those carry a `?` suffix instead of a `-` prefix,
    // so the shape check has to admit both. `len() >= 2` keeps the bare
    // `?` (implicit `-n`) out of this path.
    let looks_like_op = w.len() >= 2 && (w.starts_with('-') || w.ends_with('?'));
    if !looks_like_op || !is_unary_test_op(w) {
        return Ok(None);
    }
    let op = w.clone();
    scanner.next();
    let operand = parse_test_operand(scanner, span)?;
    Ok(Some(TestExpr::new(
        TestExprKind::Unary {
            op,
            operand: Box::new(operand),
        },
        span,
    )))
}

/// The outcome of looking for a glued (`$x==a`) operator in a test operand.
pub(crate) enum CompactOp {
    /// A glued operator on a `$`-initial word: a real comparison.
    Found(Box<Expr>, String, Box<Expr>),
    /// A glued operator on a word that starts with static text (`ab==$x`).
    /// DD#118 reserves the glued spelling for the `$`-initial template, so
    /// this is an error rather than a different answer than bash gives.
    LiteralInitial(String),
    /// No glued operator here.
    None,
}

/// Try to extract a compact `==` or `=~` operator from an Expr. The `[[ ]]`
/// lexer always splits `==`/`=~` into its own token, so a compact dispatch
/// subject (`$x==a`) always arrives as a `Concat` whose operator is a
/// *middle* part (`Concat([$x, "==", a])`) — never a single glued
/// `Literal("a==b")` and never an operator glued to the subject/pattern. So
/// only the `Concat` middle-part case is reachable; every other shape is a
/// non-compact operand (`_ => None`).
fn extract_compact_operator(expr: &Expr) -> CompactOp {
    match &expr.kind {
        ExprKind::Concat(parts) => extract_from_concat(parts, expr.span),
        _ => CompactOp::None,
    }
}

/// Extract a compact `==`/`=~` operator that appears as a *middle* part of a
/// `Concat` (`Concat([subject, "==", pattern])`) — the only shape the lexer can
/// produce for a compact dispatch operator (it splits `==`/`=~` into their own
/// token). A subject/pattern spanning several parts is rejoined via
/// `build_expr_from_parts`.
///
/// DD#118: the glued spelling is recognised only when the word **starts with
/// an expansion**. A word beginning with static text reads as data, and
/// accepting a glued operator there is what let `[[ ab==$x ]]` answer
/// differently from bash without saying so.
fn extract_from_concat(parts: &[Expr], span: Span) -> CompactOp {
    let found = (1..parts.len().saturating_sub(1)).find_map(|i| {
        let ExprKind::Literal(s) = &parts[i].kind else {
            return None;
        };
        let op = match_operator(s)?;
        Some((i, op))
    });
    let Some((i, op)) = found else {
        return CompactOp::None;
    };
    if !starts_with_expansion(parts) {
        return CompactOp::LiteralInitial(op);
    }
    let left = build_expr_from_parts(&parts[..i], span);
    let right = build_expr_from_parts(&parts[i + 1..], span);
    CompactOp::Found(Box::new(left), op, Box::new(right))
}

/// Whether the word carries the `$` sigil that marks the glued template.
/// `Literal`, `SingleQuoted` and `DoubleQuoted` are the static-text kinds;
/// everything else is an expansion and spells a leading `$`.
fn starts_with_expansion(parts: &[Expr]) -> bool {
    !matches!(
        parts[0].kind,
        ExprKind::Literal(_) | ExprKind::SingleQuoted(_) | ExprKind::DoubleQuoted(_)
    )
}

/// The fix-it text for a glued operator on a static-initial word. `==`
/// commutes, so swapping the operands is a real second option; `=~` does not
/// — its subject must stay on the left — so it is only offered the spacing.
fn glued_operator_hint(op: &str) -> String {
    if op == "==" {
        "a glued `==` needs the left operand to start with `$`; either space the \
         operator (`WORD == $var`) or swap the operands (`$var==WORD`)"
            .to_string()
    } else {
        "a glued `=~` needs the left operand to start with `$`; space the operator \
         (`WORD =~ $var`). The operands cannot be swapped — `=~` takes the subject \
         on the left."
            .to_string()
    }
}

/// Match if a literal is exactly an operator ("==" or "=~").
fn match_operator(s: &str) -> Option<String> {
    if s == "==" {
        Some("==".to_string())
    } else if s == "=~" {
        Some("=~".to_string())
    } else {
        None
    }
}

/// Rejoin one side of a compact operator from a slice of `Concat` parts. A
/// single part is returned as-is; several parts (`$x$y==ab`, `ab==a$x`) are
/// re-wrapped in a `Concat`.
///
/// The empty slice cannot occur: both call sites slice a `Concat` around a
/// *middle* index `i` drawn from `1..len-1`, so `parts[..i]` holds at least
/// `parts[0]` and `parts[i+1..]` at least `parts[len-1]`. Returning
/// `Literal("")` here would make an empty subject or pattern out of a program
/// that has neither — a plausible wrong answer rather than a loud one.
fn build_expr_from_parts(parts: &[Expr], span: Span) -> Expr {
    match parts {
        [] => unreachable!("compact operator is a middle part, so neither side is empty"),
        [single] => single.clone(),
        _ => Expr::new(ExprKind::Concat(parts.to_vec()), span),
    }
}

fn parse_test_binary_tail(
    left: Expr,
    scanner: &mut Scanner,
    span: Span,
) -> Result<TestExpr, Diagnostic> {
    match &scanner.peek().token {
        Tok::Word(w) if is_binary_test_op(w) => {
            let op = w.clone();
            scanner.next();
            parse_binary_rhs(left, op, scanner, span)
        }
        Tok::Eq => {
            let at = scanner.peek().span.start;
            Err(parse_error(
                span_from(scanner, at),
                "SB4067",
                "`=` is not a comparison operator; write `==` for string equality \
                 (a single `=` always assigns)"
                    .to_string(),
            ))
        }
        Tok::Bang => {
            let at = scanner.peek().span.start;
            Err(parse_error(
                span_from(scanner, at),
                "SB4067",
                "`!` is not valid after a test operand; write `!=` for string \
                 inequality, or `!` before the whole test to negate it"
                    .to_string(),
            ))
        }
        Tok::Lt => {
            scanner.next();
            parse_binary_rhs(left, "<".to_string(), scanner, span)
        }
        Tok::Gt => {
            scanner.next();
            parse_binary_rhs(left, ">".to_string(), scanner, span)
        }
        _ => parse_compact_test(left, scanner, span),
    }
}

fn parse_compact_test(
    left: Expr,
    scanner: &mut Scanner,
    span: Span,
) -> Result<TestExpr, Diagnostic> {
    // Try to extract a compact `==` or `=~` operator from the left operand
    // (e.g., `$x==a` in `[[ $x==a { ... } ]]`)
    match extract_compact_operator(&left) {
        CompactOp::Found(left_expr, op, right_expr) => {
            return Ok(TestExpr::new(
                TestExprKind::Binary {
                    left: left_expr,
                    op,
                    right: right_expr,
                },
                span,
            ));
        }
        CompactOp::LiteralInitial(op) => {
            return Err(parse_error(left.span, "SB4069", glued_operator_hint(&op)));
        }
        CompactOp::None => {}
    }
    // A word with no operator after it is a "bare word test" only when
    // the test is otherwise complete. If some other token interrupted
    // it, that token is the real fault and "expected `]]`" is the
    // better diagnosis (e.g. `[[ a&b == x ]]`, where `&` ends the word).
    if !at_test_end(scanner) {
        return Err(parse_error(span, "SB4014", "expected ']]'".to_string()));
    }
    Err(parse_error(
        left.span,
        "SB4068",
        "a bare word is not a test; write `-n WORD` to test that it is \
                 non-empty, or `-z WORD` that it is empty"
            .to_string(),
    ))
}

/// The tokens that can legally follow a complete test operand.
fn at_test_end(scanner: &mut Scanner) -> bool {
    matches!(
        scanner.peek().token,
        Tok::DblBracketClose
            | Tok::AndAnd
            | Tok::OrOr
            | Tok::RParen
            | Tok::LBrace
            | Tok::Semi
            | Tok::Newline
    )
}

fn parse_binary_rhs(
    left: Expr,
    op: String,
    scanner: &mut Scanner,
    span: Span,
) -> Result<TestExpr, Diagnostic> {
    // DD#94: the operator has been consumed and an operand is owed, so a
    // newline here continues the test rather than ending it — the same
    // pending-operator rule the arithmetic separators use.
    skip_test_newlines(scanner);
    let right = if op == "=~" {
        // DD#71: the `=~` RHS is an operand word (metachars literal, quote/
        // $-aware, absorbed to the next whitespace/`]]`). No bespoke regex
        // collector.
        let word = parse_operand_word(scanner)?;
        // An unquoted pattern that contains `((` ends the word there, because
        // the lexer has already taken the two parens as the arithmetic
        // opener. Left alone this surfaces as "expected `]]`" from
        // `parse_test_command`, which names a delimiter the input does not
        // lack — say what actually happened instead.
        if matches!(scanner.peek().token, Tok::DblParen) {
            return Err(parse_error(
                span,
                "SB4014",
                "`((` in an unquoted regex is read as the arithmetic opener \
                 `$(( … ))`, so the pattern ends before it — quote the pattern \
                 (`=~ '^((a))$'`) or separate the parens (`^(a(b))$`)"
                    .to_string(),
            ));
        }
        word
    } else {
        parse_test_operand(scanner, span)?
    };
    Ok(TestExpr::new(
        TestExprKind::Binary {
            left: Box::new(left),
            op,
            right: Box::new(right),
        },
        span,
    ))
}

fn parse_test_operand(scanner: &mut Scanner, span: Span) -> Result<Expr, Diagnostic> {
    // Don't consume ]] or && or ||
    if matches!(
        scanner.peek().token,
        Tok::DblBracketClose | Tok::AndAnd | Tok::OrOr | Tok::RParen
    ) {
        return Err(parse_error(
            span,
            "SB4014",
            "expected operand in test expression".to_string(),
        ));
    }
    parse_expr(scanner)
}

fn is_unary_test_op(op: &str) -> bool {
    matches!(
        op,
        "-f" | "-d"
            | "-e"
            | "-r"
            | "-w"
            | "-x"
            | "-s"
            | "-L"
            | "-h"
            | "-n"
            | "-z"
            // DD#93 Part C: content-shape tests. The `?` suffix keeps them out
            // of bash's saturated `-X` namespace and reserves room for the
            // remaining POSIX classes (`a?`, `d?`, `l?`, `s?`, …) later.
            | "i?" // strict, i64-representable integer (renamed from `-i`)
            | "p?" // non-empty, all bytes ASCII printable (0x20–0x7E)
            | "g?" // non-empty, all bytes ASCII graph (0x21–0x7E)
            | "cpath?" // conservative absolute-path spelling
            | "0?" // contains a counted NUL byte
            | "r?" // complete candidate is a valid regex (DD132)
            | "-b"
            | "-c"
            | "-p"
            // stat-mode bits. `file_test_op_code` has implemented these as
            // codes 10/12/13 all along; they were simply never listed here,
            // so `[[ -k f ]]` parsed as two words and reported SB4014.
            // (`-g` is the mode bit; the content-shape test is `g?` above.)
            | "-k"
            | "-g"
            | "-u"
            | "-S"
            | "-t"
            | "-O"
            | "-G"
            | "-N"
            | "-o"
            | "-v"
            | "-R"
            | "-a" // exists (deprecated but still works)
    )
}

fn is_binary_test_op(op: &str) -> bool {
    matches!(
        op,
        "==" | "!=" | "=~" | "-eq" | "-ne" | "-lt" | "-le" | "-gt" | "-ge" | "-nt" | "-ot" | "-ef"
    )
}

// ── attest ────────────────────────────────────────────────────

fn parse_attest(scanner: &mut Scanner) -> Result<Statement, Diagnostic> {
    let sp = scanner.peek().span;
    let span = span_from(scanner, sp.start);
    scanner.next(); // consume 'attest'

    // First identifier: a scalar variable, or the first attest-all binder.
    let first = expect_word(scanner, span, "expected variable name after 'attest'")?;

    let lit = |s: String| Expr::new(ExprKind::Literal(s), span);

    // Scalar form `attest VAR [[…]]` is just the var; attest-all forms
    // (`attest BINDER… in ARRAY [[…]]`) collect binders then the array.
    // A bare unary operator (the DD#93 Part B shorthand, `attest VAR OP`)
    // also ends the lead — without this the operator would be swallowed as
    // another binder and fail looking for `in`. So does `((` (DD#93 Part D,
    // `attest SOURCE (( TARGET = SOURCE ))`), which is scalar-only.
    let mut args: Vec<Expr> = if matches!(scanner.peek().token, Tok::DblBracketOpen | Tok::DblParen)
        || peek_unary_test_op(scanner).is_some()
    {
        vec![lit(first)]
    } else {
        parse_attest_all_lead(scanner, first, span)?
    };

    // Expect the predicate: `[[ … ]]`, the DD#93 Part D `(( … ))`, or the
    // Part B bare-unary shorthand. Mandatory — see `parse_attest_predicate`.
    args.push(parse_attest_predicate(scanner, &args, span)?);

    Ok(Statement::new(
        StmtKind::Command(Command {
            source_name: None,
            name: Expr::new(ExprKind::Literal("attest".to_string()), span),
            best_effort: false,
            args,
        }),
        span,
    ))
}

/// The attest predicate, in its three spellings — and it is **mandatory**.
///
/// Every form DD#93 documents carries one, and `classify_attest` answers
/// `None` without it, which `handle_attest_stmt` treats as impossible: its
/// ICE says "`attest` shape is fixed by `parse_attest` before lowering
/// (SB4014)". That was false. The scalar path is guarded — this is only
/// entered after a `[[`, `((` or unary-operator peek — but the attest-all
/// path is not, so `attest x in a` with nothing after it parsed clean,
/// slipped `check_attest_form`'s `let … else { return }`, and crashed the
/// compiler in the transform. Raising here is what makes the ICE's claim
/// true.
fn parse_attest_predicate(
    scanner: &mut Scanner,
    args: &[Expr],
    span: Span,
) -> Result<Expr, Diagnostic> {
    if matches!(scanner.peek().token, Tok::DblBracketOpen) {
        scanner.next();
        let test_expr = parse_test_expr(scanner, span)?;
        expect(
            scanner,
            &Tok::DblBracketClose,
            span,
            "expected ']]' in attest",
        )?;
        Ok(Expr::new(ExprKind::Test(test_expr), span))
    } else if matches!(scanner.peek().token, Tok::DblParen) {
        // DD#93 Part D: the int-assignment is the predicate. Parsed as an
        // attest predicate, never as a free arithmetic statement — which is
        // why the bare source needs no DD#77 disposition here.
        scanner.next();
        let arith = parse_arith_command(scanner, span)?;
        Ok(Expr::new(ExprKind::Arithmetic(Box::new(arith)), span))
    } else if let Some(op) = peek_unary_test_op(scanner) {
        // DD#93 Part B: `attest VAR OP` ≡ `attest VAR [[ OP $VAR ]]`.
        scanner.next();
        Ok(Expr::new(
            ExprKind::Test(attest_shorthand_test(&op, args, span)),
            span,
        ))
    } else {
        // Reachable only from the attest-all lead (DD#113 keeps `(( … ))`
        // scalar-only, so `[[ … ]]` or a Part B operator is what can follow).
        Err(parse_error(
            span,
            "SB4014",
            "expected '[[ … ]]' or a test operator in attest-all (attest x in a [[ … ]])"
                .to_string(),
        ))
    }
}

/// A bare word that is a unary test operator (`-n`, `-f`, `i?`, …). Same
/// shape check as `try_parse_leading_unary`: `-X`, or a DD#93 `?`-suffixed
/// content-shape test, with `len() >= 2` excluding the bare `?`.
fn peek_unary_test_op(scanner: &mut Scanner) -> Option<String> {
    let Tok::Word(ref w) = scanner.peek().token else {
        return None;
    };
    let looks_like_op = w.len() >= 2 && (w.starts_with('-') || w.ends_with('?'));
    (looks_like_op && is_unary_test_op(w)).then(|| w.clone())
}

/// DD#93 Part B: build the predicate the shorthand stands for, applying `op`
/// to the name(s) the attest binds. The operator binds them by construction,
/// so a wrong-var predicate (SB5020) cannot be written in this form.
///
/// `lead` is the args collected so far — the same shapes `classify_attest`
/// decodes: `[var]`, `[binder, array]`, `[key, val, map]`.
fn attest_shorthand_test(op: &str, lead: &[Expr], span: Span) -> TestExpr {
    let unary = |name: &str| {
        TestExpr::new(
            TestExprKind::Unary {
                op: op.to_string(),
                operand: Box::new(Expr::new(ExprKind::SimpleExpansion(name.to_string()), span)),
            },
            span,
        )
    };
    let name_at = |i: usize| match lead.get(i).map(|e| &e.kind) {
        Some(ExprKind::Literal(s)) => s.clone(),
        _ => unreachable!("parse_attest builds each binder as a literal name"),
    };
    match lead.len() {
        // `attest k v in m OP` — the map form's predicate must validate BOTH
        // binders (SB5020), so the operator applies to each (DG 2026-09-07).
        3 => TestExpr::new(
            TestExprKind::And(Box::new(unary(&name_at(0))), Box::new(unary(&name_at(1)))),
            span,
        ),
        // `attest x OP` (scalar) and `attest e in a OP` (attest-all) both
        // bind the first name — the variable, or the element binder.
        _ => unary(&name_at(0)),
    }
}

/// DD#61 attest-all lead: `BINDER… in ARRAY`. Returns the binder literals
/// followed by the array literal (the trailing `[[ test ]]` is parsed by
/// the caller).
fn parse_attest_all_lead(
    scanner: &mut Scanner,
    first: String,
    span: Span,
) -> Result<Vec<Expr>, Diagnostic> {
    let mut binders = vec![first];
    while !matches!(scanner.peek().token, Tok::In) {
        let Tok::Word(_) = &scanner.peek().token else {
            return Err(parse_error(
                span,
                "SB4014",
                "expected 'in' in attest-all (attest x in a [[ … ]])".to_string(),
            ));
        };
        binders.push(expect_word(
            scanner,
            span,
            "expected binder name in attest",
        )?);
    }
    scanner.next(); // consume 'in'
    let array = expect_word(scanner, span, "expected array name after 'in' in attest")?;
    // DD#113 reserves arithmetic attest-all shape errors for validate's SB5054.
    if binders.len() > 2 && !matches!(scanner.peek().token, Tok::DblParen) {
        return Err(parse_error(
            span,
            "SB4014",
            "attest-all takes one array binder or two map binders before 'in'".to_string(),
        ));
    }
    binders.push(array);
    Ok(binders
        .into_iter()
        .map(|s| Expr::new(ExprKind::Literal(s), span))
        .collect())
}

// ── simple commands and assignments ──────────────────────────

fn parse_simple_or_assignment(scanner: &mut Scanner) -> Result<Statement, Diagnostic> {
    let sp = scanner.peek().span;
    let span = span_from(scanner, sp.start);

    if looks_like_assignment(scanner) {
        return parse_binding_statement(scanner, sp.start, span);
    }
    if let Some(name) = looks_like_regex_mutation(scanner) {
        return parse_regex_mutation(scanner, span, &name);
    }
    parse_command(scanner, span)
}

/// One binding of a plain list, starting at `start`. Another binding
/// continues the list (DD#71 rule 3); whatever else starts a statement needs
/// a separator first.
fn parse_binding_statement(
    scanner: &mut Scanner,
    start: usize,
    span: Span,
) -> Result<Statement, Diagnostic> {
    let stmt = parse_assignment(scanner, span)?;
    if looks_like_assignment(scanner) || !begins_statement(scanner) {
        return Ok(stmt);
    }
    let head = scanner.consumed_source_since(start).to_string();
    let bare = matches!(&stmt.kind, StmtKind::Assignment(a)
        if matches!(&a.value.kind, ExprKind::Literal(v) if v.is_empty()))
        && head.ends_with('=');
    Err(unseparated_binding_error(
        scanner,
        bare.then_some(head.as_str()),
    ))
}

/// `name = value` / `name += value` / `name[idx] = value` shape probe.
/// Doesn't consume any tokens.
fn looks_like_assignment(scanner: &mut Scanner) -> bool {
    let head = scanner.peek();
    let Tok::Word(w) = &head.token else {
        return false;
    };
    let w = w.clone();
    let w_end = head.span.end;
    let w_start = head.span.start;
    if let Some((name, _)) = w.split_once('[') {
        return is_identifier(name) && scanner.subscript_has_assign_op(w_start + name.len());
    }
    let next = scanner.peek_n(1);
    let has_operator = matches!(next.token, Tok::Eq | Tok::PlusAssign);
    let eq = next.span;
    has_operator
        && is_identifier(&w)
        && (eq.start == w_end || scanner.peek_n(2).span.start != eq.end)
}

/// `var =~ s/pat/rep/` shape probe. Returns the var name (cloned) if
/// the pattern matches; doesn't consume any tokens.
fn looks_like_regex_mutation(scanner: &mut Scanner) -> Option<String> {
    let Tok::Word(w) = &scanner.peek().token else {
        return None;
    };
    if !is_identifier(w) {
        return None;
    }
    let w = w.clone();
    let Tok::Word(next_w) = &scanner.peek_n(1).token else {
        return None;
    };
    if next_w == "=~" {
        Some(w)
    } else {
        None
    }
}

fn parse_assignment(scanner: &mut Scanner, span: Span) -> Result<Statement, Diagnostic> {
    let name_tok = scanner.peek().clone();
    let Tok::Word(raw_name) = name_tok.token else {
        // `parse_simple_or_assignment` reaches here only when
        // `looks_like_assignment` matched, and that returns false unless
        // `scanner.peek()` is a `Tok::Word` — the very token inspected above.
        unreachable!(
            "looks_like_assignment guarantees a Tok::Word head, got {:?}",
            name_tok.token
        )
    };

    let (name, index) = parse_assignment_lhs(scanner, raw_name, span)?;

    let glued = scanner.next_is_adjacent();
    let op = parse_assign_op(scanner);
    let value = parse_binding_value(scanner, name_tok.span.start, glued, span)?;

    Ok(Statement::new(
        StmtKind::Assignment(Assignment {
            name,
            index,
            op,
            value,
        }),
        span,
    ))
}

/// What a binding's value is, read just after its `=` or `+=`; `glued` says
/// whether that operator touched the name. A value is an operand word
/// (DD#71) and an `=` binds only symmetrically (DD#100, DD#118), so a value
/// standing apart from a glued `=` is no value at all: `a= x` binds `a` to
/// the empty string before `x`, which is a statement of its own, as `{ a= }`
/// leaves the `}` to close its block. An end of statement does the same,
/// and so does an enclosing closer after a spaced `=` (`{ msg = }`). A
/// closer glued to the `=` is an ordinary character of the value. `(`
/// opens a collection literal when it touches a glued `=` or follows a
/// spaced one; standing apart from a glued `=` it is SB4085.
fn parse_binding_value(
    scanner: &mut Scanner,
    start: usize,
    glued: bool,
    span: Span,
) -> Result<Expr, Diagnostic> {
    if binding_value_is_empty(scanner, glued) {
        return Ok(Expr::new(ExprKind::Literal(String::new()), span));
    }
    if matches!(scanner.peek().token, Tok::LParen) {
        return parse_collection_value(scanner, start, glued, span);
    }
    parse_assignment_value(scanner)
}

/// Whether the binding's value is empty: at an end of statement, at whatever
/// stands apart from a glued `=` except `(`, and at a closer after a spaced
/// `=`.
fn binding_value_is_empty(scanner: &mut Scanner, glued: bool) -> bool {
    if scanner.at_eof() {
        return true;
    }
    match scanner.peek().token {
        Tok::Newline | Tok::Semi => true,
        Tok::LParen => false,
        Tok::RBrace | Tok::RParen if !glued => true,
        _ => glued && !scanner.next_is_adjacent(),
    }
}

/// A collection literal, whose `(` touches a glued `=` or follows a spaced
/// one; standing apart from a glued `=` it is SB4085.
fn parse_collection_value(
    scanner: &mut Scanner,
    start: usize,
    glued: bool,
    span: Span,
) -> Result<Expr, Diagnostic> {
    if glued && !scanner.next_is_adjacent() {
        let head = scanner.consumed_source_since(start).to_string();
        let (at, _) = follower(scanner);
        return Err(parse_error(
            at,
            "SB4085",
            format!(
                "`{head}` with a space after it has an empty value, so this `(` cannot \
                 begin one — a collection literal touches the operator: `{head}(…)` (DD#71)"
            ),
        ));
    }
    scanner.next();
    parse_array_literal(scanner, span)
}

/// Read and write keys share their bracket extent and operand-word parser.
fn parse_assignment_lhs(
    scanner: &mut Scanner,
    raw_name: String,
    span: Span,
) -> Result<(String, Option<Expr>), Diagnostic> {
    let Some((name, _)) = raw_name.split_once('[') else {
        scanner.next();
        return Ok((raw_name, None));
    };
    let open = scanner.peek().span.start + name.len();
    let (index, origin) = scanner.take_subscript(open).unwrap_or_else(|| {
        unreachable!("looks_like_assignment guarantees `{raw_name}` must close its `[`")
    });
    let index = parse_subscript_index(&index, span, origin, scanner.fn_names())?;
    Ok((name.to_string(), Some(index)))
}

/// Consume the assignment operator, which is the token immediately after the
/// LHS.
///
/// Both scalar lookahead and the shared subscript extent guarantee this
/// token. Consuming an arbitrary token here previously discarded source.
fn parse_assign_op(scanner: &mut Scanner) -> AssignOp {
    match scanner.peek().token {
        Tok::PlusAssign => {
            scanner.next();
            AssignOp::Append
        }
        Tok::Eq => {
            scanner.next();
            AssignOp::Set
        }
        ref other => unreachable!(
            "looks_like_assignment commits only on a following `=`/`+=`, got {other:?}"
        ),
    }
}

/// Parse regex mutation: `var =~ s/RE/SUB/[flags]`. Desugars to
/// `var = $(sub|gsub "$var" RE SUB)` (DD#63) — RE/SUB are re-parsed as
/// interpolating words, so `$x` in a field expands. The scanner hands over the
/// `s/…` payload verbatim from the source, with the position it starts at, so
/// anything inside a field reports where it is. A payload missing a mandatory
/// `/` delimiter is SB4032.
fn parse_regex_mutation(
    scanner: &mut Scanner,
    span: Span,
    var_name: &str,
) -> Result<Statement, Diagnostic> {
    scanner.next(); // consume variable name
    scanner.next(); // consume =~
    let (raw, origin) = scanner
        .take_sed_stmt_payload()
        .ok_or_else(|| sed_malformed_err(span))?;
    let body = strip_sed_prefix(&raw);
    let subject = quoted_var_subject(var_name, span);
    let value =
        super::expr::build_sed_sub(body, subject, span, origin.after("s/"), scanner.fn_names())?
            .ok_or_else(|| sed_malformed_err(span))?;
    Ok(Statement::new(
        StmtKind::Assignment(Assignment {
            name: var_name.to_string(),
            index: None,
            op: AssignOp::Set,
            value,
        }),
        span,
    ))
}

fn sed_malformed_err(span: Span) -> Diagnostic {
    parse_error(
        span,
        "SB4032",
        "malformed `=~ s/…` substitution — expected s/RE/SUB/[flags] with three `/` delimiters"
            .to_string(),
    )
}

/// Strip the `s/` the *scanner* has already required. `take_sed_stmt_payload`
/// returns `None` unless the payload starts with `s/` — `scan_one_sed_edit`
/// compares those two bytes literally before scanning anything else — so every
/// malformed `=~` payload is rejected there, with SB4032, before the parser
/// sees it. A payload arriving here without the prefix means the scanner and
/// the parser have drifted apart, which is a compiler bug and not a program
/// one. Unreachable by construction, so it is a loud ICE rather than a
/// user-facing diagnostic (DG, 2026-09-19).
pub(crate) fn strip_sed_prefix(raw: &str) -> &str {
    raw.strip_prefix("s/").unwrap_or_else(|| {
        panic!("ICE: sed payload reached the parser without the scanner-required `s/`: {raw:?}")
    })
}

/// `"$var"` as a single interpolating substitution subject.
fn quoted_var_subject(var_name: &str, span: Span) -> Expr {
    let inner = super::expr::magic_sugar_expansion(var_name, span)
        .unwrap_or_else(|| Expr::new(ExprKind::SimpleExpansion(var_name.to_string()), span));
    Expr::new(ExprKind::DoubleQuoted(vec![inner]), span)
}

/// A single-quoted command head denotes a literal command name.
///
/// Quoting is how a name containing a word-break byte is said at all —
/// `'/opt/my tool'` has no bare spelling, and before this the compiler simply
/// could not run such a path. It is *only* for that: DG, 2026-10-10 — a quoted
/// head "should only be used when there is no unquoted way to say the command
/// name", so `'echo'` is SB5096 rather than a second spelling of `echo`.
///
/// Normalizing here rather than in `validate` is deliberate. The rest of the
/// compiler holds "a command head is `ExprKind::Literal`" as an invariant —
/// `ssa_taint` and `capture_purity` both carry an `unreachable!` naming
/// SB5011 as its guarantee — so a `SingleQuoted` head that survived parsing
/// would reach `transform` and ICE. Rewriting it to `Literal` keeps the
/// invariant true by construction.
///
/// An *empty* head is SB4074, a syntax error rather than a resolution one.
/// DG, 2026-10-11: "an empty name can neither name an intrinsic nor an
/// external — strikes me as more of a syntax error". Quoting exists to say a
/// name that has no bare spelling; it is not a way to say the absence of a
/// name. Rejecting it here is what keeps every later pass free of the case:
/// `''` was previously the one spelling that could put an `ExprKind::Literal`
/// of zero length in command position, and it reached `validate` as a *pair*
/// of diagnostics (SB4025 + SB5011) where every other unrunnable head gets
/// exactly one.
///
/// Every head that is not one bare word with a bare spelling is judged here:
/// a quoted one, an escaped one, one spelled in pieces, and a bare word for a
/// name that has no bare spelling (DD#23 rule 10). DG, 2026-10-11, widened
/// the first from a wholly single-quoted head to every quoted *constant*: the
/// six shapes `""`, `"echo"`, `"/bin/echo"`, `"ec"ho`, `ec"ho"` and `'ec'ho`
/// used to fall through to `validate`'s general SB5011, which explains the
/// rejection as "a variable or expansion can't be resolved at compile time" —
/// a cause none of them has. Journal 740 found the same untruth told to
/// unquoted constants: a `$\X` piece (`ech$\\o`, `echo$\n`), a literal `$`
/// (`echo$`, DD#64 rule 4) and a leading `=` (`=1`). Deciding them all here
/// leaves SB5011's text true of every input that still receives it. The bare
/// words (a lone `$`, `=` or `==`, or `t\` before a separator) were told
/// nothing: each compiled, and so did its quoted spelling, giving one name
/// two.
///
/// An escape shows only in the consumed spelling: `$\\` lexes as a cstring
/// word, as `$'\\'` does, with no quote character in it. Pieces show in the
/// shape, a `Concat`, and a bare word's want of quotes in its text.
///
/// One `Concat` is not this family's business: `a-b=1` reads as an assignment
/// whose target is not a name, and `validate`'s assignment message says so
/// whatever the value's quoting (`9x="y"`). Judging it would tell its author
/// to write a command named `'a-b=1'`. `malformed_assignment_target` is the
/// one test of that reading, shared with `validate`.
///
/// Compiler-owned forms such as `[[` already have an unquoted spelling,
/// even when that spelling is a delimiter rather than a bare word.
///
/// `normalize_exec_target` holds `exec`'s target to the same rules (DD#14).
fn normalize_command_head(name: Expr, spelling: &str) -> Result<Expr, Diagnostic> {
    if !head_is_judged(&name, spelling)
        || crate::validate::malformed_assignment_target(&name.kind).is_some()
    {
        return Ok(name);
    }
    judge_constant_head(name, spelling)
}

/// `exec`'s target, held to a head's rules (DD#14). A target has no
/// assignment reading, so an unquoted constant spelled in pieces (`a-b=1`,
/// split at the `=`) is this family's business too: it has no bare spelling,
/// and the one way to say it is one single-quoted word.
fn normalize_exec_target(target: Expr, spelling: &str) -> Result<Expr, Diagnostic> {
    if !head_is_judged(&target, spelling) {
        return Ok(target);
    }
    judge_constant_head(target, spelling)
}

/// Whether a head is anything but one bare word with a bare spelling: quoted,
/// escaped with a `$\X` cstring, spelled in pieces, or a bare word whose text
/// `has_bare_spelling` says needs quoting. That function's bias towards
/// "needs quoting" costs such a word a pair of quotes, as it costs a quoted
/// one: `$` reads bare as the name `$`, but rule 10 gives that name the one
/// spelling `'$'`.
fn head_is_judged(name: &Expr, spelling: &str) -> bool {
    !head_is_bare(spelling)
        || match &name.kind {
            ExprKind::Concat(_) => true,
            ExprKind::Literal(text) => !has_bare_spelling(text),
            _ => false,
        }
}

/// Whether a head's spelling holds neither a quote nor a `$\X` escape.
fn head_is_bare(spelling: &str) -> bool {
    !head_is_quoted(spelling) && !spelling.contains("$\\")
}

fn head_is_quoted(spelling: &str) -> bool {
    spelling.contains(['\'', '"'])
}

/// The quoting rules for a head whose spelling makes them its business.
fn judge_constant_head(name: Expr, spelling: &str) -> Result<Expr, Diagnostic> {
    let Some(text) = constant_head_text(&name.kind) else {
        return Ok(name);
    };
    if text.is_empty() {
        return Err(empty_command_head_diag(name.span));
    }
    // A name no program may run is SB5117's, whatever its quoting, and
    // neither SB5096 message is true of it: no quoting makes it runnable, and
    // `has_bare_spelling` reads a character the source cannot hold (SB4081)
    // as an ordinary word byte. It also keeps every text SB5096 quotes plain.
    if crate::resolve::executed_path_fault(&text).is_some() {
        return Ok(Expr::new(ExprKind::Literal(text), name.span));
    }
    if crate::resolve::is_intrinsic(&text) || has_bare_spelling(&text) {
        return Err(superfluous_quoted_head_diag(&text, spelling, name.span));
    }
    normalize_literal_head(name, text, spelling)
}

fn normalize_literal_head(name: Expr, text: String, spelling: &str) -> Result<Expr, Diagnostic> {
    // Preserve whole quoted literal heads, including decoded ANSI-C quotes. A
    // concatenation is not an alternative spelling of one quoted word, and a
    // bare word does not spell a name that has no bare spelling.
    let text = match name.kind {
        ExprKind::SingleQuoted(text) => text,
        ExprKind::Literal(text) if !head_is_bare(spelling) => text,
        _ => return Err(wrong_quoted_head_diag(&text, name.span)),
    };
    Ok(Expr::new(ExprKind::Literal(text), name.span))
}

/// The compile-time text of a command head, or `None` when any part of it is
/// resolved at runtime.
///
/// **Total over `ExprKind` on purpose — do not add a wildcard.**
fn constant_head_text(kind: &ExprKind) -> Option<String> {
    match kind {
        ExprKind::Literal(s) | ExprKind::SingleQuoted(s) => Some(s.clone()),
        ExprKind::DoubleQuoted(parts) | ExprKind::Concat(parts) => {
            let mut text = String::new();
            for part in parts {
                text.push_str(&constant_head_text(&part.kind)?);
            }
            Some(text)
        }
        // A value, a capture, a file read or an arithmetic result — only the
        // runtime knows these, which is exactly what SB5011 says.
        ExprKind::SimpleExpansion(_)
        | ExprKind::ParameterExpansion(_)
        | ExprKind::Subscript { .. }
        | ExprKind::CommandSubstitution(_)
        | ExprKind::SlurpFile(_)
        | ExprKind::Arithmetic(_) => None,
        // Not a word at all. Rejected elsewhere, and not by a quoting rule.
        ExprKind::Array(_) | ExprKind::AssocArray(_) | ExprKind::Test(_) => None,
    }
}

/// SB4074. Deliberately does not name a spelling: `''` and `""` are both
/// zero-length names, and so is any concatenation of empty quoted pieces.
fn empty_command_head_diag(span: Span) -> Diagnostic {
    parse_error(
        span,
        "SB4074",
        "empty command name — a name of zero length can denote neither a \
         sash intrinsic nor a program on disk; quotes in command position \
         say a name that has no bare spelling, such as a path containing a \
         space, not the absence of a name"
            .to_string(),
    )
}

/// SB5096 for a quoted constant that did not need quoting at all. Renders the
/// text unquoted, because the head may have been written with either quote
/// character or assembled from several pieces, and the advice is the same for
/// all of them: write the one bare word.
///
/// A head that reaches here without a quote in its spelling is escaped. One
/// in pieces without an escape holds a literal `$` or `=`, and a bare word is
/// judged only when it has no bare spelling, so neither has one to offer. The
/// one escape that can leave one is `$\\` (DD#115 rule 5): `$\'` and `$\"`
/// give characters a bare word cannot hold, and the rest give bytes that are
/// SB5117's. Its backslash is literal in a bare word (DD#64 rule 1), so the
/// bare word names the same command — except at the end, where
/// `has_bare_spelling` already says there is none.
fn superfluous_quoted_head_diag(text: &str, spelling: &str, span: Span) -> Diagnostic {
    let message = if head_is_quoted(spelling) {
        format!(
            "command name `{text}` is quoted but can be written without \
             quotes — write `{text}`; quote a command name only when it has \
             no bare spelling, as with a path containing a space"
        )
    } else {
        format!(
            "command name `{text}` is written with an escape but can be \
             written without one — write `{text}`, since a backslash outside \
             `$'…'` is literal; escape a command name only when it has no bare \
             spelling"
        )
    };
    parse_error(span, "SB5096", message)
}

/// SB5096 for a constant that *does* need quoting but is not said the one way
/// sash accepts. Same code as the superfluous case on purpose: both are the
/// single rule "a command name is one bare word, or one quoted word when it
/// has no bare spelling" (DD#23 rule 10), and a second code would split one
/// rule in two.
///
/// Double quotes are not merely redundant here — they are the spelling that
/// interpolates, so accepting them would make the head's constancy an
/// accident of its contents.
///
/// No single-quoted word can hold a `'`, so a name holding one is advised as
/// a `$'…'` word, with `\` and `'` escaped (DD#115). Nothing else in it needs
/// an escape: a name holding a character a reader cannot see is SB5117's,
/// before this is asked.
fn wrong_quoted_head_diag(text: &str, span: Span) -> Diagnostic {
    let (why, form, spelling) = if text.contains('\'') {
        let escaped = text.replace('\\', "\\\\").replace('\'', "\\'");
        (
            ", and no single-quoted word can hold its `'`",
            "`$'…'` word",
            format!("$'{escaped}'"),
        )
    } else {
        ("", "single-quoted word", format!("'{text}'"))
    };
    parse_error(
        span,
        "SB5096",
        format!(
            "command name `{text}` has no bare spelling{why}, so it must be \
             one {form} — write `{spelling}`; double quotes in command \
             position would make the name a runtime value, and a \
             concatenation says in pieces what one quoted word says whole"
        ),
    )
}

/// What a command's head asks of the words after it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ArgRule {
    /// Ordinary words.
    Plain,
    /// `unset`'s targets, each a bare name or `name[INDEX]`.
    Unset,
    /// `exec`'s first word names the program that replaces the process, so it
    /// is held to a command head's quoting rules (DD#14).
    Exec,
}

impl ArgRule {
    /// The rule a command's head gives the words after it.
    fn for_head(head: &Expr) -> Self {
        match &head.kind {
            ExprKind::Literal(name) if name == "unset" => ArgRule::Unset,
            ExprKind::Literal(name) if name == "exec" => ArgRule::Exec,
            _ => ArgRule::Plain,
        }
    }
}

/// Collect a command's words and redirects until a terminator.
fn parse_command_words(
    scanner: &mut Scanner,
    span: Span,
    rule: ArgRule,
) -> Result<(Vec<Expr>, Vec<Redirect>), Diagnostic> {
    let mut args = Vec::new();
    let mut redirects: Vec<Redirect> = Vec::new();
    while !scanner.at_eof() {
        if !parse_command_element(scanner, span, rule, &mut args, &mut redirects)? {
            break;
        }
    }
    Ok((args, redirects))
}

fn parse_command(scanner: &mut Scanner, span: Span) -> Result<Statement, Diagnostic> {
    let start = scanner.peek().span.start;
    let name_expr = parse_expr(scanner)?;
    let name_expr = normalize_command_head(name_expr, scanner.consumed_source_since(start))?;
    let rule = ArgRule::for_head(&name_expr);
    let (args, redirects) = parse_command_words(scanner, span, rule)?;
    let command = command_from_words(name_expr, args)?;

    if !redirects.is_empty() {
        reject_redirect_on_no_output_builtin(&command.name, span)?;
    }

    let mut stmt = Statement::new(StmtKind::Command(command), span);

    if !redirects.is_empty() {
        stmt = Statement::new(
            StmtKind::Redirected(Redirected {
                body: Box::new(stmt),
                redirects,
            }),
            span,
        );
    }

    Ok(stmt)
}

fn command_from_words(mut name: Expr, mut args: Vec<Expr>) -> Result<Command, Diagnostic> {
    let best_effort = matches!(&name.kind, ExprKind::Literal(n) if n == ":") && !args.is_empty();
    if best_effort {
        name = args.remove(0);
        if !matches!(&name.kind, ExprKind::Literal(n) if crate::ir::is_plain_identifier(n)) {
            return Err(parse_error(
                name.span,
                "SB5108",
                "`:` takes a literal void-function name for an ERR attempt; use `_=` to discard a value"
                    .to_string(),
            ));
        }
    }
    Ok(Command {
        source_name: None,
        name,
        args,
        best_effort,
    })
}

/// A `{` has been reached while collecting a command's word list. Decide
/// whether it terminates the list or is an error.
///
/// Adjacency is the discriminator. `echo a{echo z}` glues the brace to the
/// word, which in bash is a literal `a{echo z}`; sash used to end the command
/// there and open an anonymous group, so it silently printed `a` then `z`.
/// That is SB4071. A *spaced* `{` ends the command and opens a group, which
/// SB4082 refuses with advice for that place ([`note_juxtaposed_brace`]). Any
/// `{` inside a control-flow header ends the command too, because it opens
/// the block body (DD#68) — `if /bin/true a{echo y}` stays legal even though
/// the brace is adjacent.
fn brace_after_word(scanner: &mut Scanner) -> Result<bool, Diagnostic> {
    if scanner.in_header() || !scanner.next_is_adjacent() {
        return Ok(false);
    }
    let sp = scanner.peek().span;
    Err(parse_error(
        span_from(scanner, sp.start),
        "SB4071",
        "a `{` here is glued to the preceding word — bash would keep it \
         literal, but in sash an unquoted `{` only opens a body. Quote it for \
         a literal brace (`'a{b}'`)"
            .to_string(),
    ))
}

/// Parse one element of a command's argument/redirect list. Returns
/// `false` at a terminator (`;`, newline, pipe, `{`, `]]`, …) so the
/// caller stops the loop; `true` after consuming an arg or redirect.
fn parse_command_element(
    scanner: &mut Scanner,
    span: Span,
    rule: ArgRule,
    args: &mut Vec<Expr>,
    redirects: &mut Vec<Redirect>,
) -> Result<bool, Diagnostic> {
    if matches!(scanner.peek().token, Tok::LBrace) {
        return brace_after_word(scanner);
    }
    match &scanner.peek().token {
        Tok::Newline
        | Tok::Semi
        | Tok::Pipe
        | Tok::AndAnd
        | Tok::OrOr
        | Tok::Amp
        | Tok::RParen
        | Tok::RBrace
        | Tok::DblSemi
        | Tok::DblBracketClose
        | Tok::Eof => return Ok(false),

        // Redirects
        Tok::Gt
        | Tok::DblGt
        | Tok::Lt
        | Tok::GtAmp
        | Tok::LtAmp
        | Tok::LtGt
        | Tok::AmpGt
        | Tok::HereString => {
            redirects.push(parse_redirect(scanner, span)?);
        }

        // File descriptor before redirect: 2>, 1>, etc.
        Tok::Word(w) if is_fd_number(w) => {
            let w = w.clone();
            parse_fd_prefixed(scanner, &w, span, args, redirects)?;
        }

        _ => args.push(parse_command_arg(scanner, rule, args)?),
    }
    Ok(true)
}

fn parse_command_arg(
    scanner: &mut Scanner,
    rule: ArgRule,
    args: &[Expr],
) -> Result<Expr, Diagnostic> {
    match rule {
        ArgRule::Unset => parse_unset_target(scanner, args),
        ArgRule::Exec if args.is_empty() => {
            let start = scanner.peek().span.start;
            let target = parse_expr(scanner)?;
            normalize_exec_target(target, scanner.consumed_source_since(start))
        }
        ArgRule::Exec | ArgRule::Plain => parse_expr(scanner),
    }
}

fn parse_unset_target(scanner: &mut Scanner, args: &[Expr]) -> Result<Expr, Diagnostic> {
    if matches!(
        args.last().map(|arg| &arg.kind),
        Some(ExprKind::Subscript { .. })
    ) && scanner.next_is_adjacent()
    {
        let start = scanner.peek().span.start;
        return Err(unset_target_error(span_from(scanner, start)));
    }
    parse_unset_arg(scanner)
}

fn parse_unset_arg(scanner: &mut Scanner) -> Result<Expr, Diagnostic> {
    let token = scanner.peek().clone();
    let Tok::Word(word) = token.token else {
        return parse_expr(scanner);
    };
    let name = word.split_once('[').map_or(word.as_str(), |(name, _)| name);
    let open = token.span.start + name.len();
    if !is_identifier(name) || scanner.byte_at(open) != Some(b'[') {
        return parse_expr(scanner);
    }
    let span = span_from(scanner, token.span.start);
    let (index, origin) = scanner
        .take_subscript(open)
        .ok_or_else(|| unset_target_error(span))?;
    let index = parse_subscript_index(&index, span, origin, scanner.fn_names())?;
    Ok(Expr::new(
        ExprKind::Subscript {
            name: name.to_string(),
            index: Box::new(index),
        },
        span,
    ))
}

fn unset_target_error(span: Span) -> Diagnostic {
    parse_error(
        span,
        "SB5063",
        "an unset target must be a bare collection name or name[INDEX]".to_string(),
    )
}

/// Does a file-descriptor word bind to the redirect operator after it?
///
/// bash binds the prefix only when the digits are **adjacent** to the
/// operator. `2>f` redirects fd 2; `2 >f` passes `2` as an argument and
/// redirects stdout. Testing only the operator's token kind — which both
/// call sites did — ate the argument: `echo hi 2 >f` wrote `hi` to stdout
/// and left the file empty, where bash writes `hi 2` to the file. The
/// adjacency test is the same one `looks_like_assignment` uses to tell
/// `x=1` from `x =1`.
fn fd_prefix_binds(scanner: &mut Scanner) -> bool {
    let fd_end = scanner.peek().span.end;
    let next = scanner.peek_n(1);
    next.span.start == fd_end
        && matches!(
            next.token,
            Tok::Gt | Tok::DblGt | Tok::GtAmp | Tok::LtAmp | Tok::Lt | Tok::LtGt
        )
}

/// Consume an fd-tagged redirect whose fd digits are the current token.
/// Only valid when `fd_prefix_binds` just returned true.
fn parse_fd_redirect(scanner: &mut Scanner, w: &str, span: Span) -> Result<Redirect, Diagnostic> {
    // `is_fd_number` guarantees 1-2 ASCII digits at both call sites, so this
    // parse cannot fail; a silent 0 would mean redirecting stdin by accident.
    let fd: u32 = w
        .parse()
        .expect("is_fd_number guarantees a 1-2 digit decimal");
    scanner.next(); // consume FD number
    let mut redir = parse_redirect(scanner, span)?;
    redir.fd = Some(fd);
    Ok(redir)
}

/// Handle a leading file-descriptor word (`2` in `2>err`): if an adjacent
/// redirect operator follows, parse an fd-tagged redirect; otherwise it is
/// a plain argument.
fn parse_fd_prefixed(
    scanner: &mut Scanner,
    w: &str,
    span: Span,
    args: &mut Vec<Expr>,
    redirects: &mut Vec<Redirect>,
) -> Result<(), Diagnostic> {
    if fd_prefix_binds(scanner) {
        redirects.push(parse_fd_redirect(scanner, w, span)?);
    } else {
        args.push(parse_expr(scanner)?);
    }
    Ok(())
}

// ── Redirects ────────────────────────────────────────────────

/// Check for trailing redirects, pipes, and list operators after any statement.
fn maybe_wrap_redirects(scanner: &mut Scanner, stmt: Statement) -> Result<Statement, Diagnostic> {
    let result = wrap_pipeline_part(scanner, stmt)?;
    parse_trailing_list_op(scanner, result)
}

/// Collect zero or more trailing redirect operators (`>`, `>>`,
/// `<`, `>&`, `<&`, `<>`, `&>`, `<<<`, and the bare-fd-prefixed
/// `N>` / `N<` family). Stops at the first non-redirect token.
fn parse_trailing_redirects(
    scanner: &mut Scanner,
    span: Span,
) -> Result<Vec<Redirect>, Diagnostic> {
    let mut redirects = Vec::new();
    while let Some(redir) = next_trailing_redirect(scanner, span)? {
        redirects.push(redir);
    }
    Ok(redirects)
}

/// A bare redirect operator, with no file-descriptor prefix.
fn is_redirect_op(tok: &Tok) -> bool {
    matches!(
        tok,
        Tok::Gt
            | Tok::DblGt
            | Tok::Lt
            | Tok::GtAmp
            | Tok::LtAmp
            | Tok::LtGt
            | Tok::AmpGt
            | Tok::HereString
    )
}

/// One step of the trailing-redirect loop: the next redirect, or `None`
/// once the token stream has moved past them. A digit word that does *not*
/// bind (`2 >f`) ends the run rather than being consumed — it is an
/// argument, and belongs to whatever parses next.
fn next_trailing_redirect(
    scanner: &mut Scanner,
    span: Span,
) -> Result<Option<Redirect>, Diagnostic> {
    if is_redirect_op(&scanner.peek().token) {
        return parse_redirect(scanner, span).map(Some);
    }
    match binding_fd_word(scanner) {
        Some(w) => parse_fd_redirect(scanner, &w, span).map(Some),
        None => Ok(None),
    }
}

/// The fd digits of an fd-tagged redirect at the cursor (`2` in `2>f`), or
/// `None`. Such a redirect has no operator token of its own: it is a digit
/// word glued to the operator, and a digit word that does not bind (`2 >f`)
/// is an argument.
fn binding_fd_word(scanner: &mut Scanner) -> Option<String> {
    let Tok::Word(w) = &scanner.peek().token else {
        return None;
    };
    let w = w.clone();
    (is_fd_number(&w) && fd_prefix_binds(scanner)).then_some(w)
}

/// If a `|` follows, consume one more pipeline stage and wrap as a
/// `Pipeline`. Flattens nested pipelines from the right-hand side
/// so `a | b | c` produces a flat 3-stage pipeline.
fn parse_trailing_pipeline(
    scanner: &mut Scanner,
    stmt: Statement,
) -> Result<Statement, Diagnostic> {
    if !matches!(scanner.peek().token, Tok::Pipe) {
        return Ok(stmt);
    }
    let span = stmt.span;
    let mut commands = vec![stmt];
    // The guard above already consumed the only question about this token, and
    // nothing since has advanced the scanner, so this stage is unconditional.
    // It was a `while` once, and re-testing the same token was how the old code
    // could fall through without consuming anything — the path that dropped a
    // trailing `|` on the floor (SB4056).
    let pipe_span = scanner.peek().span;
    scanner.next();
    skip_terminators(scanner);
    // Same hole as the list operators: with no stage after the `|` the loop
    // simply fell out and the pipeline was returned as its left side alone,
    // so `echo a |` compiled and printed `a`. bash rejects it.
    //
    // A stage is a list *operand*, not a statement: the old `parse_statement`
    // here let the last stage swallow a trailing `&&`/`||`/`&`, so `a | b &`
    // backgrounded `b` alone and then failed as a "compound" final stage
    // (SB4022), although DD#55 makes a background pipeline legal. `&&`/`||`
    // after a pipeline is SB4023, raised where the list is folded.
    let Some(next_stmt) = parse_list_operand(scanner)? else {
        return Err(parse_error(
            span_from(scanner, pipe_span.start),
            "SB4056",
            "`|` has no right-hand side — a pipeline needs a command on both sides".to_string(),
        ));
    };
    append_pipeline_stage(&mut commands, next_stmt);
    // `commands` started at one stage and `append_pipeline_stage` pushes or
    // extends on every arm — and no `Pipeline` is built anywhere with an empty
    // `commands` (the only two sites are this one, which needs two, and
    // `parse_negated`'s one-command wrapper). So this is a multi-stage pipeline
    // by construction and the stage checks are unconditional.
    reject_statement_form_pipeline_stage(&commands)?;
    reject_nonconsuming_final_stage(&commands)?;
    Ok(Statement::new(
        StmtKind::Pipeline(Pipeline {
            commands,
            negated: false,
        }),
        span,
    ))
}

/// Append a parsed `|`-stage, flattening a nested pipeline (right-associative
/// `a | b | c` → one flat stage list). Any other stage is kept in its
/// per-segment form — see [`segment_form`]. A non-terminal `!`
/// (`a | ! b | c`) never reaches here — `parse_negated` rejects it (SB4040)
/// because the negated unit has a trailing `|`.
fn append_pipeline_stage(commands: &mut Vec<Statement>, next_stmt: Statement) {
    match next_stmt.kind {
        StmtKind::Pipeline(p) if !p.negated => commands.extend(p.commands),
        _ => commands.push(segment_form(next_stmt)),
    }
}

/// A negated stage (`a | ! b`) arrives from `parse_negated` as
/// `Pipeline{[b], negated:true}`; keep the negation as a per-segment
/// `Negated(b)` marker instead of flattening it away (DD#70 terminal-segment
/// negation). A `-` stage never holds one: `a | - ! b` is SB4019 (DD#70).
fn segment_form(stage: Statement) -> Statement {
    let span = stage.span;
    let kind = match stage.kind {
        StmtKind::Pipeline(p) if p.negated => {
            let inner = p.commands.into_iter().next().unwrap();
            StmtKind::Negated(Box::new(inner))
        }
        other => other,
    };
    Statement::new(kind, span)
}

/// Name the statement form a stage is, or `None` if it is an ordinary command.
/// `[[ … ]]` and `attest` parse to a `Command` whose *name* is the literal
/// `"[["` / `"attest"`, which is exactly why the pipeline path mistook them
/// for externals. `(( n = 2 ))` lowers to an `Assignment`, so "a variable
/// assignment" names it too, and so does a comma with a write,
/// `(( n++, n < 3 ))`, whose group exists only because a part writes
/// (DD#31); only the arithmetic *test* is `(( … ))`.
fn statement_form_label(stmt: &Statement) -> Option<&'static str> {
    match &stmt.kind {
        StmtKind::Command(c) => match &c.name.kind {
            ExprKind::Literal(n) if n == "[[" => Some("`[[ … ]]`"),
            ExprKind::Literal(n) if n == "attest" => Some("`attest`"),
            _ => None,
        },
        StmtKind::Assignment(_) => Some("a variable assignment"),
        StmtKind::Group(Group {
            origin: GroupOrigin::ArithComma,
            ..
        }) => Some("a variable assignment"),
        StmtKind::Declaration(_) => Some("a variable declaration"),
        StmtKind::ArithTest(_) => Some("`(( … ))`"),
        _ => None,
    }
}

/// SB4022: a pipeline stage runs in a forked child, so a stage whose effect
/// lands on the process that runs it does nothing the program can see.
///
/// Two populations. The statement forms — `[[ … ]]`, `attest`, `(( … ))`, an
/// assignment, a declaration — are not commands at all: a test's status is
/// discarded and an assignment is lost, which made `(( n = 2 )) | cat`
/// silently do nothing, and `[[` / `attest` reached codegen as an ordinary
/// command *named* `[[`. Then the in-process builtins
/// ([`crate::ssa::BuiltinCmd::acts_on_its_process`]): `cd`, `exit`, `return`,
/// `wait`, `argv a`, … compiled as a stage and died at run time with "bare
/// command passed to sash_exec", in any position, the last included. The one
/// builtin a stage may be is DD#122's reader, `readline`/`read` as the *last*
/// stage, which runs in the parent — under a `-` or `!`, but not under a
/// redirect, which no backend lowers (`a | readline x <f` crashed, and `2>`
/// failed the same way).
///
/// The advice is the statement's own: wrapping one in a function only moves
/// it into the function's forked child. Compound commands (`if`, `for`,
/// `match`) in a *non-final* stage are rejected by [`reject_compound_postfix`]
/// (the `|` follows the compound, so the parser sees it as a postfix); in the
/// *final* stage by `reject_nonconsuming_final_stage`. `&&`/`||` on a test
/// stays legal — only the pipe discards the result.
fn reject_statement_form_pipeline_stage(commands: &[Statement]) -> Result<(), Diagnostic> {
    let last = commands.len() - 1;
    for (i, stmt) in commands.iter().enumerate() {
        if let Some(message) = stage_fault(stmt, i == last) {
            return Err(parse_error(stmt.stage_body().span, "SB4022", message));
        }
    }
    Ok(())
}

/// Why a stage cannot run in a forked child, or `None` if it can.
fn stage_fault(stmt: &Statement, is_last: bool) -> Option<String> {
    // Through the stage's wrappers, so `- [[ … ]] | cat` cannot smuggle a
    // test past this check.
    let stage = stmt.stage_body();
    if let Some(what) = statement_form_label(stage) {
        return Some(format!(
            "{what} isn't allowed as a pipeline stage — a stage runs in a forked \
             child, so its result is discarded; run it as its own statement"
        ));
    }
    in_process_stage_fault(stmt, stage, is_last)
}

/// The in-process builtin half of [`stage_fault`]. `stage` is `stmt`'s
/// [`Statement::stage_body`]; `stmt` keeps the marks, so a redirect on the
/// last-stage reader is still visible. A value split (`read SRC ARRAY`) is a
/// `read` that reads nothing, so it is no pipe reader, in any position.
fn in_process_stage_fault(stmt: &Statement, stage: &Statement, is_last: bool) -> Option<String> {
    let (builtin, name) = in_process_builtin(stage)?;
    if matches!(&stage.kind, StmtKind::Command(c) if c.is_value_split()) {
        return Some(value_split_stage_message(is_last));
    }
    if !stage.is_pipe_reader() {
        return Some(in_process_stage_message(builtin, name));
    }
    if !is_last {
        return Some(format!(
            "`{name}` runs in this process only as a pipeline's last stage — an \
             earlier stage is a forked child, so the variable it sets would be \
             lost; run it as its own statement"
        ));
    }
    if stmt.stage_marks().0.is_pipe_reader() {
        return None;
    }
    Some(format!(
        "a redirect on `{name}` isn't allowed when it is a pipeline's last stage — \
         it reads the pipe in the parent; drop the redirect, or read the file in \
         a statement of its own"
    ))
}

/// Why a value split cannot be a pipeline stage. Only the last stage may read
/// the pipe, so only there does the advice offer `read ARRAY`, which an
/// earlier stage would be refused too.
fn value_split_stage_message(is_last: bool) -> String {
    let or_read = if is_last {
        ", or read the pipe with `read ARRAY`"
    } else {
        ""
    };
    format!(
        "`read SRC ARRAY` splits a value instead of reading its stdin, so it \
         isn't allowed as a pipeline stage — a stage runs in a forked child, \
         which would lose the array; run it as its own statement{or_read}"
    )
}

fn in_process_stage_message(builtin: crate::ssa::BuiltinCmd, name: &str) -> String {
    if builtin == crate::ssa::BuiltinCmd::Exec {
        return "`exec` isn't allowed as a pipeline stage — a stage already runs in a \
                forked child, so `exec` there replaces or rewires that child, not the \
                program; write the command without `exec`, or run `exec` as its own \
                statement"
            .to_string();
    }
    format!(
        "`{name}` isn't allowed as a pipeline stage — a stage runs in a forked child, \
         so `{name}` would act on the child and its effect would be lost; run it as \
         its own statement"
    )
}

/// The builtin `stmt` runs, if it is one whose effect lands on the process
/// that runs it ([`crate::ssa::BuiltinCmd::acts_on_its_process`]) — what a
/// forked child, a pipeline stage or a `&` job, would discard.
fn in_process_builtin(stmt: &Statement) -> Option<(crate::ssa::BuiltinCmd, &str)> {
    head_builtin(stmt).filter(|(builtin, _)| builtin.acts_on_its_process())
}

/// What a command statement runs, by its literal head, with the name as
/// written: `BuiltinCmd::Other` for a function or an external, `None` for an
/// expansion head or any other statement. A DD#74 `return <producer>` runs
/// `return` too: as a stage (`a | return b`) it was refused as "a compound
/// command".
fn head_builtin(stmt: &Statement) -> Option<(crate::ssa::BuiltinCmd, &str)> {
    let name = match &stmt.kind {
        StmtKind::Command(c) => match &c.name.kind {
            ExprKind::Literal(name) => name.as_str(),
            _ => return None,
        },
        StmtKind::ReturnProducer(_) => "return",
        _ => return None,
    };
    Some((crate::ssa::BuiltinCmd::from_name(name), name))
}

/// DD#122: the final stage of a pipeline must *consume* the pipe.
///
/// A pipeline delivers its data one of two ways. An ordinary command stage is
/// forked and inherits the pipe as fd 0. A `while` final stage runs in the
/// **parent** — that is the whole point of the shape, since
/// `cmd | while readline v; do (( n = n + 1 )); done` leaves `n` set where
/// bash, which subshells the loop, loses it — so the pipe reaches it only
/// through a `readline`/`read`.
///
/// Every other compound is forked like bash's `( … )`: it reads the pipe and
/// then throws away everything it assigned. `cmd | if readline g; then …;
/// fi` took the right branch and lost `g`, and `cmd | { readline g; }` read
/// a line into `g` and left it unset, with no diagnostic. That is exactly
/// the bundling DD#38 rejects `( … )` for, arriving through a different
/// syntactic door — so it gets DD#38's answer, and SB4022's existing advice:
/// wrap it in a function, which *is* a legal stage. A source `{ … }` group is
/// no compound now but a retired spelling (SB4082), with the same advice.
///
/// Runs after [`reject_statement_form_pipeline_stage`], which has specific
/// wording for the statement forms and the in-process builtins. The default
/// here is to reject, so a new `StmtKind` fails closed.
///
/// A `while` or `until` that reads the pipe never carries `!` here: DD#143
/// refuses a loop as `!`'s operand (SB4083) when the stage is parsed. The loop
/// runs in this process and its own status never joins the pipeline's, so
/// there is nothing for the `!` to invert.
///
/// A reader in such a loop may not carry a redirect ([`redirected_reader_fault`]),
/// which is checked first: a loop whose only reader is redirected does not read
/// the pipe either, and the redirect is the reason.
///
/// The messages name the keyword the user wrote ([`While::keyword`]).
fn reject_nonconsuming_final_stage(commands: &[Statement]) -> Result<(), Diagnostic> {
    let stage = &commands[commands.len() - 1];
    let last = stage.stage_body();
    if let Some(err) = redirected_reader_fault(last) {
        return Err(err);
    }
    match &last.kind {
        StmtKind::Command(_) => Ok(()),
        StmtKind::While(w) if !last.binds_a_pipe_reader() => Err(parse_error(
            last.span,
            "SB4073",
            format!(
                "this `{}` is a pipeline's last stage but never reads it — the \
                 loop runs in the parent, so the pipe reaches it only through \
                 `readline` or `read`; add one, or drop the `|`",
                w.keyword()
            ),
        )),
        StmtKind::While(_) => Ok(()),
        StmtKind::Group(g) if g.origin == GroupOrigin::Braced => Err(group_error(
            last.span,
            "consume the pipe with `while readline NAME { … }` or `read ARRAY`, or make \
             the commands a function and put its call in the pipeline",
        )),
        _ => Err(parse_error(
            last.span,
            "SB4022",
            "a compound command isn't allowed as a pipeline's last stage — it \
             runs in a forked child, so everything it assigns is discarded; \
             consume the pipe with `while readline NAME` or `read ARRAY`, or \
             wrap the compound in a function"
                .to_string(),
        )),
    }
}

/// SB4077 (DD#122): a redirect on a reader that a final-stage loop binds to
/// the pipe. The redirect takes the pipe's place, whatever its descriptor —
/// lowering suspends the loop's binding across every redirect — so the reader
/// reads its own stdin, or what the redirect names, and not the pipe the loop
/// is bound to. The redirect is refused rather than given that meaning. A
/// redirected *call* is not a reader the loop binds: it is legal here, and
/// SB4079 counts what it reads beneath its redirect as a read of what the
/// redirect names, not of the stdin the loop runs on.
fn redirected_reader_fault(last: &Statement) -> Option<Diagnostic> {
    let StmtKind::While(w) = &last.kind else {
        return None;
    };
    let (span, name) = last.redirected_pipe_reader()?;
    let keyword = w.keyword();
    let article = if keyword == "until" { "an" } else { "a" };
    Some(parse_error(
        span,
        "SB4077",
        format!(
            "`{name}` can't take a redirect in {article} `{keyword}` that is a \
             pipeline's last stage — a reader there reads the pipe (DD#122), and \
             a redirect would put something else in the pipe's place; drop the \
             redirect, or read the file before the pipeline"
        ),
    ))
}

/// SB4053 (DD#95): `&&` and `||` mixed in one command list. The advice differs
/// from the `[[ ]]` case: there is no grouping construct out here, and none is
/// wanted — a command list that needs a grouping is asking to be an `if` or a
/// dispatch.
fn mixed_list_error(span: Span) -> Diagnostic {
    parse_error(
        span,
        "SB4053",
        "`&&` and `||` in one list are ambiguous — sash does not pick a grouping. \
         `a && b || c` could mean `(a && b) || c` or `a && (b || c)`. Use \
         `if a && b { … } else { … }`, or the `[[ … { … } || { … } ]]` dispatch \
         form"
            .to_string(),
    )
}

/// If `&&`, `||`, or `&` follows, wrap `stmt` in a `List` with the
/// matching `ListOp`. `&` produces `Background` with a synthetic
/// `true` right-hand side, or SB4024 for a job whose effect would be lost
/// with its child ([`background_list_op`]); the binary ops parse one more
/// operand each. A `{ … }` block on the right ends the chain as the `if` it
/// spells ([`conditional_block`]).
fn parse_trailing_list_op(
    scanner: &mut Scanner,
    mut left: Statement,
) -> Result<Statement, Diagnostic> {
    // `&&` / `||` are equal-precedence and LEFT-associative:
    // `A && B || C` is `(A && B) || C`. Loop, folding left.
    //
    // DD#95: a chain must not MIX the two. Inside `[[ ]]` the same text groups
    // as `A || (B && C)` (`&&` binds tighter, as in C/Go/Rust/Python); out here
    // it is `(A || B) && C` (equal precedence, as in POSIX shell). Rather than
    // let one text mean two things, sash rejects the mixture — and out here
    // there is nothing to group with, because the answer is `if` or dispatch.
    let mut chain_op: Option<ListOp> = None;
    // The operand just before the next operator.
    let mut operand = LinkOperand::of(&left, scanner.fn_names());
    loop {
        let Some((op, spelling)) = and_or_operator(&scanner.peek().token) else {
            return finish_list(scanner, left);
        };
        check_and_or_link(&operand, chain_op.as_ref(), &op, spelling, left.span)?;
        scanner.note_slot_dashes(
            std::mem::take(&mut operand.dashes),
            Slot::Link(spelling).consumer(),
        );
        chain_op = Some(op.clone());
        let right = match parse_and_or_operand(scanner, spelling)? {
            AndOrRight::Operand(right) => *right,
            AndOrRight::Block(block) => {
                return conditional_block(scanner, left, op, block, spelling)
            }
        };
        operand = LinkOperand::of(&right, scanner.fn_names());
        let span = left.span;
        left = Statement::new(
            StmtKind::List(List {
                op,
                left: Box::new(left),
                right: Box::new(right),
            }),
            span,
        );
    }
}

/// `&&` / `||` and their spellings; any other token ends the chain.
fn and_or_operator(tok: &Tok) -> Option<(ListOp, &'static str)> {
    match tok {
        Tok::AndAnd => Some((ListOp::And, "&&")),
        Tok::OrOr => Some((ListOp::Or, "||")),
        _ => None,
    }
}

/// The end of a chain: a trailing `&` backgrounds all of it.
fn finish_list(scanner: &mut Scanner, left: Statement) -> Result<Statement, Diagnostic> {
    if matches!(scanner.peek().token, Tok::Amp) {
        return background_list_op(scanner, left);
    }
    note_juxtaposed_brace(scanner, &left);
    Ok(left)
}

/// The span of a multi-stage pipeline. A negated one-command `Pipeline` is a
/// single unit, so `! a && b` is not one.
fn plain_pipeline_span(stmt: &Statement) -> Option<Span> {
    match &stmt.kind {
        StmtKind::Pipeline(p) if !p.negated => Some(stmt.span),
        _ => None,
    }
}

/// The operand before an `&&`/`||`, as [`check_and_or_link`] judges it: its
/// span when it is a multi-stage pipeline, and why it cannot fill the
/// operator's status slot, if it cannot (DD#143).
struct LinkOperand {
    pipeline: Option<Span>,
    fault: Option<SlotFault>,
    /// The `-`s on the way to its status, recorded once an operator follows.
    dashes: Vec<Span>,
}

impl LinkOperand {
    fn of(stmt: &Statement, fns: &FnNames) -> Self {
        let mut dashes = Vec::new();
        let fault = slot_fault(stmt, fns, &mut dashes);
        LinkOperand {
            pipeline: plain_pipeline_span(stmt),
            fault,
            dashes,
        }
    }
}

/// The three rules on a `&&`/`||` link, checked before its right operand, in
/// this order.
///
/// DD#55 / SB4023: the operand on the operator's left may not be a pipeline —
/// `&&`/`||` after a pipeline is ambiguous postfix (what does it test?), the
/// same rule as on a compound. A pipeline as the *consequent* (`A && a | b`)
/// is fine, because no operator follows it.
///
/// DD#95 / SB4053: one chain does not mix `&&` and `||`. Its `if … else`
/// advice also repairs an operand that fails the next rule.
///
/// DD#143 / SB4083: the operand fills the operator's status slot, so it is a
/// producer — `exit 1 && b` and `break || b` leave before there is a status
/// to test. A statement's last operand fills no slot (`cmd || exit 1`).
fn check_and_or_link(
    operand: &LinkOperand,
    chain_op: Option<&ListOp>,
    op: &ListOp,
    spelling: &str,
    span: Span,
) -> Result<(), Diagnostic> {
    if let Some(pipeline) = operand.pipeline {
        return Err(parse_error(
            pipeline,
            "SB4023",
            "`&&` / `||` on a pipeline isn't allowed — use `if pipeline; then …; fi`".to_string(),
        ));
    }
    if matches!(chain_op, Some(prev) if prev != op) {
        return Err(mixed_list_error(span));
    }
    match &operand.fault {
        Some(fault) => Err(fault.error(Slot::Link(spelling))),
        None => Ok(()),
    }
}

/// The right of a `&&` / `||`: an operand, or the block of the conditional
/// shorthand `cmd && { … }` / `cmd || { … }`.
enum AndOrRight {
    Operand(Box<Statement>),
    Block(Body),
}

/// Consume a `&&` / `||` and parse its right operand, or the block a `{` opens
/// there.
fn parse_and_or_operand(scanner: &mut Scanner, spelling: &str) -> Result<AndOrRight, Diagnostic> {
    let op_start = scanner.peek().span.start;
    scanner.next(); // consume && / ||
    skip_terminators(scanner);
    if matches!(scanner.peek().token, Tok::LBrace) {
        return and_or_block(scanner, spelling).map(AndOrRight::Block);
    }
    // A missing right operand is a syntax error (SB4056), not an implicit
    // `true`. The old `.unwrap_or(true_cmd)` silently turned `echo a &&`
    // into `echo a && true`, which compiled and ran while bash rejects the
    // text outright. (`background_list_op` still synthesises a `true` — a
    // trailing `&` genuinely has no right operand.)
    let Some(right) = parse_list_operand(scanner)? else {
        return Err(parse_error(
            span_from(scanner, op_start),
            "SB4056",
            format!(
                "`{}` has no right-hand side — a list operator needs a command \
                 on both sides",
                spelling
            ),
        ));
    };
    // DD#66(b): an `&&`/`||` operand is a boolean position, so `a && [[ … ]]`
    // and `a && - [[ … ]]` are refused like `if [[ … ]]`.
    if let Some(d) = dispatch_in(&right) {
        return Err(dispatch_stmt_only_error(d.span));
    }
    if let Some(err) = binding_list_operand(scanner, &right, spelling) {
        return Err(err);
    }
    Ok(AndOrRight::Operand(Box::new(right)))
}

/// SB4085 for a list of bindings as the right operand of `&&`/`||`. A lone
/// binding there is conditional; with a second one after it, nothing says
/// whether that one is too (DD#71 rule 3). A declaration's declarators make
/// the same list.
fn binding_list_operand(
    scanner: &mut Scanner,
    right: &Statement,
    spelling: &str,
) -> Option<Diagnostic> {
    let (span, second) = match &right.kind {
        StmtKind::Assignment(_) if looks_like_assignment(scanner) => {
            let (span, text) = follower(scanner);
            let name = text.split('[').next().unwrap_or_default().to_string();
            (span, name)
        }
        // At the second binding, as for a plain list: one binding alone is a
        // legal operand, so the second is what makes this a list.
        StmtKind::Declaration(d) if d.assignments.len() > 1 => {
            let second = &d.assignments[1];
            (second.start(right.span), second.name.clone())
        }
        _ => return None,
    };
    Some(parse_error(
        span,
        "SB4085",
        format!(
            "a list of bindings can't be an operand of `{spelling}` (DD#71) — write `cmd \
             {spelling} {{ …; … }}` to make each binding conditional, or bind `{second}` in a \
             statement of its own to bind it regardless"
        ),
    ))
}

/// The block of `cmd && { … }` / `cmd || { … }` (the `{` is at the cursor).
///
/// A header's own condition list refuses it (SB4027): the shorthand is an
/// `if`, so it leaves no status for the header to test, and a `{` there
/// cannot be told from the header's body. A body or capture nested in the
/// header is not its list ([`Scanner::set_header_list`]).
fn and_or_block(scanner: &mut Scanner, spelling: &str) -> Result<Body, Diagnostic> {
    let start = scanner.peek().span.start;
    let span = span_from(scanner, start);
    // Parsed even when refused, so recovery resumes after its `}` rather
    // than reporting that `}` as closing nothing (SB4072).
    let block = parse_brace_block(scanner, span)?;
    if scanner.in_header_list() {
        return Err(parse_error(
            span,
            "SB4027",
            format!(
                "`cmd {spelling} {{ … }}` can't stand in a condition — it is an `if` \
                 statement, which has no status to test; write the test as an `&&`/`||` \
                 list of commands (e.g. `if a && b {{ … }}`)"
            ),
        ));
    }
    Ok(block)
}

/// DD#68's conditional shorthand: `cmd && { … }` is `if cmd { … }`, and
/// `cmd || { … }` is `if cmd { } else { … }`. `left` is the whole chain so
/// far, so `a && b && { c }` is `if a && b { c }`.
///
/// The block ends the chain. What follows it is the postfix on an `if`, a
/// compound (SB4021–SB4024), and its message names the shorthand the user
/// wrote rather than an `if` they did not.
fn conditional_block(
    scanner: &mut Scanner,
    left: Statement,
    op: ListOp,
    block: Body,
    spelling: &str,
) -> Result<Statement, Diagnostic> {
    let span = left.span;
    let origin = left.source.origin;
    let condition = Body::new(vec![left], span).with_origin(origin);
    let stmt = match op {
        ListOp::And => make_if(span, condition, block, vec![], None),
        ListOp::Or => make_if(
            span,
            condition,
            Body::new(vec![], span),
            vec![],
            Some(block),
        ),
        ListOp::Background => unreachable!("`and_or_operator` yields only `&&` and `||`"),
    };
    match postfix_at(scanner) {
        Some(postfix) => Err(block_postfix_error(postfix, span, spelling)),
        None => Ok(stmt),
    }
}

/// SB4021–SB4024 for a postfix on `cmd && { … }` / `cmd || { … }`.
fn block_postfix_error(postfix: Postfix, span: Span, spelling: &str) -> Diagnostic {
    let (code, what, advice) = match postfix {
        Postfix::Redirect => (
            "SB4021",
            "a redirect",
            "wrap it in a function and redirect the function's call",
        ),
        Postfix::Pipe => (
            "SB4022",
            "a pipe",
            "wrap it in a function and pipe the function's call",
        ),
        Postfix::ListOp => (
            "SB4023",
            "`&&` / `||`",
            "continue inside the braces, or write `if cmd { … } else { … }` for two branches",
        ),
        Postfix::Background => (
            "SB4024",
            "`&`",
            "wrap it in a function and background the function's call",
        ),
    };
    parse_error(
        span,
        code,
        format!(
            "{what} on `cmd {spelling} {{ … }}` isn't allowed — it is an `if` statement, \
             a compound command; {advice}"
        ),
    )
}

/// Parse one `&&`/`||` chain operand or `|` stage: a command + its
/// pipeline/redirects, but NOT a trailing list operator (the caller loops,
/// left-associative).
///
/// Keeps its `Option` unlike the rest of the statement parsers: `None` here
/// is live, and is what `parse_and_or_operand` and `parse_trailing_pipeline`
/// turn into SB4056 for a dangling `/bin/true &&` or `/bin/true |`.
fn parse_list_operand(scanner: &mut Scanner) -> Result<Option<Statement>, Diagnostic> {
    skip_terminators(scanner);
    if scanner.at_eof() {
        return Ok(None);
    }
    parse_operand_here(scanner).map(Some)
}

/// [`parse_list_operand`] once the caller has established an operand is here
/// — also what a `-` in operand position prefixes ([`Reach::Operand`]).
fn parse_operand_here(scanner: &mut Scanner) -> Result<Statement, Diagnostic> {
    // An operand-level `-` takes the whole operand, its own redirects and
    // pipe included, so it is not wrapped a second time here. That second
    // wrap met a compound's fd-prefixed redirect after the first had passed
    // it by: `a && - { b } 2>f` and `a | - { b } 2>f` reached an ICE.
    if at_suppression(scanner) {
        return parse_suppressed(scanner, Reach::Operand);
    }
    let stmt = dispatch_statement(scanner, Reach::Operand)?;
    reject_arith_comma_list_op(&stmt, scanner)?;
    if is_compound(&stmt.kind) {
        // Compounds can't take a postfix `&&`/`||`/redirect/pipe (SB4023/…).
        reject_compound_postfix(stmt, scanner)
    } else {
        wrap_pipeline_part(scanner, stmt)
    }
}

/// SB4046 for a trailing redirect on a builtin that produces no output.
///
/// `parse_command` is the one place that can see both the command head and
/// its trailing redirects before they are fused into a `Redirected` node, so
/// it is where the closed allow-list is applied. Rejecting here rather than in
/// a later pass is deliberate: the two sites that used to discard these
/// redirects (the `_ => {}` in `attach_redirects_to_last_inst`, and the
/// codegen arms that take no `redirects` parameter) are both downstream, and a
/// gate upstream of both means neither can be reached holding a redirect it
/// would silently drop.
///
/// Only a *literal* head is judged. `$cmd >f` is an expansion whose value is
/// unknown here and is an external command anyway, so it is allowed through —
/// the same reasoning `normalize_command_head` uses to leave expansions to
/// SB5011.
///
/// Asks [`crate::resolve::head_may_take_redirect`], not
/// `BuiltinCmd::may_take_redirect`. The enum predicate cannot answer for a
/// name `from_name` does not know, and the twelve `INTRINSICS` value
/// producers are exactly those names.
fn reject_redirect_on_no_output_builtin(name: &Expr, span: Span) -> Result<(), Diagnostic> {
    let ExprKind::Literal(n) = &name.kind else {
        return Ok(());
    };
    if crate::resolve::head_may_take_redirect(n) {
        return Ok(());
    }
    Err(parse_error(
        span,
        "SB4046",
        format!(
            "a redirect cannot attach to `{n}` — redirects attach to a command that produces output"
        ),
    ))
}

/// Redirects + pipeline (`|`), but NOT trailing list operators.
///
/// No compound arrives: `parse_statement_here` and `parse_operand_here` send
/// one to [`reject_compound_postfix`], and a `return` producer is a command, a
/// `[[ … ]]`, a negated unit or an arithmetic command. The comma group of
/// `return (( a++, a < 3 ))` used to be the exception, answered here as a
/// compound; it is an arithmetic command (see [`is_compound`]). A compound
/// let through would be taken as a pipeline stage before a `|`, or as an
/// `&&`/`||` operand, past the SB4022/SB4023 its own postfix check gives — so
/// the entry is an ICE, not an answer.
fn wrap_pipeline_part(scanner: &mut Scanner, stmt: Statement) -> Result<Statement, Diagnostic> {
    assert!(
        !is_compound(&stmt.kind),
        "ICE: a compound reached wrap_pipeline_part, which would take it as a \
         pipeline stage or list operand past reject_compound_postfix — \
         parse_statement_here and parse_operand_here route compounds there, and \
         no return producer is one"
    );
    reject_trailing_redirects(scanner, &stmt)?;
    parse_trailing_pipeline(scanner, stmt)
}

/// SB4021 / SB4046 for a redirect still pending after `stmt`.
///
/// A command absorbs its own redirects in `parse_simple_command`, so anything
/// left here follows a statement that cannot take one: a test, an assignment,
/// a declaration, an `attest`, or a compound — which arrives only as a `!`
/// operand (`! if a { b } >f`), and is told SB4082 if it is a source `{ … }`
/// group. The redirects are collected rather than peeked at, so an
/// fd-prefixed `2>f`, which has no operator token, is seen too.
fn reject_trailing_redirects(scanner: &mut Scanner, stmt: &Statement) -> Result<(), Diagnostic> {
    if parse_trailing_redirects(scanner, stmt.span)?.is_empty() {
        return Ok(());
    }
    if is_compound(&stmt.kind) {
        return Err(compound_postfix_error(Postfix::Redirect, stmt));
    }
    let what = redirect_reject_noun(&stmt.kind);
    Err(parse_error(
        stmt.span,
        "SB4046",
        format!(
            "a redirect cannot attach to {what} — redirects attach to a command that produces output"
        ),
    ))
}

/// The SB4046 noun for a statement that has a trailing redirect still pending
/// here — or a loud ICE, because there is no such thing as a legal one.
///
/// This used to end in `wrap_with_redirects`, which built a `Redirected` node
/// when `redirects` was non-empty. Branch coverage showed that arm had never
/// run: of 18594 calls, 18574 arrived with no redirects at all and the other
/// 20 all returned SB4046. The reason is that a command absorbs its own
/// trailing redirects in `parse_simple_command` (325 times in the same sweep),
/// so the only kinds that can still be holding one here are precisely the
/// kinds `noncommand_redirect_target` names.
///
/// Deleting the dead arm silently would have been the wrong repair: if some
/// statement kind later gains the ability to carry a redirect past
/// `parse_simple_command`, the `None` case is reached and the redirect would
/// simply vanish from the AST — output going to a file the program never
/// opens, with no diagnostic. Panicking instead turns that regression into a
/// caught ICE.
///
/// **That is not hypothetical — it happened, and this ICE is what caught it.**
/// `parse_attest` builds its `StmtKind::Command` by hand instead of going
/// through `parse_simple_command`, so it never absorbed its trailing
/// redirect, and `attest s [[ -n $s ]] >f` panicked the compiler for all
/// three redirect operators. The repair is an arm in
/// `noncommand_redirect_target`, not a wildcard here. So the older line of
/// this doc — "no source text can reach it" — was false when written, and the
/// unit test that stood in for source coverage could not tell: it constructs
/// the one shape it already knows about. Treat a panic from here as a report
/// that some parser path builds a command without absorbing its redirects,
/// and add the arm rather than silencing the ICE.
///
/// It caught four more from source (2026-10-27), none of them a command:
/// `! [[ … ]] >f`, `! attest … >f` and `return ! (( 1 )) 2>f` arrived holding
/// `parse_negated`'s one-command wrapper, and `return (( a++, a < 3 )) >f` the
/// comma group. A wrapper is not a kind to name here, so that repair was
/// upstream: `parse_negated` checks the unit before wrapping it. The comma
/// group is one — an arithmetic command with a write (DD#31), named in
/// `noncommand_redirect_target` as the assignment it is. A real compound
/// (`! { … } >f`) is answered before a noun is asked for: SB4021, in
/// [`reject_trailing_redirects`].
pub(super) fn redirect_reject_noun(kind: &StmtKind) -> &'static str {
    match noncommand_redirect_target(kind) {
        Some(what) => what,
        None => panic!(
            "ICE: a trailing redirect survived to reject_trailing_redirects on a \
             statement kind that should have absorbed it in parse_simple_command"
        ),
    }
}

/// A redirect may only attach to something that produces output. If `kind` is
/// a function definition, a variable declaration, a variable assignment (a
/// comma with a write, `(( a++, a < 3 ))`, is one: DD#31 splits it into
/// statements, and its group exists only because a part writes), an
/// arithmetic test, or a `[[ … ]]` test, a trailing redirect is illegal
/// (SB4046) — returns the noun for the diagnostic; `None` means a redirect is
/// allowed on this statement kind. (A compound is answered before this is
/// asked: SB4021, from `reject_compound_postfix` or
/// `reject_trailing_redirects`.)
///
/// The two test forms are the later additions. Both produce no output, so
/// bash's behaviour — create and truncate the file, write nothing into it —
/// is a wart rather than a feature. sash parsed the redirect correctly and
/// then discarded it in the transform, which diverged from bash *silently*;
/// DG's call was that a meaningless redirect is an error, not a no-op.
///
/// `attest` is the third, and it arrived as the ICE in `redirect_reject_noun`
/// firing on real source text — which that function's own doc had called
/// unreachable. `parse_attest` builds its `StmtKind::Command` directly and
/// never routes through `parse_simple_command`, so it is the one command that
/// reaches here still holding its trailing redirect. That is precisely the
/// "some statement kind later gains the ability to carry a redirect past
/// `parse_simple_command`" regression the ICE was placed to catch, and it
/// caught it: `attest s [[ -n $s ]] >f` panicked the compiler for every
/// redirect operator. An `attest` produces no output, so it belongs with the
/// tests above rather than being given a redirect to honour.
fn noncommand_redirect_target(kind: &StmtKind) -> Option<&'static str> {
    match kind {
        StmtKind::Function(_) => Some("a function definition"),
        StmtKind::Declaration(_) => Some("a variable declaration"),
        StmtKind::Assignment(_) => Some("a variable assignment"),
        StmtKind::Group(Group {
            origin: GroupOrigin::ArithComma,
            ..
        }) => Some("a variable assignment"),
        StmtKind::ArithTest(_) => Some("an arithmetic test"),
        StmtKind::Command(c) if is_bracket_test(c) => Some("a `[[ … ]]` test"),
        StmtKind::Command(c) if is_named_command(c, "attest") => Some("an `attest`"),
        _ => None,
    }
}

/// The `[[ … ]]` form, which `parse_test_command` builds as a command whose
/// name is the literal `[[`.
fn is_bracket_test(c: &Command) -> bool {
    is_named_command(c, "[[")
}

/// A command whose head is exactly the literal `name`. Only meaningful for
/// the parser-built commands, whose heads are always `ExprKind::Literal`.
fn is_named_command(c: &Command, name: &str) -> bool {
    matches!(&c.name.kind, ExprKind::Literal(n) if n == name)
}

/// `… &`: run the chain `left` as a background job — a `Background` list
/// whose right side is a synthetic `true`, since a trailing `&` has no right
/// operand.
///
/// SB4024 when the job's work would be lost. A job is a forked child (DD#55),
/// so a statement whose effect lands on the process that runs it acts on the
/// child alone: `x=b &` and `(( n = 1 )) &` compiled and dropped the write,
/// `cd /tmp &` changed nothing, `exec >f &` rewired the child's descriptors,
/// and `return 3 &` / `break &` ran parent code in the child. This is SB4022's
/// principle for a pipeline stage, applied to the other forked child.
fn background_list_op(scanner: &mut Scanner, left: Statement) -> Result<Statement, Diagnostic> {
    if let Some(err) = background_fault(&left, true) {
        return Err(err);
    }
    let span = left.span;
    scanner.next(); // consume '&'
    Ok(Statement::new(
        StmtKind::List(List {
            op: ListOp::Background,
            left: Box::new(left),
            right: Box::new(Statement::true_cmd(span)),
        }),
        span,
    ))
}

/// SB4024 for the statement in a background job whose effect would be lost
/// with the job's child — or `None` if the job can run.
///
/// Every stage of a pipeline is checked, though the stage gate already
/// refuses an in-process builtin before the last stage, so in practice only
/// the last can answer: DD#122's reader, which runs in the parent only when
/// its pipeline does. An `(( … ))` test and a `[[ … ]]` have no effect but
/// their status. An arithmetic write is an assignment, not an `ArithTest`, and
/// so is a comma with a write, `(( a++, a > 3 ))`: DD#31 splits it into
/// statements, and its group exists only because a part writes, so it answers
/// as the assignment it is. A function definition under `&` is SB5071's.
///
/// A compound gets the answer `reject_compound_postfix` gives the `&` right
/// after one, SB4082 for a source group included. It reaches here inside a
/// job that check does not see into: a reader loop as the pipeline's last
/// stage, `a | while readline x { … } &`, and a list's compound operand,
/// `a && if … { … } &`. It once arrived under `!` too, `a && ! if … { … } &`,
/// through an arm that was an ICE; DD#143 now refuses a compound under `!`
/// (SB4083) before the job is judged.
///
/// `direct` holds while `stmt` is the whole job, through its marks and
/// redirects; a list operand or pipeline stage is only part of one.
///
/// **Total over `StmtKind` on purpose — do not add a wildcard.** A new kind
/// must say whether a fork loses what it does.
fn background_fault(stmt: &Statement, direct: bool) -> Option<Diagnostic> {
    match &stmt.kind {
        StmtKind::Suppressed(inner) | StmtKind::Negated(inner) => background_fault(inner, direct),
        StmtKind::Redirected(r) => background_fault(&r.body, direct),
        StmtKind::List(l) => {
            background_fault(&l.left, false).or_else(|| background_fault(&l.right, false))
        }
        StmtKind::Pipeline(p) => p.commands.iter().find_map(|s| background_fault(s, false)),
        StmtKind::Assignment(_)
        | StmtKind::Declaration(_)
        | StmtKind::Group(Group {
            origin: GroupOrigin::ArithComma,
            ..
        }) => statement_form_label(stmt).map(|what| background_effect_error(stmt.span, what)),
        StmtKind::Command(c) => command_background_fault(stmt, c, direct),
        StmtKind::ArithTest(_) | StmtKind::Function(_) => None,
        StmtKind::If(_)
        | StmtKind::While(_)
        | StmtKind::CFor(_)
        | StmtKind::For(_)
        | StmtKind::Case(_)
        | StmtKind::Group(_) => Some(compound_postfix_error(Postfix::Background, stmt)),
        StmtKind::ReturnProducer(_) => unreachable!(
            "ICE: a return producer reached background_fault — parse_return folds the \
             producer's own `&` and refuses it (SB4024)"
        ),
    }
}

/// [`background_fault`] for a command: an in-process builtin
/// ([`in_process_builtin`]) acts on the child. `exec cmd` as a list operand
/// is the exception, `a && exec cmd &`: the child that ran `a` becomes `cmd`.
/// As the whole job it is SB4086, since the job's child already execs a lone
/// external command (DD#55). An `exec` with no command only rewires the
/// descriptors of the process that runs it.
fn command_background_fault(stmt: &Statement, c: &Command, direct: bool) -> Option<Diagnostic> {
    let (builtin, name) = in_process_builtin(stmt)?;
    if builtin != crate::ssa::BuiltinCmd::Exec {
        return Some(background_effect_error(stmt.span, &format!("`{name}`")));
    }
    if c.args.is_empty() {
        return Some(background_effect_error(
            stmt.span,
            "`exec` without a command",
        ));
    }
    direct.then(|| redundant_job_exec_error(c.name.span))
}

/// SB4086 — `exec cmd &`, a job that is only `exec` and its command. The
/// advice keeps the `&`: dropping it would replace the program instead.
fn redundant_job_exec_error(span: Span) -> Diagnostic {
    parse_error(
        span,
        "SB4086",
        "`exec` is redundant before a background job — the job's child already \
         execs a single command, so `$!` is that command; drop the `exec` and keep \
         the `&` (`cmd &`)"
            .to_string(),
    )
}

/// SB4024 — a background job whose effect lands on the process that runs it
/// ([`background_fault`]). The same code as a status consumer's background
/// operand ([`background_status_error`]) and a compound's `&`: each is a `&`
/// that cannot do what it says.
fn background_effect_error(span: Span, what: &str) -> Diagnostic {
    parse_error(
        span,
        "SB4024",
        format!(
            "{what} isn't allowed in a background job — the job (`… &`) runs in a \
             forked child, so its effect would land on the child and be lost; drop \
             the `&`"
        ),
    )
}

/// The plain `(fd, op)` for a redirect operator token. `&>` and `<<<` are
/// handled separately (they own their target parsing / are rejected), and any
/// other token returns `None` (→ SB4014). A pure dispatcher.
fn redirect_op_for_token(tok: &Tok) -> Option<(Option<u32>, RedirectOp)> {
    Some(match tok {
        Tok::Gt => (None, RedirectOp::Write),
        Tok::DblGt => (None, RedirectOp::Append),
        Tok::Lt => (None, RedirectOp::Read),
        Tok::GtAmp => (None, RedirectOp::DupOutput),
        Tok::LtAmp => (None, RedirectOp::DupInput),
        Tok::LtGt => (None, RedirectOp::ReadWrite),
        _ => return None,
    })
}

/// `&>file` → `>file 2>&1` (the `2>&1` half is handled at the IR level); the
/// target must be a scalar filename like any other write redirect.
fn parse_ampgt_redirect(scanner: &mut Scanner, span: Span) -> Result<Redirect, Diagnostic> {
    let target = parse_expr(scanner)?;
    reject_nonscalar_redirect_target(&target, span)?;
    Ok(Redirect {
        fd: Some(1),
        op: RedirectOp::Write,
        target,
    })
}

/// DD#83: sash has no here-strings. `consumer <<< X` is exactly
/// `producer | consumer` in sash (no subshell → the reader persists; taint is
/// provenance-based, not channel-based; sash doesn't word-split) — pure sugar
/// over a pipe, with no semantics a pipe lacks. Dropped rather than maintained
/// (also retires the silent-empty / missing-newline here-string bugs).
fn here_string_diag(span: Span) -> Diagnostic {
    parse_error(
        span,
        "SB4050",
        "sash has no here-strings (`<<<`) — they are exactly a pipe in sash \
         (no subshell, provenance-based taint, no word-splitting). Feed the \
         data with `producer | consumer`: `cat <<< $x` → `echo $x | cat`; \
         `read v <<< $x` → `echo $x | read v`."
            .to_string(),
    )
}

fn parse_redirect(scanner: &mut Scanner, span: Span) -> Result<Redirect, Diagnostic> {
    let tok = scanner.next();
    // `&>file` and `<<<` have their own target handling; everything else maps
    // to a plain (fd, op) via redirect_op_for_token.
    match tok.token {
        Tok::AmpGt => return parse_ampgt_redirect(scanner, span),
        Tok::HereString => return Err(here_string_diag(span)),
        _ => {}
    }
    // Every caller gates the token first: the `match` arm in
    // `parse_command_element` lists exactly `is_redirect_op`'s set,
    // `fd_prefix_binds` gates `parse_fd_redirect`, and `next_trailing_redirect`
    // calls `is_redirect_op` outright. `AmpGt` and `HereString` return above,
    // leaving precisely the six tokens `redirect_op_for_token` maps. This was an
    // `SB4014 "expected redirect operator"` diagnostic for a shape no source can
    // produce; the ICE instead claims the callers still gate, which none of them
    // can check about the others.
    let Some((fd, op)) = redirect_op_for_token(&tok.token) else {
        unreachable!("parse_redirect's callers gate on the redirect-token set")
    };
    let target = parse_expr(scanner)?;
    if matches!(op, RedirectOp::DupOutput | RedirectOp::DupInput) {
        reject_nonfd_dup_target(&target, op, span)?;
    } else {
        reject_nonscalar_redirect_target(&target, span)?;
    }
    Ok(Redirect { fd, op, target })
}

/// A `>&`/`<&` fd-dup target must be a plain non-negative fd number. Reject
/// anything else — a non-numeric target (`>&foo`), trailing garbage (`2>&1x`),
/// the bash close form (`>&-`), or a dynamic word (`>&$n`) — rather than the
/// old silent dup-to-fd-2 fallback in `emit_dup_output`
/// (bug-redirect-dup-target-unvalidated). DG (2026-08-29): reject-only for now;
/// exposing dup/close as builtins is a separate follow-up.
fn reject_nonfd_dup_target(target: &Expr, op: RedirectOp, span: Span) -> Result<(), Diagnostic> {
    let is_fd = matches!(&target.kind,
        ExprKind::Literal(s) if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
            && s.parse::<i32>().is_ok());
    if is_fd {
        return Ok(());
    }
    let arrow = if op == RedirectOp::DupInput {
        "<&"
    } else {
        ">&"
    };
    Err(parse_error(
        span,
        "SB4048",
        format!(
            "`{arrow}` needs a file-descriptor number in 0..2147483647 (e.g. `{arrow}2`) — sash \
             doesn't support `{arrow}` with a non-numeric target, trailing text, \
             or the `-` close form. Redirect to a file with `>`/`<`, dup a \
             numbered fd, or close one with `close N`."
        ),
    ))
}

/// A file-redirect target (`>` / `>>` / `<` / `<>` / `&>`) must be a *scalar*
/// read the compiler can evaluate into a filename: a literal, a quoted path,
/// `$x`, `${x:-default}`, `$a[i]`, or a concatenation of those. Reject a
/// command substitution `$(…)`, arithmetic `$((…))`, or any other non-scalar
/// form (array literal, `[[ … ]]`): the compiler can't know what filename a
/// command would produce, and the old fallthrough silently redirected to an
/// *empty* target (bug-redirect-nonsimple-target-empty). DG (2026-08-30):
/// support scalars, reject complex — assign the value to a variable first,
/// then redirect to `$v`. Here-strings (`<<<`) feed stdin *data*, not a
/// filename, and are intentionally not restricted here.
fn redirect_target_is_scalar(kind: &ExprKind) -> bool {
    match kind {
        ExprKind::Literal(_)
        | ExprKind::SingleQuoted(_)
        | ExprKind::SimpleExpansion(_)
        | ExprKind::ParameterExpansion(_)
        | ExprKind::Subscript { .. } => true,
        ExprKind::Concat(parts) | ExprKind::DoubleQuoted(parts) => {
            parts.iter().all(|p| redirect_target_is_scalar(&p.kind))
        }
        _ => false,
    }
}

fn reject_nonscalar_redirect_target(target: &Expr, span: Span) -> Result<(), Diagnostic> {
    if redirect_target_is_scalar(&target.kind) {
        return Ok(());
    }
    Err(parse_error(
        span,
        "SB4049",
        "a redirect target must be a provably nonempty string filename — for \
         example, a nonempty literal/quoted path, `${x:?missing filename}`, \
         `${x:-default}`, or `${a[0]:?missing filename}`. Direct command \
         substitution `$(…)` and arithmetic `$((…))` targets are not supported. \
         Assign the value to a variable first, then redirect to \
         `${v:?missing filename}` after any required attest."
            .to_string(),
    ))
}

// ── Helpers ──────────────────────────────────────────────────

/// A word that looks like a file descriptor number (1-2 digits).
fn is_fd_number(s: &str) -> bool {
    s.len() <= 2 && !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

fn expect(scanner: &mut Scanner, expected: &Tok, span: Span, msg: &str) -> Result<(), Diagnostic> {
    skip_terminators(scanner);
    if tok_eq(&scanner.peek().token, expected) {
        scanner.next();
        Ok(())
    } else {
        Err(parse_error(span, "SB4014", msg.to_string()))
    }
}

fn expect_identifier(scanner: &mut Scanner, span: Span, msg: &str) -> Result<String, Diagnostic> {
    let start = scanner.peek().span.start;
    let name_span = span_from(scanner, start);
    let name = expect_word(scanner, span, msg)?;
    if !is_plain_identifier(&name) {
        Err(invalid_name_error(name_span, &name))
    } else {
        Ok(name)
    }
}

fn invalid_name_error(span: Span, name: &str) -> Diagnostic {
    parse_error(
        span,
        "SB4014",
        format!(
            "invalid name `{name}`; use [A-Za-z_][A-Za-z0-9_]* (ASCII letters, digits and `_`, not starting with a digit)"
        ),
    )
}

fn expect_word(scanner: &mut Scanner, span: Span, msg: &str) -> Result<String, Diagnostic> {
    match &scanner.peek().token {
        Tok::Word(w) => {
            let w = w.clone();
            scanner.next();
            Ok(w)
        }
        // Admit these keyword tokens as names so SB5092 can explain the clash.
        // Their source spelling comes from keyword_to_str, not Debug rendering.
        Tok::In | Tok::Do | Tok::Done | Tok::Then | Tok::Fi | Tok::Else | Tok::Elif | Tok::Esac => {
            let name = keyword_to_str(&scanner.peek().token)
                .expect("every variant in this arm is in keyword_to_str's domain")
                .to_string();
            scanner.next();
            Ok(name)
        }
        Tok::Backtick => {
            let at = scanner.peek().span.start;
            Err(backtick_error(span_from(scanner, at)))
        }
        _ => Err(parse_error(span, "SB4014", msg.to_string())),
    }
}

/// Check for rejected constructs in a parsed statement.
fn check_rejected(stmt: &Statement, scanner: &Scanner, diags: &mut Vec<Diagnostic>) {
    walk_exprs(stmt, &mut |expr| {
        check_rejected_expr(expr, diags);
    });
    walk_scoped_structural_stmts(std::slice::from_ref(stmt), "", &mut |s, _| {
        diags.extend(suppression_target_error(s, scanner));
    });
    diags.extend(source_group_error(stmt, GroupPlace::Statement, scanner));
    walk_stmt_tree(std::slice::from_ref(stmt), &mut |s| {
        diags.extend(child_group_errors(s, scanner));
    });
}

fn check_rejected_expr(expr: &Expr, diags: &mut Vec<Diagnostic>) {
    if let ExprKind::ParameterExpansion(pe) = &expr.kind {
        check_rejected_param_expansion(pe, expr.span, diags);
    }
}

fn check_rejected_param_expansion(
    pe: &ParameterExpansion,
    span: Span,
    diags: &mut Vec<Diagnostic>,
) {
    if let Some(d) = rejected_param_operator_diag(pe, span) {
        diags.push(d);
    }
}

/// DG (2026-08-29): trailing content the compiler doesn't recognise (`${x&y}`,
/// `${x:foo}`, …), carried as the raw unparsed remainder on a sentinel
/// `unrecognized` operator by `parse_parameter_expansion`. Reject rather than
/// silently drop it — the compiler must never emit code for input it doesn't
/// fully understand.
fn unrecognized_operator_diag(pe: &ParameterExpansion, span: Span) -> Option<Diagnostic> {
    let trailing = match pe.operand.as_deref() {
        Some(Expr {
            kind: ExprKind::Literal(s),
            ..
        }) => s.as_str(),
        _ => unreachable!("unrecognized parameter operator carries a literal remainder"),
    };
    if pe.name.is_empty() {
        return Some(parse_error(
            span,
            "SB4047",
            format!(
                "`${{{trailing}}}` names no variable — a braced expansion starts \
                 with a variable name (`${{x}}`, `${{x:-…}}`)"
            ),
        ));
    }
    Some(parse_error(
        span,
        "SB4047",
        format!(
            "unrecognized content `{trailing}` after `{}` in `${{…}}` — the \
             compiler does not recognise this parameter operator and will not \
             silently ignore it. sash's parameter operators are `:-` / `:?` / \
             `:off:len` / `:s/…/…/` (plus the string builtins toupper/tolower, \
             sub/gsub, basename/dirname)",
            pe.name
        ),
    ))
}

/// The single-operator rejects that are a plain equality (or the two-char
/// `@X` transform): indirect `${!x}` (SB4003), an unsupported colon operator
/// on a cell (SB4039), and the `@`-transform family (SB4015). `None` if `op` is
/// none of these.
fn simple_rejected_operator_diag(
    op: &str,
    pe: &ParameterExpansion,
    span: Span,
) -> Option<Diagnostic> {
    if op == "!" {
        return Some(parse_error(
            span,
            "SB4003",
            format!(
                "indirect expansion ${{!{}}} is rejected — sash resolves every \
                 variable reference at compile time",
                pe.name
            ),
        ));
    }
    if op == "cell_string_op" {
        return Some(parse_error(
            span,
            "SB4039",
            format!(
                "unsupported parameter operator on an array cell (`${{{}[…]:…}}`) — \
                 use a disposition (`:-` / `:?` / `:~`), the `:!` trust modifier, \
                 substring `:off:len`, or sed `:s/…/…/`",
                pe.name
            ),
        ));
    }
    if op.starts_with('@') && op.len() == 2 {
        return Some(parse_error(
            span,
            "SB4015",
            format!(
                "`${{var{}}}` isn't part of sash — use the $(toupper …) / \
                 $(tolower …) builtins",
                op
            ),
        ));
    }
    None
}

/// DD#84: `:~` (elide) never takes a word — `${x:~foo}` is a syntax error
/// (SB4051). For a value/default, use `:-`. (`:!` is a modifier, not a
/// disposition, so a malformed `${x:!foo}` is caught by `flag_malformed_trust`
/// instead.)
fn elide_takes_no_word_diag(op: &str, pe: &ParameterExpansion, span: Span) -> Option<Diagnostic> {
    if op != ":~" || pe.operand.is_none() {
        return None;
    }
    Some(parse_error(
        span,
        "SB4051",
        format!(
            "`${{{}{}}}` takes no word — `{}` only removes the token when its \
             value is empty. For a default value use `${{{}:-WORD}}`.",
            pe.name, op, op, pe.name
        ),
    ))
}

/// The reject diagnostic for a rejected `${var:OP}` operator, or `None`. The
/// operator is a single value, so at most one applies: indirect `${!x}`
/// (SB4003), `@`-transforms (SB4015), and the DD#65 pruned modifier family
/// (SB4034).
fn rejected_param_operator_diag(pe: &ParameterExpansion, span: Span) -> Option<Diagnostic> {
    let op = pe.operator.as_deref()?;
    if op == "unrecognized" {
        return unrecognized_operator_diag(pe, span);
    }
    if let Some(d) = elide_takes_no_word_diag(op, pe, span) {
        return Some(d);
    }
    if let Some(d) = simple_rejected_operator_diag(op, pe, span) {
        return Some(d);
    }
    // DD#75 §4: the `[@]`/`[*]` bracket-subscript collection forms are retired
    // — `@a` is the sole splat. Reject each with its canonical replacement.
    if let Some(d) = retired_bracket_operator_diag(pe, op, span) {
        return Some(d);
    }
    // DD#65: the pruned `${var:OP}` family — every `split_operator` op EXCEPT
    // the kept `:-` / `:?` (default / require; `:?` re-added by DD#77). Includes
    // the non-colon forms `-` `+` `=` `?` (DG 2026-08-29: no compiler coercion —
    // one spelling, the colon forms; conversion `-`→`:-` is sash-convert's job).
    // Rejects uniformly; migration to the builtins is sash-convert's job (see
    // task `converter-var-modifier-migration`).
    if is_dropped_param_operator(op) {
        return Some(parse_error(
            span,
            "SB4034",
            format!(
                "the `{}` parameter operator (in ${{{}…}}) isn't part of sash — \
                 use the string builtins (toupper/tolower, sub/gsub, basename/dirname) \
                 or the :- / :? / :off:len / :s/ forms",
                user_facing_operator(op),
                pe.name
            ),
        ));
    }
    None
}

/// DD#75 §4: reject a retired collection form (`[@]`/`[*]` bracket subscripts)
/// or the retired `${#…}` length sugar, pointing at its canonical replacement.
/// `@a` is the sole splat; a collection's count is `$(len a)` and a value's
/// byte length `$(strlen …)`; keys are `$(keys m)` (maps only). Returns `None`
/// for any non-retired operator.
fn retired_bracket_operator_diag(
    pe: &ParameterExpansion,
    op: &str,
    span: Span,
) -> Option<Diagnostic> {
    let name = &pe.name;
    let msg = match op {
        "arrvals_retired" => format!(
            "the `[@]`/`[*]` array splat (`${{{name}[@]}}` / `${name}[@]`) is \
             retired — use `@{name}` for the splat, or `$(join {name})` for a \
             joined string"
        ),
        "len_retired" => retired_length_sugar_message(pe),
        "arrkeys_retired" => format!(
            "the `[@]`/`[*]` keys form `${{!{name}[@]}}` is retired — use \
             `$(keys {name})` (maps only; an indexed array's keys are 0..len-1)"
        ),
        _ => return None,
    };
    Some(parse_error(span, "SB4038", msg))
}

/// What a retired `${#…}` spelling measured, as far as its spelling says.
enum LengthSugar<'a> {
    /// `${#a[@]}`, `${#a[*]}`, `${#args}`: a collection's count.
    Count(&'a str),
    /// `${#a[i]}`, `${#1}`: the byte length of this operand.
    Bytes(String),
    /// `${#@}`, `${#*}`: the argument count.
    ArgCount,
    /// `${#x}`: a string's byte length, or a mistaken collection count.
    Name(&'a str),
    /// Anything else, which offers no operand worth repeating.
    Other,
}

fn classify_length_sugar(rest: &str) -> LengthSugar<'_> {
    if rest == "@" || rest == "*" {
        return LengthSugar::ArgCount;
    }
    if positional_arg_index(rest).is_some() {
        return LengthSugar::Bytes(format!("${rest}"));
    }
    let (name, tail) = rest.split_at(rest.find('[').unwrap_or(rest.len()));
    named_length_sugar(name, tail)
}

/// `${#name}` or `${#name[sub]}`: `name` runs to the first `[` and `tail` is
/// the rest, bracket included.
fn named_length_sugar<'a>(name: &'a str, tail: &str) -> LengthSugar<'a> {
    let sub = tail.strip_prefix('[').and_then(|t| t.strip_suffix(']'));
    match (tail, sub) {
        _ if !is_plain_identifier(name) => LengthSugar::Other,
        ("", _) if name == "args" => LengthSugar::Count(name),
        ("", _) => LengthSugar::Name(name),
        (_, Some("@" | "*")) => LengthSugar::Count(name),
        (_, Some(sub)) if brackets_balance(sub) => {
            LengthSugar::Bytes(format!("${{{name}[{sub}]}}"))
        }
        _ => LengthSugar::Other,
    }
}

/// A non-empty subscript whose `[`/`]` pair up, so `a[1][2]` is not one.
fn brackets_balance(sub: &str) -> bool {
    let mut depth = 0usize;
    for c in sub.chars() {
        match c {
            '[' => depth += 1,
            ']' if depth == 0 => return false,
            ']' => depth -= 1,
            _ => {}
        }
    }
    !sub.is_empty() && depth == 0
}

/// DD#75 §2: `len` counts collections and `strlen` counts bytes, so the
/// replacement for a retired `${#…}` depends on what it measured. The advice
/// follows the spelling, the only evidence parsing has.
fn retired_length_sugar_message(pe: &ParameterExpansion) -> String {
    let rest = match pe.operand.as_deref() {
        Some(Expr {
            kind: ExprKind::Literal(s),
            ..
        }) => s.as_str(),
        _ => unreachable!("`len_retired` carries the text after `#` as a literal"),
    };
    let head = format!("the `${{#…}}` length sugar (`${{#{rest}}}`) is retired");
    match classify_length_sugar(rest) {
        LengthSugar::Count(name) => format!(
            "{head} — use `$(len {name})` in value context or `(len {name})` inside `$(( ))`"
        ),
        LengthSugar::Bytes(v) => format!(
            "{head} — use `$(strlen {v})` in value context or `(strlen {v})` inside `$(( ))`"
        ),
        LengthSugar::ArgCount => format!("{head} — the argument count is `$#` (`$(len args)`)"),
        LengthSugar::Name(name) => format!(
            "{head} — a string's byte length is `$(strlen ${name})` (`(strlen ${name})` \
             inside `$(( ))`); a collection's count is `$(len {name})` (`(len {name})`)"
        ),
        LengthSugar::Other => format!(
            "{head} — a string's byte length is `$(strlen VALUE)` and a collection's \
             count is `$(len NAME)` (`(strlen …)` / `(len …)` inside `$(( ))`)"
        ),
    }
}

/// Map an internal dropped-operator string to the form the user wrote, for
/// the SB4034 diagnostic: `glob_replace` → `/` (the `/`-family remap), the
/// per-element array form `arrvals_<op>` → `[@]<op>`, everything else verbatim.
fn user_facing_operator(op: &str) -> String {
    if op == "glob_replace" {
        return "/".to_string();
    }
    if let Some(core) = op.strip_prefix("arrvals_") {
        return format!("[@]{}", core);
    }
    op.to_string()
}

/// DD#65: operators dropped from the `${var:OP}` family — the full
/// `split_operator` set minus the kept `:-` / `:?` (DD#77). Includes the
/// non-colon default family `-` `+` `=` `?` (DG 2026-08-29 — see
/// `rejected_param_operator_diag`): these are recognised by `split_operator` so
/// they reject explicitly here instead of silently dropping (`${x-4}` → `${x}`).
/// The `/`-family glob-replace is remapped to `glob_replace` at parse
/// (parse_standard_operator) so it is distinguishable here from the kept `:s/`
/// sed op, which shares the raw `/`//` operator strings. The per-element
/// **array** forms `${arr[@]OP}` (operator `arrvals_<op>`,
/// `parse_subscript_operator`) are dropped too, for consistency with the scalar
/// drop — the replacement is a `for x in @a` loop with `$(sub …)`/`$(gsub …)`.
/// Kept forms (`substring`/`:off:len`, `:s/`, `strlen`, plain
/// `arrvals` join, `glob`) arrive via other parse paths /
/// operators and are not matched here.
fn is_dropped_param_operator(op: &str) -> bool {
    // Per-element array form: `arrvals_<raw op>` (the array parse path keeps the
    // raw `/`//`, unlike the scalar `glob_replace` remap). Plain `arrvals`
    // (`${a[@]}` join) has no trailing `_op` and is kept.
    if let Some(core) = op.strip_prefix("arrvals_") {
        return matches!(
            core,
            "/" | "//" | "#" | "##" | "%" | "%%" | "^" | "^^" | "," | ",,"
        );
    }
    matches!(
        op,
        ":=" | ":+"
            | "#"
            | "##"
            | "%"
            | "%%"
            | "glob_replace"
            | "^"
            | "^^"
            | ","
            | ",,"
            | "-"
            | "+"
            | "="
            | "?"
    )
}

/// Walk all expressions in a statement, calling f for each.
fn walk_exprs(stmt: &Statement, f: &mut impl FnMut(&Expr)) {
    crate::ir::walk_all_exprs(stmt, f);
}

/// The `unreachable!` in [`build_expr_from_parts`] rests on an arithmetic
/// argument about its two call sites, not on a gate any program can trip:
/// both slice a `Concat` around a *middle* index, so neither side can be
/// empty. A unit test calling it with the empty slice is the only way to
/// prove the guard is loud rather than silently returning `Literal("")`.
#[cfg(test)]
mod invariant_tests {
    use super::*;

    #[test]
    #[should_panic(expected = "dispatch_statement passes only declaration keywords")]
    fn declaration_axes_rejects_an_unknown_keyword() {
        let _ = declaration_axes(&mut Scanner::new("x"), "unknown");
    }

    #[test]
    #[should_panic(expected = "parse_attest builds each binder as a literal name")]
    fn attest_shorthand_rejects_a_missing_binder() {
        let _ = attest_shorthand_test("-n", &[], Span::new(1, 1));
    }

    #[test]
    #[should_panic(expected = "parse_attest builds each binder as a literal name")]
    fn attest_shorthand_rejects_a_nonliteral_binder() {
        let span = Span::new(1, 1);
        let lead = [Expr::new(ExprKind::SimpleExpansion("x".into()), span)];
        let _ = attest_shorthand_test("-n", &lead, span);
    }

    #[test]
    #[should_panic(expected = "unrecognized parameter operator carries a literal remainder")]
    fn unrecognized_operator_rejects_a_missing_remainder() {
        let span = Span::new(1, 1);
        let expr = Expr::param("x", Some("unrecognized"), None, span);
        let ExprKind::ParameterExpansion(pe) = expr.kind else {
            unreachable!();
        };
        let _ = unrecognized_operator_diag(&pe, span);
    }

    #[test]
    #[should_panic(expected = "unrecognized parameter operator carries a literal remainder")]
    fn unrecognized_operator_rejects_a_nonliteral_remainder() {
        let span = Span::new(1, 1);
        let operand = Expr::new(ExprKind::SimpleExpansion("y".into()), span);
        let expr = Expr::param("x", Some("unrecognized"), Some(Box::new(operand)), span);
        let ExprKind::ParameterExpansion(pe) = expr.kind else {
            unreachable!();
        };
        let _ = unrecognized_operator_diag(&pe, span);
    }

    #[test]
    #[should_panic(expected = "`len_retired` carries the text after `#` as a literal")]
    fn retired_length_sugar_rejects_a_missing_spelling() {
        let span = Span::new(1, 1);
        let expr = Expr::param("x", Some("len_retired"), None, span);
        let ExprKind::ParameterExpansion(pe) = expr.kind else {
            unreachable!();
        };
        let _ = retired_length_sugar_message(&pe);
    }

    #[test]
    fn nonword_heads_have_no_constant_text() {
        let span = Span::new(1, 1);
        let test = TestExpr::generated(TestExprKind::Unary {
            op: "-n".into(),
            operand: Box::new(Expr::literal("x", span)),
        });
        for kind in [
            ExprKind::Array(vec![Expr::literal("echo", span)]),
            ExprKind::AssocArray(vec![("key".into(), Expr::literal("echo", span))]),
            ExprKind::Test(test),
        ] {
            assert_eq!(constant_head_text(&kind), None, "{kind:?}");
        }
    }

    #[test]
    #[should_panic(expected = "neither side is empty")]
    fn build_expr_from_parts_rejects_the_empty_slice() {
        let _ = build_expr_from_parts(&[], Span::new(1, 1));
    }

    /// `parse_redirect` is only ever entered on a token its caller has already
    /// gated — `parse_command_element`'s match arm, `fd_prefix_binds`, or
    /// `is_redirect_op` — so `redirect_op_for_token` cannot return `None` there.
    /// It was an `SB4014` diagnostic, advertising a user-facing error for a
    /// shape no source produces. Only a direct call, deliberately breaking the
    /// caller contract, can reach it; the panic is therefore the claim that the
    /// three gates are still in place, which no one of them can assert alone.
    #[test]
    #[should_panic(expected = "gate on the redirect-token set")]
    fn parse_redirect_rejects_a_token_no_caller_would_pass() {
        let mut sc = Scanner::new("notaredirect");
        let _ = parse_redirect(&mut sc, Span::new(1, 1));
    }

    /// Assignment lookahead and LHS consumption share the balanced scan;
    /// only a direct call can supply an unclosed index here.
    #[test]
    #[should_panic(expected = "must close its `[`")]
    fn parse_assignment_lhs_rejects_an_unclosed_subscript() {
        let mut sc = Scanner::new("a[0=5");
        let _ = parse_assignment_lhs(&mut sc, "a[0".to_string(), Span::new(1, 1));
    }

    /// DD#116 ICE. Both of `looks_like_assignment`'s branches land this
    /// function on a `=`/`+=`; anything else means the probe and the parser
    /// disagreed, which is a compiler bug and not the user's.
    #[test]
    #[should_panic(expected = "commits only on a following")]
    fn parse_assign_op_rejects_a_token_that_is_not_an_assignment() {
        let mut sc = Scanner::new("x");
        let _ = parse_assign_op(&mut sc);
    }

    /// `parse_simple_or_assignment` calls `parse_assignment` only when
    /// `looks_like_assignment` matched, and that returns false unless the head
    /// token is a `Tok::Word`. The arm used to be a `SB4014 "expected variable
    /// name"` diagnostic for a shape no source can produce. Only a direct call
    /// with a non-word head can reach it.
    #[test]
    #[should_panic(expected = "looks_like_assignment guarantees a Tok::Word head")]
    fn parse_assignment_rejects_a_non_word_head() {
        let mut sc = Scanner::new("= 1");
        let _ = parse_assignment(&mut sc, Span::new(1, 1));
    }

    /// `parse_return` folds its producer's trailing `&` itself and refuses
    /// it, so no `&` is left after a return producer for the statement's fold.
    #[test]
    #[should_panic(expected = "parse_return folds the producer's own `&`")]
    fn background_fault_rejects_a_return_producer() {
        let span = Span::new(1, 1);
        let ret = Statement::new(
            StmtKind::ReturnProducer(Box::new(Statement::true_cmd(span))),
            span,
        );
        let _ = background_fault(&ret, true);
    }

    fn negated_true(span: Span) -> Statement {
        Statement::new(
            StmtKind::Pipeline(Pipeline {
                commands: vec![Statement::true_cmd(span)],
                negated: true,
            }),
            span,
        )
    }

    /// `- !` is SB4019 before the `-` body is parsed, so no body arrives
    /// negated. Both answers the function could give are wrong: pushing the
    /// `-` into the stage builds the mirror `! - X`, and wrapping it compiles
    /// the rejected `- ! X`.
    #[test]
    #[should_panic(expected = "no `-` body is a negated pipeline")]
    fn suppression_rejects_a_negated_body() {
        let span = Span::new(1, 1);
        let _ = push_suppression_into_pipeline(negated_true(span), span);
    }

    /// The `&` arm hands every pipeline to the same check, so `- ! X &` cannot
    /// slip past it as a background list.
    #[test]
    #[should_panic(expected = "no `-` body is a negated pipeline")]
    fn suppression_rejects_a_negated_background_body() {
        let span = Span::new(1, 1);
        let job = Statement::new(
            StmtKind::List(List {
                op: ListOp::Background,
                left: Box::new(negated_true(span)),
                right: Box::new(Statement::true_cmd(span)),
            }),
            span,
        );
        let _ = push_suppression_into_pipeline(job, span);
    }

    /// Both callers send a compound to `reject_compound_postfix`, and no
    /// `return` producer is one. One let through would become a pipeline stage
    /// or an `&&`/`||` operand past the SB4022/SB4023 its postfix check gives.
    #[test]
    #[should_panic(expected = "a compound reached wrap_pipeline_part")]
    fn pipeline_part_rejects_a_compound() {
        let span = Span::new(1, 1);
        let group = Statement::new(
            StmtKind::Group(Group {
                body: (vec![]).into(),
                origin: GroupOrigin::Braced,
            }),
            span,
        );
        let _ = wrap_pipeline_part(&mut Scanner::new(""), group);
    }

    /// [`parse`]'s two passes see the same top-level definitions by
    /// construction, so only a direct call can hand the check a name the
    /// program does not define. Were the passes to diverge, an arithmetic call
    /// to a function the second pass did not know would silently become
    /// grouping.
    #[test]
    #[should_panic(expected = "the two parse passes saw different top-level functions")]
    fn names_known_rejects_a_name_the_program_does_not_define() {
        let (program, _) = parse("fn f { : }\nf").expect("the fixture parses");
        let known = ["f", "g"].map(String::from).into_iter().collect();
        assert_names_known(&known, &program);
    }
}
