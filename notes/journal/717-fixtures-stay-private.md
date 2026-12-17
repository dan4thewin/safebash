title: "Fixtures stay private"
date: 2026-12-14

# Fixtures stay private

After [journal 716](716-one-producer-enforced.md), DG asked me to carry out
the four next steps I had recommended:
1. Commit DD139's enforcement.
2. Port the spec fixtures that escape sash-trace's isolation to relative
   names.
3. Verify the port with a gate and a fresh campaign.
4. Remove the /tmp litter my runs had left.

The enforcement is committed as `ca69511c`. This entry records the rest, and
closes
[bug-shared-tmp-fixtures-escape-isolation](../tasks/bug-shared-tmp-fixtures-escape-isolation.md).

## The port

The repair follows DG's direction on the C++ integration branch. There he
asked why a shared gate lock was needed instead of temporary-directory
isolation, then directed "use relative paths"
(`cpp-current-main-integration:notes/journal/724.696-attest-conversion-and-fixture-isolation.md:57-71`,
not main's journal 696). `setup()` already creates and enters a private
`mktemp -d` directory for each file and mode. The compiled program runs
there too, so a relative name is private to one file and mode. That branch
converted errors.sh alone, in 8e68f26c.

Here the port covers six files, each a pure substitution:

| File | Substitution | Lines |
|------|--------------|-------|
| errors.sh | `/tmp/sash_` → `sash_` | 86 |
| capture_cond.sh | `/tmp/sash_cc_` → `sash_cc_` | 20 |
| argv.sh | `/tmp/sash-spec-avc` → `sash-spec-avc` | 10 |
| commands.sh | `/tmp/sash_test_redir` → `sash_test_redir` | 5 |
| misc.sh | `/tmp/sash_test_config.conf` → `sash_test_config.conf` | 2 |
| functions.sh | `/tmp/sash_spec_fr{,_in}_$$.txt` → `sash_spec_fr{,_in}.txt` | 2 |

With the cpp branch's substitution applied, HEAD's errors.sh matches the
ported file byte for byte. functions.sh also drops its `$$`. The private
directory makes it redundant, and without it the two programs keep their
hashes across harvests. Plans, ids and expected output are unchanged.

A relative name fails only if the spec shell leaves the directory before
using it. The one `cd` near a fixture is rdr.15's
`cd /tmp > sash_rdr_should_not_exist`, which the compiler refuses with
SB4046 before anything runs. Each file passes standalone in both modes, with
PATH prepended:

| File | Checks |
|------|--------|
| errors.sh | 714 |
| capture_cond.sh | 127 |
| commands.sh | 229 |
| misc.sh | 192 (in C, 173 passing and 19 skips) |
| argv.sh | 82 |
| functions.sh | 274 |

AGENTS.md's Spec tests section now says to name ordinary fixtures relative
to that directory, never by a fixed /tmp path.

## Predictions

Before the harvest, I applied the same substitutions to the 33 exported
corpus sources that named a fixture. I exported their IR with the gate's
compiler and ran `execute.py` on the 33 three times. The runs agreed: 33 ok,
15 with trace lines.

Spliced into journal 716's fourth run, they predicted these figures, out of
3,524:
- 3,450 ok;
- 70 nondeterministic;
- 4 augmented-build;
- 2,487 programs with trace lines.

87cf882d282b4a91's SIGPIPE race could still move one program between ok and
nondeterministic. Four programs were to change:
- 0e87755f08048a19 and 1812e94a263863e5 append to their redirect target and
  print it. Each run now starts without the file, so both become ok, with no
  trace lines, instead of nondeterministic.
- 164941a3fa865194 no longer finds misc.sh's leftover config. It takes its
  failure path and loses its one trace line.
- 2d2ff3a5298b2786 no longer finds the file its partner program left. It
  reaches no trace line in any run, rather than one in each run after the
  first.

## Gate

`NEW=0 RETIRED=0 FLIPS=0 mk -p 1 gate` passes.
- The sweep covered rowids 8,296,714-8,311,017.
- It ran 14,304 checks: 7,307 native and 6,997 C.
- 14,282 passed, and 22 C checks were skipped.
- It found no failures, plan mismatches or ghosts.
- It recorded no first-ever ids, retirements or flips.
- Units pass 316/27/34.

The rows record `ca69511c`, with the port uncommitted. The sweep left no
fixture and no sash.<hex> directory in /tmp.

## Harvest

A fresh harvest, `rm -rf target/trace-corpus` then `mk -p 1 corpus`, found
3,651 sources and exported 3,524. The other 127 need options the plain export
does not supply. All 33 simulated IR files are byte-identical to the
harvested ones.

The set check failed at first. Three predicted programs were missing, and
three unpredicted ones appeared. Each of the three embeds filetest.sh's own
`/dev/shm/sash-filetest.XXXXXXXXXX` directory (spec/filetest.sh:15), so its
hash changes with every harvest. My census of varying programs had looked
only under /tmp.

Corrected, 37 sources vary per harvest, and 25 of them are exported:
- 27 embed the harvesting spec's private /tmp/tmp.X directory;
- 3 embed filetest's /dev/shm directory;
- 7 embed `run_sash_vanish`'s PID.

With that class, every other predicted program is present.

I repeated journal 716's lapse in a smaller form, by deleting the old corpus
before checking the set. I had saved its name lists and journal 716's
per-program results, but not its sources. So I paired the three /dev/shm
programs with their predecessors by elimination, not by reading them. The
predecessors are 81119a3e7fae6b29, d562e2a0290b997e and ef5a0074ef2c9d7d.

The new corpus names no spec fixture under /tmp. Its remaining /tmp strings
are:
- the private /tmp/tmp.X directories;
- `sash_vanish_<pid>`;
- three literals that name no file: 5de58e04's `cpath?` operands "/tmp/a b"
  and /tmp/good, and 7cfe410e's `write /tmp/once`, which only prints its
  operand.

## Campaign

`mk -p 1 test` passes:
- format and Clippy;
- the CLI controls, 10/10;
- the plain roundtrip, 3,524 ok;
- the trace compilation, 3,520 ok, with the four known exceptions refused;
- execute.

Three more `mk -p 1 execute` runs followed. All four print the predicted
totals exactly. They agree on each of the 3,524 programs, and
87cf882d282b4a91 was ok with no trace lines all four times.

Per program, the 3,499 programs with a fixed hash match the prediction one
for one. That includes the four changes above, under their new hashes:
1393928b674ffa31, 5351a8ad8a8aa57a, 90fc25af0e3b8d5f and e99192709c4e144c.
The 25 exported varying programs cannot be paired across harvests. Their
results still match journal 716's: the same number of programs reaches each
status and each trace-line count. The three /dev/shm programs are ok with one
trace line, as their predecessors were.

## /tmp

Before the port, I removed what my own runs had left in /tmp:
- each campaign's sash_spec_fr and sash_spec_fr_in pair;
- sash_rdr_{ap,exec,ok,pl,st,sup,trunc};
- sash_cc_{st,sw};
- sash_spec_55_65.txt and sash_spec_55_66.txt;
- the sash_test_config.conf I had set aside, with its holding directory;
- the 190 empty sash.<hex> directories my five execute runs made that day.

After the gate and the four runs, /tmp holds no spec fixture. The top-level
mkfile's regex test still rebuilds /tmp/sash_test_regex, a test binary the
task exempts.

Every execute run, before the port and after, leaves 38 empty
/tmp/sash.<hex> directories. DD135 rule 6 places `mkdtemp` without DIR under
/tmp and ignores TMPDIR, and 18 exported programs call it that way. I ran
them one at a time.
- 15 leave their directory. 0b5cdcad731c76df, f80875b2079ad06a and
  bc2dc578ec98c831 remove theirs.
- Twelve of the 15 print the path, so execute classes them as
  nondeterministic and runs only their original, twice. They make 13
  directories per run, because 3a200c86b459e6d0 makes two: 26 in all.
- The other three are compared, so all four of their runs happen: 12.

I removed the 152 directories from my four runs and the 16 from the
measurement, which left the set as it was before the campaign. I filed
[sash-trace-execute-leaves-mkdtemp-dirs](../tasks/sash-trace-execute-leaves-mkdtemp-dirs.md)
for the repair.

Some older litter predates this work and is left for DG:
- 836 empty sash.<hex> directories from December 7, 9 and 10;
- 3,530 /tmp/sash-trace.prog.* files from December 9. That is the name
  DD#138's fallback trace file takes for a program called `prog`.
- one sash-trace.tnl-nb and one sash-trace.nbx_bin.

## Not exercised

The opt-in QEMU gate did not run. Relative names should hold in the guest
too, since its spec shell and program share a cwd, but that is untested.
