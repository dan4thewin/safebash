title: "Should `signal 17 IGN` be refused?"
status: open
priority: P3
kind: question
component: [sash, sash-rt]
rc: decide
depends: []
gates:
  - "DG decides whether an ignored `SIGCHLD` is refused, deferred to `exec`, or kept"
  - "DD56 records the ruling, and native/C specs pin it"

## Question

When `SIGCHLD` is ignored, the kernel reaps every child itself, so each
later wait fails with `ECHILD`. Since journal 746 that is a fatal
`wait: error 10` at the first external command, pipeline, external capture
or job. DD56 accepts every catchable signal number with every disposition.
This was FLAG 5 of `runtime-failure-classification`.

DG asked on 2026-12-27: "Is there any useful case (perhaps in combination
with exec)?" Journal 747's answer:

- Inside a sash program, none: every later child fails fatally.
- On Linux an ignored `SIGCHLD` survives `execve`, so `signal 17 IGN;
  exec server` gives the server automatic reaping. As PID 1 in a
  container, that also reaps orphaned grandchildren. This is the one real
  use, and it is fragile. The server's own waits then fail with `ECHILD`,
  which breaks `system(3)`, `popen` and most supervisors; sash itself
  resets an inherited ignored `SIGCHLD` at startup for that reason.
  `tini`, `dumb-init` and `docker run --init` are the conventional
  answers.

## Options

- Refuse `signal 17 IGN` at compile time, as a new code or within SB4061.
  Recommended.
- Defer the disposition. Record it, keep sash's own waits working, and
  install `SIG_IGN` only immediately before a process-replacing `exec`.
  This keeps the PID-1 case without breaking the program.
- Keep it legal, and have the `wait` diagnostic name `ECHILD`.
