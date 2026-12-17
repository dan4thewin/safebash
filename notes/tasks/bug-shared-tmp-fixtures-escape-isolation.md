title: "Spec fixtures at fixed /tmp paths escape sash-trace's per-run isolation"
status: done
outcome: pushed
priority: P3
kind: bug
component: [spec, sash-trace]
depends: []
gates:
  - "argv.sh, capture_cond.sh, commands.sh, errors.sh, functions.sh and misc.sh name their fixtures relative to the private directory `setup()` enters; no spec names a fixed /tmp fixture outside the exemptions below"
  - "the full gate passes with no new ids, retirements or flips, and an unchanged total"
  - "a freshly harvested sash-trace corpus names no /tmp fixture, and repeated `execute` runs on it agree, apart from 87cf882d282b4a91's SIGPIPE race"
  - "neither a sweep nor a campaign leaves a spec fixture in /tmp"

# Spec fixtures at fixed /tmp paths escape sash-trace's per-run isolation

[Journal 716](../journal/716-one-producer-enforced.md)'s second sash-trace
campaign found that `execute`'s figures change between runs on the same
build and corpus. `tests/execute.py` runs every program in a fresh
directory, as its cwd and HOME, and removes it afterwards. Programs
harvested from specs that name absolute /tmp fixtures escape that. They
share files with each other, with earlier runs, and with the spec sweeps
that left those files behind.

## Evidence

- 2d2ff3a5298b2786 (`f < /tmp/sash_spec_fr_in_<pid>.txt`) reads a file that
  36f25e9fda47a34f writes. In the first execute run after the harvest, the
  file did not exist yet, so the reader stopped before its trace line.
  Later runs found the copy the first run left. The count of programs with
  trace lines moved from 2,488 to 2,489.
- 0e87755f08048a19 and 1812e94a263863e5 append to /tmp/sash_rdr_pl and
  /tmp/sash_rdr_ap, then print the file. Their output grows with every run,
  so every run classifies them as nondeterministic, and their comparison is
  lost.
- 164941a3fa865194 runs sash-expand on /tmp/sash_test_config.conf, which
  misc.sh leaves behind. It reaches its trace line only because the file is
  there. Without it, the program takes its failure path and reaches none,
  as a probe with the file set aside confirmed.
- functions.sh embeds `$$` in its two names, so those programs' hashes
  change with every harvest, and a program cannot be followed across
  campaigns.
- Nothing removes sash_rdr_*, sash_cc_st, sash_cc_sw, sash_spec_55_65.txt,
  sash_spec_55_66.txt or sash_test_config.conf after a sweep, or the
  sash_spec_fr pair each campaign's execute step leaves. A stale file can
  also defeat a spec's own check: av.c10 asserts that its program created no
  /tmp/sash-spec-avc10, without first removing an old one.

## Fix

DG directed this repair on the C++ integration branch,
`cpp-current-main-integration` (its journal 696): spec fixtures use relative
names. `setup()` creates a private directory with `mktemp -d`, enters it,
and removes it on exit. The compiled program runs there too, in both modes,
so a relative name is private to one file and mode. That branch converted
errors.sh alone, substituting `sash_` for `/tmp/sash_`, and main has not
received it.

Here the same substitution covers errors.sh, capture_cond.sh, commands.sh
and misc.sh. argv.sh's `/tmp/sash-spec-avc` becomes `sash-spec-avc`.
functions.sh's two names become relative and drop the `$$`, which a private
directory makes redundant.

After the fix, 2d2ff3a5298b2786 and 164941a3fa865194 find nothing in their
fresh directories and take their failure paths in every run. The spec suite
still covers both read paths, because the spec shell stages each fixture
first.

## Exemptions

These /tmp references are not shared fixtures, and stay:
- mkdtemp.sh and trace.sh test /tmp placement itself: DD135's default
  parent and DD#138's fallback trace file.
- cli.sh's `/tmp/tmp.nkqYLkSBp3` reproduces a mktemp name.
- errors.sh, filetest.sh, harness.sh, signals.sh, types.sh,
  pipe_functions.sh and convert.sh use /tmp as a path string or a `cd`
  target. wordsplit.sh's 39.1a and 39.1b use it in globs the compiler
  rejects.
- `run_sash_vanish` stages an executable under `${TMPDIR:-/tmp}`, because
  DD#23 needs a real command path at compile time. `run_sash` removes it
  before the binary runs.
- mkfile's regex test builds `/tmp/sash_test_regex`. It is a test binary,
  not a spec fixture.

## Outcome

[Journal 717](../journal/717-fixtures-stay-private.md) ports the six files.
All four gates hold:
- The full gate passes with no new ids, retirements or flips. Its total is
  unchanged at 14,304.
- A fresh harvest names no /tmp fixture.
- Four execute runs agree on every program, and match the per-program
  prediction.
- Neither the sweep nor the runs left a fixture.

The empty /tmp/sash.<hex> directories that each execute run leaves are
mkdtemp's results, not fixtures.
[sash-trace-execute-leaves-mkdtemp-dirs](sash-trace-execute-leaves-mkdtemp-dirs.md)
owns them.
