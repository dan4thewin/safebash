title: Gate the readability of actual generated C++
status: done
outcome: pushed
priority: P1
depends:
  - cpp-generated-support-library
  - cpp-source-name-emission
  - cpp-structured-control-emission
gates:
  - "representative actual translations meet the agreed source-shaped targets"
  - "readability assertions fail on the original or independently regressed emitter"
  - "behavioral acceptance and precise remaining limits accompany readability evidence"
original-path: "notes-exp/tasks/cpp-readable-output-acceptance.md"

**Adoption context (2026-12-17).** This task keeps its recorded disposition
and owns the same component work in `notes/tasks/`. [Journal 724](../journal/724-cpp-main-adoption.md)
records main integration and successful IR10 acceptance. Measurements
below are historical, not renewed acceptance. [DD139](../decisions/DD139-capture-single-producer.md)
supersedes anonymous-capture requirements; its isolated `$(exec f)` ~~remains
pending under capture-exec-fork~~ is native since
[capture-exec-fork](capture-exec-fork.md) (journal 725). JSON11 lists it in
`isolated_captures`; the C++ consumer refuses it until
[cpp-language-completion](cpp-language-completion.md) delivers it.

# Gate the readability of actual generated C++

Acceptance owner for [readable-oracle rehabilitation](cpp-readable-oracle-output.md).
Execution coverage did not detect the emission drift. Hand-written examples
remain useful models but cannot certify what `sash-to-cpp` produces.

- [x] Establish a small representative set: scalar composition, named calls,
  checked arithmetic, branches/C-for, typed collections and capture/pipeline/
  redirect boundaries. Use safe authored programs and existing fixtures.
- [x] Review the generated C++, not hand-edited replacements. Pin meaningful
  source-shape properties in the existing harness without freezing incidental
  temporary numbering or treating a line-count threshold as readability.
- [x] Keep required sequencing visible and explain exceptional scaffolding;
  simple cases must not pay every complex case's cost.
- [x] Preserve independent execution expectations for common semantics and
  explicit target differences. Use the existing before/reversion discipline.
- [x] Reconcile the capability manifest, runtime header packaging, examples,
  coordinator and current status. Report actual platform evidence; portable
  C++17 emission alone is not a new macOS execution claim.

DG's operational example may be regenerated privately for inspection only,
without execution or modification of the original files. The ordinary output,
not a separate display mode, must satisfy both portability and oracle roles.

## Prerequisite evidence, 2026-12-12

Shared-support, source-name, expression-first and structured-control increments
now have actual generated-output assertions in the existing consumer harness.
The expression increment adds inert scalar composition, checked arithmetic,
fixed lists, qualified calls, counted NUL data and lazy operands, plus
failure/publication witnesses. Its campaign is recorded in
[journal 724.098](../journal/724.098-expression-first-emission.md).

The structured-control increment adds natural signatures and conditions,
recognizable while/until/C-for headers and direct ordinary transfers where
C++ scopes permit them. Three new output-shape assertions fail on the original
consumer; four independent compiled regressions detect lost updates, wrong
counted destinations, premature reader returns and eager conditions.
[Journal 724.099](../journal/724.099-structured-control-emission.md) records its
158-fixture Linux campaign and preservation gate.

Those bounded assertions supplied prerequisites, not the integrated review.

## Delivered, 2026-12-13

[Journal 724.101](../journal/724.101-readable-output-acceptance.md) records the
representative review and includes the complete default translation of
journal 724.100's inert report. The report is now a permanent generated fixture
with independent execution and source-shape assertions. Its 49-line output
is unchanged from journal 724.100: this increment closes integrated acceptance
rather than manufacturing another reduction in that already-readable case.

The review found a remaining simple-reader gap. Reader values now share the
existing ordered-value machinery, allowing direct `if` and streaming-loop
headers without losing discarded reads, scratch renewal or cleanup. A coupled
native/C repair supplies scalar-value reads' current-input truth and prevents
their conditions from unchecking an earlier command.

Original-consumer shape controls and five independently compiled regressions
detect the intended failures; all private mutations are restored. The fresh
Linux GCC 9.4/C++17 campaign passes 160 fixtures, 246 generated executions,
245 native comparisons, 307 boundary groups, 106 runtime groups and four
helper controls. The ordinary native gate passes 13,859 checks with 22
existing skips, six new mode IDs and no flips or retirements.

The acceptance owner and rehabilitation coordinator are complete. The
hand-written examples remain the style reference; no change to their source
contracts was required. Whole-language completion, generated signals, ERR
attempts and renewed platform campaigns remain separate. Notes consolidation
and IR10 adoption acceptance now belong to
[journal 724](../journal/724-cpp-main-adoption.md).
This is not new macOS execution evidence.
