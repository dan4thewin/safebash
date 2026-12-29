title: "SB5062's `len` and `join` advice quotes a non-collection back as a collection name, and SB4030's `join` advice offers the splat SB5062 rejects"
status: open
priority: P3
kind: bug
component: [sash]
rc: known
depends: []
gates:
  - "for an operand that is not a collection, SB5062's `len` and `join` sentences do not advise `len NAME` or `join NAME SEP` as a repair"
  - "SB4030's `join` sentence does not advise splatting a collection, which SB5062 rejects (DD#100 Part D)"
  - "the rejection itself is unchanged: every probe below still fails to compile, with SB5062 or a diagnostic at least as specific"
  - "the new specs are red on the pre-fix compiler, and a reversion stub turns them red"

# SB5062's `len` and `join` advice for an operand that is not a collection

## Found

Journal 705, while making SB5062's `keys` advice ask what its operand is
([the keys task](bug-keys-advice-on-non-map-operand.md)). The `len` and
`join` arms of `operand_spelling_advice` have the fault the `keys` arm had.
Every row below is the same on `60582efc` and with 705, which does not touch
these arms.

## What

SB5062 rejects a splat or a `$` value as the operand of `len` or `join`, and
quotes the operand's name back as "a collection name" without knowing what
the name is. For a collection that advice is right. For anything else the
advised line is itself rejected:

| Program | SB5062 advises | Following it gives |
|---|---|---|
| `str s=x`, then `echo $(join $s ,)` | `join s SEP`, the only diagnostic | SB4030 "`s` is not a collection" |
| `str s=x`, then `echo $(join @s ,)` | `join s SEP`, beside SB5079 | the same |
| `str s=x`, then `echo $(len @s)` | `len s`, beside SB5079 | SB4030 "`s` is a scalar; use `$(strlen $s)` for its byte length" |
| `echo $(join $nosuch ,)` | `join nosuch SEP`, beside SB5031 | SB4030 "`nosuch` is not a collection" |
| `echo $(len @nosuch)` | `len nosuch`, beside SB5031 and SB5039 | SB5039 alone |

SB4030's `join` sentence has the converse fault. `check_join_operand` in
`type_check.rs` writes it for every operand that is not a collection, ending
"declare it with `array`/`map` (or splat a collection with `@s`)". DD#100
Part D made a builtin's operand a bare name and no splat, so following the
parenthesis gives SB5062: `join @s ,` for the scalar above, and `join @a ,`
for an array `a` too.

Controls, where the advice is right: for an array `a`, `join @a ,` advises
`join a SEP`, which prints `p,q`; in a function, `join @args ,` advises
`join args SEP`, and `len @A` advises `len A`, which compiles whether or not
the function is called and counts a passed array or map.

Every step is loud, so no program compiles that should not.

## Fix direction

705's `keys` fix is the precedent. `check_operand_spelling` already walks
every body with its function scope and carries a `SplatCx`, whose kinds
answer for each local by its own binding. A `len` or `join` operand that is
a collection there, or a slot or `args` in a function, keeps the repair. Any
other name gets the reason instead of a repair, in the words of the
diagnostic the repair would meet: a scalar's from SB4030
(`check_len_operand`, `check_join_operand`), and an undeclared name's from
SB5039 or SB5031. `check_len_operand` deliberately fires only on a known
scalar, since an undeclared name is SB5039's to report, so the reason has to
tell a scalar from a name introduced nowhere. At top level a slot or `args`
is already SB5065 or SB5024 beside SB5062; whether SB5062 should still name
it there is part of the fix.

The parenthesis in SB4030's `join` sentence goes. Whatever replaces it, if
anything, should be checked by compiling it.

Both are instances of the class that
[`audit-diagnostic-suggested-spellings`](audit-diagnostic-suggested-spellings.md)
closed by hand and
[`harness-diagnostic-advice-compiles`](harness-diagnostic-advice-compiles.md)
would keep closed. The audit's outcome lists `$(join n SEP)` as compiling
clean, which it does for a collection; these rows are the other operand
kinds.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: P3 in the status chain (journal 705); all rows
reproduce, and the array control is correct.
- `str s=x; $(join $s ,)`: SB5062 advises `join s SEP`, and following it gives
  SB4030 "not a collection".
- `join @s ,`: SB5062 + SB5079.
- `len @s`: SB5062 advising `len s`, plus SB5079; `len s` then gives SB4030.
- `join $nosuch ,`: SB5031 + SB5062 `join nosuch SEP`.
- `len @nosuch`: SB5031 + SB5039 + SB5062.
