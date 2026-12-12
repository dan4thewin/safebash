title: "bug: `${s[0]}` on a scalar inside an `(( ))` test compiles clean and segfaults"
status: open
priority: P1
kind: bug
component: [sash]
depends: []
gates:
  - "at1, at2, at8 and at10 are SB5068 compile errors in both backends, not segfaults"
  - "at3 (an int subject) is SB5068, not a native ICE or C that gcc rejects"
  - "collection subjects are unchanged: at6 keeps SB4030 and at11 prints `yes`"
  - "specs pin each form in both backends, red under a reversion of the fix"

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

- at6: `array s=(5)` then `(( ${s[0]} > 0 ))` gives SB4030 "string cell".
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

The fix direction, whether `direct_exprs` yields the ArithTest's expressions
or the pass compensates, is DG's open FLAG in
arithtest-compensations-beside-direct-exprs, which references this task, as
does sweep-private-duplicates-of-shared-walkers. The gates are behavioural so
they hold under either direction.
