title: "converter: flag/rename a bash `local` that shadowed a global (DD#86 no-shadow)"
status: open
priority: P3
kind: component
component: [sash-convert]
rc: want
depends: []
gates:
  - "sash-convert detects when a bash `local x` inside a function shadows a same-named top-level global and either renames it (with a MANUAL/CHECK marker) or emits a review comment — since sash (DD#86) forbids shadowing (SB5049)"

# Converter: shadowing-local detection (DD#86 Phase 5 refinement)

DD#86 Phase 5 landed the core converter change: bash `local` is dropped
(`local x=5` → `x=5`, `local -i x=5` → `int x=5`), because sash scope is
structural (a name first assigned in a function is auto-local).

The one DD#86 requirement not yet implemented: **a bash `local` that
*shadowed* a same-named global must be flagged/renamed**, because sash forbids
shadowing (a typed re-declaration of a global inside a function is SB5049, and
a bare write to a global name writes the global — so a bash local that meant to
be independent would silently clobber the global after conversion).

## What's needed

When converting `local x=…` (or `local -i x=…`) inside a function `f`:

- if `x` is ALSO declared/assigned at top level (a global), the dropped-keyword
  conversion changes meaning: bash gave `f` a private `x`; sash makes `f`'s
  `x=…` write the global. Detect this and either:
  - rename the local (e.g. `x` → `x_local` / `_x`) consistently within `f`, with
    a `# CHECK:` marker, or
  - emit a `# MANUAL:` comment directing the user to rename.

## Notes

- Requires a global-name set (top-level declarations/assignments) + per-function
  local tracking during conversion — the converter already walks function
  bodies (`convert.rs`).
- The common case (a `local` that does NOT collide with a global) is handled
  correctly today: the keyword is simply dropped.
- Related: `notes/decisions/DD86-variable-scope.md` (§Consequences / migration),
  journal 229.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: DD86's Phase 5 converter requirement (journal 229) was
never implemented. `x=g; f() { local x=5; echo "$x"; }; f; echo "$x"` converts
`local x=5` to `x=5` and silently prints "5 5" (bash: "5 g"). `local -i x=5`
with a global `x=1` gives SB5049. Status `ready` becomes open.

This interacts with q-converter-implicit-function-globals: its option A relies
on SB5049 for a name that is also another function's local, so a rename here
changes which names collide. Settle the two together.

FLAG for DG: the gate leaves rename vs MANUAL open and suggests invented names
(`x_local`/`_x`), which is the generated-name question above. The output is
silently wrong while the task is P3; raise its priority?
