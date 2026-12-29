title: "A function's fill does not introduce its global for the caller"
status: open
priority: P3
kind: bug
component: [sash]
rc: known
depends:
  - q-sb5055-function-body-judging
gates:
  - "`q4` and `q5` (below) compile and print `q` and `a,a,q`, as the top-level `s6` and `s6a` do, in both backends"
  - "a body's fill introduces a global at the point DG's answer to `q-sb5055-function-body-judging` selects: the body's definition (I) or its call (E)"
  - "a fill of a function-local name introduces nothing outside its body; `s7` stays loud"
  - "`ud.38`-`ud.55` keep their results"
  - "real CLI native/C regressions fail before the repair and under its compiled reversion"

# A function's fill does not introduce its global for the caller

Found by [journal 698](../journal/698-sb5055-in-every-scope.md). The results
are the same on `89213fc5` and after journal 698, in both backends.

## Measured

| Id | Program | Result |
|---|---|---|
| `q4` | a function fills global `g`; main then assigns | SB5055 at `g=(q)` |
| `q5` | the same, appending | SB5055 at `g+=(q)` |
| `s6` | top-level fill, then the assignment | prints `q` |
| `s6a` | top-level fill, then the append | prints `a,a,q` |
| `s7` | a function fills `g`, which main only reads | SB4030, `g` is not a collection |

```sh
# q4 (q5 writes g+=(q))
fn f { - match ab "(a)" g }
f
g=(q)
echo "$(join g ,)"

# s6 (s6a writes g+=(q))
- match ab "(a)" g
g=(q)
echo "$(join g ,)"

# s7
fn f { - match ab "(a)" g }
f
echo "$(join g ,)"
```

`g` is global in `q4` because main binds it (DD86 rule 1). The fill precedes
`g=(q)` both in source order and at run time, so the program is legal under
either answer to the open question.

`s7` is loud and correct: main never binds `g`, so it is `f`'s local.

## Cause

`FnBodyScope` restores `introduced_collections` when a body's lowering ends
(`transform/functions.rs`). That discards every introduction the body made,
including a global's. The restore is what keeps each lowering judging SB5055
from its caller's introductions alone, so the fix must keep a body's global
introductions while still dropping its locals'.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: unchanged (q4/q5 SB5055 at 3:1; s6 prints q; s6a prints
a,a,q; s7 SB4030 at 3:9). It depends on q-sb5055-function-body-judging, which
waits on DG.
