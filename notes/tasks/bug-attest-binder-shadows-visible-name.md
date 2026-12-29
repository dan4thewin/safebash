title: "An attest-all binder may reuse a visible name, which DD#61 and DD#86 forbid"
status: open
priority: P2
kind: bug
component: [sash]
rc: blocker
depends: []
gates:
  - "an attest-all binder that names a binding visible at the attest is rejected, by a diagnostic that names DD#86's no-shadowing rule"
  - "`attest a in a [[ … ]]` reports the reuse, not that `a` is introduced nowhere"
  - "a binder that names nothing visible still compiles, including one name reused by sibling predicates"
  - "the new specs are red on the pre-fix compiler, and a reversion stub turns them red"

# An attest-all binder may reuse a visible name

## Found

Journal 705, on its working tree over `60582efc`, while settling how
`keys` advice should resolve a name inside an attest predicate.

## What

DD#61 rule 2 makes attest-all binders predicate-local under DD#86. Its
binder-scope paragraph once let a binder shadow a name already in scope, and
that permission is struck: "DD#86 governs lexical identity and
no-shadowing". DD#86 says a name is "a global *xor* a local — never a local
hiding a global". The resolver localises the binder anyway, so a binder that
reuses a visible name hides it inside the predicate:

| Program | Outcome on `60582efc` |
|---|---|
| `str x=hello`, then `attest x in a [[ -n $x ]]; echo "$x"` | compiles, prints `hello` |
| the same inside a function, with `x` its local | compiles, prints `hello` |
| a function's `attest x in a …` with `x` a global | compiles, prints `hello` |
| `str k=K; str v=V`, then `attest k v in m [[ … ]]` | compiles; `k` and `v` keep `K` and `V` |
| `if attest x in a [[ -n $x ]]; then echo "ok $x"; …` | compiles, prints `ok hello` |
| `y=$(str x=in; attest x in a [[ -n $x ]]; echo "$x")` | compiles, prints `in` |
| `attest a in a [[ -n $a ]]` | SB4030: "`a` is introduced nowhere" |
| `read v`, then `attest v in v [[ -n $v ]]`, then `echo "$(len v) $(join v ,)"` | SB5020 at `join v`, advising the attest already written: "attest-all it first: `attest … in v [[ … ]]`" |

A `for` header over the same name is a binding of it (DD#86 addendum
2026-09-17): `for x in @a` writes `x`, and the name outlives the loop. An
author who reads `attest x in a` the same way gets the old value of `x`
afterwards, with no diagnostic. The last two rows are loud, but their
sentences are false: `a` is declared, `v` is attested as written, and in
each the binder hid the collection from the operand. Under `--no-taint` the
`v` program gives the `a` row's false SB4030. With the binder `x`, the last
program compiles and prints `1 a b c` for the input `a b c`.

Sibling predicates reusing one binder name (`attest x in a …`, then
`attest x in b …`) compile, and should: neither binder is visible to the
other.

A binder named `A`..`E` or `args` is SB5080 (journal 705), which runs before
resolution; this task is the general rule for every other name.

Two places copy the resolver's current shadowing and must change with the
fix: `bindings::predicate_binders`, which localises a predicate's binders,
and `validate.rs`'s `KeysScope::predicate`, which types each binder as a
scalar that hides the outer name when advising on a `keys` operand
(journal 705). Neither should keep a scope rule the resolver has dropped.

## Open edge

Declarations are collected program-wide (SB5082), so a global declared after
the attest is in scope at it. Whether such a later global also counts as
shadowed is the fix's to settle against DD#86, with specs either way.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: P2 in the status chain (journal 705); every row
reproduces. The global, local and function-global rows print hello; `if
attest` prints "ok hello"; the capture row prints `in`; `attest k v in m`
prints K V; `attest a in a` gives a false SB4030 "introduced nowhere"; `read
v` + `attest v in v` + `join v` gives SB5020 at 3:23; under --no-taint there
is a false SB4030 at 2:1; binder-x prints `1 a b c`; sibling binders compile.

A scalar-subject variant has the same root and is covered by gate 1: `str
v=$(- arg 1)` / `attest v in v [[ -n $v ]]` / `echo "[$v]"` skips the SB4030
("`attest x in v` requires an array or map — 'v' is a scalar") that fires with
binder `x`, and reports SB5020 at 3:6 instead.

## DD139, 2026-12-13

[DD139](../decisions/DD139-capture-single-producer.md) rule 2 has refused
the `y=$(str x=in; …)` row since
[enforce-capture-single-producer](enforce-capture-single-producer.md)
landed in journal 716: SB5113 "not a statement list" at 2:7, alone, in
native and C, with and without taint. Its function form, `fn g { str x=in;
attest x in a [[ -n $x ]]; echo "$x" }` with `str y=$(g)`, compiled at
755ab7be and still does, printing `in` in native and C. That is the
function row's shape. Pin the function form, so DD139's refusal cannot
mask this rule ([journal 714](../journal/714-captures-hold-one-producer.md)).
