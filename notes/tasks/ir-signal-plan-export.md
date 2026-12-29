title: "Generate cooperative signals from source constructs and runtime semantics"
status: open
priority: P2
kind: component
component: [sash-cpp]
rc: post
depends:
  - cpp-process-reader-emission
gates:
  - "signal generation requires no native SSA, instruction positions, inlining visits or poll masks"
  - "source constructs and shared language facts suffice for readable C++ using runtime signal behavior"
  - "runtime and source-structural boundaries preserve local protection, failure precedence and ownership"
  - "unsupported source signal behavior refuses until actual execution and negative controls pass"
original-path: "notes-exp/tasks/ir-signal-plan-export.md"

**Adoption context (2026-12-17).** This task keeps its recorded disposition
and owns the same component work in `notes/tasks/`. [Journal 724](../journal/724-cpp-main-adoption.md)
records main integration and successful IR10 acceptance. Measurements
below are historical, not renewed acceptance. [DD139](../decisions/DD139-capture-single-producer.md)
supersedes anonymous-capture requirements; its isolated `$(exec f)` ~~remains
pending under capture-exec-fork~~ is native since
[capture-exec-fork](capture-exec-fork.md) (journal 725). JSON11 lists it in
`isolated_captures`; the C++ consumer refuses it until
[cpp-language-completion](cpp-language-completion.md) delivers it.

This is the signal implementation owner and prerequisite for the existing
[checkpoint regression](ir-signal-checkpoint-emission.md), not a duplicate
test owner. The [first slice](cpp-first-generated-slice.md) refuses signals
and emits no generated checkpoint calls.

DG's December 8 [source-to-source clarification](../decisions/DD140.16-current-main-and-structured-json-ir.md#backend-independence-clarified-2026-12-08)
replaces the proposed native-plan export requirement. The slug is retained
for existing references and history; the deliverable is no longer a
serialized native schedule. DG's December 9
[validated-IR clarification](../decisions/DD140.16-current-main-and-structured-json-ir.md#validated-ir-boundary-clarified-2026-12-09)
allows the upstream producer to retain native lowering and validation.
The superseded native-free frontend owner is not a prerequisite.

The current runtime exposes `signal`, `signum`, `clear_signum` and
`checkpoint(deferred)`. Those APIs are usable implementation material,
not evidence that generated signals work or that all future polling must
remain in emitted code rather than library helpers.

- [x] Trace and retain the current native planner's observations. The
  historical work below remains native evidence, not the C++ contract.
- [ ] Implement source signal operations using the runtime, preserving
  receipt separately from EXIT dispatch. Determine relevance from actual
  source operations, including called bodies, never keyword text or native
  instruction observations.
- [ ] Express legal publication/adjacent-attest windows through source
  structure and local runtime behavior, including captures and their legal
  single-use output wrappers. Do not inherit broad native unpublished-RHS
  or recovery deferral. Apply DG's December 10 ruling: the caught attest
  and its immediate call-free failure action are one dispatch-free unit.
  A callee returning its own unresolved global/slot taint does not qualify.
  Preserve failed candidates and the independent rules for ordinary/forced reads.
- [ ] Put operation-specific signal behavior in libraries/runtime and
  retain necessary source-structural function/loop glue. Account for
  return, false-reader, completion, cleanup and exception paths; neither
  absent nor duplicated polls may be hidden by a surface-output assertion.
- [ ] Preserve ordinary failure and explicit exit/fail precedence, handler
  once-only rules, child ownership, source-FD reservations and checked
  incoming EXIT states under the actual source/runtime dispatch contract.
- [ ] Keep generated code readable through localized calls/scopes, not
  a transplanted native CFG interpreter or an execution-plan table.
- [ ] Enable generated signal support only as the regression owner's
  actual source-to-C++ execution cases and negative controls pass.

The native timing change stays backlogged; neither implementing it first nor
maintaining two native-derived schedules is required. Source validity remains
the upstream producer's responsibility, not a second consumer analysis.
A real unresolved language/interface
choice still goes to DG; the source/runtime architectural direction is settled.

## Retained native correspondence, 2026-12-07

Lowering now retains actual invocation sources separately from body definitions:
command heads, direct capture bodies, and individual arithmetic call/reference
nodes. Repeated lowering of one source call keeps its distinct body-entry
instances. Function templates have no fabricated invocation.

The fifteen existing checkpoint constructors now retain typed call/return,
template, loop-header, static-word-iteration, redirect-open/restore and generated
stage roles. Word sources, redirect site numbers and stage indices are payloads,
not information recovered from block labels. The retained map survives explicit
poll installation and also exists when EXIT relevance requires no polls.
The existing planner and actual poll placement are unchanged.

Three preparation assertions pin these cross-pass joins, including one source
call with both deferred and undeferred live visits. Nine independently compiled
loss/conflation controls fail their predicted assertions; restored positives
pass. The final private fixtures preserve native/C behavior and all six artifact
payloads against the frozen preceding compiler/runtime.
[Journal 724.076](../journal/724.076-call-source-and-checkpoint-metadata.md) records
the bounded result and its ordinary preservation gate.

These are native observations, not a portable plan. Their distinct visits
must remain distinct when inspected as native evidence; C++ does not need to
replay those visits. That milestone left JSON9 unchanged; DD139 has since
retired capture body-entry origins in JSON10. `signal_plan` remains unavailable
and the consumer still refuses signals. The source/runtime delivery requirements
above and the downstream execution owner remain open.

## Capture-site transposition clarification, 2026-12-07

DG limits the single-use exemption to what is legal with the function body
written at its capture site. It does not flatten that body into the caller's
statement list or permit unresolved global/slot taint to escape.
The [native backlog owner](bug-single-use-taint-escape.md)
records the rule, example pairs and the broader current producer admission.

The contextual assertion published in `6126ac2f` left a global tainted for
its caller's attest. Its measurement remains real, but that source is not a
valid example under DG's clarification and cannot justify a planner redesign.
It has been replaced with the legal captured-output fixture described below.
This does not prescribe a C++ runtime implementation.

## Prompt EXIT direction, 2026-12-08

DG directed the [uniform caught-attest and prompt-EXIT change](uniform-caught-attest-prompt-exit.md)
to the main backlog and resumed this work against that understanding.
The portable contract must not require inherited deferral through arbitrary
unpublished RHS work or recovery calls merely to reproduce current native
placement. Preserve failed-path taint and check EXIT at actual dispatch
points; ordinary and forced reads follow the same rules for scratch and
non-scratch subjects. Publication through the legal adjacent attest stays
dispatch-free. The native implementation and DD reconciliation remain with
that owner.

The corrected preparation fixture uses a legal stdout-producing wrapper,
with the receiver's attest outside the capture. It still demonstrates
contextual native protection, this time during an unpublished RHS with an
uncaught attest. Consequently caught-failure reform alone does not change
that native behavior; neither behavior prescribes C++ placement. The old
global-export fixture remains historical.

### Immediate failure unit, selected 2026-12-10

DG selected protection through the immediate call-free failure action:

> 2 - treat the immediate failure action as a unit with the attest

The caught attest and its immediate `fail`, uncaught fallback attest, or
legal clean whole-subject replacement are one dispatch-free unit. Primary
success ends the unit at the attest. Failed uncaught fallback or explicit
fail takes ERR; a pending EXIT signal cannot displace that route. Successful
fallback establishes its own predicate, not the original one. Ordinary
permitted dispatch resumes after the unit, before later logging/recovery.

No action is mandatory. Without a qualifying action, release after the
verdict and retain unresolved data for ordinary/forced-use and actual
EXIT-entry checks. Const and scratch cannot be replaced. Helper-bearing RHSs
or failure operands do not become protected merely by appearing first;
`value=$(recover)` is not a call-free replacement. Do not turn this into
inherited deferral through user calls or unpublished work.

The [native owner](uniform-caught-attest-prompt-exit.md#selected-boundary-immediate-failure-action-2026-12-10)
and [DD#140.15](../decisions/DD140.15-checked-exit-explicit-err.md#signals-and-consumer-obligations)
record the selected contract. It requires no new consumer taint analysis,
operand grammar or native schedule replay. JSON9's unavailable marker and
signal refusal remain until implementation and generated execution pass.

## Prepared poll observations, 2026-12-08

`SignalPoll` now retains each prepared boundary/acquisition poll and each
direct external, pipeline, command-bearing exec and reader-finish poll.
The payload includes its final prepared block/instruction position, actual
optional source origin, typed edge role and current native deferral.
Reader-finish roles retain their actual reader site. FD-only exec has no
direct poll. FLAG-only and no-signal programs retain boundary candidates
but have no prepared poll observations.

Explicit roles are carried through insertion instead of treating every poll
in a boundary block as that boundary. The direct-edge classifier is also
the existing pending-signal analysis's before/after authority. No second
placement calculation or timing change is introduced.

All retained blocks remain represented, including function templates and
instructions outside the executable view. Missing sources remain absent;
repeated source calls remain distinct. This is deliberately not a portable
execution plan or an assertion that every observation runs in main.
[Journal 724.080](../journal/724.080-prepared-signal-poll-observations.md) records
the increment, its eight compiled loss/conflation controls, preserved native/C
fixture results and artifact bytes, and the unchanged 13,786-check gate.
Source/runtime signal generation, enforcement of the selected local protection
policy and generated execution remain open. Projecting these native records
into an indispensable execution plan is no longer the next step.
