title: "Should statements after an unconditional transfer be refused?"
status: open
priority: P3
kind: question
component: [sash]
rc: decide
depends: []
gates:
  - "DG rules whether a statement that can never run after `return`, `exit`, `fail`, `break`, `continue` or `exec CMD` is an error, or stays legal"

# Unreachable statements compile silently

Found 2026-12-29 while probing `retire-command-groups` for DG. A statement
after an unconditional transfer in the same body compiles and never runs:

```sh
fn f {
  return
  echo dead            # compiles; never runs
}
```

`return; echo dead` behaves the same. sash has no warning tier, so a rule
here would be an error, not a lint. No DD or task covers it: DD14 notes that
statements after `exec CMD` are unreachable but does not refuse them, and
`reject-pointless-statements` covers statements whose only work is an ignored
result, not statements that never execute.

Bash accepts dead code. Refusing it would narrow a plausible spelling: an
early `return` used while debugging to bypass the rest of a body. Keeping it
lets code a reader may take for live sit there silently. A refusal also needs
a clear notion of "unconditional": a transfer inside an `if` branch does not
make the statements after the `if` unreachable.

Out of scope: `return { … }`, `return 1 { … }`, `break { … }` and
`exit { … }` parse as the transfer followed by a separate group on the same
line, so the group silently never runs (`q-statement-form-residuals` rt1/rt2).
`retire-command-groups` owns that refusal, and the statement-boundary rule
~~belongs to `q-statement-form-residuals`~~ is implemented by
`q-statement-form-residuals` (journal 754).
