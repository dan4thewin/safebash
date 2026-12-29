title: "Should sash reject bash's `$[ … ]` instead of printing it as text?"
status: open
priority: P3
kind: question
component: [sash]
rc: decide
depends: []
gates:
  - "DG rules: keep `$[` as literal text, reject it with a diagnostic directing to `$(( … ))`, or accept it as sugar"

# Should sash reject bash's `$[ … ]`?

Raised by journal 699, which made `sash-convert` rewrite `$[ … ]` to
`$(( … ))`
([`bug-convert-dollar-bracket-arithmetic`](bug-convert-dollar-bracket-arithmetic.md)).

Sash reads a `$` that no name, brace or parenthesis follows as a literal
`$`, so `echo $[1+2]` compiles and prints `$[1+2]`. Measured on `7652c548`
with `echo $`, `echo $%`, `echo $[` and `echo $]`: all compile. A
bash-literate author writing sash by hand gets text where they expected
arithmetic, and nothing says so.

DD#67's candidate table lists `$[ … ]` → `$(( … ))` as "review". The
ratified keep/drop table (DG, 2026-06-21,
[`dd67-bash-sugar-sweep`](dd67-bash-sugar-sweep.md)) gives it no verdict.

Options:

1. **Leave it as text.** That's consistent with every other bare `$`, and DD#64
   names `'$'` as the literal spelling anyway.
2. **Reject `$[` with a diagnostic directing to `$(( … ))`**, as SB4034 does
   for dropped `${var:OP}` forms. One spelling is singled out; the rest of
   the bare-`$` rule stands.
3. **Accept it as 1-to-1 sugar for `$(( … ))`** under DD#67's test.

Recommendation: 2. DD#67 dropped forms that fail its 1-to-1 test, and in
the forms I see dropped, a familiar bash spelling fails loudly rather than
meaning something else.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: no ruling. `echo $[1+2]` prints `$[1+2]` and `echo
"$[3]"` prints `$[3]`. The converter side is done
(bug-convert-dollar-bracket-arithmetic, journal 699), and
dd67-bash-sugar-sweep is done with `$[` left as "review — no verdict".
