---
title: "DD#15 - Checked EXIT and explicitly handled ERR"
status: accepted
---

DG directed the original lifecycle migration after native DD128 was
implemented at `09a5bd497cae238b7412ea8357943e541b590c1d`. On 2026-12-01,
[DD#16](DD16-current-main-and-structured-json-ir.md) adopted current main's
later exit/fail and ERR-attempt contracts. This adopts source semantics,
not the native allocator or direct-dispatch implementation.
It supersedes [DD#5](DD05-planned-end-explicit-handling.md). END is removed;
its former body is not automatically equivalent to either new handler.

The runtime's current cause-based exit/fail routing is implemented;
[journal 027](../journal/027-cause-based-exit-and-fail.md) records its controls
and deliberately migrated terminal pair. Fatal fork propagation is implemented
and pinned by [journal 028](../journal/028-fatal-fork-propagation.md).
The November 5 routing in
[journal 022](../journal/022-checked-exit-explicit-err.md) is historical.
The [bounded migration](../tasks/cpp-current-main-runtime-alignment.md)
records the completed first-slice runtime alignment.
Generated handlers and globals are delivered; the narrow generated-ERR
operational-error adapter is recorded in
[journal 067](../journal/067-process-replacement-and-generated-err.md).
[Language completion](../tasks/cpp-language-completion.md) still owns ERR call
attempts; source/runtime signal generation remains separately pending.

## Causes, status, and progression

| Cause | Selected handler |
|---|---|
| Normal fall-through, including a nonzero saved status | EXIT |
| Explicit `exit [N]`, default zero, at every full-integer status | EXIT |
| Cooperative EXIT signal dispatched at a checkpoint | EXIT |
| Explicit `fail [N]`, default one, including zero | ERR |
| Uncaught operational failure | ERR |
| First fatal arithmetic/heap/fork fault in main or EXIT | ERR |
| Caught/suppressed failure followed by continuation | Neither at that point |

Each handler is optional. Absence never substitutes the other handler.
The only progressions are main -> EXIT -> termination, main -> ERR ->
termination, and main -> EXIT -> ERR -> termination.

EXIT retains ordinary checking, including inside called functions and
operand/setup evaluation. Its uncaught failure replaces the incoming
status and enters ERR. Any explicit exit in EXIT or ERR terminates directly.
Explicit fail in EXIT enters ERR; fail in ERR terminates without re-entry.
Successful cleanup preserves the handler's entry status.

Status remains `std::int64_t` through routing and callbacks. Only the
terminating process-status result is reduced to its low byte:
`exit 256` selects EXIT with 256 although its parent sees zero; `fail 0`
selects ERR with zero. Cause is independent of status.
An arithmetic/heap/fork fault in ERR is reported and terminates without retry,
re-entry, an invented result, or a fresh cleanup allocation.
Fork failure uses current native's status 1 and preserves its errno/context
diagnostic. It is not a returned `SetupError`: even inspectable command,
reader, and capture calls unwind instead of allowing continuation.

## C++ seam and actual storage

The existing borrowed-callback pattern extends directly:

```cpp
run(program, body, on_exit, on_error);
run(program, {source_fds...}, body, on_exit, on_error);
```

`nullptr` denotes an absent handler. Shorter forms omit trailing handlers;
the three-argument callback form means EXIT only, not an END alias.
Handlers return void and receive `const Shutdown &`. A body returning
`std::int64_t` supplies its fall-through status; an existing void body
completes with zero. `run` returns the final process byte for `main`.
Callback references and terminal entry allocate nothing.

Source globals use actual process-global backing storage and generated
handler functions, not a copied hypothetical final state. Default static
storage is ready before the body; source initializer expressions execute
inside the protected program entry. Completed writes remain visible;
an interrupted assignment publishes no result.

C++ exceptions unwind owned readers, pipelines, and captures before
dispatch. Consequently a handler cannot reuse the interrupted capture's
borrowed frame. There is no need to port native's linked capture stacks or
nonlocal dispatch. Invoker stdio is restored before each handler, including
a second restoration for EXIT -> ERR. External/raw fork children do not
run their parent's handlers. Generated stages and jobs additionally close
inherited private descriptors and invalidate their copied owners/readers
before source evaluation. Child completion uses `_exit`, never inherited
parent-frame unwinding.

## Bootstrap and descriptor invariants

Compiler-supplied source descriptors must remain reserved independently of
invoker snapshots. The synchronous driver borrows and validates its
initializer-list storage without allocation, then creates the snapshots.
Membership does not require sorting or a heap copy.

If heap failure interrupts snapshot/error construction after metadata is
ready, ERR is attempted with the still-active reservations and unchanged
invoker stdio. The fixture keeps allocation denied through entry before
explicitly recovering resources. Invalid host metadata is not admitted
source; its validation failure does not start a program or handler.

Ordinary channel-initialization failure still runs neither body nor handler;
failed invoker restoration prevents invoking a callback on knowingly wrong
channels. Broken cleanup/signal-handoff guarantees retain the existing
nonallocating fatal policy. ERR is a cleanup opportunity, not a promise to
survive unavailable resources or broken runtime invariants.

## Signals and consumer obligations

`checkpoint(bool deferred = false)` is the current runtime's explicit
dispatch primitive. A true flag defers EXIT dispatch, not signal receipt:
`signum()` still updates. Failure and explicit exit/fail keep their own routes.
Checkpoints during either handler cannot redispatch.

DG's 2026-12-08 [uniform caught-attest and prompt-EXIT direction](../../notes/tasks/uniform-caught-attest-prompt-exit.md)
narrowed the intended protection to publication through legal adjacent
attestation, rather than arbitrary unpublished RHS work or recovery calls.
The native change remains backlogged. Its current broad deferral is an
implementation observation, not a portable requirement.

Failed candidates remain unresolved; ordinary reads need valid reaching
states, while otherwise-legal forced reads remain available, including
scratch in EXIT. No scratch ban or automatic cleanup is introduced.
Preserve shared language checks at actual EXIT entries. DG settled the
immediate failed-arm boundary on 2026-12-10: **the caught attest and its
immediate, call-free failure action
form one dispatch-free unit**. The qualifying action is explicit `fail`,
an uncaught fallback attest, or a legal clean whole-subject replacement.
On primary success, the unit ends with the attest. On failure, no pending
EXIT signal may dispatch before the qualifying action completes. A successful
fallback establishes its own predicate; fail or a failed uncaught fallback
takes ERR without being displaced by the pending signal.

Resume ordinary permitted dispatch after the unit, before later logging or
arbitrary recovery. A helper-bearing replacement RHS or failure operand is
not protected merely by being the first statement. No failure action is
mandatory: without a qualifying action, protection ends with the verdict and
ordinary EXIT-entry/read checks apply to the unresolved candidate. Const and
scratch remain immutable, with otherwise-legal `:!` still available in EXIT.
This selects local dispatch semantics, not an operand grammar, runtime ABI,
native schedule, or hard latency guarantee. Native enforcement and generated
signal support remain pending under their existing owners.

Under [DD16's validated-IR boundary](DD16-current-main-and-structured-json-ir.md#validated-ir-boundary-clarified-2026-12-09),
source structure and reusable runtime behavior determine C++ signal handling.
The current low-level execute/read/capture APIs leave polling to callers;
that allocation of work is not a permanent constraint on source adapters.
Put operation-specific behavior in libraries/runtime, with necessary
source-structural glue at functions/loops. Preserve single-use output return,
reader condition/false/completion and function-return semantics without
replaying native instruction edges or guessing taint dynamically.
Signal-free generated code must not acquire unconditional checkpoint clutter; the
[future regression task](../tasks/ir-signal-checkpoint-emission.md) covers
both conditional emission and protected placement.

Source function definitions are legal only directly in the program's
top-level statement list, never in either handler or another nested scope.
Generated C++ callbacks/lambdas are implementation machinery, not nested
source definitions.

ERR uses the current native DD136 owned call-attempt and explicit best-effort
rules, not inherited unchecked execution. The ordinary rule that discarding
a function's returned result does not uncheck its body remains. A legal
ERR-owned recovery attempt is a distinct boundary, including the operation's
applicable operands/callees/setup. Incoming bindings potentially tainted
anywhere in main/EXIT require `:!`; they cannot be blessed by a late attest
or unrelated overwrite. Genuinely fresh ERR input retains its adjacent caught-attest
opportunity. The shared frontend already owns those source checks. The consumer
translates its admitted subset and refuses ERR attempt/best-effort markers;
it does not duplicate the frontend's taint or flow analysis.

An unhandled operational exception in a hand-written host ERR callback still
escapes the C++ caller, rather than receiving implicit catch-and-continue.
Generated ERR bodies instead use a narrow source adapter for CommandError,
SetupError, regex errors and string-capacity errors. It reports once and
terminates with the failure status; it neither re-enters ERR nor resumes
interrupted code. Private terminal/fatal requests remain lifecycle-owned.
Source process-replacement errors also terminate directly from ERR.
This adapter fixes an escaping-exception/SIGABRT mismatch, not an ERR-owned
recovery attempt or a change to the hand-written callback API.

The integration producer's JSON9 has nullable `exit` and `err` bodies,
preserving the distinction between an empty handler and absence. The
independent consumer emits both as private callbacks over actual globals.
The first generated slice and admitted general captures are delivered;
source/runtime signals and ERR recovery attempts retain their later owners.
