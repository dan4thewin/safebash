title: Uniform caught-attest flow and prompt signal EXIT
status: open
priority: P2
kind: compiler
component: [sash]
depends: []
gates:
  - "ordinary, const and scratch subjects share path-sensitive caught-attest read safety"
  - "failed candidates remain unresolved; permitted :! reads do not clean their subjects"
  - "EXIT requirements are checked at every actual completion, explicit-exit and signal entry"
  - "signal dispatch does not wait through arbitrary unpublished RHS or recovery calls"
  - "publication through the legal adjacent attest remains dispatch-free"
  - "the caught attest and its immediate call-free failure action form one dispatch-free unit"
  - "real CLI native/C before and reversion controls pin flow, placement and failure precedence"

## Direction and scope, 2026-12-08

After discussing a uniform caught-attest rule with all otherwise-legal `:!`
reads allowed, DG directed:

> add this to the main backlog, then resume the transpiler work with this
> understanding

This task belongs to the native compiler backlog. The C++ signal bridge
continues against the intended direction rather than treating current broad
native deferral as a necessary language contract. The native change remains
pending; DG selected the immediate failure-action boundary below on December 10.

Use one flow rule for ordinary, const and immutable scratch subjects:

- Successful legal attestation supplies its normal permission.
- Failed caught attestation preserves the candidate and its unresolved taint.
  A no-else or falling-through failure is not itself an error merely because
  the subject remains unresolved.
- Check every ordinary use against the states that can reach it. A value
  used only on the successful path needs no special unused-afterward
  exemption, mandatory failure action or whole-program liveness census.
- Permit explicit forced reads outside that path, including in EXIT.
  `:!` authorizes that read; it does not resolve the source binding.
- Apply the same flow rule after a construct: if every continuing path
  resolves the subject, later ordinary uses can be valid. A failed arm that
  terminates contributes no ordinary continuation.

This replaces DD121 R2's unconditional continuing-path resolution obligation
and DD132's scratch-only exception and lexical no-export restriction. It
does not weaken value immutability, acquisition/attest adjacency, function
taint ownership, received-taint restrictions or independent regex proof.
In particular, the per-read taint escape does not manufacture `r?` proof or
retire the separate regex-pattern restrictions.

Mutable subjects retain legal direct failed-path whole-subject replacement.
Const and scratch cannot be overwritten; an uncaught fallback attest or an
explicit `fail` can supply resolution or termination when required. A
fallback establishes its own predicate, not the first predicate. An
unrelated later literal overwrite still does not discharge outstanding taint.

## Examples under the intended rule

These are required outcomes for the future change, not claims of current
native acceptance.

Success-only ordinary use needs no failure arm:

```sash
str value=$(- getenv VALUE)
if attest value [[ $value == accepted ]] {
    echo "$value"
}
```

Appending `echo "$value"` rejects because the failed path reaches it
unresolved. Appending `echo "${value:!}"` is an explicit permitted read.
The same distinction applies to a scratch subject such as `_value`.

A terminal failed arm permits subsequent ordinary main-code use:

```sash
str value=$(- getenv VALUE)
if attest value [[ $value == accepted ]] {
    :
} else {
    fail
}
echo "$value"
```

This applies to scratch too; the permission is no longer confined lexically
to the caught success arm. Under the December 10 ruling, a pending signal
cannot enter EXIT between the failed verdict and this immediate `fail`.
That path takes ERR instead; other actual EXIT entries still need checking.

EXIT can deliberately inspect an unresolved candidate:

```sash
str value=$(- getenv VALUE)
if attest value [[ $value == accepted ]] {
    echo "$value"
}
EXIT { echo "${value:!}" }
```

Replacing the EXIT read with `"$value"` rejects: even without signals,
normal completion can enter EXIT after the failed attest. Entering EXIT
neither cleans the binding nor makes an attest of inherited input adjacent.
Fresh handler-owned acquisitions retain their own legal validation.

## Prompt signal dispatch

FLAG remains the author's user-timed signal mechanism. EXIT should dispatch
at the next permitted runtime-safe checkpoint, not wait through additional
user calls merely because an eventual capture or failed-attest recovery
will resolve a value.

Retain the existing dispatch-free interval from publication of the acquired
value through its legal adjacent attest, including the immediate failure
action defined below. Signal receipt remains immediate; deferred checkpoint
calls may exist without dispatching. The existing publication/attest
protection is not a newly discovered missing guarantee.

Do not extend protection backwards over arbitrary unpublished RHS work or
forwards through arbitrary recovery calls. Ordinary interrupted assignment
has not published its RHS; completed effects on other globals remain real.
Scratch construction instead starts its new instance at its construction
boundary and cannot revive an expired prior instance. Reader writes and
completion/status handling need their actual publication boundaries, not a
blanket old-value or rollback assumption.

The legal contextual fixture in `sash/src/lib.rs` now uses:

```sash
int visits=0
str value
fn pulse { (( visits += 1 )) }
fn bridge { pulse }
fn load { bridge; /bin/echo payload }
signal 10 EXIT
value=$(load)
attest value [[ $value == payload ]]
bridge
EXIT { echo "$visits $value" }
```

Current native planning protects the nested `bridge` visit while building
the unpublished RHS, but not the later visit. That is evidence of today's
broad planner, not a requirement to preserve contextual deferral in C++.
The attest is uncaught: reforming caught failure arms alone cannot remove
this contextual difference.

### Selected boundary: immediate failure action, 2026-12-10

After comparing release immediately after the verdict with protection of
the first call-free failure action, DG selected the latter:

> 2 - treat the immediate failure action as a unit with the attest

The caught attest and its immediate, call-free failure action form one
dispatch-free unit. The qualifying action is explicit `fail`, an uncaught
fallback attest, or a legal clean whole-subject replacement. A pending
EXIT signal cannot dispatch between the failed verdict and completion of
that action. This applies uniformly to otherwise-legal caught-attest forms,
not only scratch.

On primary success, protection ends with the attest. On failure, a successful
fallback establishes its own predicate, not the original one; a completed
legal replacement supplies the replacement value. Ordinary permitted dispatch
resumes after the unit, before subsequent logging or arbitrary recovery work.
Explicit `fail` or a failed uncaught fallback takes ERR; a pending EXIT signal
cannot override that route. Ordinary failures and explicit exit/fail are
never deferred by the unit.

The rule does not require a failure action. If none qualifies, protection
ends with the verdict and the unresolved state remains subject to ordinary
use and actual EXIT-entry checks. Otherwise-legal `:!` reads remain available,
including scratch in EXIT. Const and scratch still cannot be overwritten.

A first source statement is not necessarily an immediate, call-free action:
`value=$(recover)` executes user code before replacement, and an explicit
failure operand can also call a helper. Such work does not inherit protection
merely because it appears first or eventually resolves the subject. No new
operand grammar, broad RHS/recovery deferral, or runtime taint flags are
selected. Dispatch-free means cooperative EXIT dispatch is excluded from
this local unit, not that receipt is blocked, effects roll back, or a hard
dispatch-latency bound is promised.

## Existing machinery and delivery obligations

`validate.rs::check_caught_resolution` currently rejects unresolved ordinary
no-else/falling-through cases and explicitly filters scratch out.
`handler_requirements` and `check_signal_entries` already connect EXIT's
requirements to actual input states. `ssa_taint::signal_entries` and
`terminal_states` use the installed shared checkpoint plan; `signals.rs`
currently carries waiting/resolving guards across the broader regions.

- Reconcile DD121, DD128, DD132 and signal descriptions in DD56, with clear
  implemented-versus-pending boundaries. Keep historical measurements.
- Preserve failed-path taint through lowering, merges and the SSA backstop;
  no default replacement, fabricated clean retag or lifetime-wide deferral.
- Check explicit exits, normal completion and every newly exposed signal
  entry. Include transitive helpers, collection slots, protected readers,
  repeated scratch construction and actual completed global writes.
- Keep EXIT's existing contract, generated handlers and real global storage.
  No scratch prohibition, runtime per-value taint flags, or second consumer
  taint analysis is needed.
- Preserve ordinary failure and explicit exit/fail routing, signal receipt,
  pending-request semantics, handler non-reentry and child ownership.
  Resource cleanup and blocking-operation latency remain separate concerns.
- Pin the selected failure unit for fail, successful/failed uncaught fallback
  attest and legal replacement; prove both no intermediate dispatch and resumed
  dispatch before later work. Cover no-action paths and helper-bearing operands
  without extending protection or losing their actual EXIT incoming states.
- Measure affected specs, use fresh identities for changed contracts, and
  prove both normal flow and actual signal timing with deterministic controls.
  A run without delivered signals proves neither latency nor protection.
- Coordinate the [portable plan](../../notes-exp/tasks/ir-signal-plan-export.md)
  and [generated execution](../../notes-exp/tasks/ir-signal-checkpoint-emission.md).
  Keep unavailable planning distinct from no signal work.

~~The [single-use transposition repair](bug-single-use-taint-escape.md) remains
a separate native owner.~~ The [single-use transposition
repair](bug-single-use-taint-escape.md) landed on 2026-12-14 (journal 718):
no function's own taint leaves through a global or slot. This change grants
no new named-storage escape.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: DG directed this on 2026-12-08 and selected the
immediate failure-action unit on 2026-12-10; status.md:147-151 says "settled,
not implemented", and journal 694 says the owner remains open. `str value=$(-
getenv VALUE); if attest value [[ $value == accepted ]] { echo "$value" }` is
still SB5089, with or without a trailing `${value:!}`. DD121, DD128 R10 and
DD132 R5-R6 still state the superseded rule; reconciling them is in scope.
Anchors: check_caught_resolution (validate.rs:8160), check_signal_entries
(5456), handler_requirements (5600), ssa_taint::signal_entries (302) and
terminal_states (315). The filed kind was work.
