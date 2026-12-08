title: Uniform caught-attest and prompt EXIT handoff
date: 2026-12-08

# Uniform caught-attest and prompt EXIT handoff

DG directed the uniform caught-attest and prompt-EXIT work into the main
native backlog, then requested continuation of the transpiler with that
understanding. The AI recorded
[the native owner](../../notes/tasks/uniform-caught-attest-prompt-exit.md)
with examples, implementation obligations and the still-open immediate
failure-arm dispatch boundary.

The intended flow rule does not require an otherwise-unused failed candidate
to be resolved. Successful paths permit normal reads; failed paths retain
unresolved taint and can use the existing explicit per-read escape. The rule
is uniform across ordinary, const and scratch subjects. Immutable values
remain immutable, and adjacency, function ownership and regex proof remain
separate obligations. DD121 R2 and DD132's deliberately lexical scratch
restriction require reconciliation when the native change is implemented.

EXIT needs no new storage class, scratch prohibition or runtime taint flags.
Its existing incoming-use contract applies at normal completion, explicit
exit and actual signal dispatch points. The native source and SSA analyses
already connect these states to handler requirements. The changed flow must
not fabricate a clean merge.

Prompt EXIT also requires narrowing the current planner: unpublished RHS
work and arbitrary recovery calls are not protected simply because a later
attest will resolve a value. Publication through the legal adjacent attest
remains dispatch-free. Whether that interval includes the first immediate,
call-free failure action remains a genuine open boundary, not a consequence
of permitting forced reads.

The existing uncommitted preparation-fixture correction is retained: its
single-use wrapper emits stdout instead of exporting unresolved global
storage. The receiver is attested outside the capture. Previous focused
preparation checks and no-signal native/C executions established that this
legal program still has contextual protection under today's broad planner.
Those are prior measurements, not newly run signal-timing evidence.

The experiment's signal implementation/regression owners and both status
pointers now distinguish intended prompt behavior from current native
placement. Native implementation remains backlogged. Portable export and
generated signal capability are not claimed complete by this recording.
