title: "BUG: a doubled `-`, or a `-` before a bare redirect, reports \"command '-' not found\""
status: open
priority: P4
kind: bug
component: [sash]
rc: known
depends: []
gates:
  - "each program under What gets a located diagnostic that names the misplaced `-`, not SB5011"
  - "specs pin q1-q3 in both backends, asserting the code and the distinguishing text"

## What

Found during reject-nonadjacent-suppression (journal 753). The base (3986bec3)
and the #5 binary give the same output for each of these programs:

| Id | Program | Diagnostic |
|---|---|---|
| q1 | `- - /bin/false` | SB5011 at 1:1, "command '-' not found" |
| q2 | `x=$(- - /bin/false)` | SB5011 at 1:5, the same |
| q3 | `x=$(- </etc/hostname)` | SB5011 at 1:5, the same |
| q4 | `- - x=1` | SB5011 at 1:1, the same |
| q5 | `if - - /bin/false {` … `}` | SB5011 at 1:4, the same |

Each program is invalid, so the problem is the message, not acceptance. It
tells the user to define a function named `-`, when the fault is a second `-`
(q1, q2, q4, q5) or a `-` before a file read, which has no status to discard
(q3; `$(<FILE)` is its own form). The location is the first `-`, which
suggests that the first `-` is not recognised as a prefix and becomes a
command name. That cause is inferred from the column alone and has not been
traced.
