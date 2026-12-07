title: Single-use capture transposition boundary
date: 2026-12-07

# Single-use capture transposition boundary

During the signal-plan discussion after `6126ac2f`, DG corrected the AI's
example of a single-use function leaving a global tainted for a caller's
attest. The exception concerns captured output, not unresolved named storage.
DG then requested a task with examples in the main backlog:

> a single-use function is the equivalent of that function's body being
> written at the capture site - only what is legal with that transposition
> is the extent of the exemption

The native owner is
[single-use taint escape](../../notes/tasks/bug-single-use-taint-escape.md),
under `notes/tasks/`, not the experiment backlog. It gives legal wrapper
and transposed capture examples, rejected global and slot escapes, an
anonymous capture with the same invalid boundary, and body-local repairs.
It also requires preserving internal use checks: a later attest of captured
stdout cannot authorize an earlier unchecked read inside its producer.

Current DD127 explicitly documents a broader names-outward exception, and
the current compiler admits it. This is recorded as an implementation and
current-rule reconciliation task, not an intentional C++ difference.
The private discussion source's admission and emitted C were observed;
that probe was not linked or executed. No new runtime result is claimed.

The contextual metadata assertion delivered in
[journal 076](076-call-source-and-checkpoint-metadata.md) also relies on
the broader exception. Its measured result is retained as history, but it
does not establish a valid contextual signal requirement under DG's rule.
The active signal owners now state that qualification and require legal
capture/reader/resolution examples. No shared-planner redesign, hidden
function parameter or source/SSA projection architecture was selected.

This recording changes no compiler, runtime, consumer, schema or spec.
The native repair stays backlogged. JSON9 still reports signal planning
unavailable, and the consumer still refuses signals. Work remains on the
integration branch; protected native main and the original/reference
checkouts are unchanged.
