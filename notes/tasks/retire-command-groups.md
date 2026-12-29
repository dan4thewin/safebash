title: "Retire command groups; keep `&&` and `||` blocks as `if` sugar"
status: done
outcome: pushed
priority: P3
kind: compiler
component: [sash]
rc: blocker
depends: []
gates:
  - "implement DD55/DD68/DD70/DD95's accepted conditional-block sugar and general-group retirement in native and C"
  - "both shorthands match their explicit `if` counterparts for evaluation, scope, checking, status/latches, taint flow and control transfers"
  - "retired source groups reject through marks and all former placements, with advice for ordinary statements, an `if` or a function as appropriate"
  - "take a current parser-derived fixture census; migrate changed contracts to fresh global ids without losing coverage of still-legal bodies"
  - "before-binary and targeted reversion controls independently pin the refusals and sugar equivalence; the predicted ordinary gate passes"

DG, 2026-10-30 (`q-suppression-on-user-functions`, "Rulings, 2026-10-30"):

> a multi-statement group is essentially a user function without a name -
> I don't think I see any reason to support the groups. the foo || { a; b }
> can be allowed as a sugaring of if ! foo { a; b }.

DG accepted the symmetric `cmd && { a; b }` shorthand on 2026-11-09.
DD55/DD68/DD70/DD95 and journal 596 record the combined policy. The
decision is settled; compiler implementation remains open in this task.

## Accepted rule

```sh
cmd && { a; b }          # exactly: if cmd { a; b }
cmd || { a; b }          # exactly: if cmd { } else { a; b }
```

DG chose the `else` mapping for `||` on 2026-12-29, over the earlier
`if ! cmd { a; b }` (journal 749).

The right-hand braces open the corresponding `if` body, not a general
command group. Use ordinary `if` scope and checking, without a new
function or process boundary. The condition runs once and only the
selected body runs. Body failures retain ordinary implicit checks,
including on the body's last command; condition handling does not
reach into operands or called bodies.

Status values and availability, DD126 latches, taint/attest flow,
bindings and `return`/`break`/`continue` must match that `if`. In
particular, the `||` block is that `if`'s `else` body, so `$?` there
reads the command's own failed status, as in any `else`; there is no
special raw-status rule merely because the source uses `||`.
There is no new status permission after the construct.

General source groups reject: standalone, under `!` or `-`, as return
producers, stages, background jobs or redirected commands, including
inside other bodies. No wrapper or placement revives them. Ordinary
function, capture, control-flow and dispatch bodies remain legal under
their own rules. A literal quoted brace is not a group.

DD95 still rejects mixing `&&` and `||` in one list. The body's own
lists are separate, so `cmd && { other || recover }` follows
`if cmd { other || recover }`, not mixed-list grouping. Header braces
still delimit the body under DD68. Do not make a block an independent
status producer. DD68's 2026-11-09 ruling now makes every `if`/loop a
resultless statement; `q-compound-as-condition` owns enforcement.
Coordinate the two changes so a consumed shorthand cannot retain a
group's old status, while an unconsumed final action stays legal.

The diagnostic code and internal representation are implementation
work, not unresolved language choices. Advise inlining ordinary
statements or naming a function as appropriate; a former group stage
or redirected group needs a function, not another group spelling.
Do not delete internal body/carrier machinery merely because source
groups go: functions, readers and parser-generated arithmetic/loop
sequences still need their existing semantics.

## Historical inventory (2026-10-30, not remeasured)

The recorded `parse_group` (parser.rs:1365–1380) accepted a `{ … }`
group in five places:

- as a statement: bc.g4–bc.g8 (brace.sh:180–207);
- after `||` or `&&`: 55.51–55.56 (errors.sh:1475–1502) and 18.8
  (functions.sh:85);
- as a pipeline stage (`c-compound-pipeline-stage`);
- under `-`: p518.22/.23 and csfx.17. A `-` never prefixes a compound
  any more, which is `retire-suppression-on-compounds`;
- with a redirect: csfx.17 (`compound-redirects`).

Journal 453 has the history of the brace token.

## Implementation evidence

Take the fixture census when implementation starts, from the parser
rather than a text grep. A grep for `|| {` / `&& {` also matches dispatch
bodies; it found 88 lines in 13 files on 2026-10-30, 41 in dispatch.sh.
Those are historical counts, not a current migration or gate prediction.

Pin both shorthands against their explicit `if` forms: success/failure
selection, skipped effects, operand/body failure boundaries, status
reads and control transfers. Preserve legal attest-diversion behavior
and still-required refusals. A new group-syntax rejection is not proof
that a nested-flow defect was repaired; use a still-legal `if` form for
that evidence.

The group-only rows in `q-compound-as-condition` and Q3 of
`q-statement-form-residuals` now have a rule. The former task also has a
settled no-result rule for non-group compounds (journal 597); the latter
now owns the settled statement-boundary/binding-list rule (journal 599).
Preserve its no-extra-separator permission after otherwise legal completed
constructs; it cannot preserve a retired source group merely because
the group has a closing brace.
`compound-redirects`, `c-compound-pipeline-stage`,
`block-falls-through-blind-to-group` and
`compound-condition-abort-catch` are already completed historical
records, not new implementation owners. Retire only their group-only
source permissions; preserve the still-legal function/body mechanisms
and assertions they established.

Coordinate with `retire-suppression-on-compounds` and the nested-status
flow task so an earlier syntax error does not masquerade as proof of
their independent checks. Allocate fresh ids above the database
high-water marks for changed contracts, then predict additions,
retirements, flips and totals from the actual fixture migration.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: the DD55/68/70/95 retirement (journal 596) is not
implemented. A standalone `{ echo z }`, `! { /bin/false } && echo y`, `return
{ /bin/true }` and `- { … }` still compile through parse_group (now
parser.rs:1419-1434; cited 1365-1380). Groups are still pinned by bc.g4-g8
(brace.sh:184-207), 55.51-.56 (errors.sh:1471-1495), 18.8 (functions.sh:85)
and bng.22/.23. `&&`/or-list blocks stay as `if` sugar. A pipe, redirect or
`&` on a group is already refused by SB4022/SB4021/SB4024, which is not
evidence for this retirement.

Note, journal 741: `retire-suppression-on-compounds` landed, so `- { … }`
no longer compiles. It is SB4014 at the `-` in both backends ("`-`
suppresses one command, and a `{ }` group is a compound — put the `-` on
each command inside…"). p518.23 retired with it, and p518.22 had retired
earlier. csfx.17 keeps SB4021, which fires first. The other group
permissions listed above are unchanged.

## Resolution, 2026-12-29

Landed as journal 749 records, in native and C. The parser lowers each
right-hand block straight to its `if`, and refuses every other source
group with SB4082. Its advice depends on where the group sits:

- standalone, or after a closer such as `))`, `]]` or `}`: write the
  commands as ordinary statements;
- under `!`: make the commands a function and negate its call;
- as a stage, redirected or under `&`: make the commands a function;
- straight after a command's words or redirects: quote the `{`, or end
  the statement;
- straight after a binding: end the binding with `;` or a newline, then
  write the commands without braces. A `{` now ends a declaration
  everywhere, not only in a header.

Three gates passed with the predicted counts. The first recorded 68 new ids
and retired 40; the second added bc.h17-bc.h23 and retired 71.9; the third
added bc.h24, which pins `return { … }` (formerly a silent `return`). The old
binary and targeted reversion stubs turned each new guard red. Journal
749 has the census, the accepted consequences and the controls.
