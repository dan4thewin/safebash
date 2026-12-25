title: "Least surprise"
date: 2026-12-25

# Least surprise

DG, 2026-12-25, answering journal 736's four questions:

> use least surprise for args; needs consistency/coherency, no silent ignoring. yes, delete the old branch, no bundle needed.  does bundling the ref from the clone have value?

This entry applies that ruling to every argument `sash` takes, and to what
the helper tools ignored, replaced or panicked on. `sash`'s command line is
now one table-driven grammar. Along the way it fixes seven `sash` bugs:
four panics, a script overwritten by its own binary, a default name that
could not link, and output lost with status 0. It also delivers DD133's
stdout contract for `sash`, which completes that decision. The dd56 branch
is deleted, and the clone question is answered below.

## Journal 736's questions

- **`-o` and `--heap-size=` where they did nothing.** Least surprise is to
  do what was asked. The text modes and `--extract` now write their output
  to the `-o` file (cli.90, cli.91). `--heap-size=` sizes the heap of a
  native or C program: `--emit-c` keeps it, writing it into the C, and
  `--emit-ir` and `--manifest`, which produce neither, refuse it (cli.100).
- **An unknown single-dash token** is now an unrecognized option, like an
  unknown double-dash one (cli.97). A script whose name starts with a dash
  is reachable as `./-v`, or after `--` (cli.96).
- **The dd56 branch** is deleted, without a bundle.
- **The clone.** DG asked whether bundling its backup ref has value. The
  answer is under Deletions and the clone; deleting the clone itself still
  waits on DG.

## What changed

### One grammar

`sash/src/cli.rs` (new, 555 lines) holds the whole command line. It has one
option table, giving each option's operand kind and the modes it affects,
plus two exclusive groups and the help rule. `lib.rs` no longer checks flags
itself: `check_flags`, `parse_cli_args`, the `reject_*` helpers and their
kin are gone, and `cli_main` receives a parsed request. `main.rs` passes
`args_os`, so a non-UTF-8 argument reaches a check instead of a panic. The
rules, each with its spec:

- **Help wins.** `-h` or `--help` anywhere prints the usage to stdout with
  status 0, whatever else is on the line, a non-UTF-8 argument included.
  An option's operand is taken verbatim, so `-o --help` names a file
  (cli.111).
- **Every argument is UTF-8**, or it is refused by name: `sash: argument
  "\xFF.sh" is not valid UTF-8` (cli.110).
- **Options and operands come in any order** (cli.102). `-` is standard
  input (cli.95) and `--` ends the options (cli.96). Any other token
  starting with `-` is an option, and an unknown one is "unrecognized
  option", with a hint for a near miss such as `-oout` or `--sysroot`
  (cli.97).
- **Each option at most once.** Modes and value options already were;
  now switches are too (cli.98).
- **An option only where it has an effect.** Each option names the modes it
  applies to and is refused elsewhere. The message says why: "X is
  native-only and cannot be used with MODE", "X requires MODE" or "X cannot
  be used with MODE". New refusals: `--heap-size=` with `--emit-ir` or
  `--manifest` (cli.100).
- **Exclusive groups.** The four modes, as journal 736 made them, and now
  `--no-taint` with `--no-taint-cst`, naming the second (cli.99).
- **Nonempty values and operands** (cli.101). An empty input name is "the
  input file name is empty".
- **One order of checks.** Help first, then the tokens: converter-only
  flags, unknown options, repeats and missing operands. Modes come next,
  then values. So a value is never checked in a mode that refuses it
  (cli.100's `--emit-ir --heap-size=abc`).
- **The usage follows grammar errors only**: an unknown option, a missing
  operand or a missing input. A one-line reason now precedes it: "sash: no
  input script" (cli.113) or "sash: '--extract' needs an operand" (cli.12).

### Outputs

- **Text `-o`.** `--emit-ir`, `--emit-c`, `--manifest` and `--extract`
  write their text to the `-o` file, and stdout carries only a completion
  line, `sash: FROM -> PATH (WHAT)` (cli.90, cli.91). `-o -` is stdout. A
  native binary cannot go to stdout, so there `-o -` is refused (cli.92).
- **Replacing an output.** A text `-o` replaces its file as a native one
  does (DD129). A regular file or symlink is removed and the file created
  anew, so a symlink's target is untouched; a directory, FIFO or device is
  refused (cli.93). A failed write removes the partial file (cli.94).
- **An output may not be an input** (cli.103). Files are compared by device
  and inode, so a symlink or hard link counts. The inputs are the script,
  standard input's file, `--extract`'s binary and a sysroot image, plus,
  for a native build, the runtime archive and the linker.
- **Default names.** `-c` and `-` build `a.out`. A script named by the
  suffix alone, such as `.sh` or `d/.sh`, builds `.sh.out` (cli.112).
- **Standard input's name.** Compile diagnostics call it `-`, as in
  `-:1:3: error [SB5018]` (cli.95). I/O errors call it "standard input"
  (cli.108).

### Bugs fixed

Each was measured on the pre-change binary `e775db43`, journal 736's:

1. `sash p.sh -o p.sh` replaced the script with its own binary, status 0.
   `--runtime-lib=rt.a -o rt.a` deleted the archive: status 1, after an ld
   warning and "linker output rt.a has no entry point" (cli.103).
2. A failed write to stdout panicked with status 101, in every mode
   (cli.104, cli.106).
3. A non-UTF-8 argument panicked with status 101, in `std::env::args`
   (cli.110).
4. An unwritable stderr turned a refusal into a panic with status 101,
   from `eprintln!` (cli.107).
5. `--heap-size=5é` and `--heap-size=é` panicked with status 101. The last
   byte was cut off as a suffix before the suffix was checked, splitting
   the character (cli.114).
6. A script named `.sh` or `d/.sh` derived an empty or directory output
   name, and the link failed (cli.112).
7. A read-only stdout (`1</dev/null`) lost the output with status 0,
   because std's `stdout()` treats EBADF as success (cli.108).

What the CLI ignored or misread before:

- text `-o`: no file, status 0 (cli.90);
- `--extract` into a closed pipe: status 0, as though delivered (cli.106);
- `-o -` on a native build: a 25552-byte binary named `-` (cli.92);
- `-`: opened as a file named `-` (cli.95);
- `--`: "unrecognized option" (cli.96);
- a repeated switch: accepted (cli.98);
- `--heap-size=` with `--emit-ir` or `--manifest`: accepted (cli.100);
- `sash -v p.sh`: "unexpected operand 'p.sh'", having taken `-v` as the
  script. An unknown single-dash token is now an unrecognized option
  (cli.97's `-oout` row).

### DD133 for sash

- **One writer.** `write_stdout` carries the usage, every text output, each
  extracted section and both completion lines: the native binary's and a
  text `-o` file's.
- **The rule.** EPIPE exits 1 quietly; any other error prints "sash:
  standard output: …" and exits 1 (cli.104-cli.106). A failed completion
  line keeps the artifact (cli.105).
- **Around std.** Stdout is written through a duplicate of descriptor 1
  (`std_stream`), since `stdout()` hides EBADF (cli.108). Reports to stderr
  go through a `report!` macro that drops a failed write rather than
  panicking (cli.107). A closed stdout stays a discard (cli.109, green
  before and after: a preservation pin).

[DD133](../decisions/DD133-cli-stdout-failures.md) is now `implemented`;
its new Implementation section records these mechanisms for all its tools.
[The shared owner](../tasks/bug-stdout-write-failure-panics.md) is closed
as pushed.

### The helpers

- **sash-convert** refuses a repeated `-o`, a second input (it used the
  second), an output naming its input (it overwrote the input), and a
  non-UTF-8 argument (it panicked). It gained `-`, `-o -` and `--`, and
  reads stdin through a duplicate.
- **sash-expand** reports a write-only stdin as "Bad file descriptor" with
  status 1; it read one as empty input with status 0.
- **sash-trace-augment** refuses an unknown option with its usage status 2;
  it read one as a file name. It gained `--`, and writes stdout through a
  duplicate.
- **sash-getopt** restores util-linux's exit-time `close_stdout`, so a
  failed write exits 3, as upstream's does.
- **Dead checks.** The `fcntl` checks in sash-convert and sash-expand for a
  closed stdout are removed: they could never fire (next section).

### The QEMU bridge

`contrib/qemu-spec.py` mirrors `sash`'s operand rules to map each bridged
compiler request's paths, and leaves the other refusals to the guest's
compiler. The new grammar left that copy stale. It now:

- **Names a native binary by `sash`'s rule** (`default_output`). Before,
  `.sh`, `..sh` and `.bash` raised `ValueError`, and `...sh` predicted
  `..`, the directory above.
- **Takes an operand before `--extract` as the section**, as `sash` does
  (cli.102). Before, it checked `source` as a script, which failed.
- **Refuses `-`, `--extract -` and `--` by name**: "standard input ('-') is
  not transported through the bridge". The client always creates the job's
  stdin file, but fills it only for a converter request with no input file
  and no dash argument except `-o` and `--annotate`. Bridged, `sash -` would
  compile an empty program. Before, `-` and `--` were refused as unknown
  options, but `--extract -` was checked as a file named `-`. With such a
  file present, the request went through, and the new `sash` would read the
  empty stdin instead of the file.
- **Drops `--no-taint-ssa`** from its allowed flags. It was never a `sash`
  flag: `git log -S` finds it only in `83a8c60d`, the bridge's own commit.

`contrib/qemu-spec-check.py`'s host controls gain `sash_operand_arguments`,
which pins the first three; they run in `mk spec-gate-test`, part of
`mk test`. `docs/QEMU.md` says which requests carry standard input.

### std before main

Measured with rustc 1.98.1: before `main`, std polls descriptors 0-2 and
opens `/dev/null` read-write in place of a closed one. A closed stdout is
therefore already DD133's discard, and a closed stdin reads as empty input.
`stdout()` treats EBADF as success, and `stdin()` as end of input. Rust
ignores SIGPIPE, so a closed pipe arrives as an EPIPE write error. AGENTS.md
now says so, and DD133's Implementation section records it.

### Records

- [DD133](../decisions/DD133-cli-stdout-failures.md): `implemented`, with an
  Implementation section; its partial-delivery sentence is struck.
- [DD109](../decisions/DD109-artifacts-on-every-compile.md) rule 4: a
  terminal mode writes to stdout or the `-o` file, and builds no binary.
- [DD82](../decisions/DD82-taint-bypass-switches.md) rule 4: its two
  switches cannot be combined.
- New tasks: [bug-closed-stdin-reads-as-empty](../tasks/bug-closed-stdin-reads-as-empty.md),
  a bug with a FLAG for DG, and
  [q-helper-cli-harmony](../tasks/q-helper-cli-harmony.md), a question.
- The man pages: `sash.1` gives the grammar, the outputs and a BUGS entry
  for a closed stdin; `sash-convert.1`, `sash-expand.1`, `sash-getopt.1` and
  the sash-trace README give their tools' changes. `docs/QEMU.md` gives the
  bridge's stdin rule.
- AGENTS.md: a `cli.rs` paragraph, which names the bridge's copy of its
  operand rules, a paragraph on std's stream handling, the key-files line,
  and a spec gotcha about captures that collect the harness's xtrace.
- Corrections: journal 706 (its descriptor check could not fire) and
  journal 736 (the clone's backup ref; see below).

## Specs

`cli.sh`'s plan goes from 133 to 158. Its 25 new ids, cli.90-cli.114, run
in both modes: 50 first-ever rows. Four specs are rewritten in place:

- **cli.12.** `--extract` without an operand now says "sash: '--extract'
  needs an operand" before the usage.
- **cli.53.** Its extraction leg, where `-o --target=aarch64` follows the
  section, now writes that file and prints a completion line. Journal 736
  had refused it.
- **cli.85.** `-o` leaves its loop of options refused after the section,
  since `--extract` now honours it, and `--no-taint-cst` joins.
- **cli.86.** It matches the first line only, since the usage now follows.

cli.85, cli.86 and cli.109 are green on the pre-change binary.

One spec outside `cli.sh` changes, as the first gate found (below).
**regexresult.25** (`regex.sh`) pins DD132's rule that SB5106 holds under
the taint switches, and it passed `--no-taint --no-taint-cst`, which the
grammar now refuses. It now passes `--no-taint` alone. That is the stronger
switch, and it would catch SB5106 moving into either taint layer. On the
pre-change binary, the pair, `--no-taint` and `--no-taint-cst` each give a
byte-identical SB5106 diagnostic in both modes, and the new binary gives
the same with `--no-taint`.

## Choices made without DG

Each is reversible and listed for his veto.

- **Help precedes everything**, a non-UTF-8 argument included, since help
  is the request most likely to come with a mistyped line.
- **Text `-o` is honoured**, `--extract`'s included, reversing journal
  736's refusal there.
- **`-o -` means stdout** for text, and is refused for a native binary.
- **A text `-o` follows DD129's replace rule**: remove a regular file or
  symlink and create anew; refuse anything else.
- **The same-file refusal is broad.** It compares device and inode, so a
  hard link counts, as `cp` does and gcc does not. It covers the runtime
  archive, the linker and a sysroot image as well as the script.
- **`--no-taint` and `--no-taint-cst` are exclusive.** `--no-taint-cst`
  keeps the SSA backstop that `--no-taint` disables (DD#82 rules 1 and 2),
  so together one would be ignored. DD#82 gains this as rule 4.
- **A repeated switch is refused**, reversing journal 736, which accepted
  one because a repeat changes nothing. One at-most-once rule for every
  option is the more coherent reading.
- **The usage follows grammar errors only**, not refusals of a valid
  spelling, so a refusal's one line is not buried.
- **cli.12's new message**, a reason before the usage.
- **Modes are checked before values.**
- **Standard input is `-` in diagnostics** and "standard input" in I/O
  errors.
- **Non-UTF-8 handling differs by tool.** `sash` and `sash-convert` refuse
  such an argument, since their messages and output are UTF-8;
  `sash-expand` and `sash-trace-augment` use it as a path.
- **`.sh` builds `.sh.out`.**
- **"no input script"** as the reason when only options are given.
- **An unknown single-dash token is an unrecognized option.** A script
  named like one is reachable as `./-v` or after `--`.
- **A new module, `cli.rs`**, rather than more checks in `lib.rs`.
- **The dead `fcntl` checks are removed.**
- **sash-trace keeps usage status 2** and gains `--`.
- **sash-getopt exits 3** on a failed write, as util-linux's does, since
  1 already means a parse error there.
- **sash-trace and sash-getopt follow DD133**, beyond its stated scope of
  three tools.
- **The bridge mirrors the new grammar** rather than leaving it stale, and
  refuses `-` and `--` by name rather than transporting them. Transporting
  them would mean changing the client's stdin rule, for spellings no
  bridged spec uses.
- **Helper harmony is a question.** The helpers' remaining differences from
  `sash` (help stream, `-h`, repeats, message shapes, statuses) are in
  [q-helper-cli-harmony](../tasks/q-helper-cli-harmony.md), not acted on:
  three of them follow rules on this list, and propagating them before DG
  rules would multiply the cost of a veto.

## Deletions and the clone

**The dd56 branch.** At DG's direction, `agent/dd56-signum-keyword`
(`4d8d3ecb`) is deleted locally and on origin, without a bundle. Origin now
holds only `main`. The clone below still has a stale remote-tracking ref to
it, since a clone does not learn of a deletion until it fetches with
`--prune`; I left the clone untouched.

**The clone's backup ref.** DG asked whether bundling
`backup/cpp-runtime-before-hand-parser-20261101` from
`/mnt/dg/src/safebash-exp-c` has value. As I see it, little:

- The ref holds twelve commits on `899179d3`, which main has. Journal
  724.009 rebased all twelve onto `2fc6a22c`, identical under range-diff,
  and the rebased tip `3ab0a613` is an ancestor of main. The work is in
  main.
- What main lacks is the original identities. The tip `f8c715ab` is absent
  from main's repository, and the other eleven are present only as
  unreachable objects, which `git gc` will eventually prune.
- Those identities matter in one place: journal 724.009 cites `f8c715ab`
  and says the prior tip "remains in the local backup branch". Deleting the
  clone without a bundle leaves that citation dangling; I would then add a
  correction to 724.009 pointing at `3ab0a613`.
- A thin bundle of the ref, requiring `899179d3`, is 143430 bytes and
  verifies. I made one to measure it and deleted it.

**The rest of the clone.** Every other ref in it is reachable from main,
apart from the stale dd56 one. It has no uncommitted changes, no stash and
one worktree. Its 2.0G is ignored build output: `sash-cpp/build` 1.6G,
`target` 324M, its index 42M and `sash-rt/target` 28M; `.git` is 21M.
`sash-cpp/build/error-demo` (631 entries) dates from 2026-10-28, the date of
journal 724.003, which leaves its raw evidence in "the build directory's
`error-demo/`". I take it that this is that evidence. Whether to delete the
clone remains DG's call.

## Evidence

- **Before the change.** The pre-change binary `e775db43` behaved as listed
  under Bugs fixed.
- **Negative control.** `cli.sh` against `e775db43` turned exactly 26
  checks red in each mode: cli.12, cli.53, cli.90-cli.108 and
  cli.110-cli.114. cli.85, cli.86 and cli.109 stayed green, as predicted.
- **After.** Run standalone with the new binary, `cli.sh` passed 158 of
  158 in each mode.
- **Reversions.** Five stubs of the DD133 handling in `lib.rs`, each
  rebuilt and run against `cli.sh` in native mode, turned red exactly the
  predicted specs:
  - EPIPE reported like any other error: cli.105, cli.106;
  - EPIPE exiting 0: cli.105, cli.106;
  - a failed completion line removing the binary: cli.105;
  - other write errors exiting 0: cli.104, cli.105, cli.108;
  - `report!` as `eprintln!`, which panics: cli.107.
- **Helpers, against their pre-change code.**
  - sash-convert's new test, `operands_and_options_are_refused_rather_than_dropped`,
    fails at its first case, a second input, which exited 0.
  - sash-expand's `input_errors_and_nesting_limit` fails at its new
    write-only stdin case, which exited 0.
  - sash-trace's new `stream_controls`: the old augmentor failed 11 of its
    16 cases.
  - `contrib/test-getopt.sh`: the old sash-getopt failed checks 6, 7, 8
    and 10 of 10.

  All four pass with the new code.
- **The bridge, case by case.** Fourteen requests through the new
  `qemu-spec.py` and the pre-change copy: seven default names, both
  section orders and the five refusals. The pre-change copy was red on 10,
  as listed under The QEMU bridge; `p.sh`, `p.bash`, `p` and
  `--extract image ir` were green on both. The new `sash` names `..sh`,
  `...sh` and `.bash` as the bridge now predicts.

## Gate

The first gate, `NEW=50 FLIPS=0 RETIRED=0 mk -p 1 gate`, failed at rowids
8670490-8685813. regexresult.25 had gone from passing to failing in both
modes: it passed the two taint switches together, which the grammar now
refuses (see Specs). Before the gate I had looked only for specs that
append to `SASH_CFLAGS`, and missed this literal pair; the flips check
caught it. The rest of that sweep was as predicted: 15324 checks, the 50
first-ever ids cli.90-cli.114 in both modes, and no retirements or ghosts.

The second gate, `NEW=0 FLIPS=2 RETIRED=0 mk -p 1 gate`, passed at rowids
8685814-8701137 on binary `c388e39f`. Both sweeps ran that binary: the only
compiler change between them, a comment in `cli.rs`, left it
byte-identical. Its rows record `57764ac9`, the main commit the uncommitted
work sat on. The sweep took 445 s. No file under `sash/src` or `spec` has
changed since; only these notes have.

- 15324 checks ran, 7888 native and 7436 C, exactly the plan sums.
- 15300 passed. The 24 skips were all C, the same ids as journal 736's.
- Its only flips were regexresult.25's two recoveries, as predicted. No id
  was first-ever, since the first sweep had recorded them.
- No failures, retirements or ghosts. The comparison controls, the static
  checks and the SB census in both directions passed.
- The unit suites passed 320, 30 and 34; the converter's new test is the
  30th.
- Historical liveness was 230, as at journal 736's gate.

## Not exercised

- **The QEMU/AArch64 gate.** There `cli.sh` runs with the compiler, never
  through the bridge, and the bridge's changes are checked by host controls
  only. No other spec file passes `-`, `--`, a section before `--extract`
  or a text mode's `-o` through it.
- **A closed stdin**, which is a finding rather than a fix (next section).

## Noticed

- **A closed stdin reads as empty input** in every Rust tool, through std's
  startup reopen. For `sash` the path is new with `-`. `sash - 0<&-` builds
  a binary from an empty program with status 0.
  [bug-closed-stdin-reads-as-empty](../tasks/bug-closed-stdin-reads-as-empty.md)
  has the measurements and three approaches.
- **Journal 724.009's `f8c715ab`** resolves only in the clone.

## Questions for DG

1. **A closed stdin** (FLAG in the task). The options: an `.init_array`
   hook in each Rust tool that notes whether descriptor 0 was open before
   std ran (my recommendation); `#![no_main]`, which also loses std's
   SIGPIPE disposition; or accepting it as the input dual of DD133's
   discard.
2. **Helper harmony**: which of `sash`'s rules each helper adopts. My
   recommendation is in the task.
3. **The clone**: delete it, with or without the 140 KB bundle?
