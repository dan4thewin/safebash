title: "Every stage reads its pipe"
date: 2026-12-15

# Every stage reads its pipe

On 2026-12-15 DG asked me to "describe the /dev/stdin issue". It is
[bug-stdin-alias-read-evades-output-ownership](../tasks/bug-stdin-alias-read-evades-output-ownership.md),
the regression that [journal 718](718-counting-where-output-lands.md)'s
site-based SB5100 opened. [Journal 720](720-one-peel-three-views.md)'s
Next listed it as due. The program is pread.1's: `fn consume { readline l <
/dev/stdin; attest l …; echo "$l" }`, run as `raw | consume` beside a
`str z=$(raw)` with its own attest. DD#127 counts the redirect as a new read
source, so the census did not count the read as one of `raw`'s acquisition
sites. `raw`'s output was therefore judged by two attests, and SB5100 did
not see it. The compiler before journal 718 refused this program with
SB5100 at 5:1, but only as a side effect of counting calls, as the task
records. The task offered four repairs: count every input open
conservatively, resolve the literal aliases, refuse them, or document the
gap. DG chose none of them.

DG ruled:

> so /dev/stdin is not guaranteed to be that device at runtime (consider
> broken/adversarial enviroment). if we ascribe no special significance to
> the source of the redirect in consume, then nothing proves that raw is
> being read. I think we should require that the pipe is read; any redirect
> that displaces the pipe read seems like it's an error

Asked how strictly to read "displaces", he answered:

> use the strict interpretation, file a backlog task to explore non-fd-0
> redirects as pertains to this

The rulings applied:
- DD#122: a pipe binds to its reader, not to fd 0.
- DD#127's new-source rule, unchanged. A redirect still opens a new source,
  in the taint walk and in the census alike. The fix refuses the
  displacement instead, so the two passes still agree about every read.
- [q-pipe-stage-never-writes-or-reads](../tasks/q-pipe-stage-never-writes-or-reads.md)
  records DG's 2026-10-28 "lean (a)", which was not a ruling. I read "require
  that the pipe is read" as settling that task's right half, a stage that
  never reads at all (SB4079). That reading is mine and is listed below for
  his veto.

## Three rules

DD#122 rules 5 and 8 hold the ruling, and three diagnostics enforce it.

**SB4078, a displaced pipe.** Wherever fd 0 is the pipe into a forked stage
after the first, an fd-0 redirect or a `close 0` is refused, whatever the
redirect opens or duplicates. This applies in the stage itself, in every
function it reaches (to any depth, DD#58 arithmetic value calls included),
and in its captures and background jobs, which inherit fd 0. The message
names whose stdin is displaced and every stage that reaches the
displacement. When the displacement is more than one call deep, it also
gives the chain. pread.1:

```text
:2:27: error [SB4078] this redirect takes the place of `consume`'s stdin, which is the pipe into the pipeline stage at 3:7 — every pipeline stage after the first must read its pipe (DD#122), and nothing proves that a redirect reads the pipe, even one from `/dev/stdin`; drop the redirect, or read the file outside the pipeline
```

`close 0` is refused because the next descriptor opened would take the
pipe's place (pread.8):

```text
:2:8: error [SB4078] this `close 0` closes `f`'s stdin, which is the pipe into the pipeline stage at 3:7 — every pipeline stage after the first must read its pipe (DD#122), and the next descriptor opened would take the pipe's place; drop the `close 0`
```

**SB4079, an unread pipe.** This is a forked stage after the first in which
nothing reads fd 0. pread.18, `raw | echo hi`:

```text
:2:7: error [SB4079] `echo` never reads its stdin, so nothing reads the pipe into it — every pipeline stage after the first must read its pipe (DD#122); run `echo` as a statement of its own
```

What counts as reading (`reads_stdin` in `output_taint.rs`):
- an external, which inherits fd 0, whatever it then does;
- a command whose name is not a literal;
- `exec` with a program;
- `read` or `readline`, unless a nested pipe binds it or it is a value split;
- a call to a function that reads its own stdin;
- any of these inside a capture or a background job, since both inherit
  fd 0.

`echo`, `write`, `:` and the other intrinsics do not count.

**SB4077, a redirected loop reader.** A redirect on a reader that a
final-stage loop binds to the pipe is refused, whatever the descriptor.
This is DG's strict interpretation. pread.38:

```text
:2:3: error [SB4077] `readline` can't take a redirect in a `while` that is a pipeline's last stage — a reader there reads the pipe (DD#122), and a redirect would put something else in the pipe's place; drop the redirect, or read the file before the pipeline
```

Apart from SB4077's readers, nothing constrains a redirect of another
descriptor. Copying fd 0 elsewhere (`exec 3<&0`) displaces nothing
(pread.30). Reading the copy back through `0<&3` is a displacement, even
though it reads the pipe (pread.10). DG asked for those boundaries to be
explored, in
[q-non-fd0-redirects-in-pipe-fed-code](../tasks/q-non-fd0-redirects-in-pipe-fed-code.md).

## Measured before the change

Before implementing anything, I prototyped the three rules as a scan of
`--emit-ir` JSON (`files/stdin/scan.py` in the session folder). I ran it
over sash-trace's harvested corpus: the 3,534 exported programs and 95 of
the 135 that need options, exported with `--no-taint`. That is 3,629
programs. The other 40 went unscanned; like every harvested program, they
come from specs, so the gate's sweep ran them.

| Prototype rule | Programs | Specs, matched by program text at base |
|---|---|---|
| fd-0 redirect (SB4078) | 5 | errors.sh rdr.49, commands.sh 14.33, taint.sh outown.25, p518.9, p518.10 |
| redirected loop reader (SB4077) | 2 | pipeown.37, pipeown.46 |
| unread stage (SB4079), beyond the fd-0 programs | 2 | errors.sh 21.2, 21.3 |
| fd-0 redirect, among the `--no-taint` exports | 2 | stgarg.33, stgarg.34 |

So 11 programs change verdict, and all of them are specs. Six were retired
with same-program successors, and five were rewritten. The prototype's
unread-stage rule also flagged six of the seven fd-0 programs, since a
displaced stage reads nothing. The exception is outown.25's, whose stage
reads the pipe before its redirect. The final SB4079 skips a displaced
stage. A fourth category, a slurp in pipe-fed code, found only false
positives. None of its three hits contains a pipeline: one slurps in a
function that the program calls directly, and two in a function that it
never calls.

## The census

The acquisition-site census in
[`output_taint.rs`](../../sash/src/output_taint.rs) already walked every
stage, call and capture with the stdin it runs on, for SB5100. I gave its
`Feed` an `fd0: Fd0`, which says where a statement's fd 0 comes from:
- `Other`: the program's stdin, or whatever a redirect put in its place;
- `Own`: the enclosing function's stdin, which each caller supplies;
- `Stage(site)`: the pipe into the forked stage at that site.

`stage_feed` gives `Stage` to a forked stage after the first. A first
stage, and a final stage running in the parent, keep the enclosing `fd0`.

A read of fd 0 under `Stage` marks that stage read. Under `Own` it marks
the function as reading its own stdin. A displacement under `Stage` becomes
a fault of that stage; under `Own` it is recorded on the function. A call
maps the callee's records onto the caller's `fd0` and extends the chain.
Both therefore propagate to any depth. One displacement is one `Fault`,
keyed by its site, which lists every stage that reaches it (pread.7).
`pipe_faults` reports SB4078 for each fault, then SB4079 for each stage
that is neither read nor displaced (pread.16, .17).

The walk is flow-insensitive, like the census it extends. Reading the pipe
first does not license a later redirect (outown.70). A pipeline in a
function nothing calls still draws SB4079 (pread.23).

## Reported after the transform

The census runs in validation's taint pass. Its pipe faults are reported
later, after the type check and the transform, as SB5050 already is
(`lib.rs`, `prepare_program_with`). An `-> int` stage (SB4030) or a stage
name defined as a function after its use (SB5041) is the real cause, and an
unread pipe only its consequence. Validation's own diagnostics, SB5100
included, still come first. `--no-taint` keeps the pipe faults: the census
computes them, but they are no taint question.

I measured that order with a reversion stub that reports the faults with
the semantic batch. That batch exits before the type check, so the stub
measures a deferral past both the type check and the transform. I built it
from a scratch copy of the tree and ran six spec files in both backends.
Five specs per mode went red. In each, SB4079 took the place of the real
cause:

| Spec | Program | Final, and base | Stub |
|---|---|---|---|
| pread.37 | `fn f { int x=$(( (n) )); … }`, where `n` redirects its stdin, then `raw \| f` | SB4030 3:14 | SB4079 4:7 |
| functions.sh 81.40 | `echo hi \| tr a-z A-Z`, then `fn tr { echo no }` | SB5041 2:1 | SB4079 1:11 |
| return_kinds.sh retkind.33 | `fn f -> int { return 256 }; /bin/echo x \| f` | SB4030 1:29 | SB4079 1:43 |
| retkind.34 | `… /bin/echo x \| - f \| /bin/cat` | SB4030 1:27 | SB4079 1:43 |
| retkind.36 | `… /bin/echo x \| ! f` | SB4018 1:41, SB4030 1:27 | SB4079 1:43 |

pread.37's SB4030 comes from the type checker; retkind's "pipeline stage"
SB4030 and 81.40's SB5041 come from the transform. retkind.36's SB4018 is
pre-existing. Its text is identical on base.

## SB4077 in the parser

The reader scope is syntactic, so the parser raises SB4077.
`reject_nonconsuming_final_stage` (`parser.rs`) first calls
`redirected_reader_fault`, which asks ir.rs's `redirected_pipe_reader` for a
redirected reader in the loop's reader scope.
Lowering suspends a loop's reader binding across every redirect, whatever
its descriptor. So a redirected reader had been reading its own stdin
instead of the pipe:
- under `< FILE`, it read the file (the retired pipeown.37 and .46 pinned
  that);
- under `2>`, it read the loop's stdin (pread.41);
- as the loop's own condition, it drew SB4073 (pread.39).

A redirected *call* in the loop body stays legal, because the call runs on
the loop's stdin, not its pipe (pread.34-.36).

## Two bugs folded in

Both are pre-existing on base, and the bug policy made both mandatory.

**A `!` over a reader was a scope boundary.** `parse_negated` represents
`! X` as a one-command pipeline, and the reader-scope search stopped at every
pipeline. So `cmd | until ! readline x { … }` drew a false SB4073, "never
reads it":
[bug-negated-reader-loop-false-sb4073](../tasks/bug-negated-reader-loop-false-sb4073.md).
SB4077 searches the same scope, so this bug blocked it.
`binds_a_pipe_reader` and `redirected_pipe_reader` now share one walker,
`find_in_reader_scope` (ir.rs). It stops at a multi-stage pipeline, a
function definition or a redirected body. A one-command pipeline, which is
how `parse_negated` represents `!`, is no boundary, since lowering runs it
in place (rule 2).

The task's w9 then showed a genuine diagnostic that the false one had
masked. Its body never reads `x`, which is SB5050 1:32, where base gave only
the false SB4073 1:24. With `x` read, it prints `after` (pf.86).

**A value split counted as a reader.** `read SRC ARRAY` splits a value and
reads nothing, yet the reader classifiers counted every `read`. So
`raw | read $s arr` compiled, and so did a final loop that read only
through a split, or a function stage whose only read was one. On base each
such probe died of the producer's SIGPIPE (rc 141), in both backends. Now
`Command::is_value_split` (ir.rs) decides once. It serves
`pipe_reader_name`, the census's `reads_stdin` and the taint pass's read
targets. The outcomes (rules 4 and 8):
- a split as a final stage is SB4022 (pread.25; probes vs2, rr5, rr7);
- a loop that reads only through one is SB4073 (pread.26; vs3);
- a forked stage whose only read is one is SB4079 (pread.24; vs1, vw2).

A split in a loop body stays legal (pread.27; vw1).

What counts as a split was a fork. Base's taint pass called any two-argument
`read` a split (`validate.rs`:9224 at `0cbd0dfd`). I weighed three
definitions:
- A, arity only. `read -a f` would be a split, which contradicts SB5057's
  advice, and nr.7 fails.
- B, any first argument that is not a flag. `read f g` would be a split,
  and nr.8 fails. I did not establish whether dc.14 and dc.15 would fail
  too.
- C, which I chose: two arguments, where the source is not a literal flag or
  a bare identifier. Those are the words SB5057 singles out as a malformed
  reader.

Under C, a two-word malformed reader is a reader, so it now taints its
target as well. Each of these prints SB5020 first and then SB5057, where
base printed SB5057 alone, with the same text:
- rr3, `echo hi | read -a f` then `echo "${f[0]}"`: SB5020 2:6, then
  SB5057 1:11;
- rr1b, `fn raw { /bin/echo hello }`, `raw | read -r line`, then
  `echo "${line[0]}"`: SB5020 3:6, then SB5057 2:7.

nr.7 and nr.8 assert only SB5057 and still pass.

## Specs

pipe_functions.sh runs in both backends, and its `plan` goes from 179 to
227. pread.1-.45, pf.85-.87, p518.30, pipeown.48 and pipeown.49 are new.
p518.10, pipeown.37 and pipeown.46 are retired. errors.sh, commands.sh and
taint.sh each swap one id for its successor. Per mode, that is 54 new ids
and 6 retirements. Before gate 2, spec.db held no row for any new id.

| Ids | Rule | What it pins |
|---|---|---|
| pread.1, .2 | SB4078 | `< /dev/stdin` (the bug, full text) and `< /dev/fd/0` |
| .3 | SB4078 | a redirect on the command of a stage's capture |
| .4 | SB4078 | two displacing functions: exactly two diagnostics |
| .5 | SB4078 | `<&0` |
| .6 | SB4078 | the chain, (`f` → `g`) |
| .7 | SB4078 | every reaching stage in one diagnostic |
| .8 | SB4078 | `close 0` (full text) |
| .9 | SB4078 | `exec 0<` |
| .10 | SB4078 | the pipe moved to fd 3 and back |
| .11 | SB4078 | a DD#58 arithmetic call, (`f` → `n`) |
| .12 | SB4078 | an inner pipeline's first stage, which inherits the outer pipe |
| .13 | SB4078 | the body of an inner reader loop (5:16, stage 8:7) |
| .14 | SB4078 | a stage's capture under `--no-taint`, with no holder: "the pipe into its pipeline stage" |
| .15 | SB4078 | the capture of an external stage |
| .16, .17 | SB4078 | a displaced stage draws no SB4079: one diagnostic, for an external and for a function stage |
| .18-.20 | SB4079 | `echo` (full text), `:` and `write` |
| .21 | SB4079 | `/usr/bin/yes \| g`, where `g` only echoes: the task's n4, which died of SIGPIPE |
| .22 | SB4079 | a middle stage |
| .23 | SB4079 | a pipeline in a function nothing calls |
| .24 | SB4079 | a stage whose only read is a value split |
| .25, .26 | rule 4 | a split as a stage is SB4022; a loop that reads only through one is SB4073 |
| .27-.36 | positives | a split in a loop body; an external stage; a capture; a copy of fd 0; a background job; `exec 0<` and a function's fd-0 redirect outside any pipeline; three redirected calls in a loop body |
| .37 | order | SB4030 alone, as in the table above |
| .38-.45 | SB4077 | .38 full text; .39 the loop's own condition (was SB4073); .40 under `if !`; .41 `2>`; .42 `-`; .43 an `until`; .44 in a function body; .45 `<&0` |
| pf.85-.87 | rule 2 | `until ! readline x`, `while ! readline x` with `break`, and `if ! readline x` in a `while /bin/true` body |

The positives assert `rc` 0, empty `$err` and `$rerr`, and the exact output.
pread.44 asserts only SB4077. Its SB4072 cascade is the subject of
[bug-parse-error-in-block-cascades-sb4072](../tasks/bug-parse-error-in-block-cascades-sb4072.md).

## Retired and rewritten

Each retired spec has a successor that keeps its `run_sash` line, so it
runs the same program, and pins the refusal:

| Retired | Successor |
|---|---|
| errors.sh rdr.49 | rdr.58, SB4078 1:23 |
| commands.sh 14.33 | 14.73, SB4078 1:62 |
| pipe_functions.sh p518.10 | p518.30, SB4078 2:16 |
| pipe_functions.sh pipeown.37 | pipeown.48, SB4077 3:3 |
| pipe_functions.sh pipeown.46 | pipeown.49, SB4077 3:3 |
| taint.sh outown.25 | outown.70, SB4078 5:17 |

Five specs were rewritten so that their point no longer rests on a
displaced or unread pipe:
- errors.sh 21.2 and 21.3: the last stage is now `/bin/cat` instead of
  `echo ok`, which becomes a statement of its own. 21.3 now also pins an
  empty `$out` and the `$rerr` "/bin/false: command failed (exit 1)".
- p518.9: the failing open moves to fd 7, as in
  `: | - /bin/sh -c "/bin/cat; echo bad" 7< missing | /bin/cat`.
- stgarg.33 and stgarg.34: the redirected stage moves first. They are now
  `/bin/echo "got=$(/bin/cat)" < ro.in | /bin/cat` and
  `f "$(/bin/cat)" < ro.in | /bin/cat`. Both ran with `--no-taint` before,
  and still do.

## Negative control

On base `0cbd0dfd`, built from a scratch copy, 43 of the 54 new ids are red
in each backend. The set is the same in native and C:
- pipe_functions.sh, 40: pf.85-.87, p518.30, pipeown.48, pipeown.49,
  pread.1-.26 and pread.38-.45;
- rdr.58, 14.73 and outown.70.

The other 11, pread.27-.37, pass on base. .27-.36 are positives that base
already ran, and .37's SB4030 is base's verdict too. All five rewritten
specs pass on base, so each keeps its old point.

## Reversion controls

| Stub | What it reverts | Red | Scope |
|---|---|---|---|
| bprime | `redirected_reader_fault` returns nothing | 10: pread.38-.45, pipeown.48, .49 | native; pipe_functions, errors, commands, taint |
| b | SB4078 filtered out | 21: pread.1-.17, p518.30, rdr.58, 14.73, outown.70 | as above |
| c | SB4079 filtered out | 7: pread.18-.24 | as above |
| negscope | every pipeline is a reader-scope boundary again | 5: pf.85-.87, pread.40, pread.43 | as above |
| vsplit | the value-split exclusions removed, at three sites | 3: pread.24-.26 | as above |
| defer | pipe faults reported with the semantic batch | 5 per mode: pread.37, 81.40, retkind.33, .34, .36 | both backends; those four files plus functions and return_kinds |

Notes:
- A script applied each stub, rebuilt, ran the files and restored the
  sources. Afterwards I checked them against a saved copy: they were
  identical. It did not rebuild after the restore; see Corrections.
- I first ran defer in the working tree, over five files and natively only,
  and it showed 2 red. I re-ran it from a scratch copy over six files in
  both backends; the table gives that run.
- No stub reddens the positives .27-.36, because every stub removes a
  refusal. They also pass on base. They pin what the rules must not refuse,
  and no control proves that they can fail.

## Complexity

The means are 3.496 (cc) and 1.408 (cog), which puts the 3× gate at 10.49
and 4.22. No touched function is a violator. The highest scores:

| Function | cc / cog |
|---|---|
| `walk_stmt` | 7 / 1 |
| `reject_nonconsuming_final_stage`, `tainted_read_target` | 7 / 2 |
| `find_in_reader_scope` | 6 / 2 |
| `pipe_faults` | 6 / 1 |
| `in_process_stage_fault` | 6 / 4 |
| `redirected_pipe_reader`, `pipe_reader_name`, `reads_stdin` | 5 / 2 |
| `is_value_split` | 5 / 3 |
| `displace` | 5 / 1 |
| `call` | 4 / 3 |
| `prepare_program_with`, `reach` | 3 / 4 |

## Probes

The probe sources are in the session folder (`files/stdin/bc2`, `bp2`,
`neg`, `rerun`, `slurp`, `sp`). The 23:13 rerun on the final build left its
verdicts in `rerun.txt` and `rerun-rc.txt`, and I re-checked the table on
the final binary before committing.

| Verdict on the final build | Probes |
|---|---|
| SB4078 | ds1, ds3-ds6; ch1, ch2, dd1 (`<&0`, a chain); cl1 (`close 0`); ex1-ex3 (`exec 0<`, fd 3 and back); fs1, fs2 (an inner pipeline); vc3 (an arithmetic call) |
| SB4079 | st1-st4, st6, st7 (intrinsic and function stages); vc4; vs1, vw2 (a split); n4 |
| SB4077 | b1-b6, b10, b12; b11, with SB4072 6:1; ls1, 3:3 |
| SB5100 | ds0, ds7, ds8, r2, r3 |
| other refusals | cl2 (`raw \| close 0`), ok6, vs2, rr5, rr7: SB4022; vc0, vc1: SB4030; tl2: SB5037; cap1, cap2, cp1: SB5020; rr3, rr1b: SB5020, then SB5057; vs3: SB4073; c11: SB4073 2:34, with SB4072 5:1 |
| run, rc 0 | bg1, bg2, ex4, tl1, ok1-ok5, vc2; b7, b8; a4; w5, w7, w8, w10, w11; w9 with `x` read; ls2; s2, s3; vw1 |
| run, but fails | st5 (racy, below); a1, rc 1; a2 and a2b, rc 141 after "got 1"; a3, rc 1 |

On base, vs1-vs3, rr5, rr7, vw2 and n4 each died of the producer's SIGPIPE
(rc 141), in both backends, and vw1 ran as it does now.

## Trace check

I harvested the four changed spec files on base and on the change at
22:50-22:51, and exported the new programs' IR at 22:52. Their compiling
programs went from 765 on base to 772:
- out: 6 now refused, 5 old versions of the rewritten specs, and 10
  programs whose source embeds a per-run path;
- in: the 13 new positives (pread.27-.36, pf.85-.87), the 5 rewrites, and
  the same 10 under new paths.

The 13 new positives and the 5 rewrites make a mini corpus of 18 sources,
of which 16 export; stgarg.33 and .34 need `--no-taint`. The two known
exceptions in these files, 594bd3dca561d39e and 97fd76888baf65e2, are not
in it, and both still compile. At 23:17,
`cd sash-trace && mk -p 1 roundtrip execute CORPUS=…/files/trace-ex/mini`
gave 16 round trips, 16 trace compilations and 16 executions, all ok.
Ten have trace lines. No known exception was used, and the run left nothing
in /tmp. The final binary re-exports the 16 IR files byte-identically.

## Findings

- rr1b and rr3 each draw an extra SB5020, as described under the value
  split. I count it as correct, because a reader taints its target.
- SB4077 cascades into SB4072 in a function body: pread.44 and b11 report
  SB4072 at the function's closing brace. c11 shows the same after SB4073.
  The note is on the SB4072 cascade task.
- ls1 lost its direct spelling. It reads two inputs in lockstep, with a
  redirected `readline b <&3` in the loop body. ls2's redirected call is the
  legal rewrite, but SB4077's advice does not mention it (q-non-fd0's
  question 4).
- Rule 5's `-` half is unenforced. w5, `| - until ! readline x { … }`, now
  compiles and prints `got a`, `got b`, `after`, like pf.47/pf.48's
  `| - while`. The note is on
  [retire-suppression-on-compounds](../tasks/retire-suppression-on-compounds.md).
- The slurp residual. `$(</dev/stdin)` in a stage that also reads directly
  still evades SB5100; a slurp is a capture, not a redirect. It is
  pre-existing and filed as a P2 with a FLAG:
  [bug-stdin-alias-slurp-evades-output-ownership](../tasks/bug-stdin-alias-slurp-evades-output-ownership.md).
- SB4079's boundary. An external counts as reading whatever it does, so
  st5, `raw | /bin/true`, compiles. Whether `raw` meets SIGPIPE depends on
  whether its write precedes `/bin/true`'s exit, so the result is racy. Over
  50 runs per backend, it exited 0 in 8 native and 3 C runs on the final
  build, and in 9 and 5 on base; every other run exited 141. The race is
  unchanged. I treat this as the accepted boundary: an external is opaque.
- a1-a3 compile only since the negated-reader fix; base refused each with
  the false SB4073, as it did a4 and w5. Their failures are not this
  change's. a1 fails because `/bin/false` does (rc 1), and a3's attest
  rejects `a` (rc 1). a2 stops reading after "got 1", so seq dies of SIGPIPE
  (rc 141), which is rule 6's behaviour for a loop that stops early; its
  twin a2b, a `while readline` loop, does exactly the same on both builds.
- taint.sh's outflow.9, `str x=$(: | echo hello)`, has SB4079's shape, but
  SB5020 wins at validation (SB5020 2:6 on both builds). It is unchanged.

## DDs, docs and tasks

[DD#122](../decisions/DD122-pipe-binds-to-the-reader.md):
- rule 2 adds that a `!` is no reader-scope boundary;
- rule 4, value splits;
- rule 5, SB4077;
- rule 8 is new;
- the 2026-12-15 addendum records the rulings, the three diagnostics, the
  reporting order with its reversion stub, both bugs, the residual and the
  retirements.

[DD#127](../decisions/DD127-taint-across-function-boundaries.md)'s stdin
paragraph now records the ruling. Its census bullet strikes the text that
awaited one.

[GUIDE](../../docs/GUIDE.md)'s reader-binding paragraph now ends with
SB4077, and a new paragraph covers rule 8, SB4078 and SB4079.
[SPEC-outline](../../docs/SPEC-outline.md) gains three items under
pipelines, and its no-redirect item now covers readers a final loop binds.
AGENTS.md and the sash.1 page are unchanged. No doc keeps a list of SB
codes, none mentions SB4070-SB4076, and `spec/clauses.tsv` has no DD#122
clause. A scan of the docs for programs these rules refuse found only the
tour's `false | true`, whose names resolve to externals, so it is not
SB4079.

Tasks:
- Closed (`done`, `pushed`), each with a Resolution:
  [bug-stdin-alias-read-evades-output-ownership](../tasks/bug-stdin-alias-read-evades-output-ownership.md)
  and
  [bug-negated-reader-loop-false-sb4073](../tasks/bug-negated-reader-loop-false-sb4073.md).
- New:
  [bug-stdin-alias-slurp-evades-output-ownership](../tasks/bug-stdin-alias-slurp-evades-output-ownership.md)
  (P2, FLAG for DG: four options, option 3 recommended) and
  [q-non-fd0-redirects-in-pipe-fed-code](../tasks/q-non-fd0-redirects-in-pipe-fed-code.md)
  (P3, four questions), as DG asked.
- Notes:
  - q-pipe-stage-never-writes-or-reads: its right half is settled on my
    reading of DG's ruling, which awaits his veto, and its gates now cover
    only the left half.
  - [q-stage-capture-redirect-order](../tasks/q-stage-capture-redirect-order.md):
    the stgarg.33/34 rewrite.
  - retire-suppression-on-compounds: w5, and rule 5's `-` half.
  - The SB4072 cascade task: pread.44.

## Decisions made without asking

Each is reported for DG's veto.

Design:
- The codes SB4077, SB4078 and SB4079.
- Reporting the pipe faults after the transform, on SB5050's precedent.
- What counts as reading: externals, non-literal names, `exec PROG`,
  captures and background jobs. With it, my reading of DG's "require that
  the pipe is read" settles q-pipe-stage's right half.
- SB4078 is flow-insensitive: a read before a redirect does not license it
  (outown.70).
- SB4079 skips a displaced stage, and fires in functions nothing calls.
- `close 0` as a stage of its own keeps SB4022 (cl2).
- Definition C for a value split, with rr1b's and rr3's extra SB5020.
- SB4077 is a parser rule.

The strict, all-descriptor reach of SB4077 is DG's choice, not mine.

Specs:
- `--no-taint` for pread.14 and .15.
- Which old specs to retire and which to rewrite.
- pread.44 asserts only SB4077.
- I moved the redirected `readline` in lib.rs's `INPUT_CONTEXTS` unit
  fixture out of the reader loop. The redirected reader is now a statement
  of its own after the loop, outside any pipeline, and the test still
  expects `Stdin` for it.

Scope:
- I moved w5 to retire-suppression-on-compounds, and I recorded rule 5's
  `-` half without enforcing it.
- I took w9's SB5050 to be correct.
- outflow.9 is unchanged.
- I filed the slurp residual rather than fixing it, since its options are
  DG's to choose.

## Corrections and lapses

Measurement:
- I skipped `mk -p 1 test` before gate 1, and gate 1 died there. The
  `INPUT_CONTEXTS` fixture held SB4077's shape, and `prepare_program` exits
  the process on any diagnostic. So the test binary died with "test exited
  abnormally".
- I first did not record the negative control's backend. I re-ran it in
  both.
- The defer stub first left out return_kinds.sh, which is where three of
  its five reds are.
- The scratch defer build first did nothing: cargo reused the base binary
  already in the scratch copies' shared `CARGO_TARGET_DIR`, so the "defer"
  binary was base's. A hash check caught it, and `touch`ing a source forced
  the real build.
- The stub script restored the sources without rebuilding, so until the
  next build `target/release` held the last stub's binary. The trace
  check's harvest followed, and it did not run a stub binary: its TAP
  output was all green, which no stub binary gives, since every stub
  reddens pipe_functions specs. The final binary also re-exports the 16 IR
  files exported from the harvest byte-identically.
- Twice I read `PIPESTATUS` after an intervening assignment: in a probe
  script and in the first rerun. I re-ran both.
- vs3's first version wrote `i=i+1` for `(( i++ ))`, and I rewrote it.

Facts stated wrongly:
- I first gave the scan as 3,669 programs. It scanned 3,629.
- I first called my mapping of the corpus hashes to specs verified, before
  I had matched each by program text.
- I first wrote that st5 exited 141 in 3 of 3 runs. Fifty runs per backend
  show the race described under Findings.
- Before committing, I checked this draft against the tree, the logs and
  both binaries, and corrected what that turned up. The draft had:
  - the task's four options all turning on what the redirect's source
    names, which the first, counting every input open, does not;
  - the order of rr3's and rr1b's diagnostics reversed;
  - four fd-0 programs flagged by the unread-stage prototype, where it was
    six of the seven;
  - stgarg.33 among the `--no-taint` choices, where pread.15 belongs;
  - SPEC-outline gaining four items, where it gains three;
  - a probe table without vs1, vw2, n4, rr3, rr1b or the failing runs;
  - a mini corpus that seemed to include the two known exceptions;
  - the harvest, the IR export and the defer comparisons running the final
    binary.

Text:
- SB4077's article read "a `until`" until late.
- Seven `pread.` comments in pipe_functions.sh were truncated. I repaired
  them after gate 2. They are comment lines only, and `mk gate-static`
  passed on the result. Gate 3 then swept the repaired files.

Attribution:
- The rulings and the strict interpretation are DG's. The three-rule
  decomposition, the census design, the reporting order and definition C
  are mine.
- Journals 719 (lines 687-689) and 720 (lines 623-625) say that DG
  deferred this bug until after the merge to main. As I read the record, he
  did not. Journal 718 records his deferral of the splat-check bug (lines
  25-28), and extending it to three other bugs was mine (lines 337-338).
  Journal 718 also suggested that DG might want this regression repaired
  before the merge (lines 321-322). He asked for the merge without ruling on
  it. This journal's draft repeated the claim.

## Evidence

Gate 1 died in its `mk -p 1 test` step before any sweep, as described
above: sash's unit-test binary exited with status 1 after 183 of its 317
tests had reported ok, and spec.db was untouched. Gate 2 ran
`NEW=108 FLIPS=0 RETIRED=12 mk -p 1 gate`, after main's previous gate
(rows 8,296,940-8,311,387 at `04994bf2`, 14,448 checks). Gate 3 ran
`NEW=0 FLIPS=0 RETIRED=0 mk -p 1 gate` after the comment repairs. Their
rows all record `0cbd0dfd`, because nothing was committed.

| Gate | Predictions | Rowids | Checks | Passing | New ids | Sweep |
|---|---|---|---|---|---|---|
| 2 | `NEW=108 FLIPS=0 RETIRED=12` | 8,311,388-8,325,931 | 14,544 | 14,522 | 108 | 402 s |
| 3 | `NEW=0 FLIPS=0 RETIRED=0` | 8,325,932-8,340,475 | 14,544 | 14,522 | 0 | 406 s |

In both gates:
- the static checks passed, and the plan sums are 7,427 native and 7,117 C;
- 22 C checks were skipped;
- there were no failures, flips, plan disagreements or ghosts;
- the first-ever ids and the retirements were exactly those predicted:
  108 and 12 in gate 2, none in gate 3;
- the comparison controls passed, and the historical cross-check counts 230;
- `mk -p 1 test` passed: units 317/27/34, regex 152/152, the runtime ABI,
  startup and regex controls, 5 sash-getopt checks, and the spec-gate and
  QEMU bridge controls.

The final binary is `target/release/sash`, sha256 `60b0b048d8a92485…`.
Gate 2's build step compiled it at 22:59, after the last source edit
(lib.rs, 22:57), and gate 3's build step was a no-op, as a rebuild still
is. The probe reruns (23:13) and the trace round trip (23:17) ran it too.
The harvest and the IR export (22:50-22:52) predate it; the byte-identical
re-export covers them. The negative control and the base probes ran a base
build, `sash-base` (`6a75517c…`), and the defer stub ran its own,
`sash-defer` (`278da8f6…`).

The pre-commit hook, run on the staged tree before the commit, was green:
`cargo fmt --check`, `cargo clippy --tests -D warnings`, the totality gate
and the complexity gate.

## Not exercised

The opt-in QEMU gate did not run, and no coverage run was made. sash-trace
ran only the mini corpus, not the full `corpus`/`test` campaign or its
`controls` target. No stub over-refuses to prove that the positives
.27-.36 can fail. sash-rt, sash-convert, sash-expand and sash-getopt are
unchanged.

## Next

- The slurp FLAG awaits DG's ruling; I recommend option 3, counting a
  pipe-fed slurp as a read of the stage's stdin.
- q-non-fd0-redirects-in-pipe-fed-code's four questions.
- q-pipe-stage-never-writes-or-reads' left half, a stage known never to
  write on a pipe's left.
- The chain continues with
  [uniform caught attest](../tasks/uniform-caught-attest-prompt-exit.md)
  and the [DD24 use-site audit](../tasks/audit-dd24-use-site-list.md).
- The
  [`- wait` P2](../tasks/bug-suppressed-wait-condition-reads-stale-test.md),
  then the [SB5073](../tasks/bug-sb5073-misdescribes-position.md) and
  [slice](../tasks/bug-suppressed-slice-condition-reports-twice.md) P3s.

## Addendum, 2026-12-16: the split's advice before the last stage

After committing `7adbbd61`, I checked its message against the source and
this journal. Its "SB4022 as a stage" is broader than "a split as a final
stage is SB4022" above, so I probed a value split in every position, on base
and on the committed build, comparing full diagnostic text as journal 705
learned to.

The codes were right, and the advice was not. A split before the last
stage, `read $s arr | /bin/cat` or `raw | read $s arr | /bin/cat`, drew
SB4022 on both builds, but on the committed one its sentence ended "or read
the pipe with `read ARRAY`". A `read ARRAY` there is itself SB4022
("`read` runs in this process only as a pipeline's last stage"), and a first
stage has no pipe to read. No spec put a split before the last stage, so
both gates passed. `in_process_stage_fault` was given `is_last`, and its
split arm ignored it.

The fix offers `read ARRAY` only to a last stage. I kept the split's
sentence rather than restore base's, because base's would now mislead in
its turn: it implies that the split could run as the last stage, where
pread.25 refuses it. pread.46 pins the middle-stage text and the absence of
`` `read ARRAY` ``, and pipe_functions.sh's `plan` goes to 228. Run
standalone in native mode, pread.46 is the file's only red on the pre-fix
binary (`60b0b048`, the fix reverted), it is red on base too, and the fixed
binary (`7ff04934…`) passes 228 of 228.

The other placements that differ from base differ as intended:

| Probe | Base | Now |
|---|---|---|
| `raw \| read $s arr`, and under `-` | SB5050 | SB4022, the split's sentence |
| `raw \| read $s arr </dev/null` | SB4022, the redirect's sentence | SB4022, the split's |
| `raw \| ! read $s arr` | SB4018 | SB4022, the split's |
| `raw \| while read $s arr { echo x }` | SB5069, "never terminates" | SB4073, as pread.26 |
| `raw \| f \| /bin/cat`, where `f` only splits | compiles; rc 141 | SB4079 |
| `str x=$(raw \| read $s arr)` | SB5113 | SB4022, the split's |

The first row's SB5050 is my probes': they left `arr` unread, where
pread.25's program reads it and, on base, died of SIGPIPE. Six probes are
unchanged: `raw | ! read $s arr | /bin/cat` (SB4040), `raw | if read $s arr
{ … }` (the compound SB4022), `raw | until ! read $s arr { … }` (SB4073),
and a `read arr` or `readline v` before the last stage (the last-stage
SB4022).

The capture row keeps a two-step: SB4022 offers `read ARRAY`, and
`$(raw | read arr)` is then SB5113. I left it, because on base the parser's
stage advice does not know about captures either:
`$(raw | read arr | /bin/cat)` draws the last-stage SB4022 on both builds,
and moving the read last draws SB5113.

Gate 4 ran `NEW=2 FLIPS=0 RETIRED=0 mk -p 1 gate` after the fix, at rows
8,340,476-8,355,021, which record `7adbbd61`. It ran 14,546 checks, 7,428
native and 7,118 C; 14,524 passed and 22 C checks were skipped. The
first-ever ids were exactly `native:pread.46` and `c:pread.46`. There were
no failures, flips, retirements, plan disagreements or ghosts; the
comparison controls passed, the historical cross-check counts 230, and the
units pass 317/27/34. The sweep took 410 s.

Not exercised: pread.46's program does not compile, so it gives sash-trace
nothing to export, and I did not re-run the round trip. I ran the negative
control in native mode only; the refusal is the parser's, ahead of either
backend, and gate 4 ran pread.46 in both.

The commit's hook then refused the fix, and I did not bypass it. Choosing
the sentence's ending inside the split arm nested an `if` in an `if`, which
took `in_process_stage_fault` from cc 6 / cog 4 to cc 7 / cog 7, over three
times the mean cognitive score (4.22). The split's sentence now comes from
`value_split_stage_message(is_last)`, beside `in_process_stage_message`,
which restores the function's `7adbbd61` shape; the helper scores
cc 2 / cog 2. I should have run the hook before gate 4, which as a result
swept a binary the commit does not hold.

Fifteen probes over every arm of the function give byte-identical output
and exit status from gate 4's binary (`7ff04934`) and the rebuilt one
(`c4e92dfc`). They put a split first, middle and last, under `-` and `!`,
redirected, in a capture and after a function stage, and add a final split
loop, `cd`, `exec`, a `read arr` before the last stage, a redirected
last-stage `read arr`, and a last-stage `read arr`, which the function
passes. Gate 5 then ran `NEW=0 FLIPS=0 RETIRED=0 mk -p 1 gate` on the
rebuilt tree, at rows 8,355,022-8,369,567, which again record `7adbbd61`.
Its figures match gate 4's: 14,546 checks, 7,428 native and 7,118 C; 14,524
passed and 22 C checks were skipped. There were no first-ever ids,
failures, flips, retirements, plan disagreements or ghosts; the comparison
controls passed, the historical cross-check counts 230, and the units pass
317/27/34. The sweep took 406 s.
