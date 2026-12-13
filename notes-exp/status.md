title: C++ transpiler status
modified: 2026-12-13

# Current status

## Focus

**Readable-oracle rehabilitation is the current priority.** DG's actual
22-line example became 358 C++ lines, including a 190-line generic preamble
and 70 numbered temporaries. The [rehabilitation coordinator](tasks/cpp-readable-oracle-output.md)
now owns shared support packaging, source names, expression-first emission,
natural control flow and actual generated-output acceptance. Both portable
execution and the human-comprehensible oracle are requirements.
Further capability expansion is paused. The
[shared-support increment](journal/096-readable-oracle-rehabilitation.md)
and [source-name increment](journal/097-readable-source-names.md) are complete:
generated programs include `sash/source.hpp` rather than copying the adapters,
and ordinary names/underscores survive with collision-safe lexical allocation.
The [expression-first increment](journal/098-expression-first-emission.md)
is also complete: ordinary composition and fixed argument lists render
directly, with selective snapshots/sequencing for effects, checked failures
and lazy alternatives. The
[structured-control increment](journal/099-structured-control-emission.md)
is complete: ordinary signatures, conditions and while/until/C-for headers
are recognizable C++, with direct transfers where lexical C++ scopes permit
them. Counted destinations and reader cleanup retain explicit routing.
The fresh 158-fixture Linux campaign preserves behavior. All implementation
prerequisites are complete; integrated readability acceptance remains open
and is the next rehabilitation task.

[Journal 100](journal/100-readable-cpp-before-and-after.md) shows one inert
14-line source program and both complete default translations: 265 C++ lines
before all four rehabs, 49 now, with numbered temporaries reduced from 25 to
zero. It records the improvement without closing that integrated review.

Continue DG's authorized [current-main roadmap](tasks/cpp-current-main-roadmap.md)
in `/home/dg/src/safebash-cpp-work`, branch `cpp-current-main-integration`.
Main adopted the non-C++ changes at `f86d530c`; `sash-cpp/` remains separate.
DG then authorized the ordinary merge `660e8390` into this integration branch
and continued C++ implementation. The merge preserves the C++ subtree and
inherits main's adoption/harness records. The protected main checkout,
independent trace checkout, original experiment checkout (`6b65b662`) and
detached references stay untouched by this increment. Worktree indexes,
locks, databases and build products remain independent. Later branch changes
are not automatically adopted on main; `notes-exp/` consolidation and removal
of the old checkout remain deferred.

**The transpiler works for its documented subset; language/runtime completion remains.**
DG clarified on December 9 that removing the native backend was hyperbole:
the transpiler may depend on another producer to generate, validate and
vouchsafe legal IR. [DD16](decisions/DD16-current-main-and-structured-json-ir.md#validated-ir-boundary-clarified-2026-12-09)
supersedes the native-free producer requirement. The
[frontend owner](tasks/cpp-backend-independent-frontend.md) is closed by that
scope correction, not by completing its original endpoint. No new frontend
CFG or consumer-private validity checker is needed as a prerequisite.
Keep source-shaped C++, library/runtime-owned behavior and the delivered
source-fact improvements. Existing upstream safety checks are retained.

The preceding focus was core language and collections/filesystems, not signals
or ERR attempts. [Journal 091](journal/091-core-collections-filesystems.md)
delivers scalar lookups, string/shape helpers, shared list dispositions,
typed collection construction/append/slice/unset/iteration, caught test
attests, filesystem predicates, path/cwd/temporary-directory operations and
the common glob/rglob selector. Source Array loops use ordinal traversal over
current sorted population; the public runtime's live-key range remains distinct.
[Journal 092](journal/092-compound-updates-and-substrings.md) adds scalar/cell
append, normalized arithmetic cell updates and String scalar/cell substring.
Updates retain the key and old value before RHS effects and publish only
completed results. Substrings reuse the counted-byte runtime, preserving
omitted versus empty/zero length. No producer, wire or runtime change is needed.
[Journal 093](journal/093-map-pairs-and-keys.md) adds pairwise String
Array-to-Map construction/replacement and command-form Map `keys` fills.
Checked ordinary/slot/args references feed existing private-batch helpers.
Odd-tail dispositions, required-failure status/default messages, source
preservation and scratch expiry remain explicit. Keys snapshots are sorted,
independently owned and append only after completion. Checked empty Maps also
accept the producer's normalized empty Array initializer.
[Journal 095](journal/095-scalar-converting-attests.md) adds standalone and
caught scalar converting attests. Checked canonical identities/types select
the source-only parsed-integer view; source storage is preserved, caught
targets start at zero and only a completed RHS is published. Repeated scratch
targets retain fresh lifetimes. Two coupled native repairs accept signed
minimum conversion and reject unrelated String arithmetic operands.
DG's relative-path request also moves the fixed `errors.sh` fixtures into
the harness's existing private cwd, without changing its assertions or IDs.
The [capability manifest](../sash-cpp/transpiler/README.md) owns precise subform
limits. Core/collection completion stays open.

`prepare_source` now owns canonical names, const/scratch declaration facts,
contextual ERR imports, global identities, source descriptors, resolved
dependencies and source-keyed exec targets alongside the readable/bound trees
and actual shared analyses.
Native lowering consumes the retained facts without recollecting or resolving
them again. JSON9 exports them independently of native copies, using actual
checked types for global storage. Exec targets keep their legacy
`native_lowering` field path. Synthetic immutability remains native-dependent.
[Journal 084](journal/084-source-command-resolution.md) records command
resolution and its compiled ownership controls. It also repairs omitted
absolute-exec manifest entries and makes the common synthetic-success builder
use `:`, eliminating false background dependencies and PATH-dependent omitted
C-for conditions.

Private C++ declarations now come directly from each body's checked lexical
owner and its owned bindings' checked types, not native initialization visits.
Named and capture entry retain fresh locals without resetting enclosing/global
state or inherited arguments/slots. JSON9 still requires the observation array
and checks supplied rows, but an empty array leaves generated C++ unchanged.
[Journal 085](journal/085-source-private-entry.md) records this bounded consumer
prerequisite.

Capture channels and scalar result types now use existing frontend acquisitions
and checked words, not native capture-result visits. JSON9 still requires that
observation field; empty evidence preserves generated C++, while supplied rows
must agree on source/body/parent identity, origin, channel and type.
[Journal 086](journal/086-source-capture-results.md) records the source-fact
join and its independent controls.

Parent-reader selection and verdict participation now use checked source
operations/loops and stage marks, in ordinary and captured pipelines alike.
The native reader map is gone; empty launch/completion evidence preserves
generated C++, while supplied visits retain per-site completion and
source-agreement checks. Reader input/target joins and runtime ownership
remain unchanged. [Journal 087](journal/087-source-reader-selection.md)
records this bounded dependency removal.

Handler admission now uses source handler presence without requiring native
handler-input rows. Source bodies and checked global bindings/types already
drive emission. Supplied rows still get consistency checks, JSON9 retains
its required field, and required ERR imports remain independent.
[Journal 088](journal/088-source-handler-admission.md) records the nine new
controls and compiled regressions. All 119 frozen documents also preserve
exact C++ bytes and silent `--check` with the eight native execution-evidence
arrays empty, retaining canonical source exec targets.

Contextual ERR imports now come from the existing canonical source collector
after successful source checking. Native lowering consumes the retained set;
JSON9 exports it independently of the native copy. Absent ERR and present-empty
imports remain distinct. The actual readonly/terminal/signal checks stay at
their existing late gates. [Journal 089](journal/089-source-err-imports.md)
records this bounded fact-ownership migration, not safety-check migration.

Scratch mutation through collection arguments is now checked before native
lowering, including forwarded/remapped slots, `unset` and capture-body writes.
The existing canonical mutation inventory and slot summaries supply the check;
no separate consumer analysis or wire field was added. Readonly scratch calls
and mutable actuals retain their admission. The native write guard remains a
backstop, and caught-scratch read permissions still depend on native regex
proof. [Journal 090](journal/090-source-scratch-slot-checking.md) records this
bounded safety-check migration and its independent controls.

Source preparation avoids native lowering, while the CLI, remaining checks
and some binding properties still require it. That is an allowed upstream
implementation dependency, not an outstanding transpiler requirement.

The existing [signal owner](tasks/ir-signal-plan-export.md) now implements
source/runtime behavior, not a serialized native schedule. Retained native
call/body/poll observations remain useful diagnostic evidence. Their final
positions, optional origins and current deferral do not prescribe C++ placement.
JSON9 and the consumer's signal refusal remain unchanged.
[Journal 080](journal/080-prepared-signal-poll-observations.md) records the
earlier native-observation increment: eight compiled loss/conflation controls, exact
native/C fixture and artifact preservation, and the ordinary zero-change
13,786-check gate pass.

DG's [single-use transposition clarification](../notes/tasks/bug-single-use-taint-escape.md)
is in the native backlog with examples. The exemption grants only what is
legal with the body written at the capture site, not an escape for unresolved
global/slot taint. The original contextual fixture relied on the broader
current admission; its legal replacement uses captured output instead.
Neither the original admission nor the replacement's broad native RHS
protection selects a portable planner design.
[Journal 077](journal/077-single-use-capture-transposition.md)
records the clarification; enforcement remains deferred.

DG has added [uniform caught-attest flow and prompt EXIT](../notes/tasks/uniform-caught-attest-prompt-exit.md)
to the main backlog and resumed the transpiler against that direction.
Keep failed candidates unresolved and permitted forced reads available,
including scratch in EXIT. Check actual source/runtime EXIT entries; retain local
publication/attest protection without inheriting broad native deferral through
RHS or recovery calls. On December 10 DG selected the caught attest and its
immediate call-free fail, uncaught fallback attest or legal clean whole-subject
replacement as one dispatch-free unit. Resume permitted dispatch after that
unit, before later recovery; no failure action is mandatory.
[Journal 094](journal/094-attest-failure-unit.md) records the settled policy, not
implementation. Native enforcement and generated signals remain queued. The
legal replacement contextual fixture still measures current broad native RHS
protection, not a portable requirement.

The [trace experiment](tasks/ir-trace-augmentor.md) now has an
independent linked worktree, `/home/dg/src/safebash-trace-work`, on
`trace-augmentor-experiment`, with a focused handoff to a second Copilot
session. [Journal 078](journal/078-parallel-trace-worktree.md) records the
bootstrap and shared gate lock. Shared frontend/wire changes require
coordination. At `387f51f9` on December 9 the trace track acknowledged the
source-only contract and reported no shared frontend/wire edits in progress. Its current
JSON9 reader uses frontend facts, not `native_lowering`. Future trace-language
and runtime changes remain that track's assignment; the acknowledgment is
historical, not standing clearance for shared edits.

The independent Rust CLI emits C++17 from checked JSON9, selecting
real memory or kernel transport from retained acquisition facts. Memory output
uses counted string copies without capture descriptors or stdout rebinding.
Mixed nesting restores the enclosing destination; generated children detach
copied buffer state while parent-reader callbacks retain their destination.
Both routes preserve fresh private entry, inherited lexical inputs, separate
loop/reader/return contexts and complete scalar publication. Completed global
effects survive interruption. These same paths now serve otherwise-admitted
word positions, including arguments, interpolation, collection elements,
keys/indexes and test operands. Owning temporaries retain earlier values
across later effects; lazy alternatives execute only when reached. Outer
conditions/discard do not handle operand failures, and scalar/cell/collection
RHSs publish only on completion.
Sole parent-reader pipeline captures now use this same body path rather than
child-only stage emission. Parent global writes, empty completion, discarded
producer status, early break and bare anonymous return preserve reader cleanup
and capture publication.

An eligible single-producer predicate capture now binds each completed
attempt's output, true or false, including empty bytes. Captured text, Boolean
truth and full signed numeric status remain distinct: forwarded reader EOF
is false even when its status is zero. Redirected calls preserve that truth,
prepare scalar/collection arguments before redirects and retain the same
publication boundary. Handled attached setup failure completes false/status 1
and publishes empty output; capture-I/O, body, operand and terminal failures
still interrupt the attempt without replacing the receiving scalar. C++ `until`
now uses the established `while ! COND` truth/status projection rather than
leaving the producer's unnegated status in the body.

Ordinary `$(<file)` now evaluates its filename once in source order and reads
in-process, without a `cat` child. Counted bytes survive; successful close
precedes source LF trimming and publication. Empty input succeeds, integer
filenames are rendered, and embedded filename NUL rejects. File-I/O errors
project to source status 1 without catching operand/allocation failures or
replacing the receiving value. The read itself creates no command status.
Direct slurp conditions and anonymous status results remain explicit limits.

Generic external, named, echo/write/no-op redirects now support legal discard
and compatible void/status/int forwarding. Results survive descriptor
callbacks without narrowing integers or conflating truth and status.
Returned setup/restoration failure is false/status 1 for conditions/status
forwarding; restoration can replace a result after the body has completed.
Completed global/I/O effects remain. Operand/body failures stay outside that
handling; discard and void/int forwarding retain checked setup. This does not
adopt the pending general file-recovery policy or fix producer refusal of
direct redirected integer captures.

Admitted returned tests, arithmetic predicates, negation, lazy lists and
capture conditions now share ordinary condition emission inside checked
status functions. An owning result preserves full numeric status and Boolean
truth before cleanup. EOF can retain a preceding nonzero command status;
false does not imply zero. Operand/body failures still interrupt instead of
selecting a fallback. Logical forwarding outside a status body now refuses,
closing the anonymous-capture path that previously dropped its result.

Capture construction/completion I/O errors project to source status 1 without
catching callback failures. Raw runtime bytes retain NUL/CR/final LF; source
captures remove trailing LF. Existing process replacement and generated ERR
terminal handling remain, without introducing ERR attempts.
The coupled native runtime repair rejects filename NUL instead of opening
its prefix. It and the preceding single-echo repair were adopted on main in
`f86d530c`. No checked fact or JSON schema change was needed. Later scalar
attest repairs remain integration-branch work, not an update to main.

DG's arguments-first rule applies throughout the admitted consumer, ahead of
the native repair. Native timing rows remain observations, not C++ placement
instructions. Persistent descriptor transactions and invoker rebinding retain
their separate semantics.

`--emit-ir --skip-regex-validation` delegates literal syntax to the selected
C++ engine; shared frontend language, immutable-value `r?` proof and taint
checks remain. No regex certificates or consumer flow checker are added.
The corpus has 158 sources, 244 C++ executions and 243 native comparisons, with
five explicit native-only file expectations for the pending ordering repair.
`operand-order` separately asserts native's existing hoisted-word output and
C++'s required preservation of earlier values.
`predicate-capture-redirects` likewise has an explicit native stdout expectation
for the pending argument-order repair.
`collection-iteration` independently retains native insertion order and C++
sorted storage under source-ordinal traversal.
`compound-order` adds the native scalar append ordering witness; C++ retains
the original values. The negative-index mode of `compound-failure` separately
pins DD07's C++ refusal before RHS effects versus native's completed negative
cell write. This is an intentional target difference, not an ordering defect.
`collection-pairs` separately asserts the native
[sparse-conversion defect](../notes/tasks/bug-map-from-sparse-array.md);
C++ pairs present elements. `collection-keys` retains intentional snapshot
ordering differences. The [quoted empty-key literal loss](../notes/tasks/bug-map-literal-drops-elements.md)
is a producer defect; the final fixture uses an explicit empty-key cell store.
Forwarded external/exec setup and captured-predicate setup also have explicit
native expectations and repair owners. DG's existing direction keeps correct
C++ forwarding instead of copying the native defect; DD88 already settles
the captured-predicate attached-redirect rule.
The preceding process/reader campaigns on Linux GCC/Clang and actual arm64
Apple Clang/libc++ each admit their own corpus and pass 211 consumer boundary
groups. Runtime/generated execution passes on all three and supported GNU
ASan, with 100 runtime groups and four helper I/O cases; that ASan campaign
independently generates its own corpus.
Those cross-toolchain measurements are historical, not evidence for the latest
increment. Journal 099's fresh Linux GCC 9.4.0/C++17 campaign passes 303
consumer-boundary groups, four regex-helper cases, 106 runtime groups,
244 generated executions and 243 native comparisons. All three new generated
shape assertions fail on the frozen original consumer; four independent
compiled regressions detect their predicted control-flow failures. The native
preservation gate passes rows 8735865-8749717 with 13,831 passes, 22 existing
skips and no additions, flips or retirements.
Journal 098 records the preceding expression-first campaign.
Journal 097's preceding GCC 9.4.0/C++17 campaign passes 292 consumer
boundary groups, four helper I/O cases, 106 runtime groups, 231 generated
executions and 230 native comparisons. Both new naming fixtures preserve their
independent expected behavior; the actual-name assertion fails on the frozen
original consumer. All 459 fixture payloads and 153 generated executables match
their recorded hashes. The timestamp fixture now establishes and verifies its
exact preconditions before and after execution; failed earlier cohorts and
both timestamp refusal controls are retained.
Journal 096's preceding GCC 9.4.0/C++17 campaign passes 289 consumer
boundary groups, four helper I/O cases, 106 runtime groups, 229 generated
executions and 228 native comparisons. All 151 frozen inputs retain their
program bodies and silent checks after only the preamble replacement.
The new header participates in runtime-source provenance; an omission control
rejects it without changing either accepted corpus.
Journal 095's preceding GCC 9.4.0/C++17 campaign passes 288 consumer
boundary groups, four helper I/O cases, 106 runtime groups and all 229 generated
executions. Six compiled consumer regression mechanisms are restored and match
their predictions; the earlier ineffective scope-restoration control is
retained separately. All 148 predecessor JSON inputs reproduce their exact
frozen C++ with silent `--check`, preserving their manifest, 444 payloads and
148 executables. The gate's clean runtime rebuild matches the restored native
control archive; pre-gate and accepted product identities remain distinct.
Journal 093's preceding campaign passed 279 consumer
boundary cases, four helper I/O cases, 106 runtime groups and all 221 generated
executions. Its eight compiled regression mechanisms and original
four-versus-five early-publication prediction mismatch remain historical
evidence. That campaign preserved 144 predecessor inputs, their manifest,
432 payloads and 144 executables.
Journal 092 retains the preceding compound/substring controls and its original
early-publication prediction correction.
Journal 091 retains the preceding runtime/native repairs, ten calibrated
directory-fault injections and compiled consumer/runtime controls. Its accepted
producer and final compiler identities remain distinct; no old corpus is relabeled.
The latest native gate has 13,853 checks: 13,831 passing and the same 22 C
skips, preserving all 13,853 preceding identities/statuses with no new IDs,
flips or retirements. The block is 8735865-8749717; units are 309/27/20.
Journal 095's preceding gate added the twelve dual-mode `aconv` identities
at rows 8680453-8694305; those additions are not part of the readability work.
The preceding gate's 52 additions and five retirements were adopted trace
changes, not scalar-attest tests. See the
[capability manifest](../sash-cpp/transpiler/README.md),
[wire reference](../docs/IR.md) and
[journal 075](journal/075-sole-reader-pipeline-captures.md) for the sole-reader
repair, frozen-before/compiled-reversion refusals and process-owner
reconciliation. The initial reader-loop condition draft was a producer SB4025
refusal; it is not counted as positive consumer support.
Shared status-forwarding evidence remains in
[journal 074](journal/074-status-producer-forwarding.md).
Redirected-result and restoration-fault evidence remains in
[journal 073](journal/073-redirected-results.md).
Slurp and native filename-NUL evidence remains in
[journal 072](journal/072-ordinary-file-slurps.md).
Named-predicate evidence remains in
[journal 071](journal/071-predicate-capture-conditions.md).
Earlier operand, buffer/capture mechanism and calibrated fault evidence remains
with journals [070](journal/070-ordered-operand-captures.md),
[069](journal/069-compiler-managed-buffer-captures.md) and
[068](journal/068-general-kernel-captures.md).

## Next deliveries

Continue expression-first and structured-control emission under
the [rehabilitation coordinator](tasks/cpp-readable-oracle-output.md), then
integrated generated-output acceptance. Shared support and source names are
complete; capability expansion below remains paused behind the readability work.

[Process/reader generation](tasks/cpp-process-reader-emission.md) is complete
within the documented admitted surface.
Resolved-target retention, general replacement and kernel/buffer transport are
complete, including admitted operand positions, named-predicate conditions,
ordinary checked file slurps and generic redirected discard/forwarding.
Admitted status-producer forms now use shared condition forwarding, and sole
parent-reader captures retain their parent-side body route.
Direct slurp conditions retain the native
recoverable-file policy owner, and unsupported anonymous results remain explicit.
Existing bounded jobs preserve native's wrapper/PID contract, and persistent setup
still checks under discard; no other pending native policies are adopted.
`glob` and `rglob` now share the
[delivered selector](tasks/cpp-transpiler-runtime-before-ir.md#directory-selectors---delivered);
the whole runtime/language owners remain open.
The [native-free preparation requirement](tasks/cpp-backend-independent-frontend.md)
is superseded; it no longer blocks feature delivery.
The [signal](tasks/ir-signal-plan-export.md) and
[checkpoint](tasks/ir-signal-checkpoint-emission.md) owners must supply
source/runtime behavior without requiring native scheduling observations.
Signal support remains explicitly unavailable until their implementation and
execution gates pass.
Arithmetic defaults/requirements/calls and conversion, other typed
construction/conversion and Array-key forms, converting attest,
`-t`, self-tail calls and remaining values/control forms retain
[language completion](tasks/cpp-language-completion.md), as recorded in the
inventory. ERR attempts remain there too.
The source-operation/fact/owner [inventory](tasks/cpp-current-main-inventory.json)
records bounded implementation, not whole-family support. Baseline, shared
facts, JSON, bounded runtime, first slice, regex and process/reader owners are complete;
their journals retain historical evidence.

DG's [ordinary-native argument-certification change](../notes/tasks/regex-literal-argument-validation.md)
remains backlogged. The C++ export route already applies the intended stricter
parameter rule without changing ordinary native/C admission.
Native ordering, [external/exec setup forwarding](../notes/tasks/bug-return-exec-redirect-setup-aborts.md),
[captured-predicate setup](../notes/tasks/recoverable-file-failures.md),
[direct redirected integer captures](../notes/tasks/bug-int-capture-redirect-switches-kind.md),
[value-read redirects](../notes/tasks/bug-read-value-literal-redirect-ice.md),
[scalar-read errors](../notes/tasks/bug-readline-error-reported-as-eof.md),
[PID narrowing](../notes/tasks/bug-wait-pid-selector-truncation.md) and
[latch loss](../notes/tasks/bug-handling-branch-drops-latch.md) retain their own
repair owners; an explicit C++ admission limit does not repair them.
The new [capture-body splat-check gap](../notes/tasks/bug-splat-check-skips-capture-bodies.md)
is separately backlogged; its invalid echo fixture was replaced with a legal
source function, not admitted as a target difference.
The capture-local `$!` false refusal remains with the
[nested-body latch owner](../notes/tasks/bug-sb5012-sb5094-nested-body-flow.md);
the generated job fixture uses wait-any.

## Backlogged experiments

DG's [trace augmentor experiment](tasks/ir-trace-augmentor.md) prints
equivalent sash from JSON IR and inserts `NB` notes; trial
[DD#138](../notes/decisions/DD138-trace-runtime-and-nb.md) replaced the
branch trace with a native `--trace` debug runtime that records them with
fork/exec/reap/cd/exit to fd 99. Both are on the separate
`trace-augmentor-experiment` worktree: all 3,607 corpus programs round-trip
to identical IR and traced programs keep identical output
([NB journal](journal/trace-20261209-augmentor-nb.md);
[runtime journal](journal/trace-20261209-trace-runtime-and-nb.md)). NB on the
wire is backlogged; this is not the next authorized C++ roadmap delivery.

## Evidence and retained boundaries

The [baseline owner](tasks/cpp-current-main-baseline.md) classifies all fifteen
old hand-written pairs against current main. They are historical runtime
evidence, not generated-code acceptance; no stale native fallback is allowed.
Current compiler behavior remains distinct from accepted-but-pending native
policy and independently owned bugs.

Runtime mechanisms, platform evidence and fault controls remain in the
[runtime guide](../sash-cpp/README.md), [contributor notes](../sash-cpp/AGENTS.md),
individual tasks and [journal](journal/). This file is a current handoff,
not a repeated milestone history. Fresh coverage and another ARM/QEMU campaign
are outside the current work.
