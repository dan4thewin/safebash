title: "No job holds a reached capture"
date: 2027-01-01

# No job holds a reached capture

Journal 755 found that an in-process `$(f)` loses what a job `f` started
writes after `f` returns: the capture reads its memfd then, without
waiting for the job. That became
[bug-capture-loses-unwaited-job-text](../tasks/bug-capture-loses-unwaited-job-text.md),
an RC blocker, with a FLAG and three options:
1. collect every job's text;
2. refuse an unredirected job where an in-process capture reaches;
3. refuse every job there.

I recommended the first. DG replied:

> 2

## The rule

- **SB5119** (job holding a reached capture) is new. It refuses a
  background job that can still write to the capture, in every function an
  in-process capture reaches through its producer or through the value
  calls among its operands. DD139 rule 8 states it.
- **A `wait` does not excuse it.** cap.92's waited shape worked, and it is
  now refused (the brief's option 2 said so).
- **Reach is SB5118's structural reach.** A call counts as a middle stage,
  as a job, under a redirect, or in a branch that never runs (cap.111).
- **What stays legal.**
  - A job redirected away from the capture: `>FILE`, `>/dev/null`, `>&2`,
    or a pipeline whose last stage is redirected (cap.113).
  - A job in `$(exec f)`'s child, whose pipe stays open until the job
    closes it, so the text is collected (cap.114). So is a job in an
    integer function that no capture reaches, a job in a function no
    capture reaches, and a top-level job.
- The runtime is unchanged.

## My readings

These are recorded for veto in DD139's "DG's job ruling":
- "Unredirected" means that the job can still write to the capture,
  judged by SB4075's walker from the capture's fd 1.
  - A pipeline job is judged by its last stage.
  - Descriptors apply in the order written, so `2>&1 >/dev/null` holds the
    capture.
  - A list job and `(( … )) &` are refused without looking inside.
- A job counts wherever its function is reached, as with SB5118, even
  under `f >/dev/null`. That over-refuses; the structural framing accepts
  the cost, as SB5118 does.
- Integer functions count only where a capture reaches them. Unlike an
  `exec`, a job in one called outside any capture writes where the program
  does (cap.114).
- A capture's operands run in this process with the capture in place, so a
  value call among them is reached (cap.112). `$(exec f …)`'s call and
  operands run in the child and are exempt.
- `exec PROGRAM &` in a reached function draws both SB5118 and SB5119
  (cap.104 keeps only SB5118 by redirecting its row).

## The pass

SB5119 shares SB5118's search in `sash/src/validate/exec_reach.rs`:
- The breadth-first reach is now generic over its root. SB5118 starts it
  from `exec_roots` (integer functions, then captures); SB5119 starts it
  from `capture_roots` alone.
- `job` records a `Fault::Job` for a `&` list whose left side passes
  `stmt_can_write_capture` from fd 1, SB4075's walker.
- `mark` decides which capture a call belongs to. A `$( … )` that is a
  value call or a value intrinsic (`$(g …)` of an integer function,
  `$(strlen …)`) evaluates its operands where it stands, so its calls take
  the enclosing statement's mark. `resolve.rs` gains `in_place_command`
  for that decision, factored out of `substitution_value_calls`, so the
  two cannot drift.
- One diagnostic per job site, located at the job, naming the capture's
  position and, for two or more entries, the chain.
- The advice to isolate the call appears only where the captured call is
  the producer's whole command, as with SB5118. For a pipeline producer
  the redirect advice stands alone.

SB5119 reports with SB5118 in the structural batch, so journal 755's
masking note applies to it unchanged.

## The message

j9 renders as:

> this background job is reached from the capture at 3:7 (`f` → `h`) — a
> capture reads its text when its producer finishes, without waiting for
> the job, so what the job writes after that is lost (DD#139). Redirect the
> job's output away from the capture (`>FILE`, `>&2`), or isolate the call
> as `$(exec f …)`, which collects it

The wording is mine, reported here.

## Probes

- **Journal 755's j-probes.** j1, j4 (a job then `/bin/sleep 0.3`), j5 (a
  job calling a builtin echo), j7 (`/bin/true &` and an arithmetic `wait`),
  j8 and j9 each draw exactly one SB5119. j9 names `f` → `h`.
- **Readings.** Nine legal shapes compile: both fds redirected,
  `/dev/null`, `$(exec f)`, an integer function's job in an isolated
  operand, integer functions called at top level by value and in
  arithmetic, a pipeline with a redirected last stage, stderr, and a
  top-level job. Eleven refused shapes draw one SB5119 each:
  - a capture in an EXIT handler;
  - an integer function called in a capture's argument, as a value
    argument, in a sexpr, or by value in a captured function;
  - `$(- f)`, whose advice keeps the mark: `$(- exec f …)`;
  - a list job;
  - a first-stage-only redirect;
  - a suppressed `- cmd &`;
  - `2>&1 >/dev/null`;
  - `exec /bin/echo hi &`, which also draws SB5118.
- **Corpus.** The 4014 programs of the 2026-12-30 trace corpus (spec
  programs, tour and sash-cpp fixtures), compiled by base (112bc402) and
  by the new binary, compared on full diagnostic text. Exactly three
  differ, each gaining one SB5119: cap.92's old waited job, cap.99's old
  `/bin/true &`, and the pre-fix `capture-jobs.sb`.

## Specs

`spec/misc.sh`, `plan` 223 → 228:
- cap.92: the waited shape is refused; `$(exec g)` of the same function
  gives `[hi\nafter]`.
- cap.99: its in-process job is redirected (`/bin/true >/dev/null &`); the
  parent's `wait` still reaps it.
- cap.104: the background row is `exec /bin/echo hi >/dev/null &`, so only
  SB5118 fires.
- cap.105: the job row is `f >&2 & - wait`.
- cap.110: six kinds of job refused.
- cap.111: reached through a call, a pipeline stage, a branch and a loop.
  A pipeline producer gets no isolate advice.
- cap.112: integer functions reached by value and in arithmetic, and
  through a capture's operands.
- cap.113: legal redirected jobs, including
  `while (( (wait) > 0 )) { : }` with rerr `two`.
- cap.114: an integer function that no capture reaches; `$(exec f)`
  collects late text; an isolated operand's job.

## sash-cpp: the slice test was already red

`mk -p 1 slice-test` compiles `sash-cpp/tests/generated/*.sb` with the live
`sash`. Two of those fixtures, `exec-contexts.sb` and `exec-failure.sb`,
had an integer exec route, which SB5118 refuses under DD58 rule 10. So
112bc402 broke the slice test, and nothing noticed: journal 751 was the
last to run it.
- Both fixtures lose the integer route and `replace_int`, and
  `generated.py` drops `"integer"` from its two exec route lists.
- `capture-jobs.sb`'s job, which SB5119 now refuses, writes to
  `later.txt`, read back with `/bin/cat`.
- The slice test passes: fmt and clippy clean, 106 runtime checks, 244
  native shared-contract, 313 consumer boundary, 4 regex validator I/O and
  245 generated C++. Journal 751 had 246, 313, 4 and 247. The two fewer
  are the removed integer routes.
- The C++ `StdoutCapture::finish()` (`sash-cpp/src/platform_posix.cpp`)
  also reads its storage when the function returns, without waiting for
  jobs. SB5119 covers it, since the transpiler consumes validated IR.

`AGENTS.md` now says to run `slice-test` after a new refusal or IR change.
That SOP change is mine, reported here.

## sash-trace

A fresh `mk -p 1 corpus` took 195 s and exported 3884 programs; 152 more
need options the plain export does not supply. `mk -p 1 test` then passed
in 70 s:
- cli: 10 ok;
- roundtrip: 3884;
- compile: 3878, plus the 6 allowed exceptions;
- execute: 3805 ok, 73 nondeterministic, and the same 6 allowed.

Journal 751 had 3862, 3856 and 3783, so the corpus has grown by 22
programs since. No known exception changed.

## Tour

`target/tour/check` passes: 75 snippets, none mismatched. `mk -p 1 tour`
stops only at its interactive presenterm step ("No such device").

## Found on the way

- **Aliased descriptors.** The walker starts from fd 1, so a job that
  reaches the capture through another descriptor passes and still loses
  text: `cmd >&2 &` under `$(f 2>&1)`, an `exec 3>&1` alias, or
  `>/dev/stdout` (probes a1-a4).
  [bug-sb5119-misses-aliased-capture-descriptors](../tasks/bug-sb5119-misses-aliased-capture-descriptors.md)
  owns it at `rc: blocker`, with a FLAG: walk every aliased descriptor,
  require fd 1 and fd 2 both to go to a file or be closed, or collect every
  job's text. I have no recommendation.
- **`/dev/stdout` truncates the capture**, even without a job. The memfd
  is an ordinary file, so `>/dev/stdout` truncates what the capture holds,
  and a later write through fd 1 leaves NUL bytes. Native and C agree; an
  external capture (a pipe, t7) is correct.
  [bug-dev-stdout-truncates-capture](../tasks/bug-dev-stdout-truncates-capture.md)
  owns it at `rc: blocker`, with a FLAG: a piped capture with a forked
  reader, a memfd sealed against shrinking, or refusing the path
  spellings. I recommend sealing.
- **`$!` is moot.** The bug's third gate named `$!`, but SB5094 makes it
  readable only right after the statement that starts the job, so it
  cannot name a job `$(f)` started.

## Tasks

- `bug-capture-loses-unwaited-job-text` is done; its gates are narrowed
  to what landed, and its Done section points to both new tasks.
- `bug-job-redirect-holds-displaced-descriptor`'s "Not this defect" note
  cites SB5119 and rule 8.
- The two new tasks above.

## Controls

- **Negative control.** On base, exactly cap.92 and cap.110-112 are red
  (TAP 147 and 161-163): 224 of 228 pass. cap.113 and cap.114 are legal
  shapes, and cap.99, cap.104 and cap.105 now redirect their jobs, so base
  passes them.
- **Reversion stub.** With SB5119 never raised, the same four turn red.
  The file was restored byte-identically and rebuilt.
- **misc.sh.** Native: 228 passed. C: 207 passed, 21 skipped.
- **Units.** `mk -p 1 test` passed 325, 34 and 36.
- **Gate.** `NEW=10 mk -p 1 gate` passed at rows 9107631-9123580: 15950
  checks, 8210 native and 7740 C. 15926 passed and 24 C checks were
  skipped. Checked by identity, the 10 first-ever ids are cap.110-114 in
  both modes. There were no flips, retirements, failures or ghosts. Its
  `mk -p 1 test` phase passed 325, 34 and 36 unit tests.
- **Complexity.** The pre-commit gate then refused `visit` at cc 10 and
  cog 8, against 3× the means (10.44 and 4.05). I split it into
  `mark_captures`, `value_calls` and `job` (cc/cog 3/2, 4/1 and 3/2;
  `visit` 3/2). Behaviour is unchanged: the binaries before and after the
  split agree on exit status and full diagnostic text for 4244 programs
  (the fresh corpus, the probes and the sash-cpp fixtures), 191 of them
  refusals. A first run that differed only by output file name showed that
  the comparison can fail.
- **Re-gate.** `NEW=0 mk -p 1 gate` on the split passed at rows
  9123581-9139530: 15950 checks, 15926 passed and 24 C checks skipped.
  There were no new ids, flips, retirements, failures or ghosts. Units
  passed 325, 34 and 36.

## Docs

- DD139: rule 8, the status, rule 6's note on waiting, and the new "DG's
  job ruling".
- GUIDE: the capture paragraph after SB5118.
- AGENTS.md: the slice-test note.
- status.md: Focus, the RC list and the bug census.

## DG's ruling on the two flags

After c73c8245 landed, DG ruled on both FLAGs from "Found on the way":

> I'm satisfied that SB5119 addresses the unintentional case; fd dups and special devices are out of scope

- `bug-sb5119-misses-aliased-capture-descriptors` and
  `bug-dev-stdout-truncates-capture` are closed as `wontfix`, and the
  runtime is unchanged.
- DD139 rule 8 now states the scope. Its status, job ruling and task list
  record the closures.
- status.md: 14 blockers and 68 open bugs.
