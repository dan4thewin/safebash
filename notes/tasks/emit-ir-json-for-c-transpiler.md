title: "Emit source-structured JSON IR for the external C++ transpiler"
status: done
outcome: pushed
priority: P1
depends:
  - ir-checked-source-facts
gates:
  - "`--emit-ir` writes JSON, with functions and control flow retained as structured source-level constructs"
  - "C-style for loops retain separate initialization, condition, update, and body sections"
  - "bindings, expression types, function signatures, and resolved callees are available without repeating compiler inference in the consumer"
  - "source names and locations remain usable beside the original script"
  - "effective result channels, source descriptors, and validation/target qualifications are explicit"
  - "unsupported schema versions and unavailable required capabilities cannot masquerade as usable facts"
  - "stdout IR and extracted embedded IR are byte-identical for the same source and options"
  - "native and existing C-backend behavior are preserved"
original-path: "notes-exp/tasks/emit-ir-json-for-c-transpiler.md"

**Adoption context (2026-12-17).** This task keeps its recorded disposition
and owns the same component work in `notes/tasks/`. [Journal 724](../journal/724-cpp-main-adoption.md)
records main integration and successful IR10 acceptance. Measurements
below are historical, not renewed acceptance. [DD139](../decisions/DD139-capture-single-producer.md)
supersedes anonymous-capture requirements; its isolated `$(exec f)` ~~remains
pending under capture-exec-fork~~ is native since
[capture-exec-fork](capture-exec-fork.md) (journal 725). JSON11 lists it in
`isolated_captures`; the C++ consumer refuses it until
[cpp-language-completion](cpp-language-completion.md) delivers it.

## Purpose and scope

This producer task originated in the independent C++ transpiler experiment.
Its records are now consolidated under `notes/`; the implementation points
below remain in the sash compiler and `sash-cpp/` remains a separate consumer.

Prepare the producer half of the independent Rust consumer that reads
`sash --emit-ir` and emits readable C++17. A source function should
remain a function; loops and branches should retain their recognizable
structure. The consumer must not have to reconstruct source control flow
from SSA or rediscover binding and type facts the compiler already knows.

Switch the existing output to JSON. Keep one `--emit-ir` path, not separate
Janet and JSON implementations. The output remains data, not executable
code, and the structural node kinds continue to describe the compiler IR.
Add semantic facts separately from those structural kinds.

The front end is undergoing active bug fixes. This task does not wait for
that work to finish, freeze today's accepted programs, or take ownership
of unrelated fixes. Integrate with the shared analyses present when this
is implemented. A correction to those analyses must reach the export
without a second implementation needing the same correction.

[DD#140.16](../decisions/DD140.16-current-main-and-structured-json-ir.md) records
DG's acceptance on 2026-12-01 and releases this formerly uncommitted draft
for publication. The [roadmap](cpp-current-main-roadmap.md) pins current
native main, not the older compiler present in this checkout.

The [source/fact prerequisite](ir-checked-source-facts.md) owns the frontend
changes detailed in sections 2-4 below; this task owns their serialized
contract, artifact integration, documentation, and source-driven assertions.
These sections are interface requirements, not duplicate implementation owners.

The prerequisite supplies the retained `PreparedProgram` handoff and its
actual shared source/type/function/lowering facts. JSON version 6 first
serialized that package after the shared SSA taint backstop, under DG's
DD#140.16 ruling. `PreparedArtifacts` supplies the exact same text to stdout or
native embedding. Manifest inspection retains its earlier boundary.
[The wire reference](../../docs/IR.md) documents the vocabulary, joins,
qualifications and unavailable capabilities;
[journal 724.054](../journal/724.054-structured-json-ir.md) records implementation
and controls. The ordinary gate accepts rows `8184290-8198043`: exactly
forty additions, twenty-two intended retirements, no flips, 13,754 checks
and twenty-two skips. All 13,714 retained statuses are unchanged. This
closed the producer, not independent generated-C++ acceptance.

DG's December 9 [validated-IR clarification](../decisions/DD140.16-current-main-and-structured-json-ir.md#validated-ir-boundary-clarified-2026-12-09)
supersedes the [native-free migration owner](cpp-backend-independent-frontend.md).
The producer may use native lowering and its existing checks to generate and
vouchsafe this document. The consumer trusts source validity rather than
duplicating those checks; native observations still are not translation
instructions.

[Regex alignment](cpp-regex-target-alignment.md) subsequently delivers JSON7,
removing the old regex dialect/proof placeholders rather than exporting
certificates. Frontend proof stays shared; selected-engine literal syntax
validation belongs to the consumer. Independent generated acceptance is
recorded in journals [724.055](../journal/724.055-first-generated-cpp-slice.md) and
[724.057](../journal/724.057-target-regex-alignment.md).
[Journal 724.062](../journal/724.062-generated-stage-redirects.md) adds JSON8's retained
stage-redirect timing and selective parent snapshots without re-inferring them.

This task does not implement the consumer, select C++ calling conventions,
or change source-language policy. The C++17 runtime is already selected and
substantially implemented; its current-main migration has a separate owner.

## Finding the relevant code later

Paths and symbols below are discovery hints, not fixed interfaces. Find the
current owner of each responsibility, even if files have split or helpers
have been renamed. Use the source index and callers to follow the flow;
do not apply edits by historical line number.

| Responsibility | Where to start | Recognizable behavior to find |
|---|---|---|
| Current IR serialization | `sash/src/emit_ir.rs` and `emit_ir/facts/` | Exhaustive JSON8 source rendering plus separately linked retained facts; source-shaped C-for and optional EXIT/ERR |
| Compiler orchestration | `sash/src/lib.rs`; `prepare_program`, `run_ssa_taint_gate`, `prepare_artifacts` | Retains PreparedProgram, checks SSA before JSON export, and builds one PreparedArtifacts payload |
| Lexical identity | `sash/src/bindings.rs`; currently `resolve` and `SourceNames` | Separates globals from function/capture locals, rewrites references and name operands, and remembers original spellings |
| Type facts | `sash/src/type_check.rs`; `CheckedTypes` and the checking entry point | Retains actual binding/element, occurrence, assignment, arithmetic-input, sink/default, loop-binder and signature facts at their shared producers |
| Effective result kind | `FnClass` and its shared classification callers | Distinguishes void/status/int, including forwarding; declared `Function.return_type` alone cannot supply this |
| Scalar argument signatures | `sash/src/function_facts.rs`; `FunctionFacts` and `analyze_arity` | Shared analysis retains a fixed argument range or variadic floor and definition defects; lowering uses the same result |
| Collection signatures | Currently in `sash/src/type_check.rs` | Propagates array/map and element types through collection-argument calls to a fixpoint |
| Callee and intrinsic meaning | `sash/src/resolve.rs`, the builtin classification in `ssa.rs`, and their callers | Resolves external paths, recognizes compiler-owned names, and distinguishes integer producers, string producers, and statements |
| High-level tree and shared walkers | `sash/src/ir.rs` | Statement/expression enums, body enumerators, scoped traversal, source locations, and helpers for builtin operand roles |
| C-style loop parsing | `sash/src/parse/parser.rs` and `parse/arith.rs` | The `for` branch followed by `((`; retains initialization, test, update and body in a first-class CFor |
| Loop lowering | `sash/src/transform/`, particularly control-flow lowering | Creates loop condition/body/exit blocks and records break/continue destinations |
| Re-lexed source positions | `sash/src/parse/`, especially scanner origins and span-building helpers | Translates positions inside captures, indices, and arithmetic back to the enclosing source |
| Source descriptors | `ir::program_referenced_fds` and its callers | Canonical whole-program source-FD reservation inventory, distinct from private runtime allocation |
| Signal semantics and native evidence | `TaintAnalysis.signal_pairs`, `signals::prepare`, and runtime lifecycle helpers | Legal source adjacency remains a language fact; native poll observations are not the C++ schedule. The signal owner now implements source/runtime behavior |
| Embedded artifacts | `sash/src/codegen/entry.rs`; `compile_to_object`, `Embedded`, and artifact embedding | Receives prepared strings from the driver without rerunning serialization |
| Artifact extraction | The `--extract` branch in the compiler CLI | Reads `.sash_ir` back from the ELF without interpreting or regenerating it |

Before implementing a phase, find these responsibilities in the current
tree and inspect their shared callers. Do not preserve an obsolete helper
merely because this plan names it.

## 1. Replace Janet emission with JSON

- [x] Publish the schema/operation vocabulary and a small real-source
  readable example before freezing the consumer contract. Allocate the next
  unused version; do not relabel changed JSON as the existing Janet schema.
- [x] Use `serde_json` for JSON construction and escaping. Add only the
  direct dependencies needed by the chosen serialization approach.
- [x] Keep explicit, exhaustive matches over the compiler's IR enums.
  Do not replace them with wildcard arms or debug-string serialization.
- [x] Preserve the existing structural vocabulary as string-valued node
  kinds. Keep functions, commands, wrappers, pipelines, dispatch arms,
  declarations, tests, and arithmetic as distinct structures.
- [x] Use ordinary JSON objects, arrays, strings, booleans, integers, and
  `null`. Preserve the distinction between an absent optional body and an
  empty body, and between an absent initializer and an empty string.
- [x] Keep numeric-looking word literals as strings. Emit actual arithmetic
  integer literals as exact signed integers, never through floating point.
- [x] Preserve all expression fields, optional operands, indices, modifiers,
  redirects, and declaration flags. Do not simplify away quote distinctions
  that affect operand interpretation.
- [x] Pretty-print deterministically with a final newline and no Janet
  comments or keyword syntax. Keep source statement and argument order;
  order inherently unordered fact collections deterministically.
- [x] Keep source names and essential checked types/result kinds easy to
  find beside the nested tree. IDs connect facts; they must not replace
  every human-readable operand with a table lookup. Avoid generated-name
  noise and unrelated host paths/timestamps in deterministic captures.
- [x] Document required fields, optional/unknown/unavailable distinctions,
  identity domains, supported capabilities, validation provenance, and target
  qualification. Unknown semantic tags/versions are refusal boundaries;
  a missing fact is not a false boolean, empty plan, or default type.
- [x] Update the CLI description, capture examples, and existing capture
  assertions as part of this phase.

Use the existing emitter as the coverage inventory, not as a reason to
retain hand-written string escaping. Serialization helpers should share
the handling of repeated structures such as statement lists, expressions,
optional children, and redirects.

The output should contain the source-structured program, its optional EXIT
and ERR bodies (absence distinct from empty),
and the facts described below. Compiler-internal temporary spellings and
SSA blocks are not substitutes for that program.

## 2. Retain C-style for loops through the front end

Add a first-class high-level C-style loop node, with separate parsed
initialization, condition, update, and body sections. Retain the ordinary
word-list `for` node and the `while`/`until` distinction.

- [x] Change the parser path that formerly assembled an initialization
  group and a while loop. Build the new node instead, using the existing
  arithmetic parsing and clause handling.
- [x] Represent omitted header clauses explicitly. Keep comma-expanded
  clause statements structured; do not export a header as source text that
  the consumer must parse again.
- [x] Extend the shared body enumerators and all affected total walkers.
  Cover header clauses as well as the body; do not make a new variant
  compile by adding catch-all arms.
- [x] Preserve the existing scope model: a loop introduces no lexical
  scope, and its control variable remains an ordinary binding.
- [x] Keep the existing distinction between arithmetic mutation clauses
  and condition clauses. A grouped condition still executes its leading
  mutations before evaluating its final predicate.
- [x] Lower the new node through the existing control-flow machinery,
  with an explicit update destination for continuation. Reuse shared loop
  helpers rather than keeping a second parser-time desugaring.
- [x] Account for nested loop transfers, returns, and redirect cleanup.
  Appending the update to a while body is not an adequate implementation
  of a C-style loop's continuation behavior.
- [x] Emit the four sections directly in JSON. Do not ask the consumer
  to recognize a loop from assignment patterns or repeated source lines.

The front-end change must preserve source-language meaning, not merely
produce the same-looking native blocks. Existing arithmetic and loop
behavior belongs to the current shared implementations.

Relevant decisions: DD#31 for arithmetic clause contexts, DD#68 for loop
forms, and DD#86 for scope. Brace versus `do`/`done` spelling need not
become a separate node: preserving the loop construct is the requirement.

## 3. Connect source nodes, bindings, and locations

Introduce capture-local identities for source nodes, lexical scopes,
bindings, and functions. Use one deterministic indexing/correspondence
mechanism, shared by the fact producers and emitter.

- [x] Index the structured tree before lexical rewriting obscures the
  connection to source references. Retain the correspondence through the
  bound copy used by the semantic passes.
- [x] Keep original source spelling separate from binding identity.
  Sibling functions may use the same local spelling without sharing a
  binding; a function's access to a global must identify that global.
- [x] Record owners for function locals, capture locals, argument
  collections, and collection slots. Control-flow bodies must not create
  fictitious scopes.
- [x] Include declaration and assignment targets, scalar references,
  subscript containers, collection identities, and builtin name operands.
  Do not resolve only the expressions spelled with `$`.
- [x] Connect positional argument sugar to the appropriate function's
  argument collection and index. Do not confuse it with the caller's
  arguments or top-level process arguments.
- [x] Keep an original name on the readable tree even when a fact refers
  to a binding ID. Do not make external tools decode generated prefixes.

These IDs need only identify things within a capture. Source line numbers,
variable spellings, and compiler temporary names are not sufficient
identities.

For source correspondence:

- [x] Carry statement and expression locations, not just statement lines.
  Preserve columns and exact byte ranges where the parser has them.
- [x] Retain origins for synthetic nodes and re-lexed fragments. Where only
  an enclosing location is known, describe that relationship instead of
  inventing an exact range.
- [x] Find the point where scanner positions are reduced to the
  high-level IR's line/column location. Preserve available information
  there, including the scanner's existing origin handling.
- [x] Ensure source names and locations survive the shared fact-building
  path used for both stdout and embedded captures.

The minimum does not require copying all original comments into the IR.
The location information should let a consumer associate constructs with
the source without making a second parser part of the transpiler.

## 4. Retain and export shared semantic facts

Have the existing front-end work return a reusable fact bundle. Keep
the source-named tree, bound correspondence, and facts together through
the compiler's output-selection path.

Do not build an exporter-private type checker, arity scanner, builtin
table, or binding resolver. If a body-only analysis currently lives
inside SSA lowering, move that analysis to a shared owner and update its
existing callers. The exporter consumes the same result.

### Binding and expression types

- [x] Export scalar string/int and string/int array/map distinctions.
  Include mutability and binding ownership.
- [x] Record expression types at the point where the shared analysis
  determines them. A final name-to-scalar-type map alone is insufficient.
- [x] Cover cells, collection slots, intrinsic results, function results,
  and command substitutions, including occurrences in defaults, redirects,
  conditions, and nested captures.
- [x] Preserve the difference between source string literals and integers.
  Do not infer a C++ parameter's numeric type from a numeric-looking word.

### Function signatures

- [x] Retain scalar argument minimum/maximum for fixed signatures, or
  the required floor for variadic signatures. Include trailing optional
  arguments rather than reducing every signature to one argument count.
- [x] Export collection argument count, slot identity, array/map kind,
  and string/int element type, using the shared call-graph result.
- [x] Connect collection arguments at each call to caller bindings and
  callee slots. Preserve forwarding and DD100's distinct-identity/transitive
  global nonaliasing rule; passing the same collection twice is rejected.
- [x] Export the shared effective void/status/int category, not only the
  declared result type. Preserve compatible forwarding, explicit result
  consumption/discard, and the distinction between full status and process
  byte. Stdout production is not a C++ string return.
- [x] Keep genuinely unknown slots of uncalled functions explicit.
  Do not invent a concrete collection type to complete the output.

The compiler already computes much of this information. Retain it instead
of collecting it again from source-named AST or discarding it after a
pass. Lowering should use that same information where applicable.

### Callees, captures, and operand roles

- [x] Identify user-function calls, compiler intrinsics, builtins, and
  external programs. Keep existing resolved external paths.
- [x] Identify a function call used as a bare arithmetic operand, not
  merely explicit arithmetic call nodes. The consumer must not have to
  guess whether a name denotes a variable or a zero-argument function.
- [x] Identify whether a capture obtains an integer result, an intrinsic
  string value, or captured stdout. Retain the structured captured body
  and its effects in the tree.
- [x] Preserve separate text/presence or text/match results where current
  operations supply them, versus value-only defaulted lookups. Preserve
  explicit best-effort and discard semantics without unchecking a body.
- [x] Export operand roles where the source tree carries an ordinary
  word but the operation consumes a binding or collection identity.
  Examples include `len`/`join`, read destinations, match output arrays,
  and collection arguments.
- [x] Keep these facts separate from structural node kinds. A command
  remains a command; do not replace the tree with execution templates or
  C++ runtime calls.
- [x] Preserve all existing structured parameter-expansion operands and
  modifiers. Explain their vocabulary alongside the emitter rather than
  requiring consumers to reverse-engineer encoded words.

The consumer still implements sash's operation semantics. This work removes
duplicated name, type, and signature inference; it does not move a second
backend into the producer or select a C++ representation for every operation.

### Execution metadata and staged capabilities

- [x] Export the canonical source-FD set and capture transport classification.
  Record actual global/private storage and lifetime ownership rather than
  asking the consumer to derive them from name prefixes.
- [x] Record which shared validation stages actually ran, including any
  bypass. DG selected the SSA taint backstop before export on 2026-12-02
  ([DD#140.16](../decisions/DD140.16-current-main-and-structured-json-ir.md)).
  Preserve the existing bypass scopes and `--manifest` admission; do not
  mark an unreached or bypassed check as passed. The old early-return
  `--emit-ir` behavior is the baseline to replace, not an open policy choice.
- [x] Keep unavailable shared [signal planning](ir-signal-plan-export.md)
  explicit; do not advertise missing metadata as an empty safe plan.
  The original JSON6 regex capability placeholder was subsequently removed
  by [regex alignment](cpp-regex-target-alignment.md): shared frontend flow
  proof is not an exported certificate, and the selected consumer engine
  validates literal syntax itself.

## 5. Carry the same capture through both output paths

- [x] Extend the compiler's existing front-end result flow so the stdout
  branch can access the tree and shared facts after the normal compiler
  work has completed. Do not introduce a separate front-end route just
  for IR emission.
- [x] Build capture text with one serializer from that shared result.
  Native compilation must receive the prepared capture for `.sash_ir`,
  rather than reconstructing facts privately inside code generation.
- [x] Keep artifact extraction a verbatim read. It must not reinterpret
  or regenerate the JSON.
- [x] Preserve the existing source and manifest artifacts and the
  nonempty IR artifact for an empty program.
- [x] Keep native SSA construction on the bound program and the shared
  analysis. Do not rebuild it from the source-named artifact tree.
- [x] Update all direct emitter callers and any object-generation callers
  affected by carrying prepared artifact text.

Find these integration points by following the `--emit-ir` branch and the
producer of `.sash_ir`; their signatures may differ by implementation time.
Do not leave a second, less informative capture path in native compilation.

## 6. Focused examples, documentation, and completion

Add a small set of source-driven specs for the producer behavior:

- [x] JSON strings with quotes, backslashes, controls, and non-ASCII text;
  exact large integer literals; absent versus empty values.
- [x] A source function retained once with calls left as calls; integer
  results distinguished from stdout captures.
- [x] Sibling same-named locals distinguished from each other, globals
  shared across functions, and a capture's local binding kept distinct.
- [x] Fixed, optional, and variadic scalar signatures; collection slot
  types, forwarded slots, and distinct collection arguments. A duplicated
  identity is a normal compiler rejection control.
- [x] Ordinary for-in, while/until, and C-style for; omitted clauses,
  grouped condition mutations, continuation through the update, and
  nested loop transfers.
- [x] Binding-valued builtin operands, cell types, and captures nested
  inside expressions or redirects.
- [x] Matching stdout and extracted embedded JSON, including EXIT/ERR and the
  empty program.
- [x] Effective status versus void/int, separate lookup/regex result
  channels, referenced descriptors, and explicit capability/validation facts.
- [x] Deterministic complete captures plus human review of representative
  functions, source names, loop headers, and operation vocabulary. Structural
  assertions alone do not prove readability or consumer sufficiency.

Read JSON structurally in these assertions rather than matching incidental
whitespace. Keep ordinary end-to-end coverage in the existing spec harness.
Retain direct emitter tests only where source cannot exercise the claim.
Use current task/test conventions when assigning spec IDs and running the
unit and full spec gates; do not bake today's counts into this plan.

The formerly supplied `~/src/safebash/_tmp/diskprep.ir` is historical
orientation, not a current-schema or language authority and not a required
installed fixture. Its useful roles can be represented by harmless programs:

| Example role | Current name | What the richer export should make straightforward |
|---|---|---|
| Thin external wrapper with forwarded arguments | `Parted` | A real function, its globals, variadic arguments, and an external callee |
| Partition-number loop | `erase_part_table` | A C-style loop with header sections distinct from its body |
| Pipeline filling a local collection before an integer return | `get_part_count` | Reader destination identity, collection type, and integer result |
| Option-array traversal and string dispatch | `parse_args` | Function-local collections, cell types, loop updates, and dispatch structure |
| Process cleanup | Historical END body | Derive a new legal EXIT/ERR specimen; do not automatically rename END |

The example's path and function names may change. Find it by those roles;
derive small, harmless source specimens for automated coverage. Never run
its disk preparation or service-management commands as part of this task,
and do not add the local capture as a tracked fixture.

Update the current descriptions of IR emission in CLI help,
`docs/GUIDE.md`, `docs/sash.1`, and the contributor notes. Reconcile DD#104
in place for JSON plus the separate fact layer, retaining its data-only
and exhaustive-capture principles. Update the DD#109 artifact description
where necessary. Explain the retained C-style loop node beside the
parser/IR/lowering architecture.

Completion means the external consumer can read one JSON document and find
the original program structure, lexical identities, resolved operation
targets, types, and signatures without importing compiler internals or
reconstructing those facts from strings and SSA. The
[first generated slice](cpp-first-generated-slice.md) is the independent
integration proof; a JSON-only green gate does not close that milestone.
