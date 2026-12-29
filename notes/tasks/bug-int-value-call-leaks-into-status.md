title: "bug: an int function's value call leaks its answer into $?"
status: open
priority: P2
kind: bug
component: [sash]
rc: blocker
depends: []
gates:
  - "`/bin/true`, then `int n=$(( (count) ))` with `fn count -> int { return 7 }`, then `$?` no longer reads 7 in either backend"
  - "the same for `int n=$(count)`, an arithmetic subscript and a word-embedded `$(( (count) ))`"
  - "`_=$(( (count) ))` no longer establishes a status that reads as the integer answer"
  - "the chosen repair is checked against DD55's availability rule and DD58's integer/status separation, with fresh-id specs in both modes"

## Finding (2026-12-14, AI, while probing taint specs for N1)

DD58 rules that an integer answer and a status are different types
("Integer values are not statuses", journal 573). Native and the C oracle
nonetheless both let an integer function's `return N` overwrite the status
register when it is called for its value. SB5012 does not count an `int`
assignment as a status producer, so it stays "transparent" and a preceding
command keeps `$?` available. The runtime value of `$?` is then the integer
answer, not that command's status.

| Program | Native and C |
|---|---|
| `fn count -> int { return 7 }`, `/bin/true`, `int n=$(( (count) ))`, `echo "f:$? $n"` | `f:7 7` |
| `fn count -> int { return 7 }`, `_=$(( (count) ))`, `echo "a:$?"` | `a:7` (accepted with no preceding command) |
| then `int n=$(( (count) + 1 ))`, `echo "b:$? $n"` (the preceding command is `echo`) | `b:7 8` |
| then `fn zero -> int { return 0 }`, `_=$(( (count) + (zero) ))`, `echo "c:$?"` | `c:0` (last callee wins) |

`int n=$(( (count) ))`, `int n=$(count)`, `str s="x$(( (count) ))"` and
`int n=$(( (len abc) ))` with no preceding command are all SB5012, so it is
the transparency case that exposes the leak.

## Repair question

The bug itself needs no ruling. Two repair shapes are visible, and the
choice may need DG if they change which programs are legal:

1. Value calls preserve the caller's status register, so the transparent
   assignment really is transparent (a lowering fix in both backends).
2. An assignment containing a value call ends status availability, so the
   later `$?` becomes SB5012 (a validation change).

`_=$(( … ))` establishing availability belongs with
`q-arith-test-statement-status` (assignments have no result, DD31); keep
the two consistent.
