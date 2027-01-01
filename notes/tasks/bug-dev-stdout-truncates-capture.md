title: "Bug: reopening `/dev/stdout` inside an in-process capture truncates what the capture holds"
status: done
outcome: wontfix
priority: P2
kind: bug
component: [sash-rt, sash, sash-cpp]
rc: blocker
depends: []
gates:
  - "a command that reopens an in-process capture's fd 1 by path (`/dev/stdout`, `/dev/fd/1`, `/proc/self/fd/1`) no longer destroys or corrupts text already captured (t1, t4, t6, t8): the text is collected as bash collects it, or the reopen fails visibly, as DG rules (see the fork), in native and C"
  - "`>>/dev/stdout` (t2) and a simple external capture (t7) keep their answers"
  - "specs pin each answer"

## DG's ruling, 2027-01-01

> I'm satisfied that SB5119 addresses the unintentional case; fd dups and special devices are out of scope

So this is closed as `wontfix`, the runtime is unchanged, and DD139
rule 8 records the scope. By the AI's reading, "special devices" covers
all three spellings probed: `/dev/stdout`, `/dev/fd/1` and
`/proc/self/fd/1`. The probes and the fork below are kept as the record.

## What

An in-process capture points fd 1 at a fresh memfd and reads it when the
producer returns (`sash_capture_start`, sash-rt/src/lib.rs). A memfd is an
ordinary file, so reopening it by path with `O_TRUNC` truncates it. What
the capture already holds is lost. A later write through the original
fd 1 keeps its old offset and leaves a run of NUL bytes before it. A pipe,
which bash uses, cannot be truncated.

Probes, 2027-01-01, on the SB5119 working tree. Native and C agree on every
row. `x` is printed as `[${x:!}]`, with a space for each newline and `\0`
for a NUL byte:

| program: `f` runs…, then `x=$(f)` | sash | bash |
|---|---|---|
| t1 `echo early`, `/bin/echo late >/dev/stdout` | `[late]` | `[early late]` |
| t2 t1 with `>>/dev/stdout` | `[early late]` | the same |
| t4 t1, then `echo after` | `[late \0after]` | `[early late after]` |
| t5 t1 with the builtin `echo late >/dev/stdout` | `[late]` | `[early late]` |
| t6 `echo early`, `/bin/echo hi \| /usr/bin/tee /dev/stdout` | `[hi \0\0\0hi]` | `[early hi hi]` |
| t8 t1 with `>/proc/self/fd/1` | `[late]` | `[early late]` |
| t7 `x=$(/bin/sh -c 'echo early; echo late >/dev/stdout')` | `[early late]` | the same |

t7 is a simple external capture, which reads a pipe (GUIDE, capture
transport). A job that reopens the capture can also truncate it after the
function returns
([bug-sb5119-misses-aliased-capture-descriptors](bug-sb5119-misses-aliased-capture-descriptors.md),
a4). sash-cpp's Linux capture storage is also a memfd
(sash-cpp/src/platform_linux.cpp), so, by the AI's reading, the same
defect applies there. That is not measured.

## The fork (FLAG for DG)

1. **Capture through a pipe that a forked reader drains**, so a reopen
   opens the pipe, as in bash. This is the transport DG declined for
   [bug-capture-loses-unwaited-job-text](bug-capture-loses-unwaited-job-text.md).
   The runtime's comment explains why the in-process body cannot drain its
   own pipe. It costs a fork per capture, and it would also collect a job's
   text.
2. **Seal the memfd against shrinking** (`MFD_ALLOW_SEALING`,
   `F_SEAL_SHRINK`). By fcntl(2), an `O_TRUNC` open then fails with EPERM,
   so t1, t5, t6 and t8 fail visibly instead of corrupting the text. It
   does not give bash's answer. A reopen without `O_TRUNC`, such as
   `dd conv=notrunc of=/dev/stdout`, still writes over the text from
   offset 0.
3. **Refuse the path spellings** in functions an in-process capture
   reaches. This cannot see an external command that opens one by
   argument, as in t6.

The AI recommends 2. It is small, and it follows DG's job ruling, which,
as the AI reads it, preferred a loud refusal to a new transport. 1 is the
way to bash's answer.

## Placement

`blocker`: `tee /dev/stdout` in a captured function is a plausible
program, and the loss is silent, with NUL bytes in the result. This
placement is the AI's.
