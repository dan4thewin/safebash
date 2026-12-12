title: "Converter: line-continued dollar expansions"
status: done
outcome: pushed
priority: P3
kind: bug
component: [sash-convert]
depends: []

# Converter: line-continued dollar expansions

Found while implementing cstring shorthand
([journal 693](../journal/693-cstring-short-escapes.md)). This is a pre-existing
converter gap, not permission to extend native shorthand across a newline.

```bash
x=value
printf "%s|" "$\
x" $\
x "$\
"
```

Bash prints `value|value|$|`. At `dc432e03`, `sash-convert` returns the
source unchanged, without a MANUAL hint; that original compiler then
rejects it with SB5050 because it sees no read of `x`. The Bash CST
retains the continuation inside the `variable_name` node (`\\\nx`).
The converter must preserve the actual expansion, not treat it as a
literal dollar followed by a native cstring shorthand.

The new literal-dollar continuation control in `convert.sh` `57.198`
does not cover this: its dollar precedes a closing quote or word-separating
space after the continuation. Tree-sitter can incorrectly call the next
word a `variable_name` even across that space. Those literal cases are
repaired; the actual-expansion case above remains separate.

Repair the converter's handling of these Bash expansions and preserve
annotation/source-line placement. Cover quoted and unquoted names,
adjacent literal text, multiple continuations, and literal single-quoted
controls. Use fresh spec IDs, actual converted native/C execution and
before/reversion controls. Do not silently broaden native `$\X` or
general shell-backslash syntax.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: the converter still returns the reproducer unchanged
with no MANUAL. The compiler now rejects it with SB4063 (cstring shorthand) at
2:16, not SB5050, as it does variants l2-l4; the trailing `"$` +
backslash-newline becomes `"$'\x24'` + backslash-newline per 57.198.

New silent row lc1, reproduced: `x=value` then `printf "%s|" "$`
backslash-newline `{x}" "$x"` prints `value|value|` in bash. The converter
emits the literal-dollar form `"$'\x24'` backslash-newline `{x}"`, which
compiles and prints `${x}|value|` with rc 0 in native and C. This contradicts
journal 693:83 ("This change does not turn those expansions into literal
dollars"). Whether journal 693's boundary repair (57.198) caused it is
unchecked. The unquoted form is SB4063.

FLAG for DG: a silent miscompile is in scope here; raise from P3 to P2?

## Completed on sash-convert-713

[Journal 713.05](../journal/713.05-continued-dollar-expansions.md) records
the converter-only repair. Continued names and braces remain actual
expansions; literal dollars and single-quoted data keep their meanings.
Normalization retains source newlines, and guidance anchors stay outside
adjacent multiline words. Native cstring/backslash syntax is unchanged.

`cv713.45`-`cv713.56` exercise actual native/C output with both annotation
settings. The before run and rebuilt source reversion each have ten red
and 336 green; restoration has all 346 green, including existing `57.198`.
The full gate passes 14486 identities, twelve new, with zero failures,
flips, retirements or ghosts. Priority stays P3; this repair does not answer
the recorded priority FLAG for DG.
