title: "AArch64 runtime jumps and no-libc startup"
date: 2026-11-28

# AArch64 runtime jumps and no-libc startup

DG selected Linux/AArch64 cross-compilation, retained native regex-local
jumps and authorized the roadmap with "begin". The AI extended the existing
project-owned provider rather than importing another runtime or changing
regex recovery. This is the runtime component milestone, not yet a
sash-generated ARM executable.

## Three actual build boundaries

The original full target build failed on unconditional x86 jump assembly.
Cargo now selects the Linux/64-bit/little-endian x86-64 or AArch64 provider;
other target metadata refuses. The AArch64 provider saves x19-x30, SP and
the low 64 bits of v8-v15, preserving base AAPCS64 state and converting a
zero longjmp result to one. C guards require the selected compiler target,
adequate opaque `jmp_buf` size and alignment. Compiler-host regex keeps libc.

The next build exposed `CStr::from_ptr`'s hard-coded signed-char cast:
AArch64 uses unsigned `c_char`. Letting the pointer cast infer its type
repairs the target without changing the representation.

Linking the complete archive then found `getauxval` in compiler-builtins,
whose object also carries two `.init_array.90` entries. Resolving that symbol
alone would leave initialization missing. Shared startup now reads the real
Linux auxiliary vector after the initial envp and executes the linker's
ordered initializer array after heap setup. No constant CPU-feature answer,
private constructor names, disabled outline atomics or libc startup.
Trace and descriptor initialization follow as before.

## Executed component and failure controls

`contrib/runtime-abi-test.c`, `.S` and `.sh` are one component, run by
`mk test` on x86-64 and by `contrib/aarch64-runtime-check.sh` under ARM Linux.
The assembly verifier uses independent register sentinels, not the provider's
buffer offsets. Both save aliases and both jump aliases are exercised with
0, 7 and -9. It checks ordinary/jumped returns, required GPR/FP/SP state and
stack movement before the jump.

The C component checks argc/argv/envp, enabled/disabled tracing, an empty
initial environment, two ordered once-only constructors, an allocation in
initialization, AT_ENTRY/EXECFN/PAGESZ/HWCAP and absent/AT_NULL auxiliary keys.
It alternates invalid and valid regex compilation 4096 times on a 1 MiB
heap, requiring quiet invalid results and subsequent success. General and
regex allocation exhaustion must be fatal; the latter has a pre-operation
marker proving that its reserve succeeded.

The ARM checker verifies every archive member (411 in this build) as
little-endian AArch64 ELF64 REL, links statically, and runs on QEMU
cortex-a57 and max. Both pass. Guest strace injects ENOMEM into the
program's actual first heap mmap; the trace and exit 1 are asserted.
A replacement `/bin/true` fails specifically on missing expected stdout,
and the host acceptance check rejects it. The final ARM and x86 component
ELFs have no undefined symbols. Running two CPU configurations is not an
instruction-level proof of every optional feature.

Seven isolated reversions, with a positive control in the same ARM guest:

| Reversion | Observed component result |
|---|---|
| Omit required x19 preservation | 6, jump-state failure |
| Omit required d8 preservation | 6, jump-state failure |
| Omit actual SP restoration | 139, SIGSEGV |
| Leave a zero jump result zero | 6, jump-state failure |
| Return false zero auxiliary values | 9, constructor/auxv failure |
| Omit initializer dispatch | 9, constructor/auxv failure |
| Suppress regex frees | 1, asserted heap exhaustion |

Assembly/link wrappers supply six variants without changing product source.
The initializer-call omission was rebuilt in isolated ARM artifacts,
restored immediately, then rebuilt byte-identically to the positive archive.
Two good C-target controls and seven target/header refusals pass. Four
checker refusals also pass: host runtime, host strace, host timeout and an
existing output directory. There is no live mutation.

## Repeatability and preservation

The ARM checker takes explicit `SYSROOT KERNEL INITRD ARM_STRACE ARM_TIMEOUT
RUNTIME_LIB NEW_OUTPUT_DIR` arguments and downloads nothing. The Debian
installer initrd lacked timeout, including the BusyBox applet. A
hash-checked Debian ARM coreutils 9.1-1 package supplies that one executable
from private extraction; nothing was installed into the shared host.
It needs only the guest's existing libc/loader.

`contrib/qemu-aarch64-guest.sh` shares the diskless, networkless launch
between this checker and journal 688's independent readiness check. That
original check passes again after factoring. No binfmt, host mounts or
shared-prefix permission changes; every invocation is bounded.

Rust formatting and shell lint pass. The ordinary predicted
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13529 timeout 900 mk -p 1 gate` passes:
rows 7705635-7719163, native 6891/C 6638, 13516 passing and 13 existing
skips, no failures/flips/additions/retirements/ghosts/plan mismatches.
The sweep took 337 seconds; liveness is 246. The host component uses GNU
ld, while the ARM component uses LLD. No source spec was added or retired.

Evidence is in the session's `aarch64-linux-cross-20261128/`:
`runtime-final-qemu/`, `runtime-controls/`, the build/ordinary-gate logs
and `shared-launcher-readiness/`. The runtime owner is complete. Native
CLI target emission/linking is next; actual branch tracing, target native/C
specs and both compiler hosts remain required, with separate target history.
