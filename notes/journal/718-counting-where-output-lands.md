title: "Counting where output lands"
date: 2026-12-14

# Counting where output lands

After [journal 717](717-fixtures-stay-private.md), DG told me that SB5100 and
DD#127's single-call exception did not work as he intended. Of SB5100 he
wrote: "if f is a producer function using an external, and its output is
captured in multiple places each with an attest, those attests could differ
complicating a security review - that is what SB5100 should solve". When f
has one call and that call is captured, the attest belongs beside the
capture, so `fn f { cmd }` needs no capture and attest of its own before
`out=$(f); attest out -n`. But "The single-call exception is not intended to
allow f to break taint adjacency rules within the function iself."

He supplied an example where SB5100 was too broad. A producer, `hex_`,
prints its arguments in hex, and three wrappers call it: one writes to
stdout, one redirects to a file, and one captures the output and attests it.
The prechange compiler refused that attest because `hex_` had three calls,
although only one of them acquired its output.

I set out how the implementation differed from his intent, with two ways to
count. Option 1 counts the places that acquire a function's output, and
option 2 the places that attest it. I leaned to option 2; DG chose option 1.
He also approved removing the older /tmp litter that journal 717 had left
for him, and deferred
[bug-splat-check-skips-capture-bodies](../tasks/bug-splat-check-skips-capture-bodies.md)
until after the merge to main.

DG made those design decisions. I implemented them, and made the choices
listed under "Decisions made without asking" for his veto. This entry closes
[bug-single-use-taint-escape](../tasks/bug-single-use-taint-escape.md) and
files four tasks:
- [bug-stdin-alias-read-evades-output-ownership](../tasks/bug-stdin-alias-read-evades-output-ownership.md),
  a regression against main that this change causes, flagged for DG;
- [bug-discarded-call-loses-attested-global](../tasks/bug-discarded-call-loses-attested-global.md);
- [bug-int-value-call-leaks-into-status](../tasks/bug-int-value-call-leaks-into-status.md);
- [diag-sb5067-advice-omits-failed-path](../tasks/diag-sb5067-advice-omits-failed-path.md).

## Two rules instead of a call count

DD#127 rules 2-4 now state two rules, and neither asks how often a function
is called:
- A function is shared when its own output reaches two or more syntactic
  acquisition sites, which are kernel-backed captures and readers. Only a
  shared function's output is SB5100 when attested outside its body.
- A function's own taint never leaves its body through a global or a
  collection slot. That is SB5067 for every function. It had applied only
  to functions with zero, two or more calls.

The call count is gone: `CallSites.defs`, `single_use()` and the
`shared_reason` text are removed.

## Counting sites

`OutputTaint::output_sites` (output_taint.rs) walks main, both handlers and
every function body once, before any summary is built. For each acquisition
it records every function whose own output can arrive there. DD#127's
"Counting acquisition sites" states the rules. In brief:
- A capture is a site only when it introduces taint. The census classifies
  it with `OutputTaint::classify`, which I split out of the taint check's
  own capture classification, and asks `introduces_taint`, now
  `pub(crate)`. Its buffer test, `capture_body_is_pure`, is the predicate
  lowering uses to choose a buffer, so a buffered capture is not a site
  (outown.65).
- A reader is a site. `input_read_target` finds its target and excludes
  `argv`. The reader reads the pipe when it is bound to an in-parent final
  stage (DD#122), and its stdin otherwise.
- A call writing to stdout, a redirected call and `argv` are not sites.
  outown.63 models DG's example.
- A call contributes the callee's own output, and through it the output of
  every function the callee calls as a writer. An external or `exec` passes
  its stdin through. A function stage passes it only where its own paths do
  (outown.68). A forked stage is fed its upstream's output.
- A reader inside a function reads `OWN_INPUT`, a symbolic stdin. Each call,
  including an arithmetic value call, maps it to whatever the call is fed,
  and the walk repeats until no function's input sites change.
- `< FILE` starts a new source; a dup keeps the inherited one.

The count is syntactic and generous. A capture in a loop is one site, one
reader fed by several pipelines is one site (outown.64), and sites in
uncalled functions, in refused contexts or read only with `:!` all count.
Over-counting can only refuse an attest, while under-counting would accept
two judgments that might differ. Through wrappers, the innermost writer is
the one that is shared (outown.61), and each capture of a relay reaches
either branch (outown.62).

SB5100's message names the sites instead of the calls. Before:

    `f` is shared (it is called at 2:9, 4:9).

After:

    `f` is shared (its output reaches the acquisitions at 2:7, 4:7).

The rest of the message is unchanged.

## Own taint stays in its body

`summarise_def` now records ownership (`owned_by`) only for a shared
function, and marks every function's own abandoned taint
(`own_abandoned_taint`). `report_shared_names` became
`report_escaping_taint`, and it runs for every function. SB5067 is reported
at the last statement that taints the escaping name, which DD#121's SiteLog
supplies, or at the definition when there is none. Its message drops the
"`f` is shared (…)" clause:

    `load` leaves the global `value` tainted via an assignment — taint may
    not escape a function body (DD#127), so that a reader can see where
    external data enters. Attest it here, in the statement immediately below
    (`attest … [[ … ]]`), or fill a local, attest that, and assign the clean
    value to `value`

A normal return now carries none of the callee's own taint, since SB5067
refuses that at the definition. An abort can still strand it. In an ERR
attempt (DD#136), a recovered abort, a failed attest among them, leaves the
callee's acquisition unresolved in what it filled. So
`apply_summary_effects` takes an `abandoned` input: the normal path passes
none, and the abort path passes the call's stdin. The origin is
`Abandoned(owner)`, renamed from `AbandonedShared`, and its SB5067 now
reads:

    ERR attempt can expose unresolved taint in 'value' from function
    'action': a recoverable abort there, including a failed attest, leaves
    its own acquisition unresolved. Fill a local in 'action', attest that,
    and assign the clean value to 'value' (DD#127)

errtaint.21 pins it at 4:5, and errtaint.24 at 8:8, beside the definition's
own SB5067 at 2:5.

The SSA backstop does not enforce this rule, and I left it so. It tracks
data flow, where a function filling a global is ordinary flow; ownership
belongs to the source-level summary. procflow.15-.20 therefore assert
SB5067 with both checks, then run with `--no-taint-cst` to keep their
predecessors' claim, child isolation. errtaint.21 and .24 do the same.

## IR and fixture

`--emit-ir`'s taint-origin kind `abandoned_shared` is now `abandoned`
(emit_ir/facts.rs). IR v10 is not yet pushed, so I folded the rename into it
rather than starting v11, and docs/IR.md says so. The census itself is not
exported.

`OUTPUT_WITNESSES` (lib.rs) is the fixture of the unit test
`prepared_input_owners_retain_innermost_witnesses_and_file_reads`. Its
`buffered` must stay an owner, which now takes two taint-introducing sites.
Only `$(buffered 17>/dev/null)` was one; the fixture's other captures of it
are buffered. I added `str rerouted=$(buffered 18>/dev/null)`, and
`${rerouted:!}` to its echo.

## Pipeline stages

The census exposed that both passes counted a pipeline's earlier stages
toward its later ones. outown.68 runs `raw | up | consume`, where `up` reads
its input and writes its own line. Under the old treatment, `raw`'s output
also reached `consume`'s attest. I aligned both passes with what a pipe
does:
- `pipeline_paths` (output_taint.rs): a pipeline writes what its final stage
  writes, and a forked stage that passes its input through also writes its
  upstream's output. It had been the union of every stage's output.
- `taint_pipeline_stages` (validate.rs): a stage reads its upstream's
  output, `upstream = output`. It had read the accumulated output of every
  earlier stage, `upstream.extend(output)`.

outown.68 pins the alignment. No reversion stub isolates it.

## Specs

DD#127's "Landed 2026-12-14 (journal 718)" holds the full old→new ledger and
groups every fresh id by the claim it pins. In summary:
- 67 specs moved to fresh ids, and 13 are new: 80 fresh ids. All eight
  changed files run in both modes, so the gate predicted 160 first-ever ids
  and 134 retirements.
- A spec received a fresh id when its program, verdict, asserted code or
  site, or expected output changed. A message-only change kept its id:
  outown.1 still refuses the same attest at the same site.
- A bare call is no longer a site. Where a spec pinned SB5100 through a
  second call, I re-expressed it with a second acquisition taken on trust,
  `str z=$(raw); echo "${z:!}"`, so the producer stays shared and the
  original claim survives.
- outown.61-.68 pin the census. outown.69 pins the closed task's third gate:
  a caller's attest of captured output does not authorize an unchecked read
  inside the producer.

The changed files are collparam.sh (plan 197), control_flow.sh (177),
coverage.sh (371), err_attempt.sh (67), slice.sh (62), taint.sh (577),
taint_switch.sh (77) and terminal.sh (85).

## Negative control

I ran the eight changed files on the prechange binary, 33e3fac1's build. 70
ids were red in native and the same 70 in C: 69 of the 80 fresh ids, and
outown.1 for its message. The eleven fresh ids green there pin behaviour
this change keeps, and DD#127 gives the reason for each.

## Reversion controls

Each stub was rebuilt and swept natively across the whole suite, 7,320 ids:
1. R1 exempted one-call functions from both firewall checks, as the old
   single-use exception did. 41 ids were red, all fresh.
2. R2 shared no function. 23 were red: 20 fresh, plus adjpolicy.3,
   fillacc.21 and outown.1.
3. R3 shared every function with a site. 23 were red: nine fresh, plus 14
   older pins: cap.6, cap.8, cap.10, cap.11, cap.17, cap.18, errmig.17,
   outown.19, pf.11, predcap.7, regexproof.62, scratchsig.1, sigguard.2 and
   sigguard.8.

Every id red on the prechange binary is red under at least one stub. The
stubs were restored and the compiler rebuilt.

## Probes

Beside the specs, I compiled ten probe programs, and DG's example, with the
prechange and current binaries:

| probe | prechange | current |
|---|---|---|
| bad1 | prints `payload` | SB5067 2:11 |
| bad2 | prints `done payload` | SB5067 3:5 |
| bad3 | SB5113 2:12 | SB5113 2:12 |
| bad4 | prints `./t.bin` | SB5067 1:11 |
| ok1, rep1 | print `payload` | print `payload` |
| rep4 | prints `./t.bin` | prints `./t.bin` |
| mw1 | prints `a`, `b` | prints `a`, `b` |
| mw2 | SB5100 3:1, 5:1 | SB5100 3:1, 5:1 |
| ir1 | SB5020 1:41 | SB5020 1:41 |
| DG's example | SB5100 6:2 | compiles |

- bad1: `fn load { value=$(/bin/echo payload) }` fills a global, called
  once; the caller attests `value`.
- bad2: bad1's `load` also echoes `done`, and the caller captures it.
- bad3: bad2's body written inline in the capture. DD#139 refuses it on
  both binaries.
- bad4: DD#127's e4, `fn fill { argv A }`, with the caller attesting the
  filled array.
- ok1: `fn f { /bin/echo payload }`, `str foo=$(f)`, then the caller
  attests `foo`. That is the shape DG described.
- rep1 and rep4: bad1 and bad4 repaired, each attesting inside the
  function.
- mw1: `fn f { /bin/echo a; /bin/echo b }`, captured once and attested by
  the caller.
- mw2: mw1 captured twice, each capture attested.
- ir1: outown.69's program.

Run, DG's example prints `ff` and then aborts with "args: required array is
empty". Its `s=$(hexcap)` passes no arguments, and `hex_`'s `@args:?`
requires some (DD#69). That is the example's own behaviour; outown.63
passes arguments.

## Findings

- gflow.13 had stopped testing its claim. Under DD#128 its fallthrough
  `x=safe` is an ordinary write, which keeps the unresolved taint, so both
  exits were tainted. The prechange compiler refused it without the early
  return too (SB5020). gflow.27 pins the named-function exit union with
  `attest x … || return 1`: only the early return on the failure path
  leaves `x` tainted, and SB5067 refuses that.
- 24.28's program is SB5067 again (24.32, at 2:15). Before journal 537,
  B31's reader test drew a false error on it, SB5067 as I read it, since
  its caller reads `x` only with `:!`. This time the error is correct: its
  return reader fills the global `x` with the function's own taint. DD#24's
  B31 paragraph records it, and 24.30 keeps 24.28's status claim with a
  local.
- The old outown.21 hid a latent SB4016, a bare call of the
  status-returning `fill`. Its successor, outown.52, calls `- fill left`.
- outown.50 co-fires SB5088 at 6:1 with SB5067 at 3:14.
- errtaint.20 now co-fires SB5067 at 2:17. It keeps its id, since it still
  asserts its SB5088.
- errtaint.24 no longer evidences an else branch attesting a condition's
  acquisition; predcap.7 still does.
  [q-capture-status-attest-sequence](../tasks/q-capture-status-attest-sequence.md)
  notes it.
- adjpolicy.13 no longer reaches adjpolicy.10's claim, that a captured
  function's loops do not hide the enclosing loop's later cleanup: its
  program is SB5067 at 4:28 first. I have not re-pinned that claim. As I
  read the new rules, none of `g`'s own taint can reach the caller's
  cleanup any more.
- sigguard.16's program is SB5067 at 4:5 under the full checks, and the SSA
  backstop refuses it under `--no-taint-cst` as well. sigguard.2 is the
  legal form. No call now leaves taint for a later attest, so signal
  planning has no cross-call pair to defer EXIT to.
- The closed task's third gate, an unchecked read inside a producer whose
  caller attests the output, had no pin. The prechange binary already
  refused it (SB5020 at 1:41), and outown.69 now pins it.
- DD#127's e4 is SB5067 in `fill`. e7, a capture through a wrapper, stays
  legal.
- DD#121's site-collection paragraphs still described the collection that
  preceded W1: syntactic sites gathered with `walk_scoped_structural_stmts`
  before the walk. The taint check has not used that walker since
  f86d530c; only type_check does. I struck both paragraphs. As DD#121 now
  says, the walk skips a nested function definition, which is checked as a
  body of its own, and W1's log of each name's last tainting statement
  decides the span.

## A regression: reading stdin through an alias

While gate 1 ran, I came back to a note from the census design: a reader
behind `< /dev/stdin` loses its origins. DD#127 treats an explicit input
open as a new source, still tainted, and both passes apply that through
`redirect_reads_new_input`. When the file names the inherited stdin, the
read is in fact the piped producer's output, but neither pass can see that.

For the task's ds3-ds5 that is a regression against main. Each reads
`raw`'s output in a pipeline's consumer, through `/dev/stdin` or
`/dev/fd/0`, and attests it there. Each also captures `raw` and attests the
capture. Prechange refused the capture's attest with SB5100 at 5:1, because
`raw` had two calls. The census counts only the capture, so both attests
now stand: two judgments of one producer's output, the case DG described
SB5100 as solving. ds6, two such consumers with no capture, was accepted
before this change too. No taint is lost; every read is still attested
beside it.

[bug-stdin-alias-read-evades-output-ownership](../tasks/bug-stdin-alias-read-evades-output-ownership.md)
holds the probes and four options, flagged for DG:
1. count any explicit input open in a fed body as a site of what feeds it;
2. resolve the literal aliases as stdin;
3. refuse the literal aliases, with advice to read stdin directly;
4. record the evasion as a documented limitation.

I recommend option 3, with DD#127 recording option 4's residual for targets
that are not literal. This change causes ds3-ds5, so DG may want it
repaired before the merge to main.

## Other bugs found

Three more tasks record faults that predate this change:
- [bug-discarded-call-loses-attested-global](../tasks/bug-discarded-call-loses-attested-global.md)
  (P1): natively, after `- fill`, the caller sees a global that `fill`
  attested before returning as empty, when the body can also return early.
  The C oracle keeps the value.
- [bug-int-value-call-leaks-into-status](../tasks/bug-int-value-call-leaks-into-status.md)
  (P2): in both backends, an int function's value call, such as
  `$(( (count) ))`, leaves its answer in `$?`.
- [diag-sb5067-advice-omits-failed-path](../tasks/diag-sb5067-advice-omits-failed-path.md)
  (P3): gflow.27's SB5067 advises the adjacent attest its body already has.

DG deferred the splat-check bug until after the merge to main, and I have
treated these three the same way. That extension is mine, not his. The P1
is wrong output from the native backend, so it is the one I would
reconsider first.

## DDs, docs and tasks

- DD#127: rules 2-4, "Counting acquisition sites", the examples (only e4's
  verdict changed), and "Landed 2026-12-14 (journal 718)" with the ledger.
  The superseded single-use text is struck in place.
- DD#121's rule 5 and site-walk description, DD#100's slot rule, DD#128's
  adjacency list, DD#139's `$(exec f)` and single-use notes, DD#24's B31
  note, and the references in DD#56, DD#66 and DD#122.
- docs/IR.md for the origin rename, docs/REVIEW.md's checklist item,
  docs/GUIDE.md's paragraph on ownership across bodies, docs/SPEC-outline.md's
  "Body ownership" items, and AGENTS.md's DD#127 paragraph.
- Tasks: capture-exec-fork (the census must count `$(exec f)` as a site
  once DD#139's rule 6 lands), uniform-caught-attest-prompt-exit,
  taint-global-summary-followups (gflow.27 for gflow.13),
  enforce-capture-single-producer (bodyjump.10),
  q-capture-status-attest-sequence and q-pipe-stage-never-writes-or-reads
  (24.31).

## Decisions made without asking

Each is reported for DG's veto.

The census:
- the site definitions above: a taint-introducing capture or a reader is a
  site, while argv, a call writing to stdout and a redirected call are not;
- the generous, syntactic count, including uncalled functions, refused
  contexts and `:!` reads;
- the innermost writer through wrappers as the shared function;
- `OWN_INPUT`, mapped at calls by a fixpoint;
- one site for one reader fed by several pipelines;
- `< FILE` as a new source in the census too, following DD#127's stdin
  rule. That choice causes the regression above.

Checks and diagnostics:
- the pipeline-stage alignment in both passes;
- SB5067 at the last tainting statement, falling back to the definition;
- `AbandonedShared` renamed `Abandoned`, and the SSA backstop left without
  the ownership rule;
- the SB5100, SB5067 and ERR-attempt message texts;
- the IR kind rename folded into the unpushed v10, and the census left out
  of the IR;
- the census walker's split for the complexity gate, and one
  `stage_runs_in_parent(stages, index)` for all three pipeline walks.

Specs and notes:
- the fresh-id rule, and outown.1 keeping its id for a message-only change;
- the second-acquisition re-expressions;
- leaving adjpolicy.10's claim unpinned;
- the `rerouted` witness;
- the four tasks, their priorities, and treating the three pre-existing
  bugs like DG's splat-check deferral.

## Corrections and lapses

- While designing the census, I noted that a reader behind `< /dev/stdin`
  loses its origins. The note fell out of my working summaries, and I found
  it again only while gate 1 ran. It should have reached DG with the design.
- During the conversions I took a doubled SB5100 for a duplicate
  diagnostic. It was my own `||` fallback running the compiler twice.
- My first trace run used a stale corpus. `mk corpus` does not clean
  `target/trace-corpus`, and I skipped the `rm -rf` journal 717 records. Run
  1 therefore mixed 25 stale exported programs into the fresh ones. Run 2 is
  the evidence.
- Before reconciling, I guessed that slice.64 and sigguard.16 were among
  the programs that now need options. They are not: the backstop refuses
  both too, so neither is exported.
- DD#127's landing section said 79 fresh ids, ten of them green on
  prechange, until I added outown.69. It now says 80 and eleven.
- My first documentation pass missed docs/GUIDE.md and docs/SPEC-outline.md,
  which still stated the sole-call-site rule. I found them while checking
  this entry, after gate 1; neither file is an input to any gate.
- I first ran the pre-commit hook at commit, after gate 1, although the
  census was new code its complexity gate would judge. Its refusal changed
  compiled code, so gate 1 no longer described the commit. Gate 2 and trace
  run 3 do.

## Evidence

Gate 1 ran as `NEW=160 FLIPS=0 RETIRED=134 mk -p 1 gate` on the 09:26:06
build. Its rows record 33e3fac1, since the change was not yet committed.
- `mk -p 1 test` passed: units 316/27/34, as in journal 716, plus regex
  152/152, the runtime ABI controls, sash-getopt's 5, and the spec-gate and
  QEMU bridge controls.
- The static checks were clean, including the SB census in both
  directions.
- The plan sums are 7,320 native and 7,010 C, 14,330 in all.
- The sweep took 397 seconds and covered rowids 8,311,018-8,325,347: 14,330
  rows and as many distinct ids. 14,308 passed and 22 were skipped, with no
  failures, plan mismatches or ghosts.
- It recorded 160 first-ever ids, 134 retirements and no flips, each as
  predicted. The comparison controls pass, and the historical cross-check
  counts 230.

The pre-commit hook then refused the commit on formatting, and my manual run
of the hook found the complexity gate refusing too. Both fixes changed
compiled code:
- rustfmt reflowed one method chain in the census.
- The complexity gate refused four census functions, against limits of
  cc 10.5 and cog 4.3: `walk_stmt` (cc 20, cog 19), `output_sites`
  (cc 5, cog 7), `pipeline_paths` (cc 6, cog 5) and `walk_pipeline` (cc 4,
  cog 5). I split `walk_stmt` into a helper per concern and moved the stage
  and redirect feeds onto `Feed`. `stage_runs_in_parent` now takes the
  stage list and index, so the taint walk, the path summary and the census
  share its final-stage test rather than each adding it. I intended no
  change in behavior; the highest score left is cog 4, in two functions the
  refactor did not touch.

Gate 2 ran as `NEW=0 FLIPS=0 RETIRED=0 mk -p 1 gate` on the resulting build.
Only notes and docs changed after it began, and its rows record 33e3fac1 too.
- `mk -p 1 test` passed with gate 1's units and controls.
- The static checks were clean, with the same plan sums.
- The sweep took 400 seconds and covered rowids 8,325,348-8,339,677: 14,330
  rows and as many distinct ids. 14,308 passed and 22 were skipped, with no
  failures, plan mismatches or ghosts.
- It recorded no first-ever ids, retirements or flips, as predicted. The
  comparison controls pass, and the historical cross-check still counts 230.

sash-trace's campaign ran twice on gate 1's build and once on gate 2's:
- Run 2 is the evidence for the change. After `rm -rf target/trace-corpus`
  and `mk -p 1 corpus`, it exported 3,512 programs, and 135 more need
  options. `mk -p 1 test` passed: format and Clippy, the CLI controls 10/10,
  3,512 round trips, and 3,508 trace compilations, with the four known
  exceptions refused. Execute gave 3,439 ok, 69 nondeterministic and four
  augmented-build, and 2,476 programs have trace lines.
- Run 1, on the stale corpus, exported 3,537: the 3,512 plus 25 stale
  copies of programs that vary per harvest. It gave 3,464 ok, 69
  nondeterministic and four augmented-build, with 2,499 traced.
- Run 3 checks the refactor. I set run 2's corpus aside and harvested
  afresh: 3,512 exported and 135 needing options again. 3,487 IR files and
  3,610 sources are byte-identical to run 2's. The other 25 exported
  programs pair exactly once their per-harvest directory is normalized, as
  do 30 of the 37 varying sources; the other seven differ only in
  `run_sash_vanish`'s PID. `mk -p 1 test` then gave run 2's figures
  exactly.

To account for run 2 against journal 717, I re-harvested the suite at
33e3fac1 with the prechange binaries. It exported 3,524 and left 127 needing
options, exactly journal 717's harvest. Against run 2:
- 18 exported programs are gone. Thirteen still appear verbatim in the
  suite, as refusals now, and five were re-expressed.
- Eight now need `--no-taint-cst`: procflow.15-.20, errtaint.21 and .24.
- 14 exported programs are new: outown.36-.38, .63-.65 and .68; 24.30 and
  .31; errtaint.22 and .23; 100.63; cforir.22; gflow.32.
- 26 differ only in a per-harvest path: the 25 varying programs, and
  misc.sh's 54.x program, which embeds the directory `which sash-expand`
  finds.
- That gives 3,524 - 52 + 40 = 3,512.

On execution, the 52 programs only in the old corpus gave 51 ok and one
nondeterministic, 48 with trace lines. The nondeterministic one is the old
bfb.30, which prints `$(getenv HOME)`; execute gives each run a fresh HOME.
The 40 only in the new corpus gave 40 ok, 37 with trace lines. From journal
717's 3,450, 70 and 2,487, that predicts 3,439 ok, 69 nondeterministic and
2,476 with trace lines: run 2 exactly.

Each of the three trace runs left 38 empty /tmp/sash.<hex> directories.
They are the leak
[sash-trace-execute-leaves-mkdtemp-dirs](../tasks/sash-trace-execute-leaves-mkdtemp-dirs.md)
records, and I removed them. With DG's approval, I also removed the older
litter journal 717 had left for him: 836 empty sash.<hex> directories from
December 7, 9 and 10, 3,530 /tmp/sash-trace.prog.* files, one
sash-trace.tnl-nb and one sash-trace.nbx_bin. My scratch directory,
/tmp/sbown, and run 2's set-aside corpus go after this commit.

Formatting, Clippy, totality and touched-function complexity pass at commit.

## Not exercised

The opt-in QEMU gate did not run, and neither did sash-trace's `controls`
target. sash-rt, sash-convert, sash-expand and sash-getopt are unchanged.

## Next

[refuse-overwrite-of-unresolved-taint](../tasks/refuse-overwrite-of-unresolved-taint.md),
which I announced as the next phase.
