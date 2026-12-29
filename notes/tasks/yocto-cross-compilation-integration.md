title: "Integrate sash cross-compilation with Yocto recipes and SDKs"
status: open
priority: P2
kind: tooling
component: [repo, sash]
rc: post
depends: [aarch64-qemu-spec-gate]
gates:
  - "A real Yocto recipe or SDK build uses the host sash executable with explicitly selected target tools and runtime."
  - "SDK linker arguments and relocation work without shell evaluation inside sash or an embedded build-checkout dependency."
  - "Generated AArch64 Linux executables and their target external dependencies execute in the intended image or QEMU guest."

# Yocto cross-compilation integration

DG stated on 2026-11-28:

> a later goal is to use sash from yocto - use the recommendations if they
> are consonant with that goal

[DD129](../decisions/DD129-runtime-syscall-layer.md) records the initial
explicit native interface. Its compatibility with Yocto's tool/artifact
model is a design assessment, not an executed Yocto integration.
This follow-on does not block the first AArch64 executable or expand the
current work into building a Yocto distribution.

Package/build the sash executable for the build or SDK host independently
from the target runtime archive. Pass the selected output architecture,
target archive and GNU-ld-compatible linker explicitly; do not depend on
sash's development-checkout default. Keep the compiler's C regex library
on the compiler executable's ABI and the runtime's Rust/C components on
the generated program's ABI.

Yocto's SDK environment supplies `LD` as a program plus arguments, including
its toolchain sysroot. Sash's `--linker` is one executable or wrapper, not a
shell command string. Preserve required SDK arguments through the integration
wrapper rather than silently dropping them. Account for SDK relocation and
for image/machine tuning without assuming Yocto's vendor-prefixed target
triple is itself sash's short architecture selector.

Keep three paths distinct: host-tool location, target runtime/header/library
sysroot, and the target filesystem used to resolve external commands.
An SDK sysroot is not necessarily a complete image. Recipe dependencies and
the resulting image must actually supply the external commands the compiled
program invokes; host `/bin` execution is not proof.

Choose the concrete recipes, package layout and integration machinery when
undertaking this owner, following repository decision authority. Prove an
actual native-tool/target-runtime build and SDK use, including relocation,
missing-artifact failures and QEMU execution. Preserve the no-libc runtime
and the independent C-oracle link policy.

References inspected for the interface decision:

- [Yocto SDK direct toolchain use](https://docs.yoctoproject.org/sdk-manual/working-projects.html)
- [SDK environment generation](https://github.com/openembedded/openembedded-core/blob/master/meta/classes-recipe/toolchain-scripts.bbclass)
- [Interface decision and boundaries](native-cross-compilation-interface.md)
- [Journal 687](../journal/687-native-cross-interface-yocto.md)

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: no Yocto recipe or SDK integration exists. Both
prerequisites are delivered: native-cross-compilation-interface (journal 687)
and aarch64-qemu-spec-gate (journal 691), so the task is unblocked. sash
provides `--target`, `--runtime-lib`, `--linker` and `--sysroot`.
