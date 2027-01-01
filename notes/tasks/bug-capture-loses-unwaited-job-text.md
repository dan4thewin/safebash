title: "Bug: an in-process `$(f)` keeps a background job's text only if the job writes it before `f` returns"
status: done
outcome: pushed
priority: P2
kind: bug
component: [sash-rt, sash]
rc: blocker
depends: []
gates:
  - "a background job that can still write to an in-process capture's fd 1, in any function the capture reaches through its producer or its operands' value calls, gets a located SB5119 at the job naming the capture's position and the shortest call chain, whether or not anything waits, in native, C and `--emit-ir`, with and without taint (DG 2027-01-01, DD139 rule 8; cap.110-112, and cap.92 now refused)"
  - "a job redirected away from the capture, a job in an integer function no capture reaches, and `$(exec f)`'s call and operands still compile and run, and `$(exec f)` collects what its child's job writes late (cap.113, cap.114, cap.92)"
  - "a redirected job does not delay `$(f)`, and the parent's `wait` reaps a job `$(f)` started (cap.99, cap.113)"

## What

An in-process `$(f)` captures into a memfd and reads it when `f` returns
(GUIDE, capture transport). A `&` disqualifies the buffer, so a job `f`
starts shares that memfd as its fd 1 (journal 725, cap.92). What the job
writes before `f` returns is captured. What it writes afterwards is lost:
the capture has read the memfd and closed its copy, and the job writes
into a memfd nobody reads. The text therefore depends on scheduling.
`$(exec f)` collects it, because its pipe stays open until the job closes
it (DD#139, "Jobs"), as bash does.

Probes, 2027-01-01, on 2a71708c plus the SB5118 working tree; native and
C agree wherever both were run:

| program (`f` captured as `$(f)`) | `$(f)` | `$(exec f)` |
|---|---|---|
| j1 `fn f { /bin/echo hi & }` | `[]` 20/20, C 10/10 | `[hi]` 20/20, C 10/10 |
| j5 `fn e { echo hi }`, `fn f { e & }` | `[]` 20/20, C 10/10 | |
| j4 j1 plus `/bin/sleep 0.3` after the job | `[hi]` 20/20, C 10/10 | |
| j8 `/bin/echo one &` then `/bin/echo two` | three texts in 20 runs: `one two` 9, `two one` 8, `two` 3 | |
| j9 `fn h { /bin/echo x & }`, `fn f { /bin/true \| h }` | `[]` 20/20 | `[x]` 20/20 |

j7: after `str x=$(f)` with `fn f { /bin/true & }`, the parent's
`int p=$(( wait ))` reaps the job (`p` is its pid), and a second wait
gives -1. A job `$(f)` starts is the parent's, unlike one `$(exec f)`'s
child starts (cap.99).

By memfd semantics, and not measured: a long-running job keeps appending
to the orphaned memfd, which holds its text in memory until the job exits.

[bug-job-redirect-holds-displaced-descriptor](bug-job-redirect-holds-displaced-descriptor.md)
notes under "Not this defect" that a job never delays `$(f)`. That is the
same transport; it does not mention the lost text.

## The fork (FLAG for DG)

1. **Collect every job's text, as bash and `$(exec f)` do.** The text
   ends when every holder of the capture's descriptor has closed it. A
   memfd has no such end, so a capture that reaches `&` needs another
   transport, for example a pipe drained by a forked reader into the
   memfd, with the capture waiting for the reader's EOF. A wait on the
   parent's own jobs would not do: j9's job belongs to a stage's child.
   A job that holds the capture and never exits hangs it, as in bash. The
   language does not change; the runtime and both backends do.
2. **Refuse an unredirected job where an in-process capture reaches.**
   This is SB5118's structural framing: a `cmd &` or `g &` with no
   redirect of fd 1, in a function or stage an in-process capture
   reaches, is refused, advising a redirect or `$(exec f)`. It also
   refuses cap.92's waited shape (`f &` then `- wait`), which works
   today, and bash programs that rely on the capture's wait.
3. **Refuse every job where an in-process capture reaches.** This is the
   simplest rule. It also refuses the redirected daemon idiom
   `pid=$(start)`, where `start` runs `server >log 2>&1 &` and
   `echo $!`, which today hands the parent a job it can wait for.

The AI recommends 1: the language is unchanged, and `$(f)` and
`$(exec f)` then agree about text.

## Placement

`blocker`, under journal 748's criterion that a silently wrong result on a
plausible program is one. A Bash user's `fn par { t1 & t2 }` with
`x=$(par)` relies on the capture's wait. This placement is the AI's.

## Done, 2027-01-01 (journal 756)

DG chose option 2 on 2027-01-01 ("2"). SB5119 shares SB5118's search in
`sash/src/validate/exec_reach.rs`, so reach is structural: a middle stage,
a job, a redirected call or a branch that never runs cannot hide a job.
Whether a job can still write to the capture is judged by SB4075's walker
from the capture's fd 1. DD139's job ruling records the AI's readings for
veto. j1, j4, j5, j7, j8 and j9 are each refused with one SB5119. The
runtime is unchanged.

The first gate originally also covered a job that reaches the capture
through another descriptor: `cmd >&2 &` under `$(f 2>&1)`, an `exec 3>&1`
alias, or `>/dev/stdout`. SB5119 cannot see those, and their text is still
lost.
[bug-sb5119-misses-aliased-capture-descriptors](bug-sb5119-misses-aliased-capture-descriptors.md)
~~owns them, with a fork for DG~~ took them to DG, so the gates above are
narrowed to what landed. Probing them found that reopening `/dev/stdout`
truncates the capture even without a job:
[bug-dev-stdout-truncates-capture](bug-dev-stdout-truncates-capture.md).
DG then ruled descriptor duplicates and special devices out of scope, and
both were closed as `wontfix` (2027-01-01).

The original third gate also named `$!`, which cannot name a job `$(f)`
started: SB5094 makes it readable only right after the statement that
starts the job. `wait` reaps the job (cap.99).
