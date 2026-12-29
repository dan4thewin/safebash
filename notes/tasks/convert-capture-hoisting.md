title: "sash-convert: hoist a bash capture body into a function (DD139)"
status: open
priority: P2
kind: component
component: [sash-convert]
rc: want
depends:
  - capture-exec-fork
gates:
  - "a bash `$( … )` whose body is not one DD139 producer converts to a top-level function and a one-producer capture, always `$(exec f)` (DG's F4 ruling), with a `# CHECK:` line contrasting it with `$(f)` (DD139 decision 8)"
  - "the function is defined after the functions it calls and before its first use (SB5041), never between a taint and its adjacent attest (DD121), and only at the top level (SB5071)"
  - "enclosing locals, positionals and `$?` reach the function as arguments, and enclosing collection slots are forwarded and renumbered, under names that cannot collide with the source's names"
  - "convert.sh 57.207, 57.212, 57.220, 57.222, 57.224 and 57.225, and the rows `cof`, `cof3`, `f8`, `cap3`, `cap4`, `n2`, `n2b`, `nest`, `cap2` and `d1c`, print bash's output in both backends or are refused loudly"
  - "the capture rows of bug-convert-capture-writes-persist and bug-convert-subshell-process-state-escapes print bash's output in both backends or are refused loudly"
  - "no conversion that is loud on the base becomes silent; round-trip specs fail before the change and under its reversion"

# Hoist a bash capture body into a function

[DD139](../decisions/DD139-capture-single-producer.md) makes a sash capture
hold one producer. Bash's `$( … )` is a subshell, so a body that is not one
producer must become a function, and the capture must call it. Since
[enforce-capture-single-producer](enforce-capture-single-producer.md)
landed (journal 716), the compiler refuses the converter's current output
for such a body with SB5113.

## Contract

DD139 decision 7 (reported for veto) places the function:
- after the functions it calls, and before its first use, because a use
  before the `fn` resolves as an external command, then SB5041;
- never between a taint and its adjacent attest (DD121). The conversion of
  `atpred.4` (since retired by DD139's enforcement) put a function there and
  drew SB5088;
- always at the top level, because definitions are main-list-only (SB5071).
  Hoisting `adjresolve.18`'s body into an `else` block drew SB5071; its
  respelling, adjresolve.19, defines the function at the top level.

Enclosing locals, positionals and `$?` become arguments. Enclosing
collection slots are forwarded with `=name` and renumbered, because the
hoisted function's first forwarded collection is its own `A`: intdisp.4's
`B` becomes `A`, called as `$(f =B)`, as its respelling intdisp.6 does. The
`__` prefix is not reserved (DD125), so the converter must choose a name
absent from the source.

DG ruled DD139's F4 on 2026-12-13: "F4 always exec, with comment on exec
vs no exec". A hoisted capture is always `$(exec f)`, which is faithful to
bash's subshell. It costs a fork, and its text is tainted; most converted
captures already need an attest. The converter does not try to show that
no effect escapes the body.

The comment is DD139 decision 8 (the AI's, reported for veto). Each hoisted
site gets a `# CHECK:` prefix line, emitted unconditionally like the
converter's other CHECK lines; `--annotate` only adds the original text
(`apply_patches`). The line says that `$(exec f)` keeps bash's subshell
isolation at the cost of a fork and tainted text, while `$(f)` would share
`f`'s effects (`cd`, writes, descriptors) and avoid the fork. This task
settles the wording.
[bug-convert-prefix-line-misplaced](bug-convert-prefix-line-misplaced.md)
governs its placement.

`$(exec f)`'s status is implicitly checked, while bash continues after
`x=$(…; exit 3)` unless the status is tested. `ex2` needs the conversion to
handle the status as bash does, with `$(- exec f)`
([capture-exec-fork](capture-exec-fork.md) keeps `-` legal for a void
`f`).

## Rows

- The six convert.sh outputs that the DD139 dynamic census found (journal
  714). They become refusals when enforcement lands, unless this task has
  landed first.
- The converted programs of the closed
  [bug-len-capture-local-binding](bug-len-capture-local-binding.md#converted-programs-2026-12-11):
  `cof`, `cof3`, `f8`, `cap3`, `cap4`, `n2`, `n2b`, `nest`, `cap2` and
  `d1c`.
- [bug-convert-capture-writes-persist](bug-convert-capture-writes-persist.md)'s
  capture rows (`i3`, `i4`, `ce`, `nest2`, `nest`, `sc1`, `sc2`, `us1`) and
  [bug-convert-subshell-process-state-escapes](bug-convert-subshell-process-state-escapes.md)'s
  (`cd1`, `cd3`, `ex2`, `ex3`, `fd1`). `$(exec f)` runs the hoisted body in
  a child, as bash does, so these are expected to become faithful. Those
  tasks keep their gates and their other rows.

The `sash-convert-713` repairs are complete
([journal 713.10](../journal/713.10-converter-main-integration.md)).
They preserve inner patches and safe prefix placement; capture hoisting
itself remains here, ~~blocked on `capture-exec-fork`~~ unblocked since
capture-exec-fork landed (journal 725).

Two of that batch's tasks meet this one:
- [bug-convert-test-capture-drops-collection-keyword](bug-convert-test-capture-drops-collection-keyword.md)
  carries inner patches through an enclosing test rewrite. Replacing a
  capture's text inside a rewritten test is such an inner patch, so the
  hoist needs that repair. That task's own target keeps `array a;` inside
  the capture, which DD139 rule 2 refuses; once this task lands, the
  declaration belongs in the hoisted function.
- [bug-convert-prefix-line-misplaced](bug-convert-prefix-line-misplaced.md)
  places hoisted lines. A hoisted function definition is one, and must not
  land inside a string or heredoc either, as in that task's
  `x="p⏎q$(a[0]=1; echo ${a[0]})"` row.

## The convert.sh specs while this task is open

DD139's enforcement landed first (journal 716). The converter's output for
these rows still keeps each body in its capture, so the specs keep their
ids and their converter-output assertions, and pin the compiler's located
refusal instead of a run:
- 57.207: SB5113 at `:1:3` and `:3:3`. This replaced SB5049's "cannot
  declare `a` inside a `$( … )` capture", a text that no longer exists.
- 57.212: `:1:3` and `:1:41`, in both backends.
- 57.224: `:3:5`, in both backends.
- 57.225: `:1:3` and the inner capture at `:1:20`, in both backends.

57.220 and 57.222 are unchanged. They pin SB4065, a parse error reported
before SB5113, but their outputs also keep a statement-list capture,
`x=$(a+=(q); echo "$(len a)")`.

When this task lands, each of the six asserts what its gate requires:
bash's output in both backends, or a loud refusal of the hoisted program.
Hoisted as written, 57.207's `array a=(s t)` beside its top-level `a=(r)`
draws SB5049's surviving rule, "cannot redeclare global `a` inside a
function" (probed 2026-12-13), so the hoist must rename such a local.

The converter integration adds `cv713.10`, `cv713.15` and
`cv713.23`-`cv713.28` to these acceptance vehicles. Their existing IDs
and converter-output assertions remain; DD139 now refuses their
statement-list captures in both backends. Except for the numeric-review
row `cv713.27`, the specs also check the original Bash output, with and
without converter annotations. The prefix-placement and nested collection
patch claims must survive hoisting, not disappear behind a new refusal.
