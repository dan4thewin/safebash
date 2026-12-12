title: "The converter can write a CHECK, MANUAL or hoisted line inside a string or heredoc"
status: done
outcome: pushed
priority: P2
kind: bug
component: [sash-convert]
depends: []
gates:
  - "every program under What converts to one that prints what bash prints, or that fails to compile at the construct its marker names"
  - "no CHECK, MANUAL or hoisted line is written inside a string literal or heredoc body, or below the statement it serves"
  - "a patch that writes more or fewer lines than it replaced does not move any later prefix line"
  - "specs in spec/convert.sh pin p1, p2 and t1 (the silent shapes) and h3 (loud today); each fails on the base binary"

# The converter can write a CHECK, MANUAL or hoisted line inside a string

Fixed on `sash-convert-713`, journal
[713.01](../journal/713.01-source-anchored-converter-guidance.md).
Safe source-byte anchors replace converted-row insertion; nested renders
carry their guidance and after-hints follow complete assignments. Includes
the recorded ATTEST-in-string gap. `cv713.1`-`cv713.16` exercise both
annotation settings and actual native/C execution, alongside the retained
controls. Reversion: 16 red / 290 green; restored: 306 green. Full gate:
14446 identities, 16 new, zero failures/flips/retirements/ghosts.

The final continuation group adds the adjacent-multiline-word boundary:
retreating to a physical line can enter an earlier word. Anchors now repeat
syntax and line lifting until stable. `cv713.51` pins actual native/C output
with both annotation settings; see
[713.05](../journal/713.05-continued-dollar-expansions.md).

Found by journal 699, while probing
[`bug-convert-whitespace-folded-expansions`](bug-convert-whitespace-folded-expansions.md).
Every row below is pre-existing: `7652c548` converts each one byte for byte
the same.

## What

A prefix line is a line the converter writes above a statement:

- a `# CHECK:` hint (SC2086's unquoted variable, an unquoted `$@`);
- a `# MANUAL:` marker;
- a hoisted acquisition, such as `home=$(- getenv HOME); attest home …`.

`convert` (sash-convert/src/convert.rs:235-241) and `splice_patches`
(1210-1218) key each prefix line to the **source row** on which its node
starts. `apply_patches` (4046-4141) then writes it above that row of the
**converted** text. Both halves go wrong.

**1. The node's row can be inside a literal.** When the node sits on a
continuation line of a multi-line string or a heredoc, the prefix line is
written inside the literal.

| Id | Bash | Bash prints | Converted program |
|---|---|---|---|
| p1 | `f() { printf '<%s>' "a⏎b" $@; echo; }; f p q` | `<a⏎b><p><q>` | prints the CHECK text inside the first argument (silent) |
| p2 | `x=1; echo "a⏎b" $x` | `a⏎b 1` | prints `a`, the CHECK text, then `b 1` (silent) |
| p3 | `printf '<%s>' "a⏎b" "$HOME" \| wc -c` | `15` | SB5031: the hoist is string text, so `$home` is assigned nowhere |
| h3 | `echo "a⏎$HOME" \| wc -l` | `2` | SB5031, the same |
| h4 | `echo "a⏎$1" \| wc -l` | `2` | SB5024, SB5031: the hoist of `$1` is string text |
| h1 | `x=y; y=1; echo "a⏎${!x}"` | `a⏎1` | SB4003 at `${!x}`; its MANUAL marker is string text |
| h5 | `f() { printf '<%s>' "a⏎$@"; echo; }; f p q` | `<a⏎p><q>` | SB5045; the MANUAL marker is string text |
| h2 | `cat <<EOF` / `ab` / `$(echo hi)` / `EOF` | `ab⏎hi` | SB5002; the MANUAL marker is a line of the heredoc |

(`⏎` is a newline inside the string.)

**2. Rows are counted in the source and applied to the converted text.**
A patch that writes more lines than it replaced moves every later prefix
line up by the difference. A patch that writes fewer moves them down.

| Id | Bash | Bash prints | Converted program |
|---|---|---|---|
| t1 | `trap "" INT TERM` / `x=1` / `echo "a⏎b"` / `echo $x` | `a⏎b⏎1` | the trap became two `signal` lines, so `echo $x`'s CHECK lands inside `"a⏎b"`: prints the CHECK text (silent) |
| t2 | `trap "" INT TERM` / `echo "a⏎b"` / `echo "$HOME" \| wc -c` | `a⏎b⏎9` (with `HOME=/home/dg`) | SB5031: the `$HOME` hoist lands inside `"a⏎b"` |
| t3 | `[ \` / `  1 = 1 ] && echo y` / `x=1` / `echo $x "a⏎b"` | `y⏎1 a⏎b` | the test folds to one line, so the CHECK lands inside `"a⏎b"`; loud only because the folded test is SB4014 (lc1 in [`bug-convert-output-fails-to-compile`](bug-convert-output-fails-to-compile.md)) |

## Fix

Candidate (not yet designed in detail): emit each prefix line through the
patch pass instead of by row number. Insert it, with its newline, at the
start of the enclosing statement's first line in the source. Then it
travels with the text that patches insert or remove, and a statement's
first line is never inside a literal.

Points to settle while doing it:

- the enclosing statement is the list, pipeline or command that is a
  direct child of a statement sequence (program, body, branch), never a
  pipeline stage or a `&&` operand;
- the backstop in `apply_patches` drops a patch that starts inside an earlier
  patch's span, so a statement inside a node that one patch replaces whole
  (a spliced function body, for instance) must carry its prefix lines through
  the splice;
- a hoist placed at a line start runs before any earlier statement on that
  line. `shift; echo "$1"` and `set -- a b; echo "$1"` show the shape but are
  loud today (SB5011), so no row above depends on it.

## Related

- [`bug-convert-annotate-midline`](bug-convert-annotate-midline.md): its
  `# was:` comments are written after the span rather than above the
  statement. The recommended fix there, a line above the statement, would
  share this one's anchor.
- [`q-capture-hoisting-order`](q-capture-hoisting-order.md) is about the
  compiler's left-to-right order, not this.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: paused, not finished. Journal 701 paused it for
bug-scalar-subscript-capture-scope and
bug-collection-splat-operand-capture-body, both done there, and there has been
no converter commit since 5f98d24c; status.md still says "(in progress)".
Reproduces: p1, p2 and t1 silently print the CHECK text as data; p3/h3/t2
SB5031; h4 SB5024+SB5031; h1 SB4003; h5 SB5045; h2 SB5002; t3 SB4014. The
cited code is current (convert 195-254, splice_patches 1200-1232,
apply_patches 4046-4141).

Scope gap: `# ATTEST:` after-line comments also land inside strings. `x="p`
newline `q$(a[0]=1; echo ${a[0]})"` prints the ATTEST and CHECK lines as
string text in native and C; the task lists only CHECK, MANUAL and hoisted
lines.

The test-capture fault that journal 701:7-10 said would be filed with this
work was never recorded. It is now
bug-convert-test-capture-drops-collection-keyword.
