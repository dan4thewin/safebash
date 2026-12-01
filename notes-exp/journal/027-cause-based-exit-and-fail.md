# Cause-based exit and fail in the C++ runtime

**2026-12-01.** Continuing DG's accepted current-main roadmap, the AI
implemented the terminal component of the bounded runtime alignment on
`cpp-current-main-integration`, after the checked inventory at `fe6facb0`.
DD15/DD16 already settle the behavior; no new language choice was made.
Native main and the original experiment checkout remain unchanged.

## What changed

`exit_program` now selects EXIT at every full-i64 status, default zero.
The new silent `fail_program` selects ERR at every status, default one,
including zero. Only final process return truncates to a byte.

Exit inside either handler terminates directly. Fail in EXIT replaces its
incoming status and enters ERR once; fail in ERR terminates directly.
Absence never substitutes the other handler, while an explicitly present
empty callback preserves its incoming status. Pending cooperative EXIT
signals cannot replace an explicit cause.

The implementation adds a private fail-request type and uses the existing
unwind/driver machinery. This reversible representation keeps explicit fail
distinct from diagnosed operational exceptions, without adding a public
exception API or broadening host ERR recovery. Both terminal helpers use
the existing child `_exit` boundary, not parent handler dispatch or inherited
C++ unwinding.

Existing fixtures now enter ERR with fail when that is their actual intent.
The nested capture/reader explicit-exit fixture instead verifies EXIT.
Global writes, interrupted publication, close-before-wait, private-fd
release, invoker restoration, signal restoration and fatal entry retain
their existing assertions. A child destructor beacon additionally detects
unwinding inherited ownership before the later PID guard could hide it.

## The terminal pair is deliberately different

Neither `terminal_report.cpp` nor `terminal_report.sash` was rewritten.
Both still exit with 256 inside an EXIT capture. Their current result is:

```text
main: saved 17
EXIT: incoming 0
```

The process byte is zero and stderr is empty. The old two ERR lines must
not run. Actual current native execution established this expected result
before the C++ migration; the old C++ archive produced the obsolete four
lines. Changing the source exit to fail merely to preserve that old golden
would have concealed the contract change.

The runtime's separate capture/publication fixtures still test completed
global state and unpublished partial output through a genuine EXIT-to-ERR
transfer, now requested with fail.

## Evidence

All changes are covered in the existing 73 runtime groups, not a second
test harness. The routing matrix includes zero, one, minus one, positive
and negative 256, 2^32, and both signed-i64 bounds. Handler transitions and
pending signals independently exercise 0, 7 and 256.

The frozen pre-change archive fails the migrated routing assertion. That
runner stops at the first failing group and reports on stderr; no later
assertion from that invocation is claimed. The independent terminal-pair
run supplies the handler-exit before control.

Four compiled reversions replace only `lifecycle.o` in private copies of
the validated archive:

| Reversion | Observed distinguishing failure |
|---|---|
| Restore status-dependent ERR routing | Explicit exit 7 no longer preserves status through EXIT |
| Classify fail as orderly exit | ERR's explicit status override is not reached |
| Drop fail's requested status inside ERR | Direct fail in ERR returns the wrong process status |
| Remove fail's child `_exit` guard | The child unwinds the inherited destructor beacon |

Every control failed its predicted logical assertion, not compilation,
timeout or an uncontrolled abort. Other archive members stayed identical;
the live positive runtime and source never carried these mutations.

| Gate | Result |
|---|---|
| GCC 9.4 and Clang 20.1.2 ordinary tests | 73 groups and fifteen C++ goldens each |
| GCC Linux fault target | Ordinary, capture and redirect controls pass |
| Supported GNU ASan | 73 groups and fifteen C++ goldens |
| All-category GNU UBSan | Lifecycle selector and both lifecycle goldens |
| Existing C++ formatter | Pass |
| Actual native terminal source | Exact new two-line golden, status zero, empty stderr |

GNU sanitizer builds retain the documented `g++ -B/usr/bin` toolchain
qualification. No categories or real resource failures were disabled.
Full/combined UBSan remains with its existing tooling owner. The earlier
actual Apple evidence is historical; this component does not claim a new
Apple run, and the generated corpus still owes real Apple acceptance.

Native source/spec/compiler/runtime/lock identities still match the accepted
13642-check gate, whose history ends at row 7841683. No new native source,
spec, sweep or coverage run was needed for this C++-only change.
Session evidence is under `files/cpp-baseline-20261201/terminal-*`, including
frozen before/positive identities, raw outputs and per-reversion results.

The bounded runtime owner remains open for failure classification,
collection snapshots/slots/publication, values and capture alignment.
Shared checked source facts are the other ready root. No JSON producer,
Rust consumer or generated-code acceptance is delivered by this component.
