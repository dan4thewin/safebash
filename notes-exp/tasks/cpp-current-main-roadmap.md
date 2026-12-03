---
title: "Align the C++ transpiler with current main and deliver generated programs"
status: open
priority: P1
kind: feature
depends:
  - cpp-language-completion
gates:
  - "the pinned current-main contract inventory accounts for every admitted source operation"
  - "one readable versioned JSON capture supplies shared compiler facts without private re-inference"
  - "the representative first slice runs through the actual producer and Rust-to-C++ consumer"
  - "remaining language families are delivered against their owners, not silently omitted"
---

## Selected direction

[DD#16](../decisions/DD16-current-main-and-structured-json-ir.md) records
DG's accepted choices. This is the coordinator, not another implementation
owner. **The first generated slice is an intermediate delivery milestone;
it must not wait for full runtime or language completion.**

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
| [Regex target alignment](cpp-regex-target-alignment.md) | Target-consistent admission/proofs/results and computed-template translation | First slice |
| [Process/reader generation](cpp-process-reader-emission.md) | Remaining process runtime support and source-shaped emission | First slice |
| [Signal-plan bridge](ir-signal-plan-export.md) | Shared compiler plan mapped onto generated execution edges | Process/reader generation |
| [Checkpoint regression](ir-signal-checkpoint-emission.md) | Presence and actual protected-placement proof | Signal-plan bridge |
| [Remaining runtime](cpp-transpiler-runtime-before-ir.md) | Other value/OS helpers and complete library ownership gates | Bounded alignment + process/reader + regex owners |
| [Language completion](cpp-language-completion.md) | Remaining emitter families, ERR attempts, complete admitted-surface accounting | Runtime + regex + checkpoint owners |

The two immediately actionable implementation tracks after baseline
preparation are source/fact retention and bounded runtime migration.
The Rust consumer can be developed against documented fixtures while the
producer is being built, but only real producer output closes its milestone.
No new hand-written pair advances the generated-slice completion gate.

## Contract changes to account for

| Area | Current-main obligation / explicit boundary | Owner |
|---|---|---|
| Names and bindings | Unique conservative function names; canonical lexical identities; actual global storage; fresh private lifetimes | Baseline, source facts |
| Signatures/results | One collection signature, strict nonaliasing, forwarded slots; effective void/status/int and compatible forwarding | Source facts, first slice |
| Taint/captures | DD127/128 ownership and adjacency; received versus own taint; buffer copies versus kernel reads | Source facts, first slice, process/reader |
| Termination/failure | Orderly exit at every status; explicit fail including zero; fatal versus recoverable causes; no implicit inherited unchecked mode | Runtime alignment |
| ERR attempts | DD136 owned recovery attempts, best-effort markers, readonly imports, and value sinks | Language completion |
| Collection publication | Accumulating ordinary fillers, fresh immutable scratch, unchanged target on failed batch, ordinary replacement, map identity | Runtime alignment; regex/process for their producers |
| Iteration/cells | Sorted entry snapshots for map keys, runtime-key unset, ordinary-word keys, checked scalar/cell types | Runtime alignment, source facts |
| Values | Lookup text/presence versus eager default values; present-empty; counted bytes and current cstring escapes | Source facts, language completion |
| New operation families | DD137 slice; glob/rglob; mkdtemp directory argument; cpath?/redirect proofs | Runtime and language completion; regex for rglob |
| Artifact seam | JSON version 6; optional EXIT/ERR, exact numbers/strings, source FD set, shared SSA admission and explicit validation/target provenance | JSON producer |
| Signals | Whole-program relevance and every explicit/backend-emitted poll, including protected return/reader edges | Signal-plan bridge, checkpoint regression |

The completed baseline owner expanded this table into the tracked
[operation/fact inventory](cpp-current-main-inventory.json), with a
source-token census and operation/fact/owner omission controls. This table
remains a discrepancy seed, not a substitute for that maintained inventory.
For example, DD134's element-typed loop binder is accepted but still pending
on the inspected main; the emitter must use the actual checked binder type,
not implement a different inference from that DD's desired future rule.
Broader evaluation-order and file-recovery tasks also remain distinct from
what current main has delivered.

## Evidence and rollout

Producer changes use the native repository's existing real-CLI spec harness,
fresh historical test IDs, before/reversion controls, and predicted `mk gate`.
Use no compiler-internal bypass harness. New frontend structures preserve
both native and existing C-backend behavior, subject to separately identified
real bugs that must be resolved rather than copied.

C++ work uses its existing compiler/sanitizer/fault fixtures plus generated
source acceptance. Record producer commit, schema/profile, consumer/runtime
commits, compiler/stdlib, and exact fixture inputs for each result. A Linux
GCC/Clang result does not imply Apple libc++ or AArch64 execution. Carry the
same generated corpus to the real Mac promptly after the first Linux slice;
retain existing Darwin and sanitizer task limits.

Each milestone updates its owner, experiment journal, and current status.
Keep historical hand-written runtime results under their original baselines.
Do not silently regenerate expected output from either backend. A deliberately
wrong result, omitted semantic operation, or weakened refusal must turn the
appropriate acceptance gate red.

The planning commit did not implement the roadmap. DG subsequently approved
the linked-worktree integration and directed "start work on the plan".
Baseline preparation, shared facts, the gated JSON 6 producer, bounded runtime
alignment and the independent first generated slice are complete. The same
frozen C++ corpus executes on Linux GCC/Clang and real Apple Clang/libc++;
[journal 055](../journal/055-first-generated-cpp-slice.md) and the
[capability manifest](../../sash-cpp/transpiler/README.md) record its exact
bounds. Regex target alignment and process/reader generation are the next
owners; later families remain open. This coordinator is not complete, and
adoption onto main remains separate.
