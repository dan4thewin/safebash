title: "No exec where a capture reaches"
date: 2027-01-01

# No exec where a capture reaches

Change #8 of the thirteen RC blockers (journal 748): `q-exec-in-capture`.
DD139 rule 7 (the 11-08 ruling) refused a process-replacing `exec` in a
captured function and its callees, but nothing enforced it. At base
(2a71708c), `str x=$(f)` with `exec /bin/echo hi` in `f` replaced the
whole program. `before` printed, `hi` went into a capture that never
completed, and nothing after it ran (cap.36). DG replied to the brief:

> this is about preventing a footgun, rather than proving facts about
> program flow.  Can we simplify this to "exec must never appear in a
> function reached through capture"?  It also seems to me that an
> int-returning function must not exec either - doing so means it could
> never return an int.

and then:

> I did mean the process-replacing form; the redirection form and the
> explicit fork are still needed

## The rule

- **SB5118** (exec where capture reaches) is new. It refuses a
  process-replacing `exec PROGRAM` in any function that a capture reaches,
  in an integer function, and in any function an integer function reaches.
  DD139 rule 7, DD58 rule 10, DD55 rule 6 and DD86 state it.
- **Reach is structural.** A call counts wherever it is written: plainly,
  as a pipeline stage, as a background job, under a redirect, in a loop or
  in a branch (cap.105). A pipeline producer reaches through every stage
  (cap.106).
- **Roots.** The roots are every capture except `$(exec f …)`'s own call,
  and every integer function. An arithmetic call needs no edge, because the
  integer function is already a root. A value call and a capture of the
  integer are refused alike (cap.107).
- **What stays legal.**
  - `$(exec f …)`'s child may replace itself through any call, a
    background job's included (cap.109). A capture among that call's words
    is a capture of its own (cap.108).
  - fd-only `exec` is unaffected (cap.97).
  - A function that no capture or integer function reaches may still
    replace the process, as a job or in the foreground (cap.109).
  - An `exec` written directly in a top-level, EXIT or ERR list is in no
    function, so neither rule reaches it.

## My readings

These are recorded for veto in DD139's "DG's reachability ruling":
- "The explicit fork" is `$(exec f)`, so F2's allowance stands (cap.86).
- Pipeline stages and background jobs count, though they fork and their
  `exec` would replace only a child. So does a literal `exec PROGRAM &` in
  a reached function (cap.104).
- Integer functions are roots in their own right.
- The advice to isolate a captured call keeps the producer's `-` or `!`:
  `$(- exec f …)`, cap.79's spelling.

## The pass

The pass is `sash/src/validate/exec_reach.rs`. It runs in the structural
batch, beside SB5071.
- `Calls::take` records each function's call sites, wherever they are
  written, and the owner of each `exec PROGRAM`.
- A breadth-first walk from the roots gives each reached function one root
  and its shortest chain. Integer functions are entered first, in name
  order, then captures in source order.
- There is one diagnostic per `exec` site, located at the `exec`. The
  chain is shown when it has two or more entries.
- The advice to isolate the call appears only where the captured call is
  the producer's whole command. For a pipeline producer (cap.106) or an
  integer function (cap.107), the advice only removes the `exec`;
  `$(exec h)` of an integer function is SB4030 (cap.87).

`ir.rs` gains `producer_status_mark()`, and `producer_status_consumed()` now
delegates to it. The advice therefore reads the producer's `-` or `!` the
same way the status rules do.

## The message

The first wording said the `exec` "would replace the process collecting the
capture", or that the function "could not return its integer". Along a
forked edge, both are false. In `f | /bin/cat`, `f & - wait` or
`exec /bin/echo hi &`, the `exec` replaces only a child. Some rows asserted
those false sentences: cap.105's stage and job rows, and cap.107's
`f & - wait` chain. DG framed the rule as a footgun guard, not a proof about
flow, so the message now names what reaches the `exec` and states the rule:

> this `exec` is reached from the capture at 3:7 (`g` → `f`) — no function
> a capture reaches may replace its process (DD#139). Remove `exec` to run
> the command as a child, or isolate the call as `$(exec g …)`

An integer function's own `exec` reads "this `exec` is in integer function
`h`", and one reached from it reads "is reached from integer function `h`",
followed by DD58's reason. The wording is my choice, reported here. cap.104
gained the background row, `fn f { exec /bin/echo hi & }`. Base accepted it
and printed `after []`; see below.

## Masking

SB5118 reports with the structural batch, so a later pass's error in the
same program is not reached:
- The example in q-exec-terminates-integer-function now gives SB5118 at
  2:3. Base gave the transform's SB4037.
- cap.108's last program, under taint, gives SB5118 without SB5020. Without
  the `exec`, the same program gives SB5020 (an unattested inline
  capture). cap.108 runs it with `--no-taint`, where the `exec` is its only
  fault.

## Tasks

- `q-exec-in-capture` is done.
- `q-exec-terminates-integer-function` stays open, narrowed. DD58 rule 10
  makes its integer half moot. But `body_always_returns` still does not end
  a path at `exec`, and two SB4037 checks share it:
  - st1: predicate `fn s { exec /bin/true }` with `if s` gives the
    predicate SB4037. st2 adds an unreachable `return 0`, compiles and
    exits 0.
  - st4: a status function with no predicate use. With `int n=1`,
    `fn s { if (( n == 0 )) { return 1 }; exec /bin/true }` and `- s`, it
    gives "must supply its status result on every returning path". st5
    adds `return 0`, compiles and exits 0.
  - Option 3 extends rule 10's reason to status functions and predicates.
    It is my reading, not a ruling.
- st4's SB4037 repeats once per lowering.
  `bug-return-kind-errors-repeat-per-call` already owns that.
- The overlap with #9: `background-external-direct-exec` will refuse
  `exec cmd &` everywhere, and SB5118 already refuses it in a reached
  function. Both may fire, or one may mask the other. #9 should choose,
  and its task now says so.

## Found on the way: a job's text in `$(f)`

cap.104's background row printed `after []` on base. I expected `hi`.
The cause is not the `exec`. A job that `f` starts shares the in-process
capture's memfd, and the capture reads that memfd when `f` returns. Text
the job writes later is lost, in native and C. `$(exec f)` keeps it, as
bash does. The probes:
- j1, `fn f { /bin/echo hi & }`, gives `[]` in 20 of 20 runs. Under
  `$(exec f)` it gives `[hi]` in 20 of 20.
- j8, `/bin/echo one &` then `/bin/echo two`, gave three different texts
  in 20 runs.
- j9, a stage's job, gives `[]`. Under `$(exec f)` it gives `[x]`.
- The parent's later `wait` reaps a job `$(f)` started.

This is now
[bug-capture-loses-unwaited-job-text](../tasks/bug-capture-loses-unwaited-job-text.md).
I placed it at `rc: blocker`, under journal 748's criterion for a silently
wrong result on a plausible program. It carries a FLAG for DG with three
options:
1. collect every job's text, which needs a transport with an end, since a
   wait on the parent's own jobs misses j9;
2. refuse an unredirected job where an in-process capture reaches;
3. refuse every job there.

I recommend the first, since it changes no language. The sibling
[bug-job-redirect-holds-displaced-descriptor](../tasks/bug-job-redirect-holds-displaced-descriptor.md)
now links to it from its "Not this defect" note.

## Controls

- **Negative control.** On base, cap.104-108 are red and cap.109 is green.
  Re-run with the final spec texts, base again turned exactly cap.104-108
  red in native (TAP 155-159) and left cap.109 green.
- **Reversion stub.** Stubbing `check` to return no diagnostics turned
  exactly cap.104-108 red and left cap.109 green. The file was restored
  byte-identically. The stub ran before the message fix. A stub that emits
  nothing does not depend on the text.
- **misc.sh.** `plan=223`, and cap.36 is retired. Native: 223 passed.
  C: 202 passed, 21 skipped.
- **Gate.** `NEW=12 RETIRED=2 mk -p 1 gate` passed at rows
  9091691-9107630: 15940 checks, 8205 native and 7735 C. 15916 passed and
  24 C checks were skipped. Checked by identity, the 12 first-ever ids are
  cap.104-109 in both modes and the two retirements are cap.36 in both.
  There were no flips, failures or ghosts. Its `mk -p 1 test` phase passed
  325, 34 and 36 unit tests.
- After the gate I corrected cap.108's comment about `--no-taint`. The
  change is comment-only; `bash -n` and `mk -p 1 gate-static` pass.

## Docs

- DD139: rule 7, the status, the reachability ruling, and the message
  sentence.
- DD86.
- DD55: rule 6 and its enforcement paragraph.
- DD58: rule 10, and the paragraph that declares the integer half of
  q-exec-terminates-integer-function moot.
- GUIDE: the capture paragraph after rule 6.
