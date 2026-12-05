title: C++ transpiler status
modified: 2026-12-05

# Current status

## Focus

Continue DG's authorized [current-main roadmap](tasks/cpp-current-main-roadmap.md)
in `/home/dg/src/safebash-cpp-work`, branch `cpp-current-main-integration`.
The protected native main (`85299be9`), original experiment checkout
(`6b65b662`) and detached reference worktrees remain unchanged. Worktree
indexes, locks, databases and build products stay independent. Main adoption
and removal of the old checkout are not part of this authorization.

**The generated slice now includes close and persistent descriptors.**
The independent Rust CLI emits readable C++17 from checked JSON8, using
retained identities/types/signatures and actual stage-redirect placement.
`--emit-ir --skip-regex-validation` delegates literal syntax to the selected
C++ engine; shared frontend language, immutable-value `r?` proof and taint
checks remain. No regex certificates or consumer flow checker are added.
Sixty-six sources have 69 generated executions and 68 native common-contract
comparisons. GCC, Clang and actual arm64 Apple Clang/libc++ each use their
own helper for literal admission; GNU ASan replays the GCC corpus.
The current harness passes 157 boundary groups, including selected-build
helper routing, plus four helper I/O cases. The original regex extension
also has ten private C++ controls and two frontend reversions.
See the [capability manifest and build route](../sash-cpp/transpiler/README.md)
and [journal 065](journal/065-persistent-descriptors.md).
[Journal 057](journal/057-target-regex-alignment.md) records regex admission.
[Journal 055](journal/055-first-generated-cpp-slice.md) retains the original
first-slice evidence.

The [JSON producer](tasks/emit-ir-json-for-c-transpiler.md) replaces Janet
and uses the shared SSA taint backstop before export. Existing bypasses are
reported; the first consumer refuses bypassed input. One driver-prepared
payload supplies stdout and native embedding; extraction is verbatim.
[The wire reference](../docs/IR.md) and
[journal 054](journal/054-structured-json-ir.md) document that separate
producer milestone.

The shared source/fact work includes C-style loop sections and continuation,
honest source identities/origins, lexical ownership, checked scalar/collection
types, function/call signatures, operand roles and source descriptors.
Result selection, consumption contexts, operational checks, capture transport
and frontend input observations remain distinct. Native lowering observations
are qualified evidence, not an executable SSA interface or a portable signal
plan. The [source/fact owner](tasks/ir-checked-source-facts.md) records the
preceding milestones; journals 030-053 retain their detailed evidence.

## Next deliveries

[Bounded runtime alignment](tasks/cpp-current-main-runtime-alignment.md)
and the [first-slice owner](tasks/cpp-first-generated-slice.md) are complete:
typed references/forwarding, fresh locals, counted values and checked i64,
sorted entry snapshots with live cell reads, separate capture bytes/status,
publication, cause-based handlers and source-FD driver ownership are exercised
by generated programs. Regex values, dispatch, ordinary append fills and
retained scratch construction now have their own generated acceptance.

[Regex alignment](tasks/cpp-regex-target-alignment.md) is complete.
[Process/reader generation](tasks/cpp-process-reader-emission.md) is active.
Its first prerequisite aligns runtime pipeline aggregation with native:
select the first failing stage in source order while retaining every outcome.
The shared selector, capture publication and
error-path showcase now agree; [journal 058](journal/058-first-failure-pipeline-alignment.md)
records the delivery. Public runtime waits now share private child ownership
and retain reaped outcomes for reader completion, without replay or inherited
parent caches; [journal 059](journal/059-shared-child-wait-ownership.md)
records that prerequisite. Concurrent callbacks now keep arguments and bodies
inside isolated stage children, exec external stages directly, and preserve
typed setup errors. Direct scalar pipeline captures retain kernel acquisition,
counted bytes and independent outcomes. [Journal 060](journal/060-concurrent-generated-stages.md)
records the 80-group runtime and generated acceptance on Linux and actual
Apple, including descriptor/reader isolation and independent mechanism controls.
Per-stage discard/negation now preserves raw outcomes and execution while
selecting the first effective failure. Recoverable child setup/exec errors
participate; parent setup/cleanup errors take precedence outside marks.
Failed exec retains its errno and diagnostic while projecting to 127.
[Journal 061](journal/061-generated-stage-marks.md) records eight compiled
controls and the expanded generated acceptance. Attached-stage redirects now
follow retained actual native timing and parent snapshots, not the pending
arguments-first policy. Quiet handled failures retain typed errno/public
status 2; argument/body checks remain independent.
[Journal 062](journal/062-generated-stage-redirects.md) records eight compiled
controls, the JSON8 facts and the bounded literal String `:-` extension.
Parent readers now stream concurrently with explicit lexical input/target
joins, exact standalone record consumption and complete-batch publication.
Truth remains separate from numeric status through forwarding; counted
break/continue and returns cross reader cleanup by retained destination.
Producer checking precedes resumed transfers, and C-for updates run once.
[Journal 063](journal/063-generated-parent-readers.md) records ten compiled
controls, 83 runtime groups and the final portable-fixture acceptance.
The first Apple run exposed Linux-only external fixture paths; four sources
now use shared `/usr/bin` paths, with no runtime/emitter workaround.
Two independent native [value-read redirect](../notes/tasks/bug-read-value-literal-redirect-ice.md)
and [scalar-read error](../notes/tasks/bug-readline-error-reported-as-eof.md)
defects remain backlogged, not target differences.

Jobs now retain inherited lexical inputs and the pre-fork child-PID state,
while keeping parent handlers/control/reader destinations isolated.
Waiting preserves ordinary status and supplies its own PID/outcome channels,
including public reaping before reader completion. Bounded direct job exec
preserves the current wrapper-versus-command PID distinction; the pending
native direct-exec default is not adopted.
[Journal 064](journal/064-generated-jobs-and-wait-latches.md) records eight
compiled controls, 86 runtime groups and actual Apple admission/execution.
Ordinary temporary-redirect failures now retain native's status 1 without
changing public stage errors or failed exec. Native
[PID truncation](../notes/tasks/bug-wait-pid-selector-truncation.md) and
[handling-branch latch loss](../notes/tasks/bug-handling-branch-drops-latch.md)
remain independently owned findings.

Close and non-executing fd-only exec now preserve source result handling,
whole-list descriptor rollback and atomic invoker-channel rebinding.
Diagnostics, handlers and final driver cleanup use the new snapshots;
close and empty exec do not rebind them. Persistent setup still checks under
`- exec`, matching current native rather than pending file-recovery policy.
[Journal 065](journal/065-persistent-descriptors.md) records eleven compiled
controls, 90 runtime groups and actual Apple admission/execution.
Executable persistent targets need retained ordinary-command timing;
general replacement needs the resolved exec-target handoff. Those precede
general captures and real buffer transport in the remaining process work.
The ordinary native preservation gate retains all 13,774 identities/statuses,
including 22 C skips.
`glob` and `rglob` remain refused together under the
[remaining runtime's common-selector owner](tasks/cpp-transpiler-runtime-before-ir.md#remaining-directory-selectors).
Signal planning remains explicitly unavailable; JSON7 removed the old regex
proof placeholder. Signals, ERR attempts, general/buffer-backed captures
and other documented unsupported subforms retain their owners.
The source-operation/fact/owner [inventory](tasks/cpp-current-main-inventory.json)
now records the bounded implementation, not whole-family support.

DG's [ordinary-native argument-certification change](../notes/tasks/regex-literal-argument-validation.md)
remains backlogged. The C++ export route already applies the intended stricter
parameter rule without changing ordinary native/C admission.

## Backlogged experiments

DG's [source/runtime tracing experiment](tasks/ir-driven-runtime-tracing.md)
pairs an IR-driven source rewriter with an out-of-band builtin implemented
by a debug runtime. Source log arrays are no longer part of the proposal;
direct emission is a recommendation to evaluate. [Journal 056](journal/056-runtime-tracing-experiment.md)
records the discussion and bounded evidence. Implementation, language adoption
and retirement of existing `--trace` remain separate; this is not the next
authorized C++ roadmap delivery.

## Evidence and retained boundaries

The [baseline owner](tasks/cpp-current-main-baseline.md) classifies all fifteen
old hand-written pairs against current main. They are historical runtime
evidence, not generated-code acceptance; no stale native fallback is allowed.
Current compiler behavior remains distinct from accepted-but-pending native
policy and independently owned bugs.

Runtime mechanisms, platform evidence and fault controls remain in the
[runtime guide](../sash-cpp/README.md), [contributor notes](../sash-cpp/AGENTS.md),
individual tasks and [journal](journal/). This file is a current handoff,
not a repeated milestone history. Fresh coverage and another ARM/QEMU campaign
are outside the current work.
