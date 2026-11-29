# AArch64 Linux spec gate

`mk -p 1 gate-aarch64` runs the existing native/C specifications with
AArch64 program execution. The compiler and converter run on the selected
compiler host; the spec shells, generated programs, external commands and
runtime fault injection run in one networkless QEMU system guest.
`cli.sh` instead runs on the compiler host because it tests compiler
defaults, resource limits, signals and linker failures. Its results are
identified separately, not counted as ARM program executions.

The verified compiler host for this gate is x86_64 Linux. AArch64-hosted
same-target and reverse-cross execution remain a separate matrix milestone;
first-direction success does not claim all four combinations.

The guest shares only a new disposable workspace under `target/qemu-spec/`.
The checkout, home directory and host `/tmp` are not exported. Guest `/tmp`
is a bind mount of that workspace's temporary directory. FIFOs and their
readers/writers stay in one kernel: sharing a pathname with the host does
not share pipe state.

Precision-sensitive file fixtures live in a private guest `/dev/shm` tmpfs.
The specs verify their actual timestamps before comparing them: 9p can round
timestamp writes to whole seconds. Compiler inputs and outputs still use the
shared workspace; no host mount, kernel patch or skipped assertion is involved.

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
  "kernel": "/absolute/path/to/arm64-linux",
  "initrd": "/absolute/path/to/userspace.cpio.gz",
  "modules": "/absolute/path/to/module-load.txt",
  "guest_root": "/absolute/path/to/matching-userspace-root",
  "cpu": "cortex-a57",
  "expected_skips": [
    "c:104.2", "c:104.3", "c:104.4", "c:104.6", "c:104.8",
    "c:32.1", "c:32.2", "c:57.46a", "c:57.46b", "c:57.46c",
    "c:errmig.48", "c:errmig.49", "c:ircell.3"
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
runtime and linker options; command lookup uses the matching guest root.
Staging builds a static target `sash-regex` with the selected C compiler,
alongside the bridge client and the supplied target `sash-expand`.

The runner does not install or download an environment. The initramfs must
contain the matching Linux modules, Bash, BusyBox, GNU utilities, Python 3,
strace, util-linux `prlimit`/`setpriv`, and their libraries. `module-load.txt`
lists guest module paths in load order, including 9p support. The selected
unpacked root supplies the same command-resolution view. Guest readiness
checks the tool inventory and the caller's uid, gid and supplementary groups.
Guest init supplies its own deterministic `/etc/hostname`, not the host's.
Run as an ordinary user; do not repair failures by changing shared host
permissions or mounting host filesystems. The full userspace guest uses
1 GiB of memory. `QEMU_AARCH64` may select a different QEMU executable.

## Running and accounting

Run serially, without overlapping builds, coverage or another sweep.
`mk -p 1 gate-static` prints the current native and C plan sums. For a
**new** target history, assign their sum to `planned_total` below; later runs
normally use `NEW=0`. Supply `FLIPS`, `RETIRED` and `TOTAL` when predicted, as for the
[ordinary gate](../AGENTS.md#spec-tests).

```sh
SASH_QEMU_CONFIG=/absolute/path/to/profile.json NEW="$planned_total" \
  timeout --kill-after=30 14500 mk -p 1 gate-aarch64
```

The default history is
`target/qemu-spec/<compiler-host-machine>-aarch64/spec.db`.
An explicit `SPEC_DB` selects another isolated history. Ordinary `spec.db`,
its filesystem aliases, unlabeled existing histories and incompatible
execution contexts are refused. A nonblocking lock prevents overlapping
use and remains held through final acceptance. The target gate does not
replace the ordinary managed status block.

Every run prints its evidence directory. It contains input/tool hashes,
initial staged-input hashes, guest and sweep logs, per-file/per-mode
completion records, compiler requests, and the shared gate's row boundaries.
Guest spec xtraces are under `shared/repo/spec/.trace/`; read them before
diagnosing an assertion failure. A successful `result.jsonl` requires the
shared accounting gate, complete cohorts, acknowledged compiler requests,
clean guest shutdown, no orphaned host helpers and unchanged original
inputs. Imported database rows alone do not establish an accepted run.

For focused iteration, pass existing spec filenames:

```sh
python3 -B contrib/qemu-spec.py /absolute/path/to/profile.json trace.sh regex.sh
```

Focused runs do not update the target history or replace a full gate.
Guest-program native and C artifacts are checked for static ARM ELF identity
before execution. Compiler crashes, bridge faults, missing tools and timeouts are
infrastructure failures, even if a negative spec expected compilation to fail.

## Runner controls

`mk -p 1 spec-gate-test` runs the shared accounting controls and host-only
history/exception and actual-client status-framing controls; it is also part
of ordinary `mk test`.
The opt-in actual-guest campaign is:

```sh
SASH_QEMU_CONFIG=/absolute/path/to/profile.json \
  timeout --kill-after=30 1800 mk -p 1 qemu-spec-test
```

It exercises byte/argument/descriptor transport, target execution, crashes,
cancellation, deadlines, malformed requests/results, missing tools, failed
programs and omitted checks/cohorts. Descriptor controls assert the actual
ARM duplication syscall and an injected failure before external execution.
Directory-open controls retain successful and injected `openat` traces.
Malformed compiler status frames must return 125 without acknowledgment or
accepted results, including frames with embedded NULs or trailing bytes.
Compiler-refusal controls require sash's own diagnostics, not a bridge
policy refusal that happens to have a nonzero status.
Synthetic cases modify only disposable
staged fixtures and never enter measured spec histories. The independent
toolchain and runtime component checks remain separate from this spec gate.
