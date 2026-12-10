---
title: "DD#2 - Single-threaded fork/exec and foreground outcomes"
status: accepted
---

DG selected single-threaded fork/exec for the next runtime milestone,
after comparing it with a hybrid using posix_spawn for externals and fork
for C++ stages.

One launch model suits the planned external, builtin, and C++ function
stages. It requires our own child-setup/error-channel code; the hybrid
would reduce external child setup but introduce a second path and would
not remove the threading constraints on C++ stages.

## Current fatal-fork contract

[DD#16](DD16-current-main-and-structured-json-ir.md) adopts native DD130:
a failed fork is fatal, not an inspectable setup result. It bypasses
ordinary handling and discard, unwinds owned resources, and enters ERR
once with status 1 from main or EXIT. A fork fault in ERR reports and
terminates directly. Other setup failures retain their existing classification.
[Journal 028](../journal/028-fatal-fork-propagation.md) records the implementation
and injected before/reversion controls. The historical initial interface
below now excludes fork failure from its returned `SetupError` alternative.

## Initial implementation

The next pair is a job report with ordinary functions, sparse records,
for/while loops, an ECMAScript filter, external stdout capture, conditional
command handling, and explicit result discard. It does not add pipelines
or whole-function suppression.

The AI's interface implementation keeps normal exit, signal termination,
and setup failure as distinct alternatives in an inspectable result.
Checked calls turn failure into the corresponding exception. Normal
exit codes are preserved; signal-to-128-plus-number conversion happens
when the outcome is checked for propagation. The raw result keeps the
signal number. An exec error is not an ordinary exit 127.
DD#3's later stage-handling alignment gives that typed exec error a numeric
projection of 127 without erasing its errno or changing unrelated setup-error
projections.

For this prepared-external API, all strings and argument pointers are
prepared before fork. Executables are explicit paths: no PATH search,
shell quoting, command-string
interpreter, or ENOEXEC shell fallback. The environment and non-private
descriptors are inherited. Until the signal lifecycle is implemented,
signal disposition and mask inheritance follow fork/exec itself.

The AI used a close-on-exec pipe for completion notification and a
preallocated anonymous shared cell for the setup errno. A lock-free store
publishes failure without a child write: an ordinary error-payload pipe
can otherwise turn a failed reporting write into apparent exit 127.
EOF marks exec or child exit; the parent inspects the cell before accepting
setup, and the child owner reaps before returning its final outcome.
The extra mapping is private implementation machinery, not a generated
program value or a new source-language rule.

The child uses the prebuilt arguments, then execve or _exit. It does not
unwind inherited parent objects.
Private descriptors avoid 0, 1, and 2 even when those slots start closed.
The foreground caller owns its child and reaps it on success or setup
failure; cleanup does not force-kill or impose a runtime timeout.

Background handles, public wait, replacing exec, forked C++ stages,
script-fd reservation, signal policy, and the historical END surface were
outside this initial milestone. Later delivery does not weaken the
prepared-external API's minimal-child constraint.

## Streaming-reader extension

The third pair reuses this launch path for one external producer, connecting
only the child's stdout to a close-on-exec data pipe. Shared setup status
is checked after completion EOF, without waiting for producer exit first.
The consumer runs in the parent with an explicit reader; its pipe closes
before the child owner waits, including during partial setup and unwinding.
This applies DD#122's reference ownership rule and introduces no pipeline
aggregation or whole-function suppression choice.

## Multiple-external-stage extension

The fourth pair uses the same launch path for several external stages,
adding child stdin wiring while keeping the terminal reader in the parent.
Known pre-exec failure is returned separately inside the launcher so a
pipeline can retain it as a stage outcome without mistaking a parent's
setup/close failure for that child's exit or signal.
All remaining parent endpoints close before any completion wait.
[DD#3](DD03-external-pipeline-outcomes.md) records the independently
selected aggregation policy; signal inheritance and no-force-kill remain
unchanged.

## Raw external-capture extension

The fifth pair uses the same external-pipeline consumer path to accumulate
counted bytes rather than line records. The AI's implementation drains the
terminal pipe in the parent, then uses the existing completion policy and
child owners. Parent stdio is not rebound and no memfd is needed; general
in-process capture still uses memfd on Linux. The subsequent
[macOS adapter](DD04-macos-posix-adapter.md) uses an immediately unlinked
regular file behind the same capture contract.

`PipelineCapture` retains bytes separately from `PipelineResult`, including
failed producer output and bytes preceding a completion error. Consumer
read/allocation errors propagate instead of becoming stage outcomes.
The low-level collector preserves NUL and final newlines. Source-level
newline treatment, background writers, and call-context suppression remain
separate choices, not decisions made by this implementation extension.

## Concurrent generated-stage extension

Generated stages must evaluate source arguments and bodies inside their own
process, after pipeline plumbing. Unlike the prepared-external API, this
route intentionally executes C++ and may allocate after fork. It must not
wait for exec confirmation before launching a later stage or starting the
parent reader: the generated computation may depend on either.

`Stage` callbacks and `StageContext::exec` share the existing child owners,
typed setup-error publication and pipeline completion machinery. A stage's
external operation calls `execve` directly, retaining the stage PID rather
than introducing a wrapper child. The parent inspects the shared setup
cell after completion, preserving setup failures separately from ordinary
exit/signal outcomes.

Before entering a callback, the child closes inherited private descriptors
and invalidates their copied owners, preserving the invoker diagnostic
channel. Both actions matter when nested operations reuse descriptor
numbers. Inherited parent readers cannot be used from the child. Callback
return, exit, fail and exceptions end at a child-only boundary using `_exit`;
they never dispatch inherited handlers or unwind parent ownership.

Parent endpoints still close before waiting, including exception unwinding.
Detected parent setup failure skips pending actions only as an optimization,
not a preflight guarantee; completed effects remain. No automatic child
killing or runtime timeout is introduced. [DD#3](DD03-external-pipeline-outcomes.md)
gives parent setup/cleanup failures precedence, while recoverable child
failures participate in first-effective-stage aggregation and source marks.
[Journal 060](../journal/060-concurrent-generated-stages.md) records the
bounded runtime and generated-code delivery; remaining source process
forms stay with the [process owner](../tasks/cpp-process-reader-emission.md).
