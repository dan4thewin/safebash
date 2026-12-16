title: "bug: a pipe-fed `$(<PATH)` slurp of the inherited stdin evades SB5100"
status: open
priority: P2
kind: bug
component: [sash]
depends: []
gates:
  - "DG rules how a slurp in pipe-fed code counts for output ownership (the FLAG below)"
  - "s2, s3 and f3a draw the ruled verdict in both backends, pinned by fresh-id specs with a before-control and a reversion stub"
  - "DD#127's census bullet and DD#122 rule 8 record the ruling"

## Finding (journal 721)

DD#122 rule 8 (2026-12-15) closed `bug-stdin-alias-read-evades-output-ownership`
for redirects. Wherever stdin is the pipe into a stage after the first, an
fd-0 redirect is SB4078, whatever its source. A `$(<PATH)` slurp is not a
redirect, though. The runtime opens PATH itself and fd 0 stays the pipe,
so rule 8 does not reach it. DD#127 treats the slurp as a new read source,
still tainted. The acquisition-site census therefore does not count it as a
site of the producer that feeds the stage. When PATH names the inherited
stdin, the slurp reads that producer's output, and a second attest judges
it.

Each program below defines `fn raw { /bin/printf 'a\nb\n' }` and runs
`raw | consume`. `config` holds `cfg`. Measured 2026-12-15, native, on
journal 721's tree. s2, e3 and f3a are the same on base `0cbd0dfd`, so this
is pre-existing.

| Id | `consume`'s body | Result |
|---|---|---|
| r2 | `readline a; attest a -n; readline b; attest b -n; echo "$a $b"` | SB5100 3:7, twice: `raw` is shared |
| s2 | `readline a; attest a -n; str b=$(</dev/stdin); attest b -n; echo "$a $b"` | `a b` |
| s3 | s2 with `attest a [[ $a == a ]]` and `attest b [[ $b == b ]]` | `a b` |
| s2′ | s2 slurping `/dev/fd/0` or `/proc/self/fd/0` | `a b` |
| f3a | `exec 3<&0; readline a; attest a -n; str b=$(</dev/fd/3); attest b -n; echo "$a $b"` | `a b` |
| e1 | `readline a; attest a -n; str b=$(/bin/cat /dev/stdin); attest b -n; echo "$a $b"` | SB5100 3:7, twice |
| e2 | `readline a; attest a -n; str c=$(/bin/cat config); attest c -n; echo "$a $c"` | SB5100 3:7, twice |
| e3 | e2 with `str c=$(<config)` | `a cfg` |
| S9 | `str b=$(</dev/stdin); attest b -n; echo "$b"` | SB4079 3:7 |

- s2 and s3 are r2 with the second read spelled as a slurp. r2 is refused
  because `raw`'s output reaches two acquisitions, each with its own attest.
  SB5100 exists for that case (DG, 2026-12-14). In s2 the census sees only
  one.
- The census already treats an external conservatively. An external
  inherits fd 0, so `$(/bin/cat config)` counts as a site of `raw` even
  though it reads a file (e2). Only the slurp is taken at its word.
- S9 shows that a slurp is not a stdin read: rule 8's SB4079 refuses a
  stage whose only read is a slurp. So the residual needs a direct read
  beside the slurp.

No taint is lost, since `b` is tainted and attested adjacently. What is lost
is SB5100's guarantee that a shared producer's output has one judgment, as
in the closed redirect bug.

Probes: the session corpus `files/stdin/slurp/` (s2, s3, r2, r3); the rest
were run inline.

## Repair question

FLAG for DG: each option applies to both the taint walk and the census, so
that the two passes agree about the read. S9 stays SB4079 under all of them.
A path proves nothing, so a slurp never counts as reading the pipe.

1. **Refuse any slurp in pipe-fed code.** Nothing proves what a path names,
   which was DG's reasoning about `/dev/stdin` on 2026-12-15. This also
   refuses a stage that reads a config file (e3). The repair there is to
   read the file before the pipeline and pass the value in.
2. **Refuse the literal stdin paths** (`/dev/stdin`, `/dev/fd/0`,
   `/proc/self/fd/0`, `/proc/thread-self/fd/0`). That leaves f3a, symlinks
   and dynamic paths. It also gives a path the meaning that DG's ruling
   declined to give a redirect's source.
3. **Count a pipe-fed slurp as a read of the stage's stdin.** It becomes a
   site of the feeding producer and carries that producer's origins, as an
   external already does (e2). s2, s3, f3a and e3 then draw SB5100 like r2,
   e1 and e2. A config slurp stays legal when nothing else in its stage
   acquires the producer's output.
4. **Document it as a limitation** in DD#127.

My recommendation is option 3. It applies the census's existing rule for
externals to the one reader the census still takes at its word. It refuses
nothing that the external spelling is not already refused for. Option 1 is
the stricter alternative, if DG wants a single way to read inside pipe-fed
code.
