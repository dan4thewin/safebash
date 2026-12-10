title: Redirected results and completion failures
date: 2026-12-06

# Redirected results and completion failures

This increment follows `6087d80e` in DG's authorized
[current-main roadmap](../tasks/cpp-current-main-roadmap.md).
The AI implemented generic redirected discard and compatible void/status/int
forwarding, plus correct condition/status handling of attached setup and
restoration failures. Existing JSON9 facts and runtime APIs suffice; no
producer, native implementation or runtime-library change.

## Preserve the result outside the redirect callback

Generic external, named, echo/write/no-op calls no longer refuse legal discard
or forwarding merely because they carry redirects. Existing reader and exec
paths retain their specialized behavior. Named calls prepare canonical scalar
and collection arguments before attached targets. Each target evaluates and
applies before the next, without reaching later targets after failed setup.

The emitter keeps the required result outside its nested descriptor callbacks:
Boolean truth for conditions, full `SourceStatus` for status forwarding, and
`std::int64_t` for integer forwarding. Void forwarding creates no result.
EOF can be false with status zero; an integer 257 is not a process exit byte.
Failed integer setup throws before any provisional storage can become a
returned value. Pending returns still cross parent-reader cleanup only after
producer checking.

The generated `source_redirect` adapter now returns a completion Boolean.
For conditions and compatible status forwarding, an error returned by
`try_redirected` sets status 1 and returns false. Other uses remain checked,
including source discard and void/int forwarding. This preserves the current
bounded contract instead of adopting the broader pending file-recovery work.

Importantly, `try_redirected` can return a restoration error after the body
has supplied its result. The emitter must replace that saved result with
false/`SourceStatus{1}` on failed completion. It does not undo completed
global or file effects. Callback execution stays outside both setup and
restoration catches, and target evaluation keeps its independent boundary.
An operand, body or terminal failure cannot become a handled redirect.

## Captured predicates and native discrepancies

[DD88](../../notes/decisions/DD88-capture-condition.md) already makes eligible
named-predicate captures behave like ordinary condition calls. Their attached
redirect failure therefore completes false/status 1; failed setup publishes
empty output rather than retaining the old scalar. This corrects the prior
consumer and its setup assertion. It is an application of the existing rule,
not a new DG ruling. Capture construction/completion I/O remains a distinct
publication barrier, as do operand/body failures and terminal transfers.

The permanent `predicate-capture-publication:setup` now requires
`setup:false:1::0\ndone\n`, exit 0 and empty stderr. Native and the frozen
old C++ consumer instead enter ERR, print `ERR:1:0:old\n`, diagnose the path
and exit 31. Native's result is asserted independently and recorded with the
[file-failure owner](../../notes/tasks/recoverable-file-failures.md).
No fresh C execution of that captured-predicate failure is claimed.

The smaller setup probe separately measures both native and C. Direct external
and named-predicate conditions handle missing-path setup; named-predicate
forwarding does too. Ordinary external forwarding instead enters ERR and exits
31. That extends the existing
[external/exec return owner](../../notes/tasks/bug-return-exec-redirect-setup-aborts.md),
consistent with DG's earlier instruction to retain correct C++ forwarding and
backlog the native repair. It does not freshly measure the older exec example
in C. Discarded setup remains checked in both measured native backends.

Direct `int value=$(number hello >number.out)` still receives producer SB4075
at 2:11 in native, C emission and IR export. Its
[capture-kind owner](../../notes/tasks/bug-int-capture-redirect-switches-kind.md)
stays open. Redirected integer forwarding inside a named function, followed by
an ordinary capture of that wrapper, is independently supported here.

## Permanent assertions and independent controls

Four new fixtures add thirteen generated executions:

| Fixture | Claims |
|---|---|
| `redirected-results` | Full -257 status, integer 257, void and external/output forwarding, legal discard, typed slots, EOF truth, captured forwarded EOF, reader cleanup and once-only effects |
| `redirected-setup` | Ordinary conditions/negation and forwarding handle setup; discard and void/int setup check; earlier file effects remain, later targets/body do not run |
| `redirected-barriers` | Argument arithmetic and checked callee-body failures remain outside attached-redirect handling |
| `redirected-restoration` | Condition/forwarded success and completed effects, with independently injected restoration failure |

The five-fixture focused cohort, including the changed predicate fixture,
passes eighteen native and eighteen generated executions. The frozen before
consumer refuses all four new exact IR inputs at its generic redirected
discard/forwarding guard, producing no C++. The old predicate product compiles
and executes, then fails the permanent setup oracle.

Six independently built mutations fail permanent assertions:

| Mutation | Observed failure |
|---|---|
| Drop the callback result | Forwarded status/integer/reader answers become defaults |
| Keep only numeric status | EOF false with zero becomes true |
| Narrow the integer to a process byte | 257 becomes 1 |
| Keep every setup checked | Both forwarding routes, ordinary conditions and captured-predicate setup enter ERR |
| Catch callback failures as setup | The checked body route resumes instead of entering ERR; the separate operand control still passes |
| Do not replace a completed result on restoration failure | Output is `inside\nhandled:true:1:9\n`, not false/status 1 |

The first status-only draft selected `.status` on raw integer expressions
and did not compile as C++. It is retained and withdrawn, not counted as a
behavioral control. The corrected mutation first constructs `SourceStatus`,
so both raw external statuses and named full results are valid inputs.
The restoration control is fail-fast: it proves the condition assertion fails,
not that the subsequent forwarding assertion ran.

The new Linux `redirect-faults` action calibrates the child-free fixture's
actual `dup2` restoration: fd 2 must already name that run's `redirected.err`.
Both condition and forwarding routes then inject one EIO at the verified
operation. Each must print `inside\nhandled:false:1:9\n`, exit 0, retain the
completed global write and leave stderr/the redirect file empty. No native
restoration-fault result is claimed. The action is chained into
`generated-fault-test` after the existing capture/slurp probes.

## Four-platform acceptance and native preservation

The complete cohort has **115 sources, 162 generated executions, 161 native
comparisons, 206 consumer boundary groups, 100 runtime groups**, and four
regex-helper I/O controls. Fresh Linux GCC, Clang and independently generated
GNU ASan campaigns pass. GCC also passes the unsanitized runtime and generated
fault targets. Consumer formatting/strict Clippy and C++ formatting pass.
GNU ASan uses `g++ -B/usr/bin` with
`-fsanitize=address -fno-omit-frame-pointer`; ptrace faults remain separate.

An earlier Clang replay found `early.err`/`early.out` left by an older cohort
in a reused build directory. The saved timestamps and generated statement
order distinguish those files from the current arithmetic-failure run.
No product or harness repair was needed. New, verified-unused build/corpus
paths pass; the failed attempt remains evidence. Contributor guidance now
records that generated case work directories are not automatically emptied.

Actual Apple runtime/helper preparation, target-engine admission, boundary
checks and unchanged generated replay pass at
`rime:/private/tmp/sash-cpp-redirected-results-amta2b4c`.
The target is Darwin arm64, macOS 26.5.2 build 25F84, Apple Clang 21.0.0
(`clang-2100.0.123.102`). Provenance contains 202 C++ non-Markdown source
files, 2,451 corpus files and 1,186 products. Local and remote corpus bytes
match exactly; the wrapper and actual target helper are recorded separately.

The ordinary gate passes
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13786 SKIPS=22`:
rows **8,445,992-8,459,777**, 7,022 native and 6,764 C,
13,764 passing and the same 22 skips; units 295/27/20.
The sweep takes 381 seconds. An independent row-bounded comparison against
8,432,206-8,445,991 retains every one of the 13,786 ID/status pairs, with
no additions, removals or flips. All 146 frozen positive source/product
identities remain unchanged after acceptance.

## Remaining scope and evidence

The capability manifest, inventory, process/runtime owners, roadmap and both
statuses now describe this bounded delivery. The process owner remains open
for remaining capture/result subforms. Anonymous status results, other
redirected builtin/compound forms, direct slurp conditions, selectors, signals
and ERR attempts retain their explicit boundaries and owners.
Protected native main and the original/reference checkouts are not adopted
or changed by this integration increment.

Session evidence is under `files/cpp-redirected-results-after-6087d80e/`:
frozen before sources/products, original probes and corrected fixture drafts,
focused execution and injection, six accepted compiled controls and the
withdrawn draft, fresh Linux campaigns, actual Apple transfer/admission/replay,
the native gate and publication/preservation records.
