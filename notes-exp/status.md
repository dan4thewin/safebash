## Focus: current-main alignment and a real generated C++ slice

**2026-12-02: contextual output queries and reader inputs now survive analysis.**
DG accepted [DD#16](decisions/DD16-current-main-and-structured-json-ir.md)
and publication of the revised producer draft and dependency-ordered
[roadmap](tasks/cpp-current-main-roadmap.md), then authorized the linked-worktree
layout and directed **"start work on the plan"**.
`~/src/safebash-cpp-work`, branch `cpp-current-main-integration`,
combines native main `85299be9` and experiment `6b65b662` under the native
repository's Git store. Both original checkouts and branches are retained.
No JSON producer or Rust consumer is implemented. Runtime alignment has
delivered terminal causes, fatal forks, and collection snapshot/publication
primitives; the bounded owner remains open. Shared source retention now
preserves C-style loop initialization, condition, update, and body. Native
and C continuation reaches the update, including counted outer transfers;
the original init-plus-while representation incorrectly skipped it.
The driver now shares scalar signatures, definition defects, exit summaries
and effective result classes with lowering. The type checker also retains
its actual collection count/kind/element signatures; lowering borrows its
result rather than consuming it. Unknown signatures/types stay unknown.
`SourceNames` now retains canonical/source spellings and deterministic
function/capture/predicate owners. Name generation uses that graph without
changing global identity or loop scope.
Parser-assigned IDs now connect those owners to source/bound nodes, including
bodies, declaration targets, arithmetic and tests. Exact, enclosing and
generated origins stay distinct from diagnostics; PATH resolution retains
both original spelling and command-head metadata.
Every identified occurrence now retains its lexical context. Captures and
predicate scopes inherit enclosing named-function inputs independently of
private ownership, and scratch sites link to their exact declarator or
constructing statement without changing diagnostic spans.
Explicit references now join ordinary bindings, argument collections and
slots to their occurrences. Retained roles distinguish values from targets,
containers, collection arguments and attest operands. Collection qualification
keeps source-fragment identities. Two existing arithmetic resolver defects
are repaired: literal intrinsic operands no longer become qualified local
names, and grouped local-variable reads retain their lexical binding.
The checker now records source-linked scalar word classifications in its
final scoped environments. Unconstrained slots remain unknown; structural
collection/test carriers have no scalar entry. Shared arithmetic-operand
reconstruction preserves identity and actual word meaning.
Named and anonymous carriers now preserve complete source-body roots.
Existing lowering origins link actual meaningful-zero private assignments
to their body entries, without a second lifetime analysis. The acceptance
fixture also exposed a C integer-collection storage mismatch: reads now use
the same name-wide physical storage classification as declarations.
[Journal 038](journal/038-private-entry-facts-and-c-storage.md) records
the source/owner links, four metadata-loss controls, the independent C
repair reversion, and the 13688-check gate with exactly two new mode IDs.
The separate capture-local `len` refusal is
[backlogged](../notes/tasks/bug-len-capture-local-binding.md), not disguised
as a C storage failure.
`BindingFacts` now retains actual const declaration targets and scratch
constructions for lowering, plus canonical contextual ERR imports for the
existing terminal gate. Const/scratch properties can overlap; ERR readonly
access is not universal global immutability. Missing imports fail loudly
rather than silently becoming an empty set.
[Journal 039](journal/039-retained-binding-properties.md) records three
cross-pass assertions, five independently compiled loss/re-inference
controls, identical before/current native/C fixture behavior and artifacts,
and the 13688-check preservation gate. No language rule or artifact schema
changed.
The checker now retains actual user-function call occurrences and definition
links. Collection actuals preserve canonical identities, original argument
positions, callee-slot order and concrete/forwarded/unknown bindings.
Arithmetic discovery shares the resolver's interpreted walk: repeated calls
remain distinct without multiplying diagnostics or inventing calls in literal
intrinsic operands. Missing source IDs remain missing.
The coupled DD100 missing-slot bug is repaired with SB5066 and capture-first
advice, including bare calls, indices, conditions and nested calls.
[Journal 040](journal/040-retained-call-bindings.md) records the retained
facts, original-compiler and independent compiled controls, and preserved
real-CLI behavior/artifacts. Complete operation/element/conversion facts,
result channels and capture provenance remain open; the artifact is still
Janet schema 5.
`CheckedTypes.operations` now retains source-linked command and arithmetic
invocation targets using shared resolution, including actual builtin
spellings and resolved external paths. Existing user-call discovery projects
the same interpreted walk; intrinsic word operands stay words.
[Journal 041](journal/041-retained-operation-targets.md) records one new
cross-pass assertion, extended absent-ID preservation, five independently
failing compiled mutations and unchanged real-CLI behavior/artifacts.
The 13704-check gate preserves all identities/statuses. Target recognition
is not admission, complete result classification or target support.

The existing integer `:?` classifier bug is now repaired at the shared
authority: known scalar/cell types survive, forwarded slots and captures
agree, and unconstrained required slots remain unknown.
[Journal 042](journal/042-integer-require-types.md) records five dual-mode
source regressions, the unknown-slot API assertion, original/reversion
controls and the 13714-check gate with exactly ten new mode identities.
String-return conversion remains separately owned and unchanged.
The checker now retains assignment/declaration and collection-element
interpretations at its existing decisions. Destination types and admitted
integer-literal values stay separate from the source word's type; collection
roots retain kind/element types and canonical array-conversion sources.
Unknown slots stay unknown, typing convergence replaces speculative facts,
and no source identities are invented.
[Journal 043](journal/043-retained-assignment-interpretations.md) records
two cross-pass assertions, eight independently compiled controls, unchanged
native/C fixture behavior and Janet/C bytes, and the 13714-check preservation
gate.
Integer-sink and slice-bound admissions, checked default literal values and
actual for-binder types now also survive checking. Literal admission remains
separate from String word meaning; the existing return-only disposition
exception is explicitly distinguished from typed integer values.
Two coupled DD72 defects are repaired: signed decimal minimum defaults were
incorrectly rejected, and prefixed Int word defaults reached inconsistent
backend conversions. Shared parsing/canonicalization preserves their checked
values while String defaults retain their bytes.
[Journal 044](journal/044-numeric-inputs-and-default-literals.md) records
eight metadata controls, three independent source controls, the intentional
known-C artifact change, and the 13722-check gate with eight new mode IDs.
Arithmetic inputs now retain their pre-conversion scalar/cell types from
final scoped environments. Unknown slots and absent IDs stay unknown/absent;
grouped reads remain distinct from invocations. Shared root/value traversal
preserves intrinsic words and quoted map keys while reaching their embedded
arithmetic. [Journal 045](journal/045-retained-arithmetic-inputs.md) records
two API assertions, eight independently compiled controls, unchanged
native/C behavior and Janet/C artifacts, and the 13722-check preservation
gate. Complete conversion/result/capture/provenance remains active.
The driver now retains readable/bound source, actual types and shared function
analyses with its final SSA. Source names, canonical source-FD reservations
and completed late-ERR binding facts keep their authoritative SSA owner.
Source and SSA taint enforcement are recorded independently, including bypass
and an unreached SSA gate. IR/manifest still precede that gate; native/C still
reach it. [Journal 046](journal/046-retained-driver-handoff.md) records three
API assertions, nine independently compiled loss controls and preserved
real-CLI output paths and embedded artifacts. This does not complete other
validation/target qualifications or change Janet schema 5; JSON and generated
acceptance remain open.

Actual buffered, kernel-backed and direct-pipe stdout captures now retain
source-body and lowering-origin links. Repeated executable calls and unused
templates remain distinct rather than collapsing onto one source-ID route.
[Journal 047](journal/047-retained-capture-sites.md) records two cross-pass
assertions, six independently compiled loss/conflation controls, unchanged
native/C fixture behavior and artifact bytes, and the 13722-check preservation
gate. Complete result/consumption, frontend output-owner witnesses and
file/direct-value provenance remain open; this is not JSON delivery.

Shared presence/match/creation verdicts now survive beside checked intrinsic
operations. Real statement/body/redirect origins also retain source-node
links, keeping call-site diagnostic spans and repeated lowering occurrences
distinct. [Journal 048](journal/048-intrinsic-verdicts-and-source-joins.md)
records the source/check joins and independent loss controls. Complete
result-channel export and the generated slice remain active.

The checked package also retains the actual frontend taint analysis,
including completed function stdout summaries and source-linked acquisition
classifications. Direct values, buffer-eligible output and file reads stay
distinct from actual lowered storage routes. Shared-output ownership and
symbolic stdin dependence are independent of new-source taint; bypass keeps
analysis and its unenforced diagnostics. Missing site records are unavailable,
not clean. [Journal 049](journal/049-retained-frontend-input-facts.md) records
the bounded retention and its limits. Contextual output-witness, reader,
result/consumption and serialization joins remain open.

Lexical `break`/`continue` destinations now survive the existing semantic
validator, including count clamping, C-for initializer placement and fresh
named/capture contexts. The coupled lowering defect is repaired at shared
`lower_body`: a callee cannot jump into its caller's loops or skip capture
completion, and the caller's stack is restored afterward.
[Journal 050](journal/050-loop-destinations-and-body-boundaries.md) records
seven dual-mode regressions, original and repair-only controls under normal
and bypassed taint checking, four API assertions and five independent
metadata controls. The 13736-check gate adds fourteen mode IDs and preserves
all 13722 baseline identities/statuses. The
[existing native P1](../notes/tasks/bug-counted-jump-crosses-capture-boundary.md)
is closed on this integration branch, not adopted onto main.
Lexical facts are not CFG reachability or update-block identities.
Contextual output/reader, complete result/consumption and target joins remain
open before canonical JSON and generated acceptance.

Actual capture selections now retain direct integer/string versus stdout
results alongside their source-body identities. Optimized echo stays stdout;
structural key iteration is not a scalar capture. This does not conflate
result kind with transport, taint or verdict consumption.
[Journal 051](journal/051-capture-results-and-regex-isolation.md) records
two preparation assertions, five compiled metadata controls and unchanged
native/C behavior and artifact bytes. The ordinary unit phase exposed a
compiler C regex race: one mutex now protects its complete parser/error/jump
transaction. The new concurrent API regression crashes before the repair
and under early unlock, then passes with ordinary test concurrency.
The 13736-check gate preserves every identity/status, with thirteen existing
C skips; compiler/companion units pass 290/27/20.
The existing redirected integer-capture bug remains separately owned.

`ResultContext` now replaces lowering's condition-depth counter and records
ordinary statement, condition, logical-guard, negation and return contexts
on actual statement-entry origins. Existing prefix/final and named/anonymous
body barriers remain; result kind, source discard and checking are independent.
[Journal 052](journal/052-typed-result-contexts.md) records eight compiled
loss/boundary controls and unchanged native/C fixture behavior and artifacts.
The 13736-check gate preserves every identity/status; units pass 291/27/20.
Missing contexts stay absent. Complete consumption, contextual output/reader
and target joins remain open before canonical JSON and generated acceptance.

The validator now also retains its actual contextual output paths, supplied
stdin witnesses and resolved owners, plus reader input selections and
canonical targets. Equal analysis visits are deduplicated; absent queries
remain absent, including a buffered capture that itself contains a reader.
[Journal 053](journal/053-contextual-input-observations.md) records the source
joins, eight compiled controls and unchanged native/C behavior/artifacts.
The 13736-check gate preserves every identity/status; units pass 294/27/20.
These are frontend observations, not runtime states or complete value taint.
Complete result/conversion/check joins, target qualification, JSON and
generated C++ acceptance remain unfinished.

This checkout now builds its own current-main compiler and companion runtime;
its index, locks, databases and outputs are independent. The baseline
investigation repaired one native frontend defect: function taint summaries
now share the lexical global-name authority, including implicit loop binders.
Three regressions pin outgoing, incoming, and shared-body obligations;
invalid `--emit-ir` artifacts are refused before the SSA backstop.
Preserve C++17, sorted collections,
ECMAScript/counting/standard iteration, but adopt current source result, lifetime, failure,
capture and publication contracts. Map-key loops use sorted entry snapshots;
`exit` is orderly at every status and `fail` selects ERR even for zero.
The terminal and collection migrations have their own evidence; the remaining
runtime migrations are queued, not represented by the old passes.

The IR becomes one readable, deterministic, versioned JSON document with
source-shaped functions/control flow, recognizable names, honest origins,
and linked shared checked facts. The consumer is a standalone Rust CLI
under `sash-cpp/`, importing no compiler crate.

[Baseline/inventory preparation](tasks/cpp-current-main-baseline.md) is complete:
workspace preparation, all fifteen source-pair classifications and the
checked operation/fact/owner inventory are complete. The tracked
[inventory](tasks/cpp-current-main-inventory.json) has 57 operation families,
14 fact categories and 12 nested positions; its 192-token source census and
operation/fact/owner omission controls pass.
[Source/fact retention](tasks/ir-checked-source-facts.md) and
[bounded runtime alignment](tasks/cpp-current-main-runtime-alignment.md)
are independent tracks. The [JSON producer](tasks/emit-ir-json-for-c-transpiler.md)
joins that runtime work at the [first generated slice](tasks/cpp-first-generated-slice.md):
functions/typed results, branches, C-for/continue, collection passing,
external stdout capture/status, and EXIT/ERR.

Regex, processes/readers/jobs, shared signal-plan export/checkpoint proof,
ERR attempts and remaining language families have explicit later owners.
They are initial consumer refusals, not silent omissions, and completing
the entire runtime is **not** a first-slice prerequisite. The public
producer/target regex-validator interface remains a decision gate before
regex is enabled; no Plan 9 proof may be treated as an ECMAScript proof.

[Journal 023](journal/023-current-main-generated-slice-plan.md) records the
accepted plan; [journal 024](journal/024-linked-current-main-worktree.md)
records the integration and its limits.
[Journal 025](journal/025-current-main-pairs-and-lexical-globals.md) records
the pair results and frontend repair, published as `8e26925a`.
[Journal 026](journal/026-checked-current-main-inventory.md) records the
inventory and its limits. [Journal 027](journal/027-cause-based-exit-and-fail.md)
records the exit/fail runtime migration: 73 groups and fifteen C++ goldens
on GCC, Clang and supported GNU ASan, GCC fault gates, focused all-category
lifecycle UBSan, and four independently failing compiled reversions.
[Journal 028](journal/028-fatal-fork-propagation.md) records fatal fork faults
bypassing inspectable results, close/reap before ERR, direct termination
inside ERR, and the independently failing launcher/main/ERR reversions.
Both compiler fault gates, supported ASan, focused UBSan, and the
169-case error showcase pass.
[Journal 029](journal/029-collection-publication.md) records complete-batch
array append, fresh scratch construction, and the snapshot/live-lookup
fixture. GCC/Clang and supported GNU ASan pass 74 groups and fifteen goldens;
focused collection UBSan and five independent wrong-implementation/selection
controls pass. Source immutability and actual generated selection remain
producer/consumer obligations, not runtime admission.
[Journal 030](journal/030-c-for-source-retention.md) records the C-style
source-retention prerequisite, its continuation/SSA merge repair, and the
false taint refusal caused by an unreachable `continue`. The intermediate
artifact is Janet schema 5, not JSON. Original-binary controls and five
independent reversions pin behavior, both taint layers, and canonical
traversal. The ordinary native gate passes 13678 checks (13665 passing,
13 existing skips), with exactly 38 new IDs, two expected retirements and
no flips. After a small behavior-preserving complexity refactor, the final
gate repeats that total with no further additions, retirements or flips.
Both original checkout heads, runtime and locks are preserved.
[Journal 031](journal/031-shared-function-analyses.md) records the shared
function-analysis owner, immutable driver/lowering handoff, and preserved
source-order and anonymous-body behavior. Two cross-pass API controls are
pinned by four independent re-inference reversions. The ordinary gate again
passes 13678 checks with no additions, retirements or changed statuses.
[Journal 032](journal/032-retained-collection-signatures.md) records the
retained collection table, all four kinds through forwarded A-E slots,
and the distinction between uncalled, zero-arity and unconstrained facts.
Two cross-pass API tests are pinned by three independent omission/default
controls. This changes neither source admission nor the artifact schema.
The 13678-check native/C preservation gate passes with no changed identities
or statuses; both private source fixtures retain byte-identical IR output.
[Journal 033](journal/033-retained-binding-ownership.md) records resolver-owned
binding metadata, nested/sibling ownership, and temporary predicate/discard
identities. Two API tests fail under three independent ownership-loss
controls. Their exact source fixture executes identically in native and C
before and after; IR bytes and the 13678-check preservation gate are unchanged.
That milestone left source-node links open; the next prerequisite supplies them.
[Journal 034](journal/034-direct-source-correspondence.md) records direct
metadata on the shared AST, deterministic correspondence, honest re-lexed
origins and original PATH-command spelling. Five independent compiled loss
controls reject omitted arithmetic IDs, fabricated exact ranges, missing
owner links, lost spellings and replaced command-head metadata. Two legal
fixtures retain expected native/C results and identical Janet/C output.
The ordinary gate passes all 13678 identities with unchanged statuses
(13665 passing and thirteen existing skips).
That milestone left input contexts, complete occurrence/lifetime facts,
and serialization open.
[Journal 035](journal/035-contexts-and-construction-sites.md) records
source-occurrence contexts, inherited named-function inputs through nested
captures/predicates, and exact scratch construction links. Two new API
tests reject five independent compiled loss mutations. Both legal fixtures
preserve native/C behavior and identical Janet/C output. The ordinary
13678-check gate preserves every identity and status. That milestone left
explicit references, private-entry/lifetime facts, mutability, occurrence
types, and serialization open.
[Journal 036](journal/036-binding-references-and-operand-roles.md) records
explicit references/roles, preserved collection fragments and the two
arithmetic repairs. Four new cross-pass API tests and four dual-mode source
specs have original-binary and seven independent compiled mutation controls.
The final native/C fixtures and Janet/C artifacts preserve their prior
results. The ordinary gate passes 13686 checks: 13673 passing, thirteen
existing skips, exactly eight additions and no flips or retirements.
No fresh Apple measurement is claimed.

[Journal 037](journal/037-retained-scalar-word-types.md) records checker-owned
scalar word classifications, explicit unknown slots and source-preserving
arithmetic operand reconstruction. Two API invariants and five compiled loss
controls pass; both fixtures preserve native/C behavior and artifact bytes.
The 13686-check gate preserves every prior identity and status.

The source-pair target now selects its runtime with `--runtime-lib`.
The original independent current-main runs found seven exact passes, three valid
global-reader taint refusals, four unconsumed-result refusals, and one stale
terminal golden. That terminal golden is now deliberately migrated:
both unchanged programs produce the native two-line result, with exit 256
inside EXIT terminating directly rather than invoking ERR. The other
pair migrations retain their named owners. This is not a fresh full pair
pass or generated-code acceptance. Main adoption remains separate.

The remaining shared checked facts are next: full element/arithmetic/
conversion interpretation, result channels and consumption, capture
transport/provenance, source descriptors and validation qualification.
Public lifetime/initialization packaging, the joined driver result and
serialization remain; the retained ownership, binding properties, call-slot
mappings and invocation targets must be reused rather than inferred again.
Remaining runtime alignment, the JSON producer and the independent consumer
remain open; these prerequisites do not constitute generated-code acceptance.

## Historical runtime delivery

The entries below retain their original baselines, contracts, and results.
They are not current-main or generated-code acceptance, and their former
"next" directions are superseded by the roadmap above.

## Fifteenth pair: checked EXIT and explicitly handled ERR complete

DG directed adoption of implemented native DD128.
[DD#15](decisions/DD15-checked-exit-explicit-err.md) supersedes the
END-only contract: separate optional handlers, cause/full-i64 routing,
checked EXIT -> ERR, and one-shot fatal arithmetic/heap dispatch.
Actual global writes survive; interrupted assignments do not publish.
Source functions are top-level only; no nested scope may define one.

The runtime exposes compiler-owned checkpoint deferral without delaying
receipt, ordinary failure, or explicit exit. Allocation-free source-fd
reservations now outlive failed invoker snapshot construction, permitting
startup heap-failure ERR without losing reserved numbers. C++ unwinding
isolates captures/readers; invoker channels are restored before each handler.

[`terminal_report.cpp`](../sash-cpp/examples/terminal_report.cpp) and its
[sash counterpart](../sash-cpp/examples/terminal_report.sash) demonstrate
EXIT -> ERR with 256, a completed global write, and an interrupted capture
assignment. Both match an independent four-line golden.

All 73 groups and fifteen goldens pass on GCC, Clang, supported Linux ASan,
real Apple Clang/libc++, and Apple ASan. Both ordinary Linux fault gates,
the unchanged 169-case catalog, focused all-category lifecycle UBSan,
seventeen compiled reversions, effective negative controls, and fifteen
pinned actual-CLI pairs pass.
[Journal 022](journal/022-checked-exit-explicit-err.md) records 67-file Mac
parity and the precise evidence. Full/combined UBSan remains open.

Persistent redirects are next on the
[runtime roadmap](tasks/cpp-transpiler-runtime-before-ir.md).
The [future checkpoint regression](tasks/ir-signal-checkpoint-emission.md)
now covers protected placement as well as conditional presence.
Source admission, schema-2 handlers, global initialization, and poll planning
remain future consumer work. No IR reader/emitter or producer implementation
was added; the protected proposal remains untouched.
Earlier milestone entries retain their historical contracts and counts.

## Fourteenth pair: temporary redirections and invoker channels complete

DG authorized the trial after clarifying the compiler/runtime FD seam.
`run` accepts the compiler's source-fd set; private pipes, captures,
backups, and diagnostic copies avoid every reserved number.
Private numbers remain runtime/OS allocations, not IR identities.
[DD#14](decisions/DD14-temporary-redirections.md) records the contract.

Owned redirect factories apply input/output/append/read-write/duplication
left to right and restore nested bindings, closed state, and flags.
Partial setup skips the body without undoing earlier filesystem effects.
Runtime diagnostics use saved invoker stderr, and invoker stdio is restored
before END. Failed setup/restoration prevents inappropriate END execution.

[`file_report.cpp`](../sash-cpp/examples/file_report.cpp) and its
[sash counterpart](../sash-cpp/examples/file_report.sash) retain real
functions, both duplication orders, and explicit fd 3, matching an
independent eleven-line golden in a cleaned private directory.

All 68 groups and fourteen C++ goldens pass on GCC, Clang, supported Linux
ASan, real Apple Clang/libc++, and Apple ASan. Existing Linux fault gates,
fourteen new controls, the unchanged 169-case catalog, all-category
redirection-only UBSan/canaries, ten compiled mutations, and fourteen
pinned actual-CLI pairs pass.
[Journal 021](journal/021-temporary-redirections.md) records 64-file Mac
parity, repaired partial-construction leaks, an unwind assertion previously
masked by the main boundary, and sanitizer metadata initialization controls.

Persistent exec/rebinding, public wait, forked-C++/background ownership,
remaining formatting, and IR consumption remain on the
[runtime roadmap](tasks/cpp-transpiler-runtime-before-ir.md).
A [future checkpoint-emission test](tasks/ir-signal-checkpoint-emission.md)
will pin omission for signal-free IR once the transpiler exists.
There is still no IR reader/emitter or producer implementation. Exporting
the compiler-computed FD set remains future producer work; the protected
proposal is untouched.

## Thirteenth pair: owned NUL record reads complete

DG authorized DD#99's NUL-only, no-flags bulk-read/string-splitting unit.
Shared helpers produce owned dense string arrays, preserving real empty
records and unterminated tails without inventing a final field. Empty
input/EOF clears old cells; exceptions preserve caller assignment.
[DD#13](decisions/DD13-nul-record-reads.md) records the contract.

The buffered method retains bytes prefetched by `readline`; raw fd reads
borrow and never close or reflag their descriptor. A simple temporary
input string shares one splitter across both forms. Existing pipe owners
still close before waiting, and producer failure after completed
assignment does not roll it back.

[`record_report.cpp`](../sash-cpp/examples/record_report.cpp) and its
[sash counterpart](../sash-cpp/examples/record_report.sash) retain a real
function, upstream separator conversion, and caller-owned array traversal.
Both match an independent ten-line golden. The fresh actual CLI requires
`$'\x00'`, replacing the initial retired `$'\0'` source spelling.

All 62 groups and thirteen C++ goldens pass on GCC, Clang, supported Linux
ASan, real Apple Clang/libc++, and Apple ASan. Both Linux fault gates and
the unchanged 169-case catalog pass. NUL-only UBSan/canary, ten compiled
mutations, thirteen pinned source pairs, and four independent extra inputs
pass. [Journal 020](journal/020-nul-record-reads.md) records 59-file Mac
parity, post-prefix I/O failure, and allocation/ownership controls.

Remaining formatting, general redirects, public wait, and forked-C++/
background ownership remain on the
[runtime roadmap](tasks/cpp-transpiler-runtime-before-ir.md).
There is still no IR reader/emitter or producer implementation; the
protected producer proposal remains untouched.

## Twelfth pair: standard C++ regex replacement complete

DG selected standard C++ replacement notation, leaving native-template
translation to the future IR consumer. Owned `sub`/`gsub` preserve unmatched
input, counted subjects/formats, and DD#11's standard iteration. A normal
miss returns unchanged owned input; exceptions preserve caller assignment.
[DD#12](decisions/DD12-regex-replacement-templates.md) records the contract.

The shared helper uses explicit-range standard match formatting: a direct
probe found that the convenience replacement overload truncated a
NUL-bearing format. No bespoke template parser or runtime adapter was added.
[`rewrite_report.cpp`](../sash-cpp/examples/rewrite_report.cpp) and its
[sash counterpart](../sash-cpp/examples/rewrite_report.sash) retain a real
function, condition, and string-cell traversal, matching an independent
ten-line golden.

All 58 groups and twelve C++ goldens pass on GCC, Clang, supported Linux
ASan, real Apple Clang/libc++, and Apple ASan. Both Linux fault gates and
the unchanged 169-case catalog pass. Replacement-only UBSan, its independent
detection canary, eight compiled mutation controls, and all twelve pinned
real-CLI source pairs pass.
[Journal 019](journal/019-regex-replacement-templates.md) records the
counted-format correction, 56-file Mac parity, and independent extra inputs.

Bulk reads/splitting, remaining formatting, general redirects, public wait,
and forked-C++/background ownership remain on the
[runtime roadmap](tasks/cpp-transpiler-runtime-before-ir.md).
There is still no IR reader/emitter or producer implementation.

## Eleventh pair: regex matching and owned extraction complete

DG selected full counted subjects and standard C++ iteration, retaining
the pragmatically chosen modified ECMAScript engine. Shared `match`,
`match_text`, and `matchall` helpers own extracted values, retain empty
capture slots, and publish output arrays atomically. Normal miss clears
output; exceptions preserve it. No helpers add hidden checkpoints.
[DD#11](decisions/DD11-regex-matching-and-extraction.md) records the choices
and executed examples of deliberate native/target differences.

Literal-NUL patterns now fail explicitly with guidance to use `\x00`,
after a direct standard-library probe found incorrect matching. Subjects
stay byte-transparent. DG's requested
[native backlog](../notes/tasks/reject-literal-nul-patterns-and-source.md)
separates pattern rejection from a possible raw-source ban; no native
implementation changed.

[`regex_report.cpp`](../sash-cpp/examples/regex_report.cpp) and its
[sash counterpart](../sash-cpp/examples/regex_report.sash) retain a real
function, captures, map construction, and numeric conversion. Both match
an independent nine-line golden. The fresh reference compiler also required
DD#127 attestation repairs in five older source pairs; their golden bytes
remain unchanged.

All 55 groups and eleven C++ goldens pass on GCC, Clang, supported Linux
ASan, real Apple Clang/libc++, and Apple ASan. Both Linux fault gates and
the unchanged 169-case catalog pass. Regex-only UBSan, an independent
detection canary, nine isolated mutation controls, and all eleven pinned
real-CLI source pairs pass.
[Journal 018](journal/018-regex-matching-and-extraction.md) records the
libc++ allocation-fixture correction, 53-file Mac parity, and extra inputs.

Replacement templates, bulk reads/splitting, remaining formatting, general
redirects, public wait, and forked-C++/background ownership remain on the
[runtime roadmap](tasks/cpp-transpiler-runtime-before-ir.md). There is still
no IR reader/emitter or producer implementation.

## Tenth pair: counted byte strings and ASCII operations complete

DG authorized byte length/slicing, ASCII upper/lowercase conversion, and
the existing nonempty `p?`/`g?` predicates. Shared value/cell helpers retain
counted NUL/high bytes, owned results, signed/clamped byte bounds, and
visible allocation failure. Omitted length differs from explicit zero;
signed minima remain defined. Pure helpers add no hidden checkpoints.
[DD#10](decisions/DD10-counted-byte-string-operations.md) records the contracts.

[`string_report.cpp`](../sash-cpp/examples/string_report.cpp) and its
[sash counterpart](../sash-cpp/examples/string_report.sash) retain a real
option function and string-cell traversal. For `COUNT=08`, only the key
becomes `count`; unchanged `08` converts strictly to 8. Both match an
independent seven-line golden. There is no implicit trimming, Unicode
normalization, or malformed-number repair.

All 51 groups and ten C++ goldens pass on GCC, Clang, supported Linux ASan,
real Apple Clang/libc++, and Apple ASan. Both Linux compilers retain the
fault gates and unchanged 169-case catalog. Text-only UBSan and an
independent detection canary pass; eight isolated mutations fail their
intended assertions. All ten real-CLI sash pairs pass with pinned inputs.
[Journal 017](journal/017-counted-byte-string-operations.md) records evidence,
50-file Mac parity, and the unchanged required-value failure-policy boundary.

Regex replacement, bulk reads/splitting, remaining formatting, general
redirects, public wait, and forked-C++/background ownership remain on the
[runtime roadmap](tasks/cpp-transpiler-runtime-before-ir.md). No native code
or producer changed; there is still no IR reader or emitter.

## Ninth pair: numeric ingress and strict conversion complete

DG authorized the bounded program-input/conversion unit. The runtime now
has explicit argc/argv lookups and owned zero-reindexed snapshots, optional
owned getenv values, and one shared strict parser for validation, default,
and required scalar/string-cell conversion.
[DD#9](decisions/DD09-numeric-ingress-and-conversion.md) records the contracts.

Missing getenv is an ordinary result, not an automatic abort; present-empty
stays present. Numeric invalidity and range failure follow disposition,
valid zero stays zero, and required messages remain lazy. Actual
metadata/allocation failures are visible, with existing body/END handling.

[`numeric_report.cpp`](../sash-cpp/examples/numeric_report.cpp) and its
[sash counterpart](../sash-cpp/examples/numeric_report.sash) retain a charge
function, checked multiplication, validity branching, and argv traversal.
Both match the independent eight-line golden.

All 48 groups and nine C++ goldens pass on GCC, Clang, supported Linux ASan,
real Apple Clang/libc++, and Apple ASan. Both Linux compilers retain the
fault gates and unchanged 169-case catalog. Numeric-only UBSan and an
independent detection canary pass; seven isolated mutations fail their
intended assertions. Nine real-CLI sash pairs pass using pinned compiler
and archive copies. [Journal 016](journal/016-numeric-ingress-and-conversion.md)
records evidence, source-form corrections, and verified Mac parity.

No native code or producer changed. Remaining text/read/regex families,
general redirects, public wait, and forked-C++/background ownership remain
on the [runtime roadmap](tasks/cpp-transpiler-runtime-before-ir.md).
There is still no IR reader, emitter, or numeric wrapper.

## Eighth pair: checked integer arithmetic complete

DG selected checked functions in
[DD#8](decisions/DD08-checked-integer-arithmetic.md). Integers remain
ordinary `std::int64_t` values, with `add`, `sub`, `mul`, `neg`, `div`,
`mod`, `pow`, `shl`, and `shr` retaining native DD#25's overflow and
shift rules. Standard C++17 bounds checks and unsigned bits avoid
undefined arithmetic; checked power uses bounded exponentiation by squaring.

Arithmetic failures have their own fixed-payload `ArithmeticError`, not
a command verdict. The ordinary body reports status 2 after unwinding,
while END retains explicit handling with no automatic arithmetic catch.
Discarding a function result does not suppress its evaluation failure.

[`arithmetic_report.cpp`](../sash-cpp/examples/arithmetic_report.cpp)
and its [sash counterpart](../sash-cpp/examples/arithmetic_report.sash)
retain an int-returning subtotal function, counting for, while, if, and
lazy ternary. Both match the independent ten-line golden.

All 44 fixture groups and eight C++ goldens pass with GCC, Clang,
supported Linux ASan, real Apple Clang/libc++, and Apple ASan. Both Linux
compilers retain the fault gates and 169-case command/capture catalog.
Arithmetic-only UBSan passes with two independent detection canaries;
six isolated reversions fail their intended assertions. All eight sash
pairs pass against checksum-pinned copies of the supplied compiler and
archive. [Journal 015](journal/015-checked-integer-arithmetic.md) records
the evidence and scope.

DG's new reference DD#100 non-aliasing contract required the option pair
to forward one collection slot rather than pass it twice. Its golden is
unchanged; ordinary C++ references and generic alias-safety fixtures remain.
No native code or producer changed. At that milestone, numeric ingress/conversion, remaining
text/regex/read families, general redirects, public wait, and
forked-C++/background ownership remained on the
[runtime roadmap](tasks/cpp-transpiler-runtime-before-ir.md).
There is still no IR reader, emitter, or numeric wrapper.

## Seventh pair: collections and argument construction complete

The standalone runtime now implements non-inserting typed-zero cell
reads, rejection of negative array indices, population length, and live
sorted traversal. Its shared range adapters copy cursor keys and loop
values, remaining safe when a body clears or erases the current cell
through an alias. Explicit snapshots remain copies.

[`option_report.cpp`](../sash-cpp/examples/option_report.cpp) and its
[sash counterpart](../sash-cpp/examples/option_report.sash) retain real
functions, slot forwarding, sparse operations, joins, pairwise
map construction, and exact argument preparation. Both match the
independent seventeen-line golden.

All 41 fixture groups and seven C++ goldens pass with GCC, Clang, supported
Linux ASan, real Apple Clang/libc++, and Apple ASan. The supplied native
compiler matches seven sash goldens; both Linux compilers retain the
fault gates and 169-case catalog. Five isolated mutations fail for their
intended assertions. [Journal 014](journal/014-collection-argument-runtime.md)
records scope and evidence.

This completes the bounded collection/argument unit, not the whole
[runtime roadmap](tasks/cpp-transpiler-runtime-before-ir.md).
Argv/environment ingress, numeric/text and bulk-read families, general
redirects, public wait, and forked-C++/background ownership remain.
There is still no IR reader or emitter; no producer or native code changed.

## Collection policies: DD#6 and DD#7

DG selected [DD#6](decisions/DD06-missing-cell-reads.md): missing string
cells read `""`, missing integer cells read `0`, and reads never insert.
Stored empty/zero cells remain present, while dispositions keep their
ordinary scalar value semantics. The
[journal](journal/012-collection-missing-cell-policy.md) records the choice.

DG settled the remaining collection choices in
[DD#7](decisions/DD07-collection-indices-length-traversal.md):
reject negative array indices, count present cells for length, and traverse
live in sorted-key order. Later insertions can be visited, deleted cells
are skipped, and alias mutation must be safe. Explicit snapshots remain
copies. [Journal 013](journal/013-collection-unit-policies.md) records the
choices.

These policies are implemented by the seventh pair and its runtime
helpers above. They do not settle the unrelated later operation families.

## Sixth pair: lifecycle, explicit END, and signals complete

The standalone C++ runtime now has one program boundary for normal
completion, typed explicit exit, known uncaught body failures, and
cooperative signal shutdown. END runs in the owner after successful
reader/capture unwinding, at most once, preserving the triggering status
unless it explicitly exits with another.
[Journal 011](journal/011-lifecycle-runtime.md) records implementation
and controls.

[`lifecycle_report.cpp`](../sash-cpp/examples/lifecycle_report.cpp) and
its [sash counterpart](../sash-cpp/examples/lifecycle_report.sash) retain
collection state from a captured function, discard only another function's
returned int, and explicitly catch/suppress END operations. No source
functions are defined in END. The native front end still does not enforce
DG's planned strict END contract; no producer or native code changed.

Signal handlers only record lock-free integers. Most-recent FLAG information
and pending EXIT identity stay separate. Explicit checkpoints perform
ordinary-context shutdown; reads/waits retry EINTR, without cancellation,
force-kill, or runtime timeouts. Lifecycle re-entry guards do not uncheck
called function bodies.

GCC, Clang, supported Linux ASan, real Apple Clang/libc++, and Apple ASan
pass 35 fixture groups and six C++ goldens. The supplied native compiler
matches six sash goldens; both Linux compilers retain the 169-case catalog.
Six new signal-call fault checks reject missing injections. Private
handoff diagnostics stay allocation-independent, and a failed consumer's
acknowledgement writer closes before producer reap. Three
isolated mutations fail for the intended reasons: conflated FLAG/EXIT,
automatic END handling, and child END execution.

The broader [runtime task](tasks/cpp-transpiler-runtime-before-ir.md)
remains open: value/argument operations, general redirects, public wait,
background/forked-C++ forms, and their inherited-reader ownership.
There is still no IR reader or emitter. The
[Darwin fault harness](tasks/cpp-darwin-fault-harness.md) remains follow-up
tooling; ordinary lifecycle cases now run on the actual Mac.

## Planned END contract: explicit handling, END-only

DG expects END to forbid source function definitions and require every
fallible operation to be explicitly caught or suppressed, with neither
automatic abort nor automatic suppression. DG clarified that nothing
outside END changes. See [DD#5](decisions/DD05-planned-end-explicit-handling.md)
and [journal 010](journal/010-planned-end-explicit-handling.md).

The automatic per-step cleanup-guard proposal is withdrawn. The next C++
lifecycle slice targets explicit END handling, while ordinary functions,
DD#55's no-reach rule, and non-END behavior remain unchanged. This is a
planned source contract. That recording changed only documentation;
the C++ prototype is now implemented above, while native enforcement remains future work.

## Rebased onto current hand-parser; function discard clarified

The twelve experiment commits rebased cleanly onto hand-parser `2fc6a22c`.
All replayed patches match, and the producer draft stays unchanged and
untracked. See [journal 009](journal/009-hand-parser-rebase-and-function-discard.md).

DG's 2026-10-29/30 [DD#55 ruling](../notes/decisions/DD55-error-model.md)
supersedes the complete-call suppression assumption: `- f` discards only
f's returned int or status. Function bodies, arguments, and nested calls
keep their own checks; an in-process void call has nothing to discard
(SB4076). The inherited checkedness-parameter proposal is withdrawn.
Existing C++ checked operations already keep that boundary; no runtime or
producer code changed.

The next critical-path slice remains program shutdown, END, and signals.
Function checkedness is no longer an open fork for it. Setup-failure
suppressibility and residual `-` forms remain native backlog questions.

## macOS runtime bring-up complete

The same shared C++17 runtime and five source-shaped programs now run on
an actual Apple Silicon Mac with Apple Clang/libc++. Shared POSIX code owns
launch, setup reporting, I/O, capture restoration, and child accounting.
The Linux adapter retains memfd/pipe2; the Darwin adapter supplies private
immediately unlinked capture files, owned pipe/CLOEXEC setup, and CRT
environment access. Public interfaces and pipeline outcome policy are
unchanged. See [DD#4](decisions/DD04-macos-posix-adapter.md) and
[journal 008](journal/008-macos-posix-runtime.md).

All 28 fixture groups and five C++ goldens pass on Linux GCC/Clang,
supported host-GCC ASan, Apple Clang, and Apple ASan. The native Linux
compiler matches five sash goldens; both Linux compilers retain the
169-case catalog. Real-Mac call-error controls and unlink/CLOEXEC
mutations pin failure cleanup and keep the checks capable of failing.
The [repeatable Darwin fault harness](tasks/cpp-darwin-fault-harness.md)
remains follow-up tooling.

Examples use BSD/GNU-common utility spellings, and signal-set calls tolerate
Darwin SDK macros. No producer, native language, or dependency changed.
Linux END and signal-response choices remain TBD; this port
does not choose them.

## Fifth pair and raw pipeline capture complete

[`capture_report.cpp`](../sash-cpp/examples/capture_report.cpp) and its
[sash counterpart](../sash-cpp/examples/capture_report.sash) capture a
five-stage external pipeline in a real function, nest it inside a framed
function capture, and retain two rounds of summaries for later traversal.
Both match the independent eight-line expected report.

The runtime now provides `try_capture_pipeline` and `capture_pipeline`.
Exact bytes and pipeline outcomes are separate; failed producer output and
bytes preceding completion errors are retained. The checked wrapper checks
before returning its assignment value. The raw collector shares pipeline
launch/drain/wait ownership without memfd or parent-stdio rebinding.
Read/allocation exceptions propagate after successful close-before-reap
cleanup, rather than becoming EOF or a stage verdict.

GCC, Clang, and supported host-GCC ASan pass twenty-seven fixture groups and
all five C++ goldens; DG's supplied native compiler matches all five sash
goldens. Tests pin binary bytes, final newlines, nested reader/memfd scopes,
closed standard descriptors, allocation/read cleanup, and retained
completion output. Three implementation mutations fail as intended and
rebuilt restored-source controls pass.
See [journal 007](journal/007-raw-pipeline-capture.md).

The sash capture/status/unconditional-attest sequence was repaired earlier
in [journal 006](journal/006-capture-report-repair.md). The native
[branch-policy question](../notes/tasks/q-capture-status-attest-sequence.md)
remains open; no native compiler or language rule changed.

## Fourth pair: sorted, deduplicated pipeline records

[`pipeline_report.cpp`](../sash-cpp/examples/pipeline_report.cpp) and its
[sash counterpart](../sash-cpp/examples/pipeline_report.sash) put printf,
C-locale sort, and uniq before a parent-side `while readline`. A real
function fills its caller's collection by reference, captures labels in
the loop, and leaves three workers for a later for traversal. An
upstream-failure condition succeeds in detecting a failed first command
despite a successful last command. Both produce the independent ten-line
report.

DG selected all-stage outcome retention, failure on any stage, and
rightmost-failure checked status in
[DD#3](decisions/DD03-external-pipeline-outcomes.md). The runtime adds
`read_pipeline` and `try_read_pipeline`, reusing launch and `LineReader`.
Setup/cleanup errors stay separate from known child exits/signals;
unstarted stages have no invented status. All remaining parent endpoints
close before any child wait, including partial construction and
consumer unwinding. Parent stdin is never rebound.

GCC, Clang, and host-GCC ASan pass twenty-three fixture groups and all
four C++ goldens. DG's supplied native compiler passes all four sash
goldens. Streaming is pinned by a multi-stage two-way handshake; later
fork and retained-wait probes check actual syscall/outcome evidence.
Three implementation negative controls pin rightmost status, outcome
preservation, and close-before-wait.
See [journal 005](journal/005-external-pipeline-report.md).

## Runnable error-path showcase

`sash-cpp/examples/error_paths.cpp` and its shell runner now demonstrate
169 isolated cases: 85 basic cases, 65 injected faults, and 19 interrupted
operation recoveries. Each displays stdout, stderr, and status.

```sh
cd sash-cpp
mk -p 1 error-demo
```

Checked errors stop their operation's program; caught/discarded errors
continue. A real exit 127 stays distinct from failed exec, signal outcomes
retain their identity, and a failed capture leaves its target unchanged.
The catalog includes descriptor/capture setup, reads/writes, multi-stage
construction and stdin wiring, process completion, failed diagnostics,
and fatal restoration/reap/close/unmap.
A Linux subreaper supervises traced examples so the fatal-wait case leaves
no orphaned fixture.

GCC and Clang pass the full showcase, whose predicted and actual totals
are both 169. Six new capture catalog controls reject uninjected runs.
Capture read probes calibrate first/second positive data reads by fd;
the no-memfd probe has a separate injection canary. Earlier pipeline
controls remain in place. Higher child-close probes
use the small static supervisor's controlled prelude to avoid failing the
parent loader before main; generated-program examples remain ordinary
C++ builds.
The full showcase deliberately runs without sanitizers. Its allocation
boundary case explicitly throws; the separate capture fixture denies a
real collector allocation using a test-only override, not host memory
exhaustion. Arbitrary internal corruption and future features are not claimed.
See [journal 003](journal/003-error-path-showcase.md) and
the [runnable catalog](../sash-cpp/README.md#error-path-showcase).

The [low-level tour](../sash-cpp/docs/error-path-tour.md) now follows
representative paths through both harnesses for C programmers new to C++
and strace injection. It covers result versus exception propagation,
capture unwinding, fault-site calibration, retries, fatal cleanup, and
the pipeline/close-prelude paths, raw byte capture, retained failure output,
consumer read exceptions, and the allocation/absence controls.

No compiler, producer, or native dependency changed.
The first three pairs remain available. Their earlier milestones are in
journals [001](journal/001-first-cpp-program.md),
[002](journal/002-job-report-and-foreground-processes.md), and
[004](journal/004-streaming-worker-report.md).
[DD#2](decisions/DD02-foreground-fork-exec.md) remains the selected
single-threaded fork/exec model, including signal inheritance and
no-force-kill.

The [runtime task](tasks/cpp-transpiler-runtime-before-ir.md) stays open.
The initial macOS slice is now complete alongside the Linux runtime.
Remaining work includes call-site result handling,
background jobs, replacing exec, forked C++ stages, general redirection,
further pipeline forms, escaping reader control transfers and public wait,
END/signals, and most value operations.

Existing [sanitizer tooling limitations](tasks/sanitizer-host-compatibility.md)
and the separate native
[rustix issue](../notes/tasks/bug-fresh-clone-rustix-runtime-private.md)
are unchanged.

Work remains on `cpp-runtime-first-slice`. Experiment records stay here,
not under the native compiler's `notes/`. The independent producer plan is
still the local, uncommitted draft
`tasks/emit-ir-json-for-c-transpiler.md`, as requested. No IR reader or
emitter has been implemented.
