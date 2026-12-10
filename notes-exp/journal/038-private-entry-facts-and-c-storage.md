# Private body entries and C collection storage

**2026-12-02.** Continuing DG's authorized current-main transpiler roadmap,
the AI retained actual private-entry initialization facts on
`cpp-current-main-integration`, after `b3dcc48e`. The acceptance fixture
also exposed and now pins a pre-existing C backend storage defect.
Neither change introduces a language rule or a public JSON schema.

## Retain the producer's answer

Named-function tables and anonymous-capture carriers now keep `Body`, not
just its statement vector. The body root's complete `NodeSource` survives
the named call, template and executable anonymous entry paths. Suppressed
capture reconstruction preserves that root too; its reconstructed statement
remains generated, as before. Output-taint analysis still combines all
contributing statements into an aggregate with a generated root, rather than
attributing that aggregate to one source body.

Existing lowering origins now retain `SourceBodyEntry`: the body kind and
its source metadata. The existing private-initialization registry maps each
actual target to its body-entry origin instead of recording membership only.
Scratch verification keeps using membership; capture barriers inspect the
retained entry kind.

The local collector, ownership exclusions, meaningful-zero values, assignment
order and restoration of enclosing live locals are unchanged. Globals,
arguments, collection slots and active enclosing private bindings are not
newly initialized. This records the existing lifetime producer's answer,
not another lexical/liveness analysis. An intrinsic fast path does not gain
an invented executable anonymous entry.

## Cross-pass and real-source evidence

Two API tests compare lowering with the independent source/resolver facts.
The main fixture has 39 private initializations and 19 body entries:
eleven named entries and eight anonymous entries. The latter include an
empty capture-condition wrapper, which an initial hand count overlooked.
The assertions join full body metadata, independently owned bindings, actual
SSA assignments and their preceding entry markers.

The fixture exercises repeated calls, conditional initialization, string/int
scalars and all four collection types, nested captures, live enclosing
locals, globals, arguments, slot A, integer self-tail calls, pipeline and
background functions, named stdout capture, a predicate capture, and EXIT.
The second fixture pins suppressed root reconstruction without private
locals. Removing source IDs leaves them absent; lowering does not fabricate
replacement identities.

Four independent mutations compile and fail the predicted assertions:

| Mutation | Observed failure |
|---|---|
| Drop the named body's root metadata | Source/owner/entry test |
| Drop the anonymous carrier's root metadata | Both API tests |
| Drop only the suppressed reconstruction's root | Rewritten/unidentified-root test |
| Link initializations to the following origin | Source/owner/entry test |

An exact restoration check caught whitespace left by a partial-line patch
before the next control ran; it was corrected. All final source, spec,
compiler, unit-binary, runtime and lock identities match the positive snapshot.

Both exact fixtures pass the real native CLI before and after. Their final
C executions match the accepted native stdout, zero status and empty
diagnostics. Both Janet artifacts remain byte-identical schema 5.
The rewritten fixture's C bytes are also unchanged. The main fixture's
original C did not compile; that is the separate repair below, not a
before/current C preservation pass.

## One C physical-storage authority

The C backend declares one physical slot per binding, collapsing SSA versions
with pointer storage taking precedence. A parameter-expansion read could
instead see one integer-typed version of an integer collection and emit
`sash_itoa` on a nonexistent scalar. The main fixture's original C references
undeclared `__visit_numbers` and `__visit_counts`.

`collect_storage_types` now normalizes its existing entries with the same
`variable_storage_types` classification used for declarations. Checked global
overrides and the exact-version, highest-version and empty-sentinel lookup
tiers remain intact. This is physical storage, not a replacement for the
checker's semantic element types. The independent
[fallback-asymmetry investigation](../../notes/tasks/emit-c-var-slot-fallback-asymmetry.md)
remains open.

New `cstore.1` exercises private integer arrays/maps across a merge and
repeated calls, including lengths, joins and scalar integer formatting.
The original compiler passes all 229 subscript checks natively and fails
only this new case in C. The repaired compiler passes all 229 in both modes.
An independent compiled reversion of only the storage normalization again
fails exactly `cstore.1` in C; its xtrace records the actual undeclared-slot
errors. With that repair reverted, all four fixture Janet/C artifacts equal
their frozen originals, isolating the metadata changes from the C fix.

The first private reversion-log parser accidentally consumed alternate TAP
lines through a whitespace match. Corrected line-by-line accounting checks
the same retained run; no suite failure or rerun is claimed.

An attempted capture-local variant instead fails in both original modes
with SB5039 before code generation. Its `len` validator descends into the
capture without collecting that body's local introductions. It is not
negative evidence for the C repair and was removed from this spec cohort.
The exact source and bounded mechanism are recorded in the independent
[native bug owner](../../notes/tasks/bug-len-capture-local-binding.md).

## Acceptance and remaining work

The ordinary `NEW=2 FLIPS=0 RETIRED=0 TOTAL=13688 SKIPS=13` gate passes:
rows `7964802-7978489`, 6973 native and 6715 C checks, 13675 passing and
thirteen existing skips. The sweep took 372 seconds. Exactly the two
mode-qualified `cstore.1` identities are new; all 13686 baseline identities
and statuses from rows `7951116-7964801` remain unchanged. No retirements,
ghosts or plan mismatches occur. Rust tests pass 260/27/20.
Formatting, strict compiler Clippy-with-tests, totality and all thirty
touched functions' complexity measurements pass without a rubric bypass.

Evidence is in the session's `files/cpp-private-entry-facts-20261202/`:
frozen sources/compilers, source fixtures, native/C and artifact comparisons,
five compiled mutation controls, exact positive identities and gate records.

The [shared-facts owner](../tasks/ir-checked-source-facts.md) remains open
for mutability, complete operation/operand interpretations, function/call-slot
joins, result channels, capture provenance and the retained driver package.
Public lifetime/initialization packaging, JSON, the independent Rust consumer
and generated C++ acceptance remain work under the same authorization.
Native main and the original experiment/reference worktrees remain separate;
this increment does not adopt the integration branch onto main.
