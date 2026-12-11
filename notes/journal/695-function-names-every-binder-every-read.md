title: "Function names: every binder, every read"
date: 2026-12-11

# Function names: every binder, every read

DG asked for backlog choices informed by priority and dependencies, then
directed: "do all of 1-4 in order". The four groups are:

1. the four P1 compiler-correctness bugs;
2. the four taint-enforcement items;
3. the splat-in-capture bug;
4. the five "silent wrong data" P2 bugs.

Each item follows the full completion procedure. This is the first item,
[`bug-function-name-read-as-variable`](../tasks/bug-function-name-read-as-variable.md)
(batch-531 B77, B78, B80).

## The fault

DD#58 forbids a variable named like a function (SB4019). The only check was
`check_var_func_collision` in the transform's plain-assignment handler, so
only `f=3` reached it. On `f86d530c`, beside `fn f { echo hi; }`:

- `int f=3` and `str f=3` compiled. Afterwards `$(( f ))` meant the function
  and `$f` the variable. A `for` variable, read/`readline`/`argv`/`match`/
  `keys` target or attest binder bound the name just as silently.
- `echo "v=$f"` compiled and printed `v=`. validate's read sink merged
  function names into its in-scope set so that a nullary `(g)` would pass,
  and `$f` passed with them.
- `int n=$(( f ))` printed `n=0` without running `f`. The transform calls a
  bare arithmetic name only when it is an int function; anything else read a
  variable that nothing assigns.
- `int n=$(( (len f) ))` was a native ICE, `undefined arrlen: f`
  (`codegen/types.rs:339`), and in C an arbitrary value. `attest f -n` was a
  native ICE, `no codegen slot for f_0` (`codegen/types.rs:119`).

## The choice the task left open

The task stated its open choice and delegated it: "The fix picks one per
position and records it in a DD#58 addendum." The candidates were SB4019,
SB5031, or SB4030 for a bare arithmetic `f`. DD#125's dead-end principle
settles it: "a rule satisfiable only by breaking another rule is not advice."
SB5031 advises assigning `f`, while SB5039, SB4030 and SB5066 advise declaring
it, and each of those steps is now itself SB4019. So every position whose
existing rule gives such advice gets SB4019's own wording:

- **Any binder** (assignment, every name of a declaration, `for`, a command
  out-param, an attest predicate binder) in any scope:
  `{form} 'f' collides with function 'f' — rename one`.
- **A read**: `$f`, `${f…}` (`${f:-…}` is no opt-out), `@f`, `$(( $f ))`,
  `$(( f[i] ))`, `(len f)` and an attest subject. Each gets
  ``SB4019 `f` is a function, not a variable — call it with `$(f)` ``. An int
  function adds ``, or a bare `f` inside `$(( … ))` ``.
- **A collection operand** (`len f`, `join f`, `attest … in f`, `=f`): the
  same SB4019. The positional rule stands down.
- **A bare `f` inside `$(( ))`** is the nullary call. An int function yields
  its value; a string function gets the SB4030 that `(f)` already gets.
- **`unset f`** stays SB4030 but names the function. It no longer advises
  `f=""`, which is SB4019.

The per-position verdict is therefore settled by a source of truth, not a new
fork. [DD#58](../decisions/DD58-int-function-capture.md) records it as rule 8
and the "Every binder, every read" section, for DG's veto.

## Implementation

- **Binders.** DD#125's guard, `validate::check_reserved_names`, became the
  naming guard (`NameGuard`). It applies SB5092 to a reserved name and SB4019
  to a function's name at the same sites. The structural batch checks the
  source program. The command-target half runs on the bound program, where
  `SourceNames::original` restores a local's spelling.
- **Predicate binders.** The guard now also covers DD#61's attest predicate
  binders (`attest_predicate_binders`). This closes a DD#125 gap:
  `attest getpid in a [[ -n $getpid ]]` compiled, and its `$getpid` read the
  binder. [DD#125](../decisions/DD125-reserved-names.md) has an amendment.
  The binders stay out of `command_bound_names`: they are predicate-local, so
  scope collection and SB4044 must not see them.
- **Old check deleted.** The transform's `check_var_func_collision` is gone;
  no colliding binding reaches it.
- **Reads.** `classify_read` has a `Function` verdict, placed where the
  `Reserved` one is: after the scope guards, before the `${x:-…}` opt-out.
  Function names left `globals`. `ReadSink.funcs` now maps each name to its
  return type, which selects the message's int-function suffix.
- **Bare arithmetic words.** In `check_arith_reads`, a bare word naming a
  function is the call, recorded as separately checked. type_check's new
  `check_bare_string_calls` gives a string function the same SB4030 as `(f)`.
  `check_sexpr_arg_reads` records `len`'s operand as the read it is.
- **Collection operands.** `flag_collection_operands` feeds `len`/`join`'s
  bare name, each `=NAME` at a user-function call and an attest-all's
  collection to `ReadSink::flag_operand_name`, which reuses the verdicts.
  SB5039 (`flag_len_cmdsub`) and SB5066 (`check_slot_operand`) stand down
  through `read_sink_answers`, for reserved names too (SB5093 instead).
  type_check's "declare it" SB4030 for `join` and an attest-all is no longer
  reached, because validate's diagnostic stops compilation first.
- **`unset`.** type_check's `unset_owner` names a function or reserved owner.
- **One fact, one report.** `dedup_identical` drops byte-identical repeats in
  the guard and the read check. `for (( f = 0; f < 2; f++ ))` binds `f` in
  two clauses carrying the loop's span, and `"$f ${f}"` has two reads at the
  word's span.

I considered desugaring a bare arithmetic word that names a function into
`FuncCall` at parse time and did not take it. That changes the source-shaped
tree that `--emit-ir` retains (DD#104), and the read check can make the
distinction without it.

## Evidence

Thirty-one new ids: `58.68`-`58.92` in `spec/types.sh` and `125.23`-`125.28`
in `spec/scope.sh`. `58.7` now asserts the full message. `plan=` rises to
548 and 119. Both ranges were free in `spec.db` (high-water marks 58.67 and
125.22), so the sweep should add 62 first-ever mode ids.

**Negative control.** The base binary (`f86d530c`) fails 29 of the 31 new
ids, in native and C mode, and nothing else in either file. Two pass, as
expected:

- `58.74`, the C-style `for` dedup case. The old transform check saw only the
  init assignment, so it also reported once.
- `58.91`, the control: a bare call to an int function defined later.

`58.7`'s strengthened form passes on base, because its message was already
right for plain assignment.

**Reversion stubs.** Twelve stubs each disabled one mechanism. All of them
turned specs red, and ten matched the predicted set exactly. Two
predictions were incomplete, and both gaps were explained rather than waved
through:

- `names-original` (the guard reports the raw binding name) was predicted to
  redden `58.73`, a function-local `readline` target. It also reddened `58.75`
  and `58.76`, the top-level predicate binders. `bindings.rs::predicate_scope`
  always opens a `Predicate` scope and renames its binders, even at top level,
  so the restoration is load-bearing there too. The prediction was wrong, not
  the code.
- `bare-call-arm` (a bare function word treated as a read) reddened the
  predicted int-call specs `58.1`, `58.4`, `58.5`, `58.31` and `58.91`, and
  also `58.84`. The stubbed read reports SB4019 in validate, which stops
  compilation before type_check's SB4030 that `58.84` asserts.

The other ten were exact:

| stub | red |
|---|---|
| guard's function arm | `58.7`, `58.68`-`58.76` |
| `Function` verdict | 12: `58.77`-`58.83`, `58.85`, `58.87`-`58.90` |
| `len` operand read | `58.81` |
| type_check bare string call | `58.84`, `58.92` |
| dedup | `58.74`, `58.85` |
| `unset` owner | `58.86`, `125.24` |
| operand sink | `58.87`-`58.90`, `125.25`-`125.28` |
| SB5039 stand-down | `58.87`, `125.25` |
| SB5066 stand-down | `58.90`, `125.28` |
| predicate binders | `58.75`, `58.76`, `125.23` |

Sources were restored and compared byte-for-byte after each campaign.

**Complexity.** Simulating the pre-commit gate on the working-tree hunks
flagged five touched functions, up to cc 9 / cog 7 against cog > 4.33:
`flag_collection_operands`, `check_arith_sexpr`, `check_unset_target`,
`check_len_in_scope` and `check_sexpr_arg_reads`. Behaviour-preserving
extractions brought every touched function to cog ≤ 4:

- `collection_operands` / `bare_name_operand`;
- `check_bare_string_calls`;
- `unset_owner`;
- `check_len_in_stmt`;
- a single `match` in `check_sexpr_arg_reads`.

The five stubs whose text moved were re-run on the refactored code
(len-record, tc-walk, unset, operand-sink, SB5039 stand-down), and each
reproduced its red set exactly. fmt, clippy `-D warnings`, the totality check
and the 309 unit tests pass. The SB census is empty in both directions, and
both id-collision checks are clean.

**A late spec.** The closed
[`q-suppression-on-user-functions`](../tasks/q-suppression-on-user-functions.md)
recorded seven B77 rows as wrong data: `$(( f ))`, `$(( f + 1 ))`,
`if (( f ))`, `(( f ))` and `(( n = f + 2 ))`. All seven are SB4030 now.
`58.84` pins only the `$(( … ))` expansion, but the `(( … ))` statement
reaches the shared walk through its own `ArithTest` arms
(`type_check::check_sexpr_string_producers` and validate's
`check_stmt_exprs_and_bodies`). `58.92` pins that statement form. It is red on
base in both modes; there the else branch ran. With `58.92` added, the
`tc-walk` and `bare-call-arm` stubs were run again: `tc-walk` reddened
`58.84` and `58.92`, and `bare-call-arm` its six earlier ids plus `58.92`,
both as predicted. The same task's `: $(( f ))` rows (u03, u10) were
already SB5108 on `f86d530c`, so this change does not touch them.

## Gate

`NEW=62 mk -p 1 gate` passes at rows 7842088-7855990: 13903 checks, 13881
passing and the same 22 C skips, with no failures, flips or retirements.
The 62 first-ever ids are exactly the 31 new ids in both modes. Every static
check is clean: duplicate and variable ids, plan against chk, and the SB census
in both directions. Compiler/converter/expand units pass 309/27/20. The
commit label `f86d530c` is the pre-commit HEAD under which the working-tree
sweep ran.

## Left alone, and filed

- `keys f k` and `slice f 0 1 b` keep their SB4030. "`keys` needs a map —
  `f` is not a map" states a fact and advises nothing impossible.
- `int f+=1` stays SB4065. The parser rejects the form before naming
  matters, exactly as it does `int status+=1` under DD#125. A corrected
  `int f; f+=1` then gets SB4019 for the name.
- Reserved names in arithmetic (`$(( HOME ))`, and `$(len HOME)`, which still
  ICEs) belong to
  [`bug-reserved-names-in-arithmetic`](../tasks/bug-reserved-names-in-arithmetic.md).
- `spec/errors.sh`'s note that "SB4018/SB4019 are transform diagnostics —
  native-only" was stale before this change: both are surfaced in C mode, and
  that file's SB4019 is the parser's `- !`. This change removed the last
  transform-side SB4019, so the comment now states the verified facts.
- While probing, I found that a rejected `slice` source cascades into a
  second SB4030 on the slice's destination. That is pre-existing, in an
  untouched function, so under the 2026-10-26 rule it is filed as
  [`bug-slice-rejected-source-cascades`](../tasks/bug-slice-rejected-source-cascades.md)
  (P4).
