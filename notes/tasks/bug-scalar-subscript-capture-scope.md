title: "SB5068 and SB5079 miss a scalar local to a `$( … )` capture or bound by an attest predicate, so the program segfaults, asks for 14 GB or ICEs"
status: done
priority: P1
kind: bug
depends: []
gates:
  - "[DONE journal 701, specs 75.172-75.175, 75.177] a subscript of a scalar local to a capture, at any depth, or bound by an attest predicate is SB5068 at compile time"
  - "[DONE journal 701, specs 75.178-75.179] a splat of such a scalar is SB5079"
  - "[DONE journal 701, spec 75.176] the answer is per binding: sibling captures that each own an `s` are judged separately"
  - "[DONE journal 701, spec 75.180] a function body is visited once, so each diagnostic is printed once"
  - "[DONE journal 701, specs 75.108, 75.181] a capture's own collections still subscript and splat"
  - "[DONE journal 701, stub R-E] the new specs are red on 631506a6 in both modes, and the guards turn red under a reversion stub"

# SB5068 and SB5079 miss capture-owned scalars

## Resolution (journal 701)

Done. "Introduced" is now the resolver's binding set (`SourceNames::bindings`)
rather than this pass's own enumeration of the top level, the handlers and
function bodies. The checks run on the bound program, where every local has
its own identity, so one program-wide set is exact per binding. Both checks
now walk `program.bodies()` once with `walk_stmt_tree`, which already enters
function and capture bodies; the extra walk over function bodies, which
printed every diagnostic in a function twice, and `program_scopes` are gone.

Every row under What is now SB5068 or SB5079, printed once. Specs
75.172-75.180 were red on `631506a6` in both modes. The guards 75.181 and
the existing 75.108 pass there, and turn red under stub R-E, which stops the
subscriptable-name collection at capture bodies.

## Found

Found while probing
[`bug-convert-prefix-line-misplaced`](bug-convert-prefix-line-misplaced.md):
its probe c2 converted to `x=$(a[0]=1; echo ${a[0]})`, which compiled, and
the binary asked for 14 GB. This is the capture-scope half of
[`bug-scalar-subscript-segfault`](bug-scalar-subscript-segfault.md), whose
specs all subscript at the top level or in a function.

## What

Measured on `631506a6`, native:

| Id | Program | Outcome |
|---|---|---|
| e7 | `x=$(a[1]=q; echo hi)` | `sash: out of memory (requested 14958170928 bytes)` |
| d2 | `x=$(a[0]=1; echo ${a[0]})` | the same |
| e2 | `x=$(s=abc; echo ${s[0]})` | segfault |
| e4 | `x=$(s=abc; echo $((s[0] + 1)))` | segfault |
| e5 | `x=$(int n=3; echo ${n[0]})` | ICE: expected string var, got int |
| e8 | `x=$(echo $(s=abc; echo ${s[0]}))` | segfault |
| g2 | `x=$(array s; s[0]=1; echo ${s[0]})` then `y=$(s=abc; echo ${s[0]})` | segfault |
| p1 | `argv a` then `attest v in a [[ ${v[0]} == p ]]` | segfault |
| e1 | `x=$(s=abc; for v in @s { echo $v })` | segfault |
| h3 | `x=$(s=hi; echo $(strlen @s))` | segfault |
| e3, h1 | a scalar subscript or splat in a function body | SB5068 or SB5079, printed twice |

The scope enumeration never contained a capture's own locals or a predicate
binder, so they were "introduced nowhere". SB5068 and SB5079 left such a
name to SB5031, and SB5031 was satisfied by the capture's own scope, so
nothing reported it. Native then read the scalar's value as a collection
table.

## Not fixed here

`len s` on such a scalar is still SB5039 rather than SB4030: probes l1 and
l2 are [`bug-len-capture-local-binding`](bug-len-capture-local-binding.md).
