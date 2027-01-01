title: "Should a redirect-free `exec PROGRAM` end a returning path for SB4037?"
status: open
priority: P3
kind: question
component: [sash]
rc: post
depends: []
gates:
  - "DG rules whether a redirect-free process-replacing `exec PROGRAM` ends a returning path for definite-return (SB4037) in a status function or a predicate, or whether DD58 rule 10's refusal extends to them, recorded as a DD74 addendum"
  - "if it ends a path, a status function and a predicate whose last statement is a redirect-free `exec PROGRAM` compile without a trailing `return` in native and C, while an exec with an attached redirect still needs a result (DD130 setup failure returns)"
  - "specs pin the ruling in both backends, red under a reversion"

## What

Found during backlog grooming on 2026-12-12 (journal 709), at e2471a1c. The
question was first recorded as a FLAG in the closing note of
[enforce-function-return-kinds](enforce-function-return-kinds.md), which is
done; this task gives it an open owner.

Journal 577 counts only self-tail edges and `exit`/`fail` as terminating for
SB4037. A process-replacing `exec` is not counted, so an integer function
whose last statement is `exec PROGRAM` is refused:

```sh
fn f -> int {
  exec /bin/echo hi
}
int n=$(( (f) ))
echo "[$n]"
```

gives `error [SB4037] function `f` must supply its integer result on every
returning path`. Adding an unreachable `return 0` after the exec compiles; the
program prints `hi` and exits 0, because the replacement never returns.

## Why it is a question

As I read the records, nothing decides it either way:

- A failed replacement is already terminal: exec syscall errors exit 127 and
  argv NUL failures exit 1.
- Under DD130 an exec with an attached redirect can return its setup failure
  to the caller
  ([bug-return-exec-redirect-setup-aborts](bug-return-exec-redirect-setup-aborts.md)),
  so only the redirect-free form is a candidate.
- ~~[q-exec-in-capture](q-exec-in-capture.md) will reject process-replacing exec
  inside captures (DD86), so its integer-helper fixtures need the trailing
  `return` until this is ruled.~~ SB5118 now refuses process-replacing exec
  in integer functions outright (DD58 rule 10; see below).

## Options

1. Count a redirect-free `exec PROGRAM` as terminating, like `exit`/`fail`.
   The trailing unreachable `return` disappears.
2. Keep today's rule and record it, so ~~an integer function~~ a status
   function or predicate always states its result after an exec.
3. Extend DD58 rule 10's reason to status functions and predicates: neither
   could return its status once `exec` replaced it, so refuse the exec there
   too (and, as for integers, in what they reach). This refuses a function
   that checks its inputs, returns a status on failure and otherwise
   replaces itself, which option 1 would admit.

## SB5118, 2027-01-01 (journal 755)

DG ruled that an integer function must not `exec`, since it could never
return its integer (DD58 rule 10). SB5118 refuses the example above at the
`exec` (2:3), before SB4037 runs, so the integer half of this question is
moot. The slug is retained.

The question survives for the other two SB4037 checks, which share
`body_always_returns`, where `exec` does not end a path:
- A predicate (DD74): `fn s { exec /bin/true }` with `if s { echo yes }`
  gets "function `s` is used as a predicate but does not `return` on every
  path".
- A status function, with no predicate use: `int n=1`, then
  `fn s { if (( n == 0 )) { return 1 }; exec /bin/true }` (one statement
  per line) and `- s` gets "function `s` must supply its status result on
  every returning path".

In both cases, adding an unreachable `return 0` after the exec compiles, and
the program exits 0 when `/bin/true` replaces it. Measured at 2a71708c plus
the journal 755 change. Option 3 is new: it is the AI's reading of how
DG's integer reason might carry over, not a ruling.

The status-function case reports SB4037 once per lowering (definition plus
each call). That repetition is
[bug-return-kind-errors-repeat-per-call](bug-return-kind-errors-repeat-per-call.md),
not this question.
