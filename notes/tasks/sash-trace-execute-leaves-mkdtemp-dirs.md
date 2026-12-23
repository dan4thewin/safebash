title: "sash-trace's execute leaves mkdtemp's directories in /tmp"
status: done
outcome: pushed
priority: P4
kind: tooling
component: [sash-trace]
depends: []
gates:
  - "an `execute` run leaves no new /tmp/sash.<hex> directory, shown by listings before and after it (two campaigns on 2026-12-23: identical listings, and each discarded 38 entries with its private /tmp)"
  - "the repair removes only directories the run's programs created, never another process's (the private tmpfs holds only the campaign's entries and goes with its namespaces; the real /tmp is never touched)"
  - "the campaign's figures are unchanged (same summary and 2740 traced programs; two programs' trace counts change because /tmp is now ours, see Outcome)"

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
- ~~execute.py runs its programs from a thread pool, so the setup would
  belong in a wrapper process before the exec, not in a `preexec_fn`.~~
  Superseded: execute.py enters the namespaces itself, before its thread
  pool starts (see Outcome).

## Outcome, 2026-12-23

At DG's direction ("handle the cleanup for the mkdtemp calls"),
[journal 732](../journal/732-a-private-tmp-for-execute.md) takes the first
option, a private tmpfs on /tmp, with two refinements:
- **One per campaign, not one per run.** A wrapper process per run measured
  about 18 ms per launch, an estimated 34 s more on a 39 s campaign. Every
  run inherits the harness's namespaces instead.
- **Mounted noatime, after a bind failed.** The first version bound a
  directory under WORK over /tmp, as the measurement above did. Inside the
  checkout, the Copilot CLI session's file watcher read each new directory,
  so `-N /tmp` depended on timing. Remounting the bind noatime is refused
  (EPERM); a fresh tmpfs accepts it, and goes with its namespaces even if
  the harness is killed.

Each campaign still makes 38 entries in /tmp; they are now counted and
discarded with the private /tmp. Four corpus programs from
spec/signals.sh's `errnul.4` test /tmp's own attributes. Compared with the
real /tmp, `-O` and `-G` now hold, because the private /tmp is ours rather
than root's; `-N` and `-k` agree. The 152 directories already leaked are
removed.
