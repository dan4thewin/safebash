title: Compound updates and counted-byte substrings
date: 2026-12-09

# Compound updates and counted-byte substrings

DG asked to continue core language and collections/filesystem implementation.
The AI extended the independent consumer with scalar/cell source append,
parser-normalized arithmetic cell updates and String substring modifiers.
This follows the [validated-IR contract](../decisions/DD16-current-main-and-structured-json-ir.md#validated-ir-boundary-clarified-2026-12-09):
the producer supplies a legal program and actual checked facts. No producer,
JSON9, native compiler, runtime, native spec or public library API changed.

The [capability manifest](../../sash-cpp/transpiler/README.md) defines the
admitted positions. The [language owner](../tasks/cpp-language-completion.md)
and both core/collection workstreams remain open. Signals, ERR attempts and
main adoption are separate.

## Compound publication

The existing checked assignment path now handles String concatenation and
checked Int addition for source `+=`, plus the parser's normalized arithmetic
cell assignment operators. Existing scalar arithmetic compound statements
were already supported; this is not a new implementation of all arithmetic.
The wire's `Pow` variant does not imply source `**=` support: the current
parser rejects that spelling.

`updated_value` in
[statement emission](../../sash-cpp/transpiler/src/emit/statements.rs)
shares scalar and cell updates. It retains the old value before evaluating
the RHS, using checked target/element types and the RHS's checked assignment
fact. Arithmetic reuses the existing checked binary renderer rather than
duplicating overflow, division or shift rules.

An indexed update first evaluates its key once and reads an owned old value.
The RHS can mutate the index binding, replace the whole collection or delete
and repopulate it without invalidating that retained value. Only a completed
RHS and computation reach `set_cell` or the scalar store. Missing reads do not
insert cells, and a failed update publishes nothing. This is not a transaction
over the RHS: mutations it completed before failing remain visible to ERR.
Writes remain resultless. Whole-Array append retains its private batch path;
whole-Map append and compound capture conditions remain refused.

These are applications of DD31, DD86, DD123 and DD124 and the existing
experiment collection/arithmetic contracts, not new language decisions.

## Counted-byte substring emission

[Expression emission](../../sash-cpp/transpiler/src/emit/expressions.rs)
decodes the producer's normalized signed decimal offset and optional length,
then calls the existing `sash::substring`. This is not a second source parser
or a new runtime algorithm. Omitted length means the remainder; an explicitly
empty length and zero both mean an empty result. Negative offsets/lengths,
clamping and signed extremes keep the runtime's established contract.

The same path handles String variables and typed Array/Map cells through
forwarded slots. It preserves counted NUL bytes and individual UTF-8 bytes;
substring is not Unicode-character indexing. Computed keys evaluate once,
and absent-cell reads do not change population. Integer parameter modifiers
and general arithmetic String conversion remain outside this increment.

## Independent source assertions

Five permanent [source fixtures](../../sash-cpp/tests/generated/) add fifteen
executions:

| Fixture | Independent claim |
|---|---|
| `compound-values` | String/NUL append, numeric Int append and all four forwarded collection types, including absent and populated empty/zero cells |
| `compound-arithmetic` | Normalized arithmetic cell operators, quoted Map lvalues, signed division, extrema, missing cells and defined large shifts |
| `compound-order` | Once-only keys and retained addresses/old values across scalar and whole-collection RHS mutations |
| `compound-failure` | Eleven scalar/cell/body/arithmetic/setup failures, ERR-visible publication and preservation of completed RHS effects |
| `core-substring` | Omitted/empty/zero lengths, negative/clamped bounds, signed extremes, counted bytes, typed cells, captures and initializers |

The frozen pre-change consumer refuses all five final legal JSON inputs in
both translation and `--check`. The new consumer passes their fifteen C++
executions; the native comparison independently records fifteen outcomes.
Initial drafts using source `**=`, a bare arithmetic capture RHS and an
above-ASCII hex escape were invalid producer inputs. They were corrected,
not counted as accepted programs or grounds for changing source grammar.

The native scalar ordering witness is `scalar:changedx:105`; C++ correctly
retains `scalar:Ax:15`. The existing
[native word-order owner](../../notes/tasks/q-capture-hoisting-order.md)
records this case. It was measured at integration HEAD `f85f444c` with the
unchanged frozen native compiler, SHA-256
`27067a104b057371e5c0643f6b913f299968b94a1b7186ef2fb50e8d2a67743d`;
that checkout revision is not asserted as the binary's build revision.

The negative-index case is an intentional DD07 target difference, not another
ordering expectation. C++ rejects before RHS evaluation, delivers status 2
to ERR and exits with the handler's explicit 31. Native completes the RHS,
stores the negative cell, increases population and exits 0. Its write is not
silently ignored. Neither observation changes the independent C++ contract.

## Compiled regression controls

Private consumer mutations are independently rebuilt and run against the same
five fixture inputs and fifteen assertions:

| Removed property | Exact failing executions |
|---|---|
| Old value retained before RHS | `compound-order:default`, `compound-failure:negative` |
| Index evaluated once | `compound-order:default` |
| No early cell publication | `compound-failure:array`, `map`, `condition`, `divide`, `shift` |
| Correct shared division rendering | `compound-arithmetic:default`, `compound-failure:divide` |
| Empty length distinct from omitted | `core-substring:default` |

The early-publication prediction initially named only Array and Map capture
failures. The actual mutation also inserts the absent cell in the condition
wrapper and the division/shift failures. Its original five-failure report and
two-case prediction are retained; a fresh confirmation matches the corrected
five-case prediction. No product assertion was weakened.

There are eight archived fifteen-execution cohorts, including that original
prediction mismatch: 120 executions, five mutation mechanisms and positive/
restored cohorts. Every private source is restored; the same-path restored
consumer is byte-identical to its original positive. All controlled live
inputs remain unchanged. An earlier private-driver attempt put `--check`
before `--regex-validator` and received usage; it stopped before behavioral
controls and is retained as a harness invocation error, not a product failure.

## Acceptance and preservation

The fresh Linux GCC 9.4.0/C++17 campaign passes 144 fixtures, 211 generated
executions, 210 native comparisons, 270 consumer boundary cases, 106 runtime
groups and four actual regex-helper I/O cases. Counts are checked against the
actual execution/control reports and log markers, not inferred from fixture
names. Formatting, strict consumer Clippy and the locked release build pass.
No new Clang, Apple, sanitizer, coverage or ARM/QEMU run is claimed.

The ordinary `NEW=0 FLIPS=0 RETIRED=0 TOTAL=13794 SKIPS=22 mk -p 1 gate`
passes at rows 8652818-8666611, after the 396-second sweep. It retains all
13,794 preceding identities/statuses: 13,772 passing and 22 existing C skips,
native 7,026 / C 6,768, with no additions, flips, retirements, ghosts or
per-file plan mismatches. Units remain 307/27/20.

All 139 predecessor JSON inputs also translate to their exact frozen C++ and
pass silent `--check` with the current consumer/helper. The original manifest,
417 payloads, 139 executables and original runtime/helper artifacts retain
their hashes and provenance. The new corpus has 432 verified payloads and
144 verified executables. The old accepted producer identity is not relabeled
as the later frozen native compiler.

The shared-lock inode, 33 unchanged baseline inputs and four protected
checkout heads/states/indexes are preserved. Evidence, frozen products,
private mutations and raw reports remain in session files under
`cpp-compound-substring-20261209/`; the predecessor evidence remains under
`cpp-core-collections-20261209/`.

Remaining work includes arithmetic defaults/requirements/calls and conversion,
remaining typed collection construction/conversion and keys fillers,
converting attests, `-t` and self-tail calls. Neither broad language owner
closes on this bounded delivery.
