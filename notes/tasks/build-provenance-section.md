title: "Record build provenance in native executables"
status: open
kind: question
component: [sash]
rc: want
priority: P3
depends: []
gates:
  - "DG decides the open questions below"
  - "every native executable embeds the chosen record, --extract and readelf -p read it, and specs pin its content"
  - "two builds of one program from different directories and under different names stay byte-identical, unless DG chooses otherwise"

# Record build provenance in native executables

On 2026-12-24 DG suggested a section could also record "the command used to
compile, a version/commit hash, a hash of the sysroot image used, if any...",
then ruled: "backlog for provenance, decisions TBD"
([journal 735](../journal/735-data-not-notes.md)).

## What exists now

Measured 2026-12-24 on main at `cc8abf13`, with journal 735's changes:

- A native executable embeds `.sash_source`, `.sash_manifest` and their
  `.sash_artifacts` index (DD#109), unallocated `SHT_PROGBITS` since
  journal 735. Nothing records how it was built.
- `sash` has no `--version`. The only version it reports is the IR
  envelope's `CARGO_PKG_VERSION` (`emit_ir.rs:21`). `sash/build.rs`
  compiles the vendored regex C and records no commit.
- `.comment` holds the toolchains' strings, `rustc version 1.98.1
  (48a229cea 2026-09-01)` and `GCC: (Ubuntu 9.4.0-1ubuntu1~20.04.2) 9.4.0`,
  which identify neither sash nor its runtime.
- `--sysroot` takes a directory or a `.squashfs`/`.sqsh` image. The manifest
  records the resolved command paths, not the image.
- A `date` program compiled in two directories, under different script and
  output names, gave byte-identical executables. Provenance that records
  paths or times would end that.
- The link (`native.rs`, `run_linker`) is `-static --gc-sections -z
  noexecstack --strip-debug`, which keeps unallocated data sections.

## Open decisions

1. **Where.** A new section, indexed by `.sash_artifacts` and read by
   `--extract`, or lines in the manifest. `--manifest` prints what a build
   embeds without building, so build facts in the manifest would have to be
   computed there too, or the two would differ.
2. **The command.** The output-affecting settings (`-c`, `--no-taint`,
   `--trace`, `--heap-size`, `--target`, `--runtime-lib`, `--linker`,
   `--sysroot`) or the verbatim argv. Argv carries paths, which defeat
   reproducibility and can expose a home directory. GCC's
   `-frecord-gcc-switches` records switches; Go's build info records
   settings, and its `-trimpath` removes paths.
3. **The compiler's identity.** A commit and dirty flag captured by
   `build.rs`, which a build without `.git` cannot supply, and whether a
   new `sash --version` prints the same.
4. **The runtime.** A hash of the linked runtime archive, which identifies
   it apart from the compiler's commit, notably under `--runtime-lib`.
5. **The sysroot.** The image's hash, hashes of the commands the manifest
   names, or both. A directory sysroot has no single file to hash.
6. **The hash function** and its crate, a new dependency under the
   lockfile policy.
7. **Time.** No timestamp, or a `SOURCE_DATE_EPOCH`-style input.
8. **Format.** Sorted `key value` lines, as the manifest is line-based, or
   something richer.
9. **The record.** A new DD, or an amendment to DD#109.

The AI's recommendation, for DG's consideration: a separate section;
settings rather than argv; commit and dirty flag, printed by `--version`
too; the runtime archive's hash; the image's hash when the sysroot is an
image; no timestamp; sorted `key value` lines; a DD#109 amendment, since it
would be one more artifact on every compile.
