# Complete batches and fresh collection instances

**2026-12-01.** DG's accepted DD16 aligns the experiment with current-main
publication and lifetime contracts, including native DD131. The AI
implemented this bounded runtime prerequisite after fatal-fork commit
`342f9c0e`. Native main and the original experiment checkout remain separate.

## Two publication operations

`append_batch` takes an owned, completed array. It retains the destination's
sparse cells and appends batch values after the greatest existing index.
Empty batches leave it alone. Negative indices and the entire new index
range are checked before any destination mutation.

The implementation choice is C++17 node transfer between the existing
default-allocator integer-keyed maps. After preflight, changing a node's
integer key and inserting it at a provably new key needs no allocation or
value copy. The final insertion does not increment beyond `INT64_MAX`.
An lvalue batch is copied before entry; a private batch can be moved.

`construct_fresh` clears the expired collection before invoking its builder.
The builder returns a complete owned array/map of the same type, then swap
publishes it without allocation. A failed builder leaves the fresh instance
empty; it cannot expose the previous iteration or a partial new batch.
All fallible initializer evaluation belongs inside that callback, not in
allocating captures evaluated before helper entry.

These helpers preserve destination identity, not source legality. The
producer must still enforce scratch introduction, initializer self-read
restrictions, immutability, and non-overlapping collection identities through
slots and forwarding. Ordinary whole-collection assignment stays replacement;
map conversion does not become an append. No runtime variable table,
immutability flag, generic transaction, or new failure classification was added.

## Snapshots already existed

`snapshot_keys` already returned an independent sorted string array. The new
fixture traverses that saved sequence while deleting/reinserting the current
and pending keys, inserting new keys, updating values, clearing, and replacing
the map. Every original key is visited once, and each body lookup reads its
current value, including typed zero for a now-missing cell.

The retained live-range fixtures still exercise their different library
contract. A private variant selecting `keys(live)` instead of the saved
array fails the new assertion. This is a strategy-selection control, not a
claim that the pre-existing snapshot helper was broken or that a source
consumer now exists.

## Evidence and limits

The new publication group covers sparse append through a typed forwarded
reference, source independence, empty and interior-NUL cells, integer cells,
empty batches, whole-range overflow, the last representable index, negative
batch indices, repeated scratch construction, and failed fresh construction.
An already-built batch publishes while the allocator rejects every new
allocation.

Two real allocation-failure cases construct a partial private batch before
OOM. The ordinary runtime driver enters ERR once with status 2; ERR observes
the unchanged ordinary destination or an empty fresh destination, with no
continuation and one rejected allocation. Diagnostic bytes are asserted too.

Four independently compiled private header reversions fail:

| Reversion | Required failure |
|---|---|
| Replace instead of append | Existing sparse cells and append positions are wrong |
| Check the whole range after the first insertion | Overflow has already published a cell |
| Do not clear before fresh construction | A failed builder resurrects the old instance |
| Copy entries during commit | Allocation-forbidden publication throws |

The late-bounds control still checks before incrementing, so it does not
manufacture signed-overflow undefined behavior. Together with the live-loop
variant, all five fail exactly as predicted. Production source/archive/test
identities remain unchanged throughout the controls.

The publication helpers are new header-only APIs. Final tests cannot compile
against the frozen original header because those two names do not exist.
That is recorded as API-absence evidence, not a behavioral red run. Linking
the new templates to the old archive would not revert them.

GCC and Clang pass 74 ordinary runtime groups and all fifteen handwritten
goldens. Supported GNU ASan passes the same set. Focused all-category GNU
UBSan passes `--collections`; no sanitizer category was disabled.
The existing formatting gate passes. The first private positive-result
assertion watched stdout, while this harness reports on stderr; correcting
the evidence check required no product change.

Evidence lives in the session's `cpp-baseline-20261201` directory:
`collections-before`, `collections-controls/results.json`, and the ordinary
compiler/sanitizer logs. No fresh native sweep, coverage campaign, Apple
execution, or fault-injection sweep is claimed. Native source, products,
locks, and the accepted history boundary 7841683 are preserved.

## Remaining work

The bounded runtime owner remains open for its other value/storage/capture/
driver obligations. Shared source/fact retention is the other ready
prerequisite and is next. JSON production, independent Rust consumption, and
actual generated acceptance remain unfinished. The new helpers do not close
any of those owners or authorize adoption onto native main.
