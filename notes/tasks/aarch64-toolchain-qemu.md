title: "Establish an AArch64 Linux cross toolchain and QEMU environment"
status: done
priority: P1
kind: work
depends: []
gates:
  - "A reproducible target Rust/C/assembler/linker environment produces an architecture-verified Linux executable."
  - "QEMU executes that target executable with asserted output and status, including a failing control."
  - "The target userspace and guest execution plan covers external exec and guest syscall/fault tests without host substitution."

# AArch64 Linux toolchain and QEMU readiness

Completed 2026-11-28: an independent Rust/C/assembly AArch64 ELF executes in
a diskless Linux guest, including exact output, statuses 0/7, real guest-side
strace EIO injection with status 99, and a rejected wrong-status control.
[Journal 688](../journal/688-aarch64-toolchain-qemu-readiness.md) records
provisioning, limitations and the repeatable
[checker](../../contrib/aarch64-qemu-check.sh). The working x86_64 compiler
and runtime are unchanged; this is not yet a sash-generated ARM executable.

PATH inventory on 2026-11-28: this host is x86_64;
`qemu-system-aarch64`, `clang` and `readelf` are present.
`qemu-aarch64`, `qemu-aarch64-static`, `aarch64-linux-gnu-gcc`,
`aarch64-linux-gnu-ld` and `ld.lld` were not found on PATH. Rust lists
`aarch64-unknown-linux-gnu` and `x86_64-unknown-linux-gnu` as installed.
That was the initial inventory, before the work below.

The implemented arrangement uses the existing Clang and Rust target,
versioned Homebrew LLD, explicitly extracted Debian ARM headers, and the
existing system QEMU with Debian's ARM kernel/initramfs. The guest receives
only its kernel, initramfs and appended test payload: no network, disks,
host filesystem sharing, binfmt registration or privileged host mounts.
Each launch is serialized and bounded; the guest powers off after checking.

Two prerequisite failures were actually observed, not assumed: Clang's
unconfigured target header search selected host headers and failed the
jump-buffer assertion; LLD was absent. Explicit target include roots repair
the former. The installed LLD works, but Homebrew's post-install wrapper
failed an `EPERM` chmod on its shared `bin` directory. No shared permissions
or preservation guard was changed. Readiness does not claim that Homebrew
post-install housekeeping succeeded.

The full target gate needs target external commands and reliable nested
fork/exec, paths, signals and limits. An interpreter-prefix setting is not
by itself a complete target execution environment. In particular,
[QEMU user-mode documentation](https://www.qemu.org/docs/master/user/main.html)
states that guest `ptrace` is not implemented; `QEMU_STRACE` is a partial
trace facility, not strace fault injection. The selected Linux guest route
has now executed ARM strace against the ARM program and identified the
injected target `write`, rather than tracing a host emulator.

For the full gate, extend the private target userspace with the real ARM
packages and target-built helpers required by the specs; BusyBox is not a
blanket replacement for their named GNU tools. Execute signal/limit/fault
operations inside the guest. Harness transport, the complete tool inventory
and architecture-aware result accounting remain with
[the target gate owner](aarch64-qemu-spec-gate.md), not claimed implemented
by this readiness check. Runtime/jump execution is the next owner.
