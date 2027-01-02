title: "One order for every redirect"
date: 2027-01-02

# One order for every redirect

Item #10 of journal 748's release-candidate list is
[q-stage-capture-redirect-order](../tasks/q-stage-capture-redirect-order.md).
DG ruled on 2026-11-07 ("go with arguments first"), and DD86 rule 10 holds
the rule. After my overview I asked one question: retire the
`stage_redirects` IR fact, which the change makes constant, or keep it as a
constant. DG answered "retire it; proceed".

## The rule

A command evaluates and retains its arguments. It then takes each attached
redirect in source order, evaluating the target and applying it, and stops
at the first failure. Only then does the command run. Nothing is rolled
back. A pipeline stage does all of this in its own child, after plumbing.
External, builtin and function commands, readers and a capture's producer
all follow this order.

## What was wrong

I probed in native and C; the two agreed on every probe.
1. A standalone external or builtin opened its redirects in the parent
   before building its argv. So a fatal argument such as `$((1/z))`
   truncated the target anyway. Function calls already kept it.
2. A plain scalar target was read before the arguments ran. In
   `/bin/echo "$(a)" > "${x:?m}"`, where `a` changes `x`, the output went to
   the old file.
3. Attached redirects were not applied one at a time. In
   `cmd > first.out 2> "${y:?unset}"`, the abort came before `first.out`
   was created.
4. A stage with a plain target applied its redirects before its arguments.
   stgarg.33-35 pinned that order.

The scoped route, which a capture-bearing target already took, was correct
on all four counts. It also had the same failure surface as the attached
route in every context I compared: a statement abort, `if`, `||`, `&&`,
`-`, `if !`, `while`, `return cmd`, both `exec` forms, jobs, `readline`,
`read`, `echo`, `:`, `write` and stages. So only the order needed to change.

## The change

- **Transform.** `lower_redirected_stmt` always parks a statement's
  redirects in `pending_redirect_scope`, and each command handler opens
  that scope after its arguments are retained. A stage lowers as a
  compound child through `lower_stage_child`, which takes the same route.
  A scope left parked without a diagnostic is an ICE, because validation
  admits a redirect only on a head that takes the scope. The early target
  spill, `attach_redirects_to_last_inst`, `body_calls_user_function`,
  `prepare_stage_redirects` and `redirect_targets_execute` are gone.
- **SSA.** Redirects now exist only on `RedirectPush`, so I narrowed the
  types. `Command` has no `redirects` field, `ReadLine` and `ReadArray` have
  neither `redirects` nor `checked`, and a pipeline stage is a pair.
  `StageRedirects`, `record_stage_redirects`, `condition_inst_index` and
  `redirect_failure_handled` are deleted.
- **Backends.** Native and C lost their attached-redirect emitters and
  their `in_condition` state. Condition position is now only the
  transform's `checked` flag, so neither backend scans for the condition's
  instruction anymore.
  - `exec` with redirects alone stays on its permanent route
    (`KeepAndBindOnSuccess`), so `exec 2> f` still rebinds sash's
    diagnostics (DD#120).
  - A scope saves descriptors with `F_DUPFD_CLOEXEC`, so `exec cmd > f`
    leaks nothing into the new image.
- **Census.** `output_taint.rs` walks a redirected statement's operands
  first, and walks a stage as a statement in its child. The `Evaluation`
  enum, with its `Stage` variant, is gone.
- **IR v16.** `stage_redirects` is retired (`docs/IR.md`). Standalone
  commands' observations now include `redirect_push`/`redirect_pop`, which
  is not a schema change.

Fork counts under strace were identical before and after for eight
programs. The diff removes about 1020 lines net from `sash/src`.

A stage's target is now evaluated in the child, so its failure is reported
twice. A `${y:?unset}` target aborts the child with `unset`, and the
parent then reports `/bin/echo: command failed (exit 1)`. That follows
from the ruling's "in its child".

## My choices, for veto

- **Narrowing instead of a parallel path.** After the change, nothing can
  attach a redirect to a command, so I deleted the route and its types
  rather than keep a dead alternative. Six unit tests went with the
  deleted code:
  - four of `attach_redirects_to_last_inst`, two of them ICEs;
  - one of `body_calls_user_function`;
  - lib.rs's stage-timing test.

  One new ICE test pins the parked-scope invariant, so sash has 320 units
  where journal 757 had 325.
- **A stage's redirect failure is silent under `-`, a condition or a
  consumed status.** `push_pipeline_stage` lowers the child checked only
  when the pipeline is checked and the stage carries no `-`
  (stmt_handlers.rs:1288). The plain-target form already behaved this way,
  and p518.4, .5, .6, .8, .9, .12 and .14 and fillmig.16 pin it. The
  capture-target form used to print the open error despite `-`. It is now
  silent, like the plain form.

## Specs

- **`spec/pipe_functions.sh`**, `plan` 247 → 250.
  - Retired stgarg.33-35, the old stage order.
  - Added stgarg.38-40 as their successors:
    - 38, 39: a capture among a command stage's or a function stage's
      arguments reads the stage's stdin (the harness's `/dev/null`), not
      its `<` file.
    - 40: a command stage's `2>` no longer covers its capture's stderr.
  - stgarg.36, the same for a statement, is unchanged.
  - Added stgarg.41-43:
    - 41: a stage reads its target after its arguments ran, in its child.
    - 42: an argument's failure comes before the stage opens its target.
    - 43: redirects open in order, each target evaluated beneath the
      earlier ones, and what opened stays when a later one fails.
  - Retired pread.70, which pinned SB4079 (nothing reads the stage's pipe)
    under the old order. Added pread.83: that program compiles, and its
    capture reads the pipe into `f`, as pread.66's statement does.
  - pread.71 keeps its two SB5100s (attest outside its shared producer).
    The census now reaches them in statement order only, so the brief's
    "exact" holds; only the comment changed.
- **`spec/commands.sh`**, `plan` 235 → 243. rarg.10-17 cover the same
  order for standalone commands:
  - 10-12: a target read after the arguments, for an external, a builtin
    and a function call;
  - 13-14: an argument's failure before the open, a `${u:?}` under an
    external and an arithmetic one under a builtin;
  - 15: in-order opens with no rollback;
  - 16-17: a capture's producer, with `--no-taint`.
- **`spec/taint.sh`**: dispose.15's comment now says the runtime reads the
  target in the analysed order. Its SB5114 (write over an undisposed
  acquisition) stands.

Fifteen new ids in dual-mode files give 30 first-ever rows. The four
retirements give 8.

## Controls

- **Before-binary.** On the pre-change compiler, in both modes, exactly
  stgarg.38-43, pread.83 and rarg.10-17 are red.
- **Reversion A** (the stage child ignores the stage's `-`) reddened
  p518.8, p518.9, fillmig.16 and a draft stgarg.44.
- **Reversion B** (the stage child always checked) also reddened p518.4,
  .5, .6, .12 and .14 and a draft stgarg.45.
- p518.8 and p518.12 already pin the drafts' claims, so I dropped
  stgarg.44 and stgarg.45 as rivals. The source was restored and rebuilt
  afterwards.
- **Gate 1 failed.** `NEW=30 RETIRED=8 FLIPS=0 mk gate`, rows
  9171463-9187450. New ids, retirements and ghosts all matched, but 35
  checks failed, all in jir.*, irregex.*, cap.95, nb.2 and nb.31. The cause
  was my miss: `spec/ir-json.py:26` still asserted `ir_version == 15`,
  and `docs/IR.md`'s envelope table still said 15. I had bumped the version
  everywhere else. I fixed both, and a repository-wide search found no
  other stale check.
- **Gate 2 passed.** `NEW=0 RETIRED=0 FLIPS=35 mk gate`, rows
  9187451-9203438: 15988 checks (8229 native, 7759 C) and no failures.
  The 24 C skips are unchanged. All 35 flips are the gate-1 failures
  recovering. Units passed 320, 34 and 36.

## sash-cpp

The C++ consumer already applied DG's order, and it had only validated
the fact. So the move to v16 deleted code:
- `WIRE_VERSION` is 16.
- The `stage_redirects` records and their validation are removed.
- `consumer.py` loses the fact's eight mutation cases. Its one unrelated
  refusal, `nonliteral-default-operand`, stays as the case
  `default-operand`.
- `generated.py` loses `NATIVE_FILES`. Its five native-only expectations
  now match C++ natively: redirect-argument-order, redirect-partial-order,
  pipeline-redirect-before-arguments, pipeline-redirect-builtin-arguments
  and exec-argument-order.

`mk -p 1 slice-test` passed:
- fmt and clippy are clean;
- 106 runtime checks, 244 native shared-contract cases, 4 regex validator
  cases and 245 generated C++ cases, as in journal 757;
- 305 consumer cases, 313 less the eight mutations.

The current-main inventory (`notes/tasks/cpp-current-main-inventory.json`)
now says the order landed natively and JSON16 retired the rows, in both
its redirect rule and its fd entry. Its evidence cites this journal
instead of the deleted `StageRedirects` and `prepare_stage_redirects`.

## sash-trace

`IR_VERSION` is 16. `mk -p 1 corpus` exported 3900 programs, 154 of them
needing options; journal 756 had 3884 and 152. `mk -p 1 test` passed:
- roundtrip: 3900 ok;
- compile: 3894 ok and 6 allowed;
- execute: 3816 ok, 78 nondeterministic and 6 allowed.

The eleven new exportable programs all execute. None of the
nondeterministic ones involves a redirect or a stage: they depend on cwd,
HOME, clocks or globs.

## Found on the way

- **The condition classifier's `PipelineFinish` arm is reachable.**
  [q-condition-classifier-pipelinefinish](../tasks/q-condition-classifier-pipelinefinish.md)
  recommends `unreachable!()`, on the argument that no finish reaches the
  scan. Two per-instruction callers classify every live instruction after
  the finishes exist: `regex_proof.rs:609` (since ebdf18bf) and
  `ssa_taint.rs:560` (since d518b2f1).
  - With the arm panicking,
    `/bin/printf "y\n" | while readline b; do …; done` was an ICE, through
    `regex_proof` and with or without taint checking.
  - With the arm logging, a reader after an ERR attempt also reached it
    through `ssa_taint`. `echo hi` did not reach it.
  - `ssa.rs` was restored byte-for-byte, and the rebuilt binary was
    identical to the pre-probe one.
  - The task has a dated note and a new FLAG for DG.
  - DD55's related sentence says a finish "cannot reach the scan", which is
    narrower, so it stands.
- **AGENTS.md is stale on `notes-exp/`.** It lists `notes-exp/` as
  holding the C++ experiment records. The directory is gone, and
  sash-cpp/AGENTS.md:3-4 says those records share `notes/`. Recorded here
  only.

## Tasks

- The brief is closed as pushed, with its evidence.
- The notes that called this order pending now cite this journal:
  - bug-return-exec-redirect-setup-aborts;
  - recoverable-file-failures;
  - bug-quoted-int-cell-redirect-target;
  - batch-531-findings;
  - bug-echo-partial-line-before-abort;
  - bug-redirect-target-index-capture-ice;
  - rule9-disposal-precision-followups;
  - cpp-process-reader-emission;
  - q-capture-hoisting-order;
  - gate-negative-control.

## Docs

- DD86: the "Implementation is pending" paragraph is struck, and its
  replacement says where the order now lives.
- DD55: the timing rule's pending note is struck. The `condition_inst_index`
  passage now says no backend scans for the condition's instruction.
- DD122: rule 8 drops the "taken both ways" clause, which is struck in the
  stage-arguments section and in the AI-choice bullet. The stgarg.33/34
  mention is annotated.
- DD128: the arguments-first residual is struck, so its analysis is now
  exact.
- DD140.16: native has landed, and JSON16 retired the stage timing rows.
- DD104: the current format is version 16.
- `docs/GUIDE.md`: every attached redirect follows the order.
- `docs/IR.md`: the version-16 history, title and envelope row.
- JSON16 is relabelled in README.md, sash-trace/README.md, AGENTS.md,
  status.md and sash-cpp's AGENTS.md, README.md and transpiler/README.md.
