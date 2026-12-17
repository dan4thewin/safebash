title: "A named splat beside other words in a for-in header compiles, and runs as one joined word"
status: done
priority: P2
kind: bug
depends: []
gates:
  - "[DONE journal 700, specs av.m4-av.m7, av.m9] a for-in header with a named splat (`@a`, `@args`) and any other source is rejected at compile time (DD#69 rule 5)"
  - "[DONE journal 700, spec av.m8] the diagnostic names the splat kind it found: today SB5027's message says `$(argv)` even when `$(keys m)` fired it"
  - "[DONE journal 700] a bare `@a` as the sole source, `$(argv)` and `$(keys m)` as sole sources, and glob lists keep their current behaviour; `@a` beside a glob is rejected, per DG's 2026-11-17 glob settlement"
  - "[DONE journal 700, stubs A-C] native and C specs fail on the base binary and under a reversion stub"

# A named splat beside other words in a for-in header compiles

## Resolution (journal 700)

Done. `check_for_header_splat` counts every splat a `for` header accepts as
its sole source: `$(argv)`, `$(argv N)`, `$(keys m)`, `@a` and `@{a:!}`.
When the header has another word, SB5027 fires at the first such splat and
names it: "a for-in over `@a` must use `@a` as its sole source — it cannot
be mixed with other words or sources". n1, n2, n7, n8, n3 and n9 are now
SB5027, naming `@a` or `@args`, and n5 names `$(keys m)`. n4 and the sole
`$(argv)` and `$(keys m)` forms are unchanged, and so are glob lists
without a named splat.

`@a` beside a glob ran element by element, because `try_dispatch_glob`
lowers the whole list as an array literal. DG's 2026-11-17 settlement
([`q-glob-semantics`](q-glob-semantics.md)) says glob composition "does
not broaden named-splat/keys placement", so it is SB5027 too. A
dispositioned, quoted or per-element splat keeps its own diagnostic
(SB5034, SB5026, SB5033) and does not also raise SB5027.

Specs av.m4-av.m9 were red on `a1ee7758` in both modes, and each turns red
under at least one reversion stub. A function's converted
`for v in x "$@"`, which ran joined, is now loud; it and three other
conversions are rows `sw1`-`sw4` of
[`bug-convert-output-fails-to-compile`](bug-convert-output-fails-to-compile.md).

## Found

Found by journal 699: the converter's bracket-splat rework
([`bug-convert-bracket-splat-multiword`](bug-convert-bracket-splat-multiword.md))
stopped emitting this shape, but a function's `for v in x "$@"` still converts
to `for v in x @args`.

## What

DD#69 rule 5: "A named `for` source is the sole, bare splat." DD#60's
no-mixing section says the same: "DD#69 requires a named splat to be the
sole `for` source." The compiler does not enforce it. Measured on
`7652c548` plus journal 699's converter change (the compiler is unchanged),
with and without `--no-taint`:

| Id | Sash | Prints | DD#69's answer |
|---|---|---|---|
| n1 | `array a=(p q)` / `for v in x @a; do echo "[$v]"; done` | `[x]`, `[p q]` | rejected |
| n2 | `for v in @a @a; …` | `[p q]`, `[p q]` | rejected |
| n7 | `for v in @a x; …` | `[p q]`, `[x]` | rejected |
| n8 | `array b=(r)` / `for v in @a @b; …` | `[p q]`, `[r]` | rejected |
| n3 | `f() { for v in x @args; do echo "[$v]"; done; }; f p q` | `[x]`, `[p q]` | rejected |
| n9 | `f() { for v in @args x; …; }; f p q` | `[p q]`, `[x]` | rejected |
| n4 | `for v in @a; …` | `[p]`, `[q]` | legal (sole, bare) |
| n6 | `for v in x $(argv); …` | SB5027 | rejected |
| n5 | `map m=([k]=1)` / `for k in x $(keys m); …` | SB5027, saying `$(argv)` | rejected |

Beyond the missing rejection, each mixed splat runs as **one** word with the
elements joined: silent wrong data. In these probes only the sole-source
form iterates the elements.

`check_for_header_splat` (sash/src/validate.rs:6582-6596) counts only the
sources `is_array_splat_source` accepts, `$(argv …)` and `$(keys m)`
(7002-7004), toward SB5027. A named splat (`is_named_array_splat`,
7040-7043) is not counted, so `for v in x @a` passes. SB5027's message is
fixed text about `$(argv)`, which is why n5 is told about argv.

## Fix

Planned: count a named splat toward the same sole-source check and reuse
SB5027, rendering the message from the splat that fired it (`@a`, `@args`,
`$(argv)` or `$(keys m)`). Any splat, mixed with any other source, is the
one rule DD#60 and DD#69 state, so one code fits; a new code would only
split one rule across two numbers.

Check while doing it: the C backend, `--no-taint`, the existing SB5027 specs
(av.m1-av.m3 in spec/argv.sh assert it together with SB5020), and that glob
lists, which DD#69 rule 2 lets compose in a `for` list, stay legal.
