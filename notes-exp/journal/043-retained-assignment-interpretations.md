# Retain the checker's assignment interpretations

**2026-12-02.** Continuing DG's authorized current-main transpiler roadmap,
the AI retained assignment and collection-construction interpretations at
their existing type-checking decisions. This bounded milestone follows
`f8cd9208` on `cpp-current-main-integration`. It introduces no language rule,
runtime behavior or artifact-format change.

## A word's type is not its destination

The shared scalar classifier correctly calls the source word `007` a string.
An integer declaration nevertheless admits that literal as the integer 7.
Changing the word classification would lose the distinction needed by both
human-readable IR and an independent consumer.

`CheckedTypes.assignment_values` now retains that additional interpretation,
keyed by the actual value expression's source ID. Scalar declarations,
inferred and existing assignments, cell writes and collection elements retain
their destination type. Known integer destinations additionally retain the
admitted literal's parsed `i64`; admission and retention use the same helper.
String destinations do not gain numeric conversions merely because a word
looks numeric.

Collection roots retain their array/map kind and element type. Array-to-map
construction also retains the resolver's canonical source identity; the
explicit disposition remains on its original expression. Declaration kind
comes from the existing declaration classifier, not an environment in which
the new collection has not yet been registered.

Unconstrained slots retain unknown destinations rather than provisional
String/array answers. Their literal elements receive unknown interpretation
records without adding new type refusals. Each body-typing iteration clears
and rebuilds this table: a forward-inferred global cannot keep its first
speculative answer after convergence. Unidentified API-created expressions
remain unidentified, with no manufactured record keys.

The original diagnostics, first-binding behavior, declaration registration
order and map-conversion checks remain. No exporter-private inference pass
or new traversal was introduced.

## Evidence

Two assertions in the existing cross-pass test module join actual source
IDs, canonical bindings, word types and destination interpretations.
The known fixture supplies 39 records across all four collection types,
forwarded slots, scalar inference/replacement/append, cells, a capture and
EXIT. Its forward global changes from a speculative String interpretation
to the final Int answer. The uncalled forwarding fixture retains two unknown
collection roots and four unknown scalar uses.

Eight independent compiled controls each fail exactly the predicted API
assertions:

| Mutation | Failed assertion |
|---|---|
| Omit assignment recording | both |
| Lose admitted integer-literal values | known |
| Lose the canonical conversion source | known |
| Replace map destination kinds with arrays | known |
| Invent a scalar type for unknown slots | unconstrained |
| Invent a collection type for unknown slots | unconstrained |
| Keep first-pass scalar observations | known |
| Manufacture IDs for unidentified expressions | known |

All mutations are restored. The eight frozen positive source/compiler/
runtime/lock identities match. Both exact final fixtures also run through
the frozen original and current real CLIs, in native and C, with identical
expected stdout, status 0 and no compiler/runtime diagnostics. Both Janet
and emitted-C artifacts are byte-identical.

The initial test-helper build failure and invalid map-conversion fixtures
are retained as setup failures, not behavior evidence. Normal CLI validation
correctly refused the parenthesized splat with SB4031 and the bare splat with
SB5058. The final fixture uses alternating `key value` elements and the
existing explicit `@{words:?even}` disposition before either before/current
execution is accepted.

The serialized ordinary gate passes
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13714 SKIPS=13`, rows
`8033300-8047013`: 6986 native passes, 6715 C passes and the same 13 C skips.
The sweep takes 371 seconds; the complete command takes 408 seconds.
Rust unit counts are 269/27/20. The independent row-block comparison with
`8019586-8033299` preserves every identity and status, with no additions or
retirements. Formatting, strict Clippy, totality and the live touched-function
complexity rubric pass without bypass.

Evidence is in the session's `files/cpp-assignment-interpretations-20261202/`:
the baseline, frozen positive, exact fixtures/artifacts, eight compiled
mutation patches/results, and ordinary gate.

## Still open

The [shared-facts owner](../tasks/ir-checked-source-facts.md) remains open
for arithmetic/default/sink and binder interpretations, complete operation
results and consumption, capture transport/provenance, descriptors, validation
and target qualification, and the aggregate prepared driver result.
The separate return-only String disposition exception remains unchanged.

The artifact is still Janet schema 5. Runtime alignment, canonical JSON,
the independent Rust consumer and generated C++ acceptance remain active
under DG's existing authorization; this prerequisite is not their completion.
