title: "Make the source-to-C++ path independent of native compilation"
status: done
outcome: superseded
superseded-by: DD140.16
priority: P1
depends:
  - cpp-first-generated-slice
gates:
  - "real source compiles and executes through C++ without native lowering, codegen or runtime"
  - "the required document contains source structure and shared language facts, not native execution observations"
  - "language checking remains enforced without a consumer-private duplicate analyzer"
  - "generated functions and control flow remain recognizable and operational behavior is library-owned"
  - "existing generated behavior, explicit target differences and native behavior are preserved"
original-path: "notes-exp/tasks/cpp-backend-independent-frontend.md"

**Adoption context (2026-12-17).** This task keeps its recorded disposition
and owns the same component work in `notes/tasks/`. [Journal 724](../journal/724-cpp-main-adoption.md)
records main integration and successful IR10 acceptance. Measurements
below are historical, not renewed acceptance. [DD139](../decisions/DD139-capture-single-producer.md)
supersedes anonymous-capture requirements; its isolated `$(exec f)` ~~remains
pending under capture-exec-fork~~ is native since
[capture-exec-fork](capture-exec-fork.md) (journal 725). JSON11 lists it in
`isolated_captures`; the C++ consumer refuses it until
[cpp-language-completion](cpp-language-completion.md) delivers it.

# Backend-independent source-to-C++ compilation

## Superseded by the validated-IR boundary, 2026-12-09

DG clarified that removing the native backend was hyperbole. The transpiler
may depend on another producer to generate, validate and vouchsafe legal IR;
a native-free source-to-IR pipeline is not required.
[DD#140.16](../decisions/DD140.16-current-main-and-structured-json-ir.md#validated-ir-boundary-clarified-2026-12-09)
records the corrected boundary.

This owner is closed by scope clarification, not by delivering its original
endpoint. Keep the completed source-fact ownership and scratch-check work.
Do not continue migrating the remaining checks or build a new frontend flow
model merely to satisfy this withdrawn requirement. Existing upstream checks
stay enforced. The consumer still emits source-shaped C++ rather than
replaying native instructions or duplicating source-language validation.

Signals and remaining language/runtime families no longer depend on this
owner. Their own semantics and generated-execution obligations remain open.
The original scope and completed increments below are retained as history.

## Original requirement

DG's December 8 clarification in
[DD#140.16](../decisions/DD140.16-current-main-and-structured-json-ir.md#backend-independence-clarified-2026-12-08)
applies to the whole compilation path: retaining the parser and the language
checks needed by this target must suffice without the native compiler.
The independent Rust consumer already has no compiler-crate dependency,
but its input still requires native preparation. That is not the requested
independence.

This owner follows the delivered JSON/consumer milestones; it does not
invalidate their bounded results. The existing
[signal owner](ir-signal-plan-export.md) retains generated signal behavior
and its execution obligations, rather than becoming a second frontend owner.

## Actual dependencies to remove

Inspected at `f03720f3`; these are source observations, not a new execution
measurement:

| Dependency | Current producer/consumer | Required separation |
|---|---|---|
| Preparation/admission | `lib.rs::prepare_program` invokes lowering, scratch/regex/terminal SSA checks; export then runs the SSA taint backstop | Shared language checks must be usable without native preparation; do not merely bypass the existing checks |
| Binding properties, descriptors, dependencies | `emit_ir/facts.rs::emit` reads them through `PreparedProgram.ssa` | Preserve canonical frontend identities, resolved targets and source-FD reservations independently of native storage |
| Private initialization | `checked/lowering.rs::validate_lowering` builds body entries from native initialization/origin records | Use lexical ownership and required meaningful-zero lifetime semantics, not an observed native assignment sequence |
| Capture results | `Checked::new` indexes native `capture_results`; expression emission consumes them | Retain canonical value-versus-stdout meaning in source facts; buffer eligibility and taint remain distinct |
| Reader completion | `index_reader_pipelines` joins native launch/finish instructions by site | Source pipeline/result meaning and runtime-owned close/wait/checking must suffice without native instruction visits |
| Exec targets | Consumer emission uses the retained native-lowering exec-target field | Keep actual command resolution as a shared frontend fact; do not re-resolve it privately in C++ |
| Other admission joins | Native result contexts, handler inputs, EXIT-signal sets and ERR-attempt observations are decoded/checked | Separate necessary source semantics from native diagnostic evidence; unsupported source constructs must still refuse |

Source identities, types, function summaries, binding ownership, loop-transfer
destinations and acquisition/input classifications already have shared
producers. Reuse those authorities. Do not fork walkers or turn native
storage/checkpoint choices into a nominally frontend interface.

## Progress: canonical source ownership, 2026-12-09

`CheckedSource` now owns the resolver's original `SourceNames` and the
canonical const/scratch declaration facts, contextual ERR imports, source
global identities and source-FD reservations, resolved dependencies and
source-keyed exec targets.
`prepare_source` runs the existing shared source passes and
collectors without entering native lowering; `prepare_program` consumes that
package for its unchanged native preparation and later checks. Native lowering
uses the retained global/descriptor sets and command facts instead of collecting
or resolving them again.
JSON9 names, const/scratch properties, ERR imports, global storage categories
and source descriptors no longer depend on native copies. Storage categories
use actual checked types, not a second inference pass.
[Journal 724.082](../journal/724.082-canonical-source-preparation.md) records this
separation's first unit; [journal 724.083](../journal/724.083-source-program-properties.md)
records global/descriptor ownership and its independent controls.
[Journal 724.084](../journal/724.084-source-command-resolution.md)'s command-resolution
unit also makes manifests and both existing JSON9 command-fact fields
independent of native state. The exec-target field keeps its legacy
`native_lowering` location; moving its producer does not yet replace the complete
serialized contract.

Private C++ declarations now use the existing checked lexical owners and
binding types directly. The consumer no longer reconstructs a declaration
inventory from native initialization visits or requires a complete native
initialization list. Named/capture entry still initializes only newly owned
locals; globals, inherited locals, arguments, slots and predicate binders
retain their separate lifetimes. JSON9's array field remains required and
supplied observations retain their consistency checks. No new ownership
analysis, source fact or wire shape was needed.
[Journal 724.085](../journal/724.085-source-private-entry.md) records the source-owner
join and its independent consumer controls.
The zero-change 13,790-check ordinary gate and fresh GCC slice pass, including
216 boundary cases. This closes the private-declaration dependency, not the
remaining capture/reader/admission joins or the complete frontend requirement.

Capture selection now uses the existing frontend acquisition's `Value` or
`Output` classification and the containing expression's actual checked scalar
type. The consumer's native capture-result map is gone. Empty native evidence
preserves generated C++; supplied observations must still join the correct
source/body/parent and agree on channel and type. The JSON9 field remains
required, and missing or unresolved source acquisitions refuse explicitly.
No new classifier, producer fact, wire shape or native behavior was needed.
[Journal 724.086](../journal/724.086-source-capture-results.md) records the source-fact
join and its independent controls. The zero-change 13,790-check ordinary gate
and fresh GCC slice pass, including 223 boundary cases; the frozen-input run
preserves all 119 accepted C++ files exactly. At that milestone, reader
completion, admission, synthetic properties and native-free compilation
remained open.

Parent-reader selection and verdict participation now come from the final
checked source operation/loop and its stage marks. Ordinary pipelines and
sole parent-reader captures use the same source query, not a native reader
map. JSON9's observation field remains required; empty evidence preserves
generated C++. Supplied launches still require normal completion at every
site, with repeated visits agreeing both with each other and the source.
Reader input/target joins, process ownership and close/wait/checking are
unchanged. [Journal 724.087](../journal/724.087-source-reader-selection.md) records
this bounded migration and its independent controls. The zero-change native
gate and fresh GCC slice pass, including 228 boundary cases.

Handler admission now uses source handler presence without requiring matching
native handler-input rows. Existing emission already uses source bodies and
checked global bindings/types. JSON9 still requires the field, and supplied
entries retain handler-presence, duplicate, global-binding and native-variable
checks. Required ERR imports remain separate and cannot be omitted.
[Journal 724.088](../journal/724.088-source-handler-admission.md) records nine new
boundary cases, the original-consumer failures and two independently compiled
regression controls. The zero-change native gate and fresh GCC slice pass,
including 237 boundary cases. All 119 frozen documents preserve exact C++ bytes
and silent `--check` with all eight native execution-evidence arrays empty,
retaining canonical source exec targets. This is consumer preservation for
the admitted corpus, not proof of native-free source admission.

Canonical contextual ERR imports now run after successful source checking and
remain in `CheckedSource.binding_facts`. Native lowering consumes its existing
clone; JSON9 exports the source-owned set, not the native copy. Absent ERR and
present-empty imports remain distinct. The actual readonly/terminal/signal
checks retain their existing positions; this is fact ownership, not migration
of those safety gates. [Journal 724.089](../journal/724.089-source-err-imports.md)
records the source/export/native-consumption assertions and independent controls.

Scratch write admission now runs before lowering for collection actuals,
including forwarded/remapped slots. The existing direct slot summary now uses
the canonical mutation inventory, not the declaration inventory that omitted
`unset` and capture-body writes. Readonly scratch calls and ordinary mutable
actuals remain legal. The native SSA guard stays as a lowering backstop;
caught-scratch read permissions still depend on native regex proof.
[Journal 724.090](../journal/724.090-source-scratch-slot-checking.md) records the
source-only assertion, original-before failure, compiled inventory/forwarding
controls and real-CLI refusals with native lowering made unavailable. No new
source fact, wire shape or consumer-private analysis was needed.

Lowering-created immutable identities and remaining lowering observations still
use their existing producers. Source const/scratch identities cannot replace
synthetic argument collections.

The delivery boxes below remain open. The CLI still enters native preparation,
the remaining caught-scratch/regex/terminal/SSA-taint gates have not migrated, and
neither a native-free build nor a replacement serialized contract is delivered.

## Original delivery gates (withdrawn)

- [ ] Audit the actual required producer/consumer joins above and give each
  semantic fact a backend-independent producer. Native observations may
  remain optional diagnostics outside the required translation contract.
- [ ] Preserve the source safety obligations now enforced by SSA-based
  checks, including scratch writes, regex proof, taint and handler incoming
  states. Moving or sharing existing analysis is not permission to silently
  remove a check, trust edited metadata, or add a second consumer taint checker.
- [ ] Separate checked source preparation from native lowering/artifact
  preparation. Native/C callers continue to receive their required checks
  and storage facts; C++ compilation does not need those backend passes.
- [ ] Revise the serialized contract and all dependent readers coherently.
  Coordinate shared frontend/wire changes with the trace track before
  implementation; preserve explicit version and unavailable-data handling.
- [ ] Keep source-shaped C++ functions, control flow and ordinary values.
  Put operational semantics in reusable libraries/runtime, with only
  source-structural glue in generated code. Do not introduce a native CFG
  interpreter, inlining replay, per-visit poll table or backend-specific ABI.
- [ ] Prove the real frontend -> serialized source/facts -> consumer -> C++
  build/run with native lowering, Cranelift and the native runtime unavailable.
  Include controls that expose an accidental dependency, not just a
  standalone reader consuming a fixture produced by the native pipeline.
- [ ] Preserve independently authored generated expectations and agreed
  native comparisons; pin invalid-source refusals as well as successful
  execution. Reconcile inventory, capability documentation and owners only
  to the extent actually delivered.

Internal factoring and staging are reversible implementation choices. A
genuine change to language behavior or an underdetermined consequential
interface still goes to DG. No new public mode, package layout, schema
version or validation-bypass policy is selected by this task.
