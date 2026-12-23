title: "The IR leaves the binary"
date: 2026-12-23

# The IR leaves the binary

DG, 2026-12-23, in reply to the explanation of the note-free preparation bug
([journal 730](730-every-function-is-called.md), its last section):

> the size of the IR is dominating the size of the binary. exclude it. I can
> be recreated from the embedded source at need

Native binaries no longer embed the IR.
[DD#109](../decisions/DD109-artifacts-on-every-compile.md) now says so, and
its section *Why the IR left* holds the rationale. This entry records how
the change was made and checked. The work sits on main after `7ce33305`:
the implementation is `25487274`, and this entry and `status.md` follow it.

## Sizes

Binary sizes in bytes, built by the compiler at `7ce33305` and by the
changed one:

| Program | With IR | Without |
|---|---:|---:|
| `echo hi` | 29,992 | 25,552 |
| empty program | 23,008 | 21,056 |
| `docs/tour/tour.sb` | 176,952 | 62,160 |
| `docs/tour/sash-snippet.sb` | 76,448 | 37,520 |
| `docs/tour/check.sb` | 1,734,536 | 128,552 |

`check.sb`'s `.sash_ir` section was 1,606,008 bytes, 93% of its binary. It
now embeds 7,742 bytes of source, 148 of manifest and a 16-byte index.

Native compiles also got faster where the IR was large. Per compile, over
20 runs each: `check.sb` 249.5 ms before and 195.6 ms after, `tour.sb` 28.6
and 25.4 ms. `echo hi` measured 17.1 and 17.6 ms, which I read as noise.

## What changed

- `codegen::Embedded` holds only the source and the manifest.
  `embed_artifacts` writes `.sash_source` and `.sash_manifest`, plus a new
  index section, `.sash_artifacts`, naming them one per line
  (`source\nmanifest\n`).
- The index exists because the linker drops a zero-length section. An empty
  program has an empty source and manifest, so with the IR gone its binary
  had no `.sash_*` section left, and nothing identified it as a sash output.
  The nonempty IR used to do that. Now `empty_artifact` treats an absent
  section as empty when the index names it. A binary without an index,
  built before the change, is still identified by its `.sash_source`. An
  unreadable index is an error, never read as naming nothing.
- `--extract BINARY ir` is refused before the binary is read: "sash:
  --extract: binaries do not embed IR (DD#109); run `sash --emit-ir` on the
  extracted source". Other unknown sections get the unknown-section error,
  which now says "(expected source or manifest)". `--help` drops `ir`.
- `compile_native` runs the SSA taint gate and renders the manifest, and no
  longer renders the IR. `PreparedArtifacts`, `prepare_artifacts` and
  `native_artifacts` are gone; `--emit-ir` prints through
  `emit_ir_to_stdout`.
- The note-free preparation is gone: the `Notes` enum,
  `prepare_program_with`, the two gate wrappers that skipped SB5116 and
  SB5050, and `trace_notes::strip` and `has_notes`. `apply_notes` became
  `check_notes`. A `--trace` program is prepared once, notes included.
- `LOOP_BODIES`, the unit fixture journal 730 expected to need re-homing,
  called its function only from a note and was prepared with
  `Notes::Strip`. It now calls `unused` directly and is prepared normally;
  its test is renamed
  `prepared_loop_transfers_keep_body_boundaries_and_function_definitions`.
  No unit test was added or removed.
- Comments in `codegen`, `emit_ir/facts.rs`, `validate.rs` and
  `contrib/qemu-spec.py`, and the `ir` field dropped wherever unit tests
  build an `Embedded`: two tests in `entry.rs` and the shared ICE helpers in
  `dispatch.rs`, `tests.rs` and `values.rs`. The QEMU bridge keeps `ir` in
  its tuple of `--extract` section names, so the compiler refuses it with
  the recipe; without it, the bridge would take `ir` for a source path.

## The IR itself is unchanged

On 163 programs, `docs/tour/*.sb` and `sash-cpp/tests/generated/*.sb`, the
`--emit-ir` output of the `7ce33305` compiler and of the changed one is byte
for byte the same for 156. Both compilers refuse the other 7, with identical
stderr.

## Recreating the IR

`sash --extract BINARY > prog.sh`, then `sash --emit-ir prog.sh` with the
build's IR-relevant options, gives the bytes the binary would have carried;
`109.14` pins it. The IR does not record the input's file name. I measured
three limits, now listed in DD#109:

- The binary does not record its options. `--no-taint` flips the IR's two
  taint facts to `bypassed`, and `--sysroot` changes the paths commands
  resolve to. `--heap-size` leaves the IR unchanged.
- Command resolution (DD#23) reads the compiling machine's filesystem.
- A `--trace` binary's source keeps its notes, which `--emit-ir` refuses
  (SB5110).

A binary built before the change still carries `.sash_ir`, and
`objcopy --dump-section .sash_ir=FILE BINARY` recovers it byte for byte.
Probed on binaries the `7ce33305` compiler built, the changed compiler
extracts the source and the manifest of a program with a source, including
an empty manifest, and refuses `ir`. An empty program's old binary carries
only `.sash_ir`, so extracting its source or manifest now errors with "no
.sash_source section found" (or `.sash_manifest`). That is the dropped
identification under *Decisions made without asking*.

## The trace bug, fixed as a side effect

The note-free preparation existed only to build a `--trace` binary's
embedded IR without its notes (DD#138's interim rule 8). It refused valid
traced programs whose checks depended on a note
([bug](../tasks/bug-note-free-preparation-rejects-valid-trace-programs.md)).
With no embedded IR, nothing needs it.

The task's three programs: under `--trace` the `7ce33305` compiler refuses
them with SB4030, SB4030 and SB5114. The changed one compiles and runs
them, printing `hi`, `hi` and `foo` and tracing `NB 3`, `NB 4` and
`NB input`. `nb.23`-`nb.25` pin them. A function that only a note calls
still compiles and runs under `--trace`; both compilers' binaries record
`NB f gives 4`. Without `--trace`, the note is SB5110 as before.

The silent form, where the note-free preparation passed and the embedded IR
recorded different types from the binary's, is moot: no binary carries an
IR, and `--emit-ir` refuses a traced program's notes.

None of journal 730's options (a)-(c) was taken. As I read DG's directive,
it settles that FLAG, so I closed the bug task as pushed. DG may reopen it.

## Specs

`spec/cli.sh`, `plan` 123 to 124:

- Retired `jir.9`, which parsed a binary's embedded IR as current-version
  JSON, and `109.2`, which compared it with `--emit-ir` byte for byte.
- Rewrote `jir.10`: the empty program's manifest extracts as empty, and
  `--emit-ir -c ''` parses as the empty program. `109.10` drops its `ir`
  clause; `109.11` and `109.12` loop over `source` and `manifest`.
- Replaced `corrupt_artifact` with `artifact_tool`, which lists a binary's
  `.sash_*` sections, prints one, or writes a copy with one unreadable or
  not UTF-8.
- New: `109.13`, the section layout, including the empty program's lone
  index; `109.14`, the `ir` refusal, and the recipe recreating the IR byte
  for byte; `109.15`, an unreadable index is an error for both artifacts.

`spec/trace.sh`, `plan` 22 to 24:

- `nb.20` narrowed to the embedded source.
- Retired `nb.22`. It extracted a traced binary's IR and checked, with
  `ir-json.py undecided`, that a function only a note calls had nothing
  decided.
- New: `nb.23` (a DD#141 parameter typed only by a note's call), `nb.24`
  (a DD#100 slot) and `nb.25` (an acquisition disposed of only by a note's
  forced read), each checking output and trace record.

Also: `collparam.sh`'s `jir.11` lost its embedded-IR comparison, and
`ir-json.py` lost its `embedded` and `undecided` checks.

Two bugs in my own specs, both found by standalone runs:

- `common.sh:38` declares `index`, `fail` and `skip` with `declare -gi`. I
  assigned the index section's text to `index`, which bash evaluated
  arithmetically: `source` aborted the file with "source: unbound
  variable". Renamed to `named`.
- The specs run under `set -x`. A shell function called with `2>art.err`
  sends its body's trace lines into `art.err`, so `! -s art.err` failed
  after `artifact_tool`. I dropped that clause; the return codes cover a
  failure. (`109.14` keeps its `! -s art.err`: only the compiler writes to
  that file there.)

## Negative control and reversion stub

- On the `7ce33305` compiler, standalone, `cli.sh` fails exactly
  `109.13`-`109.15` and `trace.sh` exactly `nb.23`-`nb.25`. Everything
  else passes.
- Stubbing `empty_artifact`'s index read to `index.data().unwrap_or(&[])`,
  so that an unreadable index names nothing, turned only `109.15` red. I
  restored it and `cli.sh` passed 124 of 124 again.

## The cost: emitter coverage

DD#109 made every compile embed the IR partly so that every spec compile
rendered it: a variant that failed to render failed every build. That
exercise is gone. `--emit-ir` appears 40 times across nine spec files, and
sash-trace's campaign renders each harvested program, but neither `mk test`
nor `mk gate` runs that campaign.
[q-emit-ir-coverage-without-embedding](../tasks/q-emit-ir-coverage-without-embedding.md)
sets out five options for DG, with measured costs. I lean toward the spec
harness exporting each program it compiles, at 2.2 ms per `echo hi` and
7.2 ms per `tour.sb`, pending a measured sweep cost.

## DDs, docs and tasks

- DD#109: retitled "Every native compile embeds its source and manifest",
  rules 1-4 rewritten, the section *Why the IR left (2026-12-23)* and its
  Specs paragraph.
- DD#104 rule 7 and body. DD#138: rule 8 narrowed to exported IR, the
  SB5111 rationale, the second-preparation paragraph struck, and Limits.
  DD#86, DD#100, DD#141 and DD#140.16 strike their sentences about the
  embedded IR or the note-free preparation.
- `docs/IR.md`, `docs/sash.1` and `docs/GUIDE.md`. AGENTS.md named
  `embed_sash_source`, which was already stale: the function at `7ce33305`
  is `embed_artifacts`.
- `notes/tasks/cpp-current-main-inventory.json`: its embedding claim and
  the `trace-notes` entry. `sash-cpp/tests/check-inventory.py` passes.
- Tasks: the bug closed as pushed;
  [trace-nb-wire-representation](../tasks/trace-nb-wire-representation.md)
  annotated, with a FLAG; `ir-trace-augmentor` annotated; and two new ones,
  the coverage question above and
  [narrow-emit-ir-undecided-nulls](../tasks/narrow-emit-ir-undecided-nulls.md),
  a P4 cleanup. As I read DD#86, DD#100 and DD#141, the IR's undecided-type
  nulls lost their last known carrier with the note-free preparation; the
  task waits on proof of that before narrowing the schema.

## Decisions made without asking

These are mine, for DG's veto:

- The `.sash_artifacts` index and its format.
- Dropping identification by `.sash_ir`, so an empty program's binary built
  before the change no longer identifies as a sash output.
- A dedicated refusal for `ir` that names the recipe, rather than the
  unknown-section error.
- Keeping SB5111 (a note is a standalone statement). Its stated reason, an
  exact strip, left with the embedded IR. I keep it because it keeps
  DD#138 clause 5's status transparency simple, and a whole statement is
  the natural unit for a future wire form.
- Closing the bug task as pushed, on my reading that the directive settled
  its FLAG.
- Retiring `jir.9`, `109.2` and `nb.22` rather than rewriting them to
  assert absence; `109.13` asserts the layout.
- The `LOOP_BODIES` change, the inventory JSON edits, the AGENTS.md name,
  DD#109's retitle and the docs/IR.md sentence on old documents.

## FLAG for DG

- **Emitter coverage.** How to restore the every-compile exercise, or
  whether to accept the loss
  ([question](../tasks/q-emit-ir-coverage-without-embedding.md)).
- **The wire form.** Is NB on the wire still wanted? Much of its motivation
  went with the embedded IR
  ([task](../tasks/trace-nb-wire-representation.md)).
- The bug task's closure and SB5111, above.
- Unchanged and still awaiting DG: journal 728's open items, journal 729's
  three contract decisions, the stale root AGENTS.md on `notes-exp/` and
  `sash-cpp/`, and whether to delete the `dd141-named-parameters` branch.

## Evidence

- **Unit tests:** `mk -p 1 test` passed before the gate, and the gate's
  own run passed 321 compiler, 29 converter and 34 expand tests, the same
  counts as journal 730's.
- **Static checks:** `cargo fmt --check` and clippy `-D warnings` with
  tests, on the final code.
- **Standalone spec runs**, with `PATH` prepended: `cli.sh` 124 of 124 in
  native and C, `collparam.sh` 197 of 197 in both, `trace.sh` 24 of 24
  natively (it exits in C mode by design).
- **Headers:** every touched DD and task header parses as YAML.

## Gate

`NEW=9 RETIRED=5 FLIPS=0 mk -p 1 gate` passed at rowids 8609456-8624703
on binary `281ae20e`. Its rows record `7ce33305`, the main commit the
uncommitted work sat on. The sweep took 446 s. Since then only these notes
and `status.md` have changed.

- 15248 checks ran, 7846 native and 7402 C, exactly the plan sums.
- 15224 passed. The 24 C skips were the same ids as journal 730's gate 2.
- The 9 first-ever ids were 109.13-109.15 in both modes and native
  nb.23-nb.25, as predicted.
- The 5 retirements were jir.9 and 109.2 in both modes and native nb.22,
  as predicted; the sweep's purge reported exactly 5.
- No failures, flips or ghosts. The comparison controls, the static checks
  and the SB census in both directions passed.
- Historical liveness was 230, as at journal 730's gates. Its `mk test`
  passed 321, 29 and 34.

## Not exercised

- The QEMU/AArch64 gate.
- How much emitter coverage was lost: `mk cov` was not run, before or after.
- The sash-trace campaign.
- No spec pins extraction from a binary built before the change; the probe
  above covers it by hand.
- One reversion stub, for `109.15`. `109.13`, `109.14` and `nb.23`-`nb.25`
  rest on the negative control.

## Noticed

- `status.md` still named the IR "JSON11" and "IR11", but the emitter,
  `sash-trace` and the `sash-cpp` consumer have all been at version 12
  since journal 729. I corrected both tokens while editing those
  paragraphs.
- AGENTS.md's *Current state* says the C++ transpiler is not in main's
  tree, but `sash-cpp/` is tracked on main. This is part of the staleness
  journal 729 noted; I left it alone.

  > **Correction (journal 733, 2026-12-23).** This, and the FLAG above's
  > "stale root AGENTS.md", are wrong. Main's AGENTS.md has said `sash-cpp/`
  > is in-tree since `f44aefcd` (2026-12-17). The stale text was the
  > session's own copy of the instructions, loaded from an older checkout.
- `/tmp` holds 114 empty `sash.*` directories and two trace logs,
  `sash-trace.nbparam.1067410.55c389` and `sash-trace.tr.1895277.c714f5`.
  I have not removed them.

## Addendum: DG's answers, same day

**Emitter coverage.** DG: "I expect when the transpiler is further along,
it will become the means by which the IR is tested, by virtue of adding
another binary for each spec." I read that as no interim measure, closed
[the question](../tasks/q-emit-ir-coverage-without-embedding.md) as decided
and filed [cpp-spec-mode](../tasks/cpp-spec-mode.md) for the work. Measured
for it: `echo hi` takes 1.1 s to compile as C++, against 18 ms native, and
the transpiler refused `docs/tour/tour.sb` (`getpid`).

**NB.** DG asked whether a hand-written NB line is lost without the IR when
its program goes through augment or the transpiler. I probed
`x=3; NB x is $x; echo "$x"`:

- `--emit-ir` refuses it (SB5110), and refuses `--trace` alongside, so
  neither consumer can be reached: the line is refused, not dropped.
- `--trace` builds it, the run records `NB x is 3`, and `--extract` returns
  the source with the line intact, which `--emit-ir` refuses again.
- The embedded IR never carried notes, because it came from the note-free
  preparation, so removing it changed nothing here.

Only the wire form would carry the line, so the answer went to that task's
open FLAG.

**Docs.** The probe showed that `docs/sash.1` and `docs/IR.md` overstated
the recipe. "Given the original options" fails whenever the build used
`--trace`, `--target`, `--runtime-lib` or `--linker`, which `--emit-ir`
refuses, and neither page said that NB notes block it. Both now name
`--no-taint` and `--sysroot`, the build options that change the IR, and the
NB limit; GUIDE.md's sentence matches. DD#109 already had it right.

**The `/tmp` residue is a known leak.** Every name ends in the native
runtime's 32-hex mkdtemp suffix, so compiled programs made them, not the
compiler, and today's gate made none. The 114 are three clusters of 38, each
about 30 seconds long, at 12:58 and 23:40 on 2026-12-20 and 02:51 on
2026-12-22 (UTC). The last matches the trace corpus's execute work
directories. Journal 717 measured exactly this, 38 per sash-trace execute
run, and filed
[sash-trace-execute-leaves-mkdtemp-dirs](../tasks/sash-trace-execute-leaves-mkdtemp-dirs.md),
which is still open. I added today's counts there, with a probe showing that
its private-/tmp option works here without root. The two trace logs are
DD#138 fallback files from programs named nbparam and tr, dated during the
DD141 and journal 730 work. They are probably from my probes, but nothing
confirms it, so I left them.
