title: "C++: exec a single external background job directly, as native does"
status: open
priority: P3
kind: component
component: [sash-cpp]
rc: post
depends: []
gates:
  - "A generated job that is one external command, possibly marked or redirected, execs it in the job's child: $!/getcpid name that command and a successful exec adds no completion diagnostic"
  - "Arguments and attached redirects still evaluate in the child before exec, with their established failure reports; function, builtin, pipeline and list jobs keep their wrapper"
  - "generated.py's job-pids marked-command C++ override is deleted and mk -p 1 slice-test passes with fresh BUILD and CORPUS"
  - "transpiler/README.md, README.md and AGENTS.md in sash-cpp describe the delivered job contract, including how the consumer treats an edited-IR exec cmd & job"

# Direct external jobs in C++

Native landed DD55's direct-exec default and SB4086 (redundant `exec`
before a background job) in journal 757, from
[background-external-direct-exec](background-external-direct-exec.md).
DG accepted C++ parity as this separate follow-up.

## Native contract

`direct_job_command` (`sash/src/transform/statements.rs`) classifies the
job's statement. A `-` mark or redirect is looked through; a command
counts when `command_target` resolves it as external against the functions
defined so far. Everything else keeps the wrapper, including a function
job whose body inlines to one external command. The child evaluates the
arguments and redirects, then execs. `$!` is the command's PID; a nonzero
exit has no sash completion report; exec-startup errno diagnostics remain.
Spec ids 55.211-55.220 pin it.

The IR's source structure is unchanged. Only the native-lowering command
observation for the job now reads `exec`, with no `exec_targets` row
(docs/IR.md). Native observations are not translation inputs, so the
consumer must classify from source structure.

## Current C++ state

C++ still runs such a job under a wrapper child, so `$!` names the wrapper
and an unmarked failure is reported. sash-cpp's transpiler/README.md,
README.md and AGENTS.md say so; update them when this lands.

The slice corpus was adjusted in journal 757 to stay meaningful meanwhile:

- `job-pids.sb` line 1 (`- /bin/sh … &`, files `marked-command` and
  `marked-owner`) pins the new contract. Native expects equal PIDs; an
  inline override in `execute` expects C++ to differ. Delete the override.
- The other three jobs replace their child in both backends, so the direct
  and inherited-`$!` checks stay live. Lines 8 and 20 use the legal list
  form `/bin/true && exec … &`. Line 21 reads `$!` as an argument, which the
  list form would refuse (SB5094, after `/bin/true`), so it calls
  `report_inherited`, a function that execs. All three may return to plain
  single-command jobs once C++ matches.
- `job-resolved-exec.sb` uses the same list form for its resolved target.

Also check whether the C++ wrapper holds a displaced descriptor open, as
native's did ([bug-job-redirect-holds-displaced-descriptor](bug-job-redirect-holds-displaced-descriptor.md)).
