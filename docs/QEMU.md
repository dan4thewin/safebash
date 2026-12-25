# Linux compiler-host/target spec gate

`mk -p 1 gate-qemu` runs the existing native/C specifications with a selected
compiler host and output target. `gate-aarch64` remains an alias.
The compiler, converter, linker and C compiler run in the selected compiler
kernel; spec shells, generated programs, external commands and runtime fault
injection stay together in the output kernel.
`cli.sh` instead runs on the compiler host because it tests compiler
defaults, resource limits, signals and linker failures. Its results are
identified separately, not represented as selected-target execution checks.
The bridge forwards standard input only to a converter request that names no
input file. It refuses `-`, `--extract -` and `--` by name, for sash and the
converter alike; a spec that needs them belongs in `cli.sh`.

| `compiler_location` | `target` | Compiler kernel | Program/spec kernel |
|---|---|---|---|
| `host` (default) | `aarch64` (default) | Controller | ARM guest |
| `guest` | `aarch64` | ARM guest | Same ARM guest |
| `guest` | `x86_64` | ARM guest | x86_64 controller |

Each sweep uses one networkless QEMU system guest, not user-mode emulation.
The ordinary `mk -p 1 gate` runs same-architecture on either supported
Linux host. The full x86_64-to-AArch64 QEMU sweep and actual controls/focused
cohorts in all three placements are verified. Full ARM-host matrix evidence
uses native hardware; it does not claim completed ARM-host QEMU sweeps.
[Journal 692](../notes/journal/692-aarch64-compiler-host-matrix.md) records
that evidence, the interrupted emulated run and the harness snapshots.

The guest shares only a new disposable workspace under `target/qemu-spec/`.
The checkout, home directory and host `/tmp` are not exported. Guest `/tmp`
is a bind mount of that workspace's temporary directory. FIFOs and their
readers/writers stay in one kernel: sharing a pathname with the host does
not share pipe state.

Precision-sensitive file fixtures live in the execution kernel's private
`/dev/shm` tmpfs.
The specs verify their actual timestamps before comparing them: 9p can round
timestamp writes to whole seconds. Compiler inputs and outputs still use the
shared workspace; no host mount, kernel patch or skipped assertion is involved.
Pinned `-N` fixtures also use `touch -c` on pre-created files and verify both
atime and mtime: a successful `touch` alone does not prove the intended stamps
survived its creation/open path.

## Explicit environment

Supply `SASH_QEMU_CONFIG` as the pathname of a JSON profile:

```json
{
  "compiler": "/absolute/path/to/host/sash",
  "converter": "/absolute/path/to/host/sash-convert",
  "cc": "/absolute/path/to/aarch64-cc-wrapper",
  "linker": "/absolute/path/to/ld.lld",
  "expand": "/absolute/path/to/aarch64/sash-expand",
  "runtime": "/absolute/path/to/aarch64/libsash_rt.a",
  "trace_runtime": "/absolute/path/to/aarch64/trace/libsash_rt.a",
  "kernel": "/absolute/path/to/arm64-linux",
  "initrd": "/absolute/path/to/userspace.cpio.gz",
  "modules": "/absolute/path/to/module-load.txt",
  "guest_root": "/absolute/path/to/matching-userspace-root",
  "cpu": "cortex-a57",
  "expected_skips": [
    "c:32.1", "c:32.2", "c:57.46a", "c:57.46b", "c:57.46c",
    "c:jir.1", "c:jir.2", "c:jir.3", "c:jir.4", "c:jir.5",
    "c:jir.6", "c:jir.7", "c:jir.8", "c:jir.12", "c:jir.13",
    "c:jir.14", "c:jir.15", "c:jir.16", "c:jir.17", "c:jir.18",
    "c:jir.19", "c:jir.20"
  ]
}
```

The skip list names the existing intentional C-backend exclusions; revise it
explicitly when their contracts change. Missing, additional or unexpected
skips fail the gate. Native-only files have explicit zero-check C completion
records rather than synthetic skipped checks.

Tools must be executable files, not shell command strings. A C-compiler
wrapper supplies its target, header/library sysroot and linker arguments.
Keep the linker's invocation name: calling `ld.lld` as generic `lld` changes
its driver selection. Native output selection uses sash's explicit target,
runtime and linker options; cross-kernel command lookup uses the matching
target command root. Same-kernel compilation uses its real filesystem.
Staging builds a static target `sash-regex` with the selected C compiler,
alongside the bridge client and the supplied target `sash-expand`.
The supplied target helper must also be a static `ET_EXEC`, not a PIE or
dynamically linked binary; staging rejects the wrong ELF shape before boot.
Supply matching ordinary and `--features trace` runtime archives for the
selected target. The runner stages both but does not build them. Native
`--trace` requests select `trace_runtime`; ordinary native and C requests
retain `runtime`. Trace selection recognizes the option, not an operand
that happens to contain `--trace`.

### ARM-hosted compilation

Keep the preceding kernel, module, skip-list and userspace inputs, and set:

```json
{
  "compiler_location": "guest",
  "target": "aarch64",
  "compiler": "/host/path/to/arm64/sash",
  "converter": "/host/path/to/arm64/sash-convert",
  "compiler_runtime": "/host/path/to/arm64/libsash_rt.a",
  "compiler_trace_runtime": "/host/path/to/arm64/trace/libsash_rt.a",
  "compiler_root": "/original/compiler/build/checkout",
  "cc": "/usr/bin/gcc",
  "linker": "/usr/bin/ld",
  "memory": "2G"
}
```

These fields extend the complete profile above; they are not a standalone
profile. Compiler artifacts, `expand`, all four runtime inputs and image files
are supplied as controller-visible paths. Guest `cc`/`linker` instead name
executables **inside the guest image**. Their validation follows image
symlinks within that image, never onto the controller's `/usr`.

`compiler_root` is the checkout used when building the ARM compiler.
The guest creates its compiled-in ordinary and trace runtime pathnames
there, pointing to `compiler_runtime` and `compiler_trace_runtime`.
This permits genuine omitted-option CLI checks;
the runner does not replace them with explicit native options.
The init fixture also supplies guest `/bin/ld` for `PATH=/bin` checks.
Compiler binaries and all four selected runtime inputs are copied into guest
RAM, bound read-only at the same guest paths, and checked against the
controller's staged hashes. Source, outputs, protocol records and xtraces
remain shared evidence; no host mounts or permissions are changed.

For reverse cross-compilation, also set:

```json
{
  "target": "x86_64",
  "cc": "/usr/bin/x86_64-linux-gnu-gcc",
  "linker": "/usr/bin/x86_64-linux-gnu-ld",
  "runtime": "/host/path/to/x86_64/libsash_rt.a",
  "trace_runtime": "/host/path/to/x86_64/trace/libsash_rt.a",
  "expand": "/host/path/to/static-x86_64/sash-expand",
  "target_root": "/host/path/to/private-x86_64-command-root"
}
```

`compiler_runtime` and `compiler_trace_runtime` stay ARM;
`runtime`, `trace_runtime` and `expand` follow the output
target. Reverse execution requires an x86_64 controller. `target_root` must
match its controlled runtime PATH, plus the staged target tools.
`target_path` optionally selects that PATH as absolute, nonempty directories;
the default remains `/usr/bin:/bin:/usr/sbin:/sbin`. The staged compiler bridge
and target helpers always precede it. Compiler-local CLI checks retain their
compiler environment. A metadata-only command snapshot is sufficient for
sash's kind/mode lookup, but it must represent actual target commands;
it is not permission to invent missing executables. The runner copies this
root into scratch and maps only owned scratch paths into it. Do not export
the real host command directories or general host `/tmp`.
Only the ARM execution kernel has the guest `/tmp` alias. Reverse requests
must not reinterpret a controller `/tmp` pathname as a different scratch file.

The runtime strace must support `poke_exit`, not merely exist on PATH.
A private directory containing a suitable installed tool can precede the
system directories in `target_path`; include its corresponding command
metadata in `target_root`. This avoids changing shared host installations
or implicitly inheriting the controller's entire interactive PATH.

The runner does not install or download an environment. The initramfs must
contain the matching Linux modules, Bash, BusyBox, GNU utilities, Python 3.11+,
strace, util-linux `prlimit`/`setpriv`, and their libraries. `module-load.txt`
lists guest module paths in load order, including 9p support. The selected
unpacked root supplies the same command-resolution view. Guest readiness
checks the tool inventory and the caller's uid, gid and supplementary groups.
Guest init supplies its own deterministic `/etc/hostname`, not the host's.
Run as an ordinary user; do not repair failures by changing shared host
permissions or mounting host filesystems. ARM compiler-host images additionally
need their selected GCC/binutils and C development files, plus native `gcc`,
`ld`, `ar`, `mksquashfs` and `unsquashfs` for compiler-local CLI fixtures.
ShellCheck must run in the compiler kernel alongside `sash-convert`;
otherwise its missing-helper warning invalidates the converter specs.
The declared compiler tools are checked before spec startup on either host.
The controller also needs Python 3.11+.
Memory defaults to `1G`; the GNU compiler guest uses `2G`.
`QEMU_AARCH64` may select a different QEMU executable.

## Running and accounting

Run serially, without overlapping builds, coverage or another sweep.
When cancelling a queued run, send SIGTERM to its verified `qemu-spec.py`
controller and verify that its owned guest/helpers exit and the history
lock is released. Stopping only the outer shell can leave its
`timeout`/`mk` descendants running. Do not delete a lock or switch histories
to bypass a live owner.
`mk -p 1 gate-static` prints the current native and C plan sums. For a
**new** target history, assign their sum to `planned_total` below; later runs
normally use `NEW=0`. Supply `FLIPS`, `RETIRED` and `TOTAL` when predicted, as for the
[ordinary gate](../AGENTS.md#spec-tests).

```sh
SASH_QEMU_CONFIG=/absolute/path/to/profile.json NEW="$planned_total" \
  timeout --kill-after=30 14500 mk -p 1 gate-qemu
```

The default history is
`target/qemu-spec/<compiler-host-machine>-<target>/spec.db`.
An explicit `SPEC_DB` selects another isolated history. Ordinary `spec.db`,
its filesystem aliases, unlabeled existing histories and incompatible
execution contexts are refused. A nonblocking lock prevents overlapping
use and remains held through final acceptance. The target gate does not
replace the ordinary managed status block.

`GATE_SWEEP_TIMEOUT` selects a positive whole-sweep limit in seconds
(default 13800). The guest limit defaults to that plus 600 seconds for boot
and shutdown; `QEMU_GUEST_TIMEOUT` can set it explicitly. Set a correspondingly
larger outer `timeout` when measuring a slower ARM compiler-host sweep.
The run manifest records these limits. Individual files are bounded at
2400 seconds, compiler requests at 180 seconds, and bridge clients at 240
seconds. The latter two include headroom for the unchanged 65-level capture
fixture, whose ARM-hosted compiler takes over 60 seconds under QEMU.
`SPEC_TIMEOUT` supplies the per-program budget (default 10 seconds);
`SPEC_COMPILE_TIMEOUT` independently bounds compiler/converter/C-tool calls
and otherwise defaults to `SPEC_TIMEOUT`. Both are forwarded explicitly to
the selected spec kernel and recorded in the manifest. This lets an
emulated compiler finish without weakening a spec's deliberate short runtime
limit. The QEMU adapter accepts positive integer seconds for these settings.
Use `SPEC_COMPILE_TIMEOUT=180` for the ARM-hosted suite; this setting does not
raise the separate bridge ceiling. Runtime assertions and nesting depth are
unchanged.

Every run prints its evidence directory. It contains input/tool hashes,
initial staged-input hashes, guest and sweep logs, per-file/per-mode
completion records, compiler requests, and the shared gate's row boundaries.
Target spec xtraces are under `shared/repo/spec/.trace/`, and guest
compiler-local CLI traces under `shared/compiler/spec/.trace/`; read them before
diagnosing an assertion failure. A successful `result.jsonl` requires the
shared accounting gate, complete cohorts, acknowledged compiler requests,
clean guest shutdown, no orphaned host or guest helpers and unchanged original
inputs. Imported database rows alone do not establish an accepted run.

For focused iteration, pass existing spec filenames:

```sh
python3 -B contrib/qemu-spec.py /absolute/path/to/profile.json trace.sh regex.sh
```

Focused runs do not update the target history or replace a full gate.
Native and C artifacts are checked for the selected static ELF identity
before execution. Compiler crashes, bridge faults, missing tools and timeouts are
infrastructure failures, even if a negative spec expected compilation to fail.

## Runner controls

`mk -p 1 spec-gate-test` runs the shared accounting controls and host-only
history/exception and actual-client status-framing controls; it is also part
of ordinary `mk test`.
The opt-in actual-guest campaign is:

```sh
SASH_QEMU_CONFIG=/absolute/path/to/profile.json \
  timeout --kill-after=30 3600 mk -p 1 qemu-spec-test
```

It exercises byte/argument/descriptor transport, target execution, crashes,
cancellation, deadlines, malformed requests/results, missing tools, failed
programs and omitted checks/cohorts. Control preparation and compiler wrappers
run in the actual compiler kernel; byte/descriptor clients run in the output
kernel. Descriptor and directory-open controls assert that kernel's actual
syscalls and inject failures before external execution or enumeration.
Malformed compiler status frames must return 125 without acknowledgment or
accepted results, including frames with embedded NULs or trailing bytes.
Compiler-refusal controls require sash's own diagnostics, not a bridge
policy refusal that happens to have a nonzero status.
Malformed compiler completion reports are refused too. Guest-compiler
profiles also check resident-input integrity by changing only a copied
archive's ownership metadata before its read-only binding; the selected
controller artifact stays unchanged. `resident-trace-input` and
`resident-target-trace-input` independently pin the compiler-host and target
trace archive checks. For an ARM guest compiling for itself, `runtime-defaults`
checks all four guest-local read-only runtime mounts and invokes the real
compiler without target, linker or runtime overrides. It traces actual archive
opens, executes both ordinary and traced outputs, and requires NB records only
from the latter. These controls are included for compatible profiles.
The positive transport case has a
900-second limit for the instrumented ARM compiler, while individual
negative cases retain 420-second limits.
Cancellation and server-deadline controls require evidence that the actual
compiler descendant was started and then removed; timing out its launcher
before creation is not that control.
Missing runtime and compiler helpers have separate refusal controls.
Synthetic cases modify only disposable staged fixtures and never enter
measured spec histories. The independent
toolchain and runtime component checks remain separate from this spec gate.
