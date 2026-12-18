title: "The call that runs apart"
date: 2026-12-18

# The call that runs apart

On 2026-12-18 DG asked:

> work on capture-exec-fork.md and loop-binder-element-type.md

Both tasks implement accepted decisions, so neither needed a new ruling.
DG accepted DD#134 on 2026-11-13: "yes to loop var takes type". DD#139's
rule 6 is his proposal of 2026-12-13:

> say x=$(exec f) where f must be a function and the exec is an explicit
> fork/exec (thus subshell equivalent)

On 2026-12-13 he ruled its two open forks: "F2 allow; F3 reject". F2 lets
`exec PROGRAM` replace the forked child; F3 refuses an integer function.

DD#134 landed first, as `a63493ff`. The capture work follows it. The
choices the tasks left to me are listed under "Decisions made without
asking", for DG's veto. One of them, whether the child waits for its jobs,
the task asked me to bring to him with the implementation.

## Loop binders take their element type

Before, `int array a=(1 2); for v in @a { (( s += v )) }` drew SB4030
("bare string `v` in arithmetic"), at top level and through a slot `@A`. A
loop binder was always a string.

Now the checker's `iterated_collection` recognises three headers: `@a`,
the vouched `@{a:!}` and a slot `@A`. For those it types the binder at the
collection's element type, and `CheckedTypes` carries that type to
lowering, which does not infer it again. A slot takes the element type
from the function's signature, including a forwarded slot. A slot that
nothing constrains stays a string, as it already was. Word lists,
`$(keys …)`, readers, `argv` and `@args` still bind strings (rule 4).

Each table cell read in SSA (`TableValue`) now carries whether its
collection's cells are ints. Both backends read an int binder's cell raw through
`sash_table_cell`, the reader DD#76 already used for an int-to-int cell
copy, instead of a string round trip. `ssa.rs`'s
`table_value_in_wrong_context` makes a read that reaches the other context
an ICE in either direction, in both backends. Two unit tests pin it, one
per backend.

An existing binder of the other type is SB4030 at the collection word. The
message names the binder and the repair:

> cannot bind int elements of `a` to string loop variable `v` — a
> collection loop binds each element as `v=${a[K]}` does, and a variable
> does not change type (DD#134); a loop header cannot convert, so iterate
> with a fresh variable `VAR` and convert it in the body: `v="$VAR"`

The other direction ends with `` `v=$(( ${VAR:-0} ))` or
`v=$(( ${VAR:?msg} ))` ``.

Taint holds by construction. Readers and argv cannot fill an int
collection (SB4030), and no other tainted value can enter one (SB5021), so
an int binder is always clean. 134.5 covers the vouched header.

The C++ consumer needed no change. Its `for_loop` checks the binder
against the retained `for_bindings` type, and `for_values` returns the
element scalar, which an int binder must match. The
tour's "Passing collections" slide now uses `(( sum += v ))`, and
`mk tour-doc` checked its 75 snippets with no mismatch.

During a native sweep, a wrapper compiled every spec program containing a
collection loop with both the base and the new binary, and compared their
exit status and full diagnostic text. The only difference was 86.40's
program, which already refused an `int` binder over a string array and
now does so with the new SB4030 text. The gate recorded no flips.

## `$(exec f)`

### Representation

`capture::convert` builds each capture's `Producer`. For `$(exec f ARGS…)`
its new step `take_isolation` rewrites the command beneath the producer's
marks and redirect to the ordinary call `f ARGS…`, and keeps the removed
`exec` word in `Producer.isolation`. Every later pass therefore sees an
ordinary call to `f`, and the word's presence is what says the call runs
in a forked child. I chose this over teaching each pass to look through an
`exec` head. Command resolution, binding resolution, the type checker, the
taint walk and the census all handle a call already, and a missed pass
would see a builtin `exec` it should never meet.

`take_isolation` declines rather than asserting when the operand is not a
literal name. Rule 7's SB5113 already refuses a non-function operand on
the same AST, so an assert there would only repeat it. `assert_producer`,
which both `Producer` constructors call, ICEs on an `exec` head that
survives conversion. Two unit tests pin the pair:
`isolation_rewrites_to_the_call_and_back` (four spellings) and
`producer_refuses_a_surviving_exec_head`.

`--emit-ir` writes the producer as authored. `Producer::written()` puts
the `exec` word back, so the JSON's command is `exec f ARGS…`. The format
is now version 11. Its one addition is `/facts/isolated_captures`, the
sorted ids of the isolated captures' `command_substitution` expressions.
The `operations` fact at that command
names `f`, because the checker saw a call to `f`. A `collection_calls`
position counts the call's own arguments, not the `exec` word. docs/IR.md
records both.

### Lowering

`capture_isolated_into` lowers the call as the one stage of a capturing
pipeline. It is a function stage, which is always forked
(`build_function_pipeline_stage`). Its operands are therefore evaluated in
the child, as a forked stage's are (DD#122 rule 3). The child runs `f` with
stdout on the pipe and exits through the stage's ordinary `ChildExit`,
with `f`'s status, or 0 for a void `f`. `sash_shutdown` waits for nothing
and runs no EXIT or ERR. The parent drains the pipe before it reaps, and
reaps the child privately, so `$!`, `getcpid`, `waitstatus` and `wait`
never see it. cap.94 pins `wait`. Reading `$!`, `$(getcpid)` or
`$(waitstatus)` right after the capture is SB5094, the existing rule that
they read only what the immediately preceding statement backgrounded or
reaped; probed, not pinned.

`Producer::value_command` returns `None` for an isolated call. The capture
never resolves as a value builtin, so its text is always output read from
the pipe.

### Status

The pipeline is checked unless the status is consumed: by the producer's
`-` or `!`, by a capture condition, or by an enclosing `-`, as in
`- x=$(exec f)` (probed in native and C, not pinned). A failing
child aborts the parent with the call named, as an external capture
would. `-` discards the check and leaves the status in `$?`, as
`$(- /bin/false)` does. That includes a void `f`, without the SB4076 that
`$(- f)` draws. `!` lowers through `NegateTestResult`, under DD#70's
must-consume check, as a one-stage `!` pipeline does.

An isolated capture qualifies as a DD#88 capture condition. Under its own
`-` or `!` it does not, and in a condition that is SB4025, as for `$(- f)`
and `$(! f)` (cap.81). DD#88 requires the `-` refusal for every producer;
an external under `-` still qualifies today, which
`reject-discarded-status-consumers` owns. When `f` does not `return` on
every path, `$(! exec f)` there also draws SB4037, since `!` makes the
call a predicate (DD#74), as `$(! f)` does. Outside a condition,
`x=$(! exec f)` is SB4018, an unused `!` result, as `x=$(! f)` and
`x=$(! /bin/false)` are; a non-returning `f` draws SB4037 there instead.

### Other refusals

- A non-function operand is SB5113: "`$(exec …)` isolates a user-function
  call; `/bin/echo` is not a function — capture the command directly".
- A call to a function defined later is SB5041, as `$(later)` is.
- Recursion through the capture is SB5037, since it would otherwise fork
  without bound.

### Taint and the census

`classify` gives an isolated capture `Output` with `buffer_eligible`
false. Its text is a pipe read, always tainted (DD#127), and one site may
attest it (cap.88).

The taint walk checks the call as it checks a forked stage or background
job (`taint_discarded`): its writes stay in the child, but what it
consumes (DD#128 rule 9) has been consumed. The
parent's check of the child's status is an abort point of the parent's own,
which DD#136's ERR attempts must see. `taint_isolated` records it (cap.96).

The site census counts each isolated capture as one of `f`'s output
acquisition sites, so two make `f` shared (SB5100, cap.89). The child reads
the parent's stdin, so the census walks it as it walks an in-place
producer, and as it walks a background job.

### F3 and F2

`check_isolated_int_captures` refuses an integer function with SB4030:

> int function `n` cannot run isolated in `$(exec n)` — integer values are
> not process statuses; capture its output through a void wrapper,
> `fn out { - n }`, then `$(exec out)`

Read as `${v:!}`, `int v=$(exec n)` draws that SB4030 and also the
ordinary SB4030 for a string capture assigned to an int. Read bare, it
draws only SB5020, for the unattested read. The older "used as a pipeline stage"
SB4030 still stands behind it as a backstop, without the advice.

F2 needed no new code. A forked pipeline stage already lets `exec PROGRAM`
replace it. cap.86 pins rule 7's exception: the text the child wrote
before the `exec`, then PROGRAM's, with PROGRAM's status, which is 4 in its
second program.

### Jobs

A job the child starts belongs to the child, and the parent's `wait` never
finds it (cap.99). DD#122 and DD#126 do not say whether the child waits for
its jobs before it exits, and the task asked me to bring that choice to DG
with the implementation. As implemented, it does not wait: the child exits
when `f` returns.

- **No wait (implemented, my recommendation).** The capture completes when
  `f` returns, unless a job still holds a descriptor for the pipe. A job
  that holds one delays the text's end until it exits or closes it, as in
  bash.
- **Wait for every job before exiting.** Every such capture would take as
  long as its slowest job, even one that holds nothing, and a job that
  never ends would hang the capture.

## Two capture bugs found on the way

Both come from one pre-existing runtime defect: a forked child kept its
parent's capture frames. A pipeline never met it. Inside a buffered body
a bare pipeline disqualifies the buffer, and inside an inner capture the
memfd's transparent frame suspends the diversion for every stage. A
background job did meet it, and the new lowering made a second way.

- **An isolated call inside a buffered capture lost its text (cap.91).**
  Inside a buffered `$(g)`, a function's `echo` diverts into the capture's
  buffer. The isolated call drains its own pipe and pushes no frame, so
  its child inherited the buffered frame and wrote into its own copy of
  the buffer, which dies with it. `sash_fork`'s child now calls
  `discard_inherited_captures`, beside the existing
  `discard_inherited_readers`. Its fd 1 is whatever the fork wired.
- **A background job in a buffered capture lost its output (cap.92).**
  This was reachable before the change: `x=$(g)` with `f &` and `- wait`
  in `g` printed `[after]`, because the job wrote `hi` into its copy of
  the buffer. With the frame discard alone, the job would have written
  `hi` to the parent's real stdout instead. So `capture_purity` now
  treats `&` as disqualifying a buffer. The capture then reads a memfd,
  which the job shares, and gets `hi` too.

## Consumers

- **sash-trace** reads IR 11 (`wire.rs`). `tests/cli.py` derived its
  duplicate-key and float mutations from a literal `"ir_version": 10,`. It
  now takes the version from the document and asserts that the text
  contains it.
- **sash-cpp** refuses isolated captures before operation validation,
  since the operation fact at the command names `f` while the producer
  reads `exec f`. The message is "unsupported: isolated capture $(exec f)"
  at the capture's location. `tree::locate` now holds the location
  formatting that the emitter's error path used. `tests/consumer.py` adds
  two invalid-IR mutations (missing and dangling `isolated_captures`) and
  an unsupported-program case. The generated C++'s header comment, the
  usage text and tests/generated.py's `WIRE_VERSION` read 11.
  `cpp-language-completion` owns delivery.
- **Docs.** README, AGENTS.md, docs/IR.md and docs/GUIDE.md describe
  version 11 and the isolated capture. The C++ inventory drops its two
  pending entries, for DD#134 and rule 6, and its rule texts now describe
  both. The task notes that cited version 10 or "pending under
  capture-exec-fork" are updated.

## Specs

control_flow.sh gains 134.1-134.14, so its plan rises by 14:
- an int array (.1) and an int map (.2) bind ints;
- a slot typed by its function's signature (.3), and a forwarded slot
  (.4);
- the vouched header (.5);
- holes left by `unset` are skipped (.6);
- int extremes render exactly (.7);
- the binder keeps its type after the loop (.8), and its meaningful zero
  over an empty collection (.9);
- an int binder's restrictions: a substring is SB4030 (.10);
- the mismatched existing binders, `str` over ints (.11) and `int` over a
  string slot (.12);
- `@args` (.13) and `$(keys m)` over an int map (.14) still bind strings.

scope.sh's 86.40 now asserts the new SB4030 text, for its unchanged
program.

misc.sh gains cap.77-99, so its plan rises by 23 to 215:
- the text, and a void call's status 0 (.77);
- a failing status is checked and names the call (.78); `-` leaves it in
  `$?` (.79);
- a capture condition (.80), refused under its own `-` or `!` (.81);
- nothing crosses back: a global, an array cell, a cell passed by identity
  and the working directory (.82); a descriptor (.97); a signal disposition
  (.98, rc 138);
- `exit` and `fail` end only the child, and EXIT runs once, in the parent
  (.83); after the child's abort, ERR runs once, in the parent (.84);
- a redirect on the producer applies in the child (.85);
- F2 (.86) and F3 (.87);
- the text is tainted and one site attests it (.88); two sites are SB5100
  (.89);
- SB5037 and SB5041 (.90);
- the two bugs above (.91, .92);
- output larger than a pipe buffer drains (.93);
- private reaping, with the operands evaluated in the child (.94);
- `--emit-ir`'s authored producer and fact (.95, native only, like
  `jir.*`);
- the parent's abort point (.96);
- a job the child starts is invisible to the parent's `wait` (.99).

spec/ir-json.py asserts version 11 and gains an `isolated` check, which
cap.95 runs.

## Negative control

For DD#134 the base was `200a340c`. In both backends, 134.1-134.6,
134.8-134.12 and 86.40 are red there: 24 ids. 134.7 and 134.13-14 pass on
base. On base 134.7's binder is a string, and it prints the same text;
134.13-14 pin what must not change.

For the capture work the base was the DD134 commit, `a63493ff`. Every new
cap id but cap.92 compiles a `$(exec …)`, which base refused (SB5011), so
all are red in both modes except c:cap.95, a C skip. cap.92 was red for
its own bug: base printed `[after]`, natively and in C against base's
runtime. The harness links C mode against the working tree's runtime, so
I rebuilt that program against base's. Re-running the final misc.sh on
base gave 40 native reds, the 23 cap ids and 17 `jir.*` ids, and 22 C
reds. The `jir.*` reds are jir.1-8, 12-18, 20 and 21: base writes
version 10, and ir-json.py now asserts 11.

## Reversion controls

DD#134's stub made `iterated_collection` decline, so every binder fell back
to a string. It turned 26 ids red, 134.1-134.12 and 86.40 in each mode.
134.7 went red through the backends' ICE (`table_value_in_wrong_context`),
which cross-checks the cell read against the binder's type.

The capture stubs ran on the pre-refactor source, and each was restored
byte-identically: the rebuilt binary matched `/tmp/sash-nostub`. Stubs 1-6
ran misc.sh in both modes. Stub 7 ran misc.sh natively before cap.99
existed, with 12 reds: cap.78, 79, 82-84, 86, 90 and 94-98. I also ran
cap.97-99 under it in both modes, and all three were red.

| Stub | What it breaks | Red |
|---|---|---|
| 1 | no frame discard in the forked child | cap.91 |
| 2 | `&` does not disqualify buffering | cap.92 |
| 3 | no F3 refusal | cap.87 |
| 4 | an isolated capture is not a capture condition | cap.80 |
| 5 | an isolated capture does not set `$?` | cap.79, cap.83 |
| 6 | no abort point at the parent's check | cap.96 |
| 7 | the call is lowered in-process | cap.78, 79, 82-84, 86, 90, 94-99 |

Under stub 3 the older pipeline-stage SB4030 still refused cap.87's
program, but without the advice, which the spec asserts. Stub 6 first
turned nothing red, so I wrote cap.96; it is red under the stub.

## Complexity

Measured with the pre-commit gate's expression before the refactors, the
means were 3.4946 cyclomatic and 1.4094 cognitive, so the bars were 10.48
and 4.23. Three functions I touched crossed them, and I extracted the arm
each had grown:

| Function | Before | After | Extracted |
|---|---|---|---|
| `expr_with_role` (bindings.rs) | 12/3 | 11/1, exempt at cog ≤ 2 | `capture`, 2/1 |
| `walk_expression_sources` (ir.rs) | 10/5 | 9/2 | `walk_producer_sources`, 2/1 |
| `isolated_captures` (emit_ir/facts.rs) | 5/7 | 3/1 | `isolated_capture`, 2/1 |

The other new or touched functions are within the bars:
`is_capture_condition_rhs` 7/4, `take_isolation` 4/2, and
`capture_isolated_into`, `taint_isolated` and `check_isolated_int_captures`
3/2 each. When I committed the code, the same expression over the final
tree gave means of 3.4923 and 1.4060, so bars of 10.48 and 4.22. The hook
prints neither figure, and its complexity gate passed.

The refactors changed no behaviour. Every one of the 3,789 sources in the
trace corpus produced identical `--emit-ir` output and exit status on the
gate-1 binary (`f712e6dd`) and the final one (`a73bda03`). That includes
the 18 that contain `$(exec f)`, all of whose `isolated_captures` lists are
non-empty.

## Probes

Probes on the final binary, native and C unless noted. None of these is
pinned by a spec; the behaviours cap.79, cap.82 and cap.85 pin are not
repeated here.
- `- x=$(exec bad)`, where `bad` echoes `out` and returns 3, prints
  `[out]` and exits 0: the enclosing `-` consumes the status, so there is
  no implicit check. `- str x=$(exec bad)` is SB4014, as for every
  declaration under `-`.
- `$!`, `$(getcpid)` and `$(waitstatus)` right after `str t=$(exec f)`
  are SB5094 (compile only). The messages say the first two read "the pid
  of a job backgrounded by the immediately preceding statement", and the
  third "the status of the child reaped by the immediately preceding
  statement".
- `x=$(! exec f)` and `str x=$(! exec f)`, with an `f` that returns, are
  SB4018, as `x=$(! f)` and `x=$(! /bin/false)` are. With an `f` that does
  not return on every path, the error is SB4037 instead (compile only).
- `$?` after a typed declaration, `str t=$(…); echo $?`, is SB5012 for
  every capture form. That is established behaviour (DD#88, DD#101,
  DD#131), not a rule-6 effect.
- A failing `/bin/false &` inside `f` under `$(exec f)` reports
  `./bj: /bin/false: command failed (exit 1)`, as it does at top level,
  and the capture is unaffected. The report comes from the job's own
  process, which for an external is its wrapper, not from the capture
  child. It writes through `diag_write` to the DD#120 scope copy of fd 2.
- `fn g { /bin/sleep 1 }` with `g >/dev/null &` inside `f` delays both
  `$(exec f)` and `f | /bin/cat` by about 1.00 s, in native and C. Bash
  takes about 6 ms for both. See Findings.

## Trace and consumer checks

- **sash-cpp.** `mk -p 1 slice-test`, with a fresh build and corpus,
  passed 245 native shared-contract cases, 309 consumer-boundary cases and
  246 generated C++ cases. The 309 are journal 724's 306 plus this work's
  three: two `isolated_captures` mutations and the refusal of a program
  with `$(exec f)`. The inventory self-test and its plain check pass.
- **sash-trace.** A full `mk corpus` campaign exported 3,646 programs; 143
  need options the plain export does not supply. Roundtrip: 3,646 ok.
  Compile: 3,641 ok, and the 5 rejections are the 5 listed known
  exceptions. Execute: 3,571 ok, 70 nondeterministic, and the same 5 as
  augmented-build failures. 2,610 programs have at least one trace line.
  Of the 18 programs with `$(exec f)`, 17 compared ok. cap.82's program
  prints the parent's working directory, and execute runs each binary in
  a fresh temporary directory, so it is counted nondeterministic.

## Findings

**A background job holds descriptors it displaced or never uses.** A
reader that should see EOF when `f` returns waits instead for a job `f`
started with its output redirected away. It is pre-existing: the
`a63493ff` binary behaves the same through a pipeline, and so does a
top-level job under `./prog | /bin/cat`. Copies of the reader's pipe hold
it, never the job's own fd 1 or 2:
- The redirect's save. The job child restores it only as it exits after
  the command returns, and a failing command aborts without restoring.
- The DD#120 scope copies of the program's own fds 0, 1 and 2, which every
  forked child inherits. They hold an outer reader of the program's
  output, never a capture's pipe. A child uses only the copy of fd 2,
  through which `diag_write` reports a failure.

The failure report therefore does not need the save. I filed
[bug-job-redirect-holds-displaced-descriptor](../tasks/bug-job-redirect-holds-displaced-descriptor.md)
at P2, because a top-level `serve >/dev/null 2>&1 &` holds
`./prog | tee log` until the server exits. The fix is a fork, flagged for
DG. The task gives four options and recommends the second: apply a job's
attached redirects without a save, and have a forked child close its scope
copies of fds 0 and 1. That releases every in-program reader and an outer
reader of stdout. A merged reader, `./prog 2>&1 | cat`, is still held by a
job whose stderr is redirected away; the task would document that.
background-external-direct-exec gains a note: the external wrapper holds
the descriptors the same way.

**A job's failure report comes from the job's own process.** For a
function job that is the job child, and for an external job its wrapper,
never the capture child. It writes through `diag_write` to the scope copy
of fd 2. So it reaches the program's stderr even when the job's own
stderr is redirected away, for a function job and an external alike.
That is existing behaviour; background-external-direct-exec already plans
the wrapper's report away.

**An external under `-` still qualifies as a capture condition.** DD#88
rule 5 says a discarded status cannot also be consumed. The isolated form
complies: `if x=$(- exec f)` is SB4025 (cap.81). But `x=$(- cmd)` for an
external compiles as the decision of `if`, `if !`, `while`, `||` and
`&&`. `x=$(- /bin/false) || echo no` prints `no`, and
`if y=$(- /bin/false)` takes its else branch, in native and C.
`is_capture_condition_rhs` asks an isolated producer's
`status_consumed()`, and its intrinsic arm refuses a `-`. Its external arm
peels the producer to its stage body and never asks. The lag is
pre-existing.
[reject-discarded-status-consumers](../tasks/reject-discarded-status-consumers.md)
owns it, and I added a note there to bring the external arm to the same
answer through the same classification.

**Rule 7's transitive refusal is still not enforced.** A `$(g)` inside the
child should refuse `exec` in `g` and its callees. No capture enforces
that yet, and cap.36 still pins today's unrefused in-process shape.
[q-exec-in-capture](../tasks/q-exec-in-capture.md) owns it and now
records what cap.86 pins, which its refusal must exempt.

**The C++ inventory's adoption block disagrees with journal 724.** It
still reads `state: in_progress`, with an acceptance of "Pending", while
journal 724 records the adoption complete and accepted. Its `ir_version`
10 is that campaign's. I updated only its pending entries and rule texts,
and left the block, since the disagreement predates this work.

## DDs, docs and tasks

- DD#134 is `implemented`, and its implementation note describes the
  checker, `CheckedTypes`, the cell read and the ICE.
- DD#139: rule 6's detail section is current. The census arm is
  delivered, and the Jobs bullet records the no-wait choice for veto.
  DD#139 stays `accepted`, because rule 7's transitive refusal remains
  open.
- DD#104 and DD#140.16 give format version 11. DD#55 cites the delivered
  F2 exception.
- No `clauses.tsv` rows were added; none exist for DDs after 58.
- Tasks:
  - capture-exec-fork and loop-binder-element-type close `pushed`, each
    with a Resolution.
  - The held-descriptor bug task is new.
  - q-exec-in-capture, background-external-direct-exec, convert-capture-
    hoisting (now unblocked) and q-collection-splat-conversions gain
    sections or notes.
  - The C++ and IR tasks that cited version 10, or `$(exec f)` as pending,
    are updated, as is cpp-current-main-inventory.json.
- status.md.

## Decisions made without asking

Each is reported for DG's veto.

DD#134:
- Only `@a`, `@{a:!}` and `@A` take the element type, and a slot nothing
  constrains stays a string.
- An int binder's cell is read raw through `sash_table_cell`, and a read
  in the wrong context is an ICE in both backends.
- The SB4030 text, in both directions.
- 86.40 keeps its id with the new text, since its program is unchanged.
- I amended the unpushed DD134 commit's message, which claimed that
  `for v in a` and `keys` take the element type and that the specs cover
  "mutation during traversal". The tree is unchanged.

`$(exec f)`:
- The representation, and `take_isolation` declining rather than
  asserting.
- `--emit-ir` writes the producer as authored, with the new fact in
  version 11. The operation names `f`, and `collection_calls` positions
  count the call's own arguments.
- `value_command` is `None` for an isolated call.
- `-` leaves the status in `$?`, and `!` negates as a one-stage pipeline's
  `!` does.
- An enclosing `-`, as in `- x=$(exec f)`, consumes the status, so the
  capture has no implicit check.
- Applying DD#88's SB4025 under the producer's own `-` or `!`, and DD#74's
  SB4037, to the isolated forms; SB5041 and SB5037.
- F3's text, and the double SB4030 for `int v=$(exec n)`.
- Each isolated capture is one SB5100 site, and the census walks the child
  on the parent's stdin.
- The child does not wait for its jobs (see "Jobs").
- Leaving rule 7's transitive refusal to q-exec-in-capture.
- Fixing the frame bug in the runtime's fork, and making `&` disqualify
  buffering.
- Filing the held-descriptor bug rather than fixing it here, and at P2.
- cap.96-99, and the extension of cap.86.
- The three refactors.

## Corrections and lapses

- **The SB5012 regression.** My first isolated arm in
  `is_capture_condition_rhs` also decided whether the capture sets `$?`.
  It correctly refused `$(- exec f)` as a capture condition, but it also
  made `t=$(- exec bad); echo $?` an SB5012. I found it by probe before
  writing specs. `capture_assignment_sets_status` now separates "sets
  `$?`" from "qualifies as a condition", and stub 5 pins it.
- **The version pin.** spec/ir-json.py still asserted version 10, which
  would have turned every IR spec red. sash-trace's cli.py pinned the same
  literal. I caught both before the first sweep.
- **Stub 5's prediction.** I predicted cap.77 would go red. Its capture has
  no `-`, so the condition disjunct already covers it, and it stayed green.
- **cap.86** first pinned only F2's text, not its status clause. I added
  the second program, whose PROGRAM exits 4.
- **The DD134 commit message**, amended as above.
- **A vacuous grep.** My first check that the identity comparison covered
  isolated captures grepped the pretty-printed JSON for the fact on one
  line. The ids are on the following lines, so the grep matched nothing.
  A JSON walk found the 18.
- **The disk filled.** The root filesystem, which holds `/tmp`, reached
  100% during the first trace harvest, killing it and a standalone spec
  run. I moved my scratch to `/mnt/dg/ef-tmp` and reran both.
- **The held-descriptor mechanism.** My first draft of the bug task said
  the job child's restore never runs and that its saved fd 2 carries the
  failure report, so its three options all kept that save. Strace showed
  both claims wrong. The restore runs as the child exits after the command
  returns, and only an abort skips it. The report goes through
  `diag_write` to the scope copy of fd 2. The draft also missed the scope
  copies as a second holder, and with them the outer reader that makes
  the bug P2 rather than P3. I rewrote the task before committing it.

Attribution: DD#134, rule 6, and the F2 and F3 rulings are DG's. The
representation, the lowering, the messages, the job choice, the specs and
the controls are mine.

## Evidence

Both gates ran `mk -p 1 gate` and passed. Their rows record `a63493ff`,
the DD134 commit, because the capture work was uncommitted. Journal 723's
gate 3 preceded them, at rows 8,413,296-8,427,891 (14,596 checks).

| Gate | Predictions | Rowids | Checks (native/C) | Passing | Sweep | Binary |
|---|---|---|---|---|---|---|
| 1 | `NEW=196 FLIPS=0 RETIRED=0` | 8,427,892-8,442,683 | 14,792 (7,603/7,189) | 14,769 | 429 s | `f712e6dd` |
| 2 | `NEW=0 FLIPS=0 RETIRED=0` | 8,442,684-8,457,475 | 14,792 (7,603/7,189) | 14,769 | 424 s | `a73bda03` |

Gate 1's 196 first-ever ids:
- 134.1-14 in both modes (28);
- cap.77-99 in both modes (46), with c:cap.95 recorded as a skip;
- 122 ids from journal 713.10's converter merge, whose sweeps ran in
  another worktree's spec.db: native cv713.1-104, and aconv.1-6 and
  readval.1-3 in both modes.

In each gate:
- the static checks passed;
- 23 C checks were skipped: 723's 22 and c:cap.95;
- there were no failures, flips, retirements, plan disagreements or
  ghosts;
- the comparison controls passed, and the historical cross-check counts
  230;
- `mk -p 1 test` passed: units 321/29/34, regex 152/152, 5 sash-getopt
  checks, and the spec-gate and QEMU bridge controls.

The units rose from 723's 317/27/34. DD#134 added two ICE tests, one per
backend, and the capture work two unit tests, one of them an ICE. The
converter merge added sash-convert's two.

Gate 1 ran the binary the stubs were restored to. Gate 2 ran the final
binary, `target/release/sash`, sha256 `a73bda0349801e59…`, built at 05:45:31
after the last source edit (emit_ir/facts.rs, 05:45:04). Only the
refactors separate the two. Only notes changed after gate 2. The base
binaries were `200a340c` for DD#134 and `a63493ff` for the capture work.

The code is `2ea882f7`, committed with nothing outside `notes/` left
unstaged. Its pre-commit hook passed:
- `cargo fmt --check` and `cargo clippy --tests -D warnings` for sash,
  sash-convert and sash-expand;
- the totality gate over every `sash*/src` crate;
- the complexity gate over the staged sash/src hunks.

The hook does not format-check sash-trace, sash-cpp or sash-rt, so I ran
`cargo fmt --check` in each. Only sash-rt's older diff remains (below).
`check-inventory.py --self-test` passed on the edited inventory.

## Not exercised

- The opt-in QEMU gate did not run, and no coverage run was made.
- C++ does not run `$(exec f)`: it refuses it, and cpp-language-completion
  owns delivery.
- Stub 7's full run was native only.
- Rule 7's transitive refusal is not implemented.
- sash-convert, sash-expand and sash-getopt are unchanged. sash-rt's
  `cargo fmt --check` still reports one diff, at a line from `f86d530c`,
  which I left alone.

## Next

- [q-exec-in-capture](../tasks/q-exec-in-capture.md): rule 7's transitive
  refusal, exempting exactly the isolated child.
- [convert-capture-hoisting](../tasks/convert-capture-hoisting.md), now
  unblocked.
- The held-descriptor FLAG.
- [background-external-direct-exec](../tasks/background-external-direct-exec.md).
- The C++ inventory's adoption block.
