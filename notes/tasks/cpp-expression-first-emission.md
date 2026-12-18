title: Emit C++ expressions before sequencing scaffolding
status: done
outcome: pushed
priority: P1
depends:
  - cpp-first-generated-slice
gates:
  - "simple literals, reads, concatenations and argument lists remain expressions"
  - "necessary snapshots preserve source order and single evaluation"
  - "lazy and failing operands preserve the existing result/publication boundaries"
original-path: "notes-exp/tasks/cpp-expression-first-emission.md"

**Adoption context (2026-12-17).** This task keeps its recorded disposition
and owns the same component work in `notes/tasks/`. [Journal 724](../journal/724-cpp-main-adoption.md)
records main integration and successful IR10 acceptance. Measurements
below are historical, not renewed acceptance. [DD139](../decisions/DD139-capture-single-producer.md)
supersedes anonymous-capture requirements; its isolated `$(exec f)` ~~remains
pending under capture-exec-fork~~ is native since
[capture-exec-fork](capture-exec-fork.md) (journal 725). JSON11 lists it in
`isolated_captures`; the C++ consumer refuses it until
[cpp-language-completion](cpp-language-completion.md) delivers it.

# Emit C++ expressions before sequencing scaffolding

Part of [readable-oracle rehabilitation](cpp-readable-oracle-output.md).
The original `emit/expressions.rs::word` materialized even a literal or
ordinary read; concatenation and `emit/collections.rs::append_word` multiplied
that machinery.
For example, the natural target is:

```cpp
log = "/home/" + user + "/.log/" + host + "-tnl";
```

- [x] Establish desired generated forms for simple and effectful expressions.
  Render pure value composition directly instead of starting from a temporary
  for every leaf.
- [x] Render fixed argument lists directly where C++ preserves required
  evaluation and ownership. Retain the distinct splat/elision/glob behavior.
- [x] Sequence genuinely observable effects/failures and retain earlier
  reads across later mutations; C++17 does not give ordinary function
  arguments the source language's left-to-right order.
- [x] Preserve checked integer helpers, counted literals/NULs, lazy
  alternatives, captures, cell addresses/old values and complete publication.
- [x] Reuse existing behavioral cases and add focused output-shape assertions
  that reject the old unconditional materialization.

Do not hide a second lowered program in a helper or trade visible temporaries
for an interpreter. Internal expression-rendering representation is an
implementation choice, not a new wire format or type/effect inference pass.

## Completed 2026-12-11

The emitter-local `Value` distinguishes retained values, delayed reads and
ordered evaluations. Ordinary composition stays direct; snapshots and
sequenced expressions preserve earlier reads, checked failures and lazy
branches. Braced fixed lists retain source-order evaluation. Reached discarded
arithmetic still executes, and stores publish only completed values.

The authored `readable-expressions` and `expression-failures` fixtures join
existing operand, lookup, capture, collection and redirect controls. Actual
output assertions reject the original materializing emitter without pinning
temporary numbers. [Journal 724.098](../journal/724.098-expression-first-emission.md)
records the controls and accepted Linux campaign: 155 fixtures, 241 generated
executions, 240 native comparisons and 295 consumer-boundary groups.
Structured control flow and integrated readability acceptance remain open.
