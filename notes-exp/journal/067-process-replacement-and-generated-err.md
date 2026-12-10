title: Process replacement and generated ERR failures
date: 2026-12-06

# Process replacement and generated ERR failures

This increment follows `2cb383dd` in DG's authorized
[current-main roadmap](../tasks/cpp-current-main-roadmap.md).
The AI implemented general replacement from JSON9's retained targets and the
coupled generated-ERR operational-error repair. DG settled the one native
discrepancy: **"Keep the C++ behavior, backlog the native fix, and continue."**
The [process owner](../tasks/cpp-process-reader-emission.md) stays open for
general stdout captures and genuine compiler-managed buffer transport.

## Terminal replacement, separately handleable setup

`exec_program` calls the platform's shared argv preparation and `execve` path
without another fork, PATH lookup or shell fallback. Success replaces the
current process and preserves its PID. It works from main, named/integer
functions, EXIT/ERR and named functions in job/stage children. An unused
function containing an admitted exec no longer fails capability admission.

Source argv/NUL errors are terminal status 1; exec syscall failures retain
their actual errno and terminate with 127. Conditions and discard do not make
replacement return. Public `StageContext::exec` keeps its existing
argument-error status 2. The distinction is explicit in the shared platform
call, not hidden in an exception-message test.

The lifecycle keeps the active stage process-locally so separately rendered
functions still publish typed child failures. Argument status is published
alongside origin before errno becomes visible. Reconstructing every argument
error as 2 would lose the source contract. Child completion remains `_exit`;
there is no parent-handler dispatch or inherited-frame unwinding.

The emitter retains argv before entering attached redirects, then evaluates
and applies one target at a time in nested temporary scopes. Failed setup
skips the replacement and all later targets; previous file effects remain.
It does not rebind saved invoker channels. Compatible conditions, negation,
logical handling and return forwarding can consume setup status 1, while
source discard still checks setup. Actual replacement failure is a different,
terminal event.

## The native forwarding discrepancy

The reduced source is:

```sh
fn forward { return exec /bin/echo wrong >missing/file }
ERR { echo "ERR:$?"; exit 31 }
if forward { echo wrong } else { echo "forwarded:$?" }
```

With no `missing` directory, DD74's complete-producer forwarding requires
`forwarded:1`. Native instead enters ERR. The transform retains Return
consumption, but native exec's redirect guard derives its handling flag only
from the condition-instruction classifier. The separately filed
[native owner](../../notes/tasks/bug-return-exec-redirect-setup-aborts.md)
records the cause and still-unmeasured C behavior.

DG directed retaining the C++ answer. The permanent `exec-setup` fixture
asserts the entire C++ continuation, not merely its final status:

```text
handled:1
negated:0
forwarded:1
logical:1
ERR:1
```

Its native expectation deliberately stops after `negated:0` and `ERR:1`.
This is a known native defect, not a new target-language difference or a
passing common-contract comparison. The native compiler is unchanged here.
`exec-argument-order` adds a fifth explicit native-only file-state expectation
for the already-owned ordering repair.

## Generated ERR must not escape into the host

An unhandled command failure inside generated ERR previously escaped `run`
and caused SIGABRT. Replacement's attached setup exposed the same boundary.
The generated callback now wraps its source body in a narrow adapter for
CommandError, SetupError, regex errors and string-capacity errors. It reports
once and requests terminal failure with the appropriate status. Private
terminal/fatal requests remain lifecycle-owned.

There is no ERR re-entry, successful fallback, interrupted-code continuation
or caught helper-chain recovery. DD136 attempts remain unsupported.
Hand-written host ERR callbacks keep their existing escaping-exception API;
the adapter belongs to generated source, not a broad runtime catch.

## Before and independent regression evidence

The matching pre-increment compiler, consumer, header and runtime were frozen
before edits. Nine new replacement fixtures refuse with that consumer.
`err-operation` already translates and actually aborts after `ERR:5`;
its failure is executable old behavior, not a missing-API build error.
Twenty private native/C++ contract comparisons pass with the final code.

Ten permanent source fixtures cover contexts, removed targets, merged output,
ordered/handled/forwarded setup, diagnostics after temporary restoration,
embedded NUL, actual job/stage PIDs, argument ordering and the two ERR routes.
Seven independently compiled runtime mutations fail their focused assertions:
catchable replacement, wrong source argv status, lost stage publication,
lost published argument status, wrong public StageContext status,
replacement escaping ERR, and an extra replacement fork.

Four separately compiled emitter mutations are discriminated too. Moving
redirects before arguments leaves the same status/stdout/stderr but wrongly
truncates `argument.out`. Eager targets fail before an earlier truncation.
An extra ordinary check on a forwarded setup result prematurely enters ERR.
Removing the generated ERR adapter makes both ERR fixtures abort.
Restored-positive runtime/emitter runs pass; no production source was mutated
by this private campaign.

The forwarding control needed two rejected drafts. Its first anchor was
ambiguous with persistent exec. A narrowed draft then made translation fail
because forcing Statement emission lost the required forwarded result. The
accepted control instead adds the erroneous ordinary check while retaining
valid forwarding emission, so generated code compiles and actually fails the
stdout assertion. Both earlier drafts and their logs remain evidence, not
accepted behavioral controls.

One new NUL assertion was initially masked by its own child harness:
`run_child` catches `std::exception`, prints the assertion and exits 1. A
wrong inner handler result could therefore satisfy outer status 1 plus a NUL
substring already printed by the operation. Requiring exactly one diagnostic
line excludes that scaffolding. The source-status mutation fails the tightened
assertion; GCC, Clang, supported ASan and Apple pass its restored counterpart.
The second immutable positive snapshot records only this assertion and its
rebuilt GCC runtime-test executable as changes from the first snapshot.

## Actual platform acceptance

The corpus now has **85 source fixtures, 100 C++ executions and 99 native
comparisons**, with **177 consumer boundary groups**, four real regex-helper
I/O controls and **94 runtime groups**. Linux GCC and Clang independently
admit and execute their corpora. Supported GNU ASan runs the runtime and
replays the GCC corpus. Linux's unsanitized strace fault target, formatting
and strict locked consumer Clippy pass.

The first ASan invocation mixed GCC's libasan with the ambient Homebrew
linker/libc and failed GLIBC linking. The supported `g++ -B/usr/bin` command
selects the intended linker and passes, with no installation or host change.
The failed attempt is retained rather than reported as a passing run.

Actual Apple Clang 21.0.0/libc++ on arm64 macOS 26.5.2 passes the runtime,
helper and hand-written goldens. The final assertion update was transferred
separately and passes there too. A distinct corpus was admitted with the
actual Apple regex helper over SSH, not admitted on Linux and merely replayed
on Apple: 99 native comparisons, 177 boundary groups and all 100 actual Apple
generated executions pass.

All 176 transferred source files match the accepted source manifest byte for
byte, and all 1,735 corpus file identities match the unchanged local corpus
after replay.
Platform/compiler identity, source/update/archive/wrapper provenance and
830 resulting build-file hashes are retained. Original and updated source
transfers remain distinguishable. Subsequent documentation reconciliation
changes three live C++ guides, not the validated implementation or corpus.

## Native preservation and remaining scope

The serialized ordinary gate passes with
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13774 SKIPS=22`: rows
**8363312-8377085**, 7,016 native and 6,758 C checks, 13,752 passing and the
same 22 C skips. The sweep takes 384 seconds; Rust units are 295/27/20.
It introduces no native spec identities, retirements or status flips.
The baseline is the preceding row block, not a commit-hash self-comparison.

Independent publication checks compare all 13,774 ID/status pairs and the
exact skip set with the prior accepted block. All 191 frozen positive files
and 188 unchanged live files match; the three guide edits are explicit
exceptions, not rewritten snapshot expectations. Native compiler, runtime,
helpers and all three locks match the pre-increment baseline. The protected
originals retain their heads, index trees, configuration bytes, thirteen
file identities and native history boundary 7814405.

The inventory passes its operation/fact/owner omission controls. Thirteen
changed Markdown documents render; 374 local links and the one rendered
heading-fragment link resolve. All 264 Rust citation occurrences (210 unique)
resolve in the fresh index, and the twelve-owner dependency graph is acyclic.
Completed owners have no unchecked requirements; the native backlog remains
open. These checks do not certify unimplemented language families.

Runtime/capability guides, DD14/DD15/DD16, the inventory, coordinator and
process/runtime owners now distinguish delivered replacement and child
ownership from remaining general captures, buffer transport, selectors,
signals, self-tail calls, ERR attempts and other refused subforms.
The native exec-in-stdout-capture rejection is accepted but still pending;
this increment does not claim to implement it. Direct integer-value calls
are not stdout captures.

Only the integration branch is published. Native main, the original experiment
checkout and the detached reference worktrees remain protected. No new
coverage campaign, ARM/QEMU work, main adoption or cleanup of those originals
is part of this delivery.

Private evidence: session `50f05e21-e838-4197-bd58-4b355f8ff3c5`,
`files/cpp-process-replacement-after-2cb383dd/`. Its immutable before and two
positive snapshots, contract results, control drafts/final results, platform
corpora/logs and provenance preserve the distinction between observations,
failed controls and accepted evidence. Publication and preservation records
are added there after the ordinary hooks and push.
