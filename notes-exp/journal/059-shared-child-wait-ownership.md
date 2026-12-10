title: Shared public and private child outcomes
date: 2026-12-04

# Shared public and private child outcomes

The [process/reader owner](../tasks/cpp-process-reader-emission.md) needs
public waits and private reader completion to cooperate. A source wait can
reap a producer before its reader scope finishes. Waiting again at cleanup
then loses the real outcome to `ECHILD`; treating that as success would hide
a failed producer.

This prerequisite adds a shared runtime outcome authority. It does not yet
emit source jobs, waits, streaming readers or general captures.

## Retain outcomes in the existing owners

`WaitResult` returns the actual reaped PID and a typed exit, signal or
`std::error_code`. `wait_child` performs a fresh kernel wait; its numeric
projection is the exit code, `128 + signal`, or -1 on a wait error.
An exit of 7 is a successfully reaped child, not a failed wait.
The API owns no source `$?`, `getcpid`, `waitstatus` or signal checkpoint.

Private `Child` instances already have stable addresses: standalone owners
and a pre-sized pipeline vector of optionals. An intrusive, process-local
list joins those owners to one shared kernel-reap path. A successful public
wait records the raw terminal status directly in the matching owner, with
no allocation. It clears the pending PID so later kernel PID reuse cannot
match an already completed owner. Raw exit zero is retained too.

Private completion uses that retained outcome. Public waits never
replay it; an error or another wait cannot erase it. Unregistered but
genuinely process-owned children remain publicly waitable. Reader cleanup
still closes endpoints before waiting, preserves all stage outcomes and
uses DD03's first-in-source-order failure selection.

Creating-process identity protects both cached and pending ownership.
A forked child cannot complete an inherited parent owner, and the registry
localizes before new child ownership or kernel results are recorded.
This is not yet complete generated-child initialization: inherited private
endpoints, lexical readers, handlers and safe body termination remain with
the process owner.

Public EINTR returns immediately. Internal ownership completion retains its
existing EINTR retry behavior. An omitted selector means wait-any; explicit
signed selectors use POSIX `waitpid` semantics after an i64-to-`pid_t` range
check. Unrepresentable operands return `invalid_argument`, never truncate.

That selector API follows DD126, but current native still collapses
nonpositive source operands to wait-any. The consumer does not emit source
waits yet. Its eventual mapping must account for this distinction rather
than silently claiming that native already implements the library contract.

## Regression controls

Two normal runtime groups cover public outcomes and retained reader
outcomes. Cases include named/any-child waits, zero and nonzero exits,
signal-versus-exit identity despite equal numeric projections, repeated
`ECHILD`, allocation-failure scope, signed selectors, another process group,
an unregistered raw child, multi-stage and nested readers, unwinding after
a public reap, and forked-cache isolation.

A Linux fault fixture injects EINTR at the first public wait, asserts its
immediate error, then verifies that private completion still obtains exit
7. The trace must contain both the injected interruption and the real
terminal result. Without injection, the fixture fails its interruption
assertion; the ordinary internal-wait interruption fixture still retries.

Four independently compiled private runtime mutations fail their intended
assertions:

| Mutation | Observed regression |
|---|---|
| Retain only internal/retrying waits | Reader completion loses a public reap |
| Retain in the list head instead of the matching PID | Multi-stage outcomes attach to the wrong owner |
| Return a cached status before checking process ownership | A child adopts its parent's completed owner |
| Retry public EINTR | The public interruption is hidden |

All four controls build and fail with status 1. Production sources were
not mutated for them. Linking the new tests to the original archive also
fails because the public API is absent; that is API-absence evidence, not
a behavioral before-control.

## A coupled build-gate repair

Closeout compared each generated manifest's validator hash with its selected
build's actual helper. Both the GCC and Clang campaigns had generated through
`build/sash-regex-check`, even with `BUILD=build/gcc` or `BUILD=build/clang`.
The helper I/O checks used the correctly selected helper, so those checks
alone could not expose the mismatch.

The cause was the top-level assignment
`REGEX_VALIDATOR=$BUILD/sash-regex-check`: mk resolved it before applying
the command-line `BUILD` override. Existing default-directory products hid
the wrong path. This was not a different regex policy or an engine failure.

The default is now resolved by the recipe shell from the effective `BUILD`.
An explicit `REGEX_VALIDATOR` still wins, including a helper pathname with
spaces. Two permanent controls in the existing consumer harness run the
actual mk recipes in an isolated directory, mocking only their external
build/generator tools and observing both helper arguments. The selected-build
case fails against the old mkfile and passes after the repair; the explicit
override passes both.

The original wrong-helper logs and manifests are retained. Corrected GCC
and Clang generation now use their selected helpers and pass all 95 consumer
boundary groups, 21 native common-contract comparisons and 22 generated
executions each. GNU ASan replays the corrected GCC corpus successfully.
The earlier wrong-helper runs are not counted as fresh selected-helper
admission.

## Platform and preservation acceptance

GCC, Clang and GNU ASan pass 76 runtime groups, fifteen handwritten goldens
and four helper I/O cases. GCC's full fault target passes. Both complete
Linux error showcases pass 169 cases; GNU ASan passes the 85 basic cases.
Formatting passes. The previously recorded five ShellCheck findings remain;
this is not a claim that the existing showcase script is lint-clean.

Actual Apple acceptance uses macOS 26.5.2/Darwin arm64 and Apple Clang 21.
The fresh runtime passes the same 76 groups, fifteen goldens and four
helper I/O cases. A session-only SSH executable forwards literal requests
to that actual helper; 95 host-side consumer boundary groups use it, and
the separately admitted corpus passes 22 executions on Apple.

All 85 staged source/helper/example/build inputs and all 370 staged corpus
files were hash-compared with their local counterparts. Only the mkfile and
consumer-harness repair needed restaging after the runtime run. They are
not runtime source inputs in the replay manifest, and the four accepted
Apple runtime/helper products remain unchanged. No complete Apple basic
showcase pass is claimed: journal 058 records its unchanged platform-specific
ignored-SIGCHLD expectation.

The ordinary native gate passes with no predicted behavior or inventory
changes:

```sh
timeout 900 env NEW=0 FLIPS=0 RETIRED=0 \
  TOTAL=13774 SKIPS=22 mk -p 1 gate
```

Rows `8239346-8253119` exactly preserve the identities and statuses in
`8225572-8239345`: 7,016 native passes, 6,736 C passes and 22 C skips.
There are no failures, flips, additions, retirements, ghosts or plan
mismatches. Rust units are 293/27/20, historical liveness is 246 and the
sweep takes 387 seconds.

The gate passed on its first run. A subsequent private JSON report wrongly
assumed that `sqlite3 -json` writes `[]` for an empty result; it writes empty
stdout. Only that read-only report was corrected and repeated. The complete
command timing was not retained. The later C++ build-harness repair changes
no native gate input and does not justify another native sweep.

## What remains

All nine generated-process obligations remain open. The next mechanisms
must launch arbitrary generated stage evaluation concurrently, preserve
child-local argument/setup/body execution, isolate inherited descriptors and
provide lexical parent readers and source control transfers. The existing
synchronous external-exec handshake cannot wrap arbitrary stage evaluation
that might wait for a later stage to launch.

Ordinary native single-external jobs were also measured against both
integration and protected-main compilers. They still fork a checked wrapper
and the command; `$!`/`wait` name the wrapper. Explicit `exec cmd &` uses
one fork and names the actual command, without a wrapper diagnostic.
The accepted direct-exec default and redundant-prefix rejection remain
pending native policy and must ship together, not be assumed implemented.

Source latches, persistent descriptors, replacing exec, general captures and
actual clean-buffer transport retain their owner. No eager spool, automatic
force-kill or runtime timeout has been added. Signals, ERR attempts and
common directory selection keep their independent delivery owners.

Evidence remains in the session's `files/cpp-child-outcomes-20261204/`:
frozen sources/archive, four compiled controls, platform/fault/showcase logs,
original and corrected helper-selection evidence, Apple staging identities,
generated acceptance and the native gate report. Native main, the original
experiment and both detached reference worktrees remain protected.
