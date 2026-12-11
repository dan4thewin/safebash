title: "An int collection's splat cannot fill an int collection literal: `int array x=(@s)`, which SB5061 advises, is SB4030 \"non-numeric element in int collection\""
status: done
priority: P2
kind: bug
depends: []
gates:
  - "[DONE journal 703, specs ivc.23-ivc.26 and ivc.29] `int array x=(@s)`, `x=(@s)`, `x+=(@s)` and `(@{s:~} 7)` from an int array, and `(@m)` from an int map, compile and copy the source's integers, in native and in c"
  - "[DONE journal 703, specs ivc.36 and ivc.37] function slots bound to int collections (`A=(@B)`, `A+=(@B 7)`) do the same"
  - "[DONE journal 703, specs ivc.23-ivc.25 and ivc.28; stubs T1, T5n and T5c] the copies are int cells: `${x[i]}`, arithmetic and a further int splat read the integers, and nothing renders them as text on the way"
  - "[DONE journal 703, specs ivc.30-ivc.34] in an int collection literal, an int splat's `:-` default must be an integer literal, as an int scalar's default must be: `@{s:-5}` runs, `@{s:-}` and `@{s:-x}` are rejected"
  - "[DONE journal 703, spec ivc.35] a string array's splat into an int literal stays SB4030"
  - "[DONE journal 703, spec af.31; the SB5061 task closes with this one] SB5061's advice for an int array source, `int array x=(@s)` (af.17), compiles and runs; close bug-sb5061-misdescribes-declarations with this task"
  - "[DONE journal 703, native and c: 20 of the 23 new ids red on e4c5c9b5, af.32 red on e24f3ed4, ivc.35 and af.33 controls; eight reversion stubs] the new specs are red on the pre-fix compiler, and a reversion stub turns them red"

# An int splat cannot fill an int collection literal

## Progress (journal 703)

Fixed by [journal 703](../journal/703-the-cells-as-they-are.md), along the
direction below. In an int literal, `check_int_list_elements` types an int
collection's splat as an int element and holds its `:-` default to the
DD#72 literal rule. The lowering marks that splat `int_cells`, and both
backends copy its cells through the new runtime entry `sash_table_cell`, so
no cell passes through text. Tracing the element walks found
[`bug-map-literal-pair-value-splat`](bug-map-literal-pair-value-splat.md)
(P1), fixed in the same unit.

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

Moved, with a third question about `(@m)`, to
[`q-collection-splat-conversions`](q-collection-splat-conversions.md).
Journal 703 left the forms they ask about unchanged.
