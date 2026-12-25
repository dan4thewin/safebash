title: DD#109 — Every native compile embeds its source and manifest
status: implemented

1. Every native compile carries its source and dependency manifest in the
   output artifact, with a `.sash_artifacts` index naming them; extraction
   returns their original text. All three are unallocated `SHT_PROGBITS`
   sections of raw text, without flags (DG, 2026-12-24), so ELF tools read
   them as data. Binaries do not embed the IR (DG,
   2026-12-23): `--extract BINARY ir` is refused and names `--emit-ir` on
   the extracted source instead.
2. The driver renders the manifest text once from the retained checked
   program, for `--manifest` or for embedding. Codegen embeds that text
   without regeneration. Extraction defaults to source.
3. An absent source or manifest section is empty only in an identified sash
   output: one whose index names that artifact or, lacking an index, one
   with a `.sash_source` section. An unreadable index, unreadable data and
   non-UTF-8 data are errors.
4. Terminal emission modes remain separate from native binary creation:
   they write their text to standard output, or to the `-o` file (journal
   737), and build no binary.

---

~~Every native compile now embeds three artifacts in the linked ELF as note
sections: the source (`.sash_source`, DD#45), the IR capture (`.sash_ir`,
DD#104) and the manifest (`.sash_manifest`). They are retrieved with
`sash --extract <binary> [source|ir|manifest]`.~~
Every native compile embeds its source (`.sash_source`, DD#45) and manifest
(`.sash_manifest`) in the linked ELF ~~as note sections~~, beside an index
(`.sash_artifacts`) naming them. All three are unallocated `SHT_PROGBITS`
sections; until 2026-12-24 they were note sections (see *Section type*
below). They are retrieved with
`sash --extract <binary> [source|manifest]`. Binaries also embedded the IR
capture (`.sash_ir`, DD#104) until 2026-12-23; see *Why the IR left* below.

DG's call. The flags that used to be the *only* way to get an IR capture or a
manifest keep working unchanged. `--emit-ir` is again the only way to get an
IR capture.

## Why always-on

`--emit-ir` and `--manifest` were terminal stdout modes: they printed and
exited without producing a binary. So the IR emitter ran only when someone
passed the flag, and in practice that was four spec tests over three tiny
programs.

That matters more than convenience, because `emit_ir.rs` is **deliberately
exhaustive — no wildcard arms** (DD#104). Adding an IR variant is a compile
error there rather than a silently omitted node. But an emitter that is only
*run* on `echo hello` gets no benefit from being total: the exhaustiveness
catches a missing `match` arm at build time, while everything downstream of it
— escaping, nesting, node shape — is only checked on the paths someone
actually emitted.

~~Embedding on every compile closes that gap by construction. Every program the
spec suite compiles now renders its whole IR, so a variant that fails to
render is a failure of *every* build rather than a latent gap in a
rarely-taken flag.~~
Embedding on every compile closed that gap by construction while the IR was
embedded. Since it left the binary, the gap is open again: only the specs
that pass `--emit-ir` and the opt-in sash-trace campaign render the IR. DG
expects the C++ transpiler, once further along, to close it as another
binary per spec ([question](../tasks/q-emit-ir-coverage-without-embedding.md),
[task](../tasks/cpp-spec-mode.md)).

The measurement that prompted it: `emit_ir.rs` was the single largest coverage
hole in the compiler at **30.8% regions / 33.7% lines, 409 missed lines and 35
never-executed functions** — every one of them an IR node emitter that no spec
ever reached.

## Why ELF sections rather than sidecar files

DD#45 already embeds the source this way, so the pattern and the `--extract`
retrieval path existed. Sections were chosen over `prog.ir` / `prog.manifest`
sidecars because:

- the artifacts travel with the binary and **cannot desync** from it;
- the output of a compile stays one file — 4548 spec compiles do not start
  littering two extra files each, and no spec that inspects a directory
  changes behaviour;
- ~~note sections survive `ld --gc-sections --strip-debug`, which is why
  `.sash_source` has been readable since DD#45.~~ the link's
  `--gc-sections --strip-debug` keeps them. It keeps unallocated
  `SHT_PROGBITS` sections too, so the note type was not what preserved
  them (*Section type* below).

The original Janet measurement was 2680 B of IR in a 35440 B binary for a
14-line program, roughly 8%. That historical cost was accepted; it is not a
size estimate for the richer JSON/fact capture. By 2026-12-23 that capture
was about 1.6 MB of a 1.7 MB binary, which is why it left.

## The empty manifest is empty, not missing

A **zero-length section does not survive into the linked ELF**. A program with
no external dependencies therefore has no `.sash_manifest` at all — and that
is the common case, since an all-builtin program depends on nothing.

Reading an absent `.sash_manifest` as an error would make the common case look
broken, so an absent manifest reads back as an empty one. An empty-source
program also loses its `.sash_source`~~, but its IR is always nonempty. Either
`.sash_source` or `.sash_ir` therefore identifies a sash output whose absent
source/manifest is empty; the source marker also preserves older outputs~~.
The `.sash_artifacts` index is never empty, so it survives the link and
identifies the output; an absent section it names reads back empty. An
output from before the index is identified by its `.sash_source` alone.
An ordinary ELF still errors. `--extract /bin/true manifest` fails, as it
should~~, and a missing IR is never treated as empty~~.

This fallback applies only to an **absent** section, not a failed read. A
present but unreadable or non-UTF-8 artifact reports its own error rather
than returning an empty string or the placeholder `<binary data>`. So does
an unreadable index: it is never read as naming nothing.

~~The codegen artifact bundle requires all three texts, including legitimate
empty bodies. The driver runs the shared SSA taint gate and prepares the IR
and manifest once from its retained program; codegen receives those exact
strings beside the original source. It does not reconstruct the capture from
SSA or invoke the serializer independently.~~
The codegen artifact bundle requires both texts, including legitimate empty
bodies. The driver runs the shared SSA taint gate and renders the manifest
once from its retained program; codegen receives that exact string beside
the original source and writes the index itself. The obsolete optional
fields had no production omission caller and contradicted the always-on
invariant.

## What did not change

- `--emit-ir`, `--manifest` and `--emit-c` remain terminal stdout modes that
  skip the binary. Specs use that form and it is the pipeline-friendly one.
  (Since journal 737, `-o` sends their text to a file instead; it was
  silently ignored before.)
- `--extract <binary>` with no section argument still prints the source, so
  the DD#45 spelling keeps its original meaning.
- `--emit-c` is out of scope: it writes C to stdout and produces no ELF, so
  there is nowhere to embed. Native compiles only, `-c` included.

~~The embedded artifacts are byte-identical to what the flags print, including
the JSON's final newline. Specs 109.2/109.3 compare the actual files directly.~~
The embedded manifest is byte-identical to what `--manifest` prints; spec
109.3 compares the actual files directly.
The shared preparer supplies either output path; manifest retains its existing
one-path-per-line representation and its earlier standalone admission boundary.

~~The integration's emitted and embedded IR use JSON version 6 (DD104).
Older binaries keep their stored Janet capture; extraction does not translate
it.~~ [The wire reference](../../docs/IR.md) describes the current format.
IR export now reaches the SSA taint backstop, with existing bypasses recorded
explicitly. This does not imply that JSON proves target support or authenticates
an edited artifact.

## Why the IR left (2026-12-23)

DG: "the size of the IR is dominating the size of the binary. exclude it. I
can be recreated from the embedded source at need". Binary sizes in bytes,
measured on main at `7ce33305` and with the change:

| program | with IR | without |
|---|---:|---:|
| `echo hi` | 29,992 | 25,552 |
| empty program | 23,008 | 21,056 |
| `tour.sb` | 176,952 | 62,160 |
| `sash-snippet.sb` | 76,448 | 37,520 |
| `check.sb` | 1,734,536 | 128,552 |

`check.sb` now embeds 7,742 bytes of source, 148 of manifest and a 16-byte
index. [Journal 731](../journal/731-the-ir-leaves-the-binary.md) records the
change.

**Recreating the IR.** `sash --extract BINARY > prog.sh`, then
`sash --emit-ir prog.sh` with the build's IR-relevant options, gives the
same bytes the binary would have carried (109.14); the IR does not record
the input's file name. The AI measured three limits:

- The binary does not record its options. `--no-taint` flips the IR's two
  taint facts to `bypassed`, and `--sysroot` changes the paths commands
  resolve to. `--heap-size` leaves the IR unchanged.
- Command resolution (DD#23) reads the compiling machine's filesystem, so
  elsewhere, or after the filesystem changes, a command can resolve to
  another path or not at all.
- ~~A `--trace` binary's source keeps its `NB` notes, which `--emit-ir`
  refuses (SB5110). Its IR cannot be recreated until NB has a wire form
  ([backlog](../tasks/trace-nb-wire-representation.md)).~~ Since IR
  version 13, `--emit-ir` exports a source's notes as the builtin `nb`, so a
  `--trace` binary's IR is recreated like any other
  ([journal 734](../journal/734-the-note-survives.md)).

A binary built before the change still carries its `.sash_ir`;
`objcopy --dump-section .sash_ir=FILE BINARY` recovers it byte for byte,
although `sash --extract` now refuses `ir`.

**AI choices, reversible.**

- The `.sash_artifacts` index. With the IR gone, an empty program's binary
  had no `.sash_*` section left: the linker drops both zero-length ones, so
  nothing identified it as a sash output. An index of embedded artifact
  names identifies it and says which absent sections are empty.
- The old identification by `.sash_ir` is dropped rather than kept for old
  binaries. An empty-source binary built before the change therefore no
  longer identifies as a sash output: extracting from it errors instead of
  printing nothing. Older binaries with a source are unaffected.
- `--extract BINARY ir` gets its own refusal naming the recipe, rather than
  the unknown-section error, so the old spelling says where the IR went.

DG accepted these on 2026-12-23: "journal 731, OK".

**A side effect: the second, note-free preparation is gone.** It existed
only to embed a `--trace` binary's IR without notes (DD#138), and refused
valid traced programs whose checks depended on a note
([bug](../tasks/bug-note-free-preparation-rejects-valid-trace-programs.md),
`spec/trace.sh` `nb.23`-`nb.25`). DD#138's interim rule 8 keeps only its
exported-IR half.

**A cost: emitter coverage.** See *Why always-on* above. Asked whether to
restore every-compile rendering without embedding
([question](../tasks/q-emit-ir-coverage-without-embedding.md)), DG answered:
"I expect when the transpiler is further along, it will become the means by
which the IR is tested, by virtue of adding another binary for each spec"
([task](../tasks/cpp-spec-mode.md)).

## Section type (2026-12-24)

Until this date the three sections were `SHT_NOTE`, but they hold raw text
with no note header. A note reader parses the text's first bytes as a note's
name size, descriptor size and type. For a program running `date`, GNU
binutils 2.47 `readelf -n` and `readelf -a` warned about every section, five
warnings in all: "Corrupt note: only 5 bytes remain" for the source, and
"note with invalid namesz and/or descsz" for the manifest and the index, whose
text supplied the sizes (`/usr` read as a name size of 0x7273752f). LLVM
20.1.2 `llvm-readelf --notes` reported "ELF note overflows container".

The AI offered three fixes: (a) unallocated `SHT_PROGBITS`, (b) conforming
unallocated notes with a name and type, and (c) conforming allocated notes
that a `PT_NOTE` segment would map. DG: "readelf fix (a)".

Codegen now asks the object writer for `SectionKind::Other`, which it writes
as `SHT_PROGBITS` with no flags. Offsets, sizes and contents are unchanged.
The AI measured, with the tools above:

- `readelf -n`, `readelf -a` and `llvm-readelf --notes` report nothing about
  them. `readelf -p .sash_source` and `objcopy --dump-section` read them.
- GNU `strip` and `objcopy --strip-all` keep them, as they kept the note
  sections; `llvm-strip` and `llvm-objcopy --strip-all` remove either type,
  after which `--extract` reports the section missing.
- Extraction finds sections by name, so this compiler extracts binaries
  built with note sections, and the previous compiler extracts new ones.

[Journal 735](../journal/735-data-not-notes.md) records the change; `109.16`
checks the type and flags.

## Specs

The DD109 cohort in `spec/cli.sh` checks that ~~IR round-trips out of a
binary; IR and manifest sections equal their~~ the manifest section equals
its flag output byte-for-byte; an empty manifest extracts as
empty at rc 0; the DD#45 no-argument spelling is preserved; an unknown section
name is rejected; a non-sash binary still errors. Empty-source source and
manifest extraction succeed, and ~~all three~~ both artifact readers reject
present but unreadable/non-UTF-8 section data. ~~The current version assertions are
`jir.9` and `jir.10`; they structurally parse nonempty JSON, including the
empty program.~~ `jir.10` structurally parses the empty program's
`--emit-ir` JSON. Historical version assertions retain their old identities
only in spec history.

Since 2026-12-23, `109.13` checks the section layout, including the empty
program's lone index; `109.14` checks the `ir` refusal and that its recipe
recreates the IR byte for byte; `109.15` checks that an unreadable index is an
error. `jir.9` and `109.2`, which compared embedded IR with `--emit-ir`, are
retired. Since 2026-12-24, `109.16` checks that each section is unallocated
`SHT_PROGBITS` without flags, the empty program's lone index included.
