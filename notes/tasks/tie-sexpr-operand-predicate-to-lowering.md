title: "Tie the arith sexpr operand predicate to its lowering: `sexpr_args_are_int_operands` and `funccall_to_ssa` agree by hand"
status: open
priority: P4
kind: cleanup
component: [sash]
rc: post
depends: []
gates:
  - "one classification of an arith sexpr decides how its arguments lower, and both `funccall_to_ssa` and `ir::sexpr_operand_step` ask it"
  - "the classification is a match naming each class, so an `Int` intrinsic that takes a value argument cannot be added to lowering without stating its arguments' role"
  - "journal 705's stubs U and W, a user function's arguments and `wait`'s not descended, still turn `sx.46`, `sx.48` and `sx.49` red"
  - "a full sweep has no flips"

# Tie the arith sexpr operand predicate to its lowering

## Found

Journal 705. `ir::sexpr_operand_step` tells the shared arithmetic operand
walkers which parts of a DD#58 sexpr `(name args…)` are int operands.
Type checking, SB5054's `arith_references_var` and the taint check of an
attest's conversion read operands through those walkers. For the
arguments, `sexpr_operand_step` asks
`transform::expr_handlers::sexpr_args_are_int_operands`, which sits beside
`funccall_to_ssa` and answers for it. `wait` (`try_arith_wait`) and a user
function (the closing `IntFuncCall`) lower each argument through
`arith_to_ssa`. `len` and `strlen` rebuild theirs as a command operand, and
the remaining intrinsics are rejected with arguments before lowering.

`funccall_to_ssa` does not ask the predicate. Its chain of probes,
`try_arith_wait`, `try_arith_int_intrinsic`, `resolve_nullary_sexpr`, then
`IntFuncCall`, states the same answer a second time. The predicate's doc
comment asks whoever adds an `Int` intrinsic taking a value argument to
change both. If only lowering changes, that intrinsic's arguments lower as
values the checkers never see. That was every sexpr's state on `60582efc`,
where the walkers saw no operand in one: a collection argument was read as
a number, and a tainted one was caught only in the SSA backstop, with no
code.

## Now

Stubs U and W pin today's agreement for user functions and `wait`. Neither
can notice a new intrinsic.

## Direction

Classify an arith sexpr once, by how it lowers. `funccall_to_ssa`
dispatches on that classification and `sexpr_operand_step` reads it. A
private second statement of one answer is the hazard that
[`sweep-private-duplicates-of-shared-walkers`](sweep-private-duplicates-of-shared-walkers.md)
names.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: filed in journal 705 and unchanged since.
funccall_to_ssa (transform/expr_handlers.rs:908-934) still probes
try_arith_wait, try_arith_int_intrinsic and resolve_nullary_sexpr without
asking sexpr_args_are_int_operands (1093-1095), whose only caller is
ir::sexpr_operand_step (ir.rs:1857-1865). sx.46, sx.48 and sx.49 exist in
spec/arithmetic.sh.
