title: Reject suppression prefixes on control transfers
status: done
outcome: pushed
priority: P3
kind: compiler
component: [sash]
depends: []
gates:
  - "Source - on return, exit, fail, break or continue receives a located refusal in native and C, independent of taint switches"
  - "Bare/valued/forwarding returns, default/explicit termination statuses, counted loop transfers, redirects and nested bodies cannot evade the rule"
  - "Unprefixed transfers, non-void call-site discard eligibility, compatible forwarding, constant results, no-reach and terminal routing retain their contracts"
  - "Fixtures are otherwise legal under current return/capture/type rules; historical Q1 results are not treated as fresh evidence"
  - "Changed contracts use fresh global ids; focused before/reversion controls and the predicted ordinary gate pass"

## Delivered, journal 741

A `-` on `return`, `exit`, `fail`, `break` or `continue` is SB4076 at the
`-`, in native and C. Each message says why the prefix has nothing to
discard, and to drop it. For `return`: "a `return` hands its status to
the caller, which may discard it at the call (`- f`)". For `exit` and
`fail`: "it ends the program, and no prefix makes it resumable". For
`break` and `continue`: "a loop transfer has no failure of its own". The
parser judges the finished statement in `suppression_target_error`
(called from `check_rejected`) through `BuiltinCmd::control_transfer`. A
head `-` on a list stands before its leftmost operand, so `- exit 3 && b`
is refused.

1. dashxfer.1–9 pin the refusal, each as its program's only diagnostic,
   in both modes; dashxfer.9 runs under `--no-taint`.
2. They cover bare, valued and forwarding returns (.1, .2, .3), a default
   `exit` (.4), `fail 2` (.5), `break` (.6), a counted `continue 2` (.7),
   `exit 11` in an EXIT handler (.8) and `break 1` (.9), in function
   bodies, nested loops and a handler. exfail.40/.41 pin `- fail` and
   `- exit 7` beside ERR and EXIT handlers. A redirect on any of the five
   transfers is SB4046 with or without `-`, and `$(- exit)` or
   `$(- return)` is SB5113.
3. No spec flipped, including exfail.13/.15/.16's unprefixed routing.
   Each refusal's control, its program without `-`, compiles in both
   backends and runs as expected. `- f` at a call site still compiles.
4. The fixtures were written fresh against current rules; Q1's tables were
   not reused.
5. The ids are first-ever, and every one was red on journal 740's binary.
   Stubbing `control_transfer` to answer `None` turned 11 red natively:
   dashxfer.1–9 and exfail.40/.41, which replace exfail.14/.17. The
   predicted gate passed.

## Accepted rule

DG chose **reject** on 2026-11-08 for source `-` on `return`, `exit`,
`fail`, `break` and `continue`. DD55 records the rule, with companion
text in DD70/DD74/DD128/DD130 and GUIDE. Journal 591 records the decision.
Q1's control-transfer cohort in `q-suppression-and-stage-residuals` is
settled; this implementation remains open.

Locate the prefix and explain that it must be removed, not silently
ignored. A return may send a result to its caller, but the return
statement does not provide a separate discard site. Termination and
loop transfers likewise do not become resumable through a prefix.
No diagnostic number or implementation architecture was selected.

## Boundaries and implementation

Use the shared statement/command identity and traversal; do not add a
private classifier or recognize only a few textual forms. Cover bare,
valued and producer/forwarding returns, exit/fail with default and
explicit statuses, and ordinary/counted break/continue. Follow otherwise
legal placements through named bodies, captures, handlers and wrappers.
Do not grant legality to an independently forbidden form merely to
exercise the prefix check.

Attached redirects are not an exception. DD130's recoverable file-error
handling requires an otherwise legal handler; its failure classification
does not turn a forbidden prefix into a legal one. Coordinate with
`recoverable-file-failures` without changing the order or effects of
unprefixed transfers.

Preserve `- f` at a non-void function's call site and ordinary integer/pid
discard as result-kind-legal forms. DD70's separate statement-effect check
can reject a known pointless invocation; that belongs to
`reject-pointless-statements`, not this prefix guard.
Rejecting `- return` is not a ban on returning a nonzero or
constant answer, compatible forwarding or self-tail calls. Preserve
ordinary return-producer handling, counted-loop targets and DD128's
exit/fail routing and once-only process ownership.

Operand and body failures retain no-reach; fatal faults remain fatal.
This does not legalize explicitly discarded status consumers or
anonymous status returns. Coordinate with those enforcement owners,
and with `reject-nonadjacent-suppression`, without duplicate checks or
conflating authored prefixes with internal unchecked-handling flags.

The no-op `:` is not in this cohort. DD70 preserves it, including its
otherwise legal suppressed form, while separately rejecting pointless
result-only statements. Q5 is settled with enforcement in
`reject-pointless-statements`. DD31 separately rejects arithmetic
prefixes; `q-arith-test-statement-status` owns that enforcement.

## Evidence and regression obligations

Q1 retains its F1+F4 tables and archive pointer. No fixture was rerun for
this recording; those tables predate return-kind/capture enforcement and
the `fail` builtin. Revalidate each fixture before relying on its result.

Use otherwise legal refusals and unprefixed preservation controls for
all five transfers, both backends and relevant taint modes. Pin the
prefix diagnostic, not any unrelated rejection or a generic nonzero exit.
Prove new refusals against the before binary and relevant independent
reversions. Review affected specs, preserve any operand/transfer
assertions on legal source, allocate changed contracts above the
spec.db historical high-water mark, and predict the full gate from the
actual NEW/RETIRED/FLIPS/TOTAL impact.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: the DD55 rule (journal 591) is not implemented. `- exit
7` (rc 7), `- exit`, `- fail` (rc 1), `- fail 3`, `- return`, `- return 0`, `-
return g`, `- break` and `- continue` all compile in both backends. The filed
kind was bug, but this is a newly accepted rule. exfail.14 and exfail.17
(spec/termination.sh:47-57, journal 576) pin the prefixed forms as legal;
migrate them to fresh ids. `- exit 2 2>/dev/null` is SB4046 (no redirect on
exit), which does not count as coverage.
