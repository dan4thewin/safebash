title: "One peel, three views"
date: 2026-12-15

# One peel, three views

On 2026-12-15 DG asked me to "tackle the peel bug, make such use of the WIP
code as seems worthwhile". The bug is
[bug-peel-family-classifiers](../tasks/bug-peel-family-classifiers.md), the
P1 in the first item of the backlog chain he directed on 2026-12-11. A
classifier that matched a statement's kind, or a capture producer's kind,
did not look through `-`, `!` or a redirect. Batch-531's findings measured
what followed: a wrapped form skipped its check, drew another form's
diagnostic, or reached an ICE. Session 80958ae7 had left an uncommitted
patch for it that conflicts with DD139, and
[journal 719](719-disposal-before-overwrite.md) preserved that patch on
`peel-wip-80958ae7` at `924a3957`.

The rulings applied here are DG's:
- DD#55: "`- cmd` suppresses the implicit check. The command runs, its exit
  status is discarded."
- DD#74, with his 2026-09-07 addendum: "the TAIL of an `&&`/`||`
  *statement* is not a predicate".
- DD#139: a capture holds one producer.
- Q1 and Q2 of
  [q-suppression-on-user-functions](../tasks/q-suppression-on-user-functions.md),
  implemented by F6 in
  [journal 547](547-a-non-void-functions-answer-is-handled.md).
- [Journal 674](674-general-lookup-defaults.md)'s computed defaults:
  "implement arg and getenv supporting general values for the default".

I ported the patch, completed it and chose what to keep. The choices DG did
not make are listed under "Decisions made without asking".

## From the WIP

The patch (session 80958ae7) contributed the design and most of the moves:
- `WrapperView` and `Statement::peel_wrappers`, which then returned only the
  statement, and `predicate_body`. It also routed `stage_body` and
  `ir::value_command` through the peel.
- The classifier moves onto those views: `for_head_keys`,
  `argv_splat_start`, `sole_cmdsub_command`, `join_call`,
  `len_cmdsub_operand`, `stmt_is_collection_intrinsic`,
  `check_replacement_in_stmt` and `is_argv_splat_stmt`.
- `mark_predicate_operand`'s hand match replaced by `predicate_body`, and
  the deletion of `stmt_command`.
- New cases for the argv unit test, which dates from `1bc9e84e`. With
  `Value` looking through `-`, `$(- argv)` is a slice, so the patch replaced
  the suppressed case with a suppressed redirect and added a negated one.
- Specs .1-.30, and its .33, which is now peel.31.

DD139 refuses the patch's .31, .32 and .34 with SB5113, since each captures
more than one statement, so I dropped them. .34 pinned the patch's own
reported regression, a false SB5039, which DD139 makes moot. I later retired
the patch's .20 (see "Retiring peel.20").

The port onto DD139 is mine:
- each `single_value_command(stmts)` became
  `capture.producer().value_command()`;
- `for_head_keys` uses `producer.value_command()?`;
- `argv_splat_start` uses `capture.producer().value_command()?`;
- the argv unit test, which DD139 moved onto producers as
  `an_argv_slice_does_not_discard_a_producer_wrapper`, takes the patch's
  three wrapper cases: redirected, suppressed-redirect and negated.

## One peel, three views

`Statement::peel_wrappers` (`ir.rs`) is one loop through `-` (`Suppressed`),
`!` (`Negated`) and a redirect (`Redirected`). It returns the statement
beneath, with the redirects it looked through. Each caller picks a view:

| View | Looks through | The question | Entry points |
|---|---|---|---|
| `Value` | `-` | what a capture binds | `ir::value_command`, `Producer::value_command` |
| `Predicate` | `!` and a redirect | the call whose status a condition tests | `predicate_body`, `for_each_predicate_call` |
| `Stage` | all three | what a stage or a producer runs | `stage_body`, `stage_body_and_redirects` |

Each view stops where its question does:
- `Value` keeps a redirect. Every intrinsic refuses one at parse time
  (SB4046), and the kind of a redirected function capture belongs to
  [bug-int-capture-redirect-switches-kind](../tasks/bug-int-capture-redirect-switches-kind.md).
  `value_command`'s doc names that task as the owner of the boundary.
- `Predicate` keeps `-`. What a suppressed call means where its status is
  consumed is for the suppression rules (SB4076, Q1 and Q2). Control (c)
  pins it.
- `Stage` looks through everything, because a stage or producer runs the
  command beneath whatever wraps it.

The views share one loop, so no classifier needs a private peel.
`stage_marks`, which reports a stage's `-` and `!` as flags, stays as it
was.

## What I added

The redirect list. `peel_wrappers` returns the redirects it passed, and
`stage_body_and_redirects` hands them to a classifier that judges redirects
as well as the command beneath them. SB4075's `stmt_can_write_capture` is
that classifier.

The private peels are gone:
- validate's `peel_capture_wrappers`, which looked through `-` and a
  redirect but not `!`;
- its copy in `transform/stmt_handlers.rs`, whose
  `capture_condition_head_is_user_fn` now uses `stage_body`.

`attempts.rs`'s `status_capture` peeled with `stage_marks` and then one
redirect layer; it now uses `stage_body`. `AttemptSites::contains` keeps its
own match, and a new doc says why: it mirrors where attempts are recorded,
so it looks through a redirect but not `-` or `!`.

One predicate traversal. Validate (SB4037's predicate marking) and
type_check (SB4030's int-function check) each kept a private copy of DD#74's
boolean contexts. Both now visit every statement with `walk_stmt_tree` and
call `Statement::for_each_introduced_predicate_call`, which reaches each
call through `for_each_predicate_call`:
- the last statement of an `if`, `elif`, `while`, `until` or C-`for`
  condition;
- a `!` operand;
- the left operand of an `&&`/`||` statement, but not its tail (DG,
  2026-09-07).

Inside a condition, both operands of `&&`/`||` count. Callers must tolerate
repeats: `if ! f` reaches `f` through the `if` and again through the `!`.
Validate's side is `mark_predicate_call`, extracted from
`collect_predicate_uses`.

### The SB4030 copy

type_check's copy (`stmt_predicate_positions`, `if_predicate_positions`,
`condition_predicate` and `predicate_operand`) never peeled anything.
`predicate_operand`'s doc said it "Mirrors `validate::mark_predicate_operand`".
The patch's B121 fix taught validate's copy to look through a redirect, so a
redirected void predicate became SB4037. type_check's copy went on accepting
`if f >/dev/null` on an `-> int` function, where SB4030 should fire.

A probe found it: `if f >/dev/null` compiled. My census of partial peels
had missed the copy, because it looked for peels that stop short and this
one did not start.

With `fn f -> int { return 0 }` on line 1, these compile on base and are now
SB4030, "int function `f` used in boolean context":

| Program | Base | Now |
|---|---|---|
| `if f >/dev/null { echo y } else { echo n }` | prints `y` | 2:4 |
| `while f 2>/dev/null { break }; echo after` | prints `after` | 2:7 |
| `f >/dev/null \|\| echo fb` | prints nothing | 2:1 |
| `if ! f >/dev/null { echo y } else { echo n }` | prints `n` | 2:6 |
| `if /bin/true && f >/dev/null { echo y } else { echo n }` | prints `y` | 2:17 |

The unredirected control `if f` is SB4030 at 2:4 on both builds.
peel.38-.41 pin one arm each: an `if` condition, a `!` in a `while`
condition, a statement's `&&` left operand, and an operand of a list inside
a condition.

Journals 441 and 456 record the same shape: a fix reached one
implementation, and a second copy kept the bug.

### N1-N3

Moving the classifiers exposed three faults outside the task's table. Each
is fixed and pinned:
- **N1.** In `if x=$(/bin/echo a | ! /bin/cat >abandoned-out)`, the
  negated last stage's redirect leaves the capture nothing to read. It
  escaped SB4075, and the condition bound the empty string. The old peel did
  not look through `!`, although the comment on the wrapper arms said it
  did, so the `Negated` arm answered `true`, "could still write the
  capture". `stmt_can_write_capture` now peels with
  `stage_body_and_redirects`, and its three wrapper arms are `unreachable!`.
  peel.32 pins SB4075 at 1:6. peel.33 is the positive: with `2>kept-err`
  the program prints `n[1][a]`.
- **N2.** SB5009 called a wrapped `for` source "a command substitution"
  instead of naming its command. `for v in $(- /bin/echo a 2>/dev/null)` now
  says "`$(/bin/echo)` in a for-loop is a single scalar" (peel.34, at 1:10).
  control_flow.sh's fs.4 now asserts the full text for `$(- getenv HOME)`;
  it had asserted only the code.
- **N3.** SB5098 said a redirected capture in an attest predicate "runs
  something other than one plain command". `capture_in_predicate` now uses
  `stage_body`, and the message names the function (peel.35) or external
  (peel.36), as it does for a bare capture. It scored cc 9 / cog 5 before I
  extracted `sub_sugar_note`, over the gate's cognitive bar of 4.22, and 6/4
  after.

## Specs

[spec/peel.sh](../../spec/peel.sh) runs in both backends, `plan=40`, with
ids .1-.19 and .21-.41. Before gate 1, spec.db held no `peel.*` row.

| Ids | Row | What it pins |
|---|---|---|
| .1 | B43 | `$(- len nosuch)` is SB5039 and names `len nosuch` |
| .2-.4 | B45 | SB5074 and SB5040 |
| .5-.9 | B48 | .5 SB5025; .6-.8 iterations that run (.8 `for a in $(- argv)`); .9 `x=$(- argv 1)` SB5025 |
| .10-.11 | B50 | SB4033 for `sub` and `gsub` |
| .12-.18 | B121 | a redirected void predicate call is SB4037: in an `if` (.12), when its redirect cannot open (.13, .14), under `!` (.15), after `&&` in a condition (.16), before `\|\|` (.14, .17), in a `while` (.18) |
| .19 | B121 | a redirected status function still works in an `if`, under `!`, before `\|\|`, and when its redirect fails to open |
| .21-.23 | B121 | the Suppressed half is SB4076, not SB4037 |
| .24-.26 | B27, B44 | `keys` reads its map under `-` (.24), in an `if` body (.25), after `&&` (.26) |
| .27-.28 | B42 | `$(- len a)` |
| .29 | B46 | SB5062 |
| .30-.31 | | positives: `$(- join a …)` with quoted literal separators, including an empty one (.30); a function's locals, slot and `args` under `-` (.31) |
| .32-.36 | N1-N3 | as above |
| .37 | B27 | the unwrapped form in a function body (journal 645's fix) |
| .38-.41 | SB4030 | at 2:4, 2:9, 2:1 and 2:17 |

B47's rows are pinned elsewhere. Its second row, `x=$(- arg -1)`, is SB5038
(lookup.43). Its first row moved under journal 674, which made computed
defaults legal: the control `x=$(arg 5 "$d")` now prints `z`, and
`x=$(- arg 5 "$d")` is SB4076, "a defaulted `arg` lookup returns only text,
so `-` has nothing to discard". lookup.71 pins that rule with `arg 1`.

## Negative control

On base-sash, built from main at `04994bf2`, 26 of the 40 specs are red in
both backends: .1-.18, .32, .34-.36 and .38-.41. fs.4 is red too.

The other 14 pin behaviour base already had:
- .19, .30, .31 and .33 are positives;
- .21-.23 were already SB4076 (F6);
- .24-.28 and .37 pass on base because journal 645 (`67e99309`) made
  `collect_value_fn_operands` visit every command; .27 and .28 now also
  need `Value`'s `-` (R1);
- .29 relies on `flag_operand_spelling`, through `check_operand_spelling`
  since `ab44e4de`.

The reversion controls below cover all of them except .19 and .29.

## Reversion controls

| Control | Stub | Red | Scope |
|---|---|---|---|
| R1 | `Value` drops `-`; `Stage` drops `!` | 17: .1-.11, .27, .28, .30-.33 | native, peel.sh |
| R2 | `Predicate` drops the redirect; N1, N2 and N3 reverted | .12-.18, .32, .34-.36, fs.4 | native, peel.sh and fs.4 |
| R3 | `collect_value_fn_operands` visits top-level statements only | .6, .24-.28, .30, .31, .37 | native, peel.sh |
| (a) | HEAD's `type_check.rs` | exactly .38-.41 | both, peel.sh |
| (b) | `predicate_body` returns its own statement | 11: .12-.18, .38-.41 | both, peel.sh |
| (c) | `Predicate` also looks through `-` | exactly .21-.23; 7,377 of 7,380 pass | native, whole suite |
| (d) | the `&&`/`\|\|` arm visits the whole list, not its left operand | 9: peel.20; 74.30-.32, .37, .45; adjresolve.10, .16; adjssa.6 | native, whole suite |

Notes:
- R1 and R2 ran before .37-.41 existed.
- In R1, .32 and .33 fail with SB4022 at 1:22, "a compound command isn't
  allowed as a pipeline's last stage". The parser's stage checks use
  `stage_body`, so they refuse the negated stage before
  `stmt_can_write_capture` runs. .29 stays green.
- Control (a) turns exactly .38-.41 red, and B121's .12-.18 stay green. So
  the two copies' faults were independent.
- The (b) build warned that the `Predicate` view went unused, so nothing
  reaches it except through `predicate_body`.
- Control (c) took 153 seconds.
- In control (d), void tails draw SB4037, and 74.45's int tail draws SB4030
  at 3:18.

I reverted every stub. After (d) I restored `ir.rs` and rebuilt, and the
binary is byte-identical to the final build.

## Retiring peel.20

peel.20 was the patch's
`fn f { echo payload }; /bin/false || f >tail-out; /bin/cat tail-out`. It
pinned that a redirected `||` tail is not a predicate. Control (d), which
breaks DD#74's tail rule, reddened it together with functions.sh's
74.30-.32, and none of my other controls reddens it. The rule ignores the
tail's form, so the redirect gives it nothing further to test, and I
retired it as a rival. Journal 533 deleted its 80.136 for the same reason:
the stub that reddened it also reddened cov.125, a spec that had been there
all along. peel.20 had swept in gates 1-3 before (d) showed it was a rival.
Gate 4 retired both of its ids, as predicted.

## Complexity

The means are 3.494 (cc) and 1.407 (cog), so the 3× gate is at 10.48 and
4.22. No touched function is a violator. The highest scores:

| Function | cc / cog |
|---|---|
| `for_each_introduced_predicate_call` | 9 / 3 |
| `stmt_can_write_capture` | 8 / 3 |
| `capture_in_predicate` | 6 / 4 (9 / 5 before I extracted `sub_sugar_note`) |
| `is_capture_condition_rhs` | 6 / 3 |
| `for_each_predicate_call`, `argv_splat_start` | 6 / 2 |
| `check_replacement_in_stmt` | 5 / 4 |
| `peel_wrappers` | 5 / 3 |
| `check_int_fn_predicates` | 5 / 2 |
| `prefixes_lookup_binding` | 5 / 1 |

## Probes and corpus

The main corpus has 3,456 programs: 36 calls × 6 wrappers × 16 contexts.
The wrappers, with their id suffixes, are none (n), `-` (s), `2>err-out`
(r), `- … 2>err-out` (sr), `!` (g) and `>out-file` (ro). None combines `!`
with a redirect. The contexts, with gen.py's keys in brackets:
- a capture [cap]; `str` and `int` declarations [str, int]; an `echo`
  argument [echo]; a `for` source [for];
- a statement [stmt]; an `if` predicate [pred]; a capture condition [cond];
- the tail of `/bin/true && w` [list]; `w || echo fb` [or];
- a pipeline's first and last stage [pipe, pipe2]; `$(w | /bin/cat)`
  [cappipe]; a `while` condition [while];
- a capture and a statement inside `fn g` [fn, fnstmt].

Each build compiled every program and ran those that compiled. Base ran
natively only; the other builds ran in both backends. "Final" is the mirror
build, byte-identical to the binary at commit. The comparison uses full
diagnostic text, output and status.

| Comparison | Differ | Breakdown |
|---|---|---|
| base → final, native | 130 | 41 nondeterministic; 35 N2 texts; 54 intended (B50 14, B121 7, B45 10, B48a 5, B43 5, B48b/c 3, argv 10) |
| port → final, native | 78 | 41 nondeterministic; 37 N2 texts (two of them also SB4033's) |
| port → final, C | 79 | as native, plus ext.pipe2.r, a SIGPIPE race |
| final, native vs C | 43 | 41 nondeterministic; wait.while.s (the `- wait` bug below); ext.pipe2.r |

N1 and N3's shapes were not in the corpus; the SB4030 copy's were, but
refused under the `fi` name. In all, 132 of the 3,456 programs measured
only a refusal:
- The `-> int` probe function was named `fi`, a keyword, so all 96 `fi.*`
  programs were SB4072 parser refusals in every build.
- The function-body contexts defined the user functions `fv`, `fs` and
  `fsa` inside `fn g`, so their 36 programs (3 × 6 × 2) were SB5071.

So the corpus never ran an int function, nor a user function's call inside
a function body. With a valid name, the int function's redirected rows
would have compiled beside unredirected siblings drawing SB4030. A
comparison between builds finds changes; a wrong answer that both builds
share surfaces only beside a sibling form.

I ran two supplementary slices:
- `fint`: the 96 int programs, renamed. "Gated" is a build with the peel
  fixes but not the SB4030 fix.
  - Base to gated: fint.for.s and .sr changed, both N2's text.
  - Gated to final: seven went from compiling to SB4030 "used in boolean
    context", in both backends: or.r, or.ro, or.sr, pred.r, pred.ro,
    while.r and while.ro. Each now agrees with its unredirected sibling
    (r and ro with n, sr with s).
  - Native and C agree on the final build.
- `hoist`: 96 programs, with `fv`, `fint`, `fs` and `fsa 1` × 6 wrappers ×
  4 function-body contexts, the definitions at top level.
  - Base to gated: five `fv` programs became SB4037 (B121): hfnor.r, .ro
    and .sr, and hfnpred.r and .ro.
  - Gated to final: the same five contexts for `fint` became SB4030.
  - Every program matches its top-level sibling in both backends, 96 of
    96 (same output, or the same SB codes). Native and C agree.

With a forced read, or under `--no-taint`, `x=$(! fint)` is SB4030 at 2:7
on both builds; with a plain read, taint checking's SB5020 stops
compilation first, and type checking never runs.

Nine negated-producer probes (g1-g9) ran on base and the final build. g1-g5
and g7 echo `"[${x:!}]"`, and g6 echoes `"[$x]"`. Line 1 is
`fn f { echo a; return 0 }` in g2, and `fn f { echo a }` in g4, g5 and
g7-g9.

| Probe | Program | Base | Final |
|---|---|---|---|
| g1 | `x=$(! /bin/echo hi)` | SB4018 1:5 | same |
| g2 | `x=$(! f)` | SB4018 2:5 | same |
| g3 | `x=$(! getenv HOME)` | SB5073 1:7 | same |
| g4 | `x=$(! f 2>e)` | SB4018 2:5 | SB4037 1:1 alone |
| g5 | `x=$(! f >e)` | SB4075 2:3 | SB4075 2:3 and SB4037 1:1 |
| g6 | `x=$(! argc)` | SB5073 1:7 | same |
| g7 | `x=$(! f)` | SB4037 1:1 | same |
| g8 | `if ! f 2>e { echo y }` | compiles | SB4037 1:1 (peel.15's shape) |
| g9 | `if ! f { echo y }` | SB4037 1:1 | same |

g4 and g5 changed. B121's redirect look-through now reaches a `!` operand
inside a capture, a negated one-command `Pipeline` holding a redirected
`f`, so `f` is marked as a predicate, as in g7. SB4018 comes from the
transform (`check_negation_must_consume`, `stmt_handlers.rs`:1067), so
validate's SB4037 now stops compilation first. The corpus could not show
this, because no wrapper combined `!` with a redirect.

## Findings

Three pre-existing bugs, each the same on base and the final build, have
tasks:
- [`- wait` deciding a condition](../tasks/bug-suppressed-wait-condition-reads-stale-test.md)
  (P2). It compiles, and the backends disagree. Native reads whatever truth
  value the last test left, because `emit_wait` never sets one, and C always
  takes the true branch. The task also records two stale docs: the four
  orphaned lines at the top of `check_non_void_bare_wait`'s doc
  (`stmt_handlers.rs` 274-277), and `emit_wait`'s "lands in `$?`".
  [reject-discarded-status-consumers](../tasks/reject-discarded-status-consumers.md)
  notes the divergence. As controls, ten other suppressed heads — `(( 0 ))`,
  `(( 1 ))`, `true`, `false`, `:`, `echo hi`, `/bin/true`, `/bin/false`, an
  `-> int` function and a status function — each gave one answer in both
  backends; reject-discarded-status-consumers records that they should not
  compile.
- [SB5073 misdescribes its position](../tasks/bug-sb5073-misdescribes-position.md)
  (P3). `check_cmd_at` hands every shape it does not peel to
  `CmdPos::Statement`, so an intrinsic in a stage, under `!`, beside
  `&&`/`||`, as a `return` producer or a background job is told it belongs
  inside a command substitution, since a bare statement would discard its
  value, even when it already sits inside one (g3, g6).
- [A suppressed `slice` condition is reported twice](../tasks/bug-suppressed-slice-condition-reports-twice.md)
  (P3): SB4076 at the `-` and SB4025 at `slice`, with one sentence.

Other measurements, recorded where their owners will see them:
- B42's other half, `len HOME`, is unchanged: native panics at
  `codegen/types.rs:341:28` ("ICE: undefined arrlen: HOME"), and C prints
  `[4294926249]`, with or without `-`.
  [bug-reserved-names-in-arithmetic](../tasks/bug-reserved-names-in-arithmetic.md)
  owns it, so batch-531 keeps B42 unticked.
- Seven int-capture probes (i1-i7), each in both backends, with and without
  `--no-taint`, give the same 28 results on both builds. They are appended
  to the int-capture task. One correction to that task: a forced read lets
  `$(- f 2>&1)` compile under taint checking, so SB5020 does not guard the
  kind switch.
- [capture-producer-unreachable-arms](../tasks/capture-producer-unreachable-arms.md)
  described the deleted peel; it now describes `stage_body_and_redirects`
  and N1.
- Two SIGPIPE races, both rare. fv.pipe2.n exited 0 three times in 600
  runs. Over 300 runs of ext.pipe2.r each, two builds failed 10 and 20
  times natively and 4 and 17 times in C, with identical emitted C, so the
  difference is timing. DD#55 (its SIGPIPE paragraph near line 660) and
  DD#122 (near line 153) already describe both, so I filed no task.

## The harvest bug

sash-trace's `tests/harvest.sh` created `corpus/src` and `corpus/ir` but
never cleared them. A program the suite no longer compiles therefore
outlived its spec in every later harvest. My second trace campaign showed
it: I had skipped the manual `rm -rf`, and the harvest reported 3,559
programs exported and 147 needing options; campaign 4's cleared harvest
gives 3,534 and 135. The script now removes both directories before
creating them. Its header says so, and the known-exceptions sha256 line
moved from 24 to 27. `tests/cli.py` gains a `reharvest` control, which
plants a stale source and IR file; HEAD's script fails it. The README's
`corpus` and `cli-test` rows describe both.

[bug-stdin-alias-read-evades-output-ownership](../tasks/bug-stdin-alias-read-evades-output-ownership.md)
spelled its flag "FLAG for DG." and not the "FLAG for DG:" that the backlog
census matches. It now uses the colon.

## DDs, docs and tasks

No DD changed. GUIDE does not describe the classifiers' peels, so it is
unchanged, as are AGENTS.md and the sash.1 page.

Tasks:
- [bug-peel-family-classifiers](../tasks/bug-peel-family-classifiers.md) is
  closed (`done`, `pushed`). Its Resolution maps each gate to its evidence.
  Its "Lookup delivery" section gains a 2026-12-15 note on B47.
- Three bugs are new: the `- wait` P2, SB5073 and the slice report.
- [batch-531-findings](../tasks/batch-531-findings.md) ticks B27, B43, B44,
  B45, B46, B48, B50 and B121. B47 was already ticked, and B42 waits for
  reserved-names. Its counts go from 21 unchecked / 114 checked to 13 / 122.
- [sweep-private-duplicates-of-shared-walkers](../tasks/sweep-private-duplicates-of-shared-walkers.md)
  gains "Wrapper peels". It names the deleted peels and the type_check copy,
  and lists seven shape predicates that still match wrappers by hand:
  `classify_producer`, `check_void_suppression`, `leaf_status_after`,
  `stmt_backgrounds_job`, `stmt_reaps_child`, `check_cmd_at` and
  `stmt_always_ends`. Six of them look through only part of the set. The
  list is what I came across, not a census.
- The int-capture, reserved-names, capture-producer-unreachable-arms,
  reject-discarded-status-consumers and stdin-alias tasks have the notes
  described above.

## Decisions made without asking

Each is reported for DG's veto.

Design:
- I kept the patch's design: one peel with views, rather than the gate's
  alternative of making `-` and a redirect statement attributes.
- One predicate traversal serves validate and type_check. Its callers
  tolerate repeats.
- `Predicate` keeps `-`, and `Value` keeps a redirect, for the reasons
  under "One peel, three views".
- I kept the patch's move of `stmt_is_collection_intrinsic` onto
  `value_command`, which relies on SB4046 to keep redirects away.

Choices I could not make observable:
- `for_each_predicate_call` looks inside a negated pipeline only when it
  has one command. Only `parse_negated` builds `negated: true`, always with
  one command, and `! a | b` is SB4040.
- Redirects are listed outermost first. `parse_command` builds at most one
  layer, directly around a command, so the order is never observed.
- `prefixes_lookup_binding`, `is_capture_condition_rhs` and the
  transform's `capture_condition_head_is_user_fn` now use `stage_body`,
  which looks through `!`. As I read the construction sites, that cannot
  fire. `stage_body` peels the `Negated` stage mark, which in production
  only `segment_form` (`parser.rs`:3345) builds, for a stage such as
  `a | ! b`. Elsewhere `!` parses as a one-command negated `Pipeline`
  (`parse_negated`, `parser.rs` 1652-1659), which `stage_body` does not
  peel. Outside the parser only unit tests build `Negated`; the argv unit
  test's negated producer is one, and it pins the `Value` view's boundary.
  None of the three is handed a stage: they see a `-` operand, a capture's
  producer, or a capture condition's producer. The probes agree, apart
  from g4 and g5, whose change comes from the `Predicate` view.

The `unreachable!` arms:
- `stmt_can_write_capture`'s wrapper arms became `unreachable!` and have no
  `should_panic` test. The peel called first strips every wrapper, so no
  input reaches them: the case AGENTS.md describes for `arith_to_ssa`. The
  arms name their variants instead of using a wildcard.

Scope:
- The harvest and flag-spelling fixes ride in this commit.
- I filed the `- wait`, SB5073 and slice bugs instead of fixing them here.
  Each is pre-existing and outside the task's table.
- I left the seven partial peels as they are, recorded in the sweep task.
- I kept the probe generators and their outputs in the session folder, not
  the repository.

Specs and tasks:
- I dropped the patch's .31, .32 and .34, retired .20 as a rival, and
  tightened fs.4 to the full text.
- I added controls (c) and (d).
- I ticked batch-531 with B42 unticked.
- I closed the task in this commit.
- I read B47's SB4076 as meeting the task's first gate. That refusal comes
  from the rule that judges `-`, which the wrapped form reaches, so no peel
  is missing.

## Corrections and lapses

Measurement:
- My census of partial peels missed type_check's copy, because it peeled
  nothing at all. A probe found it, after gates 1 and 2.
- The probe corpus measured 132 refusal-only programs, and I noticed late.
- peel.37 came only after gate 1, so gate 2 ran for it.
- I noticed late that .21-.23 had no reversion control; (c) supplies it.
- peel.20 swept three times before (d) showed it was a rival.
- I skipped the manual `rm -rf` before trace campaign 2, so it ran on a
  stale corpus. That is how the harvest bug surfaced.
- I first ran the corpus on a build from before I extracted
  `mark_predicate_call` and `sub_sugar_note`. The figures above are from the
  final build.
- My first native-versus-C count put wait.while.s among the nondeterministic
  programs. It is the `- wait` bug.
- I first split the 78 port-to-final differences as 35 texts and 43
  nondeterministic. The two SB4033 programs are texts, which gives 37 and 41.
- I quoted port-to-final figures from a build before the final one.
- My B47 probes overwrote each other's files twice, in C mode and through
  gcc's output name, and had to be rerun.
- A run with `SPEC_TSV=1` wrote a stray `spec/1`, which I removed.
- My async launch of gate 3 failed: those shells started in the deleted
  safebash-tmp worktree.

Facts stated wrongly:
- My SB5073 draft misstated what `x=$(getenv HOME)`, without `-`, draws: it
  is SB4018.
- I first called empty /tmp directories that my own trace runs had left
  pre-existing.
- I misremembered which code lookup.71 pins, misdescribed int-capture probe
  i7, gave a wrong first range for `check_non_void_bare_wait`, and mixed up
  one probe's label.
- I called cov.6 and 74.33-.36 exact controls without having shown it.
- A note recorded controls (a) and (b) as native-only; both ran in both
  backends.
- My notes drifted to say R1 reached the `unreachable!` arm for .33. R1's
  output shows the parser's SB4022. I caught it before it reached any file.
- My first account of the negated-producer probes was never saved. The
  rerun, whose outputs are saved, found g4 and g5's change, which that
  account said did not exist.
- A doc comment kept a link to the deleted `stmt_command` until I fixed it.
- I quoted stale backlog figures in a draft.
- My first draft of the task's Resolution overclaimed in five places; each
  was corrected before the closure.

Attribution:
- I nearly claimed the patch's argv-test cases, and my first list of the
  classifier moves gave the patch's as mine. A later draft overcorrected and
  credited the patch with the argv test itself, which dates from
  `1bc9e84e`. "From the WIP" is the corrected account.

## Evidence

Four gates ran on this work, each as `mk -p 1 gate` with its predictions.
The rows record `04994bf2`, because nothing was committed. Gate 1 follows
main's previous gate, rows 8,239,240-8,253,607 at `457da06f` (14,368).

| Gate | Predictions | Rowids | Checks | Passing | New ids | Sweep |
|---|---|---|---|---|---|---|
| 1 | `NEW=72` | 8,253,608-8,268,047 | 14,440 | 14,418 | peel.1-.36 | 405 s |
| 2 | `NEW=2` | 8,268,048-8,282,489 | 14,442 | 14,420 | peel.37 | 401 s |
| 3 | `NEW=8` | 8,282,490-8,296,939 | 14,450 | 14,428 | peel.38-.41 | 406 s |
| 4 | `NEW=0 FLIPS=0 RETIRED=2` | 8,296,940-8,311,387 | 14,448 | 14,426 | none; peel.20 retired | 403 s |

In each gate:
- 22 C checks were skipped;
- there were no failures, flips, plan mismatches or ghosts;
- the comparison controls passed;
- the new ids and retirements matched the predictions.

Gate 4's plan sums are 7,379 native and 7,069 C, and its historical
cross-check counts 230. In each gate, `mk -p 1 test` passed: units
317/27/34, regex 152/152, the runtime ABI, startup and regex controls, 5
sash-getopt checks and the spec-gate controls.

The binary that gate 4 and trace campaign 4 ran is byte-identical to
`target/release/sash` at commit time.

Trace campaign 4 ran `mk -p 1 corpus` and `mk -p 1 test` in sash-trace, on
the final build and with the fixed harvest:
- 3,534 programs exported, and 135 more need options;
- CLI controls 10/10;
- 3,534 round trips;
- 3,529 trace compilations, and five known exceptions excused;
- execute: 3,460 ok, 69 nondeterministic and five augmented-build;
- 2,491 programs have trace lines.

That matches my prediction. The 14 programs beyond journal 719's 3,520 are
peel.6-.8, .19, .20, .24-.28, .30, .31, .33 and .37. All run ok, and nine
have trace lines: .6, .8, .19, .20, .25, .27, .31, .33 and .37. The campaign
ran before .20's retirement, so the next harvest drops its program: 3,533
exported and 2,490 with trace lines. The run left 38 empty
`/tmp/sash.<hex>` directories, the per-run leak that
[sash-trace-execute-leaves-mkdtemp-dirs](../tasks/sash-trace-execute-leaves-mkdtemp-dirs.md)
records; I removed those 38.

The pre-commit hook, run on the staged tree before the commit, was green:
`cargo fmt --check`, `cargo clippy --tests -- -D warnings`, the totality
gate and the complexity gate.

## Not exercised

The opt-in QEMU gate did not run, and neither did sash-trace's `controls`
target. No coverage run was made. sash-rt, sash-convert, sash-expand and
sash-getopt are unchanged.

## Next

- [bug-stdin-alias-read-evades-output-ownership](../tasks/bug-stdin-alias-read-evades-output-ownership.md)
  is due, since DG deferred it until after the merge. Its four options
  await his ruling.
- The chain continues with
  [uniform caught attest](../tasks/uniform-caught-attest-prompt-exit.md)
  and the [DD24 use-site audit](../tasks/audit-dd24-use-site-list.md).
- The `- wait` P2, then the SB5073 and slice P3s.
- Folding the seven partial peels onto the shared one, through the sweep
  task.
- B42 lands with reserved-names, and the redirect boundary with the
  int-capture task.
