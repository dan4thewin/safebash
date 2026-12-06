---
title: "DD#14 - Temporary redirections and invoker channels"
status: accepted
---

DG authorized the temporary-redirection trial after clarifying compiler
ownership of descriptor metadata: mirror semantic source descriptors and
channel setup, and expose compiler choices in the IR where necessary.
The AI implemented the original runtime-first slice without changing the
producer or its protected proposal. Subsequent generated support follows
DD16; persistent descriptors, lazy targets and process replacement are
recorded below.

## Compiler/runtime seam

The native producer retains each redirect's descriptor, operator and target.
Its compiler also computes script-referenced descriptor numbers from
redirect destinations, duplication sources, and `close` operands, including
references in functions, captures, and terminal handlers, and supplies that set to its
runtime. An omitted redirect fd is an operator default, not a private
channel identity.

Private pipe, backup, capture, and diagnostic copies are allocated by the
runtime/OS. Native's minimum-100 allocation floor does not assign fixed
channel numbers. This target need not reproduce those private numbers or
export them in the IR.

The C++ entry forms are:

```cpp
run(program, {source_fds...}, body);
run(program, {source_fds...}, body, on_exit, on_error);
```

The old forms delegate with an empty explicit set. Standard descriptors
0/1/2 are always reserved. As updated by
[DD#15](DD15-checked-exit-explicit-err.md), the synchronous driver borrows
and validates the supplied initializer-list storage without allocating.
Membership ignores duplicate entries and needs no sorting. The reservation
scope outlives invoker snapshot failure and both handlers. Private allocation
skips every active reserved number, including originally closed ones.
A late reservation conflicting with a still-owned private descriptor is
an explicit setup error rather than permission to overwrite it.

JSON9 exports this already-computed set; the generated driver passes it
to `run` without duplicating compiler analysis. The original runtime trial
introduced no producer or consumer implementation.

## Temporary scope API

Owned `Redirect` values have these factories:

```cpp
Redirect::read(path, fd = 0);
Redirect::write(path, fd = 1);
Redirect::append(path, fd = 1);
Redirect::read_write(path, fd = 0);
Redirect::duplicate(destination, source);
```

Duplication is destination first, matching `2>&1` as `(2, 1)`. Both native
duplication directions use the same primitive after the destination is
resolved. Paths retain counted bytes until the OS boundary.

`redirected({specifications...}, void_body)` gives a command/function call
or ordinary C++ block temporary descriptor bindings. Results remain
ordinary caller-owned variables, as in the existing capture/reader APIs.
The callback introduces no source function, persistent redirect, or hidden
checkpoint. The consumer follows DD16's arguments-first rule, then evaluates
and applies one attached target at a time. The runtime receives already-owned
paths; native timing observations are not translation instructions.

Specifications apply left to right: output then `2>&1` merges stderr into
the new output, while `2>&1` then output preserves stderr's earlier channel.
Nested scopes restore their immediate caller's bindings.

Input opens existing files. Output creates/truncates; append creates/appends;
read-write creates without truncation. Creation uses 0666 filtered by umask,
and temporary owned opens are close-on-exec. Installed source descriptors
inherit ordinary dup2 semantics, including self-duplication.

## Failure and restoration

All destination/source metadata, operation tags, and NUL-bearing paths
are checked before file effects. Every unique destination is snapshotted
before applying any redirect. Missing metadata is an explicit setup error.
Private opens cannot steal another source slot.

Normal completion and body unwinding restore descriptor identity, original
closed state, and fd flags. Partial setup runs no body and restores earlier
bindings; it does not undo truncation or completed writes. Snapshot allocation
failure occurs before effects. Ordinary completion reports `SetupError`;
failed unwind restoration retains the existing nonallocating fatal cleanup
policy. Restore attempts cover all snapshots and retain the first error.
Ordinary owned close is not blindly retried.

The AI used named owners for fallible pipe relocation and directly initialized
invoker snapshot members. On the used GCC toolchain, fallible aggregate
initialization leaked an earlier owner when a later operation threw,
leaving a stale intrusive ownership entry. Both partial-construction shapes
are now exercised through real descriptor exhaustion.

## Invoker channels

After installing metadata, `run` saves invoker stdin/stdout/stderr.
Runtime diagnostics and fatal cleanup use saved invoker stderr throughout
temporary redirections, following native DD#120's channel rule.
A closed original stderr never falls back to a temporary command file.

Invoker channels are restored before EXIT or ERR and again on EXIT -> ERR.
Ordinary failed channel initialization runs neither body nor handler;
failed invoker restoration prevents the selected callback.
DD#15 adds an allocation-free attempt at ERR on heap failure after source
metadata is ready, without losing the descriptor reservations.
Its checked EXIT/explicit ERR routing replaces the old END contract.

## Persistent descriptors and source close

The current-main process increment adds checked `redirect_permanently` and
inspectable `try_redirect_permanently` over the same owned `Redirect` values.
A nonempty list requires active program channels. Snapshot every destination,
apply the whole ordered list, construct all three replacement invoker
snapshots, then publish them and keep the new descriptor bindings.
Replacement construction is fallible; publication uses only noexcept swaps
of stored fd values, preserving intrusive ownership nodes.

Failure restores the prior descriptors, closed state and flags, not earlier
file effects. A successful nonempty list rebinds saved stdin/stdout/stderr,
including later diagnostics, EXIT/ERR restoration and final driver cleanup.
Rebinding after a prior restoration invalidates that completed-restoration
state. Enclosing temporary scopes still restore their own descriptors without
undoing the invoker rebinding.

`try_close` returns operational status 0/1 with a labelled diagnostic;
`close` checks it. A source fd must be reserved, including when closed.
Close performs one OS close without retry and leaves saved invoker channels
unchanged. Empty persistent exec likewise succeeds without rebinding.

Generated `close` retains checked, condition, discard and status-forwarding
contexts. Generated persistent setup failure is status 1; source `- exec`
still checks setup, unlike `- close`. Conditions and negation can handle it.
This preserves current native behavior rather than adopting the separately
pending general file-recovery policy.

[Journal 065](../journal/065-persistent-descriptors.md) records execution,
resource and independent regression evidence for the original transaction.

The lazy `RedirectStep` overload declares each destination before effects,
allowing every destination to be snapshotted first. Each callback then
evaluates its target immediately before application. Require its returned
destination to match the declaration. Callback exceptions remain outside the
setup catch: they restore descriptors but cannot become handled setup errors.
Supported arithmetic targets are admitted; general captures/slurps still
refuse. No ordinary-command timing table is needed.
[Journal 066](../journal/066-ordered-redirects-and-exec-targets.md) records
this extension and JSON9's resolved exec-target handoff.

## Command-bearing replacement

General replacement uses the retained absolute, NUL-free target and preserves
the current PID, including through separately rendered functions and child
bodies. It does not commit a persistent descriptor transaction. Its attached
redirects nest temporary single-step scopes, retaining arguments before
sequential target evaluation/application. Failed setup restores descriptors,
preserves earlier file effects and skips later targets and the replacement.

Compatible conditions, negation, logical handling and return forwarding can
consume setup status 1; source discard still checks it. Native's forwarded
setup failure incorrectly enters ERR. DG directed keeping C++ forwarding and
[backlogging the native repair](../../notes/tasks/bug-return-exec-redirect-setup-aborts.md).
Actual replacement failure remains terminal: source argv/NUL errors use 1,
exec syscall errors use 127. Neither can become a returned command result.
Replacement does not rebind saved invoker channels.
[Journal 067](../journal/067-process-replacement-and-generated-err.md)
records the implementation and independent controls.

Public wait, generated stages and jobs are already delivered by the
[process owner](../tasks/cpp-process-reader-emission.md). That owner remains
open for general captures and real compiler-managed buffer transport;
runtime APIs alone do not grant wider source admission.
