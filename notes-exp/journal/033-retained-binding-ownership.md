# Retaining ownership where lexical identities are created

**2026-12-01.** DG's accepted roadmap requires source identities and shared
checked facts, not an exporter that reconstructs meaning from compiler names.
After collection-signature retention in `ffc5a598`, the AI retained the
lexical resolver's ownership graph on `cpp-current-main-integration`.
No source admission or artifact schema changes here.

## Keep the reason for the name

Previously `bindings::resolve` retained generated-name-to-source-spelling
pairs, but discarded the structured ownership used to generate those names.
`SourceNames` now keeps binding records and a deterministic scope graph:
program globals, named functions, capture-shaped bodies, and temporary
attest predicates. Each qualified binding records its source spelling and
owner. Namespace generation reads that owner directly; it does not recover
ownership by splitting a generated string.

The AI chose this internal representation to keep the current resolver as
the authority. Existing namespace prefixes, collision avoidance, capture
numbering, and name restoration are preserved. Predicate binders retain
their enclosing namespace prefix but have distinct per-predicate owners.
Ordinary discard targets still receive a fresh qualified identity at every
binding site; the source spelling `_` is not itself a global binding record.

Structural loops/branches add no scope. Main, EXIT, and ERR retain shared
global identities, including names introduced only in a handler. Captures
inherit the actual enclosing environment, and their newly owned names
record the capture's parent rather than a guessed named-function prefix.
Scope IDs are local to this resolution, not persistent across source edits.

This is a retained resolver fact, not complete source correspondence.
Managed `args` and A-E still need explicit context/call links; the change
does not manufacture new argument collections for anonymous bodies.
Source nodes and target occurrences, scratch construction/mutability,
locations, operation roles, and the aggregate driver interface remain open.
The ownership graph is not yet serialized.

## Cross-pass proof

Two API tests use one real source fixture. The first relates actual bound
declaration names to both retained ownership and the real `CheckedTypes`
result: same-named string/int function locals, a colliding legal source name,
a loop binder owned by its function, and shared main/handler globals.
The second distinguishes sibling and nested captures, an EXIT capture,
two predicate scopes with a shared map key/value scope, and four distinct
scalar/array discard targets. Resolving the same parsed source twice yields
equal bound trees and ownership records.

The exact fixture also passes the frozen pre-change real CLI and the new
CLI in both native and C modes, with the expected stdout, status zero, and
no diagnostics. Its `--emit-ir` output is byte-identical. These are execution
and artifact preservation controls, not evidence that the old compiler
already retained the new metadata.

Three independently compiled mutations pin the metadata assertions:

| Mutation | New API failures |
|---|---|
| Record every qualified binding as global after generating its name | Both tests |
| Give each capture the program scope as its parent | Capture/predicate/discard test only |
| Attach predicate binders to their enclosing body instead of their predicate | Capture/predicate/discard test only |

Each fails an ownership assertion after parsing and type checking, rather
than failing to compile the test or refusing the fixture. The mutations
are restored; the source and ordinary compiler match the frozen positive.
No new source spec is warranted for internal field retention.

## Preservation and remaining work

The serialized ordinary gate passes with
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13678 SKIPS=13`: rows
`7896396-7910073`, 6968 native and 6710 C checks, 13665 passing and the same
13 skips. The sweep takes 372 seconds. Exact comparison with baseline rows
`7882718-7896395` finds zero changed statuses, additions, or missing IDs.
Compiler/converter/expand units are 247/27/20, and static accounting passes.
The runtime archive and both local lockfiles remain unchanged.

The inventory now distinguishes retained binding ownership from missing
node/call correspondence and serialization. Current artifacts remain Janet
schema 5. The [shared-facts owner](../tasks/ir-checked-source-facts.md), JSON
producer, independent Rust consumer, remaining runtime alignment, and actual
generated C++ acceptance stay open. Native main and the original experiment
checkout remain separate; this milestone does not authorize main adoption.
