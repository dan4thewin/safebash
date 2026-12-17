//! Parser unit tests.

#[cfg(test)]
mod test {
    use crate::ir::*;
    use crate::parse::parser::parse;

    fn parse_ok(source: &str) -> Program {
        let (program, diags) = parse(source).unwrap_or_else(|diags| {
            panic!("parse failed: {:?}", diags);
        });
        assert!(diags.is_empty(), "unexpected diagnostics: {:?}", diags);
        program
    }

    #[test]
    fn source_ids_cover_bodies_targets_and_value_nodes() {
        let source = r#"str left=x right=y
fn inspect {
    int n=$(( $x + 1 ))
    if [[ ! -n $x || ( -z $x && $x == ok ) ]] { echo yes } else { }
}
for (( ; ; )) { break }
EXIT { }
ERR { }
"#;
        let mut program = parse_ok(source);
        let mut counts = std::collections::BTreeMap::new();
        let mut identities = std::collections::BTreeSet::new();
        program.walk_source_nodes_mut(&mut |kind, node| {
            *counts.entry(kind).or_insert(0) += 1;
            assert!(identities.insert(node.id.expect("parsed node has an identity")));
        });
        assert_eq!(
            counts,
            [
                (SourceNodeKind::Body, 11),
                (SourceNodeKind::Statement, 8),
                (SourceNodeKind::Expression, 12),
                (SourceNodeKind::Arithmetic, 3),
                (SourceNodeKind::Test, 6),
                (SourceNodeKind::DeclarationTarget, 3),
            ]
            .into_iter()
            .collect()
        );
        assert_eq!(
            identities,
            (1..=43).map(NodeId).collect(),
            "identities cover the whole tree once, including intermediate tests/arithmetic"
        );
        let StmtKind::CFor(loop_) = &program.statements[2].kind else {
            panic!("expected retained C-style loop");
        };
        for clause in [&loop_.init, &loop_.condition, &loop_.update] {
            assert!(clause.is_empty());
            assert_eq!(clause.source.origin, SourceOrigin::Generated);
            assert!(clause.source.id.is_some());
        }
        for body in [&program.exit_block, &program.err_block] {
            let body = body.as_ref().unwrap();
            assert!(body.is_empty());
            assert!(matches!(body.source.origin, SourceOrigin::Exact { .. }));
            assert!(body.source.id.is_some());
        }
        assert!(parse_ok("echo x").exit_block.is_none());
    }

    #[test]
    fn source_origins_distinguish_original_bytes_from_reconstructed_text() {
        let program = parse_ok("echo \u{e9}$(echo ok) $(( $n + 1 ))\necho \"$(echo in)\"\n");
        let StmtKind::Command(command) = &program.statements[0].kind else {
            panic!("expected echo");
        };
        let ExprKind::Concat(parts) = &command.args[0].kind else {
            panic!("expected literal/capture concatenation");
        };
        let ExprKind::CommandSubstitution(capture) = &parts[1].kind else {
            panic!("expected capture");
        };
        let Capture::Parsed(body) = capture else {
            panic!("the parser builds a parsed capture");
        };
        assert_eq!(
            parts[1].source.origin,
            SourceOrigin::Exact {
                start: Span::new(1, 8),
                end: Span::new(1, 18)
            }
        );
        assert_eq!(
            body.source.origin,
            SourceOrigin::Exact {
                start: Span::new(1, 10),
                end: Span::new(1, 17)
            }
        );
        assert_eq!(body[0].source.origin, body.source.origin);
        let ExprKind::Arithmetic(arith) = &command.args[1].kind else {
            panic!("expected arithmetic");
        };
        let ArithExprKind::BinOp { left, right, .. } = &arith.kind else {
            panic!("expected arithmetic addition");
        };
        for node in [arith.source, left.source, right.source] {
            assert_eq!(node.origin, SourceOrigin::Enclosing(Span::new(1, 19)));
            assert!(node.id.is_some());
        }
        let StmtKind::Command(quoted) = &program.statements[1].kind else {
            panic!("expected quoted echo");
        };
        let ExprKind::DoubleQuoted(parts) = &quoted.args[0].kind else {
            panic!("expected quoted word");
        };
        let ExprKind::CommandSubstitution(capture) = &parts[0].kind else {
            panic!("expected quoted capture");
        };
        let Capture::Parsed(body) = capture else {
            panic!("the parser builds a parsed capture");
        };
        assert_eq!(
            body.source.origin,
            SourceOrigin::Exact {
                start: Span::new(2, 9),
                end: Span::new(2, 16)
            }
        );

        let program = parse_ok("int n=$(( ${values[$(echo key)]:-0} ))");
        let StmtKind::Declaration(declaration) = &program.statements[0].kind else {
            panic!("expected declaration");
        };
        let ExprKind::Arithmetic(arith) = &declaration.assignments[0].value.as_ref().unwrap().kind
        else {
            panic!("expected arithmetic import");
        };
        let ArithExprKind::Expansion(import) = &arith.kind else {
            panic!("expected imported word");
        };
        let ExprKind::ParameterExpansion(parameter) = &import.kind else {
            panic!("expected indexed parameter");
        };
        let ExprKind::CommandSubstitution(capture) = &parameter.index.as_ref().unwrap().kind else {
            panic!("expected index capture");
        };
        let Capture::Parsed(body) = capture else {
            panic!("the parser builds a parsed capture");
        };
        assert_eq!(body.source.origin, SourceOrigin::Enclosing(Span::new(1, 7)));
        assert_eq!(body[0].source.origin, body.source.origin);
    }

    // ── DD#93 Part C: content-shape tests `i?` / `p?` / `g?` ──────────────
    // General unary test operators (usable anywhere a unary test is), spelled
    // with a `?` suffix to stay out of bash's saturated `-X` namespace.

    // ── DD#93 Part B: `attest VAR OP` unary shorthand ─────────────────────
    // `attest x OP` ≡ `attest x [[ OP $x ]]`. Because the operator binds the
    // attested name by construction, a wrong-var predicate is unwriteable.

    /// The args of an `attest` statement.
    fn attest_args(source: &str) -> Vec<Expr> {
        let p = parse_ok(source);
        match &p.statements[0].kind {
            StmtKind::Command(c) => {
                assert!(matches!(&c.name.kind, ExprKind::Literal(n) if n == "attest"));
                c.args.clone()
            }
            other => panic!("expected an attest command, got {:?}", other),
        }
    }

    /// The `[[ ]]` predicate of an attest — the DD#93 Part D conversion form
    /// carries no `TestExpr`.
    fn attest_test<'a>(pred: &'a AttestPredicate<'a>) -> &'a TestExpr {
        match pred {
            AttestPredicate::Test(t) => t,
            other => panic!("expected a [[ ]] predicate, got {:?}", other),
        }
    }

    /// A `TestExpr::Unary` as (op, operand variable name).
    fn unary_of(t: &TestExpr) -> (String, String) {
        match t {
            TestExpr {
                kind: TestExprKind::Unary { op, operand },
                ..
            } => match &operand.kind {
                ExprKind::SimpleExpansion(n) => (op.clone(), n.clone()),
                other => panic!("expected a $var operand, got {:?}", other),
            },
            other => panic!("expected a unary test, got {:?}", other),
        }
    }

    #[test]
    fn test_attest_shorthand_is_sugar_for_the_full_form() {
        for (short, full) in [
            ("attest x i?\n", "attest x [[ i? $x ]]\n"),
            ("attest x -n\n", "attest x [[ -n $x ]]\n"),
            ("attest e in a p?\n", "attest e in a [[ p? $e ]]\n"),
        ] {
            let (sa, fa) = (attest_args(short), attest_args(full));
            let (sform, spred) = classify_attest(&sa).expect(short);
            let (fform, fpred) = classify_attest(&fa).expect(full);
            assert_eq!(sform, fform, "form differs: {} vs {}", short, full);
            assert_eq!(
                unary_of(attest_test(&spred)),
                unary_of(attest_test(&fpred)),
                "predicate differs: {} vs {}",
                short,
                full
            );
        }
    }

    // ── DD#93 Part D: `attest SOURCE (( TARGET = SOURCE ))` ───────────────
    // The int-assignment is the predicate: the conversion can only succeed on
    // a valid, representable i64, so performing it proves the property.

    /// `ir::intrinsic_call_name` is the inverse of `expr::intrinsic_expansion`,
    /// and the two live in different modules — the recogniser has to re-derive
    /// the shape the constructor builds. SB5012 goes silently vacuous if they
    /// ever disagree, so pin them together. The recogniser reads one producer,
    /// so the constructor's capture is converted first, as the driver does.
    #[test]
    fn intrinsic_expansion_round_trips() {
        use crate::ir::Span;
        for name in ["getpid", "getcpid", "status"] {
            let expr = crate::capture::converted(crate::parse::expr::intrinsic_expansion(
                name,
                Span::new(1, 1),
            ));
            assert_eq!(
                crate::ir::intrinsic_call_name(&expr),
                Some(name),
                "intrinsic_call_name must recognise what intrinsic_expansion builds for `{name}`"
            );
        }
    }

    /// Each `elif` records its keyword's position in both spellings, and so
    /// does the `if` that DD#121's negated-attest rewrite nests from the first
    /// `elif`. The specs pin where an elif's parse errors are reported, but no
    /// program prints these recorded positions: they are where the transform
    /// would report a diagnostic about the clause as a whole, and none is
    /// reachable today.
    #[test]
    fn an_elif_clause_records_its_keyword_position() {
        let if_of = |source: &str| match parse_ok(source).statements.remove(0).kind {
            StmtKind::If(i) => i,
            other => panic!("expected an if, got {:?}", other),
        };
        let spans = |i: &If| i.elif_clauses.iter().map(|e| e.span).collect::<Vec<_>>();

        let brace = if_of(
            "if /bin/true {\n  /bin/true\n} elif /bin/false {\n  /bin/true\n} elif /bin/true {\n  /bin/true\n}\n",
        );
        assert_eq!(spans(&brace), [Span::new(3, 3), Span::new(5, 3)]);

        let keyword = if_of("if /bin/true; then /bin/true\nelif /bin/false; then /bin/true\nfi\n");
        assert_eq!(spans(&keyword), [Span::new(2, 1)]);

        let negated = if_of(
            "if ! attest x [[ -n $x ]] {\n  /bin/true\n} elif /bin/false {\n  /bin/true\n}\n",
        );
        assert!(
            matches!(negated.then_body.as_slice(), [Statement { kind: StmtKind::If(_), span, .. }] if *span == Span::new(3, 3)),
            "{:?}",
            negated.then_body
        );
    }
}

// ── Logos prototype equivalence tests ────────────────────────────────
//
// These tests are part of r47-decide-logos-vs-handroll (DD pending).
// For each input, we walk both the hand-rolled scanner and the logos
// recogniser through the substrings of the source that fall into the
// logos-eligible subset (i.e., the "structural" tokens), and verify
// that logos produces the same `Tok` value for every match.
#[cfg(test)]
mod logos_equivalence {
    use crate::parse::logos_tokens::{to_tok, LogosTok};
    use logos::Logos;

    fn tokens_of(src: &str) -> Vec<(usize, usize, LogosTok)> {
        let mut lex = LogosTok::lexer(src);
        let mut out = Vec::new();
        while let Some(Ok(tok)) = lex.next() {
            let span = lex.span();
            out.push((span.start, span.end, tok));
        }
        out
    }

    #[test]
    fn operators_longest_match() {
        // `&&` must beat `&`, `||` beats `|`, `>>` beats `>`, etc.
        let cases = [
            ("&&", LogosTok::AndAnd),
            ("&", LogosTok::Amp),
            ("||", LogosTok::OrOr),
            ("|", LogosTok::Pipe),
            (">>", LogosTok::DblGt),
            (">&", LogosTok::GtAmp),
            (">", LogosTok::Gt),
            ("&>", LogosTok::AmpGt),
            ("((", LogosTok::DblParen),
            ("(", LogosTok::LParen),
            (")", LogosTok::RParen),
            ("{", LogosTok::LBrace),
            ("}", LogosTok::RBrace),
            (";;", LogosTok::DblSemi),
            (";", LogosTok::Semi),
        ];
        for (src, want) in cases {
            let toks = tokens_of(src);
            assert_eq!(toks.len(), 1, "input {:?} produced {:?}", src, toks);
            assert_eq!(toks[0].2, want, "input {:?}", src);
            assert_eq!(toks[0].0, 0);
            assert_eq!(toks[0].1, src.len());
        }
    }

    /// `emit_logos_token` intercepts `Comment` before `to_tok` because it
    /// needs the matched slice. If that interception is ever removed the
    /// comment would silently lose its payload, so the arm is a loud ICE.
    /// Pins it, per the regression-guard carve-out.
    #[test]
    #[should_panic(expected = "intercepts LogosTok::Comment")]
    fn to_tok_comment_is_loud_ice() {
        let _ = to_tok(LogosTok::Comment);
    }
    /// `Scanner::next()` must be able to pull a token straight from the source
    /// when nothing has been peeked. Every caller in the parser peeks first, so
    /// branch coverage measured this arm at 0 hits against 86,406 for its
    /// sibling (journal 311). The arm is the scanner's only token source, not
    /// dead code — this test pins the no-peek contract so it stays honest.
    #[test]
    fn scanner_next_without_peek_pulls_from_source() {
        use crate::parse::lexer::Scanner;
        use crate::parse::lexer::Tok;

        let mut sc = Scanner::new("echo hi");

        let first = sc.next();
        assert_eq!(first.token, Tok::Word("echo".to_string()));

        let second = sc.next();
        assert_eq!(second.token, Tok::Word("hi".to_string()));

        assert_eq!(sc.next().token, Tok::Eof);
    }

    /// The peeked path and the direct path must agree token-for-token.
    #[test]
    fn scanner_next_agrees_with_peek_then_next() {
        for src in [
            "if x { echo a; } else { echo b; }",
            "echo \"a$(((1+2)))b\"\"$((3+4))\" end",
            "echo \"$((1 + # )) ignored\n2))\" end",
        ] {
            for lookahead in [0, 1, 3] {
                assert_scanner_lookahead(src, lookahead);
            }
        }
    }

    fn assert_scanner_lookahead(src: &str, lookahead: usize) {
        use crate::parse::lexer::{Scanner, Tok};

        let mut direct = Scanner::new(src);
        let mut peeked = Scanner::new(src);
        let mut last_end = 0;
        loop {
            let d = direct.next();
            peeked.peek_n(lookahead);
            assert_eq!(peeked.next_is_adjacent(), d.span.start == last_end);
            let p = peeked.next();
            assert_eq!(d, p, "{src:?}, lookahead={lookahead}");
            last_end = d.span.end;
            if matches!(d.token, Tok::Eof) {
                break;
            }
        }
    }

    /// `reject_trailing_redirects` (from `wrap_pipeline_part` and
    /// `parse_negated`) reaches `redirect_reject_noun` only when a trailing
    /// redirect is still pending and the statement is not a compound, and
    /// every kind that can be holding one there is a kind
    /// `noncommand_redirect_target` names — so the `None`
    /// arm is a should-never-run ICE, not a branch any source text can take.
    /// A command is the case that proves it: it absorbs its own redirects in
    /// `parse_simple_command`, so seeing one here means that absorption
    /// stopped happening and the redirect is about to be dropped on the floor.
    /// Confirms the guard panics rather than returning a noun.
    #[test]
    fn redirect_reject_noun_is_loud_ice() {
        use crate::ir::{Command, Expr, ExprKind, Span, StmtKind};

        let span = Span::new(1, 1);
        let kind = StmtKind::Command(Command {
            source_name: None,
            best_effort: false,
            name: Expr::new(ExprKind::Literal("echo".to_string()), span),
            args: vec![],
        });
        let caught = std::panic::catch_unwind(|| crate::parse::parser::redirect_reject_noun(&kind));
        assert!(
            caught.is_err(),
            "a redirect surviving to reject_trailing_redirects on a command must raise a loud ICE"
        );
    }

    // Four should-never-run guards, each unreachable from any source text
    // because a layer above already enforced the invariant. DG's rule for
    // these (2026-09-19): 100% coverage is the union of spec-test and
    // unit-test reachability, unit tests may bypass the other layers, and
    // anything that should be unreachable must halt with an ICE if it ever
    // ran. These are the unit half of that — the only way to execute the arm.

    /// `take_sed_stmt_payload` returns `None` unless the payload opens `s/`,
    /// so the parser's strip can only fail if scanner and parser have drifted.
    #[test]
    fn sed_prefix_missing_is_loud_ice() {
        let caught = std::panic::catch_unwind(|| crate::parse::parser::strip_sed_prefix("x/a/b/"));
        assert!(
            caught.is_err(),
            "a sed payload without the scanner-required `s/` must raise a loud ICE"
        );
    }

    /// `parse_word_arm` only routes words that `starts_with("@{")`, so the
    /// prefix strip cannot fail.
    #[test]
    fn at_brace_without_opener_is_loud_ice() {
        use crate::ir::Span;
        let caught = std::panic::catch_unwind(|| {
            crate::parse::expr::parse_at_brace_disposition("a:-x}", Span::new(1, 1))
        });
        assert!(
            caught.is_err(),
            "a word that does not open `@{{` must raise a loud ICE, not SB5033"
        );
    }

    /// The lexer's `@{…}` scan consumes through the matching `}` or fatals
    /// with SB4057, so a word that opens `@{` always closes.
    #[test]
    fn at_brace_without_closer_is_loud_ice() {
        use crate::ir::Span;
        let caught = std::panic::catch_unwind(|| {
            crate::parse::expr::parse_at_brace_disposition("@{a:-x", Span::new(1, 1))
        });
        assert!(
            caught.is_err(),
            "a word that opens `@{{` without closing must raise a loud ICE, not SB5033"
        );
    }
}
