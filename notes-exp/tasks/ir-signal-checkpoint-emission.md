---
title: "Test checkpoint emission against IR signal handling"
status: open
kind: testing
depends:
  - ir-signal-plan-export
gates:
  - "the IR reader and C++ emitter are implemented"
  - "signal-free IR emits no checkpoint calls"
  - "IR with cooperative EXIT signal handling retains the required checkpoints"
  - "all emitted poll paths preserve local publication/adjacent-attest protection without broad RHS deferral"
---

DG requested this future consumer regression test after noticing unnecessary
checkpoints in signal-free hand-written examples. Add it once the transpiler
exists; do not introduce an IR reader or change the current runtime for
this task.

[DD#15](../decisions/DD15-checked-exit-explicit-err.md) adds the runtime's
explicit compiler-owned deferral flag. Native DD128 makes placement inside
protected windows part of this future consumer regression too.

The [signal-plan bridge](ir-signal-plan-export.md) owns implementation,
using the shared compiler plan rather than a second consumer analysis.
DG's [prompt-EXIT direction](../../notes/tasks/uniform-caught-attest-prompt-exit.md)
supersedes treating broad native RHS/recovery deferral as the intended
portable contract. Retain local publication/attest protection and actual
EXIT-entry checking. The first failed-arm operation's dispatch boundary
must be selected before claiming its generated execution is supported.
Exercise actual source -> CLI IR -> emitted C++ -> execution; malformed
IR fixtures supplement, not replace, that chain:

- Signal-free IR containing functions, loops, and commands emits no
  checkpoint calls.
- Signal-free IR containing literal text such as `signal` or
  `rt::checkpoint()` still emits none. Detect actual IR operations and
  generated calls, not matches inside strings or comments.
- IR installing cooperative EXIT signal handling retains checkpoints at
  the required execution boundaries. Include registration inside a called
  function so a top-level-only scan cannot pass.
- A pending EXIT signal during acquisition updates signal state immediately
  and may dispatch at ordinary checkpoints while an RHS remains unpublished;
  completed side effects remain visible. Once the acquired value is
  published, dispatch cannot split it from its legal adjacent attest.
  Cover the selected immediate failure-arm boundary separately, without
  extending deferral through arbitrary recovery helpers. Include a
  single-use stdout wrapper returning into its capture and an attest of
  that captured result, not just two neighboring main statements. Apply the
  [capture-site transposition boundary](../../notes/tasks/bug-single-use-taint-escape.md);
  a function returning unresolved global/slot taint is not a legal fixture.
- Reader conditions and completion, including a false-reader edge, retain
  their actual polls without inventing a successful body attest. Cover
  function-return and external-command/pipeline polls as well as explicit
  checkpoint instructions.
- Ordinary failure and explicit zero/nonzero exit/fail inside a protected window
  retain their own routes; a pending signal cannot turn failure into EXIT.
- Signals received during either terminal handler update their information
  without redispatch or re-entry.
- Unresolved failure states are legal at EXIT when its reads are explicitly
  forced, including scratch. Ordinary handler reads must reject every
  newly exposed unresolved entry; no clean merge or scratch ban substitutes
  for that check.

Consume the whole-program relevance and protected-edge facts exported by
the shared compiler planner, not sash source text, a private taint analysis,
or an unrelated emitter option. The positive case must reject an emitter
that omits every checkpoint; the negative case must reject an emitter
that inserts checkpoints unconditionally.
Also require the placement gate to reject ignored deferral and omitted
post-reader/function-return polls. Assert execution ordering and completed
values as well as generated calls; counting calls cannot prove protection.

This checks calls added to generated code, not `run`'s fixed internal
lifecycle checks. It belongs to the consumer work on the
[current-main roadmap](cpp-current-main-roadmap.md). It does not block the
signal-free first generated slice or ordinary direct runtime fixture runs.
