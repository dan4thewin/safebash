title: "sash-expand adopted on main"
date: 2026-12-12

# sash-expand adopted on main

DG asked:

> merge the finished work from the sash-expand branch

The branch held three commits beyond its merge-base `d35df9d1`, the journal
695 commit. Main had moved twelve commits further, through journal 705 at
`ab44e4de`.

| Commit | Content |
|---|---|
| `8d87c574` | the restricted, non-executing Bash assignment loader |
| `8b447fd7` | line-safe default output and `-0` / `--null` records |
| `16ded9a7` | the manual's inherited-variable UTF-8 clarification |

## What counted as finished

As I read the branch's own records, all three commits are finished. The
[loader task](../tasks/sash-expand-bash-assignment-loader.md) and both
linked input defects are `done`, and each delivery journal records its
original-binary controls, independent reversions and a passing consumer
gate. The worktree was clean and level with `origin/sash-expand`. The
[shared stdout task](../tasks/bug-stdout-write-failure-panics.md) stays open
by design: the branch delivered only the helper's part of DD133. I found
nothing unfinished interleaved, so the whole branch merges.

## The merge

A true merge, `d695521f`, keeps the branch's commits and authorship, so
`origin/sash-expand` is now an ancestor of main. Git conflicted only inside
`notes/status.md`'s generated mk-status block, and the resolution keeps
main's figures. That block's header had auto-merged to `Current branch:
sash-expand`; it is restored to `main`. Since the merge-base, main had
touched none of the branch's other files.

The branch's two journals were numbered 696 and 697 in their worktree,
numbers main had already given to the match-capture and fill-target
journals. A follow-up commit renumbers them
[706](706-sash-expand-assignment-loader.md) and
[707](707-sash-expand-newline-framing.md), in landing order, and updates
their five task links; their text is unchanged. Their gate figures (13,903
checks, rowids 13904-41709) come from the worktree's own independent
`spec.db`, not from main's.

The follow-up also replaces the status notes' worktree-local framing with
adoption. It corrects two AGENTS.md statements that the merge made false,
that tree-sitter survives only in `sash-convert`: `sash-expand` now uses
stock `tree-sitter-bash 0.25` too. Its directory entry now describes the
loader.

## Evidence

The branch's three dependencies were already resolved for other workspace
members: rustix 1.1.6, tree-sitter 0.25.10 and tree-sitter-bash 0.25.1.
The untracked root lockfile gains only `sash-expand`'s three edges, with
no version changes.

`mk -p 1 test` passes 310 compiler, 27 converter and 34 helper tests; the
helper had 20 before the merge. The merge commit's fmt, all-target Clippy
and totality hooks pass, and it stages nothing under `sash/src/`.

Spec `54.1` is the language suite's only consumer of the helper. The merged
binary rejects the old unquoted fixture line, `GREETING=Hello ${NAME}`,
with `unsupported syntax: command`, and accepts the quoted line the branch
introduced. A passing `54.1` therefore exercises the new helper, not a
stale one.

The gate predicted `NEW=0 FLIPS=0 RETIRED=0` and the plan sum, 14348: the
branch changes one fixture line and no ids. It passes at rows
8152924-8167271 in 401 seconds: 14348 checks, 14326 passing and the same
22 C skips, with no failures, flips, first-ever ids, retirements or ghosts.
Native and C `54.1` both pass at the merge commit. The static checks and
the independent comparison controls pass. The mk-status block reads
`main | 14326/14348` at `d695521f`, the merge commit, under which the sweep
ran with this follow-up uncommitted.

## Left as found

The `sash-expand` branch and its worktree at `/mnt/dg/src/sash-expand-work`
remain. Both are fully merged and can be removed at DG's direction. Further
helper work there should merge main first, if only so that its next journal
number follows main's.
