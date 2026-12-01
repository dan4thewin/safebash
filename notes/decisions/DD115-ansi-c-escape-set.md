title: "DD#115 — cstring escapes and fixed-width shorthand"
status: accepted

1. `$'…'` literals support the named escapes `\@ \n \t \r \a \b \e \E \f \v`,
   `\\`, `\'` and `\"`; `\x` takes one or two hex digits up to `7f`.
   `\@` names one counted NUL byte, equivalent to `\x00`.
2. `\u` and `\U` take up to four and eight hex digits respectively and
   emit a valid Unicode scalar as UTF-8. Missing digits, surrogates and
   out-of-range values are errors.
3. In `$'…'`, unrecognized nonnumeric escapes retain their backslash
   literally. Literal escape errors must survive nested scanning and re-lexing.
4. The UTF-8 constraint applies to authored literals, not runtime data:
   reads, arguments, environment values and captures remain byte-clean.
5. `$\X` is a fixed-width shorthand for one named escape from clause 1:
   exactly dollar, backslash and one designator. Numeric `\x`, `\u`, `\U`,
   octal, unknown and incomplete shorthand escapes are SB4063.
6. Both forms are ordinary constant strings, including inside double quotes.
   Adjacent text concatenates; decoded characters are not rescanned as syntax.
   Single quotes stay literal, and literal-only dispositions stay literal-only.

---

# DD#115 — cstring escapes and fixed-width shorthand

Decided 2026-09-19 (DG). `$'…'` had no governing decision: the escape
set was whatever the lexer happened to implement, and it diverged from
bash **silently** in five ways. Found by the coverage grind (journal 371)
— `simple_escape` was a near-entirely cold table.

## The problem

| written | bash | sash (before) |
|---|---|---|
| `\xff`, `\x80`, any `\xNN` ≥ 0x80 | that byte | **`ef bf bd`** (U+FFFD) |
| `\0012` | `\001` `2` | `\n` |
| `\0777` | `?` `7` | mangled |
| `\xzz` | literal `\xzz` | a NUL byte |
| `\101`, `\777` | `A`, `0xff` | literal `\101` |
| `\u00e9`, `\U0001F600`, `\cA` | é, 😀, `\001` | literal text |

Every row is silent. The first is the worst, and it contradicts a
**ratified** claim: DD#64 removed every other backslash handler and
designated `$'…'` the universal escape hatch — *"any byte via `\xNN`"*,
*"complete literal-byte control inside an interpolated string"*. That
promise was false for half the byte range.

Root cause of that row: `scan_ansi_c_bytes` carefully accumulates a
`Vec<u8>` — its comment explained exactly why bytes matter — and then
`scan_ansi_c_quoted` did `String::from_utf8_lossy` at the token boundary.
A Rust `String` cannot hold a lone `0xFF`.

Note the inconsistency this created: a raw `0xff` byte **in the source
file** is rejected *loudly* (`stream did not contain valid UTF-8`), while
the sanctioned way to write that same byte corrupted *silently*.

## The model — DD#72, applied to escapes

`$'…'` escapes are **authored constants**, so DD#72's rule governs:
*strictness forces the writer to say exactly what they mean*, and an
archaic bash spelling is a clean diagnostic, never a silent difference.

The parallel is exact. **`\0NNN` is the `010` of the escape world** —
ambiguous octal that sash implemented and got subtly wrong, just as
`16#ff` silently truncated to `16`.

### Accepted

- **named** — `\@` `\n` `\t` `\r` `\a` `\b` `\e` `\E` `\f` `\v` `\\` `\'` `\"`.
  All below 0x80. The 2026-12-01 amendment adds `\@` for NUL.
- **`\xNN`** — one to two hex digits, naming a **byte**. Capped at `\x7f`.
- **`\uHHHH` / `\UHHHHHHHH`** — up to four / eight hex digits, naming a
  **character**, emitted as UTF-8. *New in this DD.*
- **other unrecognized nonnumeric escapes** (`\q`, `\z`) stay literal
  `\<byte>` text in the quoted form. This does not turn an unknown
  shorthand into a valid single-character escape.

### Rejected — SB4063, never silent

- **octal** — `\101`, `\0101`, `\012`, `\777`, **and `\0`**. Dropped bash
  creep; write NUL as `\@`, another byte as `\xNN`, or a character as `\uHHHH`.
- **`\cX`** — archaic control notation. `\cA` is `\x01`.
- **`\xNN` above `\x7f`** — a lone byte above ASCII is not UTF-8 text.
- **a prefix with no digits** — `\x`, `\u`. Same as DD#72 rejecting `0x`.
- **`\uHHHH` that is not a character** — a surrogate (`D800`-`DFFF`) or
  above `10FFFF`. bash encodes these anyway and emits **invalid UTF-8**.

## Why `\xNN` is capped but `\u` is not

They name different things. `\xNN` names a *byte*; a lone byte above
ASCII is not text, and sash strings are UTF-8 text. `\uHHHH` names a
*character*, and its UTF-8 encoding is valid by construction. So the cap
costs nothing that `\u` does not express better — `$'caf\xc3\xa9'`
becomes `$'caf\u00e9'`, which says what it means.

## What this deliberately gives up

**Authoring a lone byte ≥ 0x80 inline.** Ruled YAGNI (DG). The two
affected use cases are binary magic (`\x89PNG`) and deliberately-malformed
UTF-8 test fixtures.

This is narrow because **the runtime is byte-clean** — measured: `read`,
`arg`, `getenv`, `$(…)` capture and external passthrough all carry
`61 ff 62` intact. The UTF-8 constraint binds *only* the source-literal
boundary, so data flowing through a sash program is unaffected. Nothing
that is genuinely *text* is lost either: type it in the UTF-8 source, or
write `\uHHHH`.

If it is ever wanted, the route is a byte-literal IR node used only when a
`$'…'` contains a high byte (~10-15 sites), not `String` → bytes across
all 127 `ExprKind::Literal` sites.

## Amends DD#64

DD#64's *"any byte via `\xNN`"* and *"complete literal-byte control"* are
narrowed to **any ASCII byte, and any character via `\uHHHH`**. The
surrounding argument is untouched: escapes live in the cstring forms
`$'…'` and, since 2026-12-01, `$\X`, including inside `"…"`.
The escape-hatch table in DD#64 still holds — every structural character
it lists (`"` `$` `'` `\`) is ASCII.

## `\0` goes too

`$'\0'` is the octal family's most-used member by far — ten spec sites, all
of them NUL-handling: word-split separators, and the DD#55 argv-NUL abort.
It was not named when this was decided, and it is the one casualty worth
stating plainly.

It still goes. **`\0` *is* the octal escape**, so keeping it would be a
carve-out that contradicts the rule rather than an application of it, and the
carve-out is not even clean: `\0` would be accepted while `\01` — which bash
reads as octal 1 — stayed an error. `\x00` is an exact replacement, verified
to still build the interior NUL and still fire the DD#55 abort.

The general principle, worth keeping: *a popular spelling is not a different
spelling.* Frequency of use is not an argument about meaning.

## Amendment (DG, 2026-12-01): named NUL and one-escape shorthand

DG proposed `\@` for NUL and a quote-free spelling for a single cstring
escape. DG then limited that shorthand to the single-character designators:
numeric escapes must still use the full quoted form.

`\@` is a named escape for one NUL content byte, in either `$'\@'` or
`$\@`. It does not revive `\0` or any octal spelling, and `\x00` remains
valid. The result is a one-byte counted string, not an empty string, a
storage terminator or a new character/integer type. Existing NUL guards at
argv and pathname boundaries are unchanged.

The shorthand has exactly three source characters: `$`, `\`, and one of
`@ n t r a b e E f v \ ' "`. For example:

```sh
str nul=$\@
str newline=$\n
str message="first$\nsecond"
str quotes=$\'$\"
```

`$\nfoo` is a newline followed by literal `foo`. The same rule works in an
ordinary word and inside double quotes; single-quoted `'$\n'` is literal
text, and ordinary `"\n"` still contains a backslash and `n`. Quote and
backslash results are data, not new syntax. Capture, subscript and replacement
collectors must preserve that boundary when they retain source for re-lexing.
DD65's literal-only defaults and abort messages acquire no interpolation.

**No numeric shorthand:** `$\x2f`, `$\u00e9` and `$\U0001F600` are errors.
Write `$'\x2f'`, `$'\u00e9'` and `$'\U0001F600'`. Their existing digit
limits and Unicode/ASCII restrictions are unchanged. `$\q`, `$\0` and
an incomplete `$\` are errors too: the recognized `$\` opener cannot
fall back to literal text or line continuation. These use SB4063 and
identify the shorthand restriction. Full `$'\q'` still preserves `\q`.

This deliberately changes the old literal meanings of `$'\@'` and ordinary
`$\n`-shaped text. Use plain single quotes to preserve that text, or
`$'\\@'` for a literal backslash followed by `@`. `sash-convert` preserves
Bash's literal `\@` and dollar/backslash escape spellings rather than passing
them through with their new native meanings.

The AI implements DG's choice through one named-escape table, shared by
the quoted and short forms; there is no separate runtime representation.

## Breaking (2026-09-19)

Ten `$'\0'` sites were migrated to `$'\x00'` (`collparam.sh`, `commands.sh`,
`var_modifiers.sh`, `wordsplit.sh`) — see above. Two further spec tests
asserted the retired surface and were migrated:
`coverage.sh` `cov.63` (`$'\061\062\063'` → `$'\x31\x32\x33'`) and
`misc.sh` `utf8.8` (`$'caf\xc3\xa9'` → `$'caf\u00e9'`). `utf8.8`'s
underlying guard — a non-ASCII character must emit as UTF-8, two bytes
not four — is unchanged and still enforced.

## Implementation

`lexer.rs`: `consume_cstring` selects the quoted or fixed-width form;
`simple_escape` is their shared named-escape table. For the quoted form,
`consume_ansi_c_escape` dispatches; `take_hex_digits`,
`consume_ansi_c_hex`, `consume_ansi_c_unicode`, `push_utf8`.
`scan_ansi_c_octal` is gone. A rejected escape is recorded in
`Scanner::bad_escape` and reported by `parse` as **SB4063**, mirroring
`unterminated`/`attached_hash` — the escape is resolved in the lexer, so
that is the only channel through which a rejection can surface.

**Addendum (2026-10-24, batch-531 port step F13) — the channel was dropped at every re-lex.** Three
places re-lex a captured substring with a second `Scanner`: a double-quoted
`$(…)`, a subscript index and a sed RE/SUB. All three discarded the
sub-scanner, and its fatals went with it, so a rejection that can only
surface through `parse` did not surface at all. `${x:s/b/$'\101'/}` on
`abc` compiled and printed `a101c`, the escape read as its literal
characters; an unterminated `$(` as the sed pattern printed `babc`; and a
glued `#` inside `"$(echo a;# c)"` (DD#110, SB4058) became a command named
`#`, reported as SB5011. Each re-lex site now ranks its sub-scanner's fatal
above whatever the sub-parse returned, exactly as `parse` does for the whole
program. One limit remains: a sub-parse that fails early stops scanning, so
a fatal later in the same substring is not seen — but an error is still
reported, so nothing compiles that should not.

The body buffer is now valid UTF-8 **by construction**: `\xNN` is ASCII
and `\u` emits a whole character, so no two escapes can combine into one
character any more.

Specs: `misc.sh` `esc.1`-`esc.34`; converter literal preservation is
`convert.sh` `57.194`-`57.198`.

## See also
- DD#72 — numeric literals; the model this follows.
- DD#64 — no shell-level backslash; amended above.
