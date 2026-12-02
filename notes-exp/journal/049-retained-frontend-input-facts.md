# Retained frontend acquisition and output-owner facts

**2026-12-02.** Continuing DG's authorized current-main transpiler roadmap,
the AI retained the frontend analysis after `c48b5b5e`, on the isolated
`cpp-current-main-integration` branch. No language rule, capture route or
artifact schema changes.

## Keep the producer's answer

`CheckedSource` now owns the actual `TaintAnalysis` returned by semantic
checking. Signal planning and terminal checking consume that retained
analysis in the same order as before. `TaintAnalysis` owns the existing
`OutputTaint` classifier and completed `FnSummary` map rather than dropping
them when validation returns. This avoids an export-only reconstruction of
the function summaries.

Existing capture and file-read classification queries record `Acquisition`
facts with their actual `NodeSource`. The result used by taint checking is
the recorded classification's answer:

- Direct values say whether they introduce new source taint. Defaulted
  argument/environment lookups still do; ordinary value intrinsics and
  integer returns do not. This says nothing about operand cleanliness.
- Output bodies retain buffer eligibility, not an allocated storage route.
  An optimized single echo is buffer-eligible but has no storage capture.
- File reads retain their own category, including reads of empty files.
  Conservative unresolved classification is not a clean-value answer.

The recording is observational, not a second inference or memoization layer.
These classifications depend on source and the classifier's fixed function
tables, not the incoming taint state of a loop/summary probe. Repeated queries
record the same source decision. Unidentified nodes get no invented IDs;
unqueried sites have no record, which means unavailable, not clean.

Completed function stdout summaries retain three independent facts:
unowned output paths, the innermost shared owners, and symbolic stdin
dependence. A shared builtin-only writer can have an output owner while
its buffer capture introduces no taint. A relay preserves the inner owner.
An explicit input open changes the symbolic stdin witness without proving
descriptor isolation. `OutputPaths.direct` means unowned output, not a
direct-pipe capture route. Contextual per-site output witnesses are not yet
retained by this change.

Taint bypass never skipped construction of the frontend analysis. The
package now keeps that existing result, including diagnostics not enforced
under bypass. Source enforcement and the unreached/enforced/bypassed SSA
gate remain separately recorded. No rejected program gains admission.

## Evidence

Three cross-pass API assertions join source/bound capture identities to
thirteen acquisition classifications, compare actual completed function
summaries, distinguish file reads from direct values, and retain an SB5020
diagnostic under explicit bypass. The ownership/file fixture runs under
ordinary, source-only-bypass and full-bypass preparation.

Eight independent compiled mutations fail exactly their predicted assertions:

| Mutation | Failed assertions |
|---|---|
| Omit acquisitions | classification, owners/files, bypass |
| Conflate buffer output with a direct value | classification |
| Conflate a file read with a tainted direct value | owners/files |
| Drop shared output owners | owners/files |
| Drop symbolic stdin dependence | classification |
| Treat lookups as clean acquisitions | classification, owners/files |
| Drop the prepared analysis | all three |
| Drop analysis only under bypass | owners/files, bypass |

All mutations are restored. The initial compile caught one remaining
slice-only capture helper; it now carries the same complete `Body` as its
callers. The normal complexity rubric rejected nesting in the new test;
extracting its canonical-walker file-node observer fixed that before the
control campaign. No gate bypass or private source traversal was added.

The two API source constants are mechanically extracted as exact real-CLI
fixtures. Original/current compilers each pass eight output paths, four
native/C executions and six embedded source/IR/manifest comparisons.
Stdout, status and diagnostics are unchanged; standalone Janet/C/manifest
and extracted artifact bytes remain identical. Runtime archives, companion
tools and local locks are unchanged.

The serialized ordinary gate passes with predictions
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13722 SKIPS=13`: rows `8115624-8129345`,
13709 passing and thirteen existing C skips, with no failures, flips,
new/retired IDs, ghosts or plan mismatches. Comparing the complete block
against accepted rows `8101902-8115623` in both directions preserves every
identity/status. Units pass 283/27/20; the sweep takes 379 seconds and the
whole command 418.36 seconds. All ten frozen positive source/product
identities match afterward, including the rebuilt unit executable.

The inventory's positive and operation/fact/owner omission controls pass.
Its inline evidence-array edit initially malformed the JSON; parsing caught
that documentation error and the repaired array passes. No compiler behavior
or gate expectation changed to accommodate it.

Session evidence is in `files/cpp-frontend-input-facts-20261202/`: matching
before/positive sources and products, exact CLI fixtures/artifacts, eight
compiled controls and gate records. No runtime change, source spec addition,
fresh coverage measurement or ARM campaign.

The [shared-facts owner](../tasks/ir-checked-source-facts.md) stays open.
Result/conversion/consumption, contextual output/reader witnesses, validation
and target qualification, control destinations and serialization remain.
Janet schema 5 is still the artifact. Canonical JSON, the independent Rust
consumer and generated C++ acceptance remain active work.
