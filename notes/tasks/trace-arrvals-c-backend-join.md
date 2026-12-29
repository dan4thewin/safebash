title: Trace the `arrvals` path through the C backend's join
status: open
priority: P2
kind: cleanup
component: [sash]
rc: post
depends: []
gates:
  - "either a spec drives the `arrvals` arm of the C backend's parameter-expansion dispatch, or that arm is removed"
  - "the answer is a trace through the passes, not an inference from a green sweep"

# Is `arrvals` a second ghost in the C backend's join?

## The observation

Branch coverage at 2026-09-16 (journal 335):

```
emit_c.rs
4036|0|0|33     ← if operator == "arrjoin"
4036|0|1|0      ← else  { " " }
```

`arrjoin_separator` is called 33 times and the operator is `"arrjoin"` every
single time. But its one live caller is reached from

```rust
"arrvals" | "arrjoin" => emit_arr_values_joined(e, operator, &s_ptr, operand),
```

so on paper `"arrvals"` should arrive too. It never does.

## Why this is worth a trace and not a guess

This is the same shape as the `arrkeys` ghost closed in journal 335: a match arm
naming an operator that nothing delivers. But the conclusion there took two
attempts — the first static argument for deleting the sibling `DoubleQuoted`
arms was **wrong**, and only tracing to the parse-time SB4038 made it sound.

So the question here is not "can I delete the `arrvals` alternative" but **what
happens to `@a` in the C backend instead**. Plausible answers, none verified:

- a bare `@a` splat is lowered to multiple *arguments* rather than a joined
  string, so it never becomes a `ParamExpansion` in value position;
- it is rewritten to `arrjoin` upstream in the transform;
- it reaches a different `emit_c` path entirely.

The first is most likely — splat-into-command is argument expansion, and
`$(join a)` is the joined-string spelling, which is `arrjoin`. If so, `"arrvals"`
in that match is dead for a *structural* reason worth writing down, and the same
question should be asked of `codegen/value_handlers.rs`'s native join dispatch,
which lists `arrvals` alongside `arrjoin` in exactly the same way.

## Do not conclude from the sweep

`$(join a)` and `@a` are both well specced and the sweep is green, which is
precisely why this needs a trace: green says the live paths work, not that the
dead ones are dead. See journal 334.

## Found

2026-09-16, while purging the `arrkeys` ghost. Reported rather than acted on —
the session had already spent its careful-verification budget on `arrkeys`, and
guessing at the end of a session is how the first `DoubleQuoted` argument went
wrong.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: neither gate is met. The C join dispatch still names
the arrvals alternative (emit_c.rs:3236; arrjoin_separator 4876), and so does
native (codegen/value_handlers.rs:35; intern_join_separator 89-97). Journal
522 found the default-space branch cold under the CLI, kept it and pinned it
with the direct unit test
the_arrvals_backend_contract_emits_a_space_separated_join (emit_c.rs:5372),
rather than a spec or removal; no pass-by-pass trace is recorded.

Probes: a bare `@a` parses to arrvals (parse/expr.rs:250) and is refused in
every scalar position. `str x=@a` and `[[ @a == x ]]` give SB5025; `echo @a`
and `echo @{a:!}` give SB5030; `cd @a` and `$(toupper @a)` give SB5070. In
argument position it lowers as a splat, which supports the first hypothesis.

FLAG for DG: journal 522 kept the arms as a unit-tested "backend contract";
does this gate still stand? AGENTS.md "Cold arms" and DG's 2026-10-06 rule
against unreachable arms for rejected spellings point to deletion or an ICE
once the trace proves them unreachable.

## Journal 743, 2026-12-26

`join` no longer takes this path. Every `join` lowers to
`SsaValue::TableJoin`, and the `arrjoin` operator, `arrjoin_separator`,
`emit_arr_values_joined` and `intern_join_separator` are gone. What remains is
the `arrvals` arm in each back end, a table join with a fixed space:
`emit_c.rs:3264` through `emit_table_join_c`, and
`codegen/value_handlers.rs:36`. The first gate named the deleted helper; it now
names the surviving arm, with the same intent. The question, the unit test and
the FLAG for DG are unchanged.

