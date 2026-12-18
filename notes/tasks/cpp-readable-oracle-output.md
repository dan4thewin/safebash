title: Rehabilitate generated C++ as a readable oracle
status: done
outcome: pushed
priority: P1
depends:
  - cpp-readable-output-acceptance
gates:
  - "default generated C++ is a portable implementation and a human-comprehensible oracle"
  - "actual generated programs meet the source-shaped examples, not just behavioral expectations"
  - "existing checked-language, ordering, ownership and failure contracts are preserved"
original-path: "notes-exp/tasks/cpp-readable-oracle-output.md"

**Adoption context (2026-12-17).** This task keeps its recorded disposition
and owns the same component work in `notes/tasks/`. [Journal 724](../journal/724-cpp-main-adoption.md)
records main integration and successful IR10 acceptance. Measurements
below are historical, not renewed acceptance. [DD139](../decisions/DD139-capture-single-producer.md)
supersedes anonymous-capture requirements; its isolated `$(exec f)` ~~remains
pending under capture-exec-fork~~ is native since
[capture-exec-fork](capture-exec-fork.md) (journal 725). JSON11 lists it in
`isolated_captures`; the C++ consumer refuses it until
[cpp-language-completion](cpp-language-completion.md) delivers it.

# Rehabilitate generated C++ as a readable oracle

DG directed this correction on 2026-12-11 after inspecting an actual
22-line program translated into 358 C++ lines: a 190-line generic support
preamble, 70 numbered temporaries, identity-prefixed names and twelve lines
for one simple path concatenation. This is an emission-strategy problem,
not merely formatting or a request for an optional pretty-output mode.

[DD#140.16](../decisions/DD140.16-current-main-and-structured-json-ir.md) already
requires recognizable source-shaped C++. The hand-written
[`sash-cpp/examples`](../../sash-cpp/examples/) establish the style; their
historical source contracts do not override current checked semantics.
The generated program must expose its algorithm, while reusable runtime
operations own process, I/O, failure and resource mechanics.

## Work owners

| Owner | Outcome |
|---|---|
| [Shared generated support](cpp-generated-support-library.md) | **Done:** include reusable source adapters rather than printing their implementation |
| [Source names](cpp-source-name-emission.md) | **Done:** recognizable names with necessary collision/keyword disambiguation |
| [Expression-first emission](cpp-expression-first-emission.md) | **Done:** ordinary expressions and fixed argument lists; selective sequencing |
| [Structured programs](cpp-structured-control-emission.md) | **Done:** natural function signatures, conditions and loop headers; scoped transfer machinery |
| [Readable-output acceptance](cpp-readable-output-acceptance.md) | **Done:** actual generated examples, structural regressions and behavioral preservation |

Support packaging, names and expression rendering are independent work;
structured headers consume the expression renderer. Acceptance integrates
them. Delivery may be serial without inventing prerequisite edges.
The correction is complete; the
[language-completion owner](cpp-language-completion.md) remains open.

## Acceptance, 2026-12-13

[Journal 724.101](../journal/724.101-readable-output-acceptance.md) completes the
integrated review against the hand-written models. The inert report is now
in the generated corpus, with assertions on its natural function, path
expression, C-for, selection, checked accumulation and fixed output arguments.
Its complete 49-line translation remains identical to journal 724.100's output.
Simple readers now also render directly in conditions and streaming headers;
scratch renewal, discarded reads and necessary cleanup retain their semantics.

Fresh Linux GCC/C++17 acceptance covers 160 fixtures and 246 generated
executions. Original and independently regressed consumers prove the shape
and behavioral assertions can fail. The coupled native/C scalar-reader fix
passes the ordinary preservation gate. No whole-language completion, new
platform campaign or optional pretty-output mode is claimed.

## Boundaries

Keep the shared serialized-IR seam and upstream validation (JSON9 for this
milestone, JSON10 for the pending adoption). Reuse checked source
identities/types/signatures; do not replay native SSA or introduce another
source-validity checker. Preserve source-order evaluation, retained earlier
values, lazy operands, child-local stage arguments, arguments-first redirects,
checked arithmetic, counted bytes, full status versus truth, fresh private
lifetimes and completed-result publication.

DG's operational example is inspection-only, not an executable fixture or
material to copy into the tracked corpus. Use inert representative programs
for executable acceptance. This milestone ran on `cpp-current-main-integration`
without touching independently active main and trace checkouts.
Generated signals, immediate failure-unit timing and ERR attempts remain
separate. Whole-branch adoption and notes consolidation now belong to
[journal 724](../journal/724-cpp-main-adoption.md).
