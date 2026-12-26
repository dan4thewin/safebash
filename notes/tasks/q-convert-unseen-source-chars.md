title: "sash-convert copies characters that sash's SB4081 refuses"
status: done
outcome: decided
kind: question
component: [sash-convert]
priority: P3
depends: []
gates:
  - "DG decides what sash-convert does with a character DD#142 refuses"
  - "sash-convert follows the ruling, and convert.sh pins a CRLF input and a raw control in a string"

# sash-convert copies characters that sash's SB4081 refuses

## Decided, journal 740: option A

DG accepted the recommendation: *"OK to recommendations"*. The converter
copies what it is given, and sash refuses the result with SB4081, which
names the character. Nothing in `sash-convert` changed. `convert.sh`
57.262-263 pin the gates' two cases: a CRLF input and an ESC inside a
string each convert with status 0 and the byte intact, and sash refuses
each result. DD#142's Consequences record the ruling. The analysis below is
kept as found.

## As found

DD#142 (journal 739) refuses raw control, invisible and line-separator
characters anywhere in sash source. `sash-convert` copies them from its bash
input unchanged. Measured 2026-12-26: a bash file holding `echo hi`, CR, LF
and then `echo "a`, ESC, `b"` converts with status 0, both bytes intact, and
sash refuses the result: `1:8: error [SB4081] the source holds U+000D, a
control character (a carriage return) — a line ends in LF alone; save the
file with LF line endings`.

Nothing is silent, so this is a question rather than a bug, as I read it:
the refusal names the character, and its advice applies to the bash file
too. Bash keeps a CR as part of the word, so a CRLF script mostly fails
there as well: `then` and `fi` followed by a CR are not keywords, so an `if`
never closes ("syntax error: unexpected end of file").

Options:

- **A. Leave it.** The converter copies, and sash refuses with a precise
  message. No work. Recommended, because a converted program should not
  differ from its input in a way the author did not write.
- **B. Escape in strings.** Write a refused character inside a quoted
  string as its `$'…'` escape, which is what bash ran. Characters in
  comments and in code still follow A or C.
- **C. Refuse in the converter.** Report the character against the bash
  file's own line and column, and emit nothing.
