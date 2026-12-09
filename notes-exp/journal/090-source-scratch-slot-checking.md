title: Checking scratch collection aliases before lowering
date: 2026-12-09

# Checking scratch collection aliases before lowering

Under DG's [whole-path backend-independence direction](../decisions/DD16-current-main-and-structured-json-ir.md#backend-independence-clarified-2026-12-08),
the AI moved scratch collection-call write admission into the existing source
checker. Native lowering still has its scratch-write backstop. This is a
bounded safety-check migration, not native-free compilation or a change to
DD131's immutability rule.

## Reuse the mutation authority

Direct source mutations of scratch were already rejected. Mutations through
A-E collection arguments depended on native alias substitution followed by
`scratch::check_writes`. The existing source `SlotUse` summary already retained
read/write flags and propagated them through forwarded arguments, but its
direct write inventory used `collect_writes`: the declaration/initialization
inventory used by dead-variable checking. That inventory omits `unset` and
writes inside expression bodies.

`direct_slot_use` now uses the canonical `stmt_written_names` mutation
enumerator under the shared `walk_stmt_tree`. Read collection and the existing
slot-forwarding fixed point remain unchanged; the declaration inventory keeps
its original purpose. Source scratch checking joins each collection actual
with the callee's write flag and rejects a scratch actual with SB5103, naming
the binding, callee and slot. It does not construct SSA or infer effects in the
C++ consumer.

Readonly use of scratch and mutation of ordinary mutable actuals stay legal.
The source check remains active under both taint-bypass modes. Native's
orthogonal write guard remains useful for detecting lowering regressions.
Caught-scratch read permissions are different: they still depend on native
regex proof and have not migrated here.

The original compiler also rejects scratch writes after `return`, after
`exit`, and through an unused caller. The source check preserves those
outcomes; it does not introduce a new reachability policy. A separate
five-slot self-tail rotation probe rejects with SB5037 before and after.
Native lowering already refuses collection-bearing self-tail calls, so neither
recursion policy nor the summary's fixed-point algorithm was changed.

## Assertions and independent controls

One cross-pass unit test calls parser/binding/type helpers and
`check_binding_facts`, without lowering. It covers direct mutation, remapped
forwarding, `unset` and capture-body mutation, each with scratch and mutable
actuals, plus a readonly scratch call. Existing end-to-end specs already pin
the language rule; the new assertion pins the source/native pass boundary.

The original-production control is an archive of `8af6a62c` plus that test.
It compiles and fails the first assertion: no diagnostic versus the required
SB5103. The first setup attempt failed because `git archive` omits the ignored
Cargo lockfiles; that failure is preserved separately and is not counted as
negative-control evidence. Copying the verified existing lockfiles allowed the
real before run to retain `--locked --offline`, without dependency resolution.

Four independently compiled controls then used the positive source in a
private tree and Cargo target:

| Mutation | Observed distinguishing failure |
|---|---|
| Restore the declaration-only write inventory | Source-only assertion, `unset` case |
| Traverse only structural bodies for direct writes | Source-only assertion, capture-write case |
| Drop forwarded write flags | Source-only assertion, remapped relay case |
| Panic at `ir_to_ssa_typed` | Native-properties assertion; source-only assertion still passes |

Both assertions pass in the initial private positive and after each restoration.
The sentinel also runs through a real private CLI: seven invalid fixtures in
normal, `--no-taint` and `--no-taint-cst` profiles produce SB5103 without
reaching lowering, for 21 source refusals. A legal readonly fixture does reach
the sentinel and panics, proving the control is active. The restored private
CLI again produces the exact ordinary readonly JSON. Private source bytes and
all thirteen live source/product/lock identities remain unchanged.

The ten baseline CLI admission outcomes are preserved. Three accepted fixtures
preserve twelve before/current native/C executions and twenty-one ordinary,
consumer-profiled and embedded artifact payloads. Both standalone scratch-spec
modes pass all 109 checks with the worktree's binaries explicitly selected.
Formatting, strict release Clippy, totality and all 31 focused assertions pass.
The three touched production functions and new assertion satisfy the live
complexity rubric.

## Acceptance

The ordinary gate passes with the predicted
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13790 SKIPS=22`. Rows 8625234-8639023
preserve every identity and status from rows 8611444-8625233: 7,024 native
passes, 6,744 C passes and the same 22 C skips. There are no failures, flips,
new identities, retirements, ghosts or per-file plan mismatches. Historical
liveness remains 246. Unit counts are 306/27/20; the sweep takes 389 seconds
and the complete gate 395.33 seconds.

The fresh GCC 9.4.0/C++17 acceptance passes with 119 fixtures, 168 generated
executions, 167 native shared-contract cases, 237 consumer boundary cases,
100 runtime groups and four regex-helper I/O cases, in 215.95 seconds.
It uses new build and corpus directories, not the preceding milestone's output.
Independent accounting verifies all row identities/statuses, log counts,
manifest/product identities and all 357 current fixture payloads. The preceding
accepted corpus's 357 payloads, its manifest and regex helper also remain
unchanged. All thirteen positive identities and the shared-lock inode are
preserved.

## Remaining boundary

No public API, serialized field/version, consumer capability or signal timing
was selected by this increment. Lowering-created immutable identities still
come from SSA and cannot be replaced with just source const/scratch names.
Regex proof, caught-scratch read permissions, contextual ERR readonly checking,
handler incoming-state/SSA-taint obligations and transform-dependent admission
still need canonical backend-independent implementations.

The [whole-path owner](../tasks/cpp-backend-independent-frontend.md) remains
open. Its endpoint is real source-to-C++ compilation and execution with native
lowering, Cranelift and the native runtime unavailable, not merely an
independent consumer of a native-produced document.

The trace track was notified through the focused coordination file, not its
interactive tmux prompt. Its historical acknowledgment is not standing
interface clearance. Shared gates and source-index access retain the existing
lock; no trace source or protected checkout was changed.

Evidence: session `files/cpp-frontend-scratch-slots-20261209/`, including the
original-before control, frozen positives, four private mutation controls and
restorations, preservation artifacts and independent acceptance accounting.

## Subsequent scope clarification, 2026-12-09

DG clarified that removing the native backend was hyperbole and that the
transpiler may depend on another component to generate, validate and vouchsafe
legal IR. [DD16](../decisions/DD16-current-main-and-structured-json-ir.md#validated-ir-boundary-clarified-2026-12-09)
now records that boundary. The whole-path independence requirement in the
preceding delivery record is superseded, not implemented to completion.

The AI withdrew its proposed frontend flow-model redesign as a transpiler
prerequisite. Completed fact-ownership and scratch-check improvements remain;
existing producer validation and JSON9 are unchanged. The roadmap and signal
owner no longer depend on native-free IR generation. Remaining work is actual
generated language/runtime coverage: signals, selectors, ERR attempts and
the other explicit capability refusals. The failed-attest signal timing
question remains open; this clarification did not decide it.

This follow-up changes records only. The acceptance above remains the
preceding implementation's result, not a newly run execution campaign.
