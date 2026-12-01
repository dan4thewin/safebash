title: "Named NUL and fixed-width cstring escapes"
date: 2026-12-01

# Named NUL and fixed-width cstring escapes

DG proposed `\@` for NUL and a quote-free spelling for one cstring escape,
then clarified that numeric escapes must keep their quotes. DG authorized
implementation and the corresponding DD updates. The AI implements that
choice on `cstring-short-escapes`, based on `dc432e03`; the completed ARM
branch, unattended branch and main are not advanced.

## One escape table, two spellings

`$'\@'` and `$\@` now produce one counted NUL content byte. The short form
consumes exactly dollar, backslash and one recognized designator:
`@ n t r a b e E f v \ ' "`. It works in ordinary words and double quotes,
and adjacent text concatenates: `$\nfoo` means newline followed by `foo`.
Decoded quotes and backslashes are data, never new syntax. Plain
single-quoted `'$\n'` and double-quoted `"\n"` retain their literal meanings.

Numeric `$\x2f`, `$\u00e9` and `$\U0001F600` refuse with SB4063 and
specific shorthand guidance; their quoted equivalents remain legal.
Unknown, octal and incomplete shorthand refuse too. Full cstrings retain
their existing unknown-escape, ASCII-byte and Unicode-scalar rules.
`\0` remains rejected, and `\x00` remains another NUL spelling.
Literal-only defaults and abort messages acquire no interpolation.

The lexer uses its existing `AnsiCQuoted` token and one `simple_escape`
table for both forms. `consume_cstring` chooses the extent, while the
existing fatal channel carries malformed shorthand through nested scanning.
Capture collectors recognize both forms. Subscript and sed collectors
share a fixed-width extent helper so `$\'` and `$\"` cannot accidentally
open or close surrounding syntax. There is no new IR/runtime representation,
character type, NUL exemption or backend-specific decoder.

[DD115](../decisions/DD115-ansi-c-escape-set.md) owns the escape set and
fixed-width contract. [DD64](../decisions/DD64-no-shell-backslash.md) now
consistently describes both cstring forms without reviving shell-level
backslash escaping. Their current-rule openings and explanatory bodies
agree; the older numeric-escape decision remains historical.

## Preserve Bash input at the conversion boundary

The new spellings reserve text that previously had different literal
meanings. `sash-convert` therefore normalizes collisions before its ordinary
CST walk. Full Bash `$'\@'` becomes a literal backslash plus `@`, respecting
odd/even slash parity. Bare and double-quoted dollar/backslash sequences
become explicit long cstrings carrying their original bytes; Bash's two
quoting contexts retain their different backslash rules.

Doing this only during the ordinary walk is too late: stock tree-sitter
can misparse bare `$\n` and absorb a following dollar into an expansion.
The existing parse/repair loop now normalizes these leaf spans and reparses
before applying the usual conversions. The normalization is idempotent and
retains physical line counts.

A coupled continuation regression was caught before the full gate:

```bash
printf '%s|' $\
 marker
```

The original converter/compiler pair runs this and prints `$|marker|`.
The first draft left it unchanged, and the new compiler correctly rejected
the incomplete shorthand. Tree-sitter incorrectly calls `marker` the
continued dollar's variable name despite the intervening space. An initial
empty-name heuristic consequently did not repair the case.

The final repair reads the actual source boundary, not that erroneous CST
classification. It encodes only the literal dollar and leaves the physical
continuation in place. The same mechanism preserves the literal dollar
before a closing double quote. Extended `57.198` pins these cases alongside
an adjacent real variable expansion, in both generated backends.

Actual variable expansions split immediately after the dollar are a separate
pre-existing converter gap. The original converter passes `"$\<newline>x"`
and `$\<newline>x` through; the original compiler then rejects the controlled
program with SB5050 because it sees no read of `x`. That is demonstrated
refusal, not evidence of an old runtime miscompile. The bounded owner
[bug-convert-line-continued-dollar-expansions](../tasks/bug-convert-line-continued-dollar-expansions.md)
records the remaining repair and its source-line/negative-control obligations.
This change does not turn those expansions into literal dollars or extend
native shorthand across newlines.

## Regression evidence

Fourteen dual-mode checks, `misc.sh` `esc.21`-`esc.34`, cover counted NUL
data and its argv refusal, every named designator, quoting/concatenation,
capture/subscript/sed boundaries and distinguishing shorthand diagnostics.
All fourteen fail on the frozen original compiler in each mode; no older
misc check fails. The positive misc runs have 139 passing native checks
and 129 passing C checks plus the ten existing C skips.

Five native-registered converter checks, `57.194`-`57.198`, each execute
their converted programs in native and C modes. All 253 converter checks
pass. The frozen original converter paired with the new compiler fails
exactly those five, including the final extended continuation case; the
other 248 checks pass.

Four serial final-tree reversions independently establish the boundary
mechanisms:

| Reversion | Exactly failing checks |
|---|---|
| Recognize only quoted cstrings in the DQ capture collector | `esc.25`, both modes |
| Disable short-cstring skipping in the subscript collector | `esc.26`, both modes |
| Restore byte-at-a-time sed payload scanning | `esc.27`, both modes |
| Require both quoted and word-boundary flags for a continued dollar | `57.198`, executing both backends |

Every reversion is restored. The source/compiler/converter/runtime/lockfile
manifest matches the positive snapshot after restoration and after the
ordinary gate. No new Rust unit harness or coverage run was needed.

## Accepted gate

The prediction was fourteen dual-mode specs plus five converter registrations:
`NEW=33 FLIPS=0 RETIRED=0 TOTAL=13636`. The first full gate passes:

| Measure | Result |
|---|---|
| Recorded sweep | rowids `7800770`-`7814405` |
| Native / C | 6947 / 6689 |
| Passing / existing skips / failing | 13623 / 13 / 0 |
| First-ever IDs / flips / retirements | 33 / 0 / 0 |
| Ghosts / plan mismatches | 0 / 0 |
| Historical liveness control | 246 |
| Rust tests, compiler / converter / expansion | 240 / 27 / 20 |
| Sweep / complete gate elapsed | 375s / 394s |

The 33 first-ever IDs are exactly the intended set. Independent comparison
against rows strictly before `7800770` preserves all 13603 prior statuses.
Formatting, Clippy, static spec checks and touched-function complexity
measurements pass. The gate regenerates status's managed block from this
accepted sweep.

Evidence is retained in the session's `files/cstring-short-escapes-20261201/`:
frozen original tools, focused and before-control TSVs, all four reversion
results, the literal-continuation before-pair/CST evidence, the positive
identity manifest and `gate.log`. The earlier pre-continuation manifest
remains separately named rather than being presented as the final source.
Runtime, dependencies and both local lockfiles are unchanged. QEMU remains
stopped; this syntax change does not rerun or reopen the completed ARM matrix.

## Main adoption, 2026-12-01

DG requested "bring all to main". Main was fast-forwarded from
`4e5090c9b62a0b7f96454883c69592abd6d4ff07` through
`da7edfa236276504feed8592acacfdd5398a2f4a`: thirteen commits covering the
unattended backlog batch, AArch64 Linux roadmap and complete host/target
matrix, and the cstring work above. No merge commit or history rewrite was
needed. The three feature branches remain at their published tips:
`unattended-backlog-20261128` at `cb9b0c16`, `aarch64-linux-cross` at
`dc432e03`, and `cstring-short-escapes` at `da7edfa2`.

The AI reconciled the current status to reflect DG's adoption. This adds
no source or language change, and does not implement the independently
deferred owners. The accepted implementation evidence remains applicable;
there is no new spec sweep or coverage measurement. Both detached reference
worktrees and unrelated `notes/dat` are preserved.
