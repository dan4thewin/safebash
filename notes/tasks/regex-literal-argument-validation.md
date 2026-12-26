title: Require explicit regex validation for literal function arguments
status: done
outcome: pushed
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
[regex owner](cpp-regex-target-alignment.md) adopts
the stricter rule on its syntax-deferred export route without making the
independent consumer reconstruct source proof analysis.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: the DD132 R3 refinement is accepted with "native
implementation pending (2026-12-04)" (DD132 ~129-137). `fn f { if [[ abc =~ $1
]] {echo match} }; f "^a"` is still accepted and prints match, though it must
be rejected; `f "["` gives SB5106 at the call site. Anchors: materialize_args
is at transform/functions.rs:32; element_certificate and array are in
regex_proof.rs. The filed kind was work.

## Resolution, journal 742

`retain_args` now records each synthetic array it builds for a command
operand's splat in `SsaProgram::retained_words`; `Checker::array` certifies
literal elements only for those. Argument arrays from every call route
(inlined, template, int-function and capture) no longer certify.

`regexproof.51` keeps its program and now expects SB5106. `regexproof.106`-`.108`
add both literal forms at each call, the local-check and print-only runtime
path, and capture and pipeline calls under `--no-taint`. Existing specs
already pinned explicit caller proof (`regexproof.25`, `.28`, `.32`), an
unvalidated caller value (`.20`), the retained default (`rglob.13`, `.14`) and
direct static syntax (`39.36`-`.41`, `rglob.9`, `.17`).

The original binary fails `.51`, `.106` and `.108` in both modes and passes
`.107`. Restoring the old condition failed exactly those three native checks;
dropping the retained-word record failed exactly `rglob.13` and `.14`.

The same condition had refused a retained default under
`--emit-ir --skip-regex-validation`: its literal certification was limited to
Plan 9 syntax, so `rglob _paths . @{_p:-'^a'}` raised SB5106 there while
native accepted it. DD104 rule 6 defers literal syntax to the consumer's
engine on that route, so this was a bug. A retained default is now a direct
pattern word on every route. `irregex.11` pins both a valid and a malformed
default (SB5023 on default export, deferred under skip) and a source array's
literal element (still SB5106 under skip). The pre-fix binary fails only
`irregex.11`, in both modes. Built from this tree, the C++ consumer refuses
the deferred malformed default and compiles the valid one.
