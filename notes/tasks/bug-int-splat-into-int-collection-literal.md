title: "An int collection's splat cannot fill an int collection literal: `int array x=(@s)`, which SB5061 advises, is SB4030 \"non-numeric element in int collection\""
status: open
priority: P2
kind: bug
depends: []
gates:
  - "`int array x=(@s)`, `x=(@s)`, `x+=(@s)` and `(@{s:~} 7)` from an int array, and `(@m)` from an int map, compile and copy the source's integers, in native and in c"
  - "function slots bound to int collections (`A=(@B)`, `A+=(@B 7)`) do the same"
  - "the copies are int cells: `${x[i]}`, arithmetic and a further int splat read the integers, and nothing renders them as text on the way"
  - "in an int collection literal, an int splat's `:-` default must be an integer literal, as an int scalar's default must be: `@{s:-5}` runs, `@{s:-}` and `@{s:-x}` are rejected"
  - "a string array's splat into an int literal stays SB4030"
  - "SB5061's advice for an int array source, `int array x=(@s)` (af.17), compiles and runs; close bug-sb5061-misdescribes-declarations with this task"
  - "the new specs are red on the pre-fix compiler, and a reversion stub turns them red"

# An int splat cannot fill an int collection literal

## Found

Found by journal 702 while checking SB5061's new advice. For `int array
x=@s` over an int array, SB5061 advises the list form, `int array x=(@s)`.
That form is rejected, on `e24f3ed4` and after 702, in native and in c.

## What

Every program below is rejected with SB4030 "non-numeric element in int
collection `x` — an int array/map holds integers":

| Id | Program |
|---|---|
| t1 | `int array s=(10 20)`, then `int array x=(@s)` |
| — | `x=(@s)` and `x+=(@s)` on a declared `int array x` |
| k1 | `int array x=(@{s:-5} 7)` |
| m1 | `int map m=([a]=1 [b]=2)`, then `int array x=(@m)` |
| s1 | `fn f { A=(@B) }` with `f =a =b`, both int arrays |
| s2 | `fn f { A+=(@B 7) }`, likewise |

As far as my probes reach, nothing in this family compiles, so no wrong
value reaches a program today.

## Cause

The parser gives a splat the operator `arrvals`, or `arrvals_default` /
`arrvals_abort` for a disposition (`parse/expr.rs`).
`parameter_expansion_type` (`type_check.rs`) keeps the subject's type only
for the scalar operators `:-`, `-` and `:?`, and types every other operator
as a string. `check_collection_element` then rejects the splat as a
non-numeric element.

## Hazard

A type-check-only fix would produce silent wrong data. `wrap_int_cells`
(`transform/statements.rs`, reached through `shape_collection_value`) wraps
every element of an int collection literal in an `IntCell`, including a
splat, which no backend expects there. `IntCell` is a storage annotation,
never an expression, and ICE tests pin that. The C backend's splat copy,
`emit_array_splat_element`, reads each element with `sash_table_value`,
which renders an int cell as text. The native splat paths are
`lower_indexed_array_value` and `emit_splat_append` (`codegen/values.rs`);
the C paths are `emit_indexed_array` and `emit_splat_disposition_c`
(`emit_c.rs`).

## Fix direction

1. Type check: an int collection's splat has Int elements. In an int
   literal its `:-` default must be an integer literal, the rule an int
   scalar's default already has ("default for int `n` must be an integer
   literal … not a string, interpolation, or empty default").
2. Lowering: give an int splat inside an int literal a representation that
   says the cells are already ints, rather than wrapping it in `IntCell`.
3. Both backends: copy the raw int cells, with no text round trip.

Each step needs specs in both modes. Take the id high-water mark from
`spec.db`, not from `grep`.

## Questions for DG

Before fixing, I would like DG's view on two related behaviours. Both are
accepted today, so changing either changes the language surface:

- `int array s=(10 20); array x=(@s)` compiles in both modes and gives
  `10,20`. Yet `array x=(${s[0]})` and `array x=($n)` are SB4030, "cannot
  assign int value to string variable `x` — quote it to convert int to
  string". DD#76 rule 2 requires an initializer to satisfy the element type,
  and a splat cannot be quoted. Is the conversion through a splat
  deliberate?
- If it stays, `array x=(@{s:-x})` over an empty int array gives one element
  `x`. An int scalar's `${n:-x}` is SB4030 in every context, including
  `echo`. Should an int splat's default be an integer in a string context
  too?
