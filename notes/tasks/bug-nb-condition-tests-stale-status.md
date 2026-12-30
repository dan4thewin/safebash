title: "bug: an `NB` condition is admitted and tests whatever status was left behind"
status: open
priority: P3
kind: bug
component: [sash]
rc: known
depends: []
gates:
  - "nb1, nb4 and nb7 are refused under --trace, --emit-ir and --manifest, naming the condition"
  - "without --trace they still report SB5110 too"
  - "a standalone `NB` inside a branch or loop body stays legal"
  - "specs pin the if, elif and while forms by code, red under a reversion"

## What

Found on 2026-12-30 while re-probing SB4084 (journal 752), at d50329c9 plus
the #4 tree. Base gives the same results.

| Id | Program (`sash --trace`) | Runs as |
|---|---|---|
| nb1 | `if NB hi { echo y }` | compiles; prints nothing |
| nb4 | `if NB hi { echo y } else { echo n }` / `while NB w { echo loop; break }` / `echo done` | prints `n`, `loop`, `done` |
| nb7 | `if /bin/true { NB a }` / `if NB hi` / `{ echo y }` | prints `y` |

The branch taken depends on the status the previous statement left. At
program start, `if NB` takes the else branch. After a successful statement,
both `if` and `while` take the then branch.

Without `--trace`, nb1 gets only SB5110 ("NB … requires native compilation
with --trace"); nothing says the condition itself is wrong.

## Rule

DD138 clause 5 has `NB` leave status and the test result untouched, so a
condition made of a note has no outcome of its own to test. As I read DD143,
a status slot holds one producer, and a note produces no status. `slice`, the
other builtin that leaves status alone, is already refused here: `if slice s
0 1 {` gets SB4025 ("`slice` fills its destination but has no result to
test, return or discard"). The pinned SB5111 text lists list, pipeline,
redirect, `-`, `!` and `return`; a condition is not among them.

## Cause

`trace_notes::check_statement` (trace_notes.rs:58-78) flags only a note that
`inline_children` (97-119) returns. That function returns nothing for
`If`/`While`, and their condition bodies are walked as ordinary bodies, so a
note that is a condition's only statement passes as standalone. The fix
could add the condition position to SB5111 or give it its own text, like
slice's SB4025. The choice belongs to whoever fixes it; DD138 clause 6's
list would change with it.
