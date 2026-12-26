title: Reject suppression on status-less value-intrinsic captures
status: done
outcome: pushed
priority: P3
kind: compiler
component: [sash]
depends: []
gates:
  - "Captured value intrinsics without a separate status receive a located refusal for their source - in native and C, independent of taint switches"
  - "The rule covers string/integer results and all otherwise legal capture placements; wrappers and redirects do not change result kind"
  - "Bare arg/getenv lookup handling/discard is preserved; their literal-default forms are value-only and reject inert capture prefixes"
  - "Ordinary value captures, external stdout captures, explicit integer/pid discard and existing body/operand boundaries are preserved"
  - "Historical noreach.12 and other affected specs are reviewed; a prefix refusal is not accepted as proof of the no-reach barrier"
  - "Changed contracts use fresh global ids; focused before/reversion evidence and the full predicted gate pass"

## Delivered, journal 741

A `-` on a capture of a builtin that returns only its value is SB4076 at
the `-`, in native and C and under `--no-taint`: "`strlen` returns only
its value, which the capture consumes, so `-` has nothing to discard —
use `$(strlen …)` without `-`". `validate::inert_capture_discard` asks
`ssa::capture_value_only`, which classifies by the canonical builtin and
its legal form, not by a private name list. The same check now raises
journal 663's refusal of the defaulted lookups.

Value-only: `len`, `strlen`, `wait`, `keys`, `join`, `toupper`, `tolower`,
`basename`, `dirname`, `argv`, `argc`, `status`, `epochseconds`,
`epochuseconds`, `random`, `getpid`, `getppid`, `getcpid`, `waitstatus`,
`signum`, and `arg`/`getenv` with a default. A builtin with a second
result keeps `-`: `match`, `sub` and `gsub` (DD#132), `mkdtemp` (DD#135),
and bare `arg`/`getenv` (DD#101). `getcwd` is held among them while
`bug-intrinsic-failure-is-fabricated-success` asks DG whether its failure
is a status; that task also carries `random`'s failure handling. (Journal
744 settled both: `getcwd` has an operational status and keeps `-`
(DD130 rule 7); `random` stays value-only.)

1. supval.36–47 pin the refusal, each as its program's only diagnostic,
   at the `-`, in both modes; supval.45 runs under `--no-taint`.
2. They cover integer and string results in a declaration (.36), word
   interpolation (.37), a builtin with no argument (.38), a call's
   argument (.39), a function body (.40), for-loop words (.41, .42),
   `wait` and `status` (.43, .44), an array literal (.45), string
   interpolation (.46) and a `[[ ]]` operand (.47). A redirect on an
   intrinsic is SB4046 with or without `-`. Each wrapper probed is
   refused by its own rule first: a group, list or job inside the capture
   (SB5113), `$(exec toupper b)` (SB5113), a pipeline stage or `!`
   (SB5073), `- !` (SB4019), a capture as an arithmetic operand (SB4035)
   and a capture in a `:-` default (SB4070).
3. Bare `$(- getenv NAME)` and `$(- arg N)` still compile. The defaulted
   forms stay lookup.25/.26/.71.
4. No spec flipped. Each refusal's control, its program without `-`,
   compiles in both backends and prints the expected value. `- wait` and
   `- f` as statements still compile.
5. noreach.12 now fails its operand on a legal form,
   `$(- getenv "$(/bin/false)")`; DD#55 records why.
6. The ids are first-ever, and every one was red on journal 740's binary.
   Stubbing `capture_value_only` to answer false turned 15 red natively:
   supval.36–47 and lookup.25/.26/.71. The predicted gate passed.

## Accepted rule

DG chose **reject** on 2026-11-08 for a `-` on a value-intrinsic capture
with no separate status to discard. DD55 records the rule, with companion
text in DD58/DD70/DD111 and GUIDE. Journal 590 records the decision;
R3 in `q-suppression-reach-residuals` is closed as a policy question.

Reject `$(- toupper abc)` and status-less integer counterparts such as
`$(- strlen abc)`. The capture consumes the intrinsic's value; the
prefix cannot claim to discard another result that does not exist.
Use the ordinary capture without `-`. The rule follows result channels,
not whether particular arguments make an otherwise fallible operation
known to succeed.

## Boundaries

Use the canonical builtin identity and result/capture classification.
Do not introduce a private name list or repair only the historical
`lift_suppressed_capture` path. Cover ordinary assignments, declarations,
arguments, interpolation and nested expressions wherever the capture
itself is otherwise legal. Wrappers and redirects do not create a status
or turn a value capture into stdout capture; this grants no new redirect
or statement-position syntax to intrinsics.

DD101's bare `arg`/`getenv` forms have lookup status as well as a value.
Preserve legal status discard and ordinary capture-condition handling, while
`reject-discarded-status-consumers` forbids consuming an explicitly
discarded status. Preserve legal external stdout captures too.

DD101's 2026-11-12/13 revisions require that handling/discard and add
literal-default value-only forms for both lookups. These are implemented by
`require-getenv-status-handling` (journal 663), including the SB4076
default-prefix refusals pinned by `lookup.25/.26` and reversion.
General statusless-intrinsic enforcement remains open. Preserve `$(- arg N)` and
`$(- getenv NAME)`, but reject `$(- arg N DEFAULT)` and
`$(- getenv NAME DEFAULT)`: the defaults already resolve absence and leave
no status to discard. Classify by legal form, not builtin name alone.
All four forms remain tainted; existing status-availability rules still apply.

DD135's implemented `mkdtemp` constructor also has a real second result:
operational creation status. Preserve its ordinary implicit check, legal
capture-condition and `$(- mkdtemp)` status discard, with empty text on
handled recoverable failure. Preserve its
[delivered result contract](mkdtemp-value-intrinsic.md); do not treat every
clean value intrinsic as statusless.

DD132 gives scalar `match`/`sub`/`gsub` a real boolean beside their text,
implemented and accepted in `q-glob-semantics`: a text capture may
discard that boolean or consume it in
a regex capture-condition. That is not an exception for status-less
intrinsics. Preserve that delivered contract. Keep this rule
result-driven rather than freezing today's producer names into a private
list. Substitution sugar explicitly projects text.

Ordinary `- int_fn` and `- wait` discard the actual integer or pid rather
than simultaneously capturing it. Preserve them and the separate
`waitstatus` latch. A getter's integer value is not itself a new status
channel merely because it represents an earlier command or child result.
Nor is the child outcome saved by `wait` a status of that invocation.

No-reach still protects operands and bodies. Heap exhaustion and other
fatal faults remain fatal (DD130); they do not justify the prefix.
Recoverable attached-redirect handling requires an otherwise legal form
and cannot change a callee's result kind or manufacture a successful
empty value. Control-transfer prefixes are separately rejected by DD55,
with enforcement in `reject-control-transfer-suppression`. DD70 preserves
intentional no-ops and separately rejects known pointless statements;
`reject-pointless-statements` owns that check. DD31 separately rejects
arithmetic prefixes, with enforcement in `q-arith-test-statement-status`.
Preserving integer discard here is result-kind permission, not an
exemption from the new statement-effect check.

Coordinate integer capture classification with
`bug-int-capture-redirect-switches-kind`, and operand-barrier coverage
with `reject-nonadjacent-suppression`, without duplicate checks/specs.
No diagnostic number or implementation architecture was selected here.
The diagnostic should locate the prefix and explain that the capture
already consumes the only result, advising removal of `-`.

## Evidence and regression obligations

The 2026-11-26 `epochuseconds` addition follows `epochseconds`' existing
integer-value path and inherits this pending guard. The frozen pre-addition
compiler at `4388dcfd` accepts `echo $(- epochseconds)` through `--emit-c`;
the new native clock likewise accepts `echo $(- epochuseconds)`. Both are
statusless captures under this rule. The clock addition does not implement
general statusless-intrinsic enforcement or introduce a clock-only exception.

R3 retains the original native/C measurement and archive pointer. It
was not rerun or revalidated against later language changes. Review the
historical `noreach.12`, `int n=$(- strlen $(/bin/false))`: its runtime
operand-failure assertion cannot survive as evidence for no-reach if
the source now rejects for the inert prefix. Preserve that boundary on
a legal form, and avoid rival coverage.

Revalidate fixtures and measure all affected specs before implementation.
Use focused refusals and preservation controls in both backends, proving
the refusals against the before binary and relevant independent reversions.
Allocate changed contracts fresh ids above the spec.db historical
high-water mark and predict NEW/RETIRED/FLIPS/TOTAL from the actual impact,
not from this one historical fixture.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: DD55 R3 (journal 590) is delivered only for the SB4076
getenv-default subset (journal 663, lookup.25/.26). `$(- toupper abc)`, `$(-
strlen abc)`, `$(- epochseconds)` and `$(- epochuseconds)` still compile; `$(-
getenv HOME)` stays legal. The historical spec noreach.12
(errors.sh:4274-4276) still uses `$(- strlen $(/bin/false))`.
lift_suppressed_capture is at transform/functions.rs:684-709. The filed kind
was bug.
