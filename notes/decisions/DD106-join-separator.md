title: DD#106 — `join`'s separator is a string value; absent means a space
status: implemented
depends: [DD75]

1. `join`'s separator is an ordinary string operand — a literal, an
   expansion, a capture or a concatenation — and joins with its **value**,
   never its source text. The string-operand rules apply to it unchanged:
   a tainted value needs an attest (SB5020), a collection splat is refused
   (SB5070) and an int value is refused (SB4030).
2. An omitted separator means one space. An explicitly empty separator,
   whether `""` or a value empty at run time, means concatenation with no
   intervening bytes.
3. `join` evaluates its separator first and reads the collection when it
   runs, so writes made by the separator's capture are seen.

---

Settled with DG 2026-09-13; amended 2026-12-26 (see the amendment below).

~~`$(join arr SEP)` requires `SEP` to be a **literal word**. An expansion
there is **SB5074**.~~ SB5074 is retired; the separator is a value.

<del>

```sh
array a=(x y)
sep=-
echo $(join a $sep)      # SB5074
echo $(join a "$sep")    # SB5074
echo $(join a -)         # x-y
echo $(join a ", ")      # x, y
echo $(join a "")        # xy     — explicitly empty, means concatenate
echo $(join a)           # x y    — no separator, means a space
```

</del>

```sh
array a=(x y)
sep=-
echo $(join a $sep)      # x-y
echo $(join a "$sep")    # x-y
echo $(join a "$(f)")    # joins with f's output
echo $(join a -)         # x-y
echo $(join a ", ")      # x, y
echo $(join a "")        # xy     — explicitly empty, means concatenate
echo $(join a)           # x y    — no separator, means a space
```

## Why this is a decision and not just a restriction

It was found as a **bug**, and a bad one. `join_intrinsic` extracted the
separator with a helper whose fallback arm rendered the argument's
*source text*, so:

```sh
echo $(join a "$sep")    # printed  x"$sep"y
```

Not a crash — a wrong answer, with the quote characters included. The
separator ~~lives~~ then lived in `SsaValue::ParamExpansion.operand`, a
compile-time `String`, so a dynamic separator had nothing to lower to and
the helper invented something plausible instead. (It is now
`SsaValue::TableJoin.separator`, a value.)

DG, on being shown the helper: *"does `strip_word_quotes()` have a
legitimate use? I would have expected a general string interpolation
call if there were double quotes."*

Right — and that reframed the fix. Merely *diagnosing* the bad case
would have left the source-text fallback in place for the next caller.
So the helper was replaced by `ir::literal_word_text`, which returns
**`Option<String>`** and has no fallback at all. A slot that requires a
compile-time constant can now say *"this is not one"* rather than
fabricate one. The bug class is gone, not reported.

~~The validator (`flag_join_separator`) rejects exactly the `None` cases,
so the transform's `None` arm is an `unreachable!` backstop guarded by a
stated invariant — the same shape as the existing `join` arity
invariant.~~ The amendment deleted `flag_join_separator` and that backstop:
the separator no longer passes through `literal_word_text` at all.

## Why reject rather than support

DG chose **reject now, support later** over implementing a dynamic
separator immediately. The measured position:

- Rejecting ~~costs **nothing today**~~ cost **nothing then**: every
  `join` in `spec/` ~~uses~~ used a literal separator, and `sash-convert`
  never emits a dynamic one.
- Supporting it is a real feature — a new SSA shape carrying a value,
  touching `ssa.rs`, the transform, `codegen` (`intern_join_separator`),
  `emit_c` (`arrjoin_separator`) and `emit_ir`.
- The asymmetry with `sub`/`gsub`, which *do* accept dynamic operands in
  every slot, is genuine and is the argument for eventually doing it.

A silent wrong answer should not survive while a feature is designed.
Filed as `join-dynamic-separator`; if it lands, SB5074 is retired.

## The sibling bug this exposed

Pinning the empty separator with a spec immediately surfaced a
**backend divergence**: `$(join a "")` concatenated under native but
joined with spaces under `--emit-c`.

`emit_c::arrjoin_separator` keyed on *"is the operand empty"*, which
conflates two different things — `$(join a)`, which has no separator
and means a space, and `$(join a "")`, which has an explicitly empty one
and means straight concatenation. Native keyed on the *operator*
(`arrjoin` uses its operand; `arrvals`/`arrkeys` use a space), which is
correct. The c backend ~~now does~~ then did the same.

A sentinel value that cannot distinguish "absent" from "empty" is the
whole bug. ~~`Option` at the front end, operator dispatch at the back.~~
Since the amendment the transform resolves the `Option` itself: an absent
separator lowers to the value `" "`, so neither back end sees a sentinel,
and the `arrjoin` operator is gone.

## Consequences

- `ir::literal_word_text` — ~~shared by validator and transform so the two
  cannot drift~~ no longer used by `join`; it survives for `readline`'s
  bare target. `transform::strip_word_quotes` deleted.
- `validate::check_join_arity` renamed **`check_join_form`**: it ~~now
  checks arity (SB5040) *and* separator (SB5074), so the old name lied~~
  checked arity and separator; since the amendment it checks arity
  (SB5040) only.
- Specs `jsep.1`-`jsep.16` in `spec/errors.sh`.

## Amendment (2026-12-26): a dynamic separator

DD#106 chose "reject now, support later" and filed `join-dynamic-separator`.
Journal 743 delivered the support, and SB5074 is retired: `jsep.1`-`jsep.3`
and `jsep.8` are now positive specs.

- **Representation.** Every `join` lowers to `SsaValue::TableJoin { array,
  separator }`, whose separator is a value like any other operand's. The
  task offered a new variant beside the literal path or widening
  `ParamExpansion.operand`. The implementation took a new variant for every
  `join` and retired `arrjoin`, so there is one path and no other
  `ParamExpansion` consumer changed. That internal choice was reported to DG
  for veto.
- **String-operand rules.** SB5020 already applied to the separator (a
  tainted `$t` raised it beside SB5074). SB5070 and SB4030 now cover the
  slot too, as they cover `toupper`'s operand (`jsep.11`-`jsep.14`).
  Without those two extensions, a stubbed compiler printed `xp qy` for
  `$(join a @b)` and `x3y` for an int separator.
- **Evaluation order (rule 3).** The collection operand is a name (DD#100),
  and `join` reads its contents when it runs, after its separator. The
  nearest precedent is the subscript: `${m[$(f)]}` reads `m` after
  evaluating its key, so a write that `f` makes is seen. There the data
  forces the order, since the lookup needs its key; `join` has no such
  dependency, so rule 3 is a choice. As the implementer reads DD#86 rule 9,
  the earlier value it retains is the operand's name, not the collection's
  contents; those are read in the command body (rule 10). This reading was
  reported to DG for veto; `jsep.15` and `jsep.16` pin it.
