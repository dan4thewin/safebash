title: "A `-` never prefixes a compound (`{`, `if`, `while`, `until`, `for`, `case`)"
status: done
outcome: pushed
priority: P3
kind: compiler
component: [sash]
depends: [q-setup-failure-suppressibility]
gates:
  - "`dash_prefixes_command` (parser.rs) rejects a `-` before a compound, with a diagnostic that says to put the `-` on the command inside, in both backends"
  - "the six spec lines below are rewritten or re-pinned to the new diagnostic"
  - "DD#55 and DD#70 say a `-` prefixes one command"

## Delivered, journal 741

A `-` before a `{ }` group, `if`, `while`, `until`, `for` or a DD#66
`[[ ]]` dispatch is SB4014 at the `-`, in native and C, naming where the
prefix belongs: "`-` suppresses one command, and an `if` is a compound —
put the `-` on each command inside whose failure you mean to discard:
`if … { - cmd }`". `case` stays SB4029.

1. The refusal sits at a different site from the one gate 1 names, for
   DG's veto. `dash_prefixes_command` still admits the compound so that
   it parses, and `suppression_target_error` refuses the finished
   statement from `check_rejected`. A fatal error at the `-` inside a
   `{ }` body would cascade into a spurious SB4072 at its `}`
   (`bug-parse-error-in-block-cascades-sb4072`, deferred). A form that
   another rule forbids keeps that rule's answer: `! - {` is SB4019 and
   `- { } 2>f` is SB4021. dashcmp.1–7 pin the refusal, each as its
   program's only diagnostic, including a compound nested in two others
   (.4), EXIT and ERR handlers (.5, .6) and a final pipeline stage (.7).
2. The six lines: bng.25 is retired for bng.26, which keeps `- until`'s
   parse honest by pinning the refusal that names it. csfx.17 is
   unchanged, since SB4021 still answers first. pf.47/.48 are retired for
   pf.88/.89. errmig.54, p518.22's successor since journal 664, now puts
   the `-` on the stage. p518.23 is retired for p518.31. w5 is dashcmp.7.
3. DD#55 says the ban is enforced, and DD#70 says the prefixed `X` is one
   command or call. DD#122 rule 5's `-` half now cites pf.88/.89 and
   dashcmp.7.

The ids are first-ever, and every one was red on journal 740's binary.
Discarding `suppression_target_error`'s answer turned 22 red natively:
the 11 above (dashcmp.1–7, bng.26, pf.88/.89, p518.31) and the 11
control-transfer specs that share the check. The predicted gate passed.

## As filed

DG, 2026-10-30 (`q-suppression-on-user-functions`, "Rulings, 2026-10-30"):
"suppression should never apply to a construct like for or while". This
rules that task's Q7, which has the details.

`dash_prefixes_command` (parser.rs:1644–1658) accepts a `-` before `{`,
`if`, `while`, `until`, `for`, `case`, `[[` and `((`. The `-` then covers
every command inside. `[[` and `((` are single commands, so they are not
in scope.

Six spec lines use the blanket:

| Id | Where | Form |
|---|---|---|
| bng.25 | errors.sh:827 | `- until` |
| csfx.17 | errors.sh:2788 | `- { … } 2>…`, an SB4021 check |
| pf.47, pf.48 | pipe_functions.sh:337, :344 | `\| - while readline x { … }` |
| p518.22, p518.23 | pipe_functions.sh:543, :547 | `- { a \| b }` |

## Decision dependency resolved (2026-11-06)

p518.22/.23 discard a pipeline's construction failure (fork, pipe), and a
group was the only suppression spelling for that whole construction.
A `-` at a pipeline's head binds to the first stage alone.

DD130 now settles the governing policy: recoverable failures can be
handled; fatal faults cannot. Fork failure is explicitly fatal, so no
replacement discard spelling is needed for it. Re-pin the old compound
spellings to the rejection, rather than preserve a way to suppress fatal
construction faults.

The dependency above was on the decision and is now satisfied; it does not
silently become a dependency on every failure-class implementation task.
Any actual recoverable-setup handling gap found during implementation
belongs with `runtime-failure-classification` and its consumers, not a
reopening of DG's ban on compound suppression.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: DG's 2026-10-30 rule is not implemented. `- if`, `-
while`, `- until`, `- for`, `- { }`, a suppressed `while readline` pipeline
stage, and the DD66 dispatch form `- [[ $s == a {…} … ]]` all still compile;
dash_prefixes_command (parser.rs:1699-1713) admits them. The only dependency,
q-setup-failure-suppressibility, is done (DD130).

Drift: `case` is removed (SB4029), so its mention in the title is moot, though
dash_prefixes_command still lists Tok::Case. The DD66 dispatch form is a
compound the task does not list. bng.25 is now errors.sh:821, csfx.17
errors.sh:2780 and p518.23 pipe_functions.sh:554. p518.22 was retired into
errmig.54 (journal 664; pipe_functions.sh:544-550), which still uses a
suppressed group around `echo data` piped to `read a`.

## Note, 2026-12-15 (journal 721)

w5 joins the shapes this task refuses: `/bin/printf "a\nb\n" | - until !
readline x { echo "got ${x:!}" }` then `echo after`. It came from
`bug-negated-reader-loop-false-sb4073`, where it was a false SB4073. Journal
721 fixed that bug, so w5 now compiles in both backends and prints `got a`,
`got b`, `after`, like pf.47/pf.48's `| - while readline x { … }`. That task's
grooming had flagged w5's expected result against DG's 2026-10-30 ruling.
Journal 721 took w5's final verdict to be this task's refusal and left it
unpinned. Once `dash_prefixes_command` rejects a compound, a spec for w5
belongs beside pf.47/pf.48's re-pin.

DD#122 rule 5 already states the rule for this shape: "A final loop is
resultless and accepts neither `-` nor `!`" (since the 2026-11-12 rule-list
pass). Only its `!` half is enforced, as SB4022 (pf.68). Its `-` half is
this task's, so gate 3's DD list could include DD#122.
