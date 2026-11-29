title: "A scratch-only AArch64 native/C spec gate"
date: 2026-11-29

# A scratch-only AArch64 native/C spec gate

DG authorized the AArch64-first roadmap with "begin". The AI implemented
the target-suite adapter following the native-emission milestone in journal
690. The full x86_64-hosted AArch64 native/C gate is now accepted, along
with ordinary preservation. This record retains the failed attempts and
controls rather than treating their imported rows as acceptance.

## One guest, with the fixtures in its kernel

DG selected one networkless system guest per serialized sweep, sharing only
dedicated disposable scratch. The checkout, home directory and general host
temporary directory are not exported. The existing independent toolchain
and runtime component environments remain unchanged.

Private target userspace adds the real spec dependencies: Bash, GNU tools,
Python, strace and util-linux resource/identity tools, with the matching
kernel modules. The initial full initramfs did not unpack at 512 MiB;
the working guest uses 1 GiB. Actual native and C programs printed their
expected output and returned status 7; guest strace injected write EIO.
Passthrough 9p preserved the caller's uid/gid and mode-000 fixture behavior.
These were execution controls, not ELF-header checks.

A FIFO probe determined harness placement. Host-written bytes remained in
the host FIFO while the guest reader of the same shared pathname timed out.
With both endpoints in the guest, the transfer succeeded. Filesystem sharing
does not merge the two kernels' pipe state. DG chose guest-resident spec
shells and runtime fixtures, with compilation on the intended compiler host
through a narrow bridge. This supersedes the initial host-harness direction;
it does not reopen the scratch-only sharing decision.

The guest's `/tmp` is a bind mount, not a symlink. That preserves physical
cwd and glob pathname behavior for compiler-visible fixtures in the disposable
workspace. Precision fixtures later add guest-local tmpfs storage, below.
Runtime externals and target helpers execute in the guest.
Nested tour compilation uses the same bridge rather than accidentally
compiling or executing for the host.

## A compiler bridge, not a remote shell

`contrib/qemu-spec-client.c` transports NUL-delimited argument/environment
records, physical cwd, umask, stdin, and the actual stdout/stderr relationship.
`contrib/qemu-spec.py` accepts only compiler/converter operations and a
constrained C-link path. It maps owned path operands and TMPDIR, never source
text or runtime literals. An executable wrapper is allowed as a configured
tool; request arguments are not evaluated as shell text.

The C-link bridge accepts only unchanged C emitted by a successful compiler
request. Successful generated executables must be matching static ARM ELF
artifacts. Compiler signal exits and status 101 are infrastructure failures,
not ordinary negative-spec results. Deadlines, cancellation, acknowledgments
and owned-child cleanup remain explicit.

The transport controls preserve embedded NULs, arguments containing spaces
and newlines, separate and genuinely merged output descriptors, and pipe
lifetime. The merged-descriptor test uses the actual `kcmp` result. Completed
job directories stay in place: moving them while guest 9p operations were
outstanding previously raced with those operations.

`cli.sh` is deliberately different. It exercises compiler-host defaults,
resource limits, signals and linker failure paths, so it runs on the compiler
host. Its cohort records identify that placement. The 226 checks in that file
are not represented as ARM program execution.

## Reuse the authoritative specs and accounting

`spec/run.sh` gains a file hook receiving mode and filename. Status 0 or 1
means a completed file; status 2 or greater aborts before result import.
The ordinary no-hook route, append-only history and capped mode-scoped
retirement behavior are retained.

The target adapter records exact ordered file/mode cohorts. Native-only
files have explicit zero-check C completion records, not invented skip IDs.
A successful acceptance record requires all of:

- the shared gate's exact counts and comparison verdicts;
- the expected complete cohorts and exact existing skips;
- no bridge faults, pending, cancelled or unacknowledged requests;
- clean guest exit and the expected shutdown acknowledgment;
- no orphaned owned host helpers and unchanged original measured inputs.

Imported database rows alone do not establish acceptance. A malformed plan
is reported as an infrastructure error with its traceback, rather than
being mistaken for an ordinary failed specification.

Target history is isolated at
`target/qemu-spec/<compiler-host-machine>-aarch64/spec.db`, or an explicit
compatible `SPEC_DB`. The context records compiler host, target, backends and
host-file placement. Ordinary history, resolved filesystem/hardlink aliases,
unlabeled existing histories and incompatible contexts are refused.
A nonblocking history lock stays held through final acceptance. The target
gate never regenerates the ordinary managed status block.

The old liveness criterion required a historical first/current difference,
which a fresh all-green target history cannot supply honestly. The shared
gate now executes its actual flip/new-ID queries against an independent
in-memory fixture containing a regression, recovery, steady result and new
ID, all at one commit hash with strictly ordered rows. It requires exactly
two flips and one new ID. Historical first/current differences remain
informational; zero is valid on initial bootstrap.

`mk spec-gate-test`, included in ordinary `mk test`, runs shared accounting
and host-only history/exception controls. `mk gate-aarch64` runs the measured
target suite; `mk qemu-spec-test` runs the opt-in actual-guest controls.
`docs/QEMU.md` records the explicit profile and reproduction commands.

## Controls before the measured sweep

The original accounting implementation failed the fresh-history control.
Independent reversions of previous-row comparison, first-ever detection and
the file-hook path also failed their controls; the mutations are restored.
The accepted implementation passes the shared accounting and host controls.

Twelve actual-guest failure controls passed: wrong ISA, compiler crash,
cancellation, server timeout, client timeout, malformed request, malformed
response, closed output, missing guest tool, file timeout, omitted check
and a failed program. Each returned 125 with its expected evidence and no
accepted result record. A further omitted-cohort control independently pins
final completion accounting. These fixtures alter only disposable staged
inputs and do not populate measured histories.

Those earlier controls remain evidence for unchanged mechanisms; they are
not rerun merely to accumulate another green report. Their retained campaigns
are `controls-36oyis9a` and `controls-ovr6rzn5` under `target/qemu-spec/`.

## The first full attempt found two harness defects

The first 13599-check attempt, `aarch64-otezll90`, was cancelled before
import after its actual `commands.native` xtrace identified failures in
`capext.8`-`.10`. The tests selected/injected `dup2`, while ARM's distinct-fd
operation uses `dup3`. Strace accepted the unused selector, so no failure
was injected. This was a harness defect, not evidence that runtime failure
handling had passed.

`spec/common.sh` now selects the executing kernel's duplication syscall:
x86_64 uses `dup2`, AArch64 uses `dup3`; other architectures fail explicitly.
The affected command, ERR-attempt and terminal specs use that selector.
Logical diagnostic labels remain `dup2`/`capture dup2`/`restore fd`.
Programs, IDs, plans, output/status assertions and exact duplication counts
are unchanged. ARM's same-fd path is separately a validating `fcntl`; a
logical operation name must not be confused with an ABI syscall selector.

The bridge log also showed three known retired flags refused by bridge
policy before sash saw them. The old compiler specs accepted any nonzero
status/nonempty error, masking that distinction. Only `--emit-source`,
`--annotate` and `--nolint` were added to the explicit allowed set. The
three existing assertions now require status 1, the flag-specific invalid
option diagnostic, and the advice to use `sash-convert`. Arbitrary bridge
options remain forbidden; their existing C-mode skips remain unchanged.

Actual transport controls now run 18 checks per backend. The final campaign
`controls-m3v6au4v`, run `aarch64-211o774u`, accepted 37 acknowledged requests.
Separate normal/fault traces show one successful `dup3(4, 1, 0) = 1` and
actual first-call EIO injection, respectively, in both modes. The failure
occurs before external exec. All three compiler-refusal controls reach sash
and assert its genuine diagnostics.

The four affected real files also passed in `aarch64-tapyaikd`:

| File | Checks per backend |
|---|---:|
| compiler.sh | 12 |
| commands.sh | 232 |
| err_attempt.sh | 67 |
| terminal.sh | 79 |

That is 780 checks: 777 passing and the three existing C skips, with 1103
acknowledged requests and clean final acceptance. Both `errtry.35` xtraces
show the unchanged positive requirements, five duplications and three fd-1
results, followed by the fifth-call EIO assertion. The ABI repair did not
weaken the ordinal test.

Bash syntax checks pass for all five edited spec files. Scoped ShellCheck
diagnostics for the four sourcing files are unchanged: 277 before and after,
with no new file/code/message combination. The existing shell entry-point
checks and Python syntax checks pass. A broad standalone library scan was
not treated as a new clean baseline.

## The completed retry exposed fixture assumptions

The cancelled attempt imported no rows. Before the retry, ordinary history
still ended at 7732762 and target history had zero rows. Static checks gave
native 6926 plus C 6673, exactly 13599.

The retry, `aarch64-nkfqz68u`, completed in 7706 seconds. It imported target
rows 1-13599: 13551 passing, 35 failing and the exact 13 existing C skips.
All count, plan, first-ever, retirement and comparison checks passed; the
shared gate correctly rejected the failures. There is no accepted result.
Both modes' actual xtraces were read before selecting repairs.

| Failure | Evidence and scoped repair |
|---|---|
| `cmdpath.3`, both modes | The command mirror has no dynamically populated `/dev/null`. The nonregular-file refusal now uses an owned FIFO rather than inventing device metadata or weakening SB5095. |
| `ex.4`, `ex.32`, `tl.6`, `rl.6`, both modes | The guest lacked `/etc/hostname`. Init now supplies its own deterministic one-line file, without reading the host's. |
| `24.9`, `93.2`, both modes | The real HOME contains hyphens rejected by the fixture's regex. The tests now supply a known permitted HOME only to the compiled program and assert its output. |
| `39.75`-`.77`, both modes | Target `sash-regex` was absent. Staging builds and verifies it using the selected ARM C compiler and the ordinary helper's C sources. |
| Six glob checks per mode | Literal `open` selectors missed ARM's `openat`. `SASH_OPEN_SYSCALL` follows the executing kernel, preserving each fault/count/cleanup assertion. |
| `c:mkd.42` | A deliberately absent runtime TMPDIR also reached Clang. The existing runtime-prefix mechanism now scopes it to the program, not compilation or strace. |
| `ft.45`, both modes | Guest timestamp writes lost their nanoseconds before sash ran; precise controls compare correctly. Precision fixtures now use guest-local tmpfs with explicit input preconditions. |

The private probe `aarch64-_onchk8y` retained actual `openat` success/EACCES
traces and timestamp syscalls. `utimensat` received 1000000 nanoseconds and
returned success, yet both guest and host metadata showed zero. Python's
123456789-nanosecond write was rounded too. A direct host write to a new
owned control file retained all nanoseconds.

`aarch64-eero0ai8` added independently host-seeded timestamps differing by
one millisecond. Both guest Python and both ARM backends observed and
ordered them correctly. This distinguishes fixture creation from runtime
comparison. Linux 6.1's `notify_change` calls `timestamp_truncate` for explicit
updates; its 9p superblock setup does not request nanosecond granularity
([attr.c](https://github.com/torvalds/linux/blob/v6.1/fs/attr.c),
[vfs_super.c](https://github.com/torvalds/linux/blob/v6.1/fs/9p/vfs_super.c)).

The AI selected the reversible fixture-layout repair: keep compiler transport
on 9p, mount private guest `/dev/shm`, and create the three precision-sensitive
files there. No custom kernel, host mount or skip is introduced. This also
repairs `ft.5`'s otherwise-vacuous input: it must really have unequal
nanoseconds inside the same second to test that `-N` ignores them.
`filetest.sh` checks the actual timestamps first. The shared cleanup list
owns both ordinary and additional private fixture directories.

A private whole-second `touch` fault control rejects the invalid fixture
after the first four checks and confirms both temporary directories were
removed. The original shim repeats that result in five untraced runs and
one syscall-traced run; an instrumented run records the rounded metadata.
Its first attempt also produced unexplained `ft.2`/`ft.3` failures and is
not counted as proof. That xtrace contains the wrong answers but no timestamp
snapshot; separate real/wrapped-touch and before/after-compilation probes did
not reproduce them. No compiler/runtime fix is attributed to that observation.

The prepared compiler-refusal controls also ran: the real compiler passes
all twelve assertions; generic refusal, wrong flag, missing converter advice
and correct-looking text with status 125 each fail exactly the three
intended native IDs. They do not enter measured history.

## A separate status-framing backstop

The C client inspection concern was then reproduced with the actual client:
`0\n\0junk` returned 0 with no error. This was not a cause of the 35 failures.
The parser now reads a complete bounded frame, rejects extra bytes including
embedded NULs, and acknowledges only a valid numeric status plus newline.
Ordinary host controls compile and execute the real client against valid
boundary statuses and malformed frames. GCC also exposed the best-effort
notification writes' unused-result warnings; explicitly consuming their
return values preserves their signal/error-path behavior.

Campaign `controls-1qvgewo3` proves the final client on ARM too. Transport
run `aarch64-i1970ly3` passes 20 checks per backend and accepts 40 requests,
with retained normal/fault `openat` traces. Malformed-status run
`aarch64-z4o149lj` returns 125, records `invalid status: Protocol error`,
does not acknowledge the corrupt response and has no accepted result.

All completed owned guests were checked for surviving associated processes:
none remained. Ordinary history still ends at 7732762. Static checks retain
the exact 13599 total, with no ID collision, plan mismatch or SB census drift.

## Ordinary preservation caught a fixture mistake

The actual `filetest.sh` passes all 115 checks in each ordinary backend,
including both precision preconditions. The first ordinary full gate then
ran 13599 checks in 360 seconds, recording rows 7732763-7746361. Its only
failures were `native:cmdpath.3` and `c:cmdpath.3`, both introduced by the new
FIFO fixture: the AI unnecessarily quoted the command head, which raises
SB5096 before the intended nonregular-file check. Both actual xtraces show
that diagnostic. This is a fixture bug, not a compiler behavior change.

The source now uses the same bare absolute-path form as the adjacent cases.
Both complete `errors.sh` runs pass, 1464 checks total, and their xtraces
confirm SB5095's `not a regular file` message rather than SB5096. IDs, plans
and assertions are unchanged. The next ordinary gate must predict the two
recoveries, not reuse FLIPS=0.

That recovery gate's sweep passes in 362 seconds: rows 7746362-7759960 contain
13586 passing checks and the exact 13 existing C skips. There are exactly
two recoveries, no new IDs and no retirements; the independent comparison
controls and 240/27/20 Rust units pass. Ordinary `filetest.sh` and `errors.sh`
results are therefore also preserved by the complete suite, not only by
standalone runs.

Individual shell syntax checks and Python AST checks pass. Scoped ShellCheck
diagnostics for the shell callers/entrypoints decrease from 1605 to 1604,
with no new occurrence. A separate standalone `common.sh` scan adds only
SC2034 for the two syscall-selector globals used by its sourcing files; that
library-only scan is not the caller baseline.

## The repaired ARM cohort passes

Run `aarch64-yfvf8jlk` accepts all eight affected real files: 2151 passing
native checks and 2151 passing C checks, with no skips. It acknowledges
5537 compiler requests, shuts down cleanly and passes the unchanged-input
check. Neither history changes.

Both actual guest filetest xtraces show the required 100/900-nanosecond
timestamps and the one-millisecond distinction before comparison.
`ft.5` returns `yes`, `ft.45` returns `yes` and `ft.46` returns `no`, in both
backends. The precision repair is now exercised by the real file, not only
by a synthetic probe.

## Accepted full target gate

Run `aarch64-d8tudfgv` completes the full target sweep in 7755 seconds and
is accepted. Rows 13600-27198 contain 13586 passing checks and the exact
13 existing C skips: 6926 native IDs and 6673 C IDs. All 35 predicted
recoveries are the previous failures becoming passing; there are no new
IDs, retirements, ghosts or plan mismatches. Independent regression,
recovery and first-ever comparison controls pass.

The final acceptance record acknowledges 17597 compiler requests and all
96 file/mode cohorts, including explicit zero-check C cohorts for the two
native-only files. The 226 `cli.sh` checks remain identified as compiler-host
checks, not ARM program execution. Guest shutdown, owned-helper cleanup and
unchanged-input checks pass. Ordinary history remains at 7759960 and the
entire ordinary status file is byte-unchanged across the target run.

This closes the target-gate owner and establishes the first cross direction.
The remaining owner must actually run an AArch64 compiler and execute its
same-target and reverse-cross outputs. No full four-way support, Yocto
integration, main adoption or new coverage measurement is claimed here.
