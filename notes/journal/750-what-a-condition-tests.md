title: "What a condition tests"
date: 2026-12-29

# What a condition tests

Change #2 of the thirteen RC blockers (journal 748):
`q-compound-as-condition`. DG refused c8 (`cmd && for x in a { … }`) and said
he would reject `if for x in a { … }; /bin/true { … }` in review. He then
asked whether conditions could take the limits DD139 puts on `$( )`. I
proposed one status producer per slot, and DG ruled:

> yes to recommendation; implement

DD143 records the rule.

## The rule

A status slot is any position whose status something acts on:
- a condition;
- `!`'s operand;
- `return`'s producer;
- an `&&`/`||` operand that an operator follows.

A slot holds one producer:
- a command;
- `[[ … ]]` or `(( … ))`;
- a pipeline whose last stage is a command;
- an `&&`/`||` list of producers;
- DD88's `x=$(cmd)`.

A slot refuses:
- a `;`/newline list;
- an `if`, including both block shorthands;
- a loop;
- a pipeline ending in a reader loop;
- `exit`, `fail`, `return`, `break` and `continue`.

A statement's own list ends in an action, not a slot, so `cmd || exit 1`
stays legal. Nothing else that a slot refuses may end one. That is c8, and
its repair is `cmd && { for … }`. Every refusal is SB4083, raised at parse
time.

Before this change a header could hold any list, and only its last statement
was tested. `if (( a > 10 )); /bin/true {` dropped the comparison, which as a
bare statement is SB5007 ("arithmetic result unused"). And
`while readline x; [[ … ]] {` looped forever after EOF.

## Where SB4083 fires

There are five raise sites, each with its own advice, and every spec asserts
the full text:

| Site | Example | Advice |
|---|---|---|
| list | `if a; b {`, at `b` | join the tests with `&&`, or test a function's call |
| no status | `if for …`, `! if …`, `return a && if …` | move it into a function that `return`s one |
| reader pipeline | `if a \| while readline x { … } {` | move the loop into a function and pipe into its call |
| transfer | `if a \|\| exit 3 {`, `! exit 1`, `exit 7 && b` | run it as a statement of its own |
| statement's last operand | `a && for …`, `a \|\| if …` | put it inside the block of `cmd && { … }` |

Each site judges in a fixed order:
- **`!`**: a `-` (SB4019), then redirects (SB4021), then a pipe (SB4040),
  then the slot.
- **A condition list**: its shape (SB4027 for a group, SB4028 for a
  dispatch), then a background job last (SB4024), then the slot rule. The
  slot rule applies only once the header's delimiter is reached.
- **An `&&`/`||` link**: a pipeline on the left (SB4023), then a mixed
  chain (SB4053), then the slot.

A list that ends in a compound under `&` stays SB4024 ("`&` on a compound")
in all four contexts, judged before c8.

Since SB4083 is judged at parse time, it now pre-empts later diagnostics on
the shapes where they overlap:
- SB4018 (`!` result unused): `! exit 1`;
- SB4076 (`-` with nothing to discard): `if - exit 1 {`;
- SB5113 (a capture holds one producer): `$(! for …)`.

## Choices made while implementing

- **A reader pipeline's advice.** I chose the function the advice names. Its
  call is a forked stage, so the loop's assignments are lost, and the
  message says so. Where the writes must land, the pipeline runs as a
  statement (`cmd && { a | while … { … } }`), and DD143 says so too.
- **A correction.** Earlier in this session I told DG that a reader
  pipeline's failure could be read from `$?` after `- pipeline`. It cannot:
  `$?` and `$(status)` read 0 there, and an unchecked failure goes to ERR.
  The re-pinned contracts therefore use ERR (pipeown.50-pipeown.52).
- **The converter** passes a multi-statement bash condition through, and the
  compiler refuses its output with SB4083. It does not hoist the statements.
- **A header that reaches the end of the input** keeps the missing-body
  diagnostic, so the producer rule runs only on a delimited list
  (`condition_list_fault(&list, !scanner.at_eof())`). Without this,
  `if a` followed by lines that never reach a `{` reported SB4083 at the
  second line. Those lines are not a condition anyone wrote.
- **SB4022's negated-loop arm deleted.** `reject_nonconsuming_final_stage`
  refused `a | ! while …`, but `parse_negated` now refuses the `!` first,
  so the arm was unreachable. The stage-lowering ICE in stmt_handlers.rs and
  its `should_panic` test now cite SB4083.
- **SB4027's advice** for a group condition, and for a block shorthand in a
  condition, no longer suggests a `;`-list.
- **lib.rs fixtures.** The loop-control fixture lost `while break; true {`,
  and the result-context fixture lost its `prefix` row. Its condition is now
  one statement. The break/continue positions were renumbered to match.

## Consequences

- Historical rows c1-c5, c8, c9b and c10 are SB4083, as are the task's two
  list probes, each at its second statement.
  bug-sb5012-sb5094-nested-body-flow's nf1 and nf2 are SB4083 at their
  `for`.
- A refused header cascades SB4072 ("stray closing brace"): slot.13's
  program adds it at 4:3 and 6:1. That is recorded under
  `bug-parse-error-in-block-cascades-sb4072`, and no spec asserts it.
- Some code may now be dead:
  - SB5081's ("break outside a loop") condition case;
  - `lower_while`'s choice to push the loop context before the condition;
  - `lower_stmts`' condition prefix.

  I left them in place and filed `narrow-condition-carrier`, which also
  notes that the `--emit-ir` condition shape is consumer-visible.

## Specs

| | Ids | Rows |
|---|---|---|
| Added | 33 | 66 |
| Retired | 35 | 70 |

- **Added**:
  - errors.sh: slot.1-slot.25 and csfx.25-csfx.28;
  - pipe_functions.sh: pipeown.50-pipeown.52;
  - taint.sh: dispose.20.

  The controls among them run each repair the advice names: slot.11, 12,
  19, 23 and 24.
- **Retired, with where each contract went**:
  - 55.104, bc.a7 and cc.3 (a non-final list member aborted) → slot.1-slot.3;
  - bng.24 → slot.5;
  - csfx.4-csfx.8 → slot.5 and slot.6, and their `&` contract → csfx.25-csfx.28;
  - pf.45 and pf.68 (a negated reader loop) → slot.7;
  - pf.89 → slot.9;
  - pipeown.8, 11, 30 and 34 → slot.9 for the refusal. Their failure paths
    went to h128.pipeown.7 and pipeown.50-pipeown.52, through ERR;
  - cf.n22 and cf.n23 → slot.13;
  - exfail.12, 13, 15 and 16, and retkind.44, 45, 47, 48 and 53-56 →
    slot.13-slot.18;
  - regexresult.34 and 35 → none (regexresult.11 and 13 keep a capture as a
    statement);
  - scratchperm.15 → scratchperm.16 (the `&&` form);
  - dispose.10 → dispose.20 (the `&&` half);
  - adjpolicy.7 → slot.3 and slot.13. DD128 keeps its residual claim.

When only a vehicle changed, the spec kept its id (h128.pipeown.26,
migratea.102). DD55, DD68, DD70, DD122 and DD128 strike each retired id they
cited, in place. The rule-9 task notes adjpolicy.7's retirement.

## Controls

- **Old binary** (journal 749's): 20 of the 33 new ids fail, namely every
  refusal plus slot.25's new SB4027 advice. The 13 that pass are the five
  repair controls, csfx.25-csfx.28, pipeown.50-pipeown.52 and dispose.20,
  which preserve contracts that already held.
- **Stubs**, two in one build, each gated on an environment variable:

  | Stub | Red |
  |---|---|
  | `slot_fault` → `None` | slot.4-10, slot.13-18, slot.20-22 (16) |
  | condition list arm off | slot.1-slot.3 |

  The stubs were then removed, and the rebuild is byte-identical to the
  binary that ran the controls.
- **Standalone**: the nine touched files, in both modes, are all green, and
  each ran exactly its plan.
- **Gate**: passed at rows 8996498-9012231. It ran 15734 checks, 8094
  native and 7640 C; 15710 passed and 24 C checks were skipped. Its 66
  first-ever ids and 70 retirements are the predicted 33 and 35 in both
  modes, checked by identity as well as by count. There were no flips,
  failures or ghosts. The compiler, converter and expand units pass
  320/34/36.

## Hand-off

#3 of the thirteen,
[arithmetic statement status](../tasks/q-arith-test-statement-status.md), is
next.

## Notes updated

- DD143 is new: the rule, its raise sites and what stays with other codes.
- Amended to the slot rule, with superseded text struck in place:
  - DD55: a status slot holds one producer, so its `if a; b` ≡ `a; if b`
    rule is struck, and a statement's final action may be a transfer but
    not a compound;
  - DD68: a condition is one producer, not a command list, and no compound
    fills a slot, not even a statement's last one (c8);
  - DD70: compounds fill no slot, and csfx.4-csfx.8 are struck;
  - DD74: rule 2 and the resultless-control-flow section, whose enforcement
    is now SB4083;
  - DD122: a pipeline ending in a loop fills no slot, and `!` on a final
    loop is SB4083, its SB4022 arm deleted;
  - DD128: adjpolicy.7 struck.
- docs/SPEC-outline.md: the condition and logical-list rules. Its
  `break`/`continue` rule no longer says a while/until condition belongs to
  its loop.
- Tasks:
  - q-compound-as-condition: closed as `pushed`;
  - narrow-condition-carrier: new;
  - bug-parse-error-in-block-cascades-sb4072 and
    bug-sb5012-sb5094-nested-body-flow: DD143 sections;
  - rule9-disposal-precision-followups: adjpolicy.7's retirement.
