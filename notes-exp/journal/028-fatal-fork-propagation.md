# Fatal fork is not a handled result

**2026-12-01.** DG's accepted DD16/current-main alignment supplies the policy: native DD130
makes failed fork fatal, including under ordinary result handling or discard.
The AI implemented this bounded runtime prerequisite on
`cpp-current-main-integration`, following the published exit/fail component
`c0a08fe6`. Native main and the original experiment checkout remain separate.

## One producer, two terminal boundaries

The shared launcher formerly threw public `SetupError`. Inspectable command,
reader, and pipeline wrappers caught it and returned an ordinary failed
result, allowing execution to continue.

It now throws private `platform::ForkError`, a distinct `std::system_error`.
Existing recoverable catches therefore cannot consume it. The main/EXIT
boundary reports its errno/context diagnostic and enters ERR once; the ERR
boundary reports and terminates directly. Both use status 1, matching native
`guard_pipeline_setup`'s unconditional fork-abort path, not the C++ generic
setup-error status 2. Error construction can still allocate, as before;
allocation failure already has its own fatal route.

No public result alternative, generic exception catch, or per-call fatal
flag was added. Other setup classifications and returned pipeline aggregation
are unchanged. ERR call attempts remain outside the first slice.

The existing ownership order does the cleanup: pipe owners unwind before
child owners wait. Thus a partially launched pipeline closes its remaining
endpoints and reaps every started child before ERR. No partial result is
published, no consumer runs, and no child is force-killed. Pre-exec child
code is unchanged and still cannot allocate or unwind parent ownership.

## Existing fixtures extended

The first-fork fixture now has nine cases: main, EXIT, and ERR, each using
`try_execute`, `try_read_from`, or `try_capture_pipeline`. Every launch is
injected with EAGAIN. Each case checks status 1, once-only routing, no
continuation/consumer, unchanged capture target, one exact diagnostic,
unchanged descriptor state, and no outstanding child.

The later-pipeline fixture fails the second fork while an endless producer
is still alive. ERR itself checks that the started child has already been
reaped. The producer cannot exit before the selected entry while its reader
is retained, avoiding strace's restarted-entry counting trap.

The fixtures capture diagnostics inside an outer runtime driver; redirection
requires driver-owned channels. The first draft attempted redirection outside
that driver and failed before fork. That invalid draft is not accepted
negative evidence. The wrapper adds no fork. Final tests use native's
status 1, not the initial draft's old generic status-2 expectation.

The error showcase's two existing fork scenarios now expect status 1.
Other injected non-EINTR failures retain status 2. DD02/DD03/DD15, the
runtime reference, contributor guidance, and low-level tour agree.

## Evidence

The final test bytes linked against the frozen original archive fail both
selectors for the intended logical assertions: the first launch resumes a
handled result; the partial pipeline reaches EXIT instead of ERR. Actual
injected clone records accompany both failures.

Three private archive reversions were compiled independently, replacing only
the relevant object while byte-checking all other archive members:

| Reversion | Required failure |
|---|---|
| Launcher throws `SetupError` again | First-fork routing fails; partial pipeline wrongly selects EXIT |
| Remove main/EXIT's fatal-fork catch | First-fork routing fails after one injected launch |
| Remove ERR's fatal-fork catch | Main/EXIT cases pass; ERR routing fails on the seventh injected launch |

The positive first-fork selector records exactly nine injected clones;
the later-pipeline selector records one injected second clone. Private
reversions never modified the production sources or archives, whose
identities are checked before and after the controls.

GCC and Clang `fault-test` pass: 73 ordinary runtime groups, fifteen
handwritten goldens, and the existing syscall/ownership controls, including
these extended selectors. The error showcase passes all 169 cases.
Supported GNU ASan passes the ordinary groups and goldens. Focused GNU
UBSan retains every sanitizer category and passes lifecycle plus both
injected fork selectors; its traces also show nine and one injections.
No sanitizer category or real fault fixture was disabled.

Formatting and shell syntax pass. An additional ShellCheck comparison
reports the same five pre-existing findings on the original and changed
showcase runner, with none introduced by the status migration. They are
not represented as a clean ShellCheck run. Full/combined UBSan remains
separately owned; ASan under ptrace and fresh Apple execution are not claimed.

Evidence is retained in the session's `cpp-baseline-20261201` directory:
`fork-before`, `fork-positive`, `fork-reversions/results.json`,
compiler/sanitizer/showcase logs, and the ShellCheck comparison.
No fresh native sweep or coverage run was needed: compiler/runtime/spec
sources and products are unchanged, with the accepted native history still
ending at row 7841683.

## Remaining roadmap

This closes the bounded fatal-fault classification item, not runtime
alignment or generated-code acceptance. Sorted source key snapshots,
typed collection forwarding/lifetimes, complete-batch publication, values,
source capture outcomes, and generated driver metadata remain.
Shared checked-source/fact retention is the other ready root; canonical
JSON and the independent Rust consumer still follow it.
