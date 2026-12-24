title: "Data, not notes"
date: 2026-12-24

# Data, not notes

DG, 2026-12-24, after I explained `--trace`'s checks, why `--manifest`
refused notes, and why readelf complained about the embedded sections:

> yes, --mainfest to admit notes, readelf fix (a), backlog for provenance, decisions TBD

This entry makes three changes. `--manifest` admits a program with notes,
the embedded sections become ordinary unallocated data, and build provenance
becomes a backlog question.

## What changed

- **`--manifest` admits notes.** `note_admission` gives `--manifest` the
  export admission `--emit-ir` has had since journal 734. A program with a
  note is checked as `--trace` checks it, so it may not name fd 99 (SB5112).
  A note-free program is checked as an ordinary one. The printed manifest
  is the one a `--trace` build of the program embeds. Journal 734 said that
  under export "an inline note is SB5111"; in fact SB5111 applies in every
  mode, and DD#138 now says so.
- **Admission follows the output that runs.** The CLI accepts several
  terminal modes and runs one: `--emit-ir`, else `--emit-c`, else
  `--manifest`. A new `alt_output` helper in `lib.rs` makes that choice once,
  for both `maybe_emit_alt_output` and `note_admission`. Without it,
  `--emit-c --manifest` would admit a note and then reach the C backend's
  ICE (see Evidence).
- **The sections are data.** `embed_artifacts` now adds `.sash_source`,
  `.sash_manifest` and `.sash_artifacts` as `object::SectionKind::Other`,
  which `object` 0.38.1 writes as `SHT_PROGBITS` with no flags. They had
  been `SHT_NOTE` without note headers. Readers find the sections by name,
  so binaries built before this change still extract.
- **Records.** DD#109 states the section type in rule 1 and gains a
  "Section type" section. DD#138's rules 6 and 8, DG's decisions, AI choices
  and mechanism are reconciled, with superseded claims struck in place. The
  man page, GUIDE and both spec files' comments follow. The closed
  [trace-nb-wire-representation](../tasks/trace-nb-wire-representation.md)
  task's "Landed" note gets both corrections, struck in place: `--manifest`
  admits notes, and SB5111 applies in every mode.
- **Two tasks.** [build-provenance-section](../tasks/build-provenance-section.md)
  records DG's provenance suggestion, the measured state and nine open
  decisions. [q-combined-terminal-modes](../tasks/q-combined-terminal-modes.md)
  asks whether combined terminal modes should be refused (see Noticed).

## Specs

- `nb.27` kept its id while its assertion inverted, as `nb.2` did in
  journal 734. `--manifest` on a program with a note now gives status 0, no
  diagnostics, and exactly the manifest its `--trace` build embeds.
- New `nb.32`: `--manifest` refuses fd 99 in a program with a note (SB5112,
  not SB5110) and accepts it in a note-free one.
- New `nb.33`: `--emit-c --manifest` and `--manifest --emit-c` both refuse a
  note with SB5110, the diagnostic and not the ICE.
- New `109.16`, in both modes: each artifact section of a fixture is
  `SHT_PROGBITS` (1) with no flags, as is the empty program's lone index.
  `artifact_tool` gained a `kinds` mode that reads `sh_type` and `sh_flags`
  from the section headers.

`trace.sh` is native-only, plan 30 to 32; `cli.sh` runs in both modes, plan
124 to 125. Predicted: four first-ever ids (native `nb.32`, `nb.33`,
`109.16` and C `109.16`) and 15258 checks, 7855 native and 7403 C. The
database had no earlier row for any of the four.

## Choices made without DG

Each is reversible and listed for his veto. DD#138's "AI choices" records
the first.

- **One precedence helper** for output and admission. Refusing the
  combination instead is the open
  [question](../tasks/q-combined-terminal-modes.md).
- **`nb.33` is its own id**, not an extension of `nb.26` (`--emit-c` alone).
- **`nb.27` was rewritten in place**, per journal 734's precedent.
- **The man page names other tools.** It cites `readelf -p` and `objcopy
  --dump-section`, and says GNU `strip` keeps the sections and `llvm-strip`
  removes them.
- **The provenance task is a `question`**, listing my recommendations
  separately from the open decisions.

## Evidence

- **Manual checks**, in a scratch directory, with the new binary:
  - `--manifest` on `NB note` / `date` gave status 0 and `/usr/bin/date`,
    the same as `--extract`'s manifest from the `--trace` build.
  - `--emit-c --manifest` and `--manifest --emit-c` each gave SB5110.
  - `--manifest` on `NB note` / `echo hi 99>f` gave SB5112 alone. Without
    the note, it gave status 0.
  - The old binary gave SB5110 for every `--manifest` case.
- **Section types.**
  - `readelf -S` showed PROGBITS for the new binary and NOTE for the old,
    at identical offsets and sizes.
  - On the new binary, `readelf -n`, `readelf -a` and `llvm-readelf
    --notes` report nothing about the sections. On the old binary,
    `readelf -a` printed five warnings and `llvm-readelf --notes` reported
    "ELF note overflows container".
  - `readelf -p .sash_source` and `objcopy --dump-section` read the text.
  - Each compiler extracts from both binaries.
  - GNU `strip` and `objcopy --strip-all` keep either type. `llvm-strip`
    and `llvm-objcopy --strip-all` remove either, after which `--extract`
    reports "no .sash_source section found".
  - The empty program keeps only `.sash_artifacts` and extracts as empty.
- **Standalone spec runs**, with `PATH` prepended: `trace.sh` passed 32 of
  32; `cli.sh` passed 125 of 125 in each mode.
- **Old-binary control.** The same files against journal 734's binary
  (`897d81d2`) turned exactly native `nb.27`, `nb.32` and `109.16`, and C
  `109.16`, red. `nb.33` stayed green, since that binary refuses every note
  under `--manifest`.
- **Naive-admission control.** Letting any `--manifest` export, ignoring
  precedence, turned exactly native `nb.33` red. `--emit-c --manifest`
  reached `entered unreachable code: SB5110 refuses NB under --emit-c` at
  `emit_c.rs:2375`. Restoring `lib.rs` rebuilt a binary identical to the
  one before the control (`1cebd5f2`).
- **Static checks:** `cargo fmt --check`, and clippy `-D warnings` over all
  targets.
- **Headers:** the touched DDs and both new tasks parse as YAML.
- **The provenance task's facts** were measured. They include two
  byte-identical builds of one program, made in two directories under
  different script and output names.

## Gate

`NEW=4 FLIPS=0 RETIRED=0 mk -p 1 gate` passed at rowids 8639958-8655215
on binary `1cebd5f2`. Its rows record `cc8abf13`, the main commit the
uncommitted work sat on. The sweep took 441 s. Since then no file under
`sash/src` or `spec` has changed; only these notes have.

- 15258 checks ran, 7855 native and 7403 C, exactly the plan sums.
- 15234 passed. The 24 C skips were the same ids as journal 734's.
- The 4 first-ever ids were native `nb.32`, `nb.33` and `109.16`, and C
  `109.16`, as predicted.
- No failures, flips, retirements or ghosts. The comparison controls, the
  static checks and the SB census in both directions passed.
- The unit suites passed 320, 29 and 34, unchanged from journal 734.
- Historical liveness was 230, as at journal 734's gate.

## Not exercised

- The QEMU/AArch64 gate and cross-compilation. No AArch64 runtime archive
  exists here. `object` maps `SectionKind::Other` to PROGBITS for every
  ELF architecture, and the readers match sections by name.

## Noticed

- **Combined terminal modes are silently accepted.**
  `sash --emit-c --manifest -c '/bin/true'` prints C with status 0, and
  `--manifest --emit-ir` prints IR, though the man page says "Use one of".
  `--trace` with any of them is already refused as a driver error. The
  admission fix above follows the precedence and does not settle it.
- **The QEMU bridge disagrees with that precedence.** `contrib/qemu-spec.py`
  takes the last terminal flag as the mode, and registers C for a later `cc`
  only after a successful request it classes as `--emit-c`. Under the
  bridge, then, `--emit-c --manifest` on a valid program would print C that
  `cc` could not compile. No spec makes that request; `nb.33` fails in both
  orders before anything is registered. The fix depends on the question, so
  the task records both.
