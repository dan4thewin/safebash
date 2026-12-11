---
title: "DD#16 - Current-main language, readable JSON IR, and a generated C++ slice"
status: accepted
---

DG accepted the recommendations on 2026-12-01 after a skeptical review of
the producer draft and existing runtime. This records the selected direction;
the [roadmap](../tasks/cpp-current-main-roadmap.md) owns delivery. Its JSON
producer and first generated slice are now implemented on the integration
branch. The broader runtime and fifteen hand-written pairs are not evidence
of consumer support beyond the delivered capability manifest.

## Current rules

1. Use the language implemented by current native main as the starting
   contract, with an explicit inventory separating implemented behavior,
   accepted-but-pending changes, known bugs, and target differences. Do not
   freeze the experiment's old compiler or canonize a native bug.
2. Retain the selected C++17 runtime, ordinary standard-library values,
   single-threaded fork/exec, and real generated functions/control flow.
   Translate the parsed source, with most operational behavior supplied by
   libraries/runtime. The consumer receives valid, source-shaped IR from a
   separate producer, which may use the native pipeline to generate and
   validate it. Native execution plans are not C++ emission instructions.
   The independent C++ target does not become the existing `--emit-c` backend.
3. Retain sorted collection order, modified ECMAScript regex, counted regex
   subjects including NUL, and standard regex iteration. These are named
   differences, not permission for unrelated semantic drift.
4. Source map-key loops snapshot their sorted keys once at entry. Body
   cell lookups remain live. Insertions, deletions, reinsertion, clearing,
   and replacement cannot alter the saved key sequence. This revises
   DD#7's source-iteration choice; its mutation-safe live C++ ranges may
   remain useful library APIs, but are not the source key-loop implementation.
5. Adopt current result, binding/lifetime, capture, failure, and collection
   publication rules. In particular, ordinary `exit [N]` selects EXIT for
   every status, `fail [N]` selects ERR even for zero, and an exit from
   either handler terminates directly. Ordinary fillers accumulate complete
   batches; scratch is freshly constructed and immutable. The older runtime
   contracts require migration, not merely new names in JSON. Pipeline
   aggregation selects the first effective failing stage in source order,
   after per-stage discard/negation, while retaining every raw outcome.
   DG's 2026-12-04 rulings revise DD#3's former rightmost choice and allow
   marks to handle recoverable child setup/exec failures. Parent
   setup/cleanup errors keep precedence and remain outside stage marks;
   argument/body checks and fatal-fork propagation are unchanged.
   DG's 2026-12-05 ruling applies arguments-first consistently in C++,
   ahead of the native repair: retain arguments, then evaluate and apply
   each attached redirect in source order, stopping at failure, then run
   the body. Stages remain child-local after pipeline plumbing. Do not
   reproduce native partial-lifting quirks through a timing table.
6. Replace Janet output with one versioned, deterministic, pretty JSON
   representation. It remains inert data. The same prepared text is emitted
   by `--emit-ir` and embedded in native artifacts; extraction stays verbatim.
   Do not maintain a parallel legacy exporter or a lossy human-only format.
   Preserve shared language checking and the existing taint bypass policy.
   The delivered producer runs the SSA taint backstop before export;
   this is an allowed upstream dependency, not a check to duplicate in
   the consumer. The IR carries semantic
   inputs, not a history of checks applied or a producer/consumer trust
   protocol. Native/C and `--manifest` admission otherwise remain unchanged.
7. Preserve recognizable functions, calls, branches, and loop headers,
   including first-class C-style loops. Keep source names and honest
   locations visible beside capture-local identities. Separate structural
   nodes from linked semantic facts; do not substitute SSA or runtime calls.
   Generated C++ serves both portable execution and a human-comprehensible
   oracle. DG reaffirmed this on December 11: the actual default output must
   meet the source-shaped hand-written examples, not merely compile and run.
   [Readability rehabilitation](../tasks/cpp-readable-oracle-output.md)
   owns the correction; a separate pretty-output mode is not the remedy.
   Carry node identities and origins directly on the shared AST, including
   arithmetic and tests, rather than in a parallel structural-path index.
   Assign identities before resolution and preserve them through cloning
   and rewriting. Identity is separate from diagnostic location.
8. The producer retains the shared language frontend's checked identities, types,
   signatures, effective void/status/int results, operation roles, and
   source-FD inventory. The consumer must not rediscover those facts.
   Native SSA blocks, inlining visits, instruction positions and poll masks
   are not translation inputs. Source/runtime semantics determine signal
   handling and local publication/attest protection, not replay of a native
   schedule. DG's December 10 ruling makes a caught attest and its immediate
   call-free failure action one dispatch-free unit, as defined in
   [DD15](DD15-checked-exit-explicit-err.md#signals-and-consumer-obligations).
   It does not protect later recovery calls. Regex proof stays in the shared
   frontend; target syntax validation belongs to the consumer, not a second
   source taint or flow checker.
9. Implement the independent JSON reader/C++17 emitter as a standalone
   Rust CLI under `sash-cpp/`. It imports no compiler crate or internal AST.
   Its input contract is the serialized document, not a private Rust API.
10. Deliver the representative signal-free slice before finishing every
    runtime family: functions/typed results, branches, C-style continuation,
    collection passing, external stdout capture with separate status, and
    current EXIT/ERR routing. Refuse unsupported features explicitly.
    Regex, bounded pipelines/readers/jobs, close, persistent redirects and
    general process replacement and kernel-backed or compiler-managed buffer
    captures in admitted word positions are delivered extensions. Bounded
    core/list/collection/path forms and shared directory selectors are now
    delivered too; the capability manifest defines their exact scope.
    General capture conditions, anonymous status results, signals and ERR
    call attempts retain their later owners.

## Baseline and authority

The original inspected native baseline was
[`85299be94d072227b63c53cdc0bff3f57b4a3b41`](https://github.com/dan4thewin/safebash/tree/85299be94d072227b63c53cdc0bff3f57b4a3b41),
not the experiment checkout's local `main`. Its IR was Janet schema 4.
The replacement uses a new version and rejects unsupported versions.

The C++ runtime at `3dddff75b981d485ef41fd2ab50bdf73d84bc9d3`
last compared its pairs with native `09a5bd497cae238b7412ea8357943e541b590c1d`.
The native implementation carried in this experiment stops at
`2fc6a22c328d3f67b431c4f619e3fa8b914d318e`. Those are three distinct
provenance points. Refresh the implementation base and record it per
milestone without rewriting the preserved experiment history.

Main adopted the non-C++ changes as
[`f86d530c`](https://github.com/dan4thewin/safebash/commit/f86d530c871fead022c55a226850400032c17cc9)
on December 10, including JSON version 9, shared checked-source facts, native
tracing and the independent trace augmentor. DD104/DD109, CLI/docs, fixtures
and artifact assertions are reconciled on main. See the [wire reference](../../docs/IR.md)
and [producer delivery](../journal/054-structured-json-ir.md). The independent
consumer now compiles and executes the same frozen representative corpus on
Linux GCC/Clang and real Apple Clang/libc++;
[journal 055](../journal/055-first-generated-cpp-slice.md) records that
separate first-slice result; [journal 057](../journal/057-target-regex-alignment.md)
records the regex extension. The [capability manifest](../../sash-cpp/transpiler/README.md)
limits admission to the actual implemented subforms. The adoption excludes
`sash-cpp/` and preserves all experiment records without consolidating them;
[native journal 694](../../notes/journal/694-main-ir-and-trace-adoption.md)
records its exact boundary. DG then authorized ordinary merge `660e8390`
back into `cpp-current-main-integration` before continued C++ implementation.
That merge preserves the C++ subtree; later branch work is not automatically
adopted on main. Neither adoption nor synchronization claims whole-language
transpiler completion.

The retained regex differences require target-consistent validation.
A Plan 9 validity result cannot certify ECMAScript execution. Literal
admission, `r?`, immutable-value proof, and consumers must agree on the
target dialect. The frontend may skip engine-specific syntax validation for
IR export; the consumer always validates direct literal pattern operands
with its actual C++ engine. It does not need serialized proof certificates
or a list of deferred checking obligations. DD#12's consumer translation
includes computed replacement templates and literal dollars/backslashes,
not only C++ string escaping.

## Backend independence, clarified 2026-12-08

**Historical scope:** the native-free producer requirement below was
[withdrawn on December 9](#validated-ir-boundary-clarified-2026-12-09).
Source-shaped C++ and the separation from native execution-plan replay remain.

DG clarified that this is a source-to-source compiler, not a consumer of a
serialized list of native compilation steps. Generated code should strongly
resemble the original program in C++ syntax; libraries/runtime supply most
behavior. If the native compiler and Cranelift are abandoned, retaining the
parser and the language checks needed by the C++ path must still suffice.

This applies to the whole seam, not only signals. Lexical identity, checked
types, signatures, source descriptors and result meaning are language facts.
Native storage versions, selected native instructions and checkpoint placement
are implementation observations. A needed semantic fact currently discovered
during lowering must move to a shared frontend producer, not be renamed while
retaining its native dependency or independently inferred by the consumer.
Optional native diagnostic artifacts may remain outside the required contract.

The current implementation is not yet independent in this stronger sense.
JSON9 preparation invokes native SSA lowering and several SSA-based checks.
Private C++ declarations now use checked lexical ownership and types without
requiring native initialization visits. Capture channels and scalar result
types now use the existing frontend acquisitions and checked scalar words;
native capture-result observations are validated but not required for emission.
Parent-reader selection and verdict participation likewise use checked source
operations/loops and stage marks, including captured pipelines. Supplied native
launch/completion visits remain consistency evidence, not emission inputs.
Handler presence now comes from the source program, with global storage
from checked bindings/types; native handler-input rows are checked when
supplied but need not be complete. JSON9 still requires the observation
fields. Canonical contextual ERR imports now belong to checked source
preparation and export; native lowering consumes the retained set.
Scratch write admission now covers collection arguments and forwarding before
lowering, using the existing canonical mutation and slot-use analyses. Its
native SSA guard remains a backstop. Synthetic immutable properties,
caught-scratch read permissions and remaining regex/terminal/SSA-taint checks
remain native-dependent, including the actual ERR readonly check.
The [backend-independence owner](../tasks/cpp-backend-independent-frontend.md)
was created to own their migration and a real source-to-C++ build/run without native
lowering, codegen or runtime. Building only the standalone consumer against
native-produced JSON does not prove that requirement.

The [signal owner](../tasks/ir-signal-plan-export.md) now owns source/runtime
signal generation, not export of native poll placement. The native
[prompt-EXIT change](../../notes/tasks/uniform-caught-attest-prompt-exit.md)
stays backlogged; implementing it or introducing a second native-derived
schedule is not the prerequisite for this architecture. The immediate
caught-failure timing question was left open here and subsequently settled
by DG's December 10 ruling in DD15.
No replacement schema, public CLI or library API is selected by this
clarification.

## Validated-IR boundary, clarified 2026-12-09

DG clarified that "removing the native backend was hyperbole" and that he is
"comfortable with the transpiler depending on something else to
generate/validate/vouchsafe the IR." The transpiler is only handed legal IR
representing a valid program. Source-language validity is an upstream
precondition, not something the consumer must re-prove.

The upstream producer may retain native lowering and its existing validation
passes. A native-free source-to-IR pipeline is not required. This supersedes
the stronger December 8 independence requirement, not source-shaped C++
generation, library/runtime ownership or the prohibition on native poll-plan
replay. Existing wire/capability checks and target-specific regex validation
are unchanged; no producer check or bypass policy is removed.

The [frontend-independence owner](../tasks/cpp-backend-independent-frontend.md)
is superseded, not completed by implementation. Its delivered source-fact
ownership and scratch-check improvements remain. The AI's proposed frontend
flow/effect engine or new CFG is withdrawn as a transpiler prerequisite.
Remaining work is generated language/runtime coverage, including signals,
selectors and ERR attempts. The separate immediate caught-failure dispatch
question was subsequently settled on December 10: protect the immediate
call-free failure action with the attest, not later recovery work.
JSON9 and public interfaces are unchanged; signal implementation remains open.

## Export validation boundary

On 2026-12-02 DG selected **"use the backstop"** after comparing checked
export with a pre-backstop inspection snapshot. The delivered `--emit-ir`
therefore rejects a program that fails the shared SSA taint verifier, just
as native and C emission do. That remains the current admission boundary
during further transpiler work. December 9 permits this native implementation
to remain an upstream dependency; the source-language safety checks still
belong to the producer. Do not remove the backstop or duplicate it in the consumer.
The old early-return behavior is not a second inspection dialect.
Existing `--no-taint-cst` and `--no-taint` keep their actual scopes. DG's
December 4 clarification that the consumer needs no check history did not
itself remove any checks.

The driver prepares the capture after the required checks and gives those
same bytes to stdout or native embedding. Code generation does not rerun
serialization or reconstruct semantic facts. `--manifest` retains its
dependency-inspection boundary; C stdout emission retains its own existing
checks and has no ELF embedding obligation.

### Regex separation (2026-12-04)

DG selected syntax skipping in the native producer and unconditional literal
regex validation in the transpiler, rather than coupling the producer to a
C++ validator. Shared language, immutability, same-value/all-reaching-path
`r?` proof and forced-pattern refusal remain in the producer, currently
alongside the SSA taint backstop. These remain upstream obligations.
Only engine-specific syntax admission moves to the target.
Literal `r?` candidates and ordinary strings are data, not static pattern
uses. Failed target validation must not publish C++.

DG also directed removal of automatic literal-argument certification to the
[native backlog](../../notes/tasks/regex-literal-argument-validation.md), with
the transpiler proceeding under that stricter rule now. Actual caller-side
`r?` proof for an unchanged immutable argument still propagates. Ordinary
native/C admission is not changed by this experiment implementation.

The AI's reversible implementation choices are an IR-only
`--skip-regex-validation` switch and a consumer-side validator executable
built with the selected C++ toolchain. The latter can run through an explicit
executable wrapper when the target's standard library differs from the
consumer host's. This does not select a producer target profile, new regex
grammar, cache or cryptographic identity mechanism.

The delivered regex milestone removes the old wire dialect/proof placeholders
in JSON7 rather than replacing them with a target-certificate protocol. JSON6's existing
taint-bypass provenance and the first consumer's bypass refusal are otherwise
preserved; simplifying those is not a prerequisite or an implicit admission
change in this milestone. The same-value/all-path analysis is not copied into
the consumer. The later [common-selector delivery](../tasks/cpp-transpiler-runtime-before-ir.md#directory-selectors---delivered)
now supplies `glob`/`rglob` and their generated acceptance without changing
that validation boundary.

### Argument and redirect order (2026-12-05)

DG directed: **"Apply the settled arguments-first rule consistently in C++;
backlog later"**. This explicitly selects native DD86's accepted rule rather
than the current native compiler's partial implementation. It applies to
ordinary commands, stages, function calls and readers, not only the persistent
target form that prompted the question.

Evaluate and retain arguments before attached targets. Evaluate one target,
apply its redirect, then advance. Earlier failures stop later work; operand
failures retain their own checks, and failed setup does not undo completed
argument effects or earlier file effects. Preserve enclosing redirects,
capture routing, child-after-plumbing evaluation and lexical reader ownership.

The [native ordering owner](../../notes/tasks/q-stage-capture-redirect-order.md)
retains the repair and its broader ordinary-command evidence. Native stage
timing/snapshot rows remain qualified observations in JSON9, not instructions
for C++ translation. No ordinary-command timing table is required.
JSON9 separately retains resolved command-bearing exec targets at the actual
producer handoff; this semantic fact does not select new replacement contexts.
[Journal 066](../journal/066-ordered-redirects-and-exec-targets.md) records the
bounded implementation and explicit native file-state differences.
The subsequent [replacement increment](../journal/067-process-replacement-and-generated-err.md)
uses those targets in the remaining admitted process contexts and applies
the same ordering rule. A fifth file-state difference pins replacement
argument ordering. Native's separate forwarded-exec setup defect is
[backlogged](../../notes/tasks/bug-return-exec-redirect-setup-aborts.md)
under DG's direction to retain the correct C++ forwarding, not redefine
the language around that defect.

## Readability and proof

DG selected direct AST metadata on 2026-12-01. Giving arithmetic and test
nodes the same metadata-bearing shape as statements and words requires a
shared parser/walker/checker/lowering migration, but correspondence then
travels with a node instead of depending on synchronized traversal paths.
This is an internal representation choice, not a language change or an
instruction to expose compiler-generated names in the document.

A reader must be able to follow a function and its calls, identify binding
names/types, and read a loop's four sections without decoding mangled names,
joining IDs for every operand, reparsing strings, or reconstructing a CFG.
Deterministic formatting, a documented operation vocabulary, and small
real-source examples make that requirement reviewable.

The delivery proof is source -> real `sash --emit-ir` -> Rust consumer ->
generated C++ -> host compilation -> execution. Independent expected bytes,
statuses, and state are primary. Compare native results only on agreed
common semantics; pin deliberate differences to their own expected results.
Hand-written equivalents and JSON shape checks remain useful, but cannot
replace this chain.

DG also accepted publication of the revised producer draft and task set.
That initial planning approval did not authorize implementation. DG later
approved the linked integration worktree and directed "start work on the
plan"; implementation proceeds there under the roadmap, without implying
adoption onto native main or an unverified platform claim.
