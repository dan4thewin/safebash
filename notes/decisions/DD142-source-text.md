title: "DD#142 — Source text holds only what a reader can see"
status: accepted
depends: [DD23, DD115]

1. A program's source holds no control character (general category `Cc`)
   but TAB and LF, and no `Default_Ignorable_Code_Point` character, anywhere:
   in code, comments and quoted strings alike. Any other is SB4081.
2. The line and paragraph separators, U+2028 and U+2029, are SB4081 too
   (an extension of item 7 that DG kept; journals 739 and 740). SB4081
   passes any other whitespace, such as NBSP; a command name or executed
   path that holds whitespace other than the space is SB5117 (DD23 rule 8).
3. SB4081 is checked before the source is lexed, for a file and `-c` alike,
   and is the only error reported. It names the first such character by code
   point, at the line and byte column every parse diagnostic uses. Its advice
   gives the `$'…'` escape that puts the character in a string (DD115
   rule 2), except where rule 4 advises how to save the file.
4. A line ends in LF alone, so a carriage return is SB4081, advising LF line
   endings. A byte-order mark that starts the source is SB4081, advising a
   file without one; anywhere else U+FEFF is one more invisible character.
5. The rule governs authored text only. A `$'…'` escape puts any of these
   characters in a string, and runtime data is unaffected (DD115 rule 4).

---

# DD#142 — Source text holds only what a reader can see

Decided 2026-12-26 (DG), as item 7 of the proposals recorded in DD23's
journal 739 addendum: *"B; 1-5,7 yes; 6 no (scope creep)"*. Items 1-4 hold
the paths a program runs to a standard of legibility; item 7 holds the
program's own text to it.

## Why

A program is reviewed as text, so a character its reader cannot see for what
it is lets the text read differently from how it runs:

- a bidirectional override, such as U+202E, reorders what an editor shows
  (the Trojan Source attack, CVE-2021-42574);
- a zero-width space makes two words that look the same differ;
- an escape sequence in a comment can rewrite the terminal that displays it.

Comments and strings are exactly where these hide, so the rule reads them
too. TAB and LF are the two controls a program's text is made of, and every
other character the rule refuses has a `$'…'` escape (DD115), so refusing
the raw character costs only its spelling. The check reads the text before
the lexer does and reports alone, because every later diagnostic would be
about text the reader has not got.

## The line and paragraph separators

U+2028 and U+2029 are whitespace, neither controls nor invisible, so item 7
as approved did not name them. Some editors break the line at one where sash
does not, so the end of a comment can show as a line of code while sash
reads on: `# note`, U+2028, `exit 1` can display as a comment above an
`exit`, but it is one comment. That is the carriage return's hazard, so the
AI refused them with it, under item 7's purpose, and reported the extension
for DG's veto (journal 739). DG kept it: *"OK to recommendations"* (journal
740). Other whitespace, such as NBSP or the typographic spaces, reads as a
space. It is harmless in a comment, a string or an argument, and a command
name holding it is SB5117 (DD23 rule 8).

## Consequences

Measured on the journal 738 binary:

- **A CRLF file is refused.** It used to compile, and a CR reached the
  program as part of a line's last word: `echo hi`, CR, LF printed `hi`
  and a CR.
- **A leading byte-order mark is named.** It was refused already, but as
  whatever the word it joined became: before `echo hi` it was SB5011
  "command 'echo' not found", with an invisible U+FEFF raw in the
  message ahead of `echo`.
- **An emoji sequence is refused raw.** An emoji written with VS16
  (U+FE0F), or joined with ZWJ (U+200D), is refused in strings and comments;
  `$'\uFE0F'` and `$'\u200D'` spell them.
- **Converted text can be refused.** `sash-convert` copies a raw control
  from its bash input, so a CRLF bash file converts to text sash refuses,
  visibly, with SB4081. ~~Whether the converter should write such characters
  as escapes instead is open
  (`notes/tasks/q-convert-unseen-source-chars.md`).~~ DG chose to leave it
  so (option A of that question, journal 740): a converted program should
  not differ from its input in a way the author did not write. `convert.sh`
  57.262-263 pin a CR and an ESC carried through and refused.

Impl: `parse/parser.rs` (`unseen_source_char`, `refused_in_source`, run
first in `parse`), `legible.rs` (the classes, shared with SB5117; its
`Default_Ignorable_Code_Point` table is Unicode 15.0's). The
lexer's sed-payload scanner no longer treats a CR as a line end, since
none reaches it. Specs `errors.sh` srctext.1-8, `convert.sh` 57.262-263.
