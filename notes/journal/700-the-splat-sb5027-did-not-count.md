title: "The splat SB5027 did not count"
date: 2026-12-11

# The splat SB5027 did not count

This is the first of the three bugs journal 699 found, worked under the bug
policy before journal 698's remaining items:
[`bug-named-splat-not-sole-for-source`](../tasks/bug-named-splat-not-sole-for-source.md).

## The rule and the gap

DD#69 rule 5: "A named `for` source is the sole, bare splat." DD#60's
no-mixing section holds `$(argv)` to the same rule, and its struck text
records that it once allowed `@a @b`. `check_for_header_splat` enforced the
rule (SB5027) only for the sources `is_array_splat_source` accepts,
`$(argv …)` and `$(keys m)`. A named splat beside any other word compiled,
and the static lowering ran it as one word with its elements joined. In
`array a=(p q)`, `for v in x @a` printed `[x]`, `[p q]`. `@a @a`, `@a x`,
`@a @b` and a function's `x @args` did the same, with and without
`--no-taint`. That is silent wrong data.

SB5027's message was fixed text, "a for-in over $(argv) must use $(argv) as
its sole source", whichever splat fired it, so `for k in x $(keys m)` was
told about argv. It also pointed at the header's first word rather than the
splat.

## The glob case

`for v in @a /d/*` behaved differently. `try_dispatch_glob` takes any `for`
list that holds a literal glob and lowers the whole list as an array literal,
where `@a` splats element by element. It printed `[p]`, `[q]`, then the
matches: no join. DD#69 rule 5 still makes the named splat the sole source,
and DG's 2026-11-17 glob settlement
([`q-glob-semantics`](../tasks/q-glob-semantics.md)) says glob composition
"does not broaden named-splat/keys placement". So it is rejected with the
rest. Of the forms this task rejects, it is the only one that ran
element-wise; I report it to DG as a consequence of that settlement.

## The fix

`check_for_header_splat` now asks each word for the spelling of a splat that
is legal as a sole `for` source. When the header has more than one word, it
raises SB5027 at the first such splat. `for_splat_source_label` renders:

- `$(argv)` and `$(argv N)`;
- `$(keys m)`, or `$(keys …)` when the operand is not a literal, which
  SB5062 reports;
- `@a` and `@{a:!}`, through `advised_splat`, the renderer the other splat
  diagnostics use.

The message is now "a for-in over `@a` must use `@a` as its sole source — it
cannot be mixed with other words or sources". One code still fits: DD#60 and
DD#69 state one rule, any splat mixed with any other source, and a second
code would split it across two numbers.

The argv rendering needs the `argv` command, so `is_argv_splat_expr` is now
`argv_splat_command(expr).is_some()`, the shape `keys_splat_command` already
had. The label and the predicate cannot drift apart.

Only the forms a header accepts alone are counted. A dispositioned
`@{a:-}` keeps SB5034, a quoted splat SB5026, and a per-element `@{a^^}`
its parse error, SB5033. None of them also raises SB5027. That is a
reversible choice: each already fails, and its own diagnostic names the
actual fault.

A bare named splat now returns before `check_argv_splat_expr`, as argv and
keys splats already did. That walker reported nothing for one: `@a` and
`@{a:!}` carry no index or operand, and its self-check matches only quoted,
argv and keys splats.

No lowering changed; the validator is the gate. Glob lists without a named
splat compose as before.

## Probes

On the fixed compiler, native, with and without `--no-taint`:

- `x @a`, `@a @a`, `@a x`, `@a @b` and `@a` beside a glob are SB5027 naming
  `` `@a` ``. A function's `x @args` and `@args x` name `` `@args` ``.
- `x $(argv)` names `` `$(argv)` ``, `x $(argv 1)` `` `$(argv 1)` ``,
  `x $(keys m)` `` `$(keys m)` ``, and `@{a:!} x` `` `@{a:!}` ``.
- A function-local array names its `@a`. A header split over two lines
  points at the splat's line.
- Unchanged: a sole `@a` iterates its elements; two globs, and a glob with
  words, run; a header `@{a:-}` stays SB5034, a quoted splat SB5026 and
  `@{a^^}` SB5033; a tainted sole `@a` stays SB5020; a sole `@{a:!}` runs.

Existing specs pin the sole forms: `28.2` and `cf.f3` (`@a`), `av.s1` and
`av.s2` (`$(argv)`, `$(argv 1)`), `80.27` (`$(keys m)`), `91.34`
(`@{g:!}`) and `globsugar.7` (globs among words). `av.m1`-`av.m3`, the
existing SB5027 specs, still pass.

## The converter

Journal 699's `57.235` MANUAL already tells the user that a bracket splat
beside other for-in words must be restructured. `"$@"` and `"${!m[@]}"`
take other routes, and four conversions now fail with the right text. They
are rows `sw1`-`sw4` of
[`bug-convert-output-fails-to-compile`](../tasks/bug-convert-output-fails-to-compile.md):

- `sw1`: a function's `for v in x "$@"` converts to `for v in x @args`. It
  ran `[x]`, `[p q]`; it is now SB5027.
- `sw2`: a function's `"$@" "$@"` converts to `@args @args`. It ran
  `[p q]` twice; it is now SB5027.
- `sw3`: a top-level `x "$@"` converts to `x $(argv 1)` under the
  attest-predicate MANUAL. It was SB5027 already, naming `$(argv)`.
- `sw4`: `for k in x "${!m[@]}"` converts to `x $(keys m)`. It was SB5027
  already, also naming `$(argv)`.

`sw1` and `sw2` move from silent to loud; the converter principle forbids
only the reverse. I catalogued them rather than adding markers here, a
reversible choice: the fix belongs with the catalogue's other rows, and
`57.235`'s marker in `convert_bracket_splat` is its model.
`convert_function_args` can reach the same context through
`splat_word_context`. For sw1 and sw2, a temporary array
(`array t=(x @args)`, then `for v in @t`) compiles and prints bash's
`[x]`, `[p]`, `[q]`; the catalogue records it as an alternative. `$(keys m)`
cannot enter an array literal (SB5025), so sw4 has no such shortcut.

## Specs

In `spec/argv.sh`, dual-mode, `plan=` 81 → 87:

| Id | Form |
|---|---|
| `av.m4` | `x @a`, asserting the whole sentence and no SB5020 |
| `av.m5` | `@a @b` |
| `av.m6` | a function's `x @args` |
| `av.m7` | `@a` beside a glob over a fixture directory |
| `av.m8` | `x $(keys m)`, naming keys and not argv |
| `av.m9` | `@{a:!} x` |

`av.m7`'s fixture is a subdirectory of the harness's own temporary
directory, so `setup()`'s cleanup removes it.

## Negative control and reversions

The base compiler (`a1ee7758`, identical in `sash/` and `sash-rt/` to
`7652c548`) fails all six specs in both modes: `av.m4`-`av.m7` and `av.m9`
compile and run, and `av.m8` names `$(argv)`.

| Stub | Red |
|---|---|
| A: `bare_named_splat_label` matches nothing | `av.m4`-`av.m7`, `av.m9` |
| B: the old fixed `$(argv)` message | `av.m4`-`av.m9` |
| C: a keys splat renders as `$(argv)` | `av.m8` |

After the stubs, `validate.rs` matched its saved copy byte for byte, and the
gate below swept the rebuilt compiler.

## Gate

`NEW=12 mk -p 1 gate` passes: rows 7967916-7981981, 14066 checks, 14044
passing and 22 C skips. There are no failures, flips or retirements, and
the twelve first-ever ids are `av.m4`-`av.m9` in both modes, as predicted.
Its `mk test` phase passes 309 compiler unit tests and 27 converter and 20
expand tests. The label `a1ee7758` is the pre-commit HEAD under which the
working-tree sweep ran.
