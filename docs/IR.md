# JSON IR, version 15

`sash --emit-ir FILE.sb` writes one UTF-8 JSON document, pretty-printed with
two-space indentation and a final newline. Native binaries do not embed it
(DD#109); `--emit-ir`, given the build's `--no-taint` and `--sysroot`
options, recreates it from the source that `sash --extract PROGRAM` returns.
Versions 1-5 were Janet data; version 6 introduced JSON. Version 7 removed the
`regex_dialect` qualification and `target_regex_proofs` placeholder.
Version 8 adds retained stage-redirect timing and parent-target snapshots.
Version 9 adds resolved command-bearing exec targets. Version 10 gives a
capture its one producer statement instead of a body (DD#139): it removes the
`capture` scope owner and origin body kinds, and keys a capture's facts by its
expression. It also renames the `abandoned_shared` origin to `abandoned`,
because every function, not only a shared one, now owns the taint its abort
path leaves behind (DD#127). Version 11 writes DD#139 rule 6's isolated
capture `$(exec f)` as authored and lists each one in the new
`isolated_captures` fact. Version 12 adds DD#141's named function parameters:
a function node's `parameters` and the leading `parameters` of its scalar
signature. It also stops producing `arith_compound_assign`: a write used as a
`(( … ))` statement's operand is rejected rather than hoisted, so every
compound assignment lowers to an assignment statement. Version 13 carries
DD#138's `NB` trace notes: `--emit-ir` checks a program with notes as
`--trace` does, and each note is an ordinary command whose operation target
is the new builtin classification `nb`. Version 14 renames the
`intrinsic_verdict` value `creation` to `operation` and gives `getcwd` that
verdict alongside `mkdtemp`, because DD#130 rule 7 now gives both an
operational status (journal 744). Version 15 adds the builtin classification
`invert_branch`: an `until` condition flips only the branch it selects, so
its body reads the failed condition's own status (DD#55). A consumer must
recognize the version explicitly; nothing upgrades an older document,
including one recovered from a binary built before 2026-12-23 (DD#109).

The document separates the source-shaped `program` from linked, retained
compiler `facts`. It is inert data, not executable SSA or a C++ runtime-call
recipe. A command remains a command even when its checked interpretation is
an intrinsic or an attest. An independent consumer implements its own supported
operation semantics, without importing compiler internals or rediscovering
binding identities, inferred types, signatures, or operation targets.

This is the shared in-tree producer contract. The independent
[C++ consumer](../sash-cpp/transpiler/README.md) lives under `sash-cpp/` and
may rely on the native pipeline to generate and validate legal IR. It does
not duplicate source-language validation or require a native-free producer.
The ordinary merge and consumer/corpus migration are recorded in
[journal 724](../notes/journal/724-cpp-main-adoption.md), including the distinct
native and generated-C++ acceptance results.

The structural renderer is [emit_ir.rs](../sash/src/emit_ir.rs); fact rendering
is [facts.rs](../sash/src/emit_ir/facts.rs) and
[lowering.rs](../sash/src/emit_ir/facts/lowering.rs). The
[operation inventory](../notes/tasks/cpp-current-main-inventory.json)
maps source spellings, checked facts and remaining C++ target owners. Its
historical measurements are retained separately from IR10 adoption; the
consumer's capability manifest, not enum recognition, defines support.
Structural tags and builtin
classification tags below are wire vocabulary, not additional source syntax.

## Envelope and admission

Every document has these fields:

| Field | Contents |
|---|---|
| `ir_version` | Integer `15` |
| `producer` | `name: "sash"`, `version`: compiler package-version string |
| `validation` | `structure`, `binding_resolution`, `types`: `"enforced"`; `source_taint`, `ssa_taint`: `"enforced"` or `"bypassed"` |
| `qualifications` | `command_resolution: "producer_filesystem"`, `lowering_observations: "native_linux"` |
| `capabilities` | `signal_plan: {"status":"unavailable"}` |
| `program` | `body`: body node; `exit`, `err`: nullable body nodes |
| `facts` | The fact tables described below |

IR emission now reaches the same SSA taint backstop as native/C output.
`--no-taint-cst` bypasses source taint only; `--no-taint` bypasses both taint
layers. Neither bypass disables structure, binding or type checks. Provenance
records the checks that actually ran; it is **not authentication** of edited
JSON or a promise of target support. `--manifest` retains its earlier admission
boundary and is not an alias for this checked artifact.

Resolved external paths describe the producer's filesystem. Native lowering
observations are not a portable signal plan. In particular, an unavailable
plan must not be interpreted as an empty, safe plan.

For the C++ consumer, produce IR with
`sash --emit-ir --skip-regex-validation FILE.sb`. This explicitly defers
engine-specific literal pattern syntax while keeping shared language,
immutability, same-value/all-reaching-path `r?` proof and taint checking.
It is restricted to IR export (`--emit-ir`). Ordinary
native/C compilation and default IR export retain Plan 9 syntax validation.

The consumer always validates direct literal pattern uses with its selected
engine, including those in functions that never run and unreached
alternatives. A retained command operand's literal splat default, such as
`rglob`'s `@{p:-'^a'}`, is one of them.
Literal `r?` candidates and ordinary strings remain data, not static pattern
uses. Dynamic pattern uses retain the frontend's proof requirement; no route
certifies them merely because a caller supplied literal bytes. Genuine
caller-side `r?` proof for an unchanged immutable value still
propagates. No regex certificates, syntax-skip marker or deferred-check ledger
are exported, and the consumer does not repeat the frontend's proof analysis.

Consumers must reject unknown versions, duplicate object keys, unknown tags,
missing required facts, dangling identities, and unsupported constructs,
including inside functions that never run, handlers, operands and nested
captures.
Recognition of a tag does not imply support for its semantics. Do not recover
from malformed input with an empty program, a default type or a dropped node.

## Values, identity and ordering

JSON strings contain decoded text, including embedded NUL, controls, quotes,
backslashes and Unicode. They are counted UTF-8 data, not NUL-terminated
strings. Arithmetic and checked integer values are exact signed 64-bit JSON
integers; a decoder must not round them through floating point. Numeric-looking
word literals remain strings unless a checked fact supplies integer admission.

Every structural node has `id`, `kind`, its kind-specific fields, and `origin`.
An ID is a document-local integer, or `null` for a genuinely unidentified
node. It is not a source offset, stable cross-edit identity or SSA number.
Source links in facts have the different shape `{"node": ID, "origin": ...}`.

Origins are one of:

| `kind` | Additional fields |
|---|---|
| `exact` | `start_line`, `start_column`, `end_line`, `end_column` |
| `enclosing` | `line`, `column` |
| `generated` | None |

Lines and byte-columns are 1-based; exact ranges are half-open. An enclosing
location is deliberately not a fabricated exact range. Diagnostic spans
(`line`, `column`) are separate and may refer to a call site rather than the
source body being lowered.

Statements, words, associative entries, arguments and loop sections preserve
their structural order. Associative literals are arrays of `{key, value}`
entries, not JSON objects: order and repeated keys must survive. Optional
fields are present as `null`; empty strings, arrays and declared empty handler
bodies are real values. They are not interchangeable with absence.

Unordered fact maps/sets are serialized deterministically. Named maps sort by
name; node maps sort numerically; private initializations sort by name/version;
scratch constructions sort by origin. Input visits sort by their rendered
observation, independently of the outer node ordering. Native blocks,
instructions, handler inputs and source-order vectors keep their existing
deterministic order. Repeated export of the same prepared input is byte-stable.
Object member ordering aids reading but is not a semantic ordering requirement.

## Structural vocabulary

In the tables, `B`, `S`, `E`, `A` and `T` mean body, statement, expression,
arithmetic and test nodes. `?` means nullable; `[]` means an ordered array.
Every row also has the common node fields above.

| `kind` | Additional fields |
|---|---|
| `body` | `statements: S[]` |
| `declaration_target` | `name: string`, `value: E?` |
| `parameter` | `name: string`, `annotation: "int", "string" or null` |
| `assignment` | `name`, `op`, `index: E?`, `value: E` |
| `declaration` | `keyword`, `type`, `flags: string[]`, `assignments: declaration_target[]` |
| `command` | `name: E`, `source_name: string?`, `args: E[]`, `best_effort: boolean` |
| `pipeline` | `negated: boolean`, `commands: S[]` |
| `if` | `condition: B`, `then: B`, `elifs: [{condition: B, body: B}]`, `else: B?` |
| `while` | `until: boolean`, `condition: B`, `body: B` |
| `c_for` | `init: B`, `condition: B`, `update: B`, `body: B` |
| `for` | `variable`, `words: E[]`, `body: B` |
| `case` | `op`, `value: E`, `items: [{default: boolean, patterns: E[], body: B}]` |
| `function` | `name`, `parameters: parameter[]`, `return_annotation: "int" or null`, `body: B` |
| `redirected` | `statement: S`, `redirects: [{fd: integer?, op, target: E}]` |
| `list` | `op`, `left: S`, `right: S` |
| `group` | `body: B` |
| `suppressed`, `negated`, `return_producer` | `statement: S` |
| `arith_test` | `expression: A` |

A command's `name` contains its resolved head; `source_name` retains its
original spelling when resolution replaced it. Source binding names remain
human-readable, not canonical fact identifiers. Function result inference
lives in `facts.functions`, not `return_annotation`.

A positional function has an empty `parameters` array. A parameter's `name`
is its source spelling; `annotation` is its written type, or null when the
function annotates none (DD#141 makes annotation all or none). The calls
decide an unannotated parameter's type, which `facts.types` retains. Each
parameter node is the `target` reference of its binding.

C-style omissions are empty section bodies, including an omitted condition;
no synthetic true expression is presented as source. Continue destinations
remain explicit facts. Indexed arithmetic updates retain one index, the
operation and the original RHS, not a duplicated index inside a synthesized
read. Parser-normalized increments use the corresponding mutation structure.

Assignment `op` is `set`, `append`, or an arithmetic operation below.
Declaration `keyword` is `declare`, `export` or `readonly`; `type` is `string`
or `int`. These are normalized IR categories, not a promise that every
historical spelling is accepted. Redirect `op` is `write`, `append`, `read`,
`dup_output`, `dup_input` or `read_write`. List `op` is `and`, `or` or
`background`; case `op` retains its parsed comparison spelling.
An omitted redirect fd stays null; its operation supplies the default
(stdout for output forms, stdin for input forms, including `read_write`).

| Expression `kind` | Additional fields |
|---|---|
| `literal`, `single_quoted` | `value: string` |
| `simple_expansion` | `name: string` |
| `double_quoted`, `concat` | `parts: E[]` |
| `array` | `items: E[]` |
| `assoc_array` | `items: [{key: string, value: E}]` |
| `parameter_expansion` | `name`, `operator: string?`, `taint_off: boolean`, `index: E?`, `operand: E?` |
| `subscript` | `name`, `index: E` |
| `command_substitution` | `producer: S`; see `isolated_captures` for `$(exec f)` |
| `slurp_file` | `path: E` |
| `arithmetic` | `expression: A` |
| `test` | `expression: T` |

Parameter operators retain the parser's vocabulary, not Bash semantics:

| `operator` | Meaning and operand representation |
|---|---|
| `null` | Plain parameter value; trust may still be set independently |
| `:-` | Scalar/cell default; a literal operand, or `null` for an empty default |
| `:?` | Scalar/cell require; optional literal diagnostic text |
| `:~` | Scalar/cell elision; no operand |
| `substring` | Literal normalized offset/length text, such as `"1:2"` |
| `arrvals` | Collection splat without an explicit disposition |
| `arrvals_default` | Splat default with a literal operand; no operand means elision |
| `arrvals_abort` | Required nonempty splat, with optional literal diagnostic text |

In particular, `@{a:-}` has an **empty literal operand**, while `@{a:~}` has
`operand: null`; these cannot be conflated. Scalar `${x:-}` uses `null`, so
operand interpretation depends on the operator rather than a universal rule
that null means elide. `taint_off` is independent of every disposition:
`${x:!}` has no operator, while `@{a:!~}` has `arrvals_default`, a null
operand and `taint_off: true`. Optional `index` retains cell expressions.
Sed sugar is already represented by its constructed intrinsic expression;
do not expect a raw `s/.../` parameter tag. Retired or malformed operator
sentinels rejected by the parser are not accepted vocabulary.

| Test `kind` | Additional fields |
|---|---|
| `test_unary` | `op`, `operand: E` |
| `test_binary` | `op`, `left: E`, `right: E` |
| `test_not` | `expression: T` |
| `test_and`, `test_or` | `left: T`, `right: T` |

Test operators retain their parsed spellings. A consumer must recognize
supported operators explicitly, preserving lazy `and`/`or` evaluation.

| Arithmetic `kind` | Additional fields |
|---|---|
| `arith_literal` | `value: i64` |
| `arith_var`, `arith_dollar_var` | `name` |
| `arith_binary` | `op`, `left: A`, `right: A` |
| `arith_unary` | `op`, `operand: A` |
| `arith_assign` | `name`, `value: A` |
| `arith_ternary` | `condition: A`, `then: A`, `else: A` |
| `arith_comma` | `items: A[]` |
| `arith_call` | `name`, `args: A[]` |
| `arith_paren` | `expression: A` |
| `arith_expansion` | `expression: E` |
| `arith_subscript` | `name`, `index: A` |

Binary operations are `add sub mul div mod pow eq ne lt le gt ge and or shl
shr bit_and bit_or bit_xor`; unary operations are `neg pos not bit_not`.
`arith_assign` occurs only as an attest predicate's top-level `=` (DD#93);
every other arithmetic write is an assignment statement or a diagnostic.
A structural `arith_var` can denote a nullary function: use the resolved
operation fact rather than guessing from its spelling.

## Retained facts

Unless stated otherwise, a node-keyed table is an array of
`{"node": ID, "value": VALUE}`. A missing row means no retained answer, not
an implicit default. A present null value can instead mean a queried but
unknown type. Source links retain their own honest origin.

### Names, contexts and types

`scopes` contains `{id, owner, node, inputs}`. Scope IDs are distinct from node
IDs. `node` is a nullable **integer identifying the carrier**, not a source-link
object or necessarily its body. Nullable `inputs` identifies the inherited argument/
slot context. Owner kinds are `global`, `function {name}` and
`predicate {parent}`. Scope zero is global. A capture owns no scope.

`bindings` contains `{id, name, owner}`: an opaque canonical string ID, its
source spelling, and owning scope. Do not parse a mangled name to recover
ownership. `node_scopes` maps occurrences to lexical scopes. `references`
maps occurrences to `{reference, role}`:

| Part | Variants |
|---|---|
| `reference` | `ordinary {binding}`, `arguments {owner}`, `slot {owner, index}` |
| `role` | `value`, `target`, `container`, `collection_argument {slot}`, `attest_subject`, `predicate_binder` |

Each variant is an object with a `kind` field. Slot indices are zero-based;
source A-E is not a collection type. A function's shared globals
remain the same bindings, while separate private `item` names have different
owners and identities.

`types` has seven tables:

| Table | Row/value |
|---|---|
| `bindings` | `{binding, scalar_or_element: "int" or "string", collection: "array", "map" or null}` |
| `scalar_words` | Node rows of `"int"`, `"string"` or null |
| `arithmetic_inputs` | Node rows of the pre-conversion scalar/cell type, or null |
| `assignment_values` | Node rows of the assignment interpretation below |
| `integer_operands` | Node rows of `literal {value: i64}` or `typed_value` |
| `checked_defaults` | Node rows of exact checked integer default values |
| `for_bindings` | Node rows of the actual checked binder type |

Temporary predicate-scope binders can lack a row in `types.bindings`.
Their lexical identity remains present; the missing row is not a default type.
Exported IR gives every parameter its row: every function there has a call
(SB5116, DD#86), and a call decides each parameter (DD#141).

A collection type is `{kind: "array" or "map", element: "int" or "string"}`.
Assignment interpretation is either `scalar {target: scalar_type?,
integer_literal: i64?}` or `collection {target: collection_type?,
from_array: string?}`. `from_array` is the canonical conversion-source
binding, not a boolean. Unknown target types stay null. Word type, admitted
integer literal, converted value and collection element type are distinct.

### Functions, calls and results

`functions` contains `{name, result, exits, scalars, collections}`:

| Field | Contents |
|---|---|
| `result` | `void`, `status` or `int` |
| `exits` | `int`, `status`, or `returns {callees: string[]}`, each with `kind` |
| `scalars` | `{parameters, arity, defects}` |
| `parameters` | Binding IDs of the named parameters, in order; empty for a positional function |
| `arity` | `fixed {min, max}` or `variadic {floor}` |
| `defects` | `hole {index}`, `mixed {index}`, `required_after_optional {index}` |
| `collections` | Null, or `{arity, slots: [five nullable collection types]}` |

An unavailable collection signature is different from zero arguments or a
known count with unresolved slot types. Exported IR has neither, because
every function there has a call (SB5116, DD#86).
A call's leading scalar actuals bind `parameters`; `arity` and `defects`
describe only the remaining actuals, which the function's `args` holds.

`operations` contains `{source, name, target, intrinsic_verdict}`. Target kinds
are `builtin {builtin}`, `intrinsic {denotation: "int", "string" or
"statement"}`, `function`, and `external`. The retained `name` distinguishes
actual spellings and resolved paths. `intrinsic_verdict` is `presence`,
`match`, `operation` (DD130 rule 7: `mkdtemp`, `getcwd`) or null; null does not
mean every operation is resultless.

`collection_calls` contains `{caller, callee, source, definition, arguments}`.
Arguments remain in callee-slot order and contain `{name, source, position,
binding}`. `position` is the zero-based position among all arguments,
excluding the command head, not the collection-only ordinal; `binding`
is `collection {type}`, `forwarded {index}`, or null. Forwarded slot indices
are zero-based too.

The builtin classification vocabulary, also used by native observations, is:

```text
write negate_test_result invert_branch set_test_from_status set_test_from_pipe
let_exit test_value store_bg_pid trap_signal signal_flag signal_checkpoint
table_delete table_delete_idx echo test noop nb exit fail exec cd wait close
attest read mapfile argv glob rglob break continue return signal unset len
strlen keys slice join sub gsub match match_all toupper tolower basename
dirname other
```

These are compiler categories, including internal operations. For example,
the historical `mapfile` classification is not permission to write a source
`mapfile` command. Source names, structural tags, classification tags and
supported target features must not be collapsed into one namespace.

### Storage, acquisitions and control

`binding_properties` contains `consts: [{binding, source}]`,
`scratch: [{binding, node, diagnostic}]`, nullable `err_imports`, `immutable`
and `global_storage: [{binding, storage}]`. Imports and immutable bindings
are sorted name arrays; storage is `int`, `string` or `table`. ERR imports
are the actual contextual analysis, not universal readonly/global-read
classification; an empty ERR body can still have imports. Absent ERR has
`null` imports; present ERR has an array, possibly empty.

Const/scratch declarations, global identities and canonical contextual ERR
imports belong to checked source preparation. Global storage categories use
the checker's actual scalar and collection types, not native storage copies.
The late ERR safety gate consumes the retained imports; exporting that set
does not migrate the check. `immutable` still includes lowering-created
argument collections and is not replaced by source declarations alone.
Named parameters (DD#141) are immutable bindings as well.
Scratch mutation through collection arguments is now rejected during source
checking, with the native SSA guard retained. This adds no wire field and
does not migrate caught-scratch read permissions or the regex proof gate.

`acquisitions` has node rows of `{source, classification}`, keyed by the
`command_substitution` or `slurp_file` expression. Classification is
`value {introduces_taint}`, `output {buffer_eligible}`, `file_read` or
`unresolved`. `function_outputs` contains `{name, paths}`, where paths has
`direct`, sorted `owners` and `stdin`. Buffer eligibility is not effect
freedom, actual capture transport or a complete value-taint answer.

`input_observations` contains `{node, observations: [{source, observation}]}`.
The observation is `reader {input, target, origins}` or
`output {site, paths, stdin, origins}`. Reader input is `arguments`, `stdin`
or `pipeline`; output site is `capture` or `pipeline_stage`. Origin sets use
`shared {owner}`, `abandoned {owner}`, `unrefreshed`, `incoming` and
`stdin`. These are actual analysis visits, not runtime executions. Equal
visits deduplicate; distinct contexts are not unioned. Missing visits and
empty origin sets are not proof of clean input.

`loop_transfers` has node rows of `{source, target, kind: "break" or "continue"}`.
Targets identify the validator's lexical destination; never count loops
across a function body boundary.

`isolated_captures` is the sorted array of `command_substitution` expression
IDs whose producer is DD#139 rule 6's isolated call. The producer is written
as authored, `exec f ARGS`: there the `exec` head means "run this one
user-function call in a forked child", not process replacement, and the first
argument names the function. Facts keyed by that command describe the call:
its `operations` row names the function with a `function` target, and a
`collection_calls` argument's `position` counts the call's own arguments,
after the function name, so `=xs` in `exec f one =xs` is position 1. Only the
child's standard output and status return; writes, descriptor changes and
jobs inside the call stay in the child. A consumer that does not implement
isolation must refuse a nonempty array rather than read `exec` as replacement.

`source_fds` is the canonical source descriptor set retained by checked source
preparation, including functions that never run, nested operands, handlers
and literal close operands. Lowering consumes the same set; export does not
depend on its native copy. A runtime must also reserve standard descriptors.
`external_dependencies` is the sorted resolved dependency set retained by the
shared source resolver, including command-bearing exec targets, functions that
never run and unreachable source. Inline builtins and fd-only exec add no
executable.
Export does not recollect dependencies from native lowering. Runtime private
descriptor numbers are not source identities.

## Supplemental native lowering observations

`native_lowering` preserves actual native decisions, not a second executable
program, with one legacy-namespace exception: `exec_targets` is now owned by
shared source resolution. JSON15 retains its existing field location.
This object has `origins`, `private_initializations`, `scratch_constructions`,
`capture_results`, `exec_targets`, `stage_redirects`, `handler_inputs`,
`observations` and `exiting_signals`.

An origin has `id`, nullable `source`, `diagnostic`, nullable `parent`,
nullable `attest` diagnostic span, boolean `for_binding` and `nonempty_test`,
nullable `body`, and nullable `result_context`. `body` is `{source}`, the
function body being lowered. Context is `statement`, `condition`,
`logical_guard`, `negation` or `return`. Origin IDs identify lowering
occurrences; multiple occurrences can share a source node. In a declaration
with several declarators, each declarator has its own origin. That origin is
a child of the statement's, and its source is the declarator's target. A lone
declarator shares the statement's origin. Missing context
is not statement context.

A native variable reference is `{name, version, type}`. Its `type` is native
storage typing (`int` or `string`), not necessarily the source collection's
element type. Private initialization rows are `{target, body_origin}` and
identify actual entry initializations, not their values. Join the owning
scope's carrier to its structural `body.id`, then to the origin's body source;
the carrier and body IDs are different. Scratch construction rows are
`{origin, bindings}`.

The C++ consumer obtains private declarations directly from checked lexical
owners and binding types, not from these native initialization visits.
JSON15 still requires `private_initializations`, but an empty array leaves
generated C++ unchanged. Supplied rows must still have consistent origins,
ownership and native storage types, without duplicate visits. This removes
the native declaration dependency; other required admission joins remain.

`capture_results` has node rows of `{source, result}`, keyed by the
`command_substitution` expression. A result is `value {type}` or `stdout`; a
sole echo is stdout, not a direct string value. These remain native
observations. C++ emission instead uses the capture-keyed `acquisitions`
classification and the parent expression's checked `scalar_words`
type: `value` consumes that type, while `output` requires a string and captures
stdout. `file_read` and `unresolved` are not command-capture classifications.
JSON15 still requires `capture_results`, but empty evidence leaves generated
C++ unchanged. Supplied rows must name unique command-substitution expressions,
with matching source origins and the same channel/type as those frontend facts.

Capture channels are separate from presence/match results, transport and taint.
`handler_inputs` contains
`{handler: "exit" or "err", inputs: [{binding, value: native_variable_ref}]}`.
Handler presence comes from `program`, and C++ global storage comes from
checked bindings/types. JSON15 still requires `handler_inputs`, but its array
may be empty even when source handlers are present. Supplied entries must
name existing handlers; duplicate handlers/bindings, non-global inputs and
invalid native variable references still refuse. Required ERR-import metadata
and taint-enforcement provenance remain independent of these observations.

`exec_targets` has node rows of `{source, path}`, for example:

```json
{
  "node": 22,
  "value": {
    "source": {
      "node": 22,
      "origin": {"kind": "enclosing", "line": 4, "column": 1}
    },
    "path": "/usr/bin/echo"
  }
}
```

The source identifies the command-bearing exec, not a rewritten target word.
Shared source resolution retains the path before native lowering. Bare names
use the producer's absolute PATH directories, including external names such
as `echo`; authored absolute targets remain verbatim. Relative slash-containing
targets reject under the existing source admission policy. Readable target
words remain unchanged. Fd-only exec has no row, and repeated native visits
consume the same source-keyed fact rather than resolving or recording it again.
The consumer does not resolve PATH again. It requires a retained absolute,
NUL-free path and still checks whether the source context is supported.
Resolution on the producer does not establish target-host availability.
A background job that is one external command has no row. Its child execs
the command directly (DD55 rule 8, journal 757), so that child's `command`
observation names the `exec` builtin, though no source `exec` exists. The
job's source structure and `operations` are unchanged.

`stage_redirects` has node rows of `{source, timing, parent_targets}`:

```json
{
  "node": 18,
  "value": {
    "source": {
      "node": 18,
      "origin": {"kind": "enclosing", "line": 3, "column": 5}
    },
    "timing": "before_arguments",
    "parent_targets": [false]
  }
}
```

The node identifies the source `redirected` stage. `timing` is
`before_arguments` or `after_arguments`, relative to child argument
evaluation after pipeline plumbing. Each boolean corresponds to one redirect
in source order: true means native lowering snapshots that target in the
parent. An `after_arguments` row has only false flags. After those parent
snapshots, child-side target evaluation and redirect application proceed one
at a time; an earlier failure prevents later child target evaluation and
command execution. Standalone redirects have no stage row. Repeated lowerings
of one source stage must agree.

These remain actual native observations, not a portable ordering requirement.
Under DG's explicit DD16 ruling, C++ evaluates and retains command/stage/reader
arguments first, then evaluates and applies each attached redirect in order.
Stage evaluation remains in the child after plumbing. The consumer validates
the table's schema and the consistency of any rows present, but does not
require a timing row for translation or use its timing/snapshot choices.
Removing the rows or changing valid timing/masks leaves generated C++
unchanged. No ordinary-command timing table is introduced to reproduce native
partial-lifting behavior; the native ordering repair remains separately owned.

Each observation is `{block, instruction, origin, fact}`; instruction is null
for a terminator. Source-origin instructions update the current origin; a
block starts with its retained origin. Supported fact kinds and fields are:

| `kind` | Other fields |
|---|---|
| `command` | `name`, `builtin`, `checked` |
| `capture_start` | `site`, `transport`, `source` |
| `capture_end` | `site`, `transport`, `target` |
| `pipeline` | `capture`, `checked`, `suppressed`, `negated` |
| `pipeline_finish` | `site`, `checked`, `preserve_status`, `verdict_joins` |
| `redirect_push` | `site`, `checked` |
| `redirect_pop` | `site`, `fds`, `close` |
| `read_line`, `read_array` | `target`, `fd` |
| `split_value` | `target` |
| `argv_fill` | `target`, `start` |
| `keys_fill`, `slice_fill` | `source`, `target` |
| `match_into` | `target`, `all` |
| `map_from_array` | `source`, `target`, `mode`, `taint_off` |
| `glob_fill` | `target`, `checked` |
| `lifetime_start` | `target`, `collection` |
| `collection_publish` | `target`, `source`, `append_to` |
| `attest`, `attest_retag` | `target`, `source` |
| `attest_all` | `source`, `binders`, `is_map`, `if_form` |
| `attempt_start` | `inputs` |
| `attempt_end` | `failed` |
| `recover_global` | `target`, `sources` |
| `checked_completion` | `check_status` |
| `fork`, `child_exit` | None |

Capture transport is `buffer` or `memfd`; a direct value-pipeline capture uses
`pipe`. A capture-source record is `{source: source_link?, origin: origin_id?}`.
Pipeline capture is `none`, `reader {site}`, or
`value {transport: "pipe", target, source}`, each with `kind`.
Reader `fd` observations use a nonnegative OS descriptor or the negative
native handle `-1 - site`, where `site` is a u32 reader-site identity.
That handle is not an OS descriptor or a portable reader allocation.
C++ parent-reader selection and verdict participation instead use the final
checked source operation/loop and stage marks. A captured named function may
execute a parent-reader pipeline; DD139 rejects a read/readline stage or
reader loop directly inside the capture's own pipeline producer.
Read/readline contributes unless discarded; a final reader loop does not.
JSON15 still requires `observations`, but empty evidence leaves these programs'
generated C++ unchanged. Supplied reader launches require normal completion
at every site. Repeated visits must agree with one another and the source;
preserved-status completions do not satisfy normal completion. Discarded
lowering probes may still leave orphan completions.

Redirect close is `restore`, `keep_on_success` or `keep_and_bind_on_success`.
Map-from-array mode is `0` (fallback key), `1` (abort) or `2` (discard);
its trust flag remains independent.

Ordinary assignments, tests, cell writes, array appends and full CFG
terminators are deliberately not serialized as executable instructions.
Origin presence does not prove runtime reachability; unused templates and
repeated inlining can both leave observations. Native operational checks do
not replace the source's explicit discard, attempt marker or result consumer.
`exiting_signals` alone is not the unavailable portable signal plan.

## A real-source example

This complete source is accepted without taint bypass:

```sash
fn twice -> int { return $(( ${1:?} * 2 )) }
int answer=$(twice 3)
echo "$answer"
```

Save it as `example.sb`; `sash --emit-ir example.sb >example.json` produces
the full document. Its three top-level statement kinds are `function`,
`declaration`, `command`; the function remains a definition and the
initializer retains its call rather than an inlined execution template.
The actual `facts.functions` entry is:

```json
{
  "name": "twice",
  "result": "int",
  "exits": {"kind": "int"},
  "scalars": {"arity": {"kind": "fixed", "min": 1, "max": 1}, "defects": []},
  "collections": {"arity": 0, "slots": [null, null, null, null, null]}
}
```

The capture's retained result is `{"kind":"value","type":"int"}`, not stdout.
Its `twice` operation has `{"kind":"function"}` as target and no intrinsic
verdict. Those are excerpts from actual output; the omitted source links,
tree and other tables remain in the full artifact.
