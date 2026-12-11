title: "A named splat as a map literal's pair value escaped SB5025: `map y=([k]=@s)` stored the joined text, and `([k]=@{s:-z})` was an ICE in both backends"
status: done
priority: P1
kind: bug
depends: []
gates:
  - "[DONE journal 703, specs ice.17-ice.20, native and c] a named splat as a map literal's pair value is SB5025, as in every other scalar position: in a declaration and a statement, with or without a disposition, and for a string or an int map"
  - "[DONE journal 703] the new specs are red on the pre-fix compiler, and a reversion stub turns them red"

# A map literal's pair value accepted a named splat

## Found

Found by journal 703 while I traced how an int literal's elements reach the
lowering. A map literal's pair values took the walk for a list's elements.

## What

On `e4c5c9b5`, in native and in c:

| Id | Program | Outcome |
|---|---|---|
| k1 | `array s=(a b)`, then `map y=([k]=@s)` | runs; `${y[k]}` is `a b` |
| k1i | `int array s=(5 6)`, then `map y=([k]=@s)` | runs; `${y[k]}` is `5 6` |
| k1s | `map y`, then `y=([k]=@s [j]=q)` | runs; `${y[k]}` is `a b` |
| k1d | `map y=([k]=@{s:-z})` | ICE: native `codegen/value_handlers.rs:122`, c `emit_c.rs:3238` |
| k1sd | `y=([k]=@{s:-z} [j]=q)` | the same ICE |
| k1m | `int map y=([k]=@s)` from an int array | SB4030 "non-numeric element in int collection `y`" |
| q5 | `y+=([k]=@s)` | SB5091: a map has no append position |

The first three silently stored the joined text. k1m and q5 were already
loud, for another reason.

## Cause

`check_argv_splat_expr` walked a map literal's pair values with
`check_argv_splat_seq`, the walk for a list's elements, where a named splat
is legal. A pair value is one cell, which is a scalar position.

## Fix (journal 703)

`check_pair_value_splats` gives each pair value `check_scalar_position_splat`,
the check a `[[ ]]` operand and a redirect target get. A named splat is
SB5025, "an array splat `@a` is not a scalar". Any other value is walked as
before. Validation runs before type checking, so k1m now gets SB5025 too,
and q5 gets SB5025 beside its SB5091. `ice.17`-`ice.20` (`glob_splat.sh`)
pin a plain splat, a disposition, the statement form and an int map.
