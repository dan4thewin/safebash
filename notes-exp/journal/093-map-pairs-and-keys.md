title: Pairwise Map conversion and Keys snapshots
date: 2026-12-10

# Pairwise Map conversion and Keys snapshots

DG asked to continue the C++ work after the trace and documentation
fast-forwards through `c7073b57`. The AI implemented checked String
Array-to-Map construction/replacement and command-form Map `keys`, using the
existing runtime helpers and source-shaped consumer. This follows the
[validated-IR contract](../decisions/DD16-current-main-and-structured-json-ir.md#validated-ir-boundary-clarified-2026-12-09):
the upstream producer supplies a valid program and its actual checked facts.
No producer, JSON9, runtime, native compiler or native spec implementation
changed in this increment.

The [capability manifest](../../sash-cpp/transpiler/README.md) defines the
admitted subforms. The [language owner](../tasks/cpp-language-completion.md)
and both core/collection workstreams remain open. Signals, ERR attempts and
main adoption remain separate.

## Checked references, not a second analysis

JSON9's `from_array` names an ordinary canonical binding, an A-E slot, or
function `args`. The conversion expression already retains its `BindingRef`.
The old check looked every spelling up as an ordinary binding and therefore
refused valid slot/args conversions before emission.

`validate_conversion_source` in
[reference checking](../../sash-cpp/transpiler/src/checked/references.rs)
joins that existing reference to the conversion name and actual source type.
Ordinary bindings use their canonical checked type; slots use their owning
function's checked collection signature; arguments are a String Array.
Identity disagreement and a non-String-Array source still refuse. The emitter
requires agreement with the actual checked String Map target.
No new inference, source validator, wire shape or native execution dependency
is introduced.

## Private pair conversion and publication

[Collection emission](../../sash-cpp/transpiler/src/emit/collections.rs)
reuses `map_pairs_elided`, `map_pairs_or` and `map_pairs_required` for
[DD99's existing dispositions](../../notes/decisions/DD99-read-family.md):

- `:~` drops an unpaired trailing element; otherwise-legal `:!` remains a
  producer-validated forced read, not a consumer taint exemption.
- `:-KEY` uses the literal key for the trailing value, including an explicit
  empty key. A repeated key retains the last value.
- `:?MSG` requires an even population. Absent or empty message text becomes
  `<name>: odd number of elements for map pairs`; nonempty custom text stays.

The existing narrow `source_require` adapter maps the helper's `CommandError`
from public helper status 2 to source status 1. Allocation faults are not
caught. An outer call's result discard cannot catch a failed conversion inside
the body. This implements the conversion's default message, not every remaining
DD77 default-message site.

The helpers traverse present elements, preserving counted bytes and the source.
Existing assignment emission begins scratch construction before operands,
builds the whole private result, and replaces the target only on completion.
An ordinary target survives a failed requirement; a newly declared target
remains empty; repeated scratch construction cannot resurrect old contents.
There is no second scratch-reset or publication mechanism.

An empty Map can arrive from the producer as an empty Array-shaped initializer
with an actual checked Map target. That legal normalization now constructs an
empty Map. It does not admit a nonempty Array literal as a Map or bypass the
checked target kind.

## Keys snapshots

Command `keys MAP TARGET` now shares `collection_fill` with the existing
fillers. `snapshot_keys` produces an independently owned, dense, sorted String
Array from a checked String/Int Map; `append_batch` publishes only the completed
batch. Ordinary targets retain prior elements, and a successful empty snapshot
appends nothing. Retained scratch-site entry expires old contents before every
construction, including an empty one.

Implicit targets, collection slots, repeated calls, empty Maps and counted-byte
keys use the same path. This is not Array-key support, source live-key looping
or an expansion of the public runtime's separate live traversal API.

## Focused evidence and native findings

Four source fixtures add ten generated and ten native executions:
`collection-pairs`, `collection-pairs-contexts`, `collection-keys`, and the
seven modes of `collection-pairs-failure`. They cover dense/empty/sparse
sources, duplicate/empty keys, every odd-tail disposition, counted NUL data,
forwarded/swapped slots, private sources, function arguments, forced reads,
scratch revisits, source preservation and ERR-visible publication state.
Five malformed-fact controls cover ordinary/slot/argument reference disagreement
and two source-type disagreements. Every fixture refuses on the frozen original
consumer in translation and `--check`.

Two native defects remain separate from intentional target differences:

- [Sparse pair conversion](../../notes/tasks/bug-map-from-sparse-array.md)
  bounds iteration by population but reads numeric indices, thereby pairing
  holes instead of present values. The exact standalone source prints
  `3:2::` where the contract requires `3:2:value:tail`, status 0 with no
  runtime diagnostic. The generated fixture has independent native and correct
  C++ expectations. Standalone C execution was not measured.
- The existing [map-literal loss owner](../../notes/tasks/bug-map-literal-drops-elements.md)
  gains evidence that `[""]=empty` vanishes before JSON export. The final Keys
  fixture supplies the empty key through an explicit cell store; that is a
  legal-input fixture, not a parser repair.

Native Keys insertion order versus C++ sorted snapshots is intentional.
The sparse-conversion loss is not. Neither defect is hidden by normalization
or called common-contract agreement.

The initial focused campaigns retain their incomplete outcomes: the first
refused normalized empty Maps; the second exposed the producer's missing key;
the third completed all execution and original-consumer controls but its
session-only boundary reporter lacked the `sash` option used for provenance.
A separate completed five-case report closes that reporting gap. No partial
campaign is relabeled as a full pass.

## Independently compiled regression controls

Each mechanism was rebuilt in an isolated consumer workspace and exercised
through generated programs or the malformed-fact harness:

| Mechanism | Required failures |
|---|---|
| Lose the conversion reference join | Three ordinary/slot/arguments refusal controls |
| Drop every odd tail instead of applying the fallback | Pair and contextual fixtures |
| Keep public helper failure status 2 | All seven requirement-failure modes |
| Omit generated default messages | Omitted and explicit-empty message modes |
| Publish the ordinary destination early | Existing, slot, discard, omitted and empty modes |
| Remove scratch entry expiry | Keys revisits and scratch requirement failure |
| Replace instead of append Keys | Keys fixture |
| Refuse normalized empty Maps | Keys fixture admission |

The early-publication prediction originally named four failures; execution
found five because the `discard` mode's helper also writes the global target.
The original mismatch remains archived. Its corrected confirmation names all
five; no expectation or product was weakened to force agreement.

There are eleven cohorts, eight distinct mechanisms, 109 generated executions
and 55 boundary cases. The empty-Map refusal intentionally prevents one fixture
from executing in that cohort. Positive/restored cohorts pass, every private
source is restored, and the private positive/restored consumers are byte-identical.

## Complete acceptance and preservation

The serialized ordinary gate passes `NEW=52 FLIPS=0 RETIRED=5 TOTAL=13841
SKIPS=22`: rows 8666612-8680452, native 7057/C 6784, 13,819 passing and the
same 22 C skips. All 13,789 retained preceding statuses are unchanged. The 52
new IDs are `rq.1`-`rq.16` in both modes and native `nb.1`-`nb.20`; only native
`tr.1`-`tr.5` retire. These are already-adopted trace changes, not new C++ specs.
The sweep takes 393 seconds; Rust unit counts are 309/27/20. Static accounting,
the independent comparison controls and ordinary unit/build prerequisites pass.

A fresh Linux GCC 9.4.0/C++17 `slice-test` campaign passes:
148 source fixtures, 221 generated executions, 220 native comparisons,
279 boundary cases, 106 runtime groups and four actual regex-helper I/O cases.
The boundary increment is nine: four new fixture-positive cases plus five
explicit malformed-fact controls. Formatting and strict consumer Clippy pass.
No new Clang, Apple, sanitizer, coverage or ARM campaign is claimed.

Independent verification checks the exact row-block additions/retirements,
raw execution reports, manifest and product hashes, 444 current payloads and
148 executable identities. All 144 predecessor JSON inputs reproduce their
exact frozen C++ with silent `--check`; their original manifest, 432 payloads
and 144 executables remain intact. Historical pre-trace products are not
mistaken for the rebuilt merged producer/runtime.

The first private accounting verifier accidentally copied the added-ID query
into its retired-count field. It rejected 52 against the prediction of five.
The separate before-minus-after query returned exactly the five expected trace
IDs; correcting the verifier passes without changing the product, gate,
predictions or recorded data.

Evidence is in the session's `files/cpp-map-keys-20261210/`: frozen baseline,
focused and formal boundary reports, compiled controls and restoration,
standalone sparse reproduction, gate/slice logs, complete fresh corpus,
predecessor retranslation and independent acceptance verification.
Protected native main, the original experiment and both reference checkouts
remain unchanged. The independent trace checkout is not edited; the existing
shared gate lock keeps its identity. Capability/inventory, owner and current
status records describe this bounded delivery without closing language completion.
Record validation also replaced native status's inherited link to the deleted
trace task with the current augmentor owner; no trace implementation changed.
