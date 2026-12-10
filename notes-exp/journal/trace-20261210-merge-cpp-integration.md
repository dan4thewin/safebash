# Merging the C++ integration branch into the trace branch

DG asked what merging would take. The trace branch forked from
`cpp-current-main-integration` at `1650b7cd`; main had not moved, so 82 of
its 95 commits ahead of main were the C++ track's. DG chose to merge the
parent's branch into this one here, taking its later changes into account,
while the parent session was idle. Its branch was clean at `0fdb3465`.

## Resolution

One textual conflict, `sash/src/lib.rs`, where both tracks reworked
preparation. The C++ side moved parse, resolution and frontend facts into
`prepare_source`/`CheckedSource`, which now carries the source names,
resolved commands, globals and descriptors.

- NB notes are now admitted or stripped inside `parse_and_resolve`, after
  structural checks and before command resolution, so a command named only
  in a note is never resolved, recorded as a dependency or exported. Before
  the merge they were stripped after resolution; resolution never mattered
  to `trace_notes`. `prepare_source` takes `(Notes, bool)`.
- The auto-merge joined my `ir_to_ssa_named` body to the C++ side's new
  parameters. There is one entry again: `ir_to_ssa_typed` with `names`.
- The embedded manifest of a `--trace` binary comes from the note-carrying
  preparation's resolved commands, as the manifest now derives from them.
- The C++ inventory census gained a `trace-notes` row: NB is refused for
  `--emit-ir` (SB5110; `--trace` is native-only), so the consumer never
  sees it. Verified both claims on the merged compiler.

`88f440fa` replaced the synthesized `true` of `CMD &` with an in-process
`:`, settling one of this task's IR findings; the printer now recognizes
that shape (generated origin, so an authored `:` is never swallowed). The
re-harvest also showed that an explicitly empty `:?` message must print as
`''`: it now selects the same default as an omitted one, but the trees
differ.

## Evidence

- `NEW=8 mk -p 1 gate`: 13,841 checks, the 8 first-ever ids being the C++
  side's four dual-mode specs; no flips or retirements.
- `sash-cpp`: `check-inventory.py --self-test` and `mk -p 1 slice-test` in a
  private build/corpus (210 native shared-contract, 270 consumer-boundary,
  211 generated cases), all passing.
- Augmentor, fresh corpus from the merged compiler: 3,650 round trip, 3,646
  compile with `--trace` (the four documented exceptions), 3,571 identical;
  every reversion control red.

For the transpiler track: native and C now generate DD77's default `:?`
messages (`s: required value is empty` and the arithmetic reasons). A C++
consumer covering a message-less `:?` should match them; no current generated
case exercises one. `notes/status.md` still links the deleted
`ir-driven-runtime-tracing` task; that file is the parent's to update.
