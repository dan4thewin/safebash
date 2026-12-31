title: "BUG: a quoted `/` in a `${v/PATTERN/REPL}` pattern desynchronizes tree-sitter's quoting, and sash-convert silently rewrites string contents"
status: open
priority: P3
kind: bug
component: [sash-convert]
rc: want
depends: []
gates:
  - "q1, q2 and q3 below convert without editing the inside of any single-quoted string, or the statement carries a `# MANUAL:` marker saying it was not understood"
  - "spec/trace.sh's awk programs at lines 193-196 and nb.17's `nb_run` program convert unchanged"
  - "a spec in spec/convert.sh pins q1 and q3"

## What

tree-sitter-bash 0.25 ends a `${v/PATTERN/REPL}` pattern at the first `/`,
even inside quotes. For `${s/'a/b'/x}` it reads the pattern as `'a`, the
replacement as `b`, and pairs the quote after `b` with the next `'` in the
file. Every later single-quoted string is then read inside out, and the `}`
that closes the expansion sits inside a misread string. The dump
(`tsdump`, the tree-sitter dumper used in journal 754):

```
regex "'a"
/ "/"
word "b"
raw_string "'/x}\nf '"
```

A double-quoted pattern (`"a/b"`), an escaped slash (`a\/b`) and a `/` in
the replacement all parse correctly. `$'…'` patterns misparse like `'…'`.

What happens next depends on the rest of the file:

- **Loud.** If nothing restores quote parity, the tree has an ERROR node and
  the statement passes through with `# MANUAL: could not parse …`, as for
  `s=${s/'a/b'/x}⏎f 'X=1 g⏎y'`. That is acceptable.
- **Silent.** If a later odd quote, such as an apostrophe in a comment,
  restores parity, and a `}` lands in misread code, the tree has no ERROR
  node. The converter then treats everything in between as if code and
  string were swapped, and nothing marks it.

## Repros

Each passes `bash -n`, and each tree has no ERROR node.

q1 (journal 754's DD53 coercion puts `/usr/bin/env` inside the string):

```bash
s=${s/'a/b'/x}
f '}
X=1 g'
# it's done
```

Line 3 converts to `/usr/bin/env X=1 g'`.

q2 (tree-sitter reads one command `g` with environment `s=… X=1`, so the
assignment on line 1 becomes `/usr/bin/env s=${s/'a/b'/x}`):

```bash
s=${s/'a/b'/x}
f '} X=1 g'
# it's done
echo ok
```

q3 (base before journal 754 does this too):

```bash
s=${s/'a/b'/x}
f '}
awk '{ print $4 }'
# it's done
```

Both base and current insert `# CHECK: unquoted variable (SC2086) …`
between lines 2 and 3, inside `f`'s argument.

## The real case

spec/trace.sh:179,
`shapes=${shapes/$'exec /bin/echo a\\x20b c\nfork PID'/$'fork …'}`, keeps
tree-sitter inverted until the apostrophe in line 244's comment
("binary's"). In that range:

- Base already rewrote the awk programs at lines 194-196: `print $4` became
  `print $arg4`, and the converter added a
  `arg4=$(- arg 4); attest arg4 …` line, with the same for `$2`.
- Journal 754's coercion adds `/usr/bin/env big="$big$big"` inside nb.17's
  `nb_run '…'` program (line 216).

Neither change is marked. Journal 754 found this in its repo-wide corpus
diff, and the coercion made it visible.

## Fix ideas (not designed)

- Normalize before parsing, as `native_escape_collision` and journal 754's
  statement separators already do. Rewrite a `/` inside a quoted pattern
  to a byte sequence tree-sitter keeps in the pattern, then restore it in
  the output.
- Detect the shape instead: a `regex` node that opens a quote it does not
  close. Mark the statement and everything up to the point where parity is
  restored as `# MANUAL:`, and leave it unconverted.
