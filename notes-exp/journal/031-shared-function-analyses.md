# Shared function signatures and result analyses

**2026-12-01.** DG's accepted roadmap requires checked facts shared with the
native compiler, not a second inference engine inside the JSON exporter.
After the C-style prerequisite in `6b128033`, the AI moved the existing pure
function analyses out of SSA lowering and retained their results in the
driver. This is a bounded compiler prerequisite on
`cpp-current-main-integration`, not a JSON producer or generated C++ slice.

## One owner, retained results

`sash/src/function_facts.rs` now owns the existing scalar-signature scanner,
return-site collector, producer classification, exit summaries and effective
void/status/int fixpoint. Their common result types move with them. The
analyses still use the canonical IR walkers; no private traversal or alternate
language rules were introduced.

`FunctionFacts` retains each named function's scalar signature, its definition
defects, exit summary, and static effective result class. The driver constructs
it after semantic/type checks and shares it with lowering through `Rc`.
The AI chose immutable shared ownership because lowering clones its working
state; those clones should not copy the whole retained table.

All five scalar call paths now read that table: ordinary, integer-valued,
ordinary self-tail, integer self-tail, and captured-function calls. Definition
diagnostics read the retained defects. Body clones used only for another arity
scan disappear. Actual inlining still owns the body copies it needs.

The constructor is deliberately not called `CheckedFunctions`: signature and
return-completeness diagnostics still occur at their existing lowering sites.
Only a completed driver pipeline can claim their successful checks.

## Preserve the existing semantic views

Static classes and the definition-in-force view are not interchangeable.
Function templates use the retained static classes; actual source-order
registration still updates `exits_in_force` and reclassifies that view.
Named-body completeness checks use the retained exit summary but resolve
forwarded callees against the existing contextual class view. This does not
silently repair or redefine the separately owned forward-resolution policy.

Anonymous captures retain their own body-local summary, using the same shared
analysis. A named summary is never borrowed for a different anonymous body.

Validation also needs result classes before scalar inference is safe: the
arity scanner assumes malformed literal argument indices have already been
rejected. Early `AttemptSites::new` therefore uses the canonical result-only
classifier. Lowering's attempt discovery receives the retained classes.
Sharing the analysis does not mean moving all analyses before their guards.

The normalized before/after comparison of the moved pure block has two small
non-relocation changes: factor the exit-table builder for both callers, and
express the positional/args subject selection as matches rather than nested
conditionals. The latter preserves the cases while satisfying the unchanged
complexity rubric; its measured cyclomatic/cognitive scores are 6/3.

## Cross-pass proof and preservation

Three existing pure-analysis invariants move with their implementation;
the SSA-specific unlifted-call invariant stays beside lowering. Two new
direct API tests deliberately contradict an AST with retained facts, then
observe the actual lowering diagnostics. Source cannot express that mismatch,
so these test the handoff rather than competing with real-CLI specs.

The scalar control retains a two-argument requirement and a missing-index
defect for a body whose AST requires only one argument. The result control
retains a status exit summary for an otherwise void body. Four independent
reversions each re-scan one consumer's AST instead of using its retained fact:

| Re-inferred consumer | Diagnostic lost | Diagnostic still present |
|---|---|---|
| Call arity | SB5042 | SB5044 |
| Definition signature defects | SB5044 | SB5042 |
| Definition exit registration | SB4016 | SB4037 |
| Named-body return checking | SB4037 | SB4016 |

Each reversion fails exactly its intended cross-pass test while the other
test passes. All mutations are restored and the positive source/compiler
identities match. An initial test mistakenly expected SB5043 rather than
the actual too-few-arguments SB5042; correcting that assertion was not a
product fix or a negative control.

The ordinary serialized gate passes with
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13678 SKIPS=13`: rows
`7869040-7882717`, 6968 native and 6710 C checks, 13665 passing and the same
13 skips. The sweep takes 374 seconds. All identities and statuses agree
with the preceding `7855362-7869039` block. Compiler/converter/expand units
are 243/27/20, and static accounting passes. No source spec was added,
retired, or repurposed for this internal retention change.
After the gate, an unused import left behind by the move was removed.
Formatting passes and the rebuilt compiler is byte-identical to the gated
binary; that non-behavioral cleanup does not require another spec sweep.

The checked inventory still has 57 operation families, 192 source tokens,
14 fact categories and 12 positions. Moved symbol citations and fact gaps
are updated; its positive and three omission controls pass.
Runtime and both local lockfiles remain unchanged.

## Still open

The type checker still discards its richer collection-signature map.
Retaining that actual result is next; unconstrained facts must stay unknown.
Occurrence types, deterministic identities, honest locations, operand roles,
result channels, provenance and the one aggregate driver result remain with
the [shared-facts owner](../tasks/ir-checked-source-facts.md).
The artifact remains Janet schema 5. JSON, the independent Rust consumer,
remaining runtime alignment, and actual generated-code acceptance remain open.
Native main and the original experiment checkout are preserved; adoption
onto main is not part of this milestone.
