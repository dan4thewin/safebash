# Retained checked binding properties

**2026-12-02.** Continuing DG's authorized current-main transpiler roadmap,
the AI retained const, scratch and contextual ERR facts on
`cpp-current-main-integration`, after `636c52cc`. This is an internal
shared-fact prerequisite, not a language change or public JSON delivery.

## Keep the existing checkers' answers

`BindingFacts` retains the const checker's canonical identities and complete
declaration-target `NodeSource`, the existing scratch construction record,
and an optional canonical ERR import set. Const checking still precedes
scratch checking, and diagnostics keep their existing ordering and locations.
Absent source IDs remain absent rather than being reconstructed.

The driver passes this result to lowering, which stores it in `SsaProgram`
and seeds the existing immutable-binding set from the retained const and
scratch identities. The redundant declaration scan is gone. Compiler-owned
argument-array immutability and the per-entry reassignment invariant remain
separate and unchanged.

ERR imports are retained at the existing late terminal-check phase, not
computed prematurely during semantic validation. The canonical producer still
includes main and EXIT accesses and transitive helper uses, including an
identity declared inside ERR but accessed elsewhere. ERR-only working state
remains writable. Terminal checking consumes this retained set; an actual
ERR handler with no import facts triggers a named invariant failure.
`None` and `Some(empty)` are deliberately different.

Constness, scratch construction and contextual readonly access are not one
enum: const and scratch may overlap, while an ERR import is not universally
immutable. Caller-owned collection slots retain their existing alias and
signature rules.

## Evidence at the shared boundary

Three tests in the existing binding invariant module join actual source
targets and canonical identities, distinguish same-spelled const and mutable
locals, preserve missing source IDs, and check const/scratch overlap.
Supplying deliberately contradictory const facts proves that lowering uses
the supplied answer rather than silently re-inferring it from the AST.

The ERR fixture has exactly four imports: `shared`, `ordinary`, `later` and
`departing`. The latter two are reached through a transitive main helper and
EXIT respectively; `work` remains ERR-only. Removing one supplied import
removes only its refusal, and supplying a genuinely empty set gives no
readonly errors. Missing facts instead panic with the expected message.

Five independent mutations compile and each fails exactly its intended API
test while the other sixteen binding tests pass:

| Mutation | Observed failure |
|---|---|
| Erase retained const declaration IDs | Source/identity/lowering test |
| Recompute consts from the AST during lowering | Supplied-fact authority test |
| Drop the retained scratch record | Source/identity/lowering test |
| Include every global as an ERR import | Contextual-import test |
| Default absent ERR facts to an empty set | Missing-import invariant test |

The first declaration-loss mutation attempted a nonexistent
`NodeSource::default` and did not compile. It was rejected as negative
evidence; the corrected mutation removes only IDs and reaches the assertion.
Every mutation is restored, and all positive source/compiler and protected
runtime/lock identities match after the ordinary gate.

The exact positive fixture exercises globals, same-spelled private locals,
const/scratch overlap, nested captures, argument and collection contexts,
EXIT and ERR. Its ordinary and `fail 0` forms execute before and after in
both native and C with identical expected stdout, status and empty stderr.
Both Janet artifacts and both emitted-C artifacts are byte-identical.
The readonly fixture receives exactly four SB5102 diagnostics in native,
C and IR modes, both normally and with `--no-taint`, before and after.

An initial positive fixture put a scalar argument after a collection
argument and was correctly refused with SB5066 by the frozen real compiler.
It was corrected before the accepted comparisons; the invalid source and
diagnostic are retained separately. The API helper is not the shipped CLI,
so its earlier acceptance is not evidence that the invalid source was legal.

## Acceptance and remaining work

The ordinary `NEW=0 FLIPS=0 RETIRED=0 TOTAL=13688 SKIPS=13` gate passes at
rows `7978490-7992177`: 6973 native and 6715 C identities, 13675 passing and
thirteen existing skips. Every baseline identity and status from
`7964802-7978489` is preserved, with no additions, retirements, ghosts or
plan mismatches. The sweep took 370 seconds; the complete command took
406.02 seconds. Rust tests pass 263/27/20. Formatting, strict Clippy with
tests, totality and the actual touched-function complexity rubric pass
without bypass.

The inventory's positive and omission controls pass, all 113 Rust symbol
citations resolve, and all 326 local documentation links exist. Its JSON
parser caught an invalid inline-array insertion during recording; the full
array was repaired before acceptance. No production source changed after
the accepted gate.

Evidence is in the session's `files/cpp-binding-mutability-20261202/`:
frozen sources/compiler, exact fixtures and real-CLI comparisons, five
compiled controls, rejected draft controls, positive identities and gate logs.

The [shared-facts owner](../tasks/ir-checked-source-facts.md) remains open
for public lifetime/initialization packaging, complete operation/operand
interpretations, function/call-slot joins, result channels, capture provenance
and one retained driver result. The artifact remains Janet schema 5;
canonical JSON, the independent Rust consumer and generated C++ acceptance
are still work under the same authorization. Native main and the original
experiment/reference checkouts remain separate.
