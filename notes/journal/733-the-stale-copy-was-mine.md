title: "The stale copy was mine"
date: 2026-12-23

# The stale copy was mine

DG, 2026-12-23, answering ten summaries of items awaiting him:

> a hand-written NB line should survive; (f a -5) should be 2 args;
> narrowing is acceptable; false SB4072 - defer; accept converter
> recommendations, defer implementation; journal 729: 3 changes OK; fix
> AGENTS.md - minor changes like this need no approval; concluded branches
> can be deleted; cpp-spec-mode, reading - yes; journal 731, OK

This entry records each ruling where it applies, deletes the concluded
branches and adds procedure to AGENTS.md. It changes no code. The AGENTS.md
item turned out to be a false finding of mine, which gives the entry its
title.

## Where each ruling is recorded

- **NB.** [DD#138](../decisions/DD138-trace-runtime-and-nb.md) gains a
  "DG's decisions" bullet: the wire form is wanted, and rule 8 is interim
  until it lands.
  [trace-nb-wire-representation](../tasks/trace-nb-wire-representation.md)
  answers its FLAG and gains a ruling section. The work itself follows this
  entry.
- **`(f a -5)` and narrowing.**
  [DD#58](../decisions/DD58-int-function-capture.md), after the journal 728
  paragraph: `(f a -5)` passes `a` and -5, and the spellings journal 728
  newly refused stay refused.
- **False SB4072.**
  [The bug](../tasks/bug-parse-error-in-block-cascades-sb4072.md) stays open
  with its options and recommendation unchanged, and its FLAG now reads
  "deferred by DG".
- **Converter.**
  [bug-convert-output-fails-to-compile](../tasks/bug-convert-output-fails-to-compile.md):
  each "not yet ruled" in its Fix section now says accepted, both FLAGs are
  answered, and a ruling section carries my reading (below). The task stays
  an open bug, its fix accepted and deferred.
- **Journal 729's three changes.**
  [bug-sb4020-advice-for-nested-mutation](../tasks/bug-sb4020-advice-for-nested-mutation.md)
  records the acceptance of its amended gate 1, and
  [reject-nonadjacent-suppression](../tasks/reject-nonadjacent-suppression.md)
  that of my reading of its gate 3. The third change, folding the removal of
  `arith_compound_assign` into IR v12, had no note awaiting a ruling, so
  this entry is its record.
- **cpp-spec-mode.** [The task](../tasks/cpp-spec-mode.md) now states the
  reading DG confirmed: no interim measure; the IR's every-spec exercise
  returns with that mode.
  [q-emit-ir-coverage-without-embedding](../tasks/q-emit-ir-coverage-without-embedding.md)
  notes the confirmation.
- **Journal 731.** [DD#109](../decisions/DD109-artifacts-on-every-compile.md)
  records the acceptance after its list of AI choices, and DD#138 after its
  SB5111 bullet.
  [The note-free preparation bug](../tasks/bug-note-free-preparation-rejects-valid-trace-programs.md)
  notes that DG confirmed its closure.

An answered `FLAG for DG:` now reads `FLAG for DG (answered below):`, or
`(deferred by DG, below)`, so a grep for the literal phrase counts only what
still awaits him. Over open tasks that count falls from 52 to 48. The closed
note-free preparation bug's FLAG heading is requalified the same way, since
DG confirmed the closure that answered it.

## Readings for DG's veto

- **Converter scope.** My summary named two items: ln1/ln2 and journal
  726's index disposition. I read "accept converter recommendations" as the
  whole Fix section, the D1 groups and the additions from journals 698, 700
  and 726. ln1 and ln2 have no recommendation of their own. I read their fix
  as the index disposition extended to the cell inside `${#…}`, which keeps
  its index verbatim today.
- **NB.** I read "should survive" as wanting the wire form, so that a
  hand-written note reaches `sash-trace-augment` and the transpiler through
  `--emit-ir`. DG deferred two other items in the same message and not this
  one, so I take the work up now. What the transpiler does with a note until
  it has trace support of its own goes to DG with that work.

## AGENTS.md: a false finding

Journals 729, 731 and 732 each said main's AGENTS.md was stale: that it put
the C++ transpiler outside main's tree and its records in `notes-exp/`. DG
answered "fix AGENTS.md". On disk it needed no fix. `f44aefcd` (2026-12-17)
had corrected both statements, and it is an ancestor of `b833e429`, the base
those journals started from: `git show f44aefcd^:AGENTS.md` mentions
`notes-exp`, and `git show b833e429:AGENTS.md` does not.

The stale text was this session's own copy of the instructions, loaded from
an older checkout (`/mnt/dg/src/safebash-tmp`, since deleted) that predated
`f44aefcd`. I compared the tree against that copy and never read the file at
HEAD. Each of the three journals now carries a correction pointing here.

What DG's ruling adds to AGENTS.md is procedure, not content:

- After "Always ask": two kinds of change need no approval. One is
  correcting a stale fact in AGENTS.md or another doc. The other is deleting
  a branch whose work has fully landed on main, locally and on origin, with
  its SHA recorded in the journal. A branch with commits main lacks is not
  concluded. Freeing a concluded branch that a worktree has checked out means
  removing the worktree and its local artifacts. Both of those still need
  asking, under the existing rule for destructive operations.
- Under "First thing every session": the instructions a session loads can
  come from an older checkout, so read AGENTS.md on disk at HEAD before
  calling it stale.

Two stored memories said the C++ records belong in `notes-exp/`. Both are
downvoted, and a replacement records where they live now: `notes/`, with
journals `724.*` and decisions DD140.01-DD140.16.

## Branches deleted

Each was checked to be an ancestor of main, locally and on origin, before
`git branch -d` and `git push origin --delete`.

| Branch | SHA | Where |
|---|---|---|
| aarch64-linux-cross | dc432e0315928b49fc8a82af72f476c831b07d08 | both |
| agent/source-rejection | 578e054f719665aa2cf4b18c3c72b8c359db7ee2 | both |
| cpp-runtime-first-slice | 6b65b662d1f0138feaefa86ab498070697b11401 | origin only |
| cstring-short-escapes | da7edfa236276504feed8592acacfdd5398a2f4a | both |
| dd141-named-parameters | 2ad695879749cf224ba89396df99fcd91c89363c | both |
| err-attempt-trial | 74b95573dcde72db9c03e080fd78a3b20bfa0a52 | both |
| exit-fail-return-kinds | 51af43128f20d5c4001903accb9f4505e5f96dfb | both |
| glob-scratch-trial | 10345a0d4cdcbe477362e5a227d8db1044e7a52e | both |
| hand-parser | 58c084b89c4f4dde5b2a0cef7b87c6c63cbcd637 | both |
| logos-lexer | 95e0d73a6e35e682f6dfd0d0de1545c305c3fddb | both |
| sash-convert-work | 89213fc5f3a5c14edf6a9f978de16c30f046701a | local only |
| sash-expand | 16ded9a76182e988ffff2340eee78633d1f17557 | both |
| slice-trial | fb467db26ad49246a674c236f3ffa527b01f573a | both |
| spec-outline | 55270359afaa3328fb88d903969eb03e4739d3e6 | both |
| split-converter | d3e368922edba394a881a04b4feb215d940502dc | both |
| trace-augmentor-experiment | c7073b57c1a097b600564641938bb8ec23190700 | both |
| unattended-backlog-20261128 | cb9b0c165bb8904f8418b113297cd795afac250b | both |

Kept, each a question for DG:

- `agent/dd56-signum-keyword` (`4d8d3ecb`) has one commit main lacks
  (2026-05-06, "DD#56: implement signum keyword, signal builtin, and END
  block"). It edits files that no longer exist (`codegen.rs`, `lower.rs`,
  `emit_janet.rs`, `rules/`), and DD#56 is implemented on main by other
  commits, so as I read it the branch is superseded. It still holds work
  main lacks, so it is not concluded by the rule above.
- `cpp-current-main-integration` (`72b64b4f`) and `sash-convert-713`
  (`200a340c`) have landed, but each is checked out in a worktree
  (`/mnt/dg/src/safebash-cpp-work`, `/mnt/dg/src/safebash-convert-713`).
  Both worktrees are clean, and each has its own `spec.db` and `target/`.
- The detached worktrees under `safebash-port/` hold no branch.

## Not exercised

Notes and branches only. No code changed, so no build, test or sweep ran.
