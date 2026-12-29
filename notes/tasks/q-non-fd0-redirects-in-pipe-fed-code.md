title: "Question: do redirects on descriptors other than fd 0 need a rule in pipe-fed code?"
status: open
priority: P3
kind: question
component: [sash]
rc: post
depends: []
gates:
  - "DG rules on Q4, SB4077's advice for a lockstep read; Q1-Q3 are answered below (2026-12-16) and DD#122's 2026-12-16 addendum records them"
  - "a changed advice is pinned by fresh-id specs asserting its full text in both backends, with a before-control"

## Origin

DG, 2026-12-15, ruling on `bug-stdin-alias-read-evades-output-ownership`:
"use the strict interpretation, file a backlog task to explore non-fd-0
redirects as pertains to this". DD#122 rule 8 (journal 721) settles fd 0.
~~Wherever stdin is the pipe into a stage after the first, an fd-0 redirect
or `close 0` is SB4078, and a stage that never reads its stdin is SB4079.~~
As narrowed on 2026-12-16 (journal 723), a read beneath a redirect of fd 0
reads what the redirect names, not the pipe. A stage after the first that
never reads its stdin, or reads it only beneath such redirects, is SB4079.
SB4078 is a redirect of fd 0 attached to the stage, or a bare `exec`'s
redirect of fd 0 or a `close 0` where fd 0 is the pipe.
SB4077 refuses a redirect on any descriptor if it sits on a reader that a
final loop binds to its pipe. Other descriptors are otherwise unconstrained.
This task collects the shapes where that boundary shows.

## Shapes (measured 2026-12-15, native, journal 721's tree; remeasured 2026-12-16 on journal 723's)

`raw` is `fn raw { /bin/printf "a\nb\n" }`, except in ex2, pread.54 and
pread.30, where it is `fn raw { /bin/echo hello }`. `other.txt` holds `x`
and `y`. Only ex2 and pread.54 changed on 2026-12-16
(`files/devstdin/q0fd723/` in journal 723's session folder).

| Id | Program | Result |
|---|---|---|
| ls1 | `exec 3< other.txt`, then `/bin/printf 'a\nb\n' \| while readline a { readline b <&3; echo "${a:!} ${b:!}" }` | SB4077 3:3. Base `0cbd0dfd` printed `a x`, `b y`. |
| ls2 | ls1 with `str b=""`, `fn rb { readline b; attest b -n }` and `rb <&3` in the body | `a x`, `b y` |
| pread.41 | `/usr/bin/printf "one\ntwo\n" \| while readline a { readline b 2>/dev/null; … }` | SB4077 2:3 |
| ex2 | `fn f { exec 3<&0; /bin/cat <&3 }`, `raw \| f` | SB4079 3:7, "`f` reads its stdin only through a redirect, at 2:30" (2026-12-15: SB4078 2:30) |
| pread.54 (was pread.10) | `fn f { exec 3<&0; /bin/cat 0<&3 }`, `raw \| f` | SB4079 3:7, naming the redirect at 2:31 (2026-12-15: SB4078 2:31) |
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
- ex2, pread.54 and f3b all read the pipe, through a copy on fd 3. ~~Each is
  refused, because nothing proves what a redirect or a path reads.~~ Each is
  SB4079 since 2026-12-16: a redirect or a slurp reads what it names, so
  nothing reads the pipe directly.
- f3c passes because an external counts as reading its stdin, whatever its
  arguments.
- f3a is the slurp residual, which
  `bug-stdin-alias-slurp-evades-output-ownership` owned. It closed as
  decided on 2026-12-16 (option 4): f3a is the accepted double judgment.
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
   followed by `<&3`. My recommendation is no. ~~DG's ruling is that a
   redirect proves nothing about what it reads, and~~ The direct read is
   the one canonical spelling.
3. Does any other redirect in pipe-fed code need a rule: `exec 3<&0`
   (pread.30), `exec 3< FILE`, or `cmd 3<&0`? Apart from f3a, which the
   slurp task owns, I see no taint or ownership consequence today.
4. ls1 lost its direct spelling. SB4077's advice, "drop the redirect, or
   read the file before the pipeline", does not fit a lockstep read. Should
   the advice name ls2's redirected call?

## Answers, 2026-12-16 (journal 723)

DG, approving R2: "yes to R2 and push after; 2> seems pointless on
readline; moving a la 3<&0 is not something I would encourage, but I
wouldn't write a lot of code to prevent it either". As I read those
remarks, they answer Q1-Q3:
1. Keep refusing. pread.41's `2>` stays SB4077 ("2> seems pointless on
   readline"), and lowering is unchanged.
2. No. Nothing traces or admits a route through another descriptor ("not
   something I would encourage"). ex2, pread.54 and f3b stay refused, now
   as SB4079.
3. No new rule ("I wouldn't write a lot of code to prevent it either").
   pread.30's `exec 3<&0`, f3c's external and f3a's slurp still compile.

Q4 is still open. ls1's SB4077 advice is unchanged (remeasured 2026-12-16).
