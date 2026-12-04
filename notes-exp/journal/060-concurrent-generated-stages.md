title: Concurrent generated pipeline stages
date: 2026-12-04

# Concurrent generated pipeline stages

This increment of the [process/reader owner](../tasks/cpp-process-reader-emission.md)
delivers unmarked external, echo/write/no-op and void/status function
pipelines, including kernel-backed captures at direct scalar binding sites.
It preserves source functions and control flow rather than translating a
pipeline into an interpreter or eager spool.

DG clarified the construction boundary:

> failed setup in the parent would skip any still pending actions on the pipeline - this is not a contract but an optimization

Generated argument/body evaluation must therefore remain concurrent.
Waiting for a stage to exec before launching its successors could deadlock
when that computation depends on a later stage or the parent reader.
This is distinct from the existing prepared-external API's minimal
fork/exec child.

## Shared runtime ownership, two launch routes

`Stage` contains a diagnostic name and a C++ callback receiving
`StageContext`. `try_run_stages`, `try_read_stages` and `try_capture_stages`
use the existing pipeline ownership/completion machinery. Prepared external
launches retain parent-prepared argv and synchronous exec confirmation.
Generated callbacks launch without that confirmation and intentionally
execute C++, including allocations, in their child.

Pipeline plumbing precedes source argument/body evaluation.
`StageContext::exec` prepares owned arguments there and calls `execve`
directly: the stage PID is the command PID, not a wrapper around it.
The existing preallocated shared cell publishes typed setup errors without
a fallible child write. Completion preserves those errors separately from
normal exit/signal outcomes; setup errors take precedence over the first
failed process stage in source order.

Before callback entry, inherited private descriptors are closed and their
copied owners invalidated, preserving the invoker diagnostic channel.
Closing alone leaves stale owners that can later close newly reused numbers;
invalidating alone leaves live pipe ends that prevent EOF/SIGPIPE.
Both are required. A `LineReader` also checks its creating process before
touching buffered data or its descriptor.

The child-only lifecycle boundary classifies callback return, exit, fail
and exceptions, then calls `_exit`. It neither runs inherited EXIT/ERR
handlers nor unwinds parent frames. Source-stage globals are ordinary forked
copies; a child's writes do not reach the parent. Stable child owners retain
publicly reaped outcomes as before. Parent endpoints close before ownership
waits, including exception unwinding; no child killing or runtime deadline
is added. The test harness owns its deadlines.

## Source-shaped emission and capture

The emitter creates `Stage` lambdas before evaluating their command words.
Each external stage directly execs; eligible builtins return their actual
output result, and generated void/status functions retain their body checks
and result kind. A surrounding pipeline condition consumes only the pipeline
outcome, not failures inside a function or its operands.

Pipeline capture uses the same generated stages and requires the producer's
retained kernel-backed output acquisition. The raw collector keeps counted
bytes and outcomes separate. The source adapter removes trailing newlines;
ordinary checking precedes target assignment, while an authored handling
path can retain this attempt's bytes and failure status.

Admission is deliberately bounded to direct scalar declaration/assignment
RHSs. Operand captures retain their explicit evaluation-order refusal.
Stage marks, stage redirects, integer stages, parent-reader emission,
jobs/latches, general captures and actual clean-buffer transport are not
silently enabled by the new runtime API.

Four source fixtures pin ordinary/nested/function stages, isolated globals,
forwarding and first-failure status; large binary and failed captures; a
checked function-body failure; and arithmetic argument failure inside the
child. The latter prints `argument:2` and continues without entering parent
ERR. The body failure reports the failing command, skips the rest of the
child body, exposes status 1 to the parent condition and runs parent EXIT
exactly once.

## Existing producer metadata, not a new schema

Reader boundary fixtures exposed two consumer assumptions that did not match
actual JSON7. Native reader observations can contain `-1 - site` handles for
u32 reader sites, not just nonnegative OS descriptors. Temporary
predicate-scope bindings can also lack checked-type rows.

The consumer accepts the actual handle range without treating it as a
portable fd allocation. Every type row still names a real binding; every
non-predicate binding still requires a type. Lowering storage comparisons
use a checked-type row only when one exists. Missing predicate types remain
absent, not default strings. The [wire reference](../../docs/IR.md) now
documents both existing producer behaviors without changing its schema.
Reader emission still refuses at capability admission.

## Independent regression controls

Four new normal runtime groups exercise a handshake requiring a later stage
and the parent reader before the first stage can exec; direct-exec PID
identity; retained public reaps; noncopyable consumers; three-stage ordering;
missing exec, NUL arguments and late setup errors; nested 256 KiB binary
captures; early close/SIGPIPE; exception-preserving close/wait; foreign-reader
refusal; and child-only exit/fail/error routing.

Five separately compiled private runtime mutations fail their intended
assertions:

| Mutation | Observed regression |
|---|---|
| Execute through `try_execute` and another fork | Exec helper PID differs from its stage PID |
| Suppress setup errno publication | Missing exec becomes ordinary exit 127 |
| Close inherited fds without invalidating owners | Nested descriptor reuse fails with EBADF |
| Invalidate owners without closing fds | Early-close fixture times out because a read end survives |
| Remove the reader's creator-process check | The child illegally consumes its parent's reader |

Two independent consumer reversions restore the old binding inventory and
lowered-type assumptions. Ordinary translation and `--check` both refuse
the actual producer fixture, with the respective inventory disagreement
and missing `__top_item` type diagnostic and no partial stdout.
A private emitter mutation evaluates external words before the stage
lambda; the argument-failure fixture then incorrectly enters parent ERR
and exits 31.

The frozen pre-increment consumer rejects all four new pipeline fixtures,
as well as the actual reader-handle and predicate-binding documents.
The final portable body-failure fixture was checked against it again after
the path correction below. Runtime sources were not mutated for the private
controls, and the accepted production source/products retain their positive
identities.

Rejected draft evidence is kept separate. An arithmetic-helper argument
probe met the existing unsupported-arithmetic-call boundary and was replaced
by the supported division expression, not used to broaden this increment.
A private `-O2` runtime build stopped on GCC's existing `Child::finish`
maybe-uninitialized warning; it is not behavioral control evidence.
An initially shared Cargo target reused the wrong metadata mutant, caught
by identical product hashes and the wrong diagnostic; separate target
directories produced the accepted controls. The generated missing-exec
trace now asserts actual `execve` ENOENT and no error-payload writes:
the draft write injection struck the parent's success banner, not child
setup publication.

## Actual platform acceptance

Linux GCC, Clang and GNU ASan pass 80 runtime groups, fifteen handwritten
goldens and four helper I/O cases. GCC's complete fault target passes,
including generated-stage fork/wait faults and actual missing-exec tracing.
Both complete Linux showcases pass 169 cases; GNU ASan passes the 85 basic
cases. Formatting and consumer strict Clippy pass. The previously recorded
showcase ShellCheck findings are unchanged, not claimed clean.

All three selected regex helpers admit their own final corpus: GCC, Clang
and actual Apple Clang/libc++. Each has 23 source fixtures, 25 native
common-contract comparisons and 103 consumer boundary groups. The
target-specific regex fixture retains its independent C++ expectation and
native SB5023 refusal. GCC/Clang each pass 26 generated executions; GNU ASan
replays the final GCC corpus with the same 26 successes.

Apple acceptance uses macOS 26.5.2/Darwin arm64 and Apple Clang 21.
The runtime passes the same 80 groups, fifteen goldens and four helper I/O
cases. A session-only executable forwards literal requests to that actual
helper over SSH; its distinct corpus then passes all 26 executions on Apple.
All 90 staged source/build/test/example files and 446 corpus files match
their local hashes. The four accepted Apple runtime/helper products stayed
unchanged through final restaging and replay.

The first Apple replay exposed a fixture portability error, not a runtime
failure: `/bin/false` is absent there. Recorded stderr named the missing
executable and the runtime correctly projected typed setup failure to 2.
`/usr/bin/false` exists on both hosts and returns 1. The fixture and its exact
diagnostic expectation now use that path; all three corpora were regenerated
normally and every affected replay/boundary campaign passed. The rejected
Apple execution and pre-repair staging remain as evidence.

No complete Apple basic-showcase pass is claimed; journal 058's ignored-
SIGCHLD platform expectation remains independent. No fresh coverage or
ARM/QEMU campaign was run.

## Native preservation and remaining scope

The ordinary native gate passes:

```sh
timeout 900 env NEW=0 FLIPS=0 RETIRED=0 \
  TOTAL=13774 SKIPS=22 mk -p 1 gate
```

Rows `8253120-8266893` exactly preserve the identities and statuses in
`8239346-8253119`: 7,016 native passes, 6,736 C passes and 22 C skips.
There are no failures, flips, additions, retirements, ghosts or plan
mismatches. Rust units are 293/27/20, historical liveness is 246, the sweep
takes 385 seconds and the complete command takes 391 seconds.

All nine broad process-owner obligations remain open. Per-stage marks and
redirects, parent readers and lexical transfers, jobs/source latches,
persistent descriptors/replacing exec, structured general captures and
real buffer transport still need their own generated acceptance.
The measured native background-wrapper and wait-selector boundaries remain
explicit; this increment does not implement pending native policy.
Selectors, signals and ERR attempts retain their other delivery owners.

Evidence remains in the session's `files/cpp-generated-stages-20261204/`:
frozen sources/products, independent controls, accepted and rejected
platform campaigns, target-helper and staging identities, generated
acceptance, and the ordinary preservation gate. Detailed experiment records
stay in `notes-exp`; native status receives only a pointer. Native main,
the original experiment checkout and both detached reference worktrees
remain protected; adoption onto main is separate.
