# Keep the checked source and final SSA in one handoff

**2026-12-02.** Continuing DG's authorized current-main transpiler roadmap,
the AI packaged the existing checked source and SSA facts after `16499eda`
on `cpp-current-main-integration`. This reversible implementation grouping
precedes the remaining result/capture work; it selects no new language or
artifact-admission policy. Native main and the original experiment stay
separate.

## Retain the actual producers

`prepare_program` extracts the existing driver sequence without reordering
its gates. `CheckedSource` owns the readable and bound trees, actual
`CheckedTypes` and shared immutable `FunctionFacts`. `PreparedProgram`
keeps that source package with the final `SsaProgram` and taint-enforcement
provenance. Native, C and inspection dispatch consume the same handoff.
Lowering still receives the bound tree, not a reconstructed source tree.

The final SSA remains the authority for source-name correspondence,
canonical `user_fds`, body-entry facts and binding properties. In particular,
the late ERR gate fills contextual imports after lowering; returning the
earlier `BindingFacts` local would lose them. No second descriptor scan,
binding inference or function analysis was introduced.

Source taint enforcement is `Enforced` or `Bypassed`. The source analysis
is still computed under bypass. SSA enforcement starts absent, meaning the
output-specific gate has not been reached, and becomes `Enforced` or
`Bypassed` only at that gate. IR/manifest still return before it.
`--no-taint-cst` bypasses source enforcement but not SSA; `--no-taint`
bypasses both. A rejecting check exits rather than returning a package
claiming success.

These are actual taint-enforcement facts, not complete validation or target
qualification. The existing native regex proof does not certify ECMAScript.
Neither the full taint analysis nor a complete result/capture model is newly
retained by this change.

## Evidence

Three API assertions use the real preparation and alternate-output dispatch.
They join readable/bound names and source metadata with actual local types,
function classes, scalar arity and collection signatures. Final SSA assertions
pin source descriptors across unused functions, nested captures and handlers,
const source identity and late ERR imports, including absent versus empty ERR.
The provenance assertion exercises normal, source-only bypass and full-bypass
profiles through IR, manifest and C dispatch.

Nine independently compiled mutations fail exactly their predicted assertion:

| Mutation | Failed assertion |
|---|---|
| Replace readable source with bound source | checked source joins |
| Drop checked types | checked source joins |
| Drop shared function analyses | checked source joins |
| Return pre-ERR binding facts | final SSA facts |
| Drop source descriptor reservations | final SSA facts |
| Claim source bypass was enforced | output-gate provenance |
| Label an unreached SSA gate bypassed | output-gate provenance |
| Label SSA bypass enforced | output-gate provenance |
| Omit successful SSA enforcement | output-gate provenance |

Every control rebuilt a distinct test binary; the exact failed-test set,
not merely a nonzero runner status, matched. All mutations are restored.
The full 276-unit compiler run, including the adapted native diagnostic/exit
control, passes. All ten frozen positive source/product identities match.
Formatting, strict Clippy including tests, totality and the live complexity
rubric pass: twelve touched functions, no bypass.

The frozen original and current real CLIs each pass sixteen output-path
controls. The source fixture prints `9`, `nested stable`, and `global` on
successive lines. A separate tainted lookup pins the current refusal boundary:
normal enforcement refuses all four output paths; source-only bypass permits
IR/manifest but native/C refuse at SSA; full bypass permits all four.
Each compiler's four accepted native/C executables have exact output/status
and empty runtime diagnostics. Six embedded source/IR/manifest comparisons
per compiler pass, and the standalone C/IR/manifest bytes and compile
diagnostics match the frozen original.

The first fixture incorrectly spelled a const declaration `const str frozen`.
The original compiler refused it with SB4014. The fixture uses the existing
`const frozen` spelling instead; the invalid source/diagnostic is retained
separately and is not a before-control claim or a language change.

The serialized ordinary gate passes with
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13722 SKIPS=13`: rows `8074458-8088179`,
6990 native passes, 6719 C passes and the same thirteen C skips. The sweep
takes 372 seconds; compiler/converter/expander units pass 276/27/20.
Independent comparison with accepted rows `8060736-8074457` preserves every
identity and status, with no additions or retirements. All ten positive
identities still match afterward. No source specs were added for these
internal cross-pass invariants.

The inventory and its three omission controls pass. All 151 live Rust
symbol citations and 561 local links across the experiment records, GUIDE
and native status resolve.

Evidence lives in the session's `files/cpp-checked-driver-facts-20261202/`:
immutable before/positive identities, exact CLI sources/artifacts,
nine compiled controls and their patches, restoration and gate records.

## Still open

The [shared-facts owner](../tasks/ir-checked-source-facts.md) remains open
for complete operation/conversion/result and consumption joins, capture
transport/provenance, remaining validation/target qualifications and
source-linked control destinations. Driver packaging is delivered; public
serialization is not. The artifact remains Janet schema 5.
Runtime alignment, canonical JSON, the independent Rust consumer and actual
generated C++ acceptance continue under DG's existing authorization.
