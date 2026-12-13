title: "Bug: `$?` after an all-suppressed pipeline reads a fabricated 0 instead of drawing SB5012"
status: done
outcome: pushed
priority: P2
kind: bug
component: [sash]
depends: []
gates:
  - "A `$?` read after a pipeline whose every stage is suppressed with `-` draws SB5012 with the discarded reason, at top level and in function bodies, including `return $?`, in native and C and independently of taint switches"
  - "Partially suppressed pipelines keep reading their aggregate over the unsuppressed stages, and an all-suppressed pipeline stays a legal statement"
  - "The all-suppressed classification is the one reject-discarded-status-consumers uses, not a private predicate"
  - "Focused specs pin both refusals, each failing on the pre-fix binary, and a partial-pipeline control, in both backends; the full gate passes with measured predictions"

## Resolution (journal 715)

`ir::Pipeline::has_unsuppressed_stage` is the one all-suppressed
classification. It peels each stage with `Statement::stage_marks`, as
lowering's per-stage suppression mask does. `leaf_status_after` now treats
`- cmd` and a pipeline with no unsuppressed stage alike, through
`discards_status`, so d6 and n3 draw SB5012 with the discarded reason at the
`$?` read. `taint_multi_stage_pipeline` replaced its inline copy of the test
with the shared predicate, and
[reject-discarded-status-consumers](reject-discarded-status-consumers.md)
is directed to it.

d1, n7, d2 and d7 are unchanged, an all-suppressed pipeline is still a legal
statement, and an all-suppressed condition still compiles; refusing it
remains the consumer task's. `$?` in such a condition's handling branch now
draws the same discarded SB5012.

errors.sh `55.148` and `55.149` pin the two refusals, at top level and in a
function's `return $?`, and `55.150` is the partial-pipeline control. Each
loops over no flag, `--no-taint` and `--no-taint-cst`. The pre-fix binary
fails the two refusals in both modes and passes the control. The full gate
passes with six predicted first-ever ids and no flips or retirements.

## Found

2026-12-13 at 5f27c28d, while checking a DD139 `exec` probe
([journal 714](../journal/714-captures-hold-one-producer.md)). A
`-`-prefixed pipeline followed by `echo "st=$?"` printed `st=0`, and the
probes below separate the legal partial pipeline from the all-suppressed
one. Native, with `--no-taint`. `--emit-c` also accepts d6 and n3, and
refuses d1 and n7.

| Id | Program | Result | Required |
|---|---|---|---|
| d1 | `- /bin/sh -c "exit 4"` then `echo "st=$?"` | SB5012, "the preceding result was explicitly discarded" | same |
| d6 | `- /bin/sh -c "exit 4" \| - /bin/cat` then `echo "st=$?"` | compiles, prints `st=0` | SB5012 |
| n7 | `fn f { - /bin/false; return $? }` then `- f` | SB5012 | same |
| n3 | `fn f { - /bin/false \| - /bin/false; return $? }` then `- f` | compiles | SB5012 |
| d2 | `- /bin/sh -c "exit 4" \| /bin/cat` then `echo "st=$?"` | prints `st=0`, cat's status | same |
| d7 | `- /bin/sh -c "exit 4" \| /bin/sh -c "/bin/cat >/dev/null; exit 5"` | aborts, exit 5 | same |

d2 and d7 are the controls: `-` suppresses only its own stage, and the
aggregate covers the stages left unsuppressed (DD55, Pipelines).

## Why it is a bug

DD55's "Suppression with `-`": "`$?` is not available after `- cmd` —
reading `$?` after `-` is a compile error." Its pipeline section: "The
2026-11-08 consumer rule requires a nonempty set of unsuppressed stages
when that aggregate is consumed. An all-suppressed pipeline is still a
legal statement, but not a condition or status return producer." When DG
chose to reject consuming a discarded status, making a discard mean
success was not selected (q-suppression-and-stage-residuals Q3, journal
589). d6 reads exactly that success, and n3 returns it.

## Cause

`leaf_status_after` (validate.rs 4292-4321) returns `Discarded` only for a
`StmtKind::Suppressed` statement. A pipeline is `is_command_like`, so it
leaves `Available` even when every stage is suppressed.

## Coordination

[reject-discarded-status-consumers](reject-discarded-status-consumers.md)
owns the consumer positions: conditions, `&&`/`||` decisions, capture
conditions and status return producers. It needs the same all-suppressed
classification, and it keeps "status-availability restrictions" separate,
so this gap is not among its gates. Land the classification once and use
it in both.

Inside a handling branch the read is already refused, by DD55 rule 4's
first-expression rule rather than by the discard:
`if /bin/true { - /bin/false | - /bin/false; echo "st=$?" }` gets SB5012,
"the available status has already been consumed". The t1 row of
[bug-handling-branch-drops-latch](bug-handling-branch-drops-latch.md)
records the same verdict for a plain command, and its 2026-12-12 grooming
reads it as correct. That verdict is not this task's.
