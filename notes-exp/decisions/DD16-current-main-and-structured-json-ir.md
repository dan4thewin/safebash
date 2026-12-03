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
   contracts require migration, not merely new names in JSON.
6. Replace Janet output with one versioned, deterministic, pretty JSON
   representation. It remains inert data. The same prepared text is emitted
   by `--emit-ir` and embedded in native artifacts; extraction stays verbatim.
   Do not maintain a parallel legacy exporter or a lossy human-only format.
   Run the shared SSA taint backstop before export. Preserve the existing
   taint bypass switches and state which checks were enforced or bypassed;
   never describe a bypassed or unreached check as passed. Native/C admission
   and `--manifest` admission otherwise remain unchanged.
7. Preserve recognizable functions, calls, branches, and loop headers,
   including first-class C-style loops. Keep source names and honest
   locations visible beside capture-local identities. Separate structural
   nodes from linked semantic facts; do not substitute SSA or runtime calls.
   Carry node identities and origins directly on the shared AST, including
   arithmetic and tests, rather than in a parallel structural-path index.
   Assign identities before resolution and preserve them through cloning
   and rewriting. Identity is separate from diagnostic location.
8. The producer retains the shared compiler's checked identities, types,
   signatures, effective void/status/int results, operation roles, and
   source-FD inventory. The consumer must not rediscover those facts.
   Compiler-owned signal planning and target-qualified regex proofs need
   explicit contracts, not consumer-private taint or control analyses.
9. Implement the independent JSON reader/C++17 emitter as a standalone
   Rust CLI under `sash-cpp/`. It imports no compiler crate or internal AST.
   Its input contract is the serialized document, not a private Rust API.
10. Deliver the representative signal-free slice before finishing every
    runtime family: functions/typed results, branches, C-style continuation,
    collection passing, external stdout capture with separate status, and
    current EXIT/ERR routing. Refuse unsupported features explicitly.
    Regex, pipelines/jobs, signals, and ERR call attempts have later owners.

## Baseline and authority

The inspected native baseline is
[`85299be94d072227b63c53cdc0bff3f57b4a3b41`](https://github.com/dan4thewin/safebash/tree/85299be94d072227b63c53cdc0bff3f57b4a3b41),
not the experiment checkout's local `main`. Its IR is Janet schema 4.
The next format must use a new version and reject unsupported versions;
choose the next unused version against the actual implementation base.

The C++ runtime at `3dddff75b981d485ef41fd2ab50bdf73d84bc9d3`
last compared its pairs with native `09a5bd497cae238b7412ea8357943e541b590c1d`.
The native implementation carried in this experiment stops at
`2fc6a22c328d3f67b431c4f619e3fa8b914d318e`. Those are three distinct
provenance points. Refresh the implementation base and record it per
milestone without rewriting the preserved experiment history.

The protected native-main baseline still emits Janet. The integration branch
now implements JSON version 6 and coherently updates DD104/DD109, CLI/docs,
fixtures and artifact assertions. See the [wire reference](../../docs/IR.md)
and [producer delivery](../journal/054-structured-json-ir.md). The independent
consumer now compiles and executes the same frozen representative corpus on
Linux GCC/Clang and real Apple Clang/libc++;
[journal 055](../journal/055-first-generated-cpp-slice.md) records that
separate result. The [capability manifest](../../sash-cpp/transpiler/README.md)
limits admission to the actual implemented subforms. Protected main still
does not emit JSON; no main adoption or full-language completion is implied.

The retained regex differences require target-consistent validation.
A Plan 9 validity result cannot certify ECMAScript execution. Literal
admission, `r?`, immutable-value proof, and consumers must agree on the
target dialect. DD#12's consumer translation includes computed replacement
templates and literal dollars/backslashes, not only C++ string escaping.

## Export validation boundary

On 2026-12-02 DG selected **"use the backstop"** after comparing checked
export with a pre-backstop inspection snapshot. `--emit-ir` must therefore
reject a program that fails the shared SSA taint verifier, just as native
and C emission do. The old early-return behavior is not retained as a second
inspection dialect. Existing `--no-taint-cst` and `--no-taint` keep their
actual scopes, with explicit provenance in the document.

The driver prepares the capture after the required checks and gives those
same bytes to stdout or native embedding. Code generation does not rerun
serialization or reconstruct semantic facts. `--manifest` retains its
dependency-inspection boundary; C stdout emission retains its own existing
checks and has no ELF embedding obligation. Provenance describes the
producer's work, not authentication of subsequently edited JSON.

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
