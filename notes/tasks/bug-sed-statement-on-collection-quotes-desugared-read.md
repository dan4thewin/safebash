title: "bug: `a =~ s/…/…/` on a collection reports the desugared `$a` read and assignment"
status: open
priority: P3
kind: bug
component: [sash]
rc: known
depends: []
gates:
  - "dg1 and dg2 each report one diagnostic, in both backends, that names the `=~ s/…/…/` statement form and the collection, without quoting `$a`/`$m` or asking for a `( … )` literal"
  - "the advice names an element spelling that compiles, such as dg5's `a[0]=${a[0]:s/x/y/}`"
  - "a spec pins the array and map cases by distinguishing text, red under a reversion"
  - "the scalar statement form (dg7) is unchanged"

## What

Found during backlog grooming on 2026-12-12 (journal 709), at e2471a1c.

```sh
array a=(x)
a =~ s/x/y/
```

(dg1) gives two diagnostics at 2:1, in both backends:

- SB5064 "`$a` reads the collection `a` with the scalar sigil, which is
  neither the collection nor …"
- SB5090 "`a` is an array, so its value must be a `( … )` literal"

dg2, `map m=([k]=x)` then `m =~ s/x/y/`, gives SB5064 and the map form of
SB5090. The author wrote neither `$a` nor an assignment.

The rejection itself is intended. Journal 265:126-127 says part (a),
`a =~ s/…/…/` on an array, "was already closed by SB5064". Only the message is
wrong, and no spec pins it: 96.12-96.22 pin only SB5070.

## Controls (e2471a1c, both backends)

- dg7, the scalar form (`str s=x` then `s =~ s/x/y/`), prints `y`.
- dg5, the element sed op (`a[0]=${a[0]:s/x/y/}`), prints `y`.

## Cause

`parse_regex_mutation` (parse/parser.rs:2766-2789) desugars the statement
into a plain `Assignment`. Its value is a sed op over
`quoted_var_subject(var_name, …)`, that is `"$a"`, and validation sees only
that desugared form. SB5064 reports the synthetic read, and SB5090 the
synthetic assignment.

Whether a dedicated code or statement-aware SB5064 text carries the refusal is
an implementation choice; report it.

future-array-element-mapping references this task. The element form
`a[0] =~ s/…/…/` is a separate defect:
bug-sed-statement-on-element-reports-command-not-found.
