title: Reject source-level consumption of a discarded status
status: done
outcome: pushed
priority: P3
kind: compiler
component: [sash]
rc: blocker
depends: []
gates:
  - "Directly suppressed results in conditions, logical-list decisions, capture conditions and status return producers receive located refusals in native and C, independent of taint switches"
  - "Middle clauses and consumed list tails are covered; unconsumed statement tails remain legal"
  - "All-suppressed pipeline consumers reject; partial pipelines retain the aggregate over unsuppressed stages"
  - "Ordinary handling, text operands from legal captures, body-local discard followed by a fresh return, waitstatus and existing result/body/failure boundaries are preserved"
  - "Changed contracts use fresh global ids; focused before/reversion evidence and the full gate pass with measured predictions"

## Accepted rule

DG chose **reject** on 2026-11-08 when asked about testing a result after
`-` discards it. DD55 records the rule; DD70/DD74/DD88 and GUIDE agree.
Q3 in `q-suppression-and-stage-residuals` is closed as a policy question,
not as implemented behavior. Journal 589 records the choice.

Reject a source `-` when the result it discards is consumed:

- a direct command in `if`, `elif`, `while` or `until`;
- an operand whose status decides an `&&`/`||` continuation, including
  middle clauses and the final clause of a consumed list;
- the command supplying a capture condition's status;
- a status producer forwarded by `return`, which DD74 defines as an
  explicit consumer.

Reject an all-suppressed pipeline in those consumer positions, including
inside a capture condition. Preserve partially suppressed pipelines:
their consumer uses the aggregate over the remaining stages, not the
discarded status. The rejection is structural; do not make a known-success
command or an unreachable branch an exception.

The alternatives of supplying success for a discarded status or keeping
different single-command/all-suppressed-pipeline rules were not selected.

## Evidence and coordination

Q3 retains the original native/C table and probe archive pointers.
Its direct-condition, logical-left, capture-condition and all-suppressed
pipeline examples require refusal. Its partial-pipeline conditions are
preservation controls. These are historical measurements; revalidate
fixture legality under current taint, typing, return and capture rules
before drawing a before/after conclusion.

`reject-nonadjacent-suppression` separately owns prefix binding, assignment
refusal and the arithmetic operand barrier. Share command-local
interpretation; do not use the historical `Suppressed(List(...))` shape
to grant whole-list reach. Coordinate review of errors.sh 55.145-55.147
and any changed contracts, without duplicate coverage or predicting impact
from only that three-spec block.

The all-suppressed classification exists as
`ir::Pipeline::has_unsuppressed_stage`, peeling with `stage_marks` as
lowering's per-stage mask does. SB5012's `discards_status` and the taint
abort accounting use it
([bug-sb5012-misses-all-suppressed-pipeline](bug-sb5012-misses-all-suppressed-pipeline.md),
journal 715). Use it for the consumer refusals too; do not add a second
predicate. After that fix, `$?` in a handling branch of an all-suppressed
condition pipeline draws SB5012 too. The condition itself still compiles;
rejecting it is this task's work.

The isolated capture already complies: `if x=$(- exec f)` is SB4025
(cap.81), because `is_capture_condition_rhs` asks an isolated producer's
`status_consumed()`. Its intrinsic arm refuses a `-` too. The external
arm peels the producer to its stage body, so `x=$(- cmd)` still compiles
as the decision of `if`, `if !`, `while`, `||` and `&&`, and the decision
reads the status the `-` discarded: `x=$(- /bin/false) || echo no`
prints `no` (probed 2026-12-18, journal 725). Bring the external arm to
the same answer through that classification, so the forms stay
consistent; do not add a second predicate.

## Required boundaries and preservation controls

Follow the existing shared predicate/statement classification and walkers.
This is a check on explicit source discard, not every unchecked or
suppressed lowering flag: ordinary conditions, capture conditions and
return producers disable implicit aborts because they handle status.
Rejecting those would break the feature this rule is meant to clarify.

DD88's accepted named-predicate extension follows the same distinction:
`if text=$(f)` consumes f's status, whereas `if text=$(- f)` attempts to
consume a discarded result and must reject. Coordinate direct/redirected
call handling and advice with `predicate-capture-conditions`; do not reject
the valid form through the old blanket function-capture exclusion.

DD101 likewise requires explicit handling/discard for bare `arg`/`getenv`.
`x=$(- arg N)` / `x=$(- getenv NAME)` retain the value while discarding
status; neither can then supply a capture-condition result. Their literal-
default forms are value-only, not implicitly suppressed or always-successful
status producers. This lookup subset is implemented by
`require-getenv-status-handling` (journal 663): `lookup.27/.28` pin discarded
capture-condition refusals, and the form-classification reversions protect
the distinction. The general command/list/pipeline work remains open.
Do not mistake ordinary handling for source `-`, or grant a defaulted lookup
a status that it does not expose.

Check nested list consumption, wrappers and all executable bodies.
`a || - b` is legal as a statement, but its tail is consumed in
`if a || - b { ... }`, `a || - b || c` and `return a || - b`.
Treat a pipeline as an aggregate producer rather than marking every
suppressed stage as an independently consumed result.

Do not ban a minus merely because it occurs somewhere inside a condition:
a legal `$(- cmd)` text operand supplies stdout, not the discarded status.
Keep its existing taint/type checks. Do not inherit a caller's predicate
context into a function or capture body: `- cmd; return 0` supplies a
fresh authored result. Constant returns remain legal.

Preserve ordinary `x=$(- cmd)` without a status consumer, unconsumed
statement tails, statement-level all-suppressed pipelines and normal
`if x=$(cmd)` / `if ! x=$(cmd)` handling. Preserve existing `!`/`-`,
void-call, integer/status and status-availability restrictions.
Do not reset process exit bookkeeping or erase child outcomes:
`- wait` discards a pid while `waitstatus` retains a separate child
status (DD126). No-reach, process ownership and DD130 failure classes
remain unchanged.

Choose a located diagnostic that identifies the discard/consumer conflict
and advises handling the status without `-`. It must not be satisfied
accidentally by an unrelated type, taint or stale-status diagnostic.
No diagnostic number or implementation architecture was selected in the
policy recording.

Use focused native/C refusals and preservation specs with before/reversion
controls. Give changed contracts fresh ids above the spec.db historical
high-water mark. Measure NEW/RETIRED/FLIPS/TOTAL before the full gate;
do not treat the old table as a fresh impact census.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: the DD55 rule (journal 589) is delivered only for the
getenv subset (journal 663, lookup.27/.28). Still compiling: `if - /bin/false`
(takes else), `- /bin/false && echo y`, `if x=$(- /bin/false)`, `while - …`, a
fully suppressed pipeline as a condition, a suppressed middle clause in an
or-list, and `return` of an or-list ending in a suppressed command. `return -
/bin/false` is a pre-existing parse error (SB4014), not coverage. The filed
kind was bug.

## DD139, 2026-12-13

[DD139](../decisions/DD139-capture-single-producer.md) removes capture
bodies, so `- cmd; return 0` can no longer be a capture's text. The
fresh-result guidance above applies to functions, including one called as
`$(f)` or in a capture condition.

## Related, 2026-12-13

[bug-sb5012-misses-all-suppressed-pipeline](bug-sb5012-misses-all-suppressed-pipeline.md):
a `$?` read after an all-suppressed pipeline reads 0 instead of drawing
SB5012, and `return $?` forwards it. That is status availability, outside
this task's consumer positions, but it needs this task's all-suppressed
classification. Land the classification once and use it in both.

## Backend divergence, 2026-12-15

[bug-suppressed-wait-condition-reads-stale-test](bug-suppressed-wait-condition-reads-stale-test.md)
(P2, journal 720): `- wait` in a condition or an `&&`/`||` decision compiles,
and the backends disagree about it. Native reads whatever truth value the last
test left, because `emit_wait` never sets one, and C always takes the true
branch. Every other suppressed head probed is wrong only in the way this task
already records: it compiles, but gives one answer in both backends.
Delivering this task closes that bug as superseded. A `wait`-only subset may
land first, as journal 663 did for `getenv`.

## Resolution, 2026-12-30

Landed in native and C
([journal 752](../journal/752-a-discard-leaves-nothing-to-test.md)). The
parser refuses a discarded status where something consumes it: SB4084 at the
`-`, naming the consumer (a condition, `&&`, `||` or `return`). That covers a
suppressed command or `- wait` as a condition, a consumed list operand
including a middle clause, `return - X`, and an all-suppressed pipeline in any
of those (55.187-55.193, 55.195). It reports only a status the `-` discarded:
a command with none to lose keeps its own rule (55.204; a void function's
SB4076 stays pinned by peel.21-23, and `slice`'s by slice.65, which now
reports it once), an int call has its own advice (55.193, 55.203), and a
pipeline is reported only when every stage had a status, a void function's
stage included (55.205). A capture condition over a discarded status is SB4025
(errmig.59, 88.32, 88.33). An unconsumed tail, `- a &`, a redirected `- a 2>f`
statement and a partly suppressed pipeline stay legal (55.196, 55.201, 88.34),
and `a || - b` now ends with b's status (55.197-55.199). Spellings refused
earlier keep their codes (55.202). An assignment head's `-` still reaches its
list, and `return - x=…` stays SB4014, until reject-nonadjacent-suppression
(55.194, 55.200, noreach.14).
