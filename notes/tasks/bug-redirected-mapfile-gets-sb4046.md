title: "bug: a redirected `mapfile`/`readarray` gets SB4046 instead of SB5060's retirement message"
status: open
priority: P3
kind: bug
component: [sash]
rc: known
depends: []
gates:
  - "mf1, mf2 and mf2t report SB5060 in both backends"
  - "SB4046 still rejects a redirect on every other no-output builtin"
  - "specs pin the redirected forms by code, red under a reversion"

## What

Found during backlog grooming on 2026-12-12 (journal 709), at e2471a1c.

```sh
array a
mapfile a < /dev/null
```

(mf1) gives, at 2:1 in both backends, SB4046 "a redirect cannot attach to
`mapfile` — redirects attach to a command that produces output". mf2
(`readarray a < /dev/null`) and mf2t (`mapfile -t a < /dev/null`) do the same.

## Control

mf3, the unredirected `mapfile a`, gives SB5060 "`mapfile` is retired (DD#99).
To split a file into lines use …". That message is pinned by commands.sh
rt99.7-rt99.9 and errors.sh csc.21.

## Rule

DD99:378-381 has SB5060 name the replacement rather than let a retired builtin
fall through to a diagnostic that misdirects the author (SB5011 is the case it
names). DD99:534's migration row starts from `mapfile -t A < f`, so the
redirected spelling is the one a converted bash script is most likely to hold.

## Cause

SB4046 is a parse error: `reject_redirect_on_no_output_builtin`
(parse/parser.rs:3743-3757) asks `resolve::head_may_take_redirect`
(resolve.rs:430-436). That consults `BuiltinCmd::may_take_redirect`, which
lists Mapfile among the no-output builtins (ssa.rs:306). SB5060 comes later,
from `retired_bulk_read_diag` (validate.rs:14556-14570) via
`command_name_arity_diags` (14511), and the parse error pre-empts it.
`only_authorial_commands_may_take_redirects` (ssa.rs:3473-3475) is another
consumer of the same predicate.

collapse-validate-out-target-predicates references this task.
