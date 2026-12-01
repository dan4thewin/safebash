# Retaining checked collection signatures

**2026-12-01.** DG's accepted roadmap requires the producer to retain the
native compiler's actual checked facts, not infer an export-shaped substitute.
After the shared function analyses in `19d50c43`, the AI retained the type
checker's existing collection signatures on `cpp-current-main-integration`.
No source admission, signature inference, or artifact schema changes here.

## Keep the result the checker actually used

The checker already infers one collection count and full array/map,
string/int element signature per called function. It propagates forwarded
slots to a fixpoint and uses that table when entering each function body.
Previously its successful return discarded the table, returning only the
binding-type and collection-kind maps.

`TypeEnv` now owns a `CheckedTypes` payload throughout checking. The existing
variable-type accesses and function-slot entry use that payload directly.
On success the checker completes its collection-kind map and returns the
payload itself, with the original inferred signature table intact. This is
a storage/handoff refactor, not a new inference layer or a second table kept
in sync. The AI chose this arrangement so ordinary checking and retained
consumption have one owner.

Lowering now borrows `CheckedTypes`, copying the two binding maps into its
existing working state. The driver keeps the immutable original for the
future aggregate. The native inliner's caller-identity rebinding is unchanged;
templates still have no actual call-site collection bindings. No new template
refusal or guess at an unconstrained type was introduced.

Three states remain distinct:

- No signature entry: the function has no call site from which to infer one.
- An entry with zero arity: a call supplies no collection arguments.
- Known arity with unknown slot types: forwarding can establish the count
  without any concrete caller supplying types.

In particular, an uncalled function is not silently assigned zero arity,
and an unknown slot is not silently assigned a string-array type.

## Cross-pass proof

Two focused API tests exercise information source programs cannot directly
observe. The first runs the real checker on four collection kinds in five
distinct private bindings, forwards them through A-E, lowers the program,
then reads the retained counts and slot types. The second distinguishes an
uncalled forwarding function, its callee's unknown slot, and a genuinely
zero-collection call. The existing scalar/result handoff tests remain.

Both final source fixtures pass the frozen pre-change compiler's normal
`--emit-ir` path, and the final compiler emits byte-identical artifacts.
These are artifact-path checks, not separate native/C executions of those
private fixtures. An initial draft tried to pass the compiler-managed `args`
collection; that existing path rejects it with SB5066. The rejected source
and diagnostic are retained separately, and the final fixture uses a fifth
ordinary private array. This unit makes no `=args` support claim.

Three independent producer mutations demonstrate the new assertions:

| Mutation after checking | Failing API tests | Preserved API tests |
|---|---:|---:|
| Discard the signature table | Both new tests | Both scalar/result tests |
| Invent string-array types for unknown active slots | Unknown-facts test | Other three |
| Invent zero-arity entries for uncalled functions | Unknown-facts test | Other three |

Each mutation compiles and fails at the intended retained-fact assertion,
not at an unrelated compiler refusal. All mutations are restored, and the
three source identities and ordinary compiler match the frozen positive.
No new source spec is warranted for a field-retention contract; the native/C
suite remains the source-behavior preservation gate.

## Preservation and remaining work

The full serialized preservation gate passes with
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13678 SKIPS=13`: rows
`7882718-7896395`, 6968 native and 6710 C checks, 13665 passing and the same
13 skips. The sweep takes 369 seconds. An exact comparison with baseline
rows `7869040-7882717` finds no changed statuses, additions, or missing IDs.
Compiler/converter/expand units are 245/27/20, and static accounting passes.
The restored source/compiler identities match the frozen positive; the
runtime archive and both local lockfiles remain unchanged.

The inventory's positive and three omission controls pass, retaining 57
operation families, 192 source tokens, 14 fact categories and 12 positions.

The operation/fact/owner inventory now names retained collection signatures
and leaves source identity/export and call-slot mappings explicitly open.
The payload is not yet a complete exportable semantic model. Occurrence
types, deterministic identities, honest locations, operand roles, result
channels and validation/target provenance remain with the
[shared-facts owner](../tasks/ir-checked-source-facts.md).

The current artifact remains Janet schema 5. JSON, the independent Rust
consumer, remaining runtime alignment and actual generated C++ acceptance
are still open. Native main and the original experiment checkout remain
separate; this milestone does not authorize adoption onto main.
