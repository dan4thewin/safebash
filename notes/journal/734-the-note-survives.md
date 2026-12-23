title: "The note survives"
date: 2026-12-23

# The note survives

DG, 2026-12-23 ([journal 733](733-the-stale-copy-was-mine.md)):

> a hand-written NB line should survive

This entry carries a hand-written `NB` note through `--emit-ir`, as IR
version 13, to both of that IR's consumers. `sash-trace-augment` prints it;
the C++ transpiler refuses it, because C++ has no trace sink. It closes
[trace-nb-wire-representation](../tasks/trace-nb-wire-representation.md).

## What changed

- **Admission.** `trace_notes::check` now takes the mode's `Admission`:
  refused, trace or export. `note_admission` picks trace for `--trace`,
  export for `--emit-ir` and refused otherwise. That is the CLI's own
  precedence: with `--emit-ir` present, IR is the only output, whatever
  other mode is named. Export checks a program with a note as `--trace`
  does, so an inline note is SB5111 and naming fd 99 is SB5112. A note-free
  program is checked as an ordinary one. `--emit-c` and `--manifest` still
  refuse a note (SB5110), and `--trace` with any of the three is still
  refused.
- **The wire.** The emitter writes a note as authored: an ordinary command
  node whose operation target is `{"kind": "builtin", "builtin": "nb"}`,
  and whose native `command` observation names the same builtin.
  `IR_VERSION` is 13.
- **A retired ICE.** `emit_ir::facts::builtin`'s `Nb` arm was an ICE
  asserting that no exported IR carries a note, pinned by a `should_panic`
  test. The arm is now reachable and returns `"nb"`, so the test went with
  the ICE, leaving the compiler 320 unit tests. The C backend's `Nb` ICE
  stays, its text now "SB5110 refuses NB under --emit-c".
- **sash-trace** reads version 13. It already printed a note as an
  ordinary command, so `--print` and augmentation keep a hand-written one;
  the README, usage text and `print.rs` now say so. The `execute` harness
  compiles every variant of a program with notes under `--trace`, runs the
  original twice, and requires its note records to survive: exactly, in the
  printed program, and among the augmentor's own in the augmented one.
  Records are compared as multisets, since forked writers may interleave.
  A new `hand-notes` control makes the printer write a note as `:`. It runs
  only on documents with a note.
- **The C++ consumer** reads version 13 and knows the builtin.
  `Checked::new` refuses a note before fact validation, located at its
  command: `unsupported: NB trace notes`. The consumer-boundary suite has
  the new case. The inventory's trace-notes row names the refusal and is
  now owned by [cpp-language-completion](../tasks/cpp-language-completion.md),
  which holds the FLAG below.
- **A consumer case rebuilt.** `unknown-signature` compiled
  `fn unused { echo safe }` to get a function with no collection
  signature. SB5116 has refused that source since journal 730, so the
  consumer suite could not generate the case (see Noticed). It now mutates
  the `functions` fixture's first function to a null `collections`, which
  must still be refused at its location as `unsupported: unknown
  collection signature`.
- **Documents.** IR.md (header, history, envelope, builtin vocabulary),
  GUIDE.md, sash.1, README.md, AGENTS.md, DD104, DD109 (its NB limit
  struck), DD138 (rules 6 and 8, Mechanism, Limits), status.md, the C++
  documents, [q-emit-ir-coverage-without-embedding](../tasks/q-emit-ir-coverage-without-embedding.md),
  [ir-trace-augmentor](../tasks/ir-trace-augmentor.md)'s limits, and
  [narrow-emit-ir-undecided-nulls](../tasks/narrow-emit-ir-undecided-nulls.md),
  which now notes the rebuilt consumer case.
  Present-tense "JSON12" became "JSON13", as e7b03f9f renamed every
  "JSON11"; historical sentences keep their number.

## Specs

`spec/trace.sh`, `plan` 24 to 30, native-only:

- Rewrote `nb.2` in place: `--emit-ir` admits a note and carries it as the
  builtin `nb`, checked by a new `ir-json.py notes` that also takes the
  note's words. It asserted the interim refusal before.
- New: `nb.26` and `nb.27` (`--emit-c` and `--manifest` refuse a note),
  `nb.28` and `nb.29` (an exported program with a note is held to SB5111
  and SB5112, and SB5110 is not raised), `nb.30` (a note-free export may
  name fd 99) and `nb.31` (a traced binary's extracted source exports,
  notes included).

`nb.26` and `nb.27` first asserted a bare `SB5110`. That code has two
sites: the diagnostic, and the C backend's ICE, whose text names it. Under
the first stub below, `--emit-c` reached the ICE, which would have
satisfied the bare code. Both now assert the rendered `error [SB5110]`.

Controls, with each stub saved, applied, built and run with `trace.sh`
standalone, then restored byte for byte and rebuilt:

- **The change reverted, plus a guard stub.** `--emit-ir` refused (the
  admission before this entry), and `--emit-c` and `--manifest` exported.
  Exactly `nb.2`, `nb.26`, `nb.27`, `nb.28`, `nb.29` and `nb.31` went red,
  as predicted. The first two stubs touch disjoint modes and each spec
  names one mode, so each red is attributable.
- **Export ignoring whether notes are present.** Only `nb.30` went red.

`nb.26`, `nb.27` and `nb.30` pin behaviour that held before this entry, so
the old binary cannot turn them red; the guard stubs are their negative
control.

## Choices made without DG

Each is reversible and listed for his veto. DD#138's "AI choices" records
the first five.

- **Export's scope.** A program with any note, inline ones included, is
  checked as `--trace` checks it, so an exported document always describes
  a program some native build admits. A note-free program keeps fd 99.
- **No envelope marker.** Nothing in the envelope says a program was meant
  for `--trace`; the `nb` operation is the fact.
- **`--emit-c` and `--manifest` keep SB5110.** The ruling named the
  augmentor and the transpiler, which read `--emit-ir`. The C backend has
  no sink, and a traced binary embeds its own manifest. The SB5110 message
  still says a note requires native compilation with `--trace`, which is
  the remedy in every mode that raises it.
- **`--print` keeps hand-written notes**, so its output for a program with
  notes still needs `--trace`. It omits only the notes it would add.
- **The C++ consumer refuses a note** rather than drop it, before any other
  fact is validated.
- **The inventory row's owner** moved from `ir-trace-augmentor` to
  `cpp-language-completion`, which owns the remaining C++ gap.
- **`nb.2` kept its id** although its assertion inverted, as journal 731
  rewrote `jir.10`. The subject is unchanged; the rule changed under it.
- **The owning task's gate 2**, that the transpiler track agree the wire
  change before it lands, is met by changing that consumer in the same
  commit, under DG's ruling that a note survive the transpiler.
- **`unknown-signature` was rebuilt, not retired.** The wire still admits
  a null `collections`, so the consumer's refusal of one is reachable by a
  document, if no longer by a source. Narrowing that null belongs to
  [narrow-emit-ir-undecided-nulls](../tasks/narrow-emit-ir-undecided-nulls.md),
  which would make the case's expected refusal invalid IR instead.

## FLAG for DG

**C++ trace support.** The consumer now refuses a note. The options:

1. Keep refusing.
2. Carry notes into generated C++ through a note-only sink.
3. Full parity with the native debug runtime's records.

I recommend the first now and the second when C++ trace support is
designed. Your "should survive … the transpiler" may mean more than a
refusal.

## Evidence

- **Unit tests:** the gate's `mk test` passed 320 compiler, 29 converter
  and 34 expand tests. The compiler's count is journal 731's 321 less the
  retired ICE test.
- **Static checks:** `cargo fmt --check` and clippy `-D warnings` with
  tests, on the final compiler code. The transpiler's ran inside
  `slice-test`'s consumer check, whose first run failed `cargo fmt
  --check` on the new `refuse_trace_notes`; I reformatted it.
- **Standalone spec runs**, with `PATH` prepended: `trace.sh` 30 of 30
  natively.
- **sash-trace**, on a corpus harvested with this binary: 3799 documents
  exported, 10 of them with notes, and 136 skipped as needing options the
  plain export does not supply. `mk -p 1 test` passed: `check`;
  `cli-test` `{'ok': 10}`; roundtrip `{'ok': 3799}`; traced roundtrip
  `{'ok': 3794, 'rejected': 5}`, the five it allows; execute `{'ok': 3724,
  'nondeterministic': 70, 'augmented-build': 5}`, with 2750 programs
  carrying at least one trace line and 38 entries left in the private /tmp
  and discarded. Against journal 732, every count that grew grew by
  exactly 10, the programs with notes. Execute on those ten alone reported
  `{'ok': 10}`.
- **sash-trace controls:** `mk -p 1 controls` turned all five red.
  quote-escape (roundtrip) `{'ok': 3791, 'differs': 2, 'rejected': 6}`;
  bare-words (cli) `{'ok': 9, 'failed': 1}`; restricted (compile)
  `{'ok': 3467, 'rejected': 332}`; value-rule (compile) `{'ok': 3609,
  'rejected': 190}`; and the new hand-notes (execute) `{'printed-build': 6,
  'printed-notes': 4}`, explained under Noticed.
- **sash-cpp:** `check-inventory.py` passed: 58 operation families, 193
  source tokens, 14 required facts, 12 positions. `mk -p 1
  BUILD=build/s734 CORPUS=build/s734/generated slice-test` passed with 106
  ok and none failing: native shared contract 245, consumer boundary 313,
  regex validator I/O 4 and generated C++ 246. The consumer boundary's 313
  is the 312 before plus `trace-notes`; `unknown-signature` moved rather
  than adding a case.
- **Headers:** every touched DD, task and journal header parses as YAML.

## Gate

`NEW=6 FLIPS=0 RETIRED=0 mk -p 1 gate` passed at rowids 8624704-8639957
on binary `897d81d2`. Its rows record `55d74a8c`, the main commit the
uncommitted work sat on. The sweep took 443 s. Since then no file under
`sash/src` or `spec` has changed; the transpiler's `checked.rs`, the
consumer suite and these notes have.

- 15254 checks ran, 7852 native and 7402 C, exactly the plan sums.
- 15230 passed. The 24 C skips were the same ids as journal 731's.
- The 6 first-ever ids were native nb.26-nb.31, as predicted.
- No failures, flips, retirements or ghosts. The comparison controls, the
  static checks and the SB census in both directions passed.
- Historical liveness was 230, as at journal 731's gate.

## Not exercised

- The QEMU/AArch64 gate.
- `--emit-ir` on a binary's extracted source when that binary was built
  before this change. Nothing about extraction changed.
- A reversion stub for the C++ consumer's refusal. The `trace-notes` case
  asserts it, but I have not removed the refusal to see the case go red.

## Noticed

- **`slice-test` was already red.** Since journal 730 made an uncalled
  function SB5116, the consumer suite's `unknown-signature` source has not
  compiled, so `slice-test` failed generating it. No journal from 730 to
  733 records a `slice-test` run; journal 730 compared only example and
  generated-source compiles. This entry's consumer change needed the
  suite, so I repaired the case here, as above.
- **A procedural error of mine.** I re-ran `slice-test` after that repair
  in the same `BUILD`, and `directory-operands` exited 1 where 7 was
  expected: its `/bin/mkdir files` met the previous run's `.work`
  directory. sash-cpp/AGENTS.md already asks for unused `BUILD` and
  `CORPUS` paths for each acceptance cohort, and for a failed cohort to be
  kept, so the harness behaved as documented. The failed cohort is in the
  ignored `sash-cpp/build`; the passing run used `build/s734`.
- **A note is not `:`.** The hand-notes control prints each note as a bare
  `:`, which drops its words and is a statement where a note is
  transparent. Six programs then stopped compiling. A note had been the
  only reader of `v` (SB5050), the only caller of `relay_head` (SB5116,
  raised at its callee `head`), and in two programs the only call of `f`,
  deciding an int parameter (DD#141) in one and an int array slot (DD#100)
  in the other, so `f`'s int assignments from them became SB4030. In two
  more, `:` came between a status or latch and its reader: `$?` after a
  failed command (SB5012) and `$!` after `&` (SB5094). The control's other
  four failures are lost records, so the survival check fails on its own.
