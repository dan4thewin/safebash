title: "Parallel converter repair batch"
date: 2026-12-12

# Parallel converter repair batch

DG requested a converter-only effort in a new worktree and branch, running
in the existing tmux window 2 alongside native development. The AI selected
six open bugs whose acceptance does not require changing the native compiler.
This is a work assignment, not a claim that any of the bugs is fixed.

## Selected work

| Order | Tasks | Boundary and reason |
|---|---|---|
| 1 | [Misplaced prefix lines](../tasks/bug-convert-prefix-line-misplaced.md) and [mid-line annotations](../tasks/bug-convert-annotate-midline.md), both P2 | Share the patch emitter and statement anchoring. Include the recorded ATTEST after-line gap, multiline literals, heredocs, splices and line-count changes. The two native blockers found in journal 701 are already fixed. |
| 2 | [Quoted test whitespace](../tasks/bug-convert-test-whitespace-collapse.md), P2, and [lost capture collection keywords](../tasks/bug-convert-test-capture-drops-collection-keyword.md), P3 | Share test rendering and nested-patch composition. Preserve untouched operand bytes and carry already-required inner conversions through every enclosing test rewrite. |
| 3 | [Valueless loop redeclarations](../tasks/bug-convert-loop-redeclaration-resets.md), P2 | Converter declaration placement only. Preserve valued declarations' resets and the existing controls; `dl8` must remain loud unless it faithfully preserves Bash's behavior. This does not settle implicit function globals. |
| 4 | [Line-continued dollar expansions](../tasks/bug-convert-line-continued-dollar-expansions.md), P3 | Preserve actual Bash expansions, including the newly recorded braced silent miscompile, without broadening native cstring/backslash syntax. Preserve literal controls and source/annotation placement. |

The pairs are deliberately kept together: they touch the same converter
functions, not independent edit lanes. This one worker can proceed in
parallel with the native effort; it should not dispatch competing writers
over `convert.rs` or `spec/convert.sh`.

All six task headers have no outstanding implementation prerequisite.
DD57 supplies the conversion boundary. The dollar-continuation task's
priority question does not block its specified repair; its priority remains
P3, without answering that question for DG.

The `$PWD` target, implicit function globals, brace forms, capture-write
isolation and subshell process-state work are outside this bounded batch.
Their existing owners and unresolved choices remain open. In particular,
this launch does not clear the capture-write prerequisite of the native
SB5039 repair or reorder main's remaining compiler chain.

## Branch and independent development state

- Branch: `sash-convert-713`.
- Worktree: `/mnt/dg/src/safebash-convert-713`.
- Product-source base: published main `9a95cd0e4c506cdc1bb62d59d8ffd2d8178b809a`.
- The branch also receives this handoff and the accompanying status update
  before the worker starts.

The root and runtime lockfiles were copied byte-for-byte into distinct
files. They remain local, ignored artifacts as on main; the separate
lockfile-tracking rollout is not part of this effort. Do not refresh
dependencies incidentally.

SQLite backup seeded an independent `spec.db` through source row
**8239239**, with **14430** registered identities and **15364** historical
identities. This is inherited comparison history, not a new sweep.
The copied source index was freshened in the new checkout: 79 indexed
files, no parse-error flags, and 3478 compiler functions with both metrics.
The backup passes SQLite's quick check. Database and lockfile inodes are
distinct from main's.

Neither compiler nor runtime target directory was copied or shared.
Build both in this worktree before establishing the unchanged-converter
baseline: moving main's compiler binary would retain main's compiled-in
runtime archive path. The common `core.hooksPath=.githooks` resolves the
new checkout's tracked pre-commit hook; no Git configuration was changed.

## Worker contract

Work in `sash-convert/`, `spec/convert.sh`, the selected task records and
necessary converter documentation/status. **Do not edit native compiler
or runtime code, shared IR/schema, or the other components.** Read the
tasks and applicable DDs before implementing. If a native bug blocks an
acceptance gate, preserve and report the evidence rather than changing
the compiler, weakening the gate, or silently working around it.

Use journal filenames **`713.01-...md`, `713.02-...md`, ...** under
`notes/journal/`. Main owns the next integer number, 714 and onward.
Keep task statuses `open` or `done`, with publication/disposition in
`outcome`; leave incomplete or blocked tasks open. Update only this effort's
portion of the branch-local status.

Use **`cv713.N`** for new `chk` IDs in `spec/convert.sh`, after the usual
source/history checks. The prefix has no source or historical occurrence
at launch; keeping it distinct avoids an allocation collision with main.
Existing IDs and controls retain their meaning. Predict new IDs and totals
before each sweep, prove focused cases against the unchanged converter and
reversion stubs, and run the normal completion gates. Exercise converted
programs with both backends where the task requires it; converter specs'
native-only harness accounting does not substitute for that requirement.

Serialize builds, standalone specs, mutation campaigns, gates and
build-consuming commit hooks with the existing shared lock:

```text
/home/dg/.copilot/session-state/50f05e21-e838-4197-bd58-4b355f8ff3c5/files/trace-augmentor-setup-20261207/shared-gates.lock
```

Use `flock --exclusive --close` around the complete bounded command or
campaign, with timeouts; use `mk -p 1` for the normal gates. Keep mutation
builds and their runs under one lock. Do not delete the lock or substitute
a different one. This coordinates participating worktrees, not other
users of the host.

Commit and push completed work on **`sash-convert-713`**, with normal hooks,
journals and task evidence. Do not merge to main, rebase another branch,
or alter another worktree. Stop after the six tasks are delivered, or
report a genuine blocking decision; do not expand to the rest of the backlog.

## Copilot launch

The existing idle shell is tmux `0:2`, window `@52`, pane `%52`.
The reserved Copilot session ID is
`46013f28-50b6-4e25-bfc5-05a6eb8080f4`, named `sash-convert-713`.
Its initial prompt points here and explicitly repeats the converter-only
boundary and dotted journal namespace.

Launch uses interactive mode in the new directory, with access to the
existing coordination directory for the shared lock. It does not choose
a model, change permission mode, or pre-answer folder-trust/tool approvals.
Those remain with DG if the CLI requests them.
