# Typed result contexts at lowering entries

**2026-12-02.** Continuing DG's authorized current-main transpiler roadmap
after `602b1065`, the AI replaced lowering's condition-depth counter with
one typed authority and retained its answer on actual statement origins.
This is metadata retention with unchanged admission and execution, not a
new language rule or a complete public consumption model.

## Keep the actual consumer reason

`VersionState.result_context` uses `ResultContext`: `Statement`,
`Condition`, `LogicalGuard`, `Negation`, or `Return`. All former reads of
`in_condition` tested zero versus nonzero; they now use the same exhaustive
`consumes_result` projection. Producers save, replace and restore the
context, preserving the old checking decisions while retaining the reason.
There is no second source classifier or exporter-specific walker.

`lower_one` records the context on its newly entered `SourceOrigin`.
Repeated calls, unused templates and other lowering occurrences stay
distinct rather than becoming one fact per source ID. This reuses the
existing source/diagnostic/origin joins and scratch-construction origin.
Body-entry and redirect-proof origins retain `None`.

The existing boundaries remain:

- In a statement sequence, only the final statement inherits the enclosing
  result context; prefixes use `Statement`.
- If/while/C-for conditions use `Condition`; a logical left operand uses
  `LogicalGuard`, explicit negation uses `Negation`, and a non-tail return
  producer uses `Return`.
- Named and anonymous executable bodies clear and restore their caller's
  context. The separate suppression state keeps its previous behavior.
- A self-tail call remains a loop edge, not a returned result.

`Statement` does not assert that the operation has a result or is checked.
Suppression still includes more than explicit source discard; unchecked
lowering, capture handling and best-effort attempts cannot be collapsed
into one public meaning. Fast paths and specialized lowerers that bypass
`lower_one` do not gain invented facts. This bounded migration does not
silently change compound-result behavior or pending native policies.

## Assertions and independent controls

The extended `prepared_result_uses_keep_distinct_source_and_lowering_origins`
assertion joins actual external checks, source parents, contexts, distinct
occurrences and call-site diagnostic spans. The new
`prepared_result_contexts_retain_consumers_and_body_barriers` assertion
pins logical/negation/return distinctions, condition prefixes, while/C-for
conditions and named/anonymous boundaries. The existing intrinsic-verdict
assertion remains in the same three-test focused cohort.

Eight independently compiled mutations fail:

| Mutation | Failed assertions |
|---|---|
| Omit statement context retention | origins and contexts |
| Relabel logical guards as ordinary conditions | contexts |
| Relabel negation as an ordinary condition | origins and contexts |
| Relabel return forwarding as an ordinary condition | contexts |
| Leak condition context into sequence prefixes | contexts |
| Leak caller context into named bodies | contexts |
| Leak caller context into anonymous bodies | contexts |
| Fabricate `Statement` on every new source origin | origins and contexts |

The last prediction initially named only the origins assertion. Its
preserved output also shows three anonymous-capture contexts instead of
two: the body-entry origin acquired the fabricated fact. The record was
corrected from that completed run, without repeating it. Every mutation is
restored; all seven source hashes equal the original positive snapshot.

Both exact API fixtures run through the frozen-before/current real CLI,
with explicit matching runtime selection and independently linked C output.
Expected stdout and empty stderr agree. The original result-use fixture
deliberately exits 9 through ERR; the new context fixture exits 0.
All twelve emitted C/Janet/manifest/embedded payloads are byte-identical.
Embedded source equals the exact input, and embedded IR/manifest equal
their standalone counterparts.

## Gate and remaining work

The ordinary serialized gate passes
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13736 SKIPS=13`: rows `8156818-8170553`,
6997 native plus 6739 C checks, 13723 passing and thirteen existing C skips.
The sweep takes 378 seconds; the complete command takes 399.41 seconds.
Compiler/companion units pass 291/27/20. Independent comparison against
`8143082-8156817` preserves every identity and status.
Formatting, strict release Clippy, totality and the live touched-function
complexity rubric pass. No source changed after restoration or the gate.

The final CLI build also preserves both fixtures and all twelve payloads.
The inventory's positive and three omission controls pass; all 234 Rust
citation occurrences (181 unique) and 305 local document targets resolve.
Anchors were not checked. An initial inventory invocation overlapped the
CLI fixture's index access and refused because its index was unavailable.
The unmodified checker resolves the correct worktree and passes when run
serially; no index-policy bypass or repair is claimed.

Session evidence is in `files/cpp-result-use-contexts-20261202/`, including
frozen source/compiler/runtime/locks, exact fixtures, all mutation logs,
the corrected prediction, positive/restored hashes and gate row comparison.
Runtime and both local lockfiles remain unchanged.

The [shared-facts owner](../tasks/ir-checked-source-facts.md) stays open:
complete conversion/channel/check joins, contextual output/reader facts,
target qualification and serialization remain. The artifact is still Janet
schema 5. Canonical JSON, the independent Rust consumer and generated C++
acceptance are not delivered by this milestone. Native main, the original
experiment and reference worktrees remain outside the implementation scope;
no fresh coverage or ARM/QEMU campaign was performed.
