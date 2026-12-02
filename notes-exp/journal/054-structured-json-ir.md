# One checked, source-structured JSON artifact

**2026-12-02.** Continuing DG's authorized roadmap after `fb0667aa`, the AI
implemented canonical JSON version 6. DG selected the format, independent
consumer boundary and **"use the backstop"** admission rule. This milestone
does not implement the consumer or adopt the integration branch onto main.

## Structure and shared facts

`emit_ir` now uses `serde_json` with ordered objects, explicit exhaustive
matches, exact signed integers, two-space formatting and a final newline.
There is no parallel Janet renderer. Source functions/calls, branches,
ordinary loops and all four C-for sections remain recognizable structures.
Source names and actual command spellings remain visible; IDs connect the
separate retained facts without replacing every operand with an ID.

The fact layer serializes the shared resolver/checker/function/taint results:
owners and references, occurrence and assignment interpretations, arithmetic
inputs and admitted integer operands, known/unknown collection signatures,
resolved calls, source descriptors, acquisitions and contextual input visits.
Required function joins fail loudly. An unconstrained signature remains
null, not known zero arity or five invented string arrays.

Actual native lowering observations supplement that source layer. They
retain capture result selection separately from storage transport, private
initialization and scratch origins, result-use contexts, operational checks,
reader/filler targets, redirect completion and handler inputs. Repeated
lowerings remain distinct. Ordinary assignments/tests and the full CFG are
not an executable serialized SSA contract. Missing analysis observations
remain absent rather than acquiring guessed facts.

The [wire reference](../../docs/IR.md) documents the structural and modifier
vocabularies, field shapes, identity domains, joins, validation provenance,
target qualifications and a real accepted source example. Redirect `fd`
preserves omitted versus explicit numbers. Collection argument positions
are zero-based original argument positions, not collection-only ordinals;
forwarded slot indices are zero-based too.

Portable signal plans and target-regex proofs are explicitly unavailable.
Native Plan 9 validation is not ECMAScript certification. Provenance records
what the producer did; it does not authenticate subsequently edited JSON.

## One output boundary and one payload

The driver now runs the existing SSA taint verifier before `--emit-ir`.
`--no-taint-cst` still bypasses only source taint; `--no-taint` bypasses both,
and the document records those actual states. Manifest inspection retains
its earlier admission boundary. Native/C admission otherwise stays unchanged.

`PreparedArtifacts` is built once from the retained checked program.
Codegen receives its IR/manifest strings plus the original source text
instead of regenerating IR from an AST. Standalone IR and `.sash_ir`
therefore share the same producer and preparation. Extraction remains a
verbatim section read. An empty program still has a nonempty JSON document,
and absent/empty handlers differ.

## Evidence that the assertions detect loss

Twenty fresh logical IDs, `jir.1` through `jir.20`, replace eleven retired
Janet-oriented assertions. Seventeen live in `misc.sh`, two in `cli.sh`,
and one in `collparam.sh`. Python assertions inspect JSON structure rather
than formatting. Four direct renderer invariants cover source-inaccessible
shapes, not rival end-to-end fixtures.

Against the frozen before compiler, exactly seventeen misc, two CLI and one
collection assertion fail in native mode. In C mode exactly the two CLI and
one collection assertion fail; the seventeen native-only JSON checks skip.
Every retained assertion passes. The positive focused files pass 148/113/186
checks in native; C passes 129 plus nineteen skips, 113 and 186 respectively.

Seven independent compiled mutations detect their intended failures:

| Mutation | Observed failure |
|---|---|
| Serialize integers through floating point | `jir.12` |
| Lose parameter-expansion forced-read state | `jir.20` |
| Replace splat null elision with an empty default | `jir.20` |
| Invent known zero arity for an unknown collection signature | `jir.13` |
| Ignore actual SSA-taint verifier rejection | `jir.18` |
| Embed `{}` instead of the prepared IR | `jir.9`, `109.2`, `jir.10` |
| Drop declaration flags | Exact source-inaccessible renderer invariant |

The SSA mutation still computes verifier diagnostics; it disables rejection,
not verifier execution. Each misc mutation fails exactly one of 148 checks;
the embedding mutation fails exactly three of 113. The flags control fails
its actual array assertion, not compilation. Every mutation is restored.

The saved positive identity check caught whitespace left inside a JSON macro
while restoring the unknown-signature control. `cargo fmt --check` did not
notice that spacing. Restoring the complete actual line recovered all sixteen
saved source/product/lock identities; no mutation remained active.

The unchanged complexity rubric then rejected the nested observation
collector. Extracting per-block collection and using an early no-fact
continuation preserves instruction/origin order without new allocations.
The first extraction alone was still above the live cognitive limit; the
final version passes, as do all 92 touched compiler functions. Two complete
JSON fixtures retain byte-identical output across the refactor.

## Acceptance and continuation

The full current-tree gate passes the predictions
`NEW=40 FLIPS=0 RETIRED=22 TOTAL=13754 SKIPS=22`: rows `8184290-8198043`,
7,006 native and 6,748 C checks, 13,732 passing and twenty-two skips.
The sweep took 381 seconds. Units pass 293/27/20, with formatting, strict
workspace Clippy and totality. Independent row-block comparison identifies
exactly `jir.1`-`jir.20` in both modes as additions and the eleven intended
Janet assertions in both modes as retirements. All 13,714 retained statuses
are unchanged. No registry ghost or plan mismatch remains; the comparison
controls pass and historical liveness is 246.

After the final collector edit, complete `values` and `collections` JSON
documents are byte-identical to their pre-refactor captures. Of the original
sixteen positive identities only the deliberately refactored collector and
rebuilt compiler change. `positive.sha256` remains frozen; the prematurely
named intermediate `final-positive.sha256` was preserved separately before
recording genuinely final identities. All seven mutation mechanisms remain
restored.

The inventory and its three omission controls pass: 57 operation families,
192 source tokens, fourteen fact categories and twelve positions. All 251
Rust citation occurrences (197 unique) and 296 local document targets resolve;
anchors were not checked. Changed Markdown renders and the manual renders
without warnings. Both completed producer owners have no unchecked
requirements. Experiment status is again a current handoff, with the longer
history in the journals; native status retains only a concise integration
pointer ahead of its unchanged native handoff and genuine managed gate block.

Session evidence lives in `files/cpp-json-ir-20261202/`: frozen-before
source/compiler/runtime/locks, focused outputs, all seven mutation logs and
predictions, original and post-refactor positive identities, the readable
example and the ordinary gate log. No fresh coverage or ARM/QEMU campaign
is included. The protected original checkouts and reference worktrees are
outside the edit/build scope.

The next work is the remaining bounded runtime alignment and independent
Rust-to-C++ generation under the existing authorization. A JSON-only gate
does not close the first generated slice or the broader roadmap.
