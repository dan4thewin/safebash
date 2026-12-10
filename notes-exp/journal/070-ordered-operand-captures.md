title: Ordered operand captures
date: 2026-12-06

# Ordered operand captures

This increment follows `0379ae56` in DG's authorized
[current-main roadmap](../tasks/cpp-current-main-roadmap.md).
The AI removed the consumer's binding-RHS-only capture restriction. Existing
ordered evaluation, transport and publication machinery now serves captures
in otherwise-supported word positions. No runtime API, checked fact, JSON
schema or native implementation changes.

## One capture path, more positions

The deleted `admit_capture` guard required function, external, pipeline and
general captures to be a direct scalar declaration or unindexed assignment
RHS. That was a staging limit while transport/body support was being built,
not a new language rule. The previous kernel and buffer increments supplied
the required machinery.

Words evaluate left to right into owning temporaries. Earlier values survive
later capture effects, including arguments to named/external commands,
interpolation and collection elements. Captured keys/indexes evaluate once;
a cell write retains its key before evaluating the RHS. Lazy test/dispatch
alternatives run only when reached. No-op/discard still evaluates its words.
An outer condition, logical continuation or discard does not catch an
operand's failure.

Retained result facts still distinguish integer values from stdout. An integer
function can print as an ordinary effect while its capture consumes the
returned integer. Retained acquisitions select real memory or kernel
transport without another eligibility analysis. General bodies retain fresh
private entry, enclosing arguments/slots and separate loop/reader/return
contexts; generated children keep process-local effects.

Scalar and cell writes wait for complete RHS evaluation. Collection
replacement builds privately before publication. Completed global effects
survive failure; a partially evaluated receiving value does not replace old
state. Kernel outcome checking precedes captured-word publication even inside
an outer handled/discarded operation.

This applies DG's selected C++ ordering independently of the native
[word-order repair](../../notes/tasks/q-capture-hoisting-order.md).
`operand-order` asserts both actual native output and required C++ output;
it does not normalize them or claim common-contract agreement.

## Permanent evidence

Five source fixtures add eleven execution routes:

| Fixture | Claim |
|---|---|
| `operand-order` | Stable earlier values, ordered argument/word effects, discarded evaluation, integer result versus stdout, captured keys/indexes |
| `operand-lazy` | Skipped test-junction captures do not run; reached captures run once |
| `operand-kernel` | Pipeline/general/nested captures retain counted NUL data, newline treatment, explicit discard and ordinary taint admission |
| `operand-contexts` | Lexical arguments/slots, fresh repeated private locals, child effect isolation, explicit wait and capture stdin independent of an enclosing reader |
| `operand-publication` | Seven failing scalar/cell/array/condition/discard/logical/kernel routes preserve old receiving state and completed effects |

Publication routes require exact stdout and status 31 from ERR, with exactly
one LF-terminated diagnostic. Arithmetic failure leaves
`ERR:2:9:old:old:old`; body-command failure leaves
`ERR:1:9:old:old:old`; kernel outcome failure leaves
`ERR:7:0:old:old:old`. An arbitrary diagnostic or merely nonzero exit cannot
satisfy these assertions.

All five final fixtures are valid producer inputs and refused by the frozen
old consumer at the intended operand barrier. Their native runs satisfy
independent expectations, including the explicit ordering difference.
Four obsolete operand refusals are removed from the boundary harness.
The retained arithmetic-call-in-capture refusal now names its actual remaining
limit rather than the former operand guard.

Four independent mutations were compiled in isolated consumer copies:

| Mutation | Permanent assertion that fails |
|---|---|
| Reverse argument evaluation, preserve final argv order | `operand-order` exact stdout |
| Evaluate both test-junction sides eagerly | `operand-lazy` exact stdout |
| Skip kernel capture outcome checking | `operand-publication kernel`: status 0 instead of 31 |
| Clear a string target before evaluating its RHS | `operand-publication scalar`: ERR sees empty target instead of `old` |

The early-publication control's first private expected-output string had one
extra `old` field. Correcting that private oracle required no product or
permanent-harness change; its original output and failed private assertion
remain recorded. All four controls were rerun against the final portable
fixture/IR bytes. The already-built mutant consumers and patches were
hash-checked against their original records; emitted C++ was recompiled.

## Portable acceptance

The complete corpus is now **102 sources, 130 generated C++ executions and
129 native comparisons**, with **194 consumer boundary groups**, four
actual-helper I/O cases and the unchanged 98 runtime groups.

The original full GCC and Clang `slice-test` campaigns passed, including
consumer formatting/strict Clippy and ordinary runtime/hand-written controls.
The first Apple replay stopped at `operand-kernel`: `/usr/bin/cat` did not
exist, so upstream `printf` received SIGPIPE and the program exited 141.
`/usr/bin/test` was also absent. This was a fixture-path failure, not evidence
of a capture runtime defect.

After verifying both paths on both hosts, three new fixtures switched to
`/bin/cat` and `/bin/test`. Original source snapshots, Linux
results and the failed Apple cohort remain untouched. A distinct final
193-file source snapshot differs in exactly those three files. The affected
old-consumer refusals and native expectations were repeated on those bytes.

The complete final corpus passes GCC 9.4.0, Clang 20.1.2 and supported GNU
ASan. The sanitizer build uses `g++ -B/usr/bin` with
`-fsanitize=address -fno-omit-frame-pointer`, in its own runtime/build
directory; it replays the final GCC corpus. No special ASan environment
override was used.

A fresh Apple cohort at `rime:/private/tmp/sash-cpp-operands-VA1WQnqi`
passes runtime/hand-written controls, literal admission using its actual
target regex helper, all consumer boundaries and unchanged generated C++
execution. Measured target: macOS 26.5.2, build 25F84, Darwin arm64,
Apple Clang 21.0.0 (`clang-2100.0.123.102`). Provenance records all 193 source
files, 2,097 corpus files and 988 products; local and remote corpus bytes
agree. Replay of a Linux-admitted regex corpus is not substituted for this
target-specific generation.

## Native preservation and remaining scope

The serialized ordinary gate predicts and passes
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13782 SKIPS=22`:
rows **8,404,642-8,418,423**, 7,020 native and 6,762 C,
13,760 passing and the same 22 C skips. Units remain 295/27/20.
The sweep takes 387 seconds; the complete command takes 392.978 seconds.
No native source/spec addition or retirement belongs to this increment.
An independent comparison against rows 8,390,860-8,404,641 confirms all
13,782 ID/status pairs, including the 22 skip identities, are unchanged.

The [capability manifest](../../sash-cpp/transpiler/README.md), inventory and
owners now distinguish completed operand support from remaining general
capture conditions, anonymous status results and file slurps. Arbitrary
arithmetic calls, redirected direct integer values and other separately
unsupported forms are not legalized by removing the operand barrier.
The [process/reader owner](../tasks/cpp-process-reader-emission.md) stays open,
followed by its signal and whole-runtime/language dependents.

Evidence is retained in the session's
`files/cpp-operand-captures-after-0379ae56/`: frozen before/positive products
and source, final portable cohort, platform acceptance, independent controls,
native gate and publication/preservation records. This remains an isolated
integration-branch delivery, not adoption onto protected native main.
