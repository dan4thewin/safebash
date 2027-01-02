title: "Generate process, reader, capture, and job control with shared ownership"
status: done
outcome: pushed
priority: P2
depends:
  - cpp-first-generated-slice
gates:
  - "generated pipelines/readers preserve streaming, stage outcomes, and lexical cleanup"
  - "jobs, public wait, replacing exec, and persistent descriptors retain current-main semantics"
  - "capture transport preserves the producer's acquisition and result classification"
  - "unsupported process forms are removed from the capability refusals only with execution proof"
original-path: "notes-exp/tasks/cpp-process-reader-emission.md"

**Adoption context (2026-12-17).** This task keeps its recorded disposition
and owns the same component work in `notes/tasks/`. [Journal 724](../journal/724-cpp-main-adoption.md)
records main integration and successful IR10 acceptance. Measurements
below are historical, not renewed acceptance. [DD139](../decisions/DD139-capture-single-producer.md)
supersedes anonymous-capture requirements; its isolated `$(exec f)` ~~remains
pending under capture-exec-fork~~ is native since
[capture-exec-fork](capture-exec-fork.md) (journal 725). JSON11 lists it in
`isolated_captures`; the C++ consumer refuses it until
[cpp-language-completion](cpp-language-completion.md) delivers it.

This owner combines the missing process runtime mechanisms and their
consumer mapping. It takes over the corresponding unchecked items in the
[runtime roadmap](cpp-transpiler-runtime-before-ir.md); it does not wait
for unrelated formatting/path helpers.

DG settled pipeline aggregation on 2026-12-04: align our C++ runtime with
native's first failing stage in source order, not the former rightmost
choice or the largest numeric status. That increment kept all stage outcomes
and first setup-error precedence, narrowed to parent errors by the marked-stage
extension below. The shared runtime selector and existing assertions implement
that initial choice; [journal 724.058](../journal/724.058-first-failure-pipeline-alignment.md)
records the prerequisite. This does not by itself complete generated
pipeline support.

DG also clarified that parent setup failure skips still-pending pipeline
actions as an optimization, not a guarantee that no stage or consumer has
run. Generated evaluation must remain concurrent; a synchronous exec
confirmation cannot hold up stages or readers that evaluation depends on.
Preserve typed child setup errors and completed effects rather than
introducing a new preflight contract.

The subsequent stage-mark decision is also settled: DG approved allowing
discard/negation to handle recoverable child exec/redirect failures while
retaining their typed raw errors. Parent setup/cleanup failures remain
outside those marks. Keep the failed-exec errno diagnostic and native
status-127 projection, without flattening errors into ordinary exits or
changing unrelated setup-error projections. Argument/body checks and fatal
fork handling are unchanged. [DD#140.03](../decisions/DD140.03-external-pipeline-outcomes.md)
is the current authority. The implementation and independent controls are
delivered below, including attached-stage redirect emission.

## Delivered ownership prerequisite

Public runtime `wait_child` and private completion now share one kernel-reap
path. Existing process-local `Child` objects retain a successful public reap's
terminal status without allocation. Private completion uses it; another
public wait does not replay it. Raw exit zero, signals, nested/multi-stage
owners, unwinding, and forked-cache isolation are pinned.
[Journal 724.059](../journal/724.059-shared-child-wait-ownership.md) records the
implementation and independent regression controls.

This library API returns the actual PID plus a typed exit/signal/error;
it has no source latches or implicit status check. Public EINTR is returned
immediately, while private ownership waits retry. Explicit signed selectors
have POSIX `waitpid` semantics and must fit `pid_t`. Current native still
collapses nonpositive selectors to wait-any. Generated source waiting must
explicitly account for that implementation boundary and DD126's selector
rule; do not silently truncate or impose a positivity-only restriction.

The ordinary background form was measured against both integration and
protected-main compilers: one external job still uses a wrapper and two
forks, with `$!`/`wait` naming that wrapper and its outcome retained.
Explicit `exec cmd &` uses one fork and names the actual command, with no
wrapper completion diagnostic. The accepted
[direct-exec default and redundant-exec refusal](background-external-direct-exec.md)
remain pending native policy and must ship together; they are not current
behavior to assume from DD55's desired contract.

## Delivered concurrent-stage increment

Unmarked external, echo/write/no-op and void/status function pipelines now
emit source-shaped `Stage` callbacks. Argument/body evaluation stays inside
the isolated child after plumbing; an external stage execs directly without
a wrapper fork. The runtime launches callbacks and parent consumption
concurrently, retains typed setup failures and all outcomes, and closes
parent endpoints before waiting. Inherited private descriptors are closed
and their owners invalidated; inherited readers and parent handlers cannot
be adopted by a generated child.

Direct scalar declaration/assignment pipeline captures use that machinery
with the producer's retained kernel-backed acquisition. Raw bytes/status
remain separate; the source adapter strips trailing newlines, and ordinary
checking precedes publication.

The consumer also accepts the producer's existing negative reader-site
handles and temporary predicate bindings without checked-type rows.
Neither correction fabricates a type/descriptor or admits reader emission.

[Journal 724.060](../journal/724.060-concurrent-generated-stages.md) records 80 runtime
groups, 23 generated sources/26 executions, 25 native common-contract
comparisons, 103 boundary groups, independent runtime/emitter/metadata controls,
and Linux GCC/Clang, GNU ASan and actual Apple acceptance. Those figures
describe the unmarked increment, not the subsequent extension below.

## Delivered stage marks

Per-stage discard/negation now changes only each contribution, retaining
raw exits, signals and typed child errors. Shared selection keeps the first
effective failure in source order and gives parent setup/cleanup errors
precedence outside marks. Failed exec retains errno, projects to 127 and
reports from a generated child even when handled. Child errors no longer
prevent later launches or consumption. Marks never skip stage evaluation
or remove argument/body checks.

[Journal 724.061](../journal/724.061-generated-stage-marks.md) records eight new
source fixtures, 34 generated executions, 33 native common-contract
comparisons, 111 boundary groups and eight compiled mechanism controls.
Linux GCC/Clang, GNU ASan and actual Apple acceptance pass; the native
preservation gate retains all 13,774 identities/statuses.

## Delivered attached-stage redirects

The initial JSON8 delivery retained source-joined stage timing and per-target
parent-snapshot flags from native preparation, and translated those choices.
The arguments-first increment below supersedes that C++ ordering implementation
under DG's explicit ruling. JSON9 keeps the native observations, including
selective snapshots and consistent repeated visits, but C++ no longer uses
them to select evaluation placement.

`StageContext::redirect` publishes quiet typed redirect failures with errno
and public status 2. Stage marks consume only that outcome; target/argument
evaluation and body checks remain outside the setup catch. Failed exec retains
its distinct status-127 diagnostic.

Literal String scalar/cell `:-` in word contexts supports the required target
forms, including empty fallbacks and counted NUL data. Other modifiers,
integer defaults, arithmetic String conversion and operand captures remain
explicit refusals. The independently observed native
[quoted integer-cell target refusal](bug-quoted-int-cell-redirect-target.md)
has its own repair owner, not a C++ target-difference exemption.

[Journal 724.062](../journal/724.062-generated-stage-redirects.md) records nine new
fixtures, 40 sources/43 generated executions, 42 native comparisons,
130 boundary groups, 81 runtime groups and eight compiled mechanism controls.
Linux GCC/Clang, GNU ASan and actual Apple admission/execution pass.

## Delivered parent readers and transfers

The consumer now emits standalone stdin/value readers and parent streaming
pipeline readers from retained input/ownership facts. Input observations join the
actual ordinary/slot target reference; native launch sites require their own
normal completion, even when several lowerings share one source node.
Repeated verdict joins must agree. Orphan completions from discarded native
loop probes are not invented launches.

Status-returning functions preserve numeric status and Boolean truth
separately: reader EOF can be false with status zero. Explicit pending
return/break/continue carries the retained destination across nested
callbacks. Close/wait and producer checking precede resumed transfers;
C-for continue executes its destination's update once. Explicit exit/fail
keeps terminal unwinding rather than becoming an ordinary pending return.

Nested readers restore the enclosing buffered input. Helper calls use their
retained stdin choice, not whichever pipe surrounds the call. Redirected
readers temporarily suspend lexical pipeline input. Complete bulk batches
append to ordinary arrays or publish after scratch expiry, and bulk reads
inside a callback retain prefetched bytes. Standalone borrowed-fd `readline`
consumes exactly one record without read-ahead; I/O/allocation failures
preserve the old scalar.

Inspectable redirect setup is separate from the callback/body exception
boundary. The generated adapter matches native's status-1 projection for
fd-backed bulk-read failures and unhandled attached-reader setup failures,
including the discarded reader form. Handled setup failure is false/status 1.
Generic runtime SetupError and stage redirects retain status 2; exec retains
127. This does not implement pending general recoverable-file policy.

[Journal 724.063](../journal/724.063-generated-parent-readers.md) records ten new
fixtures, 50 sources/53 generated executions, 52 native comparisons,
139 boundary groups, 83 runtime groups and ten compiled mechanism controls.
Linux GCC/Clang, GNU ASan and actual Apple acceptance pass. The initial Apple
execution exposed Linux-only fixture paths, corrected in four authored
sources and regenerated normally; the original failure and control freezes
remain distinct from the final portable corpora.

Two native findings retain separate repair owners: [value-read attached
literal redirects panic](../../notes/tasks/bug-read-value-literal-redirect-ice.md),
and [scalar readline conflates read errors with EOF](bug-readline-error-reported-as-eof.md).
Neither is an intentional C++ difference or a claimed native repair.

## Delivered jobs and wait latches

`spawn` now launches an unjoined `Stage` callback and returns its PID, without
a completion owner or implicit wait at main completion. It reuses the child
descriptor/reader invalidation and terminal boundary; no inherited parent
handler runs. Fork failures retain fatal routing. Unjoined jobs report their
own unhandled setup errors because there is no pipeline completion owner.

The consumer retains the enclosing lexical function input context while
clearing parent loop/reader/return destinations. Positionals, locals and
collection slots remain accessible in the copied process. The child's
physical last-child PID is the pre-fork one, not zero or its new PID.
Frontend latch permissions remain authoritative.

Source wait returns an integer PID and updates a separate outcome latch;
ordinary command status is unchanged. Word and arithmetic forms consume
retained operation facts. Omitted/nonpositive selectors deliberately map to
current native wait-any behavior, while positive operands keep the runtime's
range check. Public waits can reap a reader producer without losing its
private completion or replaying it on another public wait.

The bounded `exec` route now uses JSON9's retained resolved absolute, NUL-free
command target, emitted directly in a job callback without attached redirects.
Authored bare names use the producer's resolved external path. It replaces
that child. Ordinary external jobs still retain native's wrapper PID.
Other command-bearing exec forms, including replacement in separately
rendered functions or handlers, remained refusals in that increment.
The general-replacement delivery below supersedes that admission limit.
Fd-only exec is delivered by the subsequent increment below. The pending
native direct-exec default/refusal package remains separate.

A coupled generated-source mismatch is also repaired: ordinary temporary
redirect setup/restoration now projects to status 1, not generic status 2.
The callback runs outside that catch. Generic runtime/public stage setup
errors remain 2 and failed exec remains 127.

[Journal 724.064](../journal/724.064-generated-jobs-and-wait-latches.md) records nine
new fixtures, 59 sources/62 generated executions, 61 native comparisons,
148 boundary groups, 86 runtime groups and eight compiled mechanism controls.
Linux GCC/Clang, GNU ASan, actual Apple admission/execution and the Linux fault
target pass. The native preservation gate retains all 13,774 identities/statuses.
Independent native [PID truncation](bug-wait-pid-selector-truncation.md)
and [handling-branch latch loss](bug-handling-branch-drops-latch.md)
remain backlogged, not copied or silently repaired here.

## Delivered close and persistent descriptor transaction

Source `close` now uses the retained literal descriptor inventory and preserves
checked, conditional, discarded and status-forwarded results. It returns 0/1
without changing saved invoker channels. Empty exec succeeds without rebinding.

Fd-only exec snapshots the whole destination set, applies the ordered list,
atomically replaces all three invoker-channel snapshots and only then commits
descriptor bindings. Failure restores prior bindings, flags and closed state;
earlier file effects remain and later redirects do not run. Temporary scopes
restore their own descriptors without undoing invoker rebinding. Diagnostics,
EXIT/ERR and final driver cleanup use the new snapshots.

The generated setup adapter preserves native status 1 and checks even
`- exec` setup; conditions and negation can handle failure. This does not
implement pending general file recovery. The initial delivery prepared
non-executing targets before submitting the list; the lazy-target extension
below preserves the transaction while adding admitted executing targets.

[Journal 724.065](../journal/724.065-persistent-descriptors.md) records seven new
fixtures, 66 sources/69 generated executions, 68 native comparisons,
157 boundary groups, 90 runtime groups and eleven compiled mechanism controls.
Linux GCC/Clang, GNU ASan, actual Apple admission/execution and the Linux fault
target pass. The independent final-cleanup mutation exposed a gap in the
initial assertion; the corrected normal-completion case now detects it.

## Delivered arguments-first ordering and resolved exec targets

DG directed **"Apply the settled arguments-first rule consistently in C++;
backlog later"**. Every admitted ordinary command, stage, function call and
reader retains its arguments before attached targets. Each target is then
evaluated immediately before applying its redirect, with no later work after
failure. Stage evaluation remains in the child after plumbing. Native timing
rows stay schema-checked observations, not translation inputs; no ordinary
timing table is added.

Lazy persistent `RedirectStep` callbacks declare destinations so the runtime
can snapshot all of them before effects. Callback evaluation stays outside
the setup catch; an operand exception rolls descriptors back but cannot become
a handled setup failure. Returned destinations must match their declarations.
Successful completion alone commits descriptors and invoker snapshots;
earlier file effects remain on failure. Arithmetic targets are admitted
within the existing expression capability limits; general captures/slurps
are not newly supported.

JSON9 retains `native_lowering.exec_targets` after actual exec-target
resolution, joined to source identity and deduplicated across equal visits.
Bare names resolve externally; slash-containing paths remain verbatim.
The bounded direct-job replacement requires an absolute NUL-free retained
path, without resolving it again. That delivery closed the target-handoff
prerequisite; the general-replacement increment below uses it.

[Journal 724.066](../journal/724.066-ordered-redirects-and-exec-targets.md) records
75 sources, 78 C++ executions, 77 native comparisons, 169 boundary groups,
92 runtime groups and nine compiled mechanism controls. Linux GCC/Clang,
supported GNU ASan, actual Apple admission/execution and Linux fault checks
pass. Four explicit native-only file expectations expose its pending ordering
repair; the existing [native owner](q-stage-capture-redirect-order.md)
now includes ordinary partial-lifting failures. The value-read redirect owner
also records nonliteral but non-executing targets reaching the same SplitValue
invariant. Neither native defect is repaired or canonized here. (Journal 758
landed the native ordering repair; those programs now agree natively, and the
native-only expectations, `NATIVE_FILES` in `sash-cpp/tests/generated.py`,
were removed.)

## Delivered general process replacement

`exec_program` replaces the current process without another fork, including
main, named/integer functions, EXIT/ERR and named functions in job/stage
children. Success preserves the actual PID and never returns. Source argv/NUL
errors are terminal status 1; exec syscall failures retain errno and terminate
with 127. A condition or discard cannot turn either into a returning result.
Public `StageContext::exec` keeps argument-error status 2. Process-local stage
state preserves typed error publication through separately rendered calls.

Attached redirects use temporary nested scopes, not persistent invoker
rebinding. Arguments precede sequential target evaluation/application.
Recoverable setup failure returns status 1 to compatible condition, negation,
logical and forwarding consumers; ~~source discard still checks it~~
source discard drops it (DD#130, journal 751). Earlier
file effects remain and later targets/body work do not run.
Native's forwarded attached-exec setup incorrectly enters ERR instead of
returning 1. DG directed **"Keep the C++ behavior, backlog the native fix,
and continue."** The [native owner](bug-return-exec-redirect-setup-aborts.md)
records the reduced case and boundary; the corpus explicitly pins both results.

A coupled generated-ERR mismatch is repaired with a narrow source adapter.
Uncaught CommandError, SetupError, regex and string-capacity errors report
once and terminate, rather than escape into `main` and abort with SIGABRT.
There is no ERR re-entry, interrupted-code continuation or best-effort
recovery. Hand-written host ERR callbacks keep their separate exception
contract; ERR attempt support remains open.

[Journal 724.067](../journal/724.067-process-replacement-and-generated-err.md) records
ten new fixtures, 85 sources/100 C++ executions/99 native comparisons,
177 boundary groups, 94 runtime groups and eleven compiled mechanism
controls. GCC, Clang, supported GNU ASan, actual Apple admission/execution
and Linux fault checks pass. The fifth ordering file difference is
`exec-argument-order`; `exec-setup` separately records the native forwarding
defect. The strengthened NUL assertion also rejects a child-assertion failure
that previously could masquerade as the expected status 1.

## Delivered general capture support

The [general capture increment](../journal/724.068-general-kernel-captures.md)
delivers same-process kernel-backed stdout bodies at direct scalar declaration
and unindexed assignment RHSs. It includes structured/nested bodies, sole
redirected commands, repeated private entry, body-local loops/readers, bare
returns and compatible void forwarding, enclosing lexical arguments/slots,
and explicitly waited background writers. Outer loop/reader/return destinations
cannot leak into the anonymous body.

Only completed capture bytes publish the receiving scalar; completed global
mutations are not rolled back. Raw runtime bytes retain NUL/CR/final LF, and
the source adapter strips only trailing LF. `try_capture_stdout` returns
construction/completion I/O errors without swallowing callback exceptions;
only those returned errors project to source status 1.

That increment's seven fixtures added eleven executions per backend. Its corpus was
92 sources/111 C++ executions/110 native comparisons, 187 boundary groups and
95 runtime groups. GCC, Clang, supported GNU ASan and actual Apple target-engine
admission/execution pass. Five calibrated capture faults pass against generated
and native binaries; seven compiled mechanism controls and three fault-harness
negative controls discriminate the relevant failures.

The capture-local `$!` false refusal remains with the native
[nested-body latch owner](bug-sb5012-sb5094-nested-body-flow.md);
the job fixture uses explicit wait-any, not a claim that the producer is fixed.
Result-bearing anonymous returns/forwarding remain unsupported; operand and
named-predicate condition support are delivered below.
Structural map-key iteration is not a scalar
capture and correctly needs no selected scalar-result fact.

The [buffer increment](../journal/724.069-compiler-managed-buffer-captures.md)
adds actual memory capture selected mechanically from the retained
`buffer_eligible` acquisition fact. Runtime fd-1 writes append counted bytes
without capture descriptors or stdout rebinding. Kernel nesting suspends that
route through restoration; generated stages/jobs detach inherited buffer
state, while parent-reader callbacks retain their parent's destination.
Existing private-entry, lexical isolation and complete-publication rules apply
unchanged. Buffer eligibility is still frontend-owned, not a new consumer walk.

Five fixtures added eight executions: that increment's complete corpus was
97 sources/119 C++ executions/118 native comparisons, 193 boundary groups
and 98 runtime groups. Linux GCC/Clang, supported GNU ASan and actual
Apple target-engine admission/execution pass. Five compiled runtime mutations
and a compiled kernel-for-buffer consumer substitution fail their permanent
assertions. The Linux fault target proves the actual generated and native
buffer programs make no memfd calls under armed capture-storage failure.
The coupled native/C single-echo fix uses ordinary anonymous-body completion;
four new dual-mode specs fail before and under its compiled reversion.

The [operand increment](../journal/724.070-ordered-operand-captures.md) removes
the binding-RHS-only admission guard without changing runtime transport,
checked facts or the JSON schema. Existing owning temporaries retain earlier
word values across later capture effects, and test/dispatch alternatives
remain lazy. Admitted function/intrinsic values keep their selected result
kind; stdout bodies keep their retained buffer/kernel route and lexical
isolation. An outer condition/discard does not catch operand/body failures.
Only complete scalar/cell/collection RHSs publish; completed global effects
are not rolled back.

Five fixtures added eleven execution routes: that increment's corpus had
102 sources/130 C++ executions/129 native comparisons, 194 boundary groups
and the unchanged 98 runtime groups. Final portable sources pass GCC, Clang,
supported GNU ASan and actual Apple target-engine admission/execution.
Four independently compiled controls fail permanent assertions for reversed
arguments, eager test junctions, unchecked kernel outcomes and early scalar
publication. Native's different word-order output is asserted separately,
not normalized or copied; its repair remains backlogged. The ordinary
13,782-check gate preserves every preceding identity/status with no additions.

The [predicate increment](../journal/724.071-predicate-capture-conditions.md) admits
single-producer named-predicate capture conditions through the existing
buffer/kernel body paths. It retains captured bytes, actual Boolean truth and
full signed numeric status independently, including false-with-zero reader
EOF through forwarding. Both true and false completion publish this attempt's
bytes, including empty output; interrupted body/operand/setup/terminal paths
preserve the old receiving scalar and already-completed global effects.
The redirect-result increment below supersedes that setup assertion:
handled attached setup/restoration is a completed false result, not an
interrupted capture.
Generic redirected conditions retain their result outside descriptor callbacks,
and named calls prepare canonical scalar/collection arguments before redirects.
The coupled `until` repair uses the shared condition-negation projection,
matching native's established `while ! COND` contract.

Six fixtures add ten routes: that cohort has 108 sources/140 C++
executions/139 native comparisons and 200 boundary groups, with 98 runtime
groups and four helper I/O cases. Final sources pass GCC, Clang, independently
generated GNU ASan and actual Apple target-engine admission/execution.
Six compiled mechanisms fail nine permanent assertions: deriving truth from
numeric zero, narrowing full status, conflating redirected truth with zero
status, early publication on four interrupted routes, omitting until's status
projection, and losing a redirected true result. The old consumer refuses
all six final fixtures at its general-capture-condition barrier.
Native's differing redirected-argument output has its own explicit expectation;
the ordering repair remains open. The native gate preserves all preceding
13,782 identities/statuses and the same 22 skips.

## Delivered ordinary file slurps

Ordinary checked `$(<file)` now emits through the public in-process
`sash::read_file` API. The filename is evaluated once into owned storage;
admitted integer filenames are rendered rather than newly rejected.
A shared counted drain preserves every raw byte, explicit successful close
precedes return, and the source adapter strips only trailing LF. File-I/O
errors project to source status 1 without catching operand/allocation errors,
publishing partial data or manufacturing a command status.

The coupled native runtime repair rejects filename NUL before C-string
conversion can open its prefix. Literal and acquired/attested paths fail
the frozen-before and exact guard-reversion controls in both native/C modes.
The native gate adds only those four mode IDs and preserves all 13,782
preceding statuses, including the same 22 skips.

[Journal 724.072](../journal/724.072-ordinary-file-slurps.md) records three new
fixtures/nine routes, 111 total sources, 149 C++ executions, 148 native
comparisons, 202 boundary groups and 100 runtime groups on GCC, Clang,
independent GNU ASan and actual Apple. Five runtime and three consumer
mutations fail permanent assertions; seven calibrated file-I/O faults retain
precise completion/publication evidence. A ninth proposed mutation stayed
green because consumer read errors throw before returning any pipeline
capture. Its unreachable assertion was removed, not used to justify a
public API change. The corrected runtime test source was recompiled and run
on all four platforms; unchanged producer/runtime/generated campaigns remain
the same accepted cohort.

## Delivered redirected results and completion failures

[Journal 724.073](../journal/724.073-redirected-results.md) extends generic temporary
redirects to legal discard and compatible void/status/int forwarding around
external, named, echo/write/no-op commands. Owning result temporaries survive
descriptor callbacks and preserve full signed integers and independent
status/truth, including reader EOF false with numeric zero. Canonical typed
collection arguments and arguments-first target ordering remain.

Conditions and status forwarding handle returned attached-redirect failures
as false/status 1. A restoration error can follow a completed body, so it
must replace any saved success without rolling back completed global or I/O
effects. The runtime callback remains outside setup/restoration catches:
operand/body errors and terminal transfers never become handled redirects.
~~Discard and void/int forwarding keep checked setup; no fabricated integer or
pending general file-recovery policy is introduced.~~ Void/int forwarding keeps
checked setup and discard drops it (DD#130, journal 751); no fabricated
integer is introduced.

DD88's existing named-predicate rule also applies to attached redirects:
failed setup completes false and publishes empty output, not the previous
scalar. Capture construction/completion I/O remains an independent publication
barrier. Native's ERR/old-target result is recorded with the
[file-failure owner](recoverable-file-failures.md).
The [external/exec return owner](bug-return-exec-redirect-setup-aborts.md)
now includes the ordinary-external failure measured in both native/C, with a
working named-predicate forwarding control. Direct redirected integer captures
still fail producer SB4075 under their
[existing owner](bug-int-capture-redirect-switches-kind.md);
forwarding inside a named function is a distinct supported form.

Four new fixtures add thirteen executions. The complete cohort has 115 sources,
162 generated executions, 161 native comparisons, 206 boundary groups and the
unchanged 100 runtime groups/four helper I/O cases. Fresh GCC, Clang,
independently generated GNU ASan and actual Apple admission/execution pass.
Four frozen-before capability refusals, the old captured-setup runtime failure
and six independently compiled mutation mechanisms fail permanent assertions.
Actual calibrated restoration EIO covers both condition and forwarding;
the fail-fast negative control observes the condition route only.
The ordinary native gate preserves all 13,786 prior identities/statuses and
the same 22 skips.

## Delivered shared status-producer forwarding

[Journal 724.074](../journal/724.074-status-producer-forwarding.md) completes the
consumer's condition-to-return path for admitted tests, arithmetic predicates,
negation, lazy logical lists and capture conditions inside checked status
functions. It reuses condition emission rather than inferring another result
kind or duplicating handling logic. An owning `SourceStatus` retains full
numeric status and actual truth before redirect/reader cleanup.

EOF is false but does not necessarily have numeric zero: it can preserve a
preceding command's nonzero status. Lazy tails, capture publication, once-only
effects and operand/body barriers retain their condition semantics. Explicit
numeric returns and void/int forwarding keep their existing paths.
Logical forwarding outside a status body now refuses, including anonymous
captures; the previous admission silently lost that result.

Three fixtures add five executions: the complete corpus has 118 sources,
167 generated executions, 166 native comparisons and 210 consumer boundary
groups. Four independently compiled mutations pin truth/status separation,
full signed status, lazy tails and the anonymous refusal. Frozen-before
normal/check-only controls expose all three former capability gaps and the
false anonymous admission.

Full Linux GCC, Clang and independent GNU ASan campaigns pass; after correcting
authored external paths, all four affected routes are regenerated and pass
native and all three Linux C++ configurations. Fresh complete actual-Apple
target admission/execution uses the final sources. Runtime groups remain 100,
helper I/O cases four, and the unsanitized runtime/generated fault targets pass.
The native gate again preserves all 13,786 preceding identities/statuses and
22 skips. No native source, runtime API or JSON schema changes.

## Sole parent-reader captures and completion

[Journal 724.075](../journal/724.075-sole-reader-pipeline-captures.md) repairs the
remaining sole-pipeline capture shortcut. A retained parent-reader pipeline
now uses the existing stdout-body emitter, just like a pipeline inside a
larger capture body; only its producers become child stages. Parent global
updates, empty completion, discarded producer status, early break and bare
anonymous return survive the normal reader cleanup and capture publication.
The existing negated/direct-value pipeline guard still precedes this dispatch.

The final-source corpus has 119 sources, 168 generated executions, 167 native
comparisons and 211 consumer boundary groups. Linux GCC/Clang, independent
GNU ASan and fresh actual-Apple target admission/execution pass. Frozen-before
and independently compiled reversion consumers reject the same final fixture
in normal and check-only modes while native executes its expected result.
Both negative controls stop at the first pipeline; these are not five
independent negative cases. The native gate preserves the preceding 13,786
identities/statuses, including the same 22 skips.

The capture/result reconciliation below retains this owner's bounded
closeout and updates its remaining owners for DD139:

| Remaining form | Disposition and existing owner |
|---|---|
| Explicit or forwarded anonymous status results | Retired by DD139's single-producer rule; [anonymous status returns](reject-anonymous-capture-status-returns.md) is superseded, not a pending C++ feature. No result is invented or silently dropped. |
| Direct slurp conditions | Producer refusal and the pending [recoverable-file contract](recoverable-file-failures.md); ordinary checked slurps are delivered. |
| Direct redirected integer captures | The native [capture-kind defect](bug-int-capture-redirect-switches-kind.md) remains distinct from delivered named redirected integer forwarding. |
| Inner-negated, multi-statement and reader-loop capture conditions | The historical spellings were SB4025 refusals. DD139 now excludes lists and reader loops from a capture producer; reader pipelines belong in named functions. Supported stage marks do not admit an anonymous body. |
| Redirects around non-output builtins or compound statements | The reviewed spellings are producer SB4046/SB4021 refusals. The manifest still refuses unimplemented forms rather than extrapolating from supported commands. |
| Relative exec targets, cwd mutation, self-tail calls, remaining values/modifiers/collections/tests/attests | Already assigned to [language completion](cpp-language-completion.md), including the inventory's process-local and redirect entries. Their limits remain explicit; this closeout does not move their ownership. |
| Selectors, source/runtime signals and ERR attempts | The [remaining runtime](cpp-transpiler-runtime-before-ir.md), [signal owner](ir-signal-plan-export.md) and [language completion](cpp-language-completion.md) retain their distinct work. |

This closes the bounded process/reader owner, not the whole language.
Its execution and cleanup semantics are ready for source/runtime signal work;
signal capability stays unavailable until its own delivery and placement
regressions pass.

## Delivery checklist

- [x] Emit ordinary external and eligible builtin/function stages with the
  source stage's process boundary. Keep argument/setup/body/result handling
  distinct, including per-stage negation/discard and aggregate status.
- [x] Preserve separate setup/cleanup failures and stage outcomes for these
  admitted pipelines. Follow
  the current failure taxonomy, not an assumption that all setup errors
  are catchable or all nonzero statuses are fatal.
- [x] Emit attached-stage redirects with DG's arguments-first rule,
  ordered application, source-FD reservations and retained child errors.
- [x] Emit parent-side streaming readers using explicit owned fd/child
  regions. Start producers, consume concurrently, close before waiting.
  Cover nesting, early EOF, false conditions, break, counted continue,
  return, terminal transfer, and failing cleanup.
- [x] Preserve lexical reader ownership across admitted functions, redirects
  and forked children. A child never adopts the parent's pending children or
  invokes its handlers. Under DD139, captured named functions retain their own
  reader contexts; the capture itself introduces none.
- [x] Integrate public wait/status latches with reader completion and jobs
  without double reaping or inventing statuses for unstarted processes.
  Use the measured current-main background-exec/PID contract above, not
  historical pairs or an unimplemented pending policy.
- [x] Emit close and fd-only exec with source-FD inventory,
  whole-list rollback, atomic invoker rebinding and current result handling.
- [x] Admit supported executing persistent targets through lazy evaluation,
  preserving operand/setup separation and sequential application.
- [x] Retain resolved exec targets at the producer handoff and use them for
  bounded direct-job replacement, including authored bare target names.
- [x] Emit general process replacement from those retained targets,
  sharing argv/NUL preparation and terminal status-127 failures. Preserve
  frontend placement, consumer capture limits and process-owned handlers.
  Direct integer-value calls are not stdout captures. Native's accepted
  [exec-in-stdout-capture owner](q-exec-in-capture.md) retains DD139 rule 7's
  transitive refusal in ordinary captured functions. The distinct isolated
  `$(exec f)` ~~remains pending under capture-exec-fork~~ is native since
  [capture-exec-fork](capture-exec-fork.md) (journal 725); the consumer
  refuses JSON11's `isolated_captures`, and
  [language completion](cpp-language-completion.md) owns its C++ delivery.
- [x] Support kernel-backed stdout producers, including nested/later writers
  and terminal exits, with source-correct completion and publication.
  Preserve raw capture bytes versus source trailing-newline treatment.
- [x] Implement a real compiler-managed buffer path before admitting a
  capture that the shared producer classifies as a clean buffer copy.
  Memfd/file/pipe reads are kernel acquisitions even when all writers are
  generated C++; neither writer identity nor a pathname makes them clean.
- [x] Keep admitted source functions/control flow visible, with narrow ownership
  scopes and explicit transfer results where needed. No hidden interpreter
  or eager spool substituted for a streaming reader.
- [x] Complete otherwise-legal capture operands in supported word positions,
  retaining source-order owned values, lazy reachability, selected result kinds,
  body checks, lexical ownership and complete publication.
- [x] Emit eligible single-producer named-predicate capture conditions,
  retaining bytes, full status and actual truth separately through forwarding
  and redirects. Publish completed true/false attempts, not interrupted ones.
- [x] Emit ordinary checked file slurps, preserving byte/newline treatment,
  filename evaluation, taint and complete publication. Direct slurp conditions
  retain the native [recoverable-file owner](recoverable-file-failures.md).
- [x] Emit generic redirected discard and compatible forwarding, retaining
  void/status/int kinds, full status/truth and results across restoration.
  Handle attached condition/status failures without catching operands/bodies
  or erasing completed effects; preserve independent capture publication.
- [x] Forward admitted tests, arithmetic predicates, negation, lazy lists and
  capture conditions through the existing status-function condition path.
  Preserve both result channels and refuse anonymous logical result loss.
- [x] Complete remaining capture/result mappings within the admitted surface.
  The former sole parent-reader captures now require named producers under
  DD139. Reconcile producer refusals, pending
  native policy and existing language-completion limits explicitly above;
  neither transport alone nor an invented anonymous result closes this owner.

Coordinate ordinary/scratch filler publication with the common runtime
alignment primitive, and use the actual checked source binder types.
The source/fact and JSON owners retain the shared compiler analyses.
Do not adopt other pending-native policies implicitly; the explicit DD#140.16
arguments-first ruling is the selected exception. Classify discrepancies
through the baseline inventory.

Generated tests must include a handshake that fails under eager spooling,
large output, early closure/SIGPIPE, nested scopes, source/private fd
collisions, partial launch, public wait before reader finish, and actual
fault injection at verified operations. Preserve the no-automatic-force-kill
rule and bound the test harness instead of changing program semantics.

This owner exposes the execution/cleanup semantics needed by the
[signal owner](ir-signal-plan-export.md). They are library behavior to reuse,
not a requirement to replay native poll placement. Regex and ERR call-attempt
admission retain their owners.
