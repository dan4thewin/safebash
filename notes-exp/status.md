title: C++ transpiler status
modified: 2026-12-02

# Current status

## Focus

Continue DG's authorized [current-main roadmap](tasks/cpp-current-main-roadmap.md)
in `/home/dg/src/safebash-cpp-work`, branch `cpp-current-main-integration`.
The protected native main (`85299be9`), original experiment checkout
(`6b65b662`) and detached reference worktrees remain unchanged. Worktree
indexes, locks, databases and build products stay independent. Main adoption
and removal of the old checkout are not part of this authorization.

The canonical **JSON version 6 producer is implemented and gated**. It
replaces Janet, retains a source-shaped tree
plus linked actual compiler facts, and uses the shared SSA taint backstop
before export. Existing bypasses are reported, not silently certified.
One driver-prepared payload supplies stdout and native embedding;
extraction is verbatim. See [the wire reference](../docs/IR.md),
[the producer owner](tasks/emit-ir-json-for-c-transpiler.md) and
[journal 054](journal/054-structured-json-ir.md).
The ordinary gate has 13,732 passing checks and twenty-two skips, with
exactly forty additions, twenty-two intended retirements and no status flips.

The shared source/fact work includes C-style loop sections and continuation,
honest source identities/origins, lexical ownership, checked scalar/collection
types, function/call signatures, operand roles and source descriptors.
Result selection, consumption contexts, operational checks, capture transport
and frontend input observations remain distinct. Native lowering observations
are qualified evidence, not an executable SSA interface or a portable signal
plan. The [source/fact owner](tasks/ir-checked-source-facts.md) records the
preceding milestones; journals 030-053 retain their detailed evidence.

## Next deliveries

Finish [bounded runtime alignment](tasks/cpp-current-main-runtime-alignment.md):
typed references/forwarding and fresh locals, owned counted values and
absence distinctions, checked i64, capture outcome/publication and generated
driver ownership. Cause-based exit/fail, fatal forks, complete-batch append,
fresh scratch construction and sorted key snapshots are already delivered
([journals 027](journal/027-cause-based-exit-and-fail.md),
[028](journal/028-fatal-fork-propagation.md) and
[029](journal/029-collection-publication.md)).

Then deliver the [independent Rust reader/emitter and first generated slice](tasks/cpp-first-generated-slice.md).
It must use real producer JSON, reject unsupported/malformed input throughout
the document, emit readable C++17 functions/control flow, and execute the
generated corpus with GCC and Clang. Apple Clang/libc++ requires its own
actual result or a concrete access blocker. No JSON-only or hand-written-pair
result completes this milestone.

Regex, pipelines/jobs/public wait, signals and ERR call attempts retain their
later roadmap owners. Signal planning and target-regex proofs are explicitly
unavailable in JSON 6; the first consumer must refuse those features.
The source-operation/fact/owner [inventory](tasks/cpp-current-main-inventory.json)
still has `consumer_implemented: false`.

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
