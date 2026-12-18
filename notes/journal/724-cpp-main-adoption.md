title: Whole C++ branch and notes adoption
date: 2026-12-17
status: complete

# Whole C++ branch and notes adoption

DG directed folding the whole C++ branch and its notes into main. The AI
implemented that adoption by an ordinary merge of main `49b46e3d`
into `cpp-current-main-integration` at `822f9cf6`, not by replaying only
selected non-C++ changes, followed by a fast-forward of main. Both histories
are retained; neither branch is rebased or deleted.

## Documentation consolidation

- The 100 numbered C++ experiment journals retain their original suffixes
  under `724.001`–`724.101`; there was no source journal 056, and none is
  invented.
- Six trace journals occupy `724.102`–`724.107`, in original filename order.
  Their dates and original paths identify the distinct trace provenance.
- [724.108](724.108-cpp-status-before-adoption.md) preserves the complete
  pre-adoption C++ status rather than silently deleting its history.
- Integration-native journals 696 and 697 become
  [724.696](724.696-attest-conversion-and-fixture-isolation.md) and
  [724.697](724.697-scalar-reader-condition-verdicts.md), leaving main's
  unrelated journals 696 and 697 untouched.
- Experiment decisions 1–16 become DD140.01–DD140.16. Their current rule
  lists are reconciled with later accepted decisions; original decisions,
  attributions and historical measurements remain below them.
- All 22 task slugs and the JSON operation inventory move into
  `notes/tasks/`, with no slug collisions. Headers use the main task
  vocabulary. Prior completed milestones retain their recorded disposition;
  the withdrawn native-free frontend owner remains superseded, not implemented.

These are reversible record-organization choices made by the AI to carry
out DG's consolidation request, not new language or platform decisions.
`original-path` and, for journals, `original-journal` preserve the old names.
Relative links and experiment DD labels now use the shared namespace.
Historical schema numbers, hashes, row ranges and platform results are not
re-labelled as current measurements.

The `notes/status.md` conflict retains main's current native handoff and
its generated mk-status block byte-for-byte; the block is **not** a gate
of this merge. The capture-order conflict keeps main's existing open owner,
current match-operand evidence and DD139 context, plus the C++ branch's
compound-update and expression-failure witnesses. No native ordering repair
or new gate is claimed by those documentation resolutions.

## Current contract and remaining ownership

The in-tree `sash-cpp/` component remains an independent Rust consumer of
serialized checked IR, emitting source-shaped C++17 against its own runtime.
It is not the native compiler's `--emit-c` backend, and does not import
compiler internals or repeat source-language checking.

IR10 carries a capture's single `producer`, with expression-keyed
acquisitions/results, no capture scope/body-origin kind, and `abandoned`
instead of DD127's old `abandoned_shared` spelling. DD139 retires anonymous
capture lists, declarations, loops and returns; their old fixtures and
measurements remain historical. Named producer functions keep their normal
scope/effects. Current DD127 output-site ownership, DD128 disposal and DD122
pipeline-input rules apply to the migrated source fixtures.

The [coordinator](../tasks/cpp-current-main-roadmap.md),
[language owner](../tasks/cpp-language-completion.md) and
[runtime owner](../tasks/cpp-transpiler-runtime-before-ir.md) remain open.
Generated signals and ERR-owned recovery attempts remain unsupported.
`NB`/`--trace` stay native-only under DD138. DD139's isolated `$(exec f)`
remains with [capture-exec-fork](../tasks/capture-exec-fork.md), not a feature
implemented by this adoption. Existing native evaluation-order, file-failure,
converter and trace follow-ups retain their own tasks.

## Acceptance

The ordinary native gate passed on the merged tree: **14,614 checks,
14,592 passing, 22 existing skips, no failures or flips**. Its independent
integration-worktree history records rows **8,763,577–8,778,190**.
The predictions were 1,157 first-ever IDs and 402 retirements relative to
that branch's previous sweep; both matched. These are history differences
when adopting main, not 1,157 new tests written for the transpiler.
The gate ran the ordinary unit and static checks as well as both native
and C spec modes. Main's separate local database was not replaced.

Fresh Linux GCC 9.4/C++17 acceptance passed **160 source fixtures,
246 generated executions, 245 native shared-contract cases, 306
consumer-boundary groups, 106 runtime groups and four regex-helper
controls**. The campaign includes formatting, strict Clippy, locked consumer
builds, handwritten goldens, generation through the real compiler and
execution of the frozen generated C++. The 306 boundary groups are this
IR10 campaign's count, not the earlier rehabilitation's 307.
Retired anonymous-body controls were removed or replaced at their new
source boundary, rather than accepted by weakening DD139.

The independent trace CLI checks also passed: ten checks, including the
corpus controls for optional C++ fixtures, required tour inputs and replacing
earlier harvests. This is not a new whole-spec trace campaign.
No new macOS, AArch64/QEMU, sanitizer or coverage result is claimed.

The migration checker verifies the complete old-to-new record mapping,
historical content preservation, task metadata/dependencies, local links
and the original main mk-status block. The operation inventory and its
omission controls remain separate from execution acceptance.

## Landing and evidence

Merge `f44aefcd4571028456da818354ce41a1d6dcde3d` was committed on
`cpp-current-main-integration` through the normal hooks and published without
a force push. Main fast-forwarded from `49b46e3d` and was pushed; both live
remote refs were verified at the merge. Its reviewed tree is
`c20bd5daf7b23127bed08f765facb001cf71d81f`, with ordered parents
`822f9cf6` and `49b46e3d`. The converter, old experiment and detached
reference checkouts are not changed or cleaned up. Worktree-local build
products, indexes and spec databases stay local; moving main does not
relocate an already-built compiler's default runtime archive.

The documentation migration manifest, validation report, acceptance logs
and final publication identities live in session
`50f05e21-e838-4197-bd58-4b355f8ff3c5`, under
`files/cpp-main-adoption/`. The retained `accepted-status-block.txt` records
the integration gate's generated summary; the shared status page preserves
main's original generated block and names this newer campaign outside it.
Acceptance of this adoption does not close the unfinished language,
platform, signal or ERR owners listed above.
