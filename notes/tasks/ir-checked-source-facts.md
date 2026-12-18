title: "Retain readable source structure and shared checked IR facts"
status: done
outcome: pushed
priority: P1
depends:
  - cpp-current-main-baseline
gates:
  - "C-style loops retain initialization, condition, update, and body with correct continuation"
  - "one correspondence connects source names/nodes to canonical bindings and shared checked facts"
  - "types, effective result kinds, signatures, operand roles, and source descriptors are not re-inferred by export"
  - "native and C lowering continue to use the bound program and the same analyses"
original-path: "notes-exp/tasks/ir-checked-source-facts.md"

**Adoption context (2026-12-17).** This task keeps its recorded disposition
and owns the same component work in `notes/tasks/`. [Journal 724](../journal/724-cpp-main-adoption.md)
records main integration and successful IR10 acceptance. Measurements
below are historical, not renewed acceptance. [DD139](../decisions/DD139-capture-single-producer.md)
supersedes anonymous-capture requirements; its isolated `$(exec f)` ~~remains
pending under capture-exec-fork~~ is native since
[capture-exec-fork](capture-exec-fork.md) (journal 725). JSON11 lists it in
`isolated_captures`; the C++ consumer refuses it until
[cpp-language-completion](cpp-language-completion.md) delivers it.

This prerequisite supplies the semantic model used by the
[JSON producer](emit-ir-json-for-c-transpiler.md). It is not a second
checker or a consumer backend. [DD#140.16](../decisions/DD140.16-current-main-and-structured-json-ir.md)
requires both comprehensibility and a robust machine interface.

## Current delivery

The retained source/fact package now feeds the canonical JSON version 10
producer. DD139 replaces anonymous captures with one producer and
expression-keyed facts; journal 724 owns the consumer adoption gate.
The [wire reference](../../docs/IR.md) names the actual source,
binding, type, signature, operation, input, control and lowering tables.
Checks, result contexts, source discard, capture result/transport and
frontend ownership observations remain separate; no exporter-private
analysis fills absent facts. JSON export uses the shared SSA taint backstop,
while existing bypasses remain explicit and manifest admission stays early.

[Journal 724.054](../journal/724.054-structured-json-ir.md) records this final
serialization/qualification join and accepted 13,754-check ordinary gate.
The dated deliveries below describe their own historical boundaries, not
today's missing work. Portable signal planning remains explicitly unavailable
under its own owner. [Regex alignment](cpp-regex-target-alignment.md) now
retains shared frontend proof and delegates literal syntax to the selected
engine, without exporting certificates; JSON7 removed the earlier regex
placeholder. Independent consumer sufficiency is proved by the generated
slice, not by this producer milestone or by treating native observations
as executable SSA. [Journal 724.062](../journal/724.062-generated-stage-redirects.md)
adds actual stage-redirect placement from the native preparation path.

Canonical names, const/scratch declarations, source global identities,
source-FD reservations, resolved command dependencies and source-keyed exec
targets now belong to `CheckedSource`, prepared without native lowering and
consumed by both lowering and JSON export. Global storage
categories use the checker's actual types. Native lowering consumes resolved
command facts rather than re-resolving them, while JSON10 keeps the exec-target
field's legacy namespace. Contextual ERR imports also belong to source
preparation; their late safety checks, synthetic immutable identities and
other native-only properties retain their existing paths.
[Journal 724.082](../journal/724.082-canonical-source-preparation.md) records this
ownership separation's first unit; [journal 724.083](../journal/724.083-source-program-properties.md)
extends it to globals and descriptors;
[journal 724.084](../journal/724.084-source-command-resolution.md) adds command facts.
The original retention milestone remains delivered. DG's December 9
[validated-IR clarification](../decisions/DD140.16-current-main-and-structured-json-ir.md#validated-ir-boundary-clarified-2026-12-09)
supersedes the [native-free frontend requirement](cpp-backend-independent-frontend.md).
The producer may keep its existing native-dependent checks; the consumer
does not duplicate source-language validation.

## Structured source and correspondence

- [x] Retain a first-class C-style loop instead of the parser's
  initialization-group/while-with-appended-update representation. Preserve
  omitted clauses, parsed mutation sequences, conditions, and body.
- [x] Extend the canonical body/expression/arithmetic walkers exhaustively.
  Include loop headers, nested captures, redirects, defaults, and indices;
  no private partial walker or new wildcard escape.
- [x] Lower through the shared loop machinery. Continue reaches the correct
  update; break/return/termination do not. Pin nested and counted transfers,
  omitted headers, condition preludes, and cleanup ownership. The original
  compiler demonstrably skipped the appended update on `continue`; the
  shared update destination repairs it in native and C.
- [x] Retain the resolver's structured ownership of ordinary globals,
  function/capture locals, predicate binders, and qualified discard targets.
  Loops create no new scope; main/EXIT/ERR share global identities.
- [x] Connect retained owners to deterministic identities on the readable
  and bound trees, including functions, bodies, declaration targets,
  expressions, and arithmetic/test nodes, before lexical rewriting obscures
  correspondence.
- [x] Retain complete source-body roots and link actual meaningful-zero
  private initializations to lowering's existing body-entry origins.
  Preserve globals, inherited locals, arguments and slots without a second
  lifetime analysis.
- [x] Retain the actual const declaration targets, scratch constructions and
  contextual ERR import identities. Lowering and ERR enforcement consume
  the retained facts; missing imports are distinct from an empty set.
- [x] Preserve names on the readable tree as well as identity references.
  Track globals, locals, argument collections, collection slots, scratch
  construction sites, mutability, and private-lifetime ownership.
- [x] Preserve statement and expression locations and available byte spans.
  Re-lexed/synthetic origins explicitly say exact, enclosing, or generated;
  do not invent columns or source ranges that were discarded upstream.

**C-style prerequisite delivered, 2026-12-01:**
[journal 724.030](../journal/724.030-c-for-source-retention.md) records the source
node, shared executable loop view, continuation/state merging, and the
unreachable-continue taint repair. Nineteen `cforir` identities cover source
behavior, both taint layers, and artifact structure; the mutable/immutable
walker invariant has a direct API test. Original-binary and five independent
reversion controls pass, followed by the predicted 13678-check native/C gate.
The intermediate artifact is still Janet, now schema 5. Deterministic
correspondence and the shared checked-fact package below remain open.

**Resolver ownership retained, 2026-12-01:**
[journal 724.033](../journal/724.033-retained-binding-ownership.md) records the
`SourceNames` binding records and deterministic owner graph. Name generation
uses the recorded owner, preserving existing namespace spellings rather than
recovering ownership by parsing them. Two API tests join actual bound names
to checked types and distinguish nested/sibling captures, temporary predicate
bindings, and fresh discard targets. Three compiled ownership-loss controls
fail as predicted. The exact fixture runs unchanged in native/C before and
after, and the 13678-check preservation gate passes. Source-node links,
context-owned `args`/A-E, scratch construction/mutability, and complete
location/call correspondence remain open; the graph is not yet serialized.

**Direct source correspondence retained, 2026-12-01:**
[journal 724.034](../journal/724.034-direct-source-correspondence.md) records DG's
direct-metadata choice and the shared AST migration. Parser-assigned IDs and
honest exact/enclosing/generated origins survive command and lexical
resolution; retained owners now link to their actual function, capture,
predicate, or main-body node. PATH resolution keeps the original command
spelling and head metadata. Three new API tests and extended owner assertions
reject five independent metadata-loss/fabricated-range mutations. Two legal
fixtures preserve native/C behavior and byte-identical Janet/C output against
the frozen compiler. Context-owned arguments/slots, complete occurrence facts,
scratch/mutability/lifetime metadata, and serialization remain open.

**Occurrence contexts and scratch sites retained, 2026-12-01:**
[journal 724.035](../journal/724.035-contexts-and-construction-sites.md) records
every identified source node's lexical context, separately from the owner
of a binding it references. Each named function owns its input context;
nested captures and predicate scopes inherit that function's `args` and
A-E context without sharing private names. Scratch facts retain the exact
declarator or constructing statement ID and preserve the old diagnostic
span. The resolver reuses canonical structural traversal rather than adding
a private body walk. Two new cross-pass API tests and the extended source
census reject five independently compiled loss mutations. Both legal
fixtures preserve native/C behavior and byte-identical Janet/C artifacts;
the 13678-check preservation gate passes. Explicit binding references,
mutability, actual private-entry/lifetime facts, occurrence types and
serialization remain open; the broad names/identity checkbox is not complete.

**Binding references and operand roles retained, 2026-12-02:**
[journal 724.036](../journal/724.036-binding-references-and-operand-roles.md) records
explicit ordinary, argument-collection and slot references at the resolver's
existing producers. Roles distinguish values, targets, containers,
collection-argument ordinals, attest subjects and predicate binders.
Collection qualification preserves identified literal-fragment carriers.
The same work repairs two existing arithmetic resolver defects: scalar
intrinsic literal operands were renamed as locals, and unknown nullary
groupings failed to resolve local variables. Four dual-mode source
regressions fail on the original compiler. Four new API tests and seven
independently compiled mutations pin references, contexts, roles, ordinals,
source preservation and both repairs. Final fixture behavior and Janet/C
bytes remain unchanged; the predicted 13686-check gate passes. Actual
occurrence types, mutability, private-entry/lifetime facts, function/call
joins and serialization remain open. The broad identity and operand-export
checkboxes are not complete merely because these records now survive.

## Shared results, not a new inference layer

The inspected baseline already returned `CheckedTypes`. Its final binding
maps alone did not supply the required occurrence/signature facts. The
completed retention work extends the actual shared producers, not a second
export-side inference pass.

- [x] Retain checked scalar and element types, array/map kinds, and actual
  expression types at their authoritative producers. Include implicit reader
  targets, loop binders, cells, slots, defaults, and nested value producers.
- [x] Retain integer-sink and slice-bound admissions, checked DD72 default
  literal values and actual for-binder types. Keep word types, checked
  literal admission and legacy return conversion distinct.
- [x] Retain arithmetic input types before conversion, using final scoped
  environments and existing source IDs. Preserve unknown slots and distinguish
  interpreted invocations, intrinsic words and quoted map keys from inputs.
- [x] Share effective void/status/int function classification and compatible
  forwarding with lowering. Declared `Function.return_type` is insufficient;
  stdout effects and process status are separate from an integer result.
- [x] Retain fixed/optional/variadic scalar arity and its definition defects;
  all scalar call paths and definition checks consume the retained facts.
- [x] Retain the one inferred collection count/kind/element signature,
  including forwarded slots.
  Preserve explicit unknown facts for truly uncalled/unconstrained slots;
  never select string or array merely to make emission possible.
- [x] Map every call's collection arguments to caller identities and callee
  slots. Keep DD100's distinct identities and transitive global nonaliasing;
  duplicate collection arguments are rejection controls, not export examples.
- [x] Retain source-linked command and interpreted arithmetic invocation
  targets, sharing the resolver's builtin/intrinsic/function/external
  classification and preserving resolved paths.
- [x] Export resolved user-function, intrinsic, builtin, and external targets,
  including bare-name arithmetic calls. Retain resolved external paths.
- [x] Export binding-valued operand roles from the shared operation knowledge:
  destinations, containers, slots, and ordinary string operands are not
  interchangeable. Document parameter-expansion/modifier vocabulary.
- [x] Preserve result channels and consumption: value-only, status/boolean,
  text plus presence/match, captured stdout, explicit discard, ordinary
  checking, negation, and best-effort are not one `suppressed` bit.
- [x] Share and retain presence/match/creation intrinsic verdicts beside
  checked command operations. Link real statement/body/redirect origins
  to AST nodes without replacing call-site diagnostic spans.
- [x] Retain the actual direct integer/string versus stdout capture selection
  from lowering, independently of verdict use, taint and transport.
  Optimized echo stays stdout; structural key iteration has no scalar result.
- [x] Retain typed statement-entry result contexts from lowering's own
  authority: ordinary statement, condition, logical guard, negation and
  return forwarding. Preserve prefix/final and executable-body boundaries;
  absent facts, result kinds, explicit discard and checking stay distinct.
- [x] Retain the shared capture-path classification and its provenance.
  A compiler-managed buffer copy and a kernel-backed read have different
  taint meaning; the consumer cannot substitute one silently.
- [x] Link actual stdout-storage capture sites to source bodies and lowering
  origins, beside the selected buffer/kernel/direct-pipe transport. Preserve
  distinct repeated/template lowerings instead of assigning one route per
  source ID.
- [x] Retain the frontend's actual acquisition classifications and completed
  function stdout-owner summaries. Preserve direct-value/file-read origins,
  buffer eligibility versus allocated transport, symbolic stdin witnesses,
  and analysis/diagnostics under bypass. Missing site facts stay unavailable.
- [x] Retain actual contextual output queries and reader-input selections
  at their shared producers, with source/target identities and symbolic or
  resolved ownership. Preserve unqueried sites as absent and keep analysis
  observations distinct from runtime execution or complete value taint.
- [x] Retain validated lexical break/continue destinations through the existing
  semantic walk. Preserve count clamping, C-for initializer placement and
  named/capture body barriers, including unused definitions and absent IDs.
  Keep lexical source destinations distinct from executable CFG blocks.
- [x] Export the canonical `program_referenced_fds` result, including handlers
  and nested operands. Source numbers reserve runtime allocation space;
  private fd numbers remain runtime choices.
- [x] Carry validation provenance and target qualification. Do not label IR
  fully checked merely because `--emit-ir` returned before a later shared
  SSA backstop. Record bypasses rather than erasing them.
- [x] Package readable/bound source, actual checked types, shared function
  analyses, source-owned binding/global/descriptor facts and final native
  preparation in one driver result.
  Preserve native/C and manifest admission; JSON's later SSA gate is the
  explicitly selected DD#140.16 change.
- [x] Record actual source/SSA taint enforcement, including explicit bypass
  and an unreached SSA gate. This is not complete target qualification.

**Named-function analyses delivered, 2026-12-01:**
[journal 724.031](../journal/724.031-shared-function-analyses.md) records the shared
`function_facts` owner and the driver's immutable retained table. Signature
checks and named exit-summary consumers use the retained facts; source-order
availability, contextual return checks, and anonymous-body analyses remain.
Early validation uses the same result-only analysis without prematurely
running scalar inference. Two cross-pass API controls fail under four
independent re-inference reversions. The unchanged 13678-check native/C
gate passes.

**Collection signatures retained, 2026-12-01:**
[journal 724.032](../journal/724.032-retained-collection-signatures.md) records the
checker-owned `CheckedTypes` payload and borrowed lowering handoff. The
actual count/kind/element table survives checking and lowering, including
forwarded fifth slots. Missing call-site signatures, known zero arity, and
unknown forwarded slot types remain distinct. Two cross-pass API tests
reject table omission and fabricated slot-type/arity facts under three
independent controls. Occurrence types, identities, locations, call-slot
mappings, channels, provenance, and the complete driver package remain open.

**Scalar word classifications retained, 2026-12-02:**
[journal 724.037](../journal/724.037-retained-scalar-word-types.md) records
`CheckedTypes.scalar_types`, keyed by source ID. The checker reuses its
scalar classifier and final scoped traversal, including known forwarded
slots and inherited capture inputs. Unconstrained slot reads/defaults are
explicitly unknown; structural collection/test carriers are absent.
Numeric words remain strings independently of integer destination types.
Shared arithmetic intrinsic reconstruction preserves each operand root's
identity and uses its word meaning, not a blanket integer classification.
Two cross-pass API invariants reject five independent compiled mutations.
Both exact legal fixtures preserve native/C behavior and byte-identical
Janet/C artifacts; the 13686-check gate preserves every identity/status.
This is not every arithmetic-node type, a complete operation/conversion
model, or typed collection-construction metadata. The broader type checkbox,
mutability, call/channel/provenance joins, and the driver/export package
remain open.

**Private-entry facts retained, 2026-12-02:**
[journal 724.038](../journal/724.038-private-entry-facts-and-c-storage.md) records
complete `Body` roots through named/anonymous carriers and suppressed
reconstruction. Actual private assignments now link to their entry origins;
their values, ownership exclusions and execution order are unchanged.
Two cross-pass API tests join 39 initializations and 19 body entries to
source/resolver metadata, preserve absent IDs, and reject four independent
compiled loss controls. The real-CLI fixture exposed a pre-existing C
integer-collection storage mismatch; declaration/read storage now agrees,
with `cstore.1` pinned by the original compiler and compiled repair reversion.
Both fixtures retain Janet bytes; their C artifacts also match the originals
when only that storage repair is reverted. The 13688-check gate adds exactly
two passing mode IDs and preserves all previous statuses. Mutability,
remaining operation/call/channel/provenance joins and public packaging stay
open. The independently discovered capture-local `len` refusal has a
[native bug owner](bug-len-capture-local-binding.md).

**Binding properties retained, 2026-12-02:**
[journal 724.039](../journal/724.039-retained-binding-properties.md) records the
shared `BindingFacts` result. Const checking retains canonical declaration
identities and complete target metadata, alongside the existing scratch
construction record. Lowering uses those facts without a second const scan.
The driver retains canonical ERR imports at the existing terminal-check
phase; ERR checking consumes that set rather than rebuilding it. Contextual
readonly imports are not universal immutability, and absent facts cannot
silently become an empty set. Three API assertions reject five independently
compiled mutations. Exact legal fixtures preserve native/C behavior and
Janet/C bytes, and the 13688-check gate preserves every identity and status.
Public lifetime/initialization packaging, complete type/operation and
call/channel/provenance joins, and the aggregate driver result remain open.

**User-function call bindings retained, 2026-12-02:**
[journal 724.040](../journal/724.040-retained-call-bindings.md) records the actual
checker-owned call occurrences, definition links and collection actuals.
Canonical identities, original argument positions, callee-slot order and
concrete/forwarded/unknown bindings survive with the signatures. The named
input owner stays distinct from a nested capture's lexical scope.
Arithmetic discovery shares the resolver's interpretation, retaining repeated
calls without duplicating signature diagnostics or inventing calls in literal
intrinsic operands. Missing source IDs remain missing.
The coupled [native slot-arity bug](bug-sexpr-call-slot-arity-unchecked.md)
is repaired: arithmetic calls require the same minimum collection count,
with SB5066 and legal capture-first advice. Source regressions cover explicit,
bare, indexed, conditional, nested and enclosing-slot cases; valid captures
and intrinsic literals remain controls. Five compiled API mutations and an
independent guard reversion pin the new facts and repair. Builtin/external/
intrinsic target facts, complete operation/element/conversion interpretations,
result channels, capture provenance and aggregate packaging remain open.

**Resolved invocation targets retained, 2026-12-02:**
[journal 724.041](../journal/724.041-retained-operation-targets.md) records
`CheckedTypes.operations`, joining actual command/arithmetic occurrences
to the shared resolver's target classification. Resolved external paths and
actual builtin spellings survive; arithmetic discovery retains its existing
bare-call interpretation and intrinsic-word pruning. Calls still join their
definition/signature records, and missing IDs remain missing.
One new cross-pass test and the extended absent-ID assertion reject five
independently compiled mutations. The source fixture preserves native/C
behavior and byte-identical Janet/C artifacts against the frozen compiler.
The 13704-check gate preserves every identity and status.
This closes invocation-target retention, not complete arithmetic/conversion
interpretation, result/consumption channels, capture transport, admission
provenance, or serialization. Recognition is not a capability claim.

**Integer require classification repaired, 2026-12-02:**
[journal 724.042](../journal/724.042-integer-require-types.md) records the existing
native classifier defect reached while tracing conversion facts.
The common `:?` arm now preserves the subject's actual type, including
forwarded cells, while unconstrained slots stay unknown in retained scalar
metadata. Five dual-mode source regressions and the extended unknown-slot
API assertion fail against both the original and the compiled reversion.
The 13714-check gate adds exactly ten identities without changing prior
statuses. The native defect owner is closed on this branch; return-only
string conversion remains separately owned. This prerequisite does not
complete arithmetic/conversion retention or change the artifact schema.

**Assignment interpretations retained, 2026-12-02:**
[journal 724.043](../journal/724.043-retained-assignment-interpretations.md) records
`CheckedTypes.assignment_values` at the checker's existing assignment,
declaration and collection-element decisions. Source words keep their own
types: an admitted integer literal additionally retains its actual parsed
value and destination type. Collection roots retain kind/element types and
canonical array-conversion sources. Unconstrained destinations stay unknown;
each typing iteration rebuilds the facts, and missing IDs remain missing.
Two cross-pass API assertions join 39 known and six unconstrained facts to
source/binding metadata. Eight independently compiled loss/wrong-fact
controls fail as predicted. Both final legal fixtures preserve native/C
behavior and byte-identical Janet/C artifacts. The 13714-check gate preserves
every identity/status. Arithmetic/default/sink and binder interpretation,
remaining result/channel/provenance joins, and the aggregate package remain
open; this is not a second type checker or a serialized interface.

**Numeric inputs and binder interpretations retained, 2026-12-02:**
[journal 724.044](../journal/724.044-numeric-inputs-and-default-literals.md) records
source-linked integer operand admissions, checked default literal values
and actual for-binder types. Parsed literal values, typed inputs and the
existing return-only legacy disposition remain distinct. The scoped default
passes retain their own answers; body-produced maps rebuild at convergence,
and unidentified nodes gain no invented IDs. A checked default inside an
arithmetic intrinsic's String operand does not convert that word.
Two cross-pass API assertions reject eight independently compiled corruptions.
Real-CLI fixtures exposed two coupled DD72 defects: the signed decimal minimum
was rejected, and prefixed Int word defaults reached native's decimal-only
lowerer or C's runtime parser. The shared parser and typed-word construction
now preserve the checked values, including high-bit radix literals.
Four dual-mode specs, frozen-before evidence and three independent source
controls pin the repairs and String preservation. Known C output changes
intentionally; reverting only word canonicalization restores its original
bytes. The ordinary 13722-check gate adds exactly eight mode identities and
preserves every previous status. Pending DD134 binder typing and the separate
return-only String conversion repair remain unchanged. Complete arithmetic,
result/consumption, capture/provenance, descriptor, validation and driver
packaging work remains open; the artifact is still Janet schema 5.

**Arithmetic input types retained, 2026-12-02:**
[journal 724.045](../journal/724.045-retained-arithmetic-inputs.md) records
`CheckedTypes.arithmetic_inputs`, joining arithmetic source IDs to their
actual scalar/cell input types before conversion. Collection signatures,
grouped variable reads and forward-inferred private copies use the final
scoped environment; unconstrained slots remain unknown and absent IDs stay
absent. Invocation classification remains with the shared resolver.
Canonical root discovery and interpreted value traversal preserve intrinsic
word and quoted-map-key boundaries while still reaching arithmetic embedded
inside those words. The API assertion independently uses structural descent.
Two cross-pass assertions pin 25 known and two unknown inputs and reject
eight independently compiled corruptions. Both legal fixtures preserve
native/C behavior and byte-identical Janet/C artifacts. The initial quoted
`strlen` operand was an existing parser refusal, not a new language allowance
or a parser repair. The ordinary 13722-check gate preserves every identity
and status, with no new or retired specs. Complete conversion/result joins,
capture/provenance, descriptors, validation and the driver/export package
remain open.

**Checked-program handoff retained, 2026-12-02:**
[journal 724.046](../journal/724.046-retained-driver-handoff.md) records
`PreparedProgram`: readable/bound source, actual checked types, shared
function analyses and the final SSA result. Source-name correspondence,
canonical source descriptors and binding facts remain with that SSA owner;
the late ERR imports are not replaced with the earlier partial binding
record. Three API assertions pin source/bound/type/signature joins, final
ERR/descriptor facts and actual alternate-output gate provenance.
Nine independent compiled loss/corruption controls fail exactly as predicted.
Frozen-original/current CLI controls preserve all four output paths, native/C
execution and embedded source/IR/manifest bytes. Source and SSA taint
enforcement are recorded independently: IR/manifest outputs leave the SSA
gate unreached; source-only bypass still permits its enforcement in native/C;
full bypass is not labeled verified.

The driver package is delivered without changing admission or moving a
validation boundary. Complete conversion/result/consumption and capture
facts, other validation/target qualifications, control-destination export and
serialization remain open. Move body analyses out of lowering only where
necessary to share their result; update existing callers rather than cloning
them. Keep SSA construction on the bound program and preserve actual global
storage and temporary-name reservation invariants.

The [signal owner](ir-signal-plan-export.md) now owns source/runtime handling,
not export of native poll placement. The December 8
[backend-independent frontend](cpp-backend-independent-frontend.md) requirement
was superseded by DG's December 9 validated-IR clarification.
The [regex owner](cpp-regex-target-alignment.md) owns target-consistent
proof/admission. Missing facts cannot look like universal validity; native
observations remain distinct from source semantics and emission instructions.

**Actual stdout-capture sites retained, 2026-12-02:**
[journal 724.047](../journal/724.047-retained-capture-sites.md) records `CaptureSource`
on actual `CaptureStart` instructions and direct-pipe value destinations.
Named/external carriers preserve source-body metadata through lifting,
suppression and capture-condition reconstruction. The current lowering
origin distinguishes repeated calls and unused function templates; source
identity alone cannot select one transport. Runtime capture slots, transport
selection, completion and checks are unchanged.

Two cross-pass API assertions join source/bound bodies to nine storage
sites and separately distinguish three lowerings of one source capture.
Six independently compiled metadata-loss/conflation controls fail exactly
as predicted and are restored. The identical API/CLI fixtures preserve
native/C behavior and Janet/C/manifest bytes against the frozen compiler.
The 13722-check gate preserves every identity/status. Complete result and
consumption facts, frontend output-owner witnesses, file/direct-value
provenance and serialization remain open; the broad capture checkbox is
not closed by storage-site retention.

**Intrinsic verdicts and lowering-source joins retained, 2026-12-02:**
[journal 724.048](../journal/724.048-intrinsic-verdicts-and-source-joins.md) records
the shared presence/match/creation classifier and its retained answers on
checked operations. Defaulted lookups remain text-only; creation does not
inherit mandatory explicit lookup/regex consumption. Absence of this partial
fact says nothing about other result channels.

Actual statement, body-entry and redirect-proof origins retain AST metadata,
separately from diagnostic spans and parent lowering occurrences. Body-entry
records reuse that link. Two cross-pass assertions join checked verdicts and
actual command checks to source structure, distinguishing explicit discard,
handling, negation, repeated/template entries and an ERR best-effort call.
Seven independent compiled loss/conflation mechanisms fail, including a
call-site/body-span substitution. All mutations are restored; the final
observer repeats the four origin controls after complexity flattening.
Exact API/CLI fixtures preserve native/C behavior and artifact bytes.
The 13722-check gate preserves every identity/status. Complete result/
conversion/consumption and output-provenance export remain open.

**Frontend acquisition and output-owner facts retained, 2026-12-02:**
[journal 724.049](../journal/724.049-retained-frontend-input-facts.md) records the
actual `TaintAnalysis` in the checked package, including its classifier and
completed function summaries. Existing queries retain source-linked direct
values, buffer-eligible output and file reads; these are not allocated
capture transports or operand-cleanliness proofs. Function stdout retains
unowned paths, innermost shared owners and symbolic stdin dependence.
Analysis and unenforced diagnostics survive bypass independently of the
recorded enforcement state.

Three cross-pass assertions reject eight independently compiled loss/
conflation controls, all restored. Exact API/CLI fixtures preserve native/C
behavior and artifact bytes; the 13722-check gate preserves every identity
and status. Unqueried sites remain unavailable, not clean. Contextual
per-site output witnesses, reader/control facts, complete result/consumption
joins and serialization remain open.

**Lexical loop destinations and executable body barriers, 2026-12-02:**
[journal 724.050](../journal/724.050-loop-destinations-and-body-boundaries.md) records
`LoopControlAnalysis`, retained with taint analysis in `SemanticAnalysis`.
The existing SB5081/SB5097 walk records source and destination metadata only
after validation, using the shared count decoder. C-for initialization stays
outside its new loop; named and anonymous executable bodies start fresh.
These are lexical facts, including unused definitions and structural dead
suffixes, not a second reachability analysis.

The real-CLI fixture exposed the already-owned counted-jump lowering defect
in named calls as well as captures. The canonical `lower_body` now saves,
clears and restores the caller's loop stack without changing return or
self-tail ownership. Seven dual-mode source regressions cover ordinary,
integer, self-tail and captured calls, nested captures, caller-stack
restoration and the legal adjacent-attest counterpart of the original bug.
Original-compiler and repair-only reversion controls fail all seven in both
modes, with and without taint enforcement. Four API assertions reject five
independently compiled metadata-loss/boundary mutations. All mutations are
restored; the 13736-check gate adds exactly fourteen mode IDs and preserves
all 13722 prior identities/statuses. Complete contextual output/reader,
result/consumption, target and serialization joins remain open.

**Capture value/stdout selections retained, 2026-12-02:**
[journal 724.051](../journal/724.051-capture-results-and-regex-isolation.md) records
`SsaProgram.capture_results`, keyed by existing source-body identities.
Selection travels with the actual direct value or is recorded by the
stdout-producing lowerer. Intrinsics reuse the shared `ArithDenotation`;
integer functions retain their returned integer independently of stdout
side effects. Optimized echo is still stdout, and `for ... $(keys ...)`
is structural collection iteration rather than a scalar capture.

Two preparation assertions reject five independently compiled loss/
conflation controls. The optimized-echo mutation fails both assertions:
the second fixture also uses optimized echo around its nested integer
operand. Repeated/template lowerings share source-level result selection,
not per-occurrence transport. Exact real-CLI fixtures preserve native/C
behavior and all 24 compared artifact payloads.

The ordinary unit phase exposed a real compiler-only C regex race. The
global parser, error buffer and jump target now share one Rust mutex for
the complete validation transaction. The new concurrent API regression
crashes on the unfixed wrapper and under an early-unlock control; the
restored repair passes without serializing tests or changing the runtime.
The ordinary gate passes rows `8143082-8156817`, preserving all 13736
identities/statuses with thirteen existing C skips; units pass 290/27/20.
This does not complete result consumption, contextual output/reader facts,
target qualification or serialization. The redirected integer-capture bug
keeps its existing independent native owner.

**Typed lowering result contexts retained, 2026-12-02:**
[journal 724.052](../journal/724.052-typed-result-contexts.md) records the replacement
of `VersionState.in_condition` with `ResultContext`. Every former zero/nonzero
consumer reads the same typed authority; scoped save/restore retains the
enclosing reason without changing behavior. Each actual `lower_one` entry
annotates its own `SourceOrigin`, preserving repeated/template occurrences.
Condition prefixes and named/anonymous bodies keep their existing barriers.

An extended source-origin assertion and a new context-boundary assertion
reject eight independently compiled controls, all restored. Fabricating an
ordinary context on every origin fails both assertions, not only the one
initially predicted: the anonymous body's entry becomes an extra context.
Exact API/CLI fixtures preserve native/C behavior and all twelve artifact
payloads, including the existing fixture's deliberate exit 9.
The ordinary gate passes rows `8156818-8170553`, preserving every one of
13736 identities/statuses; compiler/companion units pass 291/27/20.

These are lowering-entry contexts, not complete source consumption facts.
`Statement` does not mean that an operation has a result or is checked;
explicit discard and best-effort remain separate. Body-entry, redirect-proof
and paths that bypass statement lowering do not gain fabricated contexts.
Full conversion/channel/check joins, contextual output/reader witnesses,
target qualification and serialization remain open.

**Contextual input observations retained, 2026-12-02:**
[journal 724.053](../journal/724.053-contextual-input-observations.md) records
`TaintAnalysis.input_observations`. Existing output queries retain their
paths, supplied stdin context and resolved origins; reader transfers retain
their actual argument/stdin/pipeline selection and canonical target.
Equal visits are deduplicated without unioning or overwriting distinct
observations. Missing source IDs stay absent. Summary/probe observations
are not runtime states, transport selections or complete cleanliness facts.

Three new preparation assertions and the extended bypass assertion reject
eight independently compiled loss/conflation controls, all restored.
The fixture explicitly distinguishes a buffered nested capture's acquisition
from its absent output-ownership query while retaining its inner fd reader.
Exact before/current native/C behavior and all six artifact payloads agree.
The ordinary gate passes rows `8170554-8184289`, preserving every one of
13736 identities/statuses; units pass 294/27/20. Complete result/conversion/
check joins, target qualification and serialization remain open.

## Proof

Use real source specs for correspondence, result/arity/slot preservation,
scope collisions, current checked binder types, C-for semantics, and both
native/C behavior. Direct API tests are reserved for impossible source
shapes and cross-pass invariants. Require focused before/reversion controls,
existing totality/complexity checks, and the predicted native spec gate.
The producer task adds serialization/artifact assertions; do not create a
rival test suite that bypasses normal validation.
