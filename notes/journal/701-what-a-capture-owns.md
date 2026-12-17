title: "What a capture owns"
date: 2026-12-11

# What a capture owns

I paused
[`bug-convert-prefix-line-misplaced`](../tasks/bug-convert-prefix-line-misplaced.md)
for two compiler bugs, worked under the bug policy. Its probe c2 converted to
`x=$(a[0]=1; echo ${a[0]})`, without the `array a; ` the converter is meant to
insert. That compiled, and the binary asked for 14 GB. The dropped declaration
is a converter fault of its own; I file it with that task's work. This entry
covers what the compiler did with the program:

- [`bug-scalar-subscript-capture-scope`](../tasks/bug-scalar-subscript-capture-scope.md)
  (P1): SB5068 and SB5079 missed scalars local to a capture or bound by an
  attest predicate.
- [`bug-collection-splat-operand-capture-body`](../tasks/bug-collection-splat-operand-capture-body.md)
  (P2): SB5070 skipped every capture-body statement except the value command,
  and judged splat subjects by spelling.

## SB5068 and SB5079

Both checks reject a scalar used as a collection: SB5068 a subscript, SB5079
a splat. A name "introduced nowhere" is SB5031's, so both first asked whether
the name was introduced. Each built that set with `collect_scope_names` over
`program_scopes`: main, the EXIT and ERR handlers, and every function body.

DD#86 rule 1 says a capture owns the new local names it introduces, and its
2026-10-18 addendum says an attest-all binder belongs only to its predicate.
Neither appeared in any enumerated scope, so such a scalar was "introduced
nowhere", and SB5068 and SB5079 stayed silent. SB5031 was satisfied by the
capture's own scope, so nothing reported the program, and native read the
scalar's value as a collection table. On `631506a6`:

| Id | Program | Outcome |
|---|---|---|
| e7, d2 | `x=$(a[1]=q; echo hi)`, `x=$(a[0]=1; echo ${a[0]})` | `out of memory (requested 14958170928 bytes)` |
| e2, e4 | `${s[0]}` and `$((s[0] + 1))` after `s=abc`, in a capture | segfault |
| e5 | `x=$(int n=3; echo ${n[0]})` | ICE: expected string var, got int |
| e8 | e2 in a capture nested in a capture | segfault |
| g2 | a capture's `array s` beside a sibling capture's scalar `s` | segfault |
| p1 | `attest v in a [[ ${v[0]} == p ]]` | segfault |
| e1, h3 | `for v in @s`, `$(strlen @s)` after `s=…`, in a capture | segfault |

The 14 GB request is the runtime heap's bound refusing a garbage length, not
an allocation the kernel was asked for.

The same enumeration also listed every function body after `program.bodies()`,
and `walk_stmt_tree` already enters function bodies from their `Function`
statements. Every statement in a function was visited twice, so e3 and h1, a
scalar subscript and splat in a function body, printed each diagnostic twice.

## SB5070

SB5070 rejects a collection splat in a scalar operand, in two forms: a
statement command (`cd @a`, a must-consume `if match @a …`) and a `$( … )`
value (`x=$(toupper @a)`). The statement scan recursed into structural bodies
only. It left capture bodies to the value scan, which looks at a body only
when the body is a single value command. Every other statement in a capture
body went unscanned:

| Id | Program | Outcome on `631506a6` |
|---|---|---|
| k1 | `array a=(/tmp)`, then `x=$(cd @a; echo in)` | ICE `ssa.rs:3384`: ArraySplat (@a) must be expanded by the argv builder |
| k5 | `array a=(p)`, then `x=$(if match @a "^p" { echo m })` | the same ICE |
| k8 | k1 in a function with a local array | SB5020 masked it; with the taint fixed, the same ICE |
| h11 | `fn f { array s=(1); … }` and `fn g { str s=x; … $(toupper @s) }` | SB5070, calling `@s` an array splat and advising `join s SEP`, itself rejected |

h11 is the second fault. SB5070 ran in `validate()` on the unbound program and
asked whether a subject was a collection by consulting one union of source
spellings. `f`'s local array made `g`'s scalar a collection. SB5079 is that
program's diagnostic.

## The fix

**Introduction is the resolver's.** Both SB5068 and SB5079 run in the semantic
batch, on the bound program, where `bindings::resolve` has given every local
its own identity: `__<owner>_<name>`, where a capture's owner is
`<parent>_capture<N>` and a predicate binder takes its parent's. "Introduced"
is now `SourceNames::bindings`, and the subscriptable set is collected over
the same bound program. One program-wide set is exact per binding, so g2's two
`s` are judged separately. `program_scopes` is gone. Both checks walk
`program.bodies()` once with `walk_stmt_tree`, which enters function and
capture bodies, so each statement is visited once.

**SB5070 moved to the semantic batch**, between SB5068 and SB5079, as
`check_collection_splat_operands`. It shares their subscriptable set, so h11
is decided per binding and reaches SB5079. One recursion covers both forms:

- each statement's own expressions are scanned in the value form;
- each statement's command is scanned in the statement form, unless it is
  the enclosing capture's value command, which the value form reports;
- structural bodies keep the enclosing capture's value command, and each
  capture body takes its own, from `ir::single_value_command`.

The skip compares by pointer. `single_value_command` peels `Suppressed`, so
`$(- toupper @a)` is reported once, in the value form. The value scan no
longer runs from `check_stmt_value_rules`'s whole-tree expression walk; kept
there, it would report every value-form splat a second time.

Two consequences of the move, both reversible placement choices I report to
DG:

- SB5070 now prints with the rest of the semantic batch. A program with
  `cd @a` and a tainted `echo "$x"` gets SB5070 and SB5020, where it got
  SB5070 alone. A program that also fails a structural check gets only that
  check's diagnostics, and SB5070 waits for the next compile.
- SB5106, the regex proof, runs after the batch. A capture's
  `if match @a "$p"` was SB5106 on `631506a6` because SB5070 never saw it; it
  is now SB5070, as the same statement at the top level always was.

## Probes

On the fixed compiler, native:

- Every row of the first table is SB5068 or SB5079, printed once (d2 twice:
  it subscripts at two sites). e3 and h1 print once.
- k1, k5 and k8 are SB5070. h11 is SB5079 alone.
- `x=$(toupper @a)`, `x=$(- toupper @a)` and `x=$(echo $(toupper @a))` are
  SB5070 once each.
- Unchanged: a capture's own arrays subscript and splat
  (`x=$(array s=(p q); echo ${s[1]})` prints `q`), and
  `x=$(for v in @a { echo $v })` runs.

## Specs

In `spec/types.sh`, dual-mode, `plan=` 548 → 562:

| Id | Form |
|---|---|
| `75.172`-`75.175` | e7, e2, e5 and e8: SB5068 |
| `75.176` | g2: exactly one SB5068, for the scalar capture |
| `75.177` | p1: SB5068 |
| `75.178`, `75.179` | e1 and h3: SB5079 |
| `75.180` | e3 and h1 in one function: one SB5068 and one SB5079 |
| `75.181` | control: capture-owned arrays subscript, splat, and are read from a nested capture |
| `75.182`, `75.183` | k1 and k5: SB5070 |
| `75.184` | h11: SB5079, and no SB5070 |
| `75.185` | `$(- toupper @a)`: exactly one SB5070 |

`75.115` and `75.116` already pinned the value form; their comments now name
the bound-program check.

## Negative control and reversions

The base compiler, `631506a6`, fails twelve of the fourteen in each mode:
`75.172`-`75.180` and `75.182`-`75.184`. The guards `75.181` and `75.185`
pass there, as guards should.

| Stub | Red |
|---|---|
| R-B: drop the pointer skip | `75.116`, `75.185` |
| R-E: `collect_subscriptable_names` stops at capture bodies | `75.108`, `75.176`, `75.181` |

`var_modifiers.sh` and `glob.sh` stayed green under both stubs. Afterwards,
`validate.rs` matched its saved copy byte for byte.

## Not fixed here

- `len s` on a capture-local scalar is SB5039, not SB4030: probes l1 and l2,
  in [`bug-len-capture-local-binding`](../tasks/bug-len-capture-local-binding.md).
- The argv-splat pass (SB5025, SB5026, SB5030) has the same capture-body gap,
  open as
  [`bug-splat-check-skips-capture-bodies`](../tasks/bug-splat-check-skips-capture-bodies.md),
  which now records this sibling's repair.

Reading the messages turned up two more, filed separately:

- SB5061 answers every non-map declaration of a splat as `array x = @m`. A
  `str x=@s` is told it built an array, and an array source is told to iterate
  its keys with `$(keys s)`, which is SB4030. This is a bug, filed as
  [`bug-sb5061-misdescribes-declarations`](../tasks/bug-sb5061-misdescribes-declarations.md),
  and it comes next.
- About fifteen messages write a fixed `a`, `arr` or `m` where the user's
  name is known, while SB5070, SB5027 and SB5079 render it. Two earlier tasks
  argue against placeholders that read as the user's syntax, but the DDs use
  `a` as a metavariable, so I filed it as a question:
  [`q-diagnostic-placeholder-names`](../tasks/q-diagnostic-placeholder-names.md).

## Gate

`mk -p 1 test` passes 309 compiler unit tests and 27 converter and 20 expand
tests.

`NEW=28 mk -p 1 gate` passes: rows 7981982-7996075, 14094 checks, 14072
passing and 22 C skips, with no failures, flips or retirements. The 28
first-ever ids are `75.172`-`75.185` in both modes, as predicted. The label
`631506a6` is the pre-commit HEAD under which the working-tree sweep ran.
