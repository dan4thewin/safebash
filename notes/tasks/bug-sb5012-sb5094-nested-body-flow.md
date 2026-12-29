title: "Bug: SB5012/SB5094 check nested executable bodies against the enclosing statement's state, not the body's own flow"
status: open
priority: P2
kind: bug
component: [sash]
rc: want
depends: []
gates:
  - "no anonymous capture body remains (DD139 rules 2 and 4); a function a capture calls starts with unavailable status and no inherited latch, and caller-derived reads there get SB5012/SB5094 regardless of spelling, outer handling or nesting"
  - "legal handling, spawn/reap and latch reads in the body's own flow remain valid, as does access to a status saved into an enclosing binding"
  - "every capture producer's operands, including direct status/getcpid/waitstatus value expressions, read the surrounding context with a direct read's adjacency (DD139 rule 4; DD55 rule 4, DD126 rule 4)"
  - "every still-legal false row compiles and runs as its twin does, in both backends; capture rows holding a statement list or compound are not still-legal"
  - "every still-legal missed row draws its twin's code; the single-producer capture rows cb13, cb16, cl1 and ev12 read the surrounding context and keep their answers"
  - "still-legal controls keep their results; changed source contracts are migrated by their policy owners"
  - "focused specs pin each distinct defect in both backends with pre-fix or targeted reversion failures; preservation controls and the predicted ordinary gate pass"
  - "group-only rows become retire-command-groups refusals; consumed if/loop rows become q-compound-as-condition refusals; capture rows holding a statement list or compound become DD139 rule 2 refusals owned by enforce-capture-single-producer; none is claimed as a nested-flow fix"

## Entry policy settled, 2026-11-07

Superseded for captures by DD139 rule 4, which DG accepted on 2026-12-13
(DD139's F1): no anonymous capture body remains, and a producer's operands
read the surrounding context. A called function's body still starts fresh.
The DD139 section below has the consequences.

DG chose **"no inheritance"**: an anonymous capture body starts without
the caller's `$?`, like a named function body. Its own handling flow can
make status available. DD55/DD86 and journal 586 record the decision;
DD126's existing fresh-function latch rule applies to captures too.
The entry-state question is closed, but this P2 implementation bug remains
open. No checker repair is included in the decision recording.

Freshness belongs to executable body entry, not every `$()` token.
Direct `$(status)`, `$(getcpid)` and `$(waitstatus)` are value reads in the
surrounding context. Inside a real capture body, those same reads use its
own context and cannot borrow an outer permission. Preserve the canonical
punctuation and arithmetic spellings. Saving a status at a legal outer
handling position and reading that ordinary binding inside remains valid.

## Evidence scope

DD68's 2026-11-09 no-result rule also settles the consumed `if`/loop
cases: they must reject (`q-compound-as-condition`, journal 597).
Group retirement and compound-suppression refusals retain their own
owners. This task still covers legal capture/reader bodies and ordinary
statement execution, including the conditional-block shorthands through
their `if` flow. An earlier refusal is not evidence that those bodies'
status/latch checks were repaired.

The tables below retain the original measurements, not new results.
Revalidate them against the current DDs when implementing, including
separately settled return-kind and compound-suppression changes. The
entry-state table now specifies the required refusals; the historical
claim that no existing spec would change is not a sweep prediction.

## Found

2026-10-27, while porting F1+F4 (journal 537). Pre-existing at `8e28c61`,
unchanged by F1+F4, and the same on `taint-walker-redesign` (`e98fca8`); both
backends. A *twin* is the same flow written where the checker follows it: in a
function body, at top level, or without the wrapper.

`⏎` marks a newline.

### Capture bodies

False rejections:

| Program | Result | Twin |
|---|---|---|
| cb1 `echo "$(echo a; echo $?)"` | SB5012 1:22 | cb7 `fn g { /bin/true; echo "in=$?" } ⏎ g` prints `in=0` |
| cb2 `x=$(/bin/true; echo "in=$?") ⏎ echo "${x:!}"` | SB5012 1:21 | cb7 |
| cb3 `x=$(if /bin/sh -c "exit 3" { echo t } else { echo "in=$?" }) ⏎ echo "${x:!}"` | SB5012 1:51 | cb6 (the same `if` in `fn g`) prints `in=3` |
| cb4 `fn g { x=$(/bin/true; echo "in=$?"); echo "${x:!}" } ⏎ g` | SB5012 1:28 | cb7 |
| cl2 `x=$(- /bin/true & ⏎ - wait $! ⏎ echo "[$(waitstatus)]") ⏎ echo "${x:!}"` | SB5094 2:8 and 3:6 | cl4 (the same body in `fn g`) prints `[0]` |
| cl9 `- /bin/sh -c "exit 4" & ⏎ x=$(int tot=0 ⏎ while (( wait > 0 )) { int s=$(waitstatus); tot=$(( tot + s )) } ⏎ echo "tot=$tot") ⏎ echo "${x:!}"` | SB5094 3:30 | cl10 (the same body in `fn g`) prints `tot=4` |

Missed:

| Program | Prints | Twin |
|---|---|---|
| cb8 `echo hi ⏎ x=$(- /bin/false; echo "in=$?") ⏎ echo "${x:!}"` | `hi`, `in=1` | cb10 `- /bin/false ⏎ echo "[$?]"` SB5012 2:6; cb12 (in `fn g`) 1:27 |
| cb9 `echo hi ⏎ x=$(/bin/sh -c "exit 3" \|\| :; echo "in=$?") ⏎ echo "${x:!}"` | `hi`, `in=0` | cb11 `/bin/sh -c "exit 3" \|\| : ⏎ echo "[$?]"` SB5012 2:6; cb17 (in `fn g`) 2:6 |
| cb18 `x=$(if (( (status) == 0 )) { echo y } else { echo n }) ⏎ echo "${x:!}"` | `y` | cb19 (top level) SB5012 1:4; cb20 (in `fn g`) 1:11 |
| cl3 `- /bin/true & ⏎ x=$(echo hi; echo "$!") ⏎ if [[ -n "${x:!}" ]] { echo nonempty }` | `nonempty` | cl6 `fn g { - /bin/true & ⏎ echo hi ⏎ echo "$!" } ⏎ g` SB5094 3:6 |
| cl7 `x=$(if (( (waitstatus) == 0 )) { echo y } else { echo n }) ⏎ echo "${x:!}"` | `n` | cl8 (top level) SB5094 1:4 |

Controls:

| Program | Result |
|---|---|
| cb5 `echo hi ⏎ echo "$(echo a; echo $?)"` (the shape of 23.31, which DD139 retired; 23.33 is its function form) | prints `hi`, `a`, `0` |
| cb21 `x=$(echo "[$(( (status) ))]") ⏎ echo "${x:!}"` | SB5012 1:10 |

Each verdict above is taken from whatever precedes the enclosing statement:
cb1 and cb5 differ only in a leading `echo hi`.

### A pipeline's reader body

`${x:!}` keeps `bug-validator-taints-clean-pipe-while-reader`'s false SB5020
out of the way (w5, with a plain `$x`, is SB5020 2:48).

| Program | Result | Twin (no pipe) |
|---|---|---|
| p1 `echo a \| while readline x { /bin/true; echo "in=$?"; echo "${x:!}" }` | SB5012 1:45 | p1t: legal |
| p2 `echo hi ⏎ echo a \| while readline x { - /bin/false; echo "in=$?"; echo "${x:!}" }` | prints `hi`, `in=1`, `a` | p2t: SB5012 2:39 |
| l3 `echo a \| while readline x { - /bin/true & ⏎ - wait $!; echo "${x:!}" }` | SB5094 2:8 | l3t: legal |
| b17d `/bin/printf "1\n2\n" \| while readline x { attest x [[ -n $x ]] ⏎ echo "got $x" & ⏎ int p=$! ⏎ int r=$(wait $p) ⏎ int s=$(waitstatus) ⏎ echo "s=$s r=$(( r == p ))" } ⏎ echo done` | SB5094 4:9 and 6:9, every version (found in F2, journal 539; `files/port-f2-probes.tar.gz` `sp/b17d.sh`) | legal |

### `-`-wrapped compounds

At a statement's head `-` takes the whole statement (DD55 addendum, line 373),
and the body runs that way: `- if /bin/true { /bin/false; echo after }`, its
`for` and `while` forms (s1-s3) print `after` and carry on.

| Program | Result | Twin |
|---|---|---|
| p3 `echo hi ⏎ - if /bin/true { - /bin/false; echo "in=$?" }` | prints `hi`, `in=1` | w2t (no `-`): SB5012 2:35 |
| p5 `echo hi ⏎ - if /bin/true { /bin/false; echo "in=$?" }` | prints `hi`, `in=1` | cb10: SB5012 2:6 |
| l2 `- /bin/true & ⏎ - if /bin/true { echo "$!" }` | prints a pid | l2t (no `-`): SB5094 2:21 |
| w3 `- if /bin/sh -c "exit 3" { echo t } else { echo "in=$?" }` | SB5012 1:49 | w0 (no `-`) prints `in=3` |
| w3b: w3 after `echo hi` | prints `hi`, `in=3` | — |
| p4 `- for i in a b { /bin/true; echo "$? $i" }` | SB5012 1:34, "no preceding command" | — |
| p4b: p4 after `echo hi` | prints `hi`, `0 a`, `0 b` | cb10: SB5012 2:6 |

Two readings here are decide-and-report:

- **w3 is a false SB5012.** `-` discards the statement's status for the
  statements after it. The condition's status still feeds its own branch, as
  DD55:41-47 has it, and w3b reads 3 at run time.
- **p4's SB5012 is right for the wrong reason.** Every command under the `-` is
  suppressed, so DD55:26-29 makes a `$?` read after one a compile error, as
  for `- cmd` (cb10). The message blames a missing command. p4b and p5 are
  missed.

l1 `- if /bin/true { - /bin/true & ⏎ - wait $! }` is SB5094 2:8, but so is its
plain twin l1t: that is `bug-handling-branch-drops-latch`, not this task.

### Negated compounds (historical; now require rejection)

General-group rows now require rejection under `retire-command-groups`
(DD70, journal 596). The consumed `if`/loop rows also require rejection
under `q-compound-as-condition` (DD68, journal 597): `!` cannot consume
a statement's nonexistent result. The un-negated twins n3t and n4t
were SB4023.

The accepted `&&`/`||` block shorthands must instead follow their
ordinary `if` flow. An earlier group-syntax refusal does not prove a
status/latch-flow fix, nor does the new result-use refusal; preserve
that evidence with still-legal bodies.

| Program | Result | Twin |
|---|---|---|
| n3 `echo hi ⏎ ! { - /bin/false; echo "in=$?" } && echo y` | prints `hi`, `in=1` (exit 1: the list is false) | cb10, cb12: SB5012 |
| n4 `! { /bin/true; echo "in=$?" } \|\| echo n` | SB5012 1:21 | cb7: `in=0` |
| rp1 `fn f { return ! { /bin/true; echo "in=$?" } } ⏎ if f { echo y } else { echo n }` | SB5012 1:35 | cb7 |
| rp2 `fn f { /bin/true ⏎ return ! { - /bin/false; echo "in=$?" } } ⏎ if f { echo y } else { echo n }` | prints `in=1`, `n` | cb12: SB5012 |
| nf1 `if ! for x in a { /bin/true; echo "in=$? $x" } \|\| /bin/true { echo y }` | SB5012 1:35 | p4t: `0 a`, `0 b` |
| nf2 `echo hi ⏎ if ! for x in a { - /bin/false; echo "in=$? $x" } \|\| /bin/true { echo y }` | prints `hi`, `in=1 a`, `y` | cb10: SB5012 |

Out of scope: a `!`-wrapped group as a header condition is SB4027 since F1+F4
(n1, n2; before it, n1 was SB5012 1:24 and n2 printed `in=1`). A redirected
compound reader loop is SB4021 (r1, r2).

Probes: `files/port-f1f4-probes.tar.gz`, directories `cb/` (cb*, cl*, ev*),
`wr/` and `wr2/`.

## Why it is a bug

- DD86 makes an executable `$( )` body an anonymous function body with its
  own validation and lexical context, subject to the capture's result
  contract. The 2026-11-07 entry rule is now explicit too. The historical
  capture rows and their `fn` twins get different flow verdicts.
- DD126 requires a fresh function context and a latch read in the statement
  immediately after its write. cl2, cl9 and l3 write and read inside one body
  and are rejected. cl3, cl7 and l2 read a latch that this rule makes stale
  there (l2's read is inside an `if` body, which DD126 says the latch does
  not cross), and are accepted.
- DD55 forbids `$?` after `- cmd` and requires it to be the first evaluated
  expression in a legal handling position. A wrapper cannot grant the
  body's reads permission from an unrelated enclosing statement.

## Cause at filing

`check_dq_stmt` (validate.rs 3311-3330) has its own arms for List, Group,
Function, If, While, For and Case. Every other kind goes to `check_dq_leaf`
(3452-3466), and the statement's latch then comes from `latch_after(stmt)`
(3329). Four shapes reach the leaf arm with a body inside them:

- a `Suppressed` compound (`- if …`);
- a negated compound as a list operand or a `return` producer (a `!`-wrapped
  Pipeline);
- a Pipeline whose final stage is the reader loop;
- any statement holding a capture.

The leaf judges every read below it against the statement's incoming state:

- `$?`: `stmt_uses_status` (3701-3705) → `find_status_reads` (3664-3673) →
  `walk_exprs_in_stmt` (3230-3232) → `ir::walk_all_exprs` (ir.rs 389-396).
  That recurses through `child_bodies` (91-95), which is `structural_bodies`
  (119-143) plus `cmdsub_bodies` (107-115).
- The latch: `check_latch_reads` (3470-3482) → `find_latch_reads`
  (3503-3507) → `find_one_latch_read` (3517-3526), the same walk.
- `(( ))` statements in a nested body are not seen at all.
  `arith_test_names_intrinsic` (3692-3699) looks only at the top statement's
  own kind (cb18, cl7; and cl9's `while (( wait > 0 ))` is not a reap).

The model to follow is `check_dq_function` (3380-3385): a fresh
`FlowState::new(StatusState::Undefined)` and `check_dq_stmt` for each
statement. `latch_after` (3339-3347) and `stmt_backgrounds_job` (3351-3358)
already peel Suppressed and Redirected. The other dispatchers are
`check_dq_list` 3362-3370, `check_dq_if` 3391-3407, `check_dq_while`
3412-3421, `check_dq_for` 3427-3433, `check_dq_case` 3438-3446,
`check_dq_stmt_branch` 3729-3740 and `check_dq_body_branch` 3743-3754.

## Fix direction

- Give each executable capture body a fresh status/latch `FlowState`, as
  named bodies already have. Check its statements in order rather than
  judging its reads against the enclosing statement. Nested bodies start
  fresh in turn.
- Stop the enclosing status/latch read collectors at executable body
  boundaries, using the existing shared body/expression classification.
  Do not treat direct intrinsic value reads as new bodies merely because
  their spelling or AST uses command substitution.
- Structural branches and reader loops still derive their entry flow from
  their own conditions and existing DD55/DD126 rules. Do not initialize
  every block as a fresh function or erase a body's internally established
  handling status.
- Peel `-` and model what it discards: a `$?` read after a suppressed command
  is SB5012, but a condition still feeds its own branch (w3, w3b).
- Check a pipeline's reader body as a plain `while` body (p1t, p2t and l3t
  are the oracle), and a negated compound's body as the plain compound's.
- Cover both codes, and the `(( ))` statements in each body.

## Capture-entry regressions required by the ruling

No outer status or latch permission enters the body. The caller's
left-to-right order remains independently required, but no ordering can
make these inherited body reads legal. Nor should a runtime zero replace
the missing permission.

| Program | Recorded result | Required under the entry rule |
|---|---|---|
| cb13 `echo hi ⏎ x=$(echo "in=$?") ⏎ echo "${x:!}"` | prints `hi`, `in=0` | SB5012 inside the capture |
| cb16 `if /bin/sh -c "exit 3" { echo t } else { x=$(echo "in=$?"); echo "$x" }` | prints `in=3` | SB5012 inside the capture |
| cl1 `- /bin/true & ⏎ x=$(echo "$!") ⏎ if [[ -n "${x:!}" ]] { echo nonempty }` | prints `nonempty` | SB5094 inside the capture |
| ev12 `/bin/sh -c "exit 3" \|\| echo "$(echo "in=$?")"` | prints `in=3` | SB5012 inside the capture |
| ev14 `fn t { /bin/true } ⏎ /bin/sh -c "exit 3" \|\| echo "$(echo "in=$?")" "$(t)"` | prints `in=0`: `$(t)` runs first (bash prints `in=3`) | SB5012 inside the capture |
| ev13 `fn t { /bin/sh -c "exit 5" \|\| : } ⏎ /bin/sh -c "exit 3" \|\| echo "$(t)" "$(echo "in=$?")"` | prints ` in=0`, the status `$(t)` left | SB5012 inside the capture |
| cl5 `fn g { echo "$!" } ⏎ - /bin/true & ⏎ x=$(g) ⏎ …` | SB5094 1:13: a named body does not inherit | Preserve the named-body refusal |
| cb14 `echo hi ⏎ fn f { echo "in=$?" } ⏎ f` | SB5012 2:13 | Preserve the named-body refusal |
| cb15 `echo hi ⏎ x="in=$?" ⏎ echo "$x"` | prints `hi`, `in=0` | No capture body; existing outer DD55 rules are unchanged |

ev13 and ev14 were run on `8e28c61` and the F1+F4 tree. The branch rejects
both with SB5020 (B114).

Required positive controls include a capture's own handled failure
(cb3/cb6), fresh body-local spawn/reap latches (cl2/cl4), and a wait inside
the body establishing a new latch after reaping an existing process-owned
child (cl9/cl10). Preserve direct status/latch intrinsic reads in legal
outer contexts and a status explicitly saved into an enclosing binding.
Exercise nested bodies and equivalent punctuation/intrinsic/arithmetic
reads without allowing an unrelated diagnostic to satisfy the assertion.
Choose fresh spec ids and predict the sweep from the current database,
not from this filing's old counts.

## Not this task

- Left-to-right evaluation (ev5-ev11): the accepted rule's implementation
  is in `q-capture-hoisting-order`, `batch-531-findings` §12. ev12-ev14's
  inherited reads now belong to this task's refusal coverage instead.
- The latch dropped after a branch's first statement (l1):
  `bug-handling-branch-drops-latch`.
- What SB5012 says ("no preceding command"):
  `bug-sb5012-message-names-no-command`.
- The false SB5020 on a clean pipe's reader variable (w5):
  `bug-validator-taints-clean-pipe-while-reader`.
- Refusing consumed `if`/loop results, including through `!`:
  `q-compound-as-condition` (landed as DD143, journal 750).

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: sampled rows unchanged. False rejections: cb1, cb2
(SB5012 at 1:21), cb3, cl2 (SB5094 at 2:8 and 3:6), p1 and w3 (SB5012 at
1:49). Misses that compile: cb8, cb13, cl1, cb18, p2 and p5. Controls: cb5
runs; cb14 is SB5012. The references to
bug-validator-taints-clean-pipe-while-reader's "false SB5020" (w5) are stale:
that task is superseded by DD127, so w5's SB5020 is correct and `${x:!}` is
required handling, not a workaround. bug-sb5012-message-names-no-command is
done (journal 684); cb2's "no preceding command" text follows from its false
rejection.

## DD139, 2026-12-13

[DD139](../decisions/DD139-capture-single-producer.md) makes a capture an
assignment from one producer, not a body (rules 1, 2 and 4; journal 714).
Rule 4 lets a producer's operands read the surrounding `$?` and `$!`, with
the adjacency a direct read has there. That reverses the 2026-11-07 entry
rule above. DG accepted it on 2026-12-13 (DD139's F1), and the header's
gates now follow it.

- Each capture row whose capture holds a statement list or a compound
  becomes a rule 2 refusal owned by
  [enforce-capture-single-producer](enforce-capture-single-producer.md),
  not a nested-flow fix:
  - the false rejections cb1-cb4, cl2 and cl9;
  - the misses cb8, cb9, cb18, cl3 and cl7;
  - the control cb5.

  Their `fn g` twins keep their verdicts and are the oracle for the hoisted
  forms. The required positive controls become the twins cb6, cl4 and cl10.
- The capture-entry table's required refusals are superseded for its
  single-producer rows (DD139's F1). cb13, cb16, cl1 and ev12 capture one
  `echo` whose operand reads the surrounding context. On 755ab7be they print
  `in=0`, `in=3`, `nonempty` and `in=3` in native and C, which are rule 4's
  answers.
- ev14 and ev13 have the shapes of
  [q-capture-hoisting-order](q-capture-hoisting-order.md)'s two `$?` rows:
  - ev14 must read 3; with `--no-taint` it already prints `in=3`. Row 1
    itself still prints `[0] `, because its `$?` is a plain word.
  - ev13 must be SB5012; with `--no-taint` it prints ` in=0`, the status
    `$(t)` left.

  By default both stop earlier at SB5020 on `$(t)` (B114). Left-to-right
  evaluation owns both.
- cb21 stays SB5012: its `echo` operand reads the top-level context, where
  no command precedes it. cl5 and cb14 keep their named-body refusals,
  because a called function keeps its own fresh contexts (rule 4). cb15 is
  unchanged. All three refusals are the same in native and C on 755ab7be.

The gates were revised on 2026-12-13 for DD139's F1:
- gate 1 has no anonymous body left to start fresh;
- gate 3's preserved surrounding context covers every producer operand, not
  only direct intrinsic reads;
- gates 4 and 5 lose the capture rows;
- gate 8 gains DD139 rule 2 refusals beside its group and consumed-compound
  refusals.

The capture parts of "Why it is a bug" (DD86's anonymous function body),
"Cause at filing" (a statement holding a capture) and the first two "Fix
direction" bullets are superseded. Judging one producer's operands against
the enclosing statement's state is rule 4's model, subject to left-to-right
order. The remaining scope is independent of DD139:
- the reader-body rows p1, p2, l3 and b17d;
- the `-`-wrapped compound rows;
- the `&&`/`||` shorthands' `if` flow;
- the negated-compound history.

Enforcement landed with
[journal 716](../journal/716-one-producer-enforced.md), which meets gate 8's
capture part. I probed the capture rows on that tree, with and without
`--no-taint`. Each statement-list or compound row draws exactly one
diagnostic, a located SB5113:
- cb1 at 1:6 and cb5 at 2:6, the quoted word holding the capture;
- cb2 and cl2 at 1:3, and cb8, cb9, cl3 and cl9 at 2:3, the `$(`;
- cb3, cb18 and cl7 at 1:5, the lone `if`;
- cb4 at 1:10.

cb13, cb16, cl1 and ev12 still print `in=0`, `in=3`, `nonempty` and `in=3`.
cb21 stays SB5012 at 1:10, cl5 stays SB5094 at 1:13 and cb14 stays SB5012 at
2:13. The scope listed above remains open.

## DD143, 2026-12-29

nf1 and nf2 are now SB4083 at their `for` (1:6 and 2:6): a loop has no
status for `!` to invert (DD143, journal 750). Like the group rows, that
refusal is not a nested-flow fix. The bodies' legal forms are a plain `for`
statement, p4t, whose `0 a`, `0 b` is the oracle, and a function body.
