title: "SB5025's `keys` advice names a for-in or fill that SB4030 rejects when the operand is not a map"
status: done
priority: P3
kind: bug
depends: []
gates:
  - "for an operand that is not a map, SB5025's `keys` sentences do not advise `for k in $(keys s)` or `keys s x` as a repair"
  - "the rejection itself is unchanged: every probe below still fails to compile, with SB5025 or a diagnostic at least as specific"
  - "the new specs are red on the pre-fix compiler, and a reversion stub turns them red"

# SB5025's `keys` advice for an operand that is not a map

## Found

Journal 704, on its working tree over `f5b6ef38`, while checking the advice
that journal gave SB5025 for `array x=$(keys m)`.

## What

When the operand of a keys splat is a plain name, SB5025 quotes it back in
its advice without knowing what the name is. For a map that advice is right.
For anything else the advised line is itself rejected, by SB4030, which runs
after validation and therefore is not reported with SB5025:

| Program | SB5025 advises | Following it gives |
|---|---|---|
| `array s=(a b)`, then `echo $(keys s)` | `for k in $(keys s)`, or `keys s k` | SB4030 "`keys` needs a map — `s` is an indexed array" |
| `array s=(a b)`, then `array x=$(keys s)` | `array x; keys s x` | the same |
| `s=abc`, then `echo $(keys s)` | `for k in $(keys s)`, or `keys s k` | SB4030 "`s` is not a map — only maps have keys" |
| `array x=$(keys M2)`, `M2` never introduced | `array x; keys M2 x` | SB4030 "`M2` is not a map" |
| `echo $(keys _m)`, `_m` never introduced | `for k in $(keys _m)`, or `keys _m k` | SB4030 "`_m` is not a map" |

Every step is loud, so no program compiles that should not. The argument
form's advice predates journal 704; on `f5b6ef38` the declaration form was
SB4064, which advised `x=(…)` and so took one more step to reach SB4030.

## Constraint

SB5025 is the gate that keeps a splat out of a scalar position, so a fix may
change which sentence it says, not whether it fires: a deferral to SB4030
would have to be proved not to fail open for every spelling. (Journal 704
made `keys_splat_map_name` accept exactly SB5062's `Bare` form for the same
reason in the other direction: SB5025 must not advise an operand SB5062
rejects.)

## Fix direction

The argv-splat walker has no kinds: `check_argv_splat` and the seventeen
functions it reaches that push diagnostics see only the expression. SB5079's
`check_scalar_splat` is the precedent for a validation pass that does know
them; it takes the bindings' `SourceNames` and a program-wide set from
`program_subscriptable_names`. That set does not distinguish a map from an
indexed array, so the keys advice would need a map set beside it, and the
walker would need it threaded through. A narrower alternative is to name the
map requirement in the sentence itself ("if `s` is a map, …"), which needs
no kinds but is weaker advice.

## Resolution (journal 705)

The walker now knows what each name is. `SplatCx` carries the kinds, the
bulk-fill targets and the bindings' `SourceNames`, and SB5073's
`check_commands` resolves through `KeysScope`: main, each function body, a
capture's own declarations, and attest binders. SB5025, SB5062, SB5073 and
the type checker's SB4030 share one reason, `type_check::keys_non_map_reason`:

- a map gets the repairs, as before;
- a function's collection slot (`A`..`E`) gets the repairs plus the
  condition: "`keys` needs a map, so each call must pass one as `A`";
- anything else gets no repair, only the reason ("In any form, `keys` needs
  a map: …").

Sibling functions that use one spelling for a map and an indexed array now
get different advice. The for-in SB4030 no longer advises `$(len a)`
(SB4035) and names its actual operand.

SB5062, which rejects every operand spelling but a bare name, now answers on
the same terms through `SplatCx`, walking every body with its function scope.
`keys @m k` and `$(keys $m)` advise `keys m k` and `keys m` only for a map,
or for a slot with the condition; for any other name they give only the
reason. An operand that is no name, such as `keys 1 k`, gets the
template `keys m k`, never a literal quoted back as a name. Its `len` and
`join` advice has the same fault and predates 705:
[b15](bug-builtin-advice-quotes-non-collection.md).

Every probe in the table above still fails to compile. One rejection is
deliberately relaxed: an uncalled function's `keys A k` now compiles, since
no call fixes what `A` is. A called function's slot is still judged by what
its calls pass.

Following the advice to `A`..`E` and `args`, which have no declaration,
found positions that nothing checked. These are all fixed in 705:

- at top level, a slot is SB5065 and `args` is SB5024 at every read and
  write (`check_unbound_inputs`). This retires a core dump (`unset A[0]`),
  three ICEs, and `A + 1` silently reading 0;
- SB5064 covers every scalar-sigil read of a collection, including `${a}`,
  dispositions, slots and `args`; `/bin/echo ${a}` printed pointer bytes;
- arithmetic rejects a collection as a number (SB4030), and descends into a
  user function's and `wait`'s arguments and into a nullary `(s)`;
- SB5080 is structural and also covers attest binders;
- `f =args` advises copying into an array.

Found and filed on the way: [b13](bug-attest-binder-shadows-visible-name.md),
[b14](bug-arith-strlen-operand-skips-taint.md) and
[b15](bug-builtin-advice-quotes-non-collection.md). m12, a `keys` ICE inside
a capture body, is already a row of
[the capture-body splat task](bug-splat-check-skips-capture-bodies.md).
