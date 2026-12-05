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

**Arguments-first ordering and lazy persistent targets are delivered.**
The independent Rust CLI emits readable C++17 from checked JSON9, including
retained resolved exec targets. DG explicitly selected arguments-first for
all admitted commands, stages, function calls and readers, ahead of the native
repair. Native timing rows remain observations, not C++ placement instructions.
Persistent targets evaluate immediately before application; operand failures
remain separate from setup handling, and whole-list descriptor rollback and
atomic invoker rebinding remain intact.

`--emit-ir --skip-regex-validation` delegates literal syntax to the selected
C++ engine; shared frontend language, immutable-value `r?` proof and taint
checks remain. No regex certificates or consumer flow checker are added.
The corpus has 75 sources, 78 C++ executions and 77 native comparisons, with
four explicit native-only file expectations for the pending ordering repair.
Linux GCC/Clang and actual arm64 Apple Clang/libc++ each admit their own corpus
and pass 169 consumer boundary groups. Runtime/generated execution passes on
all three and supported GNU ASan, with 92 runtime groups and four helper I/O
cases; ASan replays the GCC corpus.
The native preservation gate retains all 13,774 identities/statuses, including
the same 22 C skips. See the
[capability manifest](../sash-cpp/transpiler/README.md),
[wire reference](../docs/IR.md) and
[journal 066](journal/066-ordered-redirects-and-exec-targets.md) for scope,
independent controls, platform provenance and the corrected private-build
cache collision.

## Next deliveries

[Process/reader generation](tasks/cpp-process-reader-emission.md) is active.
Resolved-target retention is complete; next is general process replacement,
then general captures and real compiler-managed buffer transport. Existing
bounded jobs preserve native's wrapper/PID contract, and persistent setup
still checks under discard; no other pending native policies are adopted.
`glob` and `rglob` remain refused together under the
[remaining runtime's common-selector owner](tasks/cpp-transpiler-runtime-before-ir.md#remaining-directory-selectors).
Signal planning remains explicitly unavailable. Signals, ERR attempts and
other unsupported subforms retain their dependency-ordered owners.
The source-operation/fact/owner [inventory](tasks/cpp-current-main-inventory.json)
records bounded implementation, not whole-family support. Baseline, shared
facts, JSON, bounded runtime, first slice and regex owners are complete;
their journals retain historical evidence.

DG's [ordinary-native argument-certification change](../notes/tasks/regex-literal-argument-validation.md)
remains backlogged. The C++ export route already applies the intended stricter
parameter rule without changing ordinary native/C admission.
Native ordering, [value-read redirects](../notes/tasks/bug-read-value-literal-redirect-ice.md),
[scalar-read errors](../notes/tasks/bug-readline-error-reported-as-eof.md),
[PID narrowing](../notes/tasks/bug-wait-pid-selector-truncation.md) and
[latch loss](../notes/tasks/bug-handling-branch-drops-latch.md) retain their own
repair owners; an explicit C++ admission limit does not repair them.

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
