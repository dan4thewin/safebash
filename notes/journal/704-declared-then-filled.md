title: "Declared, then filled"
date: 2026-12-11

# Declared, then filled

[`bug-sb4064-misdescribes-keys-splat`](../tasks/bug-sb4064-misdescribes-keys-splat.md)
(P3), filed while designing journal 702, came next in the chain. Its gate
asks that `array x=$(keys m)` name the out-param fill, as `array a=$(argv)`
names `argv a`. Meeting it meant rewriting the argv sentence too, and the
probes found a coupled fault on each side of it.

On `f5b6ef38`, with a map `m` holding `alpha`, `beta` and `gamma`:

| Program | Outcome on `f5b6ef38` |
|---|---|
| `array x=$(keys m)` | SB4064: "`x` is an array, so its value must be a `( … )` literal … write `x=(…)`" |
| `array x=(o)`, then `x=$(keys m)` | SB5025 and SB5090, for one mistake |
| `array x=$(argv 2)` or `int map y=$(argv)` | SB5025 with fixed text: "`array a=$(argv …)` is not an array snapshot … use the out-param form `argv a`, or `argv N a` to start at argument N" |
| `echo $(keys m[alpha])` | SB5062, beside SB5025 advising `for k in $(keys m[alpha])`, which SB5062 rejects |
| `echo $(keys 1)` | the same pair, advising `for k in $(keys 1)` |
| `array x=$(keys 1)` | SB4064 alone; SB5062 is never reached |
| `int map y`, then `keys m y` | SB4030 advising `map y = @{a:-EXTRA}`, which builds a string map |

SB4064's advice was a dead end: `array x=($(keys m))` is SB5025 (DD#75 §3).
The same dead end, `array a=($(argv 1))`, is why an argv splat had already
been deferred.

## Cause

SB4064 is `decl_shape_diag`'s, in the structural phase, which exits on error
before the semantic batch runs SB5025, SB5062 and SB5090. It deferred an
argv splat to SB5025 for exactly that reason, but its test was
`is_argv_splat_expr`, so a keys splat fell through to the scalar-shape
sentence. `assign_shape_deferred`, the statement form's equivalent for
SB5090, made the same test, so `x=$(keys m)` was reported twice.

SB5025's declaration sentence was one fixed string, quoting
`array a=$(argv …)` whatever had been written.

`keys_splat_map_name` took any literal operand as a map name. SB5062 accepts
exactly one spelling, `classify_operand`'s `Bare`, so `m[alpha]` came back
as advice in the very diagnostic beside SB5062's rejection of it. Deferring
declarations would have extended that to `array x=$(keys 1)`, advising
`array x; keys 1 x`. I found it by probe before landing.

`collection_fill_error` told every map target to convert pairwise. DD#99's
conversion yields strings, so for an int map it named a form that builds
the wrong kind.

## The fix

**Deferral.** Both shape checks now test `is_array_splat_source`: argv, and
every one-argument keys substitution. A keys operand that is not a bare name
is deferred too, which is what makes SB5062 reachable to name it.

**Declarations.** `check_argv_splat_decl` asks the new
`collection_decl_splat_diag` first and walks the value as before when it has
nothing to say. Its SB5025 quotes the declaration as written, through
`collection_decl_head` (`int map y=`), which SB5061's
`declaration_splat_diag` now shares instead of rendering its own. The fill
itself comes from `splat_fill`: `argv`, `argv 2` or `keys m`, also shared
with SB5027's `for_splat_source_label`. The repair depends on the kind:

| Declaration | SB5025 says |
|---|---|
| `array x=$(keys m)` | "… a command substitution does not yield an array; use the out-param form: `array x; keys m x`" |
| `array _x=$(keys m)` | "… use the out-param form: `keys m _x`" |
| `int array x=$(keys m)` | "… and the out-param form `keys m k` fills a string array; fill one and convert its elements explicitly" |
| `map y=$(keys m)` | "… fill an indexed array with `keys m k` and convert it pairwise (DD#99): `map y=@{k:-EXTRA}`" |
| `int map y=$(argv)` | "… an int map is built from `([key]=value)` pairs or by assigning its cells: `y[key]=value`" |

**Why `array x;` stays.** A fill appends to an ordinary array (DD131), and a
declaration starts one empty. Run twice in a loop, with three keys:

| Loop body | Prints |
|---|---|
| `keys m x` | `1 3`, `2 6` |
| `array x; keys m x` | `1 3`, `2 3` |
| `keys m _x` | `1 3`, `2 3` |

Only the declared form keeps the meaning of what was written. A scratch name
is the exception: each fill constructs a fresh one (DD131), and declaring it
as well is a second construction site, SB5103.

**The statement form.** `keys_splat_diag` names both repairs, the for-in and
the fill `keys m k`, as SB5073's keys sentences do (DD#75 addendum
2026-10-02). SB5090 no longer co-fires.

**The operand.** `keys_splat_map_name` returns a name only for
`OperandForm::Bare`, SB5062's own test, so the two cannot disagree about
what a map name is. For anything else SB5025 is silent and SB5062 reports
it. Every spelling I tried is still rejected, in a declaration, an argument
and a for-in header: `$m`, `"$m"`, `@m`, `${m}`, `'m'`, `$(echo m)`, `"m"x`,
`m[a]`, `@{m:-}`, `${m[a]}`, `$((1))`, `1` and `-m` by SB5062, and `m*` by
SB5029.

**The int map.** `map_fill_error`, total over `VarType`, keeps the pairwise
sentence for a string map and names pairs and cells for an int map.

## Choices I report to DG

- **Names.** The new sentences render the user's names: `array x; keys m x`,
  `map y=@{k:-EXTRA}`, `y[key]=value`. That is option 1 of
  [`q-diagnostic-placeholder-names`](../tasks/q-diagnostic-placeholder-names.md).
  Where the advice introduces an array the user has not named, it uses the
  DDs' own `a` and `k`. If DG chooses otherwise, these move with the rest.
- **Declare, then fill**, as above, with no declaration for a scratch name.
- **An int array is not told to fill itself.** The fill's elements are
  strings, and SB4030 rejects them in an int array. The sentence says to fill
  a string array and convert explicitly, without prescribing a conversion.
- **Two diagnostics for two mistakes.** `map y`, then `y+=$(keys m)`, is
  SB5025 and SB5091: a splat in a scalar position, and `+=` on a map. I left
  both.
- **Unchanged.** `array x=$(keys m k)` is SB4064 with SB4045, and both are
  true. `array x=$(argv 1 2)` is SB4064 alone; it is not a splat.

## Found on the way

[`bug-keys-advice-on-non-map-operand`](../tasks/bug-keys-advice-on-non-map-operand.md)
(P3). When the operand is a plain name that is not a map (an indexed array,
a scalar, a name never introduced), SB5025 still advises
`for k in $(keys s)` or `array x; keys s x`, and SB4030 rejects either.
Every step is loud. The argument form's advice predates this journal; the
declaration form used to take one more step, through SB4064's `x=(…)`.
Fixing it needs map kinds in a walker that has none; the task records
SB5079's `check_scalar_splat` as the precedent.

## Specs

In `types.sh`, after `75.147`; `plan=` 562 → 574. All but `75.195` assert the
code and the sentence that distinguishes the site, since SB5025 has many.

| Id | Program | Checks |
|---|---|---|
| `75.186` | `array x=$(keys m)` | SB5025 with `array x; keys m x`; no SB4064 |
| `75.187` | `array _x=$(keys m)` | `keys m _x` and no `array _x;` |
| `75.188` | `int array x=$(keys m)` | quoted as written; "fills a string array"; no `keys m x` |
| `75.189` | `map y=$(keys m)` | `keys m k` and `map y=@{k:-EXTRA}` |
| `75.190` | `int map y=$(argv)` | quoted as written; `y[key]=value`; no `array a=`, no `@{` |
| `75.191` | `array x=$(argv 2)` | `array x; argv 2 x` |
| `75.192` | `x=$(keys m)` on a declared array | both repairs; no SB5090 |
| `75.193` | `array x=$(keys "m")` | SB5062 alone |
| `75.194` | `int map y`, then `keys m y` | SB4030 with `y[key]=value`; no `@{a:-EXTRA}` |
| `75.195` | `75.186`'s advice, run in a loop | extracted from the message; prints `1 3`, `2 3` |
| `75.196` | `array x=$(keys 1)` | SB5062 alone |
| `75.197` | `echo $(keys m[alpha])` | SB5062 alone |

`75.195` takes the repair out of `75.186`'s message with `sed` and runs it,
so the advice is pinned as a program rather than as text.

## Negative control and reversions

On `f5b6ef38`, all twelve new ids fail in native and in c, and nothing else
in `types.sh` does.

I ran eight reversion stubs on a copy of the working tree in a second
worktree, one build each, predicting the red set before each run. Every
stubbed line is in validation or type checking, which the backends share, so
I ran them in native only; the negative control covered both.

| Stub | Change | Red |
|---|---|---|
| a | `decl_shape_diag` defers only argv | `75.186`-`75.189`, `75.193`, `75.195`, `75.196` |
| a2 | `assign_shape_deferred` defers only argv | `75.192` |
| b | `collection_decl_splat_diag` returns nothing | `75.186`-`75.191`, `75.195` |
| c | `keys_splat_map_name` takes any literal | `75.196`, `75.197` |
| d | an int map gets the pairwise sentence | `75.194` |
| e | no `array x;` before the fill | `75.186`, `75.191`, `75.195` |
| f | `array _x;` before a scratch fill too | `75.187` |
| g | `keys_splat_diag` names only the for-in | `75.192` |

Each matched its prediction exactly, and no existing spec moved under any of
them. `75.192` is held by two mechanisms, a2 and g. Before the stubs, the
copy reproduced 574 of 574.

## Complexity

The hook's limits are three times the means: cc 10.6 and cog 4.3. The
touched functions peak at `collection_decl_splat_diag`, cc 8 and cog 4, and
`decl_shape_diag`, cc 7 and cog 4.

## Gate

`mk -p 1 test` passes 310 compiler unit tests and 27 converter and 20 expand
tests. Journal 704 adds no unit test.

`NEW=24 FLIPS=0 RETIRED=0 mk -p 1 gate` passed on the code as it will be
committed: rows 8052706-8066921, 14216 checks, 14194 passing and 22 C skips,
with no failures, flips, retirements or ghosts. That is 703's 14192 plus 24.
The gate counts first-ever ids, so I compared the list itself with the
prediction: it is exactly `75.186`-`75.197` in both modes. The label
`f5b6ef38` is the pre-commit HEAD under which the working-tree sweep ran.
