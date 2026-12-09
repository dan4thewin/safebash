title: Source-owned private entry
date: 2026-12-09

# Source-owned private entry

Under DG's [backend-independence direction](../decisions/DD16-current-main-and-structured-json-ir.md#backend-independence-clarified-2026-12-08),
the AI removed the consumer's declaration inventory built from native
initialization visits. This is a bounded dependency removal, not a new
language lifetime rule or a complete native-free frontend.

## Reuse the checked owner and type

The resolver already identifies every binding's lexical owner and every
body's scope. The checker already supplies the binding's actual scalar or
collection type. C++ function and anonymous-capture entry now select bindings
owned by that exact body scope and value-initialize them in canonical-name
order. There is no second ownership/type analysis or native assignment replay.

The two emitter entry sites remain named functions and stdout-body callbacks.
Globals are initialized separately. Enclosing locals, inherited arguments and
A-E slots, and predicate-only binders are not newly owned by either entry.
Repeated calls/captures therefore retain their existing private freshness
without resetting shared or enclosing state.

The earlier producer assertion
`bindings::private_entries_join_source_bodies_and_owned_bindings` already
joins 39 actual native initializations and 19 body entries to these source
owners. Its fixture covers all six scalar/collection combinations, conditional
bindings, nested captures, enclosing/global/slot writes, repeated and self-tail
calls, children, predicates and an EXIT capture. The producer's initialization
mechanism and that assertion are unchanged.

`Checked.entries` and the native completeness requirement are removed.
JSON9 still requires `facts.native_lowering.private_initializations`;
an empty array means no supplied observations, not missing source declarations.
Every supplied row still needs a real origin/body, a binding owned by that
body, a non-global owner, the correct native storage type and a unique
binding/version/origin tuple. Optional evidence is not permission to accept
inconsistent evidence.

## Boundary and independent controls

Four boundary cases remove only that array's contents from the accepted
`functions`, `inputs`, `capture-scopes` and `buffer-scopes` documents. Each
requires byte-identical C++ to the preceding accepted corpus and clean
`--check` behavior. All four fail on the frozen original consumer specifically
with `missing actual private-entry initialization`; all pass on the repair.
They cover disjoint same-spelled locals, repeated scalar/array freshness,
enclosing state and inherited input contexts in both capture transports.

The old empty-array refusal is replaced by a missing-field refusal. A new
dangling-body-origin case pins validation of supplied evidence. The complete
boundary suite passes 216 cases against the preceding corpus, rather than
generating new expectations with the modified consumer.

Two independently compiled controls use a private consumer source copy and
its own Cargo target under the shared gate lock:

| Mutation | Exact failed cases |
|---|---|
| Include global-owned bindings in every private entry | All four source-entry C++ equality controls |
| Silently skip initialization rows with unknown origins | Only the new dangling-origin refusal |

The six-case focused cohort passes before mutation and after restoration.
Both failure sets and messages match their predictions. The private source
is byte-identical to its positive snapshot again; live source was never
mutated by these controls.

The first normal consumer check caught the now-unused `id` import left by
removing the native completeness loop. Removing the import repairs that
directly coupled cleanup; formatting, strict Clippy and the locked release
build then pass. The failed log is retained, not counted as successful
validation.

## Full acceptance

The serialized ordinary gate passes with
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13790 SKIPS=22`: rows 8556284-8570073,
7,024 native and 6,766 C checks, 13,768 passing and the same 22 skips.
All 13,790 preceding identities/statuses are unchanged. Units pass at
305/27/20, and the sweep takes 391 seconds. No native spec or unit was added.

Fresh proof-local GCC 9.4.0/C++17 products and corpus pass 168 generated
executions, 167 native comparisons, 216 consumer boundary cases, 100 runtime
groups and four regex-helper I/O cases. The native compiler/runtime and
handwritten C++ runtime sources are unchanged. This is not a new Clang, Apple,
sanitizer, coverage or ARM campaign.

The frozen-input boundary run reproduces all 119 previously accepted C++
files byte-for-byte. Comparing the independently generated fresh corpus
initially stopped on six exec-fault fixtures: their literal temporary paths
differ because the unchanged harness allocates a new `sash-cpp-exec-*`
directory. The other 113 files are byte-identical; inspection and exact
comparison establish that those six differ only in that one recorded path
prefix. No generated file, manifest hash or runtime expectation was rewritten.

The inventory and its three omission controls pass; all 300 Rust citations
(239 unique) resolve. Eight changed Markdown records render, with 259 local
links and three anchors resolved. The inventory delta is exactly the three
binding availability, missing-work and evidence fields.

## Remaining dependency

The [whole-path owner](../tasks/cpp-backend-independent-frontend.md) remains
open. Capture-result meaning, reader completion, other admission joins,
synthetic/late properties and shared scratch/regex/handler/terminal/taint
checking still need their backend-independent paths. The current CLI still
enters native preparation. JSON9, producer admission, native initialization,
runtime behavior and the open native signal-timing boundary are unchanged.

Evidence and frozen products remain in the session's
`files/cpp-source-private-entry-20261209/`.
