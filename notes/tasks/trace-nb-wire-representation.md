title: "Represent NB trace notes in the JSON IR"
status: open
priority: P3
kind: feature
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
