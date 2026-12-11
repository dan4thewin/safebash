title: "Should diagnostics name the user's collection instead of a fixed `a`, `arr` or `m`?"
status: open
priority: P4
kind: question
depends: []
gates:
  - "DG rules: render the user's own name where the diagnostic knows it, use an unmistakable metavariable such as `ARRAY`, or keep the `a`/`m` convention"

# Diagnostic placeholder names

Raised by journal 701. Measured on `631506a6`, with `array s=(p q)`:

- `/bin/echo @s` is SB5032: "a bare `@a` array splat into an external
  command is unsafe … State the empty case: `@{a:-WORD}` … or `@{a:?WORD}`".
- `echo @s` is SB5030: "Use an explicit join: `echo $(join a)`".
- `x=@s` is SB5025: "an array splat `@a` is not a scalar … use `$(join a)`
  for a joined string, or `${a[i]}` for a single element".
- `$(keys s)` is SB4030: "iterate with `for (( i=0; i < $(len a); i++ ))` or
  values with `@a`".

Each constructor has the real name in hand: `external_splat_diag` gets it from
`bare_arrvals_splat_name` and discards it. About fifteen messages under
`sash/src/` write `a`, `arr` or `m` this way (SB5025, SB5030, SB5032,
SB5034, SB5083, SB4030, the SB5062 operand forms, the `@{…}` disposition parse
error, among others).

Two precedents pull against the convention:

- The audit in
  [`audit-diagnostic-suggested-spellings`](audit-diagnostic-suggested-spellings.md)
  replaced a `$var` placeholder with `VAR` because it "reads as the user's own
  variable".
- [`sb5025-placeholder-reads-as-syntax`](sb5025-placeholder-reads-as-syntax.md)
  gates that "no diagnostic renders metavariable placeholders inside backticks
  where they could be mistaken for literal syntax".

SB5070, SB5027 (journal 700) and SB5079 already render the user's name. A
user who copies `echo $(join a)` gets SB4030, "`a` is not a collection", or
joins the wrong array if one named `a` exists. SB5032 also fires on a scalar
(`str x=hi`, then `/bin/echo @x`), where it calls `@a` "a bare array splat"
beside SB5079's accurate "`x` is a scalar".

Against changing: `a` and `m` are the DDs' own metavariables, and a message
that is not about one name (a parse error describing the grammar) has no user
name to render.

Options:

1. Render the user's name wherever the constructor knows it; keep a generic
   form only for messages about the grammar itself.
2. Use an unmistakable metavariable (`ARRAY`, `MAP`) everywhere, as the audit
   did with `VAR`.
3. Keep the convention.

I would lean to 1, because it matches the newer diagnostics and makes the
advice copyable.
