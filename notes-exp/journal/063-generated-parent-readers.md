title: Generated parent readers and destination-specific transfers
date: 2026-12-05

# Generated parent readers and destination-specific transfers

This increment of the [process/reader owner](../tasks/cpp-process-reader-emission.md)
adds standalone stdin/value readers, streaming parent pipeline readers and
control transfers through their cleanup. It follows the existing current-main
contracts and retained JSON8 facts; no producer/schema change is needed.
DG's authorized dependency-order roadmap continues. Jobs/source latches,
persistent descriptors, general/buffer captures, selectors, signals and ERR
attempts are not completed by this increment.

## Mechanical joins and separate result channels

Input observations identify the actual command head. The consumer joins its
single target-role argument to the retained ordinary binding identity or A-E
slot reference, rejecting disagreement instead of trusting an observation's
target spelling. Repeated observations must agree on input and target.
The emitter uses that stdin/pipeline choice, not the nearest surrounding pipe.

Reader launch observations join through their lowering origin to a source
pipeline. Each retained launch site must have normal completion; checking
only once per source node loses repeated lowerings. Completion observations
from discarded native loop probes may have no surviving launch and are
ignored. Actual repeated sites must agree on reader-verdict participation.
This is consistency checking over shared facts, not another language or
taint checker.

The generated status-function interface now carries numeric status and
Boolean truth separately. Most results derive truth from zero/nonzero;
reader EOF can instead be false with numeric status zero. Named-function
forwarding, negation and pipeline verdict joins retain both channels.
Integer functions still return their integer; process stages exit with
numeric status. There is no integer/status coercion.

## Streaming ownership and source transfers

Generated producer callbacks launch concurrently with the parent consumer.
An explicit borrowed `LineReader` owns the current lexical input; parent stdin
is not rebound. Nested reader completion restores the outer buffered reader.
Functions use their own retained input choice, and attached reader redirects
suspend the outer lexical input until restoration. Generated children retain
the already-delivered descriptor/reader invalidation and main-only handler
boundary.

Callbacks carry pending return/break/continue with the actual retained
destination. After a callback ends, its pipe closes and producers are waited
for and checked **before** the transfer resumes. A producer failure therefore
cannot be hidden by a pending successful return. Nested callbacks propagate
the transfer until its destination is reachable. Counted break/continue
never falls back to the nearest loop; C-for continue reaches the destination's
update once. A return or break in a condition prefix skips its suffix.

Explicit exit/fail instead retains terminal exception unwinding and the
existing lifecycle cause. Cleanup neither spools output eagerly nor kills
producers automatically; a producer that ignores its closed pipe can still
block, so the acceptance harness remains bounded.

## Publication and error boundaries

Standalone borrowed-fd `readline` consumes exactly through one record's
newline or EOF. A temporary buffered reader would discard already-read bytes
needed by a later operation, so this route deliberately reads one byte at a
time. It assembles privately before publishing: read/allocation errors retain
the prior scalar. Blank terminated lines, interior NUL/CR and an unterminated
tail keep their existing meanings. The persistent command-backed reader
remains buffered, and its bulk read drains prefetched bytes.

`read VALUE TARGET` splits counted NUL data. Fd/pipeline bulk reads collect
a complete private batch. Ordinary targets accumulate via `append_batch`;
scratch expires at its retained construction site before acquisition/setup.
EOF adds no cells to an ordinary target. Consumed input and already-completed
publications are not rolled back by a later producer failure.

The new inspectable redirect helper catches setup and ordinary restoration
errors separately from invoking its callback. A callback's own `SetupError`
escapes rather than becoming a handled failed open. Earlier truncation
survives a later failed redirect; the body and later target effects do not run.

The source adapter projects fd-backed bulk-read failures and unhandled
attached-reader setup failures to status 1, preserving errno/rendered text.
Measured native behavior includes the discarded-reader setup form: it still
aborts. A handled setup failure supplies false truth/status 1.
The projection does not change generic SetupError/status 2, stage-redirect
status 2, scalar read errors or failed-exec status 127. Pending general
recoverable-file policy is not implemented implicitly.

## Source fixtures and independent compiled controls

Ten new source fixtures cover value splitting, ordinary/slot fills, helpers
using real stdin, blank/binary/final records, exact standalone consumption,
nested buffering and bulk drain, reader truth/status forwarding, attached
redirect handling and scratch reset, early return/break, counted transfers
through nested readers, C-for updates, producer failure before return,
explicit exit cleanup, and bulk-read/attached-open status projections.

The streaming fixture consumes 20,000 records, uses a producer/consumer
handshake that cannot complete under eager spooling, and retains early-close
SIGPIPE 141. Each run has a fresh work directory; a previous acknowledgement
file cannot satisfy the handshake.

Ten independently compiled mutations fail their intended assertions:

| Mutation | Observed rejection |
|---|---|
| Derive forwarded reader truth from numeric status | `reader-forward` prints the wrong output |
| Resume pending return before checking producers | `reader-return-failure` exits 0 instead of 7 |
| Emit the C-for update twice | `reader-transfers` prints the wrong output |
| Restore attached-reader error projection to 2 | Discarded-reader execution exits 2 instead of 1 |
| Restore fd-backed bulk-read error projection to 2 | Bulk-error execution exits 2 instead of 1 |
| Trust a slot observation's text instead of its actual reference | Mismatched-slot boundary input is admitted |
| Require completion only per source rather than per retained site | Missing repeated-site completion is admitted |
| Use a temporary buffered standalone reader | Exact-consumption runtime assertion fails |
| Clear the scalar target before reading | Failed-read publication assertion fails |
| Put redirect callback execution inside the setup catch | Body/setup isolation assertion fails |

The frozen pre-increment consumer also refuses all ten new fixtures. That is
capability-refusal evidence, not execution of an earlier implementation.
Separate actual generated and 83-group runtime positive runs prove the
private control drivers can pass. The runtime harness stops at its first
failed group; its negative runs do not establish execution of all 83 groups.

Private-driver corrections are retained with the evidence: boundary tests
must run from `sash-cpp` to select its mkfile and report structured
`results.json`; runtime controls need both executable-error helper siblings;
the read-ahead mutant uses the existing friend-backed `consume_lines`
entry rather than a private constructor. Every accepted mutation compiled
before its behavioral rejection.

## Linux and actual Apple acceptance

The accepted corpus has 50 sources, 53 generated C++ executions and 52 native
common-contract executions. The target-specific regex fixture retains its
independent C++ expectation. GCC, Clang and actual arm64 Apple Clang each use
their own regex helper for admission and pass all 139 consumer boundary
groups. GNU ASan replays the GCC corpus.

Linux GCC/Clang, supported GNU ASan and Apple pass 83 runtime groups, fifteen
handwritten goldens and the existing helper I/O checks. The ordinary Linux
GCC fault target passes. Consumer formatting/strict Clippy and relevant C++
formatting pass. Existing runtime faults, generated real EBADF/open failures,
publication allocation faults, streaming/early-close controls and cleanup
precedence cover this increment without another speculative ordinal-injection
campaign.

The first actual Apple generated replay compiled `readers` successfully but
exited 127: the new source used `/bin/printf`, absent on that host.
`/bin/true` was also absent. Four authored fixture files now use
`/usr/bin/printf` and `/usr/bin/true` at fifteen sites; both pairs name the
same respective files on Linux. No emitter rewrite, target alias, changed
expectation or runtime workaround was used.

All three corpora were regenerated normally from those corrected sources.
GCC, Clang, GNU ASan and Apple then passed all 53 generated executions;
each target-helper generation/boundary run passed again. The runtime and
consumer implementation/product bytes did not change. The ten mechanism
controls retain their original pre-portability frozen-input provenance;
the final freeze explicitly accounts for the four fixture differences.

Apple uses macOS 26.5.2 arm64 and Apple Clang 21.0.0/libc++. Its actual
helper admits the separate corpus over the private SSH bridge. The final
audit matches 141 source files, 981 corpus files, the runtime/helper and
all 50 generated executable identities. The 338 non-executable execution,
result and work files are archived locally. The initial failed compile/run
records are also retained. A first evidence tar included Darwin AppleDouble
sidecars; a second with copyfile metadata disabled preserves exactly the six
requested failure records. Neither transport check changes program evidence.

## Native preservation and separate findings

The ordinary gate passes with `NEW=0 FLIPS=0 RETIRED=0 TOTAL=13774`, rows
`8308216-8321989`: 13,752 passing and the same 22 C skips, native 7,016 and
C 6,758. Units are 294/27/20, and the sweep takes 379 seconds. Independent
comparison against the accepted preceding block `8294442-8308215` finds
no added, missing or changed identity/status. All frozen production source
and product identities still match after the gate.

Two independent native findings are recorded, not repaired or classified as
intentional C++ differences:

- [Literal attached redirects on value-splitting read](../../notes/tasks/bug-read-value-literal-redirect-ice.md)
  reach the `SplitValue` invariant and panic in native, C and IR compilation.
  No generated common-contract fixture claims admission of that crashing form.
- [Scalar readline read errors](../../notes/tasks/bug-readline-error-reported-as-eof.md)
  are silently treated as EOF by native. The actual failed-read probe exits 0
  with `absent:0`; C++ reports EBADF/status 2 and preserves its prior scalar.
  The native probe did not print its final scalar, and partial-progress
  consequences were not separately executed. The distinct bulk-read failure
  does agree across the measured native/C++ programs at status 1 with the old
  array preserved.

Evidence and original/final freezes remain in the session cohort
`files/cpp-parent-readers-20261205/`. The reconciled inventory passes its
operation/fact/owner omission controls. All 260 Rust citation occurrences
(206 unique), 291 local document links, the rendered heading link and twelve
acyclic delivery owners resolve. The native bug owners remain open.

Final preservation checks match all 122 frozen source identities, ten
products, three portable corpora, the protected original heads/indexes/
configurations/products/history and both reference worktree heads.
The actual Apple tree still matches its accepted source/corpus/products and
execution identities. Only the three locally updated C++ Markdown documents
differ from that pre-closeout source snapshot; no remote documentation
replay or fresh runtime execution is implied by these record updates.
Publication identities and normal-hook results belong in the cohort's
`completion.json`.

Native compiler/runtime/spec sources and the wire version are outside the
implementation change. The broader process/reader owner remains open;
this delivery does not claim completion of the transpiler roadmap.
