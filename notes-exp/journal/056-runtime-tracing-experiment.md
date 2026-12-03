title: Runtime-backed source tracing experiment
date: 2026-12-03

# Runtime-backed source tracing experiment

DG asked to capture the tracing discussion as an experimental backlog task.
The [new owner](../tasks/ir-driven-runtime-tracing.md) records an external
checked-IR-to-sash rewriter plus a new observation builtin backed by a debug
runtime function. This is recording only: no builtin, source printer, runtime
variant or replacement of `--trace` has been implemented or authorized.

DG's proposed split is source-level global-store/structural events and
runtime observation of actual external argv and outcomes. His final
refinement moves queue/sink/flush details behind the builtin, removing
ordinary source log arrays entirely. Globals are observed after legal
attestation where required; local/scratch bookkeeping is not the target.
Successful process replacement has no invented returning status.

The AI recommends resultless out-of-band observation, normal checked operand
reads and generated operands limited to literals/already-computed bindings.
Logging itself must preserve status/latch permissions, attest adjacency,
capture transport and signal protection; this is not blanket transparency
for side effects in arbitrary operands. Runtime-owned storage avoids
weakening DD135's readonly application globals in ERR.

Direct emission is an AI recommendation, not DG's buffering decision:
private output removes the original need to accumulate source-array records
merely to avoid capture interference. A shared-runtime debug variant,
allocation-free emergency records and non-recursive trace-failure handling
are also recommendations to evaluate. The task leaves the builtin/interface,
ordinary-build behavior, sink/failure/resource policy and initial coverage
explicitly open.

## Evidence behind the refinement

The earlier discussion inspected integration `13fc873c` and used the real
CLI's `--emit-ir` path without taint bypass. These were compiler-admission
controls, not execution of instrumented programs:

| Ordinary source-array case | Observation |
|---|---|
| Append in a captured function | Accepted; output classification retained `buffer_eligible: true` |
| Append between acquisition and attest | SB5088 |
| Append between spawn/wait and its immediate getter | SB5094 for `$!`/`$(waitstatus)` |
| Main-owned array appended from ERR, directly or through a shared helper | SB5102 |
| ERR-owned array appended before reading entry `$?` | Accepted |
| Literal append in a failed-attest branch before a direct clean replacement | Accepted |

These explain why ordinary appends are not a transparent logging primitive.
They do not prove that the proposed builtin already has the desired
semantics. In particular, failed-branch replacement and acquisition/attest
adjacency are different constraints.

Source inspection also distinguished foreground `sash_run` from pipeline
fork/exec/wait paths, and conditional native signal checkpoints from a
general-purpose flushing mechanism. The runtime can observe evaluated
arguments; source rewriting must not reevaluate them to obtain a log.

## Retained boundaries

The [JSON reference](../../docs/IR.md) describes source-shaped structure and
retained checked facts, not original source text. Normalized source printing
and its round-trip guarantee remain unimplemented. Portable signal planning
is explicitly unavailable in JSON 6, not a usable empty plan.

[DD32](../../notes/decisions/DD32-honest-trace.md) still owns existing native
branch/loop tracing and its unbuilt evaluated-value half. No accepted DD,
native task disposition, source/IR embedding or extraction was changed.
The experiment is not a new prerequisite or automatic next step for the
remaining C++ roadmap, and main adoption remains separate.

This recording adds the experimental task and journal and links them from
experiment status on `cpp-current-main-integration`. No source, tests, build
rules, package dependencies or spec history were changed, and no new behavior probe,
spec sweep, coverage run or ARM/QEMU work was requested.
