# Binding references, operand roles and arithmetic resolution

**2026-12-02.** Continuing DG's authorized current-main transpiler roadmap,
the AI retained explicit binding uses on `cpp-current-main-integration`,
after source contexts and construction sites in `186c45bb`. This increment
also repairs two existing resolver bugs; it introduces no new language rule.
The artifact remains Janet schema 5, not the planned JSON interface.

## Retain what resolution knows

`SourceNames` now links identified occurrences to ordinary canonical
bindings, named-function argument collections, or A-E slots. Captures and
predicate scopes use their inherited named-input context, not their private
lexical owner. Ordinary globals remain global even when read in a private
body. Unknown names and unidentified nodes receive no fabricated reference.

References also retain operand roles: value, target, container, collection
argument, attest subject, or predicate binder. These are source-position
roles, not complete read/write effects. The existing name-operand authority
now supplies both qualification and roles; export does not reconstruct them.
Collection arguments retain their ordinal among identity arguments, not
their raw command-argument index. Quoted `'=data'` remains ordinary data;
forwarded A-E references identify the caller's input context.

The complete source census exposed a coupled correspondence defect.
Collection-argument qualification replaced a literal `Concat` with one
`Literal`, discarding identified children. Qualification now rewrites the
existing literal carriers without deleting their IDs or origins. The API
control covers private qualification as well as global collection names.

## Two arithmetic bugs, not target differences

[DD102](../../notes/decisions/DD102-strlen-value-operand.md) distinguishes
the literal operand `(strlen token)` from the value operand
`(strlen $token)`. The binder previously renamed both inside a private
scope. With `str token=abcd`, the former measured the qualified identifier
and returned 12 rather than the authored literal's length, 5.
The resolver now shares `sexpr_arg_is_literal_operand` with validation;
that helper uses the existing intrinsic-operand reconstruction authority.
Parentheses preserve the same operand meaning. No second operand grammar
or permissive fallback was added.

The parser also represents a nullary `(name)` as a potential call before
resolution. Existing lowering distinguishes known functions/intrinsics
from grouped variable reads, but the binder omitted qualification for the
latter. A local `int count=7` followed by `$(( (count) ))` therefore received
false SB5031 instead of reading 7. The binder now applies that existing
call-versus-grouping distinction before resolving the reference. Actual
function calls remain calls.

`bindref.1-.4` pin both defects in named functions and anonymous captures,
including literal/value and grouped/ordinary controls. All four final
assertions fail on the frozen original compiler in both native and C;
all 34 previously existing arithmetic-literal checks still pass there.
The repaired file has 38 checks per mode.

## Independent regression controls

Four new cross-pass API tests join references to source nodes, checked
bindings and inherited inputs; distinguish name operands from data; cover
all five forwarded slots; preserve the complete source census; and pin
arithmetic operand denotations. They assert facts that the serialized
artifact does not yet expose, rather than duplicate source-output tests.

Seven independent mutations successfully compiled and failed exactly their
predicted assertions:

| Mutation | Observed failure |
|---|---|
| Omit ordinary references | Three reference API assertions |
| Use the private owner instead of inherited inputs | Inherited-reference assertion |
| Collapse all roles to value | Three reference API assertions |
| Number slots by raw argument position | Collection-ordinal assertion |
| Flatten qualified collection fragments | Complete source-census assertion |
| Remove scalar-literal protection | Arithmetic API assertion and `bindref.1/.2` in each mode |
| Remove nullary local qualification | Arithmetic API assertion and `bindref.3/.4` in each mode |

Every mutation is restored. The source, spec, ordinary compiler, runtime
archive and both lockfiles match the eight frozen positive identities.
An extracted test helper initially had the wrong borrowed-command slice
type; it was corrected before the final controls. That compilation error
is not counted as negative evidence.

Two final legal API fixtures also execute through the real native/C CLI
paths. Their exact stdout, status and empty compiler/runtime stderr match
the frozen-before results. Both Janet and emitted-C artifacts remain
byte-identical. An initial private C probe reused its source pathname as
the executable pathname; GCC refused it. Only the corrected `.bin`
executions contribute to preservation evidence.

## Gate and remaining work

The ordinary `NEW=8 FLIPS=0 RETIRED=0 TOTAL=13686 SKIPS=13` gate passes:
rows `7937430-7951115`, 6972 native and 6714 C checks, 13673 passing and
thirteen existing skips. The sweep took 369 seconds. All 13678 identities
from baseline rows `7923752-7937429` retain their statuses; exactly the
eight `bindref` mode identities are new, with no retirement or ghost.
The ordinary Rust runs pass 256/27/20 tests.

Small role-builder and test-helper extractions keep all 41 touched functions
within the unchanged live complexity rubric; no bypass is used.
Publication uses the ordinary format, strict Clippy-with-tests, totality,
complexity and push hooks. The inventory distinguishes retained references
and roles from still-missing exports and complete operation effects.

Evidence remains in the session's
`files/cpp-binding-reference-facts-20261201/`: frozen originals/positives,
the original-binary results, seven compiled controls, final fixture
preservation and exact gate comparison.

The [shared-facts owner](../tasks/ir-checked-source-facts.md) remains open
for actual occurrence types, mutability, private-entry initialization and
lifetimes, function/call-slot joins, result channels, provenance and the
driver package. JSON, the independent Rust consumer and generated-code
acceptance are not complete. Native main and the original experiment and
reference worktrees remain preserved; main adoption is still separate.
