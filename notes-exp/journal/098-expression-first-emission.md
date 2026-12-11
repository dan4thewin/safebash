title: Expression-first generated C++
date: 2026-12-11

# Expression-first generated C++

DG requested the next [readability rehabilitation](../tasks/cpp-readable-oracle-output.md)
task. The AI implemented the [expression-first owner](../tasks/cpp-expression-first-emission.md),
following shared support and recognizable source names. Generated C++ remains
both a portable implementation and a human-comprehensible oracle; reducing
lines alone is not the acceptance criterion.

## Implementation

The emitter now carries a small `Value` with three evaluation categories:
retained values, delayed reads and ordered work. This is a local rendering
choice, not a new source effect analysis or wire contract. Existing checked
types, identities and operation facts still determine meaning.

Literals, reads, counted-string concatenation, checked arithmetic and ordinary
fixed argument lists render directly. C++17 braced initialization preserves
fixed-list element order, unlike ordinary function argument evaluation.
Before later work can mutate a previous read or overtake an earlier checked
failure, the emitter retains the earlier operand. Cell updates similarly
retain the address and old value before evaluating the RHS.

Lazy alternatives remain lazy. Simple alternatives use ordinary expressions;
branches with setup retain a local lambda rather than hoisting that setup
ahead of the condition. A reached discarded arithmetic operand still executes
its checks, including a comma prefix. Assignments and collection publication
remain after successful completion, not before the last possible failure.
Captures and dynamic splat/elision/glob lists retain necessary sequencing.

The shared value helpers are used across words, collections, calls, filesystem
operations, readers and regex operands. There is no hidden interpreter,
native-plan replay, support-library ABI change or duplicate validity checker.
Natural loop headers and function-signature cleanup remain the next distinct
rehabilitation owner.

## Evidence and corrections

Two inert authored fixtures join the existing corpus. `readable-expressions`
pins scalar/path composition, checked arithmetic, fixed argument lists,
qualified source calls, counted NUL data and lazy arithmetic. Consumer
assertions inspect its actual generated C++, without freezing incidental
temporary numbers. The frozen original emitter fails the new output-shape
assertions.

`expression-failures` exercises earlier failing operands versus later work,
single evaluation and unchanged assignment targets. Existing operand-order,
lookup, capture, collection, redirect and process fixtures provide broader
preservation coverage. Development controls caught eager lookup/default
sequencing and dropped discarded arithmetic; the final emitter preserves
both evaluation and failure. The saved pre-repair binaries and exact
discarded-arithmetic/comma results remain with the positive evidence.

Two native witnesses still disagree with the selected left-to-right contract:
an earlier required-value failure can be overtaken by a later helper, and a
discarded comma prefix can be dropped. They are recorded with the existing
[native ordering owner](../../notes/tasks/q-capture-hoisting-order.md).
Their native expectations describe the current defect separately from the
required C++ results; no native repair or intentional target difference is
claimed.

## Acceptance

Fresh Linux GCC 9.4.0/C++17 acceptance passes 155 fixtures, 241 generated
executions, 240 native comparisons, 295 consumer-boundary groups, 106 runtime
groups and four regex-helper I/O cases. Consumer formatting, strict Clippy
and the locked build pass. The final campaign exits successfully; its
manifest, all 465 source/JSON/C++ payloads, nine runtime-source identities,
155 executable hashes and authored/prepared source correspondence are
verified. The six existing exec fixtures substitute harness-owned paths;
they are not byte-identical to their unprepared source templates.

The ordinary native preservation gate passes with
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13853 SKIPS=22`: rows 8722012-8735864 contain
13,831 passes and 22 existing C skips, with no failures, additions, flips or
retirements. Rust units are 309/27/20. The native compiler/runtime and all
three lockfiles retain their baseline hashes.

Evidence is in the session's `cpp-readable-expressions-20261211/` directory,
including the original and intermediate consumers, focused controls,
`predictions-final.json`, `gate-01.log` and `slice-final.log`. The fresh
accepted corpus/build are the `corpus-readable-expressions-final` and
`readable-expressions-final` directories under `sash-cpp/build/`.

Only expression-first emission is closed. Structured control flow and
integrated readability acceptance remain open. DG's operational script was
not executed or added to the corpus. Shared producer/JSON9, native
implementation, main adoption, the independent trace track, generated signals,
ERR attempts, renewed platform campaigns and `notes-exp/` consolidation
remain outside this increment.
