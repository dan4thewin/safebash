title: "Parse a grouped non-callee `(x)` in arithmetic as grouping, not as a nullary call"
status: open
priority: P3
kind: cleanup
component: [sash]
rc: post
depends: []
gates:
  - "a non-callee `(x)` parses as grouping around `x`, so an arithmetic `FuncCall` always names a function, a compiler-owned name, or an unknown name beside an operand"
  - "the passes that turn a nullary `FuncCall` back into a read drop that case, with no flips in a full sweep"

# A grouped name still parses as a nullary call

Found while implementing DD58 rule 9's strict call grammar (journal 728).
Until then the arithmetic parser did not know the program's function names,
so it emitted `FuncCall { name, args: [] }` for every `(name)` and left the
choice between a call and grouping to later passes. Resolution
(`resolve_nullary_sexpr` in `transform/expr_handlers.rs`) turns a name that
is neither a function nor an intrinsic back into a variable read, and other
passes restate that rule: `resolve.rs` (~119), `type_check.rs` (~929,
~2013), `ir.rs` (`arith_int_operand_step`, ~2127) and `validate.rs` (~9498,
~9640, ~14243).

The parser now parses twice and knows the names, so `try_parse_sexpr` could
emit grouping for `(x)` itself. `opens_unknown_call` keeps `(x)` a call only
for this representation; `(x 3)` must stay a call, so that SB5011 names the
unknown function.

Behaviour is correct today (measured 2026-12-20): `int x=2; $(( (x) * 3 ))`
is 6, `(s)` on a string is SB4030 as a bare `s` is, and `(nosuch)` is SB5031
as a bare `nosuch` is. This is a cleanup, not a bug: each later pass carries
a decision the parser can now make once.

Before changing it, check:

- whether `--emit-ir` exposes the difference: the artifact's arithmetic node
  kinds would change for such programs (`docs/IR.md`, DD104), which may need
  a version bump and a matching `sash-trace` and C++ consumer change;
- that no diagnostic span or message depends on `(x)` arriving as a call;
- that the taint and type walkers' `FuncCall` arms lose only the read case.
