title: "P2: splat validation skips captured command bodies"
status: open
priority: P2
kind: bug
component: [sash]
depends: []
gates:
  - "Forbidden echo/write splats reject with SB5030 inside captures as well as ordinary commands."
  - "The argv-splat pass visits executable capture bodies through the canonical traversal."
  - "Check ordinary and dispositioned splats, nested captures, and otherwise legal function/external splats."
  - "Native, C, and IR output refuse the invalid source without an ICE."

# Splat validation skips captured command bodies

Found during C++ integration at `07ae702f` on 2026-12-09:

```sash
array missing=()
str result=$(echo prefix @{missing:?splat-required})
echo "$result"
```

The real CLI accepts `--emit-ir`. Native compilation reports the
`ArraySplat (@missing) must be expanded by the argv builder` ICE; `--emit-c`
panics with the equivalent C-side text. The direct command
`array missing=(); echo prefix @{missing:?splat-required}` rejects with
SB5030 in all three modes.

[DD69 section 3](../decisions/DD69-globs-as-arrays-splat-disposition.md#3-echo-array-splat-requires-an-explicit-join)
already requires explicit joins for echo: producer acceptance is not permission
to flatten a splat. This is a missed source guard, not a C++ dialect difference.

At this revision, `validate::check_echo_splat` correctly recognizes the
`arrvals_*` disposition family. The containing `check_argv_splat_expr`
walks ordinary expression children but does not descend into
`CommandSubstitution` bodies. Reuse the canonical capture traversal when
repairing the pass; do not extend scalar codegen to conceal the missed guard.
Audit sibling splat checks reached through this same traversal.

The transpiler's required-splat regression now uses a legal output-producing
function instead. No native guard repair is included in that fixture correction.
The six CLI source controls and original failing corpus remain in the session
evidence `cpp-core-collections-20261209/native-admission-*` and
`selector-corpus-3/`.

## More evidence, 2026-12-11

While probing SB5055 parity, I found that the same gap lets the one-argument
`$(argv)` and `$(keys m)` splats through when they sit inside another
capture. In that position the transform reaches them as ordinary statements
and hits an `unreachable!` whose premise is the missing check. Native and C
give the same results on `0a614409`, with `map k=([p]=1)` declared first for
the `keys` rows:

| Program | Result | Same program at top level |
|---|---|---|
| `str y=$(echo "$(keys k)")` | ICE `stmt_handlers.rs:781`, "SB5073/SB4045 reject every `keys` statement but `keys m k`" | `echo "$(keys k)"` is SB5026 |
| `str y=$(echo $(keys k))` | the same ICE | `echo $(keys k)` is SB5025 |
| `str y=$(str z=$(keys k); echo "$z")` | the same ICE | `str z=$(keys k)` is SB5025 |
| `str y=$(echo "$(argv)")` | ICE `stmt_handlers.rs:737`, "SB4045 rejects a zero-argument `argv`" | `echo "$(argv)"` is SB5026 |

Placing a form in a named function body changes nothing. Directly in the
body, `str z=$(keys k)` is SB5025: the `Function` statement reaches its body
through `check_argv_splat_stmt`'s fallback arm. Nested in a capture there,
`fn f { str y=$(echo "$(keys k)"); … }` hits the same ICE. That arm and the
`Redirected` arm are the only ones that recurse, through
`check_argv_splat_children` → `child_bodies()`. The `Command`, `Declaration`
and `Assignment` arms check their own expressions with
`check_argv_splat_expr`, which stops at `CommandSubstitution`, and never
visit the statement's capture bodies. The `For` arm visits only the loop
body. A `$(keys m)` that is legitimately the for-in source inside a capture,
`str y=$(for x in $(keys k) { echo $x })`, compiles and must keep compiling.

Both ICEs are real `unreachable!` guards doing their job: each names a gate
that did not run. Fix the traversal; keep the guards.


## Sibling check repaired, 2026-12-11

The sibling audit this task asks for found one: SB5070's statement scan also
skipped every capture-body statement except the value command, so
`x=$(cd @a; echo in)` gave the same `ArraySplat … argv builder` ICE. Journal
701 fixed that pass alone
([`bug-collection-splat-operand-capture-body`](bug-collection-splat-operand-capture-body.md)).
It now recurses into structural and capture bodies alike, and leaves out only
the capture's value command, which it identifies by pointer. The argv-splat
pass here is unchanged, and the rows above still ICE.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: unchanged. `str result=$(echo prefix
@{missing:?splat-required})` now ICEs in native and C at ssa.rs:3395 ("lowered
a value as a scalar, but ArraySplat (@missing) must be expanded by the argv
builder"), and --emit-ir accepts it (rc 0); the direct form is SB5030. The
keys rows ICE at stmt_handlers.rs:781 and `$(echo "$(argv)")` at :737; the
for-in control prints p. Journal 705 adds row m12, `y=$(map cm=([a]=1);
x=$(keys cm); echo "$x")`, with the same stmt_handlers.rs:781 ICE. Journal 701
fixed only the SB5070 sibling (bug-collection-splat-operand-capture-body).
