title: Adversarial audit run-3
status: open
kind: audit
component: [sash, sash-rt]
rc: want
depends: []
gates:
  - commit

Schedule after next significant feature work. Run-2 artifacts in
`audit/run-2/`. Process: focused prompts → 5+ diverse LLM models →
triage → deduplicate → remediation → reconcile → implement.

Coverage 525 adds a concrete review seam: centralized lexical identities
(`bindings.rs`) and one inferred full collection signature per function.
Include sibling/nested capture isolation, inherited no-shadow, name-taking
operands versus literal values/keys, forwarded slots and fixed slot counts,
all four collection types, and indexed/whole `unset` writeback. Check both
front-end taint and the independent SSA backstop after resolution; source-name
restoration must not affect the identities used to classify taint.
Journal 525 records the controls and ordinary/coverage gates; those are not
a substitute for the adversarial review.

Coverage 526 adds synthetic-name isolation and caller/callee evaluation
boundaries: legal `__` globals, repeated live string/int results, argument
captures before callee rebinding, unchanged pipeline child isolation, pending
redirect ownership and tail-call splat/slot handling. Include malformed
integer literals and array indices at the signed-64-bit boundary without
weakening the independent numeric-map-key rule. Journal 526 records the
failed-before controls and source/API attribution.

Coverage 527 adds pipeline-owned streaming readers and lexical reader binding.
Include nested scalar/bulk/loop consumers; calls, captures, redirects and forked
children that must retain their own input; cleanup across break/continue,
returns and tail calls; END/abort status preservation; descriptor/child
ownership under construction faults, EINTR and authored wait; and suppression
or negation applied only after consumption. Review CFG bridge/phi repair and
both backend folds, not only the runtime linked ownership stack.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: audit/ holds only run-1, run-2 and dd-audit; no run-3
is recorded (journal 525 only edited this task's text). Status `deferred`
becomes open.

FLAG for DG: AGENTS.md's trigger ("after significant new code") looks met by the
DD127/DD128 taint work, DD129 and AArch64 (journals 686-692), main IR and
trace adoption (694) and sash-expand (706-708). Scheduling run-3 is DG's call.
