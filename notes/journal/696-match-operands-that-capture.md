title: "Match operands that capture"
date: 2026-12-11

# Match operands that capture

This is the second item of DG's backlog chain (journal 695):
[`bug-match-out-array-capture-operand-ice`](../tasks/bug-match-out-array-capture-operand-ice.md).

## The fault

`try_handle_match_into` built `MatchInto` from bare `expr_to_value`
results, so a capture in the subject or pattern of `match S P ARR` or
`matchall S P ARR` reached the backends unlowered. On `d35df9d1`, in both
backends:

- `fn f { echo ab }` then `if match $(f) "a(b)" m { … }` panicked with
  `FuncCall (f) should have been lifted during transform`.
- `$(/bin/echo ab)` as the subject, under `--no-taint`, panicked with
  `non-intrinsic command substitution must be lifted to a pipeline`.

The two-argument `match S P` takes the ordinary command path
(`lift_int_func_args`) and was unaffected.

## The fix

`functions::lift_operands_in_order` lifts a fixed operand list left to
right. It clears the `-` counter (`unsuppressed`) exactly as
`lift_int_func_args` does. `try_handle_match_into` routes both operands
through it and builds `MatchInto` on the block the lifts leave.

### Retention

DD86's left-to-right rule (journal 580) settles the order. It also implies
a retention: the subject is read before the pattern's call runs. A bare `$x`
subject is otherwise a load of mutable storage at `MatchInto`. With
`fn i -> int { x=zz; … }` in the pattern's subscript, an unretained subject
matches `zz`.

So an operand is retained, through the shared `retain_args`, when a later
operand needs lifting. Two consequences follow, and both are deliberate:

- **Retention is conditional.** A capture-free `match` produces C and JSON IR
  byte-identical to base; six forms were compared.
- **The pattern is the last operand, so it is never retained.** SB5106's
  certificate (`regex_proof`) reads the pattern's SSA shape, and a retained
  temp would hide the attested element it certifies.

### What the task's table now says

The table predates later diagnostics. These rows changed classification:

- A pattern capture such as `$(p)` (m15) is now SB5106: a runtime pattern
  needs an immutable value validated by `r?`. The pattern-side calls that
  compile are certified subscripts such as `"${_patterns[$(i)]:?missing}"`.
  The unquoted `${_patterns[$(i)]}` over an `argv` fill (p2, p4) is SB5106
  too.
- `y=$(match $(f) "a(b)")` (m16), listed as working, is now SB4018.
- `$(strlen $x)` as a subject is SB4030 (m10).

### Boundary: the two-argument form's order

`if match $x "${_patterns[$(i)]:?missing}"` with `fn i -> int { x=zz; … }`
prints `n2 x=zz`: it reads the subject after the pattern's call. That is
the general argument-list ordering defect, since `lift_int_func_args`
retains nothing. It is recorded in
[`q-capture-hoisting-order`](../tasks/q-capture-hoisting-order.md), with
`lift_operands_in_order` as a candidate helper.

## Specs

`matchcap.1`-`.11` in `spec/regex.sh` run in both modes:

| Id | Form |
|---|---|
| `.1`-`.3` | `$(f)` subject in `if`, as a `-` statement, left of `\|\|` |
| `.4` | `matchall $(f) …` in a `while` condition |
| `.5`, `.6` | external captures, plain and `"$(- …)"`, under `--no-taint` |
| `.7` | `$(i)` subscript in a certified pattern |
| `.8` | the subject is read before the pattern's call reassigns it |
| `.9` | both operands call: subject's call first, pattern's last |
| `.10` | `- match $(/bin/false) …` still aborts |
| `.11` | a condition capture re-runs, and each batch appends |

All eleven, and nothing else, are red on `d35df9d1` in both modes.

Reversion stubs, measured on `regex.sh` in native:

| Stub | Red |
|---|---|
| A: subject not lifted | `.1`-`.6`, `.9`, `.10`, `.11` (9) |
| B: pattern not lifted | `.7`, `.8`, `.9` (3) |
| C: no retention | `.8` (1) |
| D: no `unsuppressed` | `.10` (1) |
| E: operands lifted in reverse | `.8`, `.9` (2) |

The stubs corrected two predictions:

- **C was predicted to turn `.9` red; it did not.** `lift_concat`
  materializes every part of a word that needs a lift, so `"$(f)$g"` is
  already a temp before the pattern's call runs. What `.9` pins is order,
  and stub E proves that.
- **`.10` was first written with the failure inside a function body,
  `fn f { /bin/false; echo ab }`, and stub D left it green.** `lower_body`
  saves and clears the counter for an inlined body, so that failure is
  checked regardless. The rewritten `.10` fails in the capture's own
  pipeline, whose check reads `state.suppressed`; D then turns exactly `.10`
  red.

During that investigation, probes ran on the stub-D binary because the
source had been restored without a rebuild. Its silent
`- match $(/bin/false) …` briefly read as a new bug. The rebuilt fixed
binary aborts, and the base binary ICEs. AGENTS.md's positive-control rule
exists for exactly this.

The first shape of `lift_operands_in_order` had cognitive complexity 6
against a 3×-mean bar of 4.3. It is now an iterator with a `retain_if`
helper, at 4/0 and 2/1. Stubs C and D were re-run on that shape with the same
results.

## Found on the way: two pre-existing bugs

Probing a variant of `.11` with an undeclared `m` printed `3 a3,3`, not
`3 a1,1,a2,2,a3,3`. The fix does not cause it; base gives the same for
capture-free forms.

- [**Top-level loops reset an auto-declared fill target**](../tasks/bug-loop-autodeclared-fill-target-resets.md).
  This is silent wrong data. Inside `while`, `until` or C-style `for` at
  top level, an undeclared `match`/`read`/`keys`/`glob`/`argv` target starts
  empty on every iteration. In a function body, or in `for x in …`, it
  accumulates as DD131 rule 5 requires. Spec `14.39` pins the reset; it was
  written in September as a segfault regression and predates DD131's append
  rule.
- [**SB5055 is not enforced in function bodies**](../tasks/bug-sb5055-not-enforced-in-function-bodies.md).
  `fn f { a=(x y) }` compiles, though `a=(x y)` at top level is SB5055.

Both are next in the chain, before the peel-family item.

## Gate

`NEW=22 mk -p 1 gate` passes at rows 7855991-7869915. The sweep has 13925
checks: 13903 pass and 22 are C skips, with no failures, flips or
retirements. Its 22 first-ever ids are the eleven new specs in both modes.
Compiler, converter and expand units pass 309/27/20. The label `d35df9d1` is
the pre-commit HEAD under which the working-tree sweep ran.
