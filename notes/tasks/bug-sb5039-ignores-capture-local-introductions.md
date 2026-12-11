title: "SB5039 false positive: `$(len NAME)` in a capture that introduces NAME"
status: open
priority: P2
kind: bug
depends: []
gates:
  - "`str y=$(array n=(a b); echo \"in=$(len n)\")` compiles and prints `in=2`, in both backends"
  - "the same holds when the capture introduces the name by an `argv` or `match` fill, at top level, inside a function body and after a preceding loop"
  - "a `$(len NAME)` whose NAME no visible scope introduces is still SB5039, including a name introduced only inside a different capture or only in a function body"
  - "the check reaches capture bodies through the canonical child scope (`check_cmdsub_reads`), not a second private one"
  - "specs assert SB5039's message or position, since SB5039 has several raise sites; native/C specs fail on the original binary and on an independent reversion"

# SB5039 false positive: `$(len NAME)` in a capture that introduces NAME

## Found

2026-12-11, while probing the
[loop fill reset](bug-loop-autodeclared-fill-target-resets.md)
([journal 697](../journal/697-global-fill-targets-append.md)). The bug is
pre-existing. It rejects valid programs; it does not produce wrong data.

DD86 rule 1 makes a name first introduced inside a capture body local to
that body, and rule 8 gives anonymous capture bodies ordinary function-body
validation. A `len` operand introduced by the capture itself is therefore
in scope. Each program below is rejected with SB5039 (`` `len n` — `n` is
introduced nowhere ``):

| Program | Introduction |
|---|---|
| `str y=$(array n=(a b); echo "in=$(len n)")` | declaration |
| `str y=$(argv 0 b; echo "in=$(len b)")` | `argv` fill |
| `str y=$(- match "b1" "b([0-9])" n; echo "in=$(len n)")` | `match` fill |
| the `match` form inside `fn f { … }` | `match` fill, function body |
| the `match` form after a top-level `for` loop | `match` fill |

The same captures with `$(join n ,)` in place of `$(len n)` compile and
run, so the scope model itself is right; only the `len` check is wrong.

## Cause (read, not yet confirmed by a fix)

`check_len_operands` (`validate.rs`, DD#75 §2) runs its own walker:
`check_len_in_scope` → `check_len_in_stmt` → `flag_len_cmdsub`.
`check_len_in_stmt` hands the enclosing `known` set to every
`child_bodies()` entry, and `child_bodies()` includes `$( … )` bodies. It
also walks direct expressions with `walk_expr_tree` against that same set.
Neither path opens the capture's own scope.

The SB5031 walker does. `check_stmt_exprs_and_bodies` takes only
`structural_bodies()` and reaches a capture body through
`check_expr_reads` → `check_cmdsub_reads`, which adds
`collect_scope_names(body)` first. Its comment records the identical false
positive, `s=$(argv 0 b; echo @b)`, fixed there and never here. This is the
private-fork failure that
[`sweep-private-duplicates-of-shared-walkers`](sweep-private-duplicates-of-shared-walkers.md)
describes.

`check_cmdsub_reads`'s doc comment still says a capture "runs in a
subshell". DD86 retired that model: writes to inherited bindings persist,
and only first introductions are local. Correct the comment with the fix.

## Fix direction

Two shapes, in order of preference:

1. **Fold the verdict into the canonical walker.** It already visits every
   `len` operand: `flag_collection_operands` → `ReadSink::flag_operand_name`
   reports reserved and function names but leaves `ReadVerdict::Undefined`
   silent. Raising SB5039 there for `len` would let the private walker be
   deleted. Check first that this preserves the `args` and `A`-`E` handling
   in `flag_len_cmdsub` and every existing SB5039 position.
2. **Give the private walker the child scope.** Iterate
   `structural_bodies()` and open `known ∪ collect_scope_names(body)` for a
   capture. This keeps a second traversal alive to drift again.
