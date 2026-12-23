title: "A private /tmp for execute"
date: 2026-12-23

# A private /tmp for execute

DG, 2026-12-23, after the addendum to
[journal 731](731-the-ir-leaves-the-binary.md):

> handle the cleanup for the mkdtemp calls

A [P4 task](../tasks/sash-trace-execute-leaves-mkdtemp-dirs.md) owned the
leak. Every `mk -p 1 execute` run in `sash-trace/` left 38 empty
`/tmp/sash.<32hex>` directories, because DD135 rule 6 fixes `$(mkdtemp)`'s
default parent at /tmp, and some corpus programs leave theirs behind. That
rule is deliberate and unchanged. Instead, `execute.py` now runs the whole
campaign in new user and mount namespaces, with an empty tmpfs mounted
noatime on /tmp. Whatever programs leave there is discarded with the
namespaces. The 152 directories already leaked are removed.

## What changed

- `sash-trace/tests/execute.py`. Before the thread pool starts (a threaded
  process cannot enter a new user namespace), `private_tmp` refuses any
  campaign path under /tmp, which the mount would hide. Then
  `mount_private_tmp`:
  1. calls `unshare(CLONE_NEWUSER | CLONE_NEWNS)`;
  2. denies setgroups and maps only our own uid and gid, each to itself, so
     the programs run as us with no added privilege;
  3. makes `/` recursively private, so nothing propagates back;
  4. mounts a tmpfs on /tmp with `nosuid,nodev,noatime` and `mode=1777`;
  5. checks that /tmp is now on a new device, is empty, and reports
     `ST_NOATIME`.

  Any failure exits 2 with `execute: cannot give the programs a private
  /tmp: …`. There is no fallback to the shared /tmp. The summary ends with
  `left in the private /tmp and discarded: N`.
- `sash-trace/tests/cli.py` (`cli-test`) gains `execute_isolation`. A probe
  program writes a uniquely named marker in /tmp and runs through
  `execute.py`. The check requires that no marker appears in the real /tmp,
  that the result is `{'ok': 1}`, and that exactly one entry is discarded.
  Then a work tree under /tmp must be refused with status 2, and nothing
  may be created.
- `sash-trace/README.md`: the `execute` and `cli-test` rows.

## One per campaign, not one per run

The task's first option, which I recommended, was a private /tmp per run.
A Python launcher that sets up the namespaces and then execs the program
measured about 18 ms per start. The campaign makes 14,996 runs, four for
each compared program and two for each nondeterministic one. At 18 ms each
across eight workers, that adds an estimated 34 s to a 39 s campaign. One
setup per campaign costs nothing measurable, and every run inherits it.

What it gives up: the programs share one private /tmp, so a program can
see what an earlier one left there. The real /tmp has the same property,
and other users besides. Each mkdtemp name is random, and in the strace
run described below no program listed /tmp.

## Four programs look at /tmp itself

Before this work I told DG that no corpus program tests /tmp's own
attributes. That was wrong: my grep missed a variable. `errnul.4`
(spec/signals.sh:652-662) loops over twenty file predicates, each applied
in an ERR handler to `str data=$(/bin/echo /tmp)`. Each predicate becomes
its own corpus program, which echoes `/tmp` only when the predicate holds.
The spec checks only the status, the final `done` and the absence of
diagnostics, so either answer passes it. In the trace, four lines mean the
predicate held and two mean it did not.

| Program | Test | Real /tmp | Bind | tmpfs |
|---|---|---:|---:|---:|
| 2885a7a90e09fc37 | `-N` | 4 | 2 | 4 |
| 36ee840e81b5481b | `-O` | 2 | 4 | 4 |
| 440cfc2ebdee28c7 | `-k` | 4 | 2 | 4 |
| a81800e3b464fad6 | `-G` | 2 | 4 | 4 |

The private /tmp belongs to us, so `-O` and `-G` hold; the real one is
root's. An unprivileged user namespace can map only our own ids, so
anything mounted in it belongs to the uid and gid the programs run as.
Mapping our uid to 0 instead would not change that, and would give the
programs DAC override over our own files, so I did not. `mode=1777` matches
the real /tmp's `-k`; the bind's directory had no sticky bit. `-N` is the
next section.

## Who read /tmp

The first version bound a directory under WORK
(`target/trace-corpus/work/execute/tmp-*`) over /tmp. Run alone, three
times, `2885` saw `-N /tmp` true. In three full campaigns (the first, one
under strace and one with a sampler) it was false every time. `-N` holds
when mtime is at least atime, in whole seconds
(sash-rt/src/lib.rs:3558-3576, as in bash). Under relatime, any read of a
directory whose atime is not after its mtime moves the atime to now.

- **strace.** `strace -f` over the whole campaign, tracing the getdents and
  utime families, found no campaign process reading /tmp or any
  `/tmp/sash.*` directory. The only reads of the private directory were
  the harness's own final listing and removal. The results matched the
  untraced run.
- **A stat sampler**, every 50 ms from outside, during the third. The
  private directory was made with atime equal to mtime, and a mkdtemp moved
  its mtime 1.6 s later. At 3.3 s something read it, moving atime past
  mtime in whole seconds, so `-N` was false until the next mkdtemp moved
  mtime ahead at 6.1 s. Nothing moved its atime again. `2885` is the 573rd
  of 3789 programs in run order, about 15% of the way through, which fits a
  run inside that window each time. I did not time its runs.
- **inotify on the private directory**, in a fourth campaign. The
  directory itself was opened and read once, 3.5 s after it was made. Of
  the 50 `/tmp/sash.*` directories made in it, 38 were each opened and read
  0.04 to 0.35 s after they were made; the other 12 lived under a
  millisecond.

strace saw none of these reads, so the reader was outside the campaign. At
the time I guessed at a security agent such as Defender reacting to the
namespace. That was wrong on both counts. A directory made under WORK from
outside any namespace was read within 1.5 s too. (Directories made earlier
under `target/` from a plain shell had shown no read within 3 s, so the
delay varies.) `/proc/*/fdinfo` named the reader: **this Copilot CLI
session**, pid 2399092, which runs my shell commands. Of the processes
whose descriptors I can read, it alone watches the checkout. It holds about
167,000 inotify watches, covering the checkout root, `target/` and
`target/trace-corpus/work`, and its masks include `IN_CREATE`. A recursive
watcher has to list each new directory to watch it, which is the read the
sampler and inotify saw. The bind put the private /tmp inside the watched
tree. None of those processes watches the real /tmp (other users' watches
I cannot read), which fits the baseline never showing it.

So under the bind, `2885`'s answer depended on when the session's watcher
reached the directory. Had it changed during one program's four runs,
execute would have set the program aside as nondeterministic, or reported
a spurious `printed-differs` or `augmented-differs`. A campaign from a
plain shell would probably not see it, but any recursive watcher on the
checkout, an editor's included, could act the same way.

## Why a tmpfs

Two repairs were possible: move the private directory out of the checkout,
or mount it noatime. A noatime remount of the bind fails with EPERM. When
an unprivileged user copies a mount namespace, the kernel locks the copied
mounts' atime flags. A fresh tmpfs takes any flags, and it lies in no
watched tree. Noatime also stops the campaign's own parallel programs from
changing `-N /tmp` for one another. And a tmpfs vanishes with its
namespaces, so a campaign killed outright leaks nothing, where the bind's
directory relied on the harness's own `rmtree`.

## Measured

| | Baseline | Bind | tmpfs, 1 | tmpfs, 2 |
|---|---:|---:|---:|---:|
| Wall time | 38.8 s | 38.5 s | 37.9 s | 38.2 s |
| New `/tmp/sash.<32hex>` | 38 | 0 | 0 | 0 |
| Left in the private /tmp | | 38 | 38 | 38 |

Every run reported `{'ok': 3714, 'nondeterministic': 70,
'augmented-build': 5}` and 2740 programs with at least one trace line. The
baseline is the unmodified harness. The two tmpfs campaigns agree on every
one of the 3789 programs. Against the baseline only `-O` and `-G` differ,
and against the bind only `-N` and `-k`, as tabled above. /tmp's listing
was identical before and after both tmpfs campaigns.

## Controls and gate

Each reversion control ran `cli.py` from a mutated copy of `tests/`:

- **A**, no mount and no check: the marker leaked into the real /tmp, and
  `cli.py` failed on `(True, 0, …)`. The count of 215 left behind was read
  from the real /tmp.
- **B**, a mount without `MS_NOATIME`: status 2, "/tmp is not a fresh
  noatime mount", and `cli.py` failed.
- **C**, the under-/tmp refusal removed: a work tree under /tmp ran with
  status 0, and `cli.py` failed. The real /tmp gained nothing.

/tmp's listing was identical before and after the three controls.

- `cd sash-trace && mk -p 1 test` passed in 67 s: fmt and clippy,
  `cli-test` `{'ok': 10, 'failed': 0}` with the isolation probe, the round
  trip `{'ok': 3789}`, the traced compile `{'ok': 3784, 'rejected': 5}`,
  and execute as above.
- `mk -p 1 controls` passed in 58 s, with all four controls red as
  designed.

## The leaked directories

152 empty `/tmp/sash.<32hex>` directories, all mine, in four clusters of
38 (UTC): 2026-12-20 at 12:58 and at 23:40, 2026-12-22 at 02:51, and this
work's own baseline at 2026-12-23 06:02. I removed them with `rmdir`, which
cannot remove contents; /tmp went from 214 entries to 62. I left alone the
two DD138 trace logs journal 731 noted, and `/tmp/sash_test_regex`. The root
mkfile's regex test builds that one, and
[bug-shared-tmp-fixtures-escape-isolation](../tasks/bug-shared-tmp-fixtures-escape-isolation.md)
owns it.

## Decisions made without asking

These are mine, for DG's veto:

- One private /tmp per campaign rather than per run, for the cost above.
- A tmpfs rather than a bind, for the reasons above.
- No fallback where user namespaces are unavailable: `execute` exits 2
  rather than leak.
- Mapping our uid and gid to themselves rather than to 0. `-O` and `-G` on
  /tmp now hold, which no unprivileged mapping could avoid.
- `nosuid,nodev`, as /tmp mounts conventionally have; the programs run as
  us either way.
- Leaving the two trace logs and `sash_test_regex` in /tmp.

## Not exercised

- The spec gate and the root `mk test`. No file in `sash/`, `sash-rt/`,
  `spec/` or `contrib/` changed, and no spec or contrib script reads
  `sash-trace/tests/`, so neither could see this change.
- A system that restricts unprivileged user namespaces, where `execute`
  should exit 2. Control B covers the exit path, not that cause.
- A campaign killed mid-run. That the tmpfs goes with its namespaces is
  kernel behaviour I did not test here.

## Noticed

- The session's watcher can move the atime of any new directory in the
  checkout while a session runs. The spec suite's private directories come
  from `mktemp -d`, under /tmp here (TMPDIR is unset), and `filetest.sh`'s
  `-N` fixtures are in `/dev/shm`; both are outside it. sash-trace's
  `sta-*` run directories are inside it, but the two tmpfs campaigns agree
  program for program, so I see no corpus program that depends on them.
- Unchanged and still awaiting DG: NB on the wire, journal 728's open
  items, journal 729's three contract decisions, the stale root AGENTS.md
  *Current state*, the `dd141-named-parameters` branch, and the reading of
  [cpp-spec-mode](../tasks/cpp-spec-mode.md).

  > **Correction (journal 733, 2026-12-23).** The root AGENTS.md was not
  > stale. Its *Current state* has been current since `f44aefcd`
  > (2026-12-17); the stale text was the session's own copy of the
  > instructions, loaded from an older checkout.
