title: "An arithmetic `(strlen $t)` reads a tainted string without attest"
status: done
outcome: pushed
priority: P1
kind: bug
component: [sash]
depends: []
gates:
  - "`(strlen $t)` in arithmetic with a tainted `t` is SB5020, as `$(strlen $t)` already is (DD#102 rules 2 and 3)"
  - "the rejection holds in `$(( … ))`, an `(( … ))` statement or condition, a loop header and an attest predicate"
  - "a clean or attested `t` still compiles and answers its byte length, and `(strlen t)` stays the literal `t`"
  - "the new rejection specs are red on the pre-fix compiler, and a reversion stub turns them red"

# An arithmetic `(strlen $t)` reads a tainted string without attest

## Resolution (journal 711)

DG retained the existing discipline: `strlen` is an ordinary value read,
not a new metadata exception. The source taint checks now share an adapter
over `ir::walk_arith_nodes_pruned` that uses the lowering's
`intrinsic_operand_kind` to reconstruct scalar intrinsic operands.
`$t` is checked as a read, while bare `t` stays literal text. Source
reporting, scalar assignment rejection and collection-store predicates no
longer disagree about those operands.

The SSA backstop now descends into `StrLen`'s subject. Its stale DD60
exemption is removed; `len`'s collection-cardinality exemption is documented
against DD24 and remains unchanged. Explicit forced reads and `--no-taint`
retain their behavior.

Specs `atint.22`-`atint.33` cover the twelve rejected expression, assignment,
condition, loop-header, collection-store and nested-index forms. Ordinary
reads report SB5020 at the source; collection stores retain SB5021.
`atint.34`-`atint.38` pin the permitted controls. The attest-predicate gate
was already met by SB5098 (`atpred.25`): calling `strlen` there remains
forbidden under DD24/DD113.

Both backends pass all 580 taint checks. The pre-fix compiler and an actual
source reversion stub each fail exactly the twelve new rejection checks in
each backend. An independent SSA unit also fails before and under reversion.
The serialized unit, full spec and pre-commit gates pass; see
[journal 711](../journal/711-length-is-a-read.md) for the acceptance record.

## Found

Journal 705, reviewing its corpus comparison against `60582efc`. Every
outcome below is the same on `60582efc` and on 705's tree; 705 did not
touch this path.

## Before the repair

DD#102 rule 2 says "ordinary taint checks apply" to `strlen`'s operand, and
rule 3 says "capture and arithmetic-call spellings preserve the same operand
meaning". The capture spelling holds; the arithmetic one does not:

| Program (`t` from `$(- arg 1)`) | Outcome |
|---|---|
| `echo $(strlen $t)` | SB5020 "tainted variable $t used without attest" |
| `echo $(( (strlen $t) ))` | compiles; `./t hello` prints `5` |
| `(( (strlen $t) > 3 )) && echo long` | compiles; `./t hello` prints `long` |
| `int n=$(( (strlen $t) )); echo $n` | no SB code; only the SSA backstop's "tainted variable n_1 used as an argument to 'echo' without attest" |
| `echo $(( (strlen ${t:-x}) ))` | SB5020 |
| `echo $(( (strlen t) ))` | SB5050 for `t`: the bare word is the literal `t` (DD#102) |

`len` agrees across its spellings: `read v` then `echo $(( (len v) ))` and
`echo "$(len v)"` both compile and print the count.

## Why

`check_arith_taint` (`validate.rs`) visits only `Expansion` leaves, through
`ir::walk_arith_expansion_roots`. Its doc comment argues that a bare name
needs no arm: a string one is SB4030, since DD#77 requires a disposition,
and an int one cannot be tainted. `strlen`'s operand is a string *value*
(DD#102), which owes no disposition, so `$t` (`ArithExprKind::DollarVar`)
passes both checks. The int that comes out of it is the tainted int the
comment says cannot be built: "If a tainted int ever becomes constructible,
this is the function that needs the extra arm."

The SSA backstop catches only the stored form. `check_value_use` exempts
`SsaValue::StrLen` as "length exposes no element data", while
`value_is_tainted` taints a `StrLen` whose subject is tainted. So `int n=…;
echo $n` is caught and a direct `echo $(( (strlen $t) ))` is not. The
exemption cites DD#60, and as I read DD#60's current text (the argv trio) I
find no length rule; the citation looks stale.

DD#102 names this class itself: "one concept having two spellings with a
guard on only one".

## Fix direction at filing

DD#102 settled the behaviour: SB5020. The filing proposed judging
`strlen`'s operand through the same rebuild the transform uses
(`intrinsic_operand_kind`), so the two operand meanings could not drift,
and required resolving the backstop's `StrLen` exemption and DD60 citation.
The resolution above does both.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c, native and C: P1, next in the status.md chain (journal
705). With a tainted t, `$(( (strlen $t) ))` prints 5 and `(( (strlen $t) > 3
))` prints long; an int assignment from it is caught only by the SSA backstop,
while `$(strlen $t)` is SB5020. DD102 rules 2-3 are not met in arithmetic.
