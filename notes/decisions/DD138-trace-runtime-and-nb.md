title: "DD#138 — `--trace` debug runtime and NB trace notes"
status: accepted
depends: [DD32, DD55, DD104, DD109, DD126, DD127]

1. `sash --trace` is native-only: it links the debug variant of the
   runtime (`sash-rt` built with the `trace` feature). There is no runtime
   switch; a binary built without `--trace` records nothing.
2. The trace runtime records, one line per record: changing directory,
   fork, exec with its argv, exec failure with errno, child reaping with exit
   status or signal, the process's exit status, and `NB` notes.
3. Records go to fd 99 if it is open at launch; otherwise the runtime opens
   a new private file `/tmp/sash-trace.PROGRAM.PID.XXXXXX` there. The
   descriptor is close-on-exec. Recording is best effort; failure is silent
   and never changes the program's status or output.
4. A record is `SECONDS.MICROSECONDS PID KIND [FIELDS…]`, written with one
   `write`. Field bytes outside printable ASCII, `\` and space are escaped;
   a note keeps its spaces. A record over 4 KiB is cut and ends in `...`.
5. `NB WORD…` evaluates its words like `:` and with no special evaluation
   restrictions, writes a note to the sink, and leaves status, the test
   result and the DD126 latches untouched. Its reads are ordinary checked
   reads. It never writes to stdout or a capture.
6. Native compilation without `--trace`, and `--emit-c`, refuse a program
   containing `NB` (SB5110); native `--trace`, `--emit-ir` and `--manifest`
   admit it. One invocation runs one output; a second output mode is refused
   before admission is considered. `NB` must be a
   statement of its own, not part of a list, pipeline, redirect, `-`, `!` or
   `return` (SB5111). Under `--trace`, a program may not name fd 99
   (SB5112); nor may a program with a note under `--emit-ir` or
   `--manifest`.
7. `NB` must not separate a capture from its adjacent attest; that remains
   the ordinary adjacency rule (SB5088).
8. `--emit-ir` and `--manifest` check a program with notes as `--trace`
   does. `--emit-ir` exports each note as authored, an ordinary command whose
   operation target is the builtin `nb` (IR version 13); `--manifest` prints
   the manifest a `--trace` build embeds. A note-free program is checked and
   exported as before. `--emit-c` refuses notes (SB5110), and `--trace`
   combined with any of the three is refused. Binaries embed no IR (DD109); a
   `--trace` binary's embedded source keeps its notes, and `--emit-ir`
   recreates its IR from that source. A consumer that cannot honour a note
   refuses it: the C++ consumer does; `sash-trace-augment` prints it.

---

# DD#138 — `--trace` debug runtime and NB trace notes

DG decided this on 2026-12-08/09 while reviewing the IR-driven trace
augmentor experiment (`notes/tasks/ir-trace-augmentor.md`). It replaces
DD#32's branch/loop tracing, which DG judged unhelpful.
DG authorized adoption onto main on 2026-12-10, retaining the note-free
interim wire contract and postponing consolidation of the experiment records.
[Journal 694](../journal/694-main-ir-and-trace-adoption.md) records delivery.

## DG's decisions

- "existing trace is unhelpful, drop it; no more SASH_TRACE runtime
  switching; --trace instead should use a debug runtime library surfacing
  some of the information I'd otherwise need to see via strace - changing
  directory, fork/exec an external program". He accepted adding exec
  failure, reaping and exit.
- NB is "more like the old `:` no-op form; no special restrictions on
  evaluation - as an experiment, we won't worry about pathological/side-effect
  cases"; status untouched; "without --trace just refuse to compile if NB is
  present"; "NB still should not be used between a capture and adjacent
  attest".
- Sink: "use the high fd if open else open that fd onto a unique file in
  /tmp; best effort, silent failure". DG chose fd 99 and asked for a time
  value in each record.
- Native only. For the wire, DG chose the interim of keeping NB out of
  exported and embedded IR, with a wire representation backlogged.
  (On 2026-12-23 DG removed the IR from binaries altogether, DD109.)
- Asked the same day whether hand-written notes should survive
  `sash-trace-augment` and the transpiler, DG answered: "a hand-written NB
  line should survive". The wire form is wanted
  ([task](../tasks/trace-nb-wire-representation.md)); ~~rule 8 is interim
  until it lands.~~ It landed as IR version 13
  ([journal 734](../journal/734-the-note-survives.md)), replacing rule 8's interim.
- Told on 2026-12-24 that `--manifest` had no real reason to refuse a note,
  DG answered: "yes, --mainfest to admit notes". `--manifest` now checks a
  program with notes as `--emit-ir` does (rules 6 and 8;
  [journal 735](../journal/735-data-not-notes.md)).

## AI choices, reversible

- `NB` is a standalone statement (SB5111). ~~This is what lets the embedded IR
  be prepared exactly without notes: a note in a list or pipeline could not
  be removed without changing the statement around it.~~ That reason left
  with the embedded IR (DD109, 2026-12-23). The AI keeps the rule: a
  standalone note is also what keeps clause 5's status transparency simple,
  and a whole statement is the natural unit for a future wire form. DG
  accepted keeping it on 2026-12-23 ("journal 731, OK").
- The checker treats a note as transparent to `$?` availability and the
  latches (clause 5): a note ahead of a handling branch's first statement
  does not end the handling position.
- The record format, escaping, 4 KiB limit, wall-clock time, `/tmp` file
  name and mode 0600, and the close-on-exec descriptor.
- `--trace` with `--emit-ir`, `--emit-c` or `--manifest` is refused as a
  native-only option. `--runtime-lib=FILE` still overrides the archive.
- ~~The embedded IR comes from a second preparation of the program with notes
  removed. That preparation skips~~ ~~only~~ ~~the dead-variable gate and, since
  journal 730, the uncalled-function gate (SB5050 and SB5116): a variable
  read only by a note is not dead, and a function called only by a note is
  called, in the program that runs. Every other check still runs there, so a
  note that a check depends on can make that preparation refuse a valid
  program, or accept it with types that differ from the binary's
  ([bug](../tasks/bug-note-free-preparation-rejects-valid-trace-programs.md)).~~
  Until 2026-12-23 the embedded IR came from a second preparation of the
  program with notes removed, which could refuse a valid traced program
  ([bug](../tasks/bug-note-free-preparation-rejects-valid-trace-programs.md),
  now closed). Binaries no longer embed IR (DD109), so that preparation is
  gone and the program is prepared once, notes included.
  The embedded source and manifest still describe the program as written.
- Export admission (journal 734). Under `--emit-ir`, and since journal 735
  `--manifest`, a program with any note, inline ones included, is checked as
  `--trace` checks it, so ~~SB5111 and SB5112 apply~~ the note is admitted
  and SB5112 applies (SB5111 applies in every mode), and an exported document
  always describes a program some native build admits. A note-free program
  is checked as an ordinary one, so it may still name fd 99. No envelope
  field marks a traced program; the `nb` operation is the fact.
- ~~`--emit-c` and `--manifest` keep SB5110. DG's ruling named the augmentor
  and the transpiler, which read `--emit-ir`; the C backend has no trace
  sink, and a `--trace` binary embeds its own manifest (DD109).~~
  `--emit-c` keeps SB5110: DG's ruling named the augmentor and the
  transpiler, which read `--emit-ir`, and the C backend has no trace sink.
  DG admitted notes to `--manifest` on 2026-12-24 (above).
- ~~Admission follows the output that runs (journal 735). The CLI accepts
  several terminal modes at once and runs one: `--emit-ir`, else `--emit-c`,
  else `--manifest`. One helper now makes that choice for both output and
  admission, so `--emit-c --manifest` refuses a note with SB5110 instead of
  admitting it and reaching the C backend's ICE. Whether combined terminal
  modes should be refused instead is not decided
  ([question](../tasks/q-combined-terminal-modes.md)).~~
  DG ruled on 2026-12-25 that a second terminal mode is refused
  ([question](../tasks/q-combined-terminal-modes.md), journal 736), so no
  precedence remains: `--emit-c --manifest` is a driver error before any
  note is admitted or refused, and output and admission cannot disagree.
- `sash-trace-augment --print` keeps hand-written notes and omits only the
  notes it would add, so its output for a program with notes still needs
  `--trace`. The C++ consumer refuses a note before fact validation
  (`unsupported: NB trace notes`) rather than dropping it; C++ trace
  support is not designed. DG put it on the backlog on 2026-12-25 with its
  scope undecided ([task](../tasks/cpp-trace-support.md)).

## Mechanism

The compiler classifies `NB` as a builtin (`BuiltinCmd::Nb`). Native codegen
evaluates the words exactly as `echo` does, sending each piece to
`sash_trace_part` between `sash_trace_begin` and `sash_trace_end`, and does
not write the status or test-result variables. Both runtime variants define
those three functions; only the trace variant records. The trace variant's
hooks sit in `sash_fork`, `sash_exec`, `sash_wait`, `sash_wait_any`,
`sash_chdir` and `sash_shutdown`; its sink is chosen in `sash_startup`
before any descriptor binding or program code.

~~The C backend and the IR emitter treat `NB` as unreachable (ICEs naming
SB5110 and this decision).~~ The C backend treats `NB` as unreachable (an
ICE naming SB5110). `trace_notes::check` takes the mode's `Admission`:
refused, trace, or export, which is trace's for a program with a note and
an ordinary program's otherwise. `note_admission` derives it from the same
`alt_output` choice that selects the terminal output. The IR emitter writes
a note's command node as authored, with the operation target `builtin nb`;
its native `command` observation names the same builtin. `mk build` builds
the trace archive at `sash-rt/target/trace/release/libsash_rt.a`.

## Limits

- Native x86_64/AArch64 Linux only; no C backend or C++ runtime support.
  The C++ consumer refuses a note (`unsupported: NB trace notes`).
- The ARM QEMU spec gate takes explicitly supplied ordinary/trace archives
  for the target and, when hosted in the guest, for the compiler host too.
  Staging, guest-local residency and omitted-option selection are covered;
  the trace extension is not a fresh full four-way matrix campaign.
- Records from concurrent processes interleave whole lines, with no total
  order beyond each process's own sequence and the timestamps.
  A child's exec record may therefore precede its parent's fork record.
- An unreaped background child has no reap record.
- ~~Exported IR cannot represent a traced program's notes (clause 8), so a
  `--trace` binary's IR cannot be recreated from its extracted source
  (DD109).~~ Since IR version 13 it can (rule 8).
