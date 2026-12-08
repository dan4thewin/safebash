---
title: "Export shared signal planning for source-shaped C++ generation"
status: open
priority: P2
kind: feature
depends:
  - cpp-process-reader-emission
gates:
  - "signal relevance and protected poll placement derive from the existing compiler analyses"
  - "the serialized plan maps unambiguously to source-shaped generated execution edges"
  - "all explicit and helper/backend-emitted polls preserve the selected local protection and failure precedence"
  - "missing or unsupported planning facts cause refusal, not unprotected execution"
---

This is the implementation prerequisite for the existing
[checkpoint regression](ir-signal-checkpoint-emission.md), not a duplicate
test owner. The [first slice](cpp-first-generated-slice.md) refuses signals
and emits no generated checkpoint calls.

On inspected main, taint analysis supplies legal signal pairs and
`signals::prepare` computes executable relevance/protection/placement.
The runtime's `checkpoint(deferred)` consumes that compiler-owned choice.
Do not substitute a new consumer name scan, taint walker, or heuristic
"poll after every command" algorithm.

- [x] Trace the current shared planner and every explicit/backend-emitted
  poll. Retain the same authoritative analysis and the source-node/body
  correspondence established by the IR prerequisite.
- [ ] Define a versioned plan tied to capture-local nodes and executable
  edge roles: entry/completion, call/return, loop condition/back edge,
  capture/reader completion and false edges, and protected resolution.
  An SSA block number alone is not a source-shaped consumer contract.
- [ ] Export whole-program signal relevance, including callees and handler
  paths. Distinguish no signal work from unavailable planning information.
- [ ] Map legal publication/adjacent-attest windows across captures and
  their legal single-use output wrappers, without importing broad native
  unpublished-RHS/recovery deferral. Settle the immediate failed-arm boundary
  before mapping its affected edges.
  A callee returning its own unresolved global/slot taint does not qualify.
  Receipt remains immediate; only EXIT dispatch is deferred.
- [ ] Account for runtime helpers that already poll or require explicit
  caller polls. Avoid omitted, duplicated, or moved polls at return,
  false-reader, cleanup, and exception edges.
- [ ] Preserve ordinary failure and explicit exit/fail precedence, handler
  once-only rules, child ownership, and source-FD reservations.
- [ ] Keep generated code readable through localized calls/scopes, not
  a transplanted native CFG interpreter.
- [ ] Enable the consumer's signal capability only once the shared plan
  is available and the regression owner's actual execution cases pass.

If retaining shared analysis requires a consequential redesign of its
source/SSA boundary, present that concrete fork before implementation.
Internal wire names and task ordering are not new language decisions.
Do not port native machine-code poll placement literally without proving
the corresponding C++ execution boundary.

## Internal correspondence prerequisite, 2026-12-07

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
[Journal 076](../journal/076-call-source-and-checkpoint-metadata.md) records
the bounded result and its ordinary preservation gate.

This is not the portable plan: backend-emitted polls and reader/cleanup/false
edges still need their source-shaped mapping, and contextual visits must not be
flattened to one Boolean per source node. JSON9 remains unchanged,
`signal_plan` remains unavailable, and the consumer still refuses signals.
The unchecked delivery requirements above and the downstream execution owner
remain open.

## Capture-site transposition clarification, 2026-12-07

DG limits the single-use exemption to what is legal with the function body
written at its capture site. It does not flatten that body into the caller's
statement list or permit unresolved global/slot taint to escape.
The [native backlog owner](../../notes/tasks/bug-single-use-taint-escape.md)
records the rule, example pairs and the broader current producer admission.

The contextual assertion published in `6126ac2f` left a global tainted for
its caller's attest. Its measurement remains real, but that source is not a
valid example under DG's clarification and cannot justify a planner redesign.
It has been replaced with the legal captured-output fixture described below.
No replacement planning architecture has been selected.

## Prompt EXIT direction, 2026-12-08

DG directed the [uniform caught-attest and prompt-EXIT change](../../notes/tasks/uniform-caught-attest-prompt-exit.md)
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
uncaught attest. Consequently caught-failure reform alone is not the
planner change needed here. The old global-export fixture remains historical.

The immediate failed-arm dispatch boundary is still explicitly open:
release after the verdict, or protect only the first call-free fail/fallback/
replacement. Do not silently choose one in the consumer or advertise full
signal support before the affected paths have a defined, exported plan.
Continue the shared mapping work that does not depend on that choice.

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
[Journal 080](../journal/080-prepared-signal-poll-observations.md) records
the increment, its eight compiled loss/conflation controls, preserved native/C
fixture results and artifact bytes, and the unchanged 13,786-check gate.
Source-edge projection, the selected local protection policy, public export
and generated execution remain open.
