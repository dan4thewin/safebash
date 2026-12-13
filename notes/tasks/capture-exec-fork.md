title: "Implement DD139's `$(exec f)`: capture one function call in a forked child"
status: open
priority: P2
kind: compiler
component: [sash, sash-rt]
depends: []
gates:
  - "`$(exec f ARGS…)` with a user function `f` forks; the child evaluates the operands and runs `f` with stdout on the capture, in native and C, and `--emit-ir` represents the site"
  - "only the output and the exit status return: no binding, taint resolution, working directory, descriptor, signal disposition or latch crosses back"
  - "the text is tainted; the status behaves as an external's: implicitly checked, discarded by `-`, and a DD88 capture-condition producer"
  - "the capture reaps its child privately, so `$!`, `getcpid`, `waitstatus` and `wait` never see it; EXIT and ERR never run in the child"
  - "integer functions and `exec PROGRAM` in the child follow DG's rulings on DD139 FLAGs F3 and F2"
  - "a child failure, abort or diagnostic reaches the parent's check; jobs the child starts belong to the child"
  - "real-CLI specs in both modes with reversion controls; the predicted ordinary gate passes"

# Implement `$(exec f)`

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
  returns, so its DD127 single-use permission has nothing to map back.

FLAG for DG: DD139's FLAGs F2 and F3 await DG's rulings.
- **F2:** `exec PROGRAM` in the child. Rule 7 rejects it for now. The
  recommendation is to allow it, since the parent remains to collect the
  output.
- **F3:** integer functions. Rule 6 rejects them. The wrapper `fn out { -
  f }` captures an integer function's stdout instead. Today `str y=$(- f)`
  on an integer `f` gets SB4030, and the wrapper works.

## Boundaries

Today `$(exec f)` gets SB5011 ("`exec` target 'f' not found"); replace that
for user functions. enforce-capture-single-producer refuses `$(exec
/bin/echo hi)` and every other non-function operand (rule 7).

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
task, because its recommended default (FLAG F4) emits `$(exec f)`.
