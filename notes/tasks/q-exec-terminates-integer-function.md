title: "Should a redirect-free `exec PROGRAM` end a returning path for SB4037?"
status: open
priority: P3
kind: question
component: [sash]
rc: post
depends: []
gates:
  - "DG rules whether a redirect-free process-replacing `exec PROGRAM` ends a returning path for definite-return (SB4037), recorded as a DD74 addendum"
  - "if accepted, `fn f -> int { exec PROGRAM }` compiles without a trailing `return` in native and C, while an exec with an attached redirect still needs a result (DD130 setup failure returns)"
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
- [q-exec-in-capture](q-exec-in-capture.md) will reject process-replacing exec
  inside captures (DD86), so its integer-helper fixtures need the trailing
  `return` until this is ruled.

## Options

1. Count a redirect-free `exec PROGRAM` as terminating, like `exit`/`fail`.
   The trailing unreachable `return` disappears.
2. Keep today's rule and record it, so an integer function always states its
   result after an exec.
