# First-class C-style loops and their continuation edge

**2026-12-01.** DG's accepted DD16 requires readable source structure rather
than a consumer reconstructing loops from lowered shapes. The AI implemented
the first bounded part of the shared-facts owner after `96a24f11`.
All work remains on `cpp-current-main-integration`; native main and the
original experiment checkout are preserved.

## Retention exposed a real bug

The parser formerly translated `for ((init; condition; update))` into an
initialization group and a while loop with update appended to its body.
An ordinary while continuation jumps to the header, so `continue` skipped
the appended update. A bounded original-compiler control prints `0 6`,
where the corresponding fall-through control prints the correct `3 3`.
This is not a new Bash-compatibility requirement: it is the ordinary
meaning of the C-style loop already selected for the generated slice.

`StmtKind::CFor` now holds four separate statement lists: initialization,
condition, update, and body. Each header clause still uses the existing
arithmetic parser and normalization. Omitted clauses remain empty in the
source tree; no synthetic true is presented as authored condition text.
The old `GroupOrigin::CStyleFor` disappears.

The AI chose a borrowed `LoopParts` executable view shared by `While` and
`CFor`, rather than a second loop lowerer or duplicated updates at continue
sites. It supplies true for an omitted condition only when execution needs
it. Initialization runs once before entering the new loop's control context.
Condition, body and update retain that loop's control context, with the
existing function/capture barriers.

The shared lowerer gives a nonempty update its own destination. Fall-through
and all continues targeting this loop arrive there, their SSA versions join,
and update then feeds the next header test. Breaks and transfers out bypass
it. Existing counted-target/clamping and reader cleanup are reused.
Loops create no scope, and C-style loops do not become parent pipe readers.

## Every pass sees the same four sections

Canonical immutable and mutable structural walks visit initialization,
condition, body, then update. Expression/arithmetic/capture walks compose
with those bodies; no exporter-private walk was added. Binding, scratch,
typing, validation, result classification and lowering exhaustively admit
the new variant. Header-created locals retain the enclosing body's lifetime,
including fresh initialization on a later call.

Taint analysis uses the same executable view and its existing uncapped
fixed point. It merges actual continuation deposits with body fall-through
before analyzing update. `None` means no continuation edge; `Some(empty)`
means a real edge carrying no taint. Treating those as interchangeable
would analyze an update no execution can reach.

This exposed a coupled false refusal: a dead `continue` following `break`
was still deposited as a live edge. A taint-producing update then polluted
the following read even though it never ran. `record_loop_exit` now respects
the existing flow-liveness bit, while preserving the later invalid-count
diagnostic. The original compiler refuses `cforir.18` with located SB5020;
the repaired program prints `[]`.

## Interim artifact, not the JSON delivery

The inert Janet schema advances from 4 to **5**. Its C-style node contains
`:init`, `:condition`, `:update`, and `:body`, including genuine empty header
clauses. Both stdout emission and embedded/extracted artifacts use this
schema. Existing handler, compound-update and best-effort fields remain.

DD68 records the execution/continuation rule; DD104 records this intermediate
schema. The future incompatible JSON producer must use the next unused
version. No shared identity/fact aggregate, JSON producer, or Rust consumer
is claimed here. The inventory remains 57 operation families and 192 source
tokens: `stmt:CFor` replaces the retired group-origin token.

## Evidence that separates the mechanisms

`control_flow.sh` grows from 145 to 163 checks per mode. Eighteen new checks
cover ordinary/nested/counted continuation, omitted clauses, condition
preludes and header helpers, skipped updates on break/return/termination,
scope freshness, reader cleanup, both taint layers, and unreachable flow.
Native-only `cforir.17` replaces the old desugared-shape check `104.8` in
`misc.sh`; its C-mode skip is retained. The other artifact/version checks
keep their identities and assertions.

The frozen original fails exactly eleven new source cases in each mode:
`cforir.1-.5`, `.7`, `.12-.15`, and `.18`. It fails the new artifact shape
and the two expected schema-version assertions in native `misc.sh`.
The repaired compiler passes every focused file and the full gate.
Preservation cases are not misreported as original failures.

Five independent reversions distinguish the implementation responsibilities:

| Reversion | Actual failing assertions |
|---|---|
| Continue targets header instead of update | `.1-.5`, `.7`, `.12-.15`, both modes |
| Omit the update-entry SSA merge | `.19`, both modes |
| Omit frontend update taint analysis | `.11`, both modes, including `--emit-ir` refusal |
| Deposit an unreachable continue | `.18`, both modes |
| Omit update from the mutable structural walk | The direct immutable/mutable walker invariant |

The merge control took a correction. Ordinary stride-output fixtures, both
global and function-local, remained green without the SSA merge. They did
not prove SSA correspondence. A conditional continue carrying tainted text
into an update helper does: with only frontend taint disabled, the correct
SSA backstop refuses, while the missing-merge compiler accepts. `cforir.19`
pins that distinction. Its frozen-original run is a preservation, not a
before failure. The temporary local-stride fixture was removed.

The walker test compares actual section/capture addresses and traversal
order across APIs, rather than duplicating a source-output assertion.
Removing one update section demonstrably fails that invariant.
All reversions were restored, and the release compiler was byte-identical
to the protected positive compiler before the publication-only refactor below.

The predicted ordinary gate passes:

```text
NEW=38 FLIPS=0 RETIRED=2 TOTAL=13678 SKIPS=13
rowids 7841684-7855361
native 6968 passing
C      6697 passing + 13 existing skips
total  13665 passing, zero failures
```

Only `native:104.8` and `c:104.8` retire. All retained statuses are unchanged;
there are no ghosts, duplicate identities or plan mismatches. The sweep
takes 370 seconds. `mk test` passes 241 compiler, 27 converter and 20 expand
tests, along with the C helper tests. Formatting, Clippy, totality, the
static gate and inventory omission controls pass.

The first normal commit hook rejected two touched validator functions under
the existing complexity rubric. The AI extracted the group-status walk and
if/elif predicate marking without changing their order or semantics.
`check_dq_stmt` changes from cc 11 / cognitive 3 to 10 / 1;
`collect_predicate_uses_stmt` from 10 / 6 to 9 / 4. Both small helpers are
2 / 1. No threshold or bypass changes.

The final source passes a new ordinary gate with `NEW=0 FLIPS=0 RETIRED=0`,
the same 13678 total and 13 skips, at rowids **7855362-7869039**.
That sweep also takes 370 seconds. Exact comparison with the saved pre-unit
sweep confirms only `cforir.1-.19` in each mode were added and only `104.8`
in each mode retired; every retained status is unchanged. The final source
and compiler receive separate identity snapshots, preserving the original
positive and reversion evidence.

Evidence is in the session's `cpp-ir-facts-20261201` cohort: original and
positive compiler/source snapshots, exact TAP/TSV controls, reversion logs,
the complete gate log, and appended harness xtraces. Runtime and both locks
are unchanged. No fresh coverage, ARM/QEMU or Apple campaign was run.

## Next boundary

The first three source-retention checklist items are complete; the owner
remains open for deterministic source/bound correspondence and authoritative
checked facts. Those facts, the remaining bounded runtime work, canonical
JSON and the independent consumer still precede generated-code acceptance.
This milestone does not authorize adoption onto main.
