title: "Bug: a doubled `[[`/`]]` inside an unquoted word is rejected with a diagnostic that names the wrong cause"
status: open
priority: P3
kind: bug
component: [sash]
rc: known
depends: []
gates:
  - "every spelling in the table below is rejected with a message saying that a doubled bracket in a word is read as a `[[ … ]]` delimiter (DD#59) and that quoting keeps it literal"
  - "the glued forms DD#59's addendum admits keep their current behaviour (`if[[ … ]]` and `return[[ … ]]` parse, `[[$x == a]]` runs, `[[a==a]]` keeps SB4069), as do doubles inside a bracket expression such as `^[ab]]$`"
  - "the assignment-then-test lead below is checked; a silent two-statement parse is filed as its own P1"

# Bug: a doubled `[[`/`]]` inside an unquoted word is misdiagnosed

Found 2026-12-12 at 74505000 while rechecking the former manual's regex claims
for DG's regex-docs question ([journal 709](../journal/709-backlog-grooming.md),
addendum). Not investigated past the measurements below.

## The rule is settled; the message is the bug

DD#59's 2026-08-10 addendum makes `[[`/`]]` whitespace-optional: in
`scan_word_chars` (sash/src/parse/lexer.rs), a doubled bracket at subscript
depth 0 ends the word, and the byte dispatcher tokenizes it as the test opener
or closer. The addendum holds this safe because "a doubled bracket only ever
means a `[[ … ]]` delimiter in sash". An unquoted word therefore cannot contain
one, and quoting is the way to write it. I do not read that rejection as in
question here.

What I see as the defect is the diagnostic: none of the spellings below names
the cause. The [`((` analogue](regex-literal-double-paren.md) called this part
"not a design question" and fixed it in journal 294. The
[`}` analogue](bug-brace-breaks-unquoted-word.md) required a rejection "with a
message that says why" (SB4072).

## Measured at 74505000

| source | diagnostic |
|---|---|
| `[[ $x =~ ^x[[]$ ]]` | SB4014 expected ']]' (at the test's `[[`) |
| `[[ $x =~ ^[[:alpha:]]$ ]]` | SB4014 expected ']]' |
| `[[ $x =~ [[:alpha:]] ]]` | SB4014 expected expression |
| `[[ $x =~ ^a]]b$ ]]` | SB4014 expected expression (at the second `]]`) |
| `[[ $x == a[[b ]]` | SB4014 expected ']]' |
| `[[ $x == [[:alpha:]]* ]]` | SB4014 expected expression |
| `[[ $x == a]]b ]]` | SB4014 expected expression |
| `[[ $x =~ ^x[[]$ { … } ]]` (dispatch) | SB4014 expected ']]' |
| `match $x ^x[[]$` | SB4014 expected expression |
| `echo a[[b`, `echo a]]b` | SB4014 expected expression |
| `echo [[ -n x ]]`, `echo ]]` | SB4014 expected expression |
| `x=a[[b` | SB4068 a bare word is not a test … |
| `x=a]]b` | SB4014 expected expression |
| `a=(x[[y)` | SB4014 expected expression |
| `for w in a[[b` | SB4014 expected expression |

The quoted spellings compile: `=~ '^x[[]$'` and `match $x '^x[[]$'` both match
`x[`. A doubled bracket inside an open bracket expression stays in the word:
`^[ab]]$` compiles and matches `a]`, and `^[0-9[:alpha:]]$` compiles (and, the
engine having no POSIX classes, quietly fails to match `a`).

## Where the misdiagnosis arises

- `parts_to_expr` (sash/src/parse/expr.rs) raises "expected expression" when a
  word is owed but the token is `[[` or `]]`, so no part was collected.
- `expect(…, "expected ']]'")` in `parse_test_command` and `parse_dispatch`,
  and `parse_compact_test`'s own "expected ']]'" (sash/src/parse/parser.rs),
  fire when an operand word ended at a glued `[[`.
- After an assignment value, a glued `[[` opens a test, so `x=a[[b` reaches
  SB4068 inside the test parser.

A fix has to keep the legal glued forms, so adjacency alone does not identify
the fault for `[[`; the parser's context does. I see no legal spelling where a
word follows a closing `]]` directly; if that holds, the first `]]` of
`^a]]b$` is a better place to report than the later `]]` where it surfaces
now. Measured 2026-12-12, `parse_word_parts` and `parse_binary_rhs` sit at
cognitive 4, one point under the pre-commit gate's 3× threshold, and
`scan_word_chars` is already over it at 5, so new checks belong in helpers.

## A lead to check first

`x=a[[ -n b ]]` and `x=a [[ -n b ]]` both reached SB5086 ("this test is always
true"), so the parser accepted an assignment followed by a test with no
separator. DD#71's 2026-11-09 rule retires that split: `a=foo bar` requires
`a=foo; bar` or a newline. My probe printed only the first diagnostic, so a
later rejection may exist. If the pair compiles with a non-literal test (for
example `x=a [[ -n $y ]]`), that is a silent misparse and its own P1.

## Related

- [regex-literal-double-paren](regex-literal-double-paren.md): the `((`
  analogue; its Defect 1 fix is the precedent.
- [bug-brace-breaks-unquoted-word](bug-brace-breaks-unquoted-word.md): the
  `{`/`}` analogue (SB4071, SB4072).
- [specification-document](specification-document.md): its regex write-up
  must state the quoting rule for both triggers.
- docs/tour/tour.md, slide "Matching": its list of what to quote in builtin
  arguments (spaces, `(...)`, `{n}`, `|`) omits a doubled bracket. Update it
  with the fix.
- DD59 (addendum 2026-08-10); DD71 (operand words, binding lists).
