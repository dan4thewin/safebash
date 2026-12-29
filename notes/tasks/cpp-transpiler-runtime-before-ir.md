title: "Complete the external C++ runtime alongside generated language support"
status: open
kind: component
component: [sash-cpp]
rc: post
depends:
  - cpp-current-main-runtime-alignment
  - cpp-process-reader-emission
  - cpp-regex-target-alignment
gates:
  - "a standalone C++17 library supports source-shaped hand-written programs without compiler internals or an IR reader"
  - "Linux process launch, redirection, memfd capture, streaming pipelines, and shutdown work together"
  - "sparse arrays and maps use std::map; regex operations use std::regex with ECMAScript grammar"
  - "resource ownership and failure paths are exercised through native executable fixtures"
  - "shared POSIX ownership and small host adapters support real Linux and macOS builds"
  - "the remaining consumer work is source-to-C++ emission and call-site semantics, not unfinished runtime machinery"
original-path: "notes-exp/tasks/cpp-transpiler-runtime-before-ir.md"

**Adoption context (2026-12-17).** This task keeps its recorded disposition
and owns the same component work in `notes/tasks/`. [Journal 724](../journal/724-cpp-main-adoption.md)
records main integration and successful IR10 acceptance. Measurements
below are historical, not renewed acceptance. [DD139](../decisions/DD139-capture-single-producer.md)
supersedes anonymous-capture requirements; its isolated `$(exec f)` ~~remains
pending under capture-exec-fork~~ is native since
[capture-exec-fork](capture-exec-fork.md) (journal 725). JSON11 lists it in
`isolated_captures`; the C++ consumer refuses it until
[cpp-language-completion](cpp-language-completion.md) delivers it.

## Purpose and relationship to the producer task

The 2026-12-01 [current-main roadmap](cpp-current-main-roadmap.md) and
[DD#140.16](../decisions/DD140.16-current-main-and-structured-json-ir.md) supersede
the original runtime-before-IR delivery order. The
[first generated slice](cpp-first-generated-slice.md) is delivered; it needed
only the bounded runtime alignment, not completion of this task.

Retain the standalone C++17 library and useful hand-written runtime controls.
The producer draft is now approved for revision/publication and the consumer
is a standalone Rust CLI. This runtime owner does not implement a temporary
source interpreter or privately duplicate compiler admission.

The bounded alignment, process/reader, and regex tasks own their coupled
runtime migrations and generated proofs. Their dependency edges here make
this task an honest whole-library completion owner. Remaining formatting,
path/OS helpers, and library-wide ownership/platform work stay here.
The first slice, regex extension and bounded process/reader generation are
delivered. Their completion is not a claim that this whole-library owner is
finished or another runtime-before-IR embargo.
Hand-written fixtures remain independent runtime tests, not evidence that
an IR reader or generated slice exists.

The process owner's shared wait prerequisite is delivered:
public runtime waits retain terminal outcomes in existing private child
owners, so later reader completion does not reap twice.
Generated stages, parent readers, jobs and source wait latches are now
delivered too; see the [process owner](cpp-process-reader-emission.md).
Its [persistent-descriptor increment](../journal/724.065-persistent-descriptors.md)
adds close, whole-list descriptor transactions and atomic invoker rebinding.
The [ordering and target increment](../journal/724.066-ordered-redirects-and-exec-targets.md)
adds lazy persistent targets, consistent arguments-first C++ ordering and
retained resolved exec targets.
[General replacement](../journal/724.067-process-replacement-and-generated-err.md)
now uses those targets without an extra fork, including through named
functions and child/handler bodies. Its temporary setup is independently
handleable; actual replacement failures stay terminal. The same increment
adds the generated-ERR terminal operational-error adapter, without changing
hand-written host callbacks or implementing ERR attempts.
[General kernel-backed captures](../journal/724.068-general-kernel-captures.md)
preserve complete RHS publication. DD139 now gives private entry and
reader/return isolation to named producer functions, not to the capture.
The inspectable I/O outcome API keeps callback exceptions
outside setup/completion catches; generated source projects only capture-I/O
errors to status 1.
[Compiler-managed buffer captures](../journal/724.069-compiler-managed-buffer-captures.md)
now use genuine memory transport without rebinding stdout or allocating
capture descriptors. Scoped routing, mixed kernel nesting, generated-child
detachment and parent-reader ownership preserve the same body/publication
contract. [Operand captures](../journal/724.070-ordered-operand-captures.md) now
reuse those paths in otherwise-supported word positions, preserving ordered
values, lazy reachability and complete publication without a runtime change.
[Named-predicate capture conditions](../journal/724.071-predicate-capture-conditions.md)
now retain completed bytes, full signed status and actual Boolean truth,
including forwarded reader EOF and redirected calls. Interrupted attempts
remain unpublished. This also needs no runtime change.
[Ordinary checked file slurps](../journal/724.072-ordinary-file-slurps.md) now use
the shared in-process counted drain, private descriptor ownership and explicit
close-before-return, with source-only LF/status projection. Filename NUL
rejects in C++ and the coupled native runtime repair. Anonymous status results
are retired by DD139, not pending enforcement work; direct slurp
conditions retain the native recoverable-file policy boundary.
[Redirected results](../journal/724.073-redirected-results.md) now retain generic
discard and compatible void/status/int forwarding across descriptor restoration.
Handled attached setup/restoration returns false/status 1, replacing a completed
result without undoing effects. Operand/body errors remain outside redirect
catches; capture-I/O remains a separate publication barrier. No runtime-library
change or general file-recovery migration was needed for this increment.
[Shared status-producer forwarding](../journal/724.074-status-producer-forwarding.md)
now covers admitted returned tests, arithmetic predicates, negation, lazy lists
and capture conditions through the existing condition emitter. It retains
numeric status separately from truth before cleanup, including EOF with a
preceding nonzero status. Anonymous logical results explicitly refuse instead
of disappearing. This consumer-only increment needs no new runtime API.
[Sole parent-reader captures](../journal/724.075-sole-reader-pipeline-captures.md)
historically shared the stdout-body path, preserving parent writes and cleanup
instead of sending the final reader to child-stage emission. DD139 now requires
that reader pipeline in a named producer function. The milestone closed the
bounded process owner after explicit refusal/ownership reconciliation.
Command-bearing exec uses retained canonical resolved targets; remaining core
forms still have their existing language-completion owner. Cwd mutation and
selectors are delivered in the December 9 increment below.

Implementation lives under `sash-cpp/`, not inside `sash-rt` or the existing
SSA-based C backend. Its journal, tasks and decisions are consolidated into
`notes/`; `notes/status.md` supplies the shared current handoff.

The front end is undergoing active fixes. Runtime development must not
freeze its current accepted forms, reproduce its bugs, or depend on a
particular arrangement of its passes.

## Directory selectors - delivered

The [regex owner's](cpp-regex-target-alignment.md) common-selector handoff is
implemented for `glob` and `rglob`. One owned directory-enumeration path
handles reserved descriptors, interrupted open/read, adoption and close,
lexical absolute paths, per-pattern sorting and complete-batch publication.
`rglob` reuses actual target regex matching and the syntax helper; immutable
`r?` proof remains upstream rather than becoming a consumer flow checker.

Generated selectors preserve DD131/DD132's distinct
pattern/dotfile rules, basename matching, lexical absolute output paths,
per-expansion sorting with duplicates, ordinary accumulation and scratch expiry
before operand evaluation. Empty pattern lists do no enumeration; no-match is
successful empty output, not a substitute for a failed directory operation.
Array/append/for literal-star sugar uses the same selector and list machinery.

[Journal 724.091](../journal/724.091-core-collections-filesystems.md) records the
139-fixture Linux GCC/C++17 campaign: 196 generated executions, 195 native
comparisons, 265 consumer boundary cases, 106 runtime groups and four regex
helper I/O cases. Ten calibrated syscall injections pin actual ownership and
failure paths; missing/double-close and missed-injection controls prove the
fault checker can reject bad evidence. Independent compiled omissions pin
multi-star refusal and nonpublication of an earlier batch after later failure.
The private runtime restores byte-identically to its same-path positive.

This closes the selector handoff, not the broader runtime/language owner or
new Clang, Apple, sanitizer or signal-support obligations. The AI reused the
existing path/OS owner and shared helpers; no new language policy was selected.

## Historical delivery record

The fifteen milestones below retain their original contracts, baselines,
counts, and evidence. They are not rerun or retrospectively upgraded by the
new roadmap. In particular, live source key loops, replacement fillers,
nonzero-exit-to-ERR routing, and the old schema references are historical.
Current requirements follow DD#140.16 and the named migration owners.

## First runnable milestone - implemented

`sash-cpp/examples/greetings.cpp` is a hand-written equivalent of the
adjacent sash program, retaining a function, sparse map, loop, regex
condition, and capture. It prints `Hello, Ada!` using the standalone
library. Build and run it with `cd sash-cpp && mk -p 1 test`.

The first slice provides command outcomes, checked wrappers, a specific
exception boundary, raw byte output, ECMAScript construction, and nested
memfd capture with descriptor restoration. GCC, Clang, and host-GCC ASan
exercise eight native fixture groups and the example's expected output.
The [journal](../journal/724.001-first-cpp-program.md) records the scope and
the [sanitizer task](sanitizer-host-compatibility.md) records the remaining
UBSan host limitation.

This was not completion of the roadmap. Pipeline/reader ownership and
lifecycle milestones are recorded below; general redirection and the
collection-operation library remain. The sash counterpart compiles and
runs with DG's supplied `~/src/safebash/_tmp/sash` and the runtime archive
from the same checkout. Both executables produce exactly `Hello, Ada!\n`,
also matching the independently specified output. The already-filed local
rustix build failure does not block this reference run.

## Second runnable milestone - implemented

`job_report.cpp` and its sash counterpart retain a real worker-label
function, sparse records, a two-round while loop, for traversal, and a
regex branch. The function runs an external printf inside capture;
external test commands supply a condition and explicitly discarded
results. Both programs match their independent eleven-line expected output.

DG selected single-threaded fork/exec after comparison with a posix_spawn
hybrid; [DD#140.02](../decisions/DD140.02-foreground-fork-exec.md) records the choice.
The library now has foreground `try_execute`/`execute`, distinct normal
exit/signal/setup results, prebuilt argv, inherited environment, and child
ownership through wait. There is no shell fallback or PATH search.

Fourteen native fixture groups pass with GCC, Clang, and host-GCC ASan.
Linux strace probes exercise fork failure, interrupted wait, partial
descriptor relocation, and setup reporting without child writes.
The [second journal entry](../journal/724.002-job-report-and-foreground-processes.md)
records the reporting-write bug found and fixed during implementation.

This completed the first Linux launch/capture slice; the subsequent
[macOS milestone](../journal/724.008-macos-posix-runtime.md) is now implemented.
It does not complete
background/public wait, forked C++ stages, call-site result handling,
pipelines, redirects, or the full lifecycle.

## Error-path demonstration - implemented

`cd sash-cpp && mk -p 1 error-demo` now runs 112 isolated cases: 53 basic
outcome/exception cases, 45 injected faults, and 14 EINTR recoveries.
`examples/error_paths.cpp` exposes the existing checked, caught, and
discarded handling, with unchanged capture targets after failure.
The shell catalog adds setup, descriptor, capture, launch, wait,
diagnostic-write, and fatal cleanup paths.

GCC and Clang run the full catalog. Faults are checked in their syscall
traces, and ordinary/fatal negative controls fail without injection.
A Linux subreaper owns descendants of traced cases, including the fixture
whose runtime owner deliberately cannot reap during fatal cleanup.
The allocation-boundary demonstration throws `std::bad_alloc` explicitly
rather than exhausting the shared host; corrupted internal status is not
manufactured. The basic subset does not need strace.

This is a demonstration of the implemented slice, not completion of later
runtime machinery or per-stage result suppression.
[Journal 724.003](../journal/724.003-error-path-showcase.md) records the evidence
and limits of the original 103 cases; journal 724.004 adds the reader cases.
The runnable catalog is documented in `sash-cpp/README.md`.

## Third runnable milestone - implemented

`stream_report.cpp` and its sash counterpart stream four external records
through a parent-side `while readline`. A real function fills the caller's
sparse collection (`=workers` in sash, an ordinary C++ reference), captures
external worker labels inside the loop, and retains entries at indices
1, 2, and 4 afterward. Both match an independent nine-line expected file.

`read_from` checks one producer's completion; `try_read_from` retains its
typed outcome. The borrowed `LineReader` is explicit, never an ambient fd 0
binding. Reader effects precede producer status, and cleanup closes the
pipe before waiting on normal, early, exceptional, and partial-setup paths.
Consumer exceptions remain distinct from producer outcomes. Line records
follow the DD#99/DD#122 reference rules, preserving binary bytes and an
unterminated final record while clearing the target at EOF.

Nineteen native fixture groups and all three C++ goldens pass with GCC,
Clang, and host-GCC ASan. A two-way handshake proves the consumer runs before
producer completion; other cases exercise nested readers/captures, original
stdin, private descriptor inheritance, early SIGPIPE, and ownership failures.
The full 112-case error catalog passes on both compilers, and five new
negative controls reject the same runs with injection removed.
[Journal 724.004](../journal/724.004-streaming-worker-report.md) records the scope.

This is the single-producer parent-reader slice, not multi-stage pipelines,
forked C++ stages, public wait, pipeline suppression, general redirection,
or shutdown. Those remain below; the macOS storage choice remains open.

## Fourth runnable milestone - implemented

`pipeline_report.cpp` and its sash counterpart feed printf through
C-locale sort and uniq before a parent reader fills the caller's collection.
The ten-line report retains real functions, while/for loops, captured
labels, and an upstream-failure condition whose final stage succeeds.

DG selected all-stage outcome retention and failure on any stage.
The original rightmost-failure aggregate was replaced by the first failing
stage in source order during current-main alignment
([DD#140.03](../decisions/DD140.03-external-pipeline-outcomes.md),
[journal 724.058](../journal/724.058-first-failure-pipeline-alignment.md)).
`read_pipeline` and `try_read_pipeline` reuse launch and line-reader
machinery. Unstarted stages are explicit; setup/cleanup errors are kept
separately from known child exits/signals. Partial construction and
consumer unwinding close all remaining endpoints before waiting.

Twenty-three fixture groups and all four C++ goldens pass with GCC, Clang,
and host-GCC ASan; the supplied native compiler matches all four sash
goldens. The full showcase has 151 cases: 73 basic, 61 faults, and 17
recoveries, passing on both ordinary compilers. Eight new uninjected
controls, two focused selectors, and three implementation reversions
pin the completion and ownership rules.
[Journal 724.005](../journal/724.005-external-pipeline-report.md) records the
counter-prelude harness fix and outcome-preservation correction.

This completes multiple external stages with a terminal parent reader,
not forked C++ stages, per-stage result suppression, public wait, general
redirects, or shutdown.

## Fifth runnable milestone - implemented

`capture_report.cpp` and its repaired sash counterpart capture a five-stage
external pipeline in a summary function, nest it inside a framed function
capture, and retain two rounds for later traversal. Both produce the
independent eight-line report. The native capture/status/attest sequencing
was repaired separately in [journal 724.006](../journal/724.006-capture-report-repair.md);
this milestone completes the C++ companion and runtime.

`try_capture_pipeline` returns exact counted bytes and a separate pipeline
result; `capture_pipeline` checks completion before returning the string.
The raw consumer shares command preparation, launch, endpoint ownership,
and reaping with the line-reader pipeline. Failed producer output and bytes
preceding a completion error remain inspectable. Read/allocation exceptions
escape rather than becoming EOF or a child verdict. External-only capture
uses a concurrently drained pipe; general in-process capture retains memfd.

Twenty-seven fixture groups and all five C++ goldens pass with GCC, Clang,
and supported host-GCC ASan. The supplied native compiler matches all five
sash goldens. The predicted and observed error catalog is 169 cases:
85 basic, 65 faults, and 19 recoveries. First/second read probes use a live
finite binary producer and baseline-calibrated data fds. A real collector
allocation fault checks descriptor/reap ownership without host exhaustion.
Six uninjected controls and three source mutations pin injection, raw
newlines, failure-byte retention, and independence from memfd.
[Journal 724.007](../journal/724.007-raw-pipeline-capture.md) records the scope.

This completes raw external-pipeline capture, not source-level newline
treatment, background-writer policy, call-site result handling, forked C++
stages, redirects, public wait, or shutdown. The runtime roadmap remains
open; no producer change or IR reader is included.

## macOS bring-up - implemented

DG selected an existing Mac for the next milestone. The shared C++17 code
now runs with Apple Clang/libc++ on Apple Silicon. POSIX launch, byte I/O,
restoration, and child ownership are shared rather than duplicated.
Linux retains memfd/pipe2; Darwin uses immediately unlinked mkstemp capture
files, owned pipe/CLOEXEC setup, and `_NSGetEnviron`.
[DD#140.04](../decisions/DD140.04-macos-posix-adapter.md) records the contract.

Twenty-eight fixture groups and five C++ goldens pass on both hosts,
including supported Linux and Apple ASan builds. Invalid TMPDIR refuses
Darwin in-process capture before the body, but neither Linux memfd nor
raw pipe capture depends on it. Four isolated Darwin call-error controls
pin setup cleanup; skipped unlink/CLOEXEC mutations turn the relevant
checks red. [Journal 724.008](../journal/724.008-macos-posix-runtime.md) records
the real-host evidence. The
[Darwin fault runner](cpp-darwin-fault-harness.md) is follow-up automation.

The pairs now use utility paths common to both hosts and explicit paste
stdin. The native Linux reports remain unchanged. Linux-only strace and
subreaper targets reject Darwin explicitly. No lifecycle or language
policy is introduced; the full runtime task remains open.

## Sixth runnable milestone - lifecycle implemented

Historical END milestone, superseded by the fifteenth milestone and
[DD#140.15](../decisions/DD140.15-checked-exit-explicit-err.md) below.

`lifecycle_report.cpp` and its sash counterpart retain collection state
from a real captured function, discard only another function's returned
int, and explicitly exit into END. END catches one failed command,
discards another, and traverses the saved collection; all source functions
are defined outside END. Both match the independent eight-line golden.

The driver distinguishes normal completion, explicit exit, known uncaught
body failure, and a signal request. Successful body unwinding closes
pipeline endpoints before reaping and restores capture before owner-only
END. An explicit END exit overrides status without re-entry. There are
no automatic END failure guards or inherited unchecked function mode.
Invalid unhandled C++ END exceptions escape; mandatory source handling
and the definition restriction remain future front-end enforcement.

Shared POSIX signal handlers only store lock-free most-recent and pending
EXIT integers. Checkpoints are explicit at caller/function/loop boundaries,
not hidden in command or reader helpers. Reads/waits retry EINTR, and
blocking work can delay shutdown; no force-kill or runtime timeout was added.

All 35 fixture groups and six C++ goldens pass with GCC, Clang, supported
Linux ASan, actual Apple Clang/libc++, and Apple ASan. The real native
compiler matches six goldens, and the Linux catalog remains 169 cases.
Six new signal-call probes reject missing injections; two deny allocation
while forcing private handoff failures. Pre-acknowledgement consumer failure
closes the fixture's exec-private writer before reaping. Three isolated
mutations pin separate FLAG/EXIT identity, no implicit END policy, and
main-only END. See [journal 724.011](../journal/724.011-lifecycle-runtime.md).
This milestone does not implement forked C++ stage ownership or the
remaining value, argument, redirect, and wait operations.

## Seventh runnable milestone - collections and arguments implemented

`option_report.cpp` and its sash counterpart use real preparation and
argument-reporting functions. A collection is forwarded to a preparation
helper; sparse writes/deletion, population length, typed-zero
reads, joins, pairwise map construction, copied keys, and argument
dispositions produce an independent seventeen-line golden.

The runtime keeps standard-map aliases visible. Shared live range adapters
borrow the collection, save a copied key, and resume at its next greater
present key after each body. They return copied loop values, safely
handling current-cell deletion, clearing, later insertion, and mutation
through aliases. This implements DD#140.07's sorted live walk, not a claim that
the native table cursor has identical mutation behavior.

Defaults and requirements share scalar/cell rules and evaluate operands
lazily. Joins and argument snapshots preserve counted bytes, stored empty
cells, and typed integer zeros. Only explicit elision removes a scalar
identity; an empty splat default produces one argument. Prepared argument
vectors are owned before launch and still use the existing NUL rejection.

All 41 groups and seven C++ goldens pass with GCC, Clang, supported Linux
ASan, real Apple Clang/libc++, and Apple ASan. The supplied native CLI
matches seven sash goldens; both Linux compilers retain the fault gates
and 169-case catalog. Five isolated implementation mutations fail for the
intended assertions, not timeouts. See
[journal 724.014](../journal/724.014-collection-argument-runtime.md).

The current pair forwards one slot to conform to DG's 2026-11-02 DD#100
amendment in the active reference checkout, rather than passing the same
collection twice. Its golden is unchanged. The library retains ordinary
C++ references and generic alias-safety fixtures; the producer owns source
call admission. Journal 724.014 records the earlier duplicate-slot demonstration.

The IR reader, emitter, producer, native compiler, argv/environment ingress,
and remaining value/read, redirect, and wait families are unchanged.

## Eighth runnable milestone - checked arithmetic implemented

`arithmetic_report.cpp` and its sash counterpart retain a real int-returning
subtotal function, counting for, while, if, and a lazy ternary. Both match
an independent ten-line report. Integers remain `std::int64_t`; checked
functions implement native DD#25 overflow, division/remainder, power, and
unbounded nonnegative shift semantics.

[DD#140.08](../decisions/DD140.08-checked-integer-arithmetic.md) records DG's choice
of functions rather than a numeric wrapper. The AI implemented standard
bounds checks, unsigned-bit shifts, and checked exponentiation by squaring.
`ArithmeticError` is distinct from command verdicts, reports status 2 at
the ordinary body boundary, and receives no automatic END handling.

All 44 groups and eight C++ goldens pass on GCC, Clang, supported Linux
ASan, actual Apple Clang/libc++, and Apple ASan. The pinned supplied native
CLI/archive match eight sash goldens; ordinary Linux compilers retain the
fault gates and 169-case catalog. Arithmetic-only UBSan passes with two
independent detection canaries, and six isolated mutations fail their
intended assertions. See
[journal 724.015](../journal/724.015-checked-integer-arithmetic.md).

This completes checked operations, not accountable string-to-int
conversion, numeric ingress, or the remaining text/read families. No IR
reader, emitter, producer, or native code changed.

## Ninth runnable milestone - numeric inputs implemented

`numeric_report.cpp` and its sash counterpart use explicit program inputs,
owned argv snapshots, optional getenv, shared strict conversion, and a real
charge function feeding checked multiplication. With `08 0` and a hex rate,
both match an independent eight-line report.

[DD#140.09](../decisions/DD140.09-numeric-ingress-and-conversion.md) records the
source-authoritative input/conversion contracts and the AI's reversible
implementation choices. Missing getenv is a result, not an automatic abort;
set-empty remains present. Invalid and out-of-range numeric text follows
default/required disposition, valid zero stays zero, and scalar/string-cell
conversion shares an allocation-free parser and lazy requirement renderer.
Actual metadata/allocation failures remain visible; required conversion
preserves the destination and existing body/END boundaries.

This completes the bounded argv/environment and strict numeric unit, not
the remaining text/read/regex families or IR consumption. No native code
or producer changed.

## Tenth runnable milestone - byte-string operations implemented

`string_report.cpp` and its sash counterpart retain a real option function
and string-cell traversal. `COUNT=08` is sliced into key/separator/value:
only the key becomes `count`, while unchanged `08` converts strictly to 8.
Both match an independent seven-line report; there is no implicit trimming,
Unicode normalization, or malformed-number repair.

[DD#140.10](../decisions/DD140.10-counted-byte-string-operations.md) records shared
value/cell operations: checked byte length, owned signed/clamped slices,
ASCII-only upper/lowercase copies, and nonempty print/graph predicates.
Omitted and explicit-zero length differ; signed minima, interior NUL and
high bytes remain defined. Allocation failure escapes instead of publishing
an empty replacement. Pure helpers add no hidden checkpoints.

This completes basic byte-string operations, not regex replacement, bulk
reads/splitting, remaining formatting, or IR consumption. No native code
or producer changed. All 51 groups and ten goldens pass across GCC, Clang,
Linux ASan, real Apple Clang/libc++, and Apple ASan. Text-only UBSan,
eight isolated negative controls, ten real-CLI source pairs, and the
unchanged 169-case catalog are recorded in
[journal 724.017](../journal/724.017-counted-byte-string-operations.md).

## Eleventh runnable milestone - regex matching and extraction implemented

`regex_report.cpp` and its sash counterpart retain a real function,
whole-match extraction, capture arrays, repeated group extraction,
pairwise map construction, and numeric conversion. The harmless
`COUNT=08;EMPTY=;RATE=0x7` input matches an independent nine-line report.

[DD#140.11](../decisions/DD140.11-regex-matching-and-extraction.md) separates DG's
pragmatic engine/iteration choices from their observable target policies.
Subjects remain fully counted through NUL, and standard regex_iterator
preserves original anchor context and retries nonempty matches after empty
ones. Native's retained first-NUL boundary and suffix progression are not
silently copied or described as bugs.

Output capture arrays are built locally and swapped on completion: no-match
clears them, while exceptions preserve the previous target. This simple
C++ strategy also supports a subject borrowed from its output target.
Literal NUL patterns now fail explicitly with guidance to use `\x00`,
after a direct standard-library probe found incorrect matching. DG requested
a [native backlog item](reject-literal-nul-patterns-and-source.md)
separately; no native code changed.

This completes matching/extraction, not replacement templates, bulk
reads/splitting, remaining formatting, or IR consumption.
The fresh reference compiler's DD#127 checks also required adjacent
source attests in the job/reader/lifecycle pairs and an internal attest
in the shared summary producer. Their golden bytes remain unchanged.
All 55 groups and eleven goldens pass across GCC, Clang, Linux ASan,
real Apple Clang/libc++, and Apple ASan. Regex-only UBSan, nine isolated
mutations, eleven pinned real-CLI pairs, and the unchanged 169-case catalog
are recorded in
[journal 724.018](../journal/724.018-regex-matching-and-extraction.md).

## Twelfth runnable milestone - regex replacement implemented

`rewrite_report.cpp` and its sash counterpart retain a real function,
first/global rewrites, a condition, literal dollar/backslash output, and
string-cell traversal. The harmless `COUNT=08;RATE=7` input matches an
independent ten-line golden with equivalent C++/native templates.

[DD#140.12](../decisions/DD140.12-regex-replacement-templates.md) records DG's
selection of standard C++ notation. Subjects/formats are counted through
NUL/high bytes; normal misses return owned unchanged input, and exceptions
preserve caller assignment. Standard iteration and explicit-range match
formatting avoid the measured convenience-overload format truncation.
No bespoke parser, runtime adapter, or hidden checkpoint was introduced.

All 58 groups and twelve goldens pass across GCC, Clang, Linux ASan,
real Apple Clang/libc++, and Apple ASan. Replacement-only UBSan, eight
compiled mutations, twelve pinned real-CLI pairs, independent extra inputs,
and the unchanged 169-case catalog are recorded in
[journal 724.019](../journal/724.019-regex-replacement-templates.md).

This completes replacement, not bulk reads/splitting, remaining formatting,
or IR consumption. Native-template translation remains deferred to the
future consumer; no native implementation or producer changed.

## Thirteenth runnable milestone - NUL record reads implemented

`record_report.cpp` and its sash counterpart retain a real function,
caller-owned array, and ordinary field traversal. The default
`Ada||Grace|Linus|` input is converted upstream to NUL, preserving a real
empty field. External NUL records replace a stale cell, are joined, and
are cleared with empty input. Both match an independent ten-line golden.

[DD#140.13](../decisions/DD140.13-nul-record-reads.md) retains DD#99's NUL-only
terminator semantics: owned dense string arrays, no synthetic final field,
and replacement at empty input/EOF. Counted strings, string-cell values,
borrowed fds, and buffered command/pipeline readers share one splitter.
The simple collector temporarily holds the full input and owned fields;
an existing reader consumes its prefetched tail first.

I/O/allocation failures preserve caller assignment without rewinding
consumed bytes. Borrowed fds remain open and unchanged. Existing owners
close before waiting during unwinding; producer failure after completed
assignment does not roll it back. No flags or hidden checkpoints were added.

All 62 groups and thirteen goldens pass across GCC, Clang, Linux ASan,
real Apple Clang/libc++, and Apple ASan. NUL-only UBSan, ten compiled
mutations, thirteen pinned real-CLI pairs, four independent extra inputs,
59-file Mac parity, and the unchanged 169-case catalog are recorded in
[journal 724.020](../journal/724.020-nul-record-reads.md).

This completes bulk reads/splitting, not remaining formatting, general
redirects, public wait, forked-C++/background ownership, or IR consumption.
The actual CLI's current hex-NUL source spelling is used without changing
the native implementation or the protected producer proposal.

## Fourteenth runnable milestone - temporary redirections implemented

`file_report.cpp` and its sash counterpart retain real writing/collection
functions, ordered/nested redirects, both duplication orders, and explicit
fd 3. The private-directory harness matches an independent eleven-line
golden and leaves a caught failure's stderr file empty.

[DD#140.14](../decisions/DD140.14-temporary-redirections.md) records DG's compiler/
runtime seam: source descriptor numbers are metadata; private pipe, capture,
backup, and diagnostic copies are runtime/OS allocations. `run` accepts the
source-fd set before allocation, with 0/1/2 implicit. The future producer
should export its already-computed set, without encoding private numbers
or requiring duplicate consumer analysis. No producer changed.

Temporary input/output/append/read-write/duplication applies left to right.
All snapshots precede effects; partial failure skips the body, restores
bindings/flags/closed state, and releases earlier allocations without
undoing truncation. Runtime diagnostics use invoker stderr; invoker stdio
is restored before END. Persistent exec/rebinding remains pending.

All 68 groups and fourteen goldens pass across GCC, Clang, Linux ASan,
real Apple Clang/libc++, and Apple ASan. Fourteen new fault controls,
redirection-only complete-category UBSan/canaries, ten compiled mutations,
fourteen pinned real-CLI pairs, 64-file Mac parity, and the unchanged
169-case catalog are recorded in
[journal 724.021](../journal/724.021-temporary-redirections.md).

This completes temporary redirections, not persistent exec, public wait,
forked-C++/background ownership, remaining formatting, or IR consumption.
The protected producer proposal remains unchanged.

## Fifteenth runnable milestone - checked EXIT and explicitly handled ERR

DG directed adoption of implemented native DD128.
[DD#140.15](../decisions/DD140.15-checked-exit-explicit-err.md) supersedes DD#140.05:
separate optional callbacks route by cause and full-i64 status, not its
eventual process byte. EXIT is checked; its failure can enter ERR once.
ERR handles operations explicitly, with one-shot fatal arithmetic/heap
reporting rather than recursive cleanup.

The migrated lifecycle pair uses actual globals and top-level source
functions. New `terminal_report.cpp` and its sash counterpart demonstrate
EXIT -> ERR with 256, a completed global write, an interrupted capture
assignment, and an independent four-line golden.
No hypothetical final-state copy or native capture-stack port was added.

Compiler-owned `checkpoint(deferred)` protects acquisition/resolution
without delaying receipt, ordinary failure, or explicit exit. Metadata is
now borrowed and validated allocation-free by the driver, independently
of snapshot construction, so startup heap-failure ERR retains source-fd
reservations. Invoker channels are restored again on EXIT -> ERR.

All 73 groups and fifteen goldens pass across GCC, Clang, Linux ASan,
real Apple Clang/libc++, and Apple ASan. Both ordinary Linux fault gates,
the unchanged 169-case catalog, focused all-category lifecycle UBSan,
seventeen compiled reversions, and fifteen pinned actual-CLI pairs pass.
[Journal 724.022](../journal/724.022-checked-exit-explicit-err.md) records effective
negative controls, allocation-denied startup entry, and 67-file Mac parity.
This is not a full/combined UBSan claim.

Persistent redirects were the next unit at this milestone's close. The
current-main/generated-slice roadmap above now controls delivery order.
There is still no implemented IR reader, emitter, or producer migration.

## Starting points selected by DG

| Area | Starting point |
|---|---|
| Platforms | Linux first; macOS follows soon, rather than becoming an indefinite future port |
| Language | C++17 |
| Launch and threading | Single-threaded fork/exec, selected in DD#140.02 |
| Sparse collections | `std::map`, with numeric keys for indexed arrays and string keys for maps |
| Integer operations | Ordinary `std::int64_t` values with checked functions and native DD#25 arithmetic/shift rules, selected in DD#140.08 |
| Regex | `std::regex` with `std::regex_constants::ECMAScript` |
| Regex replacement | Standard C++ templates, selected in DD#140.12; native-template translation belongs to the future consumer |
| NUL record reads | Owned dense arrays with DD#99 terminator semantics, retained in DD#140.13; other separators are converted upstream |
| Descriptor seam | Compiler-supplied source-fd set; runtime/OS private allocation; temporary scopes and invoker channels retained in DD#140.14 |
| Terminal handlers | DD#140.16's current exit/fail and ERR-attempt rules; DD#140.15's ownership/storage/deferral seam; migration pending |
| General in-process stdout capture | Linux `memfd_create`, not a named temporary file or a synchronously filled pipe |
| Failure propagation | Exceptions for uncaught failures; retain caught outcomes and explicit suppression rather than making every nonzero command exit throw |
| External pipeline completion | Retain every stage; checked pipelines fail on any stage and use the first failure in source order, aligned with native by DD#140.03/DD#140.16 |
| Generated-program shape | Free functions and ordinary C++ control flow, not a bytecode engine or an SSA dispatcher |

These are external-target choices, not changes to native sash. In
particular, standard-map key order is acceptable instead of native
insertion order. Apply the chosen order consistently to keys, values,
joins, splats, and other collection traversals.

The implemented Darwin storage extension does not reopen Linux memfd.
Darwin shared-memory descriptors cannot service ordinary reads/writes,
so the fd-1 capture contract uses an unlinked regular file, not shm_open.

ECMAScript here means the C++ standard library's modified ECMAScript
grammar, not an unspecified JavaScript engine. Do not substitute POSIX
ERE or the Plan 9 engine. The regex owner must align literal admission,
quiet `r?`, and shared proofs with the actual target engine; choosing an
approximately corresponding Rust pattern checker is not sufficient.

Use the normal C++ standard library and host C/POSIX interfaces. Do not
port the native allocator, `_start`, assembly stubs, hash table, or regex
engine, and do not link `libsash_rt.a`. Small static Linux binaries are
not the constraint driving this project.

## Finding relevant responsibilities later

Paths and names below are discovery hints. Locate the current owner by
its responsibility and callers; do not apply changes by historical line
number or copy an obsolete helper.

| Responsibility | Where to start | What to recognize |
|---|---|---|
| Existing runtime operations | `sash-rt/src/lib.rs`, `inner.rs`; runtime section of `docs/GUIDE.md` | OS boundaries, string/number operations, collection operations, captures, and child ownership |
| Error and result semantics | DD#55 and DD#70 | Command verdict versus setup failure, condition handling, suppression, pipeline aggregation |
| Descriptor and diagnostic channels | DD#120; runtime fd save/restore and reservation helpers | Invoker channels distinct from temporary command redirects, private descriptors avoiding source-used descriptors |
| Pipeline reader lifetime | DD#122; pipeline lowering and reader-cleanup responsibilities under `sash/src/transform/` | Parent readers with private fds and pending children; cleanup on control-flow exits |
| General and buffered capture | Runtime capture helpers; `transform/capture_purity.rs` or its successor | In-process capture, nested frames, and the difference between collecting helper writes and redirecting actual fd 1 |
| Shutdown and signals | Experiment DD#140.15 and DD#140.16, native DD128 | Checked EXIT -> explicit ERR, cause/full-i64 status, actual globals, signal-safe recording, local publication/attest protection and source/runtime dispatch |
| Explicit wait | DD#126; runtime wait and cached-reader-status helpers | Reaped pid separate from child status, shared ownership when public wait meets pipeline completion |
| Collections, reads, and arguments | Current DD#75/#99/#100/#123/#131; collection and read helpers | Sparse cells, ordinary accumulation versus scratch/assignment, snapshot keys, strict source identities and safe C++ references |
| Strings and arithmetic | DD#12, DD#25, DD#77, DD#87 | Counted bytes, OS string boundaries, conversions, and defined arithmetic faults |
| Pattern operations and paths | DD#39, DD#63, DD#73; regex, glob, and file-test helpers | Operation families and edge cases, not a requirement to retain the native engines |

The DDs explain the native language and its failure history. Use them as
an inventory of behavior to retain or explicitly replace, not as a blanket
compatibility mandate. A current runtime quirk is not an external-target
requirement merely because a spec records it.

## Function checkedness is settled

DG's 2026-10-29/30 ruling in
[native DD#55](../decisions/DD55-error-model.md) leaves function
bodies and argument evaluation checked, independently of how the caller
uses the answer. A source `- f` discards only f's returned int or status;
it does not catch failures inside f or nested calls. A condition likewise
consumes the call's own result without unchecking its body.

Keep ordinary C++ calls and handle or discard their returned values at the
call site. Do not add an inherited checkedness parameter or scoped runtime
mode for this. A direct in-process `-` on a void function is SB4076; a
captured int already binds its value, so `$(- int_f)` is SB4076 too.
Stages and jobs have a process status of their own and are separate cases.

The earlier whole-function suppression assumption and its context-passing
fork are withdrawn. Setup-failure suppressibility and residual assignment,
list, and compound `-` forms remain in the native backlog; this update does
not decide them.

## Collection policies for the next unit are settled

DG selected [DD#140.06](../decisions/DD140.06-missing-cell-reads.md): an ordinary
missing-cell read returns `""` for strings or `0` for integers without
inserting a key. Stored empty/zero cells remain present. Cell dispositions
retain scalar value semantics, not an unset test. This policy does not
hide failed key evaluation or other operation errors.

[DD#140.07](../decisions/DD140.07-collection-indices-length-traversal.md) settles
the remaining collection choices: reject negative array indices, define
length as the number of present cells, and use live sorted traversal.
Live iteration advances to the next greater present key, seeing later
insertions and skipping deletions, including mutation through aliases.
Explicit snapshots and already-prepared argument vectors remain copies.
These choices unblock the next collection/argument unit without settling
the unrelated later operation families below.

## Regex replacement notation is settled

DG selected [DD#140.12](../decisions/DD140.12-regex-replacement-templates.md):
standard C++ `$&`/`$1`/`$$` formatting for first/global replacements,
including computed templates. Subjects and formats remain counted byte
values, and DD#140.11's standard match context/progression applies.
Native-template translation belongs to the future IR consumer, not a
temporary runtime adapter or producer change.

## Choices still requiring discussion

Do not reopen the starting points above. Resolve consequential remaining
forks with DG before building their assumptions throughout the library.

| Choice | Alternatives and tradeoffs | Proposed way to settle it |
|---|---|---|
| Capture completion | Trailing-newline treatment and background writers holding the captured stdout affect which bytes a completed capture yields. | Specify the completion boundary and pin it with direct C++ examples; do not let regular-file EOF accidentally decide the language |

Ordinary command exit statuses remain outcomes even with exception-based
propagation. A false predicate, an integer function
return, a child exit, and a request to leave the entire program must not
collapse into one ambiguous integer.

## 1. Establish the library boundary and native fixtures

- [ ] Define a minimal set of result types for process completion,
  launch/setup errors, captured output, and program shutdown requests.
  Retain normal exit versus signal termination internally; apply any
  source-visible numeric encoding at an explicit boundary.
- [ ] Make ownership explicit for descriptors, children, reader regions,
  redirect scopes, and capture frames. Keep the public interface small;
  do not build a generic resource framework.
- [x] Accept ordinary C++ strings, typed collections, references, and
  callable bodies. Source variables remain normal variables, not entries
  in a runtime name table.
- [ ] Carry a program name and optional source location in diagnostics.
  Hand-written callers can supply them now; richer IR locations are not
  a prerequisite.
- [x] Distinguish operation outcome from its consequence. The eventual
  emitter supplies checked/caught/discarded context; the runtime must not
  infer it from surrounding C++ or conflate setup failure with a command
  verdict.
- [ ] Implement the selected exception approach with command outcomes
  still usable by conditions and explicit discard. Catch specific
  library/OS failures at their boundaries, retaining the
  original error through cleanup. Do not turn them into empty output,
  false success, or a zero value.
- [ ] Add a small native build/run harness and a helper executable that
  can emit exact bytes, inspect descriptors, exit with selected statuses,
  and coordinate signals through handshakes.
- [x] Keep the examples compilable with ordinary C++17 compiler commands.
  No Rust build, compiler pass, IR document, or external test framework
  should be required to exercise the runtime.

The initial examples should already resemble intended output, including
real functions and ordinary early returns. The interface must earn its
readability before the emitter is written.

## 2. Implement descriptor ownership, redirections, and byte I/O

- [x] Isolate Linux-specific operations in a small platform implementation.
  Keep the shared library and future generated sources free of Linux-only
  headers, syscall numbers, and feature-exposure macros.
- [x] Implement owned descriptors, duplication, close-on-exec, complete
  writes, bounded reads, and interrupted-operation handling. Do not
  blindly retry `close` after interruption across platforms.
- [x] Keep short writes, EOF, and read/write errors distinct. Preserve
  embedded NUL and arbitrary byte values.
- [x] Provide the script-used descriptor set as ordinary runtime input.
  Private backups, pipes, diagnostic copies, and capture descriptors must
  avoid those numbers, including numbers initially closed.
- [x] Apply redirections left to right. Cover input, output, append,
  read/write, and descriptor duplication, including nested redirects and
  originally closed targets.
- [x] On partial setup failure, do not run the command; restore descriptor
  state and release successful allocations. Do not claim to undo earlier
  filesystem effects such as truncation.
- [ ] Separate temporary command redirects from persistent `exec`
  redirects. Temporary scopes are implemented; persistent redirects
  remain pending. Successful persistent redirects commit and rebind the
  program's channels rather than being undone by a scope destructor.
- [x] Implement the chosen diagnostic-channel rule, using DD#120 as the
  reference alternative. Restore channels before each EXIT/ERR callback,
  including a second restoration on EXIT -> ERR.
- [x] Choose a disciplined output mechanism. If iostreams and raw
  descriptors coexist, make flushing and fork/redirection boundaries
  explicit so buffered bytes are neither duplicated nor misdirected.

RAII owns resources; it does not by itself settle fallible completion.
Use explicit completion where a failed restore or wait affects program
behavior. Destructors must not throw during unwinding or silently convert
such failures into success.

## 3. Implement process launch and child-status ownership

- [x] Launch explicit executable paths with argument vectors and inherited
  environment data, without a shell or command-string quoting layer.
- [ ] Complete argument construction before fork on prepared external routes,
  or after plumbing in a generated child, always before execution. Reject interior
  NUL at executable, argument, environment, and path boundaries rather
  than truncating.
- [x] Distinguish child-creation, fd-setup, and exec failures from a program
  that successfully starts and exits nonzero. A close-on-exec completion
  pipe plus shared setup status preserves that distinction even if a
  reporting write would fail.
- [x] Support foreground execution, background launch, and replacing
  `exec`. Define signal dispositions and inherited descriptors explicitly.
- [x] Implement wait-for-pid and wait-for-any with one child-status owner.
  Preserve the distinction between pid, child status, and wait error.
- [x] Keep a status reaped by an authored wait available to its owning
  pipeline. Do not wait twice or invent an `ECHILD` failure after a
  successful public reap.
- [x] Distinguish owned foreground work from background jobs allowed to
  outlive the program. A blanket runtime destructor must not wait for
  every background process.
- [x] Give forked C++ function stages an explicit child entry/exit
  boundary. They must not unwind through inherited parent ownership or
  run the parent's terminal handlers by accident.

Exercise launch errors using the native helper and controlled executable
fixtures, not assumptions that a particular system utility exists.

## 4. Implement Linux memfd capture

- [x] Implement general in-process capture with `memfd_create` and
  close-on-exec ownership. Redirect actual fd 1 so helper writes and
  foreground external commands see the same destination.
- [ ] Save stdout, run the C++ body in-process, restore stdout, position
  and read the backing file, and release the frame. Retain the body's
  result separately from its output.
- [ ] Handle early exit and failure at every step. Restore the enclosing
  capture/output destination before reporting or entering EXIT/ERR; preserve
  the triggering error if cleanup also fails.
- [ ] Support nested capture, redirects within capture, external commands
  within capture, and capture inside a parent-reader loop.
- [ ] Exercise output substantially larger than pipe capacity, empty
  output, embedded NUL, final newlines, and the agreed background-writer
  completion rule. Do not impose a scratch-buffer limit or silently
  truncate; report allocation/storage failures.
- [x] Report `memfd_create` failure explicitly, including lack of host
  support. Do not silently fall back to a named file or a different
  capture implementation on Linux.
- [ ] Give the backing-storage operation a small replaceable platform
  boundary for macOS. Expose a seekable owned capture store, not the
  Linux syscall throughout the library.
- [x] For an external-only capture, implement the concurrently drained
  pipe path through the process/pipeline machinery. Never wait for the
  writer before draining its pipe.

The memfd path deliberately avoids the deadlock of an in-process body
filling a pipe while nobody drains it. It also avoids changing global
writes by moving the body into a child process.

Do not add a userspace-buffer fast path initially. A captured body probing
stdout sees the memfd's regular-file behavior; a buffer-only path can make
that observation different. Adding it is a separate choice, not an
invisible optimization or a reason to implement an effect analysis here.

## 5. Implement streaming pipelines and parent readers

- [ ] Use one stage-building path for external programs, builtins, and
  C++ function bodies. Check pipe creation, launch, and child fd setup
  before consuming their results.
- [x] Support a terminal parent reader, passed explicitly to its consuming
  operations. Keep updates to ordinary C++ variables visible in the
  parent.
- [x] Retain DD#122's reader-local ownership as the reference behavior:
  the designated read consumes the pipe, while an unrelated command in
  its loop body still inherits the program's stdin. Do not rebind fd 0
  throughout the parent.
- [ ] Give every nested reader its own fd and pending children. Calls,
  captures, redirected commands, and background bodies must not
  accidentally adopt an enclosing reader.
- [x] Start producers, consume concurrently, close the reader, then reap
  and evaluate completion. Exercise scalar early completion as well as
  full-stream and loop consumers.
- [ ] Complete the reader regions left by ordinary completion, `break`,
  escaping `continue`, return, and shutdown, inner first. Preserve the
  selected transfer/result when cleanup succeeds.
- [x] On partial construction failure, close successful endpoints and
  account for already-started stages. Keep the existing close-and-wait,
  no-automatic-force-kill policy unless DG explicitly changes it.
- [ ] Separate status aggregation from execution. Suppressed stages still
  run; apply the selected suppression, negation, and pipefail rules to
  their outcomes rather than omitting stages.
- [ ] Pin SIGPIPE behavior and child signal dispositions, including early
  readers. Do not accidentally inherit a parent-wide SIGPIPE policy into
  every executed program.
- [x] Integrate external capture and memfd-backed compound capture with
  the same child ownership and completion machinery.

Public wait and reader completion must share recorded child outcomes.
Construction failure is not EOF and must not run a consumer on an invalid
descriptor or clear its destination as if an empty stream arrived.
The checked completion and partial-construction items are implemented for
external stages. The common path for builtins/forked C++ stages, escaping
reader control transfers, public wait, and suppression remain open.
Both capture paths now reuse foreground external launch and child ownership;
the integration does not add a second child-status registry.

## 6. Implement shutdown, EXIT/ERR, and signals as one lifecycle

Target [DD#140.15](../decisions/DD140.15-checked-exit-explicit-err.md), adopting
DD#140.16's current-main revision and superseding the old DD#140.05 END-only model.
Source admission belongs to the future consumer, not a temporary parser.

- [x] Provide one driver with optional borrowed EXIT/ERR functions and
  actual C++ process-global source state, not final-state snapshots.
- [x] Keep source-pair function definitions directly at program top level;
  document that all nested source scopes, including both handlers, reject them.
- [x] Retain ordinary checking in EXIT, including called bodies and setup;
  demonstrate explicit handling in ERR without an inherited unchecked mode.
- [x] Migrate the implemented cause/status machinery to orderly exit at
  every status and explicit fail including zero. The bounded alignment owner
  replaces the historical explicit-256-to-ERR rule, preserving full i64
  until the process boundary.
- [x] Admit only main -> EXIT, main -> ERR, and main -> EXIT -> ERR.
  Preserve entry status on success and never substitute an absent handler.
- [x] Attempt ERR once on fatal arithmetic/heap failure in main or EXIT;
  a second fault in ERR reports and terminates without re-entry/allocation.
- [x] Close readers before reaping, restore captures before dispatch, and
  restore invoker channels before each selected handler.
- [x] Keep source reservations allocation-free and active independently
  of invoker snapshots, including heap failure during bootstrap.
- [x] Pin completed global writes, unpublished interrupted assignments,
  isolated ERR captures, and allocation-free terminal entry.
- [x] Keep cleanup ownership separate in forked children. Discard
  inherited reader ownership rather than adopting the parent's children.
- [x] Record signals using signal-safe state only. Perform C++ cleanup,
  diagnostics, and terminal callbacks in ordinary execution context.
- [x] Keep most-recent signal information distinct from a pending request
  to exit, so FLAG delivery cannot become an EXIT request accidentally.
- [x] Expose explicit checkpoint deferral. Receipt remains immediate;
  failure and explicit exit/fail keep their routes. Low-level helpers
  currently rely on caller-placed polls; this delivered primitive does not
  prescribe future placement. The [signal owner](ir-signal-plan-export.md)
  supplies source/runtime behavior under DD#140.16, not native schedule replay.
- [x] Exercise interrupted reads/waits, FLAG versus EXIT, a signal during
  capture, and a signal while a pipeline is active. Define restart versus
  shutdown behavior without doing allocation or throwing in a handler.
- [x] Handle expected standard-library failures, including allocation
  failure, through the selected program-level policy. The final
  diagnostic path must not depend on allocating another large string.

Generated stages/jobs now dispose of inherited readers and private descriptor
owners before evaluating their bodies; they neither adopt parent children nor
unwind inherited parent frames. Persistent redirects and public wait are
delivered too, as are kernel-backed and compiler-managed buffer transports.
Generated children also detach their copied memory destination before body
evaluation; parent readers keep theirs. Source/runtime signal generation,
remaining capture subforms and ERR attempts retain their separate
generated-support owners.

Do not use `std::exit` or a generic process destructor as a substitute for
the lifecycle: automatic C++ objects, terminal handlers, foreground children, and
independent background jobs have different completion rules.

## 7. Build value operations in parallel

This track can start after the common result conventions, independently
of most process work. Keep ordinary C++ representations visible.

### Sparse collections - implemented

- [x] Use `std::map<std::int64_t, T>` and
  `std::map<std::string, T>` for string/int indexed arrays and maps.
- [x] Implement DD#140.06's typed-zero reads and DD#140.07's rejection of negative
  array indices and population length.
  Use non-inserting lookup for reads; distinguish absence, empty string,
  and integer zero where the selected rules require it.
- [x] Cover assignment, deletion, clearing, key/value traversal, joins,
  splats, sparse indices, and array-to-map conversion.
- [x] Preserve identity through reference parameters and forwarded slots.
  Keep whole-container copying distinct from passing a reference.
  Generic C++ aliases remain safe; source pairs conform to the reference
  producer's distinct-identity/no-overlapping-global DD#100 contract.
- [x] Implement DD#140.07's live sorted traversal, including mutation and
  deletion through an alias without invalidated-iterator use. Keep explicit
  snapshots independent, and apply sorted-key order consistently, not
  just to `keys`.
- [ ] Use independent sorted entry snapshots for source key loops under
  DD16. Existing safe live ranges remain library APIs, not source lowering.
  The bounded alignment owner supplies this integration.

### Strings, arguments, and reads

- [x] Use ordinary counted-string concatenation and shared byte length,
  signed/clamped slicing, ASCII case conversion, and nonempty `p?`/`g?`.
- [x] Share those operations between scalar strings and string cells,
  including owned results, binary bytes, and non-inserting missing reads.
- [ ] Complete remaining formatting and applicable text families, keeping
  scalar/string-cell behavior shared rather than divergent.
- [x] Preserve binary bytes internally, and distinguish an empty argument
  from zero arguments. Implement defaults, required-value failures, and
  elision without evaluating unused fallback expressions eagerly.
- [x] Prepare owned command-argument vectors before launch, including
  scalar arguments, sorted splats, lazy defaults/requirements, and explicit
  elision. Allocation failure does not publish a partial splat.
- [x] Provide argv snapshots and environment lookup, including unset
  versus set-to-empty, without mirroring variables into the environment.
- [x] Implement scalar line reading, NUL-separated bulk reading, and
  string splitting. Cover empty records, consecutive/trailing separators,
  final unterminated records, and read error versus EOF.
- [x] Pin owned NUL-read result construction and whole-value replacement,
  including empty results, without reviving mapfile/IFS/flag variants.
- [ ] Publish source fillers through DD131's ordinary accumulation or fresh
  immutable scratch path, not unconditional replacement/clear on EOF.
  Alignment and process/reader owners cover common publication and streams.

### Arithmetic - checked operations and strict text conversion implemented

- [x] Keep integers as `std::int64_t` with DD#140.08's checked functions and
  native DD#25 overflow/shift rules, without signed C++ undefined behavior.
- [x] Cover add/subtract/multiply, negation, division/remainder edge cases,
  shifts, and exponentiation.
- [x] Keep arithmetic faults distinct from normal boolean outcomes and
  command verdicts under the selected failure policy.
- [x] Implement accountable integer-text input/conversion under DD#77.
  Validation/default/required conversion shares one strict parser for
  scalars and string cells; valid zero and out-of-range disposition remain
  distinct from arithmetic faults. Integer rendering stays `std::to_string`.

### ECMAScript regex

- [x] Construct ordinary `std::regex` explicitly with ECMAScript grammar,
  retaining its normal standard-library locale/flags.
- [x] Implement search, owned whole-match extraction, dense capture arrays,
  and standard repeated group/whole-match extraction.
- [x] Pin no-match results, nonparticipating/empty groups, zero-length
  progression, original anchor context, and counted binary subjects.
  Use length-aware iterator ranges rather than C-string APIs.
- [x] Publish output arrays atomically and reject literal-NUL patterns
  explicitly rather than allow silently incorrect compilation.
- [x] Implement first/global replacement with DD#140.12's standard C++
  templates, owned normal-miss results, counted formats, and DD#140.11's
  original context/zero-length progression.
- [x] Convert `std::regex_error` into an explicit operation failure,
  distinct from a successful no-match result. Do not assume a literal
  supplied by a C++ caller can never fail to compile.
- [x] Exercise matching/extraction and replacement with libstdc++ and
  real Apple libc++. There is no linear-time/backtracking-cost guarantee
  or hidden timeout.
- [x] Complete the regex owner's shared frontend proof, selected-engine
  syntax, text-plus-boolean result, current publication and computed-template
  translation. [Journal 724.057](../journal/724.057-target-regex-alignment.md) records
  generated acceptance, not merely the old helpers' green fixtures.

### Paths and other OS values

- [ ] Implement globbing, file predicates, path operations, `cd`/cwd,
  process IDs, time, and random values using standard facilities or the
  small platform boundary.
- [ ] Apply implemented current-main DD131/132 selector semantics, including
  directory operands, dotfiles, sorting, bounded glob grammar, failures,
  accumulation/scratch and lexical paths. Do not reopen these as unspecified
  language choices. Choose a matching implementation, discussing a
  consequential mechanism fork if one remains; regex grammar is not glob.
- [ ] Pin root/trailing-slash and basename/dirname behavior rather than
  assuming a standard-library operation has identical semantics.
- [ ] Distinguish an ordinary negative file predicate from an OS error
  according to the agreed operation policy, without blanket catches.

## 8. Bring up macOS soon after the first Linux slice

Do not wait for every Linux feature or optimization to be finished.

- [x] Once descriptor ownership, one external command, and one memfd
  capture work on Linux, choose and implement the macOS capture-storage
  alternative behind the existing boundary.
- [x] Compile the same shared C++17 code and source-shaped examples on
  macOS, with a real macOS compiler and standard library.
- [x] Exercise all currently implemented launch, capture, fd restoration,
  reader/pipeline, and resource cases on the real Mac.
- [ ] Carry later lifecycle and value-operation cases over as they are
  implemented; this initial port does not complete those features.
- [x] Address differences in descriptor operations, interrupted close,
  signal APIs/numbers, and filesystem behavior locally. Do not scatter
  platform conditionals throughout the shared runtime.
- [x] Keep ordinary fixtures independent of `/proc`, Linux-only `/dev` behavior,
  Linux utility paths, and Linux signal-number assumptions.
- [x] Leave Windows outside this task. Source portability does not imply
  that Unix commands or numeric signals become portable automatically.

## Ordering, evidence, and completion

The historical runtime-only critical path was:

**Common interfaces -> descriptor ownership -> process launch ->
one-command capture -> streaming pipelines -> integrated shutdown.**

General memfd capture can start after descriptor ownership; value
operations start after the common interfaces. Integrate both capture paths
with pipeline ownership rather than developing independent child trackers.
Begin macOS bring-up after the first Linux launch/capture slice.
That bring-up is implemented. The current critical path and completion
dependencies are in the coordinator; finish the representative generated
slice before pursuing all remaining runtime breadth.

- [ ] Exercise real native operations through small programs, with
  independently stated expected bytes, statuses, state changes, and fd
  ownership. Do not make agreement with Bash or native sash the only
  assertion for a deliberately different behavior.
- [ ] Use handshakes rather than sleeps for concurrency-sensitive cases.
  Keep outer timeouts on executable fixtures; a harness timeout is not
  permission for the runtime to force-kill user processes.
- [ ] Cover large output, nested readers/captures, closed standard
  descriptors, descriptor-number collisions, partial construction,
  early completion, public wait before reader finish, and EXIT/ERR failures.
- [ ] Exercise failure of open/dup/pipe/launch/memfd/read/write/wait using
  controlled resource limits or focused platform-call fault injection.
  Confirm the intended failing operation, not just a matching message.
- [ ] Compile the source-shaped examples with GCC and Clang on Linux;
  run the macOS implementation as it follows. Use sanitizer builds for
  ownership, lifetime, and arithmetic mistakes.
- [ ] Supply harmless counterparts of the real-script roles: an external
  wrapper, a loop mutating state, a pipeline filling a collection, option
  traversal, and terminal cleanup.
- [ ] Never execute the supplied disk-preparation script or incorporate
  its destructive operations into fixtures.

Completion is the standalone library with all advertised runtime families
and ownership/failure paths, reconciled with current-main contracts. The
coupled migration owners also prove their generated call sites. Direct C++
fixtures remain independently runnable without producer output.

The later consumer still has substantial work: binding/type mapping,
expression evaluation order, source-shaped control flow, call-site result
handling, reader-region exits, and protected signal-checkpoint placement.
The inspected native baseline is Janet schema 4; the new producer supplies
versioned JSON. Optional EXIT/ERR preserve absence versus an empty handler;
there is no END field. Source definitions are top-level
only. ERR admission must cover operands/callees and conservative inherited
taint, without inventing runtime taint guards. Generated handlers need
actual global backing with source initializers inside the driver body.
Automatic capture-path selection and source comment preservation also belong there,
not in this runtime task. Native replacement-template translation must
handle evaluated strings and literal dollars/backslashes, not merely
C++ literal escaping; it remains deferred to that consumer.

Once the IR reader/emitter exists, the
[checkpoint-emission regression task](ir-signal-checkpoint-emission.md)
will assert that signal-free IR adds no checkpoints and relevant
signal-bearing IR retains them with protected return/reader/resolution
placement and failure precedence. This is a future consumer test, not a
prerequisite for completing the runtime.
