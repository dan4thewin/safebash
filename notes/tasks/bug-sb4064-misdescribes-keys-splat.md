title: "`array x=$(keys m)` is SB4064, which calls the keys splat a scalar and advises `x=(…)`, instead of SB5025's out-param advice"
status: done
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

## Resolution

Done in [journal 704](../journal/704-declared-then-filled.md). SB4064 now
leaves every `argv` and one-argument `keys` splat in a declaration to the
semantic phase, and SB5090 leaves the same splats in a statement
assignment; there SB5025 answers for a bare operand and SB5062 for any
other. SB5025 quotes the declaration back as written and names the repair
its kind can take: `array x; keys m x` for a string array, `keys m _x` for
a scratch name, and a sentence for each of the int array, string map and
int map, none of which a fill builds directly. Both gates are met: specs
`75.186`-`75.197` in `types.sh` are red on `f5b6ef38` in both modes, and
eight reversion stubs each turned exactly their predicted specs red.

Journal 704 also fixed two coupled faults: SB5025 offered a keys operand
that SB5062 rejects (`keys 1`, `keys m[alpha]`) as a repair, and SB4030
pointed an int map at a pairwise conversion that yields strings. It filed
[`bug-keys-advice-on-non-map-operand`](bug-keys-advice-on-non-map-operand.md)
for an operand that is a name but not a map.
