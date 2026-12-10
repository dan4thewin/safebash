title: "A counted jump inside a capture can escape into its caller's loop"
status: done
priority: P1
kind: bug
depends: []
gates:
  - "The reproducer prints clean hi in native and C modes, including with --no-taint"
  - "Break and continue counts clamp within the current body, never into its caller"
  - "Nested captures, named calls and self-tail calls retain their own loop and return targets"
  - "Leaving a capture always reaches its proper cleanup; an enclosing loop resumes normally"

## Delivered on the C++ integration branch, 2026-12-02

The common `transform/functions.rs::lower_body` now saves and clears the
caller's loop stack before lowering a named or anonymous body, then restores
it on return. The body's own loops and shared count decoder retain their
normal clamping behavior. Return targets, self-tail targets and block-keyed
jump-state deposits are not cleared.

`bodyjump.1-.7` in `spec/control_flow.sh` pin named break/overflowing continue,
nested captures, named stdout capture, integer calls with restoration of a
two-loop caller, self-tail calls, and capture cleanup with an adjacent global
attest. The last is the current legal counterpart of the historical program
below: it keeps DD128's adjacent attest from `adjpolicy.8` and changes its
inner break to `break 2`. The old source without that attest is not claimed
as currently legal.

All seven fail against the frozen compiler and an independently rebuilt
repair-only reversion, native and C, both normally and with `--no-taint`.
The six isolated body cases execute cleanly but print the wrong output
before the repair. The adjacent-attest case instead reaches a false SSA
taint refusal normally and wrong output under `--no-taint`; neither is
misreported as an invalid source fixture. The restored implementation passes
all seven in every configuration. The ordinary gate has 13736 checks,
exactly fourteen new passing mode IDs and no changed retained statuses.

[Experiment journal 050](../../notes-exp/journal/050-loop-destinations-and-body-boundaries.md)
records the full evidence and associated source-destination retention.
This closes the bug in `cpp-current-main-integration`; main adoption remains
separate.

## Historical discovery, 2026-11-02

Found while writing W3's body-boundary control (journal 562). This program
compiles with no diagnostics, exits zero and prints **nothing**, in both
backends on e5f4bcdb and on the initial W3 implementation, before its
zero-count guard:

```
str x=clean
for k in a b { : "$k"
    y=$(
        for j in c d {
            if [[ $j == c ]] { x=$(/bin/echo dirty); break 2 }
        }
        echo hi
    )
    x=clean
}
echo "$x $y"
```

DD86 makes the capture a fresh function body. Its one enclosing loop is
the `j` loop, so the count must clamp there and the result must be
`clean hi`. With a plain `break`, the same program does print `clean hi`;
`adjpolicy.8` preserves that ordinary nested-loop case. It replaces
`loopflow.15` with a legal adjacent attest before the later clean overwrite
(DD128, journal 568); it does not claim to repair counted jumps.

`transform/stmt_handlers.rs::capture_body_into` saves the return target,
reader, self-tail and condition contexts, but not `state.loop_stack`.
`loop_target` therefore sees both loops and selects the caller's exit,
bypassing the capture return/cleanup. Its count decoder is correct for
the stack it receives.

The discovery also identified `functions.rs::lower_inlined_body`, which
likewise did not save/clear that stack. A named-function runtime reproducer
had not been established then. Preserve self-tail lowering while establishing
the body boundary; do not simply reject a count greater than the local depth.

This is a pre-existing lowering defect, not the validator's loop-state
transfer. The affected body-entry functions are untouched by W3, so it is
filed separately under DG's bounded-port rule.

Evidence: `capture-counted-jump.sash`, the original failed draft control's
xtrace and `backlog-*.tsv` in session `files/port-w3-probes.tar.gz`.
