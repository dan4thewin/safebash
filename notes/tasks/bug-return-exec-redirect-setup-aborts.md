title: "BUG: forwarded external/exec redirect setup aborts instead of returning its status"
status: done
outcome: pushed
priority: P2
kind: bug
component: [sash]
depends: []
gates:
  - "return EXTERNAL and return exec PROGRAM with a recoverable attached-redirect failure return that failure to the caller without executing the command"
  - "DD74 composite forwarding and DD130 setup handling agree in native and C, without extending handling into operand or callee-body failures"
  - "actual replacement failures remain terminal: exec syscall errors use 127 and argv NUL failures use 1"
  - "temporary descriptors are restored, earlier file effects remain, later targets are not evaluated, and ERR is neither duplicated nor resumed"
  - "real-CLI native/C before and independent reversion controls pin the forwarding mechanism and preserve direct condition, negation and discard behavior"

## Reproducer

Found during the C++ process-replacement increment on integration baseline
`2cb383dd`, using its matching ordinary native compiler and runtime.

```sh
fn forward { return exec /bin/echo wrong >missing/file }
ERR { echo "ERR:$?"; exit 31 }
if forward { echo wrong } else { echo "forwarded:$?" }
```

With no `missing` directory, DD74's composite-return rule requires
`forwarded:1` and normal completion. The observed native program instead
enters ERR with status 1. A direct `if exec ... >missing/file` can handle
that same setup failure; this is not the terminal failure of `execve`.

`transform/statements.rs::lower_return_producer` installs
`ResultContext::Return` and unchecks the returned producer. Native
`codegen/entry.rs::emit_block_insts` nevertheless derives the descriptor
handling flag from `ssa::condition_inst_index`; `dispatch.rs::emit_exec`
uses that flag for its attached redirect guard. The return consumer is
therefore lost at that boundary. The C emitter shares the condition-index
classifier; its runtime behavior still needs an independent measurement.
Inspect the other forwarded redirected producers rather than introducing
an exec-name-specific exception to the result model.

DG directed: **"Keep the C++ behavior, backlog the native fix, and
continue."** C++ retains forwarding and its generated `exec-setup` assertion.
The corpus separately pins native's premature ERR output. This is a known
native defect, not an intentional language difference or a passed
common-contract comparison. No native repair is part of that increment.

The full fixture also pins ordered setup, negation, logical handling and
checked discard. Native stops before the latter operations; C++ must still
execute and assert them. Actual failed replacement remains terminal in both.

Evidence: session `50f05e21-e838-4197-bd58-4b355f8ff3c5`,
`files/cpp-process-replacement-after-2cb383dd/contract/`:
`draft-native-observations/results.json`, `cpp-forward.run` evidence
under that directory, and the reduced `forward-setup.sb`.
Coordinate with [recoverable file failures](recoverable-file-failures.md)
and the separately owned [arguments-first repair](q-stage-capture-redirect-order.md),
which landed in journal 758.

## Ordinary external forwarding: 2026-12-06 measurement

The redirected-result increment at integration baseline `6087d80e` measured
the same defect without `exec`: `return /bin/echo wrong >missing/file`
enters ERR with status 1 in both native and C, exiting 31 in the fixture,
instead of returning false/status 1 to its caller. Direct external and named
predicate conditions handle that failure normally, as does redirected
named-predicate forwarding. Discarded external and predicate setup remains
checked in both modes, separately owned by the broader file-recovery task.

These are fresh ordinary-external measurements, not a fresh C measurement
of the older exec example above. They reinforce the existing cross-producer
repair scope rather than an exec-only exception. C++ now implements the
ordinary forwarded form and asserts native's divergent outcome separately.
No native implementation or new language ruling is claimed.

Evidence: the same session's
`files/cpp-redirected-results-after-6087d80e/probes/results.json`, `setup.sb`
under `probes/`, and permanent
`sash-cpp/tests/generated/redirected-setup.sb` (`forward-external`).

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: `return exec /bin/echo wrong >missing/file` and `return
/bin/echo wrong >missing/file` still enter ERR ("missing/file: No such file or
directory", ERR:1, rc 31); the exec form is now also measured in C. The
controls (a direct `if exec …` prints `direct:1`; forwarding through a named
predicate prints `forwarded:1`) are unchanged.

## Resolution, journal 746

Fixed as part of DD130's shared rule rather than as a return-specific case.
An attached redirect's open failure is handled wherever the command's own
result is, and `return` is one such consumer.
`return /bin/echo wrong >missing/file` and `return exec …` now return
status 1 to the caller in native and C.

These specs pin each gate:

- 55.159–55.161: the forwarding forms, with an ERR handler that must not
  run, and with negation, `||` and `-`;
- 55.162: ordered setup through `return`, with descriptors restored;
- 55.167: an operand failure is not forwarded;
- 55.168 and 55.169: the terminal 127 and 1 outcomes.

The base binaries turn 55.159–55.162 red, and so does reverting the shared
predicate. 55.167–55.169 are guards, and they pass on both.

The C++ integration branch's generated corpus pins native's old ERR outcome,
in `exec-setup` and `redirected-setup.sb` (`forward-external`). Those native
comparisons become ordinary agreements when that branch next takes main.
