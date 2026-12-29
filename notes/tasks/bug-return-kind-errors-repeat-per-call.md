title: "bug: a function's return-kind error repeats once per call, at the call's span"
status: open
priority: P3
kind: bug
component: [sash]
rc: known
depends: []
gates:
  - "e2, e3 and e5 report each return-kind error once, at the function's definition, in both backends"
  - "e2none, e3none and e4 are unchanged, one report each"
  - "specs pin the single report's count and span in both backends, red under a reversion that restores per-lowering reporting"

## What

Found during backlog grooming on 2026-12-12 (journal 709), at e2471a1c.

```sh
fn f -> int { if /bin/true { return 1 } }
echo $(( (f) ))
echo $(( (f) ))
```

(e2) gives SB4037 "function `f` must supply its integer result on every
returning path" three times, at 1:1, 2:1 and 3:1, in both backends. The body
has one fault; the two extra reports sit on the calls.

- e3, with `fn g { echo x }` and `fn f -> int { return g }` followed by two
  calls, gives SB4030 "function `f` returns integer, but this return producer
  supplies void" at 2:1, 3:1 and 4:1.
- e5 makes the two calls inside `fn h { echo $(( (f) )); echo $(( (f) )) }`
  and then runs `h`. It reports at 1:1, 2:8 and 2:25.

## Controls

- e2none and e3none, the definitions without calls, report once.
- e4, the predicate `fn p { if /bin/true { return 0 } }` used by `if p` twice,
  reports SB4037 once, at 1:1.

## Cause

`lower_body` (transform/functions.rs:1099-1126) calls `check_body_returns`
(1128-1145) at line 1107. `lower_body` runs once per lowering, from
`lower_fn_template` (statements.rs:355), `lower_inlined_body`
(functions.rs:1082) and `capture_body_into` (stmt_handlers.rs:2046), and
`state.error_at_stmt` takes the span of the statement being lowered. For an
inlined call, that statement is the caller's.

enforce-function-return-kinds references this task.
