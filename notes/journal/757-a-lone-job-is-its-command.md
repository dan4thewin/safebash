title: "A lone job is its command"
date: 2027-01-01

# A lone job is its command

Item #9 of journal 748's release-candidate list is
[background-external-direct-exec](../tasks/background-external-direct-exec.md).
After my overview, DG asked:

> why isn't this as simple as changing a fork+exec into just exec?

I agreed that it essentially is. I put four points to him, and he replied
"proceed":
1. The new parse code is SB4086.
2. The refusal lives in the parser and pre-empts SB5118 and SB5119.
3. cap.104 is retired and replaced under fresh ids.
4. sash-cpp parity becomes a follow-up task.

## The rule

- **A job that is one external command execs it in the job's child.** This
  holds whether the command is `-`-marked, redirected, or neither.
  - `$!` is the command, `wait` reaps it, and `$(waitstatus)` is its status.
  - The wrapper's "command failed (exit N)" report is gone. As for any job
    (DD126), the parent reports nothing for a nonzero status.
  - Arguments and redirects are still evaluated in the child before the
    exec. A redirect failure's report and status are unchanged.
- **SB4086** (redundant exec before a job) refuses an `exec` that is a
  job's whole command, with or without taint checking. It is located at
  the `exec`. The parser cannot classify names, so `exec echo hi &` and
  `exec f &` are refused too.
- **Still legal:** a list's `exec` (`a && exec cmd &`), which replaces the
  child that ran `a`, and an `exec` inside a function job
  (`fn r { exec cmd }; r &`).
- **Still wrapped:** function, builtin (`echo`), list and pipeline jobs.
- The runtime and codegen are unchanged.

## The message

> `exec` is redundant before a background job — the job's child already
> execs a single command, so `$!` is that command; drop the `exec` and keep
> the `&` (`cmd &`)

The advice keeps the `&`, since dropping it instead would replace the
program. The wording is mine, reported here.

## My choices

These are reversible, and reported for veto:
- **The transform classifies the job by its source node.**
  `direct_job_command` (`sash/src/transform/statements.rs`) looks through a
  mark or redirect, then asks `command_target` about the name, against the
  functions defined so far. That is how `handle_function_call_or_command`
  dispatches the same name. A function job keeps its wrapper and its
  checked body even when its body inlines to one command (55.217).
- **The child reuses source `exec`'s SSA.** `lower_background` sets
  `VersionState::direct_job` to the command's `NodeId`.
  `emit_external_command` takes the flag before it lowers any operand, then
  emits `emit_prepared_command("exec", …)` with the resolved path in
  argv[0]. Taking it first means a job in a function that an argument's
  capture calls starts from `None`. Two ICEs assert the flag's lifetime:
  - no job starts while a direct exec is pending;
  - the job's lowering reached `emit_external_command`.

  The take is its own helper, `take_direct_job`. Inline, it put
  `emit_external_command` at cc 6 / cog 5. The pre-commit complexity gate
  refused that, because cog 5 is above three times the mean cognitive
  complexity (about 4.05). The helper brings the function back under the
  bar. It changes no behaviour: six probe programs emitted byte-identical C
  before and after the extraction, and the gate was rerun.
- **The parser judges the whole job only.** `background_fault` now carries
  `direct`, which holds while the statement is the whole job, through its
  marks and redirects. A list operand or a pipeline stage is only part of
  one. `command_background_fault` raises SB4086 only for a direct `exec`
  that has a command. Being a parse error, SB4086 comes before the
  structural batch. So in a function that a capture reaches, a lone
  `exec PROGRAM &` draws SB4086 alone, while a list job's `exec` there
  still draws SB5118 and SB5119 (cap.116).
- **emit-ir.** The IR's source structure and `operations` are unchanged.
  Compared with the pre-change binary, a direct job's child now has a
  `command` observation naming `exec`, not `/bin/echo`. `exec_targets` is
  empty in both, since no source `exec` exists. docs/IR.md says so.
- **A unit fixture.** `EXEC_TARGETS_SOURCE` in `sash/src/lib.rs` had
  `exec /bin/echo direct &`. It is now `/bin/true && exec /bin/echo direct &`,
  so it keeps a source `exec` with a resolved target.

## Probes

- **Handlers.** I ran a vanishing external job in a program that defines
  EXIT and ERR. Only the child's errno is printed. `$(waitstatus)`
  receives 127 for `$!`, the parent runs EXIT once, and the program exits 0.
  Neither handler runs in the child. Base also printed the wrapper's
  "command failed (exit 127)" (55.16).
- **Redirect failure.** A direct job's redirect failure reports and exits
  as before.
- **sash-convert** passes `exec cmd &` through unchanged, so sash refuses
  the converted program with SB4086 and its advice. I judged that not a
  bug, since the refusal names the fix; it is reported here for veto.
- **Tour.** `docs/tour/tour.md`'s `sleep 0.1 &` is a direct job now, with
  the same output. `target/tour/check` passed 75 snippets with no
  mismatch.

## Specs

- **`spec/errors.sh`**, `plan` 903 → 911.
  - Retired: 55.16 (a vanished command's two reports, the errno and the
    wrapper's) and 55.128 (`exec cmd &` legal).
  - 55.211: a vanished command's child reports the exec errno and exits
    127, which `$(waitstatus)` receives for `$!`.
  - 55.212: a nonzero exit is the job's own status, reaped by a wait for
    any job. Nothing is reported but what the command wrote.
  - 55.213: `$!` is the command. It is the pid the command reports for
    itself, and a `kill` of `$!` ends the command (status 143).
  - 55.214: one fork per direct job. The trace's only completed clone is
    the child that execs `/bin/echo`.
  - 55.215: a reader of a function's output sees its end when the function
    returns, through `f | /bin/cat` and `$(exec f)`, though the function's
    redirected job still runs. 55.216 is the same for the program's own
    reader.
  - 55.217: control. A function job keeps its wrapper.
  - 55.218: SB4086 as the only error, with and without taint checking.
    The cases are plain, with arguments and redirects, under a `-`, in a
    function body, and before a builtin's or a function's name.
  - 55.219: control. A list's `exec`, and a function job's `exec` with and
    without a command before it.
  - 55.220: arguments, redirects and a `-` mark. One redirect target's
    subscript runs an integer function with a job of its own.
- **`spec/misc.sh`**, `plan` 228 → 229.
  - cap.115 replaces cap.104. It keeps cap.104's SB5118 cases. cap.104's
    redirected `exec CMD &` case is SB4086 now, so an integer function's
    list `exec` takes its place: that `exec` is still reached (SB5118).
  - cap.116 is new. A lone `exec CMD &` in a captured function, redirected
    or not, is SB4086 alone. A list's `exec` there draws both SB5118 and
    SB5119.
- **`spec/exec.sh`**, `plan` 78. ex.64 replaces ex.58; its job's `exec` is a
  list's.
- **`spec/commands.sh`**, `plan` 236 → 235. bgfork.4 pinned an `exec` job's
  one fork and is retired. bgfork.1's command job is that one fork now.

## Controls

- **Negative control.** On the pre-change binary, 8 of the 10 new 55.x
  specs are red. The other two, 55.217 and 55.219, are controls of
  unchanged forms.
- **Reversion stubs.**
  - Stub A disabled the direct classification. It turned 55.211-55.216 and
    55.220 red in both modes.
  - Stub B never raised SB4086. It turned 55.218 and cap.116 red in both
    modes.
  - The sources were restored and rebuilt after each.
- **Gate.** `NEW=26 RETIRED=10 FLIPS=0 mk gate` passed at rows
  9139531-9155496: 15966 checks, 8218 native and 7748 C.
  - 15942 passed and 24 C checks were skipped, as before.
  - The 26 first-ever ids are the 13 new ids in both modes.
  - The 10 retirements are 55.16, 55.128, bgfork.4, cap.104 and ex.58 in
    both modes.
  - There were no flips, failures or ghosts.
  - Units passed 325, 34 and 36.
- **Gate rerun after the extraction.** `NEW=0 RETIRED=0 FLIPS=0 mk gate`
  passed at rows 9155497-9171462, with the same 15966 checks and 24 C skips.
  It found no new ids, retirements, flips, failures or ghosts. Units passed
  325, 34 and 36.

## sash-cpp

`mk -p 1 slice-test` compiles `sash-cpp/tests/generated/*.sb` with the live
`sash`, runs them natively, then replays them as C++. It took four runs:
1. SB4086 refused the fixtures' `exec … &` jobs in `job-pids.sb` and
   `job-resolved-exec.sb`. I rewrote them in the list form.
2. Native failed `job-pids`: "wrong PID relationship for
   wrapper-command/wrapper-owner". Line 1's marked single job is now
   direct, so `$!` equals the command's pid.
3. My list-form rewrite of line 17 put its `$!` argument after
   `/bin/true`, which SB5094 refuses. DD126 rule 4 makes `$!` readable
   only in the statement right after the job, and inside the list that
   statement is `/bin/true`. It was my fixture's fault.
4. Green. fmt and clippy are clean, and there are 106 runtime checks, 244
   native shared-contract cases, 313 consumer cases, 4 regex validator
   cases and 245 generated C++ cases, as in journal 756.

**Why not leave C++ red until parity.** `execute` stops at the first failed
`require`, so a red C++ `job-pids` would mask every later C++ case. An
unmarked failing plain job would also fail the C++ stderr check, since the
C++ wrapper still reports it. So `job-pids.sb` now pins both backends:
- Line 1 stays a marked single external job, with files renamed
  `marked-command` and `marked-owner`. Native expects equal pids. An inline
  override in `generated.py`'s `execute` expects C++ to differ, naming its
  repair owner.
- Lines 8 and 20 use the list form `/bin/true && exec … &`. Line 21 calls
  `report_inherited`, a function that execs, so its `$!` argument stays
  in the job's own statement. All three replace the job's child in both
  backends, so the direct-exec and inherited-`$!` checks stay live.
- `job-resolved-exec.sb`'s line 1 uses the list form.

The other job fixtures need no change. `jobs.sb` has four `/usr/bin/true &`
jobs whose results do not depend on the wrapper.
`job-argument-failure.sb`'s single job still reports "division by zero" in
the child, before the exec.

[cpp-direct-external-job-exec](../tasks/cpp-direct-external-job-exec.md)
(`rc: post`) owns C++ parity: delete the override, exec a lone external job
directly, and decide how the consumer treats an edited-IR `exec cmd &`.
The three sash-cpp documents that called the native change pending now say
that C++ still wraps and name that task. On main, sash-cpp's records live
in `notes/` (sash-cpp/AGENTS.md:4), so the task is there.

The two failed runs' directories were first outside the ignored `build/`;
they are now under it.

## Tasks

- The brief is done; its Done section lists the evidence and the handler
  probe.
- [bug-job-redirect-holds-displaced-descriptor](../tasks/bug-job-redirect-holds-displaced-descriptor.md)
  stays open. An external job no longer holds the displaced descriptor,
  since its exec closes the save (55.215, 55.216). A function, list or
  pipeline job still does, and DG's ruling on its fork is still open.
- [bug-parse-error-in-block-cascades-sb4072](../tasks/bug-parse-error-in-block-cascades-sb4072.md)
  gains rows d1-d5. Like the errors it already lists, SB4086 cascades to
  SB4072 at a multi-line body's `}`. 55.218 uses one-line bodies.
- The new parity task above.

## Docs

- DD55: rule 8's SB4086 sentence, and the pending notes struck and
  replaced by "implemented together (journal 757)".
- DD126 and DD70: their pending notes struck.
- DD139: rule 7's list-`exec` wording, the cap id chain (cap.104 →
  cap.115), and cap.116.
- docs/IR.md: the direct job's `exec` observation.
- sash-cpp's AGENTS.md, README.md and transpiler/README.md, as above.
- docs/SPEC-outline.md 19.6 already stated the rule.
