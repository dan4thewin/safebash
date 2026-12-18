title: Restore natural generated functions and control flow
status: done
outcome: pushed
priority: P1
depends:
  - cpp-expression-first-emission
gates:
  - "ordinary while and C-for source headers remain recognizable C++ headers"
  - "function signatures and local scaffolding reflect actual source needs"
  - "counted transfers, readers and result kinds retain their semantics"
original-path: "notes-exp/tasks/cpp-structured-control-emission.md"

**Adoption context (2026-12-17).** This task keeps its recorded disposition
and owns the same component work in `notes/tasks/`. [Journal 724](../journal/724-cpp-main-adoption.md)
records main integration and successful IR10 acceptance. Measurements
below are historical, not renewed acceptance. [DD139](../decisions/DD139-capture-single-producer.md)
supersedes anonymous-capture requirements; its isolated `$(exec f)` ~~remains
pending under capture-exec-fork~~ is native since
[capture-exec-fork](capture-exec-fork.md) (journal 725). JSON11 lists it in
`isolated_captures`; the C++ consumer refuses it until
[cpp-language-completion](cpp-language-completion.md) delivers it.

# Restore natural generated functions and control flow

Part of [readable-oracle rehabilitation](cpp-readable-oracle-output.md).
At this owner's baseline, ordinary while/C-for loops became infinite loops
with internal tests and labels, every function took a scalar argument vector,
and bodies declared transfer state even when they could not use it.

- [x] Use ordinary conditions and loop headers through the expression
  renderer. Preserve C-for update-on-continue and lazy condition evaluation.
- [x] Omit unused argument/transfer machinery when checked signatures and
  actual emitted body requirements make it unnecessary.
- [x] Use structured break/continue for ordinary transfers, retaining explicit
  machinery for counted destinations and reader callback boundaries.
- [x] Keep void/status/int signatures and real functions. Preserve independent
  numeric status and truth, fresh locals and terminal handler ownership.
- [x] Pin actual generated headers/signatures and exercise transfers through
  nested loops, captures and reader close/wait/check completion.

Do not remove meaningful-zero local initialization merely because it looks
verbose. Do not copy native SSA blocks or convert the program into a hidden
runtime dispatcher. Genuine resource/control boundaries may still require
callbacks and explicit state.

## Delivery, 2026-12-12

Ordinary conditions and while/until/C-for headers now render directly when
the checked control structure permits it. Scalar argument parameters follow
the checked signature; transfer state is declared only where an emitted body
needs it. Direct break/continue requires a matching actual C++ scope. Counted
destinations and transfers across reader callbacks retain explicit routing,
with cleanup and producer checks before resumption.

Three inert fixtures and the existing reader-transfer cases pin the generated
shape, lazy/effectful headers, full status versus truth, fresh locals and
counted/callback transfers.
All three new shape assertions fail on the frozen original consumer.
Four independently compiled regressions each fail their predicted execution:
lost C-for update, wrong counted destination, premature reader return and
eager condition evaluation. Private mutations are restored.

Fresh Linux acceptance passes 158 fixtures, 244 generated executions,
243 native comparisons, 303 consumer-boundary groups, 106 runtime groups and
four regex-helper cases. The native preservation gate passes 13,853 checks
with 22 existing skips and no additions, flips or retirements.
[Journal 724.099](../journal/724.099-structured-control-emission.md) records the
implementation and evidence. This closes only structured-control emission;
[integrated readability acceptance](cpp-readable-output-acceptance.md)
remains open.
