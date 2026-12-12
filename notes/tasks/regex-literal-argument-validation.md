title: Require explicit regex validation for literal function arguments
status: open
priority: P2
kind: compiler
component: [sash]
depends: []
gates:
  - "literal arguments do not implicitly certify runtime regex parameters"
  - "local r? and unchanged explicitly validated caller values remain supported"
  - "direct literal patterns retain static validation; r? candidates remain data"
  - "real CLI native/C regressions distinguish proof admission from syntax validation"

## Selected contract

DG directed this change to the native backlog on 2026-12-04 and directed
the C++ transpiler to proceed as though it were implemented.
[DD132](../decisions/DD132-validated-regex-immutable-scratch.md) requires
an actual successful `r?` for a runtime pattern, even when a caller supplies
a literal. Literal contents alone must not establish a parameter's proof.

This function must reject for missing proof with either argument:

```sash
fn f {
    if [[ abc =~ $1 ]] { echo match } else { echo miss }
}
f '^a'
```

Changing the call to `f '['` must not turn this into a different admission
rule. An ordinary parameter remains a runtime pattern in either case.
The local-check form admits both arguments:

```sash
fn f {
    if [[ r? $1 ]] {
        if [[ abc =~ $1 ]] { echo match } else { echo miss }
    } else {
        echo invalid
    }
}
f '['
```

The invalid candidate follows the authored false branch. A literal passed
to a function that only prints it is ordinary data, not a syntax error.
Direct literal pattern operands still receive static regex validation.

Preserve the independent facility for forwarding an unchanged immutable
value whose caller has explicitly established `r?` on every reaching path.
This is not a requirement to repeat an existing valid check in every callee.
Taint, immutability, fresh-instance and caught-scratch permissions remain
independent; neither `:!` nor disabled taint checking establishes validity.

## Existing implementation and evidence

At integration commit `4345354c`, real `sash --emit-ir` invocations accepted
the unguarded `f '^a'`, rejected `f '['` with SB5106 at the call site,
accepted the locally guarded `f '['`, and accepted a print-only `f '['`.
These were admission probes, not runtime executions.

`transform::functions::materialize_args` constructs synthetic immutable
argument arrays. `regex_proof::Checker::array` allows literal certification
for immutable arrays absent from `source_bindings`; `element_certificate`
then validates their literal bytes with the native engine. The helper also
materializes retained splats: enumerate those uses rather than assuming
every synthetic array is a source function call.

Remove this implicit certification without losing explicit proof transfer,
defaults, forwarding or fresh-instance checks. Add focused source specs for
valid and malformed literal arguments, local validation, explicit caller
proof, forwarding, ordinary literal data and direct static pattern syntax.
Use original-binary/reversion controls and the predicted native/C gate.

Ordinary native enforcement is deferred. The experiment's
[regex owner](../../notes-exp/tasks/cpp-regex-target-alignment.md) adopts
the stricter rule on its syntax-deferred export route without making the
independent consumer reconstruct source proof analysis.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: the DD132 R3 refinement is accepted with "native
implementation pending (2026-12-04)" (DD132 ~129-137). `fn f { if [[ abc =~ $1
]] {echo match} }; f "^a"` is still accepted and prints match, though it must
be rejected; `f "["` gives SB5106 at the call site. Anchors: materialize_args
is at transform/functions.rs:32; element_certificate and array are in
regex_proof.rs. The filed kind was work.
