title: "BUG: sash-convert emits programs that fail to compile, without a `# MANUAL:` marker that says why"
status: open
priority: P3
kind: bug
component: [sash-convert]
rc: want
depends: []
gates:
  - "every row under What converts to a program that compiles and prints what bash prints, or the failing line carries a `# MANUAL:` marker naming the change the user must make"
  - "a `# MANUAL:` marker's reason is true: g01, g04, x10, k2 and k3 today say \"operands too complex for auto-convert\" about one variable, `$?`, `$((n))` and `$#`"
  - "[DONE journal 726, spec 57.256] m9 converts to one statement, not two"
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
| g05 | `x=2; y=$(( -x ))` | `y=$(( -${x:?x is not an integer} ))` | none since journal 726 (spec 57.247); was SB4030 "bare string `x` in arithmetic" |
| cl8 | `i=1; a[i]=x; echo "${a[1]}"` | `i=1; array a; a[i]=x; …` | SB4030 "non-integer index on indexed array 'a'" |
| e1c | `a=(p q); i=1; echo "${a[i]}"` | `array a=(p q); i=1; echo "${a[$i]}"` | SB4030 "non-integer index on indexed array 'a' — `$i` is not int-typed" |
| op | `a=(3 4); i=1; echo "${a[i]:-d}"` | `array a=(3 4); …`, the read unchanged | SB4030 "non-integer index on indexed array 'a'" |
| ek | `a=(3 4 5); echo "${a[$SHLVL]}"` | a `getenv` hoist into `shlvl`, then `"${a[$shlvl]}"` | SB4030 "non-integer index on indexed array 'a' — `$shlvl` is not int-typed" |
| ln1 | `a=(xx yyy); i=0; echo "${#a[i + 1]}"` | `echo "$(strlen ${a[i + 1]})"`, the index unchanged | SB4041 "a subscript requires one operand word" |
| ln2 | `a=(xx yyy); i=0; echo "${#a[i+1]}"` | `echo "$(strlen ${a[i+1]})"`, the same | SB4030 "non-integer index on indexed array 'a'" |
| cl10 | `for i in a b; do :; done; for ((i=0;i<2;i++)); do :; done; echo "$i"` | unchanged | SB4030 "cannot assign int value to string variable `i`" |

g05 was the odd one: m5's `m=$(( n * 2 ))` got its `${n:?…}`, but an operand
after a unary `-` did not. Journal 726's dispositions reach it, and it now
prints bash's output. e1c is cl8's read, found by
[journal 698](../journal/698-sb5055-in-every-scope.md) with the same result on
`89213fc5`. op and ek are e1c by other routes, found by journal 726's recheck
with the same output on `b833e429`. Converting op's index needs a patch over
the key's bytes alone, because a patch over the whole expansion drops the
patches nested inside it. ek's index is an environment read, which the
`getenv` hoist makes a string; SB4030's own advice is
`${a[$(( ${shlvl:?not a number} ))]}`.

ln1 and ln2 are the length of a cell whose read journal 726 converts:
`"${a[i + 1]}"` becomes `"${a[$(( ${i:?i is not an integer} + 1 ))]}"` and
prints bash's `yyy`, but the cell inside `${#…}` keeps its index verbatim.
Bash prints `3` for both; a literal index (`${#a[1]}`) converts and prints
it. Found during journal 728, with the same output at `3b0c0deb`.

**Numeric test operators.** sash compares numbers in `(( ))`; `-eq` and its
kin in `[[ ]]` are SB5019.

| Id | Bash | Converted | First error |
|---|---|---|---|
| k2 | `if [[ $# -eq 0 ]]; then echo none; fi` | `if [[ $(( (argc) - 1 )) -eq 0 ]]; …`, under a MANUAL marker | SB5019 "'-eq' is a numeric operator" |
| k3 | `if [ $# -eq 0 ]; …` | the same | SB5019 |
| g06 | `declare -i n=3` / `[[ $n -eq 3 && $n -lt 5 ]] && echo both` | `int n=3` / unchanged | SB5019 twice |
| g01 | `/bin/true` / `[ $? -eq 0 ] && echo ok` | `[[ $(status) -eq 0 ]]`, under a MANUAL marker | SB5019 |
| g04 | `n="3"` / `[ "$n" -gt 2 ] && echo big` | `[[ $n -gt 2 ]]`, under a MANUAL marker | SB5019 |
| x10 | `declare -i n=4` / `[[ $((n)) -gt 3 ]] && echo big` | unchanged, under a MANUAL marker | SB5019 |
| g03 | `declare -i n=3` / `[ $n -eq 3 -a $n -lt 5 ] && echo both` | `[[ $n -eq 3 -a $n -lt 5 ]]` | SB4014 "expected ']]'" |
| nb1 | `n=2` / `[[ "$n " -lt 3 ]] && echo lt` | unchanged, under a MANUAL marker | SB5019 |

nb1 is from journal 699, with the same result on `7652c548`. Then
`try_numeric_comparison` split the test on whitespace, so a quoted operand
holding a blank (`"$n "`, `" ${n}"`) became two words and the test was not
taken for a numeric one. At `b833e429` both spellings get the "too complex"
marker, as g04 does, and so do k2 and k3 (`$#`); g06 and g03 still get none.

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
| m5 | `x=$RANDOM` | unchanged | SB5017 "'$RANDOM' is assigned nowhere — unlike bash, sash gives RANDOM no special meaning" (journal 744's wording) |
| cf4 | `x=$(( $(echo 3) + 1 ))` | unchanged | SB4035 "a nested `$( … )` or `$(( … ))` is not an arithmetic operand" |
| m9 | `/bin/true` / `x=$(( $( [[ $? == 0 ]] && echo 1 ) + 1 ))` | `x=$(( $( [[ "$(status)" == 0 ]] && echo 1 ) + 1 ))`, one statement since journal 726 | SB4035 |
| ng1 | `a=(p q); echo "${a[-1]}"` | `array a=(p q)`, the read unchanged | SB4030 "negative literal index on indexed array 'a' — indices do not count from the end" |
| lc1 | `[ \` / `  1 = 1 ] && echo y` (a line continuation inside a test) | `: && echo y`, under the CHECK for a folded literal test (0cd09a7b) | none |
| lc2 | `x=1` / `[ "$x" = 1 \` / `  ] && echo y` | `[[ $x == 1 \ ]] && echo y`, on one line | SB4014 "expected '{' block body" |
| ev1 | `echo "${HOME}"` | a `getenv` hoist into `home`, then `echo "$home"` (421f0db0) | none |
| ev2 | `echo "${HOME:-none}"` | unchanged | SB5018 "'$HOME' is assigned nowhere — unlike bash, sash does not import HOME from the environment" (journal 744's wording) |
| ev3 | `echo "${#HOME}"` | `echo "$(strlen $HOME)"` | SB5018, the same |
| ev4 | `HOME=/tmp/h` / `echo "$HOME"` | `HOME=/tmp/h`, then the `getenv` hoist into `home` and `echo "$home"` | SB5050 "variable `HOME` is assigned but never read (dead variable)" |
| ev5 | `PATH=/usr/local/bin:$PATH` / `echo "$PATH"` | both reads take the hoist into `path`, giving `PATH=/usr/local/bin:$path` | SB5050, the same for `PATH` |
| aq1 | `x=2` / `echo $(( "$x" + 1 ))` | `echo $(( "${x:?x is not an integer}" + 1 ))` | SB4035 "invalid numeric literal '"'" |
| bh | `x=$(( 16#1f ))` | unchanged; `${a[16#1]}` becomes `${a[$(( 16#1 ))]}` | SB4035 "invalid numeric literal '#' — use 0x/0o/0b prefixes; leading-zero octal and base#digits are not supported" |
| at1 | `f() { local a=$(uname -s); echo "$a"; }; f` | `f() { a=$(uname -s); echo "$a"; }; f`, then `attest a …` on the next line, outside the body | SB5020 "tainted variable $a used without attest", then SB5031 at the attest |
| ac1 | `echo "$(whoami)"`; `printenv $(whoami)` | unchanged; only a `$N` read is hoisted (`positional_hoist`) | SB5020 "tainted command substitution used without attest" |
| ac2 | `FOO=$(whoami) printenv FOO` | `/usr/bin/env FOO=$(whoami) printenv FOO` (journal 754), ac1's case as an `env` operand | SB5020, the same; before journal 754, `attest FOO …` on the next line and SB5088 there |

m9 was the one that is more than a missing conversion. The extra statement
repeated the capture, with its `$?` unconverted. It was loud only because
SB4035 rejects both lines; had they compiled, the capture would have run
twice. cf6 and s16 had the same shape when catalogued. Without the `$?`
(m10), without the arithmetic (m11), or as `echo $((…))` (m12), there was no
extra statement. Journal 726 found the cause: `contains_arith_assignment`
read the second `=` of `==` as an assignment, so the capture took the
side-effect hoist (Arithmetic side effects, below). A capture holding a lone
`=` (`[ a = a ]`, `a[0]=1`) still takes it.

ng1 is also from journal 698, with the same result on `89213fc5`. lc1 is
from journal 699. 0cd09a7b folds a literal test to its status (DD#57 rule 7),
which converts lc1 and its `if [ 1 = 1 \` / `  ]; then …` form. The
continuation still breaks a test that is not folded: lc2, found by journal
726's recheck with the same output on `b833e429`, and its `if` form the same
way. A continuation directly after `[` or mid-test stays a two-line
continuation, as does `[[ … \` / `]]`; only the one before the closing `]` is
joined, keeping its `\` as an escaped blank. The join no longer moves a later
line: an `echo $x` after lc2 keeps its CHECK directly above it
([`bug-convert-prefix-line-misplaced`](bug-convert-prefix-line-misplaced.md)
is done).

ev1 and aq1 are also from journal 699, with the same result on `7652c548`.
421f0db0 shares the known-environment acquisition with braced reads, so ev1
and an unquoted `echo ${HOME}` now take the `getenv` hoist. A braced read
with a modifier or a length does not (ev2, ev3, found by journal 726's
recheck with the same output on `b833e429`); `"${HOME#/}"` gets the
parameter-modifier MANUAL instead, whose reason is true. Bash removes aq1's
quotes inside arithmetic, and sash reads the `"` as a numeric literal;
`(( "$x" > 1 ))` fails the same way. bh is bash's `base#digits` literal,
also from the recheck with the same output on `b833e429`.

at1 is from journal 754, with the same output on `3b08f937`. The attest goes
after the source row of the capture's statement, as f25's arithmetic copy goes
before it, so in a one-line function it lands outside the body. With the body
on lines of its own, the attest stays inside it.

**Collections and fills.** Found by
[journal 698](../journal/698-sb5055-in-every-scope.md); `f.txt` holds two
lines. HEAD before that work (`89213fc5`) gives the same first error for
every row but cl3, whose `const a=(x y)` was SB4064, and cl9, whose
`array b=(p) && array a+=(q)` was SB4065.

| Id | Bash | Converted | First error |
|---|---|---|---|
| cl1 | `f() { local a; a=(x y); echo "${#a[@]}"; }; f` | `f() { a; array a=(x y); …` | SB5011 "command 'a' not found" |
| cl2 | `f() { local a b; a=(x); b=(y z); echo "${#a[@]} ${#b[@]}"; }; f` | `a b;` as a command; both lengths become `$(len …)` | SB5011 "command 'a' not found" |
| cl3 | `readonly a=(x y); echo "${a[1]}"` | `const array a=(x y); …` | SB4014 "expected variable name in declaration" |
| cl3b | `declare -ra a=(x y); echo "${a[1]}"` | the same | SB4014, the same |
| cl4 | `f() { declare -g a=(x y); }; f; echo "${a[1]}"` | `f() { array a=(x y); }; …`, `f`'s local | SB5031 "'$a' is assigned nowhere" at main's read |
| cl5 | `export a=(x y); echo "${a[1]}"` | `export array a=(x y); …`, under a MANUAL marker about `export` | SB4014 "expected expression" |
| cl6 | `true && mapfile -t a < f.txt; echo "${#a[@]}"` | `true && /usr/bin/tr "\n" "\0" \| read a < f.txt; …` | SB4022 "a redirect on `read` isn't allowed when it is a pipeline's last stage" |
| cl7 | `if ! mapfile -t e <<< "x"; then echo no; fi; echo "${#e[@]}"` | `if ! echo "x" \| /usr/bin/tr "\n" "\0" \| read e; …` | SB4040 "`!` may only negate the final stage of a pipeline" |
| cl9 | `b=(p) && a+=(q); echo "${b[0]} ${a[0]}"` | `array a`, then `array b=(p) && a+=(q); …` | SB4025 "a declaration … cannot be used as a condition" |
| cl11 | `i=0; while mapfile -t a < f.txt && [ $i -lt 2 ]; do i=$((i+1)); done; echo "${#a[@]}"` | `… while /usr/bin/tr "\n" "\0" < f.txt \| read a && (( ${i:?i is not an integer} < 2 )); do …` | SB4023 "`&&` / `\|\|` on a pipeline isn't allowed" |
| cl12 | `while mapfile -t a < f.txt; do echo "${#a[@]}"; break; done` | `while /usr/bin/tr "\n" "\0" < f.txt \| read a; do …` | SB5069 "`while read …` never terminates" |

cl2's unconverted `${#b[@]}` was
[`bug-convert-whitespace-folded-expansions`](bug-convert-whitespace-folded-expansions.md),
done in journal 699; at `b833e429` both lengths convert, and cl2 fails as cl1
does.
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

**Arithmetic side effects.** Clause 57.10 has the converter extract
`$((x=10))` to a `((x=10))` statement. Found by journal 726's recheck, with
the same first error on `b833e429`.

| Id | Bash | Converted | First error |
|---|---|---|---|
| h1 | `y=$(( z = 4 + 1 ))` / `echo $y $z` | `(( z = 4 + 1 ))`, then the original line unchanged | SB4020 "mutation of z not allowed in $(( )) expression context" |
| f25 | `f() { y=$(( z = $1 + 1 )); echo $y $z; }` / `f 4` | `(( z = $1 + 1 ))` before the function, at top level | SB4020, the same |
| h2 | f25 with the body on its own lines | `(( z = $1 + 1 ))` inside the body, beside the original's `${1:?argument 1 is not an integer}` | SB4020, the same |

`convert_arith_side_effect` (sash-convert/src/convert.rs:4451, from 4f15ea84)
pushes `(( inner ))` as a prefix line and never patches the expansion; its
`_patches` parameter is unused. The side effect is copied, not moved, so
SB4020 rejects the original. Spec 57.10 asserts only that `(( x=10 ))`
appears, and its own `y=$((x=10))` converts to `(( x=10 ))` / `y=$((x=10))`,
which fails the same way. If the original ever compiled, the assignment would
run twice. The copy is the raw text, placed before the assignment's source
row: in a one-line function it lands outside the function, where `$1` is the
script's (f25), and no copy gets the arithmetic dispositions (h2's bare `$1`,
which strict `$N` alone makes SB4030). `contains_arith_assignment` scans that
text too, so a lone `=` in a nested capture (`[ a = a ]`, `a[0]=1`) takes the
hoist, while `<<=` and `>>=` do not (the `<=`/`>=` test skips them). The doc
comment at convert.rs:3651-3654 ("extract the side-effect … and leave the
variable assigned to the result") is orphaned above `length_expansion`'s.

## Fix

Recommendation (made during D1; DG accepted it 2026-12-23, implementation
deferred), by group:

- **Int typing:** when bash treats a name as an integer (`declare -i`,
  `local -i`, `let`, `(( ))`, or a later `$(( ))` assignment), declare it
  `int` or an int array, and convert its other assignments to arithmetic.
  Journal 726 adds (accepted 2026-12-23): an index read from a string or the
  environment takes the use-site disposition SB4030 advises,
  `${a[$(( ${i:?…} ))]}`, as journal 726 already does for a positional
  (op, ek, and e1c's read).
- **Numeric operators:** rewrite `-eq` … `-ge` (with `-a` / `-o` inside
  `[ ]`) to `(( ))` when every operand is a literal, a variable, `$?`, `$#`
  or an arithmetic expansion. Keep `# MANUAL:` for operands that really are
  complex.
- **`$#` in a function:** add `: @args` to a converted function that reads
  `$#` or `${#}` and has no variadic access. That is DD#81's own migration:
  its addendum of 2026-09-28 makes counting contribute nothing to arity.
  `$(len args)` would not help, because it is SB5043 the same way. The doc
  table above `convert_function_args` still says `$#` becomes
  `$(len args)`; the function's DD#46 comment keeps `$#`, so the table is
  stale.
- **Singletons:** `${?}` like `$?`; ~~m9 emits one statement~~ (done,
  journal 726); x05, m5 and cf4 get a `# MANUAL:` marker naming the change.
  So does ng1 (journal 698): bash counts a negative index back from the
  highest index, which a converter cannot compute from `len` without knowing
  the array is dense. Journal 726 adds (accepted 2026-12-23): a continuation
  before a test's closing `]` stays a continuation, as it does after `[` (lc2);
  `${HOME:-…}` and `${#HOME}` read through the `getenv` hoist as `${HOME}`
  does (ev2, ev3); a `base#digits` literal becomes its value, written with
  `0x`, `0o` or `0b` for bases 16, 8 and 2, and `16#$x` gets a marker (bh).
- **Collections and fills** (journal 698, accepted 2026-12-23): a valueless
  `local` declares rather than becoming a command (cl1, cl2); a fill's
  redirect goes on its first stage, and its `!` on the last (cl6, cl7);
  `-g` keeps a function's array global (cl4). sash has no constant array
  (spec 35.2) and no `export` (DD53), so cl3, cl3b and cl5 get a
  `# MANUAL:` marker. cl9, cl11 and cl12 need their list or loop
  restructured, or a marker.
- **Splats beside other words** (journal 700, accepted 2026-12-23): extend
  `57.235`'s for-in marker from `convert_bracket_splat` to `"$@"`
  (`convert_function_args` can reach the context through
  `splat_word_context`) and to `"${!m[@]}"`. For sw1 and sw2 a temporary
  array would keep the conversion automatic, as a separate choice:
  `array t=(x @args)`, then `for v in @t`, compiles and prints bash's
  `[x]`, `[p]`, `[q]`. `$(keys m)` cannot enter an array literal (SB5025),
  so sw4 has no such shortcut.
- **Arithmetic side effects** (journal 726, accepted 2026-12-23): finish clause
  57.10 rather than copy. When the expansion is one assignment and the whole
  right-hand side of a plain assignment, move it: `(( z = 4 + 1 ))`, then
  `y=$(( z ))`. The pair compiles and prints bash's `5 5`, in a function
  too. Place the statement inside the assignment's own body, with the
  dispositions the expansion gets; anything else gets a `# MANUAL:` marker.
  Detect the assignment on the arithmetic tree rather than the text, and
  have 57.10 compile its output.

## Related

- No open converter task covers a row here. The nearest are
  `converter-var-modifier-migration` (bash's own `${x:?}` and friends),
  `bug-arith-operator-expansion-unconverted`, `bug-convert-dollar-ten` and
  `convert-brace-forms-passthrough`.
- `bug-convert-test-whitespace-collapse`: x05's first line is its w2.
- `q-bash-name-self-reference`: ev5's right-hand side is its question, asked
  of the compiler. Journal 745 decided it: that read precedes the assignment,
  so the compiler refuses it (SB5018), which agrees with hoisting it below.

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

Flagged for DG, answered below: the Fix section's per-group recommendations
are still "not yet ruled" (D1; journals 698, 700): int typing, numeric
operators, `: @args`, collections/fills and splat temporary arrays.

## Recheck, journal 726

Rechecked on branch `dd141-named-parameters`: every row converted and
compiled by the converter and compiler of its base, `b833e429`, and again by
the branch's. Against the tables, three rows now compile and print bash's
output: g05 (journal 726, spec 57.247), and lc1 and ev1, already on the base
(0cd09a7b, 421f0db0). Every other row keeps its recorded first error but
cl2, whose `${#b[@]}` now converts (SB5011, cl1's). Also drift on the base:
k2, k3 and nb1 carry the "too complex" marker, so gate 2 now names k2 and k3.
On the branch, cl11's text carries `${i:?…}` and m9's lost its extra
statement, which meets gate 3. Before this recheck the tables held 45 rows,
not the 46 the note above counts, and they had not changed since it. The
note's line citations have moved again, so the Fix section now names
`convert_function_args` instead.

New rows (op, ek, lc2, ev2, ev3, bh, and the side-effect group) came from
probing around the rows, all with the same first error on the base. Three
failures found the same way are fixed on the branch:

- A hex index, `${a[0x1]}`, became `${a[$(( 0${x1:?x1 is not an integer} ))]}`
  on the base (SB4020). Journal 726's index routing converts it to
  `${a[$(( 0x1 ))]}`, which prints bash's `4` (spec 57.254).
- `x=1; y=$(( x == 2 ))` took the side-effect hoist on the base, because
  `contains_arith_assignment` read the second `=` of `==` as an assignment,
  and failed with SB5007 where bash prints `0`. Journal 726 skips it (spec
  57.255). It was m9's trigger (spec 57.256), which corrects the note above:
  `[[ 0 == 0 ]]` no longer takes the hoist, and only a lone `=` does.
- A quoted nested cell with a variable index, `"${a[b[i]]}"`, became
  `${a[${b[i]}]}` on the base, whose string index is SB4030. Journal 726's
  nested routing makes the index arithmetic, where the inner cell and `i`
  take their dispositions, and it prints bash's `4` (spec 57.258).

Not added as rows: c14 (`for (( i = a[0]; i < 5; i++ ))`), g09
(`$(( a[a[0]-2] ))`) and an unquoted `${a[b[i]]} ${a[b[$i]]}` (spec 57.252)
parse as tree-sitter-bash ERROR nodes, and the converter passes them through
verbatim under the MANUAL "could not parse … passed through unconverted".
Quoted as one word, the same pair converts its first expansion anyway,
because the converter keeps walking inside a span it could not parse
(journal 427). The note still said the span had passed through unconverted;
journal 726 makes it say that the parts which did parse were converted
(spec 57.257).

Flagged for DG, answered below: journal 726's additions to the Fix section are
not yet ruled either: the index disposition, lc2's continuation, the
environment modifiers, `base#` literals and the 57.10 move.

## DG's ruling (2026-12-23)

> accept converter recommendations, defer implementation

The AI reads this as accepting every recommendation in the Fix section: the
D1 groups and the additions from journals 698, 700 and 726. That is more
than the two items the AI's summary to DG named, ln1/ln2 and journal 726's
index disposition. ln1 and ln2 have no recommendation of their own. The AI
reads their fix as that disposition extended to the cell inside `${#…}`,
which keeps its index verbatim today. DG may narrow the reading. The task
stays open, a bug whose fix is accepted and deferred
([journal 733](../journal/733-the-stale-copy-was-mine.md)).

## Recheck, journal 744

Journal 744 implements DD53 rule 5. A bash or environment name that no
binding can see reads as SB5017 or SB5018, worded like SB5031's "assigned
nowhere"; once a binding can see it, it is an ordinary variable. The rows
below were converted by this tree's converter, which journal 744 does not
change, then compiled by the base compiler and by journal 744's:

- m5, ev2 and ev3 keep their codes, with the new wording quoted above.
- ev4 and ev5 are new, found by probing around ev1-ev3. Both are SB5050 on
  the base and on journal 744's compiler, which now adds "Unlike bash,
  assigning HOME does not change the environment of the commands sash runs".
  The hoist is the fault: it reads the environment where bash reads the
  assignment, so a compiling ev4 would print the inherited `HOME` instead of
  bash's `/tmp/h`. Before journal 744 sash could not read an assigned `HOME`
  at all, so the hoist was the only spelling that compiled.
- `IFS=:` then `echo "[$IFS]"` was SB5009 on the base. It now compiles and
  prints bash's `[:]`, so it is not a row.

Recommendation, for the singletons: hoist only a read the inherited value
can reach, that is, one before the name's first assignment, including that
assignment's own right-hand side. Later reads stay the program's variable.
ev4 then converts to itself, and ev5 to its first read's hoist followed by
`PATH=/usr/local/bin:$path` and `echo "$PATH"`. Both compile and print what
bash prints (measured). Assigning an environment name also needs a
`# MANUAL:` marker, because bash exports the new value to the commands the
script runs and sash does not (DD53); a command that needs it must run as
`/usr/bin/env NAME=… CMD`. Assigning `IFS` needs one too, since it changes
no splitting. The order of reads and the first assignment is flow
information the converter does not yet track.

Journal 744 added this recommendation. It applies DG's ruling that a
bash name the program assigns is an ordinary variable (DD53 rule 5).
