# sash-trace-augment

An independent tool that reads the compiler's checked
[JSON IR16](../docs/IR.md) and prints equivalent sash source. By default it
also inserts `NB` trace notes
([DD#138](../notes/decisions/DD138-trace-runtime-and-nb.md)). Compile the
result with `sash --trace`: the debug runtime writes the notes, together with
its own fork/exec/reap/cd/exit records, to fd 99 or a private `/tmp` file.
The tool and native trace runtime are adopted on main. The
[augmentor task](../notes/tasks/ir-trace-augmentor.md) retains their
experiment history, now consolidated into `notes/` with trace journals
`724.102`–`724.107`. [Journal 724](../notes/journal/724-cpp-main-adoption.md)
tracks the separate C++ adoption and its pending acceptance.

```sh
sash --emit-ir prog.sb > prog.json
sash-trace-augment prog.json > prog.traced.sb       # with NB notes
sash-trace-augment --print prog.json > prog.norm.sb # equivalent source, no added notes
sash --trace prog.traced.sb -o prog.traced && ./prog.traced 99> trace.log
```

`FILE` may be `-` for stdin, and need not be UTF-8; `--` ends the options.
The command line follows `sash`'s rules: `-h`/`--help` prints the usage on
stdout and wins over any error, each option may be given once, and a
malformed command line is reported with the usage and status 1. Errors are
reported as `invalid IR: …` or `unsupported: …` with status 1, and nothing
is written to stdout. Stdout follows the compiler tools'
[DD#133](../notes/decisions/DD133-cli-stdout-failures.md) contract: a closed
pipe exits 1 quietly, another write failure is reported with status 1, and a
stdout closed at startup discards the output. A stdin closed at startup
reads as `/dev/null` would, so `-` reports an empty document.

## Boundary

The tool is a separate Cargo workspace. It reads only the serialized
document and imports no compiler code. It requires every validation field
to be `enforced`, and refuses duplicate keys, non-integer numbers, unknown
versions, unknown node kinds and unknown or missing fields anywhere,
including in uncalled functions and handlers.

It is not a second checker. It does not repeat taint, type or flow
analysis; the recompiled source goes through the ordinary compiler.

## Printing

Every structural node is printed or refused. Output is equivalent, not
identical: comments, layout and escape spellings are not preserved, and
command heads use the resolved paths retained in the IR rather than
being resolved again. Strings are re-encoded with DD115 escapes. EXIT and
ERR are placed at their original positions.

The IR does not distinguish a braced `{ … }` group from the parser's split
of `(( a, b ))` (both are `group`). The printer writes the arithmetic form
when every statement in the group can be written in arithmetic, and the
braced form otherwise.

## Trace notes

Notes are `fn NAME`, `if LINE then|elif N|else`, `while LINE`, `until LINE`,
`for LINE`, `case LINE arm N|default`, `EXIT`, `ERR` and
`store LINE NAME=[VALUE]` (or `store LINE NAME` without a value). Lines are
the original source lines from the IR. The runtime prefixes each with the
time and pid; see DD#138 for the record format.

Placement rules:

- `NB` leaves status, the test result and the job/wait latches untouched,
  writes nothing to stdout or captures and uses no redirect, so notes go
  directly at function entry, branch arms, loop bodies, handler entry and
  after scalar stores (global or function-local), including at the end of
  a body.
- A note never precedes a statement containing an attest; it moves after
  it, so it cannot separate a capture from its adjacent attest (SB5088).
- A store note shows the value unless the store itself performs a tainting
  acquisition (a capture of kernel output, `getenv`, `arg`, a file read)
  and the next statement does not attest it. The augmentor assumes no
  adversarial input (DG, 2026-12-09): a value built from reads the compiler
  accepted is safe to record. The compiler still judges every read.
  A pending store note is dropped if it would cross a compound statement or
  a rewrite of its binding. Scratch bindings and `_` are skipped.
- Nothing is inserted inside `$( … )`: a capture holds exactly one producer
  (DD#139).

A program that uses fd 99 itself cannot be compiled with `--trace` (SB5112).

Notes written in the source are kept. `sash --emit-ir` exports a program
with notes as `--trace` admits it, carrying each as the builtin `nb`; the
tool prints them like any command, in both modes. `--print` omits only the
notes it would add, so the result of a program with notes still needs
`sash --trace`.

## Tests

`mk` targets, run from this directory after `mk build` at the root:

| Target | What it checks |
|---|---|
| `build`, `check` | Locked build; `cargo fmt` and clippy with warnings denied |
| `corpus` | Harvests every program the native spec suite compiles and the tour, plus generated C++ fixtures when `sash-cpp/` is present, and exports their IR. It first removes an earlier harvest's sources and IR. Runs spec files: serialize with other spec campaigns |
| `cli-test` | Malformed and unsupported documents are refused with no output; harvesting works without C++, missing required inputs still fail, and a re-harvest keeps nothing from the previous one; a character SB4081 refuses in source prints as its `$'…'` escape; `execute` keeps a program's `/tmp` writes private and refuses a work tree under `/tmp` |
| `roundtrip` | Printed source re-exports to the same program tree and checked facts (ignoring locations and authored command spellings), and printing again is stable; augmented source compiles with `--trace` |
| `execute` | Original, printed and augmented programs give identical stdout, stderr and status; the augmented one runs with fd 99 on a log. A program with notes of its own is compiled with `--trace` in every variant, and its note records must survive: the printed program writes exactly the original's, the augmented one writes them among its own. The campaign runs in unprivileged user and mount namespaces with an empty `noatime` tmpfs on `/tmp`, discarded with them, so nothing a program leaves there outlives it. Without user namespaces it exits 2 |
| `controls` | Disables each mechanism in a private copy and requires the matching harness to fail |
| `test` | `check cli-test roundtrip execute` |

`tests/known-exceptions.list` names the corpus programs with a documented
reason not to pass.
