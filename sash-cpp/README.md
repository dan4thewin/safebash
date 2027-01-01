# sash-cpp

An in-tree, independent C++17 runtime and source-shaped sash transpiler.
The [Rust JSON consumer](transpiler/README.md) implements a bounded,
signal-free first slice with regex, bounded pipelines, parent readers, jobs,
close, lazy persistent redirects, general process replacement, kernel-backed
or compiler-managed buffer captures, eligible named-predicate conditions,
ordinary checked file slurps and redirected discard/compatible forwarding,
including returned tests, arithmetic predicates, negation, lazy lists,
capture conditions and parent readers inside captured named functions, from real
compiler output.
The consumer/corpus migration to [IR10](../docs/IR.md) follows DD139's
one-producer captures. [Journal 724](../notes/journal/724-cpp-main-adoption.md)
records main adoption and its measured acceptance.
Historical platform/corpus results below are not renewed acceptance.
Native-only `--trace`, generated signals and ERR attempts remain unsupported
by the consumer; native `$(exec f)`, listed in JSON15 `isolated_captures`, DD141's
named function parameters and DD138 `NB` notes, carried as the builtin `nb`, are refused.
Its capability manifest, build route and generated corpus are separate from the broader runtime API
documented here. The following examples are hand-written:
[greetings.cpp](examples/greetings.cpp) corresponds to
[greetings.sash](examples/greetings.sash), retaining a function, sparse
collection, loop, regex condition, and stdout capture.

Whole-language alignment remains in progress. The pair descriptions below retain
their original examples, not a claim that all compile on current main.
The [measured baseline](../notes/tasks/cpp-current-main-baseline.md)
records their dispositions; the terminal pair is now migrated as described
in [journal 724.027](../notes/journal/724.027-cause-based-exit-and-fail.md).

[job_report.cpp](examples/job_report.cpp) and
[job_report.sash](examples/job_report.sash) add a bounded while loop,
external commands inside a captured function, a command used as a
condition, and explicitly discarded command results. Two rounds report
three workers and skip a fourth record. Expected bytes live beside each
pair in its `.expected` file.

[stream_report.cpp](examples/stream_report.cpp) and
[stream_report.sash](examples/stream_report.sash) add an external producer
feeding a parent-side `while readline`. A function fills its caller's
sparse collection by reference, captures labels inside the loop, and
leaves the saved workers available afterward. Four records produce three
workers at indices 1, 2, and 4 and a nine-line report.

[pipeline_report.cpp](examples/pipeline_report.cpp) and
[pipeline_report.sash](examples/pipeline_report.sash) put three external
stages before that reader: printf, C-locale sort, and uniq. The function
retains three workers from four unique records; a later condition detects
an upstream failure even when the last command succeeds. Both produce
the adjacent ten-line expected report.

[capture_report.cpp](examples/capture_report.cpp) and
[capture_report.sash](examples/capture_report.sash) capture a five-stage
external pipeline in a real summary function, nest it inside a framed
function capture, and retain two rounds of summaries for later traversal.
The sash failure probe saves status with `||`, attests once, then branches;
the C++ probe keeps captured bytes separate from pipeline outcomes.
Both produce the adjacent eight-line expected report.

[lifecycle_report.cpp](examples/lifecycle_report.cpp) and
[lifecycle_report.sash](examples/lifecycle_report.sash) retain two workers
from a captured function, discard a separate function's returned int,
and explicitly exit into checked EXIT. EXIT catches one failed command,
discards another, and traverses the actual global collection; a separate
ERR explicitly handles its report result. All source functions are defined
directly at top level. Both reports match the adjacent eight-line golden.

[option_report.cpp](examples/option_report.cpp) and
[option_report.sash](examples/option_report.sash) add sparse cell operations,
forwarded collection parameters, population length, joins,
pairwise array-to-map conversion, independent key snapshots, and argument
construction. The report retains empty arguments while explicitly eliding
others; its real argument-reporting function invokes external printf.
Both match the adjacent seventeen-line golden.

[arithmetic_report.cpp](examples/arithmetic_report.cpp) and
[arithmetic_report.sash](examples/arithmetic_report.sash) retain an
int-returning subtotal function, a counting `for`, a `while`, and ordinary
branches. Checked integer functions handle nested arithmetic, negation,
division/remainder, powers, and shifts without changing the integer type.
Both match the adjacent ten-line golden.

[numeric_report.cpp](examples/numeric_report.cpp) and
[numeric_report.sash](examples/numeric_report.sash) add owned argv snapshots,
optional environment lookup, strict string-to-integer conversion, a real
charge function, and ordinary validity and traversal branches. With arguments
`08 0` and `SASH_CPP_NUMERIC_RATE=0x7`, both match the adjacent eight-line golden.

[string_report.cpp](examples/string_report.cpp) and
[string_report.sash](examples/string_report.sash) add byte length/slicing,
ASCII case conversion, and nonempty print/graph predicates. A real option
function handles `COUNT=08`: only the key becomes `count`, while unchanged
`08` converts strictly to eight. String cells use the same operations.
Both match the adjacent seven-line golden.

[regex_report.cpp](examples/regex_report.cpp) and
[regex_report.sash](examples/regex_report.sash) add whole-match extraction,
capture arrays, repeated group extraction, and group-free matching. A real
function extracts option pairs, creates a map, and converts their values.
Both match the adjacent nine-line golden.

[rewrite_report.cpp](examples/rewrite_report.cpp) and
[rewrite_report.sash](examples/rewrite_report.sash) add first/global regex
replacement using equivalent C++/native templates. A real function retains
the match branch, literal dollar/backslash output, and string-cell traversal.
Both match the adjacent ten-line golden; no template translator exists yet.

[record_report.cpp](examples/record_report.cpp) and
[record_report.sash](examples/record_report.sash) add NUL-separated bulk
reads and counted-string splitting. A real function converts `|` upstream,
retains an empty field, reads external NUL records into its caller's array,
and clears the old array with empty input. Both match the adjacent ten-line
golden.

[file_report.cpp](examples/file_report.cpp) and
[file_report.sash](examples/file_report.sash) add scoped input/output/append
redirects, nested function calls, both descriptor-duplication orders, and
an explicitly declared fd 3. Real functions write and collect the files;
a caught missing-input failure leaves stdout restored. Both match the
adjacent eleven-line golden in a private, cleaned test directory.

[terminal_report.cpp](examples/terminal_report.cpp) and
[terminal_report.sash](examples/terminal_report.sash) exercise direct
termination from EXIT. A real function updates global state and exits with
256 inside EXIT's capture. That exit terminates without entering ERR or
publishing the interrupted capture, and the final process byte is zero.
Both match the adjacent two-line golden under the current cause-based rule.

On Linux or macOS, with a C++17 compiler, Plan 9 `mk`, and `timeout` on PATH:

```sh
cd sash-cpp
mk -p 1 test
./build/greetings
./build/job_report
./build/stream_report
./build/pipeline_report
./build/capture_report
./build/lifecycle_report
./build/option_report
./build/arithmetic_report
SASH_CPP_NUMERIC_RATE=0x7 ./build/numeric_report 08 0
./build/string_report COUNT=08
./build/regex_report 'COUNT=08;EMPTY=;RATE=0x7'
./build/rewrite_report 'COUNT=08;RATE=7'
./build/record_report
bash tests/file_report.sh ./build/file_report \
  examples/file_report.expected build/file_report.actual
./build/terminal_report
```

`greetings` prints `Hello, Ada!`; `job_report` prints the worker rounds;
`stream_report` prints streamed records and the retained worker list;
`pipeline_report` prints sorted, deduplicated records and retained state;
`capture_report` prints comma-joined summaries and their captured frames.
`lifecycle_report` prints the captured count and checked EXIT report.
`option_report` prints the sparse options, copied keys, and exact argument list.
`arithmetic_report` prints a weighted subtotal, arithmetic results, and a countdown.
`numeric_report` prints converted options, defaults, cell values, and the charge.
`string_report` prints the sliced option and ASCII string-cell results.
`regex_report` prints whole/captured matches, extracted pairs, and converted options.
`rewrite_report` prints first/global rewrites, literal template bytes, and rewritten cells.
`record_report` prints split fields, owned stream records, and replacement-on-read results.
`file_report` reads back redirected files and demonstrates ordering and restoration;
use its harness above to provide and clean the required work directory.
`terminal_report` demonstrates exit 256 inside EXIT without an ERR continuation.
The build produces a normal C++ static library, `build/libsash_cpp.a`;
it does not build Rust or link sash-rt.
For example, the C++ program can also be linked directly:

```sh
c++ -std=c++17 -Iinclude examples/greetings.cpp build/libsash_cpp.a -o build/greetings
```

Use separate output directories for different compilers and flags:

```sh
mk -p 1 CXX=g++ BUILD=build/gcc test
mk -p 1 CXX=clang++ BUILD=build/clang test
mk -p 1 'CXX=g++ -B/usr/bin' BUILD=build/asan \
  'SANITIZE=-fsanitize=address -fno-omit-frame-pointer' test
```

The ASan command selects the system linker as well as GCC on this Linux
development host; mixing its GCC sanitizer libraries with Homebrew's linker
fails. Full UBSan execution has a separate zero-fd fixture/tooling conflict,
recorded in [the sanitizer task](../notes/tasks/sanitizer-host-compatibility.md).

On macOS, the real Apple Clang/libc++ build and its ASan variant use:

```sh
mk -p 1 CXX=clang++ BUILD=build/apple test
mk -p 1 CXX=clang++ BUILD=build/apple-asan \
  'SANITIZE=-fsanitize=address -fno-omit-frame-pointer' test
./build/apple/capture_report
```

Both hosts run the same 100 fixture groups and fifteen expected C++ reports,
including large binary output, nested captures/readers, closed standard
descriptors, partial setup, child/fd cleanup, typed exit, main-only EXIT/ERR,
and signal delivery during foreground work and capture. Collection fixtures
exercise live insertion/deletion through aliases, copied loop values, lazy
dispositions, binary joins, and allocation failures before argument publication.
Arithmetic fixtures cover signed limits, every multiplication sign pair,
division/remainder faults, bounded power evaluation, defined shifts, ignored
function results, failed conditions/arguments, and fatal-fault ERR entry.
Input fixtures cover complete signed parsing, owned argv/environment values,
present-empty versus missing inputs, valid zero, lazy required messages,
scalar/cell parity, and allocation and lifecycle failure boundaries.
Text fixtures cover counted binary bytes, signed/clamped substring bounds,
ASCII-only case changes, nonempty shape predicates, owned results,
scalar/cell parity, and allocation failure without replacing a destination.
Regex fixtures cover counted subjects, owned captures, unmatched/empty groups,
normal misses, standard zero-length progress, original anchor context,
target-borrowed inputs, and allocation failure without partial publication.
Replacement fixtures cover first/global scope, standard C++ templates,
counted binary formats, original match context, empty/nonempty retries,
owned miss results, and allocation failures before caller assignment.
NUL-read fixtures cover real empty records, final terminators and tails,
buffered line-to-bulk handoff, borrowed stdin/fds, binary data beyond pipe
capacity, post-prefix I/O failure, allocation failure, and producer cleanup.
Standalone line-read fixtures additionally pin exact consumption and private
publication on I/O/allocation failure.
Whole-file fixtures pin multichunk counted bytes, borrowed/counted filenames,
NUL-path rejection, complete publication, descriptor cleanup and closed
source-fd reservations.
Redirection fixtures cover ordered/nested scopes, file flags and umask,
source-fd reservations, private-fd inheritance, originally closed targets,
partial construction, caught-body restoration before the main boundary,
invoker diagnostics, terminal channels, and bounded descriptor lifetime.
Persistent fixtures additionally pin whole-list rollback, unchanged earlier
file effects, atomic invoker rebinding, close failures, EXIT/ERR and final
driver restoration, and release of retired snapshots under fd limits.
Inspectable redirect fixtures distinguish setup failure from callback errors
and preserve earlier file effects without running a body after failed setup.
Terminal fixtures cover full-i64 cause-based routing, missing versus empty
handlers, checked EXIT failures, one-shot arithmetic/heap dispatch, actual
completed globals, interrupted captures, and protected signal windows.
They also pin allocation-free startup ERR with surviving source reservations,
a second invoker restoration, and no parent handlers in raw fork children.
Generated-stage fixtures pin concurrent launch/consumption, direct-exec PID
identity, separate setup errors, nested binary captures, public-reap retention,
early close, inherited-reader refusal and quiet typed stage-redirect failures.
The Darwin build has been
exercised on Apple Silicon; this is not a claim of testing every Mac SDK
or architecture. Tests need GNU `timeout`, which is not a stock macOS tool.
The Linux fault/catalog targets below explicitly reject Darwin.

Additional Linux fault probes require `strace` and an ordinary,
non-sanitized build:

```sh
mk -p 1 CXX=g++ BUILD=build/gcc fault-test
```

They exercise failed first/later forks, interrupted wait, recovered wait
errors with retained child outcomes, partial error-pipe setup,
exec-error reporting without child writes, and raw capture read/cleanup.
Six lifecycle checks inject signal installation in the body or ERR,
mask setup within ERR, fatal disposition restoration, and lifecycle
entry/restoration handoff failures with allocation denied. ERR catches
its setup faults explicitly; failed restoration remains a broken-runtime
guarantee, not a suppressed source command.
Capture probes calibrate the first and second positive data reads by fd,
verify retained bytes after a wait error, and prove independence from memfd
with an injection canary followed by an absence check. The probes check the
observed `clone`/`wait4` syscalls and trace evidence, not just a matching
surface diagnostic. Fourteen redirection controls cover setup, inspect,
save, open, install, close, frame/invoker restoration, fatal unwind
restoration, and EINTR recovery. Their baseline has no child, and their
assertions remain enabled even under `PYTHONOPTIMIZE`.
Keep this target separate from sanitizer runs under
ptrace. The command helper is an ordinary unsanitized external executable;
the library, test driver, and examples receive `SANITIZE`.

Build the real sash CLI and runtime in this integration checkout first.
`mk -p 1 sash-example` attempts all fifteen handwritten sash examples against
their historical expected output, stopping on the first failure. Their
current-language reconciliation remains part of the
[baseline task](../notes/tasks/cpp-current-main-baseline.md); this target
is neither generated-code acceptance nor a prerequisite for C++ tests.

The defaults select `../target/release/sash` and
`../sash-rt/target/release/libsash_rt.a` from this same checkout. To select a
different matching pair:

```sh
mk -p 1 SASH="$HOME/src/safebash/target/release/sash" \
  SASH_RT_LIB="$HOME/src/safebash/sash-rt/target/release/libsash_rt.a" sash-example
```

Here `SASH_RT_LIB` is a **mk variable**, passed through the native compiler's
`--runtime-lib` option. Exporting that environment variable alone does not
select a native runtime. Do not copy a built compiler between worktrees and
assume its default archive path moved with it.

## Error-path showcase

[error_paths.cpp](examples/error_paths.cpp) demonstrates the current
runtime's failure handling, one operation at a time. The Linux runner
isolates each invocation, displays stdout, stderr, and exit status, and
continues to the next demonstration. It succeeds only when the observed
outcomes match its assertions.

```sh
mk -p 1 error-demo
```

The full catalog has 169 cases: 85 basic cases, 65 injected-fault cases,
and 19 interrupted-operation recovery cases.
The newer arithmetic/lifecycle/redirection fixtures and their
injected-fault checks belong to `test` and `fault-test`, not this
command/capture catalog.

The [low-level tour](docs/error-path-tour.md) follows representative cases
through the Bash runner, strace fault injection, C++ outcomes, and resource
cleanup. It assumes C and Unix experience rather than C++ familiarity.

| Area | What is demonstrated |
|---|---|
| Command outcomes | Checked, caught, and discarded failures; exit 7; real exit 127 versus failed exec; signal termination |
| Input and library errors | Interior NUL, missing or non-executable commands, ENOEXEC, invalid descriptors, malformed ECMAScript regex, string capacity, allocation exception |
| Capture | Failed inspection, memfd creation, fd relocation/backup, installation, restoration and flags, rewind, read, and close; initially closed stdout |
| Streaming input | Output/completion pipe allocation, partial launch cleanup, child stdout installation, reader errors/close, and interrupted reads |
| External pipelines | Every stage's exit/signal, first checked failure in source order, unstarted stages, late setup failures, stdin wiring, endpoint ownership, and retained outcomes after parent errors |
| Raw pipeline capture | Exact binary bytes, failed producer output retained with outcomes, unchanged checked targets, pipe allocation/read/wait errors, and first/second read recovery |
| Launch and wait | Pipe and shared-status allocation, fork, child pre-exec close, completion reads/protocol, endpoint close, unavailable child status, wait failure |
| Fatal cleanup and diagnostics | Restore, close, reap, and unmap failures during cleanup; stderr failures while reporting the original error |
| Recovery | EINTR at each implemented retry loop, preserving the uninjected output and status |

Checked captures demonstrate that partial output does not replace the
assignment target; inspectable pipeline capture instead retains the bytes
with failed producer outcomes. Caught and discarded recoverable operations
continue; checked failures reach the program boundary instead.
Fork faults bypass these returned results and enter ERR with status 1,
after closing pipes and reaping started children. Fatal cleanup cannot be
suppressed: it diagnoses the broken ownership/restoration guarantee and
terminates with status 2. This exposes existing runtime policy; it does
not add source-level function-result handling.

On Linux, after `mk -p 1 test`, the basic subset needs neither strace nor the
Linux fault supervisor. Individual cases can also be selected:

```sh
bash examples/error_paths.sh --basic build
bash examples/error_paths.sh --list
bash examples/error_paths.sh --case cleanup-restore build
./build/error_paths exit7 caught ./build/command-helper
```

The full target requires Bash, `strace`, and `timeout`, and must use an
unsanitized build. Raw output and traces stay in `$BUILD/error-demo/`.
Fault locations are calibrated against an uninjected run after an explicit
entry marker, rather than assuming dynamic-loader syscall counts.
The child-close probe uses per-tracee first-close injection, which also
affects the parent's first loader close; both injections are shown, and
the trace must prove the actual fork child failed before exec.
Higher child-close ordinals use the static supervisor's controlled close
prelude so an earlier parent loader failure cannot prevent the intended
child from being created. The full catalog requires static development
archives for this small Linux helper; ordinary examples remain normal
C++ programs and do not require static linking.
A Linux subreaper supervises traced cases so even the fatal-wait example
does not leave an orphaned fixture behind.

`bad-alloc-injected-*` deliberately throws `std::bad_alloc`; it does not
exhaust the shared host. The separate runtime fixture fails a real collector
allocation using a test-executable-only allocation override, then checks
descriptor and child cleanup. It applies no host-wide memory limit.
`completion-protocol-synthetic` injects an
unexpected read count. Arbitrarily corrupted internal shared status and
uncaught programming errors are not forced. Nor does this catalog cover
runtime features that do not exist yet. There is no sash counterpart:
many cases are API misuse or OS faults, not accepted source programs.

## Current boundary

`write` and `echo` check their command outcomes and raise `CommandError`
on failure. `try_write` and `try_echo` return a `CommandResult` without
printing a diagnostic:

```cpp
if (auto result = sash::try_echo({"ready"}); result.success()) {
    // The operation succeeded.
}
(void)sash::try_write("ignored result"); // Explicit discard of one command.
sash::echo({"checked"});                // Uncaught failure aborts through run().
```

`try_execute(path, arguments)` returns a `ProcessResult` with distinct
`ProcessExit`, `ProcessSignal`, and `SetupError` alternatives. Only a
normal exit zero succeeds. `execute` and `check` raise the corresponding
exception; checking a signal result encodes it as `128 + signal`, while
the raw outcome retains the actual signal. Failed exec retains a typed
`SetupError` with its errno, projecting to 127 rather than becoming an
ordinary exit. Other setup errors retain status 2.
Caught prepared-launch setup failures do not print runtime diagnostics, and
a child's own stderr is still inherited.
Fork failure is fatal, not one of those returned setup outcomes: inspectable
calls cannot resume it. It unwinds to the lifecycle boundary, which reports
the errno/context diagnostic and enters ERR with status 1. A fork fault
during ERR terminates directly without re-entry.

Prepared external launch uses single-threaded fork/exec with prebuilt argument storage:
no PATH lookup, shell parsing, or ENOEXEC shell fallback. The child does
not allocate or unwind parent objects. Private capture and completion
descriptors are close-on-exec and avoid standard and declared source
descriptor slots, including slots initially closed. The foreground caller
reaps its child on ordinary completion and error paths; cleanup does not
force-kill or set a runtime timeout.

Discard a function's returned int/status at the call site; do not catch its
body failures merely because its answer is ignored. Function bodies and
argument evaluation keep their own checks, including under conditions
(DG's 2026-10-29/30 native DD#55 ruling). No inherited unchecked mode is
needed for this. Per-stage discard/negation and background launch are
implemented below.

### Process replacement

`exec_program(path, arguments)` replaces the current process without another
fork, PATH lookup or ENOEXEC shell fallback. Success preserves its PID and does
not return. Source argument/NUL failures are terminal status 1; exec syscall
failures retain errno and terminate with 127. They bypass inspectable command
wrappers, enter the ordinary failure route, and terminate directly if already
inside ERR. Saved invoker diagnostics survive temporary redirection.

The generated consumer uses the retained JSON15 target from main, named/integer
functions, handlers and child bodies. Process-local stage state preserves typed
child error publication even through separately rendered functions. Public
`StageContext::exec` still uses argument-error status 2.
Attached redirects use temporary scopes: retain arguments first, then evaluate
and apply one target at a time. Failed redirect setup is independently
handleable status 1, including through compatible forwarding; source discard
drops it, as native does (DD#130, journal 751). It neither runs the
replacement nor rebinds invoker channels. Earlier file effects remain, later
targets do not run.
[Journal 724.067](../notes/journal/724.067-process-replacement-and-generated-err.md)
records the generated and runtime evidence.

### Generated stages

`Stage` holds a diagnostic name, a callback returning a full integer
status, and a `StageMark` (`None`, `Discard`, or `Negate`).
`try_run_stages` launches the callbacks concurrently; `try_read_stages`
gives the parent an explicit `LineReader &`; `try_capture_stages` drains
counted output and returns it separately from pipeline outcomes.

Each child installs pipeline stdin/stdout before evaluating source arguments
or its body. Unlike prepared externals, generated callbacks may allocate and
perform nested runtime operations. `StageContext::exec` prepares its arguments
in that child and replaces it directly, preserving the PID. The parent does
not wait for exec confirmation before launching later stages or consuming:
the source computation may depend on that concurrency.

Inherited private descriptors are both closed and invalidated in their copied
owners before callback entry; the saved invoker diagnostic channel survives.
Readers reject use from another process. Return, exit, fail and exceptions
terminate at the child-only lifecycle boundary, never inherited EXIT/ERR or
parent-frame unwinding. Parent cleanup closes pipes before waiting and retains
typed setup errors and every stage outcome.
No child killing or runtime timeout is added.

Marks affect only a stage's contribution: discard excludes it, while
negation turns raw success into status 1 and raw failure into success.
Checking and numeric projection select the first effective failure in source
order. Raw exits, signals and typed errors remain unchanged. Child setup/exec
errors participate in that selection; parent setup/cleanup errors take
precedence outside marks. A missing stage outcome is never invented success.
Discarded stages still execute, and argument/body failures still abort that
child before its outcome is handled. Generated exec errors retain their errno
diagnostic even under discard/negation.

`StageContext::redirect` applies one redirect in the generated child.
Validation/application failures retain the `Redirect` operation and errno,
project to public status 2, and participate in stage marks without an
uncaught diagnostic when handled. The private transport exit is not the
public status. Target/argument evaluation and body checks stay outside that
setup catch; failed exec still has its separate status-127 diagnostic.

The consumer currently emits marked external, echo/write/no-op and
void/status function stages, plus their kernel-backed captures in admitted
word positions. DG's arguments-first rule applies consistently:
retain child arguments after plumbing, then evaluate/apply each attached
target in order and stop at the first failure. Native timing and snapshot
rows remain observations, not C++ placement instructions. The native
ordering repair remains pending.

Parent readers and jobs/latches are also emitted. Structured kernel/buffer
captures, their operand forms and eligible named-predicate conditions are
delivered. Anonymous status results and file slurps remain explicit capability
refusals.
[Journal 724.060](../notes/journal/724.060-concurrent-generated-stages.md)
records concurrent stages;
[journal 724.061](../notes/journal/724.061-generated-stage-marks.md) records marks
and typed-error handling;
[journal 724.062](../notes/journal/724.062-generated-stage-redirects.md) records
attached redirects. Library APIs do not imply broader source support.

### Temporary redirections and invoker channels

Supply every nonstandard script-referenced descriptor at program entry:

```cpp
int main() {
    return sash::run("report", {3}, [] {
        sash::redirected({sash::Redirect::write("report.txt", 3)}, [] {
            sash::write("ready\n", 3);
        });
    });
}
```

Metadata overloads also accept optional EXIT/ERR callbacks. Forms without
metadata supply an empty explicit set; 0, 1, and 2 are always reserved.
The synchronous driver borrows and validates the initializer list without
allocation; its reservation scope outlives failed snapshot construction
and both handlers. Duplicate/unsorted entries do not change membership.
JSON version 15 exports the compiler's canonical source-fd set; the generated
driver passes it to `run` before private allocation, including through handlers.
Private backup, capture, pipe, and diagnostic numbers are runtime/OS
allocations, not compiler-assigned identities to encode in the IR.
Undeclared redirect destinations/duplication sources and late reservations
of already-owned private descriptors fail explicitly.

| Factory | Effect |
|---|---|
| `Redirect::read(path, fd = 0)` | Open existing input |
| `Redirect::write(path, fd = 1)` | Create or truncate output |
| `Redirect::append(path, fd = 1)` | Create or append output |
| `Redirect::read_write(path, fd = 0)` | Open/create read-write without truncation |
| `Redirect::duplicate(destination, source)` | Duplicate the source's current channel |

`redirected({specifications...}, void_body)` applies already-owned paths
left to right. Thus `write(path), duplicate(2, 1)` differs from
`duplicate(2, 1), write(path)`. All metadata and NUL-bearing paths are
validated and every affected destination is saved before file effects.
Creation uses 0666 filtered by the caller's umask. Normal completion and
body unwinding restore the prior destination, closed state, and descriptor
flags, including within nested captures/functions.
Setup failure runs no body; earlier truncation or writes are not undone.
Ordinary completion errors throw `SetupError`; failed unwind restoration
retains the existing fatal cleanup policy.

`try_redirected` instead returns an optional `SetupError` for setup or
ordinary completion failure. The callback remains outside those catches:
its exceptions propagate after restoration, even if they are themselves
`SetupError`. This lets generated readers inspect a failed attached open
without silently catching a later read failure. Earlier truncation remains.

`run` saves invoker stdin/stdout/stderr after installing the reservation
set. Runtime diagnostics and fatal cleanup use the saved invoker stderr,
not temporarily redirected fd 2; a closed invoker stderr has no fallback.
Invoker channels are restored before either handler and again for EXIT -> ERR.
Ordinary channel initialization failure runs neither body nor handler;
failed invoker restoration prevents the selected callback. A heap fault
after valid source metadata is installed attempts ERR with those
reservations still active, even if invoker snapshot construction failed.
The output helpers use raw writes; buffered stdio/iostream flushing
remains the caller's responsibility at descriptor boundaries.
The consumer emits the admitted temporary forms described in its capability
manifest. [DD#140.14](../notes/decisions/DD140.14-temporary-redirections.md)
records this contract.

### Persistent descriptors

`redirect_permanently({specifications...})` installs an ordered list without
restoring it on ordinary return. `try_redirect_permanently` returns an optional
`SetupError` instead of throwing that setup failure. A nonempty list requires
active `run` channel setup and the same source-FD metadata as temporary
redirects.

The whole list is one descriptor transaction: save every destination, apply
the list, atomically replace all three invoker-channel snapshots, then commit.
An application or replacement-snapshot failure restores prior descriptor
bindings, closed state and flags. Earlier truncation/writes remain; later
redirects do not run. Successful rebinding changes subsequent diagnostics,
handler entry and final driver restoration. Enclosing temporary scopes still
restore their own saved descriptors; they do not undo the invoker rebinding.
An empty list does nothing, including no channel rebinding.

The lazy overload takes `const std::vector<RedirectStep>&`, where a step is
`{int fd, std::function<Redirect()> evaluate}`. It validates declared
destinations and callbacks and snapshots all destinations before effects.
Each callback then evaluates its target immediately before that redirect
is applied; later callbacks do not run after failure. The returned redirect
must use the declared fd. Callback exceptions propagate outside the setup
catch while descriptors roll back, so an operand fault is not a handled
setup failure. Only complete success rebinds invoker channels and commits.
The eager initializer-list API remains available.

`try_close(fd)` returns a `CommandResult` with status 0 or 1 and a labelled
diagnostic on failure; `close(fd)` checks it. The fd must be a reserved source
descriptor. Close performs one OS call, without an EINTR retry, and does not
rebind saved invoker channels.

The source consumer emits `close` and fd-only `exec`, including inside
functions and handlers. Admitted target expressions, including arithmetic
inside indexes, use the lazy overload. The consumer's other expression
limits still apply; admitting capture operands does not relax frontend
redirect-target restrictions, and slurps remain unsupported.
DG's arguments-first rule applies consistently to ordinary commands, stages,
function calls and readers, before sequential target evaluation/application.
Generated setup failures project to native status 1 rather than generic
runtime status 2. Like `- close`, `- exec` drops a redirect setup failure
(DD#130, journal 751).
Command-bearing exec instead uses the temporary replacement scopes described
above; it does not commit a persistent invoker-channel transaction.
[Journal 724.066](../notes/journal/724.066-ordered-redirects-and-exec-targets.md)
records the ordering and resolved-target increment.

### Collections and owned arguments

`Array<T>` is an alias for `std::map<std::int64_t, T>`; `Map<T>` is
`std::map<std::string, T>`. Source element types use `std::string` or
`std::int64_t`. These remain ordinary containers and reference parameters,
not handles into a runtime variable table. Whole-container assignment copies;
passing a C++ reference, including aliases or forwarded references, does not.
The current native DD#100 contract requires distinct collection identities
per call and access through slots rather than overlapping global names
during that call. The paired examples conform; the C++ library retains
ordinary alias-safe references rather than recreating source validation.

Use `cell(collection, key)` for non-inserting reads, `set_cell` for
assignment, `unset` for cell deletion, and ordinary `.clear()` for clearing.
`cell` returns an owned value: `""` for a missing string or `0` for a
missing integer. `len` counts present cells, including stored empty/zero
values, not the highest array index plus one.
Negative array indices raise `SetupError`; string map keys such as `"-1"`
remain valid. These helpers enforce source cell rules; direct C++ container
access is not a substitute for them in emitted code.

`values(collection)` and map-only `keys(map)` are live sorted ranges:

```cpp
for (const auto &value : sash::values(items)) {
    sash::checkpoint();
    sash::echo({value});
}
```

They borrow an lvalue container, copy the current key, and advance with
`upper_bound` after the body. Values and key loop variables are copies too,
so erasing the current cell cannot leave a dangling loop variable.
Later insertions are visited, earlier/current keys are not revisited,
deleted pending cells are skipped, and pending value updates are observed.
Continually inserting later keys can extend the walk indefinitely.
Do not replace this with a plain map range-for when the body can erase
the current cell. Temporary containers are rejected by the live-range API.
Collection helpers do not insert lifecycle checkpoints.

Generated source Array value loops instead advance by ordinal through the
current population. Their private adapter reacquires traversal and copies each
value, preserving mutation semantics without retaining an invalidatable
iterator. C++ sorted storage remains an intentional difference from native
insertion order; neither source loop is defined by this public live-key API.

`slice(array, start, count = nullopt)` returns a dense owned snapshot of present
positions, not an index interval. Negative bounds raise `CommandError(1)`;
large bounds clamp to the available population. The source consumer appends
that completed snapshot to an ordinary target or publishes it after scratch
expiry. `array_from_values(vector)` constructs a dense typed Array.

`snapshot_keys(map)` returns a separate dense string array, unchanged by
later map mutations. DD#140.16 source key loops must traverse that saved array,
not the live `keys(map)` range; lookups in the body still use the current
map. Deleting a saved key therefore leaves its iteration present, with a
typed-zero lookup if it has not been reinserted.

`append_batch(array, batch)` takes a completed owned array and appends its
values after the destination's greatest index, preserving existing sparse
indices. An empty batch changes nothing. Negative indices and the entire
new index range are checked before mutation. C++17 node transfers then
publish without allocating or copying values; index overflow raises the
existing fatal `ArithmeticError`. Pass a private batch with `std::move`
to avoid copying it. Copying an lvalue batch finishes before publication.

`construct_fresh(collection, builder)` expires the previous array or map
contents before invoking the builder. The builder returns a complete owned
collection of exactly the same type; successful construction replaces the
contents without changing the destination's identity. Failure leaves the
new instance empty, not stale or partially populated. Keep all fallible
initializer evaluation inside the builder; generated callbacks must not
copy allocating operands before entering this helper.

These are publication primitives, not runtime immutability or alias checks.
The checked producer must still enforce scratch introduction, initializer
self-read restrictions, and immutability through forwarded slots. Ordinary
whole-collection assignment remains replacement; map conversion does not
become accumulation. The first consumer uses private literal batches for
replacement; generated append fillers and scratch construction remain later
work, not capabilities implied by these runtime APIs.

`join(collection, separator)` joins sorted values,
rendering integers and preserving counted binary bytes. Its default
separator is a space; an explicitly empty separator stays empty, and there
is no fixed-size result buffer.

`map_pairs_elided(array)`, `map_pairs_or(array, key_callback)`, and
`map_pairs_required(array, message_callback)` consume array values as
alternating keys and values, retaining native DD#99's explicit odd-tail
dispositions. They respectively drop an odd tail, use it as the value of
a fallback key, or raise a requirement failure. An empty array is a valid
empty map; callbacks run only for an odd count. Integer keys stringify,
values keep their type, and later duplicate keys overwrite earlier ones.
This is not an inverse of map value traversal.

`default_value(value, fallback)` and `required_value(value, message)` use
lazy callbacks, shared by scalars and cell reads. Their subject is the typed
value, not membership: `""` or integer `0` triggers the operator, whereas
string `"0"` does not. Requirements raise `CommandError` with status 2.
Key-evaluation, allocation, and conversion failures are not missing values.

Argument construction uses an ordinary owned `std::vector<std::string>`:

| Helper | Contribution |
|---|---|
| `append_argument(args, value)` | One argument, including an empty string or integer zero rendered as `"0"` |
| `append_elided(args, value)` | Zero arguments for `""` or integer `0`; otherwise one |
| `append_splat(args, collection)` | Sorted present values, including empty/zero cells; zero for an empty collection |
| `append_splat_or(args, collection, fallback)` | Present values, or exactly one lazy fallback argument, even if empty |
| `append_splat_required(args, collection, message)` | Present values, or a lazy requirement failure on an empty collection |

Splat preparation publishes no partial extension on allocation failure.
Already-built arguments are independent of later source mutation; scalar
appends are also safe when their source aliases the destination vector.
Binary bytes are retained internally, but the existing exec boundary
rejects NUL in executable/argument strings before any launch.
There is no word splitting or inherited unchecked function mode.
Program ingress and numeric conversion have separate helpers below; the
first consumer uses owned scalar arguments and typed collection references.
Splats/elision and the remaining formatting operations are not yet emitted.

### Checked integer arithmetic

Integers remain ordinary `std::int64_t` values. Use `add`, `sub`, `mul`,
`neg`, `div`, `mod`, `pow`, `shl`, and `shr` for operations whose source
semantics cannot be expressed by unchecked C++ operators:

```cpp
std::int64_t quote = sash::mul(sash::add(total, 1), 3);
```

The helpers retain [native DD#25](../notes/decisions/DD25-overflow-traps.md):
addition, subtraction, multiplication, negation, and power overflow fail;
division and remainder reject zero; `INT64_MIN / -1` fails but
`INT64_MIN % -1` returns zero. Division truncates toward zero and remainder
keeps the dividend's sign.

Shifts reject negative counts and never mask them. A left count of 64 or
more returns zero; a right count of 64 or more returns zero or minus one
according to the value's sign. Right shift fills the sign, and left shift
discards bits without treating that as arithmetic overflow. Bounds checks
and unsigned-bit operations keep this standard C++17, without raw signed
overflow or implementation-defined signed shifts.

`pow` uses checked multiplication and exponentiation by squaring, without
an overflowing unused final square. Exponent zero returns one, including
`0 ** 0`; negative exponents retain sash's documented result of zero.

Failures throw `ArithmeticError`, carrying an `ArithmeticFault` and a
fixed diagnostic without an allocating string payload. It is not a
`CommandError` or a returned command outcome. Ignoring an integer result
does not suppress evaluation errors. Main and checked EXIT report the
diagnostic and attempt ERR with status 2 after unwinding. A second fault
in ERR reports and terminates without re-entry.

Comparisons, bitwise operators, `&&`, `||`, and `?:` remain ordinary C++
where their semantics fit. Keep fallible operands inside their lazy
regions; ordinary function arguments do not impose source left-to-right
order, so operands with observable effects or failures may need explicit
temporaries.
There is no checked-number wrapper or operator-overload layer. The first
consumer emits these checked helpers with explicit operand sequencing.
Source diagnostics such as SB5077 and SB5084
remain the producer's responsibility.

### Program inputs and strict integer conversion

Program inputs use explicit C `argc`/`argv`, not hidden global state:

| Helper | Result |
|---|---|
| `argv(count, arguments, start = 0)` | Owned dense string array, including argv0 by default; slices reindex from zero |
| `arg(count, arguments, index)` | Owned argument string; absence raises `SetupError` |
| `arg(count, arguments, index, fallback)` | Eager fallback only for absence, not a present empty argument |
| `getenv(name)` | Owned optional string: absent is `nullopt`, present-empty is an engaged empty string |
| `lookup_arg(count, arguments, index)` | Owned optional argument for generated presence handling; negative indices raise `CommandError(1)` |
| `lookup_env(name)` | Counted-name, first-matching environment entry for generated source semantics; separate from strict `getenv` validation |

Use the ordinary host `argc` for the count, including the program name.
For `argv`/`arg`, negative indices and malformed metadata raise `SetupError`;
slices starting at or beyond the count are empty. A low-level empty C++ frame `(0, nullptr)`
is valid, although a real sash program includes argv0. Callers must provide
an actual C argument vector of the stated extent and lifetime; metadata
guards cannot validate arbitrary bad pointer extents.

Snapshots and lookups copy their values. Mutating a snapshot does not mutate
the C frame, and later environment changes do not change a lookup's result.
`getenv` reads the live host environment under the single-threaded model,
without mirroring source variables. It honors counted names, rejects NUL
instead of truncating a name, and never converts allocation failure into
absence. **An unset environment name is an ordinary lookup result, not an
automatic abort** (native DD#101); set-empty remains present.

`parse_int(text)` returns `optional<int64_t>`. One allocation-free,
locale-independent parser also implements `is_int`, `int_or`, and
`int_required` for scalar strings and string cells:

```cpp
auto quantity = sash::int_or(sash::arg(count, arguments, 1, "08"), 3);
auto factor = sash::int_required(sash::cell(options, "factor"), [] {
    return "factor must be an integer";
});
auto amount = sash::mul(quantity, factor);
```

The grammar is native DD#72/DD#77: a complete optional sign followed by
decimal digits or `0x`/`0o`/`0b` digits, with case-insensitive prefixes.
Runtime leading zeros are decimal (`"08"` is eight). Whitespace, partial
parses, missing digits, arbitrary `base#`, separators, NUL, and values
outside signed i64 are invalid; `INT64_MIN` is valid.

`int_or(text, fallback)` defaults on invalidity, including empty or
out-of-range input. **Valid `"0"` returns zero**, not the fallback.
`int_required(text, message)` calls its message exactly once on invalidity
and uses the existing `required value: ` renderer and `CommandError(2)`;
it does not evaluate the message on success. Invalid conversion is a
disposition concern, not `ArithmeticError`. In word context, ordinary
`default_value` still triggers on emptiness, not numeric invalidity.

Failed required conversion preserves the assignment target and follows
ordinary unwinding and ERR routing from main or checked EXIT. ERR must
explicitly handle this operational failure. Source taint, default admission,
and the `i?` predicate's source syntax remain producer responsibilities.
The consumer supports bare/defaulted argument and environment lookups,
preserving presence separately from text and selecting defaults only on
absence. Generated require operations project the public helper's status 2
onto source status 1. Explicit arithmetic string conversion remains refused;
the [capability manifest](transpiler/README.md) defines all admitted forms.

### Filesystem values and directory selection

`file_test(FileTest, path)`, `file_newer(left, right)` and
`file_same(left, right)` implement the admitted source file predicates.
Filename NUL gives false without looking up its prefix. Both binary operands
are guarded before missing-side answers. `ModifiedSinceRead` compares whole
seconds inclusively; newer/older comparisons retain nanoseconds and
existing-versus-missing behavior. Same-file uses device/inode identity.

`try_chdir(path)` returns a `CommandResult`; `getcwd()` returns counted owned
text. `try_getcwd()` returns `PathResult { path, result }`: a failed lookup,
including a removed cwd, has an empty path and failed result, while resource
faults throw. `try_mkdtemp(parent = "/tmp")` returns the same `PathResult`,
allocating result storage before owner-only creation. Relative parents are
anchored to cwd while preserving kernel symlink/`..` resolution. Failed
creation returns an empty path and failed result; resource faults throw.
`is_cpath(text)` is the source path-shape predicate, not filesystem existence.
`basename`/`dirname` implement source regex sugar, not POSIX path normalization.

`try_glob(patterns)` and `try_rglob(directory, patterns)` return
`SelectionResult { values, result }`. They enumerate through owned private
descriptors, close before publication, and return dense absolute-path batches.
Glob allows at most one basename star and literal directory prefixes, with
explicit leading-dot matching. Rglob uses ECMAScript regex matching on
basenames without that extra dotfile filter. Neither selects `.` or `..`.

Each pattern's results are sorted bytewise; source-order batches retain
duplicates. Paths are lexically normalized, not symlink-resolved. Empty
pattern lists succeed without enumeration, whereas open/read/getcwd failures
are explicit failed results. Resource exhaustion and close failures throw.
A later pattern failure exposes no earlier partial batch. Callers append only
a successful completed batch; generated scratch expiry precedes operands.
[Journal 724.091](../notes/journal/724.091-core-collections-filesystems.md) records
the Linux execution, fault/ownership controls and generated-source acceptance;
this increment does not extend earlier Apple or sanitizer evidence.

### Counted byte strings and ASCII operations

Ordinary `std::string` values and counted `std::string_view` operands share
these operations for scalars and owned string-cell reads:

| Helper | Result |
|---|---|
| `strlen(text)` | Checked signed-i64 byte count, not a C-string or character count |
| `substring(text, offset, length = nullopt)` | Owned, terminated byte slice with signed/clamped bounds |
| `toupper(text)` / `tolower(text)` | Owned copy mapping only ASCII letters |
| `is_print(text)` | Nonempty, all bytes in `0x20..0x7e` (`p?`) |
| `is_graph(text)` | Nonempty, all bytes in `0x21..0x7e` (`g?`) |

Positive offsets clamp to the end; negative offsets count from the end and
clamp to zero. Omitted length takes the remainder, explicit zero is empty,
positive length clamps to the remainder, and negative length trims bytes
from its end. Bounds include both signed-i64 extremes without negating the
minimum. Empty/default views are valid, and slices can split UTF-8 bytes.

Interior NUL and non-ASCII bytes remain counted data. Case conversion
preserves every byte outside ASCII letters; the predicates reject NUL,
controls, DEL, high bytes, and empty input. Predicate false is an ordinary
answer. No operation uses the host locale or normalizes Unicode.
Length and predicates allocate nothing; slices/case results own their bytes
and propagate allocation failure rather than returning an empty fallback.
No helper adds a hidden checkpoint.

The tenth pair's handling is application-specific: `COUNT=08` becomes key
`count` and unchanged value `08`, then strict numeric conversion yields 8.
There is no trimming or malformed-number repair. Bulk reads/splitting,
remaining formatting, and IR consumption remain separate
work. The required-value failure path retains DD#140.09's C++ status 2; the
reference currently returns 1 for the same rejected numeric text.

### Regex matching and owned extraction

Compile ordinary `std::regex` values with `compile_regex(pattern)`, which
selects the C++ standard library's modified ECMAScript grammar. Matching
is unanchored unless the pattern supplies anchors:

| Helper | Result |
|---|---|
| `is_regex(pattern)` | Quiet validity predicate using the selected engine; resource failures still throw |
| `match(subject, regex)` | Boolean search result; ordinary no-match is false |
| `match_text(subject, regex)` | Owned whole match, or empty on no match |
| `match_result(subject, regex)` | `RegexText { text, matched }`, distinguishing empty success from a miss |
| `match(subject, regex, target)` | Boolean result; dense array `[whole, g1..gN]` |
| `matchall(subject, regex, target)` | Boolean result; flattened groups per match, or whole matches when there are no groups |

Every capture owns its bytes. Nonparticipating and participating-empty
groups retain their empty slots; every group reported by the selected
engine is retained. A successful empty match is true even when its scalar
value is empty. Scalars and string-cell reads share the helpers.

Output arrays are replaced atomically, not appended to. A completed miss
replaces the previous target with empty; matching/copying failure preserves
the previous target. Building locally and swapping on completion is the
simplest C++ implementation and also handles an input view borrowed from
that target without an extra subject snapshot. False is a value, not an
automatic exception. The generated consumer supplies a private helper target,
then appends the completed batch to the source destination; a miss does not
clear ordinary source data. Retained scratch sites expire their previous
instance before new construction. Source result use comes from the frontend.
No helper adds checkpoints.

**Target differences are deliberate, not fixes to native sash.**
[DD#140.11](../notes/decisions/DD140.11-regex-matching-and-extraction.md) separates
the pragmatic engine/iteration choices from their observable policies.

Subjects use their full counted range, including interior NUL. For example,
`std::string("a\0b", 3)` matched against `b` succeeds here and fails in native
sash, whose Plan 9 subject boundary deliberately stops at NUL. Matching `.`
repeatedly extracts three one-byte values here, including NUL; native
extracts only `a`. This target keeps its strings byte-transparent.

`matchall` uses standard `std::regex_iterator`, not repeated fresh suffix
searches: anchors and boundaries retain the original subject context.
The old native suffix-anchor bug is not a current target difference.

Standard iteration also tries a nonempty match at the same position after
an empty match. Under the same ECMAScript engine, `a` / `(|a)` yields
`["", "a", ""]`; an immediate one-byte skip would yield `["", ""]`.
The latter comparison isolates the iteration policy, not Plan 9's different
alternative ordering. End-of-input empty matches are emitted only once.

Malformed patterns become catchable `CommandError(2)` with a `regex: `
diagnostic. `is_regex` catches only that invalid-data result and returns
quiet false. Allocation failures and engine resource errors such as
`error_space`, `error_complexity` and `error_stack` propagate instead.
Source `r?` and literal-use validation share this actual selected engine;
taint and successful same-value/all-path proof stay frontend responsibilities.

Literal NUL bytes in a counted **pattern** are rejected explicitly:
`compile_regex(std::string_view("a\0b", 3))` throws and directs callers to
the ordinary regex escape, `compile_regex(R"(a\x00b)")`. A direct
standard-library probe on this host accepted the literal-NUL pattern but
failed to match it; the escape worked. This small portability guard avoids
silent wrong results without a pattern-rewriting adapter. It does not
truncate or reject NUL-bearing subjects. DG requested a
[native pattern/source backlog item](../notes/tasks/reject-literal-nul-patterns-and-source.md)
separately.

Use compiled regexes from the helper for its admission/error policy; a
caller-supplied precompiled regex no longer exposes its original pattern.
No linear-time or resource-bound guarantee is made for `std::regex`.
Generated bulk reads/splitting remain separate work; regex consumption is
described in the [consumer manifest](transpiler/README.md).

### Regex replacement

[DD#140.12](../notes/decisions/DD140.12-regex-replacement-templates.md) records
DG's selection of standard C++ replacement notation:

| Helper | Result |
|---|---|
| `sub(subject, regex, replacement)` | Owned subject with only its first match replaced |
| `gsub(subject, regex, replacement)` | Owned subject with all standard-iteration matches replaced |
| `sub_result(subject, regex, replacement)` | First replacement as `RegexText { text, matched }` |
| `gsub_result(subject, regex, replacement)` | Global replacement as `RegexText { text, matched }` |

Both preserve unmatched input; a normal miss returns an owned unchanged
subject. Empty replacements delete matches. Empty matches retain DD#140.11's
standard progression, including the final boundary and nonempty retry;
`sub` stops after its first match, even when empty.

Use `$&` for the whole match, `$1` through `$99` for numbered groups, `$$`
for a literal dollar, and the standard per-match prefix/suffix expansions.
Backslashes are ordinary bytes: `\1` is not a group reference here.
Computed templates follow the same library format rules as literals.
Generic library APIs do not interpret native backslash notation; generated
source adapts it separately as described below.

Subjects and templates are fully counted through NUL/high bytes, including
partial views. Standard iterator matches feed `match_results::format` with
explicit begin/end pointers: the convenience `regex_replace` string-format
overload truncated a NUL-bearing template on this host. The formatter
borrows its template; results own their bytes without a subject/format
snapshot. Scalars and string-cell reads share the helpers.

Malformed-pattern errors retain the status-2 exception; engine-resource,
allocation and length failures escape rather than return partial, empty,
or unchanged success.
Caller assignment happens only after successful evaluation, including
destination-borrowed subject/template views. There are no hidden checkpoints
or hidden lifecycle guards.

The consumer now translates evaluated native `\0`/`\1` notation and literal
dollars/backslashes before calling these APIs. That adapter is separate from
C++ source-string escaping and does not change the generic library notation
above. The result APIs supply text and matched truth without repeating the
operation; a miss retains the subject with false, and empty successful output
is still true.

### Program lifecycle, EXIT, and ERR

[DD#140.15](../notes/decisions/DD140.15-checked-exit-explicit-err.md) adopts
implemented native DD128, replacing the former END contract without an alias.
`run(program, body[, on_exit[, on_error]])` borrows separate optional
callbacks; pass `nullptr` for an absent slot. Metadata overloads take the
source-fd set before `body`. A body returns void for zero completion or
exactly `std::int64_t` for its full fall-through status.

Handlers return void and receive `const Shutdown &`. Its reason is
`Completed`, `ExplicitExit`, `Failure`, or `Signal`; its full-i64 status
and triggering signal remain separate. Only `run`'s process-boundary
return reduces status to its low byte.

| Cause | Selected handler |
|---|---|
| Normal fall-through with any saved status | EXIT |
| Explicit exit at every full-i64 status, default zero | EXIT |
| Cooperative EXIT signal dispatched at a checkpoint | EXIT |
| Explicit fail at every full-i64 status, default one, including zero | ERR |
| Uncaught operational failure or first fatal arithmetic/heap/fork fault | ERR |

`exit_program(status = 0)` and `fail_program(status = 1)` raise distinct
terminal requests, not command verdicts or function returns. Selection uses
cause, independently of status: `exit_program(256)` enters EXIT with 256;
`fail_program(0)` enters ERR with zero. Explicit fail adds no diagnostic.
An absent handler never substitutes the other one.

EXIT is checked like main, including called functions, operands, and setup.
Uncaught failure or explicit fail in EXIT enters ERR once. Explicit exit
within either handler terminates directly for every status; fail within ERR
also terminates without re-entry.
Successful callback completion preserves its incoming status.
First fatal arithmetic/heap/fork failure in main or EXIT also attempts ERR;
a fault in ERR reports and terminates without another entry or allocation.

Discarding a function's returned value does not suppress its body.
Generated ERR callbacks wrap source operational failures in a narrow terminal
adapter: report once and terminate with the actual failure status, without
re-entry or continuation. Command/SetupError, regex and string-capacity errors
cannot leak into `main` as unhandled C++ exceptions. This is not ERR-owned
attempt/recovery support, which the consumer still refuses.
An unhandled operational exception in a hand-written host ERR callback
continues to escape the C++ caller; that library boundary has not changed.
The shared frontend owns explicit result handling, conservative incoming-taint
use through `:!` and the adjacent opportunity for genuinely fresh ERR input.
There is no second validator or runtime taint machinery.

Source function definitions are directly top-level only, never in either
handler or another nested scope. Generated handler functions read actual
process-global storage, not a hypothetical final-state snapshot.
Default-initialize that backing storage and execute source initializers
inside the body. Completed writes survive; interrupted assignments do not
publish. Runtime fixtures pin both properties; the terminal pair pins direct
termination within an EXIT capture rather than observing state in ERR.

C++ unwinding restores captures and closes pipeline endpoints before
reaping and callback entry. Invoker stdio is restored before each handler,
including EXIT -> ERR. Entry itself allocates nothing; source reservations
remain valid through heap failure during channel bootstrap. Ordinary
channel-setup failure still runs neither body nor handler, and failed
restoration prevents invoking a callback on known-wrong channels.

The lifecycle checks its owning PID before handlers and driver return.
External pre-exec children never unwind inherited C++ objects; explicit
program exit or fail in a forked child uses `_exit`, not parent handlers.
Generated stages and jobs close inherited private descriptors and invalidate
their copied owners/readers before evaluating source bodies.
Broken descriptor, reap, signal-restoration, or lifecycle-handoff guarantees
retain the existing nonallocating fatal-cleanup policy.

### Signals and cooperative checkpoints

Within `run`, the owner calls `signal(number, SignalDisposition::Ignore)`,
`Default`, `Flag`, or `Exit`. Registration failures are `SetupError`;
allocation may also fail before the kernel disposition changes.
Original dispositions and the incoming mask are restored when the driver
leaves, including after an escaping host ERR exception.

The two signal handlers perform only lock-free integer stores.
`signum()` reads the most recently delivered handled signal;
`clear_signum()` clears that information, not a pending EXIT request.
FLAG cannot become EXIT merely because another signal declares EXIT or
the same signal is later rearmed. `Shutdown::signal` retains the pending
EXIT identity even if a later FLAG changes `signum()`.

`checkpoint(bool deferred = false)` raises a signal exit request in ordinary
execution context only when dispatch is allowed. A true argument defers
dispatch, not receipt or `signum()` updates. Neither phase of terminal
handling can redispatch; ordinary failure and explicit exit/fail keep their
own routes even while a signal is pending.

Polls belong before/after relevant commands, pipelines, functions, and
loops, including return and reader false/completion edges. The remaining
signal bridge must export the shared deferral plan through acquisition and
its legal adjacent attest or direct failed-branch replacement; the consumer
must not reconstruct that analysis or simply poll after every statement.
Command, reader, and capture APIs add no hidden checkpoints.
`run` has fixed body-entry and normal-completion checks; it installs no
EXIT dispositions automatically. Signal-free generated code should add
no polls. The [future regression task](../notes/tasks/ir-signal-checkpoint-emission.md)
pins both conditional emission and protected placement when that bridge is
implemented. The first consumer explicitly refuses signal-relevant input.

Internal blocking reads and ownership waits retry EINTR; public `wait_child`
returns it to the caller. Signal recording does not interrupt ownership
cleanup or automatically kill children: shutdown waits for the
next checkpoint, which can be delayed by foreground work or pipe EOF.
The fixtures use finite helpers and a two-way pipeline handshake.
Linux traces confirm interrupted reads/waits before ordinary-context shutdown;
the same behavior fixtures run on the real Mac using host signal constants.
There is still no runtime timeout or force-kill policy.

### Command-backed line readers

The third pair uses the checked form:

```cpp
sash::read_from("/usr/bin/printf", {"Ada\nGrace\n"}, [&](sash::LineReader &input) {
    std::string person;
    while (input.readline(person)) {
        sash::echo({person});
    }
});
```

The callback runs in the parent, so mutations to captured variables and
reference parameters remain visible. Only the producer child's stdout
is connected to the pipe. Parent stdin and stdout are not rebound: an
ordinary command in the loop still inherits program stdin, and captures
or nested readers have their own destinations and ownership.

`readline` removes one newline delimiter, retaining all other bytes,
including NUL and carriage return. An empty terminated line succeeds;
an unterminated final nonempty record succeeds once. EOF clears the
target and returns false. A read error raises `SetupError`, not EOF,
and leaves the target unchanged. These are the DD#99/DD#122 reference
rules, not whitespace splitting or a new interpretation of `read`.

`try_read_from` returns the producer's `ProcessResult`; `read_from`
checks it. Setup failure before the consumer starts does not invoke it.
Consumer exceptions propagate as themselves, not as producer outcomes.
Already-consumed records and parent mutations are not rolled back if
the producer subsequently fails.

Completion closes the reader before waiting, including when a callback
returns early or throws. Early closure can give the producer SIGPIPE;
the unchecked form retains that signal outcome. During unwinding the
consumer's original exception survives successful cleanup. There is no
force-kill policy or runtime timeout: waiting can still block if a
producer ignores the closed pipe and keeps running.

The `LineReader` is borrowed only for the callback's lifetime; a `return`
in the callback ends that region, not its surrounding C++ function.
The same explicit reader is also used by the multi-stage API below.

`readline(std::string &target, int fd = 0)` supplies the standalone borrowed-fd
form. It reads only through this record's newline/EOF, with no temporary
read-ahead buffer that could consume a later operation's input. The record
is assembled privately before publication; read/allocation errors preserve
the old target. A persistent command-backed `LineReader` remains buffered,
and its `read()` drains any prefetched bytes.

The generated source adapter now emits lexical parent reader regions and
explicit pending return/break/continue destinations. It checks producer
completion before resuming those transfers, while explicit terminal
exceptions retain the ordinary lifecycle route. Reader truth is not rebuilt
from numeric status: EOF can be false with status zero.
See the [capability manifest](transpiler/README.md) for the admitted forms
and the two independently backlogged native reader defects.

### Public child waits

`wait_child()` waits for any process-owned child. `wait_child(selector)`
uses POSIX `waitpid` selection: a positive PID, zero for the caller's
process group, -1 for any child, or a negative process-group ID.
The signed 64-bit operand must fit `pid_t`; an out-of-range value returns
`invalid_argument`, never a truncated selector.

The allocation-free, `noexcept` call returns `WaitResult`: the actual
reaped `pid` and a `ProcessExit`, `ProcessSignal`, or `std::error_code`.
On error the PID is -1. `outcome_status(result)` projects exit/signal
to the usual numeric status and errors to -1. Exit 7 is a successful reap,
not a wait error; exit 143 remains distinguishable from SIGTERM.
EINTR is returned immediately, not retried.

Public and private waits share one reaping path. If a reader owns the child,
its existing owner retains the terminal status without allocating, including
exit zero. Reader completion then closes its input and uses that status
instead of reaping twice. Public waits never replay retained outcomes:
another wait for an already-reaped child gets the kernel's ECHILD.
Nested readers retain their own children's results; forked children cannot
adopt the parent's pending children or cached outcomes.

The runtime API itself changes no source latch and adds no signal checkpoint.
The generated adapter now retains separate last-child and wait-outcome state;
waiting does not overwrite ordinary command status. It deliberately maps
omitted/nonpositive source selectors to wait-any, matching current native,
without changing the public runtime's POSIX selectors or range checks.
The native [positive-selector truncation](../notes/tasks/bug-wait-pid-selector-truncation.md)
is backlogged, not copied into C++.

### Background jobs

`spawn(Stage)` launches an unmarked callback and returns its PID immediately.
There is no completion-owning `Child` whose destructor would wait implicitly,
and main completion does not join jobs. Fork failure follows the existing
fatal lifecycle route. The child closes inherited private descriptors and
invalidates their copied owners/readers, preserving diagnostics, then enters
the same child-only evaluation/termination boundary as generated stages. A job has
no joined pipeline owner to receive quiet setup errors, so unhandled child
errors are reported there instead of silently disappearing.

The source adapter preserves inherited lexical positionals, locals and
collection slots while clearing parent loop/reader/return destinations.
It also preserves the physical pre-fork last-child PID; frontend facts,
not the consumer, determine which latch reads are legal.
Ordinary external jobs keep a wrapper PID here. Command-bearing exec uses
the retained resolved absolute target and replaces the child, including from a
named callee and with admitted attached redirects. Its PID remains the one
returned by spawn. Fd-only exec retains its separate descriptor transaction.
Native now execs a single external job directly and refuses a redundant
`exec cmd &` (journal 757);
[C++ parity](../notes/tasks/cpp-direct-external-job-exec.md) is a separate task.

Ordinary source temporary redirects now project setup/restoration errors
to status 1. Their callback runs outside that catch: body failures retain
their own cause/status. Generic runtime SetupError and public stage redirects
remain status 2; failed exec remains 127.
[Journal 724.064](../notes/journal/724.064-generated-jobs-and-wait-latches.md)
records the generated and runtime evidence; the broader
[process owner](../notes/tasks/cpp-process-reader-emission.md) stays open.

### Owned NUL record reads

`read(std::string_view)` splits a counted string; `read(int fd = 0)`
consumes a borrowed descriptor through EOF, defaulting to stdin. Both
return an owned `Array<std::string>` with dense zero-based indices.
String-cell values use the same operation. For command/pipeline callbacks,
use the existing reader's `read()` so prefetched line-reader bytes survive:

```cpp
auto fields = sash::read(std::string_view("a\0\0b\0", 5));
sash::read_from("/usr/bin/printf", {"%s\\0", "Ada", "Grace"},
                [&](sash::LineReader &input) { fields = input.read(); });
fields = sash::read(std::string_view{});
```

Only NUL terminates records. Leading/interior empty records survive,
a final NUL adds no synthetic field, and a nonempty unterminated tail
survives. Newline, CR, whitespace, and high bytes remain ordinary data.
Empty input/EOF returns an empty array; assigning it clears old cells.
Any other separator is converted upstream, not supplied as a read flag.
[DD#140.13](../notes/decisions/DD140.13-nul-record-reads.md) records the contract.

The raw-fd helper never closes or reflags its descriptor. The buffered
method gathers remaining bytes locally and shares the string splitter,
temporarily holding both the full input and owned fields. I/O failures
raise a labeled `SetupError`, not EOF; allocation/length failures escape.
Caller assignment remains unchanged on failure, including a source borrowed
from that target. Already-consumed bytes are not rewound, and producer
failure after completed assignment does not roll it back. Existing
command/pipeline owners still close before waiting during unwinding.
No read helper adds checkpoints, cancellation, taint checks, or lifecycle policy.

### External pipelines

The checked form takes an ordered vector of commands:

```cpp
sash::read_pipeline(
    {{"/usr/bin/printf", {"Grace\nAda\nGrace\n"}},
     {"/usr/bin/env", {"LC_ALL=C", "/usr/bin/sort"}},
     {"/usr/bin/uniq", {}}},
    [&](sash::LineReader &input) {
        std::string person;
        while (input.readline(person)) {
            sash::echo({person});
        }
    });
```

`try_read_pipeline` instead returns a `PipelineResult`. Its `stages` vector
has one optional `ProcessResult` per command; empty slots mean unstarted
stages, never invented exit zero. Observed pre-exec failures stay setup
outcomes rather than ordinary exits, with failed exec projecting to 127.
`setup_errors` separately records errors with zero-based stage indices,
explicit `Parent`/`Child` origin and encounter order, without overwriting
known child exits or signals.

An empty command list is an invalid API request and raises `SetupError`,
including in the inspectable form. Allocation failures and consumer
exceptions may also escape rather than becoming stage outcomes. Fatal
fork failure closes remaining endpoints and reaps started children before
ERR; it returns no partial pipeline result and never calls the consumer.

This command-vector API is unmarked: success requires every stage to
succeed and no parent error. Checking first raises the earliest parent
setup/cleanup error, otherwise the first failed stage's exit/signal/typed
child error in source order. `outcome_status` and marked generated stages
use the same selection; exit numbers are not a severity ranking.
All started children are accounted for before ordinary verdicts are checked;
consumed parent state is not rolled back.
[DD#140.03](../notes/decisions/DD140.03-external-pipeline-outcomes.md) records
DG's choice.

Command strings are checked before any fork. All data pipes are allocated
before launch, and each later child's stdin comes from the preceding pipe.
Parent stdin is never rebound. A detected parent setup failure skips
still-pending work, closes remaining parent endpoints before waiting, and
leaves unstarted stages explicit. A child setup/exec failure does not prevent
later launches or consumption. Each endpoint is attempted even if another close fails.
Consumer exceptions propagate unchanged after successful cleanup.

This library API supports external stages plus a terminal parent reader,
with public waits sharing retained outcomes. Generated marked C++ stages
and source reader emission, jobs and bounded persistent redirects are
described above. Their capability manifest retains the remaining restrictions.

### Whole-file reads

```cpp
const auto bytes = sash::read_file(path);
```

This in-process operation returns all bytes, including NUL, CR and final LF;
an empty file succeeds. The counted filename becomes an owned, terminated
pathname before opening. Embedded filename NUL rejects rather than opening
its prefix, and the private descriptor respects source-fd reservations.
Open/read retry EINTR; ordinary close is not retried. Explicit successful
close precedes return. Open/read/close failures throw `SetupError`; allocation
failure also leaves the receiving assignment unchanged.

Generated ordinary `$(<file)` evaluates its filename once in source order,
uses this API without a `cat` process, then removes trailing LF bytes.
Admitted integer filenames are rendered as text. Only file-I/O `SetupError`
projects to source status 1; filename-operand and allocation failures keep
their own causes. The read itself supplies no new command status. Taint and
attest requirements stay frontend-owned.
Direct file-read capture conditions and their recoverable partial-output
policy remain [separately owned](../notes/tasks/recoverable-file-failures.md).

The counted drain is shared with stdout-storage and pipeline capture, without
changing their distinct exception/publication contracts.

### Raw external-pipeline capture

The fifth pair uses the checked byte collector:

```cpp
const auto text = sash::capture_pipeline(
    {{"/usr/bin/printf", {"Ada\nGrace\n"}}, {"/bin/cat", {}}});
```

`try_capture_pipeline` instead returns `PipelineCapture`, with a counted
`output` string and a separate `PipelineResult` in `pipeline`. Failed
producer exits and completion errors do not erase already collected bytes.
The checked wrapper checks the pipeline before returning the string, so a
failed right-hand capture does not replace an existing assignment target.

The parent drains the terminal pipe concurrently into the string, preserving
NUL, CR, separators, and every final newline. It does not use capture storage or
rebind parent stdin/stdout; it shares preparation, launch, endpoint ownership,
and completion with the line-reader pipeline. The terminal command observes
A FIFO on stdout. Raw capture can run inside an in-process capture body or a parent-reader
loop without adopting their channels.

Command validation and parent setup failure before consumption leave
output empty and retain unstarted stages. Fatal fork failure unwinds without
returning a `PipelineCapture`. An empty command list throws `SetupError`.
Consumer read errors, allocation failures, and string-capacity errors also
escape the inspectable form: they are not EOF or invented child outcomes,
and no partial `PipelineCapture` is returned. Successful cleanup closes all
parent endpoints before reaping; a cleanup failure retains the existing
fatal policy.

Completion means pipe EOF followed by accounting for every owned stage.
A descendant retaining the output pipe can delay EOF; there is no runtime
timeout or automatic force-kill. Background-writer language semantics remain
separate work. Binary capture does not permit NUL in OS argument strings.

### In-process capture and remaining boundaries

`capture_stdout` redirects actual fd 1 to owned seekable storage and runs
its void body in-process. Nested frames and exception unwinding restore
the previous destination, including an originally closed stdout and its
descriptor flags. This low-level operation returns exact bytes, including
NUL and trailing newlines. Generated source applies trailing-LF removal
separately; it does not change the raw library byte contract.

`try_capture_stdout` returns either that complete string or a `SetupError`
from capture construction/completion. Its void callback runs outside those
catches: a callback exception, even another `SetupError`, propagates unchanged
after restoration. Allocation and terminal failures are not successful empty
captures. The checked `capture_stdout` wrapper rethrows capture-I/O errors.
Generated source projects only the returned I/O errors to status 1; generic
library errors retain status 2.

The consumer emits structured kernel-backed bodies through this API,
including nested captures, body-local loops/readers, bare returns and void
forwarding. Retained private-entry facts initialize fresh locals; enclosing
ordinary locals, arguments and collection slots remain accessible. Completed
global mutations survive a later failure or exit, but an interrupted RHS
does not replace its receiving scalar.

The same paths serve admitted word/argument/interpolation/test operands,
including typed collection keys/indexes. Owning temporaries retain earlier
values across later effects, lazy alternatives execute only when reached,
and outer result handling does not suppress an operand failure. Complete
RHS publication also applies to cell and collection replacement.

Eligible single-producer named-predicate conditions retain three independent
results: captured bytes, full signed numeric status and actual Boolean truth.
The latter cannot be reconstructed from numeric zero: forwarded reader EOF
can be false with status zero. Completed true and false attempts bind their
own output, including empty bytes; interrupted attempts retain the old scalar.
Generic redirected conditions carry truth out of their descriptor callbacks,
with canonical scalar/collection arguments prepared before redirects.
This is generated-code result handling, not a new runtime capture API.

Producer-classified buffer bodies instead use `capture_buffer`, which diverts
runtime fd-1 output into an owned counted string. It neither rebinds stdout nor
allocates capture descriptors, and works with stdout closed or descriptors
exhausted. It is not a general interceptor for external or arbitrary descriptor
writes; frontend buffer eligibility remains authoritative.
Nested scopes restore their enclosing destination on completion or exception.
Kernel captures suspend memory routing through descriptor restoration;
generated stages/jobs clear the inherited pointer before evaluating their
bodies. Parent-reader callbacks keep the parent's buffer destination.
Allocation and callback failures escape without publishing a partial result.
Both raw capture APIs retain trailing LF; source completion alone trims it.

Kernel capture on Linux uses memfd without a filesystem fallback. Darwin uses a private
mkstemp file, unlinked before the body writes and marked close-on-exec.
Temporary-directory, creation, unlink, and flag failures are explicit
setup errors; a failed setup never executes the body. Raw external capture
still uses a pipe and succeeds even if TMPDIR is invalid.
Darwin shared-memory fds cannot provide ordinary read/write operations.
See [DD#140.04](../notes/decisions/DD140.04-macos-posix-adapter.md).

The runtime is single-threaded and its output helpers use raw descriptor
writes unless a memory destination is active. Captured code must not mix in
buffered stdio/iostream output. Capture completion does not wait for background writers: source must
wait explicitly before leaving the body when their later bytes are required.
Temporary redirections, source-fd reservation and bounded persistent redirects
are implemented above. Ordinary checked file slurps are part of the bounded
consumer; direct slurp conditions remain unsupported. Anonymous capture bodies
and their status results are retired by DD139, not queued process features.
The runtime callback API can run arbitrary host C++ without expanding source
capture admission.
Failure to restore descriptor state during unwinding is diagnosed
and terminates rather than continuing on the wrong stdout.

Shared POSIX operations and ownership live in `src/platform_posix.cpp`.
`src/lifecycle.cpp` owns the shared POSIX signal and program boundary.
`src/platform_linux.cpp` supplies memfd, pipe2, and environment access;
`src/platform_darwin.cpp` supplies unlinked capture files, pipe/CLOEXEC,
and CRT environment access. Public interfaces and examples have no
Linux-only headers. The build chooses the host adapter and recreates its
archive so a stale backend member cannot remain active.

Project [status](../notes/status.md),
[tasks](../notes/tasks/cpp-transpiler-runtime-before-ir.md),
[decisions](../notes/decisions/DD140.15-checked-exit-explicit-err.md), and
[journal](../notes/journal/724.022-checked-exit-explicit-err.md) live in
`../notes/`, alongside the compiler's records. The
[pre-adoption C++ status](../notes/journal/724.108-cpp-status-before-adoption.md)
is preserved as history, not the current handoff.
