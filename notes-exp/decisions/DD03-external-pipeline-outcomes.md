---
title: "DD#3 - External pipeline outcomes and checked completion"
status: accepted
---

1. Retain every stage's normal exit, signal, or typed setup error unchanged.
   Unstarted stages have no invented outcome. Success requires every stage
   to have run, with no parent failure or effective stage failure remaining.
2. Apply each stage's source mark only to its contribution: discard excludes
   it; negation maps zero to one and nonzero to zero. Select the first
   effective failure in source order for checking and numeric status.
   Signals project to 128 plus their number without losing their identity.
3. Keep parent setup/cleanup errors separate from stage outcomes. The first
   parent error takes precedence and cannot be discarded or negated by a
   stage mark. Recoverable child setup/exec failures belong to that stage
   and may be handled by its mark; their raw typed errors remain inspectable.
4. Close remaining parent pipe endpoints before waiting for children.
   Cleanup does not force-kill or impose a runtime timeout.
5. Marks do not skip evaluation or extend handling into arguments or function
   bodies. Their independent checks and fatal-fork propagation remain.

DG selected current-main aggregation on 2026-12-04 after confirming that
the change is to our C++ runtime, not the C++ standard library. The shared
runtime selection governs both `check` and `outcome_status`; generated source
does not get a different adapter. Source order is not completion order, and
exit numbers are not a severity ranking. Later failures remain inspectable.

The first parent construction/setup failure remains distinct and takes
precedence over process verdicts caused by its cleanup. Stages that were not
started have no invented success or exit status. A detected parent setup
failure skips still-pending pipeline actions as an optimization, not as a
promise that no stage or consumer has run. Close remaining parent pipe
endpoints and account for children already started. Cleanup does not
force-kill or impose a runtime timeout.

DG clarified this boundary on 2026-12-04: skipping pending actions is not a
language contract. Generated argument and body evaluation must not delay
launch of later stages or concurrent consumption merely to preserve that
optimization. Child setup/exec errors remain distinguishable from ordinary
process outcomes; already-performed effects are not rolled back.

DG subsequently approved native-aligned stage handling on 2026-12-04:
discard or negation may handle a child's recoverable exec/redirect failure,
but not a parent's setup/cleanup failure. The implementation must record
that distinction at the error's producer, not guess it from diagnostic text
or discard the setup-error list wholesale.

Setup and cleanup errors retain encounter order and cannot overwrite a
known child exit or signal. A failed exec projects to status 127 while
remaining a typed `SetupError`, not an ordinary `ProcessExit{127}`.
Its errno diagnostic remains visible when the stage is handled or discarded.
Other setup errors do not acquire a new numeric projection merely because
marks are supported. If a wait cannot supply any child status, that stage
retains the wait error instead; the parent wait failure stays outside marks.

The initial implementation is multiple external stages followed by an
explicit parent reader. It reuses DD#2's single-threaded launch path and
DD#122's close-before-wait ownership rule. Consumer exceptions remain their
own errors, and consumed state is not rolled back on producer failure.

[DD#16](DD16-current-main-and-structured-json-ir.md)'s current-main alignment
excludes fatal fork faults from these returned outcomes. A failed stage
launch unwinds the remaining pipe endpoints before reaping started children,
then enters ERR with status 1; neither the consumer nor a continuation of
the inspectable call runs. No partial `PipelineResult` or `PipelineCapture`
is returned. A fork fault inside ERR reports and terminates without re-entry.
This is implemented and pinned by [journal 028](../journal/028-fatal-fork-propagation.md);
aggregation of returned outcomes does not change fatal-fork propagation.

Public runtime waits now share the private owners' reaping path and retain
terminal outcomes for later reader completion. Public calls never replay
that cache; forked children cannot adopt parent ownership.
[Journal 059](../journal/059-shared-child-wait-ownership.md) records this
bounded prerequisite. Generated wait/status latches and parent-reader
emission remain with the
[process owner](../tasks/cpp-process-reader-emission.md).

Concurrent generated callbacks now use the same completion authority as
prepared externals. External, eligible builtin and void/status
function pipelines are emitted, including kernel-backed captures at direct
scalar binding sites. Child-local argument/body evaluation, direct exec,
inherited descriptor isolation and child-only termination are implemented;
[journal 060](../journal/060-concurrent-generated-stages.md) records their
execution and independent controls. Per-stage discard/negation and explicit
parent/child error origins are now implemented by
[journal 061](../journal/061-generated-stage-marks.md), including the typed
exec-127 projection, preserved diagnostic and continued launch after a child
error. Stage redirects, jobs/latches, general
captures and real buffer transport remain outside this bounded delivery.

## History

The original multi-stage decision selected:

> ~~Retain every stage outcome; checked pipelines fail on any stage; use the
> rightmost failure for numeric status.~~

The alternatives were last-stage-only status, which can hide an upstream
failure, and exposing individual results without an aggregate. DD16's
current-main work subsequently demonstrated the concrete difference:
stage exits 3 then 7 produce native status 3, not 7; reversing them produces
7, not 3. DG directed alignment rather than retaining another target
difference. That first aggregation change did not reconsider every-stage
retention or setup precedence. The subsequent marked-stage ruling above
preserves retention and narrows precedence to parent setup/cleanup failures.
