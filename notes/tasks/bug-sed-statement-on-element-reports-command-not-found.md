title: "bug: `a[0] =~ s/…/…/` is reported as a missing command (SB5011)"
status: open
priority: P3
kind: bug
component: [sash]
rc: known
depends: []
gates:
  - "DG rules whether the `=~ s/…/…/` statement form accepts an element target, as the spaced `a[0] = y` already does"
  - "if accepted, dg4 rewrites the element and prints `y` in both backends; if refused, dg4 gets a diagnostic naming the statement form and an element spelling that compiles, never SB5011"
  - "a spec pins the outcome in both backends, red under a reversion"

## What

Found during backlog grooming on 2026-12-12 (journal 709), at e2471a1c.

```sh
array a=(x)
a[0] =~ s/x/y/
echo "${a[0]}"
```

(dg4) gives, at 2:1 in both backends, SB5011 "command 'a[0]' not found — use
absolute path or define as function". The author wrote the DD#63 statement
form, and `a[0]` can be neither an absolute path nor a function name.

Journal 740 reworded SB5011's advice to "use an absolute path or a command on
PATH, or define it as a function". Probed afterwards, dg4's code and position
are unchanged, and so is the misfit: `a[0]` is not a command on PATH either.

## Controls (e2471a1c, both backends)

- dg6, the spaced element assignment `a[0] = y`, prints `y`.
- dg7, the scalar statement form (`str s=x` then `s =~ s/x/y/`), prints `y`.
- dg5, the element sed op (`a[0]=${a[0]:s/x/y/}`), prints `y`.

## Cause

`parse_simple_or_assignment` (parse/parser.rs:2612-2620) asks
`looks_like_assignment` and then `looks_like_regex_mutation` before falling
back to `parse_command`. `looks_like_assignment` (2625-2642) splits a
`name[idx]` head (2633-2634), but `looks_like_regex_mutation` (2646-2662)
requires the whole head to be an identifier (2650), so `a[0] =~ …` falls
through to a command. No DD or task owns an element statement form; DD63
describes `v =~ s/RE/SUB/[flags]`.

FLAG for DG: should `a[0] =~ s/…/…/` be accepted, matching `a[0] = y`, or
refused with an accurate diagnostic?

bug-sed-statement-on-collection-quotes-desugared-read owns the whole-collection
form.
