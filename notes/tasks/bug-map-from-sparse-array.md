title: "Pairwise map conversion reads dense indices from a sparse Array"
status: open
priority: P2
kind: bug
component: [sash-rt]
rc: want
depends: []
gates:
  - "Convert present sparse String Array elements pairwise in the native Array traversal order"
  - "Preserve all odd-tail dispositions, empty input, source contents and completed-only publication"
  - "Real CLI native/C specs fail on the original runtime and an independently rebuilt reversion"

# Pairwise map conversion reads dense indices from a sparse Array

Observed while implementing C++ collection emission on
`cpp-current-main-integration` at `c7073b57` (2026-12-10), with the rebuilt
native compiler and runtime, without taint bypass:

```sh
array sparse=()
sparse[1]=key
sparse[4]=value
sparse[9]=tail
map result=@sparse:-end
echo "$(len sparse):$(len result):${result[key]}:${result[end]}"
```

Native prints `3:2::`, not `3:2:value:tail`. DD99's pairwise conversion
operates on the source elements; missing numeric indices are not elements.
This is not the intentional native/C++ traversal-order difference.

`sash-rt/src/lib.rs::sash_map_from_array` uses `sash_table_len(src)` as its
bound but reads `table_index_get(src, i)` for `i=0,1,...`. That accessor
looks up the numeric key, not the ordinal present element. The trailing
element uses the same lookup. Both backends call this runtime helper;
native execution is measured here, C execution is not yet measured.

Repair through the runtime's existing ordinal traversal, retaining native
ordering rather than adopting C++ sorting. Include holes before and between
pairs, a deleted cell, odd tail under each disposition, dense preservation,
empty input and publication/ERR-visible state.

The generated C++ fixture `sash-cpp/tests/generated/collection-pairs.sb`
asserts the correct result independently. Its separately named native
expectation records this defect until repair; it is not acceptance of a
different language contract. Probe output and matching product identities
are in the session's `cpp-map-keys-20261210/probes/` evidence. The exact
standalone source above was also compiled and executed separately: stdout
`3:2::` plus newline, status 0 and no runtime diagnostic. Its source, compile
output and execution bytes are retained as `sparse-repro.*` at the root of
that session evidence directory. No standalone C execution or repair is claimed.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: native and C both print `3:2::`; the dense control
prints `3:2:value:tail`. The defect is in the shared runtime helper:
sash_map_from_array (sash-rt/src/lib.rs:4091) iterates up to sash_table_len
and reads table_index_get(src,i) and (src,i+1) (lines 4098-4103), i.e. dense
positions 0..len-1, missing the sparse array's real indices. In the status.md
chain.
