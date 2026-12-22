title: "An uncalled function's undecided parameter or slot: accepted in arithmetic, refused by an int target"
status: done
outcome: decided
priority: P3
kind: question
component: [sash]
depends: []
gates:
  - "DG rules whether an undecided type (a DD#141 parameter or DD#100 slot no call reaches) is unconstrained, a string, or keeps today's split"
  - "both families follow the ruling, and specs pin an arithmetic use and an int-target use of each"

## Decision, 2026-12-20 (journal 728): an uncalled function is rejected

DG did not take one of the options below. He ruled:

> uncalled functions should simply be rejected like unused variables

Whether that disposes of the undecided state entirely depends on what counts
as a call, the point [`reject-uncalled-functions`](reject-uncalled-functions.md)
~~leaves open~~ settled along with the rejection it owns. Under its recommended reading,
reachability from the top-level statements and the EXIT and ERR handlers,
every accepted function has a call on a path from a root, and ~~the AI expects
no parameter or slot to stay undecided~~ no accepted program in journal 730's
corpus scans has an undecided parameter or slot. Under the other reading, a
call site anywhere, a self-calling function ~~or a mutually calling pair~~
survives (SB5037 refuses every other recursion), and a parameter only ever
passed around such an island could stay undecided.

DG chose the recommended reading on 2026-12-22 ("go with (ii) as proposed"),
and [journal 730](../journal/730-every-function-is-called.md) implements it
as SB5116 (DD#86). The undecided state now survives only in the IR a
`--trace` binary embeds, for a function only a note calls (DD#138 rule 8,
spec nb.22). In an uncalled function, an int target is still SB4030, reported
before SB5116 (141.62), and an arithmetic use reports SB5116 alone.

# Undecided types in an uncalled function

DD#141 rule 5: a parameter of a function no call reaches "has no type yet,
like a DD100 slot of an uncalled function". The implementation follows that
precedent exactly (journal 727), including an asymmetry the precedent
already had. Measured on 2026-12-20:

| Use in an uncalled function | DD#141 parameter `x` | DD#100 slot `A` |
|---|---|---|
| arithmetic operand: `$(( x + 1 ))`, `$(( ${A[0]} + 1 ))` | accepted | accepted |
| int target: `int y=$x`, `int n=${A[0]}` | SB4030 | SB4030 |

`return $x` and `exit $x` are refused like `int y=$x`. For the parameter, the
note says "No call passes `x` a typed value yet (DD#141 rule 5), so it is
checked as a string" (spec 141.62).

Both families share one representation in `type_check.rs`:
`binding_expression_type` marks a slot of an uncalled function, or an
undecided parameter, `Unconstrained`, carrying `var_type`'s string default.
The split is in which checks consult that default. An int target does, and
refuses. The arithmetic-operand checks stand down instead:
`check_bare_cell` and `check_imported_cell` return early for `is_slot`, and
`check_string_scalar_operand` only checks a name with a recorded type.

An uncalled function never runs, so neither answer reaches a running
program. The question is what the compiler tells an author whose function
is not called yet. Options:

- **(a) Keep the split.** Smallest change; the arithmetic acceptance and the
  int-target refusal stay inconsistent.
- **(b) Undecided is a string everywhere.** The arithmetic use is refused
  too, with the same note. Consistent, but an author then has to call or
  annotate a function before its body type-checks.
- **(c) Undecided is unconstrained everywhere.** The int targets are accepted
  too, and the first call decides. Consistent, but the body is checked only
  once a call exists.

The AI has no strong preference between (b) and (c). Either makes the two
families agree, which (a) does not.
