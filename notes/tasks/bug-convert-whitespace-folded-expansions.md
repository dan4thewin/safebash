title: "The converter skips an expansion whose node absorbed the preceding whitespace"
status: done
priority: P2
kind: bug
depends: []
gates:
  - "[DONE journal 699, spec 57.226] `f2` and `f3` print bash's ` y` and `a y` in both backends"
  - "[DONE journal 699] every other row below converts as its separator-free control does, keeping the separator byte for byte"
  - "[DONE journal 699, stub B] no patch span starts on the folded whitespace: a fix that relaxes only the text test reintroduces journal 289's `\"$1 $1\"` → `\"$a$a\"`"
  - "[DONE journal 699] existing `spec/convert.sh` text and round-trip specs keep their results"
  - "[DONE journal 699, specs 57.226-57.229] round-trip specs (convert, compile, run, compare with bash) cover the backtick and one braced family, and fail before the repair and under its reversion"

# The converter skips an expansion whose node absorbed the preceding whitespace

## Resolution (journal 699)

Done. `own_start` takes a node's start from its opening token (`$`, `${`,
`$(`, a backtick, `$((`, `$[`), whose end is exact; `own_text` reads from
there. Every text test and every patch start in the converter uses them,
including journal 289's simple-expansion case (`expansion_start` is gone).
Of the 40 probe rows, 39 now print what bash prints or fail as their
separator-free control does, in both backends. The 40th,
`[[ " ${n}" -lt 3 ]]`, loses its control's MANUAL marker because
`try_numeric_comparison` splits the test on whitespace. A blank in any
quoted operand does that, with or without the fold (catalogued as `nb1`).
Specs 57.226-57.229 pin the backtick, braced and special, `$\`
escape and `$[ ]` families; each was red on `7652c548`, and the
reversion stubs that put the blank back into the text or the start turned
them red again.

The same probes found three more faults, each filed separately:

- [`bug-convert-dollar-bracket-arithmetic`](bug-convert-dollar-bracket-arithmetic.md)
  (done): `$[ … ]` was left for sash to print as text.
- [`bug-convert-bracket-splat-multiword`](bug-convert-bracket-splat-multiword.md)
  (done): a bracket splat in a list became a one-word join.
- [`bug-convert-prefix-line-misplaced`](bug-convert-prefix-line-misplaced.md)
  (open): a CHECK, MANUAL or hoisted line can land inside a string or
  heredoc, or a line away from the statement it serves.

The bracket-splat work also found a compiler gap:
[`bug-named-splat-not-sole-for-source`](bug-named-splat-not-sole-for-source.md).

Checking the rows against their controls found three loud conversions that
the fold does not cause. They are now rows `nb1`, `ev1` and `aq1` of
[`bug-convert-output-fails-to-compile`](bug-convert-output-fails-to-compile.md).

## Found

Found by [journal 698](../journal/698-sb5055-in-every-scope.md). Every result
below is the same on `89213fc5` and after journal 698; the silent rows are
the same in both backends.

## Cause

Inside a double-quoted string, stock tree-sitter-bash 0.25.1 gives a node
that follows whitespace-only string content a span that starts on the
whitespace. That holds after the opening quote and after another expansion.
`" ${#a[@]}"` parses to an `expansion` spanning ` ${#a[@]}`, and its `${`
token spans ` ${` as well. `command_substitution` and
`arithmetic_expansion` nodes, backtick or `$(…)`, fold the same way. A
non-blank character (`"x ${…}"`) becomes its own `string_content` node and
takes the space, so nothing folds. Inside `$(( ))` nothing folds either,
measured with `$(( 1 + ${n} + $m ))` and `(( x = 2 * ${n} ))`.

[Journal 289](../journal/289-the-separator-that-was-not-there.md) met this
for `simple_expansion`, whose replacement span deleted the separator
(`echo "$1 $1"` → `echo "$a$a"`), and fixed that kind alone with
`expansion_start`. The other kinds still key on the node's text and start in
`sash-convert/src/convert.rs`:

- `convert_expansion` tests `text.starts_with("${")` for every braced family
  it rewrites, and `${!`, `${var@X}` and the `${var-x}` slice (which assumes
  `${` at offset 0) test the same text. A folded node matches none, so the
  expansion passes through unconverted and without its `# MANUAL:` marker.
- `convert_backtick_substitution` tests `text.starts_with('`')`, so a folded
  backtick substitution stays a backtick, which sash prints literally.
- `is_bare_braced_read` tests the same prefix but only matters inside
  arithmetic, where nothing folds.

Every patch in those functions starts at `node.start_byte()`: `replace_node`,
`positional_hoist`, `convert_function_args`, `convert_splat`,
`convert_bracket_splat` and the backtick's own one-byte `$(` patch. The fix
must start them at the real `$` or backtick, as `expansion_start` does.

## Measured

`--no-taint`, both converters, both compilers. A control spells the same
expansion after a non-blank, so it does not fold.

| Id | Program | Bash | Converted result | Control's result |
|---|---|---|---|---|
| `f2` | `` echo " `echo y`" `` | ` y` | **prints `` `echo y` ``** | `g1` `` echo "`echo y`" ``: `y` |
| `f3` | `s=a` / `` echo "$s `echo y`" `` | `a y` | **prints `` a `echo y` ``** | `g4` `` echo "a`echo y`" ``: `ay` |
| `b1` | `a=(x y)` / `echo " ${#a[@]}"` | ` 2` | SB4038 | `c1` `echo "${#a[@]}"`: `2` |
| `b2` | `s=ab` / `echo "$s ${#s}"` | `ab 2` | SB4038 | |
| `b3` | `s=ab` / `echo "${#s}<TAB>${#s}"` | `2<TAB>2` | SB4038; converted `"$(strlen $s)<TAB>${#s}"` | |
| `d5` | `echo " ${1}"` | ` ` | SB5024 | `b5` `echo "x ${1}"`: hoisted, then the placeholder attest aborts without an argument |
| `d26` | `echo "$# ${1}"` | `0 ` | SB5024 | as `b5` |
| `d7` | `f() { echo " ${@}"; }` / `f a b` | ` a b` | SB5045 | `b7` `"x ${@}"`: `x a b` |
| `d25` | `f() { echo "$1 ${@}"; }` / `f a b` | `a a b` | SB5045 | as `b7` |
| `d9` | `echo " ${#}"` | ` 0` | SB4034 | `b9` `"x ${#}"`: `x 0` |
| `d24` | `f() { echo "$1 ${#}"; }` / `f a b` | `a 2` | SB4034 | `c8`: SB5043, catalogued as `sp1` |
| `d10` | `a=(p q)` / `echo " ${a[@]}"` | ` p q` | SB4038 | `b10` `"x ${a[@]}"`: `x p q` |
| `d20` | the same with `${a[*]}` | ` p q` | SB4038 | `b20`: `x p q` |
| `d22` | `a=(p q)` / `s=ab` / `echo "$s ${a[@]}"` | `ab p q` | SB4038 | as `b10` |
| `d13` | `echo " ${v-d}"` | ` d` | SB4034 | `b13` `"x ${v-d}"`: `x d` |
| `d23` | `s=ab` / `echo "$s ${v-d}"` | `ab d` | SB4034 | as `b13` |
| `e1` | `a=(p q)` / `i=1` / `echo " ${a[i]}"` | ` q` | SB4030, `${a[i]}` unconverted | `e1c` `"${a[i]}"`: `${a[$i]}`, then SB4030 for `$i`'s type (catalogued) |
| `e2` | `a=(p q r)` / `i=1` / `echo " ${a[i+1]}"` | ` r` | SB4030, unconverted | |
| `d14` | `x=v` / `v=1` / `echo " ${!x}"` | ` 1` | SB4003, without the MANUAL marker | `b14` `"x ${!x}"`: SB4003 under the marker |

`<TAB>` is a literal tab. Rows without a control have one in the row above.
The `${var@X}` marker shares the `${` test but was not probed: this box's
bash rejects `${x@U}`.

Forms the converter leaves alone are unaffected, because sash reads them as
written: `" ${s}"`, `" ${a[1]}"`, `" ${m[k]}"`, a function's `" ${1}"`, and
`" $(echo x)"`. Unquoted words do not fold (`echo ${#a[@]} ${#a[@]}` prints
`2 2`).

## Related

- [`bug-convert-output-fails-to-compile`](bug-convert-output-fails-to-compile.md):
  cl2's unconverted `${#b[@]}` is this bug; `sp1` and `e1c` are its
  separator-free failures.
