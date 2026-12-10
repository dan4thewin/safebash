title: Ordinary checked file slurps
date: 2026-12-06

# Ordinary checked file slurps

This increment follows `3f19d563` in DG's authorized
[current-main roadmap](../tasks/cpp-current-main-roadmap.md).
The AI implemented ordinary checked `$(<file)` through the existing JSON9
word/type facts, with an in-process C++ runtime read and a coupled native
filename-NUL repair. No new language surface, producer fact or schema version.

## Complete reads, then source completion

The public `sash::read_file(std::string_view)` owns a terminated copy of the
counted pathname, rejects embedded NUL, opens it read-only and relocates the
private descriptor away from reserved source numbers. A common counted drain
reads until EOF; open/read retry EINTR. Explicit successful close precedes
return, and ordinary close is never retried. Empty input is success.
Raw data retains NUL, high bytes, CR and every final LF.

The same drain replaces the separate stdout-storage and pipeline-capture
loops without merging their error/publication contracts. The shared helper
appends into an owned string; it does not turn a consumer read exception into
a returned partial pipeline result.

The emitter uses its existing `word`, owning temporary, `text`,
`source_read` and `source_capture` paths. Filename evaluation occurs once
in source order, before I/O. Native admits integer filenames, so C++ renders
them rather than introducing a String-only restriction. The source adapter
strips trailing LF only after the read/close completes. File-I/O `SetupError`
projects to status 1; operand, body, allocation and terminal failures keep
their independent causes. The read itself creates no command status.

[DD22](../../notes/decisions/DD22-no-word-splitting.md),
[DD99](../../notes/decisions/DD99-read-family.md) and
[DD88](../../notes/decisions/DD88-capture-condition.md) retain byte handling,
taint and the distinction between ordinary checked slurps and direct
capture conditions. The latter's recoverable/partial-output policy stays
with the native [file-failure owner](../../notes/tasks/recoverable-file-failures.md).
An outer condition or discard cannot catch a failure inside an operand/body.
No `cat` subprocess, new assignment status or fabricated empty success.

## Coupled native filename repair

The native `sash_slurp_file` passed counted filename bytes into an OS
C-string path without rejecting interior NUL. Both a literal path and a
path acquired by `readline` then attested opened the prefix instead.
The runtime now uses the existing `sash_has_nul` guard, records EINVAL and
enters its existing path-error/status-1 route before opening anything.

`sl.15` and `sl.16` in `spec/misc.sh` require status 1, the invalid-argument
path diagnostic, no compiler error, and ERR observing the old receiving
scalar. Both fail in native and C against the frozen before pair and under
an independently compiled exact guard reversion. All other checks in the
154-case file retain their statuses: native 152 pass/2 fail under the
reversion; C 133 pass/2 fail/19 existing skips. Restored positive source and
runtime/compiler identities match before the full gate.

Initial `\0` drafts were invalid syntax and are not evidence; the accepted
fixtures use the language's actual `\@` NUL escape. Direct tainted-collection
slurp drafts were also invalid (SB5021) and were removed rather than bypassed.
An initially suspected native ordering discrepancy was disproved: both
backends produce `order:first:first:second:1` for the final context fixture.

## Permanent evidence and independent controls

Two new runtime groups exercise empty and multichunk files, counted/borrowed
filenames, exact NUL/high-byte/CR/LF data, missing/directory/NUL refusals,
allocation failure after a prefix, unchanged targets, repeated descriptor
cleanup and a closed source fd 3 under `RLIMIT_NOFILE=4`.

Three generated fixtures add nine execution routes:

| Fixture | Claims |
|---|---|
| `slurp-values` | Empty/LF-only data, NUL/CR, integer filename, large binary data and preserved full status 257 |
| `slurp-contexts` | Filename through a collection slot, nested capture ownership and once-only ordered filename effects |
| `slurp-publication` | Completion; missing/directory/NUL errors; outer condition/discard; filename-operand arithmetic failure |

Ordinary failed reads require `ERR:1:1:old\n`; operand failure requires
`ERR:2:1:old\n`, each exiting 31 through the authored ERR block. Successful
completion publishes the expected counted bytes. All three exact final
IR fixtures are refused by the frozen old consumer with `file-read capture`,
status 1 and no generated stdout.

Eight mechanisms compile independently and fail permanent assertions:

| Mutation | Observed failure |
|---|---|
| Stop the drain after one positive read | Whole-file multichunk byte equality |
| Truncate each data chunk at NUL | Counted whole-file byte equality |
| Remove filename-NUL rejection | Failed-read target/status preservation |
| Skip private-fd relocation | Closed reserved source fd is incorrectly borrowed |
| Defer successful close to the destructor | Injected close EIO terminates with 2 instead of the expected ERR result 31 |
| Omit source LF completion | The LF-only empty-value attest fails, exiting 1 instead of 0 |
| Omit source I/O status projection | ERR observes 2 instead of 1 |
| Evaluate the filename twice | The context fixture exposes repeated helper effects |

The LF control failed earlier than predicted: the permanent empty-value
attest, not the final stdout comparison, detects it. Its build succeeded;
the original private driver's unchanged-status assumption was corrected.
A first focused test wrapper also failed compilation because renaming `main`
loses C++'s implicit return. The accepted wrapper instead adds only two
selectors at the actual permanent `main`, leaving the assertion bodies intact.
Neither private harness mistake is counted as a behavioral control.

A proposed ninth control drained pipeline output into a local string and
published it only after success. It stayed green. The injected second
positive read really returned EIO, but `try_capture_pipeline` throws that
consumer error before returning any `PipelineCapture`. My new prefix
assertion followed the throwing call and was never executed. The existing
README and DD03 already described the correct exception boundary.

I removed that unreachable assertion, its special CLI mode and misleading
fault-script success claim. Existing first/second-read EIO/EINTR checks
already pin exceptions, unchanged targets and close-before-reap cleanup.
The separate wait-error assertion still pins returned output and outcomes.
No runtime behavior was changed to make the green mutation fail. The
original nine-control prediction, five initial failures, unexpected green
trace and final eight accepted failures remain separately recorded.

Seven generated slurp injections calibrate open EIO/EINTR, first read
EIO/EINTR, EOF-confirmation read EIO/EINTR, and final close EIO. The second
read follows a verified 12-byte data read; it is not a second positive
multichunk read. Traces require the intended `content` descriptor/operation
and exactly one injected event. EIO preserves the target and produces the
exact ERR output; EINTR retains exact success. The baseline has one initial
exec and no extra fork/pipe. Strace's skipped close under injected EIO proves
the completion/error path, not kernel release after a real close error.

## Platform and native acceptance

The complete cohort has **111 source fixtures, 149 generated C++ executions,
148 native comparisons, 202 consumer boundary groups, 100 runtime groups**
and four actual-helper I/O controls.

Full GCC, Clang and independently generated GNU ASan campaigns pass in
separate build/corpus directories. GCC additionally runs the unsanitized
runtime and generated fault targets. Consumer formatting/strict Clippy and
C++ formatting pass. GNU ASan uses `g++ -B/usr/bin` with
`-fsanitize=address -fno-omit-frame-pointer`; ptrace faults are separate.

Actual Apple runtime/helper preparation, target-engine admission, consumer
boundaries and unchanged generated C++ execution pass at
`rime:/private/tmp/sash-cpp-slurps-Upr9sOyh`.
The target is macOS 26.5.2, build 25F84, Darwin arm64, Apple Clang 21.0.0
(`clang-2100.0.123.102`). Provenance contains 200 source files, 2,321 corpus
files and 1,104 products, with byte-identical local/remote corpus content.

Removing the invalid test changed only `tests/runtime.cpp` and restored
`tests/capture_faults.sh` to HEAD. The final runtime test source was then
recompiled against the unchanged accepted archives on GCC, Clang, GNU ASan
and actual Apple: the same 100 groups pass everywhere. The corrected Linux
capture-fault script and C++ formatting pass too. Separate refresh outputs
preserve the original accepted source/product cohorts. Producer, consumer,
runtime, generated fixtures/oracle/corpora and native gate inputs did not
change, so those complete campaigns were not needlessly repeated.

The ordinary native/C gate passes
`NEW=4 FLIPS=0 RETIRED=0 TOTAL=13786 SKIPS=22`:
rows **8,432,206-8,445,991**, 7,022 native and 6,764 C,
13,764 passing and the same 22 skips; units 295/27/20.
The sweep takes 387 seconds. Independent comparison against rows
8,418,424-8,432,205 preserves every preceding 13,782 ID/status pair,
with exactly native/C `sl.15` and `sl.16` added and no missing identity.

## Remaining scope and evidence

The capability manifest, operation inventory, process owner, runtime
coordinator and both statuses now describe ordinary slurps as delivered.
The process owner remains open for other admitted subforms. Direct slurp
conditions, anonymous status results, selectors, signals, ERR attempts and
other language families retain their existing boundaries and owners.
This is integration-branch work, not adoption onto protected native main.

Session evidence is under `files/cpp-file-slurps-after-3f19d563/`:
the before source/products, native reversion/restoration, frozen positive,
four-platform acceptance, exact gate comparison, private mutations,
test-correction patch and final four-platform test refresh are retained.
