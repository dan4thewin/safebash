title: "P2: splat validation skips captured command bodies"
status: open
priority: P2
kind: bug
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
