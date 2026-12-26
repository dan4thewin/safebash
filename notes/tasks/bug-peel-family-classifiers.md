title: "Bug: `$(- intrinsic …)`, a nested `keys` and a redirected predicate call skip classifiers that do not peel — ICEs, false SB5050, skipped checks"
status: done
outcome: pushed
priority: P1
kind: bug
component: [sash]
depends: []
gates:
  - "every program in the table is accepted with its control's behaviour or rejected with its control's diagnostic, in both backends — none panics and none prints a wrong value"
  - "one shared peel (or Suppressed/Redirected as statement attributes) serves every classifier named below; no new private peel"
  - "specs pin every row in both backends"
  - "B121: a redirected predicate call (y05, y06, y12, y18, y19) is SB4037 like its unredirected control (y24, y25, y20, y21), in both backends; its Suppressed half (y22, y23) follows the suppression rulings"
  - "batch-531-findings.md ticks B27, B43–B48, B50 and B121, and ticks B42 together with bug-reserved-names-in-arithmetic (which owns B42's `len HOME` half)"

## Resolution (journal 720)

[Journal 720](../journal/720-one-peel-three-views.md) ports session
80958ae7's patch onto DD139 and completes it. `Statement::peel_wrappers` is
the one peel through `-`, `!` and a redirect, and each caller picks a view:
- `Value`, what a capture binds, looks through `-` only;
- `Predicate`, the call a condition tests, looks through `!` and a redirect;
- `Stage`, what a stage or producer runs, looks through all three.

The gates:
1. Every row of the table but B47's first now gets its control's diagnostic
   or output in both backends, and none panics or prints a wrong value:
   B43 peel.1 (SB5039); B45 .2-.4 (SB5074, SB5040); B48 .5 (SB5025) and
   .6-.7, whose iterations run; B50 .10-.11 (SB4033); B27/B44 .24-.26;
   B42 .27-.28; B46 .29 (SB5062); B47's second row, `x=$(- arg -1)`, is
   SB5038 (lookup.43). B47's first row moved under journal 674, which made
   computed defaults legal: its control `x=$(arg 5 "$d")` now prints `z`,
   and `x=$(- arg 5 "$d")` is SB4076, "a defaulted `arg` lookup returns
   only text, so `-` has nothing to discard" (lookup.71 pins the rule with
   `arg 1`). That refusal comes from the rule that judges `-`, which the
   wrapped form reaches, so no peel is missing; I read it as meeting this
   gate's intent, and journal 720 records the reading for DG's veto. Beyond
   the table: .8 adds `for a in $(- argv)`, which runs, and .9 adds
   `x=$(- argv 1)`, which is SB5025; .30 and .31 are positives for a literal
   `join` separator and for a function's locals, slot and `args` under `-`;
   .37 pins B27's unwrapped sibling in a function body, fixed by journal
   645.
2. Every classifier named here reads the shared peel, through
   `Producer::value_command`, `ir::value_command`, `stage_body` or
   `predicate_body`, except two that need none because they visit every
   command wherever it stands: `collect_value_fn_operands` (through
   `walk_stmt_tree`, since journal 645) and `flag_operand_spelling`
   (through `check_operand_spelling`, since ab44e4de). The private peels
   are gone: validate's `peel_capture_wrappers` and a copy in
   `stmt_handlers.rs`. Validate and type_check now share one predicate
   traversal. type_check's own copy had kept B121's fault for SB4030
   (peel.38-.41). Seven shape predicates outside this table still match
   wrappers by hand;
   [the sweep task](sweep-private-duplicates-of-shared-walkers.md) lists
   them.
3. spec/peel.sh's 40 specs run in both backends and pin every row but
   B47's, which capture_cond.sh's lookup.43 and lookup.71 pin.
4. B121: y05, y06, y12, y18 and y19 are SB4037 like their controls, in both
   backends (peel.12-.16; .17 and .18 add a writable `||` and a `while`).
   peel.19 checks that a function which returns its status still works
   redirected in an `if`, under `!` and before `||`, and when the redirect
   fails to open. The Suppressed half, y22 and y23, is SB4076 and not SB4037
   (peel.21-.23), as Q1 and Q2 of q-suppression-on-user-functions require
   (implemented by F6, journal 547).
5. batch-531-findings ticks B27, B43-B48, B50 and B121. B42 stays unticked
   until bug-reserved-names-in-arithmetic, which owns its `len HOME` half,
   lands.

The work also found three faults of this family outside the table, each
fixed and pinned:
- N1: under `!`, a final stage redirected away from the capture escaped
  SB4075, and the capture condition bound the empty string (peel.32; .33 is
  its positive).
- N2: SB5009 named a wrapped `for` source "a command substitution" instead
  of its command (peel.34, fs.4).
- N3: SB5098 said a redirected capture in an attest predicate "runs
  something other than one plain command" (peel.35-.36).

## Lookup delivery, 2026-11-19

B47 is fixed by DD101's lookup implementation (journal 663).
~~`flag_input_lookup`, the replacement for the historical `flag_arg_builtin`,
uses `ir::single_value_command` for wrapped and unwrapped captures.~~
`lookup.43` and `.44` ~~and `.63`~~ pin negative and malformed indices
~~and a nonliteral default~~. ~~The default assertion requires SB4070 and
excludes SB4076: rejecting the now-statusless prefix later is not proof of
this fix. Reverting to the raw first statement makes those checks fail in
both backends.~~

~~The other classifier findings remain open.~~ The table and source
locations below are the original measurements, not a fresh census of the
whole family.

(2026-12-15) 4388dcfd (journal 674) replaced `flag_input_lookup` with
`flag_arg_call`, retired lookup.63 and made computed defaults legal, so the
suppressed default row is now SB4076 (lookup.71). DD139 replaced
`ir::single_value_command` with `Producer::value_command`. Journal 720
closes the other findings.

## Found

2026-10-27, while porting F1+F4 (batch-531 findings B27, B42–B48 and B50,
journal 537). F1+F4 ported B25 and B31, where a taint classifier did not
peel `-`. These are the open siblings, which the branch did not fix either.
They are **pre-existing**: every result below is the same at `8e28c61`
(before F1+F4) and with F1+F4, in both backends unless noted. F1+F4 does not
modify the functions involved.

| Finding | Program | Result | Control (no `-`, or not nested) |
|---|---|---|---|
| B27/B44 | `map m` / `m[a]=1` / `- keys m k` / `echo $(join k)` | SB5050 1:1, `m` never read | without `-`: prints `a` |
| B27/B44 | `map m=([a]=1)` / `if /bin/true { keys m k; echo "${k[0]}" }` | SB5050 | at top level: prints `a` |
| B27/B44 | `map m=([a]=1)` / `/bin/true && keys m k` / `echo "${k[0]}"` | SB5050 | at top level: prints `a` |
| B42 | `array a` / `a[0]=1` / `x=$(- len a)` / `echo $x` | SB5050, `a` never read | prints `1` |
| B42 | `array a=(1 2)` / `echo "$(- len a)"` | SB5050 | prints `2` |
| B43 | `x=$(- len nosuch)` / `echo $x` | native: compiler panics at `codegen/types.rs:285` (`find_array_slot`, "ICE: undefined arrlen: nosuch"); C: compiles and prints `4294939787` | `if [[ $(len nosuch) == 0 ]] { … }`: SB5039 |
| B45 | `array a` / `a[0]=1` / `str s=,` / `x=$(- join a $s)` | panics at `transform/expr_handlers.rs:443` (`join_intrinsic`: "join separator literal guaranteed by validate::flag_join_separator") | SB5074 |
| B45 | `x=$(- join)` | panics at `expr_handlers.rs:451` ("join arity guaranteed by validate::check_join_arity") | SB5040 |
| B45 | `array a` / `a[0]=1` / `x=$(- join a , extra)` | panics at `expr_handlers.rs:451` | SB5040 |
| B46 | `array a` / `a[0]=1` / `x=$(- len @a)` | panics at `transform/expressions.rs:498` (`literal_name_of`: "a non-literal expression reached literal_name_of") | SB5062 |
| B47 | `str d=z` / `x=$(- arg 5 "$d")` / `echo "${x:!}"` | prints `z` | SB4070: "an `$(arg N DEFAULT)` default is a literal…" |
| B47 | `x=$(- arg -1)` / `echo "${x:!}"` | compiles; at run time "sash: argv index out of range (requested -1, have 0..0)", rc 1 | SB5038: "`arg` index must not be negative — DD#60…" |
| B48 | `map m=([a]=1); x=$(- keys m); echo "$x"` | panics at `transform/stmt_handlers.rs:612` (`handle_keys`: "SB5073/SB4045 reject every `keys` statement but `keys m k`") | SB5025 |
| B48 | `map m=([a]=1)` / `for k in $(- keys m) { echo "$k" }` | SB5009 2:10 | prints `a` |
| B48 | `for a in $(- argv 1) { echo "${a:!}" }` | SB5009 1:10 | compiles and runs |
| B50 | `x=$(- sub abc b '\q')` / `echo $x` | prints `a\qc` | SB4033 |

`/` separates lines of the program. Line numbers of the panics are at
journal 537's commit; the `codegen/types.rs` panic exits 1, the others 101.

B49 stays with F5, where B53's rewrite carries it. B42's other half, `len
HOME`, is `bug-reserved-names-in-arithmetic`.

The branch `taint-walker-redesign` (e98fca8) has a partial B48 fix:
`for_head_keys` and `argv_splat_start` both read through
`ir::single_value_command`, which there peels through `value_command` (H063,
which moved to F5 with B49), and a unit test,
`an_argv_slice_does_not_discard_a_substitution_body_or_wrapper`, pins the
second. It is ledger rows H064, H065, H191 and H197 in `batch-531-hunks.tsv`,
dropped from the port because the iteration still draws SB5009 on the branch
(validate's splat recognisers do not peel). Use it as a reference, not a
patch; if F5 has landed `value_command` by then, reuse it.

Probes: `files/port-f1f4-probes.tar.gz`, directory `peel/` (b38, b42, b48,
b48q, b50, it, kr, len; controls in ctl/ and ctl2/), and `fin2/` (i2c).

## Cause (read, not yet confirmed by a fix)

Each check matches on the statement inside a capture, or on a statement's
kind, and none peels `StmtKind::Suppressed`:

- validate.rs `collect_value_fn_operands` (B27/B44) also does not recurse
  into nested statements, so a `keys` inside `if` or after `&&` is not a
  read of `m`.
- validate.rs `len_cmdsub_operand` (B42, B43), `join_call` (B45),
  `flag_operand_spelling` (B46), `flag_arg_builtin` (B47),
  `check_for_word` (B48's `for` rows) and `check_replacement_in_stmt` (B50).
- The lowering trusts those checks: `handle_keys`, `join_intrinsic` and
  `literal_name_of` panic, and `find_array_slot` panics on an array that does
  not exist.

Journal 495 ("five classifiers, one wrapper") recorded six earlier bugs of
this shape. `arg-negative-index-compile-reject` (done) fixed the unsuppressed
form of the `arg -1` row.

The `$?`/latch checker (`check_dq_stmt`) does not peel a suppressed compound
either. It judges every read inside `- if …` against the enclosing statement's
state. That is `bug-sb5012-sb5094-nested-body-flow`, together with the same
fault for capture, reader-loop and negated bodies.

## Fix direction

One peel authority, called by every classifier above. Or make
Suppressed/Redirected statement attributes rather than wrapper nodes, so
no classifier can forget them (the refinement F1's plan names). Each panic
above names the rule that should have fired, and after the fix each program
should get that rule's diagnostic, as its control does.

Q5 in `q-suppression-and-stage-residuals` is now settled (DG,
2026-11-08; DD70): result discard stays legal, with a separate error for
known pointless computation. `reject-pointless-statements` owns that
check and the affected advice/specs. Effectful or uncertain forms still
need this task's correct shared classifiers; rejecting a result-only
fixture is not proof that its underlying peel defect was repaired.

## B121: a redirected predicate call escapes SB4037

Found 2026-10-28 while porting F2. `f` is `fn f { echo x }`, a void
function with no `return`. Each program compiles, where its unredirected
control is SB4037 ("function `f` is used as a predicate but does not
`return` on every path"). Measured the same on base 1309385, the branch
e98fca8 and hand-parser 899179d, in both backends.

| Id | Program | Result | Control |
|---|---|---|---|
| y05 | `if f >/nonexistent/d/x { echo t } else { echo "e $?" }` then `echo after` | `e 1`, `after` | y24 `if f { … }`: SB4037 1:1 |
| y12 | `if f >/tmp/sash_y12 { echo t } else { echo e }` | `t` | y24 |
| y06 | `f >/nonexistent/d/x \|\| echo "h $?"` then `echo after` | `h 1`, `after` | y25 `f \|\| echo h`: SB4037 1:1 |
| y18 | `if ! f >/tmp/sash_y18 { echo t } else { echo e }` then `echo after` | `e`, `after` | y20 `if ! f { … }`: SB4037 1:1 |
| y19 | `if /bin/true && f >/tmp/sash_y19 { echo t } else { echo e }` then `echo after` | `t`, `after` | y21 `if /bin/true && f { … }`: SB4037 1:1 |

Cause: `validate.rs`'s `mark_predicate_operand` names a `Command`, a
one-command negated `Pipeline` and an `&&`/`||` `List`; its `_ => {}` drops
`StmtKind::Redirected` and `StmtKind::Suppressed`, so the call is never
marked as a predicate. Its feeders (`collect_predicate_uses_stmt`,
`mark_condition_predicate`) and the reporter
(`report_non_returning_predicates`) are not at fault. It is this family's
shape: one classifier that does not peel.

The Suppressed half is held. `if - f { … }` (y22) and
`if /bin/true && - f { … }` (y23) compile and print `x`, `t`, `after` in
both backends. What they should do depends on Q3 of
`q-suppression-and-stage-residuals` (`-` where the status is consumed) and
Q1/Q2 of `q-suppression-on-user-functions`. Fix direction: peel
`Redirected` now, through this task's shared peel; leave `Suppressed` to
those rulings.

(2026-10-30) Q1 and Q2 are ruled. A `-` directly on a call of a void
function is SB4076, implemented by F6 (journal 547). y22's and y23's f
prints `x` and has no `return`, so it is void, and F6 rejects both.
That does not fix the redirected calls. `if - status_f`, a `-` on a
call whose status the condition consumes, stays with
`q-suppression-and-stage-residuals` Q3.

**Closeout recheck, 2026-11-05 (`09a5bd49`, journal 570).** With the same
void `f`, all four distinct redirected forms still compile in native and C:
`if f >file`, `f >file || ...`, `if ! f >file` and
`if /bin/true && f >file`. Their outputs are respectively `yes`, empty,
`no` and `yes`, all exit 0, with a writable file in the harness's temporary
directory. The unredirected `if f` control gets SB4037.
`mark_predicate_operand` still has no `Redirected` arm
(`validate.rs:3937-3954` at this commit). B121 stays open here; neither
F6's suppressed-void repair nor the later captured-int-predicate repair
closes this wrapper gap. Sources and full mode xtraces are in
`files/port-closeout-probes.tar.gz`.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: partly fixed. 67e99309 (journal 645) fixed B27, B44 and
B42; ab44e4de (journal 705) makes B46 `$(- len @a)` SB5062; journal 663 fixed
B47. No spec pins the fixed `$(- len/join/keys …)` rows (B42, B44, B46). Still
wrong:
- B43 `x=$(- len nosuch)` ICEs natively at codegen/types.rs:341 ("undefined
  arrlen") and prints garbage in C.
- B45 `$(- join …)` panics at transform/expr_handlers.rs:590 and :598.
- B48a `$(- keys m)` panics at stmt_handlers.rs:781; B48b and B48c are SB5009.
- B50 prints `a\qc` (control: SB4033).
- B121's redirected void-predicate calls (y05, y06, y12, y18, y19) compile
  where their controls get SB4037, because mark_predicate_operand
  (validate.rs:4739-4755) has no Redirected arm. With `>/nonexistent/d/x`, y05
  and y06 now abort at run time ("No such file or directory", rc 1, in native
  and C) instead of printing `e 1`/`h 1`/`after`; a status-returning control
  `fn g { return 0 }` prints `e 1`.

## DD139 carrier, 2026-12-13

DD139 (journal 716) converts every capture to one producer before any later
pass reads it. `ir::single_value_command` is gone; the one peel for a
capture's value command is `Producer::value_command()`, which goes through
`ir::value_command`. The fix direction above should use it. Rechecked on the
DD139 tree against base `05a2a9f6`: every row of the table behaves the same,
in native. B48a's panic moved: a capture's producer is now lowered in place,
so `$(- keys m)` reaches `is_output_builtin` in `transform/expr_handlers.rs`
("a capture of Keys reached the transform") instead of `handle_keys`.

## The uncommitted patch, preserved and measured on DD139, 2026-12-14

Session 80958ae7 left an uncommitted patch for this task in main's worktree.
It changes `ir.rs`, `transform/control_flow.rs` and `validate.rs`
(+49/−62) and adds an untracked `spec/peel.sh` with 34 specs. The session
shut down on 2026-12-14 without committing it. DG chose to preserve it on a
branch and fast-forward main to the DD139 branch. It is on branch
`peel-wip-80958ae7` at `924a3957`, whose parent is `755ab7be`, and is
byte-identical to that worktree. I recorded it with `git commit-tree`, so no
hooks ran and it is unreviewed and ungated.

The patch adds `WrapperView {Value, Predicate, Stage}`, with
`Statement::peel_wrappers` and `predicate_body`. It routes `stage_body` and
`value_command` through the shared peel. It moves these classifiers onto that
peel: `for_head_keys`, `argv_splat_start`, `sole_cmdsub_command`,
`join_call`, `len_cmdsub_operand`, `stmt_is_collection_intrinsic`,
`check_replacement_in_stmt` and `is_argv_splat_stmt`.
`mark_predicate_operand` reads `predicate_body()`, and validate's
redirect-only `stmt_command` is deleted. It does not apply to DD139's tree,
because it calls `ir::single_value_command`, which DD139 removed.

I ran its `spec/peel.sh` without the patch at `457da06f`. It gives 21
failures and 13 passes, the same in native and C. Every unwrapped control
gets its expected diagnostic in both modes. Eighteen of the failures are this
task's open bugs:
- peel.1 (B43) ICEs natively with "undefined arrlen"; C prints 4294926441.
- peel.2-4 (B45) panic at `transform/expr_handlers.rs:592` and `:600`.
- peel.5 (B48a) panics at `expr_handlers.rs:242` (`is_output_builtin`).
- peel.6-8 (B48b, B48c) are a false SB5009.
- peel.9: `x=$(- argv 1)` is SB5063 ("argv's target must be a bare name").
  Its control is SB5025. The table above has no row for it.
- peel.10-11 (B50) print `a\qc`; peel.11 is the nested `gsub` form.
- peel.12-18 (B121): the redirected void predicates compile. peel.13 and .14
  abort at run time ("missing/predicate-out: No such file or directory",
  rc 1).

The other three, peel.31, .32 and .34, are SB5113 refusals: each captures
more than one statement. peel.34 pins the patch's own reported regression, a
false SB5039. Here it and its control are both SB5113, so that regression is
moot. DD139 leaves B121 untouched: that half is about predicates, not
captures.

A port onto DD139 changes the same three files (+38/−41):
- each `single_value_command(stmts)` becomes
  `capture.producer().value_command()`;
- `for_head_keys` uses `producer.value_command()?`;
- the argv unit test `an_argv_slice_does_not_discard_a_producer_wrapper`
  checks redirected, suppressed-redirect and negated producers.

With the port, 31 of the 34 specs pass in both modes. Only peel.31, .32 and
.34 fail, with SB5113. The 317 sash unit tests pass. I did not run a full
sweep or the gate. The diff is
`/home/dg/.copilot/session-state/3aa7d418-b532-4435-a433-23cc457c36a9/files/peel-p1-ported-onto-dd139.diff`
(194 lines, without `spec/peel.sh`), and it applies cleanly at `457da06f`.
Take `spec/peel.sh` from the branch. Before either lands:
- peel.31, .32 and .34 need re-aiming at one-producer captures, or dropping;
- the `peel.` ids need the database high-water check.

No `peel.*` id has a row in main's spec.db or in the DD139 branch's.

(2026-12-15) Both items are done.
[Journal 720](../journal/720-one-peel-three-views.md) lands the port and
completes it. The patch's peel.31, .32 and .34 are dropped, because DD139
refuses each with SB5113. Its .33 is now peel.31, and new specs fill
.32-.41. peel.20 was later retired as a rival of DD#74's tail specs. Before
gate 1, spec.db held no `peel.*` row, and gates 1-3 counted each new peel id
as first-ever (72, 2 and 8 across both modes).

(2026-12-26) Journal 741 refuses `-` on a capture of a builtin that returns
only its value (SB4076, `reject-statusless-intrinsic-suppression`). That
retires peel.1-9 and peel.27-31: rows B43, B45, B48, B42 and B46, the
`join` row and the function-locals row. Each of the 14 programs is now
SB4076 at the `-`, in both backends, before any classifier sees it.
errors.sh's supval block pins the refusal. The peel itself still serves
the surviving rows, peel.10-19, .21-26 and .32-41.
