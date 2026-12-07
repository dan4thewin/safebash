# sash-trace-augment

An experimental, independent tool that reads the compiler's checked
[JSON IR](../docs/IR.md) and prints equivalent sash source. By default it
also inserts trace records on stderr. Recompile the printed source with the
ordinary compiler to obtain a traced program. This is the first draft owned
by [the augmentor task](../notes-exp/tasks/ir-trace-augmentor.md). It does
not replace `--trace` (DD32).

```sh
sash --emit-ir prog.sb > prog.json
sash-trace-augment prog.json > prog.traced.sb       # with trace records
sash-trace-augment --print prog.json > prog.norm.sb # equivalent source only
sash prog.traced.sb -o prog.traced && ./prog.traced
```

`FILE` may be `-` for stdin. Errors are reported as `invalid IR: …` or
`unsupported: …` with status 1, and nothing is written to stdout.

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

## Trace records

Records are `+ fn NAME`, `+ if LINE then|elif N|else`, `+ while LINE`,
`+ until LINE`, `+ for LINE`, `+ case LINE arm N|default`, `+ EXIT`, `+ ERR`
and `+ store LINE NAME=[VALUE]` (or `+ store LINE NAME` without a value).
Lines are the original source lines from the IR.

A record is written with `write "…$\n" >&2`. For a fixed record that is a
single write call, so concurrent processes cannot interleave it. A store
record with a value is written in several calls.

Placement rules:

- **Status.** A record is written only immediately before a statement that
  sets status itself (a command, pipeline, `(( ))`, list, a conditional
  whose condition does, or an assignment with a capture). The status the
  record leaves is therefore never observed. A record with no such place in
  its body is dropped.
- **Restricted reads.** A record never precedes a statement that reads
  `$?`, `$!` or `$(waitstatus)`, uses a bare `return`, or contains an
  attest. It moves after that statement.
- **Values.** A scalar global store's value is read only when the value is
  a constant or the next statement attests it. Otherwise only the name is
  recorded. A store record is dropped if it would cross a compound statement
  or a rewrite of the same binding. Scratch bindings and `_` are skipped.
- **Captures.** Any redirected statement makes a capture body kernel-backed
  and its output tainted. So functions reachable from a buffer-eligible
  capture get no records, and nothing inside `$( … )` does either.
- **Stderr.** Functions reachable from a statement that redirects fd 2 get
  no records. A program that persistently redirects fd 2 with `exec` is
  printed without any records.

These rules exist because the draft uses an ordinary `echo`-like
builtin. DG expects runtime support for a dedicated observation builtin
(perhaps `NB`) to remove them.

## Tests

`mk` targets, run from this directory after `mk build` at the root:

| Target | What it checks |
|---|---|
| `build`, `check` | Locked build; `cargo fmt` and clippy with warnings denied |
| `corpus` | Harvests every program the native spec suite compiles, plus the C++ corpus and tour, and exports their IR. Runs spec files: serialize with other spec campaigns |
| `cli-test` | Malformed and unsupported documents are refused with no output |
| `roundtrip` | Printed source re-exports to the same program tree and checked facts (ignoring locations and authored command spellings), and printing again is stable; augmented source compiles |
| `execute` | Original, printed and augmented programs give the same stdout and status, and the same stderr once trace records are removed |
| `controls` | Disables each mechanism in a private copy and requires the matching harness to fail |
| `test` | `check cli-test roundtrip execute` |

`tests/known-exceptions.list` names the corpus programs with a documented
reason not to pass.
