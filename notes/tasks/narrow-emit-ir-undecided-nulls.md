title: "Narrow the IR's undecided-type nulls once no accepted program can produce one"
status: open
priority: P4
kind: cleanup
component: [sash, sash-trace, sash-cpp]
rc: post
depends: []
gates:
  - "every producer of an unknown parameter, slot or word type is enumerated, and each is shown unreachable from a program the CLI accepts"
  - "the emitter, docs/IR.md and the unit tests that pin unknown types agree on the narrowed schema, and the transpiler track is told"

# Unknown types without a carrier

Since journal 730, SB5116 refuses every uncalled function (DD#86). Every call
supplies each named parameter (DD#141 rule 3) and the function's whole slot
signature (DD#100). As the AI reads those rules, no accepted program has an
undecided parameter or slot type, and journal 730's scans of the spec corpus
found none. One carrier remained: the note-free preparation behind a
`--trace` binary's embedded IR, for a function that only a note calls. It
left with the embedded IR on 2026-12-23
([DD#109](../decisions/DD109-artifacts-on-every-compile.md),
[journal 731](../journal/731-the-ir-leaves-the-binary.md)), so the AI knows
of no remaining carrier.

The wire still allows these nulls (docs/IR.md, *Names, contexts and types*
and *Functions, calls and results*):

- `functions[].collections`: "Null, or `{arity, slots: [five nullable
  collection types]}`" (`sash/src/emit_ir/facts.rs`, `functions`). The
  reference already says exported IR has neither form of unknown.
- `types.scalar_words` and `types.arithmetic_inputs`: rows of a type "or
  null" (`facts.rs`, `checked_types`).
- An assignment interpretation's `target`: "Unknown target types stay null"
  (`facts.rs`, `assignment_value`).

The unit tests that pin these unknowns build them from a function only an
uncalled `dormant` function calls: `bindings.rs`'s
`retained_arithmetic_inputs_preserve_unconstrained_slots` and
`retained_scalar_types_do_not_constrain_unknown_slots`, among others. They
call the checker directly, so they reach programs the CLI refuses with
SB5116.

Narrowing makes each field non-null, documents that, and turns the checker's
unknowns into ICEs at the emitter or removes them at the source. The tests
above then become ICE tests or are deleted. Not every null may be an
undecided type, though: a null with another meaning stays, and the first gate
is what separates them.

The narrowing is compatible for readers: a consumer that accepts null also
accepts the narrower form. Whether it still warrants an IR version bump is
for the transpiler track to say; the AI expects not.

The C++ consumer refuses a null `collections` with `unsupported: unknown
collection signature`. Its consumer-boundary case `unknown-signature` used
to build that null from an uncalled function, a source SB5116 now refuses.
No journal records a `slice-test` run between journals 729 and 734, so the
case stayed red unnoticed. [Journal 734](../journal/734-the-note-survives.md)
rebuilt it as a mutation of a valid document. Narrowing makes that null
invalid IR, so the case's expected refusal changes with it.
