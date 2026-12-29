title: "Audit the remaining downstream `ArithExpr::PreIncDec` arms"
status: open
priority: P4
kind: cleanup
component: [sash]
rc: post
depends: []
gates:
  - "each remaining site is either proven reachable or removed"
  - "no spec flips"

DD#31 is categorical: no prefix `++`/`--`. `reject_prefix_incdec` enforces it
at **both** parse entry points — `parse_arith_slot` (the `(( … ))` statement
and all three C-style `for` slots) and `parse_arith_expansion` (`$(( … ))`).
So an `ArithExpr::PreIncDec` exists only long enough to be named in the
SB4020 message. Nothing downstream can see one.

Two arms were removed on that reasoning (journal 326): the `PreIncDec` arm of
`validate_arith_context`, and the `PreIncDec` arm of `arith_brief`. Both were
proven cold across eight and two spellings respectively, and both had an
independent type-level argument.

The rest of the cohort was **not** touched, because it spans three more
crates' worth of passes and each needs its own proof:

| site | what it is |
|---|---|
| `ir.rs:1133` | a `matches!` group |
| `parse/arith.rs:174` | `has_mutation_inner` |
| `parse/arith.rs:189` | `brief_arith` (the parser's own message — **live**) |
| `parse/arith.rs:239` | `classify_arith_expr` |
| `parse/arith.rs:1288` | `lower_arith_mutation_structured` |
| `transform/expr_handlers.rs:376` | |
| `transform/statements.rs:470` | |
| `validate.rs` (2 more) | `PostIncDec \| PreIncDec` groups |
| `emit_ir.rs:648` | `:arith-pre-incdec` in the IR dump |

Some are certainly live: `parse/arith.rs:189` is the message
`reject_prefix_incdec` itself prints, and `classify_arith_expr` may run on an
expression before rejection. The `PostIncDec | PreIncDec` groups cost nothing
to keep and removing the `PreIncDec` half changes no behaviour.

**Do not purge these as a batch.** The point of the campaign is that a cold
branch is not dead code until the spelling that would reach it has been looked
for and not found. Take them one at a time, with a probe.

`ArithExpr::PreIncDec` itself must stay: the parser constructs it so the error
message can name the variable.

## Found by

Branch coverage, 2026-09-15 — `validate.rs:1729` and `:2069`, both cold.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: DG ruled in journal 342 that downstream PreIncDec arms
become ICEs citing PREFIX_INCDEC_INVARIANT, not deletions. Journal 467 added
unit tests, but merged or no-op arms remain. reject_prefix_incdec now runs in
parse_arith_str (parse/arith.rs:196), and all ten formerly escaping shapes
give SB4020.

The filed site table is obsolete. Arms still merged or no-op: bindings.rs 620
(arith_with_role) and 1674 (assert_arithmetic_target); function_facts.rs:391;
ir.rs 1032 (walk_arith_expansion_roots, a deliberate no-op per journal 424),
1166, 1828, 1956, 2012, 2837; type_check.rs:1498;
transform/expr_handlers.rs:692 (a group ICE).

FLAG for DG: gate 1 ("proven reachable or removed") conflicts with the journal
342 ruling (ICE arms, not deletion) and journal 424's deliberate no-op; please
restate the gate.
