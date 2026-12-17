title: "A whole assignment to a fill-introduced collection is checked by nothing: `keys m b; b=x` segfaults, and `argv a; a=x` reads garbage"
status: done
priority: P1
kind: bug
depends: []
gates:
  - "[DONE journal 702, specs af.19-af.22; the other fill kinds by probe] `b=x`, `b+=x` and `b=([k]=v)` after a fill (`keys`, `read`, `argv`, `slice`, `glob`, `match`, `matchall`) are SB5090, in the main list and in a function body"
  - "[DONE journal 702, specs af.29, af.30] `b=@s` after a fill is SB5061, not SB5025's \"is not a scalar\""
  - "[DONE journal 702, spec af.27; `b+=(y z)` by probe] `b=(y z)` and `b+=(y z)` after a fill still compile and run"
  - "[DONE journal 702, probe] a scalar assigned before the fill stays SB4030 at the fill"
  - "[DONE journal 702, stubs B and C] the new specs are red on the pre-fix compiler, and a reversion stub turns them red"

# A whole assignment to a fill-introduced collection is unchecked

## Resolution (journal 702)

Done. Validation's shape rule now leaves a fill target that no declaration
names to the type checker. The type checker records each fill target in
`TypeEnv.filled` when `register_collection_target` binds it.
`check_assignment_shape` judges a whole assignment to a filled name with the
same `assign_shape_diag` it uses for slots. The judgment needs binding order,
which only the type checker has: `keys m b; b=x` writes a scalar into the
array the fill made, while `b=x; keys m b` is a DD#86 type change, still
SB4030 at the fill.

Every row under What is now a compile error: SB5090 for a scalar or pairs,
SB5061 for a splat (v2, v4). Every fill kind reaches the rule through the one
`register_collection_target` call. Specs af.19-af.22, af.29 and af.30 were
red on `e24f3ed4` in both modes; af.27 is the control for `b=(y z)`. Build
B's stub (the type checker judges no fill target) turns all six red, and
build C's (validation judges fill targets as scalars) turns af.29 and af.30
red.

`check_collection_value` no longer runs the array-to-map conversion check
for an array target. Given a fill target and a bare splat from a map or an
int array, it had added a second diagnostic about a conversion nobody wrote
(af.30).

## Found

Found on `e24f3ed4` while designing journal 702's SB5061 fix.

## What

A fill command (`keys m b`, `read b`, `argv b`, `slice s 0 2 b`, `glob b P`,
`match S P b`, `matchall S P b`) introduces `b` as an array. SB5090 judges a
statement's value against its target's kind, but validation reads that kind
from `collect_collection_kinds`, which sees declarations only; to it `b` is a
scalar, so every value passes. The type checker knows `b` is a collection
(`register_collection_target`) but judges only collection slots.

| Id | Program | Outcome |
|---|---|---|
| v3 | `keys m b; b=x` | segfault |
| v7 | `keys m b; b+=x` | segfault |
| w4 | `read x; x=safe` | segfault |
| v1 | `argv 1 a; a=x` | `len a` is garbage |
| w8, x7, x8, x9 | `slice`/`glob`/`match`/`matchall`, then `b=x` | `len b` is garbage |
| x12 | v3's program inside a function | `len b` is garbage |
| x6 | `keys m b; b=([k]=v)` | compiles; `len b` is 1 |
| v2, v4 | a fill, then `b=@s` | SB5025, "an array splat is not a scalar" |

`b=(y z)` (v5) and `b+=(y z)` (v6) are correct and work.

## Fix direction

Validation leaves fill targets to the type checker, whose fixpoint knows
them; the type checker judges a whole assignment to a name it has seen
filled with the same `assign_shape_diag` it uses for slots.
