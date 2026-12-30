title: "A discard leaves nothing to test"
date: 2026-12-30

# A discard leaves nothing to test

Change #4 of the thirteen RC blockers (journal 748):
`reject-discarded-status-consumers`. DG ruled on 2026-11-08 (journal 589) that
a source `-` removes its command's result from the available status producers,
so nothing may test it afterwards: "both `- a || b` and `if a || - b { ... }`
reject" (DD55). My brief for #4 proposed a new code in the parser's DD143 slot
judge, and SB4025 for a capture condition. DG replied:

> proceed with fix

The brief also said a statement-level `- a || b` would stay legal until #5.
That was wrong. The ruling names it, and it is refused now.

## The rules

**A discarded status has no consumer** (DD55 rule 2). SB4084 ("discarded
status consumed") refuses a suppressed command, a `- wait`, or a pipeline with
`-` on every stage, wherever its status would be consumed:
- the condition of an `if`, `elif`, `while` or `until`;
- an `&&`/`||` operand whose status decides the continuation, including a
  middle clause, and the final clause when the list is a condition;
- `return`'s producer.

It is reported at the `-`, or at a pipeline's first stage, and names the
consumer. `- wait`'s advice treats its result as a pid. An int call's advice
says to test the int with arithmetic.

**A discarded capture condition** (`if x=$(- cmd) { … }`) is SB4025
("condition needs a status") at the assignment. DD101's lookup forms have
been refused this way since journal 663.

**Still legal:**
- an unconsumed tail: `/bin/false || - /bin/false`, or `- a` followed by
  another statement;
- `- a &`, and a redirected `- a 2>/dev/null`;
- a pipeline with an unsuppressed stage, in any slot;
- an assignment head's `-`, which still covers its whole list
  (`- x=$(cmd) || b`) until #5, reject-nonadjacent-suppression.

**`return - X` parses.** Any `-` after `return` used to be SB4014 ("`-`
misuse"). Now `return - a | b` returns b's status, and `return - a &` is
SB4024 ("background in a status slot"). `return - x=…` stays SB4014 through
a stopgap until #5.

| Program | Before (d50329c9) | Now |
|---|---|---|
| `if - /bin/false { echo y } else { echo n }` | `n` | SB4084 "`-` discards this command's status, leaving none for the condition to test" |
| `- /bin/false \|\| echo n` | `n` | SB4084 "… for `\|\|` to test" |
| `if /bin/false \|\| - /bin/true { echo y }` | `y` | SB4084 "… for the condition to test" |
| `if - /bin/false \| - /bin/false { echo y } else { echo n }` | `y` | SB4084 "every stage of this pipeline is under `-`, so it has no status for the condition to test" |
| `fn f { return - /bin/false }` then `f \|\| echo n` | SB4014 "return: expected a status producer …" | SB4084 "… for `return` to pass on" |
| `fn f { return - /bin/true \| /bin/false }` then `f \|\| echo n` | SB4014 | `n` |
| `fn f { return - /bin/false & }` | SB4014 | SB4024 |
| `/bin/sleep 0 &` then `if - wait { echo y }` | `y` | SB4084 "`- wait` discards the pid `wait` returns, and a pid is not a status for the condition to test" |
| `fn g -> int { return 3 }` then `if - g { echo y }` | ran, printed nothing | SB4084 "`- g` discards the int `g` returns, and an int is not a status …" |
| `if x=$(- /bin/echo a) { echo "${x:!}" }` | `a` | SB4025 "an assignment captures a value, but a capture-condition needs a status or boolean" |
| `/bin/false \|\| - /bin/false` | exit 0 | exit 1 |
| `fn v { echo v }` then `if - v { echo y }` | SB4076 | SB4076 |
| `array source=(a)` then `if - slice source 0 copy { echo y }` | SB4076 and SB4025 | SB4076 once |
| `fn f { return - x=$(/bin/echo a) }` then `f` | SB4014 | SB4014, the stopgap |

SB4076 is "`-` has nothing to discard". `- a | - b && c` is SB4023 ("`&&`/`||`
on a pipeline") at both binaries, so an all-suppressed pipeline reaches
SB4084 only as a condition or a `return` producer.

## Choices made while implementing

- **Where.** The parser's DD143 slot judge already knows which slot an operand
  fills, so SB4084 is one more fault there (`discarded_fault`). `dash_target`
  attributes the `-` of `- a || b` to its first command, and `first_link`
  names the operator that consumes it.
- **Only a status the `-` discarded.** The first cut fired on everything under
  a consumed `-`. It misreported targets that never had a status, and
  replaced the code that says why. `discarded_command` is now total over
  `BuiltinCmd`. It reports SB4084 only for a target with a status; the rest
  keep their rule:

  | Target | Code |
  |---|---|
  | control transfer, `slice` | SB4076 |
  | void call | SB4076, or SB4037 ("predicate must return") in a list |
  | value intrinsic, `keys m` splat | SB5073 ("value intrinsic as statement") |
  | `argv` splat | SB5063 |
  | wrong arity | SB4045 ("wrong argument count") |
  | `NB` | SB5111 ("NB must stand alone") |
  | attest | SB4014 |
  | `mapfile` | SB5060 ("mapfile retired") |
  | refused name | SB4001 ("dynamic execution rejected"), SB4043 ("trap not sash") |
  | expansion head | SB5011 ("command name must be literal") |

  An int call is not in this table. It gets SB4084 with its own advice,
  because the int it returns was never a status.
- **Call classes come from pass 1.** `first_pass_classes` records whether each
  function returns a status, an int or nothing, so a call before its
  definition is judged like one after it. A redefined name gets no class,
  since DD86 refuses it anyway. Pass 1 itself judges no call.
- **Pipelines.** A stage's `-` is no fault. SB4084 applies only when every
  stage is under `-` and every stage had a status. A void function's stage
  counts, because its forked child exits with a status (`Seat::Stage`).
- **The capture condition** is refused in validate, beside DD101's lookup
  forms, rather than in the parser. The refusal comes before the capture's
  kind is weighed, so errmig.42, which pinned the kind refusal on a discarded
  capture, became errmig.59. The parser calls validate's `refused_by_name`,
  so a refused name gets the same code from both.
- **`a || - b` ends with b's status.** `lower_short_circuit` reset `||`'s
  top-level status after its right side, which turned a discarded failure
  into 0. `place_or_reset` now puts the reset before a discarded right side,
  so `a || - b` ends as a lone `- b` does. A right side that sets no status
  (`- wait`) still clears the left failure (55.201). Native, C and the C++
  consumer agree. The rows this exposed are filed as a question; see Filed.
- **The slice double report.** `- slice` as a condition reported SB4076 at
  the `-` and SB4025 at `slice` (bug-suppressed-slice-condition-reports-twice).
  Once the misreport fix let `slice` keep SB4076, `return - slice` regressed
  from SB4014 to the same pair. `check_slice_result_use` now returns the
  condition context its children see, false after a report, so each form
  reports once. `forwards_condition` is unchanged.
- **`- wait` in C.** `emit_wait_c` set `__test_result = 1`, so a `- wait`
  condition differed between the backends (journal 720,
  bug-suppressed-wait-condition-reads-stale-test). Nothing can read it now.
  The assignment is gone, and the stale doc comments in emit_c.rs,
  codegen/dispatch.rs and stmt_handlers.rs are corrected.

## Consequences

- **List reach now goes only through an assignment head.** A command head's
  whole-list `-` (`- a && b`) is SB4084, so `- x=$(cmd) && …` is the only
  route left. Gate 3 of reject-nonadjacent-suppression moved there: under
  `--no-taint`, `- x=$(/bin/echo a) && (( n = ${m[$(/bin/false)]:-0} ))`
  still loses its operand failure, as at base. noreach.14 now rides
  `- x=$(/bin/echo a) && (( ${m[$(/bin/false)]:-0} != 0 )) && echo yes`.
  Without the barrier it prints `after` and exits 0.
- **Cascade.** An SB4084 header cascades SB4072 ("`}` closes nothing"), as
  SB4083 does. The new specs assert their own code and position.
- **The int leak** (bug-int-value-call-leaks-into-status). With
  `fn g -> int { return 3 }`, a program ending in `- g` exits 3, at base and
  now. One ending in `/bin/false || - g` exited 0 at base only because of the
  late reset, and exits 3 now. Native, C and the C++ consumer agree.
- **An NB condition** (`if NB hi { … }` under `--trace`) still compiles and
  tests whatever status the last statement left, as at base. It came up
  while sorting the no-status targets; filed below.

## Specs

| | Ids | Rows |
|---|---|---|
| Added | 24 | 48 |
| Retired | 6 | 12 |

- **Added**, all in both modes:
  - errors.sh, 55.187-55.205:

    | Ids | What they pin |
    |---|---|
    | 55.187 | condition heads |
    | 55.188 | condition-list operands |
    | 55.189 | a statement list's tested operand |
    | 55.190 | the `return` producer |
    | 55.191 | the all-suppressed pipeline |
    | 55.192 | `- wait`, with its pid advice |
    | 55.193 | an int call, and `[[ ]]` |
    | 55.194 | the `return - x=…` stopgap |
    | 55.195 | `return` of a partly suppressed pipeline |
    | 55.196 | legal controls |
    | 55.197-55.199 | `a \|\| - b`'s status, exit and `$(waitstatus)` |
    | 55.200 | an assignment head's whole list |
    | 55.201 | right sides that exit 0 |
    | 55.202 | older codes kept |
    | 55.203 | a call judged by its class, before its definition too |
    | 55.204 | targets with no status keep their rule |
    | 55.205 | pipeline stages |
  - errors.sh: errmig.59;
  - capture_cond.sh: 88.32-88.34;
  - slice.sh: slice.65.
- **Retired, with where each contract went**:

  | Retired | Now |
  |---|---|
  | 55.145-55.147 | 55.189, 55.197-55.201 |
  | 74.52 | 55.190, 55.195 |
  | 88.24 | 88.32 refuses its program; rdr.37 and rdr.38 still pin that a suppressed capture honours its redirect |
  | errmig.42 | errmig.59 |
- **Migrated**: noreach.14, as above.
- **Prediction**: NEW=48, RETIRED=12, FLIPS=0, for a total of 15877 (8171
  native, 7706 C). `mk gate-static` agrees, and spec.db has no earlier row
  for any of the 24 ids.

## Controls

- **Base binary** (d50329c9): 18 of the 24 new ids fail. The six that pass
  are contracts that already held: 55.194, 55.196, 55.200-55.202 and 88.34.
- **Stubs**: 13 reversion stubs, applied one at a time in native mode. The
  unstubbed build of the same harness turned nothing red.

  | Stub | What it disables | Red |
  |---|---|---|
  | discarded | the command and `- wait` refusal | 55.187-55.190, 55.192, 55.193, 55.203 |
  | pipe | the all-suppressed pipeline refusal | 55.191, 55.205 |
  | capcond | the capture-condition refusal | errmig.59, 88.32, 88.33, and DD101's lookup.27 and lookup.28, which share it |
  | retdash | `return - X` (SB4014 again) | 55.190-55.192, 55.194, 55.195, 55.203-55.205 |
  | stopgap | the `return - x=…` hold | 55.194 |
  | resetbefore | the reset before b | 55.197-55.199 |
  | b84 | journal 549's retention clause | 55.200 |
  | barrier | the arithmetic operand barrier | noreach.14 |
  | classify | everything under `-` has a status | 55.193, 55.203-55.205, slice.65, peel.21-23 |
  | int | an int read as a status | 55.193, 55.203, 55.205 |
  | stage | a void stage has no status | 55.205 |
  | noclass | the second pass has no classes | 55.193, 55.203, 55.205 |
  | slicedup | the slice dedupe | slice.65 |
- **Gaps found on the way**, all fixed:
  - peel.42-44, written for this change before the misreport fix, asserted
    SB4084 for a void `- f`. They were red under every binary except the
    classify stub, so they pinned the misreport. They are gone, and
    peel.21-23, which pin SB4076 there, are as at HEAD.
  - The slice double report, and `return - slice`'s regression (slice.65).
  - My first retirement note for 88.24 lost its redirect contract; rdr.37
    and rdr.38 carry it.
- **IR consumers.** Four probes (three `return - a | b` forms and
  `/bin/false || - /bin/false`) print the same output and exit the same way
  natively and through the C++ consumer. sash-trace-augment prints,
  re-exports and traces all four stably. The IR version is unchanged.
- **Standalone**, native and C: errors.sh 886/886, capture_cond.sh 125/125,
  functions.sh 271/271, slice.sh 63/63 and peel.sh 26/26.
- **Gate**: passed at rows 9028073-9043949 in 460s. It ran 15877 checks,
  8171 native and 7706 C; 15853 passed and 24 C checks were skipped. Its 48
  first-ever ids are the predicted 24 in both modes: 55.187-55.205,
  88.32-88.34, errmig.59 and slice.65. Its 12 retirements are the predicted
  6 in both modes: 55.145-55.147, 74.52, 88.24 and errmig.42. Both were
  checked by identity as well as by count. There were no flips, failures or
  ghosts. The compiler, converter and expand units pass 322/34/36.

## Filed

- **q-discarded-status-exit-status** (question, rc: decide). A discarded
  failure sets the exit status in some positions and not others: a lone
  `- /bin/false` exits 1, while `/bin/true | - /bin/false` and
  `- /bin/false | - /bin/false` exit 0. My recommendation is that a discarded
  failure is gone, so such a program exits 0, as `- wait` already does under
  DD126. 55.197-55.199 would then flip.
- **bug-nb-condition-tests-stale-status** (P3, rc: known): the NB condition
  above.
- **bug-retired-mapfile-cofires-escaping-taint** (P4, rc: known): a retired
  `mapfile` filling a global in a function gets SB5067 ("taint escapes
  function"), whose advice cannot be followed, before SB5060. This happens at
  base too; `return - mapfile b` joins it now.
- Notes on bug-int-value-call-leaks-into-status (the exit rows; its
  component now includes sash-cpp), bug-parse-error-in-block-cascades-sb4072
  (the SB4084 cascade) and reject-nonadjacent-suppression (what #4 leaves).

## Hand-off

#5 of the thirteen,
[non-adjacent suppression](../tasks/reject-nonadjacent-suppression.md), is
next. #4 leaves it:
- the `return - x=…` stopgap and 55.194;
- `lower_list_stmt`'s B84 clause and 55.200;
- the barrier's ICE re-probe, and noreach.14;
- gate 3's lost operand failure on an assignment head's list.

## Notes updated

- DD55: "Implemented (journal 752)" under the 2026-11-08 ruling, which strikes
  the partial-enforcement paragraph; noreach.14's vehicle; and the review of
  55.145-55.147.
- DD70, DD74 and DD88 name SB4084 or SB4025 where they said enforcement was
  pending.
- docs/SPEC-outline.md 6.6.3 names the consumers and the codes.
- Tasks:
  - closed as pushed: reject-discarded-status-consumers and
    bug-suppressed-slice-condition-reports-twice;
  - closed as superseded by reject-discarded-status-consumers:
    bug-suppressed-wait-condition-reads-stale-test;
  - new: the three above.
