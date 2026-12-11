title: Emit C++ expressions before sequencing scaffolding
status: done
priority: P1
kind: work
depends:
  - cpp-first-generated-slice
gates:
  - "simple literals, reads, concatenations and argument lists remain expressions"
  - "necessary snapshots preserve source order and single evaluation"
  - "lazy and failing operands preserve the existing result/publication boundaries"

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
temporary numbers. [Journal 098](../journal/098-expression-first-emission.md)
records the controls and accepted Linux campaign: 155 fixtures, 241 generated
executions, 240 native comparisons and 295 consumer-boundary groups.
Structured control flow and integrated readability acceptance remain open.
