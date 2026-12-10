# Intrinsic verdicts and real lowering-source joins

**2026-12-02.** Continuing DG's authorized current-main transpiler roadmap,
the AI retained another bounded part of the shared result/source facts after
`5a0fea80`, on `cpp-current-main-integration`. This changes neither language
policy nor the Janet schema. Native main and the original experiment remain
separate.

## Shared answers, not a second result inference

`IntrinsicVerdict` distinguishes presence, match and creation. Bare
`arg`/`getenv` have presence; defaulted forms do not. Regex value forms have
match; `mkdtemp` has creation. Existing capture admission, unused-result
checking and diagnostic spelling use that shared classification.
Caller-specific arity checks remain where they were, preserving diagnostic
precedence. Creation does not inherit the mandatory explicit consumption
rule for lookup/regex results.

`CheckedTypes.operations` retains the answer on actual command occurrences.
It is deliberately partial: `None` is not a claim that arbitrary builtins,
externals, functions or arithmetic operations have no result. Function
classification remains with `FunctionFacts`; value types and operational
failure checks are separate.

Actual statement, body-entry and redirect-proof origins retain their
`NodeSource`, in addition to parent lowering-origin IDs and diagnostic spans.
Body-entry metadata projects that retained link rather than recording a
second source identity. Synthetic direct-SSA fixtures can lack source
metadata; generated/unidentified nodes do not gain fabricated parser IDs.

One source body can have a template and several executable entries.
`lower_body` still diagnoses at the current statement/call site, not at the
body's own span. The source link does not replace that diagnostic location.
Likewise, an unchecked SSA command can be explicitly discarded or handled:
its flag is not an authoritative source-discard fact. Source wrapper/parent
links and best-effort marks remain available independently.

## Evidence and limits

Two cross-pass API assertions exercise retained preparation. The first joins
operation records to readable source and checks twelve additional intrinsic
verdicts, including bare/defaulted lookups and creation's separate class.
The second joins real lowering occurrences to
source nodes and command checks. It distinguishes ordinary, discarded,
handled and negated externals, repeated/template function entries,
redirect-expression origins and the executable ERR best-effort call.
The three entries of one function preserve diagnostic spans `(4,1)`,
`(7,1)` and `(8,1)`.

Seven independently compiled mutation mechanisms are rejected:

| Mutation | Failed assertion |
|---|---|
| Omit retained intrinsic verdicts | operation/verdict joins |
| Give defaulted lookups a presence verdict | operation/verdict joins |
| Conflate creation with match | operation/verdict joins |
| Omit statement node links | source/lowering joins |
| Omit body node links | source/lowering joins |
| Omit redirect-expression links | source/lowering joins |
| Replace call-site diagnostic spans with body spans | source/lowering joins |

The initial body-loss prediction expected both tests to fail. The actual
log showed only the body fixture failing at its missing-metadata invariant:
the intrinsic-only fixture has no executable body entry. The original
prediction/log are retained; the corrected control changes no product code.
Strict Clippy initially found the new origin field unread by production;
body-entry metadata now consumes that shared source link. The complexity
rubric also rejected nested test observation; flattening it preserves the
assertions and all eighteen touched functions now pass. The four origin
controls were repeated against that final observer.

The API source constants are byte-identical to their real-CLI fixtures.
Before/current CLIs each pass eight output paths, four native/C executions
and six embedded source/IR/manifest comparisons. Stdout, status and
diagnostics are unchanged, as are standalone C/Janet/manifest bytes.
The CLI lookup fixture distinguishes absent from present-empty input and
checks the selected literal defaults.
The test-observer refactor leaves the release compiler byte-identical.

The serialized ordinary gate passes with
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13722 SKIPS=13`, rows `8101902-8115623`.
All identities/statuses match accepted rows `8088180-8101901`: 6990 native
passes, 6719 C passes and thirteen existing C skips. Units pass 280/27/20;
the sweep takes 374 seconds and the full command 412.78 seconds.
Formatting, strict Clippy including tests and totality checks pass.
All eighteen final positive source/product identities match after restoring
the mutations and running the gate.

Session evidence is in `files/cpp-result-source-facts-20261202/`: frozen
before/positive/final snapshots, fixtures and byte correspondence, CLI
artifacts, seven control mechanisms, final-origin repeats, complexity and
exact gate/restoration records. No runtime change, source spec addition,
fresh coverage measurement or ARM campaign.

The [shared-facts owner](../tasks/ir-checked-source-facts.md) stays open.
Complete result/conversion/consumption joins, frontend output-owner
witnesses, file/direct-value provenance, validation/target qualification
and control destinations remain before serialization. Canonical JSON, the
independent Rust consumer and generated C++ acceptance remain active work,
not delivered by this metadata prerequisite.
