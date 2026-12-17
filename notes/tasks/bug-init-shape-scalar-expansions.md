title: "`init_shape` treats every `${…}` as a splat, so `array a=${y:-z}` and `a=${y}` escape SB4064/SB5090 and read garbage"
status: done
priority: P1
kind: bug
depends: []
gates:
  - "[DONE journal 702, specs af.23, af.24; the other spellings by probe] `array a=${y}`, `${y:-z}` and `${y:!}` are SB4064; `a=${y}`, `a+=${y:-z}` and `m=${y:-z}` are SB5090"
  - "[DONE journal 702, spec af.25] `str z=${y:-w}` still compiles"
  - "[DONE journal 702, stub in build A] the new specs are red on the pre-fix compiler, and a reversion stub turns them red"

# `init_shape` treats every `${…}` as a splat

## Resolution (journal 702)

Done. `init_shape` classifies a `ParameterExpansion` as `Splat` only when
`is_named_array_splat` says it is one. Every other `${…}` is `Scalar`, like
`$y`, so SB4064 and SB5090 judge it. The hint renders a non-literal value as
`a=(…)` and keeps the operator (`a+=(…)`). Specs af.23 and af.24 were red on
`e24f3ed4` in both modes; af.25 is the control. Build A's stub (every `${…}`
is a splat) turns both red.

## Found

Found on `e24f3ed4` while designing journal 702's SB5061 fix.

## What

The shape rules (SB4064 for a declaration, SB5090 for a statement) classify a
value with `init_shape`, which maps every `ParameterExpansion` to `Splat` so
that the DD#99 form `map m=@{a:-}` passes through. A scalar expansion is a
`ParameterExpansion` too, so it passes through with it:

| Id | Program | Outcome |
|---|---|---|
| x15 | `array a=${y}` | compiles; `len a` is garbage |
| x2 | `array a=${y:-z}` | the same |
| x14, x16 | `array a=(x); a=${y}` / `a=${y:!}` | the same |
| x1 | `array a=(x); a=${y:-z}` | the same |
| x4 | `array a=(x); a+=${y:-z}` | compiles; `len a` is 0 |
| x3 | `map m=([k]=v); m=${y:-z}` | compiles; `len m` is garbage |

`$y` itself is classified correctly; only the braced spellings escape.

## Fix direction

Classify only a named-array splat (`is_named_array_splat`) as `Splat`; every
other expansion is a scalar value like `$y`.
