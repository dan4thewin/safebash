title: Compiler-managed buffer captures
date: 2026-12-06

# Compiler-managed buffer captures

This increment follows `63b7059e` in DG's authorized
[current-main roadmap](../tasks/cpp-current-main-roadmap.md).
The AI implemented genuine memory transport for producer-classified buffer
captures, retaining the previous increment's body and publication machinery.
The [process owner](../tasks/cpp-process-reader-emission.md) remains open for
operand/general-condition captures and other unsupported subforms.

## Transport without another analysis

The consumer selects `capture_buffer` or the kernel-capture adapter from the
retained `Output { buffer_eligible }` acquisition. It does not reconstruct
purity, taint or output ownership. Direct integer/intrinsic values remain
distinct from stdout, and the existing direct scalar binding-RHS limit stays.

The single-threaded runtime owns a scoped pointer to a counted string.
Its output helpers append fd-1 bytes there without allocating capture
descriptors or rebinding stdout. Other descriptors retain their normal I/O
behavior. Empty views, NUL, CR and final LF retain their byte meaning.
Raw completion returns every byte; the source adapter alone removes trailing LF.
This is not interception of arbitrary external or descriptor writes, nor a
promise of zero memory-management syscalls.

Nested memory scopes restore the previous destination on completion and
exception. Kernel capture suspends memory routing before constructing its
descriptor owner and restores it after descriptor restoration, including
failed construction. Generated stages/jobs clear the inherited pointer before
evaluating their bodies. Parent-reader callbacks must not clear it: they run
in the parent and their writes still belong to its buffer.

Existing retained private-entry facts and separate loop/reader/return contexts
apply unchanged. Ordinary enclosing locals, arguments and collection slots
remain accessible. Bare return and compatible void forwarding complete only
the anonymous body. Completed global mutations survive abort/exit/fail, while
an interrupted receiving scalar retains its previous value.
Allocation and callback failures escape normally; no partial buffer or
successful empty fallback is fabricated.

## Coupled native single-echo repair

The first native comparison exposed an existing inconsistency:
`$(echo $'A\@B\n\n')` retained the two final LF bytes, unlike ordinary stdout
capture completion. The single-command `echo_concat` shortcut returned or
joined arguments directly, bypassing the runtime's existing trimming.
No deliberate exception was found; DD16 does not permit canonizing a native
defect as the C++ target contract.

Echo now takes the existing anonymous buffered-body route. The shortcut and
its unused expression parameters are removed, without adding a second trim
implementation or changing the native runtime. The preparation assertion
therefore sees ten actual capture sites rather than nine, with the sole echo
now carrying a real buffer site.

Four new `captrim` specs cover literal and dynamic trailing LF, multiple
arguments, counted NUL/CR, LF-only empty results, non-final LF and an
interpolated operand. All four fail against the frozen original compiler in
both native and C modes. An independently compiled final-tree reversion also
fails exactly those four per mode, preserving every other `misc.sh` outcome:
148 native passes; 129 C passes and 19 existing skips. The final preparation
assertion fails under that reversion with nine sites instead of ten.
The positive 152-check file and all twenty selected preparation tests pass.

## Source and mechanism evidence

Five fixtures add eight generated/native executions:

| Fixture | Principal claim |
| --- | --- |
| `buffer-bodies` | Counted bytes, source LF completion, nested/global effects, 131,075-byte result, structured output and closed stdout |
| `buffer-nesting` | Memory around kernel/pipeline captures, memory inside kernel capture and a generated child's own buffer |
| `buffer-scopes` | Fresh repeated private entry, body-local counted break, inherited inputs, anonymous return, discarded named status and void forwarding |
| `buffer-readers` | Anonymous return stays local; ordinary stdin is not the enclosing lexical pipe reader |
| `buffer-publication` | Completed global 9 with old scalar across abort/exit/fail; publication only on completion |

The original frozen consumer refuses every final fixture with its specific
buffer-backed-capture diagnostic and publishes no C++.
Three new runtime groups also exercise 256 KiB of counted data with a
child-local descriptor limit of zero, unchanged stdout identity, nested
kernel setup failure, callback status/errno identity, injected allocation
failure, generated stage/job detachment and parent-reader output.

Five separately compiled private runtime mutations fail their intended
assertions: remove fd-1 diversion; restore a null destination instead of the
enclosing buffer; fail to suspend memory during kernel capture; omit child
detachment; or incorrectly suspend the parent-reader callback. The restoration
mutation first fails resumption after failed kernel setup, not the later
nested-unwind group. The frozen positive runtime passes all 98 groups.

The permanent Linux fault target now runs the actual `buffer-bodies` program
under armed `memfd_create` failure, requires no memfd call at all and checks
exact output. Both generated and native binaries pass. A separately built
consumer mutation substitutes kernel storage for every buffer; its emitted
and compiled program triggers an injected storage call and the permanent
guard rejects it. No acceptance record is written for that failed control.
The preceding five calibrated kernel-capture I/O faults remain passing.

Controls use private sources, targets and archives; accepted live sources
are never mutated for these checks.

## Acceptance and corrections

The complete corpus is **97 sources, 119 C++ executions and 118 native
comparisons**, with **193 consumer boundary groups**, **98 runtime groups**
and four actual regex-helper I/O cases. Linux GCC and Clang admit and execute
their own corpora; supported GNU ASan runs the runtime and generated corpus.
Existing unsanitized runtime faults and generated/native capture faults pass.

Actual arm64 macOS 26.5.2, build 25F84, with Apple Clang 21.0.0/libc++ passes
runtime, helper, hand-written and generated execution. Its separate corpus
is admitted using the actual Apple regex helper, not Linux admission followed
only by Apple replay. All 188 transferred source hashes and 1,984 corpus
hashes match; 935 product identities and tool/platform provenance are retained.
The three subsequent live C++ guide edits do not modify the frozen acceptance
sources, corpus or implementation.

The ordinary native gate passes
`NEW=8 FLIPS=0 RETIRED=0 TOTAL=13782 SKIPS=22` at rows
**8390860-8404641**: 7,020 native and 6,762 C checks, 13,760 passing and
the same 22 C skips. All 13,774 preceding ID/status pairs remain unchanged;
only `native:`/`c:captrim.1` through `.4` are new.
The sweep takes 379 seconds, the complete command 384.31 seconds, and Rust
units remain 295/27/20. Static duplicate/variable-ID, plan and two-way
diagnostic censuses pass.

Rejected attempts and private-check corrections remain in the evidence:

- The initial native before-control treated TAP ordinals as spec identities;
  the accepted check reads the harness's TSV instead.
- The initial C++ source fixture used unsupported scalar `+=`; ordinary
  concatenating assignment fixes the fixture without weakening its LF check.
- The preparation-site count changed intentionally with the native repair,
  rather than being ignored as an unrelated assertion failure.
- C++ formatting failed before the formatter and accepted GCC campaign.
  The actual boundary total is 193, not the earlier prediction of 188.
- The first private runtime snapshot omitted the helper's `not-executable`
  and `no-shebang` siblings. Copying both with permissions preserved repairs
  that scaffold; the accepted snapshot has all 98 passing groups.
- The native reversion driver initially expected a failing standalone spec
  file to exit zero. It actually exits one; the corrected check reuses the
  completed native TSV and runs C. This does not change whole-runner policy.
- Final provenance checks rejected the earlier Clang corpus because it
  predates the final fault-guard harness bytes. GCC and Apple already use
  those bytes. The old Clang evidence is retained; a fresh complete Clang
  admission/runtime/generated campaign supplies the final acceptance without
  loosening the harness-identity check.

The runtime/capability guides, contributor notes, DD16, inventory,
coordinator, process/runtime owners and both statuses distinguish delivered
buffer transport from remaining capture, selector, signal and ERR-attempt
work. Native wire/architecture guidance now describes the sole echo's actual
capture site. No JSON version change or new language rule is introduced.

Only the integration branch is published. Protected native main, the original
experiment checkout, reference worktrees and their products/history remain
outside the mutation scope. Main adoption, fresh coverage and renewed
ARM/QEMU work are not part of this increment.

Private evidence: session `50f05e21-e838-4197-bd58-4b355f8ff3c5`,
`files/cpp-buffer-captures-after-63b7059e/`. Frozen before/positive sources
and products, rejected attempts, compiled controls, Linux/Apple/native
acceptance and final record/preservation/publication checks remain there.
