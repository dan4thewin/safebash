title: Persistent descriptors and invoker channel rebinding
date: 2026-12-05

# Persistent descriptors and invoker channel rebinding

This increment follows jobs/wait latches at `d9eb6b63` in DG's authorized
[current-main roadmap](../tasks/cpp-current-main-roadmap.md). The AI implemented
source `close` and non-executing fd-only `exec`, reusing the existing descriptor
and lifecycle owners. JSON8 is unchanged. The
[process owner](../tasks/cpp-process-reader-emission.md) remains open for
executable persistent targets, general replacing exec and general/buffer
captures. Neither pending native policy nor the tracing experiment is adopted.

## One descriptor transaction, then one channel publication

`try_redirect_permanently` snapshots every affected destination before file
effects, applies the ordered list, replaces the invoker snapshots, and only
then keeps the descriptor bindings. Its checked counterpart throws the existing
`SetupError`. Failure restores bindings, original closed state and fd flags;
it does not undo earlier truncation/writes or apply later redirects.

All three new invoker snapshots are constructed in named fallible owners
before any live snapshot changes. Noexcept swaps exchange stored fd values,
not intrusive owner-list nodes. A failed third copy releases the first two
and leaves all prior snapshots intact. Successful publication releases the old
copies and invalidates the completed-restoration flag.

The new snapshots govern diagnostics, EXIT/ERR entry and final driver cleanup.
An enclosing temporary frame still restores its own descriptors; it does not
undo the persistent invoker rebinding. Empty exec succeeds without rebinding.

`try_close` requires a reserved source descriptor and returns operational
status 0/1 plus a labelled error; `close` checks it. There is one OS close,
without an EINTR retry. Closing a source descriptor never rebinds invoker
channels. The generated consumer additionally requires its literal nonnegative
i32 operand to occur in the retained descriptor inventory.

## Current native results and the remaining timing seam

Close preserves statement checking, conditions, explicit discard and status
forwarding without fabricating a process outcome. Persistent setup failure
projects to source status 1, separately from generic runtime/public stage
SetupError status 2 and failed replacement status 127.

An initial rollback draft expected discarded exec setup to continue. The
frozen native compiler instead aborts on `- exec` setup failure. Source tracing
confirms that redirect checking and command suppression have separate
consumption rules. The corrected fixture and emitter retain that distinction:
conditions/negation handle failed setup, but discard does not. This is not a
new native defect or an adoption of the pending general file-recovery policy.

The consumer prepares named owned target values and submits the whole list
once. JSON8 retains actual stage timing, but no equivalent ordinary-command
plan. The bounded implementation therefore recursively refuses command
captures, slurps and arithmetic anywhere in persistent targets, including a
literal `$((0))` inside an index. This is a reversible capability boundary,
not a new language restriction or an invented timing rule.

The next process work must retain actual ordinary redirect timing at its
producer and resolved exec targets at their handoff. General replacement can
then share argv/NUL preparation and terminal status-127 behavior. General
captures and true buffer transport remain subsequent work.

## Source and independent mechanism evidence

Seven new source fixtures cover persistent stdin/stdout/stderr, append and
duplication, close success/failure/forwarding/discard, closed source slots,
whole-list rollback with surviving prefix effects, EXIT/ERR, nested temporary
scopes and bare/discarded setup failure. Each final fixture passes the frozen
original native compiler/runtime. The original consumer refuses all seven
in both check and emission modes, with empty stdout and `unsupported:`.

Four runtime groups additionally pin descriptor flags, invoker snapshots,
handler rebinding and resource lifetime. A real `RLIMIT_NOFILE=9` trace shows
the replacement stdin/stdout copies succeeding at fds 7/8 and the stderr
copy failing with EMFILE. Both new copies close, stdout restores through
backup fd 6, and EXIT uses the original channels. A hundred rebindings under
limit 32 pin release of retired snapshots.

Two independently compiled positives pass. Eleven compiled private mutations
fail logical assertions rather than merely failing to build:

| Mutation | Observed failure |
|---|---|
| Restore committed descriptors | Persistent output/EXIT assertion |
| Omit invoker rebinding | Persistent output/EXIT assertion |
| Abandon rollback after failed application | Whole-list rollback and file-state assertion |
| Publish each channel before constructing the next | Prior-snapshot preservation under EMFILE |
| Reuse the already-restored handler state | Final driver restoration after normal EXIT completion |
| Treat close EBADF as success | Descriptor/close assertion |
| Omit bare-close checking | ERR fixture incorrectly continues with status 0 |
| Discard persistent setup failure | Discarded-setup fixture incorrectly continues with status 0 |
| Project persistent setup to status 2 | ERR prints 2 instead of 1 |
| Omit close-inventory admission | Both consumer modes wrongly admit a missing source fd |
| Admit executing persistent targets | Both modes wrongly admit an unrepresented timing obligation |

The initial restored-flag mutation survived. Its original assertion tested
EXIT -> ERR, whose restoration is unconditional, not the destructor guard.
The final additional case rebinds and closes stdout/stderr in EXIT, returns
normally, then writes after `run` returns. It now fails when the flag reset
is removed. Production already reset the flag correctly; this was a gap in
the new assertion, not a production repair.

The first rollback mutation was also too broad: calling `keep` before
`apply` did not abandon failure rollback because `apply` reactivates the
frame. It instead broke successful persistence. The final mutation abandons
rollback only after application throws and fails the intended rollback
assertion. Both initial campaigns remain separate from the corrected evidence.
No live production source was mutated for these controls.

The original positive freeze remains unchanged. The final freeze overrides
only `tests/runtime.cpp` and its runtime-test executable for the added
completion assertion. All 1,310 copied original corpus files were byte-verified;
production sources, consumer, helpers, archives and locks retain their
original positive identities. Later documentation edits are accounted for
separately rather than claimed to match that source freeze.

## Platform and preservation evidence

The accepted corpus has 66 source fixtures, 69 generated executions and
68 native common-contract executions. GCC, Clang and actual arm64 Apple
Clang each admit literals with their actual helper and pass 157 boundary
groups. GNU ASan replays the GCC corpus.

The final runtime assertions pass 90 groups, fifteen handwritten goldens and
four actual-helper I/O cases on GCC, Clang, supported GNU ASan and Apple.
The ordinary Linux fault target passes. Consumer formatting/strict Clippy
and C++ formatting pass; no fresh coverage or QEMU campaign was run.

Apple uses macOS 26.5.2 arm64 and Apple Clang 21.0.0/libc++. Its separate
corpus is admitted through the actual target helper over an executable
private SSH wrapper. The final source archive, all 157 source paths,
1,310 corpus paths, four runtime/helper products and 525 generated output/work
paths have recorded identities. The 459 non-executable output/work records
and four products are archived locally and byte-verified. Neither generated
C++ nor target command aliases were rewritten.

The ordinary native gate passes `NEW=0 FLIPS=0 RETIRED=0 TOTAL=13774 SKIPS=22`,
rows `8335764-8349537`: native 7,016, C 6,758, 13,752 passing and the same
22 C skip identities. Units remain 294/27/20; the sweep takes 379 seconds.
The pre-increment boundary is `8335763`, not a shared dirty-tree commit hash.
No native compiler/runtime/spec source belongs to this unit.

Evidence lives under session `files/cpp-persistent-descriptors-after-d9eb6b63/`:
immutable before/original/final freezes, native and consumer controls, final
compiled mutations, resource traces, platform logs, Apple products and gate
records. Only the integration worktree receives this delivery. Protected
native main, the original experiment checkout and detached references remain
outside the change; adoption onto main is separate.
