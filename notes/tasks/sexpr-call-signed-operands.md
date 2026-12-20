title: "Sexpr call operands: `(f -5)` is `f() - 5`, and `(g 1 -5)` passes one argument"
status: open
priority: P2
kind: question
component: [sash, spec]
depends: []
gates:
  - "DG rules how a sexpr call's argument list treats a leading `-` or `+` and a binary operator between juxtaposed operands"
  - "the ruling is recorded in DD58's rules list, and each spelling it names is pinned by a spec in both modes"

# Sexpr call operands with a sign

Found while writing DD#141's specs (journal 727). DD58 says
`(name args...)` is a call but not how the arguments are delimited, and the
parser's answer silently changes the meaning of a signed operand. Measured
on 2026-12-20, identically on main before DD141 (positional functions) and
on the DD141 branch (named parameters):

| Program | Result |
|---|---|
| `fn three -> int { return 3 }`; `(( i = (three -5) ))` | `i` is -2: `three() - 5` |
| the same with `(three +5)` | 8: `three() + 5` |
| `fn one(x) -> int { return $(( x * 10 )) }`; `(( i = (one 1 -5) ))` | -40: one argument, `1 - 5` |
| `fn neg(x) -> int { … }`; `(( i = (neg -5) ))` | SB5042, "expects 1 argument but was called with 0" |
| `(one (-5))` | -50, as intended |

Only the last two rows say anything to the author. The first three compile
clean and compute something other than what a call that reads like Lisp
suggests.

## Mechanism

`parse/arith.rs`: `try_parse_sexpr` treats `(name …)` as a call only when
the token after the name is `)` or `is_func_arg_start`, and that set omits
`-` and `+`. So `(three -5)` backtracks to grouping, and the bare word
`three` is the nullary call (DD58 rule 8). Inside a call, each argument is a
full `parse_expr(0)`, so `1 -5` is one binary expression.

## Why it matters more now

DD141 rule 7 makes the sexpr call the way to pass integers to a named
parameter without a string round trip, so a negative operand is an ordinary
thing to write. The DD141 specs write it parenthesized, `(twice (-5))`
(141.2), which is the only spelling that is correct today.

## Options for DG

- **(a) Keep it, and document the parentheses.** No change to valid
  programs; the silent misreads above remain.
- **(b) Refuse the ambiguous spellings (strict).** A binary operator at the
  top level of a call's argument list is an error that names both readings
  and asks for parentheses: `(one (1 - 5))` or `(one 1 (-5))`. `(name -…)`
  and `(name +…)`, where `name` is a function, are refused rather than
  regrouped. It only rejects programs whose meaning is in doubt, and could
  be relaxed later without changing an accepted program.
- **(c) A sign directly before an operand is unary.** `-5` is an argument,
  `- 5` is subtraction. That makes whitespace significant inside `$(( ))`,
  which nothing else in arithmetic is.

The AI recommends (b). It changes only the spellings the table shows going
wrong.
