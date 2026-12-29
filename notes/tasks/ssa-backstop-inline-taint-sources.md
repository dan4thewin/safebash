title: "SSA taint backstop: an inline taint source at a sink is never checked as a whole"
status: open
priority: P3
kind: compiler
component: [sash]
rc: post
depends: []
gates:
  - "under `--no-taint-cst` the SSA backstop rejects an inline slurp or value-builtin capture written directly at a sink: each shape in the table below that now compiles"
  - "0 spec regressions with the front-end pass on; a clean inline value must not draw a backstop rejection"
  - "taint_switch.sh gains bkstp.* specs for the newly caught shapes, each red on the pre-change binary"

# An inline taint source at a sink is never checked as a whole

Found 2026-12-20 (journal 726), while closing the slurp-path escape
(taint_switch.sh bkstp.29-33). Pre-existing. This is the residual that
[ssa-taint-full-backstop](ssa-taint-full-backstop.md) recorded on
2026-09-28 ("inline `$(getenv)` as an argument: COMPILES") and did not carry
forward when it closed, so no open task held it.

## The shape

`check_value_use` (ssa_taint.rs) reports the tainted *reads* it finds inside
a value. It never asks whether the value is a taint source as a whole. An
inline `$(<f.txt)` is `SsaValue::SlurpFile` over a literal, and an inline
`$(- getenv HOME)` is an `SsaValue::CmdSubst` whose argv holds only literals,
so the walk finds nothing to report, although `value_is_tainted` classifies
both Tainted.

The same source reaching a sink through a variable is caught: the
assignment's version is classified Tainted and the use reports it. An
external capture is spilled to a temporary and is caught the same way. Only
a slurp or a value-builtin capture written directly at the sink escapes.

Measured 2026-12-20 on the journal 726 tree, with `f.txt` holding `hello`:

| program | normal compile | `--no-taint-cst` |
|---|---|---|
| `echo "$(<f.txt)"` | SB5020 | compiles, prints `hello` |
| `/bin/echo "$(<f.txt)"` | SB5020 | compiles, prints `hello` |
| `echo "pre$(<f.txt)"` | SB5020 | compiles, prints `prehello` |
| `echo "$(- getenv HOME)"` | SB5020 | compiles, prints `$HOME` |
| `[[ -n "$(<f.txt)" ]] && echo y` | SB5020 | compiles, prints `y` |
| `/bin/printf '%s\n' "$(<f.txt)" > out.txt` | SB5020 | compiles, writes `hello` |
| `y=$(<f.txt); echo "$y"` | SB5020 | backstop rejects `y_1` |
| `echo "$(/bin/cat f.txt)"` | SB5020 | backstop rejects `__extcap_1_1` |

## Why it waits

DG's ruling of 2026-09-12, recorded in ssa-taint-full-backstop: "So long as
all scenarios are caught by the earlier taint pass, all defense-in-depth
should be deferred." Every row above is SB5020 in a normal compile. The SSA
gate does run in ordinary compilation (`run_ssa_taint_gate` skips only under
`--no-taint`), so this is a hole in a live second gate, not only in a
debugging switch.

FLAG for DG: the condition did not hold until journal 726. A tainted slurp
path in an assignment (`y=$(<$t)`) escaped the front end and the backstop
alike, so it compiled clean in a normal build and opened the file the
environment named. Both gates now refuse it. The recorded reopening
condition (written by the AI under the ruling, not DG's words) says such a
front-end hole makes this work urgent again. As I read the ruling, the
deferral stands again now that the hole is closed, but whether one escape
changes that is DG's call.

## Approach, untried

ssa-taint-full-backstop proposed testing `value_is_tainted(value, …) ==
Tainted` at the top of `check_value_use`, which needs `user_functions`
threaded down from `verify_ssa_taint`. Two things to read with care:

- The check recurses into `CmdSubst` argv, so a whole-value test would also
  reject `echo "$(strlen "$(<f.txt)")"`, which compiles under
  `--no-taint-cst` today. The front end already rejects it (SB5020), so this
  would bring the gates into agreement, not widen the language.
- A `${x:!}` forced read is `SsaValue::Trusted` and must stay exempt; so must
  every value `value_is_tainted` treats as a measurement (DD#60,
  `is_measurement_op`).
