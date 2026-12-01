---
title: "Align target regex validation, proofs, results, and replacement translation"
status: open
priority: P2
kind: feature
depends:
  - cpp-first-generated-slice
gates:
  - "literal admission, r?, proofs, and consumers agree on the selected ECMAScript dialect"
  - "native replacement templates translate correctly after evaluation, including literal dollars and backslashes"
  - "match/substitution results and ordinary/scratch publication follow current-main contracts"
  - "generated execution pins both common semantics and retained target differences"
---

This owner enables regex after the first slice's explicit refusal.
[DD#16](../decisions/DD16-current-main-and-structured-json-ir.md) retains
the engine, counted-subject, and standard-iteration choices in
[DD#11](../decisions/DD11-regex-matching-and-extraction.md) and runtime
template notation in [DD#12](../decisions/DD12-regex-replacement-templates.md).
Those choices do not preserve obsolete publication or result contracts.

## Validation and proof

- [ ] Reconcile the current shared frontend with
  [native DD132](https://github.com/dan4thewin/safebash/blob/85299be94d072227b63c53cdc0bff3f57b4a3b41/notes/decisions/DD132-validated-regex-immutable-scratch.md).
  Pattern validity is target-qualified, separate from taint, and attached
  to the same immutable value on every reaching path.
- [ ] Make literal validation and quiet `r?` use the actual consumer
  dialect. Neither a Plan 9 proof nor a generic Rust regex parser certifies
  ECMAScript. Preserve the target's explicit literal-NUL pattern rule.
- [ ] Malformed candidates yield quiet false where `r?` requires it.
  Allocation/resource/invariant failures remain failures, not invalid-pattern
  or no-match results. Do not blanket-catch `std::regex_error` categories
  that represent resource failures as malformed input.
- [ ] Preserve proof through unchanged values and fresh immutable instances,
  not byte-changing composition or an expired scratch lifetime. `:!` and
  taint bypasses cannot establish validity.
- [ ] Use shared source proof/ownership analysis. The consumer may validate
  its wire data and target engine, but must not grow another independent
  source taint, binding, or all-path proof checker.

**Decision gate before implementation:** present the concrete producer/target
validation boundary and its compiler-host/deployment implications. A
producer target profile with access to the actual C++ validator and a
carefully separated target-validation phase have different packaging costs.
Choose an approach that preserves shared source proof checking and actual
ECMAScript admission; do not silently narrow the language to the intersection
of Plan 9 and ECMAScript or add a new public CLI/profile switch by accident.
The semantic policy is settled; the public interface/validator deployment
mechanism is not. This does not block the regex-free first slice.

## Results, templates, and publication

- [ ] Carry text and matched/no-match separately for substitutions. A normal
  miss retains the subject text and false; capture consumption/discard uses
  the producer's result facts, not whether the text happens to be empty.
- [ ] Translate evaluated native replacement values to DD12's C++ notation.
  Preserve literal dollar/backslash bytes, numbered/whole-match references,
  NUL and non-ASCII data. Do not let native literal text accidentally become
  C++ prefix/suffix/group syntax, or evaluate an operand twice.
- [ ] Keep source replacements, C++ literal encoding, and runtime template
  translation as distinct stages. Cover literals, computed values, cells,
  substitution sugar/chains, and aliases of the destination.
- [ ] Build capture batches privately, then use the shared ordinary-append
  or scratch-construction publication path. Normal miss does not clear an
  ordinary destination. Preserve empty groups, zero-length matches, and
  unchanged destination on failure.
- [ ] Include `rglob` pattern proof/target matching when the common directory
  selector becomes available. Do not implement another directory walker
  or reinterpret regex syntax as glob syntax.

## Evidence

Use actual source -> IR -> generated executables with independent expected
text, boolean, collection state, and errors. Include patterns that differ
between dialects, all-reaching-path proof failures, scratch revisits,
computed templates with literal dollar/backslash data, counted subjects, and
empty-match progression. Re-measure rather than repeat DD11's historical
native suffix-anchor example: native anchors/progression have since changed.

Run the target behavior on both libstdc++ and real Apple libc++, with focused
allocation/error controls. Reversions must distinguish validation from taint,
text from boolean, template translation from source escaping, and publication
from matching. Do not claim a cache or linear-time regex guarantee.
