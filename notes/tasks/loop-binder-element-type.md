title: Give collection loop binders the element type (DD#134)
status: done
outcome: pushed
priority: P3
kind: compiler
component: [sash]
depends: []
gates:
  - "for NAME in @COLL over an int array/map binds an int; (( s += v )) compiles and runs in both backends"
  - "an existing str binder over an int collection (and an int binder over a string collection) is SB4030, matching NAME=${COLL[K]}"
  - "collection slots @A..@E take the function's inferred element type, including forwarded slots"
  - "word lists, $(keys …), readers, argv and @args still bind strings"
  - "after the loop the binder retains its type; taint follows the source as before"
  - "a negative control is red on the pre-change binary, and a reversion stub turns the new specs red"
  - "docs/tour slide 'Passing collections' drops ${v:-0} for (( sum += v ))"

# Give collection loop binders the element type

## Resolution (journal 725)

[Journal 725](../journal/725-the-call-that-runs-apart.md) delivers DD#134 in
both backends; the DD is now `implemented`. Each gate's evidence:
- **Int binder.** 134.1 (int array) and 134.2 (int map) run
  `(( s += v ))` in native and C.
- **Mismatched existing binder.** 134.11 (`str` over an int array) and
  134.12 (`int` over a string slot) give SB4030 at the header word, naming
  the binder and the repair. 86.40 (`int` over a string array) now asserts
  that diagnostic.
- **Slots.** 134.3 types `@A` from the function's signature, and 134.4 a
  forwarded slot.
- **Strings unchanged.** 134.13 (`@args`) and 134.14 (`$(keys m)` over an
  int map) still bind strings, and the word-list specs (scope.sh
  86.42-86.46, 86.56) stay green. Readers and `$(argv)` never reach the
  new typing: `iterated_collection` matches an `@COLL` header alone.
- **After the loop; taint.** 134.8 keeps the int after the loop and 134.9 its
  meaningful zero over an empty collection. Taint holds by construction:
  readers and `argv` cannot fill an int collection (SB4030), and no other
  tainted value can enter one (SB5021), so an int binder is always clean.
  134.5 covers the vouched header.
- **Controls.** The pre-change binary turned 24 ids red: 134.1-134.6,
  134.8-134.12 and 86.40 in each mode. A stub making `iterated_collection`
  decline turned 26 red: 134.1-134.12 and 86.40 in each mode. 134.7 went red
  through the backends' ICE (`table_value_in_wrong_context`), which
  cross-checks the cell read against the binder's type.
- **Gate.** Journal 725's two predicted `mk -p 1 gate` runs passed, with
  134.1-134.14 first-ever ids in both modes in the first.
- **Tour.** docs/tour/tour.md's "Passing collections" uses
  `(( sum += v ))`. `mk tour-doc` checked 75 snippets with no mismatch and
  regenerated docs/tour/README.md.

[DD#134](../decisions/DD134-loop-binder-takes-element-type.md): iterating an
int collection binds integers, following ordinary assignment from a cell.

Today, `int array a=(1 2); for v in @a { (( s += v )) }` raises SB4030 ("bare
string `v` in arithmetic"), both at top level and through `@A`. A direct cell
read already types correctly, so the work is in the for-in binder's typing:
the type checker (`CheckedTypes`) and the SSA lowering of the binder. The
checker must give the binder the element type rather than inferring it again.

Existing specs that iterate int collections (`arithmetic.sh` around the
`for x in @a` null-pointer regression, `collparam.sh` 333) should still pass.
Echoing, `"$v"` and `${v:-0}` remain legal on an `int`.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: DD134 was accepted in journal 632 (86912c27); status.md
~815 says "Implementation is queued", and journals 633/635/636 record no
delivery. `int array a=(1 2); int s=0; for v in @a { (( s += v )) }` still
gives SB4030 at -c:3:15, and the slot form `fn f { for v in @A …}; f =a` gives
SB4030 at 3:22. On delivery, update docs/tour/tour.md:505 and
docs/tour/README.md:724, which still teach the `${v:-0}` workaround. The filed
kind was work.
