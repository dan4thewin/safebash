title: "Judge a function body's SB5055 at its definition or in execution order?"
status: open
priority: P3
kind: question
component: [sash]
rc: known
depends: []
gates:
  - "DG has chosen between judging a function body at its definition (I) and in execution order (E)"
  - "DD97's every-scope section records the choice, and `bug-function-fill-does-not-introduce-global` is updated to match"

# Judge a function body's SB5055 at its definition or in execution order?

Found by [journal 698](../journal/698-sb5055-in-every-scope.md), which made
SB5055 hold in every scope.

## Measured

A function body is judged against the main-program introductions that
precede its definition. Functions are hoisted (DD86 rule 6), so a
definition's position does not otherwise matter. These results are the same
on `89213fc5` and after journal 698:

| Id | Order | Result |
|---|---|---|
| `q1` | `fn h`, then the fill, then `h` | SB5055 at `g=(q)` |
| `q1m` | the fill, then `fn h`, then `h` | prints `q` |
| `q1d` | `array g`, then `fn h`, then the fill, then `h` | prints `q` |

```sh
# q1
fn h { g=(q) }
- match ab "(a)" g
h
echo "$(join g ,)"

# q1m
- match ab "(a)" g
fn h { g=(q) }
h
echo "$(join g ,)"

# q1d
array g
fn h { g=(q) }
- match ab "(a)" g
h
echo "$(join g ,)"
```

`q1` never assigns `g` before the fill at run time, yet it is rejected;
`q1m` differs only in where the definition sits.

## Options

- **(I) At the definition.** This is the current behaviour, and HEAD's. A
  body is judged once, where it sits, against what precedes it, which is
  also how an uncalled body is judged (`ud.41`). A reader can check a body
  without tracing calls, and the remedy is the declaration DD97 asks for
  anyway (`q1d`). The cost is that moving a definition changes the verdict.
- **(E) In execution order.** Each call is judged against what precedes
  that call, so `q1` compiles. One body can be legal at one call site and
  SB5055 at another. ~~An uncalled body still needs (I) or a rule of its own,
  and calls~~ Calls through other functions and recursion need a transitive
  order. (An uncalled body: see SB5116 below.)

Recommendation: (I), for its locality and because it matches `ud.41`.

Either answer decides
[`bug-function-fill-does-not-introduce-global`](bug-function-fill-does-not-introduce-global.md):
that program is legal under both, but the point where a body's fill
introduces its global differs.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: awaiting DG. DD97 "Every scope (2026-12-11)" (lines
144-149) and status.md:42-44 list it as open, and
bug-function-fill-does-not-introduce-global waits on it. Probes unchanged: q1
gives SB5055 at 1:8; q1m and q1d print q.

## SB5116, 2026-12-22 (journal 730)

DD86 now refuses every function that no chain of call sites reaches from
the top level, EXIT or ERR (SB5116). That check runs after SB5055, so under
(I) `ud.41` still reports SB5055 and is unchanged. Under (E) an uncalled
body no longer needs a rule of its own: no call judges it, and SB5116
refuses the program. For an uncalled body, then, the choice decides only
which of the two errors is reported, and the recommendation's second reason,
matching `ud.41`, carries less weight than locality. For a called body the
question is unchanged: `q1` still reports SB5055 at 1:8, and the task stays
open.
