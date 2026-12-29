title: "Question: is a pipe stage known never to write (on the left) or never to read (on the right) an error?"
status: open
priority: P3
kind: question
component: [sash]
rc: decide
depends: []
gates:
  - "DG rules (a) or (b) for the left half; DD#55 or DD#122 records the ruling. The right half follows from DG's 2026-12-15 ruling as journal 721 reads it, a reading that awaits his veto (DD#122 rule 8, SB4079)"
  - "under (a), n1 and n2 are rejected with a diagnostic naming the rule, in both backends, and n6 stays legal; the flipped specs are rewritten"

Moved here from `q-suppression-on-user-functions` (Q6) when that task
closed at the F6 wrap-up (journal 549). That section keeps the full
evidence table.

DG, 2026-10-28, on B81: a stage the compiler knows never writes to its
stdout should be an error on a pipe's left, and one it knows never reads
its stdin should be an error on the right.

| Id | Program | Result |
|---|---|---|
| n1 | `fn f { return 3 }` then `f \| /bin/cat` then `echo after` | rc 3, "f: command failed (exit 3)" |
| n2 | `: \| /bin/cat` then `echo after` | `after` |
| n6 | `fn f { /bin/true }` then `f \| /bin/cat` then `echo after` | `after` |
| n4 | `fn g { echo y }` then `/usr/bin/yes \| g` then `echo after` | `y`, rc 141, "/usr/bin/yes: command failed (exit 141)" |
| n5 | n4 with `- /usr/bin/yes \| g` | `y`, `after` |

- (a) DG's lean, limited to what the compiler knows in-process. A stage
  known never to write is an error on a pipe's left (n1, n2). A stage
  known never to read is an error on its right (n4's g). n6 stays legal,
  because `/bin/true` is an external. The left half needs W2's T1
  reaches-stdout analysis; the right half needs a new reads-stdin
  analysis. Flips pf.51, p518.10, p518.28, p518.29, pipeown.32 and 24.29,
  each of which pipes `:`.
- (b) Keep these pipes legal.

It cannot land before W2, the batch-531 port's stdout-taint step (not a
task file of its own). DG's taint remark, that `cmd "$(g)" | cat` should be a taint
error unless g is known to be clean, is W2's T1 (`batch-531-findings`
§18), and is already planned there.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: DG's 2026-10-28 statement is a "lean (a)", not a
ruling. The W2 blocker landed: W2a in journal 560 (outflow.1-.14) and W2b in
journal 561 (outown.1-.34). Probes unchanged: n1 exits rc 3 with "f: command
failed (exit 3)"; n2 and n6 print `after`; n4 exits rc 141. The flip list has
drifted: p518.28/.29 are now h128.p518.28/.29 (pipe_functions.sh:585,591);
pf.51, p518.10, pipeown.32 and 24.29 still use a `:` stage.

FLAG for DG: the question is ready for a ruling, (a) or (b).

## Note, 2026-12-14

Journal 718 re-expressed 24.29 as 24.31 (taint.sh), whose `readline` now
targets a local. It still pipes `:`, so 24.31 replaces 24.29 in the flip
list.

## Note, 2026-12-15 (journal 721)

On my reading of DG's ruling on the `/dev/stdin` bug, DD#122 rule 8
settles the right half; journal 721 lists that reading for his veto. DG
required that the pipe be read, and I applied that to every stage after the
first, including one that never reads its stdin at all. Such a stage is now
SB4079, in both backends. That is the reads-stdin analysis (a) called for,
and it did not need W2. Externals and non-literal command names count as
reading, so n6-like stages stay legal.

Remeasured on journal 721's tree, native:
- n4 is now SB4079 2:16, and n5 (`- /usr/bin/yes | g`) is SB4079 2:18.
- n1 still exits rc 3 with "f: command failed (exit 3)".
- n2 and n6 still print `after`.

The left half, a stage known never to write on a pipe's left (n1, n2), is
still DG's question. The gates now cover only that half.

The flip list changed as well. p518.10 was retired into p518.30, which still
pipes `:` but is already SB4078, so it no longer flips. pf.51,
h128.p518.28/.29, pipeown.32 and 24.31 still pipe `:`.

## Note, 2026-12-16 (journal 723)

DG narrowed DD#122 rule 8 (R2). A read beneath a redirect of fd 0 no
longer counts as reading the pipe, so SB4079 also refuses a stage whose
only reads are redirected. A stage that never reads its stdin is SB4079,
as before. The R2 proposal that DG accepted left journal 721's SB4079 item
unaffected, so the right half's reading still awaits his veto.

Remeasured on journal 723's tree, native, and unchanged from 2026-12-15:
- n4 is SB4079 2:16, and n5 is SB4079 2:18.
- n1 exits rc 3 with "f: command failed (exit 3)".
- n2 and n6 print `after`.

p518.30 is still SB4078, a `<&9` attached to a later stage, so the flip
list stands. Probes: `files/devstdin/tasks723/` in journal 723's session
folder.

A read that never runs still counts, since rule 8 is flow-insensitive.
fi2, `fn f { int n=0; if (( n > 0 )) { /bin/cat } }` as `raw | f`, where
`raw` echoes one line, compiles on journal 723's three builds. On the final
binary, native, it exited 141 with `raw` failing in 997 of 1,000 runs, and
0 with no output in the other 3. That is n4's SIGPIPE, made a race by a
producer that writes once. As I read it, whether a stage whose only read
may not run stays legal belongs to the right half's reading; journal 723
lists it for DG's veto. Runs: `files/devstdin/sb723/fi2-rerun/`, in the
same session folder.
