# How sash works

**safebash** is the language; **sash** is its compiler. This guide maps the
implemented compiler and runtime, rather than specifying the language or
cataloguing planned features. Start with the [README](../README.md) for
building and running programs.

The [design decisions](../notes/decisions/) record intended semantics.
Acceptance of a decision does not establish that its implementation has
shipped: [status](../notes/status.md) and [tasks](../notes/tasks/) track that
distinction. The [review checklist](REVIEW.md) describes what to verify
when changing this implementation.

[DD136 ERR-owned call attempts](../notes/decisions/DD136-err-call-attempts.md)
and checked value disposal are implemented and accepted on main.

## Tools and trust boundaries

`sash` accepts safebash source, conventionally named `.sb`. It is not a
Bash compatibility frontend. The separate
[`sash-convert`](../sash-convert/) tool parses Bash with stock tree-sitter-bash
and uses ShellCheck findings to assist conversion. Its mechanical rewrites
and `CHECK`/`MANUAL` annotations require review; they do not exempt converted
source from compiler checks.

`sash-expand` is a separate, non-executing assignment-file loader, not a
language frontend. Stock tree-sitter-bash supplies syntax; a closed evaluator
accepts only a well-behaved subset of assignment words and safe parameter
operations. It refuses parser recovery and unsupported constructs, including
inside unselected operands, rather than sourcing configuration. It reads a
file or stdin and emits each input-assigned name once with its final value.
Default line output maps each value LF to one space; `-0` / `--null`
preserves values exactly with NUL record separators. This is serialization
only: both modes evaluate the same values.
The [manual](sash-expand.1) defines quoting, patterns and parser limitations.
Its real-CLI tests live in `sash-expand/tests`, not the language spec suite.
This dependency does not reintroduce tree-sitter into the native compiler.

The root Cargo workspace contains `sash`, `sash-convert` and `sash-expand`.
[`sash-rt`](../sash-rt/) is a separate workspace producing the static runtime
archive. [`sash-trace`](../sash-trace/README.md) is a separate
workspace that reads only serialized IR and imports no compiler code. Build
instructions and development procedures live in the README and
[AGENTS.md](../AGENTS.md#build-and-test).

Compilation provides static checks, not a sandbox or a proof that an
author's validation predicate is sufficient. Forced reads (`:!`) and
taint-disable switches bypass taint protection rather than validate data.
External programs retain their own behavior and operating-system
permissions. Absolute command paths do not freeze the target filesystem or
bundle those programs into the executable.

Signing, integrity enforcement and reproducible-build infrastructure are
separate deployment concerns. Embedding source makes an artifact inspectable;
it does not authenticate that source or make compilation tamper-evident.

## Compilation pipeline

[`main.rs`](../sash/src/main.rs) delegates to `cli_main` in
[`lib.rs`](../sash/src/lib.rs). The driver owns the sequencing and gates:

```text
safebash source (.sb)
    parse -> Program (AST)
    structural validation
    external command resolution
    lexical binding resolution
    semantic validation + type checking
    AST -> SSA, once, using CheckedTypes
    scratch-write checks
    signal planning
    immutable regex / direct redirect proofs + caught-scratch read checks
    terminal/entry checks + dead-variable checks
        +-- --manifest: dependency inspection
        `-- SSA taint verification
              +-- --emit-ir -> prepared JSON source tree + linked facts
              +-- target Cranelift ISA -> object -> linker + sash-rt -> static ELF
              `-- --emit-c -> C source
```

The hand-written parser uses a logos lexer and recursive descent. It
produces the AST directly: there is no compiler CST or Bash-coercion pass.
The code calls this AST its **IR**; it is distinct from the later SSA.
C-style loops retain initialization,
condition, update and body as separate sections. Shared loop lowering gives
body fall-through and targeted `continue` edges one update destination;
omitted source clauses remain omitted in artifacts.
Structural refusals precede command resolution so an unsupported form
gets its own diagnostic rather than an error about its leftover tokens.

Command resolution rewrites external command heads to absolute paths before
semantic analysis. Lexical resolution then creates a compiler copy with
distinct binding identities. The pre-binding AST and original source remain
available for artifacts and source-facing names.

`SourceNames` retains binding/source-name records
and a deterministic function/predicate ownership graph. Namespace
generation uses that graph rather than decoding mangled identifiers.
Structural bodies add no scope; main/EXIT/ERR share global identities.
Owner records link to the corresponding main body, function definition or
predicate node. A capture is no scope
([DD139](../notes/decisions/DD139-capture-single-producer.md)): its producer
resolves in the enclosing one.

Each identified source occurrence also records its lexical context, not
necessarily the owner of the binding it references. A named function owns
its `args`/A-E input context; predicates inherit those inputs
independently of their private-name ownership, and a capture's producer
reads its enclosing scope's. Scratch facts link to the
actual declarator or constructing statement, keeping diagnostic spans
separate. Binding occurrences retain explicit ordinary, argument-collection
or slot references and their operand roles. Name operands, collection
arguments, targets and ordinary values stay distinct; a role is not a
read/write-effect summary. Arithmetic literal operands share the validator's
denotation rule instead of being mistaken for local names.

Lowering preserves source-body roots through named body carriers; a
capture's producer is lowered in place and carries no body. Its existing
origin records link actual meaningful-zero private
initializations to the body entries that produced them, including repeated
calls and self-tail entry. Globals, arguments, slots and live enclosing
locals keep their existing lifetimes. This retains the existing producer's
answer rather than introducing another lifetime analysis. The
[JSON artifact](IR.md) exposes these retained facts separately from its
source-shaped tree.

The independent
[`sash-to-cpp`](../sash-cpp/transpiler/README.md)
Rust consumer and C++17 runtime live in-tree under `sash-cpp/`.
The consumer reads the shared JSON16 contract without importing
compiler internals or linking the native runtime. Its supported slice emits
real C++17 functions, typed references, structured control and private EXIT/ERR
callbacks over the separate C++ runtime. The linked capability manifest, not
that runtime's wider API inventory, defines admission. Captures contain one
producer under DD139, not private bodies; removed capture-scope/origin records
are not reconstructed by the consumer. Native-only tracing, generated signals,
ERR attempts and DD141's named parameters remain outside this target's
supported slice.
[Journal 724](../notes/journal/724-cpp-main-adoption.md) records adoption and
successful IR10 acceptance. Historical C++/trace evidence now lives in
`notes/journal/724.*`, its decisions in `notes/decisions/DD140.*`, and its
unfinished owners in `notes/tasks/`.

Statement, body-entry and redirect-proof origins now also retain their
actual AST node metadata. Parent origin IDs identify lowering occurrences,
not source nodes: repeated calls stay distinct. Body entries keep their
call-site diagnostic spans separately from the source body's identity.

Actual stdout-storage captures also retain source-body links and the
enclosing lowering origin. `CaptureStart` keeps those links beside its
selected buffer/kernel route; direct external captures retain them on the
pipeline's value destination. Repeated calls and unused function templates
can lower one source body differently, so these are occurrence facts, not
one transport inferred from a source ID.
Integer returns and intrinsic values do not gain fictitious storage-capture
sites. A sole echo uses the ordinary buffered producer route, so
its real storage site is retained and capture completion removes trailing LF
just as for other stdout captures. The former concatenation shortcut bypassed
that completion. Direct value/stdout selections, statement-entry result
contexts and contextual output/reader observations remain separate facts,
not one guessed capture classification.

The retained frontend `TaintAnalysis` keeps its actual function summaries
and output classifier. Existing capture/file classification queries record
their source IDs and origins: direct values distinguish new input taint,
output bodies distinguish buffer eligibility, and file reads remain explicit.
A classification that introduces no new taint does not prove its operands
clean; buffer eligibility is not proof that lowering allocated a buffer.
Missing records are unavailable facts, not clean defaults.
Function stdout summaries retain unowned paths, innermost shared owners and
symbolic stdin dependence. These are ownership witnesses, not transport or
descriptor-isolation proofs. Analysis survives taint bypass, including its
unenforced diagnostics, while enforcement remains separately recorded.

The shared intrinsic classifier distinguishes presence (`arg`/`getenv`),
match (`match`/`sub`/`gsub`) and operation (`mkdtemp`/`getcwd`) verdicts.
Checked command operations retain that answer; defaulted lookups have no
presence verdict. Existing capture checks use the same classification without
conflating the operational checking policy with mandatory explicit
lookup/regex handling.
This is partial result metadata, not a resultless classification for every
operation without an intrinsic verdict. Source discard, handling, negation
and best-effort remain distinct from an SSA command's operational check flag.

The shared `BindingFacts` record retains actual const declaration targets,
scratch construction facts and contextual ERR imports. Lowering consumes
the retained identities instead of rescanning declarations or imports.
Source preparation retains the canonical import set after successful source
checking; the existing late ERR gate consumes it. Missing facts are not an
empty set. These are independent properties:
const and scratch can overlap, while an ERR import is readonly only in that
handler context, not universally immutable.

Source checking also rejects scratch mutation through collection arguments,
using the canonical mutation inventory and existing forwarded-slot summaries.
That inventory includes `unset`; a capture's producer writes nothing itself
(SB5113, DD139). The native
SSA scratch check remains a lowering backstop; caught-scratch read permissions
still depend on native regex proof.

Parser-assigned node IDs travel directly with statements, bodies, declaration
targets, expressions, arithmetic and tests through cloning and resolution.
Their origins distinguish exact half-open line/byte-column ranges, enclosing
locations for reconstructed text, and generated nodes; diagnostic spans stay
separate. PATH resolution also retains the original command spelling.
IDs identify occurrences within one parse, not across source edits. JSON
version 16 links these source occurrences to the retained checked facts;
canonical binding IDs and lowering-origin IDs have distinct namespaces.

`CheckedTypes` is the type checker's result, not a hint to a second inference
pass. The driver's `prepare_source` retains the readable and
bound trees, canonical `SourceNames`, const/scratch facts, contextual ERR
imports, actual checked types, source global identities, source-FD reservations,
resolved command dependencies/exec targets and shared function/semantic analyses in
`CheckedSource`, without invoking native lowering. `prepare_program` adds the
final `SsaProgram` and existing lower-dependent admission checks. Lowering consumes
those same source facts and keeps a name-table copy for its existing consumers.
The canonical global, descriptor and ERR-import collectors run after source
checking; lowering does not reconstruct their sets. JSON exports those source
facts and projects global storage categories through the actual `CheckedTypes`.
Command facts come from the canonical source resolver. Native lowering consumes
its resolved heads and source-keyed exec targets instead of resolving again;
JSON and manifests use its dependency set, including absolute exec targets.
The synthetic success shared by omitted C-for conditions and background-list
placeholders is the in-process `:`, not a PATH-dependent external `true`.
Lowering-created immutable identities still come from SSA, separately from
source const/scratch declarations and contextual ERR imports.
Signal planning and handler checks retain their existing order. The IR producer
may keep these native dependencies: the C++ consumer receives validated IR and
does not require a separate native-free source-to-IR implementation.

The package records source-taint enforcement separately from the SSA gate.
IR, native and C output reach the shared backstop; `--no-taint` records
bypass rather than successful verification. `--no-taint-cst` bypasses source
enforcement only. Source taint analysis is still computed under bypass.
Manifest retains its earlier admission boundary. The driver renders the
manifest once, for `--manifest` or native embedding, and the IR only for
`--emit-ir`; codegen does not serialize independently. JSON qualifies
producer-filesystem command resolution and native Linux lowering
observations, and explicitly marks portable signal plans unavailable. Regex
syntax belongs to the selected consumer engine; JSON carries no regex
certificate or check-history protocol.
None of these records authenticates edited JSON or establishes target support.

The existing loop-control validator also retains lexical `break`/`continue`
destinations, linked to source nodes and kept beside taint analysis in
`SemanticAnalysis`. Count validation precedes the shared clamping decoder.
C-for initialization belongs to the enclosing context; condition, body and
update belong to the new loop. Named bodies and capture producers start
fresh. These facts include structurally visited unused/dead source; they
are neither reachability claims nor CFG block identities. Shared `lower_body`
independently saves, clears and restores the executable loop stack so counted
transfers cannot escape into a caller or bypass capture completion.

`CheckedTypes` also retains the checker's full
collection signatures. Lowering borrows the result, copying its binding maps
into the existing working state. The driver keeps the original facts: no
call-site signature, known zero collection arguments, and unknown forwarded
slot types are distinct.

The checker also retains actual user-function call occurrences, linked to
their source nodes and definitions. Collection actuals preserve canonical
caller identities, original argument positions and callee-slot order, including
forwarded input slots. Arithmetic discovery shares the resolver's interpreted
walk: repeated calls remain distinct, while intrinsic literal operands and
grouped local reads do not become phantom calls. Missing source IDs stay
missing. Arithmetic calls cannot supply collections, so a callee requiring
them receives SB5066 with capture-first guidance.

`CheckedTypes.operations` retains command and interpreted arithmetic
invocation targets through the same resolver classification: builtin,
intrinsic, user function or external. Records keep actual source occurrences,
builtin spellings and resolved external paths; user calls join the retained
definition/signature records. This is target identity, not proof of admission,
complete result-channel classification or a target-capability guarantee.
The JSON artifact exports these records as linked operation facts.

Scalar word classifications also link to source IDs. The checker records its
shared classifier's answers in the final scoped environments; unconstrained
slot reads/defaults stay explicitly unknown. Structural collection/test
carriers have no scalar entry. Arithmetic intrinsic arguments retain their
source identity through the shared word reconstruction, so a numeric word
is not mislabeled integer merely because its surrounding expression is
arithmetic. Binding-valued operand roles remain separate from word types.

`FunctionFacts` retains scalar argument signatures (DD141's named
parameters, then the inferred arity of `args`),
definition defects, exit summaries, and effective result classes. The driver
and lowering share this immutable table instead of repeating named-function
arity and exit-summary inference. Contextual return checks remain; a
capture's producer has no exit summary of its own (DD139). The JSON artifact
exposes the retained named-function facts rather than re-inferring them in its
renderer.

`codegen::compile_to_object` accepts the already-built program and SSA.
It is **not** a source-validation entry point and must not reconstruct a
different frontend result. Direct backend API tests therefore cannot prove
that a source program passes the real compiler.

### Source map

| Area | Responsibility |
|---|---|
| [`parse/`](../sash/src/parse/) | Tokens, source origins, statements, words, expansions and arithmetic parsing |
| [`ir.rs`](../sash/src/ir.rs) | AST definitions, shared traversal and source-form classification |
| [`resolve.rs`](../sash/src/resolve.rs) | Command resolution and shared call discovery |
| [`bindings.rs`](../sash/src/bindings.rs) | Lexical identities, retained ownership, and source-name restoration |
| [`validate.rs`](../sash/src/validate.rs) | Structural and semantic checks, taint summaries and source-level flow |
| [`type_check.rs`](../sash/src/type_check.rs) | Scalar/element types, collection signatures and `CheckedTypes` |
| [`function_facts.rs`](../sash/src/function_facts.rs) | Shared scalar signatures, exit summaries and effective function results |
| [`transform/`](../sash/src/transform/) | Typed AST lowering, inlining, control flow, captures and pipelines |
| [`ssa.rs`](../sash/src/ssa.rs) | Values, instructions, blocks, versions and process/handler metadata |
| [`signals.rs`](../sash/src/signals.rs), [`terminal.rs`](../sash/src/terminal.rs), [`ssa_taint.rs`](../sash/src/ssa_taint.rs) | Signal checkpoint planning, readonly ERR-import checks and SSA taint verification |
| [`codegen/`](../sash/src/codegen/), [`emit_c.rs`](../sash/src/emit_c.rs) | Native and C emission from the same SSA |
| [`native.rs`](../sash/src/native.rs) | Native target/artifact selection, ELF validation and temporary-object/linker ownership |
| [`sash-rt/src/`](../sash-rt/src/) | Runtime ABI, data operations, descriptors, processes and terminal dispatch |

These are responsibility boundaries, not independent copies of the language
model. Shared walkers and classifiers belong at the common representation;
a pass-local copy can silently miss a later variant or fix.

## Identities, types and storage

**Bindings are resolved once.** A source spelling is not sufficient to
identify a local in different function bodies. Later semantic,
type and SSA passes use the resolved identity; diagnostics restore the
author's spelling. [DD86](../notes/decisions/DD86-variable-scope.md) explains
the scope and lifetime contract.

Each write-only `_` discard site gets a fresh identity. `_=$value` still
evaluates and checks its RHS, but separate sinks may have different types
and cannot read one another. Colon no longer disposes of operand values
under DD136.

**Collections have checked signatures.** Each function has an inferred
collection-argument count and array/map, string/int element signature,
including forwarded slots. Slots alias the caller's collections.
Well-typed whole-collection assignments update those contents without
rebinding identity. Only slot-dependent shape checks wait for this signature;
ordinary-name shape checks retain their earlier diagnostic stage.
[DD100](../notes/decisions/DD100-collection-parameters.md) also requires
distinct argument identities and forbids overlap with globals named by the
callee or its transitive callees. That check is independent of taint switches
and supplies the non-aliasing assumption used by summaries.

**Named parameters take the type their calls give them.** A
[DD141](../notes/decisions/DD141-named-parameters.md) function binds its
leading scalar actuals to immutable, private parameters; `args` holds only
the rest. Unless the definition annotates them, the checker decides each
parameter's type from its calls inside its existing body-type fixpoint,
since a call may forward a parameter or variable typed only on a later pass.
Body uses are then checked against that decision. Lowering
assigns each parameter its actual with the checked type, so an integer never
passes through a string. A self-tail call rebinds the parameters as one
parallel assignment through reserved temporaries.

**SSA is a block graph, not a source-function tree.** It contains the main
entry, handler entries, process regions, instructions and terminators.
Named functions are inlined; direct self-tail calls become loop edges.
Non-executed function templates support lowering diagnostics and metadata
but are excluded from executable analysis views. Void, status and integer
function results remain distinct classifications.

Arithmetic lazy values lower to actual branches in this shared graph, so
unselected key calls and checks never execute. Internal `TestValue` sets
branch truth without changing source-visible status. Earlier arithmetic
operands are retained before later lifted effects; typed default carriers
evaluate their subject once rather than duplicating it in a ternary.

SSA versions describe data flow; they do not promise a separate runtime
cell for every version. Source globals use actual static process storage in
both backends, so separately generated handlers can observe completed
writes. Function-owned locals are initialized to meaningful zero
values through the shared body-lowering path, including self-tail entry.
Globals, arguments, slots and active enclosing locals are not fresh locals.

Synthetic variables are allocated through `VersionState::reserve_temp_name`
with their actual type before definition. A prefix or counter alone is not
a collision guarantee: source names beginning with `__` are legal.

### Immutable scratch

DD131 defines fresh immutable scratch construction; DG accepted the combined
DD131/DD132 package for main after its separate-branch evaluation.
[`scratch.rs`](../sash/src/scratch.rs) records construction sites against
resolved identities, interpreting the original source spelling rather than
qualified local names. Source checks reject second construction sites,
mutation and initializer self-reads, including helper and collection-slot
reads. A post-lowering write check also sees mutations through mapped aliases.

`LifetimeStart` resets the visible binding before initializer or setup work.
Scalar resets use meaningful zeros; collection resets clear the existing
valid table without allocating. Fillers build scratch collections privately,
then `CollectionPublish` installs the completed table pointer. Thus ERR can
observe the new empty instance after a failed fill, but not the previous
instance or a partial batch. Integer-element collections remain pointer-backed.
The same SSA instructions feed both backends and the taint/handler analyses.

Revisiting one construction site is allowed; skipped sites and zero-trip
loop binders do not reset storage. This adds neither block scope nor automatic
destruction at loop exit. A caught attest permits ordinary scratch reads only
inside its success arm; failure and post-construct uses require explicit
forced reads. The failed instance remains intact and unresolved, without an
ordinary binding's requirement to replace it or leave the path. This does not
relax adjacency, ownership or the separate regex-proof requirement below.

Ordinary array fillers now build private batches too. `CollectionPublish`
carries the previous destination explicitly. The shared runtime checks the
complete append-index range and reserves all destination index/entry capacity
before adding cells. Publication then transfers the private batch's owned
integer keys without allocation, rather than cloning the whole destination.
Reservation can compact or grow physical storage, but failure leaves the old
logical contents intact for ERR. The header address remains stable for aliases.
Both backends reserve the same 40-byte runtime header.
Empty batches change nothing, and EOF/no-match truth belongs to the producer,
not the accumulated population. Assignment, scalar `readline` and map
conversion retain replacement semantics.

The [DD137 slice filler](../notes/decisions/DD137-array-slice.md)
reuses that publication path for string and integer arrays.
Its `SliceFill` instruction snapshots present values in splat order after
evaluating and retaining the bounds. The runtime copies raw typed cells into
a private table with dense keys, preserving integer encoding and counted
string bytes; it need not duplicate immutable string backing. Source-derived
element types propagate through intermediate results and forwarded slots.
Slicing function `args` marks the function variadic without adding a required
position. Source reads, scratch lifetimes, taint and proof ownership retain
their existing checks. This is an independent copy, not a view or `shift`.

Array-to-map declarations and existing-map assignments share one lowering
path, resolving both collection slots before constructing a private map.
Replacement-form `CollectionPublish` installs it only after conversion
completes, preserving an old map on failure and leaving new construction
empty. Ordinary replacement retains unresolved taint, and is refused over an
undisposed acquisition (DD128 rule 9); a legal direct
failed-attest replacement uses the existing resolution metadata. A write
through a slot never starts a new lifetime for its caller's scratch binding.

Direct `$(keys m)` loops use an independent key snapshot taken at loop entry,
so source-map mutation cannot change their iteration sequence; body lookups
remain live. Mutable sources allocate a snapshot on each entry. Immutable
scratch maps can retain non-copying traversal, since their sequence cannot
change.

`unset NAME[KEY]` carries a static collection identity and an ordinary
subscript expression through the shared binding, type and taint checks.
Lowering retains all keys in source order before performing any deletion or
whole clear, using the existing typed operand saver and deletion operations.
The target denotes storage, not a content read; key evaluation remains checked.
This needs no new runtime operation or collection layout.

Sparse append uses one past the greatest live nonnegative index, or zero
when none exists, with checked overflow. It does not confuse population
with the next free index. The runtime maintains that index on insertion;
deleting the highest key marks it for one lazy rescan, and clearing or
deleting the last cell resets it. Ordinary repeated appends no longer scan
the growing destination. Integer literal appends and replacements reuse the
checked element types and normal integer-cell encoding. Source and SSA
taint and exceptional-edge analysis retain the old destination's
contribution; appending clean data is not failed-attest replacement.
Transferred keys belong to the destination; the remaining private batch keys,
header and index/entry storage are released, while borrowed value backing is
retained. Destination metadata is replaced and freed only when capacity needs
it, not on every append. This is not general reclamation: other snapshots and
retained strings still cost memory. The matched before/after costs and
failure controls are recorded in
[journal 655](../notes/journal/655-append-reservation-and-index-cache.md).

### Directory selection

Explicit `glob`, `rglob` and bare-word array/append/loop sugar share `GlobFill`
and [`directory.rs`](../sash-rt/src/directory.rs). Its optional directory
operand distinguishes regex selection from coarse glob selection and
participates in canonical SSA reads and failure analysis. The compiler
includes the runtime's small
[`glob_pattern.rs`](../sash-rt/src/glob_pattern.rs) validator, so static and
computed coarse-glob patterns have the same final-component, one-star bound.
Quoted and computed list words remain data; source provenance, not the
presence of a star in the evaluated value, selects sugar.

Each pattern enumerates one directory through public rustix, builds
lexically normalized absolute paths and sorts its own batch bytewise.
`rglob` applies ordinary unanchored regex matching to basenames in its
explicit directory, including matching hidden names but excluding `.`/`..`.
It compiles and owns one regex at a time, freeing it on completion or error.
Regex execution-workspace exhaustion is fatal, not no-match.
All patterns complete before publication; duplicates and pattern order
are retained. Successful emptiness differs from an open/read/getcwd failure.
Handled errors release private paths and descriptors without changing an
ordinary destination. Scratch failure leaves the fresh empty instance.

The variadic pattern tails use ordinary argument-list lowering, retaining
splat boundaries, dispositions and elision. Lowering snapshots each completed
operand before evaluating the next, including `rglob`'s scalar directory.
An empty expanded pattern list succeeds without directory normalization or
enumeration; operand effects and failures still happen. Actual splat element
types, rather than a generic expansion's string type, govern string operands.

The shared proof analysis requires valid immutable regex values, including
possible splat defaults. Present-cell proofs survive byte-preserving quoting,
but copies through forced reads and mutable intermediates do not convey
validity. A retained command operand's literal splat default is a direct
pattern word and is validated statically, by the consumer's engine on the
syntax-skip export route; a function's literal arguments establish no proof
for its parameters, and a source-created array still needs its own
successful check.

Earlier mixed-list elements are also retained before later effects.
The shared word-concatenation path retains earlier component values,
including their string conversion.
This does not complete the separately tracked general argument-order work.
Both backends use the same runtime status and publication protocol.

## Taint analysis

Taint is a compile-time quarantine on unresolved reads, not merely a check
at command names or filenames. Runtime `attest` predicates validate values;
compile-time analysis checks where that validation is permitted and which
uses it makes legal.

Environment and program-argument acquisitions are sources. Every fd/pipe
read and kernel-backed capture introduces taint, even when a builtin wrote
the bytes. A compiler-owned buffer copy introduces none and cannot erase
existing taint. Source classification in
[`output_taint.rs`](../sash/src/output_taint.rs) and lowering share
[`capture_purity.rs`](../sash/src/capture_purity.rs); the SSA backstop checks
the transport actually emitted.

Within a live binding, a legal adjacent attest or a clean whole-subject
replacement directly on its failed path resolves taint. Ordinary writes,
unset and self-copy through `:!` do not. Over a successful acquisition not
yet disposed of, any write is refused (SB5114, DD128 rule 9); a forced read,
a `len` count or the acquisition's own failure disposes of it without
resolving it. New private lifetimes start from initialized state rather
than inheriting expired taint.

Across bodies, independent per-function summaries carry global/slot flows,
reads and output ownership. Formal slots are mapped to actual collections
at calls. Own taint is attested in its producer and never leaves it through
a global or slot; received taint cannot be attested inside the receiving
body. A function's output is instead attested where a capture or reader
acquires it, unless that output reaches two or more acquisition sites.
`output_sites` counts those sites before any summary is built; the count is
structural, not a count of calls or runtime invocations. Shared-output
ownership is an additional condition, not an exception to kernel reads
introducing fresh taint.

Source flow tracks joins, loop heads, break/continue paths and return
effects. DD136 adds separate normal and abandoned effects to the same
per-function summaries, retaining origin ownership and partial-refresh
obligations. An absent abort outcome is not a clean outcome. Recovery also
filters adjacent-acquisition metadata against the abandoned state: a later
acquisition cannot lend its position to an earlier abort. The SSA
verifier separately follows definitions, phis and reaching
collection versions. Main, EXIT, ERR and forked children have separate
executable views; a child's definitions cannot clean the parent's view.

There are documented precision limits: children currently inherit a copy
of the **completed parent view**, not a precise fork-time snapshot, and
some unlowered redirect operands still use completed bare-name lookup.
[DD127's implementation status](../notes/decisions/DD127-taint-across-function-boundaries.md#implementation-status)
owns those boundaries. [DD128](../notes/decisions/DD128-exit-err-adjacent-attest.md)
defines strict resolution and handler entry checks.

## Execution and ownership

### Calls and failure checking

Ordinary external commands execute through direct `execve`, with resolved
paths and explicit argument vectors, not an implicit shell. Their failures
are checked automatically unless handled or explicitly discarded.
Non-void user-function results instead require consumption or a permitted
explicit discard. A caller's condition or suppression does not turn off
checks inside the called body or its operand captures. The
ERR-owned attempt boundary below is the explicit exception, not broader
source suppression.

Function inlining must preserve lexical lifetimes, arguments, collection
slots and return kind. Integer-value calls have a separate result path from
stdout capture; `$()` is not universally a request to collect stdout.
[DD55](../notes/decisions/DD55-error-model.md) and
[DD58](../notes/decisions/DD58-int-function-capture.md) hold the contracts;
their queued revisions must not be mistaken for delivered lowering.

### ERR-owned call attempts

ERR's own `: void_helper ARG...` establishes a resultless attempt.
A caught status-function call establishes an attempt with a true/false
continuation, including an otherwise-legal named capture-condition.
Only explicit `fail` and existing unchecked operational results abandon
the complete attempted chain. Arguments and attached redirects belong to
that attempt; helpers' own conditions create no nested boundary.

[`transform/attempts.rs`](../sash/src/transform/attempts.rs) lowers these
sites into `AttemptStart`/`AttemptEnd` and checked exceptional CFG edges.
Failure uses the state before the checked operation, not its normal result.
`RecoverGlobal` reloads completed storage and identifies the possible
abandoned versions. Taint and regex checks follow those same edges;
negation exchanges outcomes without turning an abnormal `fail 0` into a
normal success. Its numeric status remains separate from its false verdict.

[`sash-rt/src/attempts.rs`](../sash-rt/src/attempts.rs) tracks outstanding
descriptor backups and bookmarks reader/capture heads. Recovery deactivates
the boundary, restores scoped descriptors, discards unfinished inner
captures, closes all abandoned readers, then reaps their producers.
Enclosing ERR resources survive, including the capture receiving a named
predicate's partial stdout. Completed writes and committed descriptors
are not rolled back. Children clear attempt ownership.

The ledger does not intercept arbitrary runtime aborts. `:?`, argv-NUL
and invalid-index guards, unconditional slurp/read failures, fatal faults,
explicit `exit` and failed restoration remain terminal. A bare void call
or source `-` establishes no attempt. ERR fall-through still preserves its
original entry status rather than the last recovered status.

### Pipelines and parent readers

Process stages execute in children, while an eligible final reader consumes
in the parent. Forked child regions are not ordinary successors of the
parent's CFG: they cannot return into parent control flow or run its
terminal handlers.

A parent reader owns its input descriptor and producer processes. It
streams before waiting. The reader binding is lexical and is suspended
across calls, captures, redirected commands and background children; it
does not globally rebind stdin. The parser therefore refuses a redirect on
a reader that a final loop binds to its pipe (SB4077).

Every stage after the first must read its pipe. A redirect is taken as
meant: a read beneath a redirect of fd 0 reads what the redirect names,
`/dev/stdin` included, and not the pipe. The acquisition-site census in
[`output_taint.rs`](../sash/src/output_taint.rs) already walks each stage,
call and capture with the stdin it runs on, in DD#86's evaluation order, and
it records two faults on the same walk. One is a displaced pipe (SB4078): a
redirect of fd 0 attached to the stage, or a bare `exec`'s redirect of fd 0
or a `close 0` where fd 0 is the pipe. The other is a stage that never
reads its stdin, or reads it only beneath such redirects (SB4079). Both are
reported after lowering, ahead of the SSA checks, and `--no-taint` keeps
them.

[`transform/reader_cleanup.rs`](../sash/src/transform/reader_cleanup.rs)
places cleanup on edges leaving reader regions. Cleanup closes the read
end before reaping producers and folds their outcomes under the pipeline's
handling rules. Nested readers finish inner-first. Children discard
inherited reader ownership rather than waiting for the parent's children.
[DD122](../notes/decisions/DD122-pipe-binds-to-the-reader.md) explains this
lifecycle.

### Stdout captures

A capture is a string assignment from exactly one producer, neither a scope
nor a subshell ([DD139](../notes/decisions/DD139-capture-single-producer.md)):
a function call, a value builtin, an external command, a pipeline whose
stages are functions, externals, `echo`, `write` or `:`, or a `$(<FILE)`
slurp. [`capture.rs`](../sash/src/capture.rs) refuses any other shape with a
located SB5113 that names the repair, then narrows the AST carrier to the one
producer, so later passes never meet a statement list. `$(f)` shares `f`'s
effects; `$(exec f)` runs the one call in a forked child, so only its output
and status return (rule 6).
[`validate/exec_reach.rs`](../sash/src/validate/exec_reach.rs) refuses a
process-replacing `exec PROGRAM` in any function a capture or an integer
function reaches, and in the integer function itself (SB5118, rule 7 and
[DD58](../notes/decisions/DD58-int-function-capture.md) rule 10). Within
that reach, only `$(exec f)`'s child may replace itself, because the parent
collects its output. The same search refuses a background job that can
still write to an in-process capture (SB5119, rule 8): the capture reads
its text when its producer finishes and does not wait for the job. A job
redirected away from the capture (`>FILE`, `>&2`) is legal, and in
`$(exec f)`'s child the pipe stays open until the job closes it.

| Path | Transport |
|---|---|
| Simple unredirected external capture | A one-stage pipeline: the parent drains the pipe before waiting for the child |
| Buffer-eligible function or producer | Runtime writes are diverted into a userspace buffer; fd 1 is not rebound |
| Other function or producer | fd 1 is temporarily redirected to a memfd while it executes in-process |
| Isolated call `$(exec f)` | A forked child runs the call on a pipe; the parent drains it and reaps the child privately. Never buffered |

An in-process body cannot generally write to an undrained pipe without
deadlocking once it fills. The memfd path avoids that requirement.
Capture frames form a stack so nested buffer and memfd captures do not
steal one another's output. A forked child discards the frames it inherits:
its writes go to its own fd 1, never into a parent buffer it cannot return.

The name `capture_purity` means **buffer eligibility**, not freedom from
side effects. An inner external capture may coexist with a buffered outer
capture; direct externals, pipelines, background jobs and redirects in the
outer function or producer disqualify it under the current conservative predicate. Changing the
transport also changes the taint acquisition boundary, so it is not just a
backend performance choice.

## Runtime and terminal control

The runtime is `#![no_std]` Rust with vendored C regex/allocator code and
architecture-specific startup/jump assembly. It has no libc dependency;
that does not make it entirely Rust or eliminate unsafe boundaries.
Public rustix APIs handle suitable operations. Unsupported process,
raw-descriptor, cwd and signal operations go through
[`linux_syscalls.rs`](../sash-rt/src/linux_syscalls.rs), rather than private
rustix APIs or scattered architecture-specific call sites.

The shared Linux startup stores argv/envp, initializes the heap, runs the
linker's ordered ELF initializers, then initializes tracing and descriptor
scope. Its auxiliary-vector lookup supplies compiler-builtins' CPU-capability
queries without libc startup. Target-selected x86-64/base-AAPCS64 jump
providers serve only the C regex compiler's live recovery point; opaque
buffer-storage guards are not a promise of libc jump-state interoperability.

Generated code calls the runtime through a C ABI. Strings use pointer/length
pairs, integers are signed 64-bit values, and arrays/maps share the
`SashTable` implementation. Pointer/length representation does not prove
bounds correctness: allocations, terminators, interior NULs and foreign
interfaces still require explicit handling.

`0?` tests for NUL in the counted contents, excluding the storage terminator.
The native and C backends share its runtime helper and the filename guards:
every filename predicate rejects NUL before lookup, in either binary operand.
These are byte properties, not implicit taint validation.

`$(mkdtemp [DIR])` returns a constructed pathname directly, using the existing
command-value SSA carrier rather than a stdout capture or new IR form.
Shared lowering supplies `/tmp` when the parent is omitted; an explicit
parent uses ordinary string typing, operand evaluation and source/SSA read
checks. Both backends pass its counted bytes to the same runtime constructor:
reject empty/NUL input, anchor a relative parent with the shared cwd syscall,
reserve the terminated result, complete kernel entropy, and create an
exclusive owner-only directory there, retrying collisions. Parent spelling
retains symlink/`..` semantics, unlike the directory selector's lexical
normalization. Its clean provenance and NUL-free byte bound are independent
facts. Ordinary failure aborts before assignment;
handled recoverable failure binds empty text with failure, while an inner
`-` explicitly discards the status. Heap exhaustion stays fatal and precedes
creation.

The heap is an mmap-backed region managed by
[`heap4.c`](../sash-rt/csrc/heap4.c), a first-fit/coalescing allocator, not a
bump allocator. `--heap-size` supplies a compiled-in reservation limit.
The Plan 9 regex engine is built into the compiler for literal-pattern
validation and into the runtime for matching and substitution; both build
scripts must track its shared C sources and headers.

The C++ route uses `sash --emit-ir --skip-regex-validation`: the shared
frontend retains language, immutability, `r?` flow and taint checks, while the
independent consumer validates direct literal uses with a helper built by
its selected C++ toolchain. The flag is IR-only, without `--emit-c` or
`--manifest`. Runtime `r?` uses that same target engine. No target-proof
records or second consumer-side flow checker are needed.

`r?` uses that same engine through a quiet
compilation entry. The runtime rejects counted interior NUL, copies
exactly the candidate's bytes into a terminated buffer, and releases both
that copy and the compiled program. Invalid syntax is false; allocation
failure follows fatal ERR routing. No compiled handle or cache persists.
The shared structural pattern check rejects forced (`:!`) reads with SB5105
before its dynamic-pattern early return. It composes the canonical expression
and statement walkers to cover indices, arithmetic and nested captures;
forced reads of subjects, replacements and predicate candidates remain legal.

[`regex_proof.rs`](../sash/src/regex_proof.rs) checks existing consumers on the
shared, pre-fold SSA, before terminal analysis or inspection-output exits.
SB5106 requires an immutable pattern with a successful `r?` witness on every
reaching path. The worklist converges before reporting diagnostics. It tracks
logical storage identities, copy equality, indexed-read dependencies, present
elements and alternative lexical proof scopes. Writes and lifetime starts
invalidate dependent facts; complete scalar quoting preserves identity, while
byte-changing composition requires validation of the finished value.

Literal function arguments are never certified automatically: a parameter
used as a pattern needs actual `r?` proof, even when the caller supplied a
valid literal. A malformed literal candidate may therefore reach an authored
`r?` false path. Genuine caller-side proof still propagates through unchanged
immutable values. Every route applies this rule; the syntax-skip export
route adopted it first.

Inlined helper control flow, captured or not, carries these facts without
adding source-level regex types. Background/pipeline children inherit at
their actual spawn point; independent handler roots inherit no main-path
certificate.
Caught scratch regex permission is limited to the successful lexical arm,
including through copies. The same analysis enforces ordinary reads with
SB5107, using the canonical instruction/value read inventory, including
propagation and separately evaluated indices. Eligible attest-subject reads
remain legal; other predicate operands receive no exemption. `--no-taint`
disables ordinary-read enforcement, but `--no-taint-cst` does not; neither
disables regex proofs.

Logical and negated caught attests share positive-attest branch lowering.
Only the consumed RHS result is unchecked; body and operand failures remain
checked. Independent handlers receive restrictions from their actual incoming
states, not success-arm permissions or regex certificates. The proof/read and
SSA taint analyses share pending-signal tracking. Fresh zero initialization
does not finish an acquisition guard; a caught scratch predicate finishes it
on either outcome, without cleaning failed data or deferring signals forever.
These analyses add no runtime storage or compiled-regex cache.

The same worklist carries a separate, deliberately nontransitive
[DD119 redirect certificate](../notes/decisions/DD119-redirect-target-provably-non-empty.md).
A successful supported simple unary test of an immutable scalar records
only nonemptiness for that binding instance and source body. Meets intersect
certificates; writes and lifetime starts invalidate them. Unlike regex
facts, these certificates do not transfer through equality, copies, cells or
named helper boundaries. A capture is no boundary: its producer and redirects
belong to the enclosing body
([DD139](../notes/decisions/DD139-capture-single-producer.md)), so they use
that body's certificates, and no proof is established inside a capture.
Exactly one proved binding may have literal neighbors added at the redirect
site.

[`redirect_proof.rs`](../sash/src/redirect_proof.rs) classifies the original
predicate and target shapes before Boolean lowering or spilling. Inert source
origins retain those obligations and their source body; proof lookup matches
that body exactly, so a named body stops it. The proof
pass checks function templates too, without widening existing regex/caught-read
reporting, and rejects obligations left unvisited after terminal commands. Eligible
targets use the existing scalar spill path to retain their actual reaching
SSA version, keeping caught-attest taint checks independent and precise at
that use. A failed proof is SB4030; no runtime check or general nonempty type
is added.

Scalar regex `match`, `sub` and `gsub` carry text and a matched/no-match
Boolean. Direct capture-conditions consume both;
SB4018 requires explicit discard for text-only calls. Substitution sugar
and `basename`/`dirname` project only text. Shared SSA values carry that
choice, and both backends use an optional status pointer added to the
runtime's existing pointer/length-returning APIs. No compiled pattern handle
persists. [Journal 654](../notes/journal/654-glob-scratch-regex-evaluation.md)
records integrated utility, migration and memory/time evaluation;
[journal 655](../notes/journal/655-append-reservation-and-index-cache.md)
records the subsequent append optimization. The package is accepted.
[Converter migration](../notes/tasks/convert-glob-scratch-regex-migration.md)
remains open: unchanged sequential converted `mapfile` fills can accumulate
where Bash replaces, so converted code still needs review.

Executable redirect indices use shared nested scopes: retain command
arguments, evaluate and open each target in order, then run the body.
Stage work stays in the child after plumbing; final readers stay parent-owned.
Temporary scopes restore descriptors. FD-only `exec` keeps them only when
all opens succeed, then rebinds diagnostic routing once; failure restores
the opened prefix. DD119 still forbids a direct capture filename. Every
attached redirect, a stage's included, follows that order (DD#86 rule 10,
[journal 758](../notes/journal/758-one-order-for-every-redirect.md)); the
inter-word capture order remains
[separately owned](../notes/tasks/q-capture-hoisting-order.md).

EXIT and ERR are private generated callbacks over real global storage,
with their own locals and entry status. Selection is by cause:
fall-through, explicit `exit` (including nonzero) and configured EXIT
signals select EXIT; explicit `fail` (including zero) and uncaught failures
select ERR. EXIT can fail into ERR, but neither handler re-enters, ERR
cannot return to EXIT, and forked children run neither.

Fatal dispatch attempts ERR once, including from EXIT. Dispatch itself
allocates nothing, but a handler's own work can still allocate or fail;
a fatal fault inside ERR terminates directly. EXIT's incoming values and
ERR's conservative incoming-taint obligations are checked as separate
roots, not as continuations of main's last SSA block.
[`terminal.rs`](../sash/src/terminal.rs) checks readonly ERR imports on
executable SSA. SB5101's former failure inventory is removed; unchecked
failure outside an eligible attempt terminates ERR.

Inherited logical bindings are readonly in ERR, including through
same-process helpers, captures and collection aliases. The bound source's
global/call census identifies imports; it does not freeze every global or
prevent ERR-only working state and fresh private locals. DD136 also
removes mandatory static ERR NUL proofs. Runtime argv guards and authored
`0?`/filename tests remain, independently of taint. A failed NUL guard
terminates cleanup even inside an attempted call.

Signal delivery records state; generated checkpoints perform EXIT dispatch.
[`signals.rs`](../sash/src/signals.rs) shares one plan across explicit and
backend-emitted polls, deferring dispatch across legal acquisition/attest
resolution without deferring an ordinary failure or explicit termination.

## Backends and inspection

The native backend uses the selected Cranelift ISA to emit an object.
`--target=aarch64|x86_64` defaults to the running compiler's architecture.
Cross builds require explicit `--runtime-lib=FILE` and `--linker=PROGRAM`;
same-target builds retain `ld` and the build checkout's
`sash-rt/target/release/libsash_rt.a` defaults. A linker is one executable
or wrapper receiving separate arguments, not a shell command string.
No `LD`, `CC` or `SASH_RT_LIB` environment variable overrides native selection.
The compiler's regex validator remains a compiler-host library.

[`native.rs`](../sash/src/native.rs) checks every runtime archive member
against the selected ELF target. It creates an exclusive temporary object
beside the output, leaving neighboring `output.o` files untouched. Earlier
source/runtime/object-write failures preserve an existing executable; only
immediately before linking is its pathname removed. Failed or invalid
linker output is removed, and cleanup failures are reported. Directories
and special files are never removed as output destinations.
A successful linker must produce a regular, static target `ET_EXEC` with
a nonzero entry point. Cranelift's ARM object emitter uses PIC/GOT
relocations; final linking still produces a static executable. This is
not atomic publication or a same-destination concurrent-build guarantee.

External commands are runtime dependencies, not linked objects.
The C backend emits source using the same runtime ABI; the spec harness
compiles and links it as a differential oracle. Agreement between backends
cannot exclude a bug in their shared frontend, SSA or runtime.

`--trace` ([DD#138](../notes/decisions/DD138-trace-runtime-and-nb.md))
selects the runtime's debug variant, `sash-rt/target/trace/release/`, built
with the `trace` feature. It records directory changes, forks, exec argv and
failures, reaps, exit status and `NB` notes to fd 99, or to a private `/tmp`
file when fd 99 is not open at launch. Codegen lowers `NB` like `echo`'s
words into `sash_trace_begin`/`part`/`end`, without touching status; both
runtime variants define those functions, and only the trace variant records.
`NB` is refused outside native `--trace`, `--emit-ir` and `--manifest`
(SB5110); a traced binary's embedded source keeps its notes. `--emit-ir`
and `--manifest` check a program with notes as `--trace` does, and
`--emit-ir` exports each as the builtin `nb`, which `sash-trace-augment`
prints and the C++ consumer refuses. One invocation runs one terminal output,
so `--emit-c` beside `--manifest` is refused rather than ranked. The independent
[`sash-trace-augment`](../sash-trace/README.md) writes such notes
automatically: it prints equivalent source from `--emit-ir` with notes at
function entries, branch arms, loop bodies and scalar stores.
Concurrent processes can record in either order; in particular a child's
`exec` record can precede its parent's `fork` record. Tracing adds no
cross-process synchronization.

Native executables embed source and command-manifest text, with a
`.sash_artifacts` index naming them; `--extract` retrieves their original
bytes. All three are unallocated `SHT_PROGBITS` sections, which `readelf -p`
also reads. Executables do not embed the IR, which came to dominate their
size (DD#109):
`--emit-ir` on the extracted source, given the build's `--no-taint` and
`--sysroot` options, recreates it, `NB` notes included.
`--emit-ir` renders inert [JSON version 16](IR.md): the pre-binding
source-shaped tree plus linked compiler facts, after the shared SSA taint
gate. It retains handlers,
best-effort markers, compound updates and C-style loop sections.
Consumers must refuse unknown versions and unsupported constructs rather
than erase their semantics. `--manifest` reports dependencies retained by
shared source resolution and still exits before that final gate. Neither
artifact establishes target-toolchain availability or authenticates externally
edited content; successful JSON emission does not itself produce an executable.

Both x86-64 and AArch64 Linux compilers emit either native target.
All four host/target combinations have full native/C spec acceptance:
ordinary x86-64 execution, x86-64-to-ARM under QEMU, and native ARM hardware
compiling for itself and for an x86-64 execution host. ARM runtime
ABI/startup/regex controls also execute under QEMU, including dynamic
arithmetic and EXIT/ERR.
[Journal 692](../notes/journal/692-aarch64-compiler-host-matrix.md) records
the original matrix, compiler-kernel CLI checks and harness-snapshot qualifications.
The subsequent [trace adoption](../notes/journal/694-main-ir-and-trace-adoption.md)
adds paired ordinary/trace archive staging, fresh dual-CPU ARM ABI controls,
focused x86-to-ARM trace/regex execution and ARM-hosted trace execution.
Guest controls prove read-only guest-local archive identity and actual
ordinary/trace default selection without runtime overrides. This is a bounded
extension, not a fresh full-matrix or hardware campaign;
[DD129](../notes/decisions/DD129-runtime-syscall-layer.md) defines the contract.
`--sysroot` changes command-resolution checks; it does not select an output
ISA or supply a target runtime and linker.

## Verification entry points

[`spec/`](../spec/) exercises the real CLI and generated programs in native
and C modes, with native-only cases where appropriate. In-crate unit tests
cover internal contracts that source programs cannot exercise. Neither
direct backend tests nor a Bash differential replaces an assertion of the
safebash contract.

`mk test` runs the Rust unit/doc tests and C/runtime component controls.
The ordinary gate runs same-architecture on either supported Linux host.
`contrib/aarch64-runtime-check.sh` runs the runtime component in an isolated
ARM Linux guest with explicit target inputs; it is not a target-language
spec sweep. `mk gate` also runs static checks,
the spec sweep and its result accounting, failing on mismatches;
`spec/run.sh` alone is not a failure-reporting gate.
`mk -p 1 gate-qemu` (`gate-aarch64` is an alias) uses those same specifications
and accounting with separately selected compiler and output kernels.
Compiler tools stay in the compiler kernel; runtime specs and IPC fixtures
stay in the output kernel, and only compiler operations cross the bridge.
One networkless system guest shares only disposable scratch; compiler-local
CLI checks are identified separately. Target history, exact skip expectations and final
guest/bridge completion checks prevent host results or infrastructure
failures from impersonating target success.
[The QEMU guide](QEMU.md) describes explicit environment selection, focused
runs, evidence and the opt-in bridge controls. Ordinary `mk test` includes
the shared accounting and host-only history controls.
[AGENTS.md](../AGENTS.md#spec-tests) owns the exact commands, prediction
rules, standalone-run environment, negative controls and coverage workflow.
Use those instructions rather than copying a historical test count or
assuming an installed binary represents the working tree.

The retired external suites are preserved under `archive/legacy-suites`;
[journal 621](../notes/journal/621-retire-external-suites.md) records retrieval.
They are not current compiler gates.
