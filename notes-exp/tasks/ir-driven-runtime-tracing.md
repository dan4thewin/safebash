title: "Experiment: IR-driven source tracing with a debug-runtime builtin"
status: open
kind: feature
depends:
  - emit-ir-json-for-c-transpiler
gates:
  - "a declared source slice round-trips through JSON and normalized sash before instrumentation"
  - "source events and runtime execution records share an out-of-band sink without entering captures"
  - "instrumentation preserves evaluation, result handling, taint, adjacency, latches, handlers and signal protection"
  - "runtime records distinguish execution outcomes from setup failures and process replacement"
  - "resource costs, logging failures, unsupported forms and observation limits are explicit"
  - "actual CLI execution and independent negative controls support any replacement claim"

# Experimental source/runtime tracing

DG requested this backlog experiment on 2026-12-03 after proposing an external
IR-driven source rewriter paired with a debug runtime. His final refinement
places source logging behind a new builtin backed by a debug-runtime function,
rather than generated source arrays and explicit append/flush operations.

This records a direction to investigate, not an accepted language extension
or implementation authorization. Replacing `--trace` is the potential outcome,
not work to perform now. Keep [DD32](../../notes/decisions/DD32-honest-trace.md),
its existing implementation and source/IR embedding and extraction unchanged
until a separate adoption decision. This is not a prerequisite for the
remaining C++ language roadmap.

## Division of responsibility

- The external tool consumes the [checked JSON IR](../../docs/IR.md), prints
  normalized sash and inserts meaningful source events: function entry,
  selected branches/loops, handler entry and stores to logical globals.
  Do not trace every local/scratch manipulation or expose backend block labels
  as though they were source constructs.
- Global-store selection uses checked binding identities, including writes
  through collection slots/helpers, not merely textual top-level assignments.
  Observe the actual stored value without reevaluating its RHS or index.
  Input-derived values are logged after legal attestation; do not add `:!`
  or a taint bypass to make instrumentation compile. Define honest withheld
  or absent-value records for paths that never reach successful attestation.
- The compiler recognizes, checks and lowers the observation builtin. It
  does not choose all trace sites or implement the external source rewriter.
- The debug runtime observes actual external argv, launch and reaped outcomes,
  including pipeline stages. Source events and these execution hooks share
  one recorder. Queues, descriptors, formatting and flushing are runtime-owned,
  not application globals, including when called from ERR or shared helpers.

The existing native `sash_run` boundary covers foreground execution, not
every pipeline path; account for the separate fork/exec/wait paths too.
Keep stage outcomes, aggregate verdicts, setup errors and signal deaths
distinguishable. A successful source `exec` has no returning completion
record. A normally launched child can exec and still have its later outcome
reported by its surviving parent. Do not invent a status for an unstarted
stage, introduce wrapper processes, or add waits just to complete a log.
Unreaped background outcomes can remain unknown.

## Compiler contract to evaluate

The builtin is an out-of-band, resultless observation, not ordinary echo
with a different redirection:

- It contributes no application stdout, satisfies no stdout-writer
  requirement and does not by itself disqualify buffered capture.
- Logging itself neither produces nor consumes an application result,
  changes status/latches, nor advances attest-adjacency or immediate
  spawn/wait-result permissions. Preserve the shared signal planner's
  protected acquisition/resolution windows as well.
- Payload operands remain ordinary checked reads. Resultlessness is not
  a taint exemption or a reason to optimize an observation away.
- Transparency does not cover arbitrary effects while evaluating operands.
  The AI recommendation is generated calls containing literal text and reads
  of already-computed bindings, not captures, mutations, repeated RHS/index
  evaluation or status getters. Decide the public operand contract before
  granting any statement-level exemption.

This removes the source-array conflict with
[DD135's readonly ERR imports](../../notes/decisions/DD135-err-readonly-inputs-nul-and-mkdtemp.md);
it must not weaken that restriction for application globals.

## Runtime experiment

Use a private sink outside ordinary sash capture/redirection routing, not
current fd 2. Respect source-FD reservations and descriptor ownership;
external execs should not accidentally retain the trace descriptor.
This isolates the program's own plumbing, not an outer caller deliberately
collecting the configured trace output.

Treat strings as counted bytes, escaping NUL, newlines and other record
delimiters rather than passing values through C-string argv. Attribute
records to processes and honest source nodes/origins. Preserve per-process
event order without claiming a total execution order across concurrent
processes or allowing interleaved writes to fabricate records.

The AI recommendation is a debug variant of the shared runtime, not a second
execution implementation, and direct emission first. Once output is genuinely
out-of-band, buffering is optional rather than required for capture isolation.
Direct emission avoids inherited queues and delayed source/runtime ordering.
If buffering proves worthwhile, own snapshots at record time, drain in order
around runtime events, prevent replay across fork, and cover exec, shutdown
and long command-free loops. Existing signal checkpoints are not a universal
flush facility: native emission is conditional on relevant exiting signals.

Keep emergency/fatal-entry recording allocation-free, including ERR reached
after OOM. Ordinary payload construction may still allocate; measure and
disclose timing/memory perturbation rather than promising resource equivalence.
The AI recommendation is that trace-output failures not recursively invoke
application ERR, with explicit loss/truncation reporting where possible.

## Decisions before implementation

- Builtin spelling, operands, formatting and placement; treatment of general
  operand effects and otherwise meaningless condition/discard uses.
- Tool location/interface, debug-runtime selection, and what an ordinary build
  does with the builtin: explicit refusal or a defined disabled implementation.
  Preserve deliberate opt-in; do not silently enable data logging.
- Sink selection and closed/unavailable-sink behavior; direct versus buffered
  delivery, resource bounds, long-record framing and logging-failure policy.
- Initial supported source/backend/platform slice and source-location mapping.
  The native runtime and separate C++ runtime are not interchangeable, and
  The IR's unavailable portable signal plan is not an empty safe plan.
- The exact observation contract for failed attestation, pending stores,
  early termination and incomplete background execution.

These are experiment choices, not newly ratified DD rules. Direct emission,
restricted generated operands and best-effort failure handling remain AI
recommendations for evaluation.

## Acceptance work

- [ ] Establish an uninstrumented IR-to-sash round trip for an explicit slice.
  Exact comments, layout and original escape spellings are not recoverable;
  normalized behavioral equivalence is the goal and remains unproved.
  Preserve resolved commands, binding/type facts and execution boundaries;
  refuse unsupported forms rather than dropping or approximating them.
- [ ] Exercise the rewritten source through the real compiler CLI, with
  independent expected application output/status/state and separate trace
  assertions. Compare unrewritten, normalized and instrumented programs.
- [ ] Cover buffered/kernel captures, nested captures, redirects, global
  scalar/cell/slot writes, once-only operand evaluation, attest success/failure,
  `$?`, `$!`, waitstatus, shared main/ERR helpers and protected signal windows.
- [ ] Cover foreground/pipeline/background execution, fork/setup failure,
  signal death, successful/failed exec, handler entry and fatal allocation.
  Distinguish an observed completion from absence of observation.
- [ ] Exercise counted/long records, concurrent writers, closed/failing sinks,
  descriptor collisions and any bounded-buffer loss. Prove capture isolation
  and that trace machinery neither replays parent records nor changes checking.
- [ ] Use independent negative/reversion controls for the claimed mechanisms,
  run the ordinary gates for every backend actually changed, and report
  remaining unsupported forms, overhead and failure limitations.
- [ ] Present the experiment's utility and costs to DG. Adoption, a new DD,
  retirement of `--trace`, and expansion to other runtimes remain separate.

The discussion's bounded observations and superseded source-array approach
are recorded in [journal 056](../journal/056-runtime-tracing-experiment.md).

## Independent investigation, 2026-12-07

The trace worktree's [initial investigation](../journal/trace-20261207-initial-investigation.md)
records inspected JSON9/runtime boundaries, three hand-reconstructed
real-CLI syntax probes and one batched proposal awaiting DG's decisions.
Those probes are not an implemented source printer or general round-trip
acceptance. No builtin, recorder, backend scope or failure policy is adopted;
the first milestone remains uninstrumented JSON9 to normalized sash.
The transpiler track and combined status files remain parent-owned.
