title: "Native AArch64 emission and linker-output ownership"
date: 2026-11-28

# Native AArch64 emission and linker-output ownership

DG authorized the Linux host/target roadmap with "begin", prioritizing
x86_64-to-AArch64 and requiring QEMU execution as soon as target programs
exist. The AI implemented the selected interface and native driver on
`aarch64-linux-cross`. This milestone joins the published runtime and
toolchain components; it does not complete the target suite or ARM-host half
of the four-way matrix.

## Target selection reaches the actual backend

`--target=aarch64|x86_64` defaults to the architecture of the running compiler.
Cross builds require explicit `--runtime-lib=FILE` and `--linker=PROGRAM`;
same-target builds retain `ld` and the compiler build checkout's runtime.
The three options reject in C/IR/manifest/extraction modes. CLI collection
distinguishes options from `-c`/`-o` operands and extraction's input pathname.

`native.rs` owns target selection and host-side artifact handling. Both
Cranelift backends are enabled, and the selected ISA is passed into native
codegen rather than discovered there from the host CPU. The compiler's
regex validator remains a compiler-host library, not the target runtime.
An explicit linker is one executable or wrapper with separate arguments,
including paths containing spaces. No SDK shell evaluation or implicit
`LD`/`CC`/`SASH_RT_LIB` inference; `--sysroot` still resolves commands only.

The first ARM object attempt found Cranelift 0.130's unsupported non-PIC
near relocations. ARM-only PIC uses its supported GOT relocations; final
linking still produces a static `ET_EXEC`. This is a target object-emission
setting, not a change to the selected static-output contract.

Before generating the object, the driver checks the runtime archive:
regular after canonicalization, nonempty, not thin, with every ordinary
member a matching little-endian ELF64 relocatable object. Even an unused
wrong-target member rejects; a linker that happens not to select it is not
evidence that the supplied runtime matches.

## DG's output boundary, not an accidental linker policy

The new final-ELF check exposed stale-output acceptance: a successful no-op
linker could leave a previous executable behind and let it pass validation.
After examining installed GCC behavior, DG selected:

> Remove just before linking; source/validation errors preserve it.

Source checks, runtime validation, code generation and the object write all
precede removal. Immediately before linking, the driver removes only the
requested regular-file/symlink pathname; directories and special files
refuse. Symlink targets and other hard links remain unchanged. The linker
still receives the actual final output pathname. Missing/unstartable linkers
occur after this boundary, so the previous executable is then gone.

The output must be a regular matching static `ET_EXEC`, without dynamic
loader/segment and with a nonzero entry point. Failed or rejected linker
output is removed. Cleanup errors are explicit and can accompany the
primary error. No atomic publication or concurrent same-destination promise
was added. A valid output can remain if only final temporary-object cleanup
or the success message fails.

There was a second real false success: GNU ld can exit zero when a supplied
runtime lacks `_start`, warning and producing an entry-zero ELF. The old
compiler printed success; executing that output produced SIGSEGV. The new
nonzero-entry check and `cli.81` pin refusal and removal. `cli.80` separately
uses a real unresolved-symbol link failure; its minimal startup references
`main`, so it cannot accidentally skip the generated program.

## The coupled B55 repair

The old fixed `<output>.o` path could overwrite/delete an unrelated file or
write through its symlink, and object-write/linker-spawn failures panicked.
The new driver uses `tempfile` for an exclusive object beside the destination,
writes through its open handle, and explicitly closes/removes it on either
outcome. No neighboring `output.o` is touched. Failed creation, writing,
spawn and cleanup return ordinary exit-1 diagnostics.

An actual strace/resource control confirms O_EXCL creation, EFBIG during the
object write, successful object removal and byte-identical prior output.
The tracer runs outside the file-size restriction. Separate controls cover
missing/non-directory parents, neighboring files/directories/symlinks,
unstartable linkers, failed output deletion and simultaneous primary,
failed-output-cleanup and object-cleanup errors.

This closes `bug-native-object-temp-file` and B55 in the findings catalogue.
`bug-stdout-write-failure-panics` remains independent: the completion banner
can still panic after producing a valid executable. The manual keeps that
limitation rather than calling every driver I/O failure repaired.

## Real generated ARM programs

The first program ran under the existing diskless/networkless Linux guest
on both QEMU cortex-a57 and max, with exact output and status 7. A subsequent
dynamic program reads `NUMBER`, attests its integer conversion, sums a loop,
selects a branch and uses both terminal handlers:

- `NUMBER=4`: `total=10` then `orderly`, status 7.
- `NUMBER=3`: `failed`, status 9.
- Enabled tracing: four loop-body records, one loop-exit record and the
  taken-branch record, byte-for-byte equal to the independently asserted
  host trace. Unset tracing: no stderr.

A substituted wrong program fails the guest assertions; QEMU exit zero
alone is never acceptance. ELF machine is AArch64, and extracted source,
IR and manifest match the corresponding originals. Compiler tracing shows
the selected ARM runtime and versioned LLD, not host artifact fallback.

This adds generated branch/loop evidence to journal 689's runtime trace
initialization control. The full `tr.*` campaign stays with the target gate.
No binfmt, host mounts, network, disks or persistent guest service were added.
Homebrew's previously recorded shared-prefix post-install failure is not
claimed repaired; the already-working versioned tools were used.

## Before-controls and independent reversions

The final CLI file has 113 checks per mode, up from 78. New IDs are
`cli.46`-`cli.81`; `cli.45` retires because directory output now refuses
before the linker. The help inventory changes at `cli.13`.

The frozen original compiler fails 32 assertions per mode: 31 new cases
plus help. Five new cases are preservation controls, not purported
before-failing fixes. The intermediate pre-output-policy compiler fails
nine final assertions per mode: 63, 64, 72, 73, 76, 77, 78, 79 and 81.

Each mechanism was independently disabled on the final tree, rebuilt and
run through the real CLI. These are the exact failing `cli.*` sets in
both modes:

| Disabled mechanism | Failing IDs per mode |
|---|---|
| Runtime archive validation | 56, 57, 58, 59 |
| Final ELF validation | 62, 63, 64, 72, 76, 81 |
| Native-only option guard | 52 |
| Pre-link old-output removal | 72, 77, 79 |
| Removal delayed until after object writing | 68, 74 |
| Secondary cleanup-error reporting | 78 |
| Failed-output cleanup | 63, 64, 73, 76, 78, 81 |

Two original predictions omitted a secondary consequence. Bypassing archive
validation also fails 56 because an empty archive reaches ld and the final
missing-entry diagnostic no longer names that archive. Early output removal
also fails 68 because a file-valued parent now fails before temporary-object
creation. Existing xtraces explain both; neither required weakening a spec
or changing the production implementation.

The eighth reversion uses the real ARM build: selecting the compiler-host
ISA instead of the requested ISA makes LLD reject the object/runtime pair,
with no success banner, final output or leaked object. The positive target
executable independently has ELF machine 183.

All reversions are restored. Source, release compiler, runtime and local
lockfile identities match the positive snapshots; the ARM program/payload
manifest matches too.

## Ordinary gate and handoff

The predicted command passed:

```sh
NEW=72 FLIPS=0 RETIRED=2 TOTAL=13599 timeout 900 mk -p 1 gate
```

The sweep took 349 seconds and occupies rows 7719164-7732762:
6926 native plus 6673 C, 13586 passing and 13 existing C skips. Exactly
72 first-ever IDs, only `native:cli.45`/`c:cli.45` retired, zero failures,
flips, ghosts or plan mismatches; liveness is 246. All 13527 retained
statuses from the preceding runtime gate are unchanged. Compiler/convert/
expand units pass 240/27/20. Formatting, release Clippy, shell syntax/lint,
static accounting, current complexity and manual rendering pass.

Evidence is retained under the session's
`files/aarch64-linux-cross-20261128/`: frozen original/intermediate/positive
compilers, CLI before/positive/reversion TSVs, `native-reversions.json`,
`native-dynamic/`, `native-missing-entry/`, and `native-gate.log` with its
exact `native-gate-summary.json`. The old positive manifest is retained:
its AGENTS entry predates the intentional documentation update, while the
implementation/artifact entries remain unchanged.

The native owner is complete. Next is extending the existing native/C
spec runner for actual ARM programs, target externals and guest fault/resource
controls, with separate target history and an honest initial-history gate.
Then the same infrastructure must prove a real ARM-host compiler producing
both ARM and x86 output. Neither obligation is replaced by this milestone.
