title: "Reject using `if`, `while`, `until` and `for` statements as result producers"
status: done
outcome: pushed
priority: P3
kind: compiler
component: [sash]
rc: blocker
depends: []
gates:
  - "DD68's no-result rule rejects consumed control-flow statements through conditions, negation, status returns and logical-list decisions in native and C, independently of taint checking"
  - "otherwise legal unconsumed final actions and sequential statement prefixes remain valid; consumption propagates to a list tail only when its result is required"
  - "ordinary inner condition handling, body checks, explicit function returns, capture output and pipeline/reader contracts are preserved"
  - "update parse_negated's task citation and take a current fixture census; changed bng.24 contracts use fresh ids, while group-only bng.22/bng.23 migration retains its group-retirement owner"
  - "focused before-binary and targeted reversion controls prove the result-use guard and its boundaries; the predicted ordinary gate passes"

## Decision settled, 2026-11-09

DG rejected consumed compound results, emphasizing that sash separates
expression contexts from statement contexts to make procedural code
easy to reason about. DD68 is authoritative; DD55/DD70/DD74/DD95 and
journal 597 record the consequences. This task keeps its slug and P3
priority as implementation work, not an open policy question.

## Accepted rule

`if`, `while`, `until` and `for` have no result. Neither the final
condition nor the final body command supplies an implicit value or
status; empty/skipped paths do not synthesize success. Brace/keyword
spellings, C-style `for` and the conditional-block shorthands follow
the same statement/result distinction.

Reject consuming the compound's result: a condition, `!`, a status
return producer, or a logical continuation decided by that result.
Additional marks, redirects, conditional paths or body placement do
not make a result appear. General groups and compound suppression
already have separate refusal owners.

Use DD74's actual consumer boundary, not the old option A's overbroad
"either operand" wording. An otherwise legal final action in a
statement-level logical list is not a predicate. ~~Historical c8
(`cmd && if ...`) therefore remains legal;~~ (c8 is refused; see
below.) c10's consumed condition tail does not. A middle clause
supplies the following connector's decision, and the final clause
supplies the result when the enclosing list is itself consumed. A
non-final member of an otherwise legal sequential condition list
remains a statement.

Normal conditions inside the statement still supply their own
handling status. Body commands keep their checks, including the last
one, and no new status permission follows the compound. Explicit
returns inside bodies belong to their enclosing function. A function
can perform the work and return an explicit status; this neither
changes return kinds nor adds a compound-statement forwarding form.

An otherwise legal capture may contain control flow and produce
stdout; the capture, not its `if`/loop, supplies the value. Preserve
pipeline aggregate status, reader-loop behavior and function/process
boundaries under DD55/DD122. This rule does not turn every statement
inside a result-producing operation into an expression.

No new diagnostic code or lowering architecture is selected here.
Keep source-form/result classification distinct from internal
sequence/body carriers, including arithmetic and loop desugaring.

## Group boundary settled, 2026-11-09

DG retired general command groups and accepted both conditional-block
shorthands: `cmd && { a; b }` is `if cmd { a; b }`, and
`cmd || { a; b }` is ~~`if ! cmd { a; b }`~~ `if cmd { } else { a; b }`
(DD70, journal 596; DG chose the `else` mapping on 2026-12-29).
`retire-command-groups` owns enforcement, including `! { ... }` and
`return { ... }` refusals. Those are no longer choices in this task.

An allowed right-hand block is the corresponding `if` body, not a
group with its own status. This task now owns enforcement of the
no-result rule on those `if` statements too. Coordinate with the
group-retirement task so a consumed shorthand does not retain the old
group's implicit status.

## Historical measurements (2026-10-27; not rerun)

The evidence below predates the accepted group retirement and has not
been rerun. DD#68 rejected a group condition (SB4027), and F1+F4 extended
that to a negated group in a header (journal 537). Other compound
commands were accepted as an `if`/`while` condition, as the right
operand of `&&`/`||`, and under `!`. In those positions their status is not
bash's, and a failing command in the body still aborts the program. Outside
a header, a group under `!` was accepted too (see the historical table).

Found 2026-10-27, while porting F1+F4 (journal 537). Pre-existing: the
results below are the same at `8e28c61` (before F1+F4) and with F1+F4, in
both backends.

| Id | Program | sash | bash |
|---|---|---|---|
| c1 | `if if /bin/true { /bin/true } { echo y } else { echo n }` | y | y |
| c2 | `if while /bin/false { /bin/true } { echo y } else { echo n }` | n | y |
| c2b | `int i=0` then `if while (( i < 2 )) { i+=1 } { echo "y$i" } else { echo "n$i" }` | n2 | y2 |
| c3 | `if for x in a { /bin/false "$x" } { echo y } else { echo n }` | aborts: `/bin/false: command failed (exit 1)` | n |
| c3t | c3 with `/bin/true` | y | y |
| c4 | `if ! for x in a b { /bin/false "$x" } \|\| /bin/true { echo y } else { echo n }` | aborts | y |
| c5 | `if ! while /bin/false { /bin/true } { echo y } else { echo n }` | y | n |
| c8 | `/bin/true && if /bin/false { /bin/true }` then `echo after` | after | after |
| c9b | `fn f { return ! if /bin/false { /bin/true } }` then `if f { echo y } else { echo n }` | y | n |
| c10 | `if /bin/true && for x in a { /bin/false "$x" } { echo y } else { echo n }` | aborts | n |

sash's status for a compound is that of the last condition it evaluated.
bash's is that of the last body command, or 0 when no body ran. Body
commands keep their statement-level check, so c3, c4 and c10 abort where bash
takes the else branch.

The same compounds are rejected in neighbouring positions:

| Id | Program | Result |
|---|---|---|
| c9 | `fn f { return if /bin/false { /bin/true } }` | SB4014 1:15 "return: expected a status producer (a command, `[[ … ]]`, or `(( … ))`)" |
| e1 | `if /bin/false { /bin/true } && echo y` | SB4023 1:1 "`&&` / `\|\|` on a compound command isn't allowed — wrap the compound in a function" |
| e2 | `if for x in a { /bin/true } && /bin/true { echo y } else { echo n }` | SB4023 1:4 |
| e3 | `while /bin/false { /bin/true } \|\| echo alt` | SB4023 1:1 |
| c6 | `! while /bin/false { /bin/true }` then `echo after` | SB4018 1:1 |
| c7 | `/bin/echo a \| ! while readline x { /bin/true }` | SB4022 1:17 "a negated `while` isn't allowed as a pipeline's last stage" |

So SB4023 rejects a compound only as a left operand. `!` hides it there
(c4), and a right operand is accepted (c8, c10). `return` rejects a compound
(c9), but `!` hides it there too (c9b). F1+F4 changed only c6 and c7: at
`8e28c61` c6 gave SB4018's old advice, and c7 panicked at
`stmt_handlers.rs:1011` ("a compound command reached a pipeline stage").

Only bng.24 (spec/errors.sh) pins a compound condition as a positive:
`if ! for x in a b { echo $x } || /bin/true { echo y }` prints `a`, `b`, `y`.

### Groups under `!` (historical; rejected since journal 749)

SB4027 covers header conditions only (DD#68's 2026-10-26 addendum). Where no
body follows, a group under `!` is still accepted, as an `&&`/`||` left
operand and as a `return` producer. bng.22 and bng.23 pin g1 and g2 as
positives.

| Id | Program | sash | bash |
|---|---|---|---|
| g1 | `! { /bin/false } && echo y` | y | y |
| g3 | `! { /bin/false; /bin/true } && echo y` then `echo after` | aborts: `/bin/false: command failed (exit 1)` | after |
| g4 | `! { /bin/true; /bin/false } && echo y` then `echo after` | y, after | y, after |
| g2 | `fn f { return ! { /bin/true } }` then `if f { echo y } else { echo n }` | n | — |

Without the `!`:

| Id | Program | Result |
|---|---|---|
| g1t | `{ /bin/false } && echo y` | SB4023 1:1 |
| rt1 | `fn f { return { /bin/true } }` then `if f { echo y } else { echo n }` | SB4037 1:1: the body parses as a bare `return` followed by a separate group (`q-statement-form-residuals`, Q1) |

So `!` hides a group from SB4023 exactly as it hides a loop (c4). A group's
status is its last command's, as in bash, so g1 and g4 agree with bash. Its
earlier commands keep their statement-level check, so g3 aborts where bash
prints `after`, as c3 does. Without the `!`, `return` never sees a group
(rt1), so it cannot reject one as it rejects `if` (c9). bash's `return`
takes no producer, so g2 has no bash result.

A right-hand conditional block is now settled separately:
`/bin/false || { echo a; echo b; }` (bc.g4, spec/brace.sh) is `if`
sugar, not a surviving command group. Q3 of
`q-statement-form-residuals` records that same boundary.

The consumed-compound rows of `bug-sb5012-sb5094-nested-body-flow`
now require refusals here, while group-only rows belong to retirement.
That task remains open for its still-legal bodies. An earlier syntax
or result-kind refusal does not prove a nested-flow repair.

Filed under DG's rule for the port that questions and uncovered cases become
backlog tasks.

## Implementation evidence

The no-result choice replaces the former alternatives of assigning
last-test/last-body results to every compound, or keeping results only
for `if`. Normal body checking is unchanged. The accepted rule does
not reject an unconsumed statement tail merely because it follows a
connector.

Use real CLI controls in both backends, with and without taint
checking. Pin direct, negated, returned and list-tail consumers,
including an effectful body and a path where no body runs. Pair a
consumed tail with an otherwise legal unconsumed action. Preserve
inner condition/status handling, explicit returns inside bodies,
ordinary captures and reader pipelines.

Measure the current fixtures before predicting the migration. The
historical c8 is a preservation, not a new refusal. c1-c5, c9b, c10
and their variants require refusals; existing c9/e1-e3/c6/c7 refusals
are controls, not evidence that the formerly accepted paths were
guarded. A stage or group diagnostic must not masquerade as proof of
the new result-use guard.

Review bng.24 and any other affected positives at implementation time.
Use fresh ids above the database high-water marks for changed
contracts, and preserve independent body/flow assertions in legal
forms before retiring their old spellings. Prove the new refusal with
before-binary and appropriate reversion controls, then run the gate
with measured predictions. No current impact count is inferred from
these historical tables.

Probes: `files/port-f1f4-probes.tar.gz`, directories `cq/` (c1–c10, c2b,
c3t, c9b), `sq3/` (e1–e3) and `wr2/` (g1–g4, g1t; rt1 is `rpt`).

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: the DD68 rule (journal 597; 0eec0d96 was docs-only) is
not implemented. `if if /bin/true {…} {…}` prints y; `return ! if /bin/false
{…}` makes `if f` take the true branch; the bng.24 shape `if ! for x in a b
{…}` with an or-listed `/bin/true` also runs. parse_negated
(parser.rs:1609-1663) still defers to this task. A compound as the left
operand of an and/or list is already SB4023.

## DD139, 2026-12-13

[DD139](../decisions/DD139-capture-single-producer.md) rule 2 refuses
control flow inside a capture
([journal 714](../journal/714-captures-hold-one-producer.md)). That
supersedes the paragraph beginning "An otherwise legal capture may contain
control flow". An `if` or loop that produces output now runs inside a
function, and in `$(f)` the function supplies the value, so gate 3's
"capture output" means a function's output. This task records no capture
rows. The refusal belongs to
[enforce-capture-single-producer](enforce-capture-single-producer.md),
which landed in journal 716, not to this task's result-use rule.

## Group retirement landed, 2026-12-29

`retire-command-groups` landed (journal 749). Every source group
other than the two shorthands is SB4082. bng.22 and bng.23 retired;
bng.27 and bng.28 pin `! { … }` and `return ! { … }` as refusals, and
brace.sh bc.h24 pins `return { … }`. The shorthands are parsed as their
`if` statements, so this task's rule reaches them with no group status
left to retain: `return a && { b }` is already SB4014 (bc.h16).

The csfx suffix specs (errors.sh) moved off groups onto vehicles that
are themselves refused. csfx.4-csfx.7, csfx.10 and csfx.20 put `&` or a
redirect on `! if …`, and csfx.8 on a negated loop in a header; this
task refuses those vehicles. (csfx.17's `- if …` is already refused at
the `-`, after the suffix.) Each asserts SB4024 (`&` on a compound) or
SB4021 (a redirect on a compound) at a pinned column. If the result-use
refusal fires first, move the vehicle so the suffix diagnostic keeps its
pin; an unnegated compound carries the suffix (csfx.3's loop under `&`,
csfx.13's `if` with `2>f`).

## c8 refused, 2026-12-29

DG refused c8. A compound is no longer an `&&`/`||` operand anywhere,
including the unconsumed final action of a statement-level list
(`/bin/true && for x in a { … }`). The conditional-block shorthand is
the repair: `cmd && { for x in a { … } }` is `if cmd { … }`. Otherwise a
statement-level list's right operand stays an action, so
`cmd || exit 1` and `[[ -z $x ]] && x=dflt` are unchanged.

DG also said he would reject `if for x in a { … }; /bin/true { … }` in
review, and asked whether conditions should take DD139's capture
limits: one status producer per condition slot. DG accepted the
recommendation that followed: *"yes to recommendation; implement"*. That is
DD143.
Probes taken for it:
- A non-final `(( a > 10 ))` in a condition list compiles and its result
  is dropped. With a=7, `if (( a > 10 )); /bin/true { echo y }` prints y.
  As a bare statement the same comparison is SB5007. Fix this whichever
  way the question is ruled.
- `printf 'a\n' | while readline x; [[ ${x:!} != END ]] { … }` loops
  forever after EOF. The non-final `readline`'s EOF is discarded, as a
  bare `readline`'s is (`q-read-error-channel`).

## Resolution, 2026-12-29

Landed in native and C as journal 750 records. DD143 states the rule for
every status slot: a condition, `!`'s operand, `return`'s producer and an
`&&`/`||` operand. A slot holds one status producer, so a `;`/newline list
of statements is refused, and so are an `if` (including both block
shorthands), a loop, a pipeline ending in a reader loop, and a control
transfer. A statement's own list ends in an action, so `cmd || exit 1`
stays legal. Each refusal is SB4083, at parse time.

- c1-c5, c9b, c10 and c8 are refused; bng.24 retired, and slot.5 pins its
  shape.
- Both probes above are lists, so both are refused at the second
  statement.
- csfx.4-csfx.8 retired: the `!` is refused before the `&`, so it has
  nothing left to hide. csfx.25-csfx.28 move their contract onto an `&&`
  list, which still does not hide a compound from `&` (SB4024). csfx.10 and
  csfx.20 keep SB4021, because a redirect is read with the compound.
- 35 ids retired and 33 added; journal 750 lists them with the controls.

Narrowing the AST's condition to one statement is
[narrow-condition-carrier](narrow-condition-carrier.md).
