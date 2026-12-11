title: Emit C++ expressions before sequencing scaffolding
status: open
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
`emit/expressions.rs::word` materializes even a literal or ordinary read;
concatenation and `emit/collections.rs::append_word` multiply that machinery.
For example, the natural target is:

```cpp
log = "/home/" + user + "/.log/" + host + "-tnl";
```

- [ ] Establish desired generated forms for simple and effectful expressions.
  Render pure value composition directly instead of starting from a temporary
  for every leaf.
- [ ] Render fixed argument lists directly where C++ preserves required
  evaluation and ownership. Retain the distinct splat/elision/glob behavior.
- [ ] Sequence genuinely observable effects/failures and retain earlier
  reads across later mutations; C++17 does not give ordinary function
  arguments the source language's left-to-right order.
- [ ] Preserve checked integer helpers, counted literals/NULs, lazy
  alternatives, captures, cell addresses/old values and complete publication.
- [ ] Reuse existing behavioral cases and add focused output-shape assertions
  that reject the old unconditional materialization.

Do not hide a second lowered program in a helper or trade visible temporaries
for an interpreter. Internal expression-rendering representation is an
implementation choice, not a new wire format or type/effect inference pass.
