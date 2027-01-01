title: "BUG: a parse error inside a block also reports SB4072 at the block's closing `}`"
status: open
priority: P4
kind: bug
component: [sash]
rc: known
depends: []
gates:
  - "every still-invalid program under What and Cause reports its own diagnostics and nothing at a block's closing `}` (k4 reports SB4020 alone)"
  - "a genuinely stray `}` (one that closes nothing) keeps SB4072 (z1, z2)"
  - "specs pin v1, w2 and cs1 in both backends, asserting that SB4072 is absent"
  - "an error before a block's `{` (h1, c13, c22, r8) reports nothing at that block's `}`; cnd.22-cnd.24 and a genuine duplicate-clause case pin recovery"
  - "coordinate skw.20 with q-clause-on-next-line: m4/r7 are now legal under DD68, and their acceptance must not count as proof of this recovery fix"

## Clause-policy coordination (DG, 2026-11-09)

DD68 now permits next-line `else`/`elif`, including blank/comment lines.
The historical m4/r7 programs below therefore require acceptance, not
one primary error with its cascade removed. `q-clause-on-next-line`
owns that implementation and migration of skw.20 at fresh ids.
Removing the original error in a newly legal program does not prove
recovery after a real error works. r8's second `else` remains invalid
and retains its recovery obligation here; so do the other malformed
programs. The tables below retain their original measurements and were
not rerun for this policy recording.

## What

When a statement inside a block (a function, `if`, or `while` body) has a
parse error, the compiler reports that error and then SB4072 at the closing
`}` of the block that held the error. Until F1+F4 (journal 537) the message
read "a `}` here closes nothing — no block is open. bash would keep it
literal; quote it for a literal brace (`'a}b'`)". It now reads "a `}` here
closes nothing — a `}` ends the innermost open block only if that block is a
`{ … }` one, and never right after a `|`, `&&`, `||` or `!` that still needs
a command. For a literal brace, quote it (`'a}b'`)". Either way it is false:
the `}` does close a block.

| Id | Program | First diagnostic | SB4072 at |
|---|---|---|---|
| v1 | `fn f { s=""; echo ${s:-$#}; }` / `f a b` | SB4070 at 1:19 ("a `:-` default and a `:?` abort message are literals, so a `$` expansion …") | 1:29 |
| v2 | `fn f { s=""; echo $s:-$#; }` / `f a b` | SB4070 at 1:19 | 1:27 |
| v4 | the same as v2, one statement per line | SB4070 at 3:8 | 4:1 |
| v5 | `fn f { s=""; echo $s:-"$x"; }` / `f` | SB4070 at 1:19 | 1:29 |
| w3 | `if [[ -n a ]] { s=""; echo $s:-$x; }` | SB4070 at 1:28 | 1:36 |
| w4 | `while [[ -n a ]] { s=""; echo $s:-$x; break }` | SB4070 at 1:31 | 1:45 |
| w5 | `fn f { echo "${x:-$y}"; }` / `f` | SB4070 at 1:13 | 1:25 |
| w2 | `fn f { x=$(( 1 + )); echo $x; }` / `f` | SB4020 at 1:10 ("arithmetic expression ends where an operand is expected") | 1:31 |

Not every error cascades. w1, `fn f { echo ${}; }`, reports SB4047 alone
(since F14; before it, the program compiled). v3, the same error at top
level, reports SB4070 alone. Pre-existing: all eight cascading rows give the
same diagnostics on the base of the port (1309385). The cause is traced
below.

F1+F4 (journal 537) added parse errors that cascade the same way. On the base
of F1+F4 (8e28c61), each of these programs reported one SB5011 and no SB4072:

| Id | Program | First diagnostic | SB4072 at | On 8e28c61 |
|---|---|---|---|---|
| cs1 | `fn f { - ! x; }` / `f` | SB4019 at 1:8 ("`-` cannot suppress a `!`-negated command …") | 1:15 | SB5011 at 1:12, "command 'x' not found" |
| cs2 | `fn f { - str y=$(/bin/false); echo "[$y]" }` / `f` | SB4014 at 1:8 ("`-` suppresses a command, and a declaration is not one …") | 1:43 | SB5011 at 1:8, "command '-' not found" |

ds1, cs2's body at top level (`- str y=$(/bin/false)` / `echo "[$y]"`),
reports SB4014 at 1:1 alone.

## Cause (traced 2026-10-27, during F1+F4)

A parse error inside a block unwinds out of the whole top-level statement, and
parsing resumes at top level:

- `parse_body_until` (parser.rs:448-461) parses a block's statements and
  returns the first error with `?` (458). The error unwinds through the `fn`,
  `if` or `while` that holds the block.
- `parse_top_level_item` (215-242) records the error and calls `recover`
  (239). `recover` (250-263) skips up to and including the next newline or
  `;`, and the top-level loop resumes there.
- The rest of the block is then parsed as top-level statements. When the
  block's `}` comes up as a statement, `dispatch_statement`'s `Tok::RBrace`
  arm (337-343) reports SB4072.

That accounts for the non-cascades under What, and for a third:

- w1's SB4047 does not unwind. `unrecognized_operator_diag` (4088) runs under
  `check_rejected`, which `parse_top_level_item` calls (234) only after the
  whole statement has parsed.
- v3 has no `}` after its error.
- k1 is v1 without the `;` before the `}`: `fn f { s=""; echo ${s:-$#} }` /
  `f a b` reports SB4070 at 1:19 alone. Nothing separates the error from the
  `}`, so `recover` skips the `}` with the rest of the line. Whether the false
  SB4072 appears depends on that `;`.

One error can cascade more than once, and the rest of the block is still
checked, but as top-level statements:

| Id | Program | Diagnostics |
|---|---|---|
| k4 | `if /bin/true {` / `  x=$(( 1 + ))` / `  echo "$x"` / `} else {` / `  echo b` / `}` | SB4020 at 2:5; SB4072 at 4:1 and again at 6:1 |
| k3 | `fn f {` / `  x=$(( 1 + ))` / `  echo "$x"` / `  )` / `}` / `f` | SB4020 at 2:5; SB4014 at 4:3, "expected expression" (the stray `)`); SB4072 at 5:1 |

A `}` that closes nothing keeps SB4072, including one after an error at top
level. z1, `echo ${}` / `}`, reports SB4047 at 1:6 and SB4072 at 2:1. z2,
`x=$(( 1 + ))` / `}` / `echo "$x"`, reports SB4020 at 1:3 and SB4072 at 2:1.

Every row this append adds (cs1, cs2, ds1, k1, k3, k4, z1, z2) was run on
the current tree and on 8e28c61, in both backends; only cs1, cs2 and ds1
differ between the two.

## A second shape: an error before the block opens (F1+F4, 2026-10-27)

The error need not be inside the block. When it comes on the line that opens
one, before its `{`, the statement unwinds with the `{` still ahead, `recover`
skips the `{` with the rest of the line, and the block's own `}` is left to
the top level:

| Id | Program | First diagnostic | SB4072 at | On 8e28c61 |
|---|---|---|---|---|
| h1 | `if $(( 1 + )) {` / `  echo a` / `}` | SB4020 at 1:4 | 3:1 | the same |
| h3 | `while $(( 1 + )) {` / `  break` / `}` | SB4020 at 1:7 | 3:1 | the same |
| c13 | `if { echo a; }; then echo hi; fi` (cov.13) | SB4027 at 1:4 | 1:14 | SB4027 at 1:1, then the same |
| c22 | `if /bin/true {` / `  echo a` / `} elif {` / `  echo b` / `}` (cnd.22) | SB4027 at 3:8 | 5:1 | SB4027 at 1:1, then the same |
| c24 | `echo x` / `if {` / `  echo b` / `}` (cnd.24) | SB4027 at 2:4 | 4:1 | SB4027 at 2:1, then the same |
| m4 | `if /bin/true {` / `  /bin/echo a` / `}` / `else {` / `  /bin/echo b` / `}` (skw.20) | SB4072 at 4:1, the `else` | 6:1 | SB5011 at 4:1 alone |
| r7 | m4 with `elif /bin/false {` on line 4 | SB4072 at 4:1, the `elif` | 6:1 | SB5011 at 4:1 alone |
| r8 | `if … } elif … } else { … } else { … }`, the second `else` at 7:3 | SB4072 at 7:3 | 9:1 | SB5011 at 7:3 alone |

The first five are pre-existing; only SB4027's position moved (F1+F4 reports
it at the `{`). cnd.23 is c13's shape on a second line, and diag-elif's p1
and p3 are c22's. m4, r7 and r8 are new: on 8e28c61 a clause keyword at a
statement head was a command name, and its SB5011 was the only diagnostic.
F1+F4 made the keyword SB4072 (skw.5, skw.6, skw.20), and `recover` then
leaves the clause's `}` behind like any other. Every row was run on both
binaries in native mode, and m4, r7 and r8 in C too. At that time,
skw.20 and cnd.22-cnd.24 left this SB4072 unasserted and cited this
task. skw.20's contract now changes under DD68, as noted above.

## A third cohort: binding boundaries (journal 754)

`q-statement-form-residuals` made a binding list end at `;` or a newline
(SB4085, a binding needs a separator). Its errors unwind like any other parse
error, so inside a block they cascade:

| Id | Program | First diagnostic | SB4072 at | On 3b08f937 |
|---|---|---|---|---|
| b1 | `fn f {` / `  a=1 b` / `  echo "$a$b"` / `}` / `f` | SB4085 at 2:7 | 4:1 | SB5011 at 2:7 alone, "command 'b' not found" |
| b2 | `fn f {` / `  a= x` / `  echo "$a"` / `}` / `f` | SB4085 at 2:6 | 4:1 | compiled, reading `a= x` as `a=x` |
| b3 | `fn f {` / `  a=1 b=2 /bin/echo hi` / `}` / `f` | SB4085 at 2:11 | 3:1 | SB5050 at 2:3 and 2:7, dead `a` and `b` |
| b4 | `fn f {` / `  str a=1 "$b"` / `  echo "$a"` / `}` / `f` | SB4085 at 2:11 | 4:1 | SB4014 at 2:3, then the same |
| b5 | `if /bin/true {` / `  a=1 b` / `}` | SB4085 at 2:7 | 3:1 | SB5011 at 2:7 alone |

Run on both binaries in native mode; the parser is shared by both backends.
b4 was already a cascade; the others are new to this task's cohort.

## Fix

Recommendation (made during D1, not yet ruled): when the parser recovers
from an error inside a block, it should resume inside that block, so the
block's `}` still closes it. Only a `}` that closes nothing should get
SB4072.

Two ways to do it:

- (a) Recover inside the block. `parse_body_until` records a statement's
  error instead of returning it, then skips (counting braces, so a nested
  block's `}` is not taken for its own) to the next terminator or to its own
  `}`, and carries on. The block still closes, and later errors in it are
  still found (k3's `)`). The recorded errors need somewhere to go: a sink
  threaded through every function that parses a block, or one kept on the
  `Scanner`, as its fatal already is (`scanner_fatal`, read at 147).
- (b) Brace-aware `recover`. After an error, skip to the end of the
  statement it unwound out of, counting braces and including any `else` arm
  (k4), so none of its `}` is left over. Smaller, but it skips the rest of
  the statement, so k3's second error goes unreported until the first is
  fixed.

The recommendation above is (a). With either, k1 and v1 must give the same
diagnostics: whether a `;` comes before the `}` must stop mattering.

F1+F4 adds a third option, and the second shape changes the recommendation:

- (c) Extend the guard F1+F4 put on stray keywords. `stray_block_keyword`
  (parser.rs:383) reports nothing once `Scanner::has_recovered` is set, so a
  `fi` or `done` that a recovery left behind is not reported a second time
  (skw.29). Giving `}` the same test is a one-line change and silences every
  row in this file, but z1 and z2 would lose their SB4072 until their first
  error is fixed, which the second gate forbids.

(a) cannot reach the second shape: its error comes before the block opens, so
`parse_body_until` never sees it. (b) can, by counting braces from the error
to the end of the statement, provided it starts from the depth at which the
statement began (in the first shape the error is already inside the block).
So the recommendation is now (b), which fixes both shapes and keeps z1 and
z2; (a) can follow it, to report a block's later errors (k3). DG has not
ruled.

Found during the batch-531 port (step D1, while measuring the SB4070 shapes
in the D1 corpus). Filed under DG's rule for the port that questions and
uncovered cases become backlog tasks. Traced during F1+F4 (journal 537),
whose new errors at a `-` (SB4019, SB4014) cascade the same way.

Probes: `files/port-f1f4-probes.tar.gz`, directories `bl/` (cs1, cs2), `bk/`
(ds1), `cz/` (k1, k3, k4, z1, z2, w1), `kw2/` (h1, h3, r7, r8), `kw5/` (m4)
and `sk/` (c13, c22, c24).

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c (native; C identical for v1 and k4): the cascade is
unchanged.
- v1 SB4070 1:19 + SB4072 1:29; w2 SB4020 1:10 + SB4072 1:31.
- cs1 SB4019 1:8 + SB4072 1:15; cs2 SB4014 1:8 + SB4072 1:43.
- k4 SB4020 2:5 + SB4072 at 4:1 and 6:1.
- h1 SB4020 1:4 + SB4072 3:1; c13 SB4027 1:4 + SB4072 1:14; c22 SB4027 3:8 +
  SB4072 5:1.
- r8 SB4072 7:3 + SB4072 9:1; k1 gives SB4070 alone; z1/z2 keep their correct
  SB4072.

Gate 5's coordination is complete: q-clause-on-next-line is done (journal 682;
clausenl.1-.7), skw.20 is retired, and m4/r7 now compile and run in both
backends (DD68), which is not evidence for this fix. The cause is intact at
new lines: parse_body_until (parser.rs:558) still returns the first error via
`?`; parse_top_level_item is at 205; recover (240) still skips to the next
newline or `;`; stray_block_keyword (382) keeps its has_recovered guard;
unrecognized_operator_diag is at 4246.

FLAG for DG (deferred by DG, below): the recovery approach is unruled: (b)
brace-aware recovery from the statement's starting depth (the
recommendation; it fixes both shapes and keeps z1/z2), with (a) in-block
recovery as a follow-up to report k3's later errors; (a) alone; or (c) the
one-line has_recovered guard on `}`, which gate 2 forbids.

## Note, 2026-12-15 (journal 721)

DD#122 rule 5's new parser refusal, SB4077, is another instance of the What
shape. pread.44 calls `fn h`, whose body pipes into a `while readline a`
loop with a redirected `readline b < pread-in` inside. It reports SB4077 at
3:5, then SB4072 at 6:1, `fn h`'s closing brace. The same loop at top level
reports SB4077 alone. pread.44 asserts only SB4077's text; it can also assert
that SB4072 is absent once gate 1 holds, beside v1, w2 and cs1 in gate 3.

## Note, 2026-12-20 (DD#141 parameter lists, branch `dd141-named-parameters`)

DD#141's parameter-list refusals are more instances of the second shape: the
error comes before the body's `{`. Each malformed list reports its own
diagnostic and then SB4072 at the body's `}`. For example, `fn f(int a, b) {
echo hi; }` gives SB4080 at 1:13, then SB4072 at 1:27. Base gave the same
SB4072 after its generic SB4014 "expected ')' after '('", so the cascade
itself is not new. The parameter lists add one more symptom. When `recover`
stops inside the list, the leftover `)` adds SB4014 "expected expression"
before the SB4072:

| Id | Program | Diagnostics |
|---|---|---|
| p1 | `fn f(a,` / `b) { echo hi; }` | SB4080 1:5; SB4014 2:2; SB4072 2:15 |
| p2 | `fn f(a # c` / `) { echo hi; }` | SB4080 1:5; SB4014 2:1; SB4072 2:14 |
| p3 | `fn f(` / `) { echo hi; }` | SB4080 1:5; SB4014 2:1; SB4072 2:14 |
| p4 | `fn f(;) { echo hi; }` | SB4080 1:6; SB4014 1:7; SB4072 1:20 |

Base compiled p3 and p4 as empty lists. Rejecting them is a DD#141 choice
reported to DG; this note records only the recovery. Fix (b) has to skip the
rest of the parameter list as well as the body. Otherwise p1-p4 keep their
SB4014.

## Arithmetic call refusals, journal 728 (2026-12-20)

DD58 rule 9's strict call grammar adds parse errors inside `$(( ))`: SB4020
for an argument that is not one value, and SB4045 for an operand of `len` or
`strlen` that is not one word. Inside a block they cascade the way w2 does:

| Id | Program | Diagnostics |
|---|---|---|
| a1 | `fn g -> int { return 1; }` / `fn f { x=$(( (g - 1) )); echo $x; }` / `f` | SB4020 2:10; SB4072 2:35 |
| a2 | `fn g -> int { return 1; }` / `x=$(( (g - 1) )); echo $x` | SB4020 2:3 alone |
| a3 | `fn f { x=$(( (strlen +x) )); echo $x; }` / `f` | SB4045 1:10; SB4072 1:39 |
| a4 | `fn f { x=$(( (strlen (x)) )); echo $x; }` / `f` | SB4045 1:10 alone |

a2 is a1's statement at top level. a4 does not cascade because its SB4045 is
not a parse error: the parser takes `(x)` as an argument, and validation
(`arith_operand_shape_complaint`) refuses it after the whole program has
parsed. Neither fix option needs anything new for these rows.

On the base of journal 728 (3b0c0deb), a1 and a2 compiled, reading `(g - 1)`
as `g() - 1`, and a3 and a4 each reported SB4045 at 1:10 alone. a3 is the
row that got worse: validation used to refuse `(strlen +x)`, the parser
now does, so the cascade's false SB4072 joins it.

## DG's ruling (2026-12-23): deferred

> false SB4072 - defer

DG deferred choosing the recovery approach. The bug stays open, with options
(a)-(c) and the recommendation above unchanged, until he takes it up
([journal 733](../journal/733-the-stale-copy-was-mine.md)).

## Backtick refusals, journal 740 (2026-12-26)

Journal 740 moved the backtick refusal (SB5076) from validation into the
parser, as journal 728 did for a3, so it now unwinds like any parse error:

| Id | Program | Diagnostics | On 31b5eba0 |
|---|---|---|---|
| b1 | `fn f { /bin/echo `x`; }` / `f` | SB5076 1:18; SB4072 1:23 | SB5076 1:18 alone |
| b2 | `fn f { /bin/echo `x` }` / `f` | SB5076 1:18 alone | same |
| b3 | `{ `x`; }` | SB5076 1:3; SB4072 1:8 | SB5076 1:3 alone |
| b4 | `fn f { /bin/echo `a` `b`; /bin/echo ok; }` / `f` | SB5076 1:18; SB4072 1:41 | SB5076 1:18 and 1:22 |
| b5 | `if /bin/true { /bin/echo `x`; } else { /bin/echo y; }` | SB5076 1:26; SB4072 1:31 and 1:53 | SB5076 1:26 alone |

b2 does not cascade because nothing separates the error from its `}`;
handler128.18's program has that shape. As I read fix options (a)-(c), each
removes the SB4072s in b1 and b3-b5 (b5 is k4's `else` shape). None brings
back b4's second backtick, because under each one an error still ends its
statement.

## DD143, 2026-12-29

SB4083 (a status slot holds one producer; journal 750) is the second shape:
the header is refused before its block opens. slot.13's program (cf.n22's),
`for i in 1 2 {` / `  while break {` / `    echo "in $i"` / `  }` /
`  echo "after while $i"` / `}` / `echo done`, reports SB4083 at 2:9, then
SB4072 at 4:3 and 6:1. slot.13 asserts only the SB4083.

## SB4084, 2026-12-30

SB4084 (a discarded status consumed; journal 752) refuses a header in the
same way, so it cascades like SB4083 in one-line and multi-line bodies:

| Id | Program | Diagnostics |
|---|---|---|
| i2 | `str x=a` / `if - /bin/false { echo y; echo z }` / `echo $x` | SB4084 2:4; SB4072 2:34 |
| w6 | `str x=a` / `while - /bin/false && /bin/true { echo y; break }` / `echo $x` | SB4084 2:7; SB4072 2:49 |

The new SB4084 specs assert their code and position, not the absence of
SB4072.

## SB4086, 2027-01-01 (journal 757)

SB4086 (redundant `exec` before a job) ends its statement as the errors
above do, so it cascades when a separator follows it inside a block:

| Id | Program | Diagnostics |
|---|---|---|
| d1 | `fn f {` / `    exec /bin/echo hi &` / `}` / `f` | SB4086 2:5; SB4072 3:1 |
| d2 | `if /bin/true {` / `    exec /bin/echo hi &` / `}` | SB4086 2:5; SB4072 3:1 |
| d3 | `fn f { exec /bin/echo hi &; /bin/true }` / `f` | SB4086 1:8; SB4072 1:39 |
| d4 | `fn f { exec /bin/echo hi & }` / `f` | SB4086 1:8 alone |
| d5 | `fn f { exec /bin/echo hi & /bin/true }` / `f` | SB4086 1:8 alone |

55.218 uses only one-line bodies like d4 and asserts exactly one error;
its comment names this task for the multi-line form.
