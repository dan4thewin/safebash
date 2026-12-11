title: Scalar converting attests
date: 2026-12-11

# Scalar converting attests

DG authorized continued core-language and collections/filesystem work after
the ordinary merge of adopted main, `660e8390`, into
`cpp-current-main-integration`. The AI implemented this bounded increment in
the integration checkout. The consumer still receives legal, checked IR;
neither a native-free producer nor duplicate language-validity analysis is
required.

## Translation

Standalone and caught `attest SOURCE (( TARGET = EXPR ))` now translate.
[DD93 Part D](../../notes/decisions/DD93-attest-ergonomics.md) supplies the
contract; no new language choice, wire field or C++ runtime API was needed.

The emitter joins the canonical subject/target bindings, checked scalar
types, subject role and arithmetic-read types. String sources use the
existing signed-integer parser; Int sources already supply a valid integer.
Optional presence, not the parsed integer's truth value, decides success.
Only the attested source gets a parsed-integer view, and only while rendering
the call-free RHS. Source bytes and type remain unchanged. Afterward,
ordinary arithmetic reads return to actual storage.

An ordinary attempt publishes only a completed RHS and retains an existing
target until then. A caught attempt zeroes its target first, so its RHS reads
zero and a failed parse leaves zero. Arithmetic faults remain fatal, not
false conversion results. Scratch targets reuse the existing fresh-instance
construction rule. Only the checked root assignment is admitted in this
expression position; ordinary arithmetic writes remain resultless statements.

Three generated fixtures add eight executions. They cover signed extrema and
zero, invalid/overflow input, source and const preservation, prior-target
reads, repeated scratch construction, named/capture contexts, logical and
negated consumers, failed-path replacement and ERR-visible publication.
Six wire controls refuse missing or inconsistent subject/target/read facts.

## Proof

The frozen original consumer refuses all three new documents in both
translation and `--check`. Final native, C and C++ focused execution agrees
with independent expectations.

Six independently compiled consumer mutations fail their predicted groups:

| Mechanism removed | Failing execution or boundary cases |
|---|---|
| Optional presence | `attest-convert-contexts`, `attest-convert-values` |
| Source-only substitution | failure `divide`, values |
| Scope restoration | values |
| Caught-target zeroing | failure `caught-overflow` and `divide`, values |
| Delayed publication | failure `caught-overflow`, `divide` and `overflow`, values |
| Arithmetic-read type join | missing, unknown and conflicting read-type controls |

The positive and restored cohorts have no execution or boundary failures;
unlisted failure sets are empty. Private sources and the positive consumer
are restored, with live integration sources/products preserved.

The first scope-restoration control passed: unchanged Int storage happened
to equal the stale parsed view. That failed prediction remains archived.
The permanent values fixture now increments the Int source after the attest
and expects `typed:22:42:23`; the final control detects the stale view.

## Coupled native repairs and fixture isolation

The extrema fixture exposed a native runtime defect: lenient conversion
overflowed a positive signed magnitude before applying the negative sign.
A second control exposed the producer's whole-predicate String exemption:
an unrelated String operand was accepted as though it were the attested
source. Both are repaired under existing DD93 rules, not copied into C++ or
declared intentional target differences.

Six new dual-mode specs, `aconv.1` through `aconv.6`, fail on the original
products and on the corresponding independent reversions. Both restored
490-check arithmetic cohorts pass. Direct parser comparison preserves 2,541
cases and corrects 72 signed-minimum cases.

DG also directed relative fixture paths rather than shared fixed temporary
filenames. All 89 `/tmp/sash_` references in `spec/errors.sh`, covering 13
names, now use the harness's existing private cwd. Both modes pass 732
checks; plans, IDs and assertions are unchanged. This isolates those fixtures,
not every resource in the full suite. Same-checkout campaigns remain serial;
the historical coordination lock was neither deleted nor recreated.

[Native journal 696](../../notes/journal/696-attest-conversion-and-fixture-isolation.md)
records those native changes. The independently active main checkout is not
part of this delivery. Its concurrent edits and rebuilt compiler are recorded
as observed differences, not reverted or hidden by replacing the original
preservation baseline.

## Acceptance and remaining work

Final acceptance matches the prediction made before execution: 151 source fixtures,
229 generated executions, 228 native comparisons, 288 consumer boundary
groups, 106 runtime groups and four helper cases under GCC 9.4/C++17.
The native prediction, `NEW=12 FLIPS=0 RETIRED=0 TOTAL=13853 SKIPS=22`,
passes at rows 8680453-8694305: 13,831 passing, the same 22 skips and all
13,841 preceding identities/statuses preserved. Rust units remain 309/27/20.
Independent artifact accounting verifies the 453 current payloads and 151
executables. All 148 predecessor JSON inputs reproduce their frozen C++
byte-for-byte with silent `--check`; their 444 payloads, manifest and 148
executables retain their identities. No new Clang, Apple, sanitizer or
coverage campaign is claimed.

All 322 selected implementation/test/build inputs and five of the six
pre-gate product/lock identities are unchanged. The gate clean-rebuilt the
native runtime; its archive differs from the pre-gate product but exactly
matches the independently restored native-control archive and the fresh
native-comparison manifest. The first preservation check stopped on that
transition. The original snapshot stays immutable, and the accepted product
identity is recorded separately rather than claimed unchanged.

The four non-main protected checkouts, their indexes and selected products
remain unchanged. Main's independently owned work is recorded by read-only
observation, not included in that equality claim. The changed runtime file
passes formatting; the separate whole-runtime check reports a pre-existing
layout mismatch in unchanged `sash-rt/src/lib.rs`, which is left alone.

Collection-converting, discarded and forwarded attests still refuse.
General arithmetic String defaults/requirements/conversion, remaining
collection forms, `-t` and self-tail calls retain their owners. Core and
collection/filesystem completion remain open. Generated signals, ERR attempts
and DD16's immediate failure-action unit are separate unfinished work;
this increment does not implement their timing.

Evidence is in the session's `files/cpp-resume-20261211/`: original products,
focused-v5 output, consumer-controls-v5, native-controls, parser comparison,
relative-fixture logs and fresh acceptance records. The failed v4
scope-restoration prediction and immutable original preservation baseline
are retained.
