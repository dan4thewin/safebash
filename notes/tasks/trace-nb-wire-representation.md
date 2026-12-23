title: "Represent NB trace notes in the JSON IR"
status: open
priority: P3
kind: compiler
component: [sash, sash-trace, sash-cpp]
depends:
  - DD138-trace-runtime-and-nb
gates:
  - "exported IR can carry NB without consumers misreading it (this also said \"and embedded\"; binaries embed no IR since 2026-12-23, DD109)"
  - "the transpiler track agrees the wire change before it lands"

# NB on the wire

Trial [DD#138](../decisions/DD138-trace-runtime-and-nb.md) keeps `NB` out of
exported IR~~ and embeds a `--trace` binary's IR with its notes removed~~.
DG chose that interim on 2026-12-09 and backlogged the alternative: an `nb`
builtin tag in the wire vocabulary, documented in `docs/IR.md`, with an IR
version bump so strict consumers refuse rather than misread it.

This is a shared frontend/wire change. Coordinate with the C++ transpiler
track before editing the producer; the consumer would refuse NB until it has
its own trace support. ~~Removing the interim also removes the second,
note-free preparation in `compile_native` and its dead-variable exception.~~
That preparation left with the embedded IR on 2026-12-23 (below).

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

## The embedded IR leaves, 2026-12-23

On DG's directive, binaries no longer embed the IR
([DD#109](../decisions/DD109-artifacts-on-every-compile.md),
[journal 731](../journal/731-the-ir-leaves-the-binary.md)). The note-free
preparation went with it, fixing
[a bug](bug-note-free-preparation-rejects-valid-trace-programs.md) that
this task was the AI's recommended fix for. The gate's embedded half is
moot, and `--emit-ir` remains the only IR output; it still refuses NB
(SB5110).

What is left to motivate the wire form: `--emit-ir` on a traced program, and
recreating a traced binary's IR from its extracted source, which DD#109 lists
as a limit of the recipe.

FLAG for DG (answered below): is the wire form still wanted? As the AI
reads this task, much of its motivation went with the embedded IR: the wire
form would have let that IR describe the program as written and retired the
second preparation.

DG asked the same day whether a hand-written NB line is lost, now that
binaries carry no IR, when its program goes through `sash-trace-augment` or
the transpiler. Probed with `x=3; NB x is $x; echo "$x"`: the line is refused,
not lost. Both consumers read only `--emit-ir` output, and `--emit-ir`
refuses the program (SB5110) and `--trace` with it. A `--trace` build records
`NB x is 3`, and `--extract` returns the source with the line, which
`--emit-ir` refuses again. The embedded IR never carried notes either, since
it came from the note-free preparation. The wire form is the only route by
which the line would reach augment; the transpiler would still refuse it
until it has trace support of its own. That sharpens the FLAG: should
hand-written notes survive those consumers?

## DG's ruling (2026-12-23)

> a hand-written NB line should survive

The wire form is wanted: a note is to reach `sash-trace-augment` and the
transpiler through `--emit-ir`, not be refused there. DD#138 records the
ruling, and its rule 8 is interim until this lands
([journal 733](../journal/733-the-stale-copy-was-mine.md)).
