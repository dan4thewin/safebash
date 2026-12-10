---
title: "DD#7 - Nonnegative indices, population length, and snapshot key loops"
status: accepted
---

DG selected the original runtime policies on 2026-11-01. On 2026-12-01,
[DD#16](DD16-current-main-and-structured-json-ir.md) revised source map-key
loops to sorted entry snapshots while retaining the safe live-range library
APIs. Index and length rules below are unchanged. The runtime snapshot
prerequisite is pinned in [journal 029](../journal/029-collection-publication.md).
Actual source-loop generation remains with the
[generated slice](../tasks/cpp-first-generated-slice.md), not yet delivered.

## Array indices

Indexed-array indices must be nonnegative. Reject negative indices
uniformly for reads, writes, and deletion, including through collection
references. A negative index is invalid, not a missing cell: DD#6's
typed-zero read does not hide it.

There is no from-end interpretation, clamping, wrapping, or negative-key
storage. This restriction applies to integer indices, not associative-map
string keys such as `"-1"`. Invalid-index handling retains the ordinary
failure policy; this decision does not allocate a source diagnostic code.

## Length

Collection length is the number of present cells, for both arrays and
maps. It is not the highest array index plus one. Stored empty strings
and integer zeros count as present.

An array with indices `{2,5}` has length `2`. Reading a missing
nonnegative index does not change it; overwriting a present cell leaves
it unchanged, and deleting a present cell reduces it.
This retains [native DD#75's](../../notes/decisions/DD75-canonical-keyword-forms-uniform-collections.md)
element/entry count and matches `std::map::size()`.

## Source map-key loops

Snapshot the sorted key sequence once at loop entry, independently of the
source map. Inserting, deleting, reinserting, clearing, or replacing cells
cannot change that sequence. A body lookup still reads the current cell,
including the ordinary typed-zero result if its key is now absent.

This adopts current native DD75's snapshot rule but retains this target's
selected sorted order. It replaces the former source-loop use of live
traversal. The generated consumer must not pick a live iterator merely
because the runtime already supplies one.

## Retained live-range runtime API

The existing C++ library ranges follow the container's live contents in
sorted-key order. These low-level APIs do not define source key-loop
semantics and must not be used as their substitute.

Start at the smallest present key. After each visited key, advance to
the smallest currently present key strictly greater than it:

- Inserting a later key makes it eligible for this traversal.
- Inserting an earlier key, or reinserting the current key, does not
  cause a revisit.
- Deleting an unvisited key skips it; changing its value is visible when
  that key is reached.
- Deleting the current cell, clearing the collection, or mutating through
  an aliased reference must not invalidate traversal state.

For example, after visiting `2` in `{2,5}`, inserting `3` and deleting `5`
makes `3` the next key. The same rule applies to map keys and to values
traversed in their keys' order.

This requires mutation-safe traversal, not incrementing an iterator that
the body may have erased. Continually adding later keys can extend a loop
indefinitely; there is no hidden initial-size bound.

Live traversal does not turn explicit copies or snapshots into views.
Already-built command arguments remain ordinary owned arguments, prepared
before launch under the existing process contract.

## Scope

Historically, DG chose rejection over signed-key or from-end indexing,
population over extent length, and live iteration over either snapshot
alternative. That live-source-loop choice was superseded by DD16; the
index, population, and safe library-range choices remain.

The original policy step selected ordinary C++ containers, functions,
references, and a harmless C++/sash report pair. It added no runtime
implementation, source intrinsic, IR reader, emitter, or native compiler
change. See
[journal 013](../journal/013-collection-unit-policies.md).

The original runtime unit was implemented on 2026-11-02;
[journal 014](../journal/014-collection-argument-runtime.md) records its
helpers, paired example, and controls. Those are historical runtime results,
not evidence of the newly selected source-loop migration. Native behavior
is unchanged by this experiment decision.

The current-main runtime prerequisite reuses `snapshot_keys`, with a
mutation fixture distinguishing saved keys/live body lookups from live
iteration. Common complete-batch append and fresh-construction helpers
implement DD16's adopted native DD131 publication rules. They do not
implement source immutability checking or deliver a generated loop.
