title: Apply recoverable/fatal runtime failure classification
status: done
outcome: pushed
priority: P2
kind: compiler
component: [sash, sash-rt]
depends: []
gates:
  - "an operation/cause/post-failure-state inventory applies DD130 to sash-owned runtime failures, distinguishing settled cases from any genuine remaining policy choices"
  - "runtime, native and C lowering, and ERR effect analysis use one coherent classification rather than independent setup-versus-command rules"
  - "fork, runtime heap and arithmetic faults keep their fatal contract; ordinary path-specific file errors remain recoverable"
  - "resource errors from open/pipe/dup and restoration failures are classified explicitly; an unknown or unhandled cause never becomes successful continuation"
  - "ERR requires handling of recoverable failures where they occur; the possibility of a classified fatal fault alone does not ban the operation"
  - "focused native/C CLI cases and independent negative/reversion controls pin both classes, followed by the normal predicted gate"

## Decision and scope

DD130 (DG, 2026-11-06; journal 581) replaces setup position as the reason
for allowing or refusing recovery. This task owns the shared classification
and the runtime/compiler interface that preserves a failure's cause until
the handling decision is made.

Inventory sash-owned syscall and runtime error paths, including process
creation, file open/read/write, exec, pipes, descriptor backup/dup/restore,
captures, directory enumeration and existing fatal arithmetic/allocation
paths. Use actual producer and cleanup paths, not merely a census of
diagnostic text.
Retain an explicit disposition for each affected family; do not silently
leave an ordinary file failure fatal because its current API cannot
return an error.

DD55's accepted single-write `echo`/`write` rule (2026-11-09,
`bug-echo-partial-line-before-abort`) is another consumer. Classify
failures with the actual bytes transferred and remaining progress, not
just a negative-return test. A short write is not complete success, and
one request is not a rollback guarantee. Preserve ordinary legal
catching/suppression, fatal staging allocation, and operand/body
boundaries. The ruling did not choose retry mechanics or a new error ABI.

DD131/DD132's accepted selectors/immutable-scratch/regex implementation
(`q-glob-semantics`) supplies the affected operation/cause/publication
classification. In particular, EOF/no matches are not read/open errors,
and partially produced entries must not escape on failure. Account for
allocation faults and actual globals visible to ERR without weakening
their fatal class. Ordinary targets retain their old data on operation
error; scratch attempts remain fresh and empty. Invalid regex candidates
give quiet false at `r?`, not a fatal fault or a directory/no-match error.
Regex validity does not erase possible I/O failures. The package is a consumer
of this shared policy, not a reason to create another per-backend classifier.

The mapping may depend on the operation, errno and known post-failure
state. In particular, do not classify every open failure as path-local,
every resource-looking errno globally the same way, or every
backup/restore failure alike. Apply the accepted criterion and existing
DDs; batch any genuinely consequential, underdetermined cases for DG.

Reuse existing shared mechanisms and fatal dispatch. Do not prescribe a
new ABI, private per-backend classifier or duplicated walker merely to
implement the distinction. The syscall-layer migration (DD129) is separate:
this task changes error semantics, not which binding issues the syscall.

## Dependent work and preserved boundaries

`recoverable-file-failures` consumes this classification to implement
usable file-error handling. The existing fork task owns by-form fatal
routing and can use the existing fatal primitive without waiting for
unrelated I/O classifications.

DD135's [mkdtemp constructor](mkdtemp-value-intrinsic.md) is another
independent consumer: preserve actual creation causes, collision retries,
empty text plus handled failure and fatal faults. Its constructor-local
classification is delivered in
[journal 641](../journal/641-mkdtemp-and-tour-cleanup.md); it does not settle
the same errnos for other operations. Its
[ERR-local NUL proof](err-readonly-inputs-and-nul-proofs.md) can establish
that an argv guard cannot fail, without making that failure catchable or
relabeling the other currently uncatchable operations.

[`$(getcwd)` and `$(random)`](bug-intrinsic-failure-is-fabricated-success.md)
(journal 741) were two value intrinsics whose runtime failures became
successful values. Journal 744 fixed both; their entries in this inventory:

- `getcwd`, by DG's ruling (DD130 rule 7): every cause the lookup reports is
  an operation failure with status, including an unlinked or unreachable
  cwd (`ENOENT`). An unhandled one aborts with `getcwd: <cause>`. Running out
  of heap while copying the answer stays fatal.
- `random`: an interrupted `getrandom` is retried. Every other cause, in
  practice `ENOSYS` before Linux 3.17, is a fatal fault reported as
  `random: getrandom: <cause>`, which `-` cannot suppress.

Journal 744 made `random`'s failures fatal, as the bug task recommended. It
has a single result channel, so a recoverable class would first need a
handling surface. No DD rule records the classification yet.

Keep DD128's once-only/main-process handler ownership, allocation-free
dispatch and actual-global state, DD55's no-reach rule, and typed function
results. A child's completion status is not a new process-wide fatal
notification protocol. Do not infer a failure class from its numeric status.

The main implementation surfaces are `sash-rt/src/`, native codegen,
`emit_c.rs` and `terminal.rs`. ERR's compile-time model must describe the
runtime paths that actually ship; neither blanket SB5101 exemptions nor
unimplemented handling promises satisfy this task.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: DD130 was accepted on 2026-11-06 (journal 581);
status.md:858-862 says it remains independent work, and no later journal
records delivery. The fork owner bug-fork-failure-reporting-by-form exists.
The filed kind was work.

## Inventory and first repairs, journal 746

Measured in native and C. "Repaired" marks journal 746's fixes; rows marked
"747" are journal 747's application of DG's exhaustion ruling.

| Operation | Cause | Disposition | Settled by |
|---|---|---|---|
| attached or scoped redirect open | any other open errno | recoverable; handled exactly where the command's own result is (repaired) | DD130 r3/r4, DD70 addendum |
| redirect target or `cd` operand | too long, NUL, empty `cd` | recoverable `ENAMETOOLONG`, `EINVAL`, `ENOENT`; was "error 0" or a truncated path (repaired) | DD130 r3 |
| `cd` | other `chdir` errno | recoverable; cwd unchanged | DD130 r3 |
| any of the operations below | `EMFILE`, `ENFILE`, `ENOMEM` | fatal (747): redirect open, `>&N` duplication, pipe creation, `cd`, file tests, `glob`/`rglob` directory opens, `readline`, `mkdtemp`, `getcwd`, `echo`/`write` | DD130 r3 |
| fork | any | fatal | DD130 r3 |
| wait | `ECHILD` from an inherited ignored `SIGCHLD` | `SIGCHLD` reset at startup; was a fabricated 127 (repaired) | `signal 17 IGN`: [question](q-signal-17-ign.md) |
| wait | any other non-`EINTR` | fatal, status 1; was a fabricated 127 (repaired) | DD130 r2 |
| `execve`; argv NUL | any | terminal: 127; 1 | |
| `pipe2` | `EFAULT`, `EINVAL`, `ENOPKG`; in practice injection only | handled pipeline failure (p518.17, pipeown.27) | DD130 r2 |
| descriptor backup | non-`EBADF` dup failure | fatal | DD130 r3 |
| descriptor restore or discard | any | fatal: the descriptor table is unknown | DD130 r1 |
| capture start/end | pipe, dup or read failure | fatal | |
| bulk `read` | read error | aborts even under `if`, as "sash: read failed" | [question](q-read-error-channel.md) |
| `readline` | other read error | reported as EOF | [question](q-read-error-channel.md), `bug-readline-error-reported-as-eof` |
| `$(< f)` | open or read error | aborts; its capture-condition is still SB4025 | DD130 r6, `recoverable-file-failures` |
| `mkdtemp`, `getcwd` | other operation errno | operational status, empty text | DD130 r7, DD135 |
| `random` | non-`EINTR` `getrandom` | fatal (journal 744) | [question](q-random-failure-classification.md) |
| `arg`, `getenv` | absent | an answer with an obligation, not a failure | DD55 r1, DD101 |
| `arg` | negative runtime index | fatal "out of range" (lookup.45/46) | DD60 |
| heap; DD25 arithmetic | | fatal | DD130 r3 |

`ENOSPC` and `EDQUOT` stay recoverable: they belong to one filesystem. A
child's `execve` failure stays 127 at the process boundary.

Not re-measured here: short writes (`bug-echo-partial-line-before-abort`)
and selector enumeration (`q-glob-semantics`, done).

The three compiler decision sites (the per-instruction guard, bracketed
scopes and function-call scopes) and DD136's attempt analysis share
`ssa::redirect_failure_handled`, which covers gate 2 for redirect opens.

~~FLAG for DG: these cases need a ruling. Journal 746 has the detail.~~
DG ruled on 2026-12-27:

1. Record DD55's answer-versus-operation criterion (option A): lookups
   answer with an obligation, operations take the implicit check.
   **Recorded in DD55 rule 1.**
2. `EMFILE`/`ENFILE`/`ENOMEM` from open, descriptor backup and pipe
   creation; the current dispositions above conflict. **Fatal at every
   sash-owned operation: DD130 rule 3, implemented in journal 747.**
3. Record `random`'s fatal classification in a DD. **Moved to the backlog
   for discussion, with a preemptive check to consider:
   [question](q-random-failure-classification.md).**
4. A read-error channel for `read`/`readline`, the bare-`readline`
   obligation, and `$?` after EOF. **Queued for discussion:
   [question](q-read-error-channel.md).**
5. Whether `signal 17 IGN` should be refused at compile time: every
   external now fails fatally with `wait: error 10`. **DG asked whether it
   has any useful case; journal 747 answers, in the
   [question](q-signal-17-ign.md).**
6. The restated gate 3 of `bug-builtin-stderr-backup-restore`. **Moot:
   SB5101 was removed, and the gate is dropped.**

## Closed, journal 747

Every settled case is implemented and pinned in native and C, with base and
reversion controls, and the predicted gate passed. The unsettled cases
continue as the three questions above, the readline bug and
`recoverable-file-failures`.
