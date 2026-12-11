title: "Asking what the name is"
date: 2026-12-11

# Asking what the name is

[`bug-keys-advice-on-non-map-operand`](../tasks/bug-keys-advice-on-non-map-operand.md)
(P3), filed by journal 704, came next in the chain. Its gate asks that the
`keys` advice stop offering repairs that SB4030 rejects. Meeting it meant
asking what a name is at each site that quotes one back. Following that
question to `A`..`E` and `args`, the names with no declaration, found
operand positions that nothing checked. Behind them were a core dump, three
ICE sites, a pointer's bytes on stdout, and collections read as numbers.

## On `60582efc`

The advice, with `m` a map and `s` an indexed array:

| Program | Outcome on `60582efc` |
|---|---|
| `echo $(keys s)` | SB5025 advising `for k in $(keys s)` or `keys s k`; SB4030 rejects either |
| `echo $(keys @s)` | SB5062 advising `keys s` as "a bare map name", which `s` is not |
| `for k in $(keys s) { … }` | SB4030 advising `for (( i=0; i < $(len a); i++ ))`, which is SB4035, with `a` whatever the operand |
| sibling functions declaring `map m` and `array m`, each running `keys m` | SB5073 twice, both with the map repairs |
| `keys @m k`, `keys 1 k` | SB4030: "`` is not a map", "`1` is not a map" |
| `array x=$(keys m)` in a function | SB5025 advising `keys m x` without `array x;`; run twice in a loop, that prints `1 3`, then `2 6` |

At top level, where neither a slot nor `args` exists:

| Program | Outcome on `60582efc` |
|---|---|
| `unset A[0]` | compiles; the binary dumps core |
| `unset A`, then `echo ok` | prints `ok` |
| `(( n = A + 1 ))`, `$(( $A + 1 ))` | print `1` |
| `$(join A ,)` | ICE: "no codegen slot for `A_0`" |
| `(( n = (len A) ))`, `$(( A[0] + 1 ))` | ICE: "undefined arrlen: A", "undefined array: A" |
| `read A`, `glob A`, `argv A`, `match … A`, `slice … A`, `keys m A` | ICE in `transform/entry.rs` |
| `keys A k`, `keys args k` | SB4030: an indexed array; not a map |
| `$(join args ,)` | SB4030 advising to declare `args` with `array` or `map` |
| `$(( args + 1 ))`, `(len args)` | SB5031: "'$args' is assigned nowhere (possible typo)" |

In a function, and wherever a collection was read as a scalar or a number
(`q` an int array, `str s=7`, and `g` returning its argument plus 1):

| Program | Outcome on `60582efc` |
|---|---|
| `echo "[$A]"`, `echo ${A:-d}`, `echo "[$args]"` | print `[]`, `d`, `[]` |
| `array a=(1 2)`, then `/bin/echo ${a}` | prints a pointer's raw bytes, in both backends |
| `echo "${m:-d}"` | prints `d` |
| `g =args` | SB5066 advising `array args=(…)`, a write to the immutable array (DD#92) |
| `attest A in a [[ $A == x ]]`, then `echo "$(len A)"` | judges `a`'s elements, then prints the slot's length |
| `attest args in a [[ $args == p ]]`, then `echo "${args[0]:-none}"` | prints `none` |
| `$(( A + 1 ))`, the slot holding ints | prints `1` |
| `$(( A + 1 ))` holding strings; `$(( m + 1 ))` | SB4030's bare-string advice, `${A:-N}` or `${m:-N}`, which reads an unset scalar: `${A:-0}` prints `1` |
| `$(( q[q] ))`; `for (( i=0; i < q; i++ ))` | prints `5`; runs no iterations |
| `$(( args + 1 ))`, `(g q)`, `(wait q)` | print `1`, `1`, `-1` |
| `(s) + 1`, `(g s)` | print `8` |
| `attest s (( n = (s) ))` | SB5054, asking for a reference to `s` that is already there |
| a tainted `t` as `(t)` in an attest predicate, `(g t)`, `(wait t)` | caught only by the SSA backstop, with no code |

## Cause

**The advice.** SB5025's argv-splat walker had no kinds, so it quoted any
operand back with the map repairs. SB5073's `check_commands` runs before
resolution and saw only spellings: one spelling can be a map in one
function and an indexed array in its sibling. SB4030's for-in sentence was
fixed text. SB5062's advice for a `keys` capture quoted any splat or `$`
operand back as a map name.

**The names with no declaration.** A slot or `args` has no declaration, so
nothing rejected one at top level in general; each check listed the
positions it knew. `slot_toplevel_reads` listed the expansions,
`flag_args_toplevel` the `args` expansions, and
`flag_function_local_operand` the operands of `len`-style forms. An `unset`
operand, an arithmetic operand, a `join` or `keys` operand, a write target
and an arithmetic `(len A)` were on no list, and reached codegen.

**Scalar reads.** SB5064 matched only `$a`, and only for a declared
collection.

**Arithmetic.** `check_arith_string_operands` judged only strings, so an int
collection read as 0, and a string collection or a map was given a string's
disposition. `arith_int_operand_step` reported no operand for any sexpr, so
`(s)`, a user function's arguments and `wait`'s were hidden from type
checking, from SB5054's `arith_references_var` and from the taint check of
an attest's conversion.

**Binders.** SB5080's `check_reserved_loop_var` judged only `for`
variables. The resolver localises neither `A`..`E` nor `args`, so an attest
binder with one of those names was the binder in one position and the slot
or array in another.

## The fix

**One enforcer for the names with no declaration.** The resolver records
each top-level slot or `args` it resolves, wherever it resolves it
(`SourceNames::unbound_inputs`). A generated node reports its nearest
enclosing span, and a subscripted literal names its base.
`check_unbound_inputs` reports each one: SB5065 for a slot and SB5024 for
`args`, skipping writes to `args`, which are SB5052's. It replaces the three
lists. `is_function_input` keeps both kinds of name out of `global_names`.

**Scalar reads.** SB5064 covers every scalar-sigil read of a collection:
`$a`, `${a}` and every operator form, including the slots and `args`
(`ScalarReadCx`, `is_input_collection`, `is_scalar_sigil_read`).

**Arithmetic.** `check_arith_scalar_operands` judges a bare operand by its
kind. A collection is SB4030, which names one element or the length, with
the element's form following DD#77: `${A[i]:-N}` for strings, `${A[i]}` for
ints, `${m[KEY]:-N}` for a map. `ir::sexpr_operand_step` says what a sexpr
contributes. A nullary name that is no intrinsic is a bare operand. The
arguments of a user function and of `wait` are int operands. That is
`funccall_to_ssa`'s answer, stated by `sexpr_args_are_int_operands` beside
it; lowering does not ask the predicate, so the two agree by hand. The
rest, `len` and `strlen` included, are not descended.

**Binders.** `check_reserved_input_binders` judges both binder kinds, `for`
and attest, in every body, a capture's included. It runs with the
structural checks, before resolution, since a later pass would read such a
binder as the slot or array it names.

**The advice.** `SplatCx` carries kinds, bulk-fill targets and the
bindings' `SourceNames` through the argv-splat walker, and through SB5062's
`check_operand_spelling`, which now walks every body with its function
scope. `KeysScope` resolves SB5073's operand in the scope it is written in:
main, each function body, a capture's own declarations, and attest binders.
Both, and the type checker's SB4030, ask `type_check::keys_non_map_reason`.
A map keeps the repairs. A slot keeps them, with the condition they put on
each call (`slot_requirement`). Anything else gets the reason and no
repair:

| Program | Now |
|---|---|
| `echo $(keys s)` | SB5025: "… In any form, `keys` needs a map: `s` is an indexed array — its keys are 0..len-1; iterate positions with `for (( i=0; i < (len s); i++ ))` and read `${s[$i]}`, or its values with `for x in @s`" |
| `fn f { echo $(keys A); }` | SB5025: "… use the out-param form `keys A k` — `keys` needs a map, so each call must pass one as `A`" |
| `keys @m names` | SB5062: "Use a bare map name (`keys m names`) — a splat carries values, which have no keys" |
| `keys @s names` | SB5062: "… — a splat carries values, which have no keys. In any form, `keys` needs a map: `s` is an indexed array — …" |
| `str x=a`, then `echo $(keys $x)` | SB5062: "… — `$x` expands to a value, which has no keys. In any form, `keys` needs a map: `x` is not a map — only maps have keys" |
| `fn f { keys @A k; … }` | SB5062: "Use a bare map name (`keys A k`) — a splat carries values, which have no keys. `keys` needs a map, so each call must pass one as `A`" |
| `keys 1 k`, `keys @m "x"` | SB5062: "Use a bare map name (`keys m k`)" |

SB5062 keeps the author's target only when it is a name. 704's in-function
advice omitted `array x;` because the semantic batch sees a local by its
bound name, which begins `__`, and took it for a scratch name.
`snapshot_declaration` now asks `names.original()` first.

## Choices I report to DG

- **One enforcer.** A top-level slot or `args` is judged where the resolver
  meets it, not by lists of positions, so a form added later is covered
  without a list to extend.
- **SB5080 is structural** and covers attest binders. It now exits before
  the semantic batch, so it masks what that batch would also say: an
  uncalled function's `for A in x y` was SB5066 and SB5080, and is SB5080
  alone.
- **The `keys` advice** gives the repairs only where they can work, and
  otherwise the reason. A splat or `$` operand is quoted back by its own
  name only where that name can have keys: a map gets the repair, a slot
  the repair and the condition on each call, anything else the reason. An
  operand that is no name gets the template `m`, and a target that is no
  name `k`, as journal 704's sentences do where the user named nothing.
- **An uncalled function's `keys A k` compiles**, as does its
  `for k in $(keys A)`. No call has chosen the slot's kind, so I see nothing
  to reject; it was judged an indexed array. A called function's slot is
  still judged by what its calls pass.
- **`=args` gets the copy advice**: `array a=(@args)`, then pass `=a`.
- **SB5011** now says a name is "neither a sash intrinsic nor a function".
  It said "not a sash intrinsic", which a user function also is not.
- **`bsx.10` moves from SB5031 to SB5024.** A top-level `args` is told where
  the command line is, not to assign a write-protected array.
- **`(g s)`, `(g $s)`, `(g ${q[0]})` and `(wait s)` owe a DD#77 D1
  disposition**, as `s + 1` and `$(( ${q[0]} + 1 ))` already did.
- **The sexpr predicate agrees with lowering by hand.** Stubs U and W pin
  that agreement for a user function's arguments and `wait`'s; neither
  would notice a new intrinsic. One classification asked by both would tie
  them, which I filed as
  [`tie-sexpr-operand-predicate-to-lowering`](../tasks/tie-sexpr-operand-predicate-to-lowering.md)
  (P4).
- **The `len` advice drops `len $a`**, which SB5064 or SB4030 rejects, and
  `keys $m`'s advice says that `$m` expands to a value.
- **DD75 §3** strikes `$(len a)` as a loop bound, which DD#72 rule 3 made
  SB4035, and names `(len a)`.
- **`KeysScope` mirrors the resolver's binder shadowing**, which b13 (below)
  says is wrong. The task names it as a site to change with that fix.
- **Doubles I left**, each a true statement about a second fault: at top
  level, `read A[0]` is SB5065 and SB5057; `echo $(keys A)` is SB5025 and
  SB5065; `"$(keys A)"` is SB5026 and SB5065; `$(len @A)` and
  `$(join A[0])` are SB5062 and SB5065; `keys A k`, then `echo @k`, is
  SB5065 and SB5030. The three `keys` rows' `args` forms pair with SB5024
  instead. Elsewhere: `argv v`, then `echo $v`, is
  SB5020 and SB5064; `(min 1 $q)` is SB5011 and SB5064; `(v q)` is SB4030
  twice; `keys $m` is SB5062 and SB5064; `keys @m "x"` is SB5062 and
  SB5063. A multi-binder SB5080 reports each binder.

## A question for DG

Should `f =args` be legal? As I read DD#100 Part E, a slot is the caller's
collection and the callee "may **modify** a mutable actual". `args` is
immutable (DD#92), so a legal `=args` would need each callee's writes to
that slot rejected. The copy costs one line, and 705 only changed the advice.

## Found on the way

[b13](../tasks/bug-attest-binder-shadows-visible-name.md) (P2). An
attest-all binder may reuse a visible name, which DD#61's struck permission
and DD#86's no-shadowing rule forbid. `str x=hello`, then
`attest x in a [[ -n $x ]]; echo "$x"`, prints `hello`. `attest a in a …`
is SB4030 "`a` is introduced nowhere", which is false.

[b14](../tasks/bug-arith-strlen-operand-skips-taint.md) (P1). The
arithmetic spelling `(strlen $t)` reads a tainted string without attest:
`echo $(( (strlen $t) ))` compiles and prints `5` for `hello`, and
`(( (strlen $t) > 3 ))` branches on it. The capture spelling
`$(strlen $t)` is SB5020, and DD#102 rules 2 and 3 say both spellings get
ordinary taint checks. The validator's arithmetic taint walk visits only
expansions, and its doc comment says a tainted int cannot be built; the
SSA backstop exempts `StrLen` at a use. This is the same on `60582efc`;
705 does not touch the path.

[b15](../tasks/bug-builtin-advice-quotes-non-collection.md) (P3). SB5062's
`len` and `join` sentences quote a non-collection back as a collection
name: `str s=x`, then `echo $(join $s ,)`, is advised `join s SEP`, which
SB4030 rejects. SB4030's own `join` sentence advises splatting a
collection, which SB5062 rejects. Every probe is the same on `60582efc`.

**m12.** `y=$(map cm=([a]=1); x=$(keys cm); echo "$x")` is an ICE at
`transform/stmt_handlers.rs:781`, before and after. It is the shape of a
row already in
[the capture-body splat task](../tasks/bug-splat-check-skips-capture-bodies.md).

**A capture body's binders** compiled on `60582efc`; they are SB5080 now,
through `child_bodies()`. `csc.26` pins that walk for a `for` binder, and
`cf.n24`-`cf.n28` pin the attest kind.

**My own errors, caught before landing.** I first wrote that `$A` in an
attest predicate read the slot; the probes showed it reads the binder.
`sx.41`'s first comment claimed a slot read as 0; only a slot holding ints
printed `1`, so `sx.50` pins that one. The comments of `100.50` and
`100.62` misquoted SB5031. My first corpus comparison compared exit codes
and diagnostic codes only; auditing the text found three sentence changes,
now pinned by `75.33`, `75.37` and `75.224`, and `75.218`'s target became
`names` so the template cannot pass for it. A second audit, after gate 5,
found a fault I had introduced; it has its own section after Corpus.

## Specs

`plan=` rises by 66 per mode: `types.sh` 574 → 606, `collparam.sh` 186 →
203, `control_flow.sh` 171 → 176, `taint.sh` 561 → 563, and
`arithmetic.sh` 500 → 510. SB5025, SB5062, SB5064, SB4030 and SB5011 each
have many sites, so the specs assert the sentence that distinguishes this
one.

| Ids | File | Checks |
|---|---|---|
| `75.198`-`75.204` | `types.sh` | SB5025 on an indexed array, a declaration, a scalar, a slot and `args`; `75.203` runs the in-function advice in a loop; `75.204` is a control |
| `75.205`-`75.214` | `types.sh` | SB5073 on the same operands, siblings, a splat, a literal, and captures |
| `75.215`-`75.217` | `types.sh` | SB4030's for-in and out-param sentences |
| `75.218`-`75.220`, `75.224` | `types.sh` | SB5062's operand advice and its target |
| `75.225`-`75.229` | `types.sh` | SB5062's `keys` advice by the operand's kind, in each function's own scope |
| `75.221` | `types.sh` | an uncalled function's `keys A k` compiles |
| `75.222`, `75.223` | `types.sh` | SB5064 for `${a}` and `${m:-d}` |
| `100.46`-`100.50` | `collparam.sh` | a top-level slot or `args`: `unset`, arithmetic |
| `100.51`-`100.53` | `collparam.sh` | SB5064 for `$A`, `${A:-d}` and `$args` |
| `100.54`, `100.55` | `collparam.sh` | `=args`'s advice, and the copy run as a control |
| `100.56`-`100.62` | `collparam.sh` | the remaining top-level positions: `join`, `(len A)`, `A[0]`, `keys` |
| `cf.n24`-`cf.n28` | `control_flow.sh` | SB5080 for attest binders |
| `93.64`, `93.65` | `taint.sh` | `attest s (( n = (s) ))` binds a valid integer and fails the gate otherwise |
| `sx.41`-`sx.50` | `arithmetic.sh` | collections and parenthesized strings as operands |

Edited: `75.33` and `75.37` assert their sentences, `sx.19`, `sx.20` and
`sx.23` SB5011's, and `bsx.10` SB5024.

## Negative control and reversions

On `60582efc`, in native and in C, exactly 70 ids are red across the five
files: the 66 new ids except the controls `75.204` and `100.55`, and the six
edited ones. Nothing else in those files is red. After the SB5062 fix I
re-ran `types.sh` in full on `60582efc`: 33 red in each mode, as predicted.

I ran 21 reversion stubs on a copy of the tree in a second worktree, one
build each, predicting the red set before each run. I ran them in native
only; the negative control covered both modes.

| Stub | Change | Red |
|---|---|---|
| A | `SplatCx` takes every operand for a map | `75.198`-`75.202` |
| Bmap | `KeysScope` does the same | `75.205`-`75.210`, `75.212`-`75.214` |
| Bown | function bodies own no declarations | `75.209`, `75.213` |
| Bleak | a capture's declarations outlive it | `75.214` |
| Btmpl | a literal operand is quoted back | `75.211` |
| Ctext | SB4030's old sentence | `75.215`-`75.217` |
| Cslot | an uncalled function's slot is judged | `75.221` |
| D | no `keys` spelling advice | `75.218`-`75.220` |
| M1 | unbound inputs unreported | `100.16`, `100.19`, `100.46`-`100.50`, `100.56`-`100.62`, `75.25`, `75.26`, `bsx.10`, `cov.141`, `slotassign.12`, `slotassign.13` |
| M2in | slots and `args` are not collections to SB5064 | `100.51`-`100.53` |
| M2sp | SB5064 checks only `$a` | `75.222`, `75.223`, `100.52` |
| M3 | attest binders not gated | `cf.n24`-`cf.n28` |
| M4 | collections not judged in arithmetic | `sx.41`-`sx.46`, `sx.49`, `sx.50` |
| M5 | `=args` gets the generic advice | `100.54` |
| scratch | the bound name is tested | `75.203` |
| SB5011 | its old sentence | `sx.19`, `sx.20`, `sx.23` |
| sexpr | no sexpr descended | `sx.46`-`sx.49`, `93.64`, `93.65` |
| W | `wait` not descended | `sx.49` |
| U | a user function's arguments not descended | `sx.46`, `sx.48` |
| X | the old `len` and `$m` sentences, target always `k` | `75.33`, `75.37`, `75.218` |
| Y | the target echoed | `75.224` |

Each matched its prediction exactly; three more, for the SB5062 fix, are in
the section after Corpus. M1's list includes seven existing ids that the
deleted per-position lists used to hold, `100.16`, `100.19`, `75.25`,
`75.26`, `cov.141`, `slotassign.12` and `slotassign.13`, which is the
enforcer taking their place. I ran M1 over the whole suite; `nb.8`-`nb.20`
also went red there, because the stub's worktree lacked a trace artifact
those specs read. With it linked in, they passed.

## Complexity

The hook's limits are three times the means: cc 10.6 and cog 4.3. The
touched functions peak at cog 4 (`flag_collection_scalar_read`, cc 8;
`keys_operand`, `literal_reference` and `run_structural_checks`, cc 7;
`check_operand_spelling`, cc 4). The SB5062 fix's advice functions are
flat: `operand_spelling_advice` and `keys_spelling_advice` are cc 8 at
cog 1 and 2. Those above cc 10.6 are flat dispatchers at cog 1, which the
cog ≤ 2 exemption accepts: `arith_with_role` 14, `arith_int_operand_step`
12, and `expr_with_role` and `check_expr_reads` 11.

## Corpus

I compiled the 560 probe programs I wrote for this task with `60582efc` and
with the tree as committed, running each that compiled. 185 differ, and I
classified each one:

| Change | Count | What |
|---|---|---|
| compiled → rejected | 78 | SB5064 35, SB4030 30, SB5065 7, SB5080 6 |
| rejected → compiled | 7 | `attest s (( n = (s) ))` twice; an uncalled function's slot keys five times |
| ICE → rejected | 15 | SB5065, for the second table's ICE rows |
| ICE → ICE | 1 | m12, above |
| rejected → rejected | 84 | another code or a coded backstop; below |

No program that compiled on both changed its output. The 84 rejected by
both:

| Change | Count |
|---|---|
| SB4030 → SB5062, the `keys` operand-spelling advice | 15 |
| SB5043 arity errors → SB5064, naming the `$args` that caused them | 8 |
| → SB5024 for a top-level `args`: from SB5031 7, SB4030 4, SB5066 1 | 12 |
| → SB5080 alone, which now exits before the semantic batch | 18 |
| SB4030 → SB5065 3 or SB5064 2; one SB5050 → three SB5065 | 6 |
| a second code added, as in the doubles above | 20 |
| a repeated SB5065 dropped, in `$(len @A)` | 1 |
| a false SB5054 → the true SB5098: the predicate's arithmetic calls a function | 1 |
| a backstop error with no code → SB4030 2, SB5020 1 (a tainted `(t)` in an attest predicate) | 3 |

Three of the 20 are a capture body's `keys @m k`, which SB5062 now reports
beside the capture's SB5020.

## The advice I made worse, caught before landing

After gate 5, I audited the SB5062 text of the 15 programs that moved from
SB4030 to SB5062. The corpus comparison had checked codes, and the codes
were right. The text quoted every splat or `$` operand back as a map name,
whatever its kind. That was the capture form's sentence on `60582efc` (the
`$(keys @s)` row of the first table), and extending SB5062 to the statement
form carried it there: `keys @q names`, with `q` an indexed array, was told
`keys q names`, which SB4030 rejects as written. On `60582efc` that
statement was SB4030's "`` is not a map": no name, but no false repair. The
corpus held no indexed array or scalar in that form. Its slot operands, in
`sp5/d4` and `sp5/h6`, showed the fault: the map repair without the
condition it puts on each call.

`check_operand_spelling` now walks every body with its function scope and
asks `SplatCx`, as SB5025 does, so each operand is judged by its own
binding, and `slot_requirement` states a slot's condition for both. The
advice table above has the rows.

- **Specs.** `75.225`-`75.229` assert the `keys` sentence for an indexed
  array's splat, a scalar's `$s`, `args` in a function, a name introduced
  nowhere, and sibling functions' same-spelled locals. `75.220` now
  asserts the slot's condition.
- **Negative control.** All six are red on `60582efc`.
- **Stubs**, in native, each matching its prediction:

  | Stub | Change | Red |
  |---|---|---|
  | S1 | every operand taken for a map | `75.220`, `75.225`-`75.229` |
  | S2 | a slot taken for a map | `75.220` |
  | S3 | no function scope | `75.220`, `75.227` |

- **Corpus.** Of the 15, only `sp5/d4` and `sp5/h6` read differently: they
  gain the slot's condition. The whole corpus rerun is otherwise identical
  by codes and outputs.

[b15](../tasks/bug-builtin-advice-quotes-non-collection.md) is the same
fault in SB5062's `len` and `join` sentences, which 705 does not touch.

## Gate

`mk -p 1 test` passes 310 compiler unit tests and 27 converter and 20
expand tests. Journal 705 adds no unit test.

`NEW=10 FLIPS=0 RETIRED=0 mk -p 1 gate` passed after the SB5062 fix: rows
8138576-8152923, 14348 checks, 14326 passing and 22 C skips, with no
failures, flips, retirements or ghosts. That is 704's 14216 plus 132. Five
earlier gates on the working tree had recorded the other 122 first-ever
ids, so I checked the list across all six: the first-ever ids from row
8066922 on are exactly the 66 new ids, in both modes. Gate 5's figures,
before the fix, are superseded. A doc comment reworded after the gate
leaves the compiler binary byte-identical. The label `60582efc` is the
pre-commit HEAD under which the working-tree sweep ran.
