# Retain arithmetic input types without reinterpreting words

**2026-12-02.** Continuing DG's authorized current-main transpiler roadmap,
the AI retained arithmetic input types at the shared checker, following
`27e75210` on `cpp-current-main-integration`. This is a bounded fact-retention
milestone, not a language change, complete conversion model or JSON delivery.
Native main remains separate.

## Input types, not an unconditional integer label

`CheckedTypes.arithmetic_inputs` joins existing arithmetic source IDs to the
types read before conversion. Scalar reads, collection cells, grouped
variable reads and imported parameter expressions retain their actual
String/Int distinction. Unknown collection slots remain explicitly unknown;
missing source IDs remain missing. Imported expressions agree with their
retained scalar-word facts rather than being relabeled Int.

Collection happens after successful type convergence, through the existing
scoped statement pass. It therefore sees each function's actual forwarded
collection signature and final private-variable types. A private copy before
its integer source's assignment distinguishes the converged answer from
the first body pass; a global-only forward copy would not, because top-level
typing already precedes function-body checking.

The resolver's existing interpretation identifies invocations, which remain
in `CheckedTypes.operations`, not the arithmetic-input map. Intrinsic word
operands and quoted map keys are also not arithmetic inputs merely because
their temporary parser carriers are arithmetic-shaped.

Canonical arithmetic-root discovery now supports an interpreted value walk
shared with operation discovery. `value_children` is total over the
arithmetic enum and applies the existing intrinsic-word/quoted-key boundary.
Ordinary expression traversal still reaches arithmetic embedded in those
words. The assertion uses structural arithmetic descent below the shared
roots, independently of the pruning it is testing.

## Evidence and corrected fixtures

Two assertions in the existing cross-pass test module pin 25 known input
occurrences and two unconstrained-slot occurrences. They cover forwarded
integer/string arrays and maps, grouped and dollar reads, imported defaults
and requires, an attest conversion source, C-for sections, a wait selector,
an EXIT read, missing IDs and the private-copy convergence witness.

The final known fixture prints:

```text
11 56
8
0
0
1
-1
11
```

The unconstrained fixture prints `ready`. Both fixtures pass frozen-original
and current native/C compilation and execution with exact output, status
and empty diagnostics. Their Janet and C artifacts are byte-identical.

An intermediate fixture used `(strlen "$x")`-shaped quoted word syntax
inside arithmetic. The frozen original rejects that shape with SB4020;
minimal quoted/arithmetic-quoted probes reproduce the refusal. DD58 and
the tokenizer do not establish an ordinary quoted-word argument grant.
The fixture now uses the already-accepted parameter-expansion cell-index
form. Nested arithmetic in a quoted map key remains covered. No parser
repair, extra language permission or native bug claim follows from this
fixture correction.

Eight independent compiled mutations fail exactly their predicted assertions:

| Mutation | Failed assertion |
|---|---|
| Omit the input map | both |
| Invent String for unknown arithmetic slots | unconstrained |
| Relabel imported inputs Int | both |
| Traverse intrinsic words as arithmetic values | both |
| Traverse quoted map-key carriers as arithmetic values | known |
| Record invocations as reads | known |
| Fabricate missing arithmetic source IDs | known |
| Retain first-body-pass inputs | known |

The last control differs only at `local_copy`, retaining String instead of
the converged Int. Each mutation produced a distinct compiled test binary;
the exact failed-test sets were checked, not just a nonzero runner status.
All eight mutations are restored, and all nine frozen positive source,
compiler/test-binary, runtime and lock identities match after rebuilding
and after the ordinary gate.

The first complexity measurement rejected the assertion helper's duplicate
root-discovery logic. Extracting the shared root helper removes that private
copy and satisfies the unchanged rubric: 19 touched functions, no violations.
All 26 binding invariant tests, formatting, strict Clippy including tests,
and totality checks pass without bypass.

The serialized ordinary gate passes
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13722 SKIPS=13`, rows
`8060736-8074457`: 6990 native passes, 6719 C passes and the same 13 C skips.
The sweep takes 373 seconds; the complete command takes 379.31 seconds.
Rust unit counts are 273/27/20. Independent comparison against
`8047014-8060735` preserves every identity and status, with no additions
or retirements.

Evidence is in the session's `files/cpp-arithmetic-input-facts-20261202/`:
immutable before/positive identities, final fixtures and artifacts,
minimal grammar controls, eight compiled loss controls and exact gate
comparison. Earlier intermediate fixture files were reused; the final
before/current artifacts describe the same legal final sources.

## Still open

The [shared-facts owner](../tasks/ir-checked-source-facts.md) remains open
for complete operation/conversion/result joins, consumption, capture
transport/provenance, descriptors, validation/target qualification and the
aggregate driver package. The artifact remains Janet schema 5.
Runtime alignment, canonical JSON, the independent Rust consumer and actual
generated C++ acceptance continue under DG's existing authorization.
