title: Generated jobs, wait latches, and ordinary redirect status
date: 2026-12-05

# Generated jobs, wait latches, and ordinary redirect status

This increment follows the parent-reader delivery at `c0fa83d9` in DG's
authorized [current-main roadmap](../tasks/cpp-current-main-roadmap.md).
The AI implemented background jobs, source waits/latches and a coupled
ordinary-redirect error projection repair. Existing JSON8 facts suffice;
no producer/schema change or new language policy is introduced.
The [process owner](../tasks/cpp-process-reader-emission.md) remains open
for persistent descriptors, general replacing exec and general/buffer captures.

## A job owns execution, not implicit completion

The public `spawn(Stage)` accepts an unmarked callback and returns its PID
without constructing a completion-owning `Child`. Such an owner would wait
in its destructor, contradicting jobs that may outlive main. Fork failure
uses the existing fatal lifecycle path.

The child closes inherited private descriptors and invalidates their copied
owners before generated evaluation, retaining the invoker diagnostic channel.
Copied readers cannot be adopted. The existing child-only lifecycle boundary
handles return/exit/fail and exceptions with `_exit`, never parent handler
dispatch or parent-frame unwinding. Unlike a joined stage, a job has no
pipeline aggregate to receive quiet setup errors: its unhandled redirect
failure must report at the child boundary.

The generated callback clears parent loop/reader/return destinations but
preserves its enclosing lexical function inputs. Positionals, locals and
collection slots still name the copied process state. Clearing that lexical
context would falsely reject legal positional reads. Likewise, the child
inherits the physical *preceding* last-child PID: the parent's assignment of
the newly forked PID happens after the fork. This is not permission to read
an ungranted latch; frontend validation remains authoritative.

Ordinary external jobs preserve current native's wrapper plus command
processes, with `$!` naming the wrapper. A directly emitted job `exec` with
a literal absolute, NUL-free target replaces the callback child and retains
its PID. Attached redirects on that bounded exec form, unresolved targets,
general replacing/fd-only exec and exec in separately rendered functions or
handlers still refuse. Whole-tree admission includes unused bodies.
The pending native direct-exec default and redundant-exec refusal must ship
together under their own owner, not be inferred from this implementation.

## Wait is an integer result, not command status

Word and arithmetic wait forms use the retained builtin operation identity.
`status`, `getcpid` and `waitstatus` use their retained integer-intrinsic facts.
Wait returns the reaped PID and updates only the separate wait-outcome latch.
It neither aborts on a nonzero child outcome nor overwrites ordinary command
status. Explicit statement discard discards the PID, not operand/body checks.

The source adapter deliberately maps omitted/nonpositive selectors to
wait-any, matching measured current native behavior. The public C++ runtime
still provides POSIX signed selectors and rejects operands outside `pid_t`;
positive native narrowing is not copied.
Public wait and private reader completion share the already-delivered reap
path. A public reap preserves the reader's outcome for later completion;
another public wait never replays it.

## Coupled ordinary-redirect correction

The new job redirect fixture exposed generated status 2 where native produced
1. A separate foreground ERR fixture reproduced the same mismatch on the
frozen pre-increment consumer/runtime: native prints `ERR:1`, old C++ prints
`ERR:2`, and both explicitly exit 31.

The source adapter now projects ordinary temporary-redirect setup/restoration
to status 1. `try_redirected` invokes its callback outside those catches, so
body failures retain their own status/cause. Generic runtime SetupError and
public stage redirects remain status 2; failed exec remains 127. This is a
narrow source projection, not adoption of pending general file recovery.

## Source and independent mechanism evidence

Nine new fixtures cover jobs/waits, real PID relationships, lexical inputs,
nested pipeline jobs, body/argument failures, child/foreground redirect
errors, handler-launched jobs and public reaping before reader completion.
PID assertions compare files written by the actual command, wrapper owner
and inherited state, rather than merely testing that a PID is nonzero.
The ordinary-status arithmetic case distinguishes 707 from a clobbered 700.

Three runtime groups pin launch/main-completion independence, inherited
descriptor/reader isolation and child failure reporting. A pipe handshake
releases the job only after parent main and EXIT complete; the descriptor
case requires the reader producer to finish before the job is released.
These checks do not substitute a runtime timeout or forced child killing.

Eight independently compiled private mutations fail their intended assertions:

| Mutation | Observed rejection |
|---|---|
| Wait during job launch | Lifetime/parent-completion handshake fails |
| Retain inherited private descriptors | Reader/descriptor isolation assertion fails |
| Treat a job as joined | Its redirect error loses the required single diagnostic |
| Overwrite ordinary status from wait | `jobs` prints 700 instead of 707 |
| Pass source nonpositive selectors directly to POSIX waitpid | `jobs` produces the wrong selector and later-wait results |
| Restore ordinary redirect error status 2 | Both child and foreground redirect fixtures print the wrong status |
| Clear enclosing lexical function input context | `job-pids` and `job-nested` falsely refuse positional reads |
| Zero the child's inherited last-child PID | `job-pids` fails its preceding-PID relationship |

A separately compiled positive runtime and consumer pass the same selected
assertions. No live source is mutated. The first lexical-context control
already produced the intended refusal, but its private checker looked for
the word `argument`; the actual diagnostic says `positional read outside a
named function`. The failed attempt is retained. Correcting that expectation
and resuming only unfinished controls completes all eight; private source
copies are restored and all 150 live C++ source/config/document paths and ten
product/lock identities match their positive freeze before documentation edits.

The initial source drafts and a refused quoted-exec-target candidate remain
separate evidence, not accepted generated coverage. The earlier uncorrected
status-2 output is also retained rather than overwritten by the repair.

## Platform and preservation gates

The accepted corpus has 59 source fixtures, 62 generated C++ executions and
61 native common-contract executions. The target-specific regex case keeps
its independent C++ expectation. GCC, Clang and actual arm64 Apple Clang each
admit literals using their own helper and pass 148 consumer boundary groups.
GNU ASan replays the GCC corpus.

Linux GCC/Clang, supported GNU ASan and actual Apple each pass 86 runtime
groups, fifteen handwritten goldens and the four helper I/O checks. The
ordinary Linux fault target passes. Its fork-failure matrix includes jobs
in main, EXIT and ERR; the trace contains all twelve expected injected
`clone` EAGAIN entries across four launch forms and three lifecycle phases.
No child can exit and shift those ordinals because every clone fails.
Existing consumer formatting/strict Clippy and C++ formatting pass.

Apple uses macOS 26.5.2 arm64 and Apple Clang 21.0.0/libc++. Its separate
corpus is generated with the actual target helper over an executable private
SSH wrapper, not admitted by the Linux engine and merely replayed there.
The transferred source archive and all 150 source identities match the
positive freeze. All 460 generated output/work identities are recorded;
401 non-executable execution/work records plus three tested runtime/helper
products are archived locally and byte-verified. No generated C++ or target aliases
are rewritten.

The ordinary native gate passes `NEW=0 FLIPS=0 RETIRED=0 TOTAL=13774`,
rows `8321990-8335763`: native 7,016, C 6,758, 13,752 passing and the same
22 C skips. Units remain 294/27/20; the sweep takes 379 seconds.
The preserved preceding boundary is `8321989`, not the dirty tree's shared
commit hash. No native compiler/runtime source changes belong to this unit.

Two native findings remain independent backlog work:
[positive PID selector truncation](../../notes/tasks/bug-wait-pid-selector-truncation.md)
can reap a different child after narrowing, while the existing
[handling-branch latch-loss owner](../../notes/tasks/bug-handling-branch-drops-latch.md)
also covers arithmetic waits whose fresh latch is lost before the next
branch statement. Neither is an intentional target difference.

Frozen before/positive sources and products, compiler outputs, raw control
results, Apple evidence and gate logs live under session
`files/cpp-generated-jobs-after-c0fa83d9/`. The integration worktree alone
receives this delivery; native main, the original experiment and detached
reference worktrees remain protected. Fresh coverage, another QEMU campaign,
main adoption and the tracing experiment are not part of this increment.
