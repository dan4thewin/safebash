title: Restoring the readable C++ oracle
date: 2026-12-11

# Restoring the readable C++ oracle

DG inspected an actual `sash-to-cpp` conversion and redirected the work:
generated C++ has two purposes, portable execution including macOS and a
human-comprehensible oracle replacing the earlier Janet direction.
The hand-written examples are the north star. The AI had emphasized
execution and feature coverage without holding actual output to that standard.

The inspected 22-line source became 358 C++ lines/14,429 bytes, including a
190-line generic support preamble and 70 numbered temporaries. A normal
underscore-containing function name was identity-prefixed and escaped;
one path concatenation became twelve lines. Ordinary loop headers elsewhere
also became infinite-loop scaffolding. Removing the preamble alone cannot
repair that expression/control-flow expansion.

The [rehabilitation coordinator](../tasks/cpp-readable-oracle-output.md)
records five implementation/acceptance owners. Further capability expansion
is paused. DD16 already requires source-shaped output; this corrects delivery
against that requirement rather than changing the language or JSON seam.
The consumer still relies on producer-vouched valid IR.

The AI began with shared support packaging. Reusable source adapters move
behind a matching runtime header, without changing their status, ownership
or failure contracts or the distinct public host-runtime API. Readable names,
expression-first rendering, natural control flow and integrated readability
acceptance remain subsequent unfinished work.

DG's operational program is inspection-only: it is not run, edited or copied
into the tracked test corpus. All changes remain in the owning C++ integration
worktree. Main, the independent trace track and postponed `notes-exp/`
consolidation remain outside this increment.

## Shared source support

The first implementation moves those definitions to
[`sash/source.hpp`](../../sash-cpp/include/sash/source.hpp). The emitter
prints the generated-file comment and include, followed by the same program.
An include guard and a short ownership comment are the only changes to the
support implementation. All adapter definitions compare byte-for-byte with
the frozen original; anonymous-namespace storage remains per generated
translation unit. This is a reversible packaging choice by the AI, not a new
public runtime ABI or a language decision.

In particular, source status remains separate from Boolean truth, source
Array iteration remains ordinal over the current population rather than the
public runtime's next-greater-key iteration, and capture/redirect/reader
failure projections are unchanged. Similar public helpers were not substituted.
The existing recursive runtime-source inventory already hashes every header
under `include/`, so the new file participates in generation/replay provenance
without another manifest field or build flag. Target compilation still uses
the matching include tree and runtime archive, without needing Rust there.

The new consumer boundary group checks actual default output for the shared
include and absence of embedded generic definitions. It fails on the frozen
original emitter with the specific missing-support-include assertion and
passes on the rebuilt emitter. All 151 previously accepted JSON inputs retain
their exact program bodies after replacing only the preamble; their checks
remain silent. No frozen corpus or manifest was rewritten.

An inspection-only retranslation of DG's example is now 170 lines/8,444 bytes
instead of 358/14,429. Its program body is byte-identical. The original source
and output remain untouched, and neither program was executed. This reduction
does not repair the 70 temporaries, escaped names or expanded control flow.

## Acceptance

Fresh GCC 9.4/C++17 acceptance passes all 151 source fixtures: 229 generated
executions, 228 native comparisons, 289 consumer boundary groups, 106 runtime
groups and four regex-helper I/O cases. The new boundary assertion is the
only added group. All 453 new corpus payload hashes and 151 executable
hashes agree with their completed manifest and replay record.

The manifest includes the new header's actual digest through the unchanged
recursive inventory. Removing just that entry from a private manifest copy
fails replay with `runtime source changed`, before any build or execution.
Neither accepted corpus is modified by this control. The operation/fact/owner
inventory and its three omission controls also pass.

The serialized ordinary gate passes `NEW=0 FLIPS=0 RETIRED=0 TOTAL=13853
SKIPS=22` at rows 8694306-8708158: 13,831 passing and 22 existing C skips.
All 13,853 preceding identities/statuses are preserved. Compiler/convert/expand
units pass 309/27/20; consumer formatting, strict Clippy and release build pass.
No new macOS, Clang, sanitizer, coverage or ARM campaign is claimed.

Only the shared-support owner closes. The remaining name, expression,
control-flow and integrated-acceptance owners keep the coordinator open.
Evidence is retained in the session's `cpp-readable-support-20261211/`
directory, including frozen-before output, body preservation, inspection
measurements, fresh acceptance and the provenance refusal.
