title: "Is a name whose reads SB5017/SB5018 refuse also refused where it is bound?"
status: done
outcome: decided
priority: P3
kind: question
component: [sash]
depends: []
gates:
  - "DG decides whether binding `RANDOM`, `SECONDS`, `IFS`, `PIPESTATUS`, `HOME` or `PATH` is refused at the binder, or left to the read and dead-variable rules"
  - "if refused at the binder: every binder form below draws one located diagnostic in both backends, pinned at fresh ids that are red on the before binary, and the governing DD records the rule"


# Is a name whose reads SB5017/SB5018 refuse also refused where it is bound?

Moved from `bug-reserved-names-in-arithmetic`'s FLAG when journal 741 closed
that bug. Its question: should writes and declarations of these names be
rejected, as their reads are? The names are `RANDOM`, `SECONDS`, `IFS` and
`PIPESTATUS` (SB5017, "does not exist in sash") and `HOME` and `PATH`
(SB5018, "use $(getenv HOME)").

## Measured, journal 741

When the FLAG was written, `int RANDOM=4; echo "[$(( RANDOM ))]"` printed
`[4]` and `(( SECONDS++ ))` compiled. Journal 726 then refused every read,
and no binder survives now. With a read, the read is refused. With none,
the binder is SB5050, "assigned but never read". Native and `--emit-c` agree:

| Program (lines separated by `/`) | Result |
|---|---|
| `int RANDOM=4` / `echo "[$(( RANDOM ))]"` | SB5017 at 2:6, the read |
| `int HOME=3` / `echo "[$(( HOME ))]"` | SB5018 at 2:6, the read |
| `(( SECONDS++ ))` / `echo done` | SB5017 at 1:1 |
| `int SECONDS=0` / `(( SECONDS++ ))` | SB5017 at 2:1 |
| `fn f { int RANDOM=4; echo "$(( RANDOM + 1 ))" }` / `f` | SB5017 at 1:27, the read |
| `RANDOM=4` / `echo ok` | SB5050 at 1:1 |
| `int RANDOM=4` / `echo ok` | SB5050 at 1:1 |
| `fn f { HOME=x }` / `f` / `echo ok` | SB5050 at 1:8 |
| `readline HOME` / `echo ok` | SB5050 at 1:1 |
| `for HOME in a b { echo x }` | SB5050 at 1:1 |
| `array IFS=(a)` / `echo ok` | SB5050 at 1:1 |

So no such program compiles. What is left is which diagnostic the author
meets first.

## Options

(a) No action. Every program that binds one of these names is refused
already. The cost is the message: a binder with no read is told it is
never read, and adding a read then draws SB5017 or SB5018. SB5050's advice
also treats `HOME` as an ordinary variable.

(b) Refuse the binder itself, at the name. DD125's rule is "a name the
compiler already understands is not the user's to bind" (SB5092); these
names are understood well enough that every read of them is refused. The
binder could take SB5092 under an extended DD125, or carry the read's code.
The cost is a binder check over declarations, assignments, arithmetic
writes, `readline` and `for` targets and function locals, with new specs.
DD125 names "a declaration, assignment, `for` variable, read target, or
`fn` definition" already, so its binder walk may be reusable.

As I read DD125's principle, (b) follows from it, and its message meets
the author at the real problem. Nothing compiles today either way, so (a)
loses no safety.

## Resolution, journal 744

DG chose neither option. His ruling, 2026-12-26: "bash-like names should get
an error like SB5031 if someone tried to use one as they would in bash, i.e.
without setting it, possibly with an addendum that unlike bash, the name is
not special. If the author explicitly sets it, they should be able to use
it." So the names are not reserved at the binder; they are ordinary names,
and the read refusal now covers only a read SB5031 would refuse (DD53 rule 5).

The table above, re-measured; native and `--emit-c` agree:

| Program (lines separated by `/`) | Result |
|---|---|
| `int RANDOM=4` / `echo "[$(( RANDOM ))]"` | prints `[4]` |
| `int HOME=3` / `echo "[$(( HOME ))]"` | prints `[3]` |
| `(( SECONDS++ ))` / `echo done` | prints `done` |
| `int SECONDS=0` / `(( SECONDS++ ))` | compiles |
| `fn f { int RANDOM=4; echo "$(( RANDOM + 1 ))" }` / `f` | prints `5` |
| `RANDOM=4` / `echo ok` | SB5050 at 1:1 |
| `int RANDOM=4` / `echo ok` | SB5050 at 1:1 |
| `fn f { HOME=x }` / `f` / `echo ok` | SB5050 at 1:8 |
| `readline HOME` / `echo ok` | SB5050 at 1:1 |
| `for HOME in a b { echo x }` | SB5050 at 1:1 |
| `array IFS=(a)` / `echo ok` | SB5050 at 1:1 |

Each SB5050 now ends with a note on how bash differs, for example "Unlike
bash, assigning HOME does not change the environment of the commands sash
runs; use /usr/bin/env HOME=… CMD for that (DD#53)". The third row binds
`SECONDS` by reading it; whether such a binder should count is
`q-bash-name-self-reference`. Journal 745 decided that it does not: the read
precedes the assignment, so it is SB5017.
