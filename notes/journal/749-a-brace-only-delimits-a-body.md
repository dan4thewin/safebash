title: "A brace only delimits a body"
date: 2026-12-29

# A brace only delimits a body

Change #1 of the thirteen RC blockers (journal 748): `retire-command-groups`.
DG asked what was lost by keeping groups, then ruled:

> proceed with removal, use the else branch mapping

## The rule

```sh
cmd && { a; b }     # exactly: if cmd { a; b }
cmd || { a; b }     # exactly: if cmd { } else { a; b }
```

Every other source `{ … }` is SB4082, a new code: "a `{ … }` group isn't a
sash command — braces only delimit a body (of an `if`, a loop, a function,
or `cmd && { … }` / `cmd || { … }`); …". No existing code meant "this is not
a command". The arithmetic comma group (`(( a, b ))`) is not a source group
and stays.

**Why the else branch.** At the head of the `||` block, `$?` is the
command's own failing status. The earlier `if ! cmd` mapping would have
shown 0 there, the status of the negation. The old binary already printed
the command's own status for `/bin/false || { echo "st=$?" }`, so the else
mapping changes nothing a program could observe. bc.h11 ("st=1") and
55.51–55.54 tell the two mappings apart.

## Where SB4082 fires, and what it advises

The advice names the plainer spelling for where the group stands.

| The group stands | Advice |
|---|---|
| as a statement, in any body | write its commands as ordinary statements |
| under `-` | put the `-` on each command whose failure you mean to discard |
| under `!` | make the commands a function and negate its call |
| as a capture's producer | make the commands a function and capture its call |
| redirected, as a stage, as a list's left operand, under `&` | function + redirect / stage / statements then test the last / background |
| straight after a command's words or redirects | quote the `{` to pass it, or end that statement |
| straight after a binding | end that statement |

A postfix on the shorthand itself (`cmd && { … } >f`, `| c`, `&& c`, `&`)
keeps SB4021–SB4024 (redirect, pipe, list, `&` on a compound). The error
sits at the statement's start and names the shorthand the user wrote. In a
condition the shorthand keeps SB4027 (invalid condition).

### A `{` with nothing before it

`echo a { echo z }` used to parse as `echo a` plus a group. The parser now
notes each `{` that follows a chain with no `;`, newline or operator
between. The total classifier `juxtaposed_after` decides what it followed:

- **words or redirects**: "quote the `{` … or end that statement";
- **a binding**: "end that statement". A binding has no arguments to quote
  the `{` into.
- **a closer** (`}`, `))`, `]]`): nothing. A statement after a closer is a
  statement of its own (`(( a = 1 )) b` already parses), so the group gets
  the ordinary statement advice.

Two supporting changes:
- A `{` now ends a declaration everywhere, not only in a header. The old
  binary read the `{` in `int n=1 { … }` as another name to declare and
  reported SB4014 "expected variable name in declaration".
- `parse_arith_stmt` records where its `))` ended. A mutating
  `(( a = 1 ))` lowers to a plain assignment, which would otherwise read as
  a binding.

**Fork: a scanner flag, not origin text.** A statement's origin carries
line and column but no byte offset, so the parser cannot reread the source
to see what preceded the `{`. The scanner records each juxtaposed `{` as it
passes.

**Fork: `return {` keeps the "quote" advice.** `return { … }` parses as a
command with words, so it gets the words advice. Quoting the `{` then
yields an accurate SB4030 ("return takes an integer"), so the offer is
honest. It is conditional on what the author meant.

**Accepted degradation.** A capture inside double quotes,
`"$( echo a { b } )"`, is re-lexed by a fresh scanner, which loses the
record. That group gets the producer advice instead of the juxtaposition
advice. Both are true; only the unquoted form says "nothing separates".

## User-visible consequences

- `return { … }` used to compile **silently as `return; { … }`**, dropping
  the block. It is now SB4082, pinned by bc.h24.
- The old binary also silently ran `(( a++ )) { … }` and
  `echo a >/dev/null { … }` as two statements.
- `- cmd && { … }` and `- if …` are SB4014 (invalid form). The message
  names ``an `if` (including a `cmd && { … }` / `cmd || { … }` block)``.
  That noun (`IF_NOUN`) is used even for a plain `if`, because the `If`
  built from the shorthand carries no flag. Adding one would change the
  IR/JSON, so I left it.
- `return a && { b }` is SB4014.
- `a && { b } else { c }` is SB4072 (stray block keyword).
- `local fn` / `export fn` with a body are now SB4082 with the
  juxtaposition advice, where they were SB5011 (command not found). This
  reverses DG's 2026-09-30 preference for SB5011 there (spec 18.13). As I
  read it, SB4082 locates the real problem, the `{`, while SB5011 named a
  command `local fn` that does not exist.
- SB4071 (brace glued to a word) no longer offers "put a space before it
  for a block". It says an unquoted `{` only opens a body.
- `- (( a++, b=2 ))` used to be called "a `{ }` group". It now gets DD31's
  arithmetic-statement text.
- `- { … }` is SB4082 at the `{` (dashcmp.9, 2:10). Before, it was SB4014
  at the `-` (dashcmp.5, 2:8).
- A postfix on the shorthand is reported at the statement's start, not at
  the braces: `/bin/true && { echo a } >/dev/null` moved from 1:14 to 1:1.
- **sash-convert:** a default-first `case` used to emit its body as a bare
  group after the dispatch. It now emits the body as plain statements.
  cv713.65/.66 cover it.

Left alone, both pre-existing:
- `int n=1{ echo hi }` is SB4072 at 1:18, because the value absorbs the
  `{`.
- Bare `str` compiles to a no-op. That is change #6's territory.

## Specs

| Gate | Added | Retired | Rows | Rowids |
|---|---|---|---|---|
| 1 | 34 ids | 20 ids | 15724 | 8949300–8965023 |
| 2 | bc.h17–h23 | 71.9 | 15736 | 8965024–8980759 |
| 3 | bc.h24 | — | 15738 | 8980760–8996497 |

All three gates had zero flips, and the unit tests pass 320/34/36
(compiler, converter, expand; the compiler gained capture.rs's ICE test).
After the third gate, the pre-commit hook required a rustfmt reflow and,
for clippy's `large_enum_variant`, boxing `AndOrRight`'s operand. On that
final binary the compiler units and brace, errors, commands and misc
(both modes) re-ran green.
The first gate's ids:

- **Added**: 18.13, acm.13, bc.g11, bc.h1–h16, bng.27, bng.28, cap.100–102,
  cnd.25, cnd.26, csfx.21–24, dashcmp.8, dashcmp.9, p518.32, pf.90.
- **Retired**: 126.31, 18.2, 74.62, bc.g5, bc.g6, bng.22, bng.23, cap.39,
  cap.45, cnd.5, csfx.1, csfx.12, csfx.14, csfx.18, dashcmp.1, dashcmp.5,
  div.19, div.22, p518.31, pf.28.

When only a spec's vehicle changed, it kept its id. When its assertion
changed, it got a fresh id and the old one was retired.

csfx.4–8, 10, 15–17, 19 and 20 had used groups as vehicles for the compound
suffix checks. They now use `if` or `while` vehicles, among them `! if …`,
`- if …` and a negated loop in a header.
div.17, 18, 20, 21 and 23 pass unchanged: attest diversion still works
through the `if` flow. div.19 and div.22 were group-only.

## Controls

- **Old binary**: 31 of the first gate's 34 fresh ids are red, and no
  kept id is. The three green ones are bc.h11–h13, which pin runtime
  behaviour the shorthand preserves. bc.h17–h24 are red too.
- **Negation proxy**: `if ! /bin/false { echo "st=$?" }` prints st=0, while
  the shorthand and the explicit else print st=1.
- **Stubs**: each was built separately and run over every spec file. Each
  turned exactly its predicted ids red. The source was restored after each,
  and the final rebuild is byte-identical to the clean build.

| Stub | Reversion | Red |
|---|---|---|
| A | `ends_in_block` (since replaced by `juxtaposed_after`) always false | bc.h4, bc.h5 |
| B | juxtaposed `{` never noted | 18.13, bc.g11, bc.h6, bc.h24 |
| C | header SB4027 off | cnd.25, cnd.26 |
| D | `&&`/`\|\|` arms swapped | 55.51–54, 55.56, atonce.2, bc.g4, bc.h11–13, dispose.7, div.17, 18, 20, gflow.32, nb.10 |
| E | declaration `{` stop header-only | bc.h21, bc.h22 |
| F | arith-close flag off | bc.h17 |
| G | binding advice → words advice | bc.h20–22 |
| H | group classed as words | bc.h19 |
| I | `[[ ]]` guard off | bc.h18 |
| J | redirected command classed as a closer | bc.h23 |

## Coverage notes

- `juxtaposed_after`'s `Case` arm is cold. Its only carrier is now the
  `[[ … { … } ]]` dispatch, and SB4028 (dispatch is a statement) or SB4022
  refuses every position first. It is a totality arm. It only chooses
  advice wording, so a safe answer exists and it is not an ICE.
- capture.rs's `Braced` arm is now `unreachable!` and has an ICE test.
- sash-trace/src/print.rs keeps a fallback for non-comma groups, which no
  valid program can now produce. I left it unchanged because it belongs to
  a separate component.

## Hand-off to #2

`q-compound-as-condition` will refuse `!` on a compound. The csfx vehicles
above (`! if … &`, `! if … >f`, a negated loop in a header) then collide
with that refusal. #2 must decide which error fires first, and move the
vehicles to unnegated compounds (the csfx.3 / csfx.13 shapes) if the new
refusal wins. parse_negated's comment still calls that task "the open
question"; #2 updates it.

## Notes updated

- DDs:
  - DD55, DD68, DD70 and DD95: the else mapping;
  - DD70: SB4082's advice places;
  - DD71: declarations end at `{`, and 71.9 is retired;
  - DD139: groups removed from the producer list.
- docs/SPEC-outline.md.
- Tasks:
  - retire-command-groups: closed;
  - q-compound-as-condition and q-statement-form-residuals: residual rows
    and coordination;
  - bug-brace-breaks-unquoted-word: the `echo a { … }` residual closed;
  - block-falls-through-blind-to-group and q-suppression-on-user-functions:
    the mapping.
