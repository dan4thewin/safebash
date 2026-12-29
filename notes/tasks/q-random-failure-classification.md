title: "How should `random` classify a failed draw?"
status: open
priority: P3
kind: question
component: [sash-rt, sash]
rc: decide
depends: []
gates:
  - "DG decides the classification, including whether a preemptive check moves the failure to startup"
  - "DD130 records the ruling, and native/C specs pin it"

## Question

DG (2026-12-27) moved `random`'s failure classification to the backlog for
further discussion, and asked to consider a preemptive check. Journal 744
made every failed draw fatal; no DD rule records that yet. This was FLAG 3
of `runtime-failure-classification`.

## Current behaviour

`sash_random` draws eight bytes with `getrandom(2)` and no flags, so it
blocks until the kernel pool is initialised and never sees `EAGAIN`.
`fill_random` retries `EINTR`. Any other cause is a fatal fault,
`random: getrandom: <cause>`: the result has a single channel, and no
number can stand for failure.

As I read the kernel interface, a real program can meet only `ENOSYS`
(kernels before 3.17, or a seccomp filter) and `EPERM` (a seccomp filter).
`EFAULT` and `EINVAL` cannot arise from the runtime's own buffer and empty
flags. `mkdtemp` shares `fill_random`; there a failed draw is a contained
attempt with status (DD130, DD135).

## Options

- Keep the fatal fault and record it in DD130.
- A preemptive check: in a program that uses `random`, probe `getrandom`
  once at startup, with `GRND_NONBLOCK` so early boot does not block it,
  and refuse to start when it is unavailable. After a successful probe
  only `EINTR` remains, and that is retried, so a draw can no longer fail
  partway through a run. The costs are a syscall at startup, and a refusal
  even when no `random` is reached. Whether `mkdtemp` shares the probe is
  part of the choice.
- Fall back to `/dev/urandom` on `ENOSYS`. This adds a path and a
  descriptor dependency, and fails in a chroot without `/dev`.
