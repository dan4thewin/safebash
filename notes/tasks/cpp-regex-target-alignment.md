title: "Align target regex validation, proofs, results, and replacement translation"
status: done
outcome: pushed
priority: P2
depends:
  - cpp-first-generated-slice
gates:
  - "literal admission, r?, proofs, and consumers agree on the selected ECMAScript dialect"
  - "native replacement templates translate correctly after evaluation, including literal dollars and backslashes"
  - "match/substitution results and ordinary/scratch publication follow current-main contracts"
  - "generated execution pins both common semantics and retained target differences"
original-path: "notes-exp/tasks/cpp-regex-target-alignment.md"

**Adoption context (2026-12-17).** This task keeps its recorded disposition
and owns the same component work in `notes/tasks/`. [Journal 724](../journal/724-cpp-main-adoption.md)
records main integration and successful IR10 acceptance. Measurements
below are historical, not renewed acceptance. [DD139](../decisions/DD139-capture-single-producer.md)
supersedes anonymous-capture requirements; its isolated `$(exec f)` ~~remains
pending under capture-exec-fork~~ is native since
[capture-exec-fork](capture-exec-fork.md) (journal 725). JSON11 lists it in
`isolated_captures`; the C++ consumer refuses it until
[cpp-language-completion](cpp-language-completion.md) delivers it.

This owner enables regex after the first slice's explicit refusal.
[DD#140.16](../decisions/DD140.16-current-main-and-structured-json-ir.md) retains
the engine, counted-subject, and standard-iteration choices in
[DD#140.11](../decisions/DD140.11-regex-matching-and-extraction.md) and runtime
template notation in [DD#140.12](../decisions/DD140.12-regex-replacement-templates.md).
Those choices do not preserve obsolete publication or result contracts.

## Validation and proof

- [x] Reconcile the current shared frontend with
  [native DD132](https://github.com/dan4thewin/safebash/blob/85299be94d072227b63c53cdc0bff3f57b4a3b41/notes/decisions/DD132-validated-regex-immutable-scratch.md).
  Pattern validity is target-qualified, separate from taint, and attached
  to the same immutable value on every reaching path.
- [x] Make literal validation and quiet `r?` use the actual consumer
  dialect. Neither a Plan 9 proof nor a generic Rust regex parser certifies
  ECMAScript. Preserve the target's explicit literal-NUL pattern rule.
- [x] Malformed candidates yield quiet false where `r?` requires it.
  Allocation/resource/invariant failures remain failures, not invalid-pattern
  or no-match results. Do not blanket-catch `std::regex_error` categories
  that represent resource failures as malformed input.
- [x] Preserve proof through unchanged values and fresh immutable instances,
  not byte-changing composition or an expired scratch lifetime. `:!` and
  taint bypasses cannot establish validity.
- [x] Use shared source proof/ownership analysis. The consumer may validate
  its wire data and target engine, but must not grow another independent
  source taint, binding, or all-path proof checker.

**Boundary settled, implementation authorized (2026-12-04):** DG selected
an explicit producer syntax-skip route and consumer-owned literal validation.
Keep shared language/proof checking in the frontend. Do not require a C++
validator in the native producer, restrict patterns to the dialect
intersection, or export check histories/deferred-proof obligations.

DG directed automatic literal-function-argument certification to the
[native backlog](regex-literal-argument-validation.md).
The C++ export route adopts the intended stricter rule now; ordinary native/C
enforcement remains deferred. Preserve genuine caller-side `r?` proof on
unchanged immutable values rather than requiring redundant checks in callees.

The AI chose `--skip-regex-validation`, restricted to IR export, and a small
consumer-side validator built with the selected C++ compiler. Explicit
validator executables/wrappers keep target-library selection outside the
producer. These are implementation choices, not a new proof protocol.

## Results, templates, and publication

- [x] Carry text and matched/no-match separately for substitutions. A normal
  miss retains the subject text and false; capture consumption/discard uses
  the producer's result facts, not whether the text happens to be empty.
- [x] Translate evaluated native replacement values to DD#140.12's C++ notation.
  Preserve literal dollar/backslash bytes, numbered/whole-match references,
  NUL and non-ASCII data. Do not let native literal text accidentally become
  C++ prefix/suffix/group syntax, or evaluate an operand twice.
- [x] Keep source replacements, C++ literal encoding, and runtime template
  translation as distinct stages. Cover literals, computed values, cells,
  substitution sugar/chains, and aliases of the destination.
- [x] Build capture batches privately, then use the shared ordinary-append
  or scratch-construction publication path. Normal miss does not clear an
  ordinary destination. Preserve empty groups, zero-length matches, and
  unchanged destination on failure.

The conditional `rglob` integration moved with `glob` to the
[runtime's common-selector delivery](cpp-transpiler-runtime-before-ir.md#directory-selectors---delivered).
That handoff is now implemented and recorded in
[journal 724.091](../journal/724.091-core-collections-filesystems.md), reusing the
delivered regex machinery and a shared directory walker rather than
interpreting regex as glob. Its new Linux GCC/C++17 evidence is separate from
this milestone's earlier cross-toolchain campaigns.

## Evidence

Use actual source -> IR -> generated executables with independent expected
text, boolean, collection state, and errors. Include patterns that differ
between dialects, all-reaching-path proof failures, scratch revisits,
computed templates with literal dollar/backslash data, counted subjects, and
empty-match progression. Re-measure rather than repeat DD#140.11's historical
native suffix-anchor example: native anchors/progression have since changed.

Run the target behavior on both libstdc++ and real Apple libc++, with focused
allocation/error controls. Reversions must distinguish validation from taint,
text from boolean, template translation from source escaping, and publication
from matching. Do not claim a cache or linear-time regex guarantee.

## Delivered, 2026-12-04

JSON7 removes the obsolete regex dialect/proof placeholders. The producer's
IR-only flag preserves shared checks and stops implicit literal-argument
certification on that route. `sash-regex-check`, the consumer's explicit
validator selection, quiet runtime validity and text-plus-match APIs are
implemented. So are regex tests/dispatch, values, append/scratch fills and
evaluated-template translation.

GCC and Clang pass 74 runtime groups, four actual-helper I/O controls,
93 consumer boundary groups and 22 generated executions from 19 sources;
21 common-contract executions also run natively. Actual Apple Clang/libc++
supplies its own helper for admission and executes its target-approved
corpus. GNU ASan and GCC fault acceptance pass. Ten private C++ mechanism
reversions and two compiled frontend reversions fail as intended and are
restored. The helper's unreadable-stdin bug is fixed and permanently pinned.

The ordinary native/C gate passes exactly 13,774 checks, 13,752 passing and
22 existing skips, with 20 first-ever IDs and no flips or retirements
(rows `8211798-8225571`). [Journal 724.057](../journal/724.057-target-regex-alignment.md)
records the controls, platform identities and limits. Process/reader work is
next; the ordinary-native argument-certification backlog stays open.
