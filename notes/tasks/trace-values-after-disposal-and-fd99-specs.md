title: "Explore trace values after a forced read or a post-`if` attest, and move ex.46/ex.47 off fd 99"
status: open
priority: P3
kind: tooling
component: [sash-trace, spec]
rc: post
depends: []
gates:
  - "ex.46 and ex.47 name a high descriptor other than 99 and still fail the actual redirect under `ulimit -Sn 70`, in both modes, keeping their ids"
  - "their old keys leave known-exceptions.list, and the rewritten programs pass roundtrip, the `--trace` compile and execute"
  - "DG has options with tradeoffs for showing a value after a forced read (regexresult.44) and before a post-`if` attest (dispose.8, dispose.9); his choice is implemented, or those three entries stay with his reason recorded in the list"
  - "a full sash-trace campaign passes after the list changes, and the exceptions it allows are exactly the list's"

# Trace values after a forced read or a post-`if` attest; ex.46/ex.47 off fd 99

DG asked for this task on 2026-12-14. Both parts shrink
`sash-trace/tests/known-exceptions.list`, which holds five programs.

## Values a store note cannot show

Three entries fail for one reason. A clean write over a disposed
acquisition is legal, but disposal is not resolution (DD128 rule 9), so the
binding stays tainted. The augmentor's store note after that write reads
the binding with a plain `${x}`. A note's reads are ordinary checked reads
(DD138 rule 5), so the note is SB5020. The list records DG's 2026-12-09
ruling that a note exposing such a read is deliberate.

Two shapes reach it. I reduced each and ran it through the augmentor on
fc06a682:

- **A forced read.** In regexresult.44 (`spec/regex.sh`, key
  `60f8367ce6e57546`), `${trusted:!~}` disposes of the acquisition and the
  helper `index` writes `trusted=changed`. Reduced:

      str x=$(/bin/echo acquired)
      echo "${x:!}"
      x=clean
      echo "${x:!}"

  The note after the acquisition already omits the value
  (`NB "store L1 x"`). The note after `x=clean` is
  `NB "store L3 x=[${x}]"`: SB5020.

- **An attest after the `if`.** dispose.8 and dispose.9 (`spec/taint.sh`,
  keys `97fd76888baf65e2` and `594bd3dca561d39e`) write a fallback in the
  `else` of a failed capture and of a failed pipeline reader. The failure
  edge disposes of what failed, and the fallback keeps the taint until the
  attest after the `if`; an attest inside the branch is SB5088. Reduced:

      str y
      if y=$(/bin/sh -c "exit 4") { : } else { y=fallback }
      attest y [[ -n $y ]]
      echo "$y"

  The note ending the `else` is `NB "store L2 y=[${y}]"`: SB5020. The
  `if ! y=$(…) { y=fallback }` spelling fails the same way.

Directions to explore; none is decided:

1. **Omit the value**, as the acquisition's note does. The programs become
   traceable but show nothing there. The augmentor must know the write kept
   the taint: from the exported IR, if it carries or gains such a fact, or
   by repeating rule 9 itself, a second implementation of a compiler rule.
2. **Defer the value** to the first point where a plain read is legal, such
   as just after the post-`if` attest. This covers only the `if` shape;
   regexresult.44's binding never resolves.
3. **Force the note's read**, `${x:!}`. The value appears where it was
   written, but the tool would take on trust a value the author has not,
   and the compiler would no longer judge the note's read, which DG's
   2026-12-09 ruling leaves to it.
4. **A trace-only read** that taint does not count. This amends DD138.

FLAG for DG: options 3 and 4 change what a note may read.

## ex.46 and ex.47 off fd 99

ex.46 (`exec > ex_no_backup 99> /dev/null`) and ex.47 (`exec 1>&99`), at
`spec/exec.sh:319-325`, run under `ulimit -Sn 70` so that fd 99 is
invalid. Under `--trace` a program may not name fd 99 (DD138 rule 6,
SB5112), so neither can be traced (keys `e19921ee0cb2de4e` and
`882bdf9d560c7aad`). I probed fd 98 under the same limit on fc06a682: both
forms print `1` then `restored` with status 0 in native and C, and their
augmented programs compile under `--trace` and print the same.

The spec text changes, so each program's key, the first 16 hex digits of
the sha256 of its `-c` text, changes too. The harness never reports a stale
entry, so the old keys must be removed by hand.

## Related, not in scope

- An entry excuses any failure in every harness, and a stale entry passes
  silently. Keying entries by program, harness and expected code, and
  failing on a stale or passing one, would make the list a gate.
- DD138 has been accepted since f86d530c, yet "trial DD#138" remains at 15
  tracked sites, including the list's fd 99 comment and `sash --help`
  (`sash/src/lib.rs:400`).
