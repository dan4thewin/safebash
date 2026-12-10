# Retained user-function call bindings

**2026-12-02.** Continuing DG's authorized current-main transpiler roadmap,
the AI retained actual call/collection facts on
`cpp-current-main-integration`, after `64e42ccd`. The same work repairs the
existing DD100 arithmetic-call slot-arity bug. No new language policy,
JSON schema or C++ consumer is introduced.

## Retain occurrences, not another inference

`CheckedTypes` now keeps the call records used by collection-signature
inference. Each user-function call links its actual source occurrence to
the definition statement. Collection actuals preserve canonical caller
identities, original argument positions and callee-slot order, including
concrete types, forwarded input slots and explicitly unknown bindings.
The existing signature lookup supplies forwarded types.

The named input owner is not necessarily the complete lexical owner:
a call inside an anonymous capture still forwards its enclosing named
function's A-E inputs. Its source ID joins the resolver's separate lexical
context graph. Missing IDs remain missing; neither a fabricated default
nor a source-span key can stand in for an occurrence identity.

The resolver's existing interpreted arithmetic walk now exposes source
nodes as well as names. Its older name-only APIs project that same walk.
This recognizes bare and explicit integer-function calls while pruning
intrinsic word operands and leaving grouped local reads alone. Every
occurrence survives, including two calls to one function in one expression.
A separate reporting flag preserves the old per-callee/per-statement
signature-diagnostic deduplication.

These are user-function call facts, not a complete builtin/external/intrinsic
operation model or result-consumption/capture-transport model.

## The coupled minimum-slot repair

[The existing native P1](../../notes/tasks/bug-sexpr-call-slot-arity-unchecked.md)
described arithmetic calls bypassing the minimum collection-argument check.
DD100 already requires every call to supply the slots its callee uses.
Arithmetic syntax cannot carry collection actuals and does not inherit the
enclosing function's slots.

Semantic validation now uses the same canonical call discovery and existing
slot-arity checker. Missing arithmetic actuals receive SB5066 with advice
to capture the call and its collection arguments first, then use the integer
in arithmetic. Ordinary command/capture advice and nonaliasing rules stay.
The old proposal to use a raw explicit-`FuncCall` census would miss bare calls
and misinterpret intrinsic operands; no private traversal was added.

Six new refusal cases cover explicit and bare calls, an array index,
an arithmetic condition, an enclosing slot-using function, and a call nested
inside another arithmetic call. Two controls preserve an intrinsic literal
that names a function and a legal collection capture followed by arithmetic.
The mixed command/arithmetic case now fails earlier with SB5066 rather than
the type checker's SB4030; `sx.38` is retired in favor of fresh `callslot.9`.
The nine new source identities are `callslot.1`-`.9`, each in both modes.

The final corrected sources fail against the frozen original compiler at
exactly `.1`-`.6` and `.9` per mode. All old assertions and both controls
pass. The positive files pass 186/186 collection-parameter checks and
484/484 arithmetic checks in each mode. These failed-before assertions are
not a fresh census of every old ICE or garbage-output mechanism.

The first enclosing-function fixture used retired colon-argument syntax and
was rejected before the intended guard. It was corrected to `_="$(len A)"`;
both before and positive runs were repeated. The invalid version contributes
no acceptance evidence.

## Cross-pass proof and independent controls

Two new API tests join eight distinct call occurrences to actual definitions,
binding references, lexical contexts and checked signatures. The fixture
covers all four collection types, reversed E-to-A forwarding after a scalar
argument, a nested capture and both handler roots. Four real `number` calls
remain distinct; a grouped local and `(strlen number)` are not calls.
The absent-ID variant keeps call counts/signatures without manufacturing IDs.
A third test retains three calls while pinning one signature disagreement.
The complete focused run passes 21 tests.

Five independent mutations compile and fail the predicted actual assertions:

| Mutation | Observed API failures |
|---|---|
| Arithmetic occurrence points to its statement | Source/owner/type join and repeated-occurrence test; 19 pass, 2 fail |
| Definition points to its body rather than its statement | Source/owner/type join; 20 pass, 1 fail |
| Original argument positions become zero | Source/owner/type join; 20 pass, 1 fail |
| Absent arithmetic source ID becomes a fabricated zero | Absent-ID test; 20 pass, 1 fail |
| Every repeated arithmetic call reports its own disagreement | Diagnostic-deduplication test; 20 pass, 1 fail |

An independent source-guard reversion compiles and fails exactly
`callslot.1`-`.6` in the 186-case file and `.9` in the 484-case file, in both
modes. Every mutation is restored; the seven changed source/spec files match
the frozen positive snapshot.

The exact API fixture also passes the real CLI before and after in native
and C: status zero, empty runtime stderr and these exact bytes:

```text
direct 1 1 1 1 2
nested 1 1 1 1 2 14 2 6
1
7
```

Janet schema-5 and emitted-C artifacts are byte-identical. This execution
exercises the normal EXIT path, not a separate `fail`/ERR invocation.
The first private C link omitted `-nostartfiles` and collided with `_start`;
using the actual spec harness recipe corrected the probe, not the compiler.
The rejected link diagnostic is preserved separately.

The touched API join and validator traversal initially exceeded the live
complexity rubric. Small assertion/statement-helper extractions preserve the
same checks and traversal, and the actual staged hook passes formatting,
strict Clippy with tests, totality and complexity without bypass.

## Acceptance boundary

The serialized ordinary gate passes its prediction:
`NEW=18 FLIPS=0 RETIRED=2 TOTAL=13704 SKIPS=13`. The accepted block is
`7992178-8005881`, against `7978490-7992177`: 6981 native passes and
6710 C passes plus the same 13 skips. The sweep takes 376 seconds; the full
build/unit/static/sweep command takes 412.19 seconds. There are no failures,
ghosts or plan mismatches. The comparison controls and 266/27/20 Rust
tests pass.

Exactly the two `sx.38` mode identities retire, and exactly `callslot.1`-`.9`
in both modes are new. All 13686 retained baseline statuses are unchanged.
The rebuilt compiler and all seven source/spec files match the positive
snapshot; the runtime archive and both local locks remain unchanged.
Inventory omission controls, 118 live Rust citations and 331 local document
links pass. Both original checkout heads/indexes/configurations, thirteen
protected original files, both reference heads and native spec-history
boundary `7814405` remain unchanged.

Evidence is in the session's `files/cpp-call-binding-facts-20261202/`:
frozen sources/compilers, final before/positive source results, the exact
real-CLI fixture and artifacts, six independent compiled controls, rejected
draft probes, and source/runtime/lock identities.

The [shared-facts owner](../tasks/ir-checked-source-facts.md) remains open
for complete operation/element/conversion interpretation, result channels,
capture provenance, source descriptors, validation/target qualification,
public lifetime packaging and one retained driver result. Canonical JSON,
the independent Rust consumer and generated C++ acceptance remain work under
the same authorization. Native main and the original experiment/reference
checkouts remain separate.
