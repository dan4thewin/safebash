title: "A standard input closed at startup reads as empty input"
status: done
outcome: decided
priority: P3
kind: bug
component: [sash, sash-convert, sash-expand, sash-trace]
depends: []
gates:
  - "DG chooses the approach below"
  - "each Rust tool that reads standard input refuses a closed one with a diagnostic naming it, or DG records a closed stdin as the input dual of DD133's discard"
  - "a deliberate `</dev/null` still reads as empty input"
  - "specs or the helpers' CLI tests pin the closed and `/dev/null` cases per tool, and a reversion turns the closed case red"

# A closed standard input reads as empty input

## Decision, 2026-12-25 (journal 738): option 3

DG chose option 3: "accept and document". A standard input already closed
when a tool starts reads as `/dev/null` would. DD133 rule 5 and its
"Closed standard input" section record it as the input dual of rule 3's
discard. `sash.1`, `sash-convert.1`, `sash-expand.1` and sash-trace's
README state it where they describe the input, in place of the BUGS
paragraphs.

Each pin compares a closed stdin with `</dev/null`:
- `sash-convert`: `closed_stdin_reads_as_dev_null`, with no operand and
  with `-`;
- `sash-expand`: the test of the same name, with no operand, `-` and `-0`;
- `sash-trace-augment -`: `stream_controls` in `sash-trace/tests/cli.py`;
- `sash -` and `sash --extract -`: spec `cli.118`, in both modes.

The decided behaviour is the existing one, so there is no code to revert.
The reversion control was a refusing stand-in instead: a wrapper that exits
1 with "standard input is closed" when descriptor 0 is missing, and
otherwise runs the real tool. Every pin went red against it, and `cli.118`
was the only red check in `cli.sh`. All are green against the real tools.

## Finding (journal 737)

Found while implementing journal 737. Measured 2026-12-25 with the release
tools:

| command | result |
|---|---|
| `sash - -o out 0<&-` | status 0; a binary built from an empty program |
| `sash --extract - 0<&-` | status 1, `sash: standard input: not a valid object file: Could not read file magic` |
| `sash-convert 0<&-` and `sash-convert - 0<&-` | status 0, empty output |
| `sash-expand 0<&-` | status 0, no assignments |
| `sash-trace-augment - 0<&-` | status 1, `invalid IR: EOF while parsing a value at line 1 column 0` |

The mechanism: before `main`, Rust's std polls descriptors 0-2 and opens
`/dev/null` read-write in place of each one reported closed. Journal 713.08
traced it on descriptor 1. An strace of `sash-expand 0<&-` shows it on
descriptor 0: the poll returns `POLLNVAL` for fd 0, then
`openat("/dev/null", O_RDWR) = 0`. By the time a tool reads `-`, a closed
stdin is indistinguishable from `</dev/null`. Tools that accept empty input
succeed with an empty result; the others misreport it as malformed input.
For `sash` the path is new in journal 737, where `-` came to mean standard
input (it named a file `-` before). For the helpers it predates 737.

DD133 rule 3 makes a deliberately closed **stdout** an explicit discard;
its body likens that to "directing output to `/dev/null`". No decision
covers the stdin dual. ~~The man pages' BUGS sections (`sash.1`,
`sash-convert.1`, `sash-expand.1`) record the current behaviour.~~
Journal 738 moves that text into each page's description of its input.

FLAG for DG: the approach is a consequential fork, since each option
touches process startup or a decision:

1. **Look before std does (recommended).** An `.init_array` entry in each
   Rust tool records whether descriptor 0 was open before std's startup
   code runs, as std's own glibc argument capture does; reading `-` from a
   closed stdin then fails with "standard input is closed". The other std
   initialization stays. It is a small `unsafe` static per tool: the tools
   are separate crates, and `sash-trace` imports no compiler code.
2. **`#![no_main]`.** Our own C-ABI `main` skips std's descriptor
   sanitization, but also its SIGPIPE disposition, which DD133's quiet
   EPIPE relies on; that would have to be restored by hand.
3. **Accept it.** Record a closed stdin as reading `/dev/null`, the input
   dual of DD133's discard. Only the decision text changes; the two tools
   that refuse an empty input keep messages that describe one.
