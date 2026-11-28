title: "Settle the native cross-compilation interface and artifact contract"
status: done
priority: P1
kind: decision
depends: []
gates:
  - "DG-approved target/default and runtime/linker selection contracts are recorded without narrowing DD129."
  - "Compiler-host libraries, output-target runtime artifacts and command-resolution sysroots remain distinct."
  - "Unsupported targets and missing or incompatible target tools/artifacts have explicit failure behavior."

# Native cross-compilation interface and artifact contract

Ready first under the [AArch64-first roadmap](cross-compile-and-setjmp-on-mac.md).
DD129 already chooses both Linux hosts/targets and all four combinations;
DG now prioritizes x86_64 Linux -> AArch64 Linux. Do not reopen that scope.

## Decision, 2026-11-28

After authorizing implementation with "begin", DG approved the recommended
explicit interface conditional on consonance with a later Yocto goal.
[DD129](../decisions/DD129-runtime-syscall-layer.md) now records the contract:

- `--target=aarch64` or `--target=x86_64`; omitted target means the compiler
  executable's own architecture. Linux is implicit.
- `--runtime-lib=FILE` and `--linker=PROGRAM` override the existing
  same-architecture defaults. Both are required for cross builds initially.
  Missing or incompatible prerequisites fail; no host fallback.
- A linker is a GNU-ld-compatible executable or wrapper, not a shell command
  string. No implicit environment-driven target selection, runtime build,
  tool download or installed-layout discovery.
- Reject the three native-only options with C/IR/manifest/extraction modes.
  `--sysroot` continues to mean external-command resolution.

This fits Yocto's host-tool/target-artifact split without tying sash to a
toolchain vendor's triple spelling or one SDK installation directory.
Yocto's SDK `LD` contains arguments: a supplied wrapper retains those arguments
without teaching sash to evaluate an environment command string. The SDK
header/library sysroot is not automatically a target command filesystem.
Actual recipes, packaging and relocated-SDK execution are separately owned by
[Yocto integration](yocto-cross-compilation-integration.md).

The alternative was to select a runtime installation layout and automatic
per-target discovery now. Explicit selection avoids that packaging commitment,
at the cost of two additional options on each initial cross invocation.

Keep the library used for the compiler's own regex validation separate from
the target runtime. Selecting ARM output must not rebuild that host library
for ARM or silently reuse the x86 runtime/linker. Missing prerequisites must
not produce host output under a successful cross-compilation report.

This owner records the interface decision, not its implementation. The
[codegen/link owner](native-cross-codegen-linking.md) implements it. The
[toolchain/QEMU owner](aarch64-toolchain-qemu.md) can establish readiness
independently. Decision gates are complete; no new option or ARM executable
is claimed delivered by this closeout. See
[journal 687](../journal/687-native-cross-interface-yocto.md).
