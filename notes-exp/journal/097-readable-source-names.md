title: Recognizable source names in generated C++
date: 2026-12-11

# Recognizable source names in generated C++

DG requested the next [readability rehabilitation](../tasks/cpp-readable-oracle-output.md)
task after shared support was published. The AI selected the independent
[source-name owner](../tasks/cpp-source-name-emission.md), leaving expression
materialization, function-signature cleanup and structured loop headers for
their existing owners.

The emitter now maps canonical source identities to C++ spellings by checked
lexical ownership. Ordinary names and underscores survive; separate functions
and sibling captures reuse ordinary locals. Existing parent-scope facts, not
reconstructed name lookup, determine which spellings are already visible.
Original legal spellings are allocated before keyword escapes and collision
suffixes, so an escaped name cannot unnecessarily displace an authored one.
Canonical references, actual types and meaningful-zero private entry remain
unchanged.

Dynamic temporaries, loop elements and reader callbacks reserve against all
allocated source names, including capture and predicate bindings. Fixed
emitter/support identifiers have one explicit reservation inventory. New
scaffolding must participate in that allocator rather than assuming a source
prefix is unavailable.

Two C++ lookup boundaries need more than removing the old prefixes. The
generated-program namespace isolates globals from C/library declarations,
including names such as `remove`; qualified source calls exclude argument-
dependent lookup, including `begin` with a standard-vector argument. The real
global `main` delegates to the generated driver, leaving a source function
named `main` usable too. These are reversible emitter implementation choices
by the AI, not new source behavior or a runtime ABI decision.

Header macros cross namespace boundaries. After including the unchanged
support header, generated files undefine their allocated source identifiers.
This keeps `EOF`, `errno` and `NULL` readable without teaching the independent
consumer a Linux-specific macro list. Generator-owned `INT64_C` remains
reserved, including when a source binding uses that spelling. Required
keyword and implementation-reserved spelling escapes still apply.

Two inert fixtures pin expected output for keyword/suffix conflicts, separate
function and variable namespaces, library names and macros, fixed parameters,
EXIT inputs, nested/sibling captures, predicate locals, collection traversal
and a reader whose source target resembles its callback parameter.
Both execute against independent byte expectations in native, frozen-before
C++ and repaired C++. The new actual-output assertion rejects the frozen
consumer specifically because it does not preserve the ordinary global name.
It also requires preserved underscores and reusable locals rather than a
particular incidental temporary number.

An inspection-only translation of DG's private example now retains
`expire_logs`, `host`, `user`, `log` and `day`. It is 183 lines/9,310 bytes:
namespace and macro hygiene add lines to the shared-support result, while
ordinary names become readable. This is not a line-count optimization or
completion of the remaining expression/control-flow work. The original source
and translation are unchanged, and the operational program was not executed
or added to the tracked corpus.

## Acceptance

The initial fresh campaigns stopped during native fixture generation, before
generated C++ execution or the native gate. `filesystem-tests` omitted its
`time` line: both files had the requested 2020 modification times but a
current access time. Its creating `touch -t` commands had not established the
intended `-N` precondition. The harness now owns open creation handles through
each execution, assigns exact nanosecond times with `os.utime`, and checks
`stat` before and after each generated/native program. The source no longer
resets those fixtures. The focused positive retains the exact output, status,
stderr and timestamps; omitted timestamp setup refuses before execution, and
a timestamp changed during execution refuses afterward. All existing expected
bytes and file predicates remain; there is no runtime or comparison-policy
change. The failed cohorts are retained.

The focused before/after naming controls pass. Fresh Linux GCC 9.4.0/C++17
acceptance covers 153 fixtures, 231 generated executions, 230 native
comparisons, 292 consumer-boundary groups, 106 runtime groups and four regex
helper I/O cases. Consumer formatting, strict Clippy and the locked release
build pass. The accepted manifest, all 459 source/JSON/C++ payloads, nine
runtime-source identities and 153 generated executables match their recorded
hashes. This is fresh Linux evidence, not a renewed macOS/platform campaign.

The ordinary native gate passes with `NEW=0 FLIPS=0 RETIRED=0 TOTAL=13853
SKIPS=22`: rows 8708159-8722011 contain 13,831 passes and 22 existing C skips.
All 13,853 preceding identities and statuses are preserved; there are no
failures, additions, flips or retirements. Rust units are 309/27/20.

The source-name owner is complete; expression-first, structured-control and
integrated readability acceptance remain open. Evidence is retained in the
session's `cpp-readable-names-20261211/` directory, including the failed
campaigns, focused controls, accepted corpus and native gate log.
The producer, JSON9, runtime implementation, other worktrees and deferred
`notes-exp/` consolidation are outside this increment.
