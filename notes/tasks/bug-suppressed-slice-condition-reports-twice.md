title: "Bug: `- slice` as a condition is reported twice, SB4076 at the `-` and SB4025 at `slice`, with one sentence"
status: done
outcome: pushed
priority: P3
kind: bug
component: [sash]
rc: known
depends: []
gates:
  - "`- slice …` as an `if`, `elif`, `while` or `until` condition gets exactly one diagnostic in native and C, as `if - fv { … }` does for a void function"
  - "the forms that report once today keep their verdict: a bare `- slice …` (SB4076); `if slice …`, `if ! slice …`, `! slice …` and `slice … && …` (SB4025); a redirected condition (SB4046)"
  - "dual-mode specs name the surviving code and assert the other's absence with the full `SB[0-9]{4}` shape, and fail on the pre-fix binary; the full gate passes with measured predictions"

## Found

2026-12-15, while recording the probes for
[journal 720](../journal/720-one-peel-three-views.md). It is pre-existing:
every row below is the same on `04994bf2` and on journal 720's build, in
native and with `--emit-c`. Each program follows `array source=(a)`, and
columns count from the program's first character.

| Program | Diagnostics |
|---|---|
| `if - slice source 0 copy { echo y }` | SB4076 at 4, SB4025 at 6 |
| `if /bin/false { : } elif - slice source 0 copy { echo y }` | SB4076 at 26, SB4025 at 28 |
| `while - slice source 0 copy { break }` | SB4076 at 7, SB4025 at 9 |
| `until - slice source 0 copy { break }` | SB4076 at 7, SB4025 at 9 |

Both diagnostics carry the same text:

> `slice` fills its destination but has no result to test, return or discard

The rejection is right (DD137 rule 10: slice is a resultless filler). One
fault is reported twice. The void-function analog reports once:
`if - fv { … }` and `while - fv { … }` are SB4076 alone. Journal 720 pinned
that with peel.21–.23: the Predicate view stops at `-`, so SB4037 does not
join SB4076.

These report once, on both builds:

| Program | Diagnostic |
|---|---|
| `- slice source 0 copy` | SB4076 at 1 |
| `if slice source 0 copy { echo y }` | SB4025 at 4 |
| `if ! slice source 0 copy { echo y }` | SB4025 at 6 |
| `! slice source 0 copy` | SB4025 at 3 |
| `slice source 0 copy && echo y` | SB4025 at 1 |
| `- slice source 0 copy && echo y` | SB4025 at 3 |
| `if - slice source 0 copy >/dev/null { echo y }` | SB4046 at 6 |

## Cause

`validate_stmt_ctx` calls `check_slice_result_use(stmt, in_condition, …)` on
every statement it visits. That check reads `stmt.stage_marks()`, so at the
`-` wrapper it sees a suppressed `slice` and raises SB4076 at the wrapper's
span. `validate_nested` then forwards `in_condition` into the wrapper's child,
because `forwards_condition` lists `Suppressed`. The visit to the inner
command sees an unsuppressed `slice` in a condition and raises SB4025 at its
own span.

## Fix direction

Report once per stage. The check could run only where the stage's marks are
visible, for example by not re-checking a `Suppressed` wrapper's child.
Changing `forwards_condition` for `Suppressed` as a whole would change what
every other condition check sees under a `-`, so that route needs its own
census. Which code survives is a wording choice for the implementer;
SB4076 matches `if - fv { … }`.

[reject-discarded-status-consumers](reject-discarded-status-consumers.md)
will add a refusal for a consumed discarded status. `if - slice …` still
needs exactly one diagnostic when it lands, so whichever task lands first
should carry this gate.

## Resolution, 2026-12-30

Carried by reject-discarded-status-consumers
([journal 752](../journal/752-a-discard-leaves-nothing-to-test.md)).
`check_slice_result_use` now returns the condition context the statement's
children see: once it reports a stage, the bare `slice` beneath the `-` is not
judged again as a condition's command. `forwards_condition` is unchanged.
Each program in the first table gets SB4076 alone, at the `-`, as
`if - fv { … }` does. `slice` has no status for that task's SB4084 to report,
so it keeps this rule. `if /bin/true && - slice …` doubled the same way, and
so did `return - slice …` once that task let `return - X` parse (base:
SB4014). slice.65 pins those six positions and `- slice … && echo y`, still
SB4025 at `slice`, each with exactly one `SB[0-9]{4}` code and the full text,
in native and C. It fails on the pre-fix binary and under a stub that
reverts the fix. The second table keeps its verdicts.
