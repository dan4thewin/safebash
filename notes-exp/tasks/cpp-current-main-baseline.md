---
title: "Prepare a current-main implementation base and language inventory"
status: open
priority: P1
kind: work
depends: []
gates:
  - "implementation uses a verified current-main compiler rather than the experiment's October compiler"
  - "every operation has a provenance, compatibility disposition, and delivery owner"
  - "implemented semantics, pending policy, known bugs, and intentional C++ differences remain distinct"
  - "existing experiment history and unrelated work are preserved"
---

This is the first implementation prerequisite in the
[roadmap](cpp-current-main-roadmap.md).
[DD#16](../decisions/DD16-current-main-and-structured-json-ir.md)
settles the compatibility boundary and consumer direction. DG subsequently
authorized the bounded linked-worktree preparation on 2026-12-01; it does not
authorize the remaining IR, consumer, or runtime-language implementation.

- [ ] Re-read current main's status, relevant DDs, implementation owners,
  shared operation classifiers, and specs. Start from the roadmap's pinned
  `85299be9` baseline; record the actual tip adopted for implementation.
- [x] Prepare a non-history-rewriting integration branch combining that
  main with the experiment's `sash-cpp/` and `notes-exp/` work. Inspect actual
  unique changes before integration. Preserve main, the original experiment
  ref, untracked work, and historical evidence; do not copy the stale native
  tree over current main or rebase/force-push by implication.
- [x] Account for branch-only native records too, including
  `notes/tasks/reject-literal-nul-patterns-and-source.md`, which is absent
  from the inspected main. Do not assume every unique experiment change
  is under `sash-cpp/` or `notes-exp/`, or promote that old note into a
  current-main implementation claim.
- [x] Record matching producer/runtime artifact provenance. Build the actual
  refreshed compiler through its normal path before calling it the reference.
  Update example harness selection so it cannot silently use an installed
  `sash`, the old `_tmp/sash`, or an unrelated runtime archive.
- [ ] Derive an operation-level inventory from the shared compiler's
  statements, expressions, builtins, operand roles, and current spec claims.
  Include nested/default/subscript/capture/handler positions, not just
  command names or the fifteen examples.
- [ ] For each entry record source rule and implemented evidence, available
  producer facts, C++ helper coverage, semantic difference or missing work,
  first-slice admission, owning task, and a distinguishing acceptance claim.
  Keep the inventory with this task or its tracked companion, not in an
  unversioned session-only spreadsheet.
- [ ] Check the existing hand-written pairs against the new reference.
  Classify intentional target differences separately from invalidated source
  spellings, stale expected results, and implementation defects. Preserve
  historical measurements rather than calling them current passes.
- [ ] Demonstrate the inventory can expose a missing operation/fact/owner.
  A feature absent from the first slice is a deliberate refusal with a later
  owner, not a checkbox claiming language completion.

## Workspace preparation, 2026-12-01

The native repository owns the linked checkout `~/src/safebash-cpp-work`,
branch `cpp-current-main-integration`. It combines native
`85299be94d072227b63c53cdc0bff3f57b4a3b41` with published experiment
`6b65b662d1f0138feaefa86ab498070697b11401` without rewriting either history.
Both original checkouts/refs and the detached reference worktrees are retained.
Native product, build and spec sources are unchanged.

A fresh local index passes insertion/edit/deletion controls. Matching local
locks, an independent spec-history backup through row 7814405, and newly built
compiler/runtime/C++ outputs avoid shared artifacts. The native gate passes
13636 checks with zero new IDs, flips or retirements and 13 existing skips.
The ordinary GCC C++ target passes 73 runtime groups and fifteen goldens.
[Journal 024](../journal/024-linked-current-main-worktree.md) records commands,
artifact provenance, the hook-setting correction, and the actual gate block.

Both branch-only native notes are preserved with native bare metadata and
historical qualifications: the NUL-pattern/source request above and
`notes/tasks/q-capture-status-attest-sequence.md`. Neither is promoted to a
newly confirmed current-main finding or implemented policy.

The paired harness now passes `SASH_RT_LIB` through `--runtime-lib` at all
fifteen compilation sites. Its original version silently ignored a nonexistent
archive; the repaired version refuses before producing the first executable.
The default-runtime trace selects only this worktree's rebuilt archive.
With the valid pair, `greetings` and `job_report` match their goldens, but
`stream_report` is rejected by the SSA taint backstop on `person_13`.
Later pairs were not reached. This remains an unclassified compatibility
discrepancy for the unchecked inventory/reconciliation work, not permission
to disable taint or declare the entire baseline complete.

Required discrepancy seeds are in the coordinator table. In particular:
END and duplicate collection arguments are no longer legal; declared return
type does not identify an effective status function; source-FD and signal
planning have shared owners; key loops now snapshot; publication and regex
proof/results have changed; the latest cstring shorthand is already implemented.

Do not confuse accepted policy with implementation. At the inspected main,
[DD134's binder change](https://github.com/dan4thewin/safebash/blob/85299be94d072227b63c53cdc0bff3f57b4a3b41/notes/tasks/loop-binder-element-type.md)
is still open. Broader evaluation ordering, parts of file-read recovery,
and regex allocation/reuse also have native owners. Use actual checked facts;
do not independently introduce pending language changes in the C++ emitter.
A discovered contradiction must be resolved or explicitly excluded, not
enshrined as an accidental target difference.

No new target platform, regex validation mechanism, installation layout,
or native-backend architecture is selected here. The selected non-rewriting
integration approach preserves history and keeps adoption onto main a
separate act.
