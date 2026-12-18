title: "Implement DD139's `$(exec f)`: capture one function call in a forked child"
status: done
outcome: pushed
priority: P2
kind: compiler
component: [sash, sash-rt]
depends: []
gates:
  - "`$(exec f ARGS…)` with a user function `f` forks; the child evaluates the operands and runs `f` with stdout on the capture, in native and C, and `--emit-ir` represents the site"
  - "only the output and the exit status return: no binding, taint resolution, working directory, descriptor, signal disposition or latch crosses back"
  - "the text is tainted; the status behaves as an external's: implicitly checked, discarded by `-`, and a DD88 capture-condition producer"
  - "the capture reaps its child privately, so `$!`, `getcpid`, `waitstatus` and `wait` never see it; EXIT and ERR never run in the child"
  - "integer functions are refused with the `fn out { - f }` repair (DD139 F3); `exec PROGRAM` in `f` or its callees is allowed and replaces the child, keeping the text written before it, while a nested `$(g)` in the child still refuses it (rule 7, F2)"
  - "a child failure, abort or diagnostic reaches the parent's check; jobs the child starts belong to the child"
  - "real-CLI specs in both modes with reversion controls; the predicted ordinary gate passes"

# Implement `$(exec f)`

## Resolution (journal 725)

[Journal 725](../journal/725-the-call-that-runs-apart.md) delivers DD139
rule 6 in native, C and `--emit-ir` (IR version 11). DD139 stays
`accepted`, because rule 7's transitive refusal still belongs to
[q-exec-in-capture](q-exec-in-capture.md). The specs are cap.77-99 in
`spec/misc.sh`. Each gate's evidence:
- **Fork, operands, backends, IR.** cap.77 returns the text, with a void
  call's status 0. cap.94 shows the operands evaluated in the child, whose
  `getpid` differs from the parent's. cap.95 (native only, like `jir.*`)
  shows `--emit-ir` writing the producer as authored and listing it in the
  new `isolated_captures` fact.
- **Nothing crosses back.** cap.82 covers a global, an array cell, a cell of
  a collection passed by identity and the working directory. cap.97 covers a
  descriptor and cap.98 a signal disposition. Taint resolution cannot cross,
  by construction: no function's own taint leaves its body (DD127, journal
  718), and the text is a fresh acquisition (cap.88). After the capture,
  `$!`, `$(getcpid)` and `$(waitstatus)` are SB5094 (DD126), so no latch can
  observe the child. That leaves `wait`, and cap.94 shows it never finds the
  child.
- **Text and status.** cap.88: the text is tainted, and one site may attest
  it. cap.78: a failing status is implicitly checked, and the abort names
  the call. cap.79: `-` discards the check and leaves the status in `$?`,
  for a void call too, without SB4076. cap.80: the capture is a condition;
  cap.81: under its own `-` or `!` that is SB4025. cap.89: each isolated
  capture is an SB5100 acquisition site. cap.93: output larger than a pipe
  buffer drains. cap.85: a redirect on the producer applies in the child.
- **Reap and handlers.** cap.94: the child is reaped privately. cap.83:
  `exit` and `fail` end only the child, and EXIT runs once, in the parent.
  cap.84: after a child's abort, ERR runs once, in the parent.
- **F3 and F2.** cap.87: an integer function is SB4030, with advice naming
  the `fn out { - f }` wrapper. cap.86: `exec PROGRAM` in `f` replaces only
  the child. The parent collects the text written before it, then PROGRAM's,
  with PROGRAM's status (4 in its second program). The gate's last clause, a
  nested `$(g)` in the child refusing `exec` in `g`, is rule 7's transitive
  refusal. No capture enforces that yet, so it stays with
  q-exec-in-capture, and cap.36 still pins today's unrefused in-process
  shape.
- **Failures and jobs.** cap.78 and cap.84 carry the child's diagnostics
  and failure to the parent's check. cap.96: that check is an abort point of
  the parent's own, which DD136's ERR attempts can see. cap.99: a job the
  child starts is invisible to the parent's `wait`.
- **The job choice (reported to DG for veto).** The child does not wait for
  its jobs: it exits when `f` returns. A job that still holds the capture's
  pipe delays its end of file, as in bash. A job whose stdout is redirected
  away can still hold it through the copy its redirect saved, which bash
  would not;
  [bug-job-redirect-holds-displaced-descriptor](bug-job-redirect-holds-displaced-descriptor.md)
  owns that, with the DD#120 scope copies that hold an outer reader the
  same way, and [background-external-direct-exec](background-external-direct-exec.md)
  removes the external-command wrapper.
- **Found on the way.** A forked child kept the capture frames it
  inherited, so an isolated call inside a buffered capture wrote its text
  into the child's copy of the buffer, and the text was lost. The child now
  drops them (cap.91). A background job in a buffered capture lost its
  output the same way, so `&` now disqualifies buffering (cap.92).
- **Controls.** On the pre-change binary (a63493ff) every new id is red in
  both modes except c:cap.95, a C skip. Every new id but cap.92 compiles a
  `$(exec …)`, which was SB5011 there; cap.92 was red for its own bug,
  printing `[after]`. Seven reversion stubs each turned their specs red,
  and each was restored byte-identically:
  1. no frame discard in the forked child: cap.91;
  2. `&` does not disqualify buffering: cap.92;
  3. no F3 refusal: cap.87 (the older pipeline-stage SB4030 still refuses,
     without the advice);
  4. not a capture condition: cap.80;
  5. no status after an isolated capture: cap.79 and cap.83;
  6. no abort point at the parent's check: cap.96;
  7. lowered in-process: cap.78, 79, 82-84, 86, 90, 94-99.
- **Gate.** Two predicted `mk -p 1 gate` runs passed. Gate 1
  (`NEW=196 FLIPS=0 RETIRED=0`, rows 8,427,892-8,442,683) ran the binary
  the stubs were restored to. Gate 2 (`NEW=0 FLIPS=0 RETIRED=0`, rows
  8,442,684-8,457,475) ran the final binary, after three refactors that
  left every `--emit-ir` output in the trace corpus unchanged. Each swept
  14,792 checks (7,603 native, 7,189 C): 14,769 passing and 23 C skips,
  with no failures, flips, retirements or ghosts.

DD139 rule 6. DG proposed it: "say x=$(exec f) where f must be a function
and the exec is an explicit fork/exec (thus subshell equivalent)". `$(f)`
shares a function's effects; `$(exec f)` isolates them, as `f &` does, but
its output comes back as the value.

## Contract

[DD139](../decisions/DD139-capture-single-producer.md)'s rule 6 and its
"`$(exec f)` in detail" section are the contract:
- The child evaluates the operands, as forked pipeline stages do (DD122
  rule 3; DD139 decision 6, reported for veto). A reap in an operand finds
  none of the parent's children. Today `- echo "$(wait $p)" | /bin/cat`
  prints `-1`.
- The status is `f`'s returned status, or zero when a void `f` completes.
- `exit N` or `fail N` in the child ends only the child, with status N.
  `-` applies to a void `f` too: today `$(- f)` on a void `f` draws SB4076,
  which `$(- exec f)` must not inherit. A converted `x=$(echo a; exit 3)`
  needs both
  ([process-state task](bug-convert-subshell-process-state-escapes.md)).
- Transport is always kernel-backed; a compiler-owned buffer never applies.
- `f` is checked as an ordinary function. Nothing it binds or resolves
  returns, ~~so its DD127 single-use permission has nothing to map back~~
  so only its output reaches the caller. Since 2026-12-14 (journal 718) no
  function's own taint leaves through a global or slot, and its output is
  attested where a capture or reader acquires it (DD127 rules 3-4). The
  site census (`output_taint::output_sites`) must count `$(exec f)` as one
  of `f`'s acquisition sites, so that SB5100 sees it; add that arm with
  rule 6, not before.

DG ruled DD139's F2 and F3 on 2026-12-13 ("F2 allow; F3 reject"):
- **F2, process replacement: allowed in the child.** `exec PROGRAM` in `f`
  or a function it calls replaces the child, and the parent still collects
  the output (rule 7). The text is what the child wrote before the
  replacement, followed by PROGRAM's output; the status is PROGRAM's exit
  status. Spec all three, including text an `echo` wrote just before the
  `exec`. A forked pipeline stage already behaves this way: `fn f { echo
  a; exec /bin/echo b }` with `f | /bin/cat` prints `a` then `b` today.
  With `exec /bin/sh -c "echo b; exit 4"` instead, the unhandled pipeline
  aborts with `f: command failed (exit 4)`, so the stage's status is
  PROGRAM's (journal 714, e1 and e4). A
  `$(g)` inside the child stays a refusal for `exec` in `g` and its callees
  ([q-exec-in-capture](q-exec-in-capture.md)).
- **F3, integer functions: rejected.** The wrapper `fn out { - f }`
  captures an integer function's stdout instead. Today `str y=$(- f)` on an
  integer `f` gets SB4030, and the wrapper works.

## Boundaries

Today `$(exec f)` gets SB5011 ("`exec` target 'f' not found"); replace that
for user functions. enforce-capture-single-producer refuses `$(exec
/bin/echo hi)` and every other non-function operand (rule 7) with SB5113
since journal 716 (cap.37).

Reuse the existing child machinery of background jobs and forked pipeline
stages (fork, the child's runtime state, private reaping) rather than a new
process path. The runtime calls EXIT and ERR handlers only in the original
process (DD128); keep that true here. The child's own diagnostics go to the
inherited stderr.

A background job started in the child belongs to the child. Whether the
child waits for such jobs before it exits is not settled by DD122 or
DD126; bring that choice to DG with the implementation.

sash-rt changes need `(cd sash-rt && cargo build --release)` before a
C-mode link.

[convert-capture-hoisting](convert-capture-hoisting.md) depends on this
task, because its default emits `$(exec f)` (DG's F4 ruling, 2026-12-13).
