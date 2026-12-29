title: "Bug: SB5073 calls every misplaced value intrinsic a bare statement outside a command substitution, even inside one"
status: open
priority: P3
kind: bug
component: [sash]
rc: known
depends: []
gates:
  - "a value intrinsic in a pipeline stage, under `!`, as an `&&`/`||` operand, as a `return` producer or as a background job gets SB5073 text that names where it is; none is told it is outside a command substitution when it is inside one, or that it is a bare statement when it is not"
  - "a bare statement, a group member and `- getenv …` keep today's text"
  - "no verdict changes: every program below is still SB5073, and `x=$(- getenv HOME)`, `if x=$(getenv HOME) { … }` and `x=$(argc)` still compile"
  - "dual-mode specs pin each position's text and fail on the pre-fix binary"

## Found

2026-12-14, while censusing the wrapper matches left after
[the peel-family fix](bug-peel-family-classifiers.md)
([journal 720](../journal/720-one-peel-three-views.md)). It is pre-existing:
every row is the same on `04994bf2` and on the fixed tree.

Every row gets the same text, at the intrinsic's name:

> error [SB5073] `getenv` is a value intrinsic — it produces a value and is
> only valid inside a command substitution, e.g. `x=$(- getenv …)`. A bare
> statement would discard the value

Inside a capture, both of the message's claims are false:

| Program | Position |
|---|---|
| `x=$(! getenv HOME)` | negated producer |
| `x=$(! argc)` | the same, advising `x=$(argc)` |
| `x=$(/bin/true \| getenv HOME)` | final pipeline stage |
| `x=$(- /bin/true \| getenv HOME)` | final pipeline stage |
| `x=$(getenv HOME \| /bin/cat)` | first pipeline stage |

Outside a capture, the position is not a bare statement:

| Program | Position |
|---|---|
| `/bin/true \| getenv HOME`, `/bin/true \| - getenv HOME` | pipeline stage |
| `if ! getenv HOME { echo y }` | negated condition |
| `fn f { return getenv HOME }` | `return` producer (DD74) |
| `/bin/true && getenv HOME` | list operand |
| `getenv HOME &` | background job |

Its text is right for `getenv HOME`, `{ getenv HOME; }` and
`- getenv HOME`. `if getenv HOME { … }` and `while getenv HOME { … }` are
statements whose status a condition consumes. The text is arguably true
there, but its advice drops the condition. DD88's capture condition,
`if x=$(getenv HOME) { … }`, is probably what such a program means.

The rejections are right. A value intrinsic is legal only as a capture's
whole producer, beneath at most a `-` (and DD101's lookups need their status
handled: a bare `x=$(getenv HOME)` is SB4018). `x=$(! /bin/echo hi)` and
`x=$(/bin/true | ! /bin/cat)` are SB4018 ("`!` result is unused"), which
is correct.

## Cause

`validate.rs`'s `CmdPos` has two variants, `Statement` and `Producer`, and
`value_intrinsic_diag` (SB5073's one raise site) words `Statement` as a bare
statement outside any capture. `check_cmd_at` peels a `-` and keeps the
position. Any other statement falls to `check_stmt_bodies`, which walks
`structural_bodies()` and checks each child at `CmdPos::Statement`. That
covers a pipeline's stages, a `Negated` stage, a one-stage negated
`Pipeline`, a `List`'s operands and a `ReturnProducer`. Neither the
enclosing capture nor the parent's kind reaches the message.

Peeling `!` or a pipeline into `Producer` would be wrong: it would accept
`$(! getenv HOME)`. The position needs to say more, not less.

## Fix direction

Give the message the parent's kind. For example, `check_stmt_bodies` could
pass a position derived from the statement it descends from, keeping
`Statement` for real statement lists (bodies, groups, conditions). Then let
`value_intrinsic_diag` word each position, and say "the whole of a command
substitution" where the program is already inside one. The advice for a
condition is a wording choice for the implementer.

Probes: session `3aa7d418-b532-4435-a433-23cc457c36a9`, `files/peel/census`
(`s1`-`s6`) and `files/peel/census/sb5073` (`t1`-`t10`).
