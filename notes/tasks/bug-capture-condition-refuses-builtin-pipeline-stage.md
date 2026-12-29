title: "bug: a capture condition refuses an otherwise-legal pipeline that has a builtin stage (SB4025)"
status: open
priority: P2
kind: bug
component: [sash]
rc: want
depends: []
gates:
  - "nb1 and nb3 compile in both backends and branch on the pipeline aggregate, printing `got hi` and `got bye`"
  - "nb4 and nb7 compile in both backends, take the false path and bind that attempt's text (DD88 rule 3)"
  - "a capture of a single builtin or intrinsic keeps SB4025; spec 88.18 is unchanged"
  - "native and C specs pin each form, and each turns red when `is_capture_condition_rhs` is reverted to its all-external stage test"

## What

Found during backlog grooming on 2026-12-12 (journal 709), at e2471a1c.

DD88 rule 1 admits an otherwise-legal pipeline as a capture condition and says
"Capture preserves stage eligibility". DG's ruling of 2026-11-12
(DD88:114-117) is explicit: "Capture does not narrow an otherwise-legal
pipeline's stage eligibility … the condition consumes the pipeline's
aggregate." The validator still refuses the pipeline unless every stage is
external. Each of these gives SB4025 "an assignment captures a value, but a
capture-condition needs a status or boolean", in both backends:

- nb1, at 1:4: `if x=$(echo hi | /bin/cat) { echo "got ${x:!}" } else { echo no }`
- nb3, at 1:4: `if x=$(/bin/true | echo bye) { echo "got ${x:!}" } else { echo no }`
- nb4, at 1:4: `if x=$(echo hi | /bin/false) { echo "got ${x:!}" } else { echo "no [${x:!}]" }`
- nb7, at 1:7: `while x=$(echo hi | /bin/false) { echo "got ${x:!}" }`, then `echo done`

nb3 uses `/bin/true | echo bye`, not `/bin/echo hi | echo bye`. The latter is
racy: a producer killed by SIGPIPE fails the aggregate, and DD55:636-639 leaves
SIGPIPE to the programmer.

## Controls (e2471a1c, both backends)

- The same pipelines as plain conditions work. `if echo hi | /bin/cat` prints
  `hi` and takes the then-branch, `if /bin/true | echo bye` prints `bye` and
  takes it, and `if echo hi | /bin/false` takes else.
- All-external captures work: `$(/bin/echo hi | /bin/cat)` prints `got hi` and
  `$(/bin/echo hi | /bin/false)` prints `no []`.
- A function filter stage works: with `fn f { /bin/cat }`,
  `$(/bin/echo hi | f)` prints `got hi`. The stage test accepts the bare name
  `f`; `$(echo hi | f)` is refused for its `echo` stage.
- An unconditional `x=$(echo hi | /bin/cat)` works.

## Cause

`is_capture_condition_rhs` (validate.rs:1793-1810) requires every stage to
pass `stmt_is_external_command` (1804-1807). Its doc at 1780 still says
"all-external pipeline". Spec 88.18 (capture_cond.sh:199-202) pins the single
builtin capture, `$(echo …)`, with SB4025 "single external"; that case stays.

bug-sb4025-advice-misdescribes-rhs, whose rows touch this pipeline capture,
references this task.
