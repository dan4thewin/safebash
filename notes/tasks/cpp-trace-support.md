title: "C++ trace support for NB notes"
status: open
priority: P3
kind: component
component: [sash-cpp]
rc: post
depends: []
gates:
  - "DG decides the scope before any implementation"
  - "the C++ consumer handles JSON13 `nb` notes as decided, pinned by specs"

# C++ trace support

DG put this on the backlog on 2026-12-25, scope to be decided
([journal 736](../journal/736-one-of-each.md)). It is not awaiting a ruling
now; the scope question goes to DG when the work is taken up.

Since journal 734, IR version 13 carries a hand-written
[DD138](../decisions/DD138-trace-runtime-and-nb.md) `NB` note as an ordinary
command whose operation target is the builtin classification `nb`
(`docs/IR.md`). The C++ consumer refuses it before fact
validation (`unsupported: NB trace notes`) rather than dropping it, and
[cpp-language-completion](cpp-language-completion.md) owns that refusal
until this task replaces it.

## Options recorded so far

1. **Keep refusing.** This is the current behaviour. A program with notes
   compiles natively with `--trace` and not through the transpiler.
2. **A note-only sink.** Generated C++ evaluates a note's words and writes
   the note to a trace sink, without the native debug runtime's process
   records.
3. **Parity with native `--trace`.** Notes plus every record DD138 rule 2
   lists: directory changes, forks, execs with argv, exec failures with
   errno, child reaping and the process's exit status.

The AI's earlier recommendation, recorded in `cpp-language-completion`
before this task existed, was to refuse now and add a note-only sink later.
DG has not ruled on it.
