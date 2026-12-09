title: Canonical source preparation
date: 2026-12-09

# Canonical source preparation

This is the first bounded implementation under DG's
[backend-independence direction](../decisions/DD16-current-main-and-structured-json-ir.md#backend-independence-clarified-2026-12-08).
The AI separated source preparation and fact ownership without changing
language behavior, JSON9, CLI admission or the consumer.

## Ownership boundary

`CheckedSource` now owns the resolver's original `SourceNames` and the
`BindingFacts` produced by `validate::check_binding_facts`, alongside the
readable/bound trees, actual checked types and shared function/semantic
analyses. `prepare_source` obtains those existing results without invoking
native lowering. It introduces no second analysis or private walker.

`prepare_program` consumes that source package for the existing transformation
and lower-dependent checks. Native SSA retains a cloned name table for its
current consumers. Scratch checking, signal planning, regex proof, terminal
checking, dead-variable checking and the output-specific SSA taint gate keep
their order and policy. Transform diagnostics still precede SB5050.

JSON's scopes, bindings, node contexts and references now use the source-owned
names. Const declarations and scratch constructions likewise use the canonical
source facts. **ERR imports are different:** the completed set is produced by
the late terminal gate, not source declaration collection. Export therefore
still reads `ssa.binding_facts.err_imports`, preserving absent versus empty.
Native immutability, global storage, descriptors, dependencies and lowering
observations remain on their existing paths.

This is deliberately not a renamed native pipeline. A callable source phase
does not make the compiler crate or its CLI native-independent. The
[frontend owner](../tasks/cpp-backend-independent-frontend.md) remains open
for the remaining producers, required safety checks and real native-free
source-to-C++ build/run.

## Independence controls

The new API regression serializes a legally prepared program through the real
JSON exporter, clears only native name/const/scratch copies, and serializes
again. The five source-fact groups must remain unchanged, with nonempty
positive witnesses. It does not rerun validation on the deliberately corrupted
internal package.

Before production changes, that regression failed for all five groups.
An earlier fixture used the illegal `echo @_words` spelling and received
SB5030; that run is not an ownership negative control. The corrected fixture
uses `echo "$(join _words ,)"` and reaches the intended assertion.

Two independent export reversions in a private source copy fail precisely:

| Reversion | Changed groups |
|---|---|
| Read names from native SSA again | `scopes`, `bindings`, `node_scopes`, `references` |
| Read const/scratch from native SSA again | `binding_properties` |

The existing source-join assertion now calls `prepare_source` directly,
retaining its name/type/signature/body correspondence checks. A private panic
at native lowering is reached by the native-preparation assertion, proving
the sentinel is installed; the source-only assertion still passes. This
proves that boundary, not the eventual native-free build.

Each mutation campaign used the shared gate lock and an independent Cargo
target. Every private mutation is restored; both source files match the live
positive exactly, and all 26 `prepared_` assertions pass in the restored copy.
The live compiler and sources never contained those mutations.

## Preservation

Two legal real-CLI fixtures cover const/private scratch/function capture and
typed slots, nested acquisition, source descriptors, EXIT and late ERR imports.
Frozen-before and current native/C executions match independently authored
stdout, status zero and empty stderr. Ordinary JSON, C++-profile JSON, emitted
C, manifest and embedded source/IR/manifest are byte-identical for each
fixture: fourteen artifact payloads. Runtime and lockfiles are unchanged.

The existing C++ slice was regenerated from source using the current producer,
its matching native runtime and a freshly built actual C++ regex validator.
Fresh, separate build/corpus directories pass 168 generated C++ executions,
167 native comparisons, 211 consumer boundary cases and 100 runtime groups
with GCC 9.4/C++17. Authored C++ expectations and explicit native ordering-gap
expectations remain intact; no corpus or consumer behavior was changed.

The ordinary `NEW=0 FLIPS=0 RETIRED=0 TOTAL=13786 SKIPS=22` gate passes at
rows 8514922-8528707: 7,022 native and 6,764 C identities, 13,764 passing and
22 existing skips, with no failures, flips, additions, retirements, ghosts or
plan mismatches. The sweep took 396 seconds. Compiler/convert/expand units
pass at 301/27/20; this unit adds one API assertion and no source specs.
Formatting, strict Clippy and totality pass, and all six touched functions
satisfy the unchanged complexity rubric.

The inventory and its three omission controls pass. All 281 structured Rust
citations (226 unique, across crates) resolve; six Markdown documents render
and 305 local file/directory links resolve. This is not a check of every
existing Markdown anchor. An initial private link check incorrectly treated
directory links as missing files; correcting that checker required no
repository change.

The source/fact inventory and architecture guide distinguish the new canonical
ownership from still-native properties. The trace track's existing JSON9
boundary does not change. Native main, the other checkouts and the separately
backlogged prompt-EXIT/taint policies are outside this implementation.
