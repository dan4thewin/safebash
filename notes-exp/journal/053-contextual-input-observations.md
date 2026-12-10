# Retaining contextual input observations

**2026-12-02.** Continuing DG's authorized current-main transpiler roadmap
after `780da578`, the AI retained the validator's actual output-ownership
queries and reader-input selections. No new taint inference, capture
transport, language rule or serialized interface is introduced.

## Record the answer where it is used

`TaintAnalysis.input_observations` is keyed by existing source identities.
Each observation retains the original `NodeSource` and one of two answers:

- An output query retains its capture-body or pipeline-stage site, actual
  `OutputPaths`, supplied stdin origins and resolved ownership origins.
- A reader transfer retains its actual argument/stdin/pipeline selection,
  canonical target identity and selected origins.

`SlotCx` borrows the store throughout the existing analysis. Capture-source
and pipeline-stage producers record the same output answer they use;
`reader_origins` now returns its input selection beside the unchanged
origins. `taint_reader_target` records that answer before performing its
existing replacement or accumulation. Equal repeated observations are
deduplicated; the representation does not overwrite or union distinct
contexts. Missing source IDs produce no record.

These are analysis observations, not proof of runtime execution or a final
per-value taint state. Summary/probe visits can contribute. A symbolic
function stdin witness is not a particular call's concrete descriptor.
An empty ownership set does not establish clean data, and `direct` output
paths do not manufacture a shared-owner witness. The capture query label
names the frontend query site, not a promise that its result is stdout:
tainted direct-value acquisitions can use that path too.

Reader selection is similarly qualified. `Stdin` includes redirected input;
it does not assert an unredirected ambient fd. A final parent pipeline
reader uses its lexical pipeline binding while a nested capture or
redirected command suspends that binding. No descriptor-isolation or
buffer-eligibility decision is inferred from these observations.

## The absent query is meaningful

The exact source fixture combines two shared output producers, a function
whose stdin is symbolic, argv acquisition, a parent pipeline reader, nested
capture input and a redirected reader. It yields seven output queries and
five reader observations, all joined to the original readable/bound nodes.

The first assertion draft expected thirteen observed nodes rather than
twelve. Inspection showed that the nested `$(if readline ... { echo ... })`
is eligible for buffered stdout. Reading kernel stdin does not disqualify
buffering its stdout, so the existing source classifier makes no
output-ownership query for that capture. The corrected assertion requires
its buffer-eligible acquisition record and the absence of an output query,
alongside the actual inner reader observation. No missing query was filled
with a fabricated empty answer.

Three new preparation assertions pin source correspondence, the two answer
families and absent identities; the existing bypassed-diagnostics assertion
also pins retained output-query evidence. The two contextual assertions
exercise ordinary checking, source-taint bypass and complete taint bypass.

Eight independently compiled controls fail exactly as predicted:

| Mutation | Failed assertions |
|---|---|
| Drop capture query identities | output, reader and bypass |
| Drop stage query identities | output and reader |
| Relabel pipeline readers as stdin | reader |
| Drop resolved output ownership | output |
| Drop selected reader ownership | reader |
| Drop symbolic/direct/shared output paths | output and bypass |
| Invent an ID for unidentified source nodes | absent-identity |
| Retain duplicate equal query visits | output, reader and bypass |

The first capture-loss mutation did not compile because `NodeSource` has no
`Default`. Its build error is retained, not counted as negative proof. The
corrected mutation clears only the actual source's ID and reaches the three
predicted assertion failures. Every mutation is restored. The six-test
focused cohort passes, and all eight positive source/product/lock identities
match after restoration and the ordinary gate.

The exact API fixture also runs through the frozen-before/current real CLI
in native and independently linked C modes, with explicitly empty stdin.
Both print `args`, `owned`, `owned[]`, and `[]`, each newline-terminated,
with status zero and empty stderr. Emitted C, Janet IR, manifest and all
three embedded payloads remain byte-identical. Embedded source equals the
input, and embedded IR/manifest equal their standalone forms.

## Gate and boundary

The ordinary serialized gate passes
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13736 SKIPS=13`: rows `8170554-8184289`,
6997 native plus 6739 C checks, 13723 passing and thirteen existing C skips.
Independent comparison with `8156818-8170553` preserves every identity and
status. Compiler/companion units pass 294/27/20. The sweep takes 378 seconds;
the complete command takes 399.07 seconds. Formatting, strict release
Clippy, totality and all fourteen touched-function complexity checks pass.

Session evidence is in `files/cpp-contextual-input-facts-20261202/`:
frozen original sources/products/locks, the exact fixture and artifacts,
predictions, mutation patches/logs, restored identities and gate comparison.
Runtime and local lockfiles remain unchanged. The fixture proves repeated
equal visits are deduplicated; it does not claim to exhibit multiple
distinct contexts at one site.

The [shared-facts owner](../tasks/ir-checked-source-facts.md) remains open
for complete result/conversion/check joins, target qualification and export.
The artifact is still Janet schema 5. JSON and actual generated C++
acceptance remain work under the existing authorization, not completed by
this prerequisite. Native main, the original experiment and reference
worktrees remain protected; no new coverage or ARM/QEMU run was performed.
