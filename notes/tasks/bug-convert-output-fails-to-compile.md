title: "BUG: sash-convert emits programs that fail to compile, without a `# MANUAL:` marker that says why"
status: open
priority: P3
kind: bug
component: [sash-convert]
depends: []
gates:
  - "every row under What converts to a program that compiles and prints what bash prints, or the failing line carries a `# MANUAL:` marker naming the change the user must make"
  - "a `# MANUAL:` marker's reason is true: g01, g04 and x10 today say \"operands too complex for auto-convert\" about one variable, `$?` and `$((n))`"
  - "m9 converts to one statement, not two"
  - "specs in spec/convert.sh pin one row from each group"

## What

A catalogue. Each bash program converts without complaint, and the output
fails to compile. All are pre-existing. HEAD before D1 (bf48bec) gives the
same first error for every row but cf6, where it also wrote
`for ${x:?x is not an integer} in a b` inside a C-style `for` body (SB4014,
then SB4072); D1's `in_arithmetic` boundaries removed that.

**Int typing.** Bash treats the variable as an integer; the conversion leaves
it a string.

| Id | Bash | Converted | First error |
|---|---|---|---|
| c1 | `declare -i i=3` / … `i=i-1` in a `while` | `int i=3` / … `i=i-1` | SB4030 "cannot assign string value to int variable `i`" |
| x11 | `f() { local -i x=$1; [[ $x == 1 ]] && echo one; }` / `f 1` | `int x=$1` | SB4030 "cannot assign string value to int variable `x`" |
| m1 | `count=0` / `count=$((count+1))` | `count=$((${count:?count is not an integer}+1))` | SB4030 "cannot assign int value to string variable `count`" |
| p6 | `k=0` / `(( k++ ))` | unchanged | SB4030, the same for `k` |
| x04 | `declare -a a` / `let a[1]=5` | `array a` / `(( a[1]=5 ))` | SB4030, the same for `a` |
| s12 | `declare -a a=(0)` / `let "a[0] += 4"` | `array a=(0)` / `(( a[0] += 4 ))` | SB4030 twice, then "string cell `a[…]` in arithmetic" |
| g05 | `x=2; y=$(( -x ))` | unchanged | SB4030 "bare string `x` in arithmetic" |
| cl8 | `i=1; a[i]=x; echo "${a[1]}"` | `i=1; array a; a[i]=x; …` | SB4030 "non-integer index on indexed array 'a'" |
| e1c | `a=(p q); i=1; echo "${a[i]}"` | `array a=(p q); i=1; echo "${a[$i]}"` | SB4030 "non-integer index on indexed array 'a' — `$i` is not int-typed" |
| cl10 | `for i in a b; do :; done; for ((i=0;i<2;i++)); do :; done; echo "$i"` | unchanged | SB4030 "cannot assign int value to string variable `i`" |

g05 is the odd one: m5's `m=$(( n * 2 ))` gets its `${n:?…}`, but an operand
after a unary `-` does not. e1c is cl8's read, found by
[journal 698](../journal/698-sb5055-in-every-scope.md) with the same result on
`89213fc5`.

**Numeric test operators.** sash compares numbers in `(( ))`; `-eq` and its
kin in `[[ ]]` are SB5019.

| Id | Bash | Converted | First error |
|---|---|---|---|
| k2 | `if [[ $# -eq 0 ]]; then echo none; fi` | `if [[ $(( (argc) - 1 )) -eq 0 ]]; …` | SB5019 "'-eq' is a numeric operator" |
| k3 | `if [ $# -eq 0 ]; …` | the same | SB5019 |
| g06 | `declare -i n=3` / `[[ $n -eq 3 && $n -lt 5 ]] && echo both` | `int n=3` / unchanged | SB5019 twice |
| g01 | `/bin/true` / `[ $? -eq 0 ] && echo ok` | `[[ $(status) -eq 0 ]]`, under a MANUAL marker | SB5019 |
| g04 | `n="3"` / `[ "$n" -gt 2 ] && echo big` | `[[ $n -gt 2 ]]`, under a MANUAL marker | SB5019 |
| x10 | `declare -i n=4` / `[[ $((n)) -gt 3 ]] && echo big` | unchanged, under a MANUAL marker | SB5019 |
| g03 | `declare -i n=3` / `[ $n -eq 3 -a $n -lt 5 ] && echo both` | `[[ $n -eq 3 -a $n -lt 5 ]]` | SB4014 "expected ']]'" |
| nb1 | `n=2` / `[[ "$n " -lt 3 ]] && echo lt` | unchanged | SB5019 |

nb1 is from journal 699, with the same result on `7652c548`.
`try_numeric_comparison` splits the test on whitespace, so a quoted operand
holding a blank (`"$n "`, `" ${n}"`) becomes two words, and the test is not
taken for a numeric one. Without the blank, `"${n}"` gets the "too complex"
marker, as g04 does.

**`$#` in a function.** A bash function takes any number of arguments; a
sash function's arity comes from the arguments it reads.

| Id | Bash | Converted | First error |
|---|---|---|---|
| sp1 | `f() { echo "${#} $#"; }` / `f a b` | `f() { echo "$# $#"; }` | SB5043 "function 'f' takes exactly 0 arguments but was called with 2" |
| g02 | `f() { [ $# ] && echo has; }` / `f a` | `f() { [[ -n "$#" ]] && echo has; }` | SB5043 |
| g08 | `f() { echo "n=$#"; }` / `f a b` | unchanged | SB5043 |

**Singletons.**

| Id | Bash | Converted | First error |
|---|---|---|---|
| x06 | `/bin/true` / `[[ ${?} == 0 ]] && echo ok` | `[[ "${?}" == 0 ]]` (`$?` becomes `$(status)`; `${?}` does not) | SB4034 "the `?` parameter operator (in ${…}) isn't part of sash" |
| x05 | `x="a  b"` / `[ "$x" = "a  b" ] && echo same \|\| echo collapsed` | `[[ $x == "a b" ]] && echo same \|\| echo collapsed` | SB4053 "`&&` and `\|\|` in one list are ambiguous" |
| m5 | `x=$RANDOM` | unchanged | SB5017 "$RANDOM does not exist in sash" |
| cf4 | `x=$(( $(echo 3) + 1 ))` | unchanged | SB4035 "a nested `$( … )` or `$(( … ))` is not an arithmetic operand" |
| m9 | `/bin/true` / `x=$(( $( [[ $? == 0 ]] && echo 1 ) + 1 ))` | two statements: a spurious `(( $( [[ $? == 0 ]] && echo 1 ) + 1 ))`, then `x=$(( $( [[ "$(status)" == 0 ]] && echo 1 ) + 1 ))` | SB4035 on each |
| ng1 | `a=(p q); echo "${a[-1]}"` | `array a=(p q)`, the read unchanged | SB4030 "negative literal index on indexed array 'a' — indices do not count from the end" |
| lc1 | `[ \` / `  1 = 1 ] && echo y` (a line continuation inside a test) | `[[ \ 1 == 1 ]] && echo y`, on one line | SB4014 "expected ']]'" |
| ev1 | `echo "${HOME}"` | unchanged (`"$HOME"` becomes a `getenv` hoist; `"${HOME}"` does not) | SB5018 "$HOME is not available directly — use $(getenv HOME)" |
| aq1 | `x=2` / `echo $(( "$x" + 1 ))` | `echo $(( "${x:?x is not an integer}" + 1 ))` | SB4035 "invalid numeric literal '"'" |

m9 is the one that is more than a missing conversion. The extra statement
repeats the capture, with its `$?` unconverted. It is loud today only because
SB4035 rejects both lines. If they ever compiled, the capture would run
twice. cf6 and s16 have the same shape. Without the `$?` (m10), without the
arithmetic (m11), or as `echo $((…))` (m12), there is no extra statement.

ng1 is also from journal 698, with the same result on `89213fc5`. lc1 is
from journal 699, with the same result on `7652c548`; `if [ 1 = 1 \` /
`  ]; then …` gives `[[ 1 == 1 \ ]]` and SB4014 the same way. Folding the
two lines into one also moves every later CHECK, MANUAL or hoist line down a
line: [`bug-convert-prefix-line-misplaced`](bug-convert-prefix-line-misplaced.md).

ev1 and aq1 are also from journal 699, with the same result on `7652c548`.
An unquoted `echo ${HOME}` is left as written too, under only the SC2086
CHECK. Bash removes aq1's quotes inside arithmetic, and sash reads the `"` as
a numeric literal; `(( "$x" > 1 ))` fails the same way.

**Collections and fills.** Found by
[journal 698](../journal/698-sb5055-in-every-scope.md); `f.txt` holds two
lines. HEAD before that work (`89213fc5`) gives the same first error for
every row but cl3, whose `const a=(x y)` was SB4064, and cl9, whose
`array b=(p) && array a+=(q)` was SB4065.

| Id | Bash | Converted | First error |
|---|---|---|---|
| cl1 | `f() { local a; a=(x y); echo "${#a[@]}"; }; f` | `f() { a; array a=(x y); …` | SB5011 "command 'a' not found" |
| cl2 | `f() { local a b; a=(x); b=(y z); echo "${#a[@]} ${#b[@]}"; }; f` | `a b;` as a command, and `${#b[@]}` unconverted after the space | SB4038 "the `${#…}` length sugar … is retired" |
| cl3 | `readonly a=(x y); echo "${a[1]}"` | `const array a=(x y); …` | SB4014 "expected variable name in declaration" |
| cl3b | `declare -ra a=(x y); echo "${a[1]}"` | the same | SB4014, the same |
| cl4 | `f() { declare -g a=(x y); }; f; echo "${a[1]}"` | `f() { array a=(x y); }; …`, `f`'s local | SB5031 "'$a' is assigned nowhere" at main's read |
| cl5 | `export a=(x y); echo "${a[1]}"` | `export array a=(x y); …`, under a MANUAL marker about `export` | SB4014 "expected expression" |
| cl6 | `true && mapfile -t a < f.txt; echo "${#a[@]}"` | `true && /usr/bin/tr "\n" "\0" \| read a < f.txt; …` | SB4022 "a redirect on `read` isn't allowed when it is a pipeline's last stage" |
| cl7 | `if ! mapfile -t e <<< "x"; then echo no; fi; echo "${#e[@]}"` | `if ! echo "x" \| /usr/bin/tr "\n" "\0" \| read e; …` | SB4040 "`!` may only negate the final stage of a pipeline" |
| cl9 | `b=(p) && a+=(q); echo "${b[0]} ${a[0]}"` | `array a`, then `array b=(p) && a+=(q); …` | SB4025 "a declaration … cannot be used as a condition" |
| cl11 | `i=0; while mapfile -t a < f.txt && [ $i -lt 2 ]; do i=$((i+1)); done; echo "${#a[@]}"` | `… while /usr/bin/tr "\n" "\0" < f.txt \| read a && (( i < 2 )); do …` | SB4023 "`&&` / `\|\|` on a pipeline isn't allowed" |
| cl12 | `while mapfile -t a < f.txt; do echo "${#a[@]}"; break; done` | `while /usr/bin/tr "\n" "\0" < f.txt \| read a; do …` | SB5069 "`while read …` never terminates" |

cl2's unconverted `${#b[@]}` is
[`bug-convert-whitespace-folded-expansions`](bug-convert-whitespace-folded-expansions.md).
cl4 drops bash's `-g`, the explicit form of
[`q-converter-implicit-function-globals`](q-converter-implicit-function-globals.md).

**Splats beside other words in a for-in list.** Found by
[journal 700](../journal/700-the-splat-sb5027-did-not-count.md), which made
SB5027 hold every splat to DD#69 rule 5: a named splat, `$(argv)` or
`$(keys m)` is a `for` header's sole source. Journal 699's `57.235` marker
covers a bracket splat in this position; these routes have none.

| Id | Bash | Converted | First error |
|---|---|---|---|
| sw1 | `f() { for v in x "$@"; do echo "[$v]"; done; }; f p q` | `for v in x @args` | SB5027 "a for-in over `@args` must use `@args` as its sole source" |
| sw2 | `f() { for v in "$@" "$@"; do echo "[$v]"; done; }; f p q` | `for v in @args @args` | SB5027, the same |
| sw3 | `for v in x "$@"; do echo "[$v]"; done` | `for v in x $(argv 1)`, under the attest-predicate MANUAL | SB5027, naming `$(argv 1)` |
| sw4 | `declare -A m=([k]=1)` / `for k in x "${!m[@]}"; …` | `map m=([k]=1)` / `for k in x $(keys m); …` | SB5027, naming `$(keys m)` |

On `a1ee7758`, sw1 and sw2 compiled and ran their splat as one joined
word, printing `[x]`, `[p q]` and `[p q]`, `[p q]`. sw3 and sw4 were
SB5027 there too, with a message naming `$(argv)`.

## Fix

Recommendation (made during D1, not yet ruled), by group:

- **Int typing:** when bash treats a name as an integer (`declare -i`,
  `local -i`, `let`, `(( ))`, or a later `$(( ))` assignment), declare it
  `int` or an int array, and convert its other assignments to arithmetic.
- **Numeric operators:** rewrite `-eq` … `-ge` (with `-a` / `-o` inside
  `[ ]`) to `(( ))` when every operand is a literal, a variable, `$?`, `$#`
  or an arithmetic expansion. Keep `# MANUAL:` for operands that really are
  complex.
- **`$#` in a function:** add `: @args` to a converted function that reads
  `$#` or `${#}` and has no variadic access. That is DD#81's own migration:
  its addendum of 2026-09-28 makes counting contribute nothing to arity.
  `$(len args)` would not help, because it is SB5043 the same way. The doc
  table at sash-convert/src/convert.rs:1898 still says `$#` becomes
  `$(len args)`; the code (1935) keeps `$#` per DD#46, so the table is stale.
- **Singletons:** `${?}` like `$?`; m9 emits one statement; x05, m5 and cf4
  get a `# MANUAL:` marker naming the change. So does ng1 (journal 698):
  bash counts a negative index back from the highest index, which a
  converter cannot compute from `len` without knowing the array is dense.
- **Collections and fills** (journal 698, not yet ruled): a valueless
  `local` declares rather than becoming a command (cl1, cl2); a fill's
  redirect goes on its first stage, and its `!` on the last (cl6, cl7);
  `-g` keeps a function's array global (cl4). sash has no constant array
  (spec 35.2) and no `export` (DD53), so cl3, cl3b and cl5 get a
  `# MANUAL:` marker. cl9, cl11 and cl12 need their list or loop
  restructured, or a marker.
- **Splats beside other words** (journal 700, not yet ruled): extend
  `57.235`'s for-in marker from `convert_bracket_splat` to `"$@"`
  (`convert_function_args` can reach the context through
  `splat_word_context`) and to `"${!m[@]}"`. For sw1 and sw2 a temporary
  array would keep the conversion automatic, as a separate choice:
  `array t=(x @args)`, then `for v in @t`, compiles and prints bash's
  `[x]`, `[p]`, `[q]`. `$(keys m)` cannot enter an array literal (SB5025),
  so sw4 has no such shortcut.

## Related

- No open converter task covers a row here. The nearest are
  `converter-var-modifier-migration` (bash's own `${x:?}` and friends),
  `bug-arith-operator-expansion-unconverted`, `bug-convert-dollar-ten` and
  `convert-brace-forms-passthrough`.
- `bug-convert-test-whitespace-collapse`: x05's first line is its w2.

Found during the batch-531 port (step D1, converting the D1 corpus and
checking that each output compiles). Filed under DG's rule for the port that
questions and uncovered cases become backlog tasks.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: all 46 catalogue rows reproduce with their recorded
first error, and no gate is met (no MANUAL markers added, m9 still two
statements, no pinning specs). Drift: the `$#` doc table is now
convert.rs:2167 (cited 1898), and the DD#46 comment is at 2195 (cited 1935),
inside convert_function_args 2177-2252.

m9's spurious extra `(( … ))` statement is not caused by `$?`. `/bin/true`
plus `x=$(( $( [[ 0 == 0 ]] && echo 1 ) + 1 ))` emits it too, as does any `[[
]]`/`[ ]` test or element write inside the capture. With `[ a = a ]` the extra
line keeps the unconverted `[ ]`, and with `a[0]=1` it lacks `array a;`. `$(
true && echo 1 )` does not trigger it. "Without the `$?` (m10) … there is no
extra statement" therefore holds only if m10 also drops the test. All variants
give SB4035 on both lines.

FLAG for DG: the Fix section's per-group recommendations are still "not yet
ruled" (D1; journals 698, 700): int typing, numeric operators, `: @args`,
collections/fills and splat temporary arrays.
