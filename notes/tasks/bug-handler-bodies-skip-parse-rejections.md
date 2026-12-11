title: "EXIT and ERR bodies skip the parser's rejected-construct check: a backtick prints its placeholder, and every dropped operator ICEs in codegen"
status: done
priority: P1
kind: bug
depends: []
gates:
  - "[DONE journal 702, specs handler128.18-handler128.23; h6, h9 and z5 by probe] every construct `check_rejected` reports in a main-list statement is reported with the same code inside an `EXIT { }` or `ERR { }` body"
  - "[DONE journal 702, stub in build A] the new specs are red on the pre-fix compiler, and a reversion stub turns them red"

# EXIT and ERR bodies skip the parser's rejected-construct check

## Resolution (journal 702)

Done. `take_handler` runs `check_rejected` on each statement of a handler
body, as `parse_top_level_item` does for the main list. Specs
handler128.18-handler128.23 pin SB5076 (a backtick), SB4034 (`^^` in EXIT,
`,,` in ERR), SB4003 (`${!y}`), SB4038 (`${s[@]}`) and SB4047 (unrecognised
content), each with no ICE. All six were red on `e24f3ed4` in both modes, and
build A's stub (drop the loop) turns all six red. By probe, h6 (`${x:=z}`)
is SB4034, h9 (`${x@Q}`) is SB4015, and z5 is SB4034 rather than an SB5061
about `@s`.

## Found

Found on `e24f3ed4` while proving that only `arrvals`, `arrvals_default` and
`arrvals_abort` reach validation (journal 702's `splat_spelling` relies on it).

## What

`parse_top_level_item` runs `check_rejected` on each main-list statement. That
walk is how the parser reports the constructs it parses only in order to
reject: a backtick substitution (SB5076), `${!x}` (SB4003), `@`-transforms
(SB4015), the retired `[@]` forms (SB4038), the dropped operator family
(SB4034) and unrecognised trailing content. `take_handler` stores an `EXIT`
or `ERR` body without that walk, so all of them pass the parse:

| Id | Handler body | Outcome |
|---|---|---|
| h8 | `` /bin/echo `date` `` | compiles; prints the literal `` `backtick` `` |
| h1 | `/bin/echo ${s[@]^^}` | ICE in codegen, operator `arrvals_^^` |
| h2 | `/bin/echo ${x^^}` | ICE, `^^` |
| h3 | `/bin/echo ${!y}` | ICE, `!` (and an `--emit-c` ICE) |
| h4 | `/bin/echo ${x&y}` | ICE, `unrecognized` |
| h5 | `/bin/echo ${s[@]}` | ICE, `arrvals_retired` |
| h6 | `/bin/echo ${x:=z}` | ICE, `:=` |
| h9 | `/bin/echo ${x@Q}` | ICE, `@Q` |
| z5 | `array x=${s[@]^^}` | SB5061, describing `@s` |

h8 is silent wrong output; the rest are loud.

## Fix direction

Run `check_rejected` on each statement of a handler body in `take_handler`,
as `parse_top_level_item` does for the main list.
