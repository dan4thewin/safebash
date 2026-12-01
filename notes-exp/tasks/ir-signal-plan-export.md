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
  - "all explicit and helper/backend-emitted polls preserve acquisition/resolution and failure precedence"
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

- [ ] Trace the current shared planner and every explicit/backend-emitted
  poll. Retain the same authoritative analysis and the source-node/body
  correspondence established by the IR prerequisite.
- [ ] Define a versioned plan tied to capture-local nodes and executable
  edge roles: entry/completion, call/return, loop condition/back edge,
  capture/reader completion and false edges, and protected resolution.
  An SSA block number alone is not a source-shaped consumer contract.
- [ ] Export whole-program signal relevance, including callees and handler
  paths. Distinguish no signal work from unavailable planning information.
- [ ] Map legal acquisition/adjacent attest/direct failed-path replacement
  windows across single-use calls and captures. Receipt remains immediate;
  only EXIT dispatch is deferred.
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
