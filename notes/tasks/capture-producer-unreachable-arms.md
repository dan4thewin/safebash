title: "Retire the capture-only paths that DD139's enforcement left unreachable"
status: open
priority: P4
kind: cleanup
component: [sash]
rc: post
depends: []
gates:
  - "`stmt_can_write_capture` no longer answers for a statement kind that cannot reach it from a capture: its parameter is narrowed, or each remaining arm is justified in writing under AGENTS.md's cold-arm and orthogonality rules"
  - "`taint_capture_body` no longer merges `frame.returns`, which no producer can fill"
  - "no spec changes, and the predicted gate passes with zero flips"

# Capture-only paths that one producer made unreachable

[Journal 716](../journal/716-one-producer-enforced.md) enforced
[DD139](../decisions/DD139-capture-single-producer.md). `capture::check`
refuses every capture that is not one producer with SB5113, before
validation, and the anonymous-body machinery was deleted. Two smaller
remnants were left for a separate change, so that the enforcement diff did
not mix behaviour with dead-code removal.

## `stmt_can_write_capture` (validate.rs)

SB4075's writer check, `check_capture_has_writer`, asks this function whether
a capture's producer can still write the capture. After
`Statement::stage_body_and_redirects` peels its `-`, `!` and redirects, a
producer is a `Command`, or a `Pipeline` whose last stage is a command. (That
shared peel replaced the private `peel_capture_wrappers`, and the three
wrapper arms became `unreachable!`, in
[journal 720](../journal/720-one-peel-three-views.md). The old peel never
looked through `!`, though the comment on those arms said it did, so the
`Negated` arm's `true` let `$(a | ! b >f)` escape SB4075.) The arms for
`If`, `While`, `CFor`, `For`, `Case`, `Group`, `List`, `ReturnProducer`,
`Assignment`, `Declaration`, `Function` and `ArithTest` answer `true` for
statements that never get there:
- SB5113 refuses each of them as a capture's statement.
- As a pipeline's last stage inside a capture, a `while` is SB5113
  (`$(/bin/echo x | while readline q { … })`, 1:23), and a group or an `if`
  is SB4022 at the same place.

AGENTS.md's rules narrow the choice:
- An ICE there would re-ask SB5113's question about the same `StmtKind`, so
  it would be a duplicate backstop, not an orthogonal one.
- An arm that answers for a rejected spelling documents it as supported (DG,
  2026-10-06).
- The match is total on purpose, so a wildcard is not an option.

That points to narrowing the parameter to what a producer can hold, or
justifying each kept arm in writing.

## `taint_capture_body` (validate.rs)

It ends with `tainted.extend(frame.returns.take())`. `record_exit` is the
only writer of a frame's `returns` and `returned`, and it runs only for
`return` (`taint_call`) and for return producers (`taint_return_producer`
and `taint_redirected_call`). SB5113 refuses both inside a capture, so a
producer's frame never fills them. Self-tail `back_edges` and loop exits
(`break`, `continue`) are refused the same way.

The frame itself stays. It gives DD127's union, and because it is unnamed, a
call there to the enclosing function applies that function's summary.

## Not in scope

SB5098's `capture_in_predicate` stays live for every head that can still be
a producer. Only a refused builtin moved: `attest x [[ $(read q) == yes ]]`
drew SB5098 and two SB5020s, and now draws one SB5113 at the `read`.
