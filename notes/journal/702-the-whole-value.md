title: "The whole value"
date: 2026-12-11

# The whole value

[`bug-sb5061-misdescribes-declarations`](../tasks/bug-sb5061-misdescribes-declarations.md),
filed by journal 701, came next in the chain. Probing it found four more
bugs, all in the rules that judge an assignment's whole value or in a path
around them. Under the bug policy I fixed them in the same unit, because
SB5061's repair had to touch the same code:

- [`bug-fill-target-whole-assignment`](../tasks/bug-fill-target-whole-assignment.md)
  (P1): nothing checked a whole assignment to a collection that a fill
  introduced.
- [`bug-init-shape-scalar-expansions`](../tasks/bug-init-shape-scalar-expansions.md)
  (P1): every `${…}` was classified as a splat, so an array given a scalar
  expansion passed both shape rules.
- [`bug-sb5064-misses-collection-literal-on-fill-target`](../tasks/bug-sb5064-misses-collection-literal-on-fill-target.md)
  (P2): a literal assigned to a fill target hid it from SB5064.
- [`bug-handler-bodies-skip-parse-rejections`](../tasks/bug-handler-bodies-skip-parse-rejections.md)
  (P1): EXIT and ERR bodies skipped the parser's rejected-construct check.

A fifth bug turned up while I checked SB5061's new advice. It needs both
backends, so I filed it to come next:
[`bug-int-splat-into-int-collection-literal`](../tasks/bug-int-splat-into-int-collection-literal.md).
A sixth, found while I designed the fix, is a neighbouring rule's wording:
`array x=$(keys m)` is SB4064, which calls the keys splat a scalar instead
of naming the `keys m x` form. I filed it to follow the fifth:
[`bug-sb4064-misdescribes-keys-splat`](../tasks/bug-sb4064-misdescribes-keys-splat.md)
(P3).

On `e24f3ed4`, native:

| Id | Program | Outcome |
|---|---|---|
| af.11 | `array s=(p q)`, then `array x=@s` | SB5061: "the reverse is not defined, and this silently produced an empty array … iterate the map with `for k in $(keys s)`". `s` is an array, and `$(keys s)` is SB4030 |
| af.18 | `str x=@s` | the same SB5061, about `array x = @s` |
| af.14 | `array x=(z)`, then `x=@s` | SB5025: "an array splat `@a` is not a scalar" |
| af.19 | `keys m b`, then `b=x`; `len b` | prints `2818572257` |
| af.20 | af.19 with `b=y` in a function body | prints `3019898849` |
| probe | `argv a`, then `a=x`; `len a` | prints `3841982449` |
| af.21, af.22 | `b+=x` or `b=([j]=w)` after `keys m b` | compile; `len b` prints `1` |
| af.23 | `str y`, then `array a=${y:-z}`; `len a` | prints `3321888746` |
| af.24 | `a=${y:-w}` on a declared array | prints `2684354542` |
| af.26 | `keys m b`, then `b=(y z)`; `echo $b` | prints an empty line |
| handler128.18 | ``EXIT { echo `date` }`` | prints `` `backtick` `` |
| handler128.19-.23 | `${x^^}`, `${!y}`, `${s[@]}` to `/bin/echo`, ERR's `${x,,}` or `${x&y}` in a handler | ICE `codegen/value_handlers.rs:122`: unsupported parameter expansion operator |

Each large number is a scalar's string pointer read as a collection length.
The probe that first found af.19 segfaulted on the same read.

## SB5061

A bare splat is a whole value in exactly one place: `map m=@{a:DISP}` builds
a map from an array (DD#99). SB5061 rejected it for every declaration that
was not `-A`, using a text written for a map source. That told `str x=@s` it
had built an array, and told an array source to iterate its keys.

`check_declaration_splats` replaces `check_map_from_array` and dispatches on
the declared kind:

- a map keeps SB5058 when the splat states no disposition;
- an array is SB5061, worded by its source;
- a scalar (`str`, `int`, `const`) is SB5025, as `x=@s` on a scalar is.

The statement forms now give the same SB5061. `x=@s` and `x+=@s` on an array
were SB5025's "not a scalar". They now get the declaration's answer from
`assignment_splat_diag`, which the type checker's judging of slots and fill
targets also reaches.

From an array source, including `@args`, the message shows the list form,
which takes the elements:

> `array x=@s` — an array's value is a `( … )` list, and a bare splat as the
> whole value is how a map is built from an array (DD#99), not an array. To
> take its elements, write the splat inside the list: `array x=(@s)`

From a map source, the message names DD#75, which already rejects assigning
a map to an array, and advises traversal:

> `x=@m` — `m` is a map, and assigning a map to an array is rejected
> (DD#75): it reads as the inverse of building a map from an array (DD#99)
> but is not one, because `@m` splats only the values. Traverse the map
> explicitly: `for k in $(keys m)` for its keys, or `for v in @m` for its
> values

The quoted head is the assignment as written: `array x=`, `int array x=`,
`x=` or `x+=`. A splat renders braced with its disposition. The lexer reads
`@a:~` as the braced word, so `@{a:~}` is the spelling that round-trips.
`splat_spelling` covers the three operators that survive parsing. Any other
is a parse rejection (SB4034, SB4038), so its last arm is an ICE, pinned by a
unit test.

Validation learns a source's kind only from declarations. A declaration
whose splat names a function slot therefore gets the copy text even when a
caller binds the slot to a map. A statement between slots is the type
checker's, which knows the slot's kind and gives the map text.

## Fill targets

`keys m b` makes `b` an array (DD#86). `check_assign_value_shape` consulted
only declared collections, so it judged a whole assignment to `b` as one to a
scalar and passed it. The type checker judged only slots.

Validation now leaves a fill target that no declaration names to the type
checker. The type checker records fill targets in `TypeEnv.filled`, where
`register_collection_target` binds them. `check_assignment_shape` judges
them with the same `assign_shape_diag`. The judgment needs binding order:
`keys m b; b=x` writes a scalar into the array the fill made, while
`b=x; keys m b` is a type change at the fill, which stays SB4030. Only the
type checker knows which statement bound `b` first.

The fill kinds `read`, `argv`, `slice`, `glob`, `match` and `matchall` all
reach the same rule. `b+=(y z)` after a fill still runs.

`check_collection_value` no longer runs the array-to-map conversion check
for an array target. Given a fill target and a bare splat from a map or an
int array, it added "array-to-map conversion requires a string array source"
beside SB5061, about a conversion nobody wrote (af.30).

## Scalar expansions

`init_shape` classified each `ParameterExpansion` as `Splat` by its AST
variant. Now only a named-array splat is a `Splat`. `${y}`, `${y:-z}` and
`${y:!}` are `Scalar`, so SB4064 (declaration) and SB5090 (statement) judge
them as they judge `$y`. The hint renders a non-literal value as `a=(…)` and
keeps the operator: `a+=(…)`.

## SB5064

A fill target that is also bound as a scalar is exempt from SB5064, so
`collect_scalar_bindings` decides which names count. It counted any bare
whole assignment, including `b=(y z)`, which binds a collection. A `( … )`
literal no longer counts, so `keys m b; b=(y z); echo $b` is SB5064, as it
is for a declared array.

## Handler bodies

`take_handler` returned an EXIT or ERR body without `check_rejected`, the
check every main-list statement gets. A backtick printed its placeholder,
and every `${…}` operator the parser marks as rejected reached codegen. Each
handler body statement now gets `check_rejected`.

## Choices I report to DG

- **Diagnostic order.** A program with two errors reports a different one.
  `match abc "a(b)c" b` with its result unused, then `b=x`, was SB4018 and
  is now SB5090. SB4018 is raised during lowering, which runs after type
  checking, so the type checker's SB5090 now stops the compile first. Both
  answers are loud.
- **`b=@s; keys m b`** was SB5025 at `b=@s` and is now SB4030 at the fill:
  "`b` is already a string variable". Validation now leaves `b` to the type
  checker, which binds it as a scalar first.
- **A slot's splat in a declaration** gets the copy text, as above.

## Found: an int splat into an int literal

SB5061 now advises `int array x=(@s)` for `int array x=@s`. That form is
rejected on `e24f3ed4` too: `int array s=(1 2); int array x=(@s)` is SB4030
"non-numeric element in int collection `x`". So are `x=(@s)`, `x+=(@s)`,
`(@{s:~} 7)` and `(@m)` from an int map. `parameter_expansion_type` types
every `arrvals` splat as a string.

A type-check-only fix would produce silent wrong data. `wrap_int_cells`
wraps every element of an int literal, including a splat, as an `IntCell`,
which no backend expects of a splat. The C backend's splat copy goes through
`sash_table_value`, which renders an int cell as text. The repair needs type
checking, lowering and both backends, so it is its own unit:
[`bug-int-splat-into-int-collection-literal`](../tasks/bug-int-splat-into-int-collection-literal.md)
comes next. Function slots bound to int arrays are rejected the same way,
so as far as my probes reach, nothing in the family compiles today and no
wrong value reaches a program.

A related asymmetry may be deliberate, so I am asking DG rather than
changing it. `int array s=(10 20); array x=(@s)` compiles and prints
`10,20`, while `array x=(${s[0]})` and `array x=($n)` are SB4030: "cannot
assign int value to string variable `x` — quote it to convert int to
string". DD#76 rule 2 requires an initializer to satisfy the element type,
and a splat cannot be quoted. If the conversion stays, a second question
follows: `array x=(@{s:-x})` over an empty int array gives one element `x`,
while an int scalar's `${n:-x}` is SB4030 in every context, `echo`
included. The task note asks both.

## Specs

| File | Ids | `plan=` |
|---|---|---|
| `var_modifiers.sh` | `af.11`-`af.30`; `af.1`, `af.2` (assertions changed) | 176 → 196 |
| `terminal.sh` | `handler128.18`-`handler128.23` | 79 → 85 |
| `types.sh` | `decl.45`, `mapassign.7` (assertions changed) | 562 |

- `af.11`, `af.12`, `af.17`: declaration texts. `af.13` (control): the
  advised `(@{s:?boom})` runs.
- `af.14`-`af.16`: statement texts, with no SB5025, and no `(@m)` for a map.
- `af.18`: `str x=@s` is SB5025, not SB5061.
- `af.19`-`af.22`, `af.29`, `af.30`: fill targets, including a function
  body, an append, pairs, and splats from an array and from a map.
- `af.23`, `af.24`: scalar expansions. `af.25` (control): `str z=${y:-w}`.
- `af.26`: SB5064. `af.27`, `af.28` (controls): the intrinsics, and DD#99's
  map conversion by statement.
- `handler128.18`-`handler128.23`: SB5076, SB4034, SB4003, SB4038, SB4034
  and SB4047 in a handler, and no ICE.
- `decl.45` and `mapassign.7` asserted SB5025 for a whole-value splat into an
  array. They now assert SB5061 and the list form, and no SB5025.
- `af.1` and `af.2` asserted only SB5061, which the copy and map texts share,
  so nothing pinned the map text on the declaration path. They now assert
  it, `af.1` with the keys advice, and that the list form is absent.

## Negative control and reversions

The base compiler, `e24f3ed4`, fails 22 of the 26 new ids and all four
changed ones (`decl.45`, `mapassign.7`, `af.1`, `af.2`), in native and in c.
The controls `af.13`, `af.25`, `af.27` and `af.28` pass there in both modes,
as controls should.

I ran ten reversion stubs as four builds against the final specs, and each
build's red set equalled the union of its stubs' predictions. In build B two
stubs both predict `af.30`; each also turns ids red that no other stub in its
build does, and builds A and C pin `af.30` separately.

| Build | Stub | Red |
|---|---|---|
| A | drop the handler `check_rejected` loop | `handler128.18`-`handler128.23` |
| A | `init_shape`: every `${…}` is a splat | `af.23`, `af.24` |
| A | a literal counts as a scalar binding | `af.26` |
| A | a scalar declaration gets SB5061 | `af.18` |
| A | SB5061 always words a map source | `af.11`, `af.12`, `af.14`, `af.15`, `af.17`, `af.29`, `decl.45`, `mapassign.7` |
| A | run the conversion check for every array | `af.30` |
| B | the type checker judges no fill target | `af.19`-`af.22`, `af.29`, `af.30` |
| B | SB5061 never words a map source | `af.1`, `af.2`, `af.16`, `af.30` |
| C | validation judges fill targets as scalars | `af.29`, `af.30` |
| D | a declaration never treats its source as a map | `af.1`, `af.2` |

Build B's second stub is in the message the declaration and statement
paths share; build D's is in the declaration's own source lookup, so it
leaves `af.16`, a statement, green. Build D's stub still raises SB5061, so
the old `af.1` and `af.2`, which asserted only the code, would have passed
under it.

`af.22` stayed green under build C's stub. Validation defers a map literal
into a scalar to SB5055, and the type checker still judged the pairs, so
validation's skip is load-bearing only for a splat. After the last build the
three sources matched their saved copies byte for byte.

Probes outside the specs, on the final binary: every fill kind (`read`,
`argv`, `slice`, `glob`, `match`, `matchall`) reaches SB5090 through the one
`register_collection_target` call. `b+=(y z)` after a fill runs. Fifteen
disposition spellings render without an ICE, and four more with an unquoted
`$` stop at SB4070 first. The rendering turns `'w'` into `w` and `''` into
an empty default, and each pair means the same at run time.

## Complexity

The pre-commit complexity gate rejected three functions this unit touched,
each on cognitive complexity against its limit of 4.317, three times the
mean. The hook reported `take_handler` at 5, `check_collection_value` at 7
and `check_assign_value_shape` at 6. Measured with `rust-code-analysis-cli`,
the first two were at 4 on `e24f3ed4`; the handler check and the
`is_map || is_slot` guard put them over.

Each now delegates one named step:

- `take_handler` installs the body through a new `Program::handler_mut`,
  beside `handlers()`, instead of matching on the kind inside its own match.
- `check_collection_value` leaves a literal's elements to
  `check_collection_elements`.
- `check_assign_value_shape` leaves each statement to
  `statement_shape_diag`.

The hook's index now scores the three at 3, 3 and 2, and the two new
helpers at 2 and 3. `rust-code-analysis-cli` reads `check_collection_value`
and `statement_shape_diag` one higher, at 4, which is still under the limit.

## Gate

`mk -p 1 test` passes 310 compiler unit tests and 27 converter and 20 expand
tests.

`NEW=52 mk -p 1 gate` passed first: rows 7996076-8010221, 14146 checks,
14124 passing and 22 C skips, with no failures, flips or retirements. The 52
first-ever ids are `af.11`-`af.30` and `handler128.18`-`handler128.23` in
both modes, as predicted.

I then strengthened `af.1` and `af.2`, and `NEW=0 FLIPS=0 RETIRED=0 mk -p 1
gate` passed again: rows 8010222-8024367, the same 14146 checks, 14124
passing and 22 C skips, with no failures, flips, first-ever ids, retirements
or ghosts. The label `e24f3ed4` is the pre-commit HEAD under which both
working-tree sweeps ran.

The complexity refactor changed code those sweeps had passed, so I ran
`NEW=0 FLIPS=0 RETIRED=0 mk -p 1 gate` a third time on the code as
committed. It passed: rows 8024368-8038513, the same 14146 checks, 14124
passing and 22 C skips, with no failures, flips, first-ever ids,
retirements or ghosts. Units passed 310/27/20 again.
