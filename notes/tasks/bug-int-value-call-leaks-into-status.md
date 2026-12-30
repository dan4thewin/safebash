title: "bug: an int function's value call leaks its answer into $?"
status: open
priority: P2
kind: bug
component: [sash, sash-cpp]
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

~~`_=$(( … ))` establishing availability belongs with
`q-arith-test-statement-status` (assignments have no result, DD31); keep
the two consistent.~~ Journal 751 settled availability; see below.

## Journal 751, 2026-12-30

Only a caught failure has a status now (DD55 rule 4). `/bin/true` leaves
nothing to read, so every `$?` read in the table is SB5012, and repair 2's
refusal already holds for reads in main. Base printed `f:7 7`.

The leak is still observable, unchanged from base in native:

- a program whose last statement is `_=$(( (count) ))` exits 7, not 0;
- an EXIT handler whose first statement reads `$(status)` reads 7 after
  that ending.

Only repair 1, value calls preserving the status register, reaches these.
It changes no program's legality, so the repair needs no ruling. Gates 1
and 2 now hold by refusal. Gate 3 concerns the exit status and EXIT's entry
status.

## Note, journal 752

The leak also sets the exit status through a discarded call. With
`fn g -> int { return 3 }`, a program ending in `- g` exits 3, at base and
now. One ending in `/bin/false || - g` exited 0 at base only because `||`'s
top-level reset ran after its right side. Journal 752 moved that reset before
a discarded right side, as a lone `- g` needs, so it exits 3 too. Native and C
agree, and so does the C++ consumer on both programs. Repair 1 should leave
both at 0, and the consumer needs the same change. The consumer does not
admit arithmetic calls, so the original table cannot be compared there.
