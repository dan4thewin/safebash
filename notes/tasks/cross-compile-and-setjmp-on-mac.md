title: "AArch64-first native Linux cross-compilation"
status: done
priority: P1
kind: work
depends: [aarch64-compiler-host-matrix]
gates:
  - "The x86_64 Linux CLI produces AArch64 Linux executables, with QEMU execution starting at the first linked programs."
  - "Target-aware native/C specs and runtime/startup/regex execution gates pass without overwriting host results."
  - "Both Linux compiler hosts produce and execute both output targets before the complete matrix is called delivered."

# AArch64-first native Linux cross-compilation

## Delivery priority, 2026-11-28

DG prioritizes **x86_64 Linux -> AArch64 Linux**, specifically Linux on
AArch64, and requires **QEMU testing as soon as ARM executables exist**.
This is the first delivery milestone, not a narrowing of DD129's four-way
matrix. This record coordinates the work; its dependency represents full
matrix completion, not a prerequisite to starting its ready children.

| Owner | Priority | Prerequisites | Delivers |
|---|---|---|---|
| [Native cross-compilation interface](native-cross-compilation-interface.md) | P1 | None | DG-approved target/default and artifact/tool selection contract |
| [AArch64 toolchain and QEMU](aarch64-toolchain-qemu.md) | P1 | None | Reproducible build and target-execution environment |
| [AArch64 runtime and regex jumps](aarch64-runtime-jump-support.md) | P1 | Toolchain/QEMU; completed syscall repair | Target runtime archive and executed ABI/recovery controls |
| [Native cross codegen and linking](native-cross-codegen-linking.md) | P1 | Interface; target runtime | Real x86_64 CLI -> AArch64 ELF -> QEMU execution |
| [AArch64 QEMU spec gate](aarch64-qemu-spec-gate.md) | P1 | Cross codegen/linking | Repeatable target native/C conformance gate |
| [AArch64 compiler-host matrix](aarch64-compiler-host-matrix.md) | P2 | Target spec gate | AArch64-host same-target and reverse-direction proof |

The interface decision is complete (DD129, journal 687), as is toolchain/QEMU
readiness (journal 688): an independent static ARM ELF runs with exact
output/status controls and actual guest strace fault injection. The complete
runtime and regex-jump component is now implemented and QEMU-executed too
(journal 689), including no-libc auxiliary-vector/initializer support and
independent ABI/recovery failure controls.
Native cross-emission now joins their results (journal 690): the real x86_64
CLI selects the ARM ISA/runtime/linker and its programs execute dynamic
arithmetic, both terminal handlers and enabled/disabled tracing on two QEMU
CPUs. The full native/C target gate now passes too (journal 691), with
guest-local runtime fixtures, scratch-only compiler transport and preserved
ordinary history. AArch64 compiler-host work reuses that gate (journal 692).
The actual ARM compiler passes its component tests and both full output-target
gates: native ARM hardware compiles for itself and cross-compiles for an
x86_64 execution host. All four matrix cells have native/C acceptance at
13603 checks each, with exactly 13 existing C skips and no failures.
Journal 692 records the source-snapshot qualifications and complete evidence.
DG directed the last two cells to native hardware; the interrupted ARM-local
QEMU run is preserved, not represented as a completed sweep.

The existing [C-oracle link-policy question](c-backend-link-policy.md)
is now a separate P3 owner, not an ARM prerequisite. Neither the separate
C++ project, lockfile enforcement nor fresh coverage work is on this
delivery path. DG subsequently authorized implementation with **"begin"**.
The initial explicit CLI contract is recorded below; provider/provisioning
choices follow the ordinary decision-authority rule. Work is on
`aarch64-linux-cross`, not adopted onto main.

## Scope settled by DD129

On 2026-11-05 DG assigned macOS to the separately developed C++ transpiler,
which can also cover exotic targets. A native macOS runtime/Mach-O port is
no longer the goal of this task. The filename is retained for existing links.

On 2026-11-10 DG confirmed **x86-64 and AArch64** as the native Linux
output targets, including Raspberry Pi systems running 64-bit Linux.
32-bit ARM and other architectures are outside that native commitment.
The separate C++ path is an option, not verified support or a new
implementation claim about that project.

Public rustix plus the shared Linux Rust syscall shim and the native
architecture set are now settled. This task owns their end-to-end target
delivery, not another vote on which native architectures to support.

DG subsequently chose **"jump support for both"** native targets
(DD129, journal 613). Retain the regex compiler's `setjmp`/`longjmp`
recovery and provide ABI-correct x86_64/AArch64 implementations, rather
than refactor the shared parser to ordinary error propagation. No
particular jump-code provider or new public ABI was selected; the
no-libc runtime and existing engine/dialect stay.

DG then confirmed **"x86-64 and AArch64 and each to the other"**
(DD129, journal 614). Both Linux architectures are compiler hosts, and
each must emit both Linux targets: same-architecture compilation on each
host plus cross-compilation in both directions. This is no longer an
unanswered host/matrix choice. Journal 692 now records working support in
all four combinations.
Other host operating systems and architectures are outside this commitment.

DG approved `--target=aarch64|x86_64` with the compiler-host default,
`--runtime-lib=FILE` and `--linker=PROGRAM`, conditional on the later Yocto
goal. Cross builds initially require the latter two explicitly; native-only
options reject with artifact-only modes. DD129 supplies the full contract,
including the SDK linker-wrapper and distinct sysroot boundaries.
[Yocto recipe/SDK integration](yocto-cross-compilation-integration.md) is a
follow-on owner, not a prerequisite or a claim of delivered integration.

The 2026-11-11 repair of `bug-fresh-clone-rustix-runtime-private`
implemented the shared Linux syscall layer and migrated all existing
raw syscall sites (journal 619). Its syscall module assembled for both
architectures, and fresh x86_64 runtime/workspace builds and native/C
gates passed. That is not an AArch64 runtime or compiler-host execution
result. The later runtime/native milestones implement the jump assembly
and target-selection plumbing. The inventory below retains their original
seams; the target suite and compiler-host matrix are now complete.
No cross C toolchain or emulator was added by the earlier build repair.

## Historical inventory

The following two numbered sections were recorded on 2026-10-26, following
DG's original 2026-09-16 macOS build report. Their line numbers and counts are historical;
re-measure the selected sites before implementing. Narrow source inspection
at `d9332af1`, before that repair, confirmed the architecture seams:
AArch64 `_start` at `sash-rt/src/lib.rs:1650-1669`, ungated x86 registers in
`sash_fcntl_dupfd_cloexec` at 213-229, unconditional `setjmp.S` compilation
at `sash-rt/build.rs:24`, and host-ISA selection at
`sash/src/codegen/entry.rs:112`. No cross-target build or execution was run.

### 1. `sash-rt/csrc/setjmp.S` is unguarded x86_64 ELF assembly

43 lines of AT&T x86_64, fed unconditionally to `cc::Build` by
`sash-rt/build.rs:24`. It contains **no `#if`, no `__aarch64__`, no
`__APPLE__`** — zero guards (verified).

The original Mac failure had two independent causes:

- **Apple Silicon is aarch64.** The file is `mov %rbx, (%rdi)` and
  friends; there is no aarch64 variant to select.
- **Mach-O mangles C symbols with a leading underscore.** The file
  exports `_setjmp`, `setjmp`, `longjmp`, `__longjmp_chk`. On Mach-O the
  C function `setjmp` is the symbol `_setjmp`, so the current
  `_setjmp:`/`setjmp:` pair aliases the wrong thing and `longjmp`
  resolves to nothing.

**This is an inconsistency inside `sash-rt`, not just a missing port.**
`sash-rt/src/lib.rs:1591` carries a complete
`#[cfg(target_arch = "aarch64")]` `_start`, written deliberately — the
comment at 1553 records a real bug where the x86_64 and aarch64 init
paths drifted. So `_start` treats aarch64 as a supported target, while
`setjmp.S` assumes x86_64. So do eight x86_64 syscall blocks in the
Rust half, which no `cfg` gates (found 2026-10-26; listed in
q-runtime-syscall-layer.md). Whichever way that is resolved, the runtime
should agree with itself.

Note the aarch64 `_start` uses `:lo12:` relocation syntax, which is
**ELF**. Mach-O spells the same thing `@PAGEOFF`. So aarch64 support
today means aarch64 *Linux*, not macOS.

Who needs it: `setjmp`/`longjmp` is the Plan 9 `regcomp` error-recovery
path, reached from `regcomp.c`. `q-runtime-syscall-layer.md` preserves
the historical alternatives. DD129 now selects jump support for both
native architectures; the ordinary-return rewrite was not selected.

### 2. Native cross-compilation needs an explicit target seam

`setjmp.S` is the first thing that breaks, but fixing it alone would not
produce a working cross compile:

| site | what it hardcodes |
|---|---|
| `codegen/entry.rs:130` | `cranelift_native::builder()` — the **host** ISA. No target triple is ever consulted. |
| `sash/src/` (41 sites) | `CallConv::SystemV`. Apple aarch64 wants `CallConv::AppleAarch64`. |
| `sash/src/lib.rs:1005` | `Command::new("ld")` with `-static` — GNU ld, static ELF. Mach-O has no static-binary equivalent. |
| `codegen/entry.rs` | `embed_sash_source` writes a `.sash_source` **ELF section**. |

That inventory describes host-ISA emission and static ELF linking, not a
complete cross-compilation interface. The initial x86_64-to-AArch64
proposal does not limit the now-selected matrix: DD129 requires both
Linux compiler hosts and both cross directions. The existence of both
`_start`s alone does not establish support. The Mach-O-specific work in
the table is historical research, not required by DD129's target split.

## Cross-target plumbing inventory

Source inspection at `4a3286cb` on 2026-11-28 identified the following seams.
The host-ISA and fixed-linker/archive items are implemented in journal 690;
the spec harness follows in journal 691. This retains the original inventory.

- `sash/src/codegen/entry.rs:110-117` selects the host ISA through
  `cranelift_native::builder`. `sash/Cargo.toml:7-13` does not explicitly
  enable both target backends; verify effective features and provide both.
  Select compatible ISA/settings and calling conventions, not host CPU
  assumptions. A `SystemV` name alone is not evidence of an AArch64 bug.
- `sash/src/lib.rs:1064-1090` hardcodes `ld` and the sibling
  `sash-rt/target/release/libsash_rt.a`. Select a target-appropriate
  linker and runtime archive. That archive contains Rust plus the C
  regex engine/jump assembly and must be built for the output target.
- The runtime's formerly unconditional x86 assembly is repaired in journal
  689. Target-selected assembly and paired `<setjmp.h>` storage guards now
  agree, and the complete runtime executes under ARM Linux.
- `sash/build.rs:19-27` builds the compiler's regex validator separately.
  Keep that library built for the compiler's own architecture, distinct
  from the generated program's target runtime.
- The completed [sysroot owner](dd23-sysroot.md) supplies external-command
  resolution against a target filesystem, not an ISA selector or execution
  environment. Target external programs must actually run in target tests.
- `spec/common.sh:24-25,154-205` selects one archive, invokes `gcc` for C
  and directly executes generated programs. `spec/run.sh:27-44` uses
  repository-root `spec.db`; result IDs distinguish backends, not targets.
  The target gate must adapt compilation, execution and accounting together.

The initial interface now takes an explicitly supplied target linker/runtime
for cross builds. Those inputs do not replace Cranelift target selection
or the target runtime build. A target runtime may be built separately or
supplied prebuilt; no installed-layout or bundled-toolchain policy is selected.
The matrix calls for shared target-selection machinery, not a separate
implementation for each direction. No cross build or execution
accompanied this inspection.

## Independent follow-on work

The interface, guest readiness, existing jump provider, native emission/linking,
target-suite accounting and compiler-host provisioning/execution are complete.
The matrix closes on `aarch64-linux-cross`; main remains unchanged.
The public QEMU adapter retains all three placements, with actual controls
and focused execution. The full ARM-host gates use native hardware and a
private session-only transport, not a newly shipped SSH interface.

This delivery does not choose an installed artifact layout, implement Yocto
integration, enforce the separate lockfile policy or settle the C-oracle
link-policy question. Those independent owners remain outside this task.

## Required regex jump support

Select the appropriate implementation when building for each native
target. The jump buffer, saved registers/stack, C declarations and
exported symbols must agree with the actual ABI and compiler assumptions.
Keep recovery inside the live regex compiler invocation; this is not
general unwinding through Rust or a new EXIT/ERR transfer mechanism.

Prove ordinary and jumped returns on each target, including required
state preservation, partial-program cleanup and a later successful
compilation after a failed one. Preserve compile-time pattern diagnostics
and the shared engine's accepted language. An assembled object alone
cannot establish that recovery works; use target execution and negative
controls.

DD131/DD132 are accepted and implemented; `q-glob-semantics` records the
completed trial. Quiet invalid `r?` reporting was delivered in journal 648.
Preserve that quiet false result, successful later validation and fatal
resource faults while porting the jump. The old reporting repair is not an
outstanding ARM prerequisite. Do not select a regex cache or change result
kinds as a side effect of the jump port.

Journal 613 records the selection and narrow current-source confirmation.
No implementation or cross-target execution accompanied the ruling.

## Gate

Any change here must keep `mk test` and the spec sweep green on x86_64
Linux, using the ordinary predicted `mk gate`. First-direction completion
requires the QEMU target gate. Generated ARM branch/loop tracing now executes
with enabled/disabled controls (journal 690); the target gate also passes
the complete trace-spec campaign from
[shared startup/trace repair](bug-aarch64-trace-init-missing.md) (journal 691).
Do not substitute assembly review or reopen the fixed
source bug. End-to-end matrix completion requires the real compiler CLI
executing on each compiler architecture and producing programs for both
targets from each host. Verify the emitted architecture and execute the
generated programs in the appropriate target environment, recording
compiler/runtime identities and the execution environment. Merely
cross-building the compiler, assembling an object or retaining an
`_start` arm does not prove the full matrix.

Preserve native/C behavior on both targets and the language/runtime
contracts in all four combinations. Distinguish implemented coverage
from remaining delivery work in every handoff. Journal 614 records the
matrix ruling, not completion of these gates.

`sash-rt` is a **separate cargo workspace** — build it with
`(cd sash-rt && cargo build --release)`, not `cargo build -p sash-rt`.
