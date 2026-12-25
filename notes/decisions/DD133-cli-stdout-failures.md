title: DD#133 - Compiler-tool stdout failures
status: implemented

1. Apply this stdout contract to `sash`, `sash-expand` and `sash-convert`,
   including buffered flushes and completion messages.
2. EPIPE stops output and exits 1 quietly. Other write errors report to
   stderr and exit 1; failed reporting must not panic.
3. Deliberately inherited closed stdout is explicit discard, not failure.
   Preserve independent errors and ordinary successful results.
4. Do not claim delivery from buffering, invent successful partial output,
   roll back emitted bytes or remove completed artifacts.
5. A standard input already closed when a tool starts reads as `/dev/null`
   would: as empty input. This holds in every tool that reads standard
   input, `sash-trace-augment` included. A tool that cannot accept empty
   input reports the empty input, not a closed descriptor.

---

DG selected this policy on 2026-11-10 (journal 611):

> Quiet EPIPE with exit 1; report other write errors with exit 1;
> allow deliberately closed stdout as discard.

The 2026-12-11 `sash-expand` loader delivery implements this contract for
the helper's output and help paths. The converter-branch delivery
([713.08](../journal/713.08-converter-stdout-delivery.md)) implements converted
stdout and fallible diagnostic reporting~~, preserving help on stderr~~.
[Journal 738](../journal/738-bytes-and-one-grammar.md) moves `sash-convert`'s
help to stdout, where every tool now prints it.
~~`sash` remains queued in the shared owner; these partial deliveries do not
mark the cross-tool decision implemented.~~
[Journal 737](../journal/737-least-surprise.md) delivers `sash`, which
completes the decision; [the shared owner](../tasks/bug-stdout-write-failure-panics.md)
records the evidence for all three tools.

## Scope

This is the stdout contract of **`sash`, `sash-expand` and `sash-convert`**.
It covers their actual CLI output, including usage, emitted C/IR, extracted
source, manifests, conversion/expansion output and the native compiler's
completion message. A completion message is not exempt merely because the
binary has already been built.

Rule 5 is the input dual of rule 3, and covers standard input in every
tool that reads it (see "Closed standard input" below).

This is not a change to compiled programs' `echo`/`write`, pipeline results,
SIGPIPE handling, DD55 suppression or DD130's runtime failure classes.
It does not cover the separate C++ experiment or change artifact-file
writing and linking rules.

## The rule

| stdout outcome | CLI behavior |
|---|---|
| Output delivered normally | Preserve the command's ordinary result |
| Broken pipe (`EPIPE`) | Stop output, exit **1**, no diagnostic for that failure |
| Other write failure | Report a concise stdout error to stderr and exit **1** |
| Deliberately inherited closed stdout | Accept it as explicit output discard; do not fail solely because stdout is closed |

Failed buffered flushes follow the same error rule. Accepting bytes into
a buffer is not proof of successful delivery. An ordinary output error
must not become a Rust panic, be ignored, or produce a success-shaped
partial result.

**Quiet is not successful.** If a downstream reader such as `head` stops
early and a write fails with EPIPE, the tool emits no diagnostic for that
failure but still exits 1. A host shell using `pipefail` can therefore
report the pipeline as failed. Default SIGPIPE termination, commonly
exposed by shells as 141, is not the selected result.

The quiet rule suppresses only the diagnostic for EPIPE itself, not
earlier independent diagnostics or a child's stderr. For other write
errors, preserve the actual cause rather than replacing it with a generic
successful default. If stderr cannot deliver the error report, the stdout
failure still exits 1; reporting it must not introduce another I/O panic.

**Closed stdout is an explicit discard**, like directing output to
`/dev/null`. The allowance does not suppress input, conversion or
compilation errors, nor does it mean every bad-descriptor error on an
arbitrary file may be ignored.

## Completed effects

Do not roll back bytes already emitted or remove an already-built binary
because its completion message could not be delivered. A failed completion
message follows the same exit/diagnostic rule as other stdout output; the
artifact remains. Ordinary success with deliberately closed stdout also
retains the artifact.

## Implementation boundary

The existing bug task owns the three tools' output paths, buffered failure
handling and before/reversion evidence. It must preserve successful output
bytes and normal input/compiler diagnostics while removing stdout-I/O
panics. This does not authorize swallowing unrelated compiler panics.

The policy deliberately changes `sash-convert`'s current converted-output
EPIPE diagnostic to quiet exit 1; the converter is not merely an unchanged
reference implementation. Its reported handling of other write errors
remains the precedent.

No common writer ABI, buffering strategy or signal implementation is
selected here. Record the chosen policy with the handling when implemented.

## Implementation

Recorded with the `sash` delivery (journal 737). Each Rust tool builds a
payload in memory and writes it whole, so no buffered flush is left to
fail later.

- **Closed pipe.** The Rust runtime ignores SIGPIPE, so a closed pipe
  arrives as a `BrokenPipe` write error, and the tool exits 1 without a
  diagnostic.
- **Closed stdout.** Before `main`, std reopens a closed descriptor 0, 1
  or 2 on `/dev/null`. An inherited closed stdout therefore writes to
  `/dev/null`: that is the discard this decision accepts, and it needs no
  code of its own. The `fcntl` checks `sash-convert` and `sash-expand`
  carried for it could never fire; journal 737 removes them.
- **Bypassing std's stdout.** `std::io::stdout()` reports EBADF as
  success, so output sent to a descriptor open only for reading
  (`1</dev/null`) was lost with status 0. `sash` and `sash-trace-augment`
  write through a `File` on a duplicate of descriptor 1; `sash-convert` and
  `sash-expand` write descriptor 1 directly with `rustix`. Either way the
  error is reported, as rule 2 requires. `std::io::stdin()` maps EBADF to
  end of input the same way, so every tool reads standard input through a
  duplicate.
- **Stderr.** A report that cannot be written is dropped rather than
  panicking. The exit status still says the command failed.
- **`sash`.** Usage, every text mode's output, extracted sections and both
  completion lines (the native binary's, and a text mode's `-o` file's)
  go through one writer, `write_stdout` in `lib.rs`. A failed completion
  line keeps the file it reports.

Two helpers outside this decision's scope were brought into line in the
same delivery, as consequences of DG's 2026-12-25 "no silent ignoring":
`sash-trace-augment` follows the same rule and handling, and `sash-getopt`,
which is C, restores util-linux's exit-time `close_stdout`. It keeps
getopt(1)'s statuses, where 1 already means a parse error, so a failed
write exits 3 as upstream's does. A stdout closed at startup is a discard,
detected with `fcntl` since C has no reopen; a closed pipe is not reported,
and ends the command with SIGPIPE unless that signal is ignored.

## Closed standard input

DG, 2026-12-25, on [the closed-stdin task](../tasks/bug-closed-stdin-reads-as-empty.md)'s
three options: "accept and document" ([journal 738](../journal/738-bytes-and-one-grammar.md)).

Before `main`, Rust's std polls descriptors 0-2 and opens `/dev/null` in
place of each one it finds closed, so by the time a tool reads `-`, a
closed standard input cannot be told from `</dev/null`. Rule 5 records that
as the behaviour rather than detecting the closed descriptor first: the
input dual of a closed stdout's discard. A tool that accepts empty input
succeeds with an empty result (`sash -` compiles an empty program;
`sash-convert` and `sash-expand` produce empty output). One that cannot
reports the empty input as it would from `/dev/null`: `sash --extract -`
finds no valid object file, and `sash-trace-augment -` finds no IR
document. A standard input open only for writing is still an error that
names it.

