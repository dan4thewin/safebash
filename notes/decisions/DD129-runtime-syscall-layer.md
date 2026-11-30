title: DD#129 - Public rustix and a Linux Rust syscall shim
status: accepted

1. Keep the native runtime `no_std` and no-libc, using public rustix APIs and
   one project-owned Rust syscall boundary for uncovered Linux operations.
2. Confine architecture-specific syscall numbers, registers and raw-result
   decoding to that boundary; preserve existing process, fd and handler contracts.
3. Support x86_64 and AArch64 Linux compiler hosts and native targets in all
   four same-architecture/cross-compilation combinations.
4. Select target ISA, ABI, runtime and linker independently of the compiler
   host; command-resolution sysroots do not select machine-code targets.
5. Keep regex-local jump recovery with correct support for both Linux ABIs;
   do not unwind generally through Rust or replace terminal-handler dispatch.
6. The separately developed C++ transpiler owns the macOS route and may serve
   exotic targets; it is distinct from the existing C differential backend.
7. Prioritize x86_64 Linux -> AArch64 Linux delivery and execute ARM artifacts
   under QEMU as soon as they exist; retain the complete four-way matrix.
8. Select native output with `--target=aarch64` or `--target=x86_64`, defaulting
   to the compiler host architecture. Cross builds initially require explicit
   `--runtime-lib=FILE` and `--linker=PROGRAM`; never substitute host artifacts.
9. Keep these three options native-only. A linker is one executable or wrapper,
   not a shell command string; do not infer target artifacts from SDK variables,
   download tools or build a runtime implicitly.
10. Preserve future Yocto build/SDK integration: callers can supply target
    artifacts without an imposed installation layout, and sash command-resolution
    roots remain distinct from C-toolchain header/library sysroots.
11. Remove an existing native output immediately before linking, not before
    source validation or object generation. Require a newly produced static
    target ELF and remove failed linker output; report cleanup failures.

---

Decided by DG on 2026-11-05:

> yes to public rustix and syscall shim; record and present the next question

This settles the runtime's syscall-layer architecture. The layer and
fresh-clone build repair were implemented on 2026-11-11 (journal 619).
The AArch64 runtime/jump component and native cross-emission are now
implemented and executed under QEMU (journals 689-690). The x86_64-hosted
AArch64 native/C spec gate is accepted too (journal 691). Journal 692 completes
the compiler-host matrix with native ARM hardware compiling for both targets.
All four combinations have full native/C execution evidence on
`aarch64-linux-cross`; main adoption is separate.

## Decision

Keep `sash-rt` a `#![no_std]`, no-libc runtime:

- Use rustix's public APIs where they meet the runtime's requirements,
  including its existing allocation discipline.
- Put Linux calls unavailable through those APIs behind one project-owned
  Rust syscall shim. Architecture-specific syscall numbers, register
  conventions and raw-result handling belong at that boundary, not in
  independent copies throughout the runtime.
- Stop depending on `rustix::runtime`, including its deliberately mangled
  replacements. An exact old-version pin is not the architectural remedy.
- Do not add vendored nolibc or adopt musl/libc startup as the solution to
  this problem. Retain the existing native startup and no-libc model.

This is the policy for the whole runtime, not an exemption applying only to
the three calls that first exposed the dependency problem. Migration can be
staged, but existing hand-written syscall sites must be accounted for under
the same public-API/shim split.

The syscall-layer change preserves the language and runtime contracts:
forked-child initialization, descriptor ownership, errno reporting,
program replacement, process exit and DD#128 handler routing. Changing
which binding issues a syscall is not permission to change those semantics.

## Target split

DG clarified the portability boundary before choosing the layer:

> mac os will be handled by a C++ transpiler being simultaneously developed.
> it could also be used for any exotic target.

Native `sash-rt` therefore need not acquire macOS support to satisfy the
project's macOS target. The separately developed C++ transpiler owns that
path and is also an option for exotic targets.

DG confirmed the **native Linux output targets** on 2026-11-10
(journal 612):

> yes to x86-64 and AArch64

The native compiler/runtime therefore commits to **x86_64 and AArch64**,
including Raspberry Pi systems running 64-bit Linux. A 32-bit ARM system
is not an AArch64 target. Other architectures are outside this native
commitment; the C++ transpiler remains a possible route for them, not a
claim that its platform support has already been implemented or verified.

Both native targets must preserve the same language and runtime contracts.
The shared syscall boundary must account for both architectures' actual
ABIs; an x86-specific implementation cannot be treated as portable merely
because an AArch64 startup routine exists.

The original commitment was not itself evidence of working support. The
x86_64-hosted AArch64 native/C gate now supplies end-to-end target evidence
(journal 691), and native ARM hardware supplies both ARM-hosted full gates
(journal 692). The syscall
shim now has implementations compiled to objects for both architectures.
The later runtime work supplies and executes AArch64 jump support. Native
codegen now selects the explicit target ISA, with real x86_64-to-AArch64 CLI
execution recorded in journal 690. No AArch64 execution is claimed by the
earlier syscall-layer repair itself.

The existing `--emit-c` differential backend is not the separate C++
transpiler and is not retired by this decision.

## Native compiler hosts and cross-compilation

DG confirmed the compiler-host and cross-compilation scope on 2026-11-10
(journal 614):

> yes to x86-64 and AArch64 and each to the other

Support **x86_64 Linux and AArch64 Linux as compiler hosts**, each able
to produce either native Linux output target. The required matrix is:

| Compiler host | x86_64 Linux output | AArch64 Linux output |
|---|---|---|
| x86_64 Linux | same-architecture compilation | cross-compilation |
| AArch64 Linux | cross-compilation | same-architecture compilation |

This includes compiling directly on a 64-bit Linux Pi/ARM server and
cross-compiling in both directions. There is no x86-only compiler-host
restriction or one-way cross-compilation restriction. Other host operating
systems and architectures are outside this commitment; the C++ target
route does not by itself establish native compiler-host support.

The compiler must select the output ISA, compatible ABI/settings, runtime
archive and linker independently of its own architecture. The regex
validator linked into the compiler is built for the compiler's own
architecture; the runtime linked into generated programs is built for
their target. Existing `--sysroot` command resolution does not select
the machine-code target.

The complete matrix now has native/C execution acceptance (journal 692):
x86_64 same-target locally, x86_64-to-AArch64 under QEMU, and native AArch64
hardware compiling for itself and for an x86_64 execution host. Compiler CLI
fault/default checks run in the compiler kernel and are labeled separately
from output-target execution. The journal records the harness snapshots;
this is not a claim that the two ARM-hosted full sweeps completed under QEMU.
Providing C compilers/linkers alone does not supply
Cranelift target selection or a matching Rust/C runtime archive. The
discussion considered user-provided toolchains, but the 2026-11-10 ruling
selected no toolchain-distribution or runtime-packaging mechanism, new flag
spelling, target default or delivery order. The subsequent delivery priority
and initial CLI contract are recorded below. The runtime implementation
extends the existing project-owned jump provider; the completed target and
compiler-host gates retain separately identified evidence.

### AArch64-first delivery and QEMU, 2026-11-28

DG now prioritizes **x86_64 Linux -> AArch64 Linux**, clarifying
"specifically linux on AArch64", and requests QEMU testing once ARM
executables exist. Start execution with the first linked target programs,
then establish the target spec gate; do not stop at assembly or an ELF header.
This stages the accepted matrix rather than dropping AArch64 compiler-host
support or reverse cross-compilation.

The [cross-compilation coordinator](../tasks/cross-compile-and-setjmp-on-mac.md)
now maps interface and environment readiness through runtime/jump support,
target-aware native emission/linking and QEMU-backed native/C conformance,
then the AArch64-host matrix. Target external commands and guest syscall/
fault evidence must be genuine, and target results must remain distinguishable
from host history. Journal 690 executes generated AArch64 branch/loop tracing,
including enabled and disabled controls. The accepted full target gate
(journal 691) now includes the complete native ARM trace-spec campaign.
Compiler-host CLI checks retain their separately identified execution context.

The initial roadmap recording was backlog prioritization, not an implementation
go or delivered ARM support. DG subsequently said **"begin"** and approved the
initial interface below, conditional on compatibility with a later Yocto goal.
That authorizes delivery work, not a claim that its execution gates have passed.

### Native CLI contract and Yocto compatibility, 2026-11-28

The AI proposed explicit target/tool/artifact selection, retaining ordinary
same-architecture defaults rather than inventing automatic discovery or an
installation layout. DG directed:

> a later goal is to use sash from yocto - use the recommendations if they
> are consonant with that goal

The explicit interface is consonant with Yocto's separation of build/SDK-host
tools from target artifacts. The first native contract is:

| Option | Contract |
|---|---|
| `--target=aarch64` or `--target=x86_64` | Linux is implicit. Omission selects the architecture of the running compiler executable, not the machine that built it. Other target descriptions are rejected. |
| `--runtime-lib=FILE` | Select the target runtime archive explicitly. Same-architecture builds retain the existing build-checkout default when omitted; cross builds require this option. |
| `--linker=PROGRAM` | Select one GNU-ld-compatible executable or wrapper, by path or normal PATH lookup. Same-architecture builds retain `ld` when omitted; cross builds require this option. |

Explicit options take precedence over those same-architecture defaults.
There is no implicit `LD`, `CC`, `SASH_RT_LIB` or SDK-variable interpretation
in this native selection contract. The spec harness's existing `SASH_RT_LIB`
input remains a harness concern; it is not silently redefined as a compiler
option. Missing tools, unsupported targets and incompatible artifacts fail
explicitly, without reporting a successful host fallback.

These three options are **native-binary options**. Reject their combination
with `--emit-c`, `--emit-ir`, `--manifest` or `--extract` rather than silently
ignore them. `--emit-c` remains target-neutral text; the C compiler and runtime
used to link it select its target. This does not settle the independently owned
C-oracle libc/pthread link policy.

`--sysroot` keeps its existing external-command-resolution meaning. It does
not select an ISA, a runtime archive, a C header/library sysroot, or an emulator.
An SDK sysroot need not contain an image's executable commands and must not
be substituted automatically for that command root.

Yocto's SDK environment supplies `LD` as a tool **plus arguments**, including
its C-toolchain sysroot. `--linker` does not shell-evaluate that string. A
caller-supplied executable wrapper can preserve the required SDK linker
arguments and forward sash's argument vector. This also permits SDK relocation
without embedding a particular installation prefix in sash. Target runtime
builds must use the target Rust/C ABI; the compiler's own regex library must
use the ABI of the compiler executable.

The interface does not download tools, build a runtime on demand, bundle a
toolchain or choose an installed runtime-directory layout. These restrictions
keep provisioning explicit for reproducible external build systems.
[Yocto recipe/SDK integration](../tasks/yocto-cross-compilation-integration.md)
is a later delivery owner, not claimed working from this compatibility review.
The [interface owner](../tasks/native-cross-compilation-interface.md) is complete
as a decision; [native codegen/linking](../tasks/native-cross-codegen-linking.md)
records implementation and real target execution.

### Native output failure boundary, 2026-11-28

DG selected:

> Remove just before linking; source/validation errors preserve it.

Finish source checks, runtime validation, code generation and the temporary
object write before removing the previous destination. Then unlink an existing
regular file or symlink and invoke the linker with the requested final output
pathname. Do not write through a symlink or alter another hard-linked name;
refuse directories and other special-file destinations without deleting them.

A missing/unstartable linker, nonzero linker result, missing output or invalid
target/static ELF fails the build. Remove any failed file/symlink output.
The result must be a regular little-endian ELF64 `ET_EXEC` for the selected
architecture, with no dynamic loader/segment and a nonzero entry point.
Report removal failures rather than hiding them, including cleanup errors
alongside the original failure. A successful no-op linker cannot borrow an
old executable as evidence of success. This is not atomic publication or a
guarantee for concurrent writers to the same destination.
A valid output can remain if only subsequent temporary-object cleanup or
the completion message fails.

The installed GCC 9.4 comparison was stage-dependent: frontend failures and
unstarted/no-writing linkers retained old output, ordinary GNU ld errors removed
it, and even a successful no-op linker was trusted. GCC's behavior informed
the discussion; it does not define sash's output contract.

## Native regex recovery

DG separately selected the regex compiler's recovery mechanism on
2026-11-10 (journal 613):

> jump support for both

Retain the Plan 9 engine's regex-local `setjmp`/`longjmp` recovery and
provide ABI-correct jump support for **x86_64 and AArch64 Linux**.
Rewriting the shared regex compiler to propagate ordinary error returns
was the alternative, not the selected approach. Keeping jumps retains
its existing error-control structure at the cost of per-architecture
recovery support.

The jump must return to a live recovery point inside regex compilation,
preserving cleanup and the failure result delivered to the caller.
Jump-buffer layout, saved registers/stack, C declarations and build
selection must agree for each target. This does not introduce general
nonlocal unwinding through Rust or replace DD128's terminal-handler
dispatch.

The choice retains the no-libc runtime model. It does not select a
particular implementation provider, adopt musl/libc startup, change the
regex engine/dialect, or choose a compiled-regex cache or new public ABI.

Recovery and reporting remain separate. Under DD132,
an invalid `r?` candidate must return quiet false; resource faults remain
fatal under DD130. Keeping the jump does not authorize an unconditional
diagnostic or process exit for every regex compilation failure. The
quiet predicate entry is implemented (journal 648); it does not claim
delivery of AArch64 jump support by that earlier predicate change.

This was accepted as an implementation direction, not delivered AArch64
support. DG's 2026-11-28 "begin" authorized implementation within the roadmap.
Journal 689 records the resulting runtime component: base-AAPCS64 save/restore,
paired C storage guards and real QEMU execution, including independent
register/stack, zero-result and regex-reclamation failure controls.

Shared Linux startup also reads the kernel auxiliary vector for
compiler-builtins' `getauxval` dependency and runs the linker's ordered
`.init_array` after heap initialization. This preserves the no-libc model
without disabling CPU-capability initialization or naming private
compiler-builtins constructors. Both CPU configurations execute the component;
this is not an instruction-level proof of every optional CPU feature.
The same component and ordinary x86 native/C gates pass. Journal 690 adds
real sash-generated ARM programs with dynamic arithmetic, EXIT/ERR and
enabled/disabled branch tracing. Journals 691-692 complete the full target
specs and AArch64 compiler-host obligations with separately identified runs.

## Why this syscall layer

The runtime previously used rustix's unsupported runtime interface for
`exit_group`, `kernel_fork` and `execve`. The fresh-resolution failure recorded on
2026-10-25 came from rustix 1.1.5 hiding that interface; local lockfiles
pinning 1.1.4 masked the failure.

The earlier recommendation was public rustix plus vendored Linux nolibc
for the missing calls. Its wide architecture coverage is less valuable
when the C++ path can cover exotic targets. A Rust shim avoids another
vendored C layer and C UAPI-header build dependency, at the cost of owning
the native architectures' ABI details.

Keeping rustix's working public bindings is about reusing those bindings,
not retaining its macOS backend for native sash. A nolibc-only runtime is
no longer excluded by macOS, but migrating all the working bindings is a
larger change. Adopting musl would additionally change startup and the
no-libc model. DG chose the public-rustix/Rust-shim boundary instead.

## Implementation and remaining questions

The 2026-11-11 implementation puts the unsupported fork, execve and
exit_group calls in `sash-rt/src/linux_syscalls.rs`, together with the
existing raw fcntl/dup2/close/getcwd/signal operations and signal restorer.
Architecture-specific registers, syscall numbers and negative-result
decoding are confined there. Linux ABI constants come from
`linux-raw-sys`; errors use public rustix `Errno`. Native startup remains
in `lib.rs`.

The former directory open/getdents64 assembly instead uses public rustix
`open` and allocation-free `RawDir`. Raw-fd helpers stay in the shim:
they must accept possibly closed descriptors and return kernel errors
without fabricating a valid `BorrowedFd` or `OwnedFd`. Public rustix's
allocating getcwd does not fit the runtime's fixed-buffer contract.
Directory selection and its separately owned failure-policy changes
were not redesigned by this migration.

`notes/tasks/bug-fresh-clone-rustix-runtime-private.md` is complete.
An isolated before build still failed on fresh rustix 1.1.6; the fixed
runtime and full workspace built with fresh locks, and the documented
`mk -p 1 build` succeeded. Existing native/C specs passed against that
fresh build, followed by the ordinary unit/static/full-spec/history gate.
Both shim variants were assembled and their object architectures checked;
that is component evidence, not an AArch64 runtime or cross-compiler.
Journal 619 records the commands, counts and preservation controls.

The 2026-11-28 native implementation moves target/artifact selection and
link ownership into `sash/src/native.rs`, passing an explicit Cranelift ISA
to native codegen. Both Linux backends are enabled. AArch64 uses PIC/GOT
object relocations because Cranelift 0.130's object emitter does not support
its non-PIC near relocations; linking still requires static `ET_EXEC`.
Every member of the nonempty, non-thin runtime archive is validated for the
target, including unused members. Exclusive same-directory temporary objects,
explicit spawn/write/cleanup errors and fresh output validation implement
the failure boundary above. Journal 690 records the real-CLI/QEMU evidence,
including the discovered GNU-ld success with a missing `_start` and entry zero.

DG separately chose tracked lockfiles and locked normal builds/tests on
2026-11-10 (journal 615). AGENTS.md defines that build policy, with
`notes/tasks/track-cargo-lockfiles.md` owning enforcement. It does not
replace this decision's public-API/shim repair: its compatibility control
must deliberately resolve fresh dependencies in an isolated source copy,
even once the ordinary build uses a checked-in lockfile.

`notes/tasks/cross-compile-and-setjmp-on-mac.md` records completed delivery
of the native host/target matrix and selected regex jump support through its
AArch64-first dependency roadmap. Journal 692 closes the matrix, preserving
ordinary history and identifying all four execution environments. DG's later
instruction to use native ARM hardware supersedes the queued ARM-host QEMU
sweeps; their interruption is not an accepted result.
[Interface/artifact selection](../tasks/native-cross-compilation-interface.md)
and the independent [C-oracle link policy](../tasks/c-backend-link-policy.md)
have distinct owners; the initial interface is now settled above. All existing
hand-written runtime syscall sites were accounted for in the repair rather than left
for a later migration. The cross-compilation implementation authorization was
DG's later 2026-11-28 "begin", not a consequence of the earlier syscall repair.
Yocto integration, installed artifact layout and the independent C-oracle
link policy are not supplied or selected by this completed matrix.

`notes/tasks/q-glob-semantics.md` records the completed DD131/DD132 trial
and acceptance, including quiet invalid-candidate reporting and the
distinction from fatal faults. Native cross-target jump support was delivered separately in journal 689;
its accepted mechanism was never trial-only.

The research and resolution are in `notes/tasks/q-runtime-syscall-layer.md`;
journals 572, 612, 613 and 614 record the layer, output targets, regex
recovery and compiler-host/cross-compilation matrix, respectively;
journal 619 records the syscall-layer implementation; journal 686 records
the AArch64-first priority and dependency roadmap; journals 689-690 record
the executed runtime and native-emission milestones; journals 691-692 record
the target gate and complete compiler-host matrix, including the distinct
full-run source snapshots.
