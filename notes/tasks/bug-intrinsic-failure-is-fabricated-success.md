title: "`$(getcwd)` and `$(random)` turn a runtime failure into a successful value"
status: done
outcome: pushed
priority: P2
kind: bug
component: [sash-rt, sash]
depends: []
gates:
  - "an unhandled `getcwd` failure in `$(getcwd)` reports its operation and cause and does not continue with empty text (DD73 rule 3, DD130 rule 5), in native and C"
  - "`$(random)` never yields a value its runtime did not draw: an interrupted getrandom is retried, and every other cause has an explicit DD130 disposition"
  - "any handling surface for a recoverable getcwd failure follows DG's ruling below, and the statusless-suppression classification of `$(- getcwd)` follows it"
  - "strace-injected getcwd and getrandom faults are pinned at fresh ids in both modes, red on the before binary"

# A failed value intrinsic is reported as a successful value

Found while classifying statusless intrinsics for
`reject-statusless-intrinsic-suppression` (journal 741).

## What

| Probe | Program | Now |
|---|---|---|
| unlinked cwd | `str d=$(mkdtemp); cd $d; /bin/rmdir $d; str w=$(getcwd); echo "[$w] rc-after"` | prints `[] rc-after`, exit 0 |
| injected `getcwd` `ERANGE` | the same program under `strace -e inject=getcwd:error=ERANGE` | prints `[] rc-after`, exit 0 |
| injected `getrandom` `ENOSYS` | `int r=$(random); echo "r=$r"` under `strace -e inject=getrandom:error=ENOSYS` | prints `r=0`, exit 0 |
| injected `getrandom` `EINTR` | the same, with `error=EINTR` | prints `r=0`, exit 0 |

For comparison, the glob path, which shares `sash_getcwd`, already handles
the same failure: `cd` into an unlinked directory and then `for f in *.x`
aborts with `glob: getcwd: .: No such file or directory`, exit 1.

## Why it is a bug

- DD73 rule 3: a failed `getcwd` is an operation failure. It follows the
  DD55/DD130 model, keeps the operation and cause, and an unchecked
  failure aborts.
- DD130 rule 5: no fabricated success.
- DD130 rule 3: causes other than the named ones are classified
  explicitly; neither case has been.
- `runtime-failure-classification` gate 4: an unknown or unhandled cause
  never becomes successful continuation.

`sash_getcwd` (sash-rt/src/lib.rs) returns null and records errno on
failure, but neither the native lowering (`codegen/value_handlers.rs`,
the `getcwd` arm of the nullary-intrinsic string rendering) nor the C
backend (`emit_c.rs`, the `getcwd` arm) checks it. The empty length is
read as the value. `sash_random` discards getrandom's result
(`let _ = …`), so a failed call returns the zeroed buffer. 0 is a legal
`random` value, so this failure cannot be detected afterwards.

An unlinked working directory is the ordinary `getcwd` failure; a path
longer than PATH_MAX fails with `ENAMETOOLONG` (the injected `ERANGE` above
stands in for any cause). `getrandom` returns `EINTR` only when a signal
arrives before the kernel pool is seeded, and `ENOSYS` only on kernels
before 3.17.

## The fork

As I read DD73 rule 3 and DD130 rule 5, the floor is settled: an
unhandled failure must not continue with fabricated text. What is not
settled is whether a program may *handle* a getcwd failure. That is a
language-surface choice, because it decides whether `getcwd` gains a
second result channel:

- **(a) Operational status, like DD135's `mkdtemp` (DD130 rule 7).** An
  unhandled failure aborts with `getcwd: <cause>`. A capture-condition
  `if w=$(getcwd) { … }` and a discard `$(- getcwd)` continue with empty
  text and a failure status. Path-specific causes (`ENOENT` for an
  unlinked cwd, `EACCES`, `ENAMETOOLONG`) are recoverable. Cost: a new
  capture-condition form and an `intrinsic_verdict` entry; the
  statusless-suppression rule then keeps `$(- getcwd)` legal.
- **(b) No handling surface.** Every getcwd failure aborts. `getcwd`
  stays a single-channel value, so the statusless-suppression rule
  refuses `$(- getcwd)` (SB4076). Cost: an unlinked cwd cannot be
  handled in-program. DD130 warns that lacking a handling form does not
  make an ordinary failure fatal. So (b) leaves a recoverable failure
  without a recovery form, rather than reclassifying it.

Recommendation: (a). It matches the glob path's treatment of the same
cause as an operation failure. It also matches DD130's rule that
path-specific failures are recoverable, and it reuses the delivered
`mkdtemp` shape instead of inventing a new one.

For `random` I see no handling fork: a random number has no neutral
failure value, so it stays single-channel. Retrying `EINTR` is ordinary
syscall handling, not a classification. Recommendation: retry `EINTR`,
and classify every other cause (`ENOSYS`) as a fatal fault, with a
`random: getrandom: <cause>` diagnostic that `-` cannot suppress.

**FLAG for DG:** choose (a) or (b) for `getcwd`, and confirm the `random`
disposition. Until then, `reject-statusless-intrinsic-suppression` (journal
741) leaves `$(- getcwd)` exactly as it was. Its classification marks
`getcwd` as pending this ruling, rather than calling it statusless.

## Related

- `runtime-failure-classification` owns the shared inventory. These two
  causes belong in it whichever option lands.
- `mkdtemp-value-intrinsic` is the delivered model for option (a).

## Resolution, journal 744

DG chose (a) for `getcwd` on 2026-12-26: it has an operational status, like
`mkdtemp` (DD130 rule 7). He did not rule on `random`, so its disposition
below is the recommendation above, implemented as the bug's floor; the FLAG
for his confirmation moves to `runtime-failure-classification`.

- **Gate 1.** An unhandled `$(getcwd)` failure prints `getcwd: <cause>` and
  exits 1 before assignment, in an assignment or an argument (`gcwd.2`,
  `gcwd.3`), and abandons a DD136 attempt (`errtry.48`). The report names
  the actual cause (`gcwd.5`, injected `ENAMETOOLONG`).
- **Gate 2.** `sash_random` retries `EINTR` (`rand.2`); any other failure
  prints `random: getrandom: <cause>` and exits 1, which `-` cannot
  suppress, in a capture or an arithmetic call (`rand.1`).
- **Gate 3.** A capture-condition handles a failure and empties its target
  (`gcwd.4`); `$(- getcwd)` discards the status and stays legal.
- **Gate 4.** Those ids, with `gcwd.6` and `globsel.46` below, are new in
  both modes and fail on the before binary.

Two more bugs surfaced. `sash_getcwd` returned one static buffer, so a
second read overwrote the first value's text (`gcwd.1`); each read is now a
fresh copy. And Linux answers `(unreachable)/…` for a cwd outside the
process's root. The runtime now treats any answer that does not start with
`/` as `ENOENT`, for `$(getcwd)` (`gcwd.6`) and for the glob selectors, which
share the lookup and had panicked on it (`globsel.46`, DD73).
