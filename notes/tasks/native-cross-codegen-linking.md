title: "Implement target-aware native code generation and linking"
status: done
priority: P1
kind: work
depends: [native-cross-compilation-interface, aarch64-runtime-jump-support]
gates:
  - "The real x86_64 Linux sash CLI emits and links an architecture-verified static AArch64 Linux executable."
  - "The first generated target programs run under QEMU with asserted output and status before broader suite work."
  - "Unsupported targets and missing or incompatible tools/artifacts fail explicitly without falling back to host output."
  - "Existing x86_64 native/C behavior and ordinary gates remain intact."

# Target-aware native code generation and linking

## Delivered, 2026-11-28

The real x86_64 compiler now selects either Linux target through
`sash/src/native.rs`, passing the selected ISA to Cranelift and validating
the explicit target runtime. Both backends are enabled; AArch64 uses PIC/GOT
object relocations while the linked output remains static `ET_EXEC`.
Native-only option checks preserve artifact modes and operand roles.

Generated ARM programs execute on QEMU cortex-a57 and max, with dynamic
arithmetic, both branch outcomes, EXIT/ERR, exact enabled trace output and
disabled tracing silence. Embedded source/IR/manifest and actual
runtime/linker selection are checked. A host-ISA reversion fails the real
cross link; a wrong-program guest control fails its output/status assertions.

The coupled temporary-object and output-failure repairs are complete in
[their owner](bug-native-object-temp-file.md). Focused CLI coverage is
113/113 per mode; before-controls and eight independent regression mechanisms
pin validation, selection, output-removal timing and cleanup.
The ordinary gate passes at rows 7719164-7732762:
13599 checks, 13586 passing, 13 existing skips, 72 new IDs, two expected
retirements and no flips. All 13527 retained prior statuses are unchanged.
[Journal 690](../journal/690-native-aarch64-codegen-and-linking.md) records
the implementation and evidence.

This closes native emission, not the full ARM native/C suite or the
AArch64 compiler-host/reverse-cross matrix.

## Original delivery scope

Join the interface and runtime readiness tracks from the
[AArch64-first roadmap](cross-compile-and-setjmp-on-mac.md).
Implement DD129's approved `--target=aarch64|x86_64`, `--runtime-lib=FILE`
and `--linker=PROGRAM` contract. Cross builds require explicit runtime/linker;
same-architecture defaults remain. Keep these options native-only, preserve
the command-resolution sysroot, and do not interpret SDK environment strings.
A supplied linker wrapper must receive the unmodified argument vector,
including paths containing spaces. This leaves later Yocto integration free
to preserve its SDK linker arguments and relocation model.

Historical seams at `4a3286cb`: `compile_ssa` selected
`cranelift_native::builder` (`codegen/entry.rs:110-117`); `link_object`
selected host `ld` and the sibling default runtime (`lib.rs:1064-1090`).
Thread one target selection through the real CLI/backend/link path.
Enable both required Cranelift backends and use target-compatible ISA,
settings, relocations and calling conventions. Do not copy host CPU
features or assume the name `SystemV` means AMD64-only.

Select matching runtime and linker artifacts with useful failures for
missing/incompatible inputs. Preserve checked SSA, the embedded source/IR/
manifest, normal x86 behavior and `--sysroot` command resolution. The
compiler's regex validator remains built for the sash executable's own
architecture, distinct from the generated program target.

The existing [native temporary-object owner](bug-native-object-temp-file.md)
covers known faults in these same write/link paths. Coordinate directly
coupled error/cleanup changes there; do not route around them or claim this
target task closes its broader artifact-safety requirements without proof.

Drive the actual CLI to produce initial builtin/arithmetic programs, inspect
ELF machine/static-link properties, and execute them under QEMU immediately.
Pin outputs, full observed exit statuses and the selected runtime/linker.
Negative controls must detect host output or a missing/wrong target artifact,
not merely see that some executable ran.

This is the first generated-ARM-executable milestone. It does not complete
the [target spec gate](aarch64-qemu-spec-gate.md) or prove the AArch64-host
half of the matrix. Use existing gate/negative-control conventions; never
replace real-CLI acceptance with direct `compile_to_object` tests.
