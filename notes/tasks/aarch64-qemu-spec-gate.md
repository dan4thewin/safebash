title: "Gate AArch64 Linux native and C output under QEMU"
status: done
priority: P1
kind: work
depends: [native-cross-codegen-linking]
gates:
  - "A target gate compiles through the real host CLI, executes AArch64 native/C outputs under QEMU and fails on mismatches."
  - "Startup/trace, regex recovery, process/descriptor/handler behavior and actual guest fault paths are asserted."
  - "Target result identity, baseline bootstrap, counts, skips and regression comparisons cannot overwrite or impersonate host evidence."

# QEMU-backed AArch64 Linux spec gate

## Delivered, 2026-11-29

The full x86_64-hosted target gate is accepted in `aarch64-d8tudfgv`:
13586 passing checks, the exact 13 existing C skips and 35 predicted
recoveries, with no new IDs or retirements. It completes all 96 file/mode
cohorts and acknowledges 17597 compiler requests. The 226 compiler-host
CLI checks are identified separately from ARM execution. Guest shutdown,
owned-helper cleanup and unchanged-input checks pass.

Ordinary preservation also passes, and target execution leaves its history
and status file unchanged. [Journal 691](../journal/691-aarch64-qemu-spec-gate.md)
records the failed attempts, fixture repairs, independent controls, focused
runs and final accepted row blocks. The [QEMU guide](../../docs/QEMU.md)
documents the explicit profile and reproduction commands.

The [compiler-host matrix](aarch64-compiler-host-matrix.md) remains open;
this first-direction milestone does not claim all four combinations.

## Requirements and placement

Complete the first x86_64 Linux -> AArch64 Linux milestone from the
[roadmap](cross-compile-and-setjmp-on-mac.md). The preceding codegen/link
task already executes its first target programs; do not delay all QEMU
testing until this larger harness adaptation is finished.

Extend the existing `spec/common.sh`, `spec/run.sh` and gate/build entry
points rather than create a competing end-to-end suite. Before this work the
harness chose one runtime, called host `gcc`, directly ran outputs and
recorded backend-only IDs in root `spec.db`. Account for every direct
compile/link/execute site, not just `run_sash`'s common path.

DG selected scratch-only sharing on 2026-11-28: one networkless system
guest per serialized sweep may share a dedicated disposable test workspace
read/write. Do not export the checkout, home directory or general host
temporary directory. Preserve real filesystem metadata and use the intended
test identity in the guest; silently mapped permission changes are not
equivalent fixture behavior.

The private userspace proof now passes on cortex-a57: native and emitted-C
ARM executables produce exact stdout and status 7; target strace injects
write EIO; GNU tools and Python run in the guest. Unprivileged passthrough
9p preserves the host test uid/gid and actual mode changes. The full
userspace initramfs needs more than the component launcher's 512 MiB guest;
the proof uses 1 GiB. No checkout/home export or host mount was introduced.

The same proof establishes a harness-placement constraint: a host writer's
bytes remain unread while the guest reader of the shared FIFO times out;
putting both endpoints in the guest succeeds. Shared filesystem names do
not provide shared kernel pipe state. DG selected guest-resident spec shells
and runtime fixtures, with host compilation through a narrow request bridge.
Keep FIFO, process, descriptor, clock and permission tests in the guest;
compiler-host defaults and compiler-side fault/limit checks must retain
their actual host context and be identified separately from ARM execution.

The implementation will keep nested compilation on the intended compiler
host through a narrow compile-file request channel. The tour's generated
helpers invoke sash before executing a snippet, and `54.1` executes
sash-expand as a target external: neither is covered by prefixing only the
usual `run_sash` execution. Other direct runs, host-clock comparisons and
fixed temporary fixture paths also need explicit target handling.

Keep the compiler and its helpers on the intended compiler host; select
target flags, matching target C compiler/runtime and QEMU execution for
generated programs. Use target external commands and prove nested exec
does not accidentally run host `/bin` programs. `--sysroot` is a compile-time
resolution aid, not runtime isolation.

Required coverage includes argv/environment/startup, arithmetic and
collections, captures/readers, fork/exec/pipelines/wait, redirects,
EXIT/ERR/signals, and regex valid/invalid/repeated recovery. In particular,
inherit the full ARM trace-spec campaign from
[the completed startup repair](bug-aarch64-trace-init-missing.md):
compile with `--trace`, prove enabled branch output, and prove disabled
tracing stays silent. Journal 690 now proves those outcomes on a generated
dynamic-loop/branch program on two QEMU CPUs; it does not claim the entire
trace file ran. Preserve that positive control while extending the suite.
Do not replace target execution with a source-text assertion.

Use the [QEMU environment](aarch64-toolchain-qemu.md) for guest syscall/
fault evidence. Host strace around a user-mode emulator measures emulator
syscalls, not the guest injection point. Recheck ARM syscall names/numbers
and restart counts; apply limits/injection to the program, not the compiler
or an unrelated emulator allocation. Run kernel-dependent controls in a
valid guest environment instead of silently skipping them.

The implementation uses isolated, context-labeled target history and keeps
ordinary x86 results and managed status output intact. The shared gate now
tests its actual comparison queries against an independent in-memory
regression/recovery/new-ID fixture. Historical first/current differences
are informational: zero is legitimate for a new target history, not a reason
to fabricate prior ARM results or disable comparison.

Predict actual per-target totals and every justified skip. Preserve global
spec IDs, plan checks, retirement caps, previous-row comparisons and failure
exit behavior. Prove the gate fails for a wrong-architecture executable, a
missing runner/tool, a failed program and an omitted check. Record exact
compiler/runtime/environment identities and serialized, bounded commands.
Do not call an unrun or unsupported cohort passing.

## Implementation progress, 2026-11-29

The scratch-only bridge, exact descriptor/byte transport, per-file cohorts,
isolated accounting and infrastructure-failure controls are implemented.
The first full target attempt was cancelled before import after three
`commands.sh` assertions exposed x86-only `dup2` injection selectors.
AArch64 uses `dup3` for the tested distinct-fd operation; strace accepted
the old selector but never injected it. The shared harness now selects the
executing kernel's duplication syscall without changing logical diagnostics
or weakening count/output assertions.

The same attempt found three retired-switch rejection tests intercepted by
bridge policy. Those known switches now reach the compiler, and the existing
assertions require its specific refusal and converter advice. Actual guest
transport controls pass in both backends, including successful ARM duplication,
injected EIO before exec, and all three genuine compiler refusals. Separate
normal/fault traces retain the exact single-duplication control.

The four affected spec files now pass under ARM in both modes: 780 checks,
777 passing and the three existing C skips, with 1103 acknowledged compiler
requests and clean final acceptance. `errtry.35` preserves its exact five
duplication calls, three fd-1 results and fifth-call EIO assertion.
The full retry completed and imported target rows 1-13599, with 35 failing
checks and the exact 13 existing skips. Counts, plans and comparison controls
passed, but the run was not accepted. Both modes' actual xtraces identified
missing guest hostname/regex helper, unrepresented `/dev/null` metadata,
ambient HOME assumptions, open/openat selectors, and timestamp truncation;
C additionally exposed compilation under the runtime-only invalid TMPDIR.

The confirmed repairs are implemented. Precision-sensitive fixtures use
guest-local tmpfs and assert their actual timestamps, including the
otherwise-vacuous `ft.5`. Host-seeded nanosecond controls prove both ARM
backends compare precise times correctly. The shared compiler transport and
all spec IDs/plans remain unchanged. The additional C-client framing defect
is reproduced and fixed; actual ARM transport/openat and malformed-status
controls pass. Journal 691 records their evidence.

The ordinary gate caught and the AI fixed unnecessary command-head quotes
in the new FIFO fixture (SB5096 shadowed SB5095). Both full error-spec files
then passed. The complete ordinary recovery gate passes rows 7746362-7759960:
13586 passing, the exact 13 existing skips, two predicted recoveries and no
new IDs or retirements.

The eight affected ARM files now pass too: run `aarch64-yfvf8jlk` accepts
4302 checks, 2151 per backend, with no skips and 5537 acknowledged requests.
Both guest xtraces establish precise filetest inputs before the expected
comparisons; shutdown and unchanged-input checks pass.

The final full target run then passes rows 13600-27198 with the predicted
NEW=0, FLIPS=35, RETIRED=0 and TOTAL=13599. Ordinary history stays at 7759960
and its status file is unchanged. Neither focused runs nor synthetic
controls import history.
