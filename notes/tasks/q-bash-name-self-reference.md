title: "Does a binder that reads its own bash name count as setting it?"
status: done
outcome: decided
priority: P3
kind: question
component: [sash]
depends: []
gates:
  - "[DONE journal 745] DG decides whether a binder that reads the bash name it binds (`str PATH=/usr/local/bin:$PATH`, `(( SECONDS++ ))`) makes that name the program's own for SB5017/SB5018"
  - "[DONE journal 745, specs rjr.44-rjr.47] if it does not: each such form draws the read's SB5017/SB5018 in both backends, pinned at fresh ids that are red on the before binary, and DD53 rule 5 records the rule"

# Does a binder that reads its own bash name count as setting it?

Filed by journal 744. DG's ruling there: a bash name read "as they would in
bash, i.e. without setting it" is an error like SB5031, and "if the author
explicitly sets it, they should be able to use it" (DD53 rule 5). The
implementation uses SB5031's scope rule. That rule is flow-insensitive: a
binding anywhere in a read's scope makes every read there the program's own,
including a read inside the binding itself.

## Measured, journal 744

Native and `--emit-c` agree (lines separated by `/`):

| Program | Result |
|---|---|
| `str PATH=/usr/local/bin:$PATH` / `echo "[$PATH]"` | prints `[/usr/local/bin:]` |
| `echo "[$PATH]"` / `str PATH=/opt` / `echo "[$PATH]"` | prints `[]`, then `[/opt]` |
| `(( SECONDS++ ))` / `echo "[$SECONDS]"` | prints `[1]` |
| `str P=/usr/local/bin:$P` / `echo "[$P]"` | prints `[/usr/local/bin:]` |
| `echo "[$Q]"` | SB5031 |

The first row is bash's most common `PATH` idiom. It compiles without a
diagnostic, and the program has silently dropped the inherited value. The
fourth row shows that this is exactly what an ordinary name does: a read
before any write gets the meaningful zero (SPEC-outline 3.6).

## Options

(a) **Parity, as now.** A bash name follows SB5031's rule exactly, which is
the ruling's letter ("an error like SB5031"). Cost: the idiom above compiles
and means something other than what its author expects.

(b) **A self-referential binder does not count.** For SB5017/SB5018 only, a
binder whose value reads the name it binds does not make the name the
program's own; another binder still does. `str PATH=/usr/local/bin:$PATH`
alone is then SB5018 at the read, while `str PATH=/opt` followed by
`str PATH=$PATH:/x` stays legal. Cost: a second notion of "binds", narrower
than SB5031's, in the rejected-read walk. It stays flow-insensitive, so the
second row still compiles.

(c) **Flow-sensitive.** Every path to a read of a bash name must first
assign it. This catches the second row too. Cost: a definite-assignment
analysis that sash has for no other name, and a rule that differs from
SB5031's rather than narrowing it.

As I read the ruling, its purpose is to catch a bash name used "as they would
in bash", and (b) catches the commonest such use with a syntactic test.
Recommendation: (b). The second row's shape is rarer, and (c)'s analysis
seems out of proportion to it.

## Decided, journal 745

DG: "in the example str PATH=/foo/bar:$PATH, logically there is a read of
$PATH prior to the setting of PATH which would be an error akin to SB5018."
As I read it, that is (c), not the (b) recommended above: the read precedes
the assignment in the program's flow, which is a definite-assignment rule.
The implementation is `sash/src/validate/name_flow.rs`, and DD53 rule 5 and
its 2026-12-27 addendum record it. The rows above, measured again:

| Program | Result |
|---|---|
| `str PATH=/usr/local/bin:$PATH` / `echo "[$PATH]"` | SB5018 at 1:25 (shape of `rjr.44`) |
| `echo "[$PATH]"` / `str PATH=/opt` / `echo "[$PATH]"` | SB5018 at 1:6 (shape of `rjr.45`) |
| `(( SECONDS++ ))` / `echo "[$SECONDS]"` | SB5017 at 1:1 (`rjr.47`) |
| `str P=/usr/local/bin:$P` / `echo "[$P]"` | unchanged: `[/usr/local/bin:]` |
| `echo "[$Q]"` | unchanged: SB5031 at 1:6 |
