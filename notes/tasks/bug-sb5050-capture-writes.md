title: "Bug: SB5050 never sees a write inside a capture"
status: open
priority: P3
kind: bug
component: [sash]
depends:
  - enforce-capture-single-producer
gates:
  - "`echo $(int x=1)`, `echo $(int x=1 )`, `echo $(str s=a)` and `echo \"$(int x=1)\"` (csc.1-csc.4) no longer compile clean, in either backend"
  - "a spec at a fresh id pins the refusal by its distinguishing text, and the function form `fn f { int x=1 }` keeps SB5050"
  - "no write spelling survives in a capture producer's operands: `${x:=…}` keeps SB4034 and arithmetic mutation keeps SB4020"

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
closes this by construction rather than by teaching `collect_writes` about
captures. This task owns the evidence that a capture can no longer hide a
dead write. The enforcement task migrates csc.1-csc.4's own claim, which is
about parsing (a `$( )` closer beats DD71 absorb).
