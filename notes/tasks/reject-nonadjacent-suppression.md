title: "Require command-adjacent suppression; reject assignment prefixes and whole-list reach"
status: done
outcome: pushed
priority: P3
kind: compiler
component: [sash]
rc: blocker
depends: []
gates:
  - "Assignment-prefix - receives a located refusal in native and C, independent of taint switches; no implicit rewriting to an inner prefix"
  - "A logical-list prefix belongs only to its adjacent command; later operands are not suppressed and result-kind checks inspect the actual recipient"
  - "Arithmetic mutation hoisting preserves the no-reach barrier for operand captures and value calls"
  - "Legal direct suppression, per-stage boundaries, capture conditions, result kinds and DD130 failure classes remain intact"
  - "Changed spec contracts take fresh global ids; focused before/reversion evidence and a full gate pass with measured predictions"

## Accepted rule

DG, 2026-11-08: **"reject the - not adjacent to the command"**.
DD55 records the rule; DD71 applies it to value bindings, and DD70/DD88
and GUIDE preserve the surrounding result and handling contracts.
Journal 588 is the policy recording, not an implementation claim.

**Lookup subset delivered, 2026-11-19:** DD101's implementation rejects an
outer `-` on bindings containing `arg`/`getenv`, including cell/append
bindings, quoted/concatenated values and nested expressions. It uses the
shared expression walker, not a direct-RHS-only exception.
`lookup.30/.31/.64/.65` and before/reversion controls pin this subset
(journal 663). Other assignment forms, list binding and the independent
operand-barrier obligations keep this task open.

Reject `- x=$(cmd)` instead of making it shorthand for `x=$(- cmd)`.
This covers scalar/cell assignment and append, with literal, captured,
interpolated or nested values and with captures in indices. Typed
declarations already refuse the prefix. Neither an assignment wrapper
nor a capture condition grants permission to reach through a binding.

For `- a || b` and `- a && b`, the prefix belongs only to `a`.
No whole-list suppression is permitted. Classification follows the actual
recipient: an unprefixed void `b` is not a reason to reject the prefix on
`a`; a directly prefixed void call cannot escape its existing refusal
by appearing in a list.

DG subsequently rejected consuming the discarded result (Q3, journal
589). Thus those leading-prefix logical lists must reject, not acquire
whole-list reach or an always-successful status. The separate
`reject-discarded-status-consumers` owns that consumer check.

`[[ ... ]]` and `(( ... ))` remain single commands, not compound bodies.
Their operands are separate evaluations. In particular, lowering an
arithmetic write into a store must not suppress a capture or value call
inside its expression.

## Evidence and ownership

This owns R1, R2, R4, R6 and R7's command-local classification from
`q-suppression-reach-residuals`. That file retains the historical
native/C probes and archive pointers. R1's former alias recommendation is
rejected. All its outer-assignment examples now require compile-time
refusal, not merely a runtime abort.

R2 is lowered at parse time into a suppressed assignment
(`suppressed { assignment n = arithmetic }`), allowing an operand capture's
failure to disappear. This paragraph used to attribute that lowering to
`hoist_arith_mutations`, as `q-suppression-reach-residuals` did. Both were
wrong: at 825fea9f, which recorded R2, `classify_arith_expr` already sent a
top-level `=` to the assignment path (journal 729). DD31 now
rejects that arithmetic prefix; ~~`q-arith-test-statement-status` owns its
refusal~~ journal 751 refuses it with SB4014. Preserve the operand barrier on legal paths and account for
unreachable paths rather than letting an earlier source refusal stand
as proof of a lowering fix. An internal store must not recreate
source-level suppression reach.

The list-binding repair must also review errors.sh 55.145-55.147.
They pin B84's historical status-retention repair on the accepted
whole-list route. Do not preserve that route to keep those tests green,
or retire legitimate status-retention coverage with it.

These are recorded findings, not measurements on the current compiler.
Check fixture legality under current typing, taint, return and capture
rules before treating a result as evidence.

## Implementation and regression obligations

Use the shared statement/command classification and traversal. Reject the
source prefix at a useful location with advice to put it on the intended
command. Do not add a private peel/walk or fix only one lowering fast
path. Check all source placements, redirects and nested bodies in both
backends, with taint enabled and disabled.

Preserve `x=$(- cmd)` for commands whose status may be discarded, direct
non-void call discard, ordinary operand failure checks, per-stage
suppression and existing void/integer-capture refusals. Preserve DD88/
DD101 capture conditions, including `if ! x=$(cmd)`, without treating
handling as an assignment-level discard. Keep DD130's recoverable
redirect/fatal-fault distinction and existing child ownership.

R3's status-less value-intrinsic capture is now rejected by policy;
`reject-statusless-intrinsic-suppression` owns that check and review of
the historical noreach.12 spelling. Preserve the operand-barrier proof
on legal source rather than treating an earlier prefix refusal as cover.
Q1's control-transfer prefix rejection has its own owner,
`reject-control-transfer-suppression`. The no-op/arithmetic-write
boundary is separate from adjacency: DD70 preserves the intentional
no-op, while DD31 rejects arithmetic prefixes. ~~Coordinate with
`q-arith-test-statement-status`, including its historical status-source
and noreach.14 fixture review, without duplicate checks or barrier claims.~~
(Journal 751 moved noreach.14 onto list reach; see the journal 751 note.)
Q5 is settled by DD70's independent statement-effect check, owned by
`reject-pointless-statements`. Result-kind-valid discard can still be
pointless; do not make either check a substitute for the other.
Q3 is now settled: reject the consumed discard. Coordinate its check and
the 55.145-55.147 migration with `reject-discarded-status-consumers`,
without duplicate specs or retaining whole-list binding underneath a new
refusal. Valid statement-level `a || - b` and partially suppressed
pipelines still need command-local interpretation. Compound rejection
remains with `retire-suppression-on-compounds`.

Give changed contracts fresh ids above the spec.db historical high-water
mark. Prove the focused refusals and barriers against the before binary
and appropriate reversions, retaining legal preservation controls.
Measure impact before predicting NEW/RETIRED/FLIPS/TOTAL; the historical
three-spec B84 block is not a complete impact estimate.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: the DD55 rule (journal 588) is delivered only for the
lookup subset (journal 663, 51398851, lookup.30/.31/.64/.65). Still compiling:
`- x=$(/bin/echo hi)`, `- x=$(/bin/false)` (continues with x empty), `- x+=…`,
`- a[0]=…` and `- x=lit`. Suppression still reaches the whole list (`-
/bin/false` or-listed with `/bin/false` continues), and errors.sh 55.145-.147
(4321-4331) pin that. The operand barrier already holds for an integer value
call (`- (( n += (f) ))` with a failing f aborts); captures in arithmetic are
SB4035, so the capture half can only be shown on assignment forms. The filed
kind was bug.

## Journal 729, 2026-12-20

`hoist_arith_mutations` is deleted: an arithmetic write is no longer hoisted
out of an expression, and a write used as an operand is refused (SB4020, or
SB5007 in a condition). R2 does not depend on the hoist. With
`echo "after $n"` appended, `map m; m[k]=1; int n=0; - (( n = ${m[$(/bin/false)]:-0} ))`
is SB5020 without flags. With `--no-taint` it still prints `after 0`, at
`ef838e74` natively and at journal 729 in native and C. `--emit-ir` shows
`suppressed { assignment n = arithmetic }`: the parse-time lowering of a
top-level `(( n = … ))` into an assignment, not a hoist. Without the `-`, the
program aborts on `/bin/false` as it should. Parentheses do not escape it:
in both backends, `- (( (n = ${m[$(/bin/false)]:-0}) ))` also prints
`after 0`. At journal 729 its IR differs from the bare spelling's only in
source columns; at `ef838e74` it was a suppressed arithmetic test whose write
the hoist applied, and it leaked the same way.

My reading, which DG accepted on 2026-12-23 ("journal 729: 3 changes OK"):
gate 3's barrier obligation now concerns that lowering, since no hoist
remains. The gate text is unchanged.
~~`q-arith-test-statement-status` gate 2 still owns refusing R2's `-` itself.~~
Journal 751 refuses an adjacent arithmetic `-` (SB4014); R2's list-reached
`-` remains this task's.

## Note, journal 741

The three neighbouring owners landed:
- `reject-statusless-intrinsic-suppression`: a `-` before a value-only
  capture is SB4076. noreach.12 now fails its operand on the legal
  `$(- getenv "$(/bin/false)")`.
- `reject-control-transfer-suppression`: a `-` before `return`, `exit`,
  `fail`, `break` or `continue` is SB4076.
- `retire-suppression-on-compounds`: a `-` before a group, `if`, loop or
  `[[ ]]` dispatch is SB4014.

Each judges only the statement a head `-` stands before (`dash_target`,
the leftmost operand of an `&&`/`||` list). `- a || b` still parses as one
suppressed list, so this task's adjacency check and the whole-list binding
are unchanged.

## Note, journal 751

`q-arith-test-statement-status` made source `-` on arithmetic SB4014,
including R2's `- (( n = … ))`. Whole-list reach is now the only route by
which a `-` reaches arithmetic. It still loses R2's operand failure, as at
base: with `--no-taint`, `map m; m[k]=1; int n=0;
- /bin/true && (( n = ${m[$(/bin/false)]:-0} )); echo "after $n"` prints
`after 0`, while the unprefixed list aborts on `/bin/false`. Gate 3's
evidence is this form now. A test reached the same way stays checked by
`lower_arith_test_stmt`'s `unsuppressed` barrier. noreach.14 moved onto
`- /bin/true && (( ${m[$(/bin/false)]:-0} != 0 )) && echo yes`, and removing
the barrier turns it red. Journal 751 first converted that barrier to an
ICE (assert depth zero). Legal list-reach forms tripped it
(`- /bin/false && (( n != 0 )) && echo A`, its `||` twin and the same list
as an `if` condition), so it was reverted. When this task makes the prefix
command-local, re-probe: if no `-` reaches arithmetic, convert the barrier
to an ICE then, and retire or re-vehicle noreach.14.

## Note, journal 752

reject-discarded-status-consumers made a consumed `-` before a command,
`- wait` or an all-suppressed pipeline SB4084, so `- a || b`, `- a && b` and
their condition forms no longer compile. Whole-list reach now exists only
through an assignment head, as in `- x=$(cmd) && …` and `- x=$(cmd) || …`.
- Gate 3's evidence moved there. With `--no-taint`, `map m; m[k]=1; int n=0;
  - x=$(/bin/echo a) && (( n = ${m[$(/bin/false)]:-0} )); echo "after $n [$x]"`
  prints `after 0 [a]` and loses the operand failure, as at base.
  noreach.14 now rides `- x=$(/bin/echo a) && (( ${m[$(/bin/false)]:-0} != 0 ))
  && echo yes`, and removing the barrier still turns it red.
- `return - <assignment>` is held at SB4014 by a stopgap in
  `parse_suppressed_return_producer` (55.194). The assignment-prefix refusal
  covers that form; retire the stopgap and 55.194 with it.
- `lower_list_stmt`'s B84 clause (`|| state.suppressed > 0`) and 55.200 now
  serve only assignment heads. Once no `-` reaches a list, delete the clause,
  retire or convert 55.200, and re-probe the barrier for the ICE conversion
  the journal-751 note describes.

## Resolution, 2026-12-31

Landed in native and C
([journal 753](../journal/753-a-binding-has-nothing-to-discard.md)). A `-`
before a binding is SB4076 at the `-`, whatever the value: scalar, cell and
append bindings, literal values, captures in values or indices,
multi-assignments and `return - x=…`, with or without taint. The advice
names the actual repair: put the `-` on the command inside a capture that
has a status, drop it where the binding has none, use the bare lookup form,
or drop it where a condition, `&&`, `||` or `return` consumes the status
(55.206-55.210; lookup.30/.31/.64/.65 still pin the lookup subset). Nothing
is rewritten to an inner `-`.

No head `-` reaches a list or an assignment's captures now, so the paths
that once lowered one are ICEs: the arithmetic operand barrier in
`lower_arith_test_stmt`, a suppressed assignment in `lower_suppressed_stmt`
and a suppressed `&&`/`||` list in `lower_list_stmt`, each with a
should_panic test. B84's `|| state.suppressed > 0` clause and the
`return - x=…` stopgap are deleted. `- cmd &` stays legal. Retired: 55.194,
55.200 and noreach.14; 55.201 keeps its three legal sources.
