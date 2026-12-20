title: "An argument is a string"
date: 2026-12-20

# An argument is a string

DG observed:

> $1 and $args[0] behave differently within a function when an int arg is
> passed or the function is called from arithmetic context. Ideally, there
> would be a way for a function to receive, operate upon, and return
> integers without ever converting to strings, and type checked.

The first sentence describes a bug. DD#75 §5 makes `$1` read
`${args[0]}`. DD#77 rule 5 requires the same string→int conversion in
every spelling that reads a value, and DD#16 rule 3 requires an explicit
type crossing. Since the 2026-10-18 fix, `${args[0]}` in arithmetic has
been SB4030 (bsx.8-9). The bare positional was not checked.
`check_string_scalar_operand` in type_check.rs looked the name up in the
type environment, where `1` never appears, so `$N` passed as untyped. At
run time it fell back to `sash_atoi`, which parses a numeric prefix and
checks only for overflow. Measured on base:

| Program | Argument | Result |
|---|---|---|
| `return $(( $1 + 1 ))` in an int function | `abc` / `5abc` / `""` | 1 / 6 / 1, natively and in C |
| the same | `0x10` / `-5` | 17 / -4, both correct (DD#72 makes `0x10` valid) |
| the same | `99999999999999999999` | rc 2, "arithmetic overflow": an abort, but not DD#77's disposition |
| `(( x += $1 ))` | `q` | adds 0 |
| `for (( i=0; i<$1; i++ ))` | `3x` | 3 iterations |
| `${a[$(( $1 ))]}` | `2z` | element 2 |
| `(( $1 > 3 ))` | `x` | silently false |

`--emit-c` shows the round trip an int argument takes. `(g k)` becomes
`sash_itoa(k)` and enters the args table. It comes back through
`sash_table_get` and is parsed again by `sash_atoi`. A return from an
`-> int` function is already raw.

I offered four options:
- (A) the strict check alone;
- (B) declared, named, typed parameters, which I recommended;
- (C) `int a=$1` as an in-body declaration;
- (D) inferring int positions from how `$N` is used.

Under A, B or C the strict check would land first; under D it would wait.
DG replied:

> I like B, but it seems inferred types should still be possible (OCaml
> manages it). with B, the only way to pass an int to a function would be
> to have a declared parameter (optionally typed?) which would not go in
> the args array, thus args can remain string only. seems like we should
> allow named str parameters too with the same absence from args array;
> I'm thinking even with named parameters, we could still pass additional
> strings via args array. discuss

Then:

> wouldn't the calls be the deciding factor - there can be only one
> signature

and:

> so fn add(x, y) -> int {..} works with (( i=(add 3 4) )) but just
> add 3 4 needs fn add(int x, int y) -> int ? .... yes to reject $N when
> named params; syntax, either the parameters are all inferred, or all
> must have int/str maybe - need to have no ambiguity

I put one question back, about literals. Under the strict rule, which I
recommended, `(( i = (add 3 4) ))` types 3 and 4 as ints, as arithmetic
literals. The command form `n=$(add 3 4)` types them as words, which are
strings unless the target is an established int (DD#30 rule 2). So a
function whose callers all pass literals in command form needs
annotating, and one int-passing call anywhere establishes int. As I put
it, an int parameter would accept only a canonical decimal literal;
DD#141 as filed admits what an established int target admits (DD#30
rule 2), and lists that change for DG's veto. The alternative was
Haskell-style adaptive literals, with the body breaking the tie. DG:

> yes to strict; with this change will sash qualify as a statically typed
> language? after responding, proceed with bug fix and DD141 on a branch

I answered yes, with caveats. README.md already claims "static types",
and DD#30 rule 1 makes conversions explicit. With the fix:
- str→int happens only through an explicit disposition, which is a
  checked parse;
- the types are int, str, and arrays and maps of either, with no generics
  and one signature per function;
- inference is whole-program and works from values, not uses, so unlike
  OCaml's it is not modular;
- literals are untyped, as in Go, and default to str;
- int→str is implicit only in command arguments;
- and a caveat about functions that nothing calls.

Attribution: the design is DG's, and "yes to strict" chose DD#141's
literal rule. The `$N` fix needed no ruling, because it is a bug. Under B
`args` stays string-only, so an argument read through `$N` is always a
string.

DD#141, named parameters, follows separately on the same branch, in a
later entry. The consensus it starts from:
- The calls decide a parameter's type, and there is one signature. The
  body's uses are checked against it and never decide it.
- An int actual is one of:
  - an int variable;
  - a `$(( … ))`;
  - an int `$(f)`;
  - a sexpr operand;
  - a forwarded int parameter.

  `$k` passes an int and `"$k"` a string.
- Named parameters never enter `args`, which stays the string-only rest.
  Named arity is fixed. Runtime-sized splats feed only the rest, and
  `=name` slots stay last.
- `$N`, `${N…}` and `$#` are rejected in a function with named
  parameters.
- Annotation is all or none, in `fn add(x, y) -> int`,
  `fn add(int x, int y)` or `add(x, y) { }`. Commas are required, and
  `()` keeps its positional meaning.
- Parameters are immutable and clean, with no defaults.
- Literals are strict.
- DD#75, DD#81, DD#16 and DD#58 need amending, as do docs/IR.md and the
  IR format version. That is 11 today (`IR_VERSION`, emit_ir.rs); DD#141
  moves it, and sash-trace and the C++ consumer must then adopt or refuse
  the new version. The bug fixes here leave it at 11.

This entry covers the bug fixes, on branch `dd141-named-parameters` from
`b833e429`, committed as `0bcea49b` (the compiler, specs, docs, DD#58
and DD#75) and `2b929037` (the converter and convert.sh). This entry,
status.md, the tasks and DD#141's record follow in a third commit.
Every compiler base control below used `/mnt/dg/intargs/sash.base`,
built from `2ea882f7`; `b833e429` adds only `notes/`.

## `$N` in arithmetic owes a disposition

On base, the other places a string becomes an int already refused a
positional:
- SB4030:
  - `int x=$1`, and `x=$1` onto an int;
  - `${a[$1]}` and `a[$1]=q` (DD#80);
  - `${s:0:$1}`;
  - `return $1` and `exit $1`;
  - `$(arg $k)` with a string `k`;
  - `read` into an int.
- SB5019: `-eq` and `-gt` in `[[ ]]`.
- SB5078: `$(arg 1x)`.
- SB4035: a nested capture in arithmetic.

Arithmetic took the argument's leading digits instead. Besides the
opening table, each in a function called with the argument shown:
- `$(( $1 * 2 ))` with `5x` gave 10;
- `(( n = $1 ))` with `5x` gave 5, and `(( n += $1 ))` from `int n=1`
  gave 6;
- `$(( ${1} + 1 ))` with `5x` gave 6;
- on `int array a=(10 20 30)`, `$(( a[$1] + 1 ))` with `1x` gave 21, and
  `$(( a[${1}] ))` gave 20;
- `for (( i = $1; i < 3; i++ ))` with `1x` started at 1.

`positional_operand_error` in type_check.rs now applies DD#77's D1 to a
positional:

> DD#77 D1 for a positional. `$1` reads `${args[0]}` (DD#75 §5), and an
> argument is a string whatever the caller passed, so the bare form owes
> the same disposition as the cell. Without this, `$1` converted
> silently: `f abc` made `$(( $1 + 0 ))` 0, while `${args[0]}` was
> rejected.

The diagnostic:

```
[SB4030] positional `$1` in arithmetic — an argument is a string, so (like a string variable, DD#77) the string→int conversion must carry a disposition: `${1:-N}` (default N if not an integer) or `${1:?msg}` (abort if not an integer).
```

The forms that already carry a disposition compile as before: `${1:-N}`,
`${1:?msg}`, `(strlen $1)` and `$#`. A failed `:?` prints `./prog: msg`
and exits 1.

The check recognises a positional with `ir::positional_arg_index`, a
single byte 1-9. I moved it out of transform/expressions.rs so that the
type checker, the parser's `classify_length_sugar` and the transform
share it. Its doc names what it does not settle:

> The arity scan and SB5024 still classify by their own rules;
> `bug-multi-digit-positionals` owns making them agree with this one.

Four classifiers disagree about what a positional is:
- `ir::positional_arg_index`;
- `function_facts::positional_index_1_9`, which also accepts `01`;
- `validate::flag_positional`, SB5024's, which takes any digits but `0`;
- `classify_read`, which returns Silent for a name that is not a plain
  identifier, such as `0` or `1`.

On base, `$(( ${10} + 1 ))` in a function printed 1, reading an unbound
variable named `10`. The branch leaves that alone:
`f() { echo $(( ${10} + 1 )); }; f` still prints 1. In a function, `${01}`
and `${10}` still read unbound variables (a bracketed echo prints `[]`),
and `${10}` does not count toward the function's arity, so a call that
passes arguments is SB5043. At top level, `${01}` is SB5024 "$01 is
function-local — use $(arg 01)".
[bug-multi-digit-positionals](../tasks/bug-multi-digit-positionals.md)
awaits DG's choice: (a) every N≥1, which I recommend, or (b) 1-9.

Specs posar.1-11 are in arithmetic.sh. posar.1 asserts the whole
message, and posar.2-7 assert its head,
``[SB4030] positional `$1` in arithmetic``:

| Id | Program | Base |
|---|---|---|
| posar.1 | `fn f { x=$(( $1 + 0 )); echo "x=$x"; }; f abc` | `x=0` |
| posar.2 | `fn f -> int { return $(( ${1} + 1 )); }`, `$(( (f 3) ))` | 4 |
| posar.3 | `if (( $1 > 2 ))` | `big` |
| posar.4 | `(( x = $1 ))` | `x=7` |
| posar.5 | `for (( i = $1; i < 3; i++ ))` | `1 2` |
| posar.6 | `return $(( (g $1) ))` | 6 |
| posar.7 | `int array a=(10 20 30); echo $(( a[$1] ))` | 20 |
| posar.8 | `${a[$1]}`, below | the `int 1=` advice |
| posar.9 | `${1:-0}`, called as `f 7` and `f abc` | `8`, `1` |
| posar.10 | `${1:?not a number}` | 8 |
| posar.11 | `$(strlen $1) $(( (strlen $1) ))`, `f abcd` | `4 4` |

posar.9-11 are positive controls. posar.10 also asserts an empty `$err`.
It asserts the runtime message `: not a number` in both modes.

### The index advice

On base, `${a[$1]}` on an indexed array drew SB4030 "non-integer index on
indexed array 'a' … Declaring `int 1=…` also works …". A positional
cannot be declared `int`. The positional branch of `array_index_error`
(type_check.rs) now says:

```
non-integer index on indexed array 'a' — `$1` is an argument (always a string), and an int-indexed array is indexed by number (DD#80). Convert it: `${a[$(( ${1:?not a number} ))]}` (abort if it isn't an integer) or `${a[$(( ${1:-0} ))]}` (0 if it isn't). Declare `map a` for string keys
```

posar.8 (`array a=(10 20 30); fn f { echo "${a[$1]}"; }`) asserts that
text and the absence of `int 1=`. subscript.sh's 80.34 and 80.34b now
assert the same.

## Rejected names in every read position

SB5017 covers names that bash defines and sash does not (`$RANDOM`,
`$SECONDS`, `$IFS`, `$PIPESTATUS`, …, and `$0`). SB5018 covers
environment names, which sash reads only through `$(getenv NAME)`
(`$HOME`, `$PATH`, …). Both were raised only through `validate_expr`,
which calls `validate_var_name` for a word's `$name` and `${name…}`.

The read walk behind SB5031 skipped these names too. `classify_read`
returns Silent for a `handled_elsewhere` name: ENV_VARS, REJECTED_VARS,
the A-E slots and `args`. So every other read position went unchecked.
Measured on base:

| Program | Result |
|---|---|
| `$(( RANDOM + 1 ))`; also `$RANDOM`, `HOME`, `$HOME` and `${HOME}`, in a function or at top level | 1 |
| `$(( (RANDOM) + 1 ))` | 1 |
| `$(( SECONDS - 3 ))` | -3 |
| `int x=5; (( x = SECONDS + x ))` | 5 |
| `int SECONDS=5; echo $(( SECONDS + 1 ))` | 6 |
| `$(( $0 + 1 ))` | 1 |
| `x=$(( $0 ))` | 0 |
| `$(( (strlen $HOME) ))` | 0, though `$(strlen $HOME)` was SB5018 |
| `$(( RANDOM[0] + 1 ))`, `"${RANDOM[0]}"` | ICE "undefined array: RANDOM" |
| `n=$(len HOME)` | ICE "undefined arrlen: HOME" |
| `$(( (len RANDOM) ))` | ICE "no codegen slot for `RANDOM_0`" |

`$(( RANDOM % 10 ))` and `SECONDS - 3` are common bash idioms.

The bug was already filed as
[bug-reserved-names-in-arithmetic](../tasks/bug-reserved-names-in-arithmetic.md),
F14 of the batch-531 port (`caf4c611`, 2026-10-24). Its fix section is a
proposal that DG has not ruled on. I followed it, with one deviation,
below.

`check_rejected_reads` in validate.rs is a structural pass over source
names, run before bindings. It reuses SB5031's canonical read walk, the
one dead-variable detection shares, in a new `SinkMode::Rejected`. It
runs with an empty `known` set and the real function table.
`run_structural_checks` in lib.rs runs it beside `check_discard_reads`
(SB5056), after `validate()`'s batch:

> SB5056 and SB5017/SB5018 judge reads by source name, before bindings.
> They follow `validate()`'s batch because the read walk relies on its
> SB4020 to keep an assignment out of `$(( … ))`.

`validate_expr` lost its two word arms. The new pass's doc says why:

> The rule used to live in `validate_expr`, which sees only a word's
> `$name` / `${name…}`, while `handled_elsewhere` silenced SB5031 for the
> same names: every other read channel ran with nothing checking it. An
> arithmetic read was empty or 0, and `len HOME` or `${HOME[0]}` ICEd.
> Journal 152 found the braced-word instance of that shape, and that fix
> added a second word channel rather than reaching the others.

It adds: "A declaration makes no difference: `map HOME=…` is still not
the environment."

The walk gained:
- `own_rule_operand`: the `keys` and `slice` operand, in Rejected mode
  only. Flag mode keeps journal 695's SB4030, which "states a fact and
  advises nothing impossible".
- `rejected_read_diag` and `flag_rejected_name`, which the sink's
  Rejected arms call; the pass ends with the existing `dedup_identical`.

The `len` and `join` operands, and `=NAME` at a user call, reach the new
mode through `collection_operands`, which journal 695 extracted for the
read walk.

The walk has no Append arm, so `SECONDS+=1` stays SB5050, and there is
no opt-out for `${HOME:-x}`. Function names are checked apart from
reads, so `fn RANDOM` and its calls stay legal. On base,
`fn RANDOM -> int { return 4 }` already made `$(( RANDOM + 1 ))` 5.

The messages are the word form's, from the same tables:
- ``$RANDOM does not exist in sash`` (SB5017);
- ``IFS does not exist in sash — word splitting is eliminated by design`` (SB5017);
- ``$0 is not available in sash — use $(arg 0)`` (SB5017);
- ``$HOME is not available directly — use $(getenv HOME)`` (SB5018).

**The deviation.** The task proposed one span-carrying operand visitor
"shared with collect_reads". I reused the read walk's
`collection_operands` instead and left `record_value_fn_operand`, the
Collect/Discard visitor, apart. It has three problems for this use:
- it carries no spans;
- it iterates a HashSet, so its order is nondeterministic;
- it includes `@X` splats, which `record_splat` already reports.

The two visitors stay split, and no task owns merging them. While
working I attributed the split to
[bare-collection-name-operand-asymmetry](../tasks/bare-collection-name-operand-asymmetry.md),
but that is a decided question about whether a bare collection name
passed to a user function splats. It does not own the visitors.

**Code shifts:**
- Undeclared `keys HOME` and `slice HOME` moved from SB4030 to SB5018.
- `=HOME` moved from SB5066 to SB5018.
- In my d01-d94 probe corpus, d82 moved from SB5064/SB5066 to SB5018.
- d11 stays SB5009 alone and d79 SB4020 alone: the batch stops the
  compile before the reads.

Every bypass and ICE in the corpus now draws SB5017 or SB5018.

**The sentinel.** The task proposed one. The old arms kept running into a
side list, and each compile logged one of three results:
- CHECKED: the new pass reported everything the old arms did;
- MISSING: it did not, and the compile exited 97;
- MASKED: an earlier batch diagnostic stopped the compile.

To prove it could fire, I ran `SASH_SENTINEL_STUB=HOME` on `echo "$HOME"`:
MISSING, exit 97. Unstubbed, the same program gave CHECKED with nothing
missing, then SB5018.
- The corpus gave 34 CHECKED with nothing missing, and 2 MASKED: d11 and
  d79.
- A full sweep against a scratch database gave 46 CHECKED with nothing
  missing, and 6 MASKED. Each of these was MASKED once per mode:
  - `for x in $HOME` (SB5009);
  - csc.34 (SB5086);
  - qhead.6's `"$PWD/qh_dir/qh tool"` (SB5011).

The sentinel is removed.

That sweep turned three ids red in both modes:
- **0.10** (errors.sh) used `for x in $HOME`. SB5009 reports that scalar
  for-word in the batch, before the reads run. The spec now reads
  `for x in @HOME; do /bin/echo "$x"; done` and asserts exactly one
  SB5018. Its comment says why, and it holds on base too.
- **csc.34** (errors.sh) guards against a duplicated report. Its `if`
  test, `[[ -n a ]]`, is vacuous, which is SB5086, and the batch now
  stopped the compile before the reads. The test became
  `[[ -n $(- getenv PATH) ]]`, and the spec asserts exactly one SB5017.
- **sx.14** was my regression, below.

qhead.6 lost its SB5018 co-report by batch order; it asserts only
SB5011. 58.37's comment (arithmetic.sh) said "The arg is a defined
variable so the SB5031 read check, which runs first, has nothing to
say." It now says:

> (The operand is not read-checked: a compiler-owned callee that yields
> no int makes the form SB4030's, and its bare word is not an arithmetic
> variable, so an undefined one is no SB5031.)

Specs rjr.1-27 are in var_modifiers.sh. Each rejected program asserts
its code and that code's text:

| Id | Program | Code |
|---|---|---|
| rjr.1 | `echo $(( HOME ))` | SB5018 |
| rjr.2 | `$(( $RANDOM + 1 ))` | SB5017 |
| rjr.3 | `$(( ${HOME} + 1 ))` | SB5018 |
| rjr.4 | `$(( HOME[0] ))` | SB5018 |
| rjr.5 | `int array a=(1 2 3); echo $(( a[RANDOM] ))` | SB5017 |
| rjr.6 | `(len RANDOM)` | SB5017 |
| rjr.7 | `(strlen $HOME)` | SB5018 |
| rjr.8 | `if (( SECONDS > 0 )) { echo y }` | SB5017 |
| rjr.9 | `for (( i = RANDOM; … ))` | SB5017 |
| rjr.10 | `(( x += RANDOM ))` | SB5017 |
| rjr.11 | `${RANDOM[0]}` | SB5017 |
| rjr.12 | `$(len HOME)` | SB5018 |
| rjr.13 | `$(keys HOME)` | SB5018 |
| rjr.14 | `slice HOME 0 out` | SB5018 |
| rjr.15 | `g =HOME` | SB5018 |
| rjr.16 | `attest x in HOME` | SB5018 |
| rjr.17 | `attest k v in HOME` | SB5018 |
| rjr.18 | `array HOME=(a b); echo "${HOME[1]}"` | SB5018 |
| rjr.19 | `int SECONDS=5; echo $(( SECONDS+1 ))` | SB5017 |
| rjr.20 | `echo $(( $0 + 1 ))` | SB5017, `$0 is not available in sash` |
| rjr.21 | `fn f -> int { return $(( RANDOM + 1 )); }` | SB5017 |
| rjr.22 | `fn RANDOM -> int { return 5; }`, `$(( (RANDOM) ))` | prints 5 |
| rjr.23 | `$(( (strlen HOME) ))` | prints 4 |
| rjr.24 | `(echo nosuch)` | SB4030, no SB5031 |
| rjr.25 | `(getenv _)` | SB4030, no SB5056 |
| rjr.26 | `(getenv $HOME)` | SB5018 |
| rjr.27 | `fn f -> int { return $(( ${1:-0} + 1 )); }`, `$(( (f HOME) ))` | SB5018 |

rjr.22 and rjr.23 are positive controls. rjr.24 asserts
`` `echo` is a command, not a value ``, and rjr.25 asserts
`` `getenv` can't be called in an arithmetic sexpr ``.

### A callee that yields no int

sx.14, `echo $(( (getenv HOME) ))`, drew SB5018 and the advice "use
$(getenv HOME)" from my first version. So did `(echo HOME)`,
`(join HOME)`, `(keys HOME)`, `(arg HOME)` and `(mkdtemp HOME)`. On base
these operands were already read-checked in the other sinks:
`(echo nosuch)` and `(join nosuch)` gave SB5031, and `(getenv _)` gave
SB5056, ahead of SB4030.

`check_sexpr_arg_reads` (validate.rs) now has an arm for a callee for
which `yields_no_int` is true, meaning `arith_denotation` is Str or
Statement. It records that callee's bare operand for dead-variable
detection only. The comment:

> A compiler-owned callee that yields no int makes the whole form
> SB4030's, and its bare word means what it means in the word form — the
> environment name in `(getenv HOME)`, the literal in `(echo x)` — not an
> arithmetic variable. Read-checked, it put a read rule ahead of the
> form's own: `(getenv HOME)` was told to "use $(getenv HOME)", and
> `(echo x)`'s `x` was "assigned nowhere". Dead-var still counts it. A
> user function is not one of these: DD#58 gives its operands their
> arithmetic meaning.

Against base:
- `(echo nosuch)` and `(join nosuch)` move from SB5031 to SB4030;
- `(getenv _)` moves from SB5056 to SB4030;
- `(getenv $HOME)` moves from SB4030 to SB5018.

sx.14 and rjr.24-27 pin them. rjr.27 pins that a user function's operand
is still read-checked.

## `len` operands it cannot resolve

On base:
- `(len $1)`, `(len ${1})` and `(len ${a[0]})` in arithmetic reached the
  transform and panicked in `literal_name_of`.
- `(len 3)` failed with "no codegen slot for `3_0`" in `$(( … ))`.
- In `(( x = … ))`, an `if` condition and a `for` bound, `(len 3)` failed
  with "ICE: undefined arrlen: 3".

The command form already reported SB5062.

`check_operand_spelling` in validate.rs now walks the arithmetic roots
as well as the scoped statements. `flag_sexpr_operand_spelling` rebuilds
the call as its command form with
`transform::expr_handlers::reconstruct_intrinsic_command`, so the sexpr
gets the command form's SB5062. `cx.in_function` moved out of an
`if let`. The text:

```
`len` resolves its operand as a variable name, and does not resolve this spelling. Use a collection name (`len a`)
```

sx.51-56 each assert SB5062, that text, and no `ICE`:

| Id | Program | Base |
|---|---|---|
| sx.51 | `fn f { echo $(( (len $1) )); }; f x` | `literal_name_of` ICE |
| sx.52 | `echo $(( (len 3) ))` | "no codegen slot for `3_0`" |
| sx.53 | `array a=(1 2)`, `echo $(( (len ${a[0]}) ))` | `literal_name_of` ICE |
| sx.54 | `(( x = (len 3) ))` | "ICE: undefined arrlen: 3" |
| sx.55 | `if (( (len 3) > 0 ))` | "ICE: undefined arrlen: 3" |
| sx.56 | `for (( i = 0; i < (len $1); i++ ))` | `literal_name_of` ICE |

## `strlen` arity in `(( … ))` roots

SB4045's sexpr arity check ran for a `$(( … ))` value but not for the
`(( … ))` roots: an ArithTest statement, an `if` or `while` condition,
and a `for (( … ))` slot. `(( x = (strlen a b) ))` was already checked.
On base, `if (( (strlen a b) > 0 ))` panicked in the transform's
expr_handlers:

```
value intrinsic `strlen` argument count 2 is outside 1..=1 after validation
```

I extracted `check_arith_intrinsic_calls` from `check_arith_sexpr_arity`
(validate.rs), and `validate_arith_context` now also calls it. Its doc:

> SB4045 for every value-intrinsic call in one arithmetic tree. Shared by
> the `$(( … ))` value and the `(( … ))` statement, condition and `for`
> slots: only the value was checked, so `if (( (strlen a b) > 0 ))`
> reached the transform's arity ICE.

The diagnostic:

```
[SB4045] `strlen` expects 1 argument but got 2 — a value intrinsic must be called with its exact arity
```

The specs, each red on base with the arity panic:
- sx.57: `if (( (strlen a b) > 0 ))`;
- sx.58: `while (( (strlen) > 5 ))`, which reports "got 0";
- sx.59: the `for` bound;
- sx.60: `(( (strlen a b) ))`.

c05, `if (( (len a[0]) > 0 ))`, moved from SB4030 to SB4045 ("`len`
operand isn't a name") by batch order.

## Arithmetic-call advice

For an operand that is neither a name nor a value,
`arith_intrinsic_complaint` (validate.rs) gave both intrinsics one
SB4045 text:

```
`{name}` operand isn't a name or a value in an arithmetic call. Use a variable (`{name} $x`), a cell (`{name} ${a[i]}`), or capture the computed operand first: `t=$(( … ))` then `({name} $t)`.
```

Neither intrinsic could follow it:
- For `len`, all three remedies are rejected (SB5064, SB5062, SB4030).
- For `strlen`, `t=$(( … ))` infers an int, which `(strlen $t)` refuses
  (SB4030). `t="$(( … ))"` works.

Now:

```
`len` operand isn't a name in an arithmetic call. Use a collection name (`len a`).
`strlen` operand isn't a name or a value in an arithmetic call. Use a variable (`strlen $x`), a cell (`strlen ${a[i]}`), or store the computed text first: `t=$( … )` or `t="$(( … ))"`, then `(strlen $t)`.
```

sx.61 (`(len a+1)`) and sx.62 (`(strlen s+1)`) pin the texts. sx.63,
`t="$(( 1 + 20 ))"; echo $(( (strlen $t) ))`, prints 2.

## An int operand of a string intrinsic

`int_operand_message` (type_check.rs) told the sexpr form to double-quote
its operand. An arithmetic call cannot do that: `(strlen "$t")` is
SB4020. The function now takes a `Spelling`, either Command or Sexpr.
The sexpr text:

```
`strlen` is a string operation but `n` is an int variable — an int is not implicitly text, and an arithmetic call cannot quote its operand. Convert explicitly by storing the double-quoted operand first, e.g. `text="${…}"` then `(strlen $text)`
```

The command form keeps "Convert explicitly by double-quoting the operand,
e.g. `$(strlen "${…}" …)`". sx.33 now asserts the sexpr text. sx.64,
`int n=42; text="$n"; echo $(( (strlen $text) ))`, prints 2.

sx.70, `int n=42; s=$(strlen $n); echo "$s"`, pins the command form's
text in full and asserts that it does not say "cannot quote". That text
is byte-identical on base and branch, so sx.70 is green on base by
design: it preserves the other half of sx.33's split rather than
catching a regression.

## SB4038 names what the spelling measured

The retired `${#…}` sugar (DD#75 §2) always advised "use `$(len s)`".
The text came from splitting at `[`, with these results:
- `${#a[1]}` was quoted as `${#a}`.
- `${#1}`, `${#@}` and `${#a:-x}` were offered `$(len 1)`, `$(len @)` and
  `$(len a:-x)`.
- `$#[0]` was offered `$(len )`, with no operand to count.

The changes:
- `try_strlen_or_arrlen` (parse/expr.rs) now carries the text after `#`
  as a Literal. Its doc cited §4, which I corrected to §2.
- In parse/parser.rs, `classify_length_sugar` sorts that text into
  `LengthSugar`. `retired_length_sugar_message` builds the advice, and
  `brackets_balance` checks subscripts. A missing literal is
  `unreachable!`, and the unit test
  `retired_length_sugar_rejects_a_missing_spelling` pins it.

`LengthSugar` has five kinds: Count, Bytes, ArgCount, Name and Other.
The head is ``the `${#…}` length sugar (`${#REST}`) is retired``. The
tail depends on the kind:
- Count (`[@]`, `[*]`, `args`): ``— use `$(len a)` in value context or `(len a)` inside `$(( ))` ``.
- Bytes (a balanced subscript, as `${a[sub]}`, or a positional, as `$1`): ``— use `$(strlen V)` in value context or `(strlen V)` inside `$(( ))` ``.
- ArgCount (`@`, `*`): ``— the argument count is `$#` (`$(len args)`)``.
- Name: ``— a string's byte length is `$(strlen $s)` (`(strlen $s)` inside `$(( ))`); a collection's count is `$(len s)` (`(len s)`)``.
- Other, multi-digit positionals included: ``— a string's byte length is `$(strlen VALUE)` and a collection's count is `$(len NAME)` (`(strlen …)` / `(len …)` inside `$(( ))`)``.

Specs, in types.sh:
- 75.4-6 are strengthened.
- New ids:
  - 75.245: `${#a[@]}`;
  - 75.246: `${#a[$i]}`;
  - 75.247: `${#1}`;
  - 75.248: `${#@}`;
  - 75.249: `${#a:-x}`;
  - 75.250, a positive control:
    `$(strlen ${a[$i]}) $(( (strlen ${a[$i]}) + 1 ))` prints `2 3`;
  - 75.251, a positive control:
    `fn f { array _=(@args); echo $# $(len args); }; f a b` prints
    `2 2`.
- subscript.sh's 80.92, `$#[0]`, asserts ``(`${#[0]}`) is retired`` and
  no `(len )`.

Counting `args` does not make a function variadic (DD#81 rule 4), so
75.251 marks it with `array _=(@args)`.

The advice is decided at parse time, which cannot tell a string from a
collection or an environment name from a variable. `${#HOME}` is
therefore advised `$(strlen $HOME)`, which is SB5018.

## Malformed sexpr operands

`is_func_arg_start` (parse/arith.rs) decides whether a token can begin a
sexpr argument. It did not admit the lexer's error tokens, so the parser
stopped at a malformed operand and reported SB4020 "expected `)` in
arithmetic expression". It now admits BadLit, BadNum and
UnterminatedBrace, as `parse_primary` does. UnterminatedBrace cannot
arrive there; I kept it to match. Each spec also asserts no SB4020:
- sx.65 `(strlen $(echo abc))`: ``[SB4035] a nested `$( … )` or `$(( … ))` is not an arithmetic operand``;
- sx.66 `(g 010)`: `[SB4035] invalid numeric literal '010'`;
- sx.67 `(g $)`: ``[SB4035] stray `$` in arithmetic``;
- sx.68: `[SB4026] integer literal out of range: 99999999999999999999`;
- sx.69 `(g ])`: ``[SB4035] stray `]` in arithmetic``.

An unknown byte is still called an "invalid numeric literal".
`(len @a)`, `(len @{a})` and `(len "a")` now get that text, SB4035
"invalid numeric literal '@'" (or '"'); base gave SB4020. The value form
`$(len @a)` gives SB5062 "… — a builtin takes the name, not a splat". I
filed
[bug-arith-unknown-byte-numeric-literal-message](../tasks/bug-arith-unknown-byte-numeric-literal-message.md)
(P4).

## One walk for SB5024 and SB5045

The converter matrix found this one (see Reversion controls). Its
POS_MAP stub turned no spec red, and while I wrote 57.260 to close that
gap, the stubbed converter left a `${m[$1]:?…}` at top level. The
compiler ICE'd on it instead of reporting SB5024. Base behaves the same.
These programs panicked at codegen/types.rs:343, "ICE: undefined array:"
with an empty name:
- `map m=([k]=5); echo $(( ${m[$1]:?bad} ))`;
- `echo "${m[$1]:?bad}"`, and the same with `$2` or `${1}`;
- `x=${m[$1]:?bad}`.

On base a plain `${m[$1]}` is SB5024 and `${a[$1]:?bad}` is SB4030, and
the same programs inside a function compile. I fixed it on this branch.

SB5024 (a positional read with no function enclosing it) and SB5045
(`$@`/`$*`) each carried a copy of the expression traversal, and the
copies had drifted. The specs, in errors.sh, with base's results:

| Spec | Program | Base, native | Base, C | Branch |
|---|---|---|---|---|
| e.dd46.t8 | `map m=([k]=v); echo "${m[$1]:-d}"` | panic, codegen/types.rs:343 | panic, emit_c.rs:4846 | SB5024 |
| e.dd46.t9 | `map m=([k]=5); echo $(( ${m[$1]:?bad} + 1 ))` | the same | the same | SB5024 |
| e.dd46.t10 | `map m=([k]=5); (( ${m[$1]:?bad} > 1 )) && echo y` | the same | the same | SB5024 |
| e.dd46.t11 | `y=$(<$1); echo "${y:!}"` | the same | the same | SB5024 |
| e.dd46.t12 | `y=$(<$#); echo "${y:!}"` | panic, codegen/types.rs:119, "no codegen slot for `_0`" | compiles, emitting `sash_table_len((SashTable*)"")` | SB5024 |
| e.dd46.t13 | `y=$(<$@); echo "${y:!}"` | compiles | compiles | SB5045 |
| e.dd46.t14 | `fn f { y=$(<$@); echo "${y:!}"; }; f x` | SB5043 | SB5043 | SB5045, advising `@args` |

t12's C output is a silent miscompile: a table read through a string
literal. t13's program fails at run time with "cannot read file: error
0". In t14 the `$@` was invisible, so `f x` drew "takes exactly 0
arguments but was called with 1". The branch's texts are "$1 is
function-local — use $(arg 1) at top level", "$# is function-local — use
$(argc) at top level" and "sash has no `$@` — at top level use
`$(argv 1)`". Base already caught `${m[$@]:-d}` (SB5045), `$0` (SB5017),
`${a[$1]:-d}` (SB4030) and `${m[$#]:?bad}` (SB4030).

The fix is `walk_program_param_names` in validate.rs, modelled on
`function_facts::sig_scan_own`:

> One walk for both rules. Each used to carry its own copy of the
> expression traversal, and the copies drifted: SB5024's skipped a cell's
> index and a `$(<…)` path, so a top-level `${m[$1]:?…}` or `$(<$1)`
> reached codegen and ICEd; SB5045's skipped the path, so a top-level
> `$(<$@)` compiled and read an empty file name.

It walks `program.bodies()`. In `walk_param_names_in`, a function
statement switches the context to "in a function" for its body. Every
other statement contributes its own expressions (`stmt_own_param_names`,
through `crate::ir::walk_own_exprs`) and then its `child_bodies()`, so a
`$( … )` producer is a statement in the same context. `own_param_names`
is total over `ExprKind` ("do not add a wildcard"). Arithmetic `$name`
reads, a sexpr's operands included, come from `walk_arith_nodes`. A
`(( … ))` statement gets the compensation that `walk_own_exprs` needs
there; its comment: "A `(( … ))` statement or condition: its `${…}`
expansions came through `walk_own_exprs`; its bare `$N` reads are
`ArithExpr` nodes."

To pass the complexity gate (see "Complexity"), `walk_param_names_in`
was split: `walk_param_names_seq` walks a statement list, and
`stmt_own_param_names` holds a statement's own expressions and the
`(( … ))` compensation. The behaviour did not change.

The walk replaces seven `check_positionals_*` helpers and six
`dollar_at_*` helpers. `check_positionals`, `flag_positional`,
`check_dollar_at` and `dollar_at_diag` remain. I deleted the unit test
`check_positionals_arith_rejects_prefix_incdec`, a
`#[should_panic(expected = "prefix ++/-- never survives the parser")]`
on a deleted helper. ir.rs's `children_rejects_prefix_incdec` and
validate.rs's `arith_has_incdec_rejects_prefix_incdec` still pin that
invariant.

A 24-program corpus checked it: every former ICE now reports SB5024, the
function forms compile, and nothing reports twice. 39 spec files were
green at that point. At top level SB5024 and SB5045 now shadow SB4030,
SB5043 and SB5050, which validation used to leave to later passes.

## A slurped path is an escape

With `t=$(- getenv HOME)`, base compiled all of these clean, both
normally and under `--no-taint-cst`:
- `y=$(<$t)` and `str y=$(<$t)`;
- `y="pre$(<$t)"`;
- `y=x; y+=$(<$t)`;
- `map m=([k]=/etc/hostname); y=$(<${m[$t]:-/etc/hostname})`.

Their neighbours were refused. `cat <$t` is SB5020. `m[k]=$(<$t)` and
`array a=($(<$t))` are SB5021. `echo "$(<$t)"` is SB5020, and under
`--no-taint-cst` the backstop names it "used as an argument to 'echo'".
`y=$(<${t:!})` is legal (DD#91).

**The front end.** `reject_scalar_rhs_read` (validate.rs) grouped
SlurpFile with its no-ops. Base's comment: "`SlurpFile` — `x=$(<file)`
in value position IS assignment-from-source, exactly like `$(cat file)`,
so `is_taint_source` taints the target rather than rejecting it." That is
true of the contents, not of the path. A slurp has no body for
`taint_cmdsub_bodies`, so nothing looked at the path, although
`expr_uses_tainted` already said "The *filename* is a read". The arm is
now `ExprKind::SlurpFile(path) => check_expr_taint(path, tainted,
output, diags)`:

> `y=$(<FILE)` is assignment-from-source for the CONTENTS, exactly like
> `$(cat FILE)`, so `is_taint_source` taints the target. The PATH is not
> a value: it names the file to open, a read position as it is in
> `cat <FILE`, so it is checked with the read walker. Grouped with the
> no-ops below, `y=$(<$t)` opened a file named by the environment
> without an attest — a slurp has no body for `taint_cmdsub_bodies` to
> walk, so nothing else ever looked at the path.

The no-op comment now begins "Nothing to reject, for four different
reasons".

**The backstop.** `SsaInst::reads` offered nothing for an Assign except
mkdtemp's parent directory, and a slurp's taint is asserted, not
inherited from its path. In ssa.rs, `SsaInst::Assign { value, .. }` now
yields `slurp_path_reads(value)`. `push_slurp_paths` descends through
`child_values()` and reports each path as `TaintRead::Value(path)`, "a
slurped file path":

> The path of every `$(<…)` slurp inside an assigned value. The contents
> propagate into the target, but the path names the file to open — the
> position `cat <FILE` reads — so it is an escape wherever the slurp
> sits. Without this, `y=$(<$t)` and `y="pre$(<$t)"` passed the backstop.

`taint_reads`' doc now says "A filesystem input inside one — a mkdtemp
parent, a `$(<…)` path — is an escape even though the value it produces
propagates". The invariant comment in ssa_taint.rs's `cmd_subst_taint`
matches. Before widening `reads`, I checked three things:
- the five SsaValue shapes only an Assign carries come only from loop
  lowering and map literals;
- `SsaValue::Trusted` wraps only a disposition's subject;
- the consumers are `ssa_taint::check_inst_uses` and
  `regex_proof::instruction_reads`/`instruction_patterns`, which dedupe,
  so nothing reports twice.

The front end now reports "tainted variable $t used without attest"
(SB5020). Under `--no-taint-cst` the backstop reports "tainted variable
t_1 used as a slurped file path without attest (SSA taint backstop)".
Both gates reject every negative, including a quoted `"${t}"` path and
`$(<$t)$(f)`. The controls print hello, prehello and xhello. `t=${t:!}`
followed by `$(<$t)` is still rejected, as DD#128's self-copy rule
requires. An element slurp gets SB5021, and "subscript value" from the
backstop.

The specs:
- taint.sh's 60.73-77 are negatives: the whole path, a declaration, part
  of a path (`$t/x`), a map index under a disposition, and a slurp inside
  a larger string.
- 60.78-80 are controls: the forced read `${t:!}` (DD#91), an adjacent
  attest (DD#128), and a clean path. Each prints hello.
- taint_switch.sh's bkstp.29-32 are the backstop alone, asserting
  "taint backstop" and 'used as a slurped file path'. bkstp.33 is its
  positive control.

`y=$(<$(- getenv HOME))` is SB5020 normally but compiles under
`--no-taint-cst`. That is a wider residual: `check_value_use` never
checks a whole value's taint. Under `--no-taint-cst`, `echo "$(<f.txt)"`,
`/bin/echo "$(<f.txt)"`, `echo "pre$(<f.txt)"`, `echo "$(- getenv
HOME)"`, `[[ -n "$(<f.txt)" ]] && echo y` and a redirected printf all
compile and run. Each is SB5020 in a normal compile. Through a variable
(`y_1`) or an external capture (`__extcap_1_1`) the backstop catches
it. I filed
[ssa-backstop-inline-taint-sources](../tasks/ssa-backstop-inline-taint-sources.md)
(P3, compiler) rather than widen this change; it carries a FLAG (below).

[ssa-taint-full-backstop](../tasks/ssa-taint-full-backstop.md) gains a
2026-12-20 note. Its 2026-09-28 "slurp path: reject" row was measured
only at a command argument, and base still catches `echo "$(<$t)"`
there, so this is not a regression.
[audit-dd24-use-site-list](../tasks/audit-dd24-use-site-list.md) records
the escape as "this task's signature 1, an accepted laundering bypass",
and adds: "As I read the 2026-08-26 amendment's position list, it does
not name a `$(<…)` path."

## Sibling walkers made total

Journal 423 named SlurpFile as a blind spot of five walkers. Probed, all
five were live. On base, `check_elide_expr`, `check_argv_splat_expr`
and `walk_value_default` each ended in `_ => {}`.
`check_argv_splat_expr` walked a cell's index as a list position and had
no Arithmetic arm. `check_elide_arith` used the descending
`walk_arith_expansions` with a callback that recursed again, so it
reported SB5046 twice.

A probe harness on the branch before the fix gave five panics, all
slurp paths:
- `$(<${x:~})` and `$(<${m[${x:~}]:-…})`;
- `$(<$(argv 1))`, and the same as a slurped path's map index;
- `int n=0; … $(<${n:-hello})`.

Three more compiled clean: `$(<@a)`, `"${m[@a]:-d}"`, and `@a` as a
slurped path's map index. My first arithmetic probes used a cell with no
disposition, so SB4030 fired first and hid them.

Base, per spec:

| Spec | Program | Base |
|---|---|---|
| 84.88 | `str x=v; y=$(<${x:~})` | both backends panic: "ICE: native/c lowered a value as a scalar, but ElideEmpty (:~) …" (ssa.rs:3503) |
| 84.89, 84.90 | `${m[${x:~}]:-0}` in `(( ))` and `$(( ))` | SB5046, twice |
| gs.66 | `y=$(<$(argv 1))` | panic, transform/expr_handlers.rs:244, "a capture of Argv reached the transform" |
| gs.67 | `array a=(p); y=$(<@a)` | compiles |
| gs.68 | `echo "${m[@a]:-d}"` | compiles |
| gs.69 | `echo $(( ${m[@a]:-0} + 1 ))` | compiles, and prints 6 |
| gs.70 | `echo $(( ${m[$(argv 1)]:-0} + 1 ))` | panic, transform/expr_handlers.rs:244 |
| gs.71 | `(( ${m[@a]:-0} > 1 )) && echo y` | compiles, and prints y |
| dflt.1 | `int n=0; y=$(<${n:-hello})` | panic, transform/expr_handlers.rs:796 |

The gs programs use `array a=(p)` and `map m=([p]=5)`.

DD#69 rule 5 settles the splat cases: "Named splats are not scalars."
`$(argv)` is no more one. Base's `${m[@a]}` joined the array into the
key, so `a=(p)` read 5 and `a=(p q)` fell to the default, while
`m[@a]=6` was already SB5025. `${b[@a]}` on an indexed array was SB4030
on base and is now SB5025.

gs.78 pins the plain `"${m[@a]}"`, with no disposition:
`array a=(p); map m=([p]=5); echo "${m[@a]}"` must report SB5025, "is
not a scalar". Base compiled it and printed 5.

The fixes:
- `check_elide_arith` uses `walk_arith_expansion_roots`, so SB5046
  reports once.
- `check_elide_expr` is total. A slurped path is a position that needs a
  value. `CommandSubstitution(_) => {}` carries the comment "Statement
  recursion reaches a capture's producer (`child_bodies`)".
- `check_argv_splat_expr` is total. A cell's index, a slurped path, and
  a parameter expansion's index and operand are scalar positions:
  `check_scalar_position_opt` (renamed from `check_argv_splat_opt`)
  sends them to `check_scalar_position_splat`. Arithmetic goes to
  `check_arith_splats`, over the roots. Its `CommandSubstitution(_)`
  arm carries the same comment.
- `walk_value_default` is total, with a SlurpFile arm.

I made the three total rather than replace them with a shared walk,
because each carries its own position state. Afterwards the harness
gave no panics. Four programs still compile, and are legal:
`echo ${x:~}`, `array b=(${x:~})`, `array b=(@a)` and `for e in @a`.
The splat probes report SB5025, and the elide probes one SB5046 each.

The specs are optional_args.sh's 84.88-90, glob_splat.sh's gs.66-71 and
types.sh's dflt.1.

## Captures get the statement's splat checks

`y=$(/bin/echo "${m[@a]}")` compiled and printed 5, on base and on the
branch after the change above. `check_argv_splat_expr` stops at a
capture, and on base `check_argv_splat_stmt` recursed into child bodies
only from For, Redirected and its catch-all arm. Assignment, Declaration
and Command returned early, so a capture's producer was never checked
there. The comment I had just put on `check_argv_splat_expr`'s
`CommandSubstitution(_)` arm, "Statement recursion reaches a capture's
producer", was therefore untrue until this fix. `check_elide_stmt`
always recursed, so its copy was true.

Every arm now falls through to `check_argv_splat_children`, and an
ArithTest arm calls `check_arith_splats`:

> Every arm recurses: `check_argv_splat_expr` stops at a capture, whose
> producer is reached only through `child_bodies`. Arms that returned
> early let `y=$(cmd "$(argv 1)")` through to the transform's ICE.

A harness put a splat into 14 capture contexts: bare, double-quoted, a
cell index, arithmetic, a quoted slurp, a redirect, a declaration, a
command, a function, a pipeline, a test, a nested capture, a `(( ))`
test and a function body. Before the fix it gave 7 panics, all
`$(argv 1)` at transform/expr_handlers.rs:244. Three more compiled:
the cell index, the `(( ))` test, and the bare form, whose SB5032 had
escaped. Base gave 9 panics. After the fix there are none, and the one
program that compiles, `y=$(/bin/echo ${x:~})`, is legal. A capture now
draws SB5025, SB5026 and SB5032 as the top level does.

Under `--no-taint-cst` some rows reported SB4030 instead. In a normal
compile SB5020 stops validation before the type check, so that is
pass-order masking, not an escape. With a tainted operand, the backstop
rejects all 14.

I read the other statement walkers and judged them correct:
`check_stmt`, `validate_stmt_ctx`, `scan_stmt_redecl`,
`check_args_immutable_stmt`, `NameGuard::check_stmt`,
`bindings::statement`, `output_taint::walk_stmt` and `validate_nested`.
`collect_writes` skips captures, which is safe because SB5113 leaves a
capture only one producer.

The specs, in glob_splat.sh:
- gs.72: a splat as a map index in a capture's argument, SB5025;
- gs.73: an unquoted `$(argv 1)` as a capture's argument, SB5025;
- gs.74: a bare `@a` to the capture's external command, SB5032;
- gs.75: a quoted splat in a capture, in a declaration, SB5026
  "quoting an array splat";
- gs.76: the same in a function body;
- gs.77, a control: `@{a:-none}` and `@{e:-none}` in captures print
  `p q none`.

On base gs.73, gs.75 and gs.76 panic at transform/expr_handlers.rs:244,
and gs.72 and gs.74 compile.

## The `(( … ))` seam

`direct_exprs` yields nothing for an ArithTest statement, so a walk
built from it and `walk_expr_tree` never sees a `(( … ))` test's
`${…}` imports. Journal 710 fixed `subscript_subjects` (SB5068) by
moving it to `walk_own_exprs`. Two more walks had the same hole:
- `check_scalar_splat` (SB5079). On base,
  `str s=x; map m=([p]=5); (( ${m[@s]:-0} > 1 )) && echo y` compiled
  clean and segfaulted; the `$(( ))` form was SB5079. Base's doc said
  "Introduction and the single walk are `check_scalar_subscript`'s".
  The program now reports SB5025 and exactly one SB5079.
- `check_len_in_stmt` (SB5039). `array a=(5 6); (( ${a[$(len nosuch)]:-0}
  > 1 ))` ICE'd at codegen/types.rs:343 "undefined arrlen", on base and
  on the branch, and in the `if` and `while` forms too.

Both now use `walk_own_exprs`. `check_argv_splat_stmt` keeps its two
`direct_exprs` calls; the ArithTest arm added for captures above is its
compensation.

A default nested in a root's cell index was checked in neither spelling:
the int-default walk stopped at arithmetic, and the arithmetic check
looked only at roots. `int n=0; map m=([p]=5); echo $(( ${m["${n:-hello}"]:-0}
+ 1 ))` ICE'd at transform/expr_handlers.rs:796, "numeric default must be
a validated DD#72 integer literal", in both spellings, for an array index
and for a quoted map key. `check_arith_expr_rules` (type_check.rs) now
ends with `walk_arith_value_defaults`: a root parameter expansion goes
to `walk_pe_children`, anything else to `walk_value_default`. I split
`walk_pe_default` into `check_int_pe_default` and `walk_pe_children` for
it. This needed no new compensation.

Two neighbours needed nothing: `taint_redirect_inputs`, which sees the
Redirected wrapper, and an index default on a string subject, which was
already SB4030. The 2026-12-12 grooming's "len is SB4035" was wrong:
SB4035 rejects a `$( … )` directly in arithmetic, not inside a root's
cell index. The census now stands at seven `direct_exprs` calls in six
functions.

The specs are types.sh's aseam.1-7:
- aseam.1, the SB5079 program above, asserting one SB5079;
- aseam.2, the SB5039 program;
- aseam.3, an int default in a root's quoted map key, in `(( ))`;
- aseam.4, an int default in a root's array index, in `$(( ))`;
- aseam.5-7, controls: a literal int default in a map key (key 7) and in
  an array index, and a known `len` operand in a `(( ))` test's index.

On base, natively, aseam.1-4 are red and aseam.5-7 green. Base let SB5079
and SB5039 escape only in the `(( ))` spelling. The splat cell index
escaped in every spelling: base's `echo "${m[@a]}"` printed 5.

[arithtest-compensations-beside-direct-exprs](../tasks/arithtest-compensations-beside-direct-exprs.md) gains a
journal 726 section and a census table, and a FLAG: "Four walks have now
been composed from `direct_exprs` without the compensation… Three of the
four were live bugs on their own".

## The `${N:?}` migration

Strict `$N` turned 47 existing specs red, all for one reason: a function
body read `$N` inside `(( ))` or `$(( ))`. One of them is DD#58's
canonical `fn add -> int { return $(( $1 + $2 )); }`.

A script, `mig.py`, rewrote `$N` to `${N:?}` in each failing spec's
program, only inside balanced `(( … ))` regions. String uses such as
`echo "d$1"` are untouched. I reviewed a dry run before applying it.
Seven asserted columns in functions.sh moved by 4, each on a program line
after a rewritten `$1`. The migrated specs passed against the frozen
binaries in `/mnt/dg/intargs/bin-strict/`.

| File | Specs |
|---|---|
| arithmetic.sh | 25.6, 25.8 |
| errors.sh | supval.9-14 |
| functions.sh | 27.3, migrateb.5, rec.1-6, rec.9, 81.55-58, 81.60, 81.61, tailcoll.2, tailar.1-3, capcyc.1-2, stgcyc.1-3 |
| pipe_functions.sh | pipeown.20, pipeown.21, stgarg.2, stgarg.20, pf.83 |
| return_kinds.sh | retkind.24, retkind.25 |
| types.sh | 16.2, constw.16, constw.19, 58.2, 58.3, 58.33-35 |

## A differential, and four vacuous specs

An audit of specs that pass for the wrong reason found four that strict
`$N` had made vacuous:
- arithmetic.sh's 25.4, 25.5 and 25.9 (`fn mul { int a=$(($1)); … }`)
  test the runtime overflow trap. Their programs were now SB4030 at
  compile time, and `rc != 0 && -z $out` still passed.
- functions.sh's 27.5 (`if (( $1 <= 0 ))`) asserted a bare `-n $err`,
  which the positional SB4030 satisfied.

To check that audit against every spec, I ran a differential. `drive.sh`
ran each spec file standalone in native mode through a shim, once with
the branch binary and once with base, without touching spec.db.
`compare2.py` compared the compiles, with temporary paths normalised.

Some not-oks were identical on both binaries: cli.41, 43, 70 and 79, and
ex.58. They were shim artifacts. With the real binary, cli.sh passes
123/123 and exec.sh 73/73.

The comparison found 50 changed compiles:
- 6 were noise, temporary object names;
- 12 were intended texts: 7 SB4038, 3 for strlen, advice C and k08, and
  2 p23;
- 23 were rejected reads, where base had compiled (rc 0) or hit an ICE;
- 2 were sexpr shifts, rjr.24 and rjr.25;
- 1 was a lost co-report: qhead.6 went from SB5018 and SB5011 to SB5011
  alone, by batch order, and asserts only SB5011;
- 6 were strict `$N`: the four vacuous specs, plus sx.46 and sx.48,
  which co-fired without becoming vacuous.

I probed each rewritten program on both binaries. The fixes:
- 25.4, 25.5 and 25.9 now use `$((${1:?}))` and assert
  `rc = 2 && -z $out && -z $err && $rerr == *"arithmetic overflow"*`.
  25.4's comment: "`-z $err` matters: with bare `$1` the program is
  SB4030 at compile time (strict positionals), and `rc != 0` alone would
  pass without the trap."
- 27.5 uses `${1:?}` and asserts SB5037 with "recursive call to 'f' is
  not supported".
- sx.46 and sx.48's `fn g` uses `${1:?}`.

## Docs

- docs/tour/tour.md:
  - `return (( ${1:?} % 2 == 0 ))`, twice;
  - `return $(( ${1:?} * ${1:?} ))`;
  - `(( n = ${1:?}, acc = ${2:?} ))`;
  - a new sentence: "Arguments are strings, so the first one enters
    arithmetic as `${1:?}`."

  I probed the four rewritten examples. Three run correctly (2 and 4 are
  even; `9 25`; 20! = 2432902008176640000), and the fourth fails with
  its intended SB4016. `int n=${1:?}` is SB4030, so the rewrite does not
  use it. `mk -p 1 tour-doc` checked 75 snippets with none mismatched and
  regenerated docs/tour/README.md.
- docs/IR.md's example is `fn twice -> int { return $(( ${1:?} * 2 )) }`;
  the emitted facts are identical.
- DD#58's canonical example is now
  `fn add -> int { return $(( ${1:?} + ${2:?} )); }`.
- DD#75 §2 makes two replacements, each with the old text struck:
  - "pointing at `$(len x)` / `(len x)`" becomes "pointing at the
    replacement for what the spelling measured, after the 2026-09-10
    split above: `$(len a)` for a count (`[@]`/`[*]`, `args`),
    `$(strlen …)` for a byte length (a subscripted cell, a positional),
    and both for a bare `${#x}`, since parsing cannot tell a string from
    a collection."
  - "The converter rewrites bash `${#x}` → `$(len x)` (§6) so pasted
    bash still works." becomes "The converter rewrites each bash form to
    its bash meaning (§6), so pasted bash still works."

## The converter

### Basis

Strict `$N` broke converted bash. I built a 51-case corpus in /tmp/cvc:
- f01-f26: function positionals, called as `f 4` or `f 4 1`;
- t01-t07: top-level positionals, run with the arguments `4 1`;
- c01-c18: cells, maps and modifiers.

Each case ran through bash, and through sash-convert then sash. Its
runner reported SAME, DIFF or `CERR SBxxxx`.

f01-f05, f11, f13-f15, f17-f19, f22 and f24 were SAME on base and SB4030
on the branch. My change caused that regression, so fixing it was
mandatory.

The converter's response was already ruled:
- convert.rs records it: "DD#67 / SB4030: string→int disposition (DG,
  2026-09-14)… DG chose **abort**: emit `${i:?msg}`".
- DD#77 rules 1 and 5 apply that to every spelling that reads a value.
- DG's cell ruling of 2026-08-19 covers cells: "re: string-array cell; I
  would expect the same behavior as from a string variable."

The umbrella task's Int typing group carries an unruled recommendation,
"declare it `int`". The group covers e1c's `${a[$i]}` string index, cl8,
and s12's string-cell write. String-variable indexes and string-cell
writes therefore stay out of scope. A positional cannot be retyped, so a
disposition is its only compiling form.

### Baseline

Many cases failed on base and branch alike:
- c01-c08, c10-c18, f09, f10, f20 and t05 corrupted names:
  `${a:?…}[0]` is SB4035, and `${${a:?…}[1]}` and `${${x:?…}:-7}` are
  SB4047.
- c14 got SB4030 from a tree-sitter ERROR node in a C-style `for`
  initialiser.
- t01-t07 got SB4030, because the hoisted string `argN` reached
  arithmetic.
- f06, f07, f16 and f21 got SB5043. `strip_dollar` turned
  `[ $1 -gt 3 ]` into `(( 1 > 3 ))`, which drops the read and with it
  the function's arity.
- f08 and f23 got SB4030 for a non-integer index.
- f25 got SB4020. In a one-line function, `y=$(( z = $1 + 1 ))` was
  hoisted to a line before `f() {`, at top level, with the original kept.
  If it compiled, it would read the script's `$1`.

f12 (`${1:-0}`) and c09 (`declare -ai`) were SAME on both.

f26, `f() { echo $1; if [ $1 -gt 3 ]; then echo big; fi; }; f 4`, is
the silent form of the `strip_dollar` fault. Its `echo $1` keeps a read
of the argument, so it compiles, and `(( 1 > 3 ))` is false whatever the
argument. Base's output compiles with base's compiler and prints only
`4`, where bash prints `4` and `big`. The branch converts it to
`(( ${1:?argument 1 is not an integer} > 3 ))` and prints both.

### Fixes A-I

- **A.** `is_arith_assign_target` was true for every `unary_expression`.
  It is now true for a postfix expression, and for a unary one only with
  `++` or `--`. This fixes f18 and g05, a unary minus.
- **B.** The variable_name arm of `names_enclosing_read` now declines
  when its parent is an expansion or simple_expansion, or a subscript
  naming the node. This fixes c02, c05, c07, c12, f10 and f20.
- **C.** Positionals: a single digit 1-9 only, leaving `$0` and
  multi-digit positionals unchanged. The helpers are:
  - `positional_disposition`;
  - `positional_use`, with `PositionalUse` (Plain, Arith or Index);
  - `positional_at`.

  In a function, a read that needs an integer becomes
  `${N:?argument N is not an integer}`. At top level, the existing
  `positional_hoist` prefix line provides `argN`:

  ```
  argN=$(- arg N); attest argN [[ PLACEHOLDER ${argN} ]]  # MANUAL: tighten this predicate — sash-convert cannot know what $N must look like
  ```

  The read then becomes `${argN:?argN is not an integer}`, through
  `abort_disposition`. `positional_disposition`'s doc:

  > The disposition a single-digit positional read takes where an
  > integer is required: the abort form every other string read takes
  > (DD#30), named for the argument inside a function and for its hoisted
  > variable at top level, which is where the value lives there (see
  > [`positional_hoist`]).

  `positional_at`'s doc: "`$10` is `$1` followed by `0` in bash, but
  whether to read it that way is not settled, so it is not one."
- **D.** `in_map_key`: a map key gets no disposition.
- **E.** `cell_read`:

  | Cell | Converted to |
  |---|---|
  | string map | `${m[k]:?m is not an integer}` |
  | int map | `m["k"]` unbraced, `${m[k]}` braced |
  | string array | `${a[i]:?a is not an integer}` |
  | int array | `a[…]` or `${a[idx]}` |

  A map key is copied raw, except that a top-level `$d` becomes
  `${argd}`. An array index stays raw when it is a literal or an int
  name, and otherwise becomes `$(( … ))`.
- **F.** `convert_arith_cell` gained a subscript arm, for a bare `a[i]`
  in arithmetic.
- **G.** `convert_braced_cell` handles `${a[i]}` in arithmetic. It
  excludes `${#a[0]}`, `${!a[…]}` and the `@`/`*` subscripts.
- **H.** The text path:
  - `in_function` is threaded through subscript_expansion, subscript_key
    and arith_text_dispositions.
  - A map key, or a key that is one whole `$`-expansion, gets no
    disposition.
  - The new helpers are `dollar_read_len`, `is_single_expansion` and
    `matching_close`. All three are UTF-8-safe, and `matching_close`
    does not skip quotes.
  - `convert_error_node` pushes the hoist line for each `${argd:?` it
    references.
- **I.** `try_numeric_comparison` and `numeric_operand` replace
  `strip_dollar` and `is_simple_arith_operand`, which are deleted.
  convert.sh's 30.5a-c now expect `(( ${x:?x is not an integer} > 5 ))`,
  `<= 10` and `== 0`. `$10` falls to TooComplex. In a function, base
  converted `[ $10 -gt 3 ]` to `(( 10 > 3 ))`, which is always true. The
  branch leaves `[[ $10 -gt 3 ]]` under "# MANUAL: numeric comparison
  needs conversion to (( )) — operands too complex for auto-convert".

After A-I, 47 cases are SAME: c01-c09, c11, c12, c15-c18, f01-f24, f26
and t01-t07. Four still fail:
- c10, a string-cell write;
- c13, `$(( a[1]++ ))`, with SB4020;
- c14;
- f25.

The aborts name what failed:
- `f() { echo $(( $1 + 1 )); }; f abc` prints
  `./h1.bin: argument 1 is not an integer` and exits 1.
- t01 with `abc` prints `arg1 is not an integer` and exits 1.

`declare -i n=$1` converts to `int n=$1`, which is SB4030 on base too
(x11).

Left alone:
- `${a[$i]}` and `${a[i]}` with a string `i` outside arithmetic (57.86
  and 57.91 are unchanged);
- string-cell writes;
- environment-variable keys (SB5018);
- multi-digit positionals;
- `$#`, `$?` and quoted operands in numeric tests, which stay TooComplex
  (57.6a/b).

The operator-form index in `a=(3 4); i=1; echo "${a[i]:-d}"` is also
left unchanged, and is SB4030 "non-integer index". Fixing it needs a
patch over the key's byte range alone.

### Nested subscripts, balance, hex and `==`

- **Nested routing.** I removed subscript_key's nested branch.
  `${a[a[0]]}` becomes `${a[$(( ${a[0]:?a is not an integer} ))]}`.
  57.88 and 57.176 are updated.
- **Balance.** subscript_expansion now requires the first `[` to close
  at the final `]`. Base garbled several forms:
  - the unquoted merged ERROR `${a[b[i]]} ${a[b[$i]]}` became
    `${a[${b[i]]} ${a[b[$i]}]}`, SB4047, with no marker;
  - `${a[5]:-]}` became `${a[$(( 5]:- ))]}`;
  - `${a[i]:-[d]}` and `${a[1]%]}` were garbled likewise.

  All of these are now left alone.
- **Hex.** Base read a hex index's `x1` as a variable, giving
  `${a[$(( 0${x1:?x1 is not an integer} ))]}` (SB4020). The branch gives
  `${a[$(( 0x1 ))]}`, which prints 4. This fix is incidental.
- **`==`.** `contains_arith_assignment` read the second `=` of `==` as an
  assignment. So base hoisted `x=1; y=$(( x == 2 ))` and got SB5007
  "comparison x == 2 as bare statement has no effect", where bash prints
  0. It was also m9's trigger: m9 lost its spurious
  `(( $( [[ $? == 0 ]] && echo 1 ) + 1 ))` line. A lone `=` still hoists.

### The ERROR marker

`convert_error_node` passes an ERROR node's text through under a
`# MANUAL: could not parse` note. It recurses deliberately: "Recursion
continues so recognizable inner constructs still get converted". The
note always said "passed through unconverted", which overstated the case
whenever the recursion converted something inside.

The new `annotate` parameter means only the outermost ERROR is
annotated. Its note says "passed through; the parts inside it that did
parse were converted" when patches grew during the walk, and otherwise
"passed through unconverted". Of my probes, q1 and mg get the partial
wording, and q3, q4 and q5 keep "unconverted". q4's CHECK line still
precedes its MANUAL line.

For the quoted form q1, base gave `${a[${b[i]}]}` and the branch gives
`${a[$(( b[i] ))]}`. 57.173 and 57.177 assert only the
`# MANUAL: could not parse` prefix. The done task
[convert-silent-passthrough-on-parse-error](../tasks/convert-silent-passthrough-on-parse-error.md)
gains an addendum:

> **Journal 726: the note's wording now follows that recursion.** When a
> construct inside the span converted, the line under the note no longer
> matched the span it quotes, yet the note still said "passed through
> unconverted". It now says "passed through; the parts inside it that
> did parse were converted" in that case (spec `57.257`; `57.252` is the
> verbatim control).

### Converter specs

The 26 ids 57.236-261 are native-only, and convert.sh's plan moves from
394 to 420. spec.db's highest native 57.x id was 235, so none is reused.
57.259-261 close gaps the converter matrix found (see Reversion
controls).

| Id | Pins |
|---|---|
| 57.236 | a function positional in arithmetic: `f 4` prints 5 |
| 57.237 | a top-level positional through `argN`: 21 gives 42 |
| 57.238 | the abort names the argument |
| 57.239 | `a[$1]=x` writes the cell: `10 x 30` |
| 57.240 | `${a[$(( ${1:?…} ))]}`: 30 |
| 57.241 | a string cell in arithmetic: 8 |
| 57.242 | an int cell stays bare |
| 57.243 | the map key `foo-bar` gets no disposition: 5 |
| 57.244 | a string map cell: 6 |
| 57.245 | an int map cell: 6 |
| 57.246 | `[[ $x -gt 5 ]]`: `yes` |
| 57.247 | unary minus (g05): -3 |
| 57.248 | a nested cell: 2 |
| 57.249 | a nested cell with a positional: 3 |
| 57.250 | an existing `${1:?need n}` is untouched |
| 57.251 | `(( $1 > 2 )) && echo big` |
| 57.252 | the unquoted merged form passes through verbatim, with the full "— passed through unconverted" |
| 57.253 | `${a[5]:-]}` prints `]` |
| 57.254 | a hex index: 4 |
| 57.255 | `==` in `$(( ))`: 0 |
| 57.256 | m9 has exactly one `echo 1` line |
| 57.257 | the quoted q1 gets the partial wording, and no "unconverted" |
| 57.258 | `cv713_roundtrip 'a=(3 4 5); b=(1 2); i=0; echo "${a[b[i]]}"' 4` |
| 57.259 | `f() { if [ $1 -gt 2 ]; …; }; f 4; f 1` prints `big`, then `small`; a function-only numeric test |
| 57.260 | `declare -A m=([k]=5); echo $(( m[$1] + 1 ))` with the argument `k` prints 6, through `${m[${arg1}]:?m is not an integer}` |
| 57.261 | `a=(1 2 3); echo ${a[a[$1]]}` with the argument 1 prints 3, and still requests the top-level hoist |

On base, 57.258's program converted to `${a[${b[i]}]}`, which is
SB4030.

### The catalogue recheck

[bug-convert-output-fails-to-compile](../tasks/bug-convert-output-fails-to-compile.md)
gains "## Recheck, journal 726". I converted and compiled every row
twice: with base's converter and compiler, and with the branch's. The
results:
- g05 (57.247), lc1 (`0cd09a7b`) and ev1 (`421f0db0`) now print bash's
  output.
- cl2 now fails with SB5011, cl1's code.
- k2, k3 and nb1 carry "too complex", and gate 2 names k2 and k3.
- cl11 carries `${i:?…}`, and m9 meets gate 3.
- The catalogue held 45 rows, not 46.
- The Fix section names `convert_function_args`.

New rows:
- op, ek, lc2, ev2, ev3 and bh;
- the arithmetic side-effect group, h1, f25 and h2.

`convert_arith_side_effect` (from `4f15ea84`) pushes `(( inner ))` as a
prefix line and never patches the expansion; its `_patches` is unused.
So it copies the side effect rather than moving it, and SB4020 rejects
the original. 57.10 asserts only that `(( x=10 ))` appears. `<<=` and
`>>=` do not hoist. The function's doc comment is orphaned above
`length_expansion`'s. The recheck recommends moving the side effect,
`(( z = 4 + 1 ))` then `y=$(( z ))`; DG has not ruled.

The recheck records three fixes: hex (57.254), `==` (57.255-256), and
the quoted nested cell (57.258). Three cases are not rows:
- c14, `for (( i = a[0]; i < 5; i++ ))`;
- g09, `$(( a[a[0]-2] ))`;
- 57.252's ERROR nodes, which are passed through.

The section ends: "FLAG for DG: journal 726's additions to the Fix
section are not yet ruled either: the index disposition, lc2's
continuation, the environment modifiers, `base#` literals and the 57.10
move."

My own edge corpus, g01-g28 in /tmp/cvc/g, found:
- g06 (`16#1`) is a new SB4035 gap.
- g09 is an ERROR passthrough.
- g20 is in cl1's family.
- g27 (the merged ERROR) and g28 (`${a[1]%]}`) are correct MANUAL
  declines.

## Specs

| File | New ids | Plan |
|---|---|---|
| arithmetic.sh | posar.1-11, sx.51-70 (31) | 516→547 |
| types.sh | 75.245-251, dflt.1, aseam.1-7 (15) | 604→619 |
| var_modifiers.sh | rjr.1-27 (27) | 199→226 |
| errors.sh | e.dd46.t8-t14 (7) | 714→721 |
| glob_splat.sh | gs.66-78 (13) | 85→98 |
| optional_args.sh | 84.88-90 (3) | 102→105 |
| taint.sh | 60.73-80 (8) | 596→604 |
| taint_switch.sh | bkstp.29-33 (5) | 77→82 |
| convert.sh (native only) | 57.236-261 (26) | 394→420 |

That is 109 dual-mode ids and 26 native-only ones, 244 test ids a sweep.
In all nine files `plan` equals the `chk` count.

Strengthened or rewritten:
- sx.33, sx.46 and sx.48;
- 75.4-6;
- 80.34, 80.34b and 80.92;
- 0.10 and csc.34;
- 25.4, 25.5, 25.9 and 27.5;
- 30.5a-c;
- 57.88, 57.176 and 57.252;
- the 47 migrated specs (see "The `${N:?}` migration").

58.37's comment is corrected. Thirteen spec files changed. In
functions.sh, pipe_functions.sh, return_kinds.sh and subscript.sh only
existing specs changed, so their plans did not. Both collision checks,
and plan against `chk`, were clean after each of my batches.
coverage.sh's plan 371 against 369 `chk` tokens is its known
variable-id loop.

## Negative control

**Compiler, first batch.** new.sh was a scratch file holding 41
arithmetic and types checks:
- posar.1-11, sx.33 and sx.51-69;
- 75.4-6 and 75.245-249;
- two scratch ids, which became 75.250 and 75.251.

All 41 passed on the branch in both modes. On `sash.base`, 34 were red
and 7 green. The record does not name the base run's mode; the outputs
below include native codegen ICEs. The 7 are positive controls that pass
on both: posar.9-11, sx.63, sx.64 and the two that became 75.250-251.

Base's outputs:
- posar.1-7 converted silently: `x=0`, 4, `big`, `x=7`, `1 2`, 6 and 20.
- posar.8 advised "Declaring `int 1=…`".
- sx.51, sx.53 and sx.56 hit the `literal_name_of` ICE. sx.52 got "no
  codegen slot for `3_0`", and sx.54-55 "ICE: undefined arrlen: 3".
- sx.57-60 panicked: "argument count 2 is outside 1..=1 after
  validation".
- sx.61-62 got the old advice.
- sx.65-69 got SB4020 "expected `)` in arithmetic expression".
- 75.245 and 75.246 quoted `${#a}` and offered `$(len a)`. 75.247-249
  offered `$(len 1)`, `$(len @)` and `$(len a:-x)`.

rjr.1-27 ran on `sash.base` natively: 25 red. rjr.22 and rjr.23, the
positive controls, were green.

80.34, 80.34b and 80.92 I probed on base outside the harness. 80.34 and
80.34b still advise "Declaring `int 1=…` also works when the value is
an integer by construction", which both specs refuse. 80.92 gets "the
`${#…}` length sugar (`${#}`) is retired — use `$(len )` in value
context or `(len )` inside `$(( ))`", where the spec requires
"(`${#[0]}`) is retired" and no "(len )". So all three would be red.

**Compiler, later batches.** Natively on base, every new negative is red
and every control green:
- the 31 negatives: e.dd46.t8-t14, 84.88-90, gs.66-76, dflt.1, 60.73-77
  and bkstp.29-32;
- the 5 controls: gs.77, 60.78-80 and bkstp.33;
- aseam.1-4 red, and the controls aseam.5-7 green.

Base also fails 75.4-6 and 75.245-249, as the SB4038 advice specs
should. The per-program base outcomes are in the sections above. Many
are panics, which the harness shows only as a missing code (Findings).

**Converter.** I converted each spec's program with base's converter and
compiled the result with the current sash:
- 24 of the 26 ids are red. The output for 57.236-241, 57.243-249 and
  57.251 fails to compile, with SB4030, SB4035 or SB5031. 57.252 and
  57.254-257 were red when I wrote them. 57.253 converts to
  `${a[$(( 5]:- ))]}` (SB4047), 57.258 to `${a[${b[i]}]}` (SB4030),
  57.260 to `${m:?m is not an integer}[$arg1]` (SB4035), and 57.261 to
  `${a[${a[$1]}]}` (SB5024). 57.259 converts to `(( 1 > 2 ))`, so `f`
  no longer reads its argument, and `f 4` draws SB5043 "function 'f'
  takes exactly 0 arguments but was called with 1".
- 57.242 (an int cell stays bare; prints 8) and 57.250 (`${1:?need n}`
  untouched; prints 5) stay green. They guard the new paths.

A stub in the branch converter, `if false && patches.len() > before`,
turned only 57.257 red. I restored the source and confirmed it with
`cmp`.

## Reversion controls

Each fix got an environment-gated stub in the working source, and both
matrices ran natively.

**Compiler.** 11 variants, the ten stubs and an unstubbed control, each
ran 13 files: arithmetic, types, var_modifiers, subscript, errors,
functions, pipe_functions, return_kinds, optional_args, coverage, taint,
collparam and scope. That is 143 runs. The control was green in all 13.

| Stub | What it breaks | Red |
|---|---|---|
| REV_STRICTN | strict `$N` in arithmetic | posar.1-7 |
| REV_P23 | the positional index advice | posar.8, 80.34, 80.34b |
| REV_RJR | `check_rejected_reads` | rjr.1-21, rjr.26, rjr.27 |
| REV_YNI | `yields_no_int` | sx.14, rjr.24, rjr.25 |
| REV_ICEA | the sexpr `len` operand check | sx.51-56 |
| REV_ICEB | arity in `(( … ))` roots | sx.57-60 |
| REV_ADVC | the advice C texts | sx.61, sx.62 |
| REV_K08 | the sexpr `Spelling` text | sx.33 |
| REV_SB4038 | per-class length-sugar advice | 75.4-6, 75.245-249, 80.92 |
| REV_M1 | error tokens as sexpr operands | sx.65-69 |

The specs that stay green under their own stub are the positive
controls: posar.9-11, sx.63, sx.64, 75.250-251 and rjr.22-23. No stub
turned another fix's spec red. I had predicted sx.64 red under K08, but
it is k08's positive control.

**Converter.** 15 variants, 14 stubs and an unstubbed control, each ran
nine files: convert, capture_cond, cli, commands, compiler, errors,
misc, signals and var_modifiers. The control was green in all nine.

| Stub | Red |
|---|---|
| CEQ | 57.255-256 |
| BAL | 57.252-253 |
| NEST | 57.88, 57.176, 57.248, 57.249, 57.257, 57.258 |
| POS_SE | 57.236-239, 57.251 |
| POS_TXT | 57.249 |
| CELL | 57.241, 57.244, 57.245 |
| MAPKEY | 57.243 |
| UNARY | 57.247 |
| NUMTEST | 30.5a-c, 57.246 |
| HEX | 57.254 |
| POS_KEY | none |
| POS_NUM | none |
| POS_MAP | none |
| POS_ERR | none |

NEST's six all pin the nested-cell routing: I had tightened 57.88 and
57.176 on this branch, and 57.257's expected line contains the routing.
Under CELL, 57.242's int-cell control stays green.

Four stubs turned nothing red:
- **POS_KEY** was redundant. Its branch in `subscript_key` duplicated
  `positional_read`'s Index arm. The outer whole-node patch sorts first,
  and `apply_patches` drops the inner one, so the stub changed only an
  extra `# was:` annotate line. I deleted the branch.
  `positional_at` and `positional_disposition` still have four other
  callers, so nothing became dead.
- **POS_NUM, POS_MAP and POS_ERR** were gaps, and 57.259-261 close
  them. I checked each stub's failure before writing the spec. POS_NUM
  turns `[ $1 -gt 2 ]` into `(( 1 > 2 ))`, which is SB5043. POS_MAP
  leaves `${m[$1]:?…}` at top level, which is SB5024 now and was the
  compiler's map-key ICE until this branch (see "One walk for SB5024 and
  SB5045"). POS_ERR drops the hoist, so the program compiles and aborts
  at run time with "arg1 is not an integer".

A second, focused matrix (crun2) ran convert.sh alone after the
deletion, and every result matched the prediction:

| Variant | Red |
|---|---|
| none | none, 420/420 |
| POS_SE | 57.236-240, 57.251 |
| POS_NUM | 57.259 |
| POS_MAP | 57.260 |
| POS_ERR | 57.261 |

With POS_KEY gone, 57.240 now turns red under POS_SE.

I restored validate.rs, type_check.rs, parse/parser.rs and parse/arith.rs
from the clean copies, and `cmp` reported them identical. For convert.rs
I copied the clean file back and deleted the POS_KEY branch again. None
of the five holds a `REV_` stub.

I ran no per-arm stubs for the later fixes: the positional walk, the
slurp path, the sibling walkers, capture recursion and the seam. Their
specs' negative control is base.

## Complexity

Before the gate sweep I simulated the pre-commit complexity gate over the
branch diff. Five touched functions were over its bars, which at that
commit were cc > 10.459 and cog > 4.198. Each was a pure restructure; no
message changed.

| Function | File | Before (cc/cog) | Split into | After (cc/cog) |
|---|---|---|---|---|
| `classify_length_sugar` | parse/parser.rs | 11/9 | `named_length_sugar` (8/1), a tuple match | 4/3 |
| `int_operand_message` | type_check.rs | 8/5 | `int_operand_phrase` (5/1) and `command_example_args` (2/2); it now matches on `Spelling` | 4/2 |
| `array_index_error` | type_check.rs | 6/7 | `var_index_error` (5/3), which matches on `(positional, is_declared_str)` | 5/3 |
| `arith_intrinsic_complaint` | validate.rs | 7/6 | `arith_operand_shape_complaint` (5/1), which matches on the name and indexes `args[0]` only for `len` and `strlen` | 3/1 |
| `walk_param_names_in` | validate.rs | 8/7 | `walk_param_names_seq` (2/1) and `stmt_own_param_names` (3/1) | 4/2 |

Re-simulated, the gate found no failure among 64 touched functions. The
simulation covered only complexity; the real hook also runs clippy,
which refused commit B (see "Corrections and lapses").

## Findings

**Base panics never reach a spec's `$err`.** common.sh filters the
compiler's stderr through
`grep -E '^\S+:[0-9]+:[0-9]+:|^sash:|: (ICE|tainted)'`. Base's t8
program exits 1 printing:

```
thread 'main' (…) panicked at sash/src/codegen/types.rs:343:28:
ICE: undefined array:
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
-c:ICE: undefined array:
```

None of the four lines matches. The location does not start its line,
and neither ICE line has the `: ` before `ICE` that the filter needs. So
on base each panic in the tables above shows only as a missing SB code.
A negative that asserted no code, or asserted `$rc` alone, would pass a
panic.

**Base's C backend miscompiled `$(<$#)` silently**, emitting
`sash_table_len((SashTable*)"")` where native panicked (e.dd46.t12, in
"One walk for SB5024 and SB5045"). The branch rejects the program with
SB5024, so no backend reaches it.

**Ten runtime-message guards are stale.** These checks assert their
`$rerr` message only in native mode:
- pex.7, dsp.4, gs.58 and pf.12;
- dd78.11 and dd78.12;
- vm.req2, vm.req3, vm.req8 and vm.req9.

I compiled and ran all ten programs in both backends. Each pair matched
in rc, stdout and `$rerr`, apart from the program-name prefix.
`_run_sash_c` captures `$rerr`, and c-dd55-abort-channel is done. Filed
as
[stale-native-only-runtime-message-guards](../tasks/stale-native-only-runtime-message-guards.md)
(P4, cleanup).

**A string key in arithmetic draws two reports in a function.** Take
`fn f { map m=([k]=5); echo $(( m[$1] + 1 )) }`. Base reported SB4030
with only the map advice, a "wholly quoted key `m["key"]`". The branch
adds the positional SB4030, both at 1:28. `m["$1"]` reports the same on
both binaries, with only "string cell `m[…]`". At top level the program
now draws SB5024 alone: "$1 is function-local — use $(arg 1) at top
level".

**p16 no longer reports SB4016.** SB4016 is raised in the transform,
after the type check exits. So this is masking by batch order, not a
lost check.

**A walk built from `direct_exprs` misses `(( … ))`.** Four walks have
been composed that way without the compensation: journal 710's
`subscript_subjects` and this entry's `check_scalar_splat`,
`check_len_in_stmt` and `check_argv_splat_stmt`. Three were live bugs on
their own (see "The `(( … ))` seam").

**The SSA backstop never checks a whole value's taint.** Under
`--no-taint-cst`, an inline slurp or `$(- getenv …)` capture at a sink
compiles and runs (see "A slurped path is an escape"). Filed as
[ssa-backstop-inline-taint-sources](../tasks/ssa-backstop-inline-taint-sources.md).

**Base's `${m[@a]}` joined the array into the key**, so `a=(p)` read 5
and `a=(p q)` fell to the default (see "Sibling walkers made total").

**A converter ERROR note says "unconverted" over a converted line.**
Base and branch give the same output:

```
# MANUAL: could not parse `() { a=(1 2 3); echo "${a[a[$1]]}"; }; f 1` — passed through unconverted
f() { array a=(1 2 3); echo "${a[a[$1]]}"; }; f 1
```

`a=(1 2 3); x=${a[a[$1]]}; echo "$x"` does the same over
`array a=(1 2 3); …`. The `array ` keyword comes from the names
collector's `finish` (convert.rs:4205), which runs before the walk, so
its patches are already in the vector when `convert_error_node` takes
the `patches.len() > before` count (convert.rs:608). So this entry's
wording fix, and the addendum in convert-silent-passthrough-on-parse-error,
miss keyword insertions. The positional nested cell inside an ERROR span
falls under the limitation that task left alone on 2026-09-27, which no
open task owns. Both programs fail to compile (SB4030 and SB5024), so no
wrong program results. I have not fixed either; both are filed as
[bug-convert-error-note-misses-keyword-insertions](../tasks/bug-convert-error-note-misses-keyword-insertions.md).

**`if (( 1 << 64 ))` is false.** A shift of 64 or more gives 0. This
appears deliberate, and I did not pursue it.

**`[[ $x == /* ]]` does no glob matching**, by design: DD#62 and DD#66
make `==` exact equality.

## DDs, docs and tasks

- DD#58: the canonical `add` reads `${1:?}` and `${2:?}`.
- DD#75 §2 has struck text and replacements for the length-sugar advice
  and the converter sentence.
- DD#141's record,
  [DD141-named-parameters](../decisions/DD141-named-parameters.md), is
  filed with this entry. Its implementation follows in a later one.
- docs/tour/tour.md, docs/tour/README.md (regenerated) and docs/IR.md.
- New tasks:
  - [bug-arith-unknown-byte-numeric-literal-message](../tasks/bug-arith-unknown-byte-numeric-literal-message.md)
    (P4, bug);
  - [bug-braced-special-parameter-advice](../tasks/bug-braced-special-parameter-advice.md)
    (P4, bug). `${#}`, `${?}` and `${-}` are reported as parameter
    operators (SB4034), `${!}` as indirect expansion (SB4003) and `${$}`
    as naming no variable (SB4047). The codes are deliberate, so the task
    is the text only.
  - [stale-native-only-runtime-message-guards](../tasks/stale-native-only-runtime-message-guards.md)
    (P4, cleanup);
  - [ssa-backstop-inline-taint-sources](../tasks/ssa-backstop-inline-taint-sources.md)
    (P3, compiler), with a FLAG;
  - [bug-convert-error-note-misses-keyword-insertions](../tasks/bug-convert-error-note-misses-keyword-insertions.md)
    (P4, bug), which also records the positional nested cell;
  - [dd141-named-parameters](../tasks/dd141-named-parameters.md),
    DD#141's implementation.
- Updated tasks:
  - [bug-convert-output-fails-to-compile](../tasks/bug-convert-output-fails-to-compile.md),
    the converter umbrella, with "## Recheck, journal 726";
  - [convert-silent-passthrough-on-parse-error](../tasks/convert-silent-passthrough-on-parse-error.md),
    with an addendum on the note's wording;
  - [arithtest-compensations-beside-direct-exprs](../tasks/arithtest-compensations-beside-direct-exprs.md),
    with the census and a FLAG;
  - [getters-still-ending-in-a-wildcard](../tasks/getters-still-ending-in-a-wildcard.md),
    with a correction;
  - [sweep-private-duplicates-of-shared-walkers](../tasks/sweep-private-duplicates-of-shared-walkers.md),
    with the positional pair, `check_scalar_splat` and the
    double-reporting `check_elide_arith`;
  - [audit-validate-wildcard-escapes](../tasks/audit-validate-wildcard-escapes.md),
    "five of the suspects were live", with the four unprobed walkers;
  - [audit-dd24-use-site-list](../tasks/audit-dd24-use-site-list.md),
    with the slurped path;
  - [ssa-taint-full-backstop](../tasks/ssa-taint-full-backstop.md), with a
    2026-12-20 note.
- [bug-reserved-names-in-arithmetic](../tasks/bug-reserved-names-in-arithmetic.md)
  and [bug-multi-digit-positionals](../tasks/bug-multi-digit-positionals.md)
  are unchanged and open. The first awaits a check of its gate rows; the
  second awaits DG's choice.
- status.md gains a Focus entry and a Just-completed bullet, and its
  "Last recorded gate" now describes this entry's gate. The gate
  regenerated its mk-status block.

## Decisions made without asking

Each is reported for DG's veto.

Rejected reads:
- I followed bug-reserved-names-in-arithmetic's proposed fix, which DG
  had not ruled on.
- `collection_operands` is separate from the Collect/Discard visitor,
  where the task proposed a shared one.
- `keys` and `slice` operands get the read rule in Rejected mode only.
- No Append arm, so `SECONDS+=1` stays SB5050, and no opt-out for
  `${HOME:-x}`.
- `yields_no_int` leaves a non-int callee's bare operand unchecked. Four
  diagnostics move to SB4030 or SB5018 as a result.
- I rewrote 0.10 and csc.34 so that the rule they pin is the one that
  reports.
- The `rjr` and `posar` id prefixes.

Strict `$N`:
- One shared `ir::positional_arg_index` (1-9) for the type checker, the
  parser and the transform. The arity scan and SB5024 keep their own
  classifiers, left to bug-multi-digit-positionals.
- The SB4030 and p23 wordings.

ICEs and advice:
- ICE A reuses the command form's SB5062 text rather than a new message.
- ICE B extracts `check_arith_intrinsic_calls`.
- Advice C's two texts.
- k08's `Spelling` parameter and its sexpr text.

SB4038:
- I fixed SB4038 on this branch. Multi-digit positionals get the generic
  text.
- DD#75 §2 is amended to match.

M1:
- `is_func_arg_start` admits UnterminatedBrace, which cannot arrive
  there, to match `parse_primary`.
- M2 and the braced specials are filed rather than fixed here.

The positional walk:
- I fixed the map-key ICE on this branch, by merging SB5024's and
  SB5045's walks into `walk_program_param_names`, rather than patching
  each copy.
- I deleted the unit test `check_positionals_arith_rejects_prefix_incdec`
  with its helper. Two other ICE tests still pin the invariant.
- At top level SB5024 and SB5045 now shadow SB4030, SB5043 and SB5050.

The sibling walkers and captures:
- I made `check_elide_expr`, `check_argv_splat_expr` and
  `walk_value_default` total rather than replace them with a shared walk.
- A splat in an index is a scalar position, under DD#69 rule 5:
  `${b[@a]}` moves from SB4030 to SB5025, and `${m[@a]}` no longer joins.
- `check_elide_arith` takes the roots, so SB5046 reports once.
- `check_argv_splat_stmt` recurses from every arm, so SB5025, SB5026 and
  SB5032 now reach a capture's producer.

The slurped path:
- The fix is a front-end arm plus a narrow backstop read, following the
  mkdtemp precedent.
- I filed the whole-value residual rather than widen the backstop here.

The seam:
- `check_scalar_splat` and `check_len_in_stmt` move to
  `walk_own_exprs`.
- The nested int default is checked at the end of
  `check_arith_expr_rules`, through `walk_arith_value_defaults`, and
  `walk_pe_default` is split for it.

Specs and docs:
- The migration uses an empty `${N:?}` message.
- posar.11 is kept as a positive control beside posar.9-10.
- posar.10 asserts the runtime message in both modes.
- The scratch r1 and r2 became 75.250 and 75.251.
- The homes and id blocks of the later specs: e.dd46.t8-t14, gs.66-78,
  84.88-90, dflt.1, aseam.1-7, 60.73-80 and bkstp.29-33.
- The tour's new sentence.

Converter:
- The messages: "argument N is not an integer" in a function, and
  "argN is not an integer" at top level.
- The cell dispositions: int-map quoting, raw map keys, and an Index use
  for `a[$1]=x`.
- Nested routing.
- The balance check, with `matching_close`, which also admits keys like
  `b[1]+c[2]`.
- The `==` fix, and the incidental hex fix.
- The ERROR-marker wording.
- Deleting `strip_dollar`, and the new 30.5a-c expectations.
- Deleting the POS_KEY branch.
- The gap specs 57.259-261.
- Tightening 57.252.
- Cataloguing the side-effect copy and leaving `<<=`/`>>=` unfixed.
- The other catalogue additions.

## FLAG for DG

- **Writes and declarations of rejected names**, the task's own FLAG:
  "should writes and declarations of reserved/environment names be
  rejected? `int RANDOM=4` prints [4], `int HOME=3` prints [3], and
  `(( SECONDS++ ))` compiles. DD125's reserved set does not cover these
  names, and DD79 Part 2 governs only SB5031."
- SB5017's `$RANDOM` message could point at the `random` intrinsic.
- **Batch-order co-reporting.** Batch order now decides which code a
  program reports, or whether two report together:
  - d11, d79 and d82;
  - 0.10, csc.34 and qhead.6;
  - p16, where SB4016 is masked;
  - c05, now SB4045;
  - q7, with two reports at one column;
  - top-level SB5024 and SB5045 over SB4030, SB5043 and SB5050;
  - under `--no-taint-cst`, SB4030 where SB5020 reports in a normal
    compile.
- In Flag mode, `keys` and `slice` operands keep journal 695's SB4030.
- The code shifts: rjr.24-25's sexpr operands from SB5031 or SB5056 to
  SB4030, and `${b[@a]}` from SB4030 to SB5025.
- Discard mode may miss `(( _ += 1 ))` and `(( _++ ))`; unprobed.
- `arith_to_ssa`'s unbound fallback could become an ICE once
  bug-digit-led-names and bug-multi-digit-positionals land.
- The ICE A SB5062 text and k08's sexpr text.
- DD#58's example needs `${1:?}` until DD#141 lands.
- M2, the braced specials, and M1's unreachable admission.
- SB4038 advises `$(strlen $HOME)` for `${#HOME}`.
- **The harness hides panics.** Its `$err` filter drops a panic's lines,
  so a base panic reads as a missing code. Should the filter keep
  `panicked at`, or should a spec assert the absence of a panic?
- **Base's C backend compiled `$(<$#)` into a table read through a
  string literal**, where native panicked. The front end now rejects the
  program. Whether the C backend should also refuse an empty table
  name, as native's ICE did, is open.
- The stale native-only guards.
- **The slurp escape and the backstop deferral.**
  ssa-backstop-inline-taint-sources: "FLAG for DG: the condition did not
  hold until journal 726." DG's 2026-09-12 ruling deferred
  defense-in-depth "So long as all scenarios are caught by the earlier
  taint pass". The reopening condition, which I wrote, says a front-end
  hole makes the backstop urgent again, and the slurped path was one. As
  I read the ruling, the deferral stands again now that the hole is
  closed; whether one escape changes that is DG's call.
- **The `direct_exprs` seam.** arithtest-compensations-beside-direct-exprs:
  "Four walks have now been composed from `direct_exprs` without the
  compensation… Three of the four were live bugs on their own." Whether
  `direct_exprs` should yield ArithTest's payloads remains DG's choice.
- **DD#24's position list.** As I read the 2026-08-26 amendment, it does
  not name a `$(<…)` path, the analogue of an input redirect target.
- **The unprobed walkers.** `check_value_cmdsub_reads`,
  `check_subscript_types`, `validate_expr` and `check_unquoted_glob` were
  not probed. audit-validate-wildcard-escapes also records a hypothesis:
  at a command argument the slurp's SB5020 co-fires, which may be why
  journal 423's squares read clean.
- Converter:
  - the message choices and the cell design, including raw map keys;
  - nested routing;
  - the POS_KEY deletion;
  - `base#` literals (g06);
  - environment-variable keys;
  - the ERROR-node gaps (c14, g09) and the operator-form index (op);
  - **the ERROR note over a converted line**: `"${a[a[$1]]}"` in a
    function passes through with "unconverted" over an inserted
    `array `. Filed, with the positional nested cell, as
    bug-convert-error-note-misses-keyword-insertions;
  - quoted numeric operands staying TooComplex;
  - f25's hoist;
  - the umbrella's unruled Fix groups and journal 726's additions;
  - the ERROR wording.
- Still open from before:
  - the held-descriptor FLAG (I recommended option 2);
  - the multi-digit choice (I recommend (a));
  - journal 725's veto items;
  - closing bug-reserved-names-in-arithmetic once its gate rows are
    checked.

## Corrections and lapses

- **sx.14 was my regression.** The first rejected-reads walk told
  `(getenv HOME)` to "use $(getenv HOME)". The sentinel's sweep caught
  it, and `yields_no_int` fixed it.
- **My co-firing list was partly wrong.** I listed rec.7, rec.8 and
  gflow.19, .28 and .31 as co-firing the positional SB4030. The
  differential found their diagnostics unchanged. Only sx.46 and sx.48
  co-fire.
- **Deleted probes.** `rm -f r*.sb` deleted the `len` ICE probe sources
  (l, m, n and q were already gone). I rebuilt them in
  `/mnt/dg/intargs/ice/`.
- **Corpus artifacts.** As I first wrote them, g01, g03 and g12 read
  only `$2`, and g01 and g03 drew SB5044. They now read `$1`, called as
  `f 1`. g26 had a `+set` that drew SB4034, which I dropped.
- **`SPEC_TSV=1`.** A reversion run set it as if it were a flag, but
  SPEC_TSV is a path, so the run wrote a stray `spec/1`. I deleted it.
- **Late formatting.** `cargo fmt` found 17 late diffs, 15 in convert.rs
  and 2 in validate.rs. I applied them; the pre-commit hook enforces
  formatting.
- **Wrong predictions.** I predicted sx.64 red under REV_K08; it is
  k08's positive control. An earlier summary of mine named sx.63, which
  is advice C's. The first NEW estimate, 151, predated the later specs;
  the plans now give 244.
- **Masked probes.** My first arithmetic probes of the sibling walkers
  used a cell with no disposition, so SB4030 fired first and hid them.
- **Two earlier claims of mine were wrong.** The 2026-12-12 grooming's
  "len is SB4035": SB4035 rejects a `$( … )` directly in arithmetic, not
  in a root's cell index. And getters-still-ending-in-a-wildcard's "not
  a live gap today".
- **A comment ran ahead of its fix.** `check_argv_splat_expr`'s
  "Statement recursion reaches a capture's producer" was untrue until
  the capture recursion landed.
- **Two spec comments overstated base.** errors.sh's e.dd46 header and
  84.88 blamed the SSA lowering. They now say "`$1` PANICKED both
  backends there and `$#` the native one, which the C backend compiled
  into a table read through a string literal" and "both backends
  PANICKED".
- **The stale-guards task's date** said "Found 2026-12-18". It is now
  2026-12-20.
- **My complexity simulation was not the hook.** It ran only the
  complexity gate. The hook's clippy (`--tests -D warnings`) refused
  commit B for `manual_strip` in the converter's new `map_key`.
  `strip_prefix` replaced the manual slice with the same behaviour. That
  change postdates the gate's sweep, so I re-ran every spec file that
  drives sash-convert against the rebuilt binary, all green: convert.sh
  420/420 natively, errors.sh 721/721 in both modes, and capture_cond,
  cli, commands, compiler, misc, signals and var_modifiers in both modes.
  My first re-run captured fd 3 rather than stdout and counted no `ok`
  lines; `setup()` sends them to stdout.

Attribution: DG made these rulings:
- he observed the divergence;
- he chose B;
- he ruled that the calls decide and that annotation is all or none;
- he approved rejecting `$N` with named parameters;
- he chose strict literals;
- he directed the bug fix and DD#141 on a branch.

The DDs applied here record his earlier rulings, among them DD#16,
DD#30, DD#69 rule 5, DD#77, DD#91 and DD#128. So do the converter's
abort disposition (2026-09-14), the string-cell ruling (2026-08-19) and
the 2026-09-12 backstop deferral.
The rejected-reads design is the task's proposal, not yet ruled. The
fixes, messages, specs, controls and converter changes are mine, as are
the regression and lapses above.

## Evidence

Before the gate, natively and standalone, all 49 spec files were green
after the positional, slurp, sibling and capture fixes: 7,690 ok, 0 not
ok, so no existing spec relied on any of the escapes. That run preceded
the escape specs, the seam work, gs.78 and sx.70. Later standalone
runs, native and c, were green: errors 721, optional_args 105,
glob_splat 97 (before gs.78), types 619, taint 604 and taint_switch 82.
`mk -p 1 test` passed before the complexity refactors: units
321/29/34.

The plans give 244 first-ever ids: the 109 dual-mode ids in both modes
(218) and the 26 converter ids.

| Gate | Predictions | Rowids | Checks (native/C) | Passing | Sweep | Binary |
|---|---|---|---|---|---|---|
| 1 | NEW=244, FLIPS=0, RETIRED=0, TOTAL=plan (15036) | 8457476–8472511 | 15036 (7738/7298) | 15013; 0 failing, 23 skipped | 433 s, 2026-12-20 10:04:27Z–10:11:37Z | working tree on `b833e429` (rows record that hash); sha256 `3e1fd8b3b832c3d0…` |

The static checks passed: no duplicate chk ids, no variable-id
collisions, no file whose plan disagrees with its chk count, and an
empty SB census in both directions. The sweep exited 0, with 15036 rows
and 15036 distinct ids in its block, no failing check, and no file whose
run disagreed with its plan. The 23 skips are the C checks journal 725
also skipped: c:57.46a-c, c:jir.1-8, 12-18, 20 and 21, c:32.1-2 and
c:cap.95. There were no flips, retirements or ghosts, and exactly 244
first-ever ids. Per mode they were 60.x 8, 75.x 7, 84.x 3, aseam 7,
bkstp 5, dflt 1, e 7, gs 13, posar 11, rjr 27 and sx 20, 109 in all,
plus native 57.x 26. Both comparison controls passed, and the historical
cross-check counted 230 ids that differ from their first-ever status.
The `mk -p 1 test` inside the gate passed: 321 sash units, 29
sash-convert and 34 sash-expand.

The hooks passed on both commits: `cargo fmt --check`, clippy
`--tests -D warnings` over sash, sash-convert and sash-expand, and
`contrib/totality-check.py`. Commit A staged sash/src, so the complexity
gate measured it and passed; commit B staged none, so it had nothing to
measure. Commit B passed only after the clippy fix described under
"Corrections and lapses".

## Not exercised

- The opt-in QEMU gate, and coverage.
- Discard mode's `(( _ += 1 ))` and `(( _++ ))`.
- The reserved-names task's gate rows that no rjr spec pins: `join HOME`
  and `${0}`. I have no record of running its tables in both backends.
- Per-arm reversion stubs for the later fixes (see Reversion controls).
- The four unprobed walkers named above.

## Next

- DD#141, named parameters, on this branch.
- DG's replies to the FLAGs above.
- [bug-multi-digit-positionals](../tasks/bug-multi-digit-positionals.md),
  once DG chooses.
- Closing bug-reserved-names-in-arithmetic.
- ssa-backstop-inline-taint-sources, after DG's reply.
- bug-arith-unknown-byte-numeric-literal-message,
  bug-braced-special-parameter-advice,
  bug-convert-error-note-misses-keyword-insertions and
  stale-native-only-runtime-message-guards.
