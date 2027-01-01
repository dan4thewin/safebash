title: "Bug: SB5119 misses a background job that reaches the capture through a descriptor other than fd 1"
status: done
outcome: wontfix
priority: P2
kind: bug
component: [sash]
rc: blocker
depends: []
gates:
  - "a job that can write to an in-process capture through an aliased descriptor (a1, a3 and a4 below) is refused, or its text is collected, as DG rules (see the fork), in native, C and `--emit-ir`"
  - "a2 and the legal shapes in cap.113 and cap.114 keep compiling, unless DG's ruling refuses them"
  - "each new refusal is pinned by a spec that names SB5119 and its position"

## DG's ruling, 2027-01-01

> I'm satisfied that SB5119 addresses the unintentional case; fd dups and special devices are out of scope

So this is closed as `wontfix`, and DD139 rule 8 records the scope. The
probes and the fork below are kept as the record.

## What

DD#139 rule 8 refuses a background job that can still write to an
in-process capture (SB5119, DG 2027-01-01, journal 756). Whether a job can
write to it is judged by SB4075's walker, starting from the capture's
fd 1. A job that writes to the capture through another descriptor
therefore passes, and what it writes after the captured function returns
is lost, as in
[bug-capture-loses-unwaited-job-text](bug-capture-loses-unwaited-job-text.md).

Probes, 2027-01-01, on the SB5119 working tree, 20 runs each, native and,
where shown, C:

| program: `f` runs… (`x` printed as `[${x:!}]`) | `$(f)` | `$(exec f)` |
|---|---|---|
| a1 `/bin/echo late >&2 &`, then `echo early`; `x=$(f 2>&1)` | `[early]` 20/20, C 20/20 | `[early late]` 20/20, C 20/20 |
| a2 a1 with `>/dev/null` for `>&2` | `[early]` 20/20 (nothing lost) | |
| a3 `exec 3>&1`, `/bin/echo late >&3 &`, then `echo early`; `x=$(f)` | `[early]` 20/20, C 20/20 | `[early late]` 20/20, C 20/20 |
| a4 `/bin/echo late >/dev/stdout &`, then `echo early`; `x=$(f)` | `[early]` 20/20, C 19/20 and `[]` 1/20 | `[early late]` 20/20, C 20/20 |

a4's one empty result is a second defect: reopening `/dev/stdout`
truncates the capture's memfd
([bug-dev-stdout-truncates-capture](bug-dev-stdout-truncates-capture.md)).
A job's runtime failure report is not among these. It goes to the
program's stderr even under `$(f 2>&1)`: there `/bin/false >/dev/null &`
captures `[early]` and reports the failure on stderr (native).

## The fork (FLAG for DG)

1. **Start the walker from every descriptor the capture's producer
   aliases to fd 1**, such as fd 2 under `$(f 2>&1)`, and follow fd-only
   `exec` and file descriptors named by number through the reached
   functions. This stays structural. It refuses a2, which loses nothing
   unless the job's command writes to stderr. `>/dev/stdout` and
   `/dev/fd/1` need a path rule, and an external command that opens one by
   argument (`tee /dev/stdout`) stays invisible.
2. **Refuse a job in a reached function unless its fd 1 and fd 2 both go
   to a file or are closed** (`>log 2>&1`). This is simpler and more
   conservative: `cmd >/dev/null &` and `g >&2 &` are refused in every
   reached function, not just under `2>&1`. Path aliases remain.
3. **Collect every job's text**, the transport DG declined for the
   original bug (its option 1). This would also settle a4's truncation
   and the aliases that no rule can see.

The AI has no recommendation yet. 1 is closest to rule 8's wording, and 2
is easier to explain. Neither sees an alias made by an external command,
and only 3 matches `$(exec f)`.

## Placement

`blocker`, as for the original bug: `$(f 2>&1)` is a plausible spelling
and the loss is silent. This placement is the AI's.
