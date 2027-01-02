title: "Evaluate words and expressions left to right"
status: open
priority: P2
kind: bug
component: [sash]
rc: blocker
depends: []
gates:
  - "DD86's left-to-right rule holds across argument lists and within words and reached operands, for captures and value calls, in both backends"
  - "earlier reads retain their values before a later capture mutates the source; visiting an expression without materializing its value is not enough"
  - "the two `$?` rows below obey DD55, with specs in both modes"
  - "existing lazy evaluation and function/capture/process boundaries are preserved; an unreached operand or pattern never runs"
  - "status and taint analysis do not apply a later capture's effects to an earlier read"

## Decision, 2026-11-06

DG chose **left-to-right**, for the principle of least surprise. DD86,
DD55 and journal 580 record the rule. It covers both the order of words
and the component reads/captures inside one word or reached operand;
retaining capture hoisting is no longer an option.

The existing task slug is retained for its links, but this is now an open
implementation bug, not an unanswered language question. No implementation
is included in the decision recording.

## Evidence

Rechecked 2026-11-06 at `51af4312`: the first global-mutation example below
still compiles and prints `new X new` with the ordinary native compiler.
The `$?` examples were not re-probed in this check.

Within a lowered argument list or word, captures run before its other
reads, so source order is not evaluation order. This is batch-531's
"Capture-hoisting order" (`batch-531-findings.md`, section 12).
It was found during F1+F4, exists on base, and is the same on the branch
wherever the branch compiles the program.

Measured at ab133dd2; native and C are identical:

```
str g=old
fn f { g=new; echo X }
echo "$g" "$(f)" "$g"      # current: new X new; required: old X new
```

That the write happens is settled: a capture body writes globals like any
other code (DD#86 addendum 2026-09-28, DG: "changes to globals … survive
unless a fork is required"). The timing is now settled too: evaluating in
text order must print `old X new`.

```
fn t { /bin/true }
/bin/sh -c "exit 3" || echo "[$?]" "$(t)"   # prints "[0] "; DD#55 requires status 3
/bin/sh -c "exit 3" || echo "$(t)" "[$?]"   # prints " [0]" and compiles
```

**The `$?` rows already contradicted DD55 before this ruling.** In the first, `$?` is the
handling branch's first expression, yet it reads the status that `$(t)` left
behind. In the second, `$?` is not the first expression, and DD#55 makes
that SB5012. Under left-to-right evaluation:
- the first row must read the original status 3;
- the second row must be SB5012.

## Implementation boundaries

The accepted selector prerequisite repairs the shared
within-word `lift_concat` path and source ordering in explicit glob operands
and glob-containing mixed lists (journal 647). It materializes earlier
component values, including string conversion, before later lifted effects.
`globsel.3`, `.31`, `globsugar.8`, `.16` and their independent reversions
pin these routes. The ERR guard migration `errnul.39` and reverse-order
control `.40` distinguish an earlier safe read from a later NUL-bearing one.
This is partial delivery, not completion of general argument-list ordering,
the status rows above, or the independent redirect-timing task.

The collection-key delivery ([journal 670](../journal/670-operand-word-collection-keys.md),
2026-11-25) additionally repairs shared arithmetic lifting. `&&`, `||`
and ternary alternatives lift only on their reached paths; earlier
arithmetic operands are retained before a later lifted call can mutate
their storage. Integer defaults carry their subject type and evaluate that
subject once. Internal `TestValue` branches do not publish a new `$?`.
`keyeval.1`-`.6`, `maparith.10` and independent lazy/retention/default/status
reversions pin these routes in both backends. This does not close general
argument-list ordering, the two status rows above, capture entry checking
or attached-redirect timing.

General `arg`/`getenv` defaults ([journal 674](../journal/674-general-lookup-defaults.md),
2026-11-26) additionally materialize defaulted lookups in shared lowering:
retain name/index before default effects, evaluate both operands before lookup,
and retain the result before a later argument runs. `lookup.69`, `.70`,
`.72`-`.75`, `.82` and `.83` pin word composition, eagerness, retained operands,
failure ordering and stage classification in native/C. This uses the existing
total value walker and retention helpers, not a second recursive evaluator.
General argument-list ordering, the status rows and attached redirects remain
open; this delivery is bounded to the defaulted-lookup path.

The independent C++ compound-update increment, measured on December 9 with
integration HEAD `f85f444c` and the frozen native compiler recorded in
journal 724.092, adds another witness.
In `sash-cpp/tests/generated/compound-order.sb`, a String RHS changes its
target from `A` to `changed` before returning `x`; an Int RHS changes its
target from 10 to 100 before returning 5. Native prints
`scalar:changedx:105`, while retained-left-value evaluation requires
`scalar:Ax:15`. The C++ corpus asserts both outputs independently rather than
turning the native ordering defect into a target contract.
[journal 724.092](../journal/724.092-compound-updates-and-substrings.md)
records the source and controls. This is native execution evidence, not a fresh
C-backend measurement or a native repair; compound scalar reads belong to this
existing ordering owner.

The C++ expression-emission increment adds two native witnesses on December 11
at integration HEAD `a2b06d80`, without changing native sources or products.
In `sash-cpp/tests/generated/expression-failures.sb`, the `effect` case runs
the later capture before the earlier required-value failure, so ERR observes
`completed=9` instead of 0. The `comma` case silently drops the reached
`1 / zero` in `$(( 1 / zero, 7 ))`, publishes 7 and continues instead of
raising the checked division failure. Read-only value sequencing must evaluate
each reached operand even when only the last value is retained; visiting a
discarded value without emitting its checked computation is insufficient.
The independent C++ expectations require the failure and preserve the old
assignment target. Native expectations record its distinct current output;
they are not authority for the repaired expression emitter. This is native
execution evidence, not a new C-backend measurement or native repair.
[Journal 724.098](../journal/724.098-expression-first-emission.md) retains
the branch evidence. Consolidation adds these witnesses to this existing
main-owned bug; it does not close it or substitute C++ acceptance for a
native/C repair.

The out-array `match`/`matchall` repair
([journal 696](../journal/696-match-operands-that-capture.md), 2026-12-11)
lifts its subject and pattern left to right, through the shared
`functions::lift_operands_in_order`. An operand is retained only when a later
one needs a lift, and the last operand never is. The pattern is last, so
SB5106 can still read its certificate. `matchcap.8`, `.9` and independent
order/retention reversions pin this in both backends.

The two-argument form still takes the general argument path, and the
argument lists themselves remain open. Measured 2026-12-11 on that fix,
native and C both print `n2 x=zz`; left to right requires `y2`:

```
fn i -> int { x=zz; return 0 }
array _patterns=("a(b)"); attest p in _patterns [[ r? $p ]]
x=ab
if match $x "${_patterns[$(i)]:?missing}" { echo y2 } else { echo "n2 x=$x" }
```

`lift_int_func_args` retains nothing. `lift_operands_in_order` is a
candidate for the general repair. Whether it fits argument lists that splat
or elide has not been checked.

`[[ && || ]]` operands and DD66 dispatch patterns are already lazy, since
F8 (B87, journal 550) and F9 (B86, journal 551): one that is never reached
never runs. Preserve that while repairing the order inside each reached
operand, just as inside an argument list or interpolated word. Preserve
the once-only dispatch subject value too.

Keep evaluation in its owning body/process, and preserve collection
identity arguments. Use the existing shared lowering rather than a
private capture walker or a backend-specific order. Both backends must
consume the ordered values; a later load from mutable storage would undo
an earlier visitor-order fix.

~~Capture entry is separately settled: DG chose no caller-status inheritance
(DD55/DD86, 2026-11-07; journal 586). The body starts fresh, and its own
handling flow can establish status. `bug-sb5012-sb5094-nested-body-flow`
owns that pending checker repair; word order cannot authorize an inherited
read.~~ DD139 supersedes that anonymous-body model: producer operands use
the surrounding context and adjacency, while a named callee starts its own
function context. The DD139 section below retains the current witnesses.
Direct intrinsic value expressions retain their surrounding context.

Attached-redirect timing is settled too: arguments first in both standalone
commands and stages (DD86, 2026-11-07; journal 585).
`q-stage-capture-redirect-order` ~~owns that pending phase-order repair~~
landed that phase-order repair in journal 758.
Neither task permits captures-first evaluation of the words themselves or
moving stage arguments back to the parent.

DD55's 2026-11-09 single-write rule adds a downstream publication
requirement for `echo`/`write`, owned by
`bug-echo-partial-line-before-abort`. That task must consume stable,
source-ordered values, not merely collect pointers after captures have
already run. This task's ordering repair does not by itself prove one
output request; the two owners must preserve each other's contracts.

## Pointers

- The findings index entry has ev3/ev10 (a pure `echo` capture leaves `$?`
  alone). ev12-ev14's inherited body reads now require refusal, not an
  ordering-dependent captured status.
- The probes are in the session archive `files/port-f1f4-probes.tar.gz`
  (`cb/ev1`-`ev14`), and the name rows are under `files/p531-ledger.md`.
  The ab133dd2 re-probes of the rows above are in `files/port-f5-probes.tar.gz`
  (`q/hn1.sh`, `q/ev5.sh`, `q/ev6.sh`).
- Related: `bug-sb5012-sb5094-nested-body-flow` owns SB5012 for ev12-ev14
  under the no-inheritance ruling.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c, native and C: the DD86 left-to-right ruling
(journal 580) is only partly delivered (journals 647/670/674/696); this is
item 4 of DG's chain in status.md. Order within one word is fixed
(`"$g$(f)$g"` gives `oldXnew`). Still failing:
- the argument list: `echo "$g" "$(f)" "$g"` prints `new X new`;
- `$?` row 1: `/bin/sh -c "exit 3"` or-listed with `echo "[$?]" "$(t)"` prints
  `[0] ` where DD55 requires 3;
- ~~`$?` row 2: the swapped row compiles where DD55 requires SB5012;~~
  SB5012 since journal 751 (see the note below);
- the match row prints `n2 x=zz`; it should print y2.

## DD139, 2026-12-13

[DD139](../decisions/DD139-capture-single-producer.md) rule 4 makes a
capture an assignment from one producer, not a body
([journal 714](../journal/714-captures-hold-one-producer.md)). The
producer's operands read the surrounding context, including `$?` and `$!`,
with the adjacency a direct read has there. DG accepted that on 2026-12-13
(DD139's F1), so it supersedes the "Capture entry is separately settled"
paragraph: no capture body starts fresh. A called function's body still
does. The two `$?` rows above are where that adjacency still fails.

Left-to-right order therefore also decides what a later capture's operand
reads. bug-sb5012-sb5094-nested-body-flow's ev14 and ev13 join the two `$?`
rows:
- ev14, `/bin/sh -c "exit 3" || echo "$(echo "in=$?")" "$(t)"`, has row
  1's shape and must read 3.
- ev13, the swapped order with a `t` that leaves status 0, has row 2's
  shape and must be SB5012.

On 755ab7be all four programs draw SB5020 on `$(t)` by default. With
`--no-taint`:
- row 1 prints `[0] ` and row 2 compiles and prints ` [0]`, as recorded
  above;
- ev14 already prints `in=3`;
- ev13 prints ` in=0`.

The specs gate 3 asks for will need `$(t)`'s output handled.

The rows themselves capture only named functions, so DD139 leaves them
unchanged. `$(f)` runs `f` in this process and its writes persist (rule 5),
which is the global-mutation row's premise. Gate 4's capture boundary now
means `$(f)`'s function boundary, plus `$(exec f)`'s process boundary.
`$(exec f ARGS…)` evaluates its operands left to right in the child (DD139
decision 6); [capture-exec-fork](capture-exec-fork.md) ~~owns that~~
delivered the child's evaluation in journal 725 (cap.94). The child lowers
the call as an ordinary one, so the order among its operands is an ordinary
call's, which this task governs.

## Join's collection operand, 2026-12-26

Journal 743 made `join`'s separator a value. `join` reads its collection when
it runs, after the separator: with `fn f { a=(y z); write "+"; }`,
`$(join a "$(f)")` gives `y+z` (`jsep.15`, `.16`). As the implementer reads
DD86 rule 9, the earlier value a collection-name operand retains is its name
(DD100), not its contents. A subscript also reads its collection after its key,
though there the data forces the order. That reading was reported to DG for
veto; this task should not snapshot a collection operand's contents without
his ruling.

The general bug is unchanged. Rechecked 2026-12-26: `str s=x`,
`fn f { s=y; write "+"; }`, `echo "$s" "$(f)"` prints `y +` (required `x +`);
with f replacing `a=(x y)` by `(y z)`, `echo "${a[0]}" "$(f)" "${a[0]}"` prints
`y + y` (required `x + y`).

## Journal 751, 2026-12-30

Journal 751's status walker reads a capture or call that may run before a
`$?` read as clobbering it, so row 2 and ev13 are SB5012 in both modes, with
or without `--no-taint`. So are `cmd || echo "$(- t)$?"` within one word and
the row 2 shape with a function that returns 4, which as.17 pins. The walker
refuses these; it does not change evaluation order.

Row 1 still prints `[0] ` where it must read 3, and ev14 still prints
`in=3`, so gate 3 remains open for row 1. The argument-list and match rows
were not re-probed.

