title: AArch64 toolchain and Linux guest readiness

# AArch64 toolchain and Linux guest readiness

DG authorized the AArch64-first roadmap with "begin" and required QEMU
execution as soon as target executables exist. The interface is recorded
in journal 687. This unit establishes the independent build/execution
environment; it does not yet implement sash's target options or runtime port.

## The first executable

Three separate Rust, C and assembly objects link into a static ELF64
AArch64 executable. Its startup calls Rust, which calls C, then issues the
target Linux write/exit syscalls. Under an actual emulated ARM Linux kernel,
the program writes exactly `aarch64-toolchain\n`, exits zero without an
argument and seven with an argument. An injected failed write instead
exits 99 with empty stdout and stderr.

The guest's ARM strace reports:

```text
write(1, "aarch64-toolchain\n", 18) = -1 EIO (Input/output error) (INJECTED)
```

This is guest-kernel ptrace, not host tracing of QEMU. A second boot expects
eight instead of seven and reports the actual mismatch. The same host
acceptance predicate accepts the positive and rejects that negative.
QEMU exiting zero alone is not the verdict.

## Repeatable check

[contrib/aarch64-qemu-check.sh](../../contrib/aarch64-qemu-check.sh) owns the
small probe sources, compilation, ELF checks, appended initramfs, guest
assertions and both boots. Supply already-provisioned inputs and a **new**
output directory:

```sh
LD_LLD=/path/to/ld.lld contrib/aarch64-qemu-check.sh \
    /path/to/arm-sysroot /path/to/arm-linux /path/to/arm-initrd.gz \
    /path/to/arm-strace /path/to/new-check-output
```

`CLANG`, `RUSTC`, `LD_LLD` and `QEMU_AARCH64` select individual executables.
The check uses Clang's explicit AArch64 target and target include roots,
Rust's AArch64 GNU Linux target, and GNU-compatible LLD. It is an LLVM
developer check, not a requirement that every sash user adopt this toolchain.
It downloads and installs nothing. Sources, objects, tool versions, input
hashes, include tracing, ELF details and both console logs remain in the
caller-owned output directory, including on failure.

The tracked checker passed from a fresh output path containing spaces.
Its outer Bash and generated guest shell passed syntax and ShellCheck checks.
An existing output directory is refused without changing its evidence;
a host-architecture strace is refused before starting a guest.
The earlier private probe also demonstrated the missing-strace failure:
the guest reported status 127 and `strace: not found`, never a passing
fault-control result.

## Provisioning and boundaries

The chosen arrangement is deliberately small and unprivileged:

| Component | Used |
|---|---|
| Rust | 1.98.1, existing `aarch64-unknown-linux-gnu` target |
| C/assembler | Existing Homebrew Clang 20.1.2 |
| Linker | Versioned Homebrew LLD 20.1.8 (`lld@20`) |
| Emulator | Existing system `qemu-system-aarch64` 4.2.1 |
| Guest | Debian bookworm ARM installer kernel/initramfs, Linux 6.1.0-50-arm64 |
| Fault tool | Debian arm64 strace 6.1-0.1 |

The Debian inputs came from `https://deb.debian.org/debian/`:

- `dists/bookworm/Release` and `dists/bookworm/main/binary-arm64/Packages.xz`;
- `dists/bookworm/main/installer-arm64/current/images/SHA256SUMS`;
- that image directory's `netboot/debian-installer/arm64/linux` and `initrd.gz`.

Package-index and image hashes were checked against those HTTPS manifests;
each extracted package was checked against its index SHA256 and declared
arm64 architecture. Detached-signature/keyring validation was not performed.
The extracted sysroot packages are libc6/libc6-dev 2.36-9+deb12u14,
linux-libc-dev 6.1.176-1 and libgcc-s1/libgcc-12-dev 12.2.0-14+deb12u1.
`dpkg-deb --extract` runs no maintainer scripts and registers nothing in the
host package database. Only strace's ARM executable was added to the guest;
the installer image already supplies its ARM loader/libc and BusyBox.

The installer is not run. `rdinit` selects the probe's own init script.
QEMU has one TCG-emulated Cortex-A57 CPU, 512 MiB RAM, no network, no disks,
no user configuration and no host filesystem sharing. No binfmt registration,
privileged host mount or persistent service was introduced. Each boot has a
180-second timeout; the guest powers off on success or failure. No guest is
left running. Retained output directories are evidence, not live machines.

### Two real toolchain failures

First, `ld.lld` was absent. Installing the versioned `lld@20` avoided replacing
the existing unversioned LLVM. Homebrew also installed `llvm@20` 20.1.8 and
upgraded ncurses, libedit and libffi; cleanup was disabled and old kegs remain.
Both new LLVM executables run, and LLD linked the executed target program.
The original Clang remains the compiler used by this check.

**Homebrew post-install did not complete successfully.** Its preservation
wrapper attempted to chmod the shared Homebrew `bin` directory and received
`EPERM`, before the formula's post-install body. A bounded debug run identified
that location. No shared permissions were changed and no protection was
disabled to get around it. The usable linker is proven; successful package
post-install housekeeping is not. A metadata inspection enabled Homebrew's
developer mode; it was restored to disabled immediately.

Second, a bare Clang `--target=aarch64-unknown-linux-gnu` selected host
`/usr/include` headers. The C witness caught `sizeof(jmp_buf) == 160`, not
the required target storage. Explicit `--sysroot`, `-nostdlibinc` and the
ARM multiarch/common include roots produce the correct target include trace
and a passing build. A target macro alone is not evidence of target headers.
The buffer assertions only establish storage prerequisites; they are not
setjmp/longjmp ABI execution proof.

## What follows

The [environment owner](../tasks/aarch64-toolchain-qemu.md) is complete.
The next owner builds the full no-libc runtime and supplies/executes ARM
regex-local jumps. Its state/register and recovery controls are separate
from this minimal toolchain witness.

The full spec environment must supply actual ARM external tools and target
helpers, not silently substitute host programs or assume BusyBox implements
every named GNU command. Signal/limit/ptrace operations run inside Linux.
The [target gate owner](../tasks/aarch64-qemu-spec-gate.md) still owns that
inventory, harness adaptation and distinct architecture-aware history.
The current diskless runner establishes a usable kernel/userspace route,
not completion of that larger gate or a new provisioning policy for sash.

The ordinary compiler, runtime, local locks, main, completed unattended branch
and reference worktrees are retained. No coverage run is part of this unit.

The serialized ordinary gate passed with `NEW=0 FLIPS=0 RETIRED=0 TOTAL=13529`:
rows 7692106-7705634, native 6891 / C 6638, 13516 passing and 13 existing
skips. There were no failures, flips, new or retired ids, ghosts or plan
mismatches; liveness remained 246. The gate also ran the ordinary build/unit
and static checks, and regenerated the managed status block.
