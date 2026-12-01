---
title: "Complete admitted language emission and close current-main alignment"
status: open
priority: P2
kind: feature
depends:
  - cpp-transpiler-runtime-before-ir
  - cpp-regex-target-alignment
  - ir-signal-checkpoint-emission
gates:
  - "the operation inventory has no unowned or silently omitted current-main language family"
  - "ERR call attempts, remaining values/collections/control forms, and target-qualified operations execute from generated code"
  - "the advertised supported surface matches the actual consumer capability manifest"
  - "common semantics and intentional target differences have independent executable assertions"
---

This is the final consumer-coverage owner under the
[coordinator](cpp-current-main-roadmap.md), not a prerequisite for the
[first generated slice](cpp-first-generated-slice.md). It can develop
independent operation families while its completion prerequisites progress.

- [ ] Work from the operation-level baseline inventory, shared producer
  facts, and explicit capability refusals. Assign every remaining entry to
  this owner or a named regex/process/signal/runtime owner.
- [ ] Complete remaining statements, tests/dispatch, expressions, modifiers,
  declarations, string/int cells and collections, defaults/requirements/
  elision, argv/splats, typed returns/forwarding, and legal self-tail control.
  Do not reinterpret a source status as an integer or synthesize a result
  for resultless statements.
- [ ] Preserve symmetric arg/getenv text-plus-presence versus defaulted
  text-only lookup, eager defaults, present-empty, and the producer's actual
  arity/result handling. Keep `_=` value sinks distinct from `:`.
- [ ] Complete immutable scratch and ordinary accumulation for all fillers;
  array-to-map replacement, runtime keys/unset, slice, glob/rglob, path
  constructors/tests, and immutable redirect proofs. Reuse shared publication
  and directory enumeration rather than per-builtin approximations.
- [ ] Implement DD136's ERR-owned call attempts and best-effort handling
  from explicit shared facts. Ordinary call result discard still does not
  uncheck operands or bodies. Recoverable attempt boundaries, fatal faults,
  readonly incoming globals, and taint permissions remain distinct.
- [ ] Preserve source byte/string rules, including current cstring escapes,
  non-ASCII bytes, NUL guards at OS boundaries, and exact signed arithmetic.
  Syntax already decoded by the producer is not reparsed by the consumer.
- [ ] Reconcile pending-native changes when they actually land, rather than
  keeping a stale contract forever or independently implementing proposed
  policy. Update the baseline/profile/schema and evidence explicitly.
- [ ] Remove a capability refusal only with positive generated execution,
  required negative/reversion controls, and an updated operation inventory.

Reuse applicable existing spec programs through the real producer and
consumer, but retain exact per-target accounting: compile refusal, runtime
failure, unsupported feature, and intentional difference are not one skip.
Do not run the old source suite and call it a C++ pass because the runtime
examples still pass. New common-semantics tests use independent assertions;
target differences use DD16's explicit rules.

Carry generated coverage to real Linux GCC/Clang and Apple Clang/libc++,
retaining independent sanitizer/Darwin fault-harness limits. Native's
completed Linux x86_64/AArch64 host/target matrix is not evidence that this
Rust-consumer/C++ runtime toolchain has the same supported matrix.
Packaging or additional platform commitments require their own explicit
decision if they become part of the promised interface.

Completion updates the coordinator, the documented operation vocabulary,
capability manifest, examples, and current status together. Historical
hand-written pairs remain useful runtime controls, not the completion metric.
