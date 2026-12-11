title: "SB5055 is not enforced in function bodies"
status: done
priority: P2
kind: bug
depends: []
gates:
  - "inside a function body, a bare collection assignment or append to a name that no `array`/`map` declaration or fill introduced gets SB5055, as at top level (DD97 rule 1)"
  - "declared locals, fill-introduced locals, globals and DD100 collection slots keep their current behaviour, except that a slot write before its actual's fill is SB5055, as at top level (amended 2026-12-11, journal 698, `ud.46`)"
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

## Resolution, 2026-12-11

Fixed in [journal 698](../journal/698-sb5055-in-every-scope.md). The cause
above was right but narrower than the fault. Body entry and capture entry
registered locals from the checked kinds, so SB5055 was missing in
captures, in loops inside bodies and in bodies never called, as well as in
called bodies. The global seeding's exclusion had the opposite effect: a
global introduced only by a fill was not yet a collection, so `unset m`
before its first fill was an ICE ("unset requires a collection name") at
top level, in a loop and in an `EXIT` handler.

`collections` and `assoc_arrays` now hold the checker's kinds in every
scope. A separate `introduced_collections` set holds DD97's introductions
in lowering order, and only SB5055 reads it. Declarations are introduced
up front for their scope; a fill introduces its target where it is
lowered. `FnBodyScope` and `lower_loop` restore the set as they already
restored `collections`.

Reported decision: a DD100 slot write before the body's fill introduces
the actual is SB5055, as the same write is at top level. That amends the
second gate. A slot write after the fill is legal.

The compiler change exposed converted Bash that the fixed compiler
rejects. `sash-convert` now places collection keywords per name over all
of its mentions. Checking those placements also aligned SB5049's and
SB5082's scope model with the binding resolver's (DD86).

Specs: `ud.38`-`ud.55` (`spec/undeclared.sh`), `86.71`-`86.84`
(`spec/scope.sh`) and `57.199`-`57.225` (`spec/convert.sh`). The journal
lists their negative controls and reversion stubs.

Pre-existing faults found on the way are filed separately:
[`q-sb5055-function-body-judging`](q-sb5055-function-body-judging.md),
[`bug-function-fill-does-not-introduce-global`](bug-function-fill-does-not-introduce-global.md),
[`q-converter-implicit-function-globals`](q-converter-implicit-function-globals.md),
[`bug-convert-capture-writes-persist`](bug-convert-capture-writes-persist.md),
[`bug-convert-subshell-process-state-escapes`](bug-convert-subshell-process-state-escapes.md),
[`bug-convert-loop-redeclaration-resets`](bug-convert-loop-redeclaration-resets.md),
[`bug-convert-whitespace-folded-expansions`](bug-convert-whitespace-folded-expansions.md)
and
[`diag-introduced-nowhere-in-another-scope`](diag-introduced-nowhere-in-another-scope.md).
