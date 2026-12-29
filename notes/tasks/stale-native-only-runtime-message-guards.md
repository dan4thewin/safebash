title: "Ten specs assert a runtime abort message only in native mode, though the C backend prints the same message"
status: open
priority: P4
kind: cleanup
component: [spec]
rc: post
depends: []
gates:
  - "each of the ten checks listed below asserts its `$rerr` message in both modes, without the `! in_modes native ||` guard"
  - "the comments justifying the guard (pex.7's \"the c harness does not expose $rerr here\", dsp.4's \"message native-only\", pf.12's c-dd55-abort-channel note) are removed or corrected"

# Ten specs assert a runtime abort message only in native mode

Found 2026-12-20 (journal 726) while surveying spec guards. Pre-existing.
These checks were not touched by the strict-`$N` work.

Each of these checks wraps its runtime-message assertion as
`{ ! in_modes native || [[ $rerr == … ]]; }`, so in c mode it asserts only
the exit status and the empty stdout:

| check | file:line at journal 726 | message |
|---|---|---|
| pex.7 | arithmetic.sh:1261 | `: not a number` |
| dsp.4 | arithmetic.sh:1284 | `: not a number` |
| gs.58 | glob_splat.sh:359 | `: costs $5` |
| pf.12 | pipe_functions.sh:92 | `command failed (exit 3)` |
| dd78.11 | taint.sh:685 | `: $h` |
| dd78.12 | taint.sh:691 | `: plain` |
| vm.req2 | var_modifiers.sh:256 | `: must be set` |
| vm.req3 | var_modifiers.sh:260 | `: empty` |
| vm.req8 | var_modifiers.sh:306 | `: plain text` |
| vm.req9 | var_modifiers.sh:313 | `: costs $5` |

The guard is stale. `_run_sash_c` in `spec/common.sh` captures the compiled
binary's stderr into `$rerr`, just as the native path does. pf.12 cites
`c-dd55-abort-channel` as the reason; that task and
`dd55-abort-channel-remaining` are both `done`.

## Evidence

Each program was compiled and run directly in both backends, mirroring
`_run_sash_c`: `sash --emit-c`, then `gcc -nostartfiles -static
-fno-stack-protector … libsash_rt.a -lpthread`. In all ten, the exit
status, stdout and stderr were identical, apart from the program-name prefix
(`./nat:` against `./cbin:`). Every guard's pattern starts with `*`, so the
prefix does not matter. Example (dsp.4):

```
native rc=1 out=[] rerr=[./nat: not a number]
c      rc=1 out=[] rerr=[./cbin: not a number]
```

## Fix

Delete the guard in each check, so that the `$rerr` assertion runs in both
modes, and correct the comments. No id or plan count changes. Expect zero
flips: a red in c mode after the change is a real C-backend divergence and
a bug, not a reason to restore the guard.

`misc.sh`'s `in_modes native || continue` is a different construct and is
not part of this task: `--emit-ir` is native-only by design.
