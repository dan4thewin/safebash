title: "bug: `${s[0]}` on a scalar inside an `(( ))` test compiles clean and segfaults"
status: done
outcome: pushed
priority: P1
kind: bug
component: [sash]
depends: []
gates:
  - "at1, at2, at8 and at10 are SB5068 compile errors in both backends, not segfaults"
  - "at3 (an int subject) is SB5068, not a native ICE or C that gcc rejects"
  - "collection subjects are unchanged: at6 keeps SB4030 and at11 prints `yes`"
  - "specs pin each form in both backends, red under a reversion of the fix"

## Resolution (journal 710)

`subscript_subjects` now uses the existing `ir::walk_own_exprs` helper, which
visits imports inside arithmetic tests without entering child statement
bodies a second time. Its bare-arithmetic and assignment-lvalue checks stay.
`direct_exprs` is unchanged; its separate cleanup FLAG remains open.

The defaulted case exposed a second omission: `${s[0]:-0}` is an indexed
`ParameterExpansion`, not a plain `Subscript`. `push_expr_subject` now
collects that subject too, for every disposition and forced read in every
context. Both forms use the existing binding-aware scalar check.

Specs 75.230-75.234 pin at1, at2, at3, at8 and at10; 75.238-75.239 pin the
collection controls. 75.235-75.237 cover braceless imports, a nested
arithmetic index and a function's capture body with exactly one diagnostic.
75.240-75.242 cover the same indexed-parameter gap outside arithmetic tests.
All 619 types checks pass in both backends. All eleven new rejection checks
fail on the pre-change compiler and after an actual source reversion; the
two collection controls pass in both cases.

See [journal 710](../journal/710-cells-inside-arithmetic-tests.md) for the
acceptance record.

## What

Found during backlog grooming on 2026-12-12 (journal 709), at e2471a1c.

```sh
str s=5
(( ${s[0]} > 0 )) && echo yes
```

(at1) compiles clean in both backends, and the program segfaults (rc 139).
The same happens for:

- at2: `if (( ${s[0]} > 0 )) { echo yes }`
- at8: `int i=0` then `while (( ${s[0]} > i )) { (( i += 1 )) }`
- at10: `if (( ${s[0]:-0} > 0 )) { echo yes }`

at3 (`int s=5` then `(( ${s[0]} > 0 )) && echo yes`) panics the native
compiler: "sash/src/codegen/types.rs:70:32: ICE: expected string var, got int".
`--emit-c` exits 0, but gcc rejects its output with "'s_ptr' undeclared".

Every other context already refuses the subscript with SB5068 "`s` is a
scalar, so `s[…]` has no element to address":

- at4: `(( s[0] > 0 ))`, at 2:1
- at5: `echo $(( ${s[0]} > 0 ))`, at 2:6
- at7: the statement `(( x = ${s[0]} ))`, at 3:1
- at9: `[[ ${s[0]} == 5 ]]`, at 2:4

## Collection controls (e2471a1c, both backends)

- at6: `array s=(5)` then `(( ${s[0]} > 0 )) && echo yes` gives SB4030
  "string cell". A bare comparison stops earlier at SB5007.
- at11: `array s=(5)` then `if (( ${s[0]:-0} > 0 )) { echo yes }` prints `yes`.

## Cause

`subscript_subjects` (validate.rs:11028-11035) handles an ArithTest through
`push_arith_subjects` (11045-11047). That calls `walk_arith_subscripts`
(ir.rs:1937-1961), which prunes `ArithExprKind::Expansion` (doc at
1930-1933), so `${s[0]}` inside a test is never seen. `direct_exprs`
(ir.rs:485-507) yields nothing for ArithTest (line 505), so the generic path
does not see it either.

P1 follows the precedent of bug-scalar-subscript-segfault and
bug-scalar-subscript-capture-scope, both P1.

The broader choice of whether `direct_exprs` yields an ArithTest's
expressions is still DG's open FLAG in
arithtest-compensations-beside-direct-exprs. This repair needs no ruling on
that API: it reuses the existing higher-level `walk_own_exprs` rather than
adding another compensation. sweep-private-duplicates-of-shared-walkers
records the removed private composition.
