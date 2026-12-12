title: "Length is a read"
date: 2026-12-12

# Length is a read

DG reviewed the two arguments about measuring tainted strings and decided:
**"strlen discipline stays as-is; fix the bug".** DD102 already makes
`strlen` an ordinary scalar-value operation, with ordinary taint checks in
both capture and arithmetic spellings. DD24's exception for `len` measures
collection cardinality, not string bytes. Neither decision changes here.

This closes
[bug-arith-strlen-operand-skips-taint](../tasks/bug-arith-strlen-operand-skips-taint.md).

## The word inside the arithmetic

`check_arith_taint` visited embedded expressions through
`walk_arith_expansion_roots`. So did scalar assignment rejection and the
collection-store predicates. The accompanying argument was that a bare
arithmetic name could not read a tainted string: DD77 requires a disposition,
and a tainted int could not be constructed.

But `(strlen $t)` does not evaluate `$t` as a number. It rebuilds it as a
word, and that word reads a string. Its arithmetic `DollarVar` carries no
embedded `Expr`, so every expansion-only visitor missed it. The resulting
int was precisely the tainted int the argument said could not exist.

I added one shared taint-operand adapter over the existing
`ir::walk_arith_nodes_pruned`. For scalar intrinsic arguments it reuses
`transform::expr_handlers::intrinsic_operand_kind`, the lowering's existing
operand interpretation: a bare word remains literal text; `$t` becomes a
value read; grouping and imported expressions retain their meaning. The
temporary word carries the argument's source metadata and enclosing
diagnostic span. Pruning prevents visiting a reconstructed argument again.

The source reporter, scalar-assignment check, source/tainted-value
predicates, and collection-index checks all use this adapter. Ordinary
reads now get source-located SB5020, including a result stored in an int;
tainted values placed in collections get the existing SB5021. There is no
new arithmetic recursion table and no change to `len`'s operand discipline.

## The independent backstop

The SSA derivation already tainted `StrLen` from its subject, but the sink
reporter explicitly skipped it. That made a stored result fail only later
while a direct use compiled. The skip cited DD60, which no longer specifies
any length exemption.

`check_value_use` now checks a `StrLen` subject like other scalar operations.
The remaining collection-count exemption is documented against DD24.
Explicit forced reads still stop at their own wrappers. I flattened the
existing `ElideEmpty` flag branch into true/false match patterns, preserving
that behavior while keeping the modified dispatcher within the existing
complexity rubric.

One unit test feeds the backstop an unchecked, tainted `StrLen` subject and
requires the diagnostic to name that subject. This is a lowering-regression
guard: with the repaired source check, an ordinary source spec cannot reach
that invalid SSA shape.

An attest predicate is not a new exception. DD24/DD113 already forbid
calling `strlen` there, even on the predicate's own subject, through SB5098.
Existing `atpred.25` pins that rejection and remains unchanged.

## Evidence

`spec/taint.sh` adds seventeen dual-mode checks:

| Specs | Claim |
|---|---|
| atint.22-atint.23 | Direct and grouped arithmetic operands reject the tainted read. |
| atint.24-atint.25 | Declaration and arithmetic mutation reject at the source, not a later SSA sink. |
| atint.26-atint.27 | If and while arithmetic conditions are checked. |
| atint.28-atint.30 | Every C-style loop slot is checked. |
| atint.31-atint.32 | Array-literal and map-element stores retain SB5021. |
| atint.33 | A nested arithmetic subscript index is checked. |
| atint.34-atint.38 | Attest, forced reads, tainted-container cardinality, literal operands and `--no-taint` retain their behavior. |

The unchanged compiler at `4821d91d` fails exactly the twelve rejection
checks in each backend. All 563 previous taint checks and the five new
controls pass. The backstop unit test fails with an empty error vector.

After the repair, all 580 taint checks pass in each backend and the unit
passes. An actual source reversion stub then bypassed the new `strlen`
operand traversal and restored the SSA skip. Rebuilding reproduced exactly
the same twelve failures per backend and the unit's empty error vector.
Both repairs were restored before acceptance.

The per-mode plan rises from 563 to 580: 34 new IDs and 14,408 total checks,
with no expected flips or retirements. The initial full gate passed over
rowids 8,195,994-8,210,401: 7,359 native and 7,049 C checks, 14,386 passing
and 22 skipped. It recorded exactly 34 first-ever IDs, no failures, flips,
retirements, plan mismatches or ghosts, and passed the independent
regression/recovery comparison controls.

After the match-only refactor, `timeout 900 mk -p 1 test` passed again:
311 sash, 27 converter and 34 expander unit tests, plus the runtime and
harness gates. The final
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=14408 SKIPS=22 timeout 1800 mk -p 1 gate`
passed over rowids 8,210,402-8,224,809, with the same per-mode and status
counts and no flips or retirements. `NEW=0` is deliberate: the first
accepted sweep already recorded all 34 IDs.

Formatting, Clippy, totality and the touched-function complexity gate pass.
Both workspace lockfiles are unchanged.
