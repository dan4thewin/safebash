title: "Question: do redirects on descriptors other than fd 0 need a rule in pipe-fed code?"
status: open
priority: P3
kind: question
component: [sash]
depends: []
gates:
  - "DG rules on each question below; DD#122 rule 8, or a new DD, records the rulings"
  - "any change of verdict is pinned by fresh-id specs in both backends, with a before-control and a reversion stub"

## Origin

DG, 2026-12-15, ruling on `bug-stdin-alias-read-evades-output-ownership`:
"use the strict interpretation, file a backlog task to explore non-fd-0
redirects as pertains to this". DD#122 rule 8 (journal 721) settles fd 0.
Wherever stdin is the pipe into a stage after the first, an fd-0 redirect
or `close 0` is SB4078, and a stage that never reads its stdin is SB4079.
SB4077 refuses a redirect on any descriptor if it sits on a reader that a
final loop binds to its pipe. Other descriptors are otherwise unconstrained.
This task collects the shapes where that boundary shows.

## Shapes (measured 2026-12-15, native, journal 721's tree)

`raw` is `fn raw { /bin/printf "a\nb\n" }`, except in pread.10 and pread.30,
where it is `fn raw { /bin/echo hello }`. `other.txt` holds `x` and `y`.

| Id | Program | Result |
|---|---|---|
| ls1 | `exec 3< other.txt`, then `/bin/printf 'a\nb\n' \| while readline a { readline b <&3; echo "${a:!} ${b:!}" }` | SB4077 3:3. Base `0cbd0dfd` printed `a x`, `b y`. |
| ls2 | ls1 with `str b=""`, `fn rb { readline b; attest b -n }` and `rb <&3` in the body | `a x`, `b y` |
| pread.41 | `/usr/bin/printf "one\ntwo\n" \| while readline a { readline b 2>/dev/null; … }` | SB4077 2:3 |
| ex2 | `fn f { exec 3<&0; /bin/cat <&3 }`, `raw \| f` | SB4078 2:30 |
| pread.10 | `fn f { exec 3<&0; /bin/cat 0<&3 }`, `raw \| f` | SB4078 2:31 |
| f3b | `fn consume { exec 3<&0; str b=$(</dev/fd/3); attest b -n; echo "$b" }`, `raw \| consume` | SB4079 3:7 |
| f3c | `fn consume { exec 3<&0; /bin/cat /dev/fd/3 }`, `raw \| consume` | `a`, `b` |
| f3a | f3b with `readline a; attest a -n` before the slurp | `a b` |
| pread.30 | `fn f { exec 3<&0; readline l; attest l [[ -n $l ]]; echo "$l" }`, `raw \| f` | `hello` |

- ls1 reads two inputs in lockstep, and ls2 is its legal rewrite: a
  redirected call in the loop body runs on the loop's stdin, not its pipe
  (pread.34).
- pread.41's `2>` displaces no input. Lowering suspends a loop's reader
  binding across every redirect, though, so that reader read the loop's
  stdin instead of the pipe.
- ex2, pread.10 and f3b all read the pipe, through a copy on fd 3. Each is
  refused, because nothing proves what a redirect or a path reads.
- f3c passes because an external counts as reading its stdin, whatever its
  arguments.
- f3a is the slurp residual, which
  `bug-stdin-alias-slurp-evades-output-ownership` owns.
- pread.30 shows that copying fd 0 elsewhere displaces nothing.

Probes: the session corpus `files/stdin/` (`slurp/ls1.sb`, `slurp/ls2.sb`,
`bc2/ex2.sb`, `bc2/ex3.sb`); f3a-f3c were run inline.

## Questions

1. Should SB4077 keep refusing a redirect that leaves fd 0 alone
   (pread.41's `2>`)? The alternative is for lowering to keep the loop's
   binding across such a redirect, so that `readline b 2>/dev/null` reads
   the pipe. My recommendation is to keep refusing: I see no use for a
   `2>` on a reader, and the alternative changes lowering for it.
2. Should any route that moves the pipe to another descriptor and back be
   admitted (ex2, pread.10, f3b)? The compiler could trace `exec 3<&0`
   followed by `<&3`. My recommendation is no. DG's ruling is that a
   redirect proves nothing about what it reads, and the direct read is the
   one canonical spelling.
3. Does any other redirect in pipe-fed code need a rule: `exec 3<&0`
   (pread.30), `exec 3< FILE`, or `cmd 3<&0`? Apart from f3a, which the
   slurp task owns, I see no taint or ownership consequence today.
4. ls1 lost its direct spelling. SB4077's advice, "drop the redirect, or
   read the file before the pipeline", does not fit a lockstep read. Should
   the advice name ls2's redirected call?
