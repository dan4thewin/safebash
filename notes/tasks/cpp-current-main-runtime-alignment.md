title: "Align the runtime contracts needed by the first generated slice"
status: done
outcome: pushed
priority: P1
depends:
  - cpp-current-main-baseline
gates:
  - "exit and fail route by current cause independently of full integer and final process byte"
  - "generated key loops can use independent sorted entry snapshots"
  - "slice collection publication, ownership, and capture outcomes obey current-main contracts"
  - "existing runtime ownership/failure invariants survive the migration"
original-path: "notes-exp/tasks/cpp-current-main-runtime-alignment.md"

**Adoption context (2026-12-17).** This task keeps its recorded disposition
and owns the same component work in `notes/tasks/`. [Journal 724](../journal/724-cpp-main-adoption.md)
records main integration and successful IR10 acceptance. Measurements
below are historical, not renewed acceptance. [DD139](../decisions/DD139-capture-single-producer.md)
supersedes anonymous-capture requirements; its isolated `$(exec f)` ~~remains
pending under capture-exec-fork~~ is native since
[capture-exec-fork](capture-exec-fork.md) (journal 725). JSON11 lists it in
`isolated_captures`; the C++ consumer refuses it until
[cpp-language-completion](cpp-language-completion.md) delivers it.

This is the bounded runtime prerequisite for the
[first generated slice](cpp-first-generated-slice.md), not completion of
the [whole runtime](cpp-transpiler-runtime-before-ir.md).
[DD#140.16](../decisions/DD140.16-current-main-and-structured-json-ir.md) authorizes
the contract migration; the prior tests remain historical evidence.

## Terminal causes

- [x] Ordinary `exit [N]` selects EXIT, default zero, at every full-i64
  status. `fail [N]` selects ERR, default one, including zero.
- [x] Exit inside EXIT or ERR terminates directly; fail/uncaught fatal
  failure during EXIT can enter ERR once; ERR never re-enters itself.
  Preserve status until the actual process boundary.
- [x] Update DD#140.15's old nonzero-exit routing implementation, fixtures, and
  terminal pair deliberately. Include 0, nonzero, and 256 independently
  of cause. Do not merely change the golden to whatever the runtime prints.
- [x] Preserve real global backing, meaningful initial zeros, source
  initialization inside the driver, completed writes, and unpublished
  interrupted assignments. Keep child/once-only/invoker-channel rules.
- [x] Reconcile failure classification with implemented main and DD130.
  Fatal arithmetic/heap/fork faults cannot become a handled false outcome.
  Fork faults now bypass returned setup results and terminate with status 1
  after cleanup. Other setup classifications are unchanged; classify actual
  operation/cause, not every setup error uniformly.

## Values, collections, and capture

- [x] Provide/use owned sorted key snapshots for source key loops. Pin
  insertion, deletion, reinsertion, clear/replacement, and a body reading
  a current cell after the snapshot. Keep safe live ranges as library APIs
  if still useful; generated key loops must not select them. Runtime
  prerequisites and actual generated selection are covered, the latter by
  the completed first-slice owner.
- [x] Preserve ordinary collection identity through typed reference slots
  and forwarding, without adding runtime alias admission in place of
  the producer's check. Cover globals and fresh per-call local state.
- [x] Supply the common publication primitive needed for ordinary complete
  batch accumulation and fresh immutable scratch. Normal empty/no-match
  batches do not clear ordinary destinations; assignment remains replacement.
  Reserve/stage all fallible work before publication; failure cannot leave a
  partial append or resurrect an expired scratch instance. `append_batch`
  and `construct_fresh` provide this; the producer still owns source
  immutability, introduction, and alias legality.
- [x] Reuse existing owned string/number/value helpers, distinguishing
  presence from present-empty and missing cells from stored empty/zero.
  Pin source-required counted bytes and checked i64 behavior.
- [x] Keep external capture bytes separate from command outcomes; drain
  before waiting and publish according to handled/unhandled source semantics.
  No fixed sentinel status or success-shaped text fallback.
- [x] Preserve source-FD reservations and invoker snapshots for generated
  driver entry, including initialization failure and terminal callbacks.

Only runtime operations actually required by the agreed slice are on its
critical path. Regex publication/proofs belong to the regex owner; streaming
fillers and escaping cleanup belong to the process/reader owner. General
buffer-backed captures must be implemented before admitting source captures
whose clean classification relies on buffer transport; initially those forms
may be explicitly outside the slice.

ERR call attempts are not approximated by a broad C++ catch here. They are
an explicit first-slice refusal and a language-completion obligation.
No new automatic child kill, background wait, taint exemption, or platform
support is implied.

## Evidence

The terminal component is delivered in
[journal 724.027](../journal/724.027-cause-based-exit-and-fail.md): existing runtime
groups, original-runtime failures, four isolated compiled reversions, and
the unchanged terminal source against current native all pin the migration.
Linux GCC/Clang, supported GNU ASan, focused all-category lifecycle UBSan,
and GCC fault gates pass. That component result did not claim a fresh Apple
run or generated acceptance; the later closeout below supplies both.

The fatal-fork component is delivered in
[journal 724.028](../journal/724.028-fatal-fork-propagation.md). Nine first-fork
cases cover main/EXIT/ERR through inspectable command, reader, and capture
forms; a later-stage fault proves close/reap before ERR. Final tests fail
against the original archive and three independently reverted implementations.
Both compiler fault gates, supported GNU ASan, focused all-category UBSan,
and the 169-case error showcase pass. That component did not claim a fresh
native sweep, Apple execution or generated-code acceptance.

The collection component is delivered in
[journal 724.029](../journal/724.029-collection-publication.md). The existing snapshot
helper is pinned against insert/delete/reinsert/clear/replacement while body
lookups stay live. Owned array batches preflight the complete index range and
transfer nodes without allocation; fresh construction clears before invoking
its builder. Actual allocation failures enter ERR with either the unchanged
ordinary target or the empty new scratch instance. Four independent private
header reversions and a wrong-live-loop fixture fail their predicted
assertions. GCC/Clang and supported GNU ASan pass 74 runtime groups and
fifteen goldens; focused all-category collection UBSan passes. These are new
header-only APIs, so their absence in the original header is a compilation
refusal, not behavioral before-evidence. Native artifacts/history are unchanged.

Use the existing C++ fixture/fault harness and independent expected outcomes.
Controls must distinguish exit 0 from fail 0 and orderly 256 from failure
256, snapshot from live iteration, and failed append from partial publication.
Exercise actual generated equivalents as well as runtime fixtures;
the runtime gate alone does not close the first slice. Preserve compiler,
sanitizer, real-host, and fault-injection qualifications in the journal.

## Bounded closeout, 2026-12-02

The [first generated slice](cpp-first-generated-slice.md) now exercises typed
references and forwarding, fresh private state and real globals, counted
values/i64 boundaries, source key snapshots with live body reads, capture
bytes plus outcome, publication, source-FD reservation and terminal callbacks.
No new runtime alias/taint checker substitutes for the producer.

This milestone adds `outcome_status` for process and pipeline
results. It shares selection with checking: setup errors precede stage
failures, otherwise the first failed stage in source order wins; empty/unexplained
unstarted inventories are invalid. Exit status, `128 + signal`, setup status
2 and success zero remain distinct. Generated external capture projects the
outcome without erasing its bytes, then checks an unhandled result before
publishing its target.

The shared selector originally used the rightmost failure. DG's
[2026-12-04 alignment](../journal/724.058-first-failure-pipeline-alignment.md)
replaces that choice for both APIs; it does not change this bounded
owner's generated-process scope.

All 74 runtime groups, fifteen handwritten goldens and nineteen generated
executions pass on Linux GCC, Clang, supported GNU ASan and real arm64
Apple Clang/libc++. The Linux fault target also passes. Eleven independent
compiled semantic controls, including status projection, are restored.
[Journal 724.055](../journal/724.055-first-generated-cpp-slice.md) records the exact
evidence. This closes only the bounded prerequisite: generated append/scratch,
general capture, regex, process/readers, signals and ERR attempts keep their
later owners. Earlier focused UBSan evidence is not a fresh full UBSan pass.
