title: "The reason it gives"
date: 2026-12-26

# The reason it gives

DG, 2026-12-26, on journal 739's noticed items and its two questions:

> fix noticed items, OK to recommendations

This entry implements both.
- **The recommendations.** SB4081 keeps refusing U+2028 and U+2029, now as
  a rule rather than a trial. `sash-convert` keeps copying what it is given
  (option A). Two new specs pin that, and the question is closed.
- **The noticed items.** SB5011 has one advice, the bytecode cache is
  untracked, the doc comment's dashes are repaired, and DD23 rule 10 states
  how a command name is written.
- **Rule 10 was applied unevenly.** Writing it down showed that the parser
  judged a head only when its spelling held a quote character. Other heads
  that were not one bare word got a reason, advice or code that was untrue
  of them. The parser now judges every such head (qhead.34-46).
- **The same family, after the first gate.** A bare word was never judged,
  so `=` and `'='` were two spellings of one name. A name holding `$` was
  never searched for on PATH, so `'$'`, the spelling SB5096 advises, was
  not found. A relative `exec` target was "not found" rather than SB5051.
  All three are fixed (qhead.47-52, relpath.7).
- **The backtick's placeholder.** Judging bare words turned cov.103 red:
  the scanner's placeholder word for a backtick reached the head gate
  before the check that refused it. A backtick is now a token with no text,
  refused where it stands (67.7-67.14).

Eleven choices here are mine, listed below for DG's veto.

## The recommendations

- **U+2028 and U+2029.** DD142 rule 2 no longer calls their refusal a
  trial, and its body records DG's ruling. No code changed.
- **The converter.** `convert.sh` 57.262-263 pin the question's two cases:
  a CRLF bash file and an ESC inside a string each convert with status 0
  and the byte intact, and sash refuses each result with SB4081.
  [The question](../tasks/q-convert-unseen-source-chars.md) is closed as
  `decided`, and DD142's Consequences record the ruling.

## The noticed items

1. **SB5011's advice.** A missing command had two copies of its advice, in
   `validate`'s head check and in `resolve_command`'s backstop. Both now use
   one constant in `resolve.rs`, as does the `exec` target's. A command is
   told to "use an absolute path or a command on PATH, or define it as a
   function". The old text left out PATH, through which most commands
   resolve. An `exec` target, which cannot name a function, keeps "use an
   absolute path or a command on PATH". `cli.sh` sq.24 pins the new text.
2. **The bytecode cache.** `contrib/__pycache__/totality-check.cpython-312.pyc`
   is no longer tracked, and `.gitignore` ignores `__pycache__/`.
3. **The mojibake.** The two em dashes in `parse/expr.rs` are encoded once.
4. **The head-quoting rule** is now DD23 rule 10. An addendum gives its
   history and this entry's finding. `docs/sash.1` states it under COMMAND
   RESOLUTION, and DD14 cites it for `exec`'s target.

## What writing rule 10 found

### Advice that could not parse

A name holding `'` has no bare spelling, so SB5096 told its author to
single-quote it. For `a$\'b` the advice was `'a'b'`, which is not one word:
no single-quoted word can hold `'`. The advice is now the `$'…'` word, with
`'` and `\` escaped (DD115): `$'a\'b'`. qhead.34 pins the message, and
qhead.35 compiles the advice exactly as given and runs it.

### Heads judged only when quoted

Journal 493 made a quote character in the spelling the gate's entry
condition: "this family of rules is about quoting, and an unquoted head is
none of its business". Its purpose was to keep `a-b=1`'s assignment
message, since `a-b=1` is a constant made of bare pieces. DG's ruling there
was to split the diagnostic by constancy.

As I read it, the quote test was a proxy for that purpose, and it misfired
both ways:
- **Unquoted constants reached SB5011's expansion reason.** "a command name
  must be a literal path — a variable or expansion can't be resolved at
  compile time" is untrue of each of these:
  - a `$\X` escape inside a word, such as `ech$\\o` or `$\\x`. The
    shorthand arrived after journal 493 (DD115, 2026-11-12, amended
    2026-12-01), and its heads fell through;
  - a literal `$` (DD64 rule 4), as in `echo$`, or a leading `=`, as in
    `=1`. The parser reads each in pieces;
  - `echo$\n`, whose name holds a newline. That is SB5117 (DD23 rule 8),
    whatever the quoting.
- **A malformed assignment with a quoted value was judged as a head.**
  `9x="y"` and `a-b='x'` hold a quote, so SB5096 told their authors to run
  a command named `'9x=y'`. Their unquoted twin, `a-b=1`, kept the
  assignment message.

The parser now exempts a head that reads as an assignment to a non-name,
whatever its value's quoting, and judges every other head that is not one
bare word. It asks `validate`'s `malformed_assignment_target`, so the two
passes cannot disagree about what reads as an assignment. qhead.20-21, the
controls journal 493 wrote, are green on both binaries. DG's split by
constancy stands: a constant head is SB5096, SB4074 or SB5117, and a head
with a part known only at runtime gets SB5011's expansion message.

### A name ending in a backslash

A backslash at the end of a line continues it, and at the end of the file
it vanishes (DD64 rule 2). So a bare `x\` alone on its line does not name
`x\`. Measured on journal 739's binary, `x\` followed by `echo hi` reads as
the command `xecho`. That was where SB5096's advice led: the quoted `'x\'`
was refused as needing no quotes, with "write `x\`". Only a spelling that
depends on what follows, such as `x\;` or `x\ arg`, named it.

`has_bare_spelling` now says a name ending in `\` has no bare spelling, so
`'x\'` and `$'x\\'` are accepted. That follows its existing bias: a false
"needs quoting" costs a redundant pair of quotes, while a false "bare" can
leave a name with no spelling the rule accepts. The bare `x\;` stayed
accepted until after the first gate, and is now SB5096 (below). qhead.43-44
pin the quoted form, and the lexer's two bare-spelling unit tests gained
the trailing-backslash cases.

### Not a bug

`\ hi` and `/bin/ech\o` name a backslash, not an escape: a backslash
outside a cstring is literal (DD64 rule 1). SB5096's message for a needless
`$\\` now says so: "since a backslash outside `$'…'` is literal".

## Measured

Full diagnostic text, on journal 739's binary and the first gate's. Each
message is quoted from the binary named by its column.

| Head | Was | Now |
|------|-----|-----|
| `ech$\\o hi`, `$\\x hi` | SB5011's expansion reason | SB5096 "is written with an escape but can be written without one — write `ech\o`, since a backslash outside `$'…'` is literal; escape a command name only when it has no bare spelling" |
| `x$\\` | SB5011's expansion reason | SB5096 "has no bare spelling, so it must be one single-quoted word — write `'x\'`; …" |
| `echo$\n` | SB5011's expansion reason | SB5117 "command 'echo\u000A' holds U+000A, a control character …" |
| `echo$`, `=1` | SB5011's expansion reason | SB5096 "has no bare spelling … write `'echo$'`", "write `'=1'`" |
| `a$\'b` | SB5096 "write `'a'b'`" | SB5096 "… and no single-quoted word can hold its `'`, so it must be one `$'…'` word — write `$'a\'b'`" |
| `9x="y"`, `a-b='x'` | SB5096 "write `'9x=y'`" | SB5011 "`9x` is not a valid variable name, so this is neither an assignment nor a runnable command — …" |
| `'x\'`, `$'x\\'` | SB5096 "write `x\`" | accepted |
| `exec echo$`, `exec a-b=1` | SB5096 at 1:6 | unchanged |

Twelve other shapes kept their code, position and verdict: `a[0]`, `ech*`,
`/bin/ech?`, `~/bin/x`, `x{a,b}`, `ec\ho`, `a\ b`, `@a`, `%x`, `-x`, `a:b`,
and `a[0] =~ s/x/y/`. Where the message was SB5011's not-found, only its
advice changed. The last is dg4 of an open
[bug](../tasks/bug-sed-statement-on-element-reports-command-not-found.md),
still SB5011 at 2:1 in both backends; the task quotes the old advice, so it
has a dated note.

## After the first gate

Three more faults in the family turned up after the first gate. Measured on
journal 739's binary and the final one, with programs named `$`, `=` and
`==` on PATH and an executable `t\` named by its absolute path:

| Program | Was | Now |
|---------|-----|-----|
| `= hi`, `== hi`, `…/t\;`, `exec …/t\;` | runs | SB5096 "has no bare spelling, so it must be one single-quoted word — write `'='`", and `'=='`, `'…/t\'` |
| `$ hi` | SB5011 "command '$' not found" | SB5096 "… write `'$'`" |
| `'$' hi`, `exec '$'` | SB5011, not found | runs |
| `exec ./tool` | SB5011 "`exec` target './tool' not found — use an absolute path or a command on PATH" | SB5051 "relative external path './tool' — DD#23 requires an absolute path (starting with '/')", as the head `./tool` already was |

- **A bare word was never judged.** Rule 10 as first written admitted any
  bare word, and the parser judged only heads that are not one. A lone `$`,
  `=` or `==`, or `x\` before a separator, is one bare word whose name has
  no bare spelling. So `=` ran beside `'='`, and once `'x\'` was accepted,
  `x\;` ran beside it. `head_is_judged` now judges such a word, and rule 10
  reads "one bare word if the name has a bare spelling, and otherwise one
  single-quoted or cstring word" (qhead.47-51). qhead.48 compiles SB5096's
  advice for `$` exactly as given and runs it.
- **`'$'` was never searched for.** `validate`'s PATH search skipped any name
  holding `$` ("Don't resolve names with special characters"), and the
  `exec` target's search did the same. By then a literal `$` in a head is a
  constant: the parser has judged its spelling, and an expansion is SB5011.
  So the spelling SB5096 advises was not found while it stood on PATH. Both
  searches now take the name as written (qhead.48 as a command name,
  qhead.52 as an `exec` target). As I read DD23 rules 1 and 9, which
  resolve every external head on PATH in its plain spelling and make no
  exception for `$`, this was a bug rather than a rule.
- **A relative `exec` target was reported not found.** The target's search
  answered "missing" for any name holding `/`, so `./tool` reached the
  not-found message although nothing had looked for it. DD23 rule 2 refuses
  a relative command path with SB5051. Heads and targets now share
  `check_path`, and rule 2 names both (relpath.7). The man page now says a
  relative path is refused; it did not before.

## The backtick's placeholder

Judging bare words turned cov.103 red: `` echo "$(`/bin/echo hi`)" `` lost
its SB5076. For each unquoted backtick, the scanner handed the parser a
placeholder word, `` `backtick` ``, and a check after the parse refused that
literal with SB5076. Whatever judged words first saw the placeholder
instead, and the placeholder is a bare word with no bare spelling. On the
binary that judged bare words and still used it, a lone `` `/bin/echo hi` ``
(now 67.7) was SB5096, which called the placeholder a command name.
Journal 739's binary already showed the leak elsewhere, and its converse:

| Program | Journal 739 | Now |
|---------|-------------|-----|
| `` 'a'`/bin/echo hi` x `` | SB5096 at 1:1, for the command `` a`backtick` `` | SB5076 at 1:4 |
| `` str `x`=1 ``, `` int `x`=1 ``, `` for `x` in a; do /bin/echo; done `` | SB4014, which called the placeholder an invalid name | SB5076 |
| `` [[ `a` ]] && /bin/echo y `` | SB4068 "a bare word is not a test" | SB5076 |
| `` (( `x` + 1 )) `` | SB4035 "invalid numeric literal '`'" | SB5076, with arithmetic advice |
| `` array a=(1 2); /bin/echo ${a[`x`]} `` | SB5076 at 1:26, the `${` | SB5076 at 1:30, the backtick |
| `` array a=(1); a[`i`]=1 `` | SB5076 at 1:14, the `a` | SB5076 at 1:16, the backtick |
| `` '`backtick`' hi `` | SB5076 | SB5011, "command `` '`backtick`' `` not found" |
| `` /bin/echo ${x:-'`backtick`'} `` | SB5076 | prints `` `backtick` `` |

The last two are the converse: the placeholder was text, so a quoted word
could spell it and be refused as a backtick.

A backtick is now a token of its own, `Tok::Backtick`, which carries no
text, so no word can spell it and nothing can read it as one. The parser
refuses it with SB5076 at the backtick wherever it takes a word: in word
parts, name positions and parameter lists. The arithmetic lexer, which
reads its own source text, refuses it at the arithmetic's start, where
SB4035 was. There the word-level advice to use `$(...)` would lead only to
SB4035's refusal of a nested `$( … )`, so the message says "sash has no
backtick command substitution, and a `$( … )` is not an arithmetic operand
either — capture the output into a variable first (a string capture
converts with a disposition, `${s:-0}`), or call an int function as `(f)`
(DD#58)". DD67 now records where the refusal is made. 67.7-67.14 pin a
head, a word at the head, an `exec` target, a declared name, a parameter
list, the arithmetic advice and the two quoted words.

Of 72 probe programs, 25 changed against journal 739's binary. Four of
them show the token's two costs:
- A parse error ends its statement, so only a statement's first backtick
  is reported. For `` /bin/echo `a` `b` `` / `` /bin/echo `c` ``, the first
  line now gives SB5076 at 1:11 alone, where it gave 1:11 and 1:15.
- Inside a `{ … }` block, when a `;` separates the error from the `}`, the
  false SB4072 of
  [bug-parse-error-in-block-cascades-sb4072](../tasks/bug-parse-error-in-block-cascades-sb4072.md)
  follows, as it did for journal 728's new parse errors (row a3 there).
  `` { `x`; } `` gives SB5076 at 1:3 and SB4072 at 1:8, and two function
  bodies do the same. The task's rows b1-b5 record four such programs and a
  control. As I read its fix options, each removes these SB4072s.

Six function headers holding a backtick, such as `` fn `f` { :; } ``,
carry an SB4072 on both binaries. As I read the task, that is its second
shape, an error before the block opens. The other 47 programs recorded the
same result on both binaries. The probe keeps each result's first three
lines, cut at 230 characters.

## Choices for DG's veto

1. **The advice's wording**: "use an absolute path or a command on PATH, or
   define it as a function".
2. **Rule 10's home** is DD23, beside rules 8 and 9 on what a command path
   may be, rather than a new DD.
3. **The needless escape's wording**, quoted in the table above.
4. **Judge every head that is not one bare word**, except a malformed
   assignment, in place of journal 493's quote test.
5. **A lone `$\'`, `$\"` or `$\\` is one cstring word**, so it can name `'`,
   `"` or `\`, which have no bare spelling, as `$'\''` can.
6. **A trailing `\` counts as no bare spelling** everywhere, although `x\;`
   spells one before a separator. So `'x\'` is its one spelling, and the
   bare `x\;` is SB5096 (choice 9).
7. **`9x="y"` and `a-b='x'` get the assignment message**, as `a-b=1` does.
8. **An unquoted head with no bare spelling gets the quoted heads'
   message**, tail included: "double quotes in command position would make
   the name a runtime value, and a concatenation says in pieces what one
   quoted word says whole". `=1` holds no double quote, and its pieces are
   the parser's, not the author's.
9. **A bare word is judged when its name has no bare spelling**, so a lone
   `$`, `=` or `==`, or `x\;`, is SB5096 and is told its quoted spelling.
   `=`, `==` and `x\;` used to run, each a second spelling of its name.
10. **A backtick is a token with no text**, refused where it stands, in
    place of a placeholder word checked after the parse. Its costs are
    above: only a statement's first backtick is reported, and inside a
    block it brings the cascade task's false SB4072 until that task's fix.
11. **The arithmetic wording** for a backtick, which names what works there
    rather than `$(...)`.

## Verification

- **Unit tests.** sash passed 320, as at journal 739: the lexer's two
  bare-spelling tests gained cases, `tok_to_text_rejects_intercepted_tokens`
  gained the backtick, and no test was added. Without `has_bare_spelling`'s
  new backslash arm, both bare-spelling tests are red.
- **Negative controls.**
  - On journal 739's binary, `errors.sh` has qhead.34-46 red, 13 in each
    mode, and qhead.20-21 green on both binaries. `cli.sh` has sq.24 red.
    `convert.sh` has 57.262-263 green, by design, since option A changes
    nothing.
  - On the first gate's binary (`4fff064c`), `errors.sh` has exactly
    qhead.47-52 and relpath.7 red, seven in each mode.
  - On the binary that judged bare words and kept the placeholder
    (`d4e6ce25`), `commands.sh` has exactly 67.7-67.14 red, eight in each
    mode.
- **Standalone runs.** Before the final rebuild, `commands.sh`,
  `coverage.sh`, `terminal.sh`, `var_modifiers.sh`, `wordsplit.sh`,
  `errors.sh`, `exec.sh` and `cli.sh` passed in each mode, and `convert.sh`
  in native mode. The final gate is the evidence for the final binary.
- **The man page** renders without groff warnings. A `\&` keeps groff from
  ending a sentence at `$'...'`.

## Gate

### First gate

`NEW=28 FLIPS=0 RETIRED=0 mk -p 1 gate` passed at rowids 8747208-8762641
on binary `4fff064c`, in 440 s. Its rows record journal 739's commit,
which the uncommitted work sat on. No file under `sash/src` is newer than
that binary, and the three spec files were last written before the sweep
began.

The sweep:
- ran 15434 checks, 7944 native and 7490 C, exactly the plan sums;
- passed 15410. The 24 skips were all C, the same ids as journal 739's;
- recorded 28 first-ever ids, as predicted: qhead.34-46 in each mode, and
  native 57.262-263;
- had no failures, flips, retirements or ghosts. The comparison controls,
  the static checks and the SB census in both directions passed.

The compiler, converter and expand suites passed 320, 34 and 36, and
`sash-getopt` 21 of 21. Historical liveness was 230, as at journal 739's
gate.

### Second gate

`NEW=30 FLIPS=0 RETIRED=0 mk -p 1 gate` passed at rowids 8762642-8778105
on binary `6a8170c8`, in 444 s. Its rows again record journal 739's commit.
No source or spec file changed between that binary's build and its sweep.

The sweep:
- ran 15464 checks, 7959 native and 7505 C, exactly the plan sums;
- passed 15440. The 24 skips were all C, the same ids as the first gate's;
- recorded 30 first-ever ids, as predicted: qhead.47-52, relpath.7 and
  67.7-67.14 in each mode;
- had no failures, flips, retirements or ghosts. The comparison controls,
  the static checks and the SB census in both directions passed.

The compiler, converter and expand suites passed 320, 34 and 36, and
`sash-getopt` 21 of 21. Historical liveness was 230.

### Final gate

The commit hook then caught two leftovers of the backtick's removal, in
checks the gate does not run.
- **Clippy.** With the backtick arm gone, `check_rejected_expr` was a
  `match` with one arm and `_ => {}`. It is now an `if let`, the same test.
- **The complexity gate.** The new backtick branch took
  `arith_bad_literal_error` from cognitive complexity 4 to 5, over the
  gate's threshold of 4.15, three times the mean. The function is now one
  `match` on the literal, which yields the code and the message; at cc 6
  and cog 1, the gate exempts it as a flat dispatcher. Every message string
  is unchanged.

Thirteen programs, which reach each arm of `arith_bad_literal_error`, and
three rejected parameter expansions gave the same full output on
`6a8170c8` and on the rebuilt binary, `c8875299`. SB4035 is raised at more
than one site, so each program's arm was identified by its message.

`NEW=0 FLIPS=0 RETIRED=0 mk -p 1 gate` then passed at rowids
8778106-8793569 on `c8875299`, in 445 s. Its rows again record journal
739's commit, and no source or spec file is newer than that binary. It
ran 15464 checks, as the second gate did, and passed 15440, with the same
24 C skips. It recorded no first-ever ids, failures, flips, retirements or
ghosts. Liveness stayed 230, the unit suites passed 320, 34 and 36, and
`sash-getopt` 21 of 21.

## Not exercised

- **The QEMU/AArch64 gate.** As I read it, nothing here depends on the
  architecture.
- **`sash-trace`.** Its suite was not run; the IR's format is unchanged.

## Noticed

- **A heredoc becomes a word a user can also write.** The scanner turns a
  heredoc into the ordinary word `__HEREDOC__`, as it did a backtick, and
  reads the body as source. So `/bin/echo __HEREDOC__` is SB5002, and a body
  holding an unterminated `'` gives SB4057 in place of SB5002. Filed as
  [bug-heredoc-sentinel-is-a-word](../tasks/bug-heredoc-sentinel-is-a-word.md),
  with a FLAG for DG: (a) `<<` as a scanner fatal, which I recommend, or (b)
  a token of its own, as the backtick now has, which fixes the body only if
  the scanner also learns heredoc rules.
- **A backtick in a `${…}` operand or an `s/…/…/` payload is text.**
  `` ${x:-`b`} `` prints `` `b` ``, and `` x =~ s/a/`b`/ `` turns `abc`
  into `` `b`bc ``. Where bash would run a command, sash prints its source,
  while an unterminated backtick in a brace-less operand is SB5076
  (cov.364). Filed as
  [q-backtick-in-expansion-operand](../tasks/q-backtick-in-expansion-operand.md),
  with a FLAG for DG: (a) SB5076 at the backtick, which I recommend, or (b)
  text everywhere, as now.
- **Two open bugs gained rows.** The cascade task has b1-b5 (above), and
  [bug-sed-expansion-extent](../tasks/bug-sed-expansion-extent.md) has q5,
  q6 and m10, three payloads it misreads, each the same before and after
  this entry.
- **One open bug lost a row.**
  [bug-arith-unknown-byte-numeric-literal-message](../tasks/bug-arith-unknown-byte-numeric-literal-message.md)
  listed a backtick in arithmetic as SB4035, "invalid numeric literal
  '`'". Its note now records the SB5076 that replaced it, which meets its
  first gate for the backtick (67.12). The task's other bytes are
  unchanged.
- **SB5096 calls an `exec` target a "command name".** SB5117 and SB5095 say
  "`exec` target". ex.60-61 have pinned SB5096's wording since journal 739,
  and qhead.45 and qhead.51 now pin it too. The text is true, since the
  target names a command. Aligning it is an offer.
