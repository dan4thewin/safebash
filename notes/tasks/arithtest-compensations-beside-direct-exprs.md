title: "Eight hand-written `ArithTest` compensations beside `direct_exprs` calls"
status: open
priority: P3
kind: cleanup
component: [sash]
rc: post
depends: []
gates:
  - "`StmtKind::ArithTest` either yields its `Expansion` payloads from `direct_exprs` or the eight compensations are justified in writing"
  - "no caller double-reports — `check_positionals_arith` and `dollar_at_arith` are read individually"
  - "the specs that assert SB codes in a given order still pass unchanged"

# The compensation that eight callers each wrote for themselves

Split out of `getters-still-ending-in-a-wildcard` (journal 456), where
`direct_exprs` was made total. `StmtKind::ArithTest` now has an explicit arm
that yields **nothing**, with a documented reason. This task is whether that
reason should stand.

## The shape

`ArithTest(Box<ArithExpr>)` is the one `StmtKind` variant that owns `Expr`s
without owning `Statement`s — they hang off `ArithExpr::Expansion(Box<Expr>)`.
`direct_exprs` does not surface them. Instead, **eight of its thirteen callers
carry their own `if let StmtKind::ArithTest` block right beside the call**:

`validate.rs` 3959, 4233, 4376, 7621, 8618, 9144, 9706, and `ir::walk_own_exprs`
(276). The other four are covered by separate arith passes.

This is the same duplication journal 436 removed for `SsaValue::child_values()`,
and it is not a live gap — taint (SB5020), `:~` elide (SB5046), positionals
(SB5024) and int defaults were each probed through an `ArithTest` and each
caught, precisely because of these compensations.

## Why it is not a one-line change

Two of the eight are **not** interchangeable with a yielded `Expr`:

- `check_positionals_arith` and `dollar_at_arith` also inspect
  `ArithExpr::DollarVar`, which is not an `Expr` at all. They must keep
  walking the arith tree regardless.
- Both already handle `Expansion(inner)` themselves. If `direct_exprs` started
  yielding it, they would **double-report** until trimmed.

So the work is: yield from `direct_exprs`, then read all eight, delete the ones
that become redundant, and trim the `Expansion` arm out of the two that must
survive — auditing each for double-reporting. Eight validators, and diagnostic
counts are asserted by specs.

## Why it may not be worth it

The eight compensations are visible, and the seam is now stated in the
`direct_exprs` doc comment rather than being a silence. The totality gate holds
the getter either way. Trading eight readable duplications for one seam plus two
trimmed callers is a judgement call, not an obvious win — **DG's call**.

The argument for doing it: a ninth caller written next year will not know to
write the compensation, and nothing will tell them. That is the failure mode
this whole cohort keeps producing.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: direct_exprs (ir.rs:485-507) still yields nothing for
StmtKind::ArithTest, and no DG ruling on yield vs compensate is recorded. Five
callers compensate fully (ir.rs walk_own_exprs ~636; validate.rs
check_elide_stmt ~6022, check_positionals_direct ~6311, dollar_at_stmt ~6498,
check_stmt_exprs_and_bodies ~13618). The rest rely on other rules (an int
default is SB4030; len is SB4035).

Drift: the line references and the "8 of 13" count are stale. ArithExpr is now
a struct whose `kind: ArithExprKind` holds Expansion (ir.rs:2664-2729).
Current direct_exprs callers: ir.rs:632; type_check.rs:712; validate.rs 6018,
6310, 6497, 6719, 6729, 11034, 11098, 13200, 13614.

The "ninth caller" failure this task predicted happened:
subscript_subjects (validate.rs:11028-11035) sees an ArithTest only through
walk_arith_subscripts, which prunes ArithExprKind::Expansion
(ir.rs:1930-1936). Filed as bug-arith-test-scalar-subscript-crash (a clean
compile that segfaults or ICEs).

Journal 710 repairs that caller with the existing `ir::walk_own_exprs`,
which already surfaces those imports. It also collects indexed
ParameterExpansion subjects, which the callback had omitted in every
context. This adds no private compensation and does not change
`direct_exprs`; the broader cleanup and its diagnostic-multiplicity gates
remain open.

FLAG for DG: still DG's choice whether direct_exprs yields ArithTest's
Expansion payloads or the per-caller compensations stay, justified in writing;
the repaired caller remains evidence of the seam's misuse risk.

## Journal 726, 2026-12-20

Three more walks composed from `direct_exprs` lacked the compensation (see
`getters-still-ending-in-a-wildcard.md`'s correction). Two were live in the
`(( … ))` spelling only, measured on the base binary: `check_scalar_splat`
(SB5079) and `check_len_in_stmt` (SB5039). Both now take journal 710's
repair, `ir::walk_own_exprs` (types.sh `aseam.1`-`aseam.2`, control
`aseam.7`). The third, `check_argv_splat_stmt` (SB5025), sat behind a wider
hole: its expression walk missed a splat cell index in every spelling. It now
compensates beside its calls (glob_splat.sh `gs.71`; `gs.68`-`gs.70` and
`gs.78` pin the other spellings).

A fourth hole sat beside the seam. The int-default walk stops at
`$(( … ))`, and the arithmetic check reads only roots, so an int default
nested in a root's cell index (`$(( ${a[${n:-hello}]:-0} ))`) was checked
in neither spelling and panicked the lowering. `check_arith_expr_rules`,
which already sees `(( … ))`, now walks those roots' value context
(`walk_arith_value_defaults`); no new compensation. Specs: types.sh
`aseam.3`-`aseam.4`, controls `aseam.5`-`aseam.6`.

The positional pair this note names, `check_positionals_arith` and
`dollar_at_arith`, is now one walk, `walk_param_names_in`: `walk_own_exprs`
for the `Expr`s, plus `arith_param_names`, which inspects only
`DollarVar`. That trims the `Expansion` arm this note expected to trim, and
nothing is double-reported. The converse hazard also turned up:
`check_elide_arith` handed a self-recursive callback the descending walk and
reported SB5046 twice; it now takes the roots (optional_args.sh `84.89`).

Census at journal 726, seven `direct_exprs` calls in six functions:

| caller | `ArithTest` |
|---|---|
| `ir::walk_own_exprs` | compensates |
| validate `check_elide_stmt` | compensates |
| validate `check_argv_splat_stmt` (two calls) | compensates (new) |
| validate `check_stmt_exprs_and_bodies` | compensates |
| type_check `check_int_value_defaults` | arithmetic belongs to `check_arith_expr_rules`, which sees `(( … ))` |
| validate `taint_redirect_inputs` | its statement is always the `Redirected` wrapper; the body goes to `taint_stmt` |

The 2026-12-12 grooming's "the rest rely on other rules (an int default is
SB4030; len is SB4035)" did not hold: SB4035 rejects a `$( … )` directly in
arithmetic, not one inside a root's cell index, and the nested int default
panicked.

FLAG for DG: the choice above still stands. Four walks have now been
composed from `direct_exprs` without the compensation, journal 710's and the
three above. Three of the four were live bugs on their own.
