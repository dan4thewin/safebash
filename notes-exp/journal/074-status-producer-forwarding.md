title: Shared status-producer forwarding
date: 2026-12-06

# Shared status-producer forwarding

This increment follows `9b7dd47a` in DG's authorized
[current-main roadmap](../tasks/cpp-current-main-roadmap.md).
The AI implemented compatible named-status forwarding for admitted tests,
arithmetic predicates, negation, lazy logical lists and capture conditions.
It also closes anonymous logical forwarding's silent result loss with an
explicit capability refusal. No producer, native source, runtime API or
JSON9 schema change was needed.

## One condition path, two result channels

The consumer previously handled these producers as ordinary conditions but
refused their compatible returned forms. `statement` now consults the actual
checked body result kind: status forwarding reuses `statement_inner` with
condition use, then saves an owning `SourceStatus{last_status, truth}`.
Command construction occurs once, and existing condition handling supplies
the producer-specific behavior. Explicit numeric returns and void/int
forwarding retain their separate paths.

The result must own both channels before redirect restoration or reader
cleanup. Full signed statuses such as -257 and 257 are not process exit
bytes. Reader EOF can be false with status zero, but falsehood does not imply
zero: a reader can retain a preceding command's status 1. Negation performs
its established truth/status projection; lazy lists retain the selected
producer's result without running skipped tails.

Returned capture conditions keep complete-output publication. Operand and
called-body failures remain interruptions, not false results that select a
logical fallback. Completed global effects survive those interruptions;
an interrupted capture does not replace its receiving scalar. Existing
parent-reader cleanup still checks producer outcomes before resuming a
pending return.

The old logical-list emitter also admitted `return cmd && cmd` inside an
anonymous capture and returned no value, silently treating it as void.
Logical forwarding outside a checked status function now refuses in normal
and `--check` modes, with no generated output. This neither creates an
anonymous-result interface nor implements the separately backlogged native
[anonymous-status-return rejection](../../notes/tasks/reject-anonymous-capture-status-returns.md).

## Permanent assertions and controls

Three generated fixtures add five execution routes:

| Fixture | Claims |
|---|---|
| `status-forwarding-values` | Lazy AND/OR, full signed statuses, negation, tests/arithmetic, captures, partial-discard pipeline forwarding and once-only global effects |
| `status-forwarding-readers` | Negated reads, false EOF with zero or retained status 1, redirected EOF, named capture conditions and a pending return across parent-reader cleanup |
| `status-forwarding-barriers` | Checked body, arithmetic operand and capture interruption routes; no logical fallback or interrupted scalar publication |

The frozen before consumer refuses all three exact IR inputs in both normal
and check-only modes. It instead admits the permanent
`anonymous-logical-forward` unsupported fixture, failing that refusal oracle.
The current consumer accepts the positive programs and rejects the anonymous
case. Native comparisons use the real CLI and native ELF, not an internal
compiler harness; no fresh C-backend execution of these fixtures is claimed.

Four independently compiled consumer mutations fail permanent assertions:

| Mutation | Observed failure |
|---|---|
| Derive truth from numeric status | False/zero reader branches print `wrong` |
| Narrow status to a signed byte | -257 becomes -1 and 257 becomes 1 |
| Evaluate every logical tail | Skipped calls change global counts and selected statuses |
| Restore anonymous result loss | Required refusal instead observes consumer exit 0 |

The truth mutation remains compilable by evaluating the original truth with
`void(...)`; its failure is behavioral, not a C++ compilation error.
After the final portability edits, both changed sources again fail their
frozen-before normal/check-only controls, and the same independently built
truth mutation fails the final reader oracle.

## Correct the authored fixtures, not the runtime

The first reader oracle incorrectly expected `right:false:0` after a false
command followed by EOF. Native and C++ both correctly returned
`right:false:1`. The oracle was corrected before the accepted full Linux
campaigns. Neither implementation resets command status merely because a
reader reaches EOF.

The first Apple replay then produced `right:false:127`: `/bin/false` does
not exist on that host. Its saved stderr was empty and the program exited 0;
the retained numeric status exposed the missing external. The three reader
paths now use `/usr/bin/true` and `/usr/bin/false`, available on both hosts.
Two fallback `/bin/true` paths in the barrier fixture were corrected too:
although correct execution never reaches them, fault controls require real
fallback commands. Generated C++ was not edited, no alias was installed and
no emitter/runtime behavior was weakened.

The first Apple cohort remains preserved as a failure. A distinct final
positive manifest differs from the original at exactly those two authored
sources; all other source/product identities are identical. The corrected
two-source/four-route cohort is independently regenerated and run with
native ELF, GCC, Clang and GNU ASan. The unchanged third fixture retains its
full-campaign proof.

Private acceptance bookkeeping initially caught the wrong exception types:
the shared output oracle raises `ValueError`. The completed intermediate
executions were retained and their record finalized after fixing that catch,
not overwritten or claimed as a new run. The separate final cohort passes.
Closeout accounting also corrected an Apple stdout/stderr lookup and a
JSON tuple/list comparison; those were checker mistakes, not product failures
or changes to the frozen evidence.

## Platform and preservation accounting

The complete cohort contains **118 sources, 167 generated executions,
166 native comparisons and 210 consumer boundary groups**: previous 206
plus three positive inputs and one unsupported fixture.
Runtime acceptance remains 100 assertion groups, fifteen hand-written goldens
and four regex-helper I/O cases.

Full Linux GCC, Clang and independently generated GNU ASan campaigns pass,
followed by the final-byte affected-four-route acceptance described above.
GNU ASan uses `g++ -B/usr/bin` with
`-fsanitize=address -fno-omit-frame-pointer`; no extra optimization or
sanitizer-environment flags are claimed for those full campaigns.
The separate unsanitized runtime fault target passes. Generated fault checks
retain five capture-I/O cases in each of native/generated execution, their
buffer-storage guards, seven generated slurp faults and its no-process guard,
and both generated restoration-failure routes.
Consumer formatting, release build and strict all-target Clippy pass.

Fresh complete Apple runtime/helper preparation, actual target-engine
generation, all 210 boundary cases and all 167 generated executions pass at
`rime:/private/tmp/sash-cpp-status-forwarding-CWmR5fAF`.
This uses final source bytes, not the failed cohort's products. The target is
Darwin arm64, macOS 26.5.2 build 25F84, Apple Clang 21.0.0
(`clang-2100.0.123.102`). Provenance contains 205 non-Markdown C++ project
source/harness files, 2,516 corpus files and 1,215 products. Source transfer
and local/remote corpus identities match; wrapper and actual helper identities
are separate.

The ordinary native gate passes
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13786 SKIPS=22`:
rows **8,459,778-8,473,563**, 7,022 native and 6,764 C,
13,764 passing and the same 22 skips; units 295/27/20.
The sweep takes 383 seconds, the complete command 389.30 seconds.
Independent comparison with rows 8,445,992-8,459,777 preserves every
ID/status pair and the registry exactly. All 214 final positive identities,
143 protected integration native source/spec files, eleven frozen before
products and the 206-file before archive remain verified. Protected native
main's history still ends at 7,814,405; original checkout heads, indexes,
configurations, protected products and detached references are unchanged.

## Remaining scope

The capability manifest, inventory, process/runtime owners, roadmap and both
statuses now record this bounded increment. The process owner remains open
until its remaining capture/result forms are accounted for, not merely until
these new fixtures pass. Direct slurp conditions, unsupported anonymous
results, other operation families, selectors, signal planning and ERR attempts
retain their explicit boundaries and dependency owners. Main adoption is
separate.

Evidence is under `files/cpp-status-forwarding-after-9b7dd47a/`: frozen before
sources/products, focused runs, four compiled controls,
the original and intermediate positive records, `portable-final/`, full Linux
logs, separate failed/successful Apple cohorts, the native gate and exact
publication/preservation accounting.
