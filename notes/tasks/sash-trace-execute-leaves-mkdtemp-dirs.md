title: "sash-trace's execute leaves mkdtemp's directories in /tmp"
status: open
priority: P4
kind: tooling
component: [sash-trace]
depends: []
gates:
  - "an `execute` run leaves no new /tmp/sash.<hex> directory, shown by listings before and after it"
  - "the repair removes only directories the run's programs created, never another process's"
  - "the campaign's figures are unchanged"

# sash-trace's execute leaves mkdtemp's directories in /tmp

[Journal 717](../journal/717-fixtures-stay-private.md) found that every
`mk -p 1 execute` run leaves 38 empty, owner-only /tmp/sash.<hex>
directories. Nothing reuses them, so they do not affect the figures, but
they accumulate. 836 remain from earlier campaigns, and await DG's word.

## Cause

DD135 rule 6 places `mkdtemp` without DIR under /tmp, and ignores TMPDIR
(notes/decisions/DD135-err-readonly-inputs-nul-and-mkdtemp.md:21-28). In
the exported corpus, 18 programs call it so, and 15 leave the directory.
- Twelve of the 15 print its path, so execute classes them as
  nondeterministic and runs only their original, twice. They make 13
  directories per run, because 3a200c86b459e6d0 makes two.
- The other three are compared, so all four of their variants run.

That gives 2 × 13 + 4 × 3 = 38.

`execute.py` runs each variant in a fresh `sta-` directory, as cwd and HOME,
and removes it afterwards. That cannot reach /tmp.

In the spec sweep, mkdtemp.sh's `clean_created` (spec/mkdtemp.sh:18-29)
straces successful `mkdirat` calls and removes exactly those directories.
execute has nothing comparable, and it discards the output that names them.

Changing the specs is not a repair, because mkdtemp.sh tests the default
parent itself.

## Options

- **A private /tmp per run**, from an unprivileged user and mount namespace
  with a tmpfs. Exact, but it needs user namespaces, and it changes what every
  program sees in /tmp.
- **Remove the directories each run's output names.** Precise, but the three
  compared programs never print the path.
- **Compare /tmp's sash.<hex> directories before and after the campaign**, and
  remove the new empty ones. Simple, but /tmp is shared, so it can take
  another process's directories.
- **Trace `mkdirat` as mkdtemp.sh does.** Exact, but it needs strace, and
  ptrace perturbs the behaviour being compared.
