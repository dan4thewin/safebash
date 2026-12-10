title: Attest and immediate failure action as one dispatch unit
date: 2026-12-10

# Attest and immediate failure action as one dispatch unit

DG asked for the outstanding transpiler decision after reviewing the remaining
roadmap. The AI presented two boundaries: permit pending EXIT dispatch directly
after a caught verdict, or protect the immediate call-free failure action with
the attest. DG selected the latter:

> 2 - treat the immediate failure action as a unit with the attest

## Selected contract

The caught attest and its immediate call-free `fail`, uncaught fallback attest,
or legal clean whole-subject replacement form one dispatch-free unit. A pending
EXIT signal cannot intervene between the failed verdict and completion of that
action. On primary success, the unit ends with the attest.

A successful fallback establishes its own predicate, not the original one.
Explicit fail or a failed uncaught fallback takes ERR; pending EXIT cannot
override it. Ordinary failures and explicit exit/fail retain their routes.
After the unit, ordinary permitted dispatch resumes before later logging or
arbitrary recovery. Signal receipt is not blocked; this is not asynchronous
handler execution, a hard latency bound, or transactional rollback.

The [uniform caught-attest rule](../../notes/tasks/uniform-caught-attest-prompt-exit.md)
is unchanged: a failure action is not mandatory, rejected candidates retain
unresolved taint, and every ordinary read needs valid reaching states.
Otherwise-legal `:!` reads remain available, including scratch in EXIT.
Const and scratch remain immutable; a replacement cannot overwrite them.
Without a qualifying action, protection ends with the verdict and actual
EXIT entries must account for the unresolved state.

"First statement" alone is insufficient. `value=$(recover)` executes a helper
before replacement, and failure operands may also call helpers. Such work does
not inherit protection merely because it eventually resolves the candidate.
The existing publication-to-adjacent-attest protection remains; broad native
unpublished-RHS/recovery deferral is not the portable contract.

## Ownership and scope

[DD15](../decisions/DD15-checked-exit-explicit-err.md#signals-and-consumer-obligations)
records the policy, with [DD16](../decisions/DD16-current-main-and-structured-json-ir.md)
and contributor guidance reconciled in place. The existing native backlog
owner keeps uniform flow, native timing and companion-DD reconciliation.
The [source/runtime signal owner](../tasks/ir-signal-plan-export.md) and its
[execution regression owner](../tasks/ir-signal-checkpoint-emission.md) now
require the selected unit, failure precedence, resumed dispatch and no
over-deferral through helpers or no-action paths. The current inventory and
both status records no longer present this boundary as undecided.

This is a record-only increment on `cpp-current-main-integration`, following
`1731affd`. No compiler, runtime, consumer, schema or test implementation changes.
JSON9 still marks signal planning unavailable and generated signals still refuse.
The upstream producer supplies legal validated IR; no consumer-private taint
checker, native poll replay, new operand grammar or runtime ABI was selected.
Native enforcement, generated signal support and ERR attempts remain queued.
Core language and collections/filesystems remain the implementation focus;
main adoption and the independent trace track are separate.

The accepted Map/Keys execution evidence in
[journal 093](093-map-pairs-and-keys.md) remains the implementation baseline.
This recording does not claim a new native/C++ execution, platform or coverage
campaign.

## Record validation

The inventory and its omission controls pass. Its delta is exactly three prose
fields; operation capabilities, evidence and ownership are unchanged. All 323
Rust citation occurrences (257 distinct) resolve. Nine Markdown records render,
275 local links and 14 anchors resolve, and task dispositions/dependencies and
the managed native status block are preserved.

No new native/C++ execution or coverage campaign is needed for this record-only
increment; the prior accepted implementation evidence remains separate.
