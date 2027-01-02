title: "Evaluate arguments before attached redirects"
status: done
outcome: pushed
priority: P3
kind: compiler
component: [sash]
rc: blocker
depends: []
gates:
  - "standalone commands and legal pipeline stages evaluate and retain arguments before evaluating targets or applying their attached redirects, in both backends"
  - "redirect targets observe completed argument effects; targets and redirects run in redirect order, stopping at the first failure"
  - "stage arguments remain in the stage child after pipeline plumbing; enclosing redirects, capture routing and DD122 lexical reader ownership retain their scopes"
  - "argument failures retain their own checks and no-reach; redirect failure skips later redirects and the command without undoing completed argument effects"
  - "stgarg.33-36 are reconciled with the ruling, with fresh ids for changed contracts and focused native/C before and reversion controls"
  - "external, builtin and function command paths agree, including redirected calls and captured arguments; the predicted ordinary gate passes"
  - "the acquisition-site census walks a stage's arguments in the statement order (`Evaluation::Stage`, DD#122 rule 8): pread.70's flipped verdict is re-pinned at a fresh id, and pread.71's SB5100 is exact"

## Decision, 2026-11-07

DG: **"go with arguments first"**. DD86 records the rule; DD55, DD122,
DD130 and journal 585 state its failure/process consequences. Standalone
commands and stages use the same sequence: evaluate arguments, then
evaluate each redirect target and apply that redirect, then run the
command. The stage/standalone split and I/O-first alternative are rejected.

The slug is retained for its links. This is now an open implementation
bug, not a policy question, and no implementation is included in the
decision recording. Priority is unchanged.

DG's 2026-11-06 left-to-right ruling separately governs word/component
evaluation (`q-capture-hoisting-order`, journal 580). This task owns the
phase relative to attached redirects, not another choice about hoisting
within the words.

## Recorded evidence and required results

The original measured stage path applies its own redirects and then evaluates
its argument captures; the corresponding standalone capture is lifted first.
That does not establish arguments-first for every ordinary operand. The
2026-12-05 evidence below demonstrates ordinary-command failures too. Since
F2 (B81, journal 539), a command stage's captures run inside the child,
matching the pre-existing function-stage process placement.

These existing spec results were not re-run for the decision recording:

| Id | Program | Recorded result | Required result |
|---|---|---|---|
| stgarg.33 | `: \| /bin/echo "got=$(/bin/cat)" < ro.in` (--no-taint) | `got=abc`: capture reads the attached `<` | `got=`: capture reads the empty pipe instead |
| stgarg.34 | `fn f { echo "f:$1" }` ⏎ `: \| f "$(/bin/cat)" < ro.in` | `f:abc` (an F2 control) | `f:`: function arguments follow the same rule |
| stgarg.35 | `fn g { - /bin/ls /nonexistent-stgarg35; echo x }` ⏎ `/bin/echo "a=$(g)" 2>/dev/null \| /bin/cat` | `a=x`, empty runtime stderr | `a=x`, with the helper's error on inherited stderr |
| stgarg.36 | the same without the pipe: `/bin/echo "a=$(g)" 2>/dev/null` | `a=x`, helper error on inherited stderr | Unchanged |

The separate native CLI example in journal 585, run during the preceding
discussion at `75984b2e` without a taint bypass, independently confirms the
stderr split. Its integer helper writes `helper ran` to stderr and returns
7. Both outer commands print 7; only the pipeline's attached error file
receives the helper's message. Under the ruling, both messages go to
inherited stderr and both files stay empty. This was not a C measurement.

## Broader native evidence, 2026-12-05

The C++ integration work at `7ff1d48b` exposed ordinary partial-lifting
failures as well as the stage split. Its frozen native compiler truncates
`argument.out` before a fatal arithmetic argument in
`redirect-argument-order.sb` and `redirect-partial-order.sb`; the required
result leaves the preceding `keep` contents intact. Conditional and reader
controls preserve their files already. Do not extrapolate the earlier
standalone capture result to every argument shape.

The native external-stage and builtin-stage fixtures
`pipeline-redirect-before-arguments.sb` and
`pipeline-redirect-builtin-arguments.sb` create `early.err` and `early.out`
before their argument failure; the required result leaves both absent.
All four discrepancies have explicit native-only file expectations in the
[generated corpus](https://github.com/dan4thewin/safebash/blob/7049ad4b96da26707b20b77df11f011b41739ca4/sash-cpp/tests/generated.py), not a blanket ordering
skip. These are native execution observations, not fresh C-backend results.

DG directed the independent C++ consumer to apply the settled rule consistently
now and leave this native repair backlogged. Its
[delivery record](../journal/724.066-ordered-redirects-and-exec-targets.md)
pins argument retention and target/application order with independent compiled
controls. No ordinary-command timing table should be introduced merely to
preserve the native defect. This task remains open for shared native/C
lowering and real-CLI regression proof.

## Implementation boundaries

Keep argument evaluation in its owning body/process. In a stage, pipeline
plumbing is established before arguments; only the command's attached
redirects move after them. Do not restore the B81 parent-evaluation bug or
change DD122's parent-process readers. Captures keep their own output
channel and inner redirects; outer active redirects remain active.

Retain argument values, not merely an earlier visit to expressions whose
loads still happen after setup. Redirect targets are evaluated after the
arguments, so a global changed by an argument helper is read at its new
value by the target. Keep DD119's target admissibility checks; this ruling
does not legalize target captures or intrinsics.

Once the argument phase succeeds, evaluate each target at its redirect's
turn and apply the redirect before proceeding to the next. Stop at the
first failure. DD130 owns classification and recoverable handling:
completed argument effects and earlier file effects are not rolled back,
later redirects and the command do not run, and scoped descriptors must
be restored before continuation. A prefix or condition must not reach
into an argument capture or helper merely because its work moved.

Use the shared lowering paths so native and C agree. Keep coordination
with `q-capture-hoisting-order` and `recoverable-file-failures` explicit;
neither neighboring implementation is completed by this task.

Re-pin changed spec contracts at fresh ids above the database high-water
mark. Preserve stgarg.36's standalone control and add focused controls for
actual command-body routing, target reads after argument mutations,
stage-child isolation and failure ordering. Predict new/retired ids before
the sweep rather than carrying forward the historical F2 counts.

## Pointers

- spec/pipe_functions.sh, the `# Order.` block (stgarg.33-36).
- Journals 539 and 585; notes/tasks/batch-531-findings.md, B81.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: the DD86 arguments-first rule (DG 2026-11-07,
journal 585) is not implemented. stgarg.33 (got=abc) and stgarg.34 (f:abc)
still pin the old order (pipe_functions.sh:1294-1322). The standalone case
`printf keep > argument.out; int z=0; /bin/echo "$(( 1 / z ))" > argument.out`
still truncates the file before the fatal argument, in native and (newly
measured) C. The filed kind was bug, but the order was open until the
2026-11-07 ruling.

## Evidence, 2026-12-14

A plain scalar target is still read before the arguments run, in both
native and C (Phase 2 working tree on `ba60e962`). With `str x=start` and
`fn a { x=fromword; echo w }`, `/bin/echo "$(a)" > "${x:?m}"` writes the
file `start`, although `x` is `fromword` afterwards. A target capture
already follows the ruling: in `/bin/echo "$(a)" > "${p[$(b)]:?m}"`, `b`
runs after `a` and sees `fromword`, and regexresult.44 pins that the
arguments are retained before it. The scalar redirect-target spill running
ahead of the argument captures may be the mechanism; that is unconfirmed.

DD128 rule 9 (journal 719) analyses the ruled order: the arguments'
captures and disposals, then the targets'. Until this lands, a
`${x:!…}` target disposes earlier at runtime than the analysis assumes,
so SB5114 can only over-refuse there. It never admits a write that the
runtime makes before the disposal.

## Note, 2026-12-15 (journal 721)

A `<` on a stage after the first now takes the place of its pipe, which
DD#122 rule 8 refuses as SB4078. So stgarg.33 and stgarg.34 were rewritten
with the redirected stage first:
- stgarg.33: `/bin/echo "got=$(/bin/cat)" < ro.in | /bin/cat` (with
  `--no-taint`);
- stgarg.34: `fn f { echo "f:$1" }`, then `f "$(/bin/cat)" < ro.in | /bin/cat`.

They still pin today's order (`got=abc`, `f:abc`). The table above keeps the
old `: | …` programs as recorded evidence. Under the ruling, the required
results are still `got=` and `f:`. The reason changes, though: the capture
reads the first stage's inherited stdin, which is the program's stdin
(`/dev/null` in the spec harness), not an empty pipe. A redirect onto fd 0
can now reach a stage only as its first, so stgarg.33/34's form of the
question concerns first stages alone. A later stage can still take a
redirect on another descriptor, such as `3< FILE`, and so still raises the
order question. stgarg.35 and stgarg.36 are unchanged.

## Note, 2026-12-16 (journal 723)

DG narrowed DD#122 rule 8 (R2). A redirect of fd 0 attached to a stage
after the first is still SB4078, so the 2026-12-15 note stands.

The acquisition-site census now depends on the order this task owns:
- For a redirected statement, it follows the ruled order: the arguments,
  then each target beneath the redirects before it, then the command
  beneath them all. Before journal 723 it walked the targets beneath none
  of the redirects and the arguments beneath all of them, a pre-existing
  bug (pread.66-69, pread.75). Native already runs a statement's captures
  in this order. In pread.66 the argument capture reads the pipe, and in
  pread.68 and pread.75 a target's capture runs beneath only the
  redirects before it.
- For a stage, native applies the stage's own redirects before its
  argument captures, and the ruling puts them after. Until this task
  lands, `Evaluation::Stage` takes a stage's argument reads both ways
  (DD#122 rule 8). Beneath the redirects they read no pipe, so pread.70 is
  SB4079. Before them they acquire the stage's stdin, so pread.71 is
  SB5100. Native reads the file in pread.71, so that SB5100 over-refuses.
  Only first stages are affected, in pipe-fed code.

When this lands, switch `Evaluation::Stage` to the statement order. Then
pread.70 compiles, its capture reading the pipe; re-pin it at a fresh id.
pread.71's SB5100 becomes exact, so its assertion stands and only its
comment changes. The gates now include this.

## Closed, 2027-01-02 (journal 758)

Landed in both backends. Every attached redirect, a stage's included, is a
scope the transform opens after the command's arguments:
`lower_redirected_stmt` parks the redirects, and each command handler opens
them once its arguments are evaluated. A stage does the same in its child,
after plumbing. IR v16 retired `stage_redirects`, the last native timing
fact. The C++ consumer already applied this order, so it dropped only the
table and its native-only file expectations.

The gates:
- Arguments before targets, in order, with no rollback: rarg.10-17 cover
  external, builtin, function and capture-producer commands; stgarg.41-43
  cover the same in a stage's child, with the parent's variables untouched.
- stgarg.33-35 are retired, stgarg.38-40 succeed them, and stgarg.36 is
  unchanged. Every new id is red on the pre-change binary in both modes.
  Reverting the stage child's checked flag reddens p518.4, .5, .6, .8, .9,
  .12 and .14 and fillmig.16, which already pin a suppressed, consumed or
  conditional stage's redirect failure.
- There is no `Evaluation::Stage` to switch: the census walks a stage as a
  statement, arguments first, one way only. pread.70's program compiles and
  reads the pipe (pread.83), and pread.71's SB5100 is exact.
- The predicted gate passed (journal 758).
