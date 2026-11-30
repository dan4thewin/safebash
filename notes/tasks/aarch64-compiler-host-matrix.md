title: "Complete the AArch64 Linux compiler-host and reverse-cross matrix"
status: done
priority: P2
kind: work
depends: [aarch64-qemu-spec-gate]
gates:
  - "An AArch64 Linux sash executable actually runs as the compiler and produces both AArch64 and x86_64 Linux outputs."
  - "Both outputs have the expected machine type and execute in their target environments with native/C contract evidence."
  - "All four DD129 host/target combinations have separately identified execution results before the coordinator closes."

# Complete the Linux compiler-host matrix

Follow the prioritized [x86_64 -> AArch64 delivery](cross-compile-and-setjmp-on-mac.md).
This task reuses the target gate's execution/accounting machinery; it is
not a prerequisite to the first-direction milestone.

Build and run sash on AArch64 Linux, under the established QEMU Linux
environment or actual AArch64 Linux hardware, and produce both supported
Linux targets. Cross-building the compiler on x86_64 is preparation, not
proof that its AArch64 executable works as a compiler.

The compiler's C regex validator follows the architecture of the sash
executable being built, not the architecture of the build-script process
or the selected program output. Keep target runtime archives/toolchains
distinct, and preserve both Cranelift output backends on both hosts.

Use the real AArch64 CLI, inspect each emitted machine type, and execute
AArch64 outputs in the target environment and reverse-cross x86_64 outputs
on an x86_64 Linux execution environment. Reuse the native/C target suite
and record build-host, compiler-host and output-target identities separately.
Include default/explicit target selection and wrong-artifact controls.

Close the coordinator only with evidence for x86_64 -> x86_64,
x86_64 -> AArch64, AArch64 -> AArch64 and AArch64 -> x86_64. First-direction
success must not become a permanent one-way restriction or a claim that
the full matrix has already passed.

## Completion, 2026-11-30

[Journal 692](../journal/692-aarch64-compiler-host-matrix.md) records the
actual ARM compiler's 240/27/20 Rust tests, both output-target component
runs, shared transport/refusal controls and compiler-kernel CLI checks.
The first-direction and ordinary full native/C gates pass at 13603.

DG's native Debian AArch64 VM now passes the complete same-target gate:
13590 passing checks and exactly 13 existing C skips, with all source/lock
identities preserved and actual ARM-built tools. Its fresh independent
history has 13603 first-ever IDs and no failures, flips or retirements.
The sweep takes 250 seconds; cold build, component tests and gate together
take 404 seconds. Full logs, xtraces, accounting and artifact identities
are retained.

The reverse full native/C gate now passes too: the native ARM compiler and
cross-toolchain produce x86_64 programs executed with their runtime fixtures
on the x86_64 controller. All 13603 checks have the same IDs/statuses as the
ordinary and native ARM gates, with 96 complete cohorts and 17600 acknowledged
ARM compiler requests. Compiler-local CLI checks remain on ARM. The sweep
takes 1246 seconds; the complete reverse run takes 1257 seconds. Source,
lockfiles, tools, history isolation and clean shutdown are independently
verified; complete evidence from both endpoints is archived and byte-checked.

All four DD129 matrix cells therefore have full native/C acceptance.
DG directed the remaining work to the native ARM VM and asked to stop
nonessential QEMU. The actual controller, guest and queue are stopped;
81 completed cohorts remain evidence of an interrupted run, not acceptance.
The private SSH transport is session evidence, not a shipped interface.
Journal 692 distinguishes the accepted first-direction QEMU harness snapshot
from the later four-file harness/fixture changes and records their controls.
This closes the matrix on `aarch64-linux-cross`, without adopting it onto main
or claiming full ARM-host QEMU sweeps.
