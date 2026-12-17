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
  - "integer functions are refused with the `fn out { - f }` repair (DD139 F3); `exec PROGRAM` in `f` or its callees is allowed and replaces the child, keeping the text written before it, while a nested `$(g)` in the child still refuses it (rule 7, F2)"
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
