title: "Should a splat convert an int collection's cells to text, may an int splat take a text default, and may `(@m)` fill an array?"
status: open
priority: P3
kind: question
component: [sash]
rc: decide
depends: []
gates:
  - "DG rules on (a): an int collection's splat into a string collection literal stays legal, as a documented DD#76 conversion, or is SB4030 like `array x=(${s[0]})`"
  - "DG rules on (b): an int splat's `:-` default must be an integer literal in every context, as an int scalar's is, or only inside an int collection literal, as journal 703 left it"
  - "DG rules on (c): `(@m)` fills an array of the map's element type, with DD#75 rule 7 reworded to name `array a = @m`, or rule 7 rejects it in both element types"
  - "each ruling lands in its DD, its diagnostics and specs in both modes, and every form a ruling rejects gets advice that compiles"

# Which collection splats convert, and may `(@m)` fill an array?

Journal 702 raised (a) and (b) while filing
[`bug-int-splat-into-int-collection-literal`](bug-int-splat-into-int-collection-literal.md).
Journal 703 fixed that bug and added (c). Each is a language-surface
question about a form that compiles today, so 703 left all three unchanged.

Measured on `e4c5c9b5` with journal 703's tree, in native:

| Id | Program | Outcome |
|---|---|---|
| a1 | `int array s=(10 20)`, then `array x=(@s)` | runs; `x` holds `10` and `20` |
| a2 | the same `s`, then `array x=(${s[0]})` | SB4030 "cannot assign int value to string variable `x` — quote it to convert int to string" |
| a3 | `int n=5`, then `array x=($n)` | the same |
| a4 | `array x=("${s[0]}")` | runs; `10` |
| l1 | `array x`, then `for v in @s; do x+=("$v"); done` | runs; `10` and `20` |
| b1 | `int array e`, then `array x=(@{e:-x})` | runs; one element, `x` |
| b5 | `int array e`, then `printf "%s\n" @{e:-x}` | runs; prints `x` |
| b6 | `int n=0`, then `printf "%s\n" ${n:-x}` | SB4030 "default for int `n` must be an integer literal … the fallback must itself be an int" |
| c1 | `map m=([a]=p [b]=q)`, then `array x=(@m)` | runs; `p` and `q` |
| c2 | `int map m=([a]=1 [b]=2)`, then `int array x=(@m)` | runs; `1` and `2` (`ivc.26`, journal 703) |
| c3 | `map m=([a]=p [b]=q)`, then `array x=@m` | SB5061 "assigning a map to an array is rejected (DD#75) … `for v in @m` for its values" |
| l2 | c2's `m`, `int array x`, then `for v in @m; do x+=($v); done` | SB4030 "non-numeric element in int collection `x`" |

## (a) An int splat into a string collection

DD#76 rule 2: "Initializers and cell writes must satisfy that element type
… writing an integer expression into a string cell requires explicit string
conversion." As I read the checker, it treats an array literal's element as
such a write: a2 and a3 are SB4030, and a4's quotes are the conversion. A
splat cannot be quoted, so a1 converts with nothing to say so. Rule 3's
"Ordinary string-output contexts render the integer as text" could be read
to cover a1, but I see a literal's element treated as a cell write
everywhere else. I see no spec that pins a1.

1. **Keep it.** DD#76 names a splat into a string collection as the one
   implicit conversion.
2. **Reject it** with SB4030, as a2 is, advising
   `for v in @s; do x+=("$v"); done`. That runs today (l1), and still runs
   ~~once~~ now that [`loop-binder-element-type`](loop-binder-element-type.md)
   ~~makes~~ has made `v` an int (journal 725).

Recommendation: 2. As I see it, every other implicit int→text write is
loud: a2, a3, `str t=$n`, and an int operand of `[[ ]]` (DD#30). DD#134
also binds each element of `for v in @s` as if by `v=${s[K]}`, which is
a2's form. The cost is that a one-line copy becomes a loop.

## (b) An int splat's text default

An int scalar's `:-` default must be an integer literal in every context,
including a command argument (b6). Journal 703 holds an int splat's default
to that rule only inside an int collection literal (`ivc.32`-`ivc.34`).
Elsewhere it may be text (b1, b5). `echo` rejects every splat (SB5030), so
`printf` stands in for an argument here.

1. **Everywhere.** The default is the one element an empty splat
   contributes, so it takes the element type wherever the splat appears, as
   the scalar's default does.
2. **Only in an int literal,** as today. Elsewhere the elements become
   text, so a text default is what the context receives.

Recommendation: 1, for parity with the scalar rule. If (a) is rejected, b1
becomes SB4030 on that ruling alone, and b5 is the case left to decide.

## (c) `(@m)` into an array

DD#75 rule 5 makes `@m` splat a map's values. Rule 7 says "Map-to-array
assignment is not the inverse of DD#99's pairwise array-to-map conversion
and is rejected; use explicit key or value traversal instead." SB5061
rejects `array x=@m` under rule 7 (c3), and journal 702 kept `(@m)` out of
its advice: `af.2` asserts the message does not offer `(@{m:~})`. Yet
`(@m)` compiles: c1 for a string map, and since journal 703 c2 for an int
map. I accepted c2 for parity with c1.

1. **Keep `(@m)`** in both element types, as rule 5's value splat. Reword
   rule 7 to name `array a = @m`, and let SB5061 offer `(@m)` beside its
   loop advice.
2. **Reject `(@m)`** in an array literal in both element types, advising the
   loop. For an int map, the loop ~~compiles only once~~ compiles since
   [`loop-binder-element-type`](loop-binder-element-type.md) ~~lands; today
   `v` is a string and the append is SB4030 (l2)~~ landed in journal 725:
   `v` is an int, and l2 prints `1` and `2`.

Recommendation: 1. As I read rule 7, the hazard it names is the bare
spelling reading as DD#99's inverse, and `(@m)` names the values
explicitly. Journal 702 read rule 7 the other way, so this is DG's call.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: no ruling since journal 703 (status.md:76-79 lists it
as asked). Probes unchanged: a1 `array x=(@s)` from an int array gives 10/20;
b1 gives x and b5 `printf "%s\n" @{e:-x}` gives x; c1 gives p/q and c2 gives
1/2; c3 `array x=@m` gives SB5061.

## DD#134 landed (journal 725)

Re-measured in native with journal 725's tree, I see every row of the table
unchanged but l2: it now runs and prints `1` and `2`, because `v` binds as
an int. For the same reason l1's unquoted spelling, `x+=($v)`, is now
SB4030; the table's quoted form still runs.
