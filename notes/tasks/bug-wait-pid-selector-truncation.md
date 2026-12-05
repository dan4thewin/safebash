title: "Bug: a positive wait selector can truncate to a different child PID"
status: open
priority: P2
kind: bug
depends: []
gates:
  - "an integer outside the platform PID domain cannot select another child by truncation"
  - "an unsuccessful wait returns -1, sets waitstatus to -1, and leaves status unchanged"
  - "the real child remains available for a subsequent correctly selected wait"
  - "native and C source regressions fail before the repair or under its reversion; the predicted ordinary gate passes"

## Reproducer

Measured on integration commit `c0fa83d9`, using its frozen compiler and
matching runtime:

```sh
/usr/bin/true &
int child=$!
int impossible=$((child + 4294967296))
int got=$(wait $impossible)
int outcome=$(waitstatus)
echo "$((got == child)):$outcome"
- wait $child
int later=$(waitstatus)
echo "$later"
```

Native prints `1:0`, then `-1`: the oversized selector reaped the actual
child, leaving nothing for the correctly selected wait. Expected: `0:-1`,
then `0`. The probe creates and waits only for its own finite child.

`sash-rt/src/lib.rs::sash_wait_any` casts a positive `i64` to `i32` before
constructing the PID. The shared runtime also supplies the C backend;
the measurement above is native execution, not a C execution claim.
This is distinct from the pending implementation of DD126's explicit
nonpositive selector semantics.

The C++ runtime's existing `wait_child` checks the platform `pid_t` range
and returns an error instead. Generated source must not copy the native
truncation to manufacture agreement. Native repair remains independently
owned; the transpiler work does not change native source behavior.

Evidence: session `50f05e21-e838-4197-bd58-4b355f8ff3c5`,
`files/cpp-generated-jobs-after-c0fa83d9/native-wait-range.sb`,
`native-probes.json`, and `native-probes/native-wait-range/`.
