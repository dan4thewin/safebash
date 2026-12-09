title: Source-owned capture results
date: 2026-12-09

# Source-owned capture results

Under DG's [backend-independence direction](../decisions/DD16-current-main-and-structured-json-ir.md#backend-independence-clarified-2026-12-08),
the AI removed C++ emission's native capture-result dependency. The existing
frontend facts already answer the question; no new classifier, producer
analysis or wire format was needed.

## Reuse the acquisition and checked type

`OutputTaint` already records each capture body's acquisition classification:
`Value` for a direct value and `Output` for executable stdout capture, with
buffer eligibility carried independently on the latter. `CheckedTypes`
already supplies the containing expression's actual scalar type.

Across the preceding accepted 119-fixture corpus, all 389 native capture
results join those authorities:

| Native observation | Frontend acquisition | Checked expression type | Rows |
|---|---|---|---|
| Stdout | Output | String | 114 |
| Value(Int) | Value | Int | 248 |
| Value(String) | Value | String | 27 |

No body lacked its acquisition, containing expression or checked scalar type,
and no channel/type disagreed. This is a corpus measurement, not a proof that
arbitrary missing facts can be defaulted.

`Checked::capture_kind` now makes that join for emission. Direct values use
the checked type; stdout requires String. Missing acquisitions and the
non-capture classifications FileRead/Unresolved refuse explicitly.
`Checked.captures` is removed. Existing direct integer, direct string, regex
text/verdict, pipeline and general stdout paths retain their result handling.
The existing acquisition fact still selects buffer eligibility; no purity,
taint or status analysis moves into the consumer.

Native observations remain checked evidence. JSON9 still requires
`facts.native_lowering.capture_results`, but permits it to be empty.
Every supplied row must have a unique valid body identity, matching source
identity/origin and an actual command-substitution parent. Its channel and
scalar type must agree with the source-fact join. The existing tree parent
index supplies this relationship; there is no new AST walk.

This does not repair redirected integer-capture classification in the
producer. That behavior remains with the
[native owner](../../notes/tasks/bug-int-capture-redirect-switches-kind.md);
the current shared source helper does not peel redirects. Migrating an
authority is not permission to silently change its separately owned contract.

## Boundary and independent controls

Four positive boundary cases clear only native capture results from
`captures`, `buffer-scopes`, `regex-templates` and `inputs`. Each requires
byte-identical C++ to the frozen accepted corpus and successful silent
`--check`. They include direct integers/strings, regex values and nested
buffer/kernel captures.

All four fail against the frozen `03c3d25f` consumer specifically with
`missing checked capture result`; separate before `--check` invocations
fail for the same reason. All four pass after the change. The old
missing-row refusal becomes a missing-required-field refusal. New refusals
pin missing/unresolved frontend acquisitions and a contradictory native
scalar type; the existing contradictory-channel refusal remains.

The complete frozen-input suite passes 223 boundary cases, reproducing all
119 accepted C++ files without generating replacement expectations.

Two independently compiled controls use private source copies and independent
Cargo targets under the shared gate lock:

| Mutation | Exact failed cases |
|---|---|
| Treat frontend Value acquisitions as stdout | All four empty-native-evidence equality controls, with `stdout capture acquisition disagrees` |
| Check that a source result exists but ignore native channel/type agreement | Only the contradictory-channel and contradictory-scalar-type refusals, both incorrectly accepted with status 0 |

The nine-case focused cohort passes in the independent positive build and
both restored builds. Failure sets match the predictions. Mutated source
snapshots and reports are retained; all private working copies are restored.
Live consumer, native products and locks retain their frozen positive
identities. The initial formatting check requested only a collapsed
single-line `ensure`; the formatter applied it, then strict Clippy and the
locked release build passed.

## Acceptance and remaining work

The ordinary gate passes with `NEW=0 FLIPS=0 RETIRED=0 TOTAL=13790 SKIPS=22`:
rows 8570074-8583863, native 7024 and C 6766, with 13,768 passing and the
same 22 C skips. All 13,790 preceding identities/statuses are unchanged.
Compiler/converter/expander units pass 305/27/20; the spec sweep takes
389 seconds. Comparison controls and static gates pass.

A fresh proof-local GCC 9.4.0/C++17 slice passes 119 fixtures, 168 generated
executions, 167 native shared-contract cases, 223 consumer boundary cases,
100 runtime groups and four regex-helper I/O cases. This is an ordinary GCC
rerun, not a new Clang, Apple or sanitizer campaign. The earlier frozen-input
223-case run preserves all 119 accepted C++ files exactly; all frozen JSON
and C++ hashes still match that corpus's manifest. No expected output was
regenerated to obtain this result.

This closes only the capture-result emission dependency. Reader completion,
other admission joins, synthetic properties, late ERR imports and migration
of required scratch/regex/terminal/SSA-taint checks remain with the
[frontend owner](../tasks/cpp-backend-independent-frontend.md).
The CLI still enters native preparation; a real source-to-C++ build/run
without native lowering, Cranelift and the native runtime is not delivered.
Native signal timing, main adoption and the independent trace track are
unchanged.

Evidence: session `files/cpp-source-capture-results-20261209/`, including
the baseline and acquisition/type join, frozen before/positive consumers,
boundary reports, private control sources/targets, restoration results,
ordinary gate log and fresh C++ corpus/products.
