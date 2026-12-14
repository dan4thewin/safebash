title: Preserve integer-function capture kind through redirects
status: open
priority: P2
kind: bug
component: [sash]
depends: []
gates:
  - "direct integer-function captures consume the returned integer with or without attached redirects, in assignment, argument and interpolation positions"
  - "redirects still affect the function's actual I/O, without capturing or dropping stdout in place of its integer result"
  - "SB4076 rejects both $(- f) and redirected counterparts such as $(- f 2>&1) when f is an integer function"
  - "integer captures such as $(f >file) do not receive SB4075 merely for lacking a stdout-capture writer; actual stdout captures retain that guard"
  - "a void wrapper that calls - f can expose stdout through its own capture, with ordinary taint and failure checks intact"
  - "focused native/C specs fail on the pre-change binary or an independent reversion, then the ordinary predicted gate passes"

## Settled contract

DG ruled on 2026-11-06: a capture of an integer function consumes only its
returned integer (DD58/DD55, journal 583). Redirects cannot change its
result kind or turn the call into a stdout capture. Integer functions
may still write stdout; no purity check or stdout ban was chosen.

Option C remains: integer producers work in typed capture and arithmetic,
including intrinsics. Do not repair this by banning `$(f)`, interpreting an
integer as a process status, or adding new redirect forms to intrinsics.
Quoting a capture renders the integer under DD30, not the function's output.

The old F6 example is recorded in `q-nonvoid-classifier-residuals` Q1:
an f that echoes "out" and returns 7 yields integer 7 through `$(f)`, but a
redirect makes it take the statement/stdout path. `$(f 2>&1)` then draws
SB4016, while `$(- f 2>&1)` captures "out". The former must preserve integer
capture; the latter must get the same SB4076 as `$(- f)`.

A void adapter, `fn output_f { - f }`, remains valid: `$(output_f)` captures
that body's stdout after its ordinary statement discards f's integer.
Anonymous bodies retain void returns and compatible void forwarding.
Their explicit status returns are now rejected by policy (DD55/DD86,
journal 584); `reject-anonymous-capture-status-returns` owns that separate
enforcement.

DD55 also rejects inert prefixes on status-less value-intrinsic captures
(DG, 2026-11-08; journal 590). `reject-statusless-intrinsic-suppression`
owns that enforcement. Coordinate the shared capture-kind interpretation,
including integer intrinsics, without duplicate checks or allowing a
redirect wrapper to change which result is consumed.

## Implementation boundaries

Use the canonical function-kind and capture classification across validation,
typing, lowering and both backends. A `Redirected` wrapper must not change
the selected result channel. Keep the integer's type and value through
redirect scope/restore and caller temporaries; do not recover it by parsing
stdout or manufacture zero when setup prevented a return.

Classify integer-value versus stdout capture before applying DD88's
connected-writer check. The stdout guard must still reject genuinely
abandoned stdout captures; do not bypass it wholesale. Preserve actual
redirection order/effects and output to any enclosing active capture.

Keep no-reach, argument/body boundaries, normal taint, typed return
forwarding and integer pipeline-stage refusal. DD130's failure-class
implementation and the left-to-right evaluation work have their own owners;
this task does not invent an error-to-integer fallback or a new handling
surface. Duplicate-definition enforcement belongs to the existing P1
`reject-duplicate-function-definitions`, not new replacement machinery here.

Re-measure the current cases and affected specs before implementation.
Allocate new ids from spec.db history and predict the sweep changes;
the historical Q1 snippet is not a fresh native/C measurement.

## Integration remeasurement: 2026-12-06

At integration baseline `6087d80e`, a direct
`int value=$(number hello >number.out)`, with `number` writing stdout and
returning 257, still receives SB4075 at 2:11 in native, C emission and IR
export. The probe never reaches generated execution. Evidence is in session
`50f05e21-e838-4197-bd58-4b355f8ff3c5`,
`files/cpp-redirected-results-after-6087d80e/probes/integer-capture.sb`
and `results.json` in that directory.

The C++ increment supports compatible redirected integer forwarding inside a
named function, followed by an ordinary direct integer capture of that wrapper.
That distinct form preserves 257 and stdout routing; it does not repair or
claim admission of the direct redirected capture above.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: the kind switch persists, though the diagnostics have
drifted.
- `int value=$(number hello >number.out)` is still SB4075 at 2:11.
- For `fn f -> int { …; return 7 }`, `int v=$(f 2>&1)` is no longer SB4016: it
  is SB5020 (a tainted stdout capture), and under --no-taint SB4030
  (string-to-int); the redirect still turns the integer call into a string
  capture.
- `str v=$(- f 2>&1)` captures [out] with no SB4076 under --no-taint; without
  it, it stops at SB5020.
- The controls are correct: `int v=$(f)` gives v=7, and `$(- f)` gives SB4076.

## DD139, 2026-12-13

[DD139](../decisions/DD139-capture-single-producer.md) rule 2 has refused
anonymous capture bodies since
[enforce-capture-single-producer](enforce-capture-single-producer.md)
landed in journal 716. That supersedes the paragraph above on their void
and status returns. `reject-anonymous-capture-status-returns` closed as
superseded by the enforcement task, which inherits its preservation
obligations. The named adapter `fn output_f { - f }` becomes the only
spelling for an integer function's stdout. DG ruled the same for `$(exec f)` on 2026-12-13
(DD139's F3): an integer `f` is refused there, and the wrapper is the
repair. `$(f 2>&1)` and `$(- f 2>&1)` are each one producer with a
redirect, so this task's gates stand
([journal 714](../journal/714-captures-hold-one-producer.md)).
