title: "Converter: line-continued dollar expansions"
status: open
priority: P3
kind: bug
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
