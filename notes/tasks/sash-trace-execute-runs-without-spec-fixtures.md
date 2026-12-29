title: "sash-trace's execute runs harvested programs without their spec fixtures"
status: open
priority: P3
kind: tooling
component: [sash-trace, spec]
rc: post
depends: []
gates:
  - "a census of the harvested corpus counts the programs whose execute runs report a missing file in their run directory, and separates those whose spec wrote the file from those that test a missing one"
  - "DG has options with tradeoffs; his choice is implemented, or the README's execute row says that such programs compare their failure paths"
  - "if fixtures are supplied, the ten programs journal 723 lists reach their specs' outputs in execute, and a full sash-trace campaign passes with exactly the known-exceptions list's exceptions"

# sash-trace's execute runs harvested programs without their spec fixtures

[Journal 723](../journal/723-a-redirect-is-taken-as-meant.md) checked the
pipe-read specs with sash-trace. As I read the results, 10 of its 14 trace
programs compared their failure paths, not the paths their specs assert.

## Cause

`tests/execute.py`'s `run()` gives each run a fresh `mkdtemp` directory, as
its cwd and HOME, and removes it afterwards
(sash-trace/tests/execute.py:14-15). The harvest keeps each spec's `-c`
source and nothing else. A spec that writes a fixture before `run_sash`
therefore yields a program that finds no fixture in execute.

Since [journal 717](../journal/717-fixtures-stay-private.md), fixtures are
named relative to the private directory `setup()` enters. Every such program
now fails to open its fixture. Before 717, /tmp fixtures leaked between runs
instead
([bug-shared-tmp-fixtures-escape-isolation](bug-shared-tmp-fixtures-escape-isolation.md)).

The original, printed and augmented programs all take the same failure path,
so execute counts the program ok. That comparison is valid for the path
taken. The success path goes unchecked.

## Evidence

- Journal 717 predicted two such programs: 164941a3fa865194 (misc.sh's
  config) and 2d2ff3a5298b2786.
- Journal 723 found ten:
  - nine read `pread-in`, which spec/pipe_functions.sh:1389 writes: those of
    pread.58, .63, .65, .66, .68, .75, .77, .79 and .82;
  - outown.25's reads `input-own`, which spec/taint.sh:3624 writes.
- Without the fixture, each failed to open it ("No such file or directory"),
  with status 1, identically in all three variants.
  - Some printed part of their output first: pread.58's printed `hello` and
    `one`, and pread.77's, .79's and .82's printed `hello`.
  - Seven logged fewer NB lines than their success paths, and three as many.
    pread.77's, .79's and .82's logged 2 each, against 7; pread.63's logged
    1, against 4; outown.25's 2, against 4.
- A session script repeated execute.py's sequence with the fixture written
  into each run directory: the original twice, then printed, then augmented
  with fd 99 on a log. All ten agreed, exited 0 and printed their specs'
  outputs.

## Options

These are starting points, not designs.
- **Harvest fixtures with the source.** Snapshot the spec's private directory
  at each `run_sash`, and copy it into every run directory. This is exact for
  files, but a snapshot also carries whatever earlier specs left there.
- **Declare fixtures per spec.** A spec helper writes named fixtures, and the
  harvest records them. This is explicit, but every spec that writes a fixture
  must change.
- **Classify instead.** execute reports programs that fail on a missing file
  in their run directory separately from ok ones. This is cheap, but it still
  leaves the success path unchecked.
- **Accept and document.** The README says such programs compare their
  failure paths.

FLAG for DG: which of these, or another, should execute take? As I read
them, only the first two check the success path, and only the second
changes the specs.
