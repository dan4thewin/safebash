title: "SB5061 answers every non-map declaration of a splat as `array x = @m`: a scalar declaration is told it built an array, and an array source is told to iterate its keys"
status: done
priority: P3
kind: bug
depends: [bug-int-splat-into-int-collection-literal]
gates:
  - "[DONE journal 702, spec af.18 for `str`; `int`, `const`, a disposition and `@args` by probe] a `str`, `int` or `const` declaration whose value is a named splat is SB5025, the diagnostic `x=@s` gets for a scalar target"
  - "[DONE journal 702 for a string array (spec af.11); DONE journal 703 for an int array, whose advised `int array x=(@s)` (af.17) runs (spec af.31), and for `@args` (specs af.32 and af.33)] `array x = @s` over an array (or `@args`) names it as an array and advises a form that compiles, such as `array x=(@s)`; it never advises `$(keys …)`"
  - "[DONE journal 702, specs af.1 and af.2, which now assert the map text] `array a = @m` over a map keeps DD#99 stage 8's SB5061 and its keys advice (af.1, af.2)"
  - "[DONE journal 702, native and c; stubs A, B and D] the new specs are red on the pre-fix compiler, and a reversion stub turns them red"

# SB5061 misdescribes scalar declarations and array sources

## Progress (journal 702)

Every row under What is fixed. `check_declaration_splats` dispatches on the
declared kind: a scalar declaration of a named splat is SB5025, an array
declaration is SB5061 worded by its source, and a map declaration is
unchanged (SB5058 when the splat states no disposition). q3, q5, r4, r3 and
r7 are SB5025. q2 now advises `array x=(@s)`, which runs.
`array x=@args` advises `array x=(@args)`, which runs. A map source now
names DD#75 and keeps the keys advice: af.1 asserts both, and af.2 the text
with a disposition. Both had asserted only the code, which the two texts
share. The statement forms `x=@s` and `x+=@s` give the same SB5061.

One case the table does not list remains: an int array source. SB5061
advises `int array x=(@s)`, which is SB4030 "non-numeric element in int
collection" on `e24f3ed4` and after 702. That is
[`bug-int-splat-into-int-collection-literal`](bug-int-splat-into-int-collection-literal.md).
Close this task with it, and add a spec there for `@args`, which a probe
covers today.

## Progress (journal 703)

[Journal 703](../journal/703-the-cells-as-they-are.md) fixed
[`bug-int-splat-into-int-collection-literal`](bug-int-splat-into-int-collection-literal.md),
so SB5061's advice for an int array source, `int array x=(@s)`, now runs
(af.31). `array x=@args` in a function is spec af.32, and the advised
`array x=(@args)` is af.33. Every gate is met.

## Found

Found while checking journal 701's probes, on `631506a6` with 701's working
tree (701 does not touch this check).

DD#99 stage 8 made `array a = @m` a compile error, SB5061, because it reads as
the inverse of `map m = @{a:DISP}` and is not one. `check_map_decl_splats`
splits declarations on `-A` alone: a `map` declaration goes to SB5058's
disposition check, and **every** other declaration to
`check_array_target_splats`. That raises SB5061 with fixed text: "`array
{target} = @{source}` — an array is not built from a splat (DD#99). A map is
built FROM an array … iterate the map with `for k in $(keys {source})`."

## What

| Id | Program | Outcome | Wrong |
|---|---|---|---|
| q3 | `map s = @{p:~}`, then `str x=@s` | SB5061, "`array x = @s`" | the user declared a `str` |
| q5 | `array s=(p q)`, then `int x=@s` | the same | an `int`, and `s` is no map |
| r4 | `array s=(p q)`, then `const x=@s` | the same | a `const` |
| r3 | `array s=(p q)`, then `str x=@{s:-z}` | the same | a `str`, and the message drops the disposition |
| r7 | `fn f { str x=@args; … }` | SB5061, "`array x = @args`" | `args` is an array |
| q2 | `array s=(p q)`, then `array x=@s` | SB5061, "iterate the map with `for k in $(keys s)`" | following it is SB4030, "`keys` needs a map" (q1) |

The statement path does not have this fault. `assign_shape_diag` reads the
target's kind, so `x=@s` with a scalar `x` is SB5025, "an array splat … is not
a scalar". `shape_mismatch_msg` exists so that `array a=x` and a later `a=x`
"cannot drift apart", because "they are one mistake written in two places".
It returns `None` for a splat value, and the splat rules for the two places
have drifted.

For an array source, `array x=(@s)` compiles and copies the elements (r1).
For a map source, `array x=(@m)` also compiles, yielding the values (r2); DD#99
advises iterating keys there, and that advice stands.

## Fix direction

Split on the declared kind with `decl_target_kind`, as the statement path
does: a scalar declaration of a named splat is SB5025, and an array
declaration is SB5061 with advice chosen by the source's kind, which the
bound program's collection kinds give per binding. A map declaration is
unchanged.

The audit gate in
[`audit-diagnostic-suggested-spellings`](audit-diagnostic-suggested-spellings.md)
requires advice that compiles; q2's does not.
