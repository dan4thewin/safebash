title: "Disposal before overwrite"
date: 2026-12-14

# Disposal before overwrite

On 2026-12-09, two of the trace augmentor's store notes showed corpus
programs reading a binding that an ordinary write had left tainted, as
DD#128 rule 9 then required. DG ruled that such writes should not exist:
"seems like there is no valid use for overwriting a tainted value outside of
the caught attest branch - it should be refused". He settled the exemptions
in the same conversation: "x=$(cmd) || x=default - OK; no to reacquiring; no
to discarded input - YAGNI (I think)". He accepted my two leanings, that a
forced read (`:!`) disposes of an acquisition and that a failed acquisition
leaves nothing to dispose of. He also kept count-only uses: "I think len-only
has valid use cases, so keep those as-is". After I measured the rule over
the suite's programs, he put it in the backlog as
[refuse-overwrite-of-unresolved-taint](../tasks/refuse-overwrite-of-unresolved-taint.md),
and [journal 718](718-counting-where-output-lands.md) named it as next.

While implementing it, I put two questions to him. The first was whether an
append over an undisposed acquisition counts; I recommended exempting pure
appends. The second was what a pipeline's failure edge disposes of. He
answered: "refuse appends, and capture-consistent".

DG made those design decisions. I implemented them, and made the choices
listed under "Decisions made without asking" for his veto. This entry closes
refuse-overwrite-of-unresolved-taint. It files
[rule9-disposal-precision-followups](../tasks/rule9-disposal-precision-followups.md)
for the two permissive residuals DD#128 now lists, and for a third gap I
could not demonstrate.

## The rule

DD#128 rule 9 now refuses (SB5114) any write over a successful acquisition
that nothing has disposed of, directly or through a helper. That covers
re-acquisition, assignment of any kind (appends included), declarations,
`unset`, reader and fill targets, and `for` binders. An acquisition is
disposed of by:
- resolution under rule 8;
- a forced read or `len` count of its binding;
- its own failure.

Disposal is not resolution: a write over disposed, unresolved taint
preserves the taint, as rule 9 said before. The DD's new section,
"Overwriting an undisposed acquisition", holds the detail and the residuals.

## Pending acquisitions

Rule 9 needed a distinction the checker did not have. `Tainted` recorded
which bindings hold unresolved taint, and who owns it, but not whether
anything had disposed of the acquisition. It now carries a third map,
`pending`, from a binding to what it still owes:
- `Pending::At(span)` is an acquisition at a source location. Acquiring
  replaces the set, so a re-acquisition owes only itself.
- `Pending::Incoming` is taint that arrived through a function's interface,
  for the input summaries below.

Disposal discharges a binding's pending set and leaves its taint alone:
- Resolution removes both.
- `consumed_names` collects a statement's forced reads, `(len x)` in
  arithmetic and the `len` command, through the shared expression and
  arithmetic walkers. `taint_statement_inputs` discharges them before the
  statement's own effect. Captures count, and so do forked stages and
  background jobs, whose disposals the parent adopts. So
  `while readline l { echo "${l:!}" | grep -q p … }` stays legal.
- A failure edge discharges what failed (next section).

`check_overwrite` runs before every write, from `taint_checked_assignment`,
`taint_declared_binding`, `taint_command` (reader and fill targets, and
`unset`) and `for_pass`. A pending binding is refused unless one of these
holds:
- it is `_`;
- it is a scratch binding;
- it is the subject of the caught attest whose failure branch this is.

The message names the acquisition: "acquired at L:C", "acquired here on an
earlier iteration" when a loop's back edge brought it, or "it arrived
unresolved" for a function's input. `--no-taint` suppresses SB5114 along
with the other taint diagnostics.

A helper's write over its caller's binding is refused at the call, as its
reads are. `summarise_input` already walked each body with one interface
input tainted. It now marks that input `Incoming` and keeps, in the summary,
any SB5114 that arises only in that walk. At a call whose actual is pending,
`relay_overwrites` reports it: "`reset`, called here with `line` undisposed
(acquired at 4:1), reports at 1:12: write to 'line' …" (dispose.14).
`TaintEffects.pending_flows` lists the outputs that still hold the input on
return, and `apply_summary_effects` rebuilds the caller's pending state from
them. So a helper that disposes of its input disposes of the caller's
acquisition too, on every continuing path.

## Failure edges

The task's probe kept a name-keyed list of fallbacks. A write was allowed on
the right of `||` if the left acquired that name, or in an `else` if the
condition did. I replaced the list with one path-sensitive rule: a
condition's failure edge discharges exactly the acquisitions whose failure
produced it. `taint_condition_step` discharges `failed_acquisitions(stmt)` on
its no-edge. That function is total over `StmtKind`:
- an assignment or command answers with what it writes;
- `Redirected` and `Suppressed` recurse into their body;
- a pipeline answers with its last stage, when that runs in this shell;
- every other kind answers with nothing. A group or declaration is never a
  condition (SB4027, SB4025), and an empty answer refuses more, never less.

`taint_condition` already composes the edges. Negation swaps them, and an
and-list's failure is the union of its operands' failures. So
`x=$(a) && y=$(b) || x=1` is refused, because `x=$(a)` may have succeeded
when `y=$(b)` failed (dispose.10). The name-keyed list would have accepted
it. It would also have left `x` owing after
`if x=$(cmd) { attest x … } else { x=d }`, refusing a later `x=other` that
the failure edge now permits.

A failure edge may resume from the step's entry state. `undisposed_entry`
restores only what the step had not disposed of before it could fail:
- a name the step left tainted but no longer owing was consumed by it;
- a name the step resolved keeps what it owed on entry, because a failed
  attest disposes of nothing.

So `attest l [[ … ]] || continue` leaves `l` owing, and the loop's next
`readline l` is refused (dispose.6). The repair is `|| { l=; continue; }`
(dispose.7).

## Two questions

The measurement had classed `argv x; argv x` (corpus c4a9bc46) as a dead
store. It is not: a filler appends (DD#131 rule 5). I asked DG whether an
append over an undisposed acquisition counts, and recommended exempting
pure appends. He chose to refuse them, so fillacc.37 and 86.65 now attest
each fill before the next.

My first pipeline rule disposed of a reader's acquisition on the pipeline's
failure only when every earlier stage was `-`-silenced. My reasoning was
that otherwise the reader might hold data from a production that
succeeded. Two probes undid that:
- a failed capture assigns its partial output, so
  `x=$(/bin/sh -c "echo partial; exit 3")` leaves `partial` in `x`;
- a failing producer still feeds the reader:
  `if /bin/sh -c "echo hi; exit 3" | readline x {…} else { echo "failed:${x:!}" }`
  prints `failed:hi`.

Whether data arrived does not distinguish the two. I offered a
capture-consistent rule instead: a failure edge disposes of what came from
the failed production. DG chose it. The reader cannot redirect its own input
(SB4022), so its data always came from the pipe. A negated reader stage
(`a | ! readline x`) disposes of nothing, since its success fails the
pipeline (dispose.11).

Under this rule pipeown.27, errmig.56 and convert.sh's 57.214 pass
unchanged; the silencing rule refused all three. 57.214 is sash-convert's
own output. The converter turns a `mapfile -t c < f.txt` in an `if`
condition inside a `for` loop into
`array c; if /usr/bin/tr "\n" "\0" < f.txt | read c`. On the pipeline's
failure path the silencing rule left `c` owing, so the next iteration's
`array c` was refused.

## Disposal order around a redirect

regexresult.44 was refused at first. It disposes of `trusted` with
`${trusted:!~}` in an argument, and its redirect target's capture calls a
helper that rewrites `trusted`. The generic `taint_statement_inputs` ran for
the whole `Redirected` statement, target captures included, before the
body's own inputs. So the helper's write came before the argument's
disposal, although DG ruled arguments first (DD#86, 2026-11-07).

I first added a peel for redirected calls inside `consumed_names`, then
reverted it: it duplicated `taint_redirected_call`'s peel, a private copy of
a shared walk. Instead, which I called option D, `taint_stmt_inner` skips the
generic inputs for a `Redirected` statement, and `taint_redirect_inputs`
runs them for the outer statement after the body's inputs. The order is:
1. the body's inputs;
2. the targets' captures and disposals;
3. the target reads;
4. the command.

dispose.15 pins the converse. With the forced read in the target and the
write in an argument's capture, `/bin/echo "$(setx)" > "${x:!?missing}"` is
refused; the prechange binary accepted it.

That uncovered a runtime defect, shared by native and C. A plain scalar
redirect target is read before the arguments' captures run, so
`/bin/echo "$(a)" > "${x:?m}"`, where `a` sets `x`, writes to the file `x`
named before. I added that evidence to
[q-stage-capture-redirect-order](../tasks/q-stage-capture-redirect-order.md),
which owns the order. Rule 9 analyses the order DG ruled, so there it can
only over-refuse.

## The cascade

A refused write over the whole binding discharges it, so the next write on
that path is not reported again (dispose.1). Arithmetic writes count as
whole writes: `(( n = 5 ))`, `(( n += 5 ))` and `(( n++ ))` each report
once. A refused append, cell write or cell unset replaces nothing, and
neither does a `for` binder on its loop's zero-trip path, so a later write
there is reported again.

## Rewrites

On the final build, 12 of the 3,647 programs harvested from the suite are
diagnosed differently from the prechange binary, comparing full stderr and
status. Ten compiled before and are now refused: eight spec fixtures, and
the tour's checker twice (the harvest holds one copy without its trailing
newline). The other two, errtaint.21 and errtaint.24, were already refused
and still compile under `--no-taint-cst`. Each now reports SB5114 before
the SB5067 it asserts. An earlier build, before the capture-consistent
edges, also refused pipeown.27 and errmig.56; S01 restores those edges and
turns both red. The build before the dead-code edits gives the same text
and status as the final build for all 3,647. Run between the prechange and
final builds, the same comparison reproduces the 12, so it can report a
difference.

I rewrote each refused spec to keep its claim and its id:
- fillacc.37 and 86.65 attest each fill before the next appends.
- pipeown.4: each nesting level disposes of its own line with
  `_="${b:!}"`. An inner loop can run zero times, and the outer `readline`
  would then overwrite an undisposed line.
- unsetkey.12 takes its index from `$(len a)`. The count disposes of `a`
  without resolving it, so the deletion is legal and `a` stays tainted.
- sigguard.12 adds a forced read after the kill. Disposal is not
  resolution, so its deferral claim still holds.
- adjpolicy.7's dead loop body becomes `{ break }`. Its condition,
  `x=$(/bin/echo dirty); break`, always leaves the loop, but the analysis
  checks the body as reached. There `{ x=clean }` writes over the
  condition's undisposed acquisition (SB5114 at 3:41). A body that does not
  write `x` is refused anyway, because it loops back to a second
  acquisition over the first (3:11, "acquired here on an earlier
  iteration"). `{ break }` does neither. This is one of DD#128's residuals.
- adjpolicy.9 adds `_="${x:!}"` before `continue 2`, which still carries
  taint to the outer header.
- outown.28 adds `_="${x:!}"` before the replacement, which must still drop
  the owner (see "Witnesses").

docs/tour/check.sb, which harness.sh compiles, was refused at 196:12. Each
fence's `output` was disposed of only when displayed, inside a conditional.
The checker now computes `shown` from `$output:!` after every run, whether
or not it displays it, and the display echoes `shown`. Its default output is
byte-identical, and `--render` gives 75 snippets with none mismatched.

Every rewritten spec stays green, so the gate predicts no flips.

## Witnesses

Journal 718 made a bare call a non-acquisition. outown.18, .19, .25 and .28
each ended with a bare `raw` call to keep `raw` shared, so after 718 they
pinned nothing: `raw` had one site. I found this while choosing outown.28's
rewrite. A probe stub that panics where `output_origins` builds a shared
origin fired on all four rewritten programs, and on none of HEAD's. Each
now ends with a second capture taken on trust, `str z=$(raw); echo "${z:!}"`,
as 718's own re-expressions did.

## Specs

taint.sh gains dispose.1-.19 (plan 577 → 596). Each refusal is pinned by
location, with the codes counted, so a co-fired diagnostic cannot stand in
for the rule. Each positive pins its output.
- .1: a plain write, reported once (the cascade);
- .2: appends, to a string and to a filled collection;
- .3: a second acquisition and a `for` binder;
- .4: a cell write, a cell unset and a whole-collection replacement;
- .5: a declaration that a loop re-executes;
- .6: the next `readline` after a failed attest's `|| continue`;
- .7: its repair, `|| { l=; continue; }`;
- .8: a capture's failure edge, after `||` and in an `else`;
- .9: a pipeline's failure edge, with the producer failing after the reader
  read;
- .10: the exact edges of `a && b` and `a; b`;
- .11: a negated reader stage, which disposes of nothing;
- .12: `:!` and `len`;
- .13: a `:!` in a forked stage;
- .14: three relays at the call: a global, a collection slot and an
  arithmetic call;
- .15: arguments before redirect targets;
- .16: `_`, and a scratch fill re-executed in a loop;
- .17: a scratch `for` binder;
- .18: a scratch cell write, refused by DD#131's SB5103 alone;
- .19: a forced read of one cell, which disposes of the whole binding.

The rewritten specs and the witness repairs keep their ids. The gate
therefore predicts 38 first-ever ids and no flips or retirements: 7,339
native and 7,029 C ids.

## Negative control

I ran taint.sh on the prechange binary, ba60e962's build. In both modes,
dispose.1-.6, .10, .11, .14 and .15 are red: every refusal. The positives
are green there, since each pins behaviour the change must keep; the stubs
below are their witnesses. With the final taint.sh, the prechange binary
passes the other 586 ids in each mode. That includes dispose.17-.19: it
already accepted the scratch `for` binder and the loop that force-reads a
cell, and refused the scratch cell write with SB5103 alone.

My first C-mode run of the new specs failed on the diagnostic prefix, which
I had copied from a native run. The assertions now begin at the location.

## Reversion controls

Two sets of stubs ran. Each stub was rebuilt into a separate target
directory, and the spec files ran standalone in both modes, without writing
to spec.db.

The first set checks the earlier fixes whose witnesses this change rewrote.
Each stub reverts one fix, and ran on its witness's file:

| stub | reverts | file | red |
|---|---|---|---|
| R1 | `phi_taint`'s reachability test (journal 568) | taint.sh | adjpolicy.9 |
| R1b | `loop_entry_fixpoint`'s probe depth (journal 562) | taint.sh | adjpolicy.9 |
| R7 | the while condition inside its loop frame (journal 562) | taint.sh | adjpolicy.7 |
| R2 | deferral at explicit checkpoints (journal 569) | terminal.sh | sigguard.2, .12 |
| R3 | deferral at backend polls (journal 569) | terminal.sh | sigguard.2, .3, .11, .12; migratea.22 |
| R4a | `Command::value_args`'s `unset` arm: a cell unset reads only its index | subscript.sh | unsetkey.12 |
| R4b | `SsaInst::reads`: a table delete does not read its table | subscript.sh | unsetkey.12 |
| R5 | `Tainted::replace` dropping origins (journal 561) | taint.sh | outown.28 |

Journal 569 recorded sigguard.1, .2 and .12 for R2, and sigguard.1-.3 and
.10-.12 for R3. The prechange binary gives my sets for both, so that drift
predates this change. R5 turned outown.28 red only after the witness repair.

The second set, a battery of 23 stubs, reverts one part of rule 9 each. Each
ran over 14 spec files: taint, pipe_functions, convert (native only),
capture_cond, err_attempt, terminal, signals, discard, scope, subscript,
fillers, regex, commands and errors. The modes agree throughout.

| stub | reverts | red |
|---|---|---|
| S01 | capture-consistent edges: a pipeline's failure disposes only behind `-`-silenced stages | dispose.9, pipeown.27, errmig.56; 57.214 |
| S02 | `failing_stage`'s negated-pipeline test | none (see "Dead code") |
| S03 | a condition step's failure-edge disposal | 19 ids, below |
| S04 | an attempt's failure-edge disposal | none (see "Dead code") |
| S05 | the rule | dispose.1-.6, .10, .11, .14, .15 |
| S06 | the relay at the call | dispose.14, .15 |
| S07 | disposal by `:!` and `len` | 25 ids, below |
| S08 | adopting a forked stage's disposals | dispose.13 |
| S09 | the caught attest's failure branch | 37 ids, below |
| S10 | the literal `_` test | none (see "Dead code") |
| S11 | the renamed `_` binders | dispose.16 |
| S12 | the scratch exemption | none here; dispose.17, .18 were written for it (see "Dead code") |
| S13 | the cascade | dispose.1 |
| S14 | a negated stage's empty answer | dispose.11 |
| S15 | the exact edge of `a && b` | dispose.10 |
| S16 | the exact edge of `a; b` | dispose.10 |
| S17 | option D's order | dispose.15, regexresult.44 |
| S18 | a failed attest disposing of nothing | dispose.6 |
| S19 | the declaration check | dispose.5 |
| S20 | the `for` check | dispose.3 |
| S21 | the assignment check | dispose.1-.4, .10, .11, .14, .15 |
| S22 | the command check | dispose.2, .4, .6 |
| S23 | a cell's `:!` disposing of the binding | none here; dispose.19 was written for it (see "Dead code") |

The three broad stubs show where rule 9 carries weight beyond its own specs:
- S03: dispose.8-.10; pipeown.1, .4, .16-.18, .27, .34 and errmig.56;
  57.214; dd101.1-.3 and .7; errtry.37 and errtaint.23; fillacc.4.
- S07: outown.28, .35, adjpolicy.9, dispose.12 and .13; pf.47, .48,
  pipeown.4, .44 and stgarg.18; 57.213-.215; lookup.38; errtry.13, .37 and
  errtaint.23; sigguard.12; unsetkey.12; regexresult.44; 14.37, 14.40,
  14.72, capext.16 and .17.
- S09: 24.13, 60.18, bfb.1-.6, div.3, div.13-.16, atlazy.4, .5, .7,
  atonce.1, gflow.32, adjresolve.12, .13 and dispose.7; h128.pipeown.26;
  lookup.51; migratea.9, .34, .36, errmig.8, .15-.17 and sigguard.2, .3,
  .8, .11, .15; regexvalid.9; 55.99.

Every refusal red on the prechange binary is red under at least one stub,
and every positive turns red under a stub of the part that keeps it legal.

## Dead code

Five stubs turned nothing red. A stub that changes no verdict has found
either a gap in the specs or code that cannot matter, so I traced each to
its producers before deciding.
- S02. `failing_stage` declined a negated pipeline, and none reaches it.
  `taint_condition` unwraps a single-stage pipeline, swapping the edges of
  `! cmd`, and SB4040, a parse rule, refuses `!` on a longer one. A negated
  reader stage, `a | ! readline x`, is a `Negated` statement, which disposes
  of nothing (dispose.11). If one ever arrived, deleting the test would be
  permissive, since a negated pipeline's failure edge is its reader's
  success. Declining is safe, but it answers a shape that cannot arise.
  Because SB4040 is a parse rule, a check here is orthogonal to it, not a
  copy of a gate, so the test is now an assertion, pinned by a
  `should_panic` unit test. With the assertion disarmed, that test fails.
  The same unwrap means the function's single-stage case never arises; I
  deleted it. In effect, the answer the function would now give there,
  nothing unless the stage is a reader, refuses more rather than less.
- S04. `taint_attempt` discharged an attempted assignment's acquisition on
  its failed path. That state reaches the program by one of two routes. In
  a condition step, `taint_condition_step` adds it to the failure edge and
  then discharges the step's own failed acquisitions, which include the
  assignment's name. Anywhere else, `merge_condition_failure` adds it to the
  success state, and the success state holds the same acquisition at the
  same site. A group operand is the same case: its failure edge starts from
  its success state and discharges nothing. A discharge only removes
  pending state, which nothing but rule 9 reads, so deleting one can only
  refuse more. I could not exclude one contrived corner, a clean buffer
  capture whose function acquires into the same global before it aborts;
  there too, the deletion can only refuse more. I deleted the discharge.
  Six ERR probes give the same verdicts and full diagnostic text on the
  binaries before and after it: an `if` attempt with an `else` write, with
  and without a forced read; `|| text=fallback`; a standalone
  `! text=$(…)` followed by a write (refused); a redirected attempt (refused
  first by SB4046); and a re-acquisition in a condition (refused).
- S10. `overwrite_exempt` tested the literal name `_` as well as the set of
  `_` binders. DD#98 renames every `_` binder, reader operands included,
  and `SourceNames::discards()` collects them all. The only production
  caller of `check_taint` passes the bound program, so the literal test is
  unreachable, and deleting it can only refuse more. I deleted it.
- S12. The scratch exemption is live. `restart_scratch` starts a new
  instance before the check for assignments, commands and declarations.
  `for_pass` checks its binder before restarting it, though, so only the
  exemption keeps a scratch `for` binder legal. Run with the arguments
  `q p`, `for _w in $(argv 1) { if attest _w [[ $_w == p ]] { echo "$_w" } }`
  prints `p`. Over a plain binder, rule 9 refuses the loop at the binder,
  and the prechange binary compiled its `|| continue` form (loopw under
  "Probes"). None of the 14 files has that shape. dispose.17 pins it.
  dispose.18 pins the claim DD#128 makes beside it, that SB5114 does not
  repeat SB5103 over a scratch cell write.
- S23. A forced read of one cell disposes of the whole binding, and the
  stub limits disposal to a whole-binding `:!`. It is live: run with `p`,
  `for i in 1 2 { argv v; echo "$i ${v[1]:!}" }` prints `1 p` and `2 p`,
  and under the stub the second iteration's `argv v` is SB5114 at 1:16.
  None of the 48 spec files depends on it, although their programs spell
  a cell's forced read 68 times. dispose.19 pins the choice, which is one
  of those listed for DG's veto, and DD#128 now states it.

I reran S01, S11 and S12, adjusted to the edited source, and S23 as it
stood, over all 48 spec files in both modes. Every result line accounts
for its file's full plan, so no file stopped early. S01 turned dispose.9,
pipeown.27, errmig.56 and, natively, 57.214 red, as it had over 14 files.
S11 turned dispose.16 red, S12 exactly dispose.17 and .18, and S23
nothing. Once dispose.19 was added, S23 turned exactly that id red in
taint.sh, in both modes.

## Probes

Beside the specs, I compiled these probes with the prechange and final
binaries, and ran each one that compiled:

| probe | prechange | final |
|---|---|---|
| partial | prints `failed:partial` | prints `failed:partial` |
| feed | prints `failed:hi` | prints `failed:hi` |
| redir | prints `w`, `fromword` | prints `w`, `fromword` |
| loc | SB5050 2:3 | SB5114 4:3 |
| slot | SB5065 1:8 | SB5114 5:3, SB5065 1:8 |
| ar, ar2, ar3 | SB4030 1:1 | SB5114 2:1 |
| app | prints `c` | SB5114 2:1, 3:1 |
| cell | prints `q` | SB5114 3:1, 4:1 |
| whole | prints `r` | SB5114 3:1 |
| unset | SB4030 2:1 | SB5114 2:1 |
| forx | SB5050 1:1 | SB5114 2:1, 3:1 |
| ap7orig | prints `clean` | SB5114 3:41 |
| ap7noop | prints `clean` | SB5114 3:11 |
| loopw | prints `p` | SB5114 1:1 |
| ifw | SB5089 1:22 | SB5114 1:1, SB5089 1:22 |
| lazy1, lazy3 | print `yes`, `b` | print `yes`, `b` |
| lazy2 | prints `1 q` | prints `1 q` |
| lazyctl1 | prints `set b` | SB5114 4:1 |
| lazyctl2 | prints `1 q` | SB5114 3:1 |
| exit1 | prints `done` | prints `done` |
| exitctl | prints `done` | SB5114 3:1 |

- partial and feed: the two probes under "Two questions". Each branches
  on a failed production, `x=$(/bin/sh -c "echo partial; exit 3")` or
  `/bin/sh -c "echo hi; exit 3" | readline x`, and its `else` prints
  `failed:${x:!}`.
- redir: the redirect-order defect. With `str x=start` and
  `fn a { x=fromword; echo w }`, `/bin/echo "$(a)" > "${x:?m}"` writes the
  file `start`.
- loc and slot: the masking examples under "Findings". slot calls
  `fn h { A=2 }` as `h =y` after `readline y`.
- ar, ar2 and ar3: `int n=$(/bin/echo 1)`, then `(( n = 5 ))`,
  `(( n += 5 ))` or `(( n++ ))`, then `n=6`. The arithmetic write is
  reported once, and the prechange binary's SB4030 for the `int` capture is
  masked.
- app, cell and whole: an acquisition, then an append (`x+=b`), a cell
  write (`a[0]=z`) or a whole write (`a=(q)`), then a whole write. Only the
  first whole write discharges.
- unset and forx: an acquisition, then `unset x` or `for x in 1 2 { : }`,
  then `x=c`. The whole `unset` discharges; the binder does not, on its
  loop's zero-trip path.
- ap7orig and ap7noop: adjpolicy.7's original program, and its body
  replaced by `{ _=1 }`.
- loopw and ifw: dispose.17's loop over a plain binder `w`, run with
  `q p`. loopw is `attest w [[ $w == p ]] || continue; echo "$w"`, a form
  a scratch may not use (SB5107). ifw is dispose.17's own `if attest` form,
  which over a plain binder also lacks a required failure branch (SB5089).
- lazy1 to lazyctl2: the programs in
  [rule9-disposal-precision-followups](../tasks/rule9-disposal-precision-followups.md),
  lazy2 and lazyctl2 run with one argument. The controls drop the lazy
  operand.
- exit1 and exitctl: that task's EXIT program, and the same write in main.

The S04 probes compare the builds before and after the deletion; they are
under "Dead code".

## Findings

- SB5114 masks later passes. It belongs to the semantic batch, which stops
  before them, so a refused program no longer reports their codes. A dead
  store, `fn f { str y; readline y; y=1; echo done }`, was SB5050 and is now
  SB5114 at the write. An `int` capture's SB4030 is masked the same way.
  Codes from the same batch still appear: a slot write over an undisposed
  fill reports SB5065 beside SB5114. No spec asserted a masked code on a
  newly refused program.
- The task's measurement was wrong in two places. It counted
  `argv x; argv x` as a dead store, and it put docs/tour/check.sb in class
  A, legal through `:!`. Path-sensitivity refuses check.sb, because its
  only `:!` was inside the branch that displays output. The task's
  conclusion, "about 13 sites, all spec fixtures, would be refused; no real
  script is", is therefore false: the tour's checker is a real script, and
  it needed the rewrite above.
- The runtime reads a scalar redirect target before the arguments'
  captures, against DG's ruling (above).
- The silencing rule would have refused sash-convert's own output (57.214).
  Capture-consistent edges accept it with no converter change.
- The trace augmentor cannot trace a fallback written in the `else` of a
  failed capture or pipeline reader. The fallback keeps the acquisition's
  taint until the attest after the `if`, the only adjacent place: inside
  the `else`, the attest is SB5088. The store note ending the `else` reads
  the fallback plainly, so the augmented program is SB5020. A fallback
  after `||` gets no note, being part of a list. The prechange compiler
  refuses dispose.8's and .9's augmented programs identically, so this
  predates rule 9. The new positives only brought the idiom into the
  corpus, where they are its only instances. As I read DG's 2026-12-09
  ruling, a note that exposes such taint is deliberate, so I listed both
  as known exceptions. As I see it, every traced program that writes a
  fallback in an `else` this way will need one too.

## DDs, docs and tasks

- DD#128: rule 9 in the rule list, and the new section "Overwriting an
  undisposed acquisition (rule 9)", with the disposals, the failure edges,
  the exemptions, the cascade and four residuals. §3's example of an
  ordinary write over an acquisition, `v=known`, is now marked as refused
  (SB5114), ahead of the read it used to illustrate.
- DD#121, DD#127 and DD#91: where they said an ordinary write preserves
  taint, they now say a write over an undisposed acquisition is refused.
  DD#127 adds how a helper's disposal and writes reach its caller. DD#91
  adds that a forced read disposes of its binding's acquisition.
- docs/GUIDE.md, docs/REVIEW.md's checklist, docs/SPEC-outline.md and
  AGENTS.md's taint paragraph.
- sash-trace/tests/known-exceptions.list: adjpolicy.7's old program
  (876fda68) is gone, since it is now refused. regexresult.44's (60f8367c)
  stays an exception, and its comment now explains it through disposal.
  dispose.8's and .9's programs (97fd7688 and 594bd3dc) are new exceptions
  of the same kind (see "Findings").
- Tasks: the closure of refuse-overwrite-of-unresolved-taint, the new
  rule9-disposal-precision-followups, and the dated evidence in
  q-stage-capture-redirect-order.

## Decisions made without asking

Each is reported for DG's veto.

The rule's semantics:
- a failed attest disposes of nothing;
- every write kind counts: `unset`, arithmetic, cell and fill writes and
  declarations, as well as assignments, `for` binders and re-acquisitions;
- exact failure edges, composed through `taint_condition`, in place of the
  probe's name-keyed fallbacks;
- an empty answer for the statement kinds that never fail an edge, which
  refuses more rather than less;
- `undisposed_entry`'s rule for what a failure edge restores;
- a cell's or splat's `:!` disposes of the whole binding;
- forked stages and background jobs dispose of what they consume;
- disposal is statement-granular, so a `:!` in a lazily evaluated operand
  disposes even when skipped (a residual);
- a function's own taint stranded by an abort path gets no pending state (a
  gap, filed);
- `strlen` takes a value, not a name, so only its argument's `:!` disposes;
- SB5114 masks later passes, and `--no-taint` suppresses it.

Diagnostics and implementation:
- the relay at the call, and the SB5114 wording;
- option D's order, after reverting a peel that forked a shared walk;
- the cascade.

Dead code: the S02 assertion, the S04 and S10 deletions, and dispose.17 and
.18 for S12.

Specs, docs and tasks:
- rewritten specs keep their ids, so the gate predicts no flips;
- the `dispose.N` prefix;
- check.sb's `shown`;
- the residuals task and its priority, P3;
- the known-exceptions update, including dispose.8 and .9 as new
  exceptions rather than a change to the augmentor or to rule 9;
- closing the task in this commit.

## Corrections and lapses

- I told DG that the measurement's `argv x; argv x` was a dead store. A
  filler appends, so it is not; that error is what raised the appends
  question.
- I first said the tour was unaffected. harness.sh compiles check.sb, which
  was refused.
- My DD#128 draft's examples included two illegal programs (SB4053 and
  SB4023), and its residual example `${y:-${x:!}}` was illegal too (SB4070).
- The draft also said each acquisition is reported once. That holds only
  for whole-binding writes (the cascade), and I had first assumed
  arithmetic writes keep the binding pending. They discharge it.
- Journal 718's bare-call change blinded outown.18, .19, .25 and .28, and I
  did not notice at the time.
- My first C-mode run failed on a native diagnostic prefix.
- I under-predicted S03's and S09's red sets. Both are much broader than
  the dispose specs.
- The battery ran 14 files, not the suite. No-red results over 14 files do
  not show code is dead; the construction arguments above do, and the
  adjusted stubs ran over all 48.
- I first planned to skip the trace campaign, although this change alters
  which programs compile. When I ran it, I predicted three known exceptions
  refused, and run 1 refused five: I had not foreseen that a store note
  after an `else` fallback would read the fallback's kept taint. My first
  account of it also blamed the `||` form, which gets no note.
- The residuals task's first draft placed the generator gap on a normal
  return. SB5067 refuses that at the definition; only an abort path can
  strand a function's own taint.

## Evidence

The gate ran as `NEW=38 FLIPS=0 RETIRED=0 mk -p 1 gate` on the 18:55:55
build. I rebuilt after the battery, and the binary is byte-identical to the
one the battery started from, so the battery's restore was exact. The
gate's rows record ba60e962, since the change was not yet committed.
- `mk -p 1 test` passed: units 317/27/34, journal 718's plus
  `failing_stage`'s `should_panic` test, with regex 152/152, the runtime
  ABI controls, sash-getopt's 5, and the spec-gate and QEMU bridge
  controls.
- The static checks were clean, including the SB census in both
  directions.
- The plan sums are 7,339 native and 7,029 C, 14,368 in all.
- The sweep took 402 seconds and covered rowids 8,339,678-8,354,045:
  14,368 rows and as many distinct ids. 14,346 passed and 22 were skipped,
  with no failures, plan mismatches or ghosts.
- It recorded 38 first-ever ids, dispose.1-.19 in each mode, and no flips
  or retirements, each as predicted. The comparison controls pass, and the
  historical cross-check still counts 230.

Before the gate, formatting, Clippy with `-D warnings`, and the totality
gate were clean. The hook's complexity query, applied to every uncommitted
compiler hunk, refused nothing. The highest touched score is
`taint_stmt_inner`'s, cc 18 and cog 2, a dispatcher.

sash-trace's campaign ran twice on the final build. I set aside journal
718's run 3 corpus, which describes its commit, and harvested afresh with
`mk -p 1 corpus`: 3,520 programs exported, and 135 more need options.
- Run 1 failed at the trace compilations. Besides the three listed
  exceptions, it refused dispose.8's and dispose.9's augmented programs
  with SB5020 (see "Findings"). I listed both as known exceptions.
- Run 2 passed `mk -p 1 test`: format and Clippy, the CLI controls 10/10,
  3,520 round trips, and 3,515 trace compilations, with the five known
  exceptions refused. Execute gave 3,446 ok, 69 nondeterministic and five
  augmented-build, and 2,482 programs have trace lines.

Against 718's corpus:
- 3,474 IR files and 3,597 sources are byte-identical. The tour's check.sb
  changed in place.
- 30 sources pair once their per-harvest directory is normalized, 25 of
  them exported. Seven more differ only in `run_sash_vanish`'s PID.
- 12 exported programs are gone, each replaced by its rewrite: the eight
  newly refused fixtures and the checker's copy without its trailing
  newline (see "Rewrites"), and outown.18, .19 and .25 (see "Witnesses").
- The other eight new programs are the dispose positives that compile:
  .7, .8, .9, .12, .13, .16, .17 and .19.
- That gives 3,512 - 12 + 20 = 3,520. The 135 that need options are the
  same programs, errtaint.21 and .24 among them.

On execution, the same-named programs and the paired variants match 718's
results one for one, trace counts included. Of the 12 gone programs, ten
gave ok, nine with trace lines; the checker's copy was nondeterministic,
and adjpolicy.7's old program augmented-build, its former exception. The 20
new ones gave 17 ok, 15 with trace lines, the checker's copy
nondeterministic again, and dispose.8's and .9's augmented-build. From
718's 3,439, 69, four and 2,476, that predicts 3,446 ok, 69
nondeterministic, five augmented-build and 2,482 with trace lines: run 2
exactly. adjpolicy.7's rewrite traces, with four notes.

Run 2 left 38 empty /tmp/sash.<hex> directories, the leak
[sash-trace-execute-leaves-mkdtemp-dirs](../tasks/sash-trace-execute-leaves-mkdtemp-dirs.md)
records, and I removed them. Run 1 stopped before execute and left none.

## Not exercised

The opt-in QEMU gate did not run, and neither did sash-trace's `controls`
target. sash-rt, sash-convert, sash-expand and sash-getopt are unchanged.

## Next

The branch is ready for DG's review and the merge to main. After the merge,
[bug-stdin-alias-read-evades-output-ownership](../tasks/bug-stdin-alias-read-evades-output-ownership.md),
the regression journal 718 recorded, which DG deferred until then.

## Merged to main, 2026-12-14

Session 80958ae7 had left an uncommitted peel P1 patch in main's worktree,
and that patch conflicts with DD139. DG chose to preserve it on a branch and
fast-forward main, which had not moved since `755ab7be`. Before acting I
confirmed that the session had shut down, and that its files had not changed
since 2026-12-12. The patch and its untracked `spec/peel.sh` are on
`peel-wip-80958ae7` at `924a3957`. I made that commit with `git commit-tree`,
so no hooks ran on it. I checked it byte for byte against the worktree before
clearing those four paths. Main then fast-forwarded from `755ab7be` to
`457da06f`. [The peel task](../tasks/bug-peel-family-classifiers.md) records
the patch, its 34 specs measured on this tree, and a port.

Main's worktree keeps its own spec.db, last swept at `d23625f9`. The branch's
last sweep produced exactly this tree's 14,368 ids, the plan sum, so I
predicted main's gate from the two databases:
- 366 ids first ran on the branch.
- 428 ids (214 per mode) are in main's registry, and the branch's own sweeps
  had already retired every one of them.
- No id's last status differs between the two.

`NEW=366 RETIRED=428 FLIPS=0 mk -p 1 gate` then passed in main's worktree. The
sweep holds rowids 8239240-8253607 at `457da06f`: 14,346 passing, 22 skipped
and none failing. It had no ghosts, and both comparison controls passed. The
unit tests pass 317/27/34 there too.

DG then had me push main and drop the branch's worktree. That worktree's
spec.db held the only copy of the sweeps that journals 714-719 cite by rowid.
It was seeded from main's at rowid 8,239,239 (journal 714), so its rows
8,239,240-8,354,045 have no counterpart in main's database. There, the same
numbers begin with the gate above. Before removing the worktree, I kept an
independent `.backup` of that database, compressed with zstd, at
`/home/dg/.copilot/session-state/3aa7d418-b532-4435-a433-23cc457c36a9/files/spec-safebash-tmp-457da06f.db.zst`.
Its 114,806 branch rows match the source, rowids included, and `zstd -d`
restores the backup byte for byte. The merged `safebash-tmp` branch went
with the worktree.

The deferred
[stdin-alias regression](../tasks/bug-stdin-alias-read-evades-output-ownership.md)
is now due. Its task FLAGs four options for DG.
