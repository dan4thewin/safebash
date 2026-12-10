title: General kernel-backed capture bodies
date: 2026-12-06

# General kernel-backed capture bodies

This increment follows `bb350491` in DG's authorized
[current-main roadmap](../tasks/cpp-current-main-roadmap.md).
The AI implemented structured stdout-capture bodies using the producer's
retained result, acquisition and private-entry facts. The
[process owner](../tasks/cpp-process-reader-emission.md) remains open:
genuine compiler-managed buffer transport is next, not a new sequencing
decision or a kernel-storage substitute.

## Body ownership and publication

General kernel-backed captures now work as direct scalar declaration or
unindexed assignment RHSs. Multiple statements, sole structured statements,
nested captures and sole redirected commands use the existing same-process
capture storage. No fork surrounds the capture body, so completed global
mutations remain visible to its caller and terminal handlers.

The emitter keeps the enclosing named-function context for ordinary locals,
arguments and A-E slots, while giving the anonymous body independent
loop, reader and return destinations. Retained private-entry facts initialize
new locals, including repeated execution of the same capture site.
Bare return and compatible void forwarding complete that anonymous body,
not its enclosing integer function. Pending returns leave capture-owned
readers through their normal close/wait/check path first.

Actual source result selection still distinguishes integer/value captures
from stdout. Result-bearing anonymous returns/forwarding, operand captures
and producer-classified buffer captures remain explicit refusals. This is
mechanical consumption of frontend facts, not new taint or regex-proof analysis.

Only successfully completed body execution, stdout restoration and collection
produce the receiving scalar. An abort, explicit exit/fail or completion-I/O
failure leaves its old value intact; completed global effects are not rolled
back. Raw runtime strings preserve every byte, including NUL, CR and final LF.
The generated source adapter separately removes trailing LF bytes.

Background output is not implicitly joined. The job fixture explicitly waits
before leaving its capture, and also proves that child writes do not change
the parent's globals. Its wait-any form avoids the existing native
[capture-local latch false refusal](../../notes/tasks/bug-sb5012-sb5094-nested-body-flow.md);
this increment does not claim to repair that producer defect.

## Capture I/O is not callback failure

`try_capture_stdout` returns either a complete string or the `SetupError`
from constructing/completing capture storage. Its callback is outside both
I/O catches. A callback's own exception, even another `SetupError`, therefore
keeps its identity and status while capture ownership unwinds.
The existing checked `capture_stdout` wrapper rethrows a returned I/O error.

Generated source maps only returned capture-I/O errors to status 1.
The generic library retains status 2; authored failures and terminal requests
are not recoded by a broad catch or disguised as successful empty output.
The new runtime group verifies raw LF preservation, nested restoration,
callback status 7/errno/message identity, descriptor exhaustion before body
entry, and successful reuse afterward. Its resource-limit test runs in an
owned child, so a premature mutant throw cannot alter the harness parent's
descriptor limit.

## Source and fault evidence

Seven new source fixtures add eleven executions in each backend:

| Fixture | Principal claim |
| --- | --- |
| `capture-bodies` | Nested global effects, counted NUL/CR bytes, trailing-LF removal, 131,075-byte result and a sole structured body |
| `capture-scopes` | Fresh repeated locals, capture-local counted break, inherited locals/arguments/A, anonymous bare return and void forwarding |
| `capture-readers` | Reader cleanup before anonymous return and stdin rather than the enclosing lexical pipe reader |
| `capture-jobs` | Explicitly waited later output, child-global isolation and captured bodies inside jobs/stages |
| `capture-descriptors` | Source fd 3 reservation, initially closed stdout restoration and a sole redirected command |
| `capture-publication` | Completed global writes but no incomplete scalar publication across abort/exit/fail/setup failure |
| `capture-function-failure` | Explicit discard consumes a named result, not an ordinary failure inside that body |

The publication fixture starts with `completed=0` and `target=old`, sets the
global to 9 and writes `unpublished`. Its abort/fail/redirect routes enter ERR
with the old target; explicit exit 7 enters EXIT with the old target.
Successful completion alone publishes the bytes. The original frozen
consumer refuses all seven source fixtures; no absent-runtime-API build
failure is misreported as executable before behavior.

The permanent Linux fault harness first traces the actual complete route.
It locates capture creation, stdout restoration, rewind and drain, then
injects at the observed syscall occurrence. For `dup2`, the destination must
already name capture storage: the initial binding also mentions that storage
elsewhere and is not a restoration control.

Both generated and native programs pass five cases: creation EMFILE,
restoration EIO, rewind EIO, drain EIO and drain EINTR retry. Every injection
must occur exactly once at the selected storage operation. Failures pin the
ERR status, completed-global value, unchanged scalar and single diagnostic;
the retry pins the complete successful result. This does not claim recovery
from repeated restoration failures or general fatal cleanup faults.

Three independent harness controls reject ineffective injection, injection
at initial binding rather than restoration, and a falsely successful reported
status. The first private ineffective-injection draft used `when=100000`,
which this strace rejects before execution. Its saved stderr explains the
missing trace. The accepted `when=9999` control actually runs and misses the
operation, so the permanent selector assertion is what fails.

## Independent mechanism controls

Three privately compiled runtime mutations are discriminated: swallowing a
callback SetupError as an I/O outcome; letting construction errors escape;
and letting completion errors escape. The last uses the real generated
publication program and calibrated restoration injection.

Four independently compiled consumer mutations also fail their intended
permanent assertions: projecting source I/O errors to 2; letting the enclosing
integer function own anonymous return; keeping raw final newlines; and
dropping the builtin/general operand-capture guard. That guard's assertion
names the precise refusal, so an unrelated unsupported arithmetic form cannot
masquerade as its enforcement.

Two private-control corrections are retained explicitly. The newline mutation
already failed its permanent execution assertion; a secondary private check
wrongly expected `attest:` rather than the actual `attest failed the gate`.
The corrected run reused the same verified compiled mutant. The first
builtin-guard mutation anchor had wrong indentation and matched zero times;
no mutation/build ran. A unique anchor in a fresh private case supplied the
accepted compiled control. No live implementation source was mutated.

The first full admission run found a real introduced regression:
`for key in $(keys map)` was required to have a scalar capture-result fact.
It is structural iteration, not scalar capture. Preflight now consults the
optional selection only to classify actual stdout operands; scalar emission
still requires its selection. The existing collection fixture and full
boundary/corpus runs pass after the repair.

## Platform acceptance and native preservation

The complete corpus is **92 sources, 111 C++ executions and 110 native
comparisons**, with **187 consumer boundary groups**, **95 runtime groups**
and four actual regex-helper I/O controls. Linux GCC and Clang independently
admit and execute their corpora. Supported GNU ASan runs all runtime groups
and replays all 111 generated cases. Linux's existing unsanitized runtime
fault target and the new generated/native capture-fault target pass.
Consumer formatting and strict locked Clippy pass.

The ASan runtime command passed, but its initial follow-on command named a
nonexistent `mk replay` target. The accepted generated result comes from the
existing Python replay subcommand, not that failed whole command.

Actual arm64 macOS 26.5.2, build 25F84, with Apple Clang 21.0.0/libc++ passes
runtime, helper, hand-written and generated execution. A separate corpus was
admitted through the actual Apple regex helper over SSH, not accepted on
Linux and merely replayed on Apple. All 183 transferred source hashes and
1,880 corpus file hashes match their frozen local counterparts; platform,
toolchain and 891 resulting product identities are retained.
Documentation reconciliation changes three live C++ guides, not those
immutable source/corpus snapshots or the validated implementation.

The serialized ordinary native gate passes with
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13774 SKIPS=22`: rows
**8377086-8390859**, 7,016 native and 6,758 C checks, 13,752 passing and
the same 22 existing C skips. The sweep takes 382 seconds; Rust units are
295/27/20. There are no new native identities, retirements or status flips.
Its comparison baseline is the preceding row block, not a commit-hash
self-comparison.

Independent publication checks preserve every preceding ID/status pair and
the exact skip set, all native tools/runtime and three lockfiles, twelve
frozen-before products, and all 183 frozen positive files. Exactly the three
intentional C++ guide edits differ in the live source set. Protected originals
retain their heads, index trees, configuration bytes, thirteen file identities
and native history boundary 7814405.

The inventory and operation/fact/owner omission controls pass. Ten changed
Markdown documents render; 363 local links and one rendered heading-fragment
link resolve. All 264 Rust citation occurrences, 210 unique, resolve in the
fresh index. The twelve-owner dependency graph remains acyclic, completed
owners have no unchecked requirements and the native backlog stays open.

The runtime/capability guides, contributor guidance, DD16, inventory,
coordinator and process/runtime owners now distinguish delivered general
kernel captures from actual buffer transport and other unsupported subforms.
The accepted native exec-in-stdout-capture rejection remains pending;
no transitive consumer analysis is introduced to implement it.

Only the integration branch is published. Native main, the original
experiment checkout and detached reference worktrees remain protected;
no main adoption, new coverage campaign, ARM/QEMU work or cleanup of those
originals belongs to this increment.

Private evidence: session `50f05e21-e838-4197-bd58-4b355f8ff3c5`,
`files/cpp-general-captures-after-bb350491/`. Frozen before/positive sources
and products, successful and rejected controls, native/Linux/Apple logs and
provenance remain separate. Final record, preservation and publication
results are retained there with the normal-hook commit/push evidence.
