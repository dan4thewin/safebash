title: "SB5064 misses `$b` after `keys m b; b=(y z)`: the literal assignment counts as a scalar binding, and `echo $b` prints an empty line"
status: done
priority: P2
kind: bug
depends: []
gates:
  - "[DONE journal 702, spec af.26] `keys m b; b=(y z); echo $b` is SB5064, like `array b=(y z); echo $b`"
  - "[DONE journal 702, stub in build A] the new specs are red on the pre-fix compiler, and a reversion stub turns them red"

# SB5064 misses a fill target assigned a collection literal

## Resolution (journal 702)

Done. `insert_scalar_binding` no longer counts a whole assignment of an
array or map literal (`init_shape` `ArrayLit` or `AssocLit`) as a scalar
binding. af.26 was red on `e24f3ed4` in both modes; af.27 is the control
that the same array still works through `len` and `join`. Build A's stub (a
literal counts as a scalar binding) turns af.26 red.

## Found

Found on `e24f3ed4` (probe y5) while designing journal 702.

## What

SB5064 rejects `$b` on a collection. A fill target counts as a collection
unless the same name is also bound as a scalar, so that a DD#86 type change
is reported at the fill rather than at an earlier, correct read.
`insert_scalar_binding` counts every whole assignment as a scalar binding,
including `b=(y z)`, which binds a collection. After `keys m b; b=(y z)`,
`echo $b` therefore compiles and prints an empty line.

## Fix direction

A whole assignment of an array or map literal is not a scalar binding.
