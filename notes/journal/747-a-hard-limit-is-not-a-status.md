title: "A hard limit is not a status"
date: 2026-12-27

# A hard limit is not a status

DG ruled on the six cases journal 746 flagged:

> 1. yes, record; 2. EMFILE, ENFILE, ENOMEM all strike me as fatal - in
> each case, I'm asking can a program gracefully handle this error and
> continue to make meaningful progress? and while a very carefully
> crafted/paranoid program might, in general hitting a hard limit would
> presage a cascade of failures. 3. to backlog for further discussion,
> consider preemptive check; 4. queue for discussion; 5. Is there any useful
> case (perhaps in combination with exec)? 6. SB5101 was removed

Ruling 2 is the implementation in this session. The others are
bookkeeping, plus the answer to question 5 below.

## The rule

DD130 rule 3 now reads: path-specific file errors are recoverable; fork
failure, heap exhaustion, DD25 arithmetic faults and `EMFILE`/`ENFILE`/
`ENOMEM` from any sash-owned operation are fatal; in a forked child such a
fault ends only that child. DD128 §8 and DD136 (attempts) list the three
errnos with the other fatal faults, so an ERR attempt cannot recover them
either (DD136 rule 7).

As I read the runtime, every site that turns a syscall failure into a
status or an answer now checks errno first. On exhaustion it prints
`<argv0>: <seg1>[: <seg2>]: <reason>` and calls `sash_abort(1)`, so in main
ERR runs once with status 1. The sites and their diagnostics:

| Site | Diagnostic segments |
|---|---|
| a redirect's open, and its `dup2` onto the target | `<path>` |
| `>&N` / `<&N` | `<N>` (the operand the ordinary diagnostic names) |
| pipeline `pipe2` (native guard, C emitter) | `pipe` |
| `cd` | `cd: <path>` |
| file tests, `-nt`/`-ot`/`-ef` | `[[: stat: <path>`, or `lstat`/`access` |
| `glob`/`rglob` directory scans | `glob: open: <dir>` / `rglob: open: <dir>` |
| `readline` | `readline` |
| `mkdtemp` (directory or entropy) | `mkdtemp: <parent>` |
| `getcwd` | `getcwd` |
| `echo`/`write` | `echo: write error` |

The runtime has one predicate, `exhausted()` (errno 12, 23 or 24), and one
helper, `abort_if_exhausted`. Generated code calls the exported
`sash_abort_if_exhausted` after a pipe failure, once the partial setup is
undone: pipes are created before any stage forks, so only successful pipe
fds are closed first, and a successful `close` leaves the recorded errno
alone. `>&N` now goes through a new `sash_redirect_dup` in both backends.
Generated code still calls plain `sash_dup2` only to wire a forked stage's
pipe ends onto descriptors 0 and 1, which never needs a larger table.

Two details were needed for the rule to see real exhaustion:

- `F_DUPFD_CLOEXEC`'s only `EINVAL` is a minimum at or past
  `RLIMIT_NOFILE`. That means no descriptor is free at or above the
  minimum, which is `EMFILE`'s condition, so `sash_fcntl_dupfd_cloexec`
  now reports it as `EMFILE`. Without that, a real descriptor limit
  (p518.15 runs under `prlimit --nofile=4`) surfaced as `EINVAL` from the
  pipe relocation and stayed a handled status.
- `diag_write` now writes directly. `sash_write` aborts on exhaustion by
  writing a diagnostic, so the diagnostic channel cannot go through it.

In a forked child, `sash_abort` ends the child. The parent receives status
1 as that stage's result and ERR does not run (exh.11). Before this change
the same child exited 1 silently, because the stage treated the open
failure as its ordinary status.

## Left as it was

- `ENOSPC` and `EDQUOT` stay recoverable. DG named three errnos; as I read
  his test, a full filesystem is per-filesystem, and a program can still
  write elsewhere.
- `close`, `fcntl` get/set, `sigaction` and the clocks have no exhaustion
  errnos to classify.
- A child's `execve` failure stays 127. The fault already ends only the
  child, as rule 3 requires, and 127 is that child's exec status. An
  in-process `exec` failure was already `sash_abort(127)`.
- A slurp's open and read failures already abort; its `fstat` only refines
  the directory diagnostic.
- Fork, wait, capture plumbing, heap, `random`, descriptor backups and
  drains were already fatal.
- `readline` still reports every other read error as end of input, and
  `$(status)` reads 0 afterwards. Both belong to the read-channel question.
- The partial line `echo` can write before an abort belongs to
  `bug-echo-partial-line-before-abort`, and the `echo:` label on `write`
  to `bug-write-diagnostics-name-echo`.

One cost is known. When a redirect aborts inside a redirect scope, backups
of descriptors 3 and above are not released before ERR runs. Descriptors
0-2 are restored for ERR as DD120 requires, and the process ends after ERR.

## Pipe creation is now handled only under injection

`pipe2` fails with `EFAULT`, `EINVAL`, `ENFILE`, `EMFILE` or `ENOPKG`. The
runtime's own buffer and flags rule out the first two and the last, and
relocation's `EINVAL` is now `EMFILE`. So every real pipe failure is fatal,
and the handled pipeline-setup path is reachable only by injecting some
other errno. I kept that path and moved its two specs, p518.17 and
pipeown.27, from an injected `EMFILE` to an injected `EIO`, so the handled
path stays covered. p518.15 and p518.21 now assert the fatal result.

Two mkdtemp specs looped over a set of causes that included `ENOMEM`: mkd.5
now uses `EACCES ENOSPC`, and mkd.36 (entropy) uses `ENOSYS EPERM`.

## A diagnostic that followed the redirect

`sash_argv_guard` wrote its prefix through `diag_write` but the body
through `sash_write(2, …)`. With the stage's own fd 2 redirected, as in
`/bin/echo ${p:?e} 2>/dev/null`, the program's stderr got `./test_bin: `
and the body went to `/dev/null`. It now writes the body through
`diag_write` too. I found it while checking every `sash_write(2, …)` call
for the recursion above; 55.186 pins it.

## Rulings 1, 3, 4 and 6

1. DD55 rule 1 records option (A): lookups answer with an obligation, and
   operations take the implicit check. Its new "Answers and operations"
   paragraph links the read-channel question.
3. [q-random-failure-classification](../tasks/q-random-failure-classification.md)
   holds the current behaviour and the preemptive check. As I read the
   kernel interface, `getrandom` with no flags blocks rather than return
   `EAGAIN`, so a real draw fails only on an old kernel (`ENOSYS`) or under
   a seccomp filter (usually `ENOSYS` or `EPERM`). A startup probe with
   `GRND_NONBLOCK` would move that failure to startup.
4. [q-read-error-channel](../tasks/q-read-error-channel.md) collects the
   four inconsistencies. The readline bug and `recoverable-file-failures`
   now depend on it.
6. `bug-builtin-stderr-backup-restore` drops gate 3 and the prose that
   assumed SB5101's static rejection; DD136 retired SB5101 in journal 664.

## Question 5: `signal 17 IGN`

Inside a sash program it has no use: the kernel reaps every child, so the
first later wait fails with `ECHILD` and the program ends with
`wait: error 10`. With `exec` there is one. An ignored `SIGCHLD` survives
`execve`, so `signal 17 IGN; exec server` gives the server automatic
reaping, of orphaned grandchildren too when it runs as PID 1. It is
fragile, because the server's own waits then fail; that breaks `system(3)`,
`popen` and most supervisors, and is why sash resets an inherited ignored
`SIGCHLD` at startup. `tini`, `dumb-init` and `docker run --init` are the
usual answers. [q-signal-17-ign](../tasks/q-signal-17-ign.md) lists the options:
refuse it at compile time (recommended), defer it to just before a
process-replacing `exec`, or keep it with a better `wait` diagnostic.

## Controls

The block is exh.1-12, each pairing an exhaustion errno with a recoverable
errno at the same site, plus 55.186.

- Base binaries (525355da): all 13 red in both modes.
- `exhausted()` stubbed to `false`: exactly the 12 exh specs red; 55.186,
  which does not depend on it, stayed green. Under the same stub
  pipe_functions.sh turned only p518.15 and p518.21 red, and mkdtemp.sh
  stayed 74/74 with its new causes.
- `cargo fmt` and clippy (`--tests -D warnings`) are clean for the hooked
  crates. sash-rt's unhooked clippy baseline drops by one
  `not_unsafe_ptr_arg_deref`, because `sash_write`'s pointer use moved into
  the private `write_fd`.
- `mk -p 1 test`: 319/34/36.
- `NEW=26 FLIPS=0 mk gate` passed at rows 8933604-8949299: 15696 checks,
  8075 native and 7621 C; 15672 passed and 24 C checks were skipped. The
  26 first-ever ids were exactly the block in both modes.
- After the gate, the complexity hook refused the nested `else` in
  `emit_pipeline_setup_failure` (cognitive 6, limit 4.11). An early return
  for `fork` restored the original shape. The C it emits for a checked, an
  `if`-handled and a `-`-suppressed pipeline is byte-identical before and
  after, so the gate's result stands for the committed tree.

## Notes

- Closed `runtime-failure-classification` (`outcome: pushed`). Its table
  now carries the exhaustion row and links each open case to its owner.
- DD130's rule 3, mkdtemp, getcwd and random paragraphs, DD128, DD136 and
  DD55 record the rulings. DD70, DD88 and DD128 no longer name the closed
  task as an owner of pending work.
- `recoverable-file-failures`: gate 4's resource causes are delivered.
- `bug-echo-partial-line-before-abort` and `bug-write-diagnostics-name-echo`
  note the new `sash_write` abort.
