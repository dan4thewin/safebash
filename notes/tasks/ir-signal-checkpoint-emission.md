title: "Prove source/runtime signal handling and local protection"
status: open
kind: tooling
component: [sash-cpp]
rc: post
depends:
  - ir-signal-plan-export
gates:
  - "the IR reader and C++ emitter are implemented"
  - "signal-free IR emits no checkpoint calls"
  - "source-shaped C++ and runtime helpers implement cooperative EXIT without native poll metadata"
  - "all emitted poll paths preserve local publication/adjacent-attest protection without broad RHS deferral"
  - "a caught attest and its immediate call-free failure action are one dispatch-free unit, followed by ordinary permitted dispatch"
original-path: "notes-exp/tasks/ir-signal-checkpoint-emission.md"

**Adoption context (2026-12-17).** This task keeps its recorded disposition
and owns the same component work in `notes/tasks/`. [Journal 724](../journal/724-cpp-main-adoption.md)
records main integration and successful IR10 acceptance. Measurements
below are historical, not renewed acceptance. [DD139](../decisions/DD139-capture-single-producer.md)
supersedes anonymous-capture requirements; its isolated `$(exec f)` ~~remains
pending under capture-exec-fork~~ is native since
[capture-exec-fork](capture-exec-fork.md) (journal 725). JSON11 lists it in
`isolated_captures`; the C++ consumer refuses it until
[cpp-language-completion](cpp-language-completion.md) delivers it.

DG requested this regression after noticing unnecessary checkpoints in
signal-free hand-written examples. The transpiler now exists; generated
signal support remains pending. Reuse its real reader/emitter and the
implementation owner's runtime support rather than building another path.

[DD#140.15](../decisions/DD140.15-checked-exit-explicit-err.md) supplies the runtime's
explicit deferral primitive. Its current caller-placed usage is not a
requirement to reproduce native polling or keep operation-specific behavior
out of the runtime.

The [source/runtime signal owner](ir-signal-plan-export.md) owns implementation
under [DD#140.16's validated-IR boundary](../decisions/DD140.16-current-main-and-structured-json-ir.md#validated-ir-boundary-clarified-2026-12-09),
using shared language facts rather than native execution records or a
second consumer taint analysis.
DG's [prompt-EXIT direction](uniform-caught-attest-prompt-exit.md)
supersedes treating broad native RHS/recovery deferral as the intended
portable contract. Retain local publication/attest protection and actual
EXIT-entry checking. DG selected the immediate call-free failure action as
part of the attest's dispatch-free unit on December 10; prove that boundary
before claiming its generated execution is supported.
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
  Include a single-use stdout wrapper returning into its capture and an attest of
  that captured result, not just two neighboring main statements. Apply the
  [capture-site transposition boundary](bug-single-use-taint-escape.md);
  a function returning unresolved global/slot taint is not a legal fixture.
- With a pending EXIT signal, a failed caught attest and its immediate
  call-free `fail`, uncaught fallback attest, or legal clean whole-subject
  replacement cannot be split by dispatch. Cover primary success, successful
  fallback with its own predicate, failed uncaught fallback and `fail 0`
  as well as nonzero fail. The failure routes take ERR, never pending EXIT.
- After successful resolution, permit dispatch before later logging or
  recovery. Do not protect helper-bearing replacement RHSs/failure operands
  just because they are first, or no-action/falling-through failed paths.
  Check their actual unresolved EXIT entries instead. Include ordinary,
  const and scratch subjects without permitting immutable replacement.
- Reader conditions and completion, including a false-reader edge, retain
  their actual polls without inventing a successful body attest. Cover
  function-return and external-command/pipeline boundaries whether their
  behavior is library-owned or needs source-structural glue.
- Ordinary failure and explicit zero/nonzero exit/fail inside a protected window
  retain their own routes; a pending signal cannot turn failure into EXIT.
- Signals received during either terminal handler update their information
  without redispatch or re-entry.
- Unresolved failure states are legal at EXIT when its reads are explicitly
  forced, including scratch. Ordinary handler reads must reject every
  newly exposed unresolved entry; no clean merge or scratch ban substitutes
  for that check.

Use actual parsed operations and shared language facts, not keyword matching,
native block/instruction visits, a private taint analysis or an unrelated
emitter option. The positive case must reject removal of required dispatch
from either generated glue or runtime helpers; the negative case must reject
unconditional generated checkpoint clutter in signal-free programs.
Also require the placement gate to reject dispatch between a failed verdict
and its qualifying action, deferral beyond that unit into recovery work,
ignored publication/attest protection and omitted post-reader/function-return
dispatch. Assert execution ordering and completed values as well as generated
calls; counting calls cannot prove
protection. The upstream producer may use native lowering to generate and
validate the input IR; native-free production is not an acceptance gate.

The signal-free call-count assertion excludes `run`'s fixed internal lifecycle
checks; execution controls cover both generated glue and runtime behavior.
This belongs to the consumer work on the
[current-main roadmap](cpp-current-main-roadmap.md). It does not block the
signal-free first generated slice or ordinary direct runtime fixture runs.
