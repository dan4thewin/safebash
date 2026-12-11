title: "The cells as they are"
date: 2026-12-11

# The cells as they are

[`bug-int-splat-into-int-collection-literal`](../tasks/bug-int-splat-into-int-collection-literal.md),
filed by journal 702, came next in the chain. Its fix closes
[`bug-sb5061-misdescribes-declarations`](../tasks/bug-sb5061-misdescribes-declarations.md),
whose last open gate was SB5061's advice for an int array source,
`int array x=(@s)`.

Tracing how an int literal's elements reach the lowering found one more bug.
Under the bug policy I fixed it in the same unit, because the fix sits in the
same element walks:

- [`bug-map-literal-pair-value-splat`](../tasks/bug-map-literal-pair-value-splat.md)
  (P1): a named splat as a map literal's pair value escaped SB5025.
  `map y=([k]=@s)` silently stored the joined text, and a disposition was an
  ICE in both backends.

On `e4c5c9b5`, in native and in c:

| Id | Program | Outcome |
|---|---|---|
| ivc.23 | `int array s=(10 20)`, then `int array x=(@s)` | SB4030 "non-numeric element in int collection `x`" |
| ivc.24 | `x=(@s)` and `x+=(@s 5)` on a declared int array | the same |
| ivc.26 | `int map m=([a]=1 [b]=2)`, then `int array x=(@m)` | the same |
| ivc.29-ivc.31 | `(@{s:~} 7)`, `(@{e:-0x10} 7)`, `(@{s:-5} @{e:-5})` | the same |
| ivc.36, ivc.37 | `fn f { A=(@B); A+=(@B 7) }` with `f =a =b`, both int arrays | the same |
| af.31 | `int array x=(@s)`, which SB5061 advises for `int array x=@s` (af.17) | the same |
| ice.17 | `array s=(a b)`, then `map y=([k]=@s)` | runs; `${y[k]}` is `a b` |
| ice.18 | `map y=([k]=@{s:-z})` | ICE: native `codegen/value_handlers.rs:122`, c `emit_c.rs:3238` |
| ice.19 | `map y`, then `y=([k]=@s [j]=q)` | runs; `${y[k]}` is `a b` |
| ice.20 | `int array s=(5 6)`, then `int map y=([k]=@s)` | SB4030 "non-numeric element in int collection `y`" |

## Cause

`parameter_expansion_type` types every `arrvals` splat as a string, so
`check_collection_element` rejected an int collection's splat as a
non-numeric element. The task note records the hazard that made this its own
unit. A type-check-only fix would have stored text in an int collection:
`wrap_int_cells` wrapped every element of an int literal in an `IntCell`, a
splat included, and both backends' splat copies read each cell through
`sash_table_value`, which renders an int cell as text.

## The fix

**Type check.** `check_collection_elements` gives an int `( … )` literal to
`check_int_list_elements`. `int_collection_splat` recognises a splat that
copies its source's cells (`@s`, `@{s:-D}`, `@{s:?M}`, `@{s:~}`, and their
`:!` forms) over an int array or an int map. That element is an int. A
per-element operator such as `@{s^^}` yields text, so it is not one. Every
other element is checked as before.

In an int literal, an int splat's `:-` word is the one element an empty
source contributes. `check_int_splat_element` therefore holds it to the rule
an int scalar's default has, `check_default_literal`: a DD#72 integer
literal. Anything else is SB4030:

> default for `@{e:-…}` in int collection `x` must be an integer literal
> (decimal or `0x`/`0o`/`0b`, e.g. `@{e:-0}`) — when `e` is empty the default
> is the one element the splat contributes, so it must itself be an int, not
> a string or empty default.

The message keeps a `:!-` spelling in both the form and the example. The
admitted word is recorded in `checked_defaults` beside the scalar defaults,
so `--emit-ir` shows its checked value. `type_check` assigned that list after
its passes, which would have discarded the splat defaults recorded during
them, so it now extends it. A `bindings.rs` fixture pins one:
`@{values:-0b111}` is retained as 7.

**Lowering.** `SsaValue::ArraySplat` gains `int_cells`. `wrap_int_cells` no
longer wraps a splat in an `IntCell`, which annotates one value on its way
into a cell. `int_cell_element` marks the splat `int_cells: true` instead,
and `int_cell_default` makes its `:-` word an `IntCell` of the canonical
decimal, so `0x10` is stored as 16. That conversion is
`canonical_int_literal`, extracted from `canonicalize_numeric_default`. The
`:?` message and the wordless `:~` are not cells and are unchanged. Every
other splat (an argument, a string literal's element, a function's retained
`args`) is `int_cells: false`.

**Runtime.** `sash_table_cell` returns a positional cell as stored: an int
cell comes back as `(null, n)`. `sash_table_value` renders the same cell as
text. Both find the cell through a new `live_entry`, so a deleted cell is
skipped the same way. `sash_splat_disposition` stores its word as given, so
an `IntCell` word arrives as an int cell. Its doc said bare `@{a:-}` yields
zero arguments, which DD#84 retired: `@{a:-}` is one empty element and `:~`
is the elide. The doc now says so.

**Backends.** Native `emit_splat_append` and C `emit_array_splat_element`
read with `sash_table_cell` when `int_cells` is set and with
`sash_table_value` otherwise. The copy loop is otherwise unchanged. The
`IntCell` doc in `ssa.rs` named "exactly four" construction sites; it now
names the wrappers, including the splat's `:-` word.

## The pair value

`check_argv_splat_expr` walked a map literal's pair values with
`check_argv_splat_seq`, the walk for a list's elements, where a named splat
is legal. A pair value is one cell, which is a scalar position. The new
`check_pair_value_splats` gives each pair value `check_scalar_position_splat`,
the check a `[[ ]]` operand and a redirect target get, so a named splat is
SB5025, "an array splat `@a` is not a scalar". Any other value is walked as
before.

## Choices I report to DG

- **String targets are unchanged.** `int array s=(10 20); array x=(@s)`
  still compiles and gives `10,20`, and `array x=(@{s:-x})` still takes a
  string default. Both are the questions journal 702 put to DG. The bug task
  closes here, so I moved them, with a third below, into
  [`q-collection-splat-conversions`](../tasks/q-collection-splat-conversions.md).
- **An int map's values fill an int array.** `int array x=(@m)` copies the
  values (ivc.26), as `array x=(@m)` already does for a string map. Whether
  either is intended under DD#75 rule 7 ("map-to-array assignment … is
  rejected") is that task's third question.
- **The default rule applies only inside an int literal.** Elsewhere an int
  splat's default is unchanged, which is the second question.
- **A slot in a function no call binds** is still SB4030 for
  `int array x=(@B)`. The checker has no binding to read, so `B` types as a
  string, as it does for `int n=${A[0]}` and `int array x=(${A[0]})` in the
  same function. Bound by a call to an int array, the copy runs (ivc.36).
- **Two diagnostics changed, loud to loud.** Validation runs before type
  checking, so `int map y=([k]=@s)` is now SB5025 where it was SB4030
  (ice.20), and `y+=([k]=@s)` gets SB5025 beside its SB5091.
- **Representation.** `int_cells` is a field on `ArraySplat`, not a new
  variant, so the total walkers that ignore it need only `..`.
  `sash_table_cell` is a new runtime entry rather than a mode argument on
  `sash_table_value`, which every other positional reader calls.

Taint is unchanged: a tainted array's splat into an int literal is still
SB5021.

## Specs

| File | Ids | `plan=` |
|---|---|---|
| `arithmetic.sh` | `ivc.23`-`ivc.38` | 484 → 500 |
| `var_modifiers.sh` | `af.31`-`af.33` | 196 → 199 |
| `glob_splat.sh` | `ice.17`-`ice.20` | 81 → 85 |

- `ivc.23`-`ivc.25`: a declaration, an assignment beside a literal, an
  append, and a further copy, including a self-append. Each reads the cells
  through `$(( ))` as well as `${x[i]}`.
- `ivc.26`: an int map's values.
- `ivc.27`, `ivc.28`: a deleted cell is skipped, and zero and negative cells
  are copied as values.
- `ivc.29`-`ivc.31`: `:~` elides an empty source, an empty source's `:-`
  default is one int cell (`0x10` reads as 16), and a full source ignores its
  default.
- `ivc.32`-`ivc.34`: SB4030 for an empty and a string default, and the `:!-`
  spelling in both the form and the example.
- `ivc.35` (control): a string array's splat is still a non-numeric element.
- `ivc.36`, `ivc.37`: collection slots, including an empty slot's default.
- `ivc.38`: `:?` on an empty source aborts at run time with its message.
- `af.31`: SB5061's advice, `int array x=(@s)`, runs.
- `af.32`: `array x=@args` in a function is SB5061 with the list form and no
  keys advice. Journal 702 covered this only by a probe. `af.33` (control):
  the advised form runs.
- `ice.17`-`ice.20`: a pair value's splat is SB5025, with a disposition, in a
  statement and into an int map.

## Negative control and reversions

The base compiler, `e4c5c9b5`, fails 20 of the 23 new ids in native and in
c: `ivc.23`-`ivc.34`, `ivc.36`-`ivc.38`, `af.31` and `ice.17`-`ice.20`. The
controls `ivc.35` and `af.33` pass there. `af.32` passes on `e4c5c9b5`,
because journal 702 fixed what it checks, and fails on `e24f3ed4`, the
compiler before 702.

I ran eight reversion stubs, one build each, against the final specs:

| Stub | Change | Red, native and c unless noted |
|---|---|---|
| T1 | `int_cell_element` sets `int_cells: false` | `ivc.23`-`ivc.31`, `ivc.36`, `ivc.37` |
| T2 | `int_collection_splat` recognises nothing | `ivc.23`-`ivc.34`, `ivc.36`-`ivc.38`, `af.31` |
| T3 | the default check always passes | `ivc.32`-`ivc.34`, on an ICE |
| T3b | the splat default is not recorded | the unit test `retained_numeric_inputs_preserve_word_types_and_checked_admissions` |
| T4 | pair values are walked as list elements again | `ice.17`-`ice.20` |
| T5n | native reads with `sash_table_value` | `ivc.23`-`ivc.31`, `ivc.36`, `ivc.37`, native only |
| T5c | C reads with `sash_table_value` | the same ids, c only |
| T6 | `int_cell_default` leaves the word as text | `ivc.30`, `ivc.31`, `ivc.37` |

Under T3, lowering's `canonical_int_literal` stops the compile: "numeric
default must be a validated DD#72 integer literal". It reads an `SsaValue`
after lowering, so it guards the type check independently rather than
repeating it.

T1, T5n and T5c also turned `ivc.30` and `ivc.37` red, which I had not
predicted: their sources are empty, so I expected the default path to be
unaffected. A `:-` default resolves to a fresh one-cell table that the same
copy loop reads, so `int_cells` governs the default's cell too. The error
was in my prediction, not the code. After the last stub I restored the
sources, confirmed them against saved copies by sha256, and rebuilt.

## Complexity

The hook's limits are three times the means: cc 10.594 and cog 4.316 when I
measured. `check_int_splat_element` scored cc 5 and cog 5, so the hook would
have rejected it. The SB4030 text moved into `int_splat_default_error`, and
the two now score 4/3 and 2/2. The stubs' targets did not move: T3's and
T3b's each still match one line. Replaying the hook's query against this
unit's 50 hunks flags nothing; given one range over `check_if` (cog 10), the
same query flags it.

The runtime crate is outside the hook's fmt and clippy checks. Its
`cargo fmt --check` fails on one line from `f86d530c`, which this unit does
not touch.

## Gate

`mk -p 1 test` passes 310 compiler unit tests and 27 converter and 20 expand
tests. Journal 703 adds no unit test; it extends one fixture in
`bindings.rs`.

`NEW=46 FLIPS=0 RETIRED=0 mk -p 1 gate` passed on the code as it will be
committed, after the complexity refactor: rows 8038514-8052705, 14192
checks, 14170 passing and 22 C skips, with no failures, flips, retirements
or ghosts. That is 702's 14146 plus 46. The gate counts first-ever ids, so I
compared the list itself with the prediction: they are exactly the 23 new
ids in both modes. The label `e4c5c9b5` is the pre-commit HEAD under which
the working-tree sweep ran.
