title: "Stage the --trace runtime in ARM QEMU campaigns"
status: open
priority: P3
kind: chore
depends:
  - DD138-trace-runtime-and-nb
gates:
  - "the QEMU spec gate builds and stages the trace archive for spec/trace.sh"
  - "aarch64-runtime-check links the ABI control against the trace archive"

# The trace archive under QEMU

Trial [DD#138](../decisions/DD138-trace-runtime-and-nb.md) adds a second
runtime archive, `sash-rt/target/trace/release/libsash_rt.a`, which
`--trace` links by default. The ordinary gate builds it (`mk build`), and
the runtime ABI control now links it to prove its startup step runs.

The ARM QEMU spec gate (`contrib/qemu-spec*.py`) stages only the ordinary
archive, so `spec/trace.sh` would find no trace runtime there.
`contrib/aarch64-runtime-check.sh` takes an explicit runtime archive; it
must be given the trace archive, and its guest run of
`runtime-abi-test.sh` now opens fd 99. Neither campaign has been rerun since
this change; no fresh ARM/QEMU work was authorized with it.
