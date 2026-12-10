# Retained resolved operation targets

**2026-12-02.** Continuing DG's authorized current-main transpiler roadmap,
the AI retained invocation targets on `cpp-current-main-integration`, after
`e0779b6a`. This is the next shared-fact prerequisite under
[DD16](../decisions/DD16-current-main-and-structured-json-ir.md), not a new
language decision, JSON schema or consumer.

## One interpretation, retained

`CheckedTypes.operations` records each literal-headed command and interpreted
arithmetic invocation with its actual `NodeSource`, name and `CommandTarget`.
The shared resolver distinguishes compiler builtins, additional value
intrinsics, user functions and externals. Command resolution now uses the
same classification when deciding whether PATH lookup is needed.

External records keep the resolved path, not merely the original spelling.
The AST separately retains that spelling. Builtin records preserve their
actual name even where aliases share a `BuiltinCmd` variant.
User-function operations join the already retained call/definition/signature
facts by occurrence. A missing source identity remains missing; the vector
still retains the occurrence and honest origin.

Arithmetic discovery extends the existing interpreted resolver walk.
The older user-call APIs project only function targets from that walk.
Bare integer-function names remain calls; ordinary grouped variables do not.
The reconstructed word operands of `len`/`strlen` remain pruned, so
`(strlen number)` does not invoke a function named `number`. Dollar-variable
reads do not become bare function calls. No exporter-private traversal or
second name interpretation was introduced.

The checker records operations only after successful checking, using its
existing scoped traversal and final function environments. This does not
make direct type-check API calls equivalent to the full CLI pipeline.
Target recognition alone is not validation, result-channel analysis or
target admission; recognition-only retired names are not thereby supported.
Complete arithmetic/conversion facts and provenance remain separate work.

## Cross-pass and behavioral evidence

The new API test resolves a legal source program through actual command and
lexical resolution, then joins retained targets to command nodes, source
contexts and user-call records. It covers builtin, intrinsic, user-function
and resolved-external targets, repeated arithmetic calls, nested captures,
both handler roots, and intrinsic literal versus grouped-variable operands.
Lowering leaves the retained checked result unchanged.
The existing absent-ID test now also checks operation counts, targets, names,
origins and missing identities. The focused run passes 26 tests.

Five independent, separately compiled mutations exercise those assertions:

| Mutation | Observed failure |
|---|---|
| Record every command as external | `External` differs from `Builtin(Echo)` |
| Use the containing statement for an arithmetic occurrence | `number` falsely joins an `echo` command node |
| Descend into intrinsic word operands | A phantom call raises the occurrence count from 25 to 26 |
| Replace the resolved path with source spelling | `printf` differs from `/usr/bin/printf` |
| Fabricate ID zero when an arithmetic source ID is absent | `Some(NodeId(0))` differs from `None` |

Each run selects exactly the new join test and the extended absent-ID test:
one fails, one passes. The first four fail the join; only the fifth fails
the absent-ID invariant. A private checker initially expected the last
assertion to render `is_none()`, while the test uses equality with `None`.
The captured failure already proved the intended mismatch; correcting that
log assertion required no product change or rerun. All mutations are restored.

The legal fixture also runs through the real CLI before and after the
change in native and C, without taint bypass. It prints exactly:

```text
direct 1 1 1 1 2
nested 1 1 1 1 2 14 2 6
1
VALUE
7
```

All four runs return zero with empty compiler/runtime stderr.
Both Janet schema-5 and emitted-C artifacts are byte-identical.
This executes normal EXIT, not a separate fail/ERR path; the API join
independently covers the ERR source root. The C fixture uses the actual
spec harness's static, no-startfiles link recipe.

The initial arithmetic classifier and large join test exceeded the live
complexity rubric. Separating target selection from traversal, and command
inventory/target assertions from the test driver, brings them below the
unchanged gate without suppressions or a new interpretation.

## Acceptance boundary

The serialized ordinary gate passes `NEW=0 FLIPS=0 RETIRED=0 TOTAL=13704
SKIPS=13`, rows `8005882-8019585`. Against `7992178-8005881`, all 13704
identities and statuses are unchanged: 6981 native passes, 6710 C passes
and the same 13 C skips. No failures, ghosts or plan mismatches occur.
The sweep takes 372 seconds; the complete command takes 407.73 seconds.
Rust unit counts are 267/27/20; comparison controls pass.

The three changed source files, rebuilt CLI, runtime archive and both local
locks match the saved positive identities after restoration and acceptance.
The inventory records target retention without claiming serialization or
capability completion.

Evidence is in the session's `files/cpp-operation-facts-20261202/`:
frozen original sources/compiler, positive identities, real-CLI fixture and
artifacts, five control logs, their checked outcomes and the ordinary gate.
Native main and the original experiment/reference checkouts remain separate.

The [shared-facts owner](../tasks/ir-checked-source-facts.md) stays open for
full element/arithmetic/conversion interpretation, result channels and
consumption, capture transport/provenance, source descriptors, actual
validation/target qualification, public lifetime packaging and one retained
driver result. Runtime alignment, canonical JSON replacing Janet, the
independent Rust consumer and generated C++ acceptance remain work under the
same authorization.
