title: "The converter left bash's `$[ … ]` arithmetic in place, and sash printed it as text"
status: done
priority: P2
kind: bug
depends: []
gates:
  - "[DONE journal 699, spec 57.229] `$[ … ]` converts to `$(( … ))`, replacing only the delimiters, after a folded blank too, in both backends"

# The converter left bash's `$[ … ]` arithmetic in place

Found while fixing
[`bug-convert-whitespace-folded-expansions`](bug-convert-whitespace-folded-expansions.md),
whose probes included `$[ ]` as an arithmetic family. Fixed in journal 699.

Bash's deprecated `$[ … ]` is `$(( … ))` under an older spelling:
`echo $[1+2]` prints `3`. The converter had no arm for it, and sash reads a
`$` that no name, brace or parenthesis follows as a literal `$`, so the
converted program printed `$[1+2]`. Silent, in both backends.

`convert_dollar_bracket` replaces the `$[` opener, from its real start, with
`$((`, and the closing `]` with `))`. What lies between is converted as any
arithmetic is.

Whether sash itself should reject `$[` rather than print it is left to
[`q-dollar-bracket-literal`](q-dollar-bracket-literal.md).
