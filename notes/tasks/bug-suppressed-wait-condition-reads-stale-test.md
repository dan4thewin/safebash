title: "Bug: `- wait` deciding a condition or an `&&`/`||` continuation reads a stale truth value natively and a forced true in C"
status: done
outcome: superseded
superseded-by: reject-discarded-status-consumers
priority: P2
kind: bug
component: [sash]
rc: blocker
depends: []
gates:
  - "`- wait` and `- wait PID` as a direct `if`/`elif`/`while`/`until` condition, and wherever their result decides an `&&`/`||` continuation (`- wait && …`, `- wait || …`, `if a || - wait { … }`), receive a located refusal in native and C, independent of taint switches"
  - "the refusal's advice fits a pid, not a status (test it with `(( (wait) > 0 ))`, read the child's outcome with `$(waitstatus)`), and specs assert its text, so no co-fired diagnostic can satisfy them"
  - "statement-level `- wait`/`- wait PID`, an unconsumed tail `a && - wait`, `$(wait)`, `$(( (wait) ))` and `$(waitstatus)` after `- wait` keep working; the existing SB4016, SB4019, SB4025, SB4037 and SB4053 refusals are unchanged"
  - "dual-mode specs pin each refused position and fail on the pre-fix binary; the full gate passes with measured predictions"

## Found (journal 720)

The peel work's probe corpus compared native and C output for 3456 programs.
`wait.while.s` printed `i=1` natively and `i=2` in C. I had counted it among
the eight `wait` programs I put in the nondeterministic bucket, but it is
deterministic. base-sash (04994bf2, before the peel work) behaves the same,
so the bug predates journal 720.

## Evidence

Each program ran twice, once after `if /bin/false { : }` and once after
`if /bin/true { : }`, so a result that changes with that line was read from
a test that ran before it. The pid form ran after `/bin/true &; int p=$!`.

| program | native (false / true) | C (false / true) |
|---|---|---|
| `if - wait { echo y } else { echo n }` | n / y | y / y |
| `if - wait $p { echo y } else { echo n }` | n / y | y / y |
| `while - wait { (( i++ )); if (( i > 1 )) { break } }` | i=0 / i=1 | i=2 / i=2 |
| `- wait && echo y` | (nothing) / y | y / y |
| `- wait \|\| echo z` | z / (nothing) | (nothing) / (nothing) |
| `if /bin/false \|\| - wait { echo y } else { echo n }` | n / n | y / y |
| `if /bin/false { echo a } elif - wait { echo y } else { echo n }` | n / n | y / y |
| `if /bin/true && - wait { echo y } else { echo n }` | y / y | y / y |

The last row agrees only by coincidence, because native reads `/bin/true`'s
result. An earlier `until - wait` probe printed `body|done` natively and
`done` in C.

As controls, the same two-prefix probe ran with each of these as the
suppressed head: `(( 0 ))`, `(( 1 ))`, `true`, `false`, `:`, `echo hi`,
`/bin/true`, `/bin/false`, an `-> int` function and a status function. Each
gave one answer in both backends, whatever preceded it. Those forms are
wrong to compile at all, which is `reject-discarded-status-consumers`' work,
but they are deterministic. Only `wait` reads a stale value.

These are already refused: `if wait` and `while wait` (SB4016), `if ! - wait`
(SB4019), `if x=$(- wait) { … }` (SB4025), `- wait && … || …` (SB4053),
`return - wait` (SB4014, a parse error), and a function that ends in
`- wait` used as a predicate (SB4037). No spec places `- wait` in a consumer
position, which is how the divergence went unnoticed.

## Mechanism

- Native `emit_wait` (`sash/src/codegen/dispatch.rs:888-911`) calls
  `emit_wait_value` and never defines `test_result_var`. A condition then
  branches on whatever the last test left.
- C `emit_wait_c` (`sash/src/emit_c.rs:2200-2211`) writes
  `__test_result = 1`.
- `check_non_void_bare_wait` (`sash/src/transform/stmt_handlers.rs:286-296`)
  returns as soon as `state.suppressed > 0`. Nothing else refuses a
  suppressed head in a consumer position; that refusal is
  `reject-discarded-status-consumers`' undelivered work.

Two doc comments are stale:

- `emit_wait`'s doc says the status "lands in `$?`". DD126 §2 says `wait`
  does not touch `$?`; the child's outcome goes to `$(waitstatus)`.
- `check_non_void_bare_wait`'s doc opens with four orphaned lines
  (`stmt_handlers.rs:274-277`) describing a deleted
  `var s/pattern/replacement/flags` helper.

## Fix

Refuse. Nothing here needs a new ruling:

- DD55's "A discarded status cannot be consumed" (DG, 2026-11-08) rejects a
  directly suppressed command in `if`, `elif`, `while` or `until`, and
  wherever its status decides an `&&`/`||` continuation, `- a || b`
  included.
- DD126 rule 2 and its "no condition escape" add that `wait`'s value is a
  pid, never a predicate status.

Making native also write 1, or making both read `pid > 0`, would make the
backends agree on an answer that the decisions forbid the program to ask
for.

There are two routes:

- **Deliver `reject-discarded-status-consumers`.** That closes this task as
  superseded.
- **Land the `wait` subset first**, as journal 663 did for `getenv`.

Either way, use the shared predicate traversal in `ir.rs`
(`for_each_introduced_predicate_call` / `for_each_predicate_call`,
journal 720) rather than a private copy. It already visits every condition
and every consumed `&&`/`||` operand. It reports only commands, after
peeling `!` and redirects, so a suppressed head is where it currently stops.

Once the positions are refused, check whether C's `__test_result = 1` still
has a reader. If it has none, remove it, so that the backends no longer give
two answers to a question no program can ask. Correct both stale docs at the
same time.

## Related

- [reject-discarded-status-consumers](reject-discarded-status-consumers.md)
  owns the general rule. Its gates already cover these positions, but its
  2026-12-12 grooming did not record this backend divergence.
- [q-suppression-and-stage-residuals](q-suppression-and-stage-residuals.md)
  Q3 settled the policy.
- [bug-wait-backends-diverge-no-children](bug-wait-backends-diverge-no-children.md)
  (done, DD126) was a different divergence: `$?` after a childless wait.

## Resolution, 2026-12-30

Superseded by reject-discarded-status-consumers
([journal 752](../journal/752-a-discard-leaves-nothing-to-test.md)), the
first route above. Every position in gate 1 is SB4084 at the `-`, with gate
2's pid advice; 55.192 asserts the full text at each, in native and C, and
fails on the pre-fix binary. Statement-level `- wait`, an unconsumed tail and
`$(waitstatus)` keep working (55.196, 55.201), `$(wait)` and `(( (wait) ))`
keep their existing specs, and the older refusals keep their codes (55.202).
With nothing left to read it, C's `__test_result = 1` is gone, and both
stale doc comments are corrected.
