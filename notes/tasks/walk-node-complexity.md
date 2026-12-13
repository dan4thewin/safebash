title: "`walk_node` is cc 39 / cog 44, outside the gate by scope"
status: done
outcome: pushed
priority: P4
kind: cleanup
component: [sash-convert, repo]

# `walk_node` is cc 39 / cog 44, outside the gate by scope

Noted 2026-09-27 (journal 427) while adding the generic `ERROR` warning.

`sash-convert/src/convert.rs::walk_node` measures **cc 39 / cog 44** against
a `sash/src` mean of roughly 3.8 / 1.9. The enforced complexity gate scopes
to `file LIKE 'sash/src/%'`, so `sash-convert` is exempt **by construction
rather than by merit** — nothing about the function argues it should be.

It is the single `match node.kind()` dispatcher for every conversion, so the
high cyclomatic count is the expected dispatcher shape (wide and shallow) and
would be exempted by the `cog <= 2` rule if it were shallow. **It is not** —
cog 44 says the arms carry real nesting, which is the "high both" row of the
rubric: a genuine refactor target.

## Not urgent

No correctness problem is attached to it, and every arm is individually
small. The cost of leaving it is that each new arm lands in a function
already past the point where the gate would reject it if it lived in
`sash/src`.

## If picked up

The natural seam is per-kind arm extraction, the way `sash/src/transform/`
was split into `stmt_handlers.rs` / `cmd_handlers.rs` / `expr_handlers.rs`.
That precedent exists and is the reason those transform functions now measure
in line with Mozilla exactly.

**Re-measure first** — the numbers above are a snapshot, and AGENTS.md is
explicit that a quoted complexity figure is wrong by the time it is read:

```sh
sqlite3 .indexnudge-rust.db "SELECT name, cyclomatic, cognitive FROM symbols
  WHERE file='sash-convert/src/convert.rs' AND kind='function'
  ORDER BY cognitive DESC LIMIT 10;"
```

## Open question for DG

Whether the gate *should* cover `sash-convert` at all. It is a real crate
with real contributors, and the current scope is not a stated decision so
much as where the gate happened to be pointed. Raising it would put this
function in violation immediately, but the gate is grandfather-on-modify, so
the practical effect is "fix it when you next touch it" rather than a
backlog.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: not refactored, and it has grown. walk_node
(sash-convert/src/convert.rs:256-490) now measures cc 49 / cog 50, up from
39/44. The complexity gate still covers only sash/src
(.githooks/pre-commit:98, 135, 185, 190), though fmt and clippy cover
sash-convert. The sash-convert means are cc 7.37 / cog 6.04, against 3.52 /
1.43 for sash/src. Other high converter functions: convert_expansion 29/43,
convert_command 40/31, apply_patches 19/28.

FLAG for DG: should the complexity gate cover sash-convert (the task's open
question)?

## Cleanup completed on the converter branch, 2026-12-13

[Journal 713.09](../journal/713.09-shallow-converter-walker.md) records
per-kind extraction: before cc/cog 50/52; afterward traversal 4/3 and
dispatcher 24/3, with small helpers at most 6/4. Rebuilt source reversion
and restoration each pass all 394 converter specs and 564 exact CLI-output
comparisons against the pre-cleanup binary. No behavior or gate-policy
change is intended.

The unresolved scope question above remains open in
[q-converter-complexity-gate-scope](q-converter-complexity-gate-scope.md).
This closure covers only the requested behavior-preserving cleanup.
