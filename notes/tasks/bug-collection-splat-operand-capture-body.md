title: "SB5070 skips every statement in a `$( … )` body except its value command, so `cd @a` there ICEs; it also calls a sibling function's scalar an array"
status: done
priority: P2
kind: bug
depends: []
gates:
  - "[DONE journal 701, specs 75.182-75.183] `cd @a` and a must-consume `match @a …` inside a capture body are SB5070, not an ICE in native lowering"
  - "[DONE journal 701, spec 75.184] a scalar `@s` is SB5079 even when another function has an array `s`, and SB5070 does not claim it"
  - "[DONE journal 701, specs 75.116, 75.185, stub R-B] a capture's value command, suppressed or not, is still reported once, in the value form"

# SB5070 skips capture-body statements

## Resolution (journal 701)

Done. SB5070 moved from the structural checks on the unbound program to the
semantic batch on the bound one, next to SB5068 and SB5079, with the same
per-binding collection set. One recursion now covers every statement: it
checks each command in statement form, except for the one value command of
the enclosing capture. The `$( … )` form reports that command, and it is
identified by pointer, through `ir::single_value_command`, so `$(- toupper @a)`
is skipped too.

Specs 75.182-75.184 were red on `631506a6` in both modes. The single-emission
guards 75.116 and 75.185 pass there, and turn red under stub R-B, which drops
the pointer skip.

## Found

Found while probing
[`bug-scalar-subscript-capture-scope`](bug-scalar-subscript-capture-scope.md).
The argv-splat pass (SB5030, SB5025, SB5026) has the same capture-body gap
and stays open as
[`bug-splat-check-skips-capture-bodies`](bug-splat-check-skips-capture-bodies.md),
which asks for exactly this audit of sibling splat checks.

## What

Measured on `631506a6`:

| Id | Program | Outcome |
|---|---|---|
| k1 | `array a=(/tmp)` then `x=$(cd @a; echo in)` | ICE: native lowered a value as a scalar, but ArraySplat (@a) must be expanded by the argv builder |
| k5 | `array a=(p)` then `x=$(if match @a "^p" { echo m })` | the same ICE |
| k8 | k1 in a function, with a local array | SB5020 only; with the taint fixed, the same ICE |
| h11 | `fn f { array s=(1); … }` and `fn g { str s=x; echo $(toupper @s) }` | SB5070: "`@s` is an array splat", advising `join s SEP`, which is itself rejected |

The statement-form scan recursed into structural bodies only. It left
`$( … )` bodies to the value-form scan, and that scan looks only at a body
that is a single value command. Every other statement in a capture body
went unscanned.

SB5070 ran in `validate()` on the unbound program, so it asked about a
program-wide union of spellings. `f`'s local array `s` made `g`'s scalar
`s` look like a collection. SB5079 is the right diagnostic for h11.
