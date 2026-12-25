title: "Handle CLI stdout failures consistently, without panics"
status: done
outcome: pushed
priority: P3
kind: bug
component: [sash, sash-convert]
depends: []
gates:
  - "DD133 holds across stdout paths in sash, sash-expand and sash-convert: EPIPE is quiet exit 1; other write/flush failures are reported exit 1, never a Rust panic"
  - "deliberately inherited closed stdout remains an explicit discard, without masking other command errors"
  - "successful output bytes and completed artifacts are preserved; a failed completion message does not delete the built binary"
  - "focused CLI specs and independent reversions distinguish failure handling from successful output, including --emit-c, the completion message and both helper tools"
  - "the predicted ordinary gate passes, and the implemented handling records DD133"

## Accepted policy, 2026-11-10

DG selected:

> Quiet EPIPE with exit 1; report other write errors with exit 1;
> allow deliberately closed stdout as discard.

DD133 is the canonical contract; journal 611 records the choice. This task
retains its P3/open bug status and owns implementation, not another policy
question or a duplicate implementation task.

Apply it consistently to `sash`, `sash-expand` and `sash-convert`. Quiet
EPIPE changes the converter's existing diagnostic too. Exit 1 is deliberate,
not default SIGPIPE termination/141 and not successful truncation.
Other stdout write and buffered-flush failures report the actual cause to
stderr and exit 1. An error-reporting failure must not turn this into
success or another I/O panic. Do not silence unrelated diagnostics.

Keep deliberately inherited closed stdout as a discard, like `/dev/null`;
that does not mask an input/compiler error or excuse bad descriptors on
arbitrary files. Preserve output bytes on successful paths, and retain an
already-built artifact when its completion message fails.

This is CLI output, not the compiled runtime's I/O or suppression model.
DD55/DD130 and the separate object-file/linking repair keep their scope.
No cross-tool writer ABI, buffering or signal strategy has been selected;
the helper-specific implementation below does not prescribe the other CLIs.

## Partial delivery: sash-expand, 2026-12-11

The [assignment loader](sash-expand-bash-assignment-loader.md) implements
DD133 for its final bindings and new help path. ~~It checks inherited stdout
before opening input~~ (journal 737: the check could never fire, because
Rust startup reopens a closed stdout on `/dev/null`; it was removed) and uses
unbuffered public-rustix writes: standard
Rust stdout otherwise treats even an open read-only descriptor's EBADF as
successful discard. Only an actually closed inherited descriptor is exempt.
Short writes and EINTR are handled; no buffered destructor can hide delivery
failure. Error reporting is fallible and never panics.

Real helper CLI controls cover deterministic EPIPE, `/dev/full`, failed
stderr delivery, normal `/dev/null`, closed stdout and an open read-only
stdout. Independent reversions pin EPIPE status, EPIPE silence and other
write-error status. DG placed helper coverage in `sash-expand/tests`, not
the language spec suite.
[Journal 706](../journal/706-sash-expand-assignment-loader.md) records evidence.

This task remains open: sash and sash-convert handling is not changed by
the helper delivery. The source observations below are historical for
sash-expand.

## Partial delivery: sash-convert, 2026-12-13

The converter branch implements DD133 using public-rustix unbuffered writes
and fallible stderr reporting. It preserves help on stderr, successful
conversion bytes and `-o` behavior. Three real-CLI tests cover deterministic
EPIPE, other delivery/reporting errors, explicit discard and independent
errors; four independent rebuilt mutations pin status, silence and reporting.
[Journal 713.08](../journal/713.08-converter-stdout-delivery.md) records the
controls, dependency-edge-only lock reconciliation and full acceptance.

This task remains open for `sash`. The converter observations below now
describe its pre-repair behavior; no native compiler/runtime source is changed
by the converter delivery.

## Delivery: sash, journal 737

[Journal 737](../journal/737-least-surprise.md) routes every `sash` stdout
write through one writer (DD133's Implementation section records the
handling) and closes this task. Specs, all dual-mode:

- `cli.104`: a failed write in each mode (help, `--emit-c`, `--emit-ir`,
  `--manifest`, `--extract`) is reported with status 1, not a panic;
- `cli.105`: a native build whose completion line alone fails exits 1 and
  keeps a working binary, reported for `/dev/full` and quiet for a closed
  pipe;
- `cli.106`: a closed pipe ends any other output quietly with status 1
  (`--extract` used to exit 0), and a text mode's `-o` file stays when only
  its completion line fails;
- `cli.107`: with stderr unwritable, a malformed command line, a compile
  error and a failed `--emit-ir` write each exit 1, not 101;
- `cli.108`: a read-only stdout or a write-only stdin is an error, not
  lost output or an empty program;
- `cli.109`: closed stdout stays a discard and a compile error still fails,
  a preservation pin that is green on the original binary.

On the pre-change binary, `cli.104`-`cli.108` are red and `cli.109` is green.
Five rebuilt reversions turn exactly the predicted specs red: a loud EPIPE
and a status-0 EPIPE each turn `cli.105` and `cli.106`; removing the binary
after a failed completion line turns `cli.105`; status 0 for other write
errors turns `cli.104`, `cli.105` and `cli.108`; a panicking report turns
`cli.107`.

The same delivery replaced the converter's and loader's dead closed-stdout
checks, and brought `sash-trace-augment` and `sash-getopt` into line
(DD133's Implementation section).

## Original evidence

Source inspection at `cfb230bc` still finds panicking stdout writes:

- `sash/src/lib.rs:556`: usage (`check_flags`);
- `:787`: `--emit-ir` (`maybe_emit_alt_output`);
- `:816`: `--emit-c` (`emit_c_to_stdout`);
- `:845`: `--extract` (`dump_sash_source`);
- `:1002`: `--manifest` (`emit_manifest`);
- `:1086`: the completion message (`compile_native`);
- ~~`sash-expand/src/main.rs:101`: `writeln!(out, ...).unwrap()`.~~
  Repaired by the helper delivery above.

The converter's converted-output path
(`sash-convert/src/main.rs:70-75`) checks `write_all`, reports
`sash-convert: stdout: <error>` and exits 1, including on EPIPE.
It supplies the non-panicking error-reporting precedent, but still needs
the selected quiet-EPIPE change.

Fresh `sash --help` controls at the same commit, with the normal release
compiler and a five-second timeout per invocation:

| destination | outcome |
|---|---|
| normal stdout | exit 0, usage text, no stderr |
| owned pipe whose read end was closed before invocation | Rust panic, exit 101, EPIPE |
| `/dev/full` | Rust panic, exit 101, ENOSPC |
| stdout closed in the child before exec | exit 0, no stderr |

The pipe case is deterministic and does not rely on `head` winning a race.
The closed-stdout case proves the outcome, not the precise Rust mechanism.
(Journal 737 names it: std reopens a closed descriptor 0, 1 or 2 on
`/dev/null` before `main`.)
JSON with results, argv, HEAD and the compiler hash is in the session's
`files/cli-stdout-policy-20261110.json`. No fresh emit-C, completion-message,
converter or expansion-tool execution accompanied these controls.

## Historical filing

Found while researching B55 (`bug-native-object-temp-file`); not on the
batch-531 branch. Measured 2026-10-26 on HEAD `b62c8a7`:

- `(sleep 0.5; exec sash --emit-c m.sh) | true`: the panic
  `failed printing to stdout: Broken pipe`, rc 101.
  - Rust ignores SIGPIPE, so a write after the reader has gone fails with
    EPIPE instead of killing sash.
  - Without the delay a small program's C fits in the pipe buffer and
    the write succeeds first, so `… | head -c1` usually exits 0.
- The same with `sash m.sh -o v`: `v` is built, then rc 101.
- `--emit-c`, and the success line, to `/dev/full`: the same panic (ENOSPC),
  rc 101.
- `--emit-c >&-`: rc 0, no output and no diagnostic.

## Implementation and proof

- Inventory actual stdout writes in all three CLIs, including non-payload
  paths such as help and the completion message. Do not confuse generated
  C/runtime output with the compiler's own writes.
- Handle write and applicable buffered-flush results. A successful buffered
  enqueue or ignored destructor-flush error must not conceal failed delivery.
  Remove the I/O panic at its source, not by swallowing compiler panics.
- Exercise the CLI process itself. A generated program's output error is
  not evidence for this repair. Use an owned pipe with no readers for
  deterministic EPIPE and `/dev/full` or an independently traced fault for
  other write errors; do not rely on sleeps or a short `head` read.
- Pin exit 1 and no stdout-failure diagnostic for EPIPE, and a concise,
  cause-specific stdout diagnostic with exit 1 for other failures. Neither
  path may print a Rust panic/backtrace. Include the reporting-failure path.
- Cover emit-C and the native completion message, plus conversion and
  expansion output. Verify the built binary still exists and works after a
  failed completion message. Preserve successful bytes, explicit discard
  through closed stdout or `/dev/null`, and independent input/compile errors.
- Keep original-binary controls and independent reversions for the changed
  failure paths, including converter EPIPE silence. A test seeing exit 1
  alone cannot prove silence or correct error classification. Existing
  passing discard controls are preservations, not new fixes.

Choose fresh spec ids from history and predict the full gate after the
fixture inventory is known. Policy recording supplied neither an
implementation nor a gate count.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c. DD133 is implemented only for sash-expand (journal
706). sash still panics with rc 101 when stdout is /dev/full (`--help`,
`--emit-c`, `--emit-ir`, the completion message), keeping the built binary,
and on `--emit-c` EPIPE; a closed stdout already exits 0. sash-convert reports
EPIPE loudly (rc 1, "stdout: Broken pipe").

Line drift in sash/src/lib.rs: usage :736 (check_flags); `--emit-ir` :1009 and
`--manifest` :1017 (maybe_emit_alt_output; emit_manifest no longer exists);
`--emit-c` :1055; `--extract` :1087; completion message :1329. The converter
path is sash-convert/src/main.rs:70-76.
