title: "Bug: an in-process `$(f)` keeps a background job's text only if the job writes it before `f` returns"
status: open
priority: P2
kind: bug
component: [sash-rt, sash]
rc: blocker
depends: []
gates:
  - "`$(f)`'s text no longer depends on scheduling when `f`, or a stage or function it reaches, starts a job whose fd 1 is the capture: it is collected in every run, or the program is refused, as DG rules (see the fork)"
  - "the probes below give one answer each, in native and C, and `$(f)` agrees with `$(exec f)` wherever both compile"
  - "a job whose fd 1 is redirected away does not delay `$(f)`, and the parent's `wait` and `$!` still find a job `$(f)` started (j7)"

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
