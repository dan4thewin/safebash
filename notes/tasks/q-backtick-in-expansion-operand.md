title: "Is an unquoted backtick in a `${…}` operand or an `s/…/…/` payload text, or a refused substitution?"
status: done
outcome: decided
priority: P3
kind: question
component: [sash, spec]
depends: []
gates:
  - "DG rules on the FLAG below, and DD67's backtick section records the ruling"
  - "every row under What follows the ruling in both backends, cov.364 and vm.bl18 included"

# An unquoted backtick in an operand or a payload

## Decided, journal 741: no action

DG, 2026-12-26: *"no action on backticks"*. As I read it, every row below
keeps its result: o1-o5 and o7 stay text, and o6 (cov.364) stays SB5076.
Nothing changed, and DD#67's backtick section records the ruling. The
analysis below is kept as found.

## What

Journal 740 made every unquoted backtick SB5076 at its own column, except in
a `${…}` operand or an `s/…/…/` payload, where it is text. Where bash would
run a command, sash prints its source:

| Id | Program | Result |
|---|---|---|
| o1 | `str x=''` / `/bin/echo ${x:-`b`}` | prints `` `b` `` |
| o2 | `str x=''` / `/bin/echo ${x:?`b`}` | exits 1, with `` `b` `` as its message |
| o3 | `str x=abc` / `/bin/echo ${x:s/a/`b`/}` | prints `` `b`bc `` |
| o4 | `str x=''` / `/bin/echo $x:-`b`` | prints `` `b` `` |
| o5 | `str x=''` / `/bin/echo "${x:-`b`}"` | prints `` `b` `` |
| o6 | cov.364: `str x=a` / `echo $x:-`abc`, unterminated | SB5076 at 2:10 |
| o7 | `str x=abc` / `x =~ s/a/`b`/` / `/bin/echo $x` | prints `` `b`bc `` |

All seven give the same result on 31b5eba0, the base of journal 740.

## Two readings

- DD67 rejects backticks "in every position where they were previously command
  substitution", and o1-o4 and o7 are such positions in bash.
- vm.bl18 reads a default word as a `"…"` body, where a backtick has been
  literal since DG's 2026-08-28 ruling. It asserts only that the braced and
  brace-less spellings agree, "so it stays correct if that rule is ever
  revisited".

o4 and o6 disagree under either reading: a terminated backtick in a brace-less
operand is text, and an unterminated one is SB5076.

## Options

- (a) SB5076 at the backtick for every unquoted one in an operand or payload
  (o1-o4, o6, o7). Inside an enclosing `"…"` (o5) or `'…'` it stays literal.
  Quotes are literal characters in an `s/…/…/` field (DD63), so a literal
  backtick there is `\x60` in the pattern. A replacement takes no `\x` escape
  (SB4033), so it uses the function form: `$(- sub $x a '`b`')` prints
  `` `b`bc ``.
- (b) Literal text in every operand and payload, as now. o6 becomes text too.

Recommendation: (a). A bash user reads o1 as running `b`. Printing the source
instead is silently different, and dropping the form was meant to make that
loud.

DG chose neither change (above).
