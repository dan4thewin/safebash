title: "A redirect is taken as meant"
date: 2026-12-16

# A redirect is taken as meant

On 2026-12-16 DG set out the principle that
[journal 721](721-every-stage-reads-its-pipe.md)'s rule was to serve. That
rule was committed as `7adbbd61` but not yet pushed. He wrote:

> I want to avoid treating /dev/stdin as special - we mustn't treat the
> script author as hostile, rather we want to protect against accidents and
> mistakes; if they type /dev/stdin, we should take that as intentional

As I read the rule against that principle, SB4078 refused too much. It
refused every redirect of fd 0 anywhere a pipe-fed stage reaches, even
beside a direct read of the pipe, on the evasion argument the principle sets
aside. I put two options to him, R1 and R2, which
[DD#122's 2026-12-16 addendum](../decisions/DD122-pipe-binds-to-the-reader.md)
records. He answered:

> yes to R2 and push after; 2> seems pointless on readline; moving a la
> 3<&0 is not something I would encourage, but I wouldn't write a lot of
> code to prevent it either; I will redirect to the demo outline when I'm
> ready.

The addendum states the rules, the two layers, the accepted double
judgment, my reading of the questions about other descriptors, both
ordering bugs, the messages and the choices I made for his veto. This
journal records how I implemented R2 and what I measured. The demo outline
is DG's to raise, and I left it alone. Journal 721 attributes SB4078's
breadth to DG, which as I read the record it should not; the correction is
under Corrections and lapses.

The rulings applied:
- DD#122 rule 8, narrowed by R2. SB4078 keeps a redirect of fd 0 attached
  to a stage after the first and, where fd 0 is the pipe, a bare `exec`'s
  redirect of fd 0 or a `close 0`. Every other redirect of fd 0 reads what
  it names, and a read beneath one does not read the pipe.
- DD#127's new-source rule, unchanged: an input open is a new source, in
  the taint walk and in the census alike.
- DD#86's order for a redirected command (DG, 2026-11-07): its arguments,
  then each target beneath the redirects before it, then the command
  beneath them all.
- The R2 proposal read the principle as closing
  [bug-stdin-alias-slurp-evades-output-ownership](../tasks/bug-stdin-alias-slurp-evades-output-ownership.md)
  with its option 4, which accepts the double judgment, and DG accepted the
  proposal.
  [bug-stdin-alias-read-evades-output-ownership](../tasks/bug-stdin-alias-read-evades-output-ownership.md)
  re-closes as not a bug.

## Rule 8, narrowed

The census in `output_taint.rs` gives each statement a `Feed`: the producers
its stdin carries (`stdin`), the pipe a final reader loop binds (`pipe`),
and, since journal 721, what fd 0 is (`fd0`). R2 changes only what a
redirect of fd 0 does to `fd0`, which takes one of four values:
- `Stage(site)`: the pipe into the forked stage at `site`, which must be
  read.
- `Own`: a function body's own stdin, which each caller supplies.
- `Redirected { at, over }`, new: what the redirect of fd 0 at `at` names,
  read in place of the pipe into the stage `over`, or of the body's own
  stdin when `over` is `None`.
- `Other`: nothing a stage must read.

`Feed::beneath` applies a list of redirects. A redirect of fd 0 that moves
it turns `Stage` into `Redirected` with `over` set, and `Own` into
`Redirected` without. Beneath a further one, `over` stays and `at` moves to
the innermost. `<&0` and `0>&0` move nothing (`keeps_fd0`, which is total
over `RedirectOp`). Under the strict rule, every redirect of fd 0 there was a
displacement instead.

Three methods act on `fd0`:
- `read`: under `Stage` a read of fd 0 reads the pipe, and under `Own` it
  marks the function as reading its stdin. Under `Redirected` it goes to
  `read_instead`, which reads nothing and keeps the redirect's site for
  SB4079's message.
- `displace`, for a bare `exec`'s redirect of fd 0 or a `close 0`: under
  `Stage` it is SB4078, and under `Own` it is kept against the function and
  judged at each call. Under `Redirected` it displaces only what the
  redirect named, which the redirect's restore puts back (pread.65,
  pread.74).
- `call` replays a callee's summary in the caller's feed: its reads, its
  displacements, and, through `call_redirected`, the reads it makes beneath
  its own redirects.

`pipe_fed` records each stage after the first and refuses a redirect of
fd 0 on the stage itself (SB4078). `pipe_faults` reports each displacement,
then SB4079 once for each recorded stage that reads no pipe, unless SB4078
already refused it. Its message lists the redirects beneath which the stage
reads, each with the calls that reach it when there are two or more. What
counts as reading (`reads_stdin`) is unchanged: an external, a non-literal
name, `exec PROG`, and `read`, `readline` or `mapfile` unless a final
reader loop's pipe binds it or it is a value split.

## Evaluation order

Implementing R2, I found that the census did not follow DD#86's order.
`walk_redirected` walked a statement's targets beneath none of its
redirects, and its arguments beneath all of them. The addendum gives the two
wrong verdicts this caused on main. It now walks the arguments with the
feed it is given, each target beneath the redirects before it, and the
command beneath them all. A pipeline stage's arguments are the exception
(`Evaluation::Stage`, under Findings).

Each census probe is the program of the spec it names. They ran natively
on three builds: old (`0cbd0dfd`, before rule 8), base (`8d28339a`, the
strict rule) and the final binary. The sources and results are in
`order723` in the session folder.

| Spec | old | base | now |
|---|---|---|---|
| pread.66 | `got=hello` | SB4078 3:31 | `got=hello` |
| pread.67 | `got=b`, then `a`: a false accept | SB4078 3:65 | SB5100 ×2 |
| pread.68 | `file` | SB4078 ×2 | `file` |
| pread.69 | no output | SB4078 ×2 | SB4079, through 4:19 and 4:67 |
| pread.75 | SB5100 ×2, false | SB5100 ×2 | `hello` |
| pread.70 | `got=file` | SB4078 | SB4079, through 3:31 |
| pread.71 | `got=file`, then `hello` | SB4078 | SB5100 ×2, an over-refusal |

Base drew SB5100 for pread.75, not SB4078, because the pipe faults wait
for the transform and SB5100 does not.

pread.69's empty output on old is the order working, not a fault. Its
target's capture `$(g)` runs beneath `< pread-in`, as DD#86 has it, and
native already ran it there. `g` reads the file's first line through the
same open file that `/bin/cat` then has as fd 0, so `cat` copies only what
`g` left. With a second line in `pread-in`, old prints `second`, and
`tcap-out` holds `second`. The control is `order723/o69d-offset.txt`; its
program is pread.69's with a direct read added, and on the final binary it
prints `second` and `hello`.

## The taint walk

After the R2 gate, while checking facts for this journal, I found that the
taint walk in `validate.rs` had the same bug in another shape. It gave every
target of a redirected command the stdin the command was given, whatever
redirects came before it. A capture or value call in a target after
`< FILE` then relayed its callee's reads of stdin as reads of the pipe's
producer. On `0cbd0dfd` the census made the same mistake, so the two walks
agreed, and both were wrong. Once the census followed the order, they
disagreed: on the R2 gate's binary, pread.77 is a false SB5100.

The fix:
- `beneath(cx, redirects, input)` mirrors `Feed::beneath`'s stdin. An
  explicit input open gives a fresh stdin, other redirects keep it, and
  neither keeps the pipe reader.
- `taint_redirect_inputs` discharges the statement's consumed names. It
  then walks each target beneath the redirects before it, in
  `taint_target_inputs`: the target's captures, and then its arithmetic
  value calls at the statement's span. It then checks the targets' reads
  through `check_expr_taint`, and records an abort if the statement can
  recover.
- `Targets { stmt, redirects }` carries the statement and its redirects
  into that walk.

Three approximations are listed for DG's veto: a target's captures are
walked before its value calls, every target's read check runs after all of
them, and a value call's SB5100 is reported at the statement's span.

The taint probes are in `sb723/tp` in the session folder. In each, line 1
is `fn raw { /bin/echo hello }`, and line 2 names `tcap-out`, through the
map `p` keyed by `file` or, for p8-p10, the array `t`. `g` or `i` reads and
attests its stdin, `raw | f` runs on line 5, and the shared captures `z`
and `y`, where present, are at 6:7 and 8:7. The column "R2" is the R2
gate's binary.

| Probe | `f`'s body | old | base | now |
|---|---|---|---|---|
| p1 | `/bin/cat; /bin/cat < pread-in > "${p[$(g)]:?m}"`, with `z` | SB5100 | SB5100 | compiles |
| p2 | the same with `<` last, with `z` | SB5100 4:36 | same | same, correctly |
| p3 | p1 without `z` | compiles | SB4078 | compiles |
| p4 | pread.78: a direct read and attest, then p1's `cat`, with `z` | SB5100 ×2, at 4:20 and 4:71 | same | one, at 4:20 |
| p5 | pread.77: p1 with `z` and `y` | SB5100 4:47 | same | compiles |
| p6 | pread.80: p2 with `z` and `y` | SB5100 4:36 | same | same, correctly |
| p7 | a capture with its own `< pread-in` | SB5020 | SB5020 | SB5020 |
| p8 | pread.79: a value call in a target after `<` | SB5100 4:18 | same | compiles; `hello` |
| p9 | a value call in a target before `<`, no first `cat` | SB5100 4:8 | same | same, correctly |
| p10 | pread.81's shape | SB5100 4:18 | same | same, correctly |
| p11 | pread.82: p5 on an inner pipeline's first stage | — | R2: SB5100 4:47 | compiles |

p4's second SB5100 on old and base was the relay; its acquisitions fell
from three sites (3:8, 4:8, 6:7) to two (4:8, 6:7). p7 is SB5020 on all
three builds, so it says nothing about rule 8. p8's `tcap-out` is empty for
pread.69's reason: `i` reads `file` first.

## Specs

pipe_functions.sh gains 36 specs and loses 13: plan 228 − 13 + 36 = 251.
taint.sh restores outown.25 and retires outown.70, so its plan stays 596.

Successors of retired specs (pread.47-60):
- SB4079 for a stage that reads only through a redirect: `/dev/stdin`
  (.47), `/dev/fd/0` (.48), a capture's command (.49), two functions with
  one redirected read each (.50), the chain (.52), each stage its own
  (.53), a copy on fd 3 read back through `0<&3` (.54), an arithmetic value
  call (.55), an inner pipeline's first stage (.56), an inner reader loop's
  body (.57), and a capture under `--no-taint` (.59).
- Positives: `<&0` (.51), a redirected read beside a direct one (.58), and
  an external beside a file capture (.60).

New (pread.61-82):
- .61, a call beneath a redirect, and .62, every redirect listed in the
  message, are SB4079.
- Positives: a helper reading a file (.63); `/dev/stdin` beside a direct
  read (.64); a bare `exec` beneath a call's redirect (.65); `exec 0<&0`
  (.73); and a slurp of `/dev/stdin` beside a direct read (.76).
- .72, `exec 0< /dev/stdin`, is SB4078 with the exec wording. .74, a
  callee's `exec` beneath the stage's redirect, is one SB4078, and asserts
  only the message's prefix.
- The census order: pread.66-69 and pread.75. The stage arguments:
  pread.70 and pread.71.
- The taint walk: pread.77-82.

## Retired and rewritten

Retired: pread.1-7 and pread.10-15, which pinned the strict reading, and
outown.70, which pinned SB4078's flow-insensitivity. Successors 1→47, 2→48,
3→49, 4→50, 5→51, 6→52, 7→53, 10→54, 11→55, 12→56 and 14→59 run
byte-identical programs. pread.13 became .57 and .58, and pread.15 became
.60, because an external in each counted as reading the pipe.

Rewritten: pread.9, .16 and .17 assert the new messages. pread.8 is
unchanged. outown.25 is restored under its old id, asserting
`[[ $rc = 0 && $out = $'file\nhello' && -z $err && -z $rerr ]]`.
commands.sh and errors.sh change comments only, which now cite pread.16
and pread.17.

## Negative control

On base, with 245 pipe_functions specs (before pread.77-82), 31 are red in
both backends: pread.47-73, pread.75, pread.9, pread.16 and pread.17. In
taint.sh, outown.25 is red in both. pread.74 and pread.76 are green on base
by design: base's SB4078 satisfies .74's prefix and count, and the strict
rule never refused a slurp.

pread.77-82 ran on the R2 gate's binary, which has the census fix without
the taint fix. pread.77, .78, .79 and .82 are red there in both backends.
pread.80 and .81 are green, and stub B pins them below.

## Reversion controls

The R2 stubs ran natively against the pre-stub binary `564c65e9`, before I
extracted `call_redirected` and before pread.75 and .76 existed, so with
243 pipe_functions specs. I reran s3 with 244, to include pread.75. Under
each stub, taint.sh, errors.sh and commands.sh stayed green.

| Stub | Binary | What it breaks | Red |
|---|---|---|---|
| s1 | `2482f5fd` | a read beneath a redirect counts | .47-50, .52-57, .59, .61, .62, .69, .70 (15) |
| s2 | `953e0f09` | arguments and targets beneath all the redirects | .66, .67, .68, .71 |
| s3 | `ae9d3b73` | targets beneath none | .69, and .75 in the rerun |
| s4 | `86655b00` | a displacement beneath a redirect counts | .65, .74 |
| s5 | `f2f6263d` | `keeps_fd0` is false | .51, .73 |
| s6 | `f43a4e1e` | a stage's arguments in the statement order | .70 |

The taint stubs ran natively; regex.sh and taint.sh stayed green.

| Stub | Binary | What it breaks | Red |
|---|---|---|---|
| A | `53d1f065` | every target beneath none of the redirects | .77-79, and .82 |
| B | `36b4b83a` | every target beneath all of them | .80, .81 |
| C | `c1fd7673` | a target's value calls not walked | .81 |

## Complexity

The means are 3.4948 cyclomatic and 1.4073 cognitive, so the gate's bars
are 10.48 and 4.22. `call` reached 6/6 with R2, over the cognitive bar, so I
extracted `call_redirected`. In output_taint.rs, `walk_run` is 7/1,
`walk_redirected` 6/3, `pipe_faults` 6/2, `Feed::beneath` 4/3, `call` 4/3
and `call_redirected` 3/3. In validate.rs, `taint_redirected_call` is 5/3,
`taint_redirected_command` 4/3, `taint_redirect_inputs` 4/2, `beneath` 2/2,
`taint_redirected` 2/1 and `taint_target_inputs` 1/0.

## Probes

The P probes ran natively on old, base and the final binary, with `raw`
printing `a` and `b` and `config` holding `file` (`sb723/P-results.txt`):

| Probe | Program | old | base | now |
|---|---|---|---|---|
| P1 | `consume` reads only `< /dev/stdin` | `a` | SB4078 2:27 | SB4079 3:7, through 2:27 |
| P2 | a direct read, then one `< /dev/stdin` | `a b` | SB4078 2:52 | `a b` |
| P3 | a direct read, then one `< config` | `a file` | SB4078 2:52 | `a file` |
| P4 | `consume` reads only `< config` | `file`, rc 141 | SB4078 2:27 | SB4079 3:7 |
| P5 | `exec 0< config; readline c` | `file`, rc 141 | SB4078 2:22 | SB4078 2:22, exec wording |
| H1 | `consume` reads directly and calls `load`, which reads `< config` | `cfg=file` twice, `a` | SB4078 2:24 | as old |
| L1 | `raw \| while readline l < /dev/stdin { … }` | SB4073 3:7 | SB4077 3:13 | SB4077 3:13 |
| S9 | `consume`'s only read is `$(</dev/stdin)` | `a`, `b` | SB4079 3:7 | SB4079 3:7 |

P4 and P5 show the accident rule 8 exists for: on old, nothing read the
pipe, and `raw` died of SIGPIPE. H1 was the helper the strict rule refused.
S9 draws the message for a stage that never reads, since a slurp is not a
redirect; as R2 has it, the slurp reads the path it names.

I also reran the probes recorded in the tasks this work closes or touches
(`tasks723`). Base and the final binary agree in full diagnostic text on
every one. Old differs only at n4, n5 and S9, the stages rule 8 refuses
because nothing reads their pipe. I reran the Q1-Q3 measurements in
`q0fd723` on the final binary (`results-c257.txt`). Apart from a temporary
path they match the R2 gate binary's, and ex2 and pread.54 are SB4079.

## Trace check

I harvested the four changed spec files natively under a recording
wrapper, on base and on the R2 build (`harvest4.sh`, in `trace-723` in the
session folder). Base gave 1,744 sources, 772 of which compile; R2 gave
1,759 and 782. Ten compiling programs left and came back under new
temporary paths, so the net change is ten new positives.

sash-trace then ran three mini corpora, 14 programs in all:
- pread.73, .51, .68, .65, .60 (which needs `--no-taint`), .58, .64, .66,
  .63 and outown.25;
- pread.76 and .75;
- pread.79, .77 and .82.

All 14 export, and roundtrip, compile and execute report ok. The final
binary re-exports all 14 byte-identically. The two known exceptions,
`97fd76888baf65e2` and `594bd3dca561d39e`, still compile.

Ten of the 14 need a fixture their spec writes: `pread-in` for .58, .63,
.65, .66, .68, .75, .77, .79 and .82, and `input-own` for outown.25.
Execute runs without it, so each exits 1 with "No such file or directory"
in every variant, and its ok compares failure paths. The NB lines, without
and then with the fixture: .58 3/3, .63 1/4, .65 2/3, .66 3/3, .68 3/3, .75
2/3, .77, .79 and .82 2/7 each, outown.25 2/4.

## Findings

**A read that never runs.** `fn f { int n=0; if (( n > 0 )) { /bin/cat } }`
as `raw | f` compiles on all three builds, though nothing reads the pipe.
On the final binary it exited 141 in 997 of 1,000 native runs, with `raw`
reported as failing, and 0 in the other 3, with no output either way
(`sb723/fi2-rerun`). It is the SIGPIPE that `/usr/bin/yes | g` died of
before SB4079 refused it (DD#122), made a race by a producer that writes
only once: it depends on whether `raw`'s write lands before `f` exits. I
did not run it in C. As I read rule 8, a read anywhere in a stage counts,
whether or not it runs, since the rule is flow-insensitive, and this is
that rule's consequence. I list it for DG's veto, and
[q-pipe-stage-never-writes-or-reads](../tasks/q-pipe-stage-never-writes-or-reads.md)
records it beside the right half's reading.

**A stage's arguments, both ways.** Native still runs a stage's argument
captures beneath the stage's redirects, and DD#86's ruling puts them first
([q-stage-capture-redirect-order](../tasks/q-stage-capture-redirect-order.md)).
Until that lands, `Evaluation::Stage` takes each effect from the order that
refuses more. Beneath the redirects, a read reads no pipe, so pread.70 is
SB4079. Before them, the stage's stdin reaches the capture, so pread.71 is
SB5100. Native reads the file in pread.71, so that SB5100 over-refuses.
Only first stages are affected, in pipe-fed code. The task gains a gate:
switch `Evaluation::Stage` to the statement order, re-pin pread.70's
flipped verdict at a fresh id, and keep pread.71's assertion.

**Execute compared failure paths.** I first reported the mini corpora's
execute ok counts as evidence, though ten of the programs had run without
their fixture. I filed
[sash-trace-execute-runs-without-spec-fixtures](../tasks/sash-trace-execute-runs-without-spec-fixtures.md)
(P3, tooling), with a census gate, four options for DG and the ten
programs above.

**The order is implemented twice.** The census's `walk_redirected` and the
taint walk's `taint_redirect_inputs` each implement DD#86's order. They
share only `redirect_reads_new_input`, through `Feed::beneath`,
`shape_paths` and validate's `beneath`. The census fix reached one walk,
and the taint walk kept the bug until I fixed it there too, the pattern
journals 441 and 456 name. pread.66-69, pread.75 and pread.77-82 pin the
two walks' agreement. I extracted no shared helper, and recorded the pair in
[sweep-private-duplicates-of-shared-walkers](../tasks/sweep-private-duplicates-of-shared-walkers.md).

## DDs, docs and tasks

- DD#122: rule 8, the stage-arguments paragraph, the struck 2026-12-15
  text, and the 2026-12-16 addendum.
- DD#127: the new-source paragraph now says a target is walked beneath the
  redirects before it, and that an open is taken as meant. The census
  bullet strikes the slurp residual, and says the census follows DD#86's
  order.
- docs/GUIDE.md and docs/SPEC-outline.md state R2's rule 8.
- The doc comments on SB4077 in parser.rs and on `redirected_pipe_reader`
  in ir.rs.
- Tasks:
  - bug-stdin-alias-read-evades-output-ownership re-closes `not-a-bug`.
  - bug-stdin-alias-slurp-evades-output-ownership closes `decided`, with
    option 4.
  - [q-non-fd0-redirects-in-pipe-fed-code](../tasks/q-non-fd0-redirects-in-pipe-fed-code.md)
    records my reading of Q1-Q3 and gates only Q4.
  - [q-pipe-stage-never-writes-or-reads](../tasks/q-pipe-stage-never-writes-or-reads.md)
    gains a note, with fi2; journal 721's reading of its right half still
    awaits DG's veto.
  - q-stage-capture-redirect-order gains the gate and a note.
  - The execute-fixture task is new, and the shared-walkers task gains a
    section.
- status.md.

## Decisions made without asking

Each is reported for DG's veto.

Design:
- A bare `exec 0<` beneath a call's or a stage's redirect is not SB4078.
- SB4079 reports once per stage.
- A stage's argument reads are taken both ways.
- The messages.
- The taint fix's design and its three approximations.
- A read that never runs counts (fi2).
- My reading of Q1-Q3.

Specs:
- Adding pread.82, after the gate that included pread.77-81.
- pread.74 asserts only the message's prefix.
- Restoring outown.25 under its old id.

Scope:
- Filing the execute-fixture task rather than fixing the harness.
- SPEC-outline's wording.
- Recording the twice-implemented order instead of extracting a helper.

DG already accepted `<&0` as a read and the slurp's option 4, in the R2
proposal.

## Corrections and lapses

Measurement:
- My notes first misdescribed the census's old order, and labelled stub s2
  as restoring it. s2 walks the arguments and targets beneath all the
  redirects; the old census walked the targets beneath none.
- `call` reached 6/6 only with R2, so I extracted `call_redirected` after
  the stubs had run.
- I found the taint walk's bug after the R2 gate, and the stage shape stayed
  unpinned until pread.82.
- The stub runner restored the sources without rebuilding. The harvest
  that followed did not run a stub binary: its TAP output was all green,
  which no stub gives, since every stub reddens a pipe_functions spec.
- I recorded o69d as pread.75's program. It adds pread.69's
  `cat tcap-out`. I then ran pread.75's exact program on all three builds
  (`order723/o75-exact.txt`): SB5100 ×2 on old and base, and `hello` on
  the final binary.
- I called fi2 a race before measuring it, then withdrew that when 60 runs
  all exited 141; 50 of them left records. A thousand runs on the final
  binary exited 0 three times, so it is a race, at a rate 60 runs could
  easily miss.

Facts stated wrongly:
- DD#122's draft misdescribed pread.75's output on old.
- I wrote that the strict rule refused both of the addendum's programs as
  SB4078; pread.75's drew SB5100.
- I reported execute ok counts as evidence when the programs had compared
  failure paths.
- I counted nine of the 14 programs as fixture-dependent; it is ten.
- An awk mapping gave `80799da0` as pread.62. It is pread.64.

Text:
- I reworded q-non-fd0's Q2 rather than striking it, and restored it.
- pread.82's first comment read as if the stage read the pipe.
- Three task notes cited bare session paths.
- Two session scripts' docstrings misdescribed their fixture.
- SPEC-outline's lines 397-398 kept the strict rule until after gate 3.

Attribution:
- Journal 721 (lines 29 and 579) gives SB4078's breadth to DG, and
  status.md repeated it. As I read the record, that is wrong. On
  2026-12-15 I set out two rules as my reading of DG's ruling. B, "nothing
  may displace the pipe", already refused every redirect of fd 0 in a
  pipe-fed context, flow-insensitively; C was "something must read the
  pipe". My one question, B′, asked whether a reader loop running in the
  parent should be covered, and if so for every redirect or only fd 0's.
  DG's "use the strict interpretation" answered B′, and became SB4077's
  all-descriptor reach. How far SB4078 reached was my reading, as the R2
  proposal told him. I have corrected status.md and left 721 as written.
- DG's are the principle, R2, and the remarks the addendum reads as
  answering Q1-Q3. R1 and R2 as options, the census and taint designs, both
  order fixes and the readings listed above are mine.

## Evidence

Every gate ran `mk -p 1 gate` and passed. Their rows all record `8d28339a`,
because nothing was committed. 722's gate preceded them: rows
8,369,568-8,384,117, 14,550 checks.

| Gate | Predictions | Rowids | Checks (native/C) | Passing | Sweep | Binary |
|---|---|---|---|---|---|---|
| R2 | `NEW=60 FLIPS=0 RETIRED=28` | 8,384,118-8,398,701 | 14,584 (7,447/7,137) | 14,562 | 410 s | `58eddb56` |
| 2 | `NEW=10` | 8,398,702-8,413,295 | 14,594 (7,452/7,142) | 14,572 | 406 s | `c257e7d6` |
| 3 | `NEW=2` | 8,413,296-8,427,891 | 14,596 (7,453/7,143) | 14,574 | 407 s | `c257e7d6` |

In each gate:
- the static checks passed;
- 22 C checks were skipped;
- there were no failures, flips, plan disagreements or ghosts;
- the first-ever ids and the retirements were exactly those predicted;
- the comparison controls passed, and the historical cross-check counts
  230;
- `mk -p 1 test` passed: units 317/27/34, regex 152/152, 5 sash-getopt
  checks, and the spec-gate and QEMU bridge controls.

The final binary is `target/release/sash`, sha256 `c257e7d6b014c058…`,
built at 19:50 after the last source edit (validate.rs, 19:49). The R2 gate
ran `58eddb56`, which lacks the taint fix. pread.82 was added at 19:59,
and gate 3 swept it. Only notes and SPEC-outline changed after gate 3, and
`mk -p 1 gate-static` passed on the result. The builds compared: old
`5ad381ef` (`0cbd0dfd`), base `7d6eee7a` (`8d28339a`), pre-stub `564c65e9`,
and the stub binaries in the tables above.

The pre-commit hook, run on the staged tree before the commit, was green:
`cargo fmt --check`, `cargo clippy --tests -D warnings`, the totality gate
and the complexity gate.

## Not exercised

The opt-in QEMU gate did not run, and no coverage run was made. sash-trace
ran only the mini corpora, not a full campaign or its `controls` target.
The reversion stubs ran only natively. pread.76 was added after the R2
stubs ran, and it stays green on base, under taint stubs A-C and on the
final binary, so nothing here shows that it can fail. sash-rt,
sash-convert, sash-expand and sash-getopt are unchanged.

## Next

- q-non-fd0-redirects-in-pipe-fed-code's Q4, SB4077's advice for a lockstep
  read.
- q-stage-capture-redirect-order, which would end pread.71's over-refusal.
- q-pipe-stage-never-writes-or-reads: its left half, and DG's veto on
  journal 721's reading of its right half.
- The execute-fixture task.
- Journal 721's chain:
  [uniform caught attest](../tasks/uniform-caught-attest-prompt-exit.md),
  the [DD24 use-site audit](../tasks/audit-dd24-use-site-list.md), the
  [`- wait` P2](../tasks/bug-suppressed-wait-condition-reads-stale-test.md),
  and the [SB5073](../tasks/bug-sb5073-misdescribes-position.md) and
  [slice](../tasks/bug-suppressed-slice-condition-reports-twice.md) P3s.
