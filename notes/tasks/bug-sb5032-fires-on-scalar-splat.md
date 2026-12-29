title: "bug: SB5032 calls a scalar's `@x` an unsafe array splat"
status: open
priority: P4
kind: bug
component: [sash]
rc: known
depends: []
gates:
  - "dg3 reports SB5079 only, in both backends"
  - "a bare array splat into an external command keeps SB5032 (glob_splat.sh)"
  - "a spec asserts that SB5032 is absent for the scalar case, red under a reversion"

## What

Found during backlog grooming on 2026-12-12 (journal 709), at e2471a1c.

```sh
str x=hi
/bin/echo @x
```

(dg3) gives two diagnostics at 2:11, in both backends:

- SB5032 "a bare `@a` array splat into an external command is unsafe …"
- SB5079 "`x` is a scalar, so `@x` has nothing to splat"

SB5079 is right. SB5032 describes an array splat that does not exist.

## Cause

`check_external_splat` (validate.rs:6858-6870) and `external_splat_diag`
(6874-6892) test only `bare_arrvals_splat_name`, never the subject's kind.
SB5079 is pinned by types.sh 75.81 and 75.82.

q-diagnostic-placeholder-names (lines 39-41) quotes this message as evidence
and references this task; a naming ruling there would not fix it.
