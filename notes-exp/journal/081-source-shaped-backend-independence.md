title: Source-shaped backend independence
date: 2026-12-09

# Source-shaped backend independence

DG corrected the architectural premise of the signal work:

> the transpiler is working from a parsed representation of the program to
> compile, not a serialized list of every step the native compiler uses.

He directed that most behavior live in libraries/runtime and that generated
programs strongly resemble their source in C++ syntax. The C++ route must
remain viable even if native compilation and Cranelift are abandoned.

## Correction

The AI had traced a real current coupling: native `signals::prepare` installs
deferral masks and SSA terminal checking reads those masks to determine
incoming EXIT states. It then mistakenly treated that implementation as an
architectural prerequisite, offering native-first versus separately checked
IR-only schedules. DG did not approve those recommendations; they are withdrawn.

Source checking must remain sound, but it does not follow that C++ must replay
native scheduling. [DD16](../decisions/DD16-current-main-and-structured-json-ir.md)
now applies independence to the whole source/fact/checking seam. The earlier
"use the backstop" ruling remains the delivered admission boundary while
necessary language obligations move to backend-independent enforcement.
Simply removing safety checks or cloning them into the consumer is not the fix.

The native [uniform caught-attest/prompt-EXIT owner](../../notes/tasks/uniform-caught-attest-prompt-exit.md)
stays backlogged. The immediate caught-failure dispatch boundary remains open;
the architecture clarification did not choose either timing alternative.

## What is actually coupled

Read-only inspection at `f03720f3` found:

- `lib.rs::prepare_program` always lowers to SSA before scratch, regex and
  terminal checks; export also requires the SSA taint backstop.
- `emit_ir/facts.rs::emit` obtains binding properties, source descriptors,
  dependencies and the native-lowering package through SSA.
- The consumer's `Checked::new` indexes native capture-result and exec-target
  records. `validate_lowering` derives private-entry and result-context joins,
  checks native handler/observation records, and indexes reader pipelines.
- `index_reader_pipelines` recovers reader participation by joining native
  launch/completion visits. The emitter also consults native EXIT-signal
  and ERR-attempt observations for admission.

These are migration obligations, not evidence that the standalone consumer
already supplies backend independence. Needed result/identity/ownership facts
must keep their canonical frontend producers. Native instructions and poll
masks may remain diagnostic evidence, but cannot be required translation inputs.

The C++ runtime already exposes signal registration, receipt, clearing and
checkpoint primitives. Its current low-level helpers leave polls to callers,
while `run` checks body entry/completion. That is existing implementation,
not a permanent requirement to keep operation-specific behavior out of
libraries or reproduce native instruction edges.

## Ownership and unchanged delivery

The new [backend-independence owner](../tasks/cpp-backend-independent-frontend.md)
owns the cross-cutting migration and its real native-free compilation gate.
The existing [signal owner](../tasks/ir-signal-plan-export.md) is revised in
place for source/runtime generation; its old slug preserves references.
The [regression owner](../tasks/ir-signal-checkpoint-emission.md) now proves
runtime/generated behavior, not agreement with a serialized native schedule.
Roadmap, inventory, remaining-runtime ownership and contributor guidance
follow the same direction.

[Journal 080](080-prepared-signal-poll-observations.md) remains the latest
implementation delivery: retained native observations and unchanged placement,
not portable signal support. No compiler, runtime, consumer, schema or spec
changed in this correction. JSON9 still marks `signal_plan` unavailable and
the consumer still refuses signals. Existing accepted execution evidence is
not represented as rerun or as proof of the new architecture.

The trace track acknowledged the clarification on December 9, at `387f51f9`
with no shared frontend/wire edits in progress. It reports using JSON9's
program and frontend facts, not `native_lowering`, and will coordinate any
future observation-builtin interface before editing it. The acknowledgment
is in the private shared handoff directory. Its worktree and ongoing trace
design discussion remain independently owned.

## Record checks

The inventory and its three operation/fact/owner omission controls pass:
57 operation families, 192 source tokens, 14 fact categories and 12 positions.
The changed task records and their dependency closure cover thirteen tasks
with no missing target or cycle. All 26 new local links, five new Markdown
anchors and fourteen rendered Markdown documents pass. The fifteen-path
change contains only these records and five inventory narrative fields;
operation identities, citations and current capability admission are unchanged.

The first session-only dependency check mistakenly let whitespace consume
the newline after `depends:`. Restricting that match to horizontal whitespace
fixed the check; no repository metadata correction was needed.

The compiler, runtime archive and three lockfiles retain their baseline
hashes. The managed status block, spec-history boundary `8514921` and
protected main `85299be9` are unchanged. No source sweep, coverage campaign
or implementation acceptance is claimed for this documentation correction.
