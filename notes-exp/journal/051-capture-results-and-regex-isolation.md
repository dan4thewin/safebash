# Capture results and compiler regex isolation

**2026-12-02.** Continuing DG's authorized current-main transpiler roadmap
after `68d4a80a`, the AI retained actual capture-result selections. The
ordinary gate exposed a concurrent compiler regex failure; the same bounded
milestone repairs that blocker. Native main and the original experiment
checkout remain unchanged.

## Retain the selection, not another classifier

`SsaProgram.capture_results` retains `CaptureResult` records keyed by the
capture body's existing source identity. Each keeps the complete original
`NodeSource` and `CaptureResultKind`: direct `Value(Int)`, direct
`Value(String)`, or `Stdout`. Lowering carries the selection with the value,
or records it at the actual named, anonymous or external stdout producer.
The driver moves the collected records into its retained SSA.

Intrinsic types come from the existing exhaustive `ArithDenotation`, not a
second name catalogue. Stateful integer getters and integer functions keep
their direct integer. An integer function's ordinary stdout side effect is
not its captured value. Echo remains stdout even when the optimized path
produces a concatenation instead of allocating capture storage.

These are source-level result selections, not per-occurrence transport,
taint, verdict use or reachability. Repeated/template lowering may visit
the same source selection; the already-retained storage records still
distinguish their individual routes. Missing source identities do not gain
invented IDs. Structural `for ... $(keys map)` is collection iteration,
not a scalar capture.

This does not repair or endorse the separately owned
[redirected integer-capture defect](../../notes/tasks/bug-int-capture-redirect-switches-kind.md).
The redirected preservation fixture captures an external command's output.
Full result consumption, contextual output/reader witnesses and target
qualification remain with the shared-facts owner.

## Retention and preservation evidence

Two new preparation assertions join the readable/bound body identities to
the actual retained selections. Existing capture-path, intrinsic and
repeated-call fixtures cover ordinary, handled, discarded, nested,
redirected, kernel-backed and optimized routes. A separate position fixture
pins structural key iteration plus an optimized echo around `strlen`.

Five independently compiled metadata controls fail:

| Mutation | Failed preparation assertions |
|---|---|
| Drop the final driver handoff | both |
| Relabel an integer function result as stdout | channel separation |
| Relabel integer intrinsics as strings | both |
| Relabel optimized echo as a direct string | both |
| Omit the anonymous-body stdout record | channel separation |

The initial echo prediction named only the first assertion. Preserved
output showed the second fixture also takes that optimized route; the
evidence was corrected without rerunning the completed measurement. Every
mutation is restored.

The exact four API source fixtures also run through the real CLI with the
matching frozen-before/current compiler and explicit runtime selection.
Native and C independently assert expected stdout, zero exit and empty
stderr. All 24 C/Janet/manifest/embedded payloads are byte-identical.
Standalone and embedded source/IR/manifest agree. The final compiler after
the regex repair repeats this preservation check in a distinct evidence
directory, retaining the original measurements.

## The gate found a real C boundary race

Static accounting had passed separately. The first ordinary gate then
aborted during the parallel compiler unit phase:

```text
*** longjmp causes uninitialized stack frame ***: terminated
signal: 6, SIGABRT
```

No sweep rows were written; history stayed at `8143081`. This was not a
source-spec failure or a reason to run the unit harness serially.

The compiler links `sash-rt/csrc/regcomp.c` with its separate
`sash/csrc/regex_stubs.c`. The former owns process-global parser stacks,
input pointers and `regkaboom`; the latter owns the shared error flag and
message buffer. Both compiler call sites already converge on
`regex_validate::validate_regex`, but that complete C transaction had no
synchronization.

The narrow repair is one compiler-side Rust mutex covering error clearing,
`regcomp9`, error readback, successful-program freeing and final clearing.
The C-local jump stays inside its C frame; the Rust guard remains live across
the call. Poisoning fails loudly. Neither C engine, runtime behavior,
regex dialect nor normal test concurrency changes.

A direct API regression starts four threads together, each repeatedly
validating one valid pattern and two malformed patterns with distinct
expected errors. A compiled before run reports a spurious "expression too
complex", invalid-longjmp messages and SIGSEGV. Its first positive run
caught an incorrect expected diagnostic in the new test: a lone `(` reports
"missing operand for (", not "unmatched left paren". Correcting that
assertion required no product change.

The corrected test passes with the repair. Releasing the same mutex just
before entering C makes that exact test crash with SIGSEGV again. The
guard is restored byte-for-byte, and both regex API tests pass. This is
cross-thread isolation evidence that a one-process CLI spec cannot supply,
not a rival regex-language suite.

## Gate and remaining work

The retry passes `NEW=0 FLIPS=0 RETIRED=0 TOTAL=13736 SKIPS=13`: rows
`8143082-8156817`, with 6997 native and 6739 C checks, 13723 passing and
thirteen existing C skips. The sweep takes 374 seconds; the complete
command takes 380.19 seconds. Compiler/companion units pass 290/27/20.
Independent row-block comparison preserves every identity and status from
`8129346-8143081`, with no additions, retirements or flips. All thirteen
final-positive source/product identities still match after the gate.
Formatting, strict Clippy and the inventory's positive/omission controls
also pass.

Session evidence is in `files/cpp-capture-result-kinds-20261202/`. The
original metadata-only positive/restoration manifests and failed gate log
are retained separately from the repaired thirteen-path final-positive
cohort. Runtime and local lockfiles are unchanged.

The [shared-facts owner](../tasks/ir-checked-source-facts.md) remains open.
The artifact is still Janet schema 5; canonical JSON, the independent Rust
consumer and generated C++ acceptance are not delivered by this milestone.
No fresh coverage, ARM/QEMU campaign or main adoption was performed.
