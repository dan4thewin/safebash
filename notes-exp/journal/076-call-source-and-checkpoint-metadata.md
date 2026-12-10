title: Call-source and checkpoint correspondence
date: 2026-12-07

# Call-source and checkpoint correspondence

DG's authorization to continue the current-main transpiler roadmap in dependency
order remains active. This increment starts at `e3b7aa3b` on
`cpp-current-main-integration`. It retains correspondence needed by the shared
signal planner without changing that planner, native execution or the consumer.
The portable plan and generated checkpoint placement remain open.

## Preserve the actual invocation, not just its definition

Source body entries already identified their definitions. That is insufficient
when one function is called from several places, or the same source call is
lowered into several enclosing invocations with different protection.

`CallSource` now distinguishes the actual command-head expression, direct
capture body and individual arithmetic call/reference node. Integer calls carry
that source through lifting and inlining rather than substituting the enclosing
expression. `SourceBodyEntry.invocation` retains it independently of the body
definition. Templates have no invocation; anonymous captures retain their own
real body identity. Self-tail transfers remain loop edges rather than new
body invocations.

The existing fifteen checkpoint constructors now supply a typed role:
call entry/return, function template, loop header, static-word iteration,
redirect body/restoration, or generated stage entry. Word source identity,
redirect site and stage index are retained payloads. No block-label parsing,
invented source ID, consumer name scan or second taint analysis is introduced.

The pending checkpoint set still controls installation exactly as before.
A separate typed map survives installation, including for FLAG-only and
signal-free programs, where the existing planner installs no explicit polls.
Keeping the two collections distinct preserves the current algorithm while
retaining its candidate construction sites for the later bridge.

## Assertions distinguish visits and roles

Three preparation tests pin facts that source-output assertions cannot inspect:

- Ordinary, direct-capture and arithmetic calls retain the correct source-node
  kind and actual invocation identity through repeated body lowering.
- EXIT, FLAG and signal-free variants retain the same role/payload inventory
  while only the EXIT-relevant variant receives explicit polls.
- A `pulse` call inside `bridge`, reached through both a protected producer
  and an ordinary later call, retains deferred and undeferred live entry/return
  visits. One Boolean per source call would conflate them.

The role fixture has seven call entries and seven returns, three templates,
five loop headers, two word iterations, two redirect openings/restorations and
three generated stages. Stage indices are `[0, 0, 1]`; testing only initial
stages would not detect index conflation.

The first noninitial-stage draft used a literal redirect on an external.
That did not force a generated body: ordinary redirects can remain on a direct
stage. Its predicted histogram was wrong, and the unit correctly failed
(297 passing, one failure). A lifted integer argument in a noninitial
`/usr/bin/head` stage supplies the required construction; a second redirected
function call separately pins redirect identities. The rejected SB5100/SB5043
drafts and mistaken histogram remain private evidence, not positive fixtures.

All 298 final compiler units pass, as do strict Clippy, formatting and totality.
All 36 touched functions satisfy the unchanged live complexity rubric.
The final three private source files are byte-identical to their unit fixtures.

## Independently compiled loss controls

The controls use a fresh source copy, both matching local lockfiles and their
own Cargo target. Each mutation compiles and runs all three assertions;
compiler errors do not count as negative evidence.

| Mutation | Failing assertion family |
|---|---|
| Replace arithmetic-node source with the enclosing expression | Invocation identity |
| Drop integer-capture source | Invocation identity; checkpoint roles |
| Replace command invocation with the callee definition | Invocation identity; contextual protection |
| Drop body-entry invocation | Invocation identity |
| Relabel call return as call entry | Checkpoint roles; contextual protection |
| Reuse the first static word's identity | Checkpoint roles |
| Replace generated stage indices with zero | Checkpoint roles |
| Replace redirect site identities with zero | Checkpoint roles |
| Deduplicate typed call sites by source identity | Contextual protection |

Every measured failing set matches its prediction. The initial and restored
positive runs pass all three assertions. All private source mutations are
restored, and the integration source remains unchanged by the campaign.

## Native and artifact preservation

The three final sources run with the frozen preceding compiler/runtime and
the ordinary rebuilt compiler/runtime in both native and C modes. All twelve
executions match independent expected stdout, status zero and empty runtime
stderr. They exercise repeated command/capture/arithmetic calls, loops and
generated stages, and a protected producer followed by ordinary use.

For each source, emitted IR, emitted C, manifest, and native-extracted
source/IR/manifest are byte-identical before/current: eighteen payload pairs.
JSON9 still explicitly reports `signal_plan` unavailable. The C++ consumer,
runtime, schema and public capability surface are unchanged.

The serialized ordinary gate passes with the predicted
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13786 SKIPS=22`, including 298/27/20 units.
The accepted block is rows 8487350-8501135: 7,022 native and 6,764 C checks,
13,764 passing and the same 22 skipped. Its complete identity/status set equals
the preceding block, rows 8473564-8487349. There are no failures, flips,
new identities, retirements, ghosts or plan mismatches. The independent
comparison controls pass; historical liveness is 246. The sweep takes
386 seconds; no whole-command timing was recorded.

All 387 frozen positive source, lock and product identities still match.
Only the ten intended Rust paths differ from the source baseline; the
runtime, consumer, C++ archive and regex helper remain unchanged.
Both protected original heads, Git index trees, configurations and recorded
products match the preceding publication, as do both reference heads and
native main's history boundary, 7814405.

## Remaining bridge and evidence

This metadata is a prerequisite, not a complete plan. Backend-emitted polls,
reader completion/false edges, cleanup and contextual placement still need
source-shaped joins to the existing planner's decisions. The C++ emitter
must preserve arguments-first execution rather than copy native placement
mechanically. No wire extension, hidden function context or replacement
planning architecture is selected here.

The [signal-plan owner](../tasks/ir-signal-plan-export.md) and downstream
[execution owner](../tasks/ir-signal-checkpoint-emission.md) remain open.
Capability enablement still requires actual generated execution and omission,
unconditional-poll, deferral and missing-completion controls.

Evidence is retained in the session's
`files/cpp-signal-source-links-after-e3b7aa3b/`: frozen products and baseline
identities, accepted/rejected source drafts, unit/quality logs, the nine-control
campaign, exact fixture-source identities and before/current execution/artifact
records. `positive.json` identifies the 387 ordinary source/lock/product
identities frozen before the gate. Publication remains on the integration
branch; native-main adoption and original-checkout cleanup are separate.
