title: "SB5061 answers every non-map declaration of a splat as `array x = @m`: a scalar declaration is told it built an array, and an array source is told to iterate its keys"
status: open
priority: P3
kind: bug
depends: []
gates:
  - "a `str`, `int` or `const` declaration whose value is a named splat is SB5025, the diagnostic `x=@s` gets for a scalar target"
  - "`array x = @s` over an array (or `@args`) names it as an array and advises a form that compiles, such as `array x=(@s)`; it never advises `$(keys …)`"
  - "`array a = @m` over a map keeps DD#99 stage 8's SB5061 and its keys advice (af.1, af.2)"
  - "the new specs are red on the pre-fix compiler, and a reversion stub turns them red"

# SB5061 misdescribes scalar declarations and array sources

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
