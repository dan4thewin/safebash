title: "Stage the --trace runtime in ARM QEMU campaigns"
status: done
priority: P3
kind: chore
depends:
  - DD138-trace-runtime-and-nb
gates:
  - "the QEMU spec gate stages explicitly supplied ordinary and trace archives for spec/trace.sh"
  - "aarch64-runtime-check links the ABI control against the trace archive"
  - "guest compiler and target trace inputs are verified, guest-local and read-only"
  - "actual ARM compiler default selection chooses ordinary or trace runtime without overrides"

# The trace archive under QEMU

[DD#138](../decisions/DD138-trace-runtime-and-nb.md) adds a second
runtime archive, `sash-rt/target/trace/release/libsash_rt.a`, which
`--trace` links by default. The ordinary gate builds it (`mk build`), and
the runtime ABI control now links it to prove its startup step runs.

Completed with main adoption, 2026-12-10. The adapter stages separate
ordinary/trace target archives and, for guest-hosted compilation, the
compiler-host pair. Parsed `--trace` chooses the target trace archive;
ordinary native/C requests retain the ordinary one. Compiler inputs include
all four archive hashes. Guest startup copies and binds them read-only from
guest-local storage, and supplies both compiled-in default runtime paths.
Archives are supplied artifacts, not implicitly rebuilt by the runner.

Fresh trace/regex specs pass 662 checks with the x86 compiler targeting ARM;
the actual ARM compiler passes all 20 trace checks. The default-runtime
control verifies the four mounts, actual archive opens without overrides,
static output execution and NB records. Independent metadata-corruption
controls refuse each copied trace archive while preserving selected inputs.
The trace-linked runtime ABI/startup/regex control passes on both cortex-a57
and max, including actual injected allocation failure and wrong-output
controls. This is a bounded trace extension, not a new full matrix or
hardware sweep.

The first ARM-hosted trace run exposed `nb.13`'s unsupported assumption that
parent fork logging always precedes child exec logging. The assertion now
allows either order within each launch pair while preserving exact records,
reap order and final status; runtime synchronization and behavior are unchanged.
See [journal 694](../journal/694-main-ir-and-trace-adoption.md).
