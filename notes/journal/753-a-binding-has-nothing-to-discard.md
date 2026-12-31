title: "A binding has nothing to discard"
date: 2026-12-31

# A binding has nothing to discard

Change #5 of the thirteen RC blockers (journal 748):
`reject-nonadjacent-suppression`. DG ruled on 2026-11-08 (journal 588):
"reject the - not adjacent to the command". DD55 records the rule and DD71
applies it to value bindings. Journal 752 enforced it for a `-` before a
command whose status something consumes. What was left went through a
binding. A `-` before an assignment discarded the status of the captures in
its value, so `- x=$(cmd)` ran as `x=$(- cmd)`. An assignment head also
carried the `-` across its whole `&&`/`||` list. DG replied to the brief:

> proceed

## The rule

A binding has no status (DD71), so a `-` before one has nothing to discard.
SB4076 ("`-` has nothing to discard") is reported at the `-`, whatever the
value. That covers scalar, cell and append bindings, literal values,
captures in values or indices, multi-assignments and `return - x=…`, with or
without taint. Nothing is rewritten to an inner `-`. The advice names where a
`-` could stand instead, if anywhere:

| Binding | Advice |
|---|---|
| a capture whose command has a status | put it on the command inside the capture (`x=$(- cmd)`) |
| a bare lookup capture | put it inside a bare lookup capture; a defaulted lookup has no status to discard |
| nothing with a status | a binding has none. Drop the `-` |
| a status a condition, `&&`, `\|\|` or `return` consumes | drop the `-`, naming the consumer |

| Program | Before (3986bec3) | Now |
|---|---|---|
| `- x=$(/bin/false); echo "a1 [$x]"` | `a1 []` | SB4076, capture advice |
| `str x=a; - x+=$(/bin/false)` | `a7 [a]` | SB4076, capture advice |
| `- x=$(strlen $(/bin/false))` | `[0]` | SB4076, capture advice |
| `fn f { echo tok }; - x=$(f)` | `[tok]` | SB4076, "a binding has none" |
| `str x=""; - x=lit` | `[lit]` | SB4076, "a binding has none" |
| `- x=${a:-d}` | `d` | SB4076, "a binding has none" |
| `- a=$(arg 1)` | SB4076, lookup advice (journal 663) | the same |
| `if - x=$(/bin/echo a) { echo "y $x" }` | `y a` | SB4076, "the status is for the condition to test" |
| `- x=$(/bin/echo a) && (( n = ${m[$(/bin/false)]:-0} ))` (`--no-taint`) | `after 0 [a]` | SB4076, "… for `&&` to test" |
| `fn f { return - x=$(/bin/echo a) }` | SB4014, the stopgap | SB4076, "… for `return` to pass on" |

The consumer advice leads to legal source. `return x=$(/bin/echo a)` with
a global x that is read later prints `[a]`, and with `/bin/false` it takes
the `||` branch.

## Choices made while implementing

- **Where.** The parser already judges what a head `-` stands before
  (`suppression_target_error`, journal 741). It now hands an assignment to
  `binding_suppression_error`, which replaces validate.rs's lookup-only
  `check_lookup_binding_suppression` and the `return - x=…` stopgap
  (`parse_suppressed_return_producer`), so one site judges every binding.
  The AST keeps `Suppressed(List)`. The parser refuses the form before
  anything lowers it, so a new shape would buy nothing.
- **Which advice.**
  - The capture advice applies only where a `-` inside the capture would
    itself be legal. `capture_has_status` mirrors the capture's own checks: no
    status where the producer's `-` or `!` consumes it, nor for a compound, a
    statement-only builtin, a value-only call, or a void or int function. A
    non-literal head counts as having a status.
  - A multi-assignment's `-` stands before its first binding only.
  - Nested captures count, so `- x=$(strlen $(/bin/false))` gets the capture
    advice. The advice names the shape, not the position; the repair is
    `x=$(strlen $(- /bin/false))`.
- **The consumer.** A `-` can stand in a status slot, such as an `if` head
  or an `&&` operand. The DD143 slot judge refuses one before a discarded
  status (SB4084, "discarded status consumed") and passes one before a
  binding. It now records each `-` it passes, with its consumer, on the
  Scanner (`note_slot_dashes`), so the binding refusal can say what takes
  the status. Each slot form reports once, with no SB4072 ("`}` closes
  nothing") cascade: `if`, `while`, an `&&` operand and `return`.
- **ICEs.** No head `-` reaches a list or a binding's captures now, so the
  lowering paths that served one are ICEs, each with a should_panic test:
  - the arithmetic operand barrier in `lower_arith_test_stmt`, where the
    `unsuppressed` wrapper is gone;
  - a suppressed assignment in `lower_suppressed_stmt`;
  - a suppressed `&&`/`||` list in `lower_list_stmt`, with B84's
    `|| state.suppressed > 0` clause deleted. `- cmd &` returns before the
    ICE and stands.

  Each names a parse rule, so each is orthogonal (AGENTS.md): it would also
  catch a lowering that recreates the reach. Without them, `lift_cmdsub`
  would quietly run `- x=$(cmd)` as `x=$(- cmd)` again.
- **`lower_attest_list`** drops the same `state.suppressed` term. Its one
  caller runs it after the list ICE, so the change preserves behaviour.
- **Base accepted more than the five R1 rows.** It also accepted
  `- x=$(- cmd)`, `- x=$(! cmd)`, `- n=$(( ${m[$(cmd)]:-0} + 1 ))` and
  `- x=${m[$(cmd)]:-0}`. All are SB4076 now; 55.207 and 55.210 pin them.

## Specs

| | Ids | Rows |
|---|---|---|
| Added | 5 | 10 |
| Retired | 3 | 6 |

- **Added**, errors.sh, both modes. A `dsb` helper requires one SB4076 at
  the `-`, the exact advice and no output.

  | Id | What it pins |
  |---|---|
  | 55.206 | the capture advice, for every capture with a status |
  | 55.207 | "a binding has none", for every binding without one, and the multi-assignment |
  | 55.208 | the lookup advice |
  | 55.209 | the consumer advice for a condition, `\|\|`, `&&` and `return`; two `-` are two errors |
  | 55.210 | with `--no-taint`, no route into an operand: B84's list, noreach.14's test, an arithmetic value and a subscript. The control: a capture's own `-` in a subscript still discards its command's status |
- **Retired**, with where each contract went:

  | Retired | Now |
  |---|---|
  | 55.194, the `return - x=…` stopgap | 55.209 |
  | 55.200, an assignment head's whole list | 55.209, 55.210 |
  | noreach.14, the barrier on that list | 55.210, and the ICE's unit test |
- **Narrowed**: 55.201 kept its three sources that remain legal; the
  assignment-head source went with 55.200.
- **Unchanged**: errors.sh 55.133 is SB4024 ("assignment in a background
  job") at both binaries. capture_cond.sh lookup.30/.31/.64/.65 assert only
  the code and subject, and pass.
- **Prediction**: NEW=10, RETIRED=6, FLIPS=0, for a total of 15881 (8173
  native, 7708 C). `mk gate-static` agrees, and spec.db has no earlier row
  for 55.206-55.210 (the 55.x high-water mark was 205).

## Controls

- **Corpus**: 345 probe programs compared on full diagnostic text against
  base. 120 differ, every one by a new SB4076.
- **Base binary** (3986bec3): 55.206, 55.207, 55.209 and 55.210 fail.
  55.208 passes, because the lookup text already existed (journal 663), and
  so does the narrowed 55.201.
- **Stub**: `capture_has_status` returning true turns exactly 55.207 red.
- **Standalone**: errors.sh 888/888 in native and C.
- **Gate**: `NEW=10 RETIRED=6 FLIPS=0 mk -p 1 gate` passed. Rows
  9043950-9059830 hold 15881 checks: 15857 passing, 24 skipped, none
  failing. The new and retired ids are exactly those predicted. Unit tests:
  325 compiler (322 plus the three ICE tests), 34 convert, 36 expand.

## Filed

- **bug-doubled-dash-reports-command-not-found** (P4, rc: known):
  `- - /bin/false`, `- - x=1` and `x=$(- </etc/hostname)` are SB5011
  ("command '-' not found") at the first `-`, as at base. They should name
  the misplaced `-`.
- **reject-pointless-statements**: a note and a FLAG for DG. `- cmd &` is now
  the one head `-` over a list. Before a void function's job it changes
  nothing observable, even when a signal kills the child. Before an external
  job it silences only the wrapper's `command failed` report, which
  background-external-direct-exec removes. Before a status or int call's job
  it is required (SB4016, "unhandled call result"). DD55 keeps `- v &` legal
  because a job has its own process status, though the `-` does not touch it.
- Delivered notes on q-suppression-reach-residuals (R1, R2, R4, R6, R7, B84),
  q-suppression-and-stage-residuals and bug-arith-comma-classified-compound
  (d02 is still SB4023, the comma refusal, at both binaries).

## Hand-off

#6 of the thirteen,
[pointless statements](../tasks/reject-pointless-statements.md), is next.

## Notes updated

- DD55: struck the whole-list and assignment-head reach where it was still
  described as pending or current, and recorded the enforcement.
- DD70, DD71 and DD31 name SB4076 where they deferred to this task.
- docs/SPEC-outline.md 6.6.2 names SB4076.
- Tasks: reject-nonadjacent-suppression closed as pushed; the notes and new
  task above.
