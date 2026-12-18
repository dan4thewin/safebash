title: "Represent NB trace notes in the JSON IR"
status: open
priority: P3
kind: compiler
component: [sash, sash-trace, sash-cpp]
depends:
  - DD138-trace-runtime-and-nb
gates:
  - "exported and embedded IR can carry NB without consumers misreading it"
  - "the transpiler track agrees the wire change before it lands"

# NB on the wire

Trial [DD#138](../decisions/DD138-trace-runtime-and-nb.md) keeps `NB` out of
exported IR and embeds a `--trace` binary's IR with its notes removed. DG
chose that interim on 2026-12-09 and backlogged the alternative: an `nb`
builtin tag in the wire vocabulary, documented in `docs/IR.md`, with an IR
version bump so strict consumers refuse rather than misread it.

This is a shared frontend/wire change. Coordinate with the C++ transpiler
track before editing the producer; the consumer would refuse NB until it has
its own trace support. Removing the interim also removes the second,
note-free preparation in `compile_native` and its dead-variable exception.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: DD138 clause 8's interim stands. NB is absent from
exported and embedded IR, both emit_ir and emit_c ICE on NB, and docs/IR.md is
still version 9. DG backlogged the wire form on 2026-12-09.

`depends: DD138-trace-runtime-and-nb` names a decision file, not a task.
Main's sash-trace is a strict `--emit-ir` consumer (sash-trace/src/wire.rs:11
IR_VERSION=9, rejecting other versions at :75), so a version bump must update
it in the same change, not only the C++ track.

## IR version 10, 2026-12-13

DD139 moved main's IR to version 10 (a capture's `producer` replaces its
`body`). sash-trace's `IR_VERSION` and printer moved in the same change, as
the note above requires. The NB wire form itself remains backlogged.

## IR version 11 (journal 725)

[capture-exec-fork](capture-exec-fork.md) moved main's IR to version 11,
which lists each `$(exec f)` in a new `isolated_captures` fact. sash-trace's
`IR_VERSION` moved in the same change; its printer already renders the
capture as authored. The NB wire form itself remains backlogged.
