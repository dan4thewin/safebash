title: "Align the C++ transpiler with current main and deliver generated programs"
status: open
priority: P1
kind: component
component: [sash-cpp]
rc: post
depends:
  - cpp-language-completion
  - cpp-readable-oracle-output
gates:
  - "the pinned current-main contract inventory accounts for every admitted source operation"
  - "one readable versioned JSON capture supplies shared compiler facts without private re-inference"
  - "the representative first slice runs through the actual producer and Rust-to-C++ consumer"
  - "the standalone consumer translates producer-vouched valid IR without importing compiler internals or replaying native execution plans"
  - "remaining language families are delivered against their owners, not silently omitted"
original-path: "notes-exp/tasks/cpp-current-main-roadmap.md"

**Adoption context (2026-12-17).** This task keeps its recorded disposition
and owns the same component work in `notes/tasks/`. [Journal 724](../journal/724-cpp-main-adoption.md)
records main integration and successful IR10 acceptance. Measurements
below are historical, not renewed acceptance. [DD139](../decisions/DD139-capture-single-producer.md)
supersedes anonymous-capture requirements; its isolated `$(exec f)` ~~remains
pending under capture-exec-fork~~ is native since
[capture-exec-fork](capture-exec-fork.md) (journal 725). JSON11 lists it in
`isolated_captures`; the C++ consumer refuses it until
[cpp-language-completion](cpp-language-completion.md) delivers it.

## Selected direction

[DD#140.16](../decisions/DD140.16-current-main-and-structured-json-ir.md) records
DG's accepted choices. This is the coordinator, not another implementation
owner. **The first generated slice is an intermediate delivery milestone;
it must not wait for full runtime or language completion.** DG's December 9
clarification permits an upstream producer to generate and validate the IR
using the native pipeline. A native-free source-to-IR path is not required.
Source-shaped output and library/runtime-owned behavior remain the consumer
contract; the consumer does not repeat source-language checking.

**Readability milestone complete, 2026-12-13:** DG directed
[readable-oracle rehabilitation](cpp-readable-oracle-output.md), now closed
by [integrated acceptance](cpp-readable-output-acceptance.md). Shared support,
source names, direct expressions and structured control flow are assessed
on actual generated programs, with necessary sequencing and cleanup retained.
Generated C++ must continue to serve both portable execution, including the
macOS route, and a human-comprehensible oracle. The existing functional
deliveries alone had not established that readability. Remaining language
families retain their owners; this acceptance adds no new platform claim.

Starting provenance:

| Component | Inspected commit |
|---|---|
| Current native main | `85299be94d072227b63c53cdc0bff3f57b4a3b41` |
| C++ runtime | `3dddff75b981d485ef41fd2ab50bdf73d84bc9d3` |
| Last native reference used by C++ pairs | `09a5bd497cae238b7412ea8357943e541b590c1d` |
| Native compiler embedded in the experiment | `2fc6a22c328d3f67b431c4f619e3fa8b914d318e` |

Use the [pinned main status](https://github.com/dan4thewin/safebash/blob/85299be94d072227b63c53cdc0bff3f57b4a3b41/notes/status.md)
and [decision directory](https://github.com/dan4thewin/safebash/tree/85299be94d072227b63c53cdc0bff3f57b4a3b41/notes/decisions)
for this inventory. Relative native paths in older experiment notes may
resolve to the old checkout, not that main. Refresh provenance at the start
of each implementation milestone and classify subsequent changes explicitly.

## Delivery graph

Edges in task metadata are completion prerequisites, not arbitrary serial
ordering. Independent ready work may proceed, but builds/sweeps using the
same artifacts remain serialized.

| Owner | Deliverable | Prerequisites |
|---|---|---|
| [Current-main baseline](cpp-current-main-baseline.md) | Refreshed integration base and contract/discrepancy inventory | None |
| [Checked source structure and facts](ir-checked-source-facts.md) | First-class C-for, identities, locations, shared typed/results facts | Baseline |
| [JSON producer](emit-ir-json-for-c-transpiler.md) | Exhaustive readable schema, one prepared artifact, documented consumer contract | Source structure/facts |
| [Bounded runtime alignment](cpp-current-main-runtime-alignment.md) | Current terminal routing and collection/value contracts needed by the slice | Baseline |
| [First generated slice](cpp-first-generated-slice.md) | Independent Rust reader/emitter and real executable acceptance | JSON producer + bounded runtime alignment |
| [Regex target alignment](cpp-regex-target-alignment.md) | Selected-engine literal syntax, shared frontend proof, results and evaluated-template translation | First slice |
| [Process/reader generation](cpp-process-reader-emission.md) | Remaining process runtime support and source-shaped emission | First slice |
| [Source/runtime signals](ir-signal-plan-export.md) | Cooperative signal behavior without native schedule replay | Process/reader generation |
| [Checkpoint regression](ir-signal-checkpoint-emission.md) | Actual runtime/generated dispatch and local-protection proof | Source/runtime signals |
| [Remaining runtime](cpp-transpiler-runtime-before-ir.md) | Common glob/rglob selector delivered; remaining value/OS helpers and complete library ownership gates | Bounded alignment + process/reader + regex owners |
| [Language completion](cpp-language-completion.md) | Remaining emitter families, ERR attempts, complete admitted-surface accounting | Runtime + regex + checkpoint owners |

Source/fact retention and bounded runtime migration were the initial
independent tracks after baseline preparation. Their delivered milestones
remain valid. The [native-free frontend owner](cpp-backend-independent-frontend.md)
is superseded, not an outstanding prerequisite. Source/runtime signals and
the remaining language/runtime families are the substantive work.
Real source-driven generation through the existing producer is valid
acceptance; hand-written runtime pairs alone do not prove consumer support.

## Contract changes to account for

| Area | Current-main obligation / explicit boundary | Owner |
|---|---|---|
| Names and bindings | Unique conservative function names; canonical lexical identities; actual global storage; fresh private lifetimes | Baseline, source facts |
| Signatures/results | One collection signature, strict nonaliasing, forwarded slots; effective void/status/int and compatible forwarding | Source facts, first slice |
| Taint/captures | DD127/128 ownership and adjacency; received versus own taint; buffer copies versus kernel reads | Source facts, first slice, process/reader |
| Termination/failure | Orderly exit at every status; explicit fail including zero; fatal versus recoverable causes; no implicit inherited unchecked mode | Runtime alignment |
| ERR attempts | DD136 owned recovery attempts, best-effort markers, readonly imports, and value sinks | Language completion |
| Collection publication | Accumulating ordinary fillers, fresh immutable scratch, unchanged target on failed batch, ordinary replacement, map identity | Runtime alignment; regex/process for their producers |
| Iteration/cells | Sorted entry snapshots for map keys, source-ordinal Array traversal over current population, runtime-key unset, ordinary-word keys, checked scalar/cell types | Runtime alignment, source facts |
| Values | Lookup text/presence versus eager default values; present-empty; counted bytes and current cstring escapes | Source facts, language completion |
| New operation families | DD137 slice, common glob/rglob selector, mkdtemp directory argument and cpath? delivered in the bounded generated surface; remaining redirect/control forms stay explicit | Runtime and language completion; regex primitives reused by selectors |
| Artifact seam | JSON version ~~10~~ 11 (journal 725 adds `isolated_captures`, which the consumer refuses); single-producer captures with expression-keyed facts and no capture scopes/body-origin kinds; optional EXIT/ERR, exact numbers/strings, source FD set, retained exec targets and shared SSA admission; no regex certificate/check-history protocol | JSON producer; journal 724 owns adoption acceptance |
| Signals | Whole-program relevance and every explicit/backend-emitted poll, including protected return/reader edges | Signal-plan bridge, checkpoint regression |

The completed baseline owner expanded this table into the tracked
[operation/fact inventory](cpp-current-main-inventory.json), with a
source-token census and operation/fact/owner omission controls. This table
remains a discrepancy seed, not a substitute for that maintained inventory.
For example, DD134's element-typed loop binder ~~is accepted but still pending
on the inspected main; the emitter must use the actual checked binder type,
not implement a different inference from that DD's desired future rule~~ was
accepted but pending when this table was written. Journal 725 implements it,
and the emitter's use of the checked binder type carried it unchanged: int
binders over an int array, an int map and an `@A` slot print native's output
through the consumer.
Broader evaluation-order and file-recovery tasks also remain distinct from
what current main has delivered. DG explicitly selected arguments-first
attached redirects throughout C++ ahead of the native repair; that named
exception is not permission to adopt other pending policies implicitly.

## Evidence and rollout

Producer changes use the native repository's existing real-CLI spec harness,
fresh historical test IDs, before/reversion controls, and predicted `mk gate`.
Use no compiler-internal bypass harness. New frontend structures preserve
both native and existing C-backend behavior, subject to separately identified
real bugs that must be resolved rather than copied.

C++ work uses its existing compiler/sanitizer/fault fixtures plus generated
source acceptance. Record producer commit, schema/profile, consumer/runtime
commits, compiler/stdlib, and exact fixture inputs for each result. A Linux
GCC/Clang result does not imply Apple libc++ or AArch64 execution. Carry
generated programs to the real Mac promptly. For regex, first admit literals
with that target's actual helper and freeze its distinct corpus; replay alone
cannot establish target syntax admission. Retain Darwin and sanitizer limits.

Each milestone updates its owner, journal, and current status.
Keep historical hand-written runtime results under their original baselines.
Do not silently regenerate expected output from either backend. A deliberately
wrong result, omitted semantic operation, or weakened refusal must turn the
appropriate acceptance gate red.

The planning commit did not implement the roadmap. DG subsequently approved
the linked-worktree integration and directed "start work on the plan".
Baseline preparation, shared facts, the JSON producer, bounded runtime
alignment and the independent first generated slice are complete. Its
frozen C++ corpus executes on Linux GCC/Clang and real Apple Clang/libc++;
[journal 724.055](../journal/724.055-first-generated-cpp-slice.md) and the
[capability manifest](../../sash-cpp/transpiler/README.md) record its exact
bounds. [Journal 724.057](../journal/724.057-target-regex-alignment.md) delivers JSON7
and regex with frontend-owned flow checks and actual selected-engine literal
admission, including Apple. [Journal 724.060](../journal/724.060-concurrent-generated-stages.md)
adds concurrent unmarked generated pipelines and direct scalar kernel-backed
pipeline captures. Journals [724.061](../journal/724.061-generated-stage-marks.md) and
[724.062](../journal/724.062-generated-stage-redirects.md) add stage marks and redirects,
with JSON8 retaining actual native placement.
[Journal 724.063](../journal/724.063-generated-parent-readers.md) adds parent streaming
readers, separate truth/status forwarding and destination-specific transfers
through reader cleanup.
[Journal 724.064](../journal/724.064-generated-jobs-and-wait-latches.md) adds background
jobs, separate wait/ordinary statuses, inherited lexical inputs and bounded
direct job exec, preserving current native's wrapper-PID contract.
[Journal 724.065](../journal/724.065-persistent-descriptors.md) adds close and
non-executing persistent redirects, with whole-list rollback and atomic
invoker-channel rebinding.
[Journal 724.066](../journal/724.066-ordered-redirects-and-exec-targets.md) adds lazy
persistent targets, consistent arguments-first C++ ordering under DG's ruling,
and JSON9 resolved exec-target retention used by direct jobs. Native timing
observations are no longer C++ placement instructions; an ordinary timing
table is not a prerequisite.
[Journal 724.067](../journal/724.067-process-replacement-and-generated-err.md) delivers
general replacement using retained targets, temporary attached setup and
actual PID preservation across main/functions/handlers/children. Generated
ERR operational failures terminate once instead of escaping as host exceptions;
this does not implement ERR attempts. DG kept correct C++ setup forwarding
and backlogged the native defect, which journal 746 has since repaired. ~~The
generated corpus's pinned native divergences (`exec-setup`,
`forward-external`) need updating when this branch takes main.~~ Neither is
pinned any longer; journal 751 removed `exec-setup`'s.
[Journal 724.068](../journal/724.068-general-kernel-captures.md) delivers structured
kernel-backed captures with lexical body isolation, complete RHS publication,
source newline treatment and selective capture-I/O status projection.
[Journal 724.069](../journal/724.069-compiler-managed-buffer-captures.md) adds real
compiler-managed buffer transport selected from retained acquisitions, with
mixed nested captures, child detachment and parent-reader ownership. Its
native single-echo repair restores ordinary trailing-LF completion rather
than copying that defect into C++.
[Journal 724.070](../journal/724.070-ordered-operand-captures.md) removes the capture
binding-RHS restriction. Existing owned temporaries, lazy evaluation and
capture/publication paths now serve otherwise-admitted operand positions;
outer handling does not reach into those operands. Native's word-order
discrepancy remains an explicit independent expectation and backlog owner.
[Journal 724.071](../journal/724.071-predicate-capture-conditions.md) delivers eligible
named-predicate capture conditions with independent bytes, Boolean truth and
full signed status. Redirected calls preserve truth and ordered collection
arguments; interrupted attempts leave the target unchanged. The coupled
`until` repair uses the existing condition-negation status projection.
[Journal 724.072](../journal/724.072-ordinary-file-slurps.md) delivers ordinary checked
file slurps through in-process counted reads, once-only ordered filenames,
source LF completion and checked publication. The coupled native runtime
repair rejects embedded filename NUL rather than opening its prefix.
[Journal 724.073](../journal/724.073-redirected-results.md) delivers generic redirected
discard and compatible void/status/int forwarding. Results survive descriptor
restoration; handled setup/restoration failure becomes false/status 1 without
catching operand/body failures or rolling back effects. Captured predicates
apply that same attached-redirect rule; native discrepancies retain named owners.
[Journal 724.074](../journal/724.074-status-producer-forwarding.md) extends compatible
named-status forwarding to admitted tests, arithmetic predicates, negation,
lazy lists and capture conditions through shared condition emission. Full
numeric status and Boolean truth remain independent, including EOF retaining
a preceding nonzero status. Logical forwarding outside a checked status body
then refused explicitly instead of silently losing an anonymous body's result.
DD139 has since retired anonymous capture bodies altogether.
[Journal 724.075](../journal/724.075-sole-reader-pipeline-captures.md) repairs sole
parent-reader pipeline captures through the existing stdout-body path,
preserving parent effects and reader cleanup. The process/reader owner is
complete after reconciling the remaining refusals with their existing owners,
not merely after delivering capture transport. DD139 now requires those reader
pipelines inside named functions, not directly in captures. Direct slurp
conditions remain native work; anonymous status returns are retired by DD139.
Self-tail calls and
remaining core forms retain language completion. Command-bearing exec already
uses retained canonical resolved targets.
The next signal delivery implements source/runtime behavior and actual
checkpoint-placement regression; it does not wait for native-free IR
production. Native poll retention remains diagnostic
evidence, not a required execution plan. Signal capability remains unavailable.
[Journal 724.091](../journal/724.091-core-collections-filesystems.md) delivers the
common `glob`/`rglob` selector and bounded core/list/collection/filesystem
forms, including cwd mutation, temporary directories, source-ordinal Array
loops and caught test attests. Its Linux GCC/C++17 evidence is separate from
earlier cross-toolchain campaigns. The [capability manifest](../../sash-cpp/transpiler/README.md)
defines the exact admitted subforms; signals, ERR attempts and remaining
emitter families are still open.
[Journal 724.092](../journal/724.092-compound-updates-and-substrings.md) adds scalar/cell
append, normalized arithmetic cell compound statements and String substring
modifiers without changing the producer, JSON or runtime. Shared checked facts,
stable address/old-value evaluation and completed-result publication remain the
contract; native scalar append ordering is measured against its existing repair
owner, not copied into C++. The broad core and collection/filesystem owners
remain active.
This coordinator is not complete; main adoption does not finish its remaining
language and platform owners.

## Main moved to JSON10 (2026-12-13)

DD#139 gives a capture exactly one producer statement: a function call, a
value builtin, an external command or a pipeline of those. Main's IR moves to
version 10. `command_substitution` carries `producer` instead of `body`, the
`capture` scope owner and origin body kinds are gone, and a capture's
acquisition, result and output observations are keyed by the capture
expression. The consumer then read version 9 and required migration.
[Journal 724](../journal/724-cpp-main-adoption.md) now owns that IR10 migration
and the whole-branch adoption; the migrated consumer/corpus acceptance passed.
Main's producer change alone does not establish consumer acceptance.
