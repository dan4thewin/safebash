title: Generated stage marks and typed child failures
date: 2026-12-04

# Generated stage marks and typed child failures

This increment of the [process/reader owner](../tasks/cpp-process-reader-emission.md)
adds per-stage discard and negation to generated pipelines and their direct
scalar captures. DG chose the error boundary: recoverable child setup/exec
failures participate in stage handling; parent setup/cleanup errors remain
outside those marks. [DD#3](../decisions/DD03-external-pipeline-outcomes.md)
records the ruling. The native compiler and JSON schema are unchanged.

## One selector, unchanged raw outcomes

`Stage` gains a defaulted `StageMark`, and `PipelineResult` retains the marks
beside its optional raw outcomes. `PipelineSetupError` records explicit
parent/child origin at construction; no diagnostic-text classification is
needed. Default fields preserve existing unmarked aggregate callers.

`success`, `check` and `outcome_status` share one selector. The first parent
error wins. Otherwise every stage must have an outcome, and a nonempty mark
vector must have the correct length and valid marks. Discard excludes only
that stage's contribution. Negation contributes failure 1 for raw success
and success for raw failure. The first effective failure in source order
wins, while later entries are still checked for malformed result shape.
Neither marks nor selection replace raw exits, signals or typed errors.

`SetupError` now carries its numeric projection. Failed exec retains errno
and projects to 127; unrelated setup errors remain 2. This is shared runtime
behavior, including prepared standalone externals, not a generated-only
adapter. Lifecycle propagation uses the same projection.

Recoverable child errors no longer stop subsequent launches or parent
consumption. Parent errors still stop pending work without undoing completed
effects. Generated failed exec publishes through the existing shared cell,
then reports at the child-only exception boundary. Its diagnostic remains
visible under discard/negation, without unwinding inherited parent ownership.
Prepared external children keep their allocation-free launch path.
Close-before-wait and fatal-fork propagation are unchanged.

The consumer peels each stage's existing direct mark wrapper and emits the
mark with the underlying command's retained operation identity. Ordinary
pipelines and direct scalar captures share this emitter. Argument and body
checking remain inside the child: a failure stops that computation before
the parent handles the resulting stage outcome. Discard never skips a stage.
No new producer fact, semantic reanalysis or schema field is introduced.

## Source assertions and independent controls

Eight new fixtures cover marked builtin/external/function stages, first
effective status, all-discarded statement pipelines, signals, NUL-containing
captures, false capture results, child body/argument failures, and failed
exec under ordinary/discard/negated/source-order handling.

The exec fixture uses an owned temporary executable named `command with space`.
The harness resolves and compiles it, freezes the actual source/JSON/C++,
then removes that executable before running either backend. This proves an
actual post-resolution exec failure without changing any system executable.
The space makes quoting genuinely necessary under SB5096.

The frozen pre-change consumer rejects the six marked fixtures. For the two
unmarked exec fixtures, its output is compiled with the matching old header
and archive: they print `exec:2` and `first:2`, rather than the required 127
and earlier-stage 3. These are behavioral before-results, not failures to
compile the new runtime API against an old header.

Eight separately compiled private runtime copies fail existing assertions:

| Mutation | Observed failure |
|---|---|
| Ignore discard | Marked failed exec remains failure; generated branch is wrong |
| Ignore negation | Failed exec is not inverted; generated branches are wrong |
| Select the last eligible failure | Earlier 3 becomes later negated-success 1 |
| Give child errors parent precedence | Discarded failed exec still fails the pipeline |
| Remove parent-error precedence | Injected wait EIO is hidden by all-discarded successful stages |
| Restore exec projection 2 | Raw typed projection and generated `exec:127` assertions fail |
| Exit silently after publishing failed exec | Generated diagnostic assertion sees empty stderr |
| Replace discarded bodies with success | Raw outcomes, `seven`/discarded output/EXIT effects and body diagnostic disappear |

Controls replace one object in a private copy of the positive archive; no
production source is mutated. Generated controls compile untouched frozen
C++ and reuse the harness's exact byte/status/diagnostic assertions.
All 140 positive source/product/native/lock identities match afterward.

The first private control invocation put the runtime selector after the
helper and received usage status 2. It was rejected as evidence; correcting
the argument order produced the behavioral failures above. The failed
invocation and log are retained separately.

## Fault targeting and existing showcase migrations

The all-discarded statement pipeline still fails on injected parent pipe
creation: status 2, the `create pipeline pipe` EMFILE diagnostic, and output
ending at `inverted:1`, with no subsequent pipeline or EXIT output.
The uninjected trace establishes the fifth parent `pipe2` as the target.
The original fourth-entry probe omitted the preceding standalone command's
completion pipe; it hit an enclosing condition that legitimately handled
status 2. That wrong-site result is retained, not counted as the proof.

Existing showcase expectations changed with the shared runtime contract.
Checked standalone exec errors now report 127; caught `setup N` still means
errno and is not rewritten. In the flood/missing-middle/relay fixtures,
the final relay now runs and exits zero. Earlier producer SIGPIPE wins in
source order, so the aggregate is 141 rather than the old setup status 2.

Two child-stdin fault scenarios previously used a writing producer. Once
child errors stopped aborting launch, its SIGPIPE could outrank the injected
downstream plumbing error. Their trace confirmed that mechanism (and an
additional injected parent restoration error). Both now use the existing
empty-output producer, isolating the intended install/close failure without
broadening the expected diagnostic. The failed full-run log remains;
the inspected per-case trace was overwritten by later harness runs and is
not claimed as a separately frozen failed trace.

An initial capture-condition draft used builtin `echo` and a negated function
and received SB4025. It did not isolate a function-specific refusal.
The final fixture uses legal external stages; no native defect is inferred
from the rejected draft. A quoted executable with a legal bare spelling
also received SB5096 before the space-containing helper name was selected.

## Platform and preservation acceptance

Linux GCC, Clang and GNU ASan pass the 80-group runtime suite, fifteen
handwritten goldens and four actual-helper I/O cases. GCC's full fault target
passes, including marked fork/wait cases and real failed-exec tracing.
Both full Linux showcases pass 169 cases; ASan passes the 85 basic cases.
Consumer formatting/strict Clippy, C++ formatting and shell syntax pass.

The corpus now contains 31 sources, 34 generated executions and 33 native
common-contract executions. GCC, Clang and actual Apple each admit their
own corpus with their selected regex helper, pass 111 consumer boundary
groups, and execute their frozen C++. GNU ASan replays the GCC corpus.
The target-specific regex fixture retains its independent C++ expectation
and native refusal.

Apple acceptance uses macOS 26.5.2, Darwin 25.5.0 arm64 and Apple Clang
21.0.0. A fresh owned staging directory builds the runtime/helper and passes
the same 80 groups, fifteen goldens and four helper I/O cases. A private
SSH bridge uses that actual helper during admission; the resulting corpus
then passes all 34 executions on Apple. No complete Apple showcase pass,
fresh coverage or renewed ARM/QEMU campaign is claimed.

The ordinary native gate passes `NEW=0 FLIPS=0 RETIRED=0 TOTAL=13774 SKIPS=22`.
Rows `8266894-8280667` retain 7,016 native passes, 6,736 C passes and 22 C
skips, with no failures, flips, additions, retirements, ghosts or plan
mismatches. Rust units remain 293/27/20, historical liveness is 246 and the
sweep takes 381 seconds. The saved pre-change row boundary is 8266893;
commit hashes are not used to select the comparison baseline.

Evidence, frozen before/positive products, private controls and platform logs
are in the session's `files/cpp-stage-marks-20261204/` cohort.
The final audit matches all 120 staged Apple source/build/test/example files
and 466 corpus files to the frozen local archives, and records the four
Apple runtime/helper products. Both original checkout heads, index trees,
configurations and protected files, detached reference heads, native history
and integration native/lock identities are unchanged.

The other 137 identities still match the 140-entry positive snapshot;
only the three intentionally revised C++ contributor/README documents differ.
Inventory positive/omission controls pass. The record checker resolves 271
local links including the heading fragment, 251 Rust citations (197 unique),
and twelve acyclic delivery owners. The broader process/reader owner stays open.

Attached-stage redirects are next, using actual current native timing:
simple scalar targets spill in the parent and apply before child arguments;
executing targets retain their distinct path. The separately pending native
arguments-first policy is not implemented implicitly by this increment.
