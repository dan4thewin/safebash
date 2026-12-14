title: "Bug: SB5050 never sees a write inside a capture"
status: done
outcome: pushed
priority: P3
kind: bug
component: [sash]
depends:
  - enforce-capture-single-producer
gates:
  - "`echo $(int x=1)`, `echo $(int x=1 )`, `echo $(str s=a)` and `echo \"$(int x=1)\"` (csc.1-csc.4) no longer compile clean, in either backend"
  - "a spec at a fresh id pins the refusal by its distinguishing text, and the function form `fn f { int x=1 }` keeps SB5050"
  - "no write spelling survives in a capture producer's operands: `${x:=…}` keeps SB4034 and arithmetic mutation keeps SB4020"

## Resolution (journal 716)

[enforce-capture-single-producer](enforce-capture-single-producer.md)
closed this by construction. A declaration is never a producer, so no
capture can hold a dead write:
- csc.1-csc.4 now draw SB5113 ("a capture holds one producer, not a
  declaration") at 1:8, 1:8, 1:8 and 1:9 in both backends. Each is located
  at its declaration and is reported only once the `)` has closed the
  capture, so they keep their parsing claim.
- cap.40 (misc.sh) pins that refusal by its text at a fresh id, with the
  rest of the refusal matrix.
- cap.76 (misc.sh) pins the operand side by text in both backends, with and
  without taint and under `--emit-ir`, each with exactly one diagnostic:
  `${x:=v}` is SB4034, while `$((i++))`, `$((i += 1))` and `$(g $((i = 2)))`
  are SB4020. The repair, `fn f { int x=1 }`, keeps SB5050.

`collect_writes` was not taught about captures and does not need to be.

# SB5050 never sees a write inside a capture

csc.1-csc.4 (errors.sh, the `csc` block) compile `echo $(int x=1)` clean,
with no output and no diagnostic. The same declaration in a function, `fn f
{ int x=1 }`, draws SB5050 (a variable assigned but never read). The
vehicle conversions of [journal 714](../journal/714-captures-hold-one-producer.md)
surfaced it: converted to functions, those four specs flipped.

`collect_writes` (validate.rs, the SB5050 block) descends control-flow
bodies through `child_bodies()`. Its `Assignment`, `Declaration` and
`Command` arms never visit a capture inside the statement's words, so a
capture's declarations are never collected.

[DD139](../decisions/DD139-capture-single-producer.md) rule 2 refuses a
declaration or assignment inside a capture, so
[enforce-capture-single-producer](enforce-capture-single-producer.md)
closed this by construction in journal 716, rather than by teaching
`collect_writes` about captures. This task owns the evidence that a capture
can no longer hide a dead write. The enforcement task migrated csc.1-csc.4's
own claim, which is about parsing (a `$( )` closer beats DD71 absorb).
