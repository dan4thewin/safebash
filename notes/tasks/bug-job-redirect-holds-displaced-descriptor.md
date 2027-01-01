title: "A background job holds descriptors it displaced or never uses, for its whole lifetime"
status: open
priority: P2
kind: bug
component: [sash-rt, sash]
rc: want
depends: []
gates:
  - "a pipeline stage or `$(exec f)` reading a producer that starts `g >/dev/null &`, or an external `cmd >/dev/null &`, sees EOF without waiting for the job, in native and C"
  - "an outer reader of the program's own stdout or stderr is released as far as DG's chosen option reaches, and the remainder is documented"
  - "a job's failure report goes where DG rules (see the fork); its status, pid and wait behaviour are otherwise unchanged"
  - "a job whose own fd 1 or 2 is the reader's pipe still holds it, as in bash"
  - "focused native/C controls fail on the pre-change binary and under a reversion; a predicted full gate passes"

# A background job holds descriptors it displaced or never uses

Found while closing `capture-exec-fork`
([journal 725](../journal/725-the-call-that-runs-apart.md)). It is
pre-existing: the a63493ff binary behaves the same way through a pipeline,
and `$(exec f)` is only a new way to observe it.

```sh
fn g { /bin/sleep 1 }
fn f {
  g >/dev/null &
  echo hi
}
f | /bin/cat        # 1.00s, native and C
str t=$(exec f)     # 1.00s likewise
```

Bash 5.0.17 returns at once: `x=$(g() { sleep 1; }; g >/dev/null & echo
hi)` takes about 5 ms.

A reader of the program's own output is held the same way. A program that
runs `g >/dev/null &`, `/bin/sleep 1 >/dev/null &` or `g >/dev/null 2>&1 &`,
then `echo top`, takes 1.00 s under both `./prog | /bin/cat` and
`./prog 2>&1 | /bin/cat`. The bash equivalents take about 5 ms under
`| cat`. Under `2>&1 | cat`, bash also waits for the first two, whose own
stderr is the pipe, but not for `g >/dev/null 2>&1 &`.

## Mechanism

The holders are copies of the descriptor, never the job's own fd 1 or 2.

1. **The redirect's save.** A job child applies an attached redirect as
   any redirected command does: it saves the descriptor it displaces with
   `F_DUPFD_CLOEXEC`, then redirects. It restores only after the command
   returns, immediately before it exits, and a failing command aborts
   without restoring. So the saved copy holds the reader's pipe for the
   job's whole lifetime, and the restore serves nothing. Under
   `>/dev/null 2>&1`, the save of fd 2 also holds whatever fd 2 was. ~~An
   external job is the same: its implicit wrapper applies the redirect with
   a save, then waits for the command.~~ An external job no longer is
   (journal 757): its child applies the redirect and then execs the
   command, which closes the save.
2. **The DD#120 scope copies.** Every process holds `F_DUPFD_CLOEXEC`
   copies of the program's original 0, 1 and 2 (`SASH_SCOPE_SAVE`), and a
   forked child inherits them. In a child they hold the program's own
   stdout and stderr. A child only ever uses the copy of fd 2, through
   which `diag_write` reports failures. `sash_scope_restore`, the only
   reader of the other two, runs only before an EXIT or ERR handler, and
   `terminal_dispatch` never reaches it in a child. A successful `execve`
   closes every one of these copies, so an external command holds none of
   them itself.

The failure report does not need the redirect's save. With
`fn g { /bin/false }`, the child for `g 2>/dev/null &` saves fd 2 and
redirects it. When `/bin/false` fails, the child writes
`/bin/false: command failed (exit 1)` through `diag_write` to the scope
copy of fd 2, without a restore. The report reaches the program's stderr,
in native and C.

## Not this defect

- In-process `$(f)` captures into a memfd and reads it once `f` returns,
  so a job never delays it. A job that can still write into the memfd
  (cap.92's old shape) would lose what it writes after `f` returns, so
  SB5119 refuses one wherever an in-process capture reaches (DD#139
  rule 8,
  [bug-capture-loses-unwaited-job-text](bug-capture-loses-unwaited-job-text.md)).
- A job whose own fd 1 or 2 is the reader's pipe holds it: `g &`, or
  `g >/dev/null &` under `2>&1 | cat`. Bash does the same, since the job's
  own descriptor is the pipe.
- An external job's wrapper also keeps the job's fd 1 as its own, so a
  command that closes its own stdout is still held by the wrapper.
  ~~`background-external-direct-exec` removes the wrapper and owns that.~~
  Journal 757 removed that wrapper.

## The fork (FLAG for DG)

1. **Apply a job's attached redirects without a save.** The saved copies
   serve only a restore made as the child exits. This releases every
   in-program reader, a pipeline stage or `$(exec f)`. The scope copies
   still hold an outer reader of the program's own stdout or stderr.
2. **Option 1, and a forked child closes its scope copies of fd 0 and
   fd 1,** which it never uses. This also releases an outer reader of the
   program's stdout, such as `./prog | tee log`. The copy of fd 2 stays for
   the failure report, so a merged reader, `./prog 2>&1 | cat`, is still
   held by a job whose stderr is redirected away (`g >/dev/null 2>&1 &`).
3. **Apply a job's redirects permanently,** as `exec`'s fd-only form does,
   and rebind the scope copies. Everything is released, as in bash. But the
   failure report then follows the job's stderr, so under `2>/dev/null` it
   is lost.
4. **Keep the status quo** and document it.

My recommendation is option 2. It keeps DD55's failure report where it is
today, and its one residual, a merged stderr reader, can be documented.

I set P2 rather than P3 because of the outer case. A top-level
`serve >/dev/null 2>&1 &` makes `./prog | tee log` wait until the server
exits. Options 1-3 all release an external job's redirect case too, since
its wrapper is a forked child. Removing the wrapper,
`background-external-direct-exec`, ~~would release~~ released it
independently (below).

## Direct jobs, 2027-01-01 (journal 757)

A job that is one external command now execs it in the job's child, with
no wrapper. The exec closes the redirect's save and the DD#120 scope
copies, so the external half of the first gate holds in both backends:
55.215 reads a function whose job is `/bin/sleep 30 >/dev/null &`,
through `f | /bin/cat` and `$(exec f)`, and 55.216 is the program's own
reader. Both waited out the sleep on the pre-change binary. The P2 example
above is released when `serve` is external.

What remains is this task's: a function, list or pipeline job
(`g >/dev/null &`) still holds the saved copy and the scope copies, and
DG's ruling on the fork above is still open.
