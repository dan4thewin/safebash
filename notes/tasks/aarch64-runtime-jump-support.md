title: "Build and execute the AArch64 Linux runtime and regex jump support"
status: done
priority: P1
kind: work
depends: [aarch64-toolchain-qemu, bug-fresh-clone-rustix-runtime-private]
gates:
  - "The complete Rust/C runtime archive builds for AArch64 Linux without libc startup or mixed-architecture members."
  - "ABI-correct ordinary and jumped returns execute under QEMU, preserving required state and zero-to-one longjmp behavior."
  - "Regex failure cleanup and subsequent success execute under QEMU; ordinary x86_64 native/C gates remain passing."

# AArch64 Linux runtime and regex jumps

Part of the [AArch64-first roadmap](cross-compile-and-setjmp-on-mac.md).
The public-rustix/shared-syscall repair is already done (journal 619), as
is shared startup (journal 287). Reuse those implementations; assembling
both syscall variants did not prove the full AArch64 runtime.

Implemented on `aarch64-linux-cross`, 2026-11-28 (journal 689). The existing
project-owned provider now has a base-AAPCS64 counterpart, selected by
Cargo's target architecture/OS/width/endianness. C guards verify the actual
compiler target and the toolchain's opaque `jmp_buf` storage. They do not
claim interoperability with libc-saved state. Compiler-host regex continues
using libc; target recovery remains inside the live C regex invocation.

The complete ARM archive builds in the separate Cargo workspace, with
explicit target C headers and isolated artifacts. The original build failed
on x86 assembly, then exposed a signed-char pointer assumption. Linking the
complete archive also exposed compiler-builtins' `getauxval` and ELF
initializers: shared no-libc startup now supplies the real Linux auxiliary
vector and runs the linker-ordered initializer array after heap setup.

`contrib/aarch64-runtime-check.sh` takes an explicit sysroot, kernel, initrd,
ARM strace, ARM timeout, runtime archive and new evidence directory. It
executes the actual runtime on QEMU cortex-a57 and max, checks every archive
member, and rejects a wrong-output control. Guest strace injects ENOMEM into
the program's first heap mmap, not host QEMU. The shared launch helper uses
no disks, network, host mounts or binfmt registration.

The independent C/assembly component covers both save/jump aliases,
zero-to-one and signed results, required GPR/FP/SP state, startup inputs,
empty envp, trace initialization, ordered once-only constructors with an
allocation, real auxv lookup, 4096 invalid/valid regex cycles and fatal
allocation failures. `mk test` now runs the same component on the compiler
host. Ordinary x86 native/C gates pass unchanged.

Seven isolated reversions fail as intended: lost GPR, FP or SP recovery,
lost zero conversion, false auxv values, omitted initializer dispatch and
leaked regex allocations. Target/header and checker refusal controls pass;
both linked component ELFs have no undefined symbols. All mutations are
restored and the rebuilt ARM archive matches its positive snapshot.
These are ABI controls, not a replacement for real-CLI specs.

The [codegen/link owner](native-cross-codegen-linking.md) consumes this
archive; the [target spec gate](aarch64-qemu-spec-gate.md) then proves full
language behavior and the outstanding AArch64 startup/trace obligation.
Runtime work need not wait for the final public target-selector spelling.
