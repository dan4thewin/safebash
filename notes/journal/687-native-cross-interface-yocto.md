title: "Native cross-compilation interface with Yocto in view"
status: complete

# Native cross-compilation interface with Yocto in view

2026-11-28. After the roadmap in journal 686, DG said **"begin"**.
The AI started with its public-interface owner and checked current CLI and
tool conventions before presenting a recommendation. DG approved it
conditionally:

> a later goal is to use sash from yocto - use the recommendations if they
> are consonant with that goal

## The accepted first interface

`--target=aarch64` or `--target=x86_64` selects native Linux output;
omission retains the compiler executable's own architecture.
`--runtime-lib=FILE` and `--linker=PROGRAM` override ordinary same-architecture
defaults and are required explicitly for cross builds initially. The latter
names one GNU-ld-compatible executable or wrapper. Missing or incompatible
inputs fail rather than producing a host fallback.

All three options are native-only, rejecting with C, IR, manifest and
extraction modes instead of being ignored. C output remains target-neutral;
its later C compiler/runtime link chooses its target. `--sysroot` remains
external-command resolution, not machine-code selection or a C-toolchain
header/library sysroot.

The cost is two explicit tool/artifact options per initial cross invocation.
The alternative was automatic per-target discovery tied to a selected
installation layout. That packaging commitment is unnecessary for the first
delivery: explicit overrides already supply the externally managed build
inputs. Later discovery could coexist with those overrides.

## Why this is consonant with Yocto

The [SDK manual](https://docs.yoctoproject.org/sdk-manual/working-projects.html)
describes environment-provided cross tools and explicit build-system overrides.
The actual
[environment generator](https://github.com/openembedded/openembedded-core/blob/master/meta/classes-recipe/toolchain-scripts.bbclass)
separates `OECORE_NATIVE_SYSROOT` and `OECORE_TARGET_SYSROOT`, and exports
`LD` with target arguments and `--sysroot=$SDKTARGETSYSROOT`
(lines 69-70 and 137-155 when inspected).

Consequently `--linker="$LD"` is not generally correct: that value can contain
arguments, while sash accepts one executable. A recipe/SDK wrapper can preserve
those arguments and forward sash's arguments without teaching the compiler
to evaluate a shell string. Explicit runtime selection also avoids requiring
the source checkout to exist in an installed SDK.

An SDK sysroot can hold headers/libraries without the image's executable
commands. Keep it separate from sash's command-resolution root; actual Yocto
integration must supply and execute the target dependencies. The compiler's
regex library follows the compiler executable's ABI; the runtime archive
follows the generated program's ABI.

This is a compatibility assessment, **not an executed Yocto build**. The
new P2 `yocto-cross-compilation-integration` owner carries real recipe/SDK,
relocation and image-execution proof after the AArch64 target gate. No recipe,
package layout, toolchain bundle or new discovery policy is selected here.

## Work state

DD129, the coordinator, codegen/link owner and status now record the settled
contract. The interface owner is done as a decision; its flags are not yet
implemented. Toolchain/QEMU readiness is next, then the existing runtime,
native-emission, target-suite and compiler-host owners.

The AI chose the reversible sequencing of a dedicated `aarch64-linux-cross`
branch from `cb9b0c16`, preserving the completed unattended branch, main and
both detached reference worktrees. The ordinary compiler/runtime pair and
both local locks were frozen before implementation. Unrelated `notes/dat`
is untouched.

The read-only inventory finds QEMU system 4.2.1 and Homebrew Clang 20.1.2;
both GNU Linux Rust targets are installed. Neither checked GNU AArch64
toolchain prefix nor user-mode QEMU nor `ld.lld` is on PATH. This does not
prove target build readiness. No tool installation, ARM build/launch, new
spec sweep or coverage run is claimed by this decision recording.
