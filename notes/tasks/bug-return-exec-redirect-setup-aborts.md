title: "BUG: forwarded exec redirect setup aborts instead of returning its status"
status: open
priority: P2
kind: bug
depends: []
gates:
  - "return exec PROGRAM with a recoverable attached-redirect failure returns that failure to its caller without executing PROGRAM"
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
and the separately owned [arguments-first repair](q-stage-capture-redirect-order.md).
