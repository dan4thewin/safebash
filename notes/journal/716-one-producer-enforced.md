title: "One producer, enforced"
date: 2026-12-14

# One producer, enforced

DG chose option B in [journal 714](714-captures-hold-one-producer.md), and
[journal 715](715-a-pipeline-with-nothing-left.md) first landed the bug that
714 found. This entry implements B for
[DD139](../decisions/DD139-capture-single-producer.md): rules 1-5, and rule
7's refusal of an `exec`-headed capture whose operand is not a user
function. A new pass refuses every other shape with SB5113, which names the
repair. One conversion then narrows each capture to its producer. The
anonymous-body machinery is deleted, and `--emit-ir` moves to version 10.
DG made the design decisions: DD139's rules, his F1-F5 rulings and option B.
I implemented them, and made the choices listed under "Decisions made
without asking" for his veto.

This closes
[enforce-capture-single-producer](../tasks/enforce-capture-single-producer.md)
and [bug-sb5050-capture-writes](../tasks/bug-sb5050-capture-writes.md), and
files
[capture-producer-unreachable-arms](../tasks/capture-producer-unreachable-arms.md).
Rule 6, `$(exec f)`'s fork, stays with
[capture-exec-fork](../tasks/capture-exec-fork.md). `$(exec f)` passes the
new check and still draws SB5011 ("`exec` target 'f' not found").
[q-exec-in-capture](../tasks/q-exec-in-capture.md) keeps rule 7's transitive
refusal, and [convert-capture-hoisting](../tasks/convert-capture-hoisting.md)
keeps the converter. Two converter bugs stay open:
[bug-convert-capture-writes-persist](../tasks/bug-convert-capture-writes-persist.md)
and
[bug-convert-subshell-process-state-escapes](../tasks/bug-convert-subshell-process-state-escapes.md).

## The check

`sash/src/capture.rs` is new. `capture::check` (lines 17-28) visits every
body in the program and walks each statement tree and each statement's own
expressions. `walk_expr_tree` takes it into nested captures. Its helper
`capture_refusal` hands each capture's statements to `refusal` together
with the program's function names, so rule 7 can tell a function from a
command. `run_structural_checks` runs it after the reserved-name,
duplicate-function, SB5080 and heredoc checks, and exits on its diagnostics
(lib.rs:808). `capture::convert` follows, then `validate::validate`.

SB5113 has five texts:
- For rule 2's shapes: "a capture holds one producer, not {what} — move this
  into a function; capture `$(f)` to share its effects or `$(exec f)` to
  isolate them". `{what}` is a statement list, a `&&` list, a `||` list, a
  background job, an assignment, a declaration, an `if`, a loop, a
  `[[ … { … } ]]` dispatch, a function definition or a `{ … }` group.
- For rule 3's refused builtins: "`{name}` produces no captured value; run it
  as a statement". This covers `exit`, `fail`, every form of `return`,
  `break`, `continue`, `cd`, `close`, `unset`, `signal`, `read`, `readline`,
  `glob`, `rglob`, `slice`, `matchall`, `attest`, `[[ ]]`, `NB`, `(( ))` and
  a bare `exec`.
- For a fill: "`argv` with a target produces no captured value; run it as a
  statement".
- For the empty capture: "an empty capture produces no value — write `""`".
- For rule 7: "`$(exec …)` isolates a user-function call; `{name}` is not a
  function — capture the command directly". An operand that is not a name
  gets "…, so its operand must be a function's name — …".

A list or an empty capture reports at its `$(`, and a compound or a lone
refused statement reports at itself. Like every part of a double-quoted
string, a capture inside one reports at the string's opening quote:
`/bin/echo "$()"` is refused at 1:11 (cov.204). `CaptureRole` in ssa.rs
(`Producer`, `Statement`, `Retired`, `Argv`, `Exec`) is the check's builtin
table. `NB` in a capture moves from SB5110 to SB5113. Nested captures are
checked too: `str x=$(echo $(str y=a))` is "not a declaration" at 1:16.
After a one-line `fn g`, `str x=$(g "$(echo a; echo b)")` is "not a
statement list" at 2:11, the opening quote of the inner capture's string.

SB5113 exits before validation, so it pre-empts every validate-time code.
h128.atpred.6 pinned SB5098 ("`$(read …)` runs `read`") for an EXIT attest
whose predicate held `$(read y)`. That capture is SB5113 now, so
h128.atpred.7 pins SB5098 with `$(echo b)`. A probe with `x=$(- getenv
HOME)` and `attest x [[ $(read q) == yes ]]` went from SB5098 at 2:13 and two
SB5020s to one SB5113 at 2:15.

Other codes keep their place:
- SB4045 keeps the lone fill (75.143). cap.73 pins `keys m k` at 2:9 ("is
  the splat form") and `match` at 1:9 ("is the capturing form").
- `mapfile` and `readarray` keep SB5060 (cap.74).
- mkd.40's builtin pipeline stage keeps SB5073, since it is not a
  multi-statement case.
- Parse errors stay parse errors (cap.22, cap.23, relex.9, 57.220, 57.222).
- SB4022 still refuses a group or an `if` as a capture pipeline's last
  stage. A loop there is SB5113 (cap.48, at 1:23).
- `$(coproc …)` keeps SB4001 (rejecthead.1).

## The narrowing

`ir::Capture` is now `Parsed(Body)` or `Producer(Producer)` (ir.rs:2567).
The parser builds `Parsed`. Once the check has passed, `capture::convert`
turns every capture into `Producer`, so no later pass holds a body.
`Producer::new` calls `assert_producer` (capture.rs:129), so a producer that a
desugar builds later is held to the same classification. It reuses
`producer_refusal` without the function set, so it accepts every
`$(exec NAME …)`; only the check judges rule 7. `producer()` and
`producer_mut()` are `unreachable!` on `Parsed`, and `value_command()` peels
a leading `-`. After conversion `Capture::statements` returns a one-element
slice, so `cmdsub_bodies` kept its name and its callers. Unit tests that
drive a later pass get their program from `capture::parse_converted`, which
runs the check and the conversion as the driver does.

Deleted:
- `ScopeKind::Capture`, `SourceBody` and `SourceBodyEntry.kind`.
- `capture_body_into`, `body_exit_summary` and `CmdSubstBody`.
- `body_name`. SB4030 now formats the function's `name` in
  `check_return_producers`.
- `RedeclScope` and `scan_capture_redecl`, with SB5049's capture text.
- `CmdPos::CmdsubOther`, with SB5073's multi-statement texts. `CmdsubSole` is
  now `CmdPos::Producer`.
- SB5025's not-sole text and `KeysScope::body`'s capture use.
- DD119's proof crossing, `nonempty_scope_contains`. regex_proof now compares
  scopes for plain equality.

Kept:
- `taint_capture_body` (validate.rs:7687-7715) keeps its unnamed
  `BodyCx::default()` frame for the one producer, which gives DD127's union.
- `check_cmdsub_reads` reads in the enclosing scope.
- The `$?` and latch checker already judged a capture's operands in the
  surrounding context (journal 714's a1-a8). Only `expr_calls_intrinsic`
  changed, to read the new carrier.

The enforcement left two remnants in place, now unreachable, and
capture-producer-unreachable-arms owns them. `stmt_can_write_capture` still
answers for statement kinds that cannot reach it from a capture, and
`taint_capture_body` still merges `frame.returns`, which no producer fills.

## Lowering and the IR

A function capture still lowers through `capture_func_into`, a value
builtin to its value, a plain external command to a `CmdSubst` argv and
`$(<FILE)` to a slurp. `SsaValue::CmdSubstProducer` replaces `CmdSubstBody`
for the rest: a pipeline, a redirected or suppressed command, an output
builtin, or a command whose arguments run value calls. `lift_int_func_calls`
lifts it into a `__prodcap_N` temporary reserved by
`VersionState::reserve_temp_name` (transform/functions.rs:317), and
`capture_producer_into` lowers the producer in place, in the enclosing
scope, as one statement. tmpcap.22 pins the temporary against source
globals spelled `__prodcap_1` and `__prodcap_1_`.

The transform's `is_output_builtin` keeps its own list, independent of
`CaptureRole`. A capture of a builtin the check refuses, of retired
`mapfile`, or of `keys`, `argv` or `exec` ICEs if it reaches that function
(transform/expr_handlers.rs:242). Neither of its answers is safe there: the
statement path would run the builtin in the surrounding body, and the argv
path would exec a bare builtin name.

`--emit-ir` is version 10. A `command_substitution` node holds `producer`,
one statement, instead of `body`. No scope has a `capture` owner, and no
body has a capture kind. `acquisitions` and `capture_results` are keyed by
the capture expression. jir.21 replaces jir.19, whose capture owned an
`item`; `third` owns it now. DD104 rule 1 and docs/IR.md follow. sash-trace
moves in the same change: its `IR_VERSION` is 10, its printer prints
`producer` as one statement, and its CLI mutations use version 10 and reject
9.

## Specs

The ledger follows the task's dispositions:

| File | Keep | New | Respell | Retire | Update |
|---|---:|---:|---:|---:|---:|
| argv | 1 | 0 | 0 | 5 | 0 |
| arith_literals | 0 | 0 | 0 | 2 | 0 |
| capture_cond | 3 | 0 | 0 | 2 | 0 |
| collparam | 0 | 0 | 2 | 7 | 0 |
| commands | 5 | 0 | 1 | 3 | 0 |
| control_flow | 4 | 0 | 4 | 0 | 0 |
| convert | 6 | 0 | 0 | 0 | 0 |
| coverage | 6 | 0 | 0 | 3 | 0 |
| errors | 11 | 0 | 2 | 21 | 0 |
| filetest | 0 | 0 | 0 | 5 | 0 |
| functions | 2 | 0 | 1 | 3 | 0 |
| misc | 0 | 39 | 2 | 1 | 0 |
| mkdtemp | 2 | 0 | 0 | 0 | 1 |
| optional_args | 0 | 0 | 1 | 0 | 0 |
| pipe_functions | 0 | 0 | 3 | 0 | 0 |
| regex | 0 | 0 | 1 | 0 | 0 |
| return_kinds | 0 | 0 | 0 | 4 | 0 |
| scope | 0 | 0 | 2 | 12 | 0 |
| signals | 0 | 0 | 1 | 0 | 0 |
| slice | 1 | 1 | 0 | 1 | 0 |
| taint | 0 | 0 | 11 | 14 | 0 |
| taint_switch | 0 | 0 | 9 | 2 | 0 |
| termination | 0 | 0 | 1 | 0 | 0 |
| types | 1 | 0 | 6 | 15 | 0 |
| undeclared | 0 | 0 | 0 | 6 | 0 |

The 42 kept ids are 36 dual-mode ids plus convert.sh's six native-only ones.
The 40 new ids are cap.38-cap.76 in misc.sh and slice.63. Each of the 47
respelled specs moves to a fresh id with no history in spec.db and retires
its old id:
- cap.35 becomes cap.37 and jir.19 becomes jir.21;
- bodyjump.3 and bodyjump.7 become bodyjump.8 and bodyjump.9;
- relex.2 and relex.4 become relex.22 and relex.23.

Of the 106 retirements, 39 are rivals: an existing spec already pins their
claim in a function, as bindref.1 and bindref.3 do for bindref.2 and
bindref.4. The other 67 pin the anonymous body itself or a control for a
retired family. Their subjects include statement lists, capture-local
declarations and scopes, rules reaching into a body and the type pass's
descent into one. The ledger covers 236 ids. 88.31, 57.220 and 57.222 are
unchanged keeps. mkd.40, the one update, needed no edit.

Per-mode plans:
- argv 87→82, arith_literals 42→40, capture_cond 129→127;
- collparam 203→196, commands 232→229, coverage 374→371;
- errors 735→714, filetest 115→110, functions 277→274;
- misc 154→192, return_kinds 56→52, scope 133→121;
- taint 580→566, taint_switch 79→77, types 619→604, undeclared 55→49.

The net is −66 per mode: native 7,373→7,307 and C 7,063→6,997. So the
predictions were NEW=174, (40 + 47) × 2; RETIRED=306, (106 + 47) × 2; and
FLIPS=0. RETIRED is over the purge cap's default, so the gate ran with
`SPEC_PURGE_MAX=320`.

**Keeps changed in place.** 39 kept ids changed their assertion in this
change, so the sweep records each as pass→pass.
- 22 were refusals and now assert SB5113 instead of another code:
  23.25-23.29, 57.207, 75.212, 88.29, 88.30, cf.n19, cf.n20, cov.217,
  cov.249, csc.30, fs.10, fs.14, mkd.15, mkd.16, rec.7, rec.8, supval.25 and
  via.29.
- 17 compiled before and are refused now, at the same id:
  - csc.1-csc.7, cov.107, cov.108, cov.204, cov.205 and av.c7 pin a parser or
    classification claim, which the dispositions keep. The claims are that a
    `$( )` closer beats DD71 absorb, that the bareword shortcut declines,
    and that `argv b` is the fill. The located refusal is the new witness.
    csc.1's, for instance, can appear at the declaration only once `)` has
    closed the capture.
  - via.26 pinned the `|| :` footgun until it became an error, as its own
    comment asked.
  - slice.57 now pins the `slice` refusal with a nested capture in its bound
    and exactly one error. cap.64 pins the bare refusal, and slice.63
    carries the old behaviour through a function.
  - 57.212, 57.224 and 57.225 are converter outputs. As the dispositions
    provide, they are refused until convert-capture-hoisting lands.

A zero-flip sweep therefore does not show these 17 verdict changes. Their
spec comments and this entry record them. As I read AGENTS.md's id-reuse
warning, it concerns a different program at an old id. These are the same
programs, so their history stays theirs.

**The refusal matrix** is misc.sh:971-1131. `cap_refused WANT SRC…` requires
a nonzero exit, empty stdout, WANT in the text and exactly one error. It
checks that with taint checking on and under `--no-taint`, and also under
`--emit-ir` in native mode. `cap_hoisted` and `cap_statement` wrap it.
- cap.37 (misc.sh:958): rule 7, `$(exec /bin/echo hi)` at 2:9. It replaces
  cap.35.
- cap.38-cap.50: rule 2's shapes. cap.47 covers all three loop forms,
  cap.48 a `while readline` loop as a pipeline's last stage at 1:23, and
  cap.50 the empty capture at 1:7.
- cap.51-cap.70: one row per refused builtin. cap.60 and cap.61 also cover
  `read` and `readline` as a pipeline's last stage, at 1:23.
- cap.71 covers rule 7's two texts, and cap.72 `argv` with a target.
- cap.73 covers SB4045's lone fills, and cap.74 SB5060.
- cap.75 covers `$(! :)`, below.
- cap.76: writes in a producer's operands. `${x:=v}` is SB4034 at 2:14.
  `$((i++))` and `$((i += 1))` are SB4020 at 2:14, and `g $((i = 2))` is
  SB4020 at 3:11. The repair, `fn f { int x=1 }`, keeps SB5050 ("assigned
  but never read") at 1:8.

## Reversion controls

Both controls ran the twelve files that hold SB5113 assertions. They hold
3,186 native checks, the plan sum before cap.76 existed; cap.76 asserts other
codes.
1. Misspelling SB5113 as SB5999 turned exactly the 75 predicted ids red. They
   are the 39 in-place keeps and misc.sh's 36 SB5113 rows, cap.37-cap.72.
   By file: argv 1, capture_cond 2, commands 5, control_flow 4, convert 4,
   coverage 6, errors 11, functions 2, misc 36, mkdtemp 2, slice 1 and
   types 1.
2. Making `check` report nothing (`.filter(|_| false)` on its call to
   `refusal`, which has since moved into `capture_refusal`) turned the same
   75 red, and still no refused program compiled. Three later layers ICE,
   each on a different subset:
   - the conversion stops lists and an empty `$()`;
   - `assert_producer` stops a lone refused statement;
   - the transform's builtin guard stops `$(exec /bin/echo hi)`, which
     `assert_producer` cannot judge.

Both were restored and rebuilt before the gate.

## Probes

Each task's probe rows, before and after:
- bug-attest-binder-shadows-visible-name: printed `in`; now SB5113 at 2:7.
- bug-single-use-taint-escape: bad3 printed `done payload`; now SB5113 at
  2:12.
- diag-introduced-nowhere-in-another-scope: d4 and d5 drew SB5031, and d5
  also SB5039. Both are now SB5113 at 1:3.
- taint-global-summary-followups: tg2 drew SB5020, or printed `safe ok`
  under `--no-taint`. It is now SB5113 at 3:7.
- bug-sb5012-sb5094-nested-body-flow: the cb and cl rows are single SB5113s.
  cb13, cb16, cl1 and ev12 still run. cb21 keeps SB5012 at 1:10, cl5 keeps
  SB5094 at 1:13, and cb14 keeps SB5012 at 2:13.
- bug-sb5050-capture-writes: csc.1-csc.4 are SB5113 "not a declaration", at
  1:8, 1:8, 1:8 and 1:9.
- The converter rows: on the base binary, ten outputs compiled clean. nest
  drew two SB5039s, sc3 drew SB4030, and cd1 and fd1 drew SB5020. Now each
  draws only SB5113:
  - cd1 and cd3: "not a `&&` list", at 1:5 and 2:8;
  - ex2, ex3 and fd1: "not a statement list", at 1:3;
  - i3, i4, ce, nest2, nest, sc1, sc2, us1 and sc3: "not a statement list",
    twice for i3, nest2 and nest.
- DD119: d and e compile, and g draws SB4030.
- q-exec-in-capture: cap.37 replaces cap.35. cap.36 still pins the
  transitive acceptance, so `$(f)` over `fn f { exec /bin/echo hi }` ends
  the program at the `exec`. The fd-only control prints `after [hi]` under
  `--no-taint`, in native and C, and draws SB5020 with taint on. p2 still
  collects `hi` and `replaced`.

## The splat ICE

[bug-splat-check-skips-capture-bodies](../tasks/bug-splat-check-skips-capture-bodies.md)
stays open. The original row still ICEs in native and C, now at ssa.rs:3475
instead of 3405; `--emit-ir` accepts it. r1, r2 and r4 moved from
stmt_handlers.rs:781 and 737 to the transform's builtin guard ("a capture of
Keys/Argv reached the transform", expr_handlers.rs:242), in all three modes.
Row 3 and m12 are SB5113 "not a statement list", at 2:7 and 1:3, and spfor
is SB5113 at 2:9. B48a's panic moved the same way, and
[bug-peel-family-classifiers](../tasks/bug-peel-family-classifiers.md) owns
it. Each fix stays with its task.

## `$(! :)`

DG's "true is : and false is !:" made `$(! :)` a legal producer shape. I had
called it the failing producer. As cap.75 shows, it has no legal use,
because its `!` keeps its meaning (DD70, DD88):
- unattested, its text is tainted, since the one-stage `!` pipeline forks
  (SB5020 at 2:6);
- attested, the unused `!` result is SB4018 (1:9);
- `$(- ! :)` is SB4019;
- `if x=$(! :)` is SB4025 (1:4).

SB5020 had masked SB4018 in my first probe. A legal failing capture is a
status function, `fn no { return 1 }`, or an external command such as
`$(/bin/false)`. Making `$(! :)` usable would be a DD88 change. Instead,
DD139 and q-buffer-capture-eligibility record the finding.

## Tasks

- Closed with outcome `pushed`: enforce-capture-single-producer and
  bug-sb5050-capture-writes. csc.1-csc.4, cap.40 (the fresh-id declaration
  row) and cap.76 meet the latter's three gates.
- Filed: capture-producer-unreachable-arms (P4, cleanup), and
  bug-shared-tmp-fixtures-escape-isolation (P3, bug) for the sash-trace
  variance under Evidence, which predates DD139.
- Updated with notes: 19 others, carrying the probes above.
  bug-len-capture-local-binding, already done, records that no legal program
  reaches it, and trace-nb-wire-representation records the version move.
  The two converter bugs stay open. Each keeps its round-trip specs and rows
  for convert-capture-hoisting. Their notes record the SB5113 rows and the
  hoist through `$(exec f)`.

## Decisions made without asking

Each is reported for DG's veto.

Lowering, carrier and diagnostics:
- A producer the value path does not lower is lowered in place into a
  reserved `__prodcap_N` temporary, since a capture has no body to lower.
- A capture of a refused or retired builtin, or of `keys`, `argv` or `exec`,
  that reaches `is_output_builtin` ICEs rather than receiving an answer.
- The hoist text advises `$(exec f)` as well as `$(f)`, as rule 2 says,
  although `$(exec f)` draws SB5011 until capture-exec-fork lands.
- `NB` in a capture moved from SB5110 to SB5113, alongside the other refused
  builtins.
- The diagnostic texts this made unreachable are deleted, not kept as dead
  arms. They are SB5049's capture text, SB5073's multi-statement texts and
  SB5025's not-sole text.
- The taint walk keeps its unnamed frame, and `check_cmdsub_reads` reads the
  enclosing scope.
- regex_proof compares scopes for plain equality, and `body_name` is gone.
- IR version 10 keys `acquisitions` and `capture_results` by the capture
  expression.
- The carrier's readers are narrowed and are `unreachable!` on `Parsed`.
- The bindings unit fixtures that declared locals in a capture now declare
  them in functions.
- The unreachable remnants are deferred to the filed cleanup task, and B48
  to bug-peel-family-classifiers.
- DD104 rule 1 now names version 10.

Specs:
- The SB5073 multi-statement specs fold into SB5113 (mkd.15, mkd.16, via.29,
  csc.30). mkd.40 stays SB5073.
- Kept specs, including convert.sh's, changed in place rather than moving to
  fresh ids (the 39 above).
- The matrix lives in misc.sh, with a native-only `--emit-ir` half.
- relex.2 and relex.4 became relex.22 and relex.23.
- csc.40 is retired. csc.26 stays outside the ledger, unchanged but for its
  comment: the structural checks' SB5080 stops its loop capture before
  SB5113 can. av.c7 is kept, and av.c1, av.c2, av.c4, av.c5 and av.c6 are
  retired.
- cap.25 is retired, and cap.35 is respelled as cap.37.
- bindref.2 and bindref.4 are retired as rivals.
- cap.75's pins and cap.76 are added.

Documentation and wording:
- Retirement comments in the spec files, and DD84's strike.
- DD66 records that cap.46 retired cnd.18.
- DD86's note on the IR contract.
- The `$(! :)` wording in DD139 and q-buffer-capture-eligibility.
- The splat task's note cites the transform's guard by function rather
  than by line.
- The stale mentions of capture entries, capture locals, capture barriers
  and anonymous capture bodies are struck in DD68, DD74, DD128, DD131 and
  DD135. DD139's superseded list records them.
- Four comments changed after the first gate: ssa.rs's `pipe_reader`,
  sash-trace's `quiet` field, csc.26's in errors.sh and the matrix header in
  misc.sh. So did two lines of sash-trace's README. The second gate and
  sash-trace's second campaign cover them.

Process and task handling:
- I ran the second reversion variant.
- After the Clippy rewrite and the complexity refactors, I re-ran the whole
  gate and sash-trace's campaign, from a freshly harvested corpus, rather
  than only the affected spec files.
- Both tasks closed with outcome `pushed`, the vocabulary's "its gates
  landed", at commit and before any push.
- The two converter bugs stay open, and the splat ICE fix stays with its own
  task.
- I skipped sash-trace's `controls` target.
- Only status.md's date, Focus and gate sections were updated. Three "Just
  completed" entries mention capture bodies, which DD139 removed: "A capture
  owns its scalars and its splat operands" (journal 701), "SB5055 holds in
  every scope" (journal 698) and journal 649's SB5105 entry. They stay as
  history.
- I filed capture-producer-unreachable-arms.

## Corrections and lapses

All were found before commit and fixed:
- The ledger missed jir.19, whose capture owned an `item`. jir.21 replaces
  it.
- The task first named cap4075.1 and cap4075.2 as the `$(a >f; b)` subjects.
  The subject was cap4075.8, now retired; 88.27 pins the pipeline analog.
- A `SPEC_TSV=1` run left a stray file, `spec/1`. It is gone and not staged.
- A grep for tasks saying "once … lands" missed eight that wrapped the
  phrase across a line break.
- The ledger total is 236, not the 240 first written.
- The producer temporary's spec is tmpcap.22, not tmpcap.11, which it
  replaces.
- The builtin guard is at expr_handlers.rs:242, not 240.
- My list of edited DDs included DD119. Its strike came with DD139's design
  commit, 5f27c28d, so it is not in this diff.
- The task count is 21, not 22.
- Wording about the taint frame and the latch checker first overclaimed what
  changed. It now matches "Kept" above.
- The splat task's note first framed the ICE's move as before and after a
  fix. It now says only the sites moved, and the bug is open.
- The enforce task referred to the unreachable remnants before any task owned
  them. capture-producer-unreachable-arms now does.
- The enforce task's reversion paragraph first said the stubbed check would
  accept everything and that each layer would still stop it. In fact each
  layer stops a different subset.
- The first documentation sweep missed two things. One was the
  backtick-wrapped "`$( … )` bodies" in sash-trace's README. The other was
  the DDs that DD139's superseded list did not name: DD68, DD74's
  implementation note, DD128, DD131 and DD135. A broader rescan before
  commit found them.
- A fact-check of this entry's draft against its sources corrected it in
  several places. It had said that `CaptureRole` gives the check and the
  transform one classification, but `is_output_builtin` keeps its own list.
  It had said that every non-function producer lowers through
  `CmdSubstProducer`, and that the remnants were unreachable on purpose.
  Its sash-trace figures, status.md quotes and retirement summary were also
  loose.
- csc.26's comment first said that the parser raises SB5080. The structural
  checks raise it, before `capture::check` runs.
- The enforce task first said that cap.38-cap.75 pin each refused shape and
  builtin. The refusals are cap.37-cap.72, and cap.73-cap.76 pin the codes
  that keep their place.
- bug-sb5050-capture-writes' resolution omitted cap.40, the fresh-id spec
  its second gate asks for.
- misc.sh's matrix header still said cap.38-75 after cap.76 joined the
  block, and its list of non-SB5113 rows omitted cap.76's writes.
- The first commit attempt failed the hook's Clippy check
  (`question_mark`): `exec_refusal` spelled `functions?` as a
  `let … else { return None }`. The Clippy run before the gate was
  sash-trace's own, not sash's. The rewrite is equivalent; Evidence records
  the re-run.
- The second commit attempt failed the hook's complexity gate. Seven
  functions this commit touches stood above three times the codebase mean
  without a dispatcher's shape. Four are production code: capture.rs's
  `check` and `convert_statements`, and validate.rs's `check_heredocs` and
  `collect_slot_arg_reads`. Three are unit tests: lib.rs's
  `prepared_result_contexts_retain_consumers_and_body_barriers`, and
  bindings.rs's `retained_owners_separate_predicates_and_discards` and
  `retained_contexts_keep_function_inputs_through_captures_and_predicates`.
  Each was split or moved onto a shared walker, with its behaviour
  unchanged:
  - `check` hands each capture to a new helper, `capture_refusal`.
  - `convert_statements` calls a new `convert_statement`, which recurses
    through ir.rs's `structural_bodies_mut`.
  - `check_heredocs` and `collect_slot_arg_reads` walk with
    `walk_stmt_tree`. The former judges each statement with a new
    `heredoc_in`.
  - The tests gather capture sources with a new test-only
    `capture::capture_sources`, or assert scopes with a new
    `assert_capture_scopes`.

  A simulation of the hook's query over the final diff found no
  violations; the same query at one times the mean found 37, so it can
  fail. The second gate ran on the refactored tree.

One lapse could not be fixed. I deleted the first sash-trace corpus before
harvesting again, and its per-program results went with it. Only that
campaign's totals, under Evidence, survive.

## Evidence

Two gates ran, both under the shared gate lock. Their rows record 05a2a9f6,
the parent commit, because the change was not yet committed.

The first ran as `NEW=174 RETIRED=306 FLIPS=0 SPEC_PURGE_MAX=320 mk -p 1
gate` on the 01:07:15 build. That was before the four comments, the README
lines, the Clippy rewrite and the complexity refactors recorded above.
- `mk -p 1 test` passed. That covers regex 152/152, the runtime ABI controls,
  sash-getopt's 5, the spec-gate and QEMU bridge controls, 316 sash units, 27
  converter units and 34 expander units. The sash count was 312; the four
  new units are `a_refused_builtin_capture_cannot_reach_the_transform`,
  `convert_runs_once`, `internal_opcodes_have_no_capture_role` and
  `producer_refuses_an_assignment`.
- The static checks were clean: duplicate and variable ids, plan against
  `chk`, and the SB census in both directions.
- The sweep took 395 seconds and covered rowids 8,268,106-8,282,409. Those
  are 7,307 native and 6,997 C checks, the plan sums: 14,304 rows and as
  many distinct ids. 14,282 passed and 22 were skipped, with no failures,
  plan mismatches or ghosts.
- It recorded 174 first-ever ids, 306 retirements and no flips, each as
  predicted. The independent comparison controls pass, and the historical
  cross-check counts 230.

The second ran as `NEW=0 RETIRED=0 FLIPS=0 mk -p 1 gate` on the 02:21:29
build, the tree this commit records outside notes/.
- `mk -p 1 test` passed with the same counts, 316 sash units among them.
- The static checks were clean again.
- The sweep took 395 seconds and covered rowids 8,282,410-8,296,713: 14,304
  rows and as many distinct ids, 7,307 native and 6,997 C. 14,282 passed
  and 22 were skipped, with no failures, plan mismatches or ghosts.
- It recorded no first-ever ids, retirements or flips, as predicted. The
  comparison controls pass, and the historical cross-check still counts 230.

sash-trace's own campaign, `mk -p 1 corpus` then `mk -p 1 test`, ran twice:
on the first gate's build, and on the second's from a freshly harvested
corpus. Both gave these figures:
- It exported 3,524 programs and round-tripped all of them. 127 more need
  options the plain export does not supply.
- 3,520 augmented compilations succeeded and four were rejected.
- 3,448 executions matched, 72 were classified nondeterministic, and four
  had no augmented build to run.
- 2,489 programs have trace lines.
- The four rejected programs are exactly the entries in
  `tests/known-exceptions.list`. Two are fd-99 conflicts (SB5112), and two
  are checked-taint refusals (SB5020).
- The CLI controls pass 10/10, and its format and Clippy checks pass.

The exception is the second campaign's execute step, the first after its
harvest: 3,447 matched, 73 were nondeterministic and 2,488 had trace lines.
Three more `mk -p 1 execute` runs on the same build and corpus each gave
the figures above. Neither difference comes from DD139:
- 87cf882d282b4a91, `echo ig | /bin/cat /etc/hostname | readline x`, races
  SIGPIPE, since `cat` never reads its input. It was nondeterministic in the
  first run only, which is what that class is for.
- 2d2ff3a5298b2786 reads `/tmp/sash_spec_fr_in_<pid>.txt`, and corpus
  program 36f25e9fda47a34f writes it. Both come from functions.sh's
  fixtures. In the first run the file did not exist yet, so the reader
  stopped before its trace line. Later runs found the file that run left
  behind.

Two more programs append to a fixed /tmp file and print it, so every run
classifies them as nondeterministic. The cause is spec fixtures at fixed
/tmp paths, which escape the per-run directories execute gives each program.
bug-shared-tmp-fixtures-escape-isolation records it and the fix.

Journal 694's baseline was 3,513 exports, 3,509 augmented compilations,
3,434 deterministic comparisons, 75 nondeterministic programs and 2,479
with trace lines. I did not run the `controls` target.

sash-rt, sash-convert, sash-expand and sash-getopt are unchanged. After the
second gate, only files under notes/ changed.

Formatting, Clippy, totality and touched-function complexity pass at commit.
