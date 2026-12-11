title: "SB5055 is not enforced in function bodies"
status: open
priority: P2
kind: bug
depends: []
gates:
  - "inside a function body, a bare collection assignment or append to a name that no `array`/`map` declaration or fill introduced gets SB5055, as at top level (DD97 rule 1)"
  - "declared locals, fill-introduced locals, globals and DD100 collection slots keep their current behaviour"
  - "function-body fills inside loops still accumulate"
  - "native/C specs fail on the original binary and on an independent reversion"

# SB5055 is not enforced in function bodies

## Found

2026-12-11, while investigating the
[loop fill-target reset](bug-loop-autodeclared-fill-target-resets.md)
([journal 696](../journal/696-match-operands-that-capture.md)). The bug is
pre-existing.

DD97 rule 1: "An ordinary collection assignment or append requires an
already introduced collection." At top level, SB5055 enforces it. In a
function body the same forms compile. Measured on `d35df9d1`, native and C
identical:

| Program | Prints | Top-level equivalent |
|---|---|---|
| `fn f { a=(x y); echo "$(len a)" }` | `2` | SB5055 |
| `fn f { a+=(x); echo "$(len a)" }` | `1` | SB5055 |
| `fn f { m=(q); - match ab "(a)" m; echo "$(join m ,)" }` | `q,a,a` | SB5055 on `m=(q)` |

Already correct: a declared local, as in
`fn f { array a=(x); a=(y z); a+=(w) }`, prints `y,z,w`. `str s=([b]=2)` in a
body is SB4064.

## Cause (read, not yet confirmed by a fix)

`check_bare_collection_literal` (`transform/stmt_handlers.rs`) raises SB5055
when the target is not in `state.collections`. For globals,
`seed_global_collections` (`transform/entry.rs`) excludes the checker's
provisional bare-literal types, with the comment "are not declarations
(SB5055)".

For a body, `initialize_body_locals` / `local_initial_value`
(`transform/functions.rs`) register locals into `state.collections` from the
checked collection kinds. Those kinds include the provisional bare-literal
types, so the check sees the name as already declared.

Body registration is also what makes function-body fills inside loops
accumulate correctly. Removing it wholesale would bring the
[loop fill-target reset](bug-loop-autodeclared-fill-target-resets.md) into
function bodies. The fix should separate "introduced by a declaration or
fill" from "provisionally typed by a bare literal", as the global seeding
already does.
