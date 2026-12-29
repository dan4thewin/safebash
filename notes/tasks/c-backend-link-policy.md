title: "Decide the existing C differential backend's link isolation"
status: open
priority: P3
kind: question
component: [spec, sash]
rc: post
depends: []
gates:
  - "The intended libc/default-library boundary and any need for pthread linkage are measured and explicitly decided."
  - "The decision distinguishes the existing C oracle from native no-libc output and the separate C++ transpiler."

# Existing C differential backend link policy

Split from the [native cross-compilation coordinator](cross-compile-and-setjmp-on-mac.md)
so its pre-existing policy question does not block first AArch64 delivery.
DD129 settles the native no-libc runtime, not this C-link-command choice.

At `4a3286cb`, `spec/common.sh:189-190` invokes `gcc -nostartfiles -static
-fno-stack-protector` with `libsash_rt.a` and `-lpthread`. Investigate the
actual resolved symbols and default libraries on the supported targets.
Present whether the oracle should use `-nostdlib` to expose accidental libc
references like native linking, and whether explicit pthread linkage is
needed, with consequences for generated C and toolchain-provided helpers.

No alternative is selected by filing this task. Target-aware C compiler/
runtime selection belongs to the ARM spec gate and need not await a broader
link-policy change. Conversely, target failures must not be hidden with
additional libraries merely to get a green ARM run.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: no decision is recorded. status.md:868, DD129:379 and
q-runtime-syscall-layer:276 still treat it as independently owned, and its
coordinator cross-compile-and-setjmp-on-mac is done. The C-oracle link is now
spec/common.sh:197-198 (cited :189-190), still `gcc -nostartfiles -static
-fno-stack-protector … "$SASH_RT_LIB" -lpthread`. Other link sites a decision
must cover: contrib/qemu-spec.py:35-38 (its CC_FLAGS allowlist includes
-lpthread), contrib/qemu-spec-check.py:387 (links its C control without
-lpthread) and contrib/rt-coverage.sh:122 (already -nostdlib).
