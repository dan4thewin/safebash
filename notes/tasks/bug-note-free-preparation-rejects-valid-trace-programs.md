title: "Under --trace, the note-free preparation rejects programs that compile with their notes"
status: done
outcome: pushed
priority: P2
kind: bug
component: [sash]
depends: []
gates:
  - "DG chooses the fix approach (FLAG below; settled 2026-12-23 by removing the embedded IR, see Outcome)"
  - "a --trace program the checks accept with its notes also builds its embedded IR: a parameter or slot typed only by a note's call, and an acquisition disposed of only by a note's forced read (binaries embed no IR since 2026-12-23; each program builds and runs)"
  - "trace.sh pins each shape, and DD#138's reversible-choices text matches what the second preparation skips (nb.23-nb.25; the second preparation is gone and DD#138 strikes its text)"

# The note-free preparation is not a re-description

Found 2026-12-22 while implementing SB5116 (journal 730). It predates SB5116:
the baseline binary at `05dd2758` behaves identically on every probe below.

Trial [DD#138](../decisions/DD138-trace-runtime-and-nb.md) rule 8 embeds a
`--trace` binary's IR with its notes removed. `native_artifacts`
(`sash/src/lib.rs`) does that with a second `prepare_program_with(…,
Notes::Strip)` after the program as written has passed every check. That
second preparation re-runs the checks, and DD#138's reversible AI choice
assumed only one of them could change: "That preparation skips only the
dead-variable gate, because a variable read only by a note is not dead in
the program that runs." SB5116 is now skipped there for the same reason.

The assumption is false. DD#138 rule 5 makes a note's reads ordinary checked
reads, and a note's capture is an ordinary call, so a note can decide a type
or dispose of an acquisition. Without the note, the second preparation types
or checks a different program, and its error, printed as the compile's
result, describes a program the author did not write.

## Evidence

A note requires `--trace` (SB5110), so these programs exist only there. Each
compiles without `--trace` once its `NB` becomes an ordinary statement, and
each passes the kept preparation under `--trace`.

A DD#141 parameter typed only by a note's call:

```sh
fn f(x) { int y=$x; echo $y }
int n=3
NB "$(f $n)"
echo hi
```

```text
1:11: error [SB4030] cannot assign string value to int variable `y` — …
No call passes `x` a typed value yet (DD#141 rule 5), so it is checked as a
string. Declare it `int x`, or pass it an int.
```

The kept preparation does count the note's call: with
`fn f(x) { echo "$x" }` and a final `f "str"`, it reports "this call passes
a string to parameter `x` of `f`, which the call at 3:7 made an int". The
function need not be note-only: with `f 5` in place of `echo hi`, the
stripped program types `x` from the literal alone and reports "its calls
pass only bare literals, which decide nothing".

A DD#100 slot typed only by a note's call:

```sh
fn f { int k=${A[0]}; echo $k }
int array a=(4)
NB "$(f =a)"
echo hi
```

reports SB4030 at `int k=${A[0]}`.

An acquisition disposed of only by a note's forced read (DD#128 rule 9):

```sh
str x
readline x
NB "${x:!}"
x=foo
echo "${x:!}"
```

reports SB5114 at 4:1. That error comes from the stripped preparation: with
a dead `int z=1` prepended, the report becomes SB5050 for `z`, which the
kept preparation reaches only after accepting the write. `_=${x:!}` in place
of the note compiles.

The bug also has a silent form. When the note-free program passes, the build
succeeds, but the embedded IR records the note-free program's types, not
those of the program the binary runs: `compile_native` lowers the kept
preparation and embeds the stripped one's IR.

```sh
fn f(x) { echo "x=$x" }
int n=3
NB "$(f $n)"
f 5
echo $n
```

As written, the note's call makes `x` an int: a final `f "str"` reports
"this call passes a string to parameter `x` of `f`, which the call at 3:7
made an int". `sash --extract BIN ir` records `__f_x` as `string`, because
the bare literal in `f 5` decides nothing. `--emit-ir` on the same program
with `_=$(f $n)` in place of the note records `int`. By rule 8's letter the
embedded IR is accurate, since it describes the program with its notes
removed, but that is not the program the binary runs.

As read from sash-trace's placement rules, the augmentor's own notes reach
neither form. They only read variables, never call a function or force a
read, and removing them gives back the program the augmentor exported, which
had already passed every check. Hand-written notes reach both.

## FLAG for DG (answered below): the fix approach

The fix is mandatory; its shape touches DD#138's interim contract.

- **(a) NB on the wire.** Do
  [trace-nb-wire-representation](trace-nb-wire-representation.md) now: an
  `nb` tag, an IR version bump, and the embedded IR prepared from the
  program as written. The second preparation, and this whole class, go away.
  That task's gate requires the transpiler track's agreement first, and
  sash-trace's strict `IR_VERSION` moves in the same change.
- **(b) Seed the second preparation.** Keep rule 8's interim. The note-free
  preparation adopts the kept preparation's call-decided facts: parameter
  decisions, slot signatures and collection counts. It re-runs no admission
  gate, because the kept preparation already passed them all. The IR then
  states types decided by calls it does not show, and it can describe a
  program sash refuses: the third program, without its note, writes over an
  undisposed acquisition. This keeps the language unchanged, but the type
  checker has to accept external decisions, and every future check would
  need the same audit.
- **(c) Notes stop influencing checks.** A note's calls decide no type and
  its reads dispose of nothing, in both preparations. This keeps the interim
  simple, but changes accepted programs: all three programs above are
  refused, with an accurate message. (This said "the first and third"; the
  slot program's only deciding call is its note too.) The two preparations
  then agree by construction, so the silent form goes as well. A note's call
  still runs the function, and a note can still write a global through it at
  run time.

The AI recommends (a). It is the backlogged root fix, and this bug is the
cost of the interim that the backlog entry did not price. If the transpiler
track cannot take a wire change yet, (b) preserves every accepted program.

A second question, added 2026-12-22: the gates above cover only refusals.
The AI reads rule 8's intent as keeping notes off the wire, not re-typing the
program, which would make the silent form part of this bug. If DG agrees, a
further gate would require the embedded IR's types to be those the binary's
program was checked with, pinned in trace.sh through `--extract`. (a), (b)
and (c) all meet it.

## Outcome, 2026-12-23

The AI explained this bug to DG on 2026-12-23. DG's next directive was to
stop embedding the IR in binaries: "the size of the IR is dominating the size
of the binary. exclude it. I can be recreated from the embedded source at
need" ([DD#109](../decisions/DD109-artifacts-on-every-compile.md),
[journal 731](../journal/731-the-ir-leaves-the-binary.md)). The second,
note-free preparation existed only to build that IR, so it went too. A
`--trace` program is now prepared and checked once, as written, notes
included. That is none of (a)-(c): the embedded half of DD#138's interim
rule 8 is gone, and NB remains refused on the wire (SB5110). The AI reads
the directive as settling the FLAG and closes this task on that reading;
DG may reopen it. DG confirmed the closure on 2026-12-23 ("journal 731,
OK").

- The three programs in *Evidence* compile and run under `--trace`. `nb.23`
  (parameter), `nb.24` (slot) and `nb.25` (forced read) in `spec/trace.sh`
  pin them, checking both the program's output and the note's trace record.
  All three fail on the pre-change binary at `7ce33305`.
- The silent form is moot: binaries embed no IR, and `--emit-ir` on a traced
  binary's extracted source refuses its notes (SB5110), so no IR describes a
  traced program. The second question, about pinning the embedded IR's types
  through `--extract`, is moot for the same reason.
- DD#138 strikes the second-preparation paragraph and narrows rule 8. DD#86,
  DD#100 and DD#141 strike their sentences about the note-free preparation.
- The wire form ([trace-nb-wire-representation](trace-nb-wire-representation.md))
  stays backlogged. It is now the only way a traced binary's IR could be
  recreated.
