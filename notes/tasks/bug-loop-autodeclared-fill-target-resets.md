title: "Top-level loops reset an auto-declared fill target every iteration"
status: done
priority: P2
kind: bug
depends: []
gates:
  - "an undeclared ordinary fill target inside a top-level `while`, `until` or C-style `for` keeps every iteration's batch, as it already does in a function body or a `for x in` loop (DD131)"
  - "covers `read`, `argv`, `keys`, `match`, `matchall`, `glob` and `rglob`, in body and condition position and in nested loops, in both backends"
  - "a zero-trip loop still leaves the meaningful zero; a leading-underscore scratch target is still fresh on every execution"
  - "journal 265's segfault controls `14.37`, `14.38` and `14.40` stay green; `14.39`'s reset assertion moves to a fresh id that asserts accumulation"
  - "native/C specs fail on the original binary and on an independent reversion"

# Top-level loops reset an auto-declared fill target every iteration

## Found

2026-12-11, while writing `matchcap.11` for the
[match-capture ICE](bug-match-out-array-capture-operand-ice.md)
([journal 696](../journal/696-match-operands-that-capture.md)). The bug is
pre-existing and silent: the program runs and prints the wrong data.

DD131's fill-destination table says an ordinary target appends each
operation's complete batch, and an undeclared one "auto-declares empty
first". DD131's freshness rule ties re-execution to scratch construction
sites only. It does not "reset every scratch name at every loop edge", let
alone an ordinary one.

At top level, a fill inside `while`, `until` or C-style `for` instead starts
from empty on every iteration. Measured on `d35df9d1`, native and C
identical:

| Program (top level) | Prints | Required |
|---|---|---|
| `int i=0; while (( i < 3 )) { (( i++ )); - match "a$i" "a([0-9])" m; write "$(len m) " }; echo "end=$(len m)"` | `2 2 2 end=2` | `2 4 6 end=6` |
| the same fill under `until`, C-style `for`, or an `if` in the body | `a3,3` | `a1,1,a2,2,a3,3` |
| nested `while`, matching `a$i$j` | `a22,22` | all four batches |
| `while match "a$n" "a([0-9])" m { n=$((n + 1)); if (( n == 3 )) { break } }` (condition) | `3 a2,2` | `3 a0,0,a1,1,a2,2` |
| `read "r$i" ARR` in a 3-trip `while` | `r3` | `r1,r2,r3` |
| `argv 1 q` in a 3-trip `while`, one argument | `q=1` | `q=3` |
| `keys t ks`, `- matchall …`, `glob g …`, `rglob g …` likewise | last batch only | every batch |

Each of these is correct already:

- The same `while` inside a function body accumulates: `a1,1,a2,2,a3,3`.
- `for x in a1 a2 a3` and `for x in @xs` accumulate.
- An explicit `array m=()` before the loop accumulates: `3 a0,0,a1,1,a2,2`.
- A zero-trip loop leaves `m` empty.
- A scratch `_m` is fresh on each iteration (`1:2 2:2 3:2`), as DD131
  requires.

## Cause (read, not yet confirmed by a fix)

`autodeclare_bulk_target` (`transform/stmt_handlers.rs`) emits an empty
collection `Assign` when the target is not yet in `state.collections`.

`lower_loop` (`transform/control_flow.rs`) lowers the body twice. Since
journal 265 it restores `state.collections` before pass 2. Without the
restore, pass 1's registration made pass 2 skip the initializer and the fill
segfaulted. With it, pass 2 emits the initializer inside the loop body, so
it runs on every iteration. `lower_for_array` does not restore, which is why
`for x in …` accumulates.

In a function body, `initialize_body_locals` registers the target at entry,
so no in-loop initializer is emitted. That registration also causes
[SB5055's function-body gap](bug-sb5055-not-enforced-in-function-bodies.md).
A fix for either must keep the other in view.

A top-level target is a global, and a global's version 0 is already its
meaningful zero. One candidate is to emit no auto-declaration `Assign` for a
global. It needs two checks first: that fill-only names are in `ssa.globals`,
and that both backends initialize their tables. Pre-registering fill targets
in `state.collections` would hide SB5055 at top level, the same way
function-body registration hides it now.

## Spec contract change

`spec/commands.sh` `14.39` asserts `n=1` three times, for `read ARR` in a
3-trip `while`. It was written in September as the segfault's "slot stays
valid on every iteration" control and predates DD131's append rule. Under
DD131 the output is `n=1 n=2 n=3`. Move the assertion to a fresh id rather
than flip `14.39` in place.

## Resolution, 2026-12-11

Fixed in [journal 697](../journal/697-global-fill-targets-append.md) by
the candidate above: `autodeclare_bulk_target` emits no `Assign` for a
target that `ssa.globals` records as a table. Both of the candidate's
checks hold. A fill-only name is in `ssa.globals`, and both backends give
every table global zero-initialized storage that is already an empty table.

The reset was wider than loops. Function bodies are lowered under their
own state, so the first top-level fill site emptied a global that earlier
calls had filled: `f 1; f 2; - match b1 … G` printed `b1,1`. Loops in an
`EXIT` handler and `while readline` loops fed by a pipeline reset too. The
same change fixes all of them.

`fillacc.32`-`.45` (`spec/fillers.sh`) pin the fix in both backends; `.44`
and `.45` are the zero-trip, scratch and function-private controls. Four
existing specs also pinned the reset. Each moved to a fresh id with the same
program, asserting accumulation: `14.39` became `14.72`, and the
reader-ownership specs `pipeown.2`, `.36` and `.38` became `pipeown.44`-`.46`.
