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
they accumulate. At journal 717, 836 remained from earlier campaigns,
awaiting DG's word; they have since gone (see the 2026-12-23 note).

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

## Measured, 2026-12-23

The leak continues at the rate journal 717 measured.
- /tmp holds 114 empty sash.<hex> directories: three clusters of 38, at
  12:58 and 23:40 on 2026-12-20 and 02:51 on 2026-12-22 (UTC). Each lasts
  about 30 seconds.
- The 2026-12-22 cluster falls inside the trace corpus's work-directory
  timestamps (02:45-02:52), so it is that day's execute run.
- That day's gate sweep, at 05dd2758, made none, and neither did
  2026-12-23's at 7ce33305.
- The 836 older directories, and the 3,530 /tmp/sash-trace.prog.* files
  journal 717 left for DG, are no longer in /tmp. I do not know what removed
  them.

The private-/tmp option works on this machine without mapping root, but not
through util-linux's mount(8):
- `unshare --user --map-current-user --mount` creates the namespaces, then
  mount(8) refuses with "must be superuser to use mount", because the mapped
  uid is not 0.
- A direct mount(2) works. A forked Python child unshared
  `CLONE_NEWUSER | CLONE_NEWNS`, mapped its own uid and gid, made / private,
  and bind-mounted a private directory over /tmp. A directory it then
  created in /tmp appeared in the private directory, not the real /tmp.
- execute.py runs its programs from a thread pool, so the setup would
  belong in a wrapper process before the exec, not in a `preexec_fn`.
