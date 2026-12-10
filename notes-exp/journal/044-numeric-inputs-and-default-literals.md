# Retain numeric inputs and honor checked default literals

**2026-12-02.** Continuing DG's authorized current-main transpiler roadmap,
the AI retained numeric-input interpretations at their existing checker
decisions. Real-CLI controls exposed two coupled default-literal defects;
both are repaired under the existing DD72 contract. This milestone follows
`48dbb1e7` on `cpp-current-main-integration`; native main is unchanged.

## Separate admission from word meaning

`CheckedTypes.integer_operands` records source-linked integer-sink and
slice-bound admissions: an actual parsed literal, an already typed value,
or the existing return-only legacy disposition. The last is deliberately
not called an integer type. Its separately settled removal remains with
the native return-operand owner.

The checker and retention share the integer-sink parser. Its existing
lexical rules are not DD72's arithmetic/default grammar: decimal sink
words can retain leading zeros and a leading plus, while independent
command-specific validation still applies.

`checked_defaults` retains the literal values already admitted by the
arithmetic and Int-word default passes, including their scoped collection
slot environments. `for_bindings` retains each source for statement's actual
binder type, not a new inference from its collection. New binders remain
String under the current implementation; pending DD134 typing is not
silently implemented here.

Body-produced maps clear and rebuild during type convergence. Default
passes keep their original diagnostic ordering through a shared output
carrier. Records use existing source IDs only; unidentified API-created
nodes remain unidentified.

A checked literal is not an unconditional conversion. In
`$(( (strlen ${empty:-0xff}) ))`, the default is admitted by the arithmetic
walker but the intrinsic consumes the String word `0xff`, whose length is
4. The retained fact must not authorize replacing it with `255`.

## Two existing DD72 defects

The default parser stripped the minus and parsed the positive magnitude
before negating it. That rejects `-9223372036854775808`: its positive
magnitude is not representable even though the signed literal is.
Decimal validation now checks the unsigned spelling but parses the complete
signed literal. Leading-zero, leading-plus and out-of-range refusals stay;
prefixed u64 bit-pattern and negation behavior is unchanged.

Int word defaults also retained their raw prefixed text after checking.
Native's decimal-only integer lowering panicked on `0b11`. C fell back to
runtime parsing: small prefixed defaults happened to work, but the checked
bit-pattern literal `0xffffffffffffffff` produced arithmetic overflow rather
than -1. Typed word construction now uses the same canonicalizer as the
arithmetic path, only for actual integer subjects. Scalar, cell and known
slot defaults share it. String defaults keep their literal bytes.

The fixes interact: an Int default used inside arithmetic can be
canonicalized at both boundaries. The valid decimal minimum produced by a
high-bit radix literal must survive the second pass.

## Evidence

Two assertions in the existing cross-pass test module join actual source
IDs, scalar word types, integer admissions, defaults and loop binders.
The known fixture supplies 15 integer-operand records, ten default records
and three loop binders, including forwarded slots, captures, handlers and a
forward-inferred global. The unconstrained fixture preserves unknown slots
and their legacy return admission.

Eight independent compiled metadata controls fail exactly the predicted
assertions:

| Mutation | Failed assertion |
|---|---|
| Omit integer operands | both |
| Call legacy dispositions typed integers | both |
| Omit checked default values | both |
| Impose integer defaults on unknown slots | unconstrained |
| Keep first-pass operand admissions | known |
| Call every loop binder Int | both |
| Fabricate missing source IDs | known |
| Omit known-slot word defaults | known |

Four dual-mode `mindef` specs cover the signed minimum in scalar/cell/slot
and String arithmetic contexts, one-below-minimum refusal, prefixed Int
defaults, high-bit values, retained nonzero subjects, and String/intrinsic
byte preservation. The frozen original fails exactly `.1`, `.2` and `.4`
in each mode; `.3` preserves refusal. The positive passes all 42 arithmetic
literal checks per mode.

Independent source controls isolate the repairs:

| Mutation | Failed specs, both modes |
|---|---|
| Parse decimal magnitude before applying its sign | `mindef.1`, `.2`, `.4` |
| Leave Int word defaults raw | `mindef.4` |
| Canonicalize String words too | `mindef.4` |

All eleven mutations are restored, and all eleven frozen positive source,
compiler, runtime and lock identities match afterward.

The exact known/unconstrained API fixtures also pass normal CLI validation
and native/C execution after repair. Before repair the known native fixture
panics; the other five executions, including a decimal-only preservation
variant, pass. All three Janet artifacts remain byte-identical.
Both preservation C artifacts remain identical too. Known C intentionally
changes at six Int word defaults: raw runtime conversions become canonical
integer values. Reverting only word canonicalization restores that entire
C artifact byte-for-byte, isolating the behavior repair from metadata.

Initial scalar/disposed-for and plus-prefixed `arg` fixtures were illegal
under existing source rules, not regressions. They were corrected before
accepting the real-CLI evidence. A test-only tuple alias and small label
helper extraction satisfy strict Clippy and the unchanged complexity rubric;
they select no language or architecture policy.

The serialized ordinary gate passes
`NEW=8 FLIPS=0 RETIRED=0 TOTAL=13722 SKIPS=13`, rows
`8047014-8060735`: 6990 native passes, 6719 C passes and the same 13 C skips.
The sweep takes 374 seconds; the complete command takes 396.36 seconds.
Rust unit counts are 271/27/20, including the renamed malformed-default
invariant. Independent comparison with rows `8033300-8047013` preserves
all 13714 previous identities/statuses and adds exactly the eight intended
mode IDs. Formatting, strict Clippy, totality and all 40 touched functions'
live complexity measurements pass without bypass.

Evidence is in the session's `files/cpp-numeric-input-facts-20261202/`:
immutable before/positive identities, fixtures/artifacts, archived xtraces,
independently compiled mutations and exact gate comparison.

## Still open

The [shared-facts owner](../tasks/ir-checked-source-facts.md) remains open
for complete arithmetic/operation interpretations, result channels and
consumption, capture transport/provenance, descriptors, validation/target
qualification and the aggregate driver package. The artifact is still
Janet schema 5. Runtime alignment, canonical JSON, the independent Rust
consumer and generated C++ acceptance remain active under DG's existing
authorization; this prerequisite is not their completion.
