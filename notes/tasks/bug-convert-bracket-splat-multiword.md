title: "The converter turned a bracket splat in a list into a one-word join"
status: done
priority: P2
kind: bug
depends: []
gates:
  - "[DONE journal 699, spec 57.230] a whole-word splat in an array literal becomes `@a`; a `[key]=` entry's value keeps the join"
  - "[DONE journal 699, specs 57.232-57.233] a splat that bash expands to several words, and that sash cannot spell, gets a MANUAL instead of a join"
  - "[DONE journal 699, spec 57.231] a quoted `\"${a[*]}\"` is one joined word everywhere, never a literal `@a`"
  - "[DONE journal 699, spec 57.234] an unquoted splat that becomes `@a` carries a CHECK that bash re-splits each element"
  - "[DONE journal 699, spec 57.235] a splat beside other words in a for-in list gets a MANUAL (DD#69: a splat is the header's sole source)"

# The converter turned a bracket splat in a list into a one-word join

Found while fixing
[`bug-convert-whitespace-folded-expansions`](bug-convert-whitespace-folded-expansions.md):
the folded `" ${a[@]}"` was the first form to reach this path with a blank
in front of it. Fixed in journal 699.

## What

Bash makes one word per element of `"${a[@]}"`, and of an unquoted
`${a[@]}` or `${a[*]}`, in every list: a for-in header, an array literal, a
command's arguments. Only a quoted `"${a[*]}"` is one joined word. The
converter chose between `@a` and `$(join a)` by the enclosing command. It
emitted `@a` only for a whole for-in source, and joined nearly everything
else. A spliced splat kept its quotes around `@a`, which sash prints as text.

Measured on `7652c548` (HEAD), `--no-taint`, `a=(p q)`:

| Id | Bash | Bash prints | HEAD's conversion prints |
|---|---|---|---|
| `s9` | `b=("${a[@]}"); for v in "${b[@]}"; do echo "[$v]"; done` | `[p]`, `[q]` | `[p q]` |
| `x6` | `b=(x "${a[@]}" y); echo "${#b[@]} ${b[1]} ${b[3]}"` | `4 p y` | `3 p q ` |
| `x2` | `a=(); b=("${a[@]}"); echo "n=${#b[@]}"` | `n=0` | `n=1` |
| `x10` | `b=(${a[*]}); echo "${#b[@]}"` | `2` | `1` |
| `s4` | `printf '%s\n' ${a[*]}` | `p`, `q` | `p q` |
| `s1` | `printf '%s\n' "x ${a[@]}"` | `x p`, `q` | `x p q` |
| `s6` | `for v in "x ${a[@]}"; do echo "[$v]"; done` | `[x p]`, `[q]` | `[x @a]` |
| `s7` | `for v in "x ${a[*]}"; do echo "[$v]"; done` | `[x p q]` | `[x @a]` |
| `x23` | `for v in x "${a[@]}"; do echo "[$v]"; done` | `[x]`, `[p]`, `[q]` | `[x]`, `[p q]` |

`x27`-`x29` (`b+=("${a[@]}")`, `declare -a b=("${a[@]}")`, `b=( "${a[@]}" )`)
and `x7`, `s2`, `s3`, `s8`, `s13`, `s14`, `s16`, `s17`, `x24` and `x32` were
wrong in the same ways. `s9` is bash's ordinary way to copy an array.

## Fix

`splat_word_context` climbs from the splat through quotes and concatenation
to its word, and names the list that word is an element of:

- a for-in header, and whether the word is its only source;
- an array literal, where a `[key]=value` entry counts as a single word;
- a command's arguments;
- or a one-word slot.

`convert_bracket_splat` then decides:

| Context | Whole word | Part of a larger word |
|---|---|---|
| quoted `"${a[*]}"`, anywhere | `$(join a)` | `$(join a)` |
| `echo` arguments (SB5030) | `$(join a)` | `$(join a)` |
| `:` arguments | `@a` | `$(join a)` |
| other command arguments | MANUAL (SB5032), now unquoted `${a[*]}` too | MANUAL |
| sole for-in source, array literal | `@a`, with a CHECK when unquoted | MANUAL |
| for-in source beside other words | MANUAL (DD#69) | MANUAL |
| a one-word slot | `$(join a)` | `$(join a)` |

Each of the 50 probes (the rows above among them) now prints what bash prints
or fails to compile, except two, which stay silent:

- `x3`, `for v in ${a[@]}` with an element `"q r"`. Bash re-splits the
  element and sash does not, which the CHECK says.
- `x31`, a function's `for v in x "$@"`, which converts to
  `for v in x @args`. That is a compiler gap:
  [`bug-named-splat-not-sole-for-source`](bug-named-splat-not-sole-for-source.md).
