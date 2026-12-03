title: C++ transpiler status
modified: 2026-12-03

# Current status

## Focus

Continue DG's authorized [current-main roadmap](tasks/cpp-current-main-roadmap.md)
in `/home/dg/src/safebash-cpp-work`, branch `cpp-current-main-integration`.
The protected native main (`85299be9`), original experiment checkout
(`6b65b662`) and detached reference worktrees remain unchanged. Worktree
indexes, locks, databases and build products stay independent. Main adoption
and removal of the old checkout are not part of this authorization.

**The first real source-to-JSON-to-C++ slice is delivered.** The independent
Rust CLI emits readable C++17 functions and structured control from checked
JSON 6, using retained identities/types/signatures rather than compiler
internals or private inference. Sixteen source fixtures have nineteen
executions on Linux GCC/Clang, GNU ASan and real arm64 Apple Clang/libc++,
all from the same frozen generated corpus. Seventy-two boundary-control
groups and eleven compiled semantic reversions pin refusals and behavior.
See the [capability manifest and build route](../sash-cpp/transpiler/README.md)
and [journal 055](journal/055-first-generated-cpp-slice.md).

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
by generated programs. Existing append/scratch runtime primitives do not
imply that those source filler forms are admitted by the consumer.

Regex, pipelines/jobs/public wait, signals and ERR call attempts retain their
later roadmap owners. [Regex alignment](tasks/cpp-regex-target-alignment.md)
and [process/reader generation](tasks/cpp-process-reader-emission.md) follow
this milestone. Signal planning and target-regex proofs remain explicitly
unavailable in JSON 6; the consumer refuses those features, along with general
or buffer-backed captures and the other documented unsupported subforms.
The source-operation/fact/owner [inventory](tasks/cpp-current-main-inventory.json)
now records the bounded implementation, not whole-family support.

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
