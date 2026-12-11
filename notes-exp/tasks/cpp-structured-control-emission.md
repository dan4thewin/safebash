title: Restore natural generated functions and control flow
status: open
priority: P1
kind: work
depends:
  - cpp-expression-first-emission
gates:
  - "ordinary while and C-for source headers remain recognizable C++ headers"
  - "function signatures and local scaffolding reflect actual source needs"
  - "counted transfers, readers and result kinds retain their semantics"

# Restore natural generated functions and control flow

Part of [readable-oracle rehabilitation](cpp-readable-oracle-output.md).
The current emitter turns ordinary while/C-for loops into infinite loops
with internal tests and labels, always passes a scalar argument vector, and
declares transfer state even in bodies that cannot use it.

- [ ] Use ordinary conditions and loop headers through the expression
  renderer. Preserve C-for update-on-continue and lazy condition evaluation.
- [ ] Omit unused argument/transfer machinery when checked signatures and
  actual emitted body requirements make it unnecessary.
- [ ] Use structured break/continue for ordinary transfers, retaining explicit
  machinery for counted destinations and reader callback boundaries.
- [ ] Keep void/status/int signatures and real functions. Preserve independent
  numeric status and truth, fresh locals and terminal handler ownership.
- [ ] Pin actual generated headers/signatures and exercise transfers through
  nested loops, captures and reader close/wait/check completion.

Do not remove meaningful-zero local initialization merely because it looks
verbose. Do not copy native SSA blocks or convert the program into a hidden
runtime dispatcher. Genuine resource/control boundaries may still require
callbacks and explicit state.
