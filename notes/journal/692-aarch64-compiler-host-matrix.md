title: "Running the compiler on AArch64 Linux"
date: 2026-11-29

# Running the compiler on AArch64 Linux

Following the accepted first-direction gate in journal 691, DG approved a
complete ARM-hosted GNU toolchain in the existing system guest. ARM-to-ARM
compilation and execution stay there; ARM-to-x86_64 reverses the compilation
bridge, keeping x86_64 spec shells, programs and runtime fixtures together
on the x86_64 controller. One networkless guest per serialized sweep and
scratch-only sharing remain the constraints. The AI implements this placement;
DG selected it over delegating the ARM compiler's linking back to x86_64 tools.

## Actual compiler-host execution

The workspace binaries and Rust test executables were cross-built for
`aarch64-unknown-linux-gnu`, offline and locked, in a private Cargo target
directory. This is preparation, not compiler-host proof. The ARM compiler
and converter are dynamic PIE executables; generated sash programs still
have to be static `ET_EXEC` with the selected machine and a valid entry.

Missing native/reverse GCC and binutils were supplied by extracting verified
Debian packages into a new private guest image, without maintainer scripts,
host package registration or host permissions changes. Package size, SHA256
and architecture were checked against the saved HTTPS Release/package index;
this was not detached-signature validation. Squashfs tools were added when
the CLI dependency inventory found them missing. The GNU compiler guest uses
2 GiB, rather than the first-direction runtime guest's 1 GiB.

The first actual ARM unit run failed all 27 converter integration tests.
Their trace showed `NotFound` while spawning the helper: `CARGO_BIN_EXE`
embeds the original absolute build path, so merely putting the ARM helper
on guest PATH cannot satisfy it. Guest-only symlinks at those build paths
repaired the fixture; compiler and test source were unchanged.

The accepted component run, `arm-host-component-o3e8j1_h`, executes the real
compiler on `Linux 6.1.0-50-arm64 aarch64`. All **240 compiler, 27 converter
and 20 expansion tests** pass. Three additional test executables contain
zero tests. Native GNU tools report `aarch64-linux-gnu`; the ARM-hosted
reverse tools report `x86_64-linux-gnu`.

| Generated program | Execution kernel | Output | Status |
|---|---|---|---|
| Default native target | ARM guest | `arm-default` | 7 |
| Emitted C, native GCC | ARM guest | `arm-c` | 13 |
| Compiler/runtime regex path | ARM guest | `123` | 0 |
| Reverse native target, ARM-hosted x86 linker | x86_64 host | `reverse-native` | 9 |
| Emitted C, ARM-hosted x86 GCC | x86_64 host | `reverse-c` | 11 |

Each output includes its expected final newline. Every executable also
passes the independent static ELF check. The default-target probe deliberately
supplies bogus `LD`, `CC` and `SASH_RT_LIB`, and still uses the compiler's
actual ARM default. Its build-checkout runtime pathname exists only in the
guest and points to the staged ARM archive; explicit native flags were not
substituted for the default being tested.

These are component results, **not** the remaining full ARM-host native/C
sweeps or wrong-artifact controls.

## Shared gate integration

The adapter now distinguishes controller, compiler kernel and output kernel.
The shared Python bridge is imported by the guest worker rather than copied
as a second implementation. Compiler-local CLI checks use the actual
compiler kernel in both directions; target spec shells and their IPC fixtures
stay in the output kernel. Completion records carry the actual machine as
well as the placement, and each compiler-host/target pair has isolated history.

The reverse command root is a private metadata snapshot of the x86_64
controller's four selected system PATH directories. This is intentionally
not executable copies or a general host filesystem export: sash's command
resolver reads file kind and mode, while generated programs execute the
real commands in the host kernel. The profile records that limited scope.
Same-kernel compilation needs no command-root translation.

Guest GNU-tool validation resolves absolute symlinks inside the supplied
image, not through similarly named controller paths. The init fixture also
supplies guest `/bin/ld` for genuine CLI tests using `PATH=/bin`.

The first real ARM CLI cohort passed 112 of 113 checks. `cli.79` was the
sole failure: its xtrace showed the `unlink` injection did not prevent a
successful overwrite. A separate retained probe measured `unlinkat` on
ARM: no injection and the old `unlink` injection both ran the linker and
produced `new`; injecting `unlinkat` returned EACCES before the linker and
preserved `old`. The fixture now selects and asserts the compiler kernel's
actual syscall, alongside the existing duplication/open selectors.

The first reverse transport control reached ten successful byte, descriptor
and program checks, then hit Python 3.8's missing `Popen(umask=...)` keyword.
The control now scopes an inherited `os.umask` and restores it afterward;
the permission assertion is unchanged. The repeated reverse control passes
all 40 native/C checks, with actual ARM compilation and x86_64 execution.

A separate residency probe compared identical compiler/archive bytes on 9p
and guest RAM, rather than treating the instrumented transport wrapper's
timing as ordinary compiler performance. In its second cohort, raw help
medians were 0.222/0.099 seconds and native compilation medians 3.267/1.138
seconds for shared/both-local inputs. The init fixture therefore copies
compiler binaries and the two selected runtime inputs into guest RAM and
binds them read-only at their unchanged guest paths. No host mount changes;
CLI traces and all compiler outputs remain shared evidence. Guest hashes
must match the selected staged inputs before the controller starts specs.

The first integrated ARM-to-ARM transport run reached 36 passing checks
before the campaign's 420-second limit killed it. Its 36 recorded compiler
operations took 346 seconds, with the slowest instrumented requests around
14 seconds. This is a rejected run, not a transport pass or a completed CLI
rerun. The positive transport limit is now 900 seconds; negative cases keep
their 420-second bound. No helper from the expired campaign remained.

Review also found that the inherited `/tmp` translation was still applied
to reverse requests. A non-executing pre-fix probe showed an x86_64 output
outside scratch being silently redirected into a different scratch path.
Translation now occurs only at ARM-runtime request boundaries; generic
ownership checks do not translate, and the reverse command root does not
invent a controller `/tmp` alias. The focused host controls pin both the
reverse refusal and the valid guest alias, including command-root lookup.
The shared accounting, host controls and static gate pass with unchanged
6926 native and 6673 C plans.

The integrated same-kernel transport retry, `aarch64-h7s5yfl8`, passes all
40 native/C checks and acknowledges all 40 requests, with clean shutdown,
empty owned-child cleanup and unchanged inputs. `aarch64-dlsc1vbl`
separately proves the residency refusal: changing the guest copy's first
archive-member uid leaves real compiler preparation usable, changes exactly
one resident digest and prevents spec startup/acceptance. An early refusal
powers off the guest rather than producing a successful stop acknowledgment.

The next ordinary ARM run passes all 113 native CLI checks, including the
repaired unlink fixture, then exposes two harness assumptions. The two-second
runtime-hang test spends that same budget compiling; its trace shows compiler
timeout, not execution of the sleeping program. The larger tour checker also
hits the ten-second compiler guard. `SPEC_COMPILE_TIMEOUT` now separates
compiler/converter/C-tool budgets from runtime limits, retaining the old
fallback when unset. The adapter explicitly forwards and records both.
Two new `ht` checks delay before the real CLI: each fails against the saved
old common.sh and passes after the repair, in both modes. They add four
mode IDs; the predicted full total is now **13603** (6928 native, 6675 C).

The reverse pathname repair also exposes a tour fixture gap before its
reverse run: `check.sb` had stopped honoring TMPDIR when it migrated to the
deliberately environment-independent constructor. The old test still claimed
a metacharacter-containing parent, but never checked the actual location and
looked only for the retired temporary-name prefix. A hidden snippet now
asserts the real working parent; it makes only `tourgen.2` fail in each
backend before repair. The checker explicitly reads/attests TMPDIR and passes
it to `mkdtemp`, retaining `/tmp` only when absent. The constructor's DD135
contract is unchanged. Cleanup checks all entries in the selected scratch
directory, not an obsolete prefix.

The repaired focused run `aarch64-1cqck7g6` passes all 248 ARM-local
harness/CLI checks, covering both backends. Reverse run `aarch64-gxsk4vvk`
passes all 22 harness checks with actual ARM compilation and x86 execution.
The ordinary full tour render also passes all 75 expected outcomes without
changing the published README.

The next reverse dependency check finds a real environment gap before the
full sweep: the controlled system PATH selects strace 5.5, which lacks
`poke_exit`. The already-installed strace 7.3 supports it.
`aarch64-gxcdo9tf` reproduces the exact `mkdtemp.sh` refusal with zero of
66 checks and no accepted result. This is not a compiler failure.
The adapter now accepts an explicit `target_path`, retaining the old default
and staged-helper precedence. A private selected-tool directory and matching
command metadata can supply the required tracer without a host installation,
general host export or implicit inheritance of the interactive PATH.
This is a reversible environment-selection change, not a compiler contract.
Host controls exercise actual child-process selection and reject relative,
empty-component and non-string paths.
The selected-path control fails against the saved pre-change adapter with
status 127 and the exact missing-tool error, while still choosing the staged
compiler bridge; it passes after the repair. The private reverse profile
adds only a copied, capability-checked tracer and its command metadata,
not the whole Homebrew bin directory. Existing profiles retain their PATH.

The repaired reverse `mkdtemp.sh` run, `aarch64-a43u8hfp`, passes all
132 native/C checks. The complete ARM-local control campaign
`controls-ipiu9gpg` passes all 17 cases. Cancellation and server timeout
both prove a real guest descendant was started, terminated and reported with
no survivors. Reverse `controls-3vm4xrkb` passes its first 13 cases, including
the same descendant checks and the 40-check native/C transport campaign.

Its file-timeout control then rejects the control's expected text, not the
runner's behavior: the actual host file is refused after 0.5 seconds and no
result is accepted. A guest traceback includes the `TimeoutExpired` class
name; the host's caught-exception message does not. Both retained logs contain
the identical command-specific deadline message. The control now asserts that
exact command and 0.5-second limit rather than the exception renderer.
The subsequent campaigns complete the remaining reverse controls and
first-direction preservation, as recorded below.

The full-gate predictions are 13603 checks in each placement, with exactly
13590 passing and the 13 existing C exclusions: four new IDs for ordinary
and first-direction histories, all 13603 for the two fresh ARM-host histories,
and zero flips or retirements. Gates remain serialized. ARM-host runs use
90-second program and 60-second compiler budgets, a 43200-second sweep limit
and a 45000-second outer limit. The largest observed ordinary ARM-host GCC
operation was 22.671 seconds; the compiler's largest was 14.464 seconds.
The first-direction compiler log's maxima were 3.185 and 1.747 seconds,
respectively. The larger sweep bound accommodates the measured emulated
compiler cost without changing a spec's explicit short deadline.

The ordinary full gate and first-direction preservation now pass with those
predictions. `aarch64-fzbuu1ff` has an accepted result, all 96 cohorts,
13603 checks, the exact 13 C skips, four new IDs and no flips or retirements.
The complete ARM-local, reverse and first-direction control sets also pass,
including the repaired command-specific file-deadline assertion.

The first ARM-host full sweep, `aarch64-0bl4_c1q`, is rejected. Stopping its
outer queue initially appeared to stop it; the correction below records
the controller that survived.
Its converter cohort has 187 failures out of 248; the retained xtrace shows
successful conversions accompanied by `shellcheck not available` warnings.
Pre-stop TAP/cohort evidence was copied before termination so shutdown
effects cannot be mistaken for the original failures. The reverse full sweep
did not start. This exposes a missing compiler-environment dependency, not
evidence of a code-generation failure.

A new private image adds the verified Debian ARM ShellCheck package through
the existing overlay builder, leaving the original image and host unchanged.
ShellCheck joins the declared compiler-tool inventory, checked in the actual
compiler kernel before spec startup. The package is Debian `0.9.0-1` for
arm64; the host installation is independently version 0.10.0, not an assumed
version match.

The repaired converter passes all 248 checks in each ARM-host placement:
`aarch64-3189s8ft` runs the spec shell on ARM, and `aarch64-tdbt5t7c` runs it
on x86_64. Each acknowledges 410 ARM compiler/converter requests and passes
the ordinary input-integrity and shutdown checks. No lint suppression or
weakened stderr assertion was needed.

The separate missing-compiler-helper control passes on ARM-local
(`controls-nz8tzreq`), reverse (`controls-s6h4rfjy`) and x86_64 compiler-host
(`controls-9nmcj209`) placements. The last also repeats positive transport.
This extends the completed control sets to 18/18/17 cases, respectively.
The old image independently refuses `convert.sh` before readiness or any
spec starts: `aarch64-3kmuqdd6` names missing ShellCheck and powers off.
The private assertion initially expected exit 1; inspection confirms the
controller's existing infrastructure status is 125. The retained guest
trace and absent readiness/cohort/result files pin the intended refusal.

Before restarting the full ARM-host gates, the ARM-local history has zero
run rows and reverse history does not yet exist. Both therefore still
predict 13603 first-ever IDs, zero flips and zero retirements. The ordinary
and first-direction histories have already recorded their four additions;
any later preservation sweep predicts zero new IDs.

The first restart, `aarch64-ety6v4qa`, refuses the history lock before
starting a guest. The lock is correct: the earlier stop terminated the
outer shell but left an orphaned `timeout`/`mk` chain and the rejected
`aarch64-0bl4_c1q` controller running. Its 23 completed cohorts contain
3261 checks, and no partial rows were imported. The AI's earlier claim
that no command remained was wrong.

The actual lock owner, PID 2879910, was verified against its exact command,
cwd and log destination before receiving SIGTERM. Its normal cleanup
terminates the guest and reports one orphaned helper removed; all captured
owned processes cease running and the real history lock becomes available
without deletion or bypass. The private process-recovery record retains
the identities and outcomes.

The first ShellCheck-focused runs overlapped that rejected predecessor.
Their assertions passed, but they do not satisfy DG's serialized-guest
constraint. Their serialized replacements now pass:
`aarch64-ndz8wmbp` (ARM-local converter) and `aarch64-4faqwas5`
(reverse converter), each with 248 checks and 410 acknowledged requests;
`controls-z26efdmt`, `controls-op6ccjcw` and `controls-axnk3n5h`
repeat the missing compiler tool case across all three placements, with
positive first-direction transport too. The old image again refuses
ShellCheck before readiness in `aarch64-qh14ckch`. Earlier ordinary/
first-direction full passes and the preceding complete control campaigns
predate the orphaned sweep and remain unaffected. The final ordinary
`mk -p 1 test` also passes.

The subsequent ARM-local full sweep, `aarch64-8nm793h4`, completes 23
cohorts and 3261 native checks before being stopped for two failures.
`filetest.sh`'s `ft.2` and `ft.3` compile and run successfully but answer
`no` where their modified-since-read fixtures require `yes`. The xtrace
records the actual touch commands and outputs; it does not yet establish
the timestamp state at execution. The subsecond fixture on guest-local
tmpfs passes. No compiler/runtime cause is inferred from that distinction.

The verified controller receives SIGTERM, its captured descendants exit
and the actual lock is released; the ARM history still has zero rows.
The reverse full sweep has not started. A private six-case staged-only
diagnostic, `aarch64-jlux_6u8`, reproduces exactly `ft.2`/`ft.3` and records
timestamps before and after each compiler/program call. Their atimes are
already current rather than the requested 2023 dates before compilation,
and remain unchanged through compilation and execution. The compiled `no`
answers are correct for that actual input. `ft.4` passes despite its atime
also being wrong, so output assertions alone did not protect the fixtures.

Moving them to tmpfs does not repair the construction: the new precondition
fails locally too. Host coreutils 8.30's create/open route calls
`utimensat(0, NULL, ...)` successfully but leaves atime current.
Python's path-based `os.utime` preserves both requested stamps. Actual
`touch -c` tracing shows a pathname `utimensat(AT_FDCWD, path, ...)` without
opening the fixture, and both stamps remain correct. This is not evidence
that 9p alone caused the failure; no underlying kernel/tool defect is
claimed repaired.

The final fixture change retains the original relative paths and language
assertions, uses `touch -c` on the already-created files, and checks actual
whole-second atime/mtime before all four pinned `-N` cases. The existing
subsecond case remains on tmpfs and keeps its nanosecond precondition.
Both complete local cohorts pass 115 checks, with no compiler/runtime edit
or plan change. A staged-only removal of `-c` checks that the new fixture
guard refuses before `ft.2`, rather than allowing a misleading test result.

The first such run, `aarch64-uqnkoi5f`, does refuse at that guard: the guest
file returns 1 and only `native:ft.1` reaches the TSV. Its private verifier
initially expects the wrong outer status. The adapter correctly rejects the incomplete
1/115 file before recording a cohort and exits 125. The corrected verifier
requires that accounting refusal, the actual guest status/message, the
single TSV row, no accepted result and unchanged live inputs. The initial
failed verifier and its logs are retained separately.
The corrected control passes as `aarch64-tq1v2zzk`; ARM-local whole-file
acceptance is now running in `aarch64-s0vppjne`. The owned host tmpfs
diagnostic file and directory have been removed; their syscall traces remain.

The serialized replacement queue runs that control and complete filetest
cohorts in all three QEMU placements, then the ordinary and two ARM-host
full gates. The fresh ARM histories still contain no runs; their predictions
remain NEW13603/FLIPS0/RETIRED0/TOTAL13603. Ordinary preservation predicts
NEW0. The queue owns each actual controller directly and stops it on a
failed completed cohort rather than spending the rest of a full sweep on
known-bad inputs. Both complete ARM-host acceptances remain outstanding.

The timestamp repair now has complete focused acceptance in all three
placements: `aarch64-s0vppjne` (ARM-local), `aarch64-gtcvyaiy` (reverse)
and `aarch64-ou_jsyfs` (first direction), each 230 checks and 417 acknowledged
compiler requests, with accepted shutdown/input records. Their elapsed
times are 1160, 510 and 330 seconds respectively. The ordinary full gate
also passes at rows 7773564-7787166: 13603 checks, 13590 passing, the exact
13 existing C skips and no new IDs, retirements or flips. Its independent
liveness control reports 246 historical changes.

The subsequent full ARM-local run, `aarch64-xn94739l`, completes 42 native
cohorts / 6002 checks before stopping on one failure in `terminal.sh`.
The real xtrace identifies `migratea.47`: the unchanged 65-level capture
case is cancelled by the harness's 60-second compiler timeout, before
there is any runtime verdict. Its bridge fault records that cancellation,
not a completed compiler error. No assertion or nesting depth was reduced.

The queue signals its actual controller; both that PID and the one
controller-reaped helper are gone, and the original advisory lock is
available. ARM-local history remains empty; reverse full history is still
absent. A private staged-only compiler-local probe now runs the same
source and assertions, with per-call timing and a 300-second compiler
budget. It deliberately excludes transport to distinguish actual compiler
time from the separate 60-second bridge / 120-second client limits.
This is a diagnostic, not full-cohort or matrix acceptance. The first
timing wrapper polluted `$rerr` with its own Bash xtrace; the controller
baseline caught that before any ARM run. Routing the probe's xtrace to a
separate descriptor preserves the stderr assertion. Both controller
backends then pass, with two-second compiler calls and subsecond runtime;
the corrected ARM measurement completes as `aarch64-bmb8nqmr`.

The ARM compiler takes 66 seconds for native output and 63 for C emission;
ARM GCC takes another 40 seconds. Both generated programs preserve the
original output/status/stderr assertion, and the diagnostic shuts down
cleanly with no leftover children or changed live inputs. It has zero
bridge requests by design, so it establishes finite compiler work, not
transport acceptance. The 60-second guard was shorter than valid work.

The adapter's request ceiling is now 180 seconds and its client's independent
alarm 240 seconds. The existing actual-client timeout control keeps its
15-second observation margin, and its enclosing control budget allows the
longer alarm plus startup/cleanup. No source assertion, capture depth or
runtime hang guard is relaxed. The follow-up suite selects the existing
`SPEC_COMPILE_TIMEOUT=180` knob. This is bounded harness headroom for measured
emulation cost, not a compiler or language change.

The failed full phase took 14502 seconds for those 6002 native checks,
including 6281 completed compiler requests. The next full runs allow an
18-hour sweep, plus startup/shutdown margin, rather than expecting the
remaining native checks and the whole C mode to fit into the earlier
12-hour allowance. Ordinary preservation and actual deadline/cancellation
controls precede the new complete sweeps.

At 2026-11-30 17:39 UTC, all five selected real controls pass in each
placement: `controls-64h9ufrr` (ARM-local), `controls-fgjvze7h` (reverse)
and `controls-44bdptru` (first direction). Complete terminal cohorts pass
too: `aarch64-t5tzrft3`, `aarch64-q8u75rca` and `aarch64-c2rk6hu1`,
respectively, each 158 checks and 218 acknowledged compiler requests.
The selected reverse strace hash is unchanged before and after both
reverse phases. Ordinary preservation passes again at rows 7787167-7800769:
13603 checks, the exact 13 existing C skips, no flips/new IDs/retirements,
and the live comparison controls still detect their deliberate changes.

Full ARM-local run `aarch64-84r9rxv6`, started at 12:22:59 UTC, has now
passed all 48 native cohorts / 6928 checks. C mode is underway: the first
two completed cohorts account for 115 checks and the arithmetic cohort
is running. This is progress within one continuing guest, not full
native/C acceptance. Reverse full execution remains queued afterward.

## Native ARM VM

DG supplied a Debian AArch64 VM and requested trying the sweeps there,
including installation of needed software. Initial noninteractive sudo
was unavailable; DG made it passwordless and explicitly chose to let this
independent run overlap the existing QEMU queue. That is permission for
separate machines, checkouts and histories, not concurrent sweeps sharing
one database or a relaxation of serialized QEMU guests.

The VM runs Debian 12 on `Linux 6.1.0-56-cloud-arm64`, with four CPUs and
about 16 GiB RAM. The AI installed Debian build-essential, Git, certificates,
pkg-config, SQLite, strace, ShellCheck and squashfs-tools. A newly created
owned workspace contains the source checkout and private toolchains;
no existing checkout, global shell startup file or host source was replaced.
The transferred Git bundle, exact working-tree patch and both actual ignored
Cargo lockfiles reproduce HEAD `83a8c60d` plus the measured changes.
All 183 sealed source/lock files verify. No controller spec history or
credentials were copied, and SSH agent forwarding is disabled.

Private Rust/Cargo 1.98.1 and Go 1.26.1 match the controller, as does
`github.com/sgrankin/mk` at
`v0.0.0-20260226143916-183147f76d6f`. Official installer/archive hashes
were checked; the VM's Debian tool versions are recorded independently.
The static gate passes at 13603. Both workspace dependency fetches use
`--locked`, and the final source/lock verification still passes.

The first bootstrap stopped at the AI's malformed strace capability probe:
`when=1000000` was rejected. Debian strace 6.1's help lists `poke_exit`,
and the otherwise identical command succeeds with `when=100`.
The option, not the feature, was the problem. No newer strace was installed.
The exact upper counter limit was not measured, nor does accepting an option
alone prove a memory modification occurred; the actual fault specs remain
the execution check. The failed bootstrap and original script are retained.
Only its unfinished tail was resumed, without repeating clone/install work.

The supervised native VM gate started at **2026-11-30 21:26:38 UTC**.
It runs `mk -p 1 gate`, including an actual native compiler/runtime/helper
build and all component tests before both spec modes. Predictions for this
fresh history are NEW13603/FLIPS0/RETIRED0/TOTAL13603, with exactly the same
13 existing C skips. The gate has its own lock, bounded subprocess group,
source checks before/after, artifact-machine checks and owned-child cleanup.
Its sweep limit is 90 minutes and whole-gate limit two hours; compiler and
program budgets remain 180 and 90 seconds, respectively.

Startup verification observes the real ARM build, not a copied compiler or
an accepted result. The VM's runtime builds in 3.93 seconds; the compiler
dependency build is underway. The existing ARM-local QEMU sweep continues
unchanged, and its reverse full phase remains queued. Neither this native
VM run nor either full ARM-host QEMU placement is accepted yet.

The VM gate completes successfully at **21:33:22 UTC**. The full cold
build/unit/gate run takes **404 seconds**, including **250 seconds** for
the native/C sweep. All 240 compiler, 27 converter and 20 expansion Rust
tests pass, as do the C-component checks and static gate. The fresh database
contains exactly rows 1-13603: 6928 native checks and 6675 C checks,
13590 passing and the exact 13 expected C skips. There are no failures,
flips, retirements, ghosts or plan mismatches; all 13603 IDs are first-ever
in this independent history.

Historical liveness is correctly zero in a fresh all-green database.
The separate comparison control still demonstrates regression, recovery
and a new ID; no copied or fabricated baseline was needed. The gate's
post-run source/lock verification passes, all five built tools have the
actual AArch64 ELF machine, and compiler/helper/runtime hashes are recorded.
The supervisor reports no leftover helpers; its controller and mk PIDs
are independently confirmed gone after completion, and the original lock
can be acquired without deletion.

The complete gate log, exact source manifest, tool versions, fresh spec
database, sweep/accounting artifacts and full spec xtraces are retained
in private native-VM acceptance evidence, separate from the controller
and QEMU histories. The VM's checkout and working tools remain available.
This supplies full AArch64-to-AArch64 native/C acceptance and makes three
accepted matrix cells. It does not replace reverse-cross execution:
ARM-to-x86_64 full acceptance remains queued after the continuing ARM-local
QEMU run. At the VM's completion, that emulated sweep has been running
over nine hours and is still in C mode; its eventual result remains a
separate adapter/placement check.

## Remaining work moves to the native VM

At 21:57 UTC, DG directed: "do the remaining work using rerd; stop qemu
unless it is essential to the result". This supersedes the earlier
independent-parallel arrangement. The AI verified the actual controller's
PID/command and signalled it through a pidfd. The controller, guest and
outer queue exit; the queued reverse QEMU run never starts. All 81 completed
cohorts are preserved, with no accepted result or partial-history import.
The original history lock is available without deletion. This was an
intentional cancellation, not a newly observed compiler failure.

The native VM lacked the reverse GNU compiler. After that actual prerequisite
check failed, the AI installed Debian `gcc-x86-64-linux-gnu`,
`binutils-x86-64-linux-gnu` and `libc6-dev-amd64-cross`, under DG's existing
software-installation authorization. The resulting compiler reports
`x86_64-linux-gnu`; GCC is 12.2.0 and binutils 2.40.

The remaining placement keeps compilation and linking on native ARM, but
the spec shells, generated x86_64 executables and runtime fault injection
on the x86_64 controller. Compiler-kernel `cli.sh` stays on ARM. A private
session-only SSH transport reuses the existing bridge's argument validation,
execution, artifact checks, acknowledgements and cohort accounting.
Identically named owned scratch directories exchange selected input/output
bytes and command-resolution metadata; they do not share kernel IPC.
No checkout, home directory, credentials or SSH agent is exposed.

The accepted native compiler, converter and runtime copies match their
recorded hashes, and all 183 VM source/lock identities still match the
original sealed tree. Local transport controls preserve a large binary frame,
reject truncated/oversized/stalled frames, and exercise scratch type/mode
transitions. The first isolated reverse workspace is staged; actual remote
transport and the full reverse sweep remain to be proved.

### SSH transport controls and focused execution

The actual native-ARM server now compiles both native and emitted-C programs,
and the x86_64 controller executes them with exact `A\0B\n` output and status
7. Source paths include a newline and output paths include spaces. A normal
source refusal preserves the previous output; a successful no-output linker
is refused and removes the old destination on both endpoints. These are
actual compiler/tool invocations, not imported results.

Startup refusal, cancellation after a real linker starts, and disconnect
during that linker all leave no accepted completion and remove the owned
remote processes. The server records its stopped state. Constructor and
pre-driver failure paths now have the same cleanup ownership as normal
execution.

The first focused run exposed a private transport race, not a compiler
failure: it published the client's completion before checking the copied
artifact's identity. The client could run and remove that artifact before
the check. Publication now follows artifact verification and accounting.
A deliberately corrupted transferred artifact proves that the failure
publishes no completion; an ordinary output literally named `result` remains
valid and is not mistaken for a protocol record.

Two initial private-control assertions were too strong: GCC 12/binutils
2.40 emits its existing missing-`.note.GNU-stack` warning for the x86 runtime
archive, and sash's missing-output diagnostic names the path/ENOENT rather
than the words "linker output". The corrected controls retain those actual
diagnostics, require the actual compiler status and artifact behavior, and
assert runtime stderr independently. No suite assertion or compiler policy
was weakened, and no stack-permission change was made.

The corrected focused run, `safebash-rerd-reverse-84rlp8nr`, passes 884 checks
and 1,097 remote compiler requests in 93 seconds. It covers `terminal.sh`,
`cli.sh`, `convert.sh`, `filetest.sh` and `harness.sh` in their existing modes.
All ten cohort records match: compiler-local CLI checks on AArch64, runtime
cohorts on x86_64, and an explicit zero-check C converter record. Complete
xtraces, source/tool identities, acknowledgements and shutdown are retained.
The full reverse sweep starts with a fresh isolated history and predictions
NEW13603/FLIPS0/RETIRED0/TOTAL13603/SKIPS13. QEMU remains stopped.

### Long-path transport repair

The first full SSH-backed sweep, `safebash-rerd-reverse-91lvqa12`, stops
after 24 completed native cohorts and 3,527 checks. The actual `glob.sh`
xtrace identifies its genuine long-path fixture: nested 240-byte directory
components and a long filename make the absolute path exceed `PATH_MAX`.
The private metadata copier calls `lstat` with that complete path and fails
with `ENAMETOOLONG` before compilation. This is a transport defect, not a
compiler or glob failure. The partial run has no acceptance, and its remote
server is confirmed gone.

The AI changed the private copier to traverse with directory descriptors
and to create, remove and restore modes through componentwise, no-follow
directory opens. Descriptor lifetime covers each operation; saved modes
retain logical scratch names, not expired `/proc/self/fd` paths. Metadata
socket placeholders use socket inodes without binding a long pathname.
The fixture, compiler, suite assertions and public adapter are unchanged.

A deterministic 4,999-byte-path control fails with errno 36 on the frozen
old transport and passes on the repair. All 25 metadata entries round-trip,
including a zero-mode file, FIFO, symlink and socket. File-type transitions,
zero-mode directories, complete removal, parent-symlink refusal and descriptor
cleanup pass. Real ARM native/C positive controls still preserve exact binary
output/status, source-refusal behavior and clean server shutdown.

The repaired transport's actual `glob.sh`, `filetest.sh` and `harness.sh`
run, `safebash-rerd-reverse-9c6ijogx`, passes all 526 checks in six native/C
cohorts, with 829 acknowledged ARM compiler requests. It takes 183 seconds;
all sealed source/tool identities and remote shutdown checks pass. A new
full sweep, `safebash-rerd-reverse-25zqzcot`, starts from fresh isolated
history with the same NEW13603/FLIPS0/RETIRED0/TOTAL13603/SKIPS13 predictions.
Neither partial results nor a copied baseline are imported.

## Complete native ARM reverse gate

The repaired full run completes at **2026-11-30 23:15:23 UTC**, having
started at 22:54:26. The sweep takes **1246 seconds (20m46s)**; the complete
reverse run takes **1257 seconds (20m57s)**. It passes the original
NEW13603/FLIPS0/RETIRED0/TOTAL13603/SKIPS13 predictions:
6928 native checks, 6675 C checks, 13590 passing and the exact 13 existing
C skips. There are no failures, plan mismatches, ghosts or retirements.
Fresh-history liveness remains correctly zero, with independent regression,
recovery and new-ID controls passing.

All 96 file/mode cohorts complete. The two C native-only files have explicit
zero-check, nonexecution records; they are neither missing cohorts nor
synthetic skipped checks. The 226 compiler-local CLI checks run on ARM;
runtime spec shells, generated x86_64 programs and kernel fixtures stay on
the x86_64 controller.

The ARM server acknowledges **17600 unique compiler requests**: 13640 sash,
3638 GCC and 322 converter requests. The log and final acknowledged-ID set
match exactly; there are no faults or pending requests. Recorded ELF
artifacts have the x86_64 machine: 7344 executables and the two intentional
`gcc -c minimum.c` relocatable objects. The latter are object-file controls,
not executed programs. Normal source refusals remain ordinary tested results,
not infrastructure errors.

An independent read-only database comparison checks every ID/status in both
directions against the accepted native ARM database and ordinary controller
rows 7787167-7800769. All sets agree exactly. The ordinary database still
ends at 7800769. Its history is neither imported into the fresh reverse
database nor modified by target execution.

All 183 source/lock entries still match on both machines. The eight remote
tool/runtime/transport/plan identities also match their sealed inputs.
The reverse gate reuses the exact ARM build and unit-tested artifacts from
the accepted native ARM gate; it does not claim a second `mk test` run.
The final source manifest remains
`6a851b42cd6ee32bdb249bfca4d7542901e236e7e2444d630235602db5f54658`.
Both local driver PIDs and ARM server PID 214567 are gone. The server records
`finished=true` with no reaped leftovers; the original history lock is
available without deletion. QEMU remains stopped.

## Matrix acceptance and snapshot scope

| Compiler host | Output execution | Accepted full checks |
|---|---|---|
| x86_64 Linux controller | Same controller | 13603 |
| x86_64 Linux controller | AArch64 Linux QEMU guest | 13603 |
| Native AArch64 Linux VM | Same ARM VM | 13603 |
| Native AArch64 Linux VM | x86_64 Linux controller | 13603 |

Every cell has 13590 passing checks and the same 13 intentional C skips.
Compiler-kernel CLI checks are included in those counts but separately
identified; not every check in a cross run executes the selected output ISA.
The public QEMU adapter has actual controls and focused cohorts in all three
placements. The ARM-local full QEMU run was intentionally interrupted, and
the queued reverse QEMU full run never started. Native hardware supplies
their matrix evidence instead, as DG directed; the private SSH transport
does not become a public runner interface.

The four full runs are **not claimed to use one identical harness snapshot**.
The accepted first-direction QEMU run, `aarch64-fzbuu1ff`, precedes changes to
`contrib/qemu-spec-check.py`, `contrib/qemu-spec-client.c`,
`contrib/qemu-spec.py` and `spec/filetest.sh`. Its ten recorded compiler,
helper, toolchain and image artifacts remain byte-identical. The later
deadline/transport controls, timestamp-construction negative control and
native ARM gates cover those changes; compiler/runtime source is unchanged.
`matrix-before-publication-identities.json` records the exact comparison.
Both native-VM runs use the same 183-file measured source/lock snapshot.

## Evidence preservation and closeout

Private evidence lives under `files/aarch64-linux-cross-20261128/`.
`rerd-final-acceptance.json` records the independent final comparison,
cohorts, timings, request counts, source identities and shutdown.
The complete accepted reverse evidence is archived separately on both
endpoints, with manifests recording every member's size and SHA256:

| Archive | Regular members | Compressed bytes |
|---|---|---|
| `rerd-final-controller.tar.gz` | 123323 | 21156471 |
| `rerd-final-arm.tar.gz` | 123213 | 17837839 |

The controller archive SHA256 is
`98868acd67ada151c60a7f6c907e7845648e0d80412fbfcb71882520f3a95b41`;
the ARM archive's is
`78304a49c20b36ef4e60fafcd54108917b0df58aa540a2d820d24e35e58729c2`.
Each was byte-checked against its original files. The downloaded ARM copy
was independently checked again for archive hash, exact membership and
every member's bytes. Logs, full xtraces, acknowledgements, gate accounting,
source manifests and the private transport's controls remain available.

Eleven earlier completed control, failed and focused attempts are preserved
in `rerd-previous-controller.tar.gz` and `rerd-previous-arm.tar.gz` with their
per-member manifests. Their recorded server PIDs are all absent. The failed
long-path transport remains frozen beside the repaired implementation and
its deterministic negative control; failed attempts are not acceptance.

The AI reconciles DD129, public platform descriptions, status and the two
delivery owners with this evidence. The compiler-host matrix and AArch64-first
coordinator are complete on `aarch64-linux-cross`; main adoption remains DG's
separate decision. The working ARM checkout and tools are retained.
Yocto integration, lockfile enforcement, C-oracle link policy, the separate
C++ effort and fresh coverage remain outside this completed delivery.
