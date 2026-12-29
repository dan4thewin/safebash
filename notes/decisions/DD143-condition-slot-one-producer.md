title: "DD#143 — A status slot holds one producer"
status: accepted
date: 2026-12-29
depends: [DD31, DD55, DD66, DD68, DD70, DD74, DD88, DD95, DD122, DD128, DD139]

1. A status slot is a position whose status a consumer acts on:
   - an `if`, `elif`, `while` or `until` condition, in either spelling;
   - the operand of `!`;
   - `return`'s producer (DD74);
   - an `&&`/`||` operand that an operator follows;
   - the last operand of a list that fills a slot.
2. A slot holds exactly one status producer:
   - a command: a function call, an external command or a builtin;
   - `[[ … ]]`, or `(( … ))` including DD31's comma form;
   - a pipeline whose last stage is a command;
   - an `&&`/`||` list of producers;
   - DD88's capture-condition, `x=$(cmd)`.

   A `;`/newline list of statements is refused: `if a; b {` tested `b` alone,
   and whatever `a` did was hidden in the header. Join the tests with `&&`, or
   move the statements into a function and test its call.
3. A slot refuses what has no status and what leaves before it has one:
   - `if`, including the `cmd && { … }` and `cmd || { … }` blocks (DD70);
   - `while`, `until` and both `for` forms;
   - a pipeline whose last stage is a reader loop (DD122);
   - `exit`, `fail`, `return`, `break` and `continue`.
4. A statement's own list ends in an action, not a slot, so a control
   transfer may stand last: `cmd || exit 1`, `cmd || return 1`. Nothing else
   in rule 3 may (c8): `cmd && for x in a { … }` is written
   `cmd && { for x in a { … } }`.
5. Each refusal is SB4083, at parse time, at the statement that cannot fill
   the slot. Shapes another rule owns keep that rule's code:
   - a function definition, SB5071;
   - an assignment or declaration other than DD88's, SB4025;
   - a background job, SB4024;
   - a dispatch, SB4028;
   - a `{ }` group, SB4082 (SB4027 in a header);
   - a list in a capture, SB5113 (DD139).

---

# DD#143 — A status slot holds one producer

Decided 2026-12-29 (DG), while settling `q-compound-as-condition` (journal
750). Asked whether the c8 form should stay legal, DG answered: *"yes to
refuse c8; the example if for x in a { ... }; /bin/true { ... } is somthing
I would reject in a PR review; I seem to recall we already have some
restrictions on what can appear in an if condition list (redirects? more?);
discuss possibility of using same limits used for $( )"*. The AI proposed
this rule, which takes DD139's shape for conditions: one producer, with the
repair in a function. DG: *"yes to recommendation; implement"*.

## Why

DD68 gave `if`, `while`, `until` and `for` no result, and DD74 drew the line
between a consumed position and an action. Enforcing that line case by case
left a header able to hold any list of statements, of which only the last
was tested. Two measured consequences:

- `int a=7` then `if (( a > 10 )); /bin/true { echo y }` printed `y`. The
  comparison's result was dropped, although the same comparison as a bare
  statement is SB5007.
- `printf 'a\n' | while readline x; [[ ${x:!} != END ]] { … }` looped
  forever after EOF, because the non-final `readline`'s EOF was discarded.

A slot that holds one producer makes the tested status the only thing the
header does. Work that has to happen first goes before the header, or into a
function whose call is the test, where the function says what it returns
(DD74). A capture already holds one producer for the same reason (DD139).

A control transfer in a slot never supplies a status: `if exit 3 {` exits,
`exit 1 && echo y` exits, and `while break {` leaves the loop before testing
anything. As a statement's last action, though, a transfer is what the list
is for (`cmd || exit 1`), so rule 4 keeps it there.

## Consequences

Measured against the journal 749 binary. Newly refused forms that used to
compile include `if a; b {`, `if a; b; then`, `elif x; y`, `until a; b`,
`if a & b {`, `if a || exit 1 {`, `if exit 3 {`, `while break {`,
`exit 1 && echo y`, `return && echo y`, `p() { return exit 1 }`,
`a && while … {`, `a || if … {` and `if a && if … {`.

- **SB4083 is judged when the statement is parsed**, so it now comes before
  diagnostics of later passes on the same program, and before SB4018 (`!`
  result unused), SB4076 (`-` with nothing to discard) and SB5113 (a capture
  holds one producer) where the shapes overlap: `! exit 1`, `if - exit 1 {`,
  `$(! for …)`.
- **A header that runs to the end of the input** without its body keeps the
  missing-body diagnostic (SB4027, SB4014). The lines it swallowed are not a
  condition anyone wrote.
- **A background job last in a condition** stays SB4024, judged before the
  list rule, so `if a; b & {` keeps that answer. So does a list ending in a
  compound under `&` (`a && if … { … } &`), judged before rule 4 in a
  statement, a condition, a `return` and a capture.
- **`&&`/`||` operands** are judged in order: a compound left of the operator
  is SB4023, a mixed list is SB4053 (DD95), then the slot rule.
- **A header refusal cascades.** As with SB4024 and SB4027 before it, a
  refused header is followed by SB4072 at its body's `}`
  (`bug-parse-error-in-block-cascades-sb4072`).
- **The converter passes a multi-statement bash condition through**, and the
  compiler refuses its output with SB4083; it does not hoist the statements.
- **A pipeline ending in a loop** cannot be a condition or `return`'s
  producer. The advice moves the loop into a function and pipes into its
  call. That call is a forked stage, so the loop's assignments are lost;
  the message says so. Where the loop's writes must land, run the pipeline
  as a statement (`cmd && { a | while … { … } }`) and test what it left.

DD68 rule 6's `break`/`continue` clause for a loop condition no longer has a
source form, since a slot refuses both. The condition is still carried as a
statement list in the AST; narrowing it to one statement is
`narrow-condition-carrier`.

Impl: `parse/parser.rs` (`Slot`, `SlotFault`, `slot_fault`,
`condition_list_fault`, `reject_compound_operand`, `check_and_or_link`,
`parse_negated`, `return_producer_fault`). Specs: errors.sh slot.1-slot.25
and csfx.25-csfx.28; pipe_functions.sh pipeown.50-pipeown.52; taint.sh
dispose.20.
