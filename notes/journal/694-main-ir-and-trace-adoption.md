title: "Main adoption of shared JSON IR and native tracing"
date: 2026-12-10

# Main adoption of shared JSON IR and native tracing

DG asked to accept the IR changes, trace work and everything outside
`sash-cpp/` onto main, then directed: "postpone notes-exp consolidation;
proceed with other adoption work". The AI applied that boundary and repaired
the two harness dependencies exposed by omitting the C++ component.

The source is `cpp-current-main-integration` at
`7049ad4b96da26707b20b77df11f011b41739ca4`; main's parent is
`85299be94d072227b63c53cdc0bff3f57b4a3b41`. This is a path-filtered,
single-parent adoption, not a merge claiming that the omitted C++ history
has been integrated. The original filtered delta contains 268 paths.
Four coupled QEMU paths and this journal bring the adoption to 273.
Main-facing documentation is reconciled within that set. References to the
excluded C++ implementation use immutable source-revision links; the final
record check caught and repaired one remaining native-backlog corpus link.

All 133 `notes-exp/` files retain their exact source bytes and tree
`58b619839ed0c40daf9f714fcc92e796fb429e10`. They preserve both experiments'
decisions, delivery history and remaining owners. Their branch-relative
links and status are not main's current capability claims; consolidation
is explicitly deferred. `sash-cpp/` remains absent from main and unchanged
in its owning checkout. The integration, trace and two detached reference
worktrees, their Git indexes and their 26 recorded artifacts are preserved.

## What main receives

[JSON IR version 9](../../docs/IR.md) retains the source-shaped program,
canonical identities, checked scalar/collection types, signatures, operation
facts and distinct native-lowering observations. Source preparation owns
names, const/scratch binding properties, contextual ERR imports, globals,
descriptors and command dependencies/exec targets. Native lowering consumes
those retained facts rather than independently reconstructing them.
C-style loops retain their source structure and lexical control destinations.

Export reaches the shared SSA taint backstop, makes bypass provenance explicit
and supplies the same prepared text to native embedding. Manifest admission
remains separate. DG's clarified producer contract permits the native pipeline
to generate, validate and vouch for legal IR; neither a native-free producer nor
duplicate consumer language-validity analysis is a prerequisite. Portable
signal plans remain unavailable. The producer's coupled fixes and regression
specs arrive with it, rather than importing only the serialized surface.

[DD138](../decisions/DD138-trace-runtime-and-nb.md) is accepted on main.
Native `--trace` now selects a trace-feature runtime rather than the retired
branch/loop trace and `SASH_TRACE` switch. Runtime records cover cd, fork,
exec/argv, exec failure, reap, exit and checked `NB` notes. The chosen high-fd
or private-file sink remains silent best effort. Ordinary output, status,
test results and job/wait latches retain their contracts.

The independent [trace augmentor](../../sash-trace/README.md) consumes JSON,
round-trips sash source and inserts notes without importing compiler internals.
The standalone crate's tracked lockfile is included. Root/runtime lockfile
enforcement remains its existing separate owner; their local matching locks
are preserved as build inputs, not newly tracked.

The note-free exported/embedded IR contract is still interim. Its
[wire-representation task](../tasks/trace-nb-wire-representation.md) stays open.
The [single-use taint repair](../tasks/bug-single-use-taint-escape.md),
[caught-attest/prompt-EXIT owner](../tasks/uniform-caught-attest-prompt-exit.md)
and [unresolved-taint overwrite owner](../tasks/refuse-overwrite-of-unresolved-taint.md)
also remain open. DG's immediate failure-action unit is recorded, not
implemented by this adoption. No C++ language increment, signal implementation,
fresh coverage campaign or unrelated backlog repair is folded in.

## Make the augmentor independent of the C++ checkout

The original harvester unconditionally copied generated C++ fixtures, making
the adopted trace tool fail in the intended main tree. It now includes that
corpus only when the component exists. Tour inputs remain mandatory; a present
but empty or broken C++ input directory still fails rather than silently
shrinking the corpus.

Four small real-harvester/compiler controls cover absent C++ with a tour,
populated C++ with a tour, present-empty C++ and missing required tour inputs.
The original production harvester fails the native-only positive. Frozen
original QEMU selection and staging also fail their two new assertions at the
intended ordinary-archive selection and missing-trace-archive sites.

Fresh main-only acceptance has 3513 exports and successful source round-trips,
3509 augmented compilations, 3434 deterministic execution comparisons and
75 explicitly classified nondeterministic programs. There are 2479 programs
with trace records. The four documented augmented-compilation exceptions
remain two authored fd-99 conflicts and two checked-taint refusals; they are
not counted as successful augmented builds. CLI controls pass 10/10.

Four independently compiled augmentor regressions prove the existing
quote-escape, bare-word, restricted-note and value-rule gates can fail:
respectively 2 differing/5 rejected round-trips, one CLI failure, 287 rejected
augmented compilations and 156 rejected augmented compilations. Mutants are
private; the live consumer is never patched for these controls.

## Stage and select both ARM runtime variants

The QEMU adapter now requires explicitly supplied ordinary/trace target
archives and, for guest-hosted compilation, the compiler-host pair. Parsed
`--trace` chooses the trace archive; an output pathname named `--trace` does
not. Ordinary native/C requests retain the ordinary archive.
Profiles, snapshots and compiler-input verification record both pairs.
The existing seven-argument command-adapter interface remains intact.

Guest startup copies the archives into guest-local storage, binds the four
directories read-only and supplies both compiled-in default runtime paths.
The adapter stages supplied artifacts; it does not implicitly build them.
No host mounts or permissions are changed.

Fresh ARM ordinary/trace archives pass the actual ABI/startup/regex/trace
component on cortex-a57 and max, including allocation-failure injection and
wrong-output controls. The initial spec attempt stopped before boot because
the freshly cross-built `sash-expand` was a PIE rather than the required static
ET_EXEC. A separate current-source helper build with static relocation supplies
the correct artifact. The ELF gate is unchanged; failed profiles and evidence
remain retained rather than overwritten.

The corrected host-to-ARM adapter campaign passes 662 checks and acknowledges
850 compiler requests: 20 native trace checks plus 321 regex checks per mode.
The C trace file is explicitly native-only. The actual ARM compiler also
passes all 20 trace checks in the guest after the assertion repair below.

The real `runtime-defaults` control invokes that compiler without target,
linker or runtime overrides. It verifies all four read-only guest-local
mounts, traces successful archive opens, checks the emitted static ELFs and
executes both outputs. Ordinary compilation opens the selected ordinary
archive and emits no trace; traced compilation opens the selected trace
archive and produces NB/exit records.

Independent copied-archive metadata corruptions refuse the compiler and target
trace inputs before acceptance, preserving the selected controller artifacts.
Two further private initrd controls redirect the trace default to the ordinary
archive or omit the compiler trace residency mount. Both fail exactly at the
matching archive-open or mount assertion, return infrastructure status 125
and produce no accepted result. The private evidence collector initially
looked for stderr-suffixed files instead of the retained per-file `output`;
the original first refusal was read and reused, not rerun or reinterpreted.
No live init script or product was mutated.

This closes the [trace-staging owner](../tasks/trace-runtime-qemu-staging.md).
It extends, but does not remeasure, the historical full four-way Linux matrix.
No new ARM hardware sweep or full target-spec matrix is claimed.

## Correct a trace assertion, not process scheduling

The first ARM-hosted trace cohort passed 19/20. Its retained xtrace showed
the correct records, but a child's exec record preceded its parent's fork
record. DD138 already permits whole-record interleaving without total order
between processes. The child can run before the parent returns from fork and
logs its own record; adding runtime synchronization would change the contract
to accommodate an invalid assertion.

`nb.13` now canonicalizes only its two specific adjacent exec/fork launch
pairs before comparing the complete expected record list. Exact record count,
argument escaping, reap order/status and final process status stay pinned;
`nb.14` independently checks identities. No new spec IDs or plan changes.

Eighteen deterministic assertion controls compare the original and corrected
forms. The original accepts only the parent-first/parent-first permutation;
the repair accepts all four legal launch-order permutations. Both reject
wrong argv, missing fork, duplicate exec, reap-before-launch and wrong compiled
status. Fresh ARM-hosted execution then passes 20/20.

## Main-history accounting and publication boundary

The first main gate predicts `NEW=234 RETIRED=29 FLIPS=0 TOTAL=13841 SKIPS=22`
and passes at rows 7814406-7828246. Exactly 13607 retained identities preserve
their preceding statuses. These are main's adoption counts, not the
integration checkout's earlier 52 additions and five retirements.
Retirements are the replaced artifact/legacy-trace and migrated source cases;
the append-only history remains.

After the guest controls and trace assertion repair, the final ordinary gate
predicts `NEW=0 RETIRED=0 FLIPS=0 TOTAL=13841 SKIPS=22` and passes at rows
7828247-7842087. Independent comparison against the first adoption block
confirms every identity and status is identical: native 7057, C 6784,
13819 passing and 22 skipped. No failure, ghost or plan discrepancy remains.
Compiler/converter/expand units pass 309/27/20. The sweep takes 390 seconds;
the complete gate takes 396.38 seconds.

The final gate preserves the accepted compiler/helper/augmentor, ordinary/trace
runtime and lockfile identities. All campaigns are serialized with the existing
shared gate lock; no campaign remains active. Current main-facing records
replace stale integration-only claims while leaving experiment history intact.
Publication uses normal hooks and a normal push, with no history rewrite,
force push, feature-branch advancement or worktree deletion.

Private evidence is under the session's
`files/main-non-cpp-adoption-20261210/`: baseline/source patch, original-harness
refusals, both main gates and exact row comparisons, C++-absent corpus,
ARM profiles/products, actual guest logs, deterministic trace-order controls
and the two private initrd refusals. The failed preparation and assertion runs
remain part of that record.
