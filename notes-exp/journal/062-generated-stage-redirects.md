title: Generated stage redirects and retained native placement
date: 2026-12-05

# Generated stage redirects and retained native placement

This increment of the [process/reader owner](../tasks/cpp-process-reader-emission.md)
adds attached redirects to generated pipeline stages, including stages inside
direct scalar pipeline captures. It follows actual current native timing.
The [universal arguments-first policy](../../notes/tasks/q-stage-capture-redirect-order.md)
is still pending in native; DG's instruction to anticipate the separately
backlogged regex-argument change does not authorize applying that policy here.

## Retain the decision at its producer

Native stage preparation now retains `StageRedirects`: the source node,
`BeforeArguments` or `AfterArguments`, and one parent-snapshot flag per
redirect. The existing spill helper returns its actual selection beside the
rewritten redirects. Other callers keep their previous behavior.

The canonical executing-target classifier remains authoritative. Legacy
targets apply in the stage child after pipeline plumbing but before argument
evaluation. Executing targets instead follow retained child arguments.
Parent snapshots are selective: parameter/subscript forms, selected nested
words, slotless `$`/`!`, and the existing redirect proof can request them.
It is not correct to say every simple scalar target spills. An executing
plan has no parent snapshots.

The retained map is keyed by source node. Repeated/template lowerings must
agree rather than silently overwrite a different plan. Standalone redirects
have no stage row. The real preparation assertion checks five plans, their
readable/bound source correspondence, timing, selective snapshots, repeated
function deduplication and absence of standalone entries.

[JSON8](../../docs/IR.md) exports these rows as
`facts.native_lowering.stage_redirects`. Producer and consumer recognize
version 8 explicitly. The consumer checks source/shape/count correspondence
and requires a plan for an admitted redirected stage. It does not duplicate
the frontend classifier or add a certificate of compiler checks.

The emitter creates parent snapshots before callbacks. In the child it uses
the retained timing, separating function argument preparation from invocation.
After the parent snapshots, child-side target evaluation and application are
sequential: apply one redirect before evaluating the next target. An earlier
failed open prevents later child target evaluation and command/body execution;
it does not roll back earlier opens or completed arguments.

## Quiet typed failures, not swallowed evaluation

`StageContext::redirect` bridges one redirect into the existing child-error
transport. Only redirect validation/application is inside its `SetupError`
catch. It publishes the `Redirect` operation and errno, then exits through
the private transport sentinel. The parent reconstructs a typed setup error
with public status 2; sentinel 127 is not that public result.

Handled/discarded/negated redirect failures stay quiet and participate in
stage outcomes under [DD#3](../decisions/DD03-external-pipeline-outcomes.md).
Target expressions, arguments and function bodies remain outside this catch.
Their checks still stop the child, and marks do not skip evaluation.
Failed exec retains its distinct public 127 and errno diagnostic.
Parent setup/cleanup precedence, fatal forks and close-before-wait stay intact.

The target fixtures also require literal String scalar/cell `:-` in word
contexts. The consumer now retains the subject once and selects a literal
fallback by counted emptiness. An omitted operand is a valid empty fallback;
a string containing NUL is not empty. Integer/managed-argument modifiers,
other modifiers, operand captures and arithmetic String conversion still
refuse explicitly. This is bounded expression support, not general modifier
completion.

## Source coverage and compiled controls

Nine new fixtures cover builtin/external/function redirects, both timings,
parent snapshots, sequential target/open handling, discarded and negated
failures, pipeline captures and function argument preparation.
Assertions check exact stdout/stderr/status and created or absent files.
The parent-target fixture also distinguishes empty and NUL values, absent
cells and literal defaults.

Eight independent compiled controls fail:

| Mutation | Observed failure |
|---|---|
| Move early redirects after arguments | Required `early.err` is absent |
| Move late redirects before arguments | Forbidden `late.err` exists |
| Evaluate all late targets before applying redirects | Unexpected division-by-zero diagnostic |
| Use C-string emptiness for a counted subject | Present NUL selects the wrong fallback |
| Omit typed redirect publication and privately exit 2 | Runtime redirect-group assertion fails |
| Print a redirect diagnostic after publication | Runtime redirect-group assertion fails |
| Omit native stage-plan retention | Preparation assertion sees zero plans instead of five |
| Erase native parent-snapshot flags | Preparation assertion sees false instead of true |

Both runtime mutants fail the outer assertion that handled stage redirects
do not report an uncaught diagnostic; their logs do not independently print
the inner typed-field assertion. Consumer controls compile isolated copies;
native mutations are restored exactly. The accepted restored native invocation
runs one real test and passes. An earlier exact-name filter that ran zero
tests is not evidence.

The first private runtime driver incorrectly required all stderr to be empty.
The existing generated-stage group deliberately emits failed-exec and NUL
diagnostic controls. Correcting that private expectation needed no runtime
change; the final control runs use the actual group assertions.

## Acceptance and native preservation

The final corpus has 40 source fixtures, 43 generated C++ executions and
42 native common-contract executions. The target-specific regex fixture
retains its independent C++ expectation. GCC, Clang and actual arm64 Apple
Clang each admit literals with their own built regex helper and pass the
130-group consumer boundary harness. GNU ASan replays the GCC corpus.

GCC, Clang and Apple pass 81 runtime groups, fifteen handwritten goldens and
four actual-helper I/O controls. GNU ASan passes the runtime and generated
targets. The ordinary Linux GCC fault target passes. Native/consumer Rust
formatting, strict Clippy, C++ formatting, totality and all ten touched native
function complexity checks pass without bypass.

Apple uses macOS 26.5.2 arm64 and Apple Clang 21.0.0. The actual Apple-built
helper admits a separate corpus over the private SSH bridge; its matching
runtime then executes all 43 cases on that host. The remote audit matches
129 frozen source files and 787 corpus files to the local archives, plus
runtime/helper products and all 40 generated executable identities.
No new Apple showcase, fresh coverage or ARM/QEMU campaign is claimed.

The first ordinary native gate, rows `8280668-8294441`, correctly fails:
31 JSON assertions still require version 7 in the shared spec helper.
The xtraces identify `spec/ir-json.py:26`, not a generated-program failure.
Updating that one version assertion retains all existing structural checks.
The corrected gate passes with
`NEW=0 FLIPS=31 RETIRED=0 TOTAL=13774 SKIPS=22`, rows `8294442-8308215`.
Those 31 flips recover the just-recorded schema-check failures, not language
changes. Independent comparison against the last accepted block
`8266894-8280667` finds exactly the same 13,774 identities and statuses:
13,752 passing and 22 existing C skips. Units are 294/27/20, the sweep takes
379 seconds, and the complete command takes 384.67 seconds. Static checks,
comparison controls, plans and registry accounting pass; historical liveness
returns to 246.

The independent native
[quoted integer-cell redirect refusal](../../notes/tasks/bug-quoted-int-cell-redirect-target.md)
is recorded with the actual larger fixture and its SB4030 evidence.
No reduced reproducer, C-backend result or repair is claimed. It remains a
native bug owner, not a permitted C++ target difference.

Evidence and frozen products remain in the session's
`files/cpp-stage-redirects-20261204/` cohort. All 197 accepted source/product
identities still match; the later documentation reconciliation is outside
that freeze. Of the 129 frozen C++ files, only the three contributor/runtime/
consumer documents differ locally after reconciliation; production and harness
bytes remain the accepted ones. Both original checkout heads, index trees,
configurations and protected products, detached reference heads and protected
native history are unchanged. Record validation caught and repaired a malformed inventory
citation-array edit. A private Apple-audit path also needed its duplicate
`build/` component removed; neither changed the accepted platform products.
The inventory's positive and three omission controls pass. Final record checks
resolve 398 local document links, four heading fragments and 254 Rust symbol
citations (200 unique) across 13 changed Markdown documents, with 12 acyclic
roadmap owners.

Parent-reader emission and transfers are next. Jobs/source latches, general
and real buffer-backed captures remain open, along with the independent
selector, signal and ERR-attempt owners. This closes only attached-stage
redirect emission, not the broader process/reader task or whole-language work.
