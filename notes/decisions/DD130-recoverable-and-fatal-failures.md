title: DD#130 - Recoverable failures and fatal faults
status: accepted

1. Classify failure by its cause and resulting execution state, not by
   setup position, numeric status or available handling syntax.
2. Recoverable operation errors use ordinary implicit checks or otherwise-legal
   handling. Fatal faults cannot become resumable results.
3. Path-specific file errors are recoverable. Fork failure, heap exhaustion,
   DD25 arithmetic faults and `EMFILE`/`ENFILE`/`ENOMEM` from any sash-owned
   operation are fatal; in a forked child such a fault ends only that child.
   Classify other causes explicitly.
4. A failed attached redirect prevents the command from running. Stop at
   the first failure and restore scoped descriptors before continuation.
5. Preserve result kinds, operand/body boundaries, actual errors and
   completed effects; neither fabricated success nor rollback is implied.
6. Direct slurp capture-conditions succeed on complete reads, including
   empty ones. Handled failure binds this attempt's bytes, never old data;
   unhandled slurps remain checked before assignment.
7. DD135's direct `mkdtemp` creation and the `getcwd` lookup have
   operational status: handled recoverable failure binds empty text and
   failure; ordinary unhandled failure aborts before assignment. Fatal
   causes remain fatal.
8. Apply DD128's once-only, allocation-free fatal dispatch and process
   ownership. Partial pipelines close pipes and wait for started stages
   without forced termination.
9. Provisional DD136 attempts recover only explicit `fail` and existing
   unchecked operational results. Their narrow contextual boundary does not
   reclassify unconditional file-read or value guards as globally fatal.

---

Decided by DG on 2026-11-06 (journal 581). DG distinguishes failures where
catching or suppressing permits predictable, useful continuation from those
where "continuing is a worse choice than aborting". Path-specific file
errors belong to the first class. DG separately specified that failure
to fork must abort like heap exhaustion.

This is the accepted contract. DD136 implements uniform fatal
fork routing; ~~the broader classification and file-handling tasks below
remain open.~~ journal 747 closed the classification task, and the
file-handling task below remains open. It does not settle every recorded
setup inconsistency.

## The two failure classes

| Class | Meaning | Handling |
|---|---|---|
| Recoverable failure | The operation failed, but execution remains in a known state with meaningful ways to proceed | The ordinary implicit check aborts if unchecked; a catch or explicit suppression may continue |
| Fatal fault | Continuing is a worse choice than stopping | Abort the executing process; `if`, `||`, `!` and `-` cannot turn the fault into a resumable result |

Classification follows the failure and the resulting execution state,
not whether it occurred during setup or command execution. A single
operation can encounter both classes. Being catchable today does not
prove that a failure is recoverable; lacking a handling form today does
not make an ordinary failure fatal.

DD135's `0?` and other NUL-excluding predicates can guard actual argv data;
they do not add recovery to the argv guard. DD136 retires
mandatory static ERR NUL proofs along with SB5101, keeping runtime guards
terminal even inside an attempt. Other unconditional operational failures
remain work under this decision. Readonly inputs and a generated NUL-free
pathname do not solve the broader failure-model backlog.

This is distinct from DD70's operational-result versus must-consume-value
channels. It changes neither function return kinds nor the rule that an
integer result is not a status. Failure class is not encoded by choosing
a special numeric exit status.

## Settled cases and classification obligations

- **Fork failure is fatal**, whether launching an ordinary command, a job,
  a pipeline stage or a capture. A condition must not enter either branch,
  a `!` must not turn it into success, and a `-` must not continue after
  the failed fork.
- **Runtime heap exhaustion and DD25 arithmetic faults remain fatal.**
  Their existing DD128 cleanup protocol is unchanged.
- **Path-specific file errors are recoverable.** A missing directory,
  denied access or a read-only destination does not by itself make future
  execution unreliable. This principle applies to sash-owned file
  operations, not only the first output-redirection example.
- ~~**Not every failed `open` is a path error.** Resource errors such as
  `EMFILE`, `ENFILE` or `ENOMEM`, pipe creation failures, and descriptor
  save/restore failures need classification by their cause and the state
  left behind. The implementation task must establish that mapping,
  applying this rule and the settled cases; no blanket "all setup is
  fatal" or "all open errors are suppressible" shortcut.~~
- **Descriptor and memory exhaustion is fatal** (DG, 2026-12-27; journal
  747). `EMFILE`, `ENFILE` and `ENOMEM` abort wherever a sash-owned
  operation would otherwise report a status or an answer: redirect opens,
  descriptor duplication, pipe creation, `cd`, file tests, directory
  opens, `readline`, `mkdtemp`, `getcwd` and builtin writes. DG's test is
  whether a program can gracefully handle the error and continue to make
  meaningful progress: "while a very carefully crafted/paranoid program
  might, in general hitting a hard limit would presage a cascade of
  failures." A forked stage or job that meets one ends with status 1; its
  parent handles that status like any child's. `ENOSPC` and `EDQUOT` stay
  recoverable, because they belong to one filesystem, not to the process.
  A failed descriptor backup or restoration is fatal, because it leaves the
  descriptor table unknown.
- **Continuation requires a known descriptor state.** An open failure
  contained by successful restoration is different from an unrecovered
  restoration failure that leaves output destinations unreliable.

The classification inventory must retain the operation and error cause;
one errno does not necessarily mean the same thing at every syscall.
Genuinely underdetermined policy cases go to DG before implementation,
without reopening the two-class rule or its settled cases.

## Recoverable file failures and suppression

A command's attached redirect is part of that operation's failure surface.
Where the handling form is otherwise legal, its recoverable open failure
can be caught or suppressed, just like its recoverable execution failure:

```sh
- echo diagnostic >optional.log
```

If opening this path fails recoverably, do not run `echo`, do not write to
the original stdout, restore scoped descriptor state, and continue.
Without handling or suppression, the ordinary implicit check still aborts.
A fatal fault encountered by the same spelling still aborts.

This replaces DD70's rule that `-` could discard the command's verdict but
never its attached open failure. It does not extend suppression into a
called function's body, an argument capture or a value call. Nor does an
attached redirect change a function's void/status/integer kind.

Source-prefix eligibility remains DD55's separate rule. In particular,
its 2026-11-08 rejection of `-` on `return`, `exit`, `fail`, `break` and
`continue` also covers attached redirects. A recoverable open failure
does not legalize that prefix or become fatal merely because it lacks
that spelling of a handler.

Redirects remain ordered, stopping at the first failure. Later redirects
and the command body do not run. Earlier file creation, truncation or
writes are not rolled back; recoverability is not transactional execution.
DD86's 2026-11-07 arguments-first ruling places argument evaluation before
this redirect phase, including in stages. Its completed effects are not
undone by a later redirect failure either.
Do not invent a successful empty value to conceal a failed file operation.

DD135's `$(mkdtemp [DIR])` supplies a direct pathname and real
creation status. A legal capture-condition handles recoverable failure,
or an inner `-` discards its status; that outcome supplies empty text
**and failure**, never a prior pathname. Ordinary unhandled failure aborts
before assignment. Omission chooses `/tmp`; a supplied ordinary string
chooses the existing parent, with normal operand checks. The absolute result
is clean and NUL-free without stdout capture. Apply the cause/state
classification to creation and collision retries; fatal faults remain fatal.
The delivered [mkdtemp unit](../tasks/mkdtemp-value-intrinsic.md) is
independent of the remaining file-I/O repairs.

Its implementation classifies invalid parent bytes, required cwd-resolution
failure, and returned entropy or `mkdirat` errors~~, including syscall `ENOMEM`,~~
as contained failed attempts: no descriptor,
child or successful pathname has been published, and reserved result storage
is freed. Runtime heap exhaustion is different: it remains fatal and occurs
before entropy or creation. Since journal 747, an `EMFILE`, `ENFILE` or
`ENOMEM` from any of those steps is fatal too (rule 3).
Empty/NUL-bearing parents fail before cwd lookup
or creation; a relative parent retains ordinary symlink/`..` interpretation.
~~This is a constructor-local application of the cause/state rule, not an
errno-wide policy for other operations.~~ Original delivery is recorded in
[journal 641](../journal/641-mkdtemp-and-tour-cleanup.md); the parent-directory
extension is in [journal 678](../journal/678-mkdtemp-parent-directory.md).

**`$(getcwd)` has the same operational status** (DG, 2026-12-26; journal
744). Until then a failed lookup, such as a removed working directory, was
published as successful empty text
([bug task](../tasks/bug-intrinsic-failure-is-fabricated-success.md)).
DG chose that task's option (a), modelled on `mkdtemp`: an unhandled
failure aborts with `getcwd: <cause>` before assignment, while a
capture-condition or an inner `-` continues with this attempt's empty
text and failure, never an earlier value. A kernel answer that is not an
absolute path (Linux's `(unreachable)` prefix) is `ENOENT`, for this
capture and for the directory selectors alike (DD73 rule 3). Runtime heap
exhaustion remains fatal, and so, since journal 747, does an `ENOMEM` from
the lookup itself (rule 3).

`random` stays single-channel: it has no neutral failure value, so there is
no handling form. Journal 744 retries an interrupted `getrandom` and treats
every other cause as a fatal fault (`random: getrandom: <cause>`). ~~That
classification is provisional until DG confirms it; the flag lives in
`runtime-failure-classification`, not here.~~ DG moved the classification
to the backlog for discussion, including a preemptive check (2026-12-27;
[question](../tasks/q-random-failure-classification.md)). Journal 744's
behaviour stands until then.

**Direct file reads have an accepted handling surface** (DG, 2026-11-10;
DD88, journal 610): `if text=$(<file) { ... }` binds the read's text and
consumes its actual operational status. A completed read, including an
empty file, succeeds. On a handled recoverable failure, the target receives
this attempt's bytes, possibly empty or partial, never stale earlier data.
Failure is still reported as failure; partial input is not a completed read.
An ordinary unhandled slurp remains checked before assignment.

This reuses capture-conditions without a new reader command or an external
process. Fatal faults, filename-operand checks, taint and body boundaries
remain. The scalar failure-data rule does not change atomic array fills;
scratch instances still cannot inherit earlier data. Implementation is
queued in `recoverable-file-failures`, not supplied by this decision.

**Single-write builtin output retains these failure rules** (DD55,
DG, 2026-11-09; journal 605). `echo` and `write` submit their complete
fd-backed output as one request, not one request per fragment. That is
not transactional publication: a failed or short write can leave a
prefix at the destination. Preserve actual progress and error causes;
never report complete success after silently dropping the unwritten
suffix. Staging allocation faults remain fatal. The syscall's bounded
pipe/FIFO non-interleaving guarantee does not change any failure class,
extend suppression into argument evaluation, or choose retry mechanics.

**Directory selectors follow this rule too** (DG, 2026-11-09;
DD39/DD69/DD73/DD131). A directory successfully enumerated with no
matches produces zero elements; a failed directory open/read or required
`getcwd` is an operation failure. Preserve the cause, rather than treating
an errno as empty success or a read error as EOF. DD131 supplies explicit
`glob`/`rglob` commands with operational statuses, including success on
zero matches. On operation error an ordinary existing target is unchanged;
an immutable scratch construction leaves a fresh empty instance, not
its previous batch. These modes are implemented and accepted.

DD132 adds required validation before runtime regex use: `r?` returns
quiet false for an invalid candidate, while allocation/resource faults
remain fatal. Regex consumers' logical no-match results are distinct
from their I/O or redirect failures. Neither failed validation nor
`rglob`'s zero matches may disguise an actual operation failure.

The selector implementation is recorded in `q-glob-semantics`;
`recoverable-file-failures` and the classification inventory retain their
broader obligations. The package neither grants a status to an assignment/loop nor changes
fatal-fault handling. An atomic collection update is not rollback of
already consumed input or other completed effects. The implementation must
account for allocation failures and the actual destination visible to ERR,
not assume staging some entries alone proves the publication guarantee.

## Cleanup and process boundaries

DD128 still governs termination: a first fatal fault in main or EXIT
attempts ERR once; a fatal fault in ERR terminates without re-entry.
Dispatch allocates nothing and does not resume the failed operation.
Forked children run neither parent handler. This rule does not introduce
process-tree killing, implicit waits for background jobs, or a new
cross-process fatal-notification protocol.

Failure of a fork in the parent is not a child's returned status: no child
was created. A parent observing an actual child's completion retains the
existing child-status rules. Arbitrary external exit codes are not proof
of a particular internal failure class.

Partial pipeline construction still closes its pipes and waits for
already-started stages, without forced termination or a kill timeout.
Stopping further work does not undo work that already completed.

## Implementation backlog

- `runtime-failure-classification`: establish and implement the shared
  operation/cause/state classification and align runtime, both backends
  and ERR effect analysis. Journal 746 recorded the inventory, unified the
  attached-redirect rule and fixed the wait and path-operand faults. ~~Six
  policy cases await DG.~~ DG ruled on its six policy cases on 2026-12-27.
  Journal 747 made exhaustion fatal and closed the task. `random`, the
  `read`/`readline` error channel and `signal 17 IGN` continue as
  questions.
- `bug-fork-failure-reporting-by-form`: use the fatal path uniformly for
  every failed fork, with consistent diagnostics and no resumed branch;
  implemented, verified and accepted on main with DD136 (journals 664/676).
- `recoverable-file-failures`: expose and enforce recoverable file-error
  handling, including attached redirects; depends on the classification
  work so fatal causes are not accidentally discarded. Attached and scoped
  redirects are delivered (rule 4, journal 746). Slurp capture-conditions
  (rule 6) and the other file APIs remain.

`q-setup-failure-suppressibility` is resolved as a question, not as an
implementation. `retire-suppression-on-compounds` no longer awaited a
blanket setup-suppression ruling, and journal 741 delivered it: a
`- { a | b }` group is refused (p518.31), not kept as a way to discard a
fatal construction fault.
