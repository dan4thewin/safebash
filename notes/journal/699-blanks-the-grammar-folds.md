title: "Blanks the grammar folds into an expansion"
date: 2026-12-11

# Blanks the grammar folds into an expansion

This is a bug journal 698 found on the way, worked before DG's backlog chain
continues:
[`bug-convert-whitespace-folded-expansions`](../tasks/bug-convert-whitespace-folded-expansions.md).
Its probes found two more converter faults, fixed here too, plus a compiler
gap, two converter faults filed for later and four loud conversions
catalogued.

## The fold

Stock tree-sitter-bash 0.25 starts an expansion inside a double-quoted string
on the blank before it, when that blank follows the opening quote or another
expansion. In `" ${x}"` the `expansion` node spans ` ${x}`. Text such as
`x ` before the expansion prevents the fold. Spaces, tabs and a
backslash-newline all fold, into every family: `$x`, `${…}`, `$(…)`,
backticks, `$((…))`, `$[…]`, a bare `$`, and the ERROR node a nested
subscript yields. Only children of a `string` fold.

The converter read a node's start and text from tree-sitter, which caused
two faults:

- A text test such as "starts with `${`" saw the blank and missed the
  construct, which then passed through unconverted. Braced forms stayed for
  sash to reject (`${#s}` is SB4038, `${#}` SB4034). A backtick
  substitution was silent: `` echo " `echo y`" `` printed the backticks.
- A patch that replaced the node from its start deleted the blank. Journal
  289 had fixed this for `$name` alone (`expansion_start`).

## The fix

`own_start` takes a node's real start from its opening token. The token
folds with the node, but its end is exact, and an anonymous token's kind is
its text, so the start is the token's end less the kind's length. For a node
that did not fold, that is its ordinary start. `own_text` reads from there.

Every text test and every patch start in the converter now uses them,
including journal 289's case, so `expansion_start` is gone.

The probe set has 40 rows. In both backends, 22 now print what bash prints
and 17 fail as a separator-free control of the same form does. The 40th,
`[[ " ${n}" -lt 3 ]]`, fails with its control's SB5019 but without the
control's MANUAL marker. The fold is not the cause: `try_numeric_comparison`
splits the test on whitespace, so any blank inside a quoted operand stops it
being taken for a numeric test. `"$n "` loses the marker the same way
(below).

## `$[ … ]`

The probes included bash's deprecated `$[ … ]` arithmetic, which the
converter had no arm for. Sash reads a `$` that no name, brace or
parenthesis follows as a literal `$`, so `echo $[1+2]` printed `$[1+2]`.
That was silent, in both backends. `convert_dollar_bracket` now replaces
the two delimiters with `$((` and `))`, so what lies between is converted as
any arithmetic is:
[`bug-convert-dollar-bracket-arithmetic`](../tasks/bug-convert-dollar-bracket-arithmetic.md).

As I read DD#67, whether sash itself should reject `$[` is open: its
candidate table lists the form for review, and the ratified table gives no
verdict. I filed it as a question rather than decide it:
[`q-dollar-bracket-literal`](../tasks/q-dollar-bracket-literal.md).

## Bracket splats in a list

The fold also brought `" ${a[@]}"` to `convert_bracket_splat` for the first
time, which exposed how that function chose between `@a` and `$(join a)`. It
asked which command enclosed the splat, and emitted `@a` only for a whole
for-in source. Bash makes one word per element of `"${a[@]}"`, and of an
unquoted `${a[@]}` or `${a[*]}`, in every list. Of 50 probes, 24 converted
silently wrong on `7652c548`, 11 were loud and 15 right. `b=("${a[@]}")`,
bash's ordinary array copy, became a one-element join. `b=(x "${a[@]}" y)`
had three elements. `printf '%s\n' ${a[*]}` printed one line. A splat
spliced into a for-in word kept its quotes and printed `[x @a]`.

`splat_word_context` now climbs from the splat through quotes and
concatenation to its word, and names the list that word belongs to:

- a for-in header, and whether the word is its sole source;
- an array literal, where a `[key]=value` entry counts as one word;
- a command's arguments;
- or a one-word slot.

`convert_bracket_splat` decides from that:

- A quoted `"${a[*]}"` is always `$(join a)`.
- `echo` takes the join (SB5030), and `:` takes either spelling.
- Any other command gets a MANUAL naming the four dispositions (SB5032),
  which now covers an unquoted `${a[*]}` too.
- A whole word that is a sole for-in source or an array element becomes
  `@a`. An unquoted one also gets a CHECK, since bash re-splits and globs
  each element and the splat does neither.
- A splat beside other for-in words gets a MANUAL, since DD#69 makes a
  splat the header's sole source.
- A splat inside a larger word gets a MANUAL, because a join would change
  how many words the list holds.

Every probe now prints what bash prints or fails to compile, except two. One
is `for v in ${a[@]}` over an element with a space, which the CHECK names.
The other is a function's `for v in x "$@"`, which converts to
`for v in x @args`, and sash compiles that (below).
[`bug-convert-bracket-splat-multiword`](../tasks/bug-convert-bracket-splat-multiword.md)
records the rows.

These are decisions I made rather than DG; each is reversible:

- array-literal `@a`;
- the larger-word MANUAL;
- extending SB5032's MANUAL to unquoted `${a[*]}`;
- the CHECK;
- the mixed for-in MANUAL.

## Specs

`spec/convert.sh` `57.226`-`57.235`, native only; each one that compiles
round-trips its output in both backends.

| Id | Form |
|---|---|
| `.226` | a backtick after a folded blank, alone and after an expansion |
| `.227` | braced and special expansions after a folded blank (`${#}`, `${#s}`) |
| `.228` | a bash `$\` escape after a folded blank |
| `.229` | `$[ … ]`, alone, folded, two in one string, and spliced |
| `.230` | array-literal splats, an empty array, and a map entry's join |
| `.231` | a quoted `"${a[*]}"` spliced into a for-in word |
| `.232` | the larger-word MANUAL, folded blank included |
| `.233` | an unquoted `${a[*]}` command argument |
| `.234` | the unquoted-splat CHECK, in a for-in header and an array literal |
| `.235` | the mixed for-in MANUAL |

## Negative control and reversions

`7652c548`'s converter, with the unchanged compiler, turns exactly the ten
new specs red. Six reversion stubs, each rebuilt and run under
`convert.sh`:

| Stub | Red |
|---|---|
| A: `own_text` is the node's text | `.226`, `.227`, `.230`, `.232` |
| B: `own_start` is the node's start | `conv.x2`, `conv.x3b`, `conv.x8`, `conv.x9`, `convpos.1`, `convpos.2`, `.226`-`.230`, `.232` |
| C: every list is a one-word slot | `57.93`, `57.100`, `convsplat.1`, `convsplat.2`, `.230`, `.232`-`.235` |
| D: a keyed entry counts as an element | `.230` |
| E: every for-in word is the sole source | `.235` |
| F: no CHECK | `.234` |

C-F matched my predictions exactly. Three reds in A and B were not
predicted, and all three share one mechanism: a blank folded into a
converted expansion at a site I had not listed.

- `.230`'s echo line `"${#b[@]} ${#c[@]} …"` folds into the `${#c[@]}`
  length conversion.
- In `conv.x8`, `convert_function_args` takes a node longer than two bytes
  for a braced `${#}`, so a folded ` $#` was rewritten and lost its blank.
- In `convpos.2`, the `"$01 $0"` hoist ate the blank. My search for
  candidate sites was too narrow to find it.

After the stubs, `convert.rs` and the binary matched their saved copies
byte for byte, and `convert.sh` passed 290/290 standalone.

## Found on the way

Each is pre-existing: `7652c548` gives the same output.

- **A named splat may be mixed into a for-in header.** DD#69 rule 5 makes a
  named splat the sole, bare source, but `check_for_header_splat` counts only
  `$(argv)` and `$(keys m)` toward SB5027. In `array a=(p q)`,
  `for v in x @a` compiles and prints `[x]`, `[p q]`. `@a @a`, `@a @b`,
  `@a x` and a function's `x @args` also compile, and each runs its splat
  as one joined word. SB5027's message also names `$(argv)` when
  `$(keys m)` fired it. This is next:
  [`bug-named-splat-not-sole-for-source`](../tasks/bug-named-splat-not-sole-for-source.md).
- **A prefix line can land inside a string or heredoc.** CHECK and MANUAL
  hints and hoisted acquisitions are keyed to the source row of their node,
  then written above that row of the converted text.
  - When the node is on a string's continuation line, the line is string
    text. `x=1; echo "a⏎b" $x` prints the CHECK between `a` and `b`.
  - When an earlier patch adds or removes lines, every later prefix moves.
    `trap "" INT TERM` becomes two `signal` lines, so a later
    `echo $x`'s CHECK lands one line up, inside a string.
  - Of eleven rows, three are silent. The other eight fail to compile,
    some because the stray line breaks the program, some at a MANUAL
    construct whose marker is still misplaced.

  [`bug-convert-prefix-line-misplaced`](../tasks/bug-convert-prefix-line-misplaced.md).
- **`$PWD` is read from the environment.** The converter turns bash's
  `$PWD` into `$(- getenv PWD)`, and DD#53 rule 1 means a sash `cd` never
  changes the environment. `cd /tmp; echo "$PWD"` prints the starting
  directory. Bash's `$PWD` is logical and `$(getcwd)` is physical, so I
  have left the choice of target to DG. The path predicate also rejects
  `/`. [`bug-convert-pwd-reads-startup-environment`](../tasks/bug-convert-pwd-reads-startup-environment.md).
- **Four loud conversions**, now rows of
  [`bug-convert-output-fails-to-compile`](../tasks/bug-convert-output-fails-to-compile.md).
  Each converts without a MANUAL marker and fails to compile.
  - `lc1`: a line continuation inside `[ ]` converts to `[[ \ 1 == 1 ]]`,
    which is SB4014.
  - `nb1`: `[[ "$n " -lt 3 ]]` is left as written and is SB5019. Split on
    whitespace, the quoted operand becomes two words, so
    `try_numeric_comparison` does not take it for a numeric test. With no
    blank, `"${n}"` gets the "too complex" marker.
  - `ev1`: `echo "${HOME}"` is left as written and is SB5018. Unbraced
    `$HOME` becomes a `getenv` hoist.
  - `aq1`: `$(( "$x" + 1 ))` keeps its quotes, which bash removes and sash's
    arithmetic rejects as a numeric literal (SB4035).

## Gate

`NEW=10 mk -p 1 gate` passes: rows 7953862-7967915, 14054 checks, 14032
passing and 22 C skips. There are no failures, flips or retirements, and
the ten first-ever ids are `57.226`-`57.235`, as predicted. Its `mk test`
phase passes 309 compiler unit tests and 27 converter and 20 expand tests.
The label `7652c548` is the pre-commit HEAD under which the working-tree
sweep ran.

The commit hook's `cargo fmt --check` then refused one expression in
`convert_dollar_bracket`, and rustfmt reflowed it over three lines. That
change is layout only. The rebuilt converter passes its 27 tests and all
290 of `spec/convert.sh`'s specs.
