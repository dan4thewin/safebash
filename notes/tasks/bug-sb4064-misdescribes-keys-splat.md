title: "`array x=$(keys m)` is SB4064, which calls the keys splat a scalar and advises `x=(…)`, instead of SB5025's out-param advice"
status: open
priority: P3
kind: bug
depends: []
gates:
  - "`array x=$(keys m)` names the `keys m x` out-param form, as `array a=$(argv)` names `argv a`"
  - "the new specs are red on the pre-fix compiler, and a reversion stub turns them red"

# SB4064 misdescribes a keys splat in an array declaration

## Found

Found on `e24f3ed4` (probe u9) while designing journal 702.

## What

`map m=([a]=1); array x=$(keys m)` is rejected with SB4064: "`x` is an
array, so its value must be a `( … )` literal — a scalar does not become a
one-element collection in sash; write `x=(…)` if that is what you meant".
`$(keys m)` is the keys splat, not a scalar, and `keys m x` is the form that
fills `x`. `decl_shape_diag` already defers `array a=$(argv …)` to SB5025 for
the same reason; the keys splat has no such deferral.

## Fix direction

Defer a keys splat in `decl_shape_diag` as the argv splat is deferred, and
give SB5025 a keys-specific sentence naming `keys m x`.
