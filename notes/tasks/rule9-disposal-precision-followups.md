title: "DD128 rule 9 disposal precision follow-ups"
status: open
priority: P3
kind: compiler
component: [sash]
rc: want
depends: []
gates:
  - "a `:!` or `len` disposes of an acquisition only where it runs: in a skipped `||` operand of a test or of arithmetic, or in a capture there, it disposes of nothing, so lazy1-lazy3 below are SB5114"
  - "EXIT checks a write to an inherited binding against the acquisitions main and the signal checkpoints can leave undisposed, as it checks their taint"
  - "a function's own taint stranded in its caller's binding by an abort path is pending there, or a spec pins the rule that refuses every such shape first"
  - "SB5020 reads, DD127 summaries, DD136 recovery and native/C agreement are otherwise unchanged; each repair has a spec red on the binary before it, and a reversion control"

# DD128 rule 9 disposal precision follow-ups

Filed with [journal 719](../journal/719-disposal-before-overwrite.md), which
implemented DD128 rule 9 (SB5114). DD128's "Overwriting an undisposed
acquisition" lists the known residuals, and two of them are permissive: they
accept a write rule 9 refuses. Neither loses taint. A write over a disposed
acquisition keeps its taint, so every read of the binding is still checked
(SB5020). What they lose is rule 9's own guarantee, that no acquisition is
overwritten before anything disposes of it.

## Statement-granular disposal

`consumed_names` (validate.rs) collects every forced read and `len` count in
a statement's own words, and `taint_statement_inputs` disposes of them all
before the statement's effect. A lazily evaluated part therefore disposes
even when it is skipped. On journal 719's binary each of these compiles; the
first and third print `yes` and `b`, the second `1 q`:

```
lazy1:
str y=set
str x=$(/bin/echo a)
if [[ -n $y || ${x:!} == a ]] { echo yes }
x=b
echo "${x:!}"

lazy2 (run with one argument):
argv x
int r=$(( 1 || (len x) ))
x=(q)
echo "$r ${x[0]:!}"

lazy3: lazy1, with `"$(strlen "${x:!}")" != 0` as the right operand
```

Without the lazy operand, the write is SB5114 at 4:1 in lazy1 and at 3:1 in
lazy2. The default of `${y:-…}` cannot hold one: it is a literal (SB4070,
91.29).

## EXIT's inherited bindings

EXIT treats every inherited binding as disposed. This compiles and prints
`done`, although main left `g`'s acquisition undisposed:

```
str g=start
EXIT { g=done; echo "${g:!}" }
g=$(/bin/echo a)
exit 0
```

Written in main, the same write is SB5114. EXIT already checks reads against
its actual incoming states (DD128); pending state could follow the same
paths. ERR has no such residual, since it cannot write an inherited binding
at all (DD135, SB5102).

## Generator pending state

A normal return carries none of a function's own taint; SB5067 refuses that
at the definition. An abort path can strand it in the caller's binding:
`apply_summary_effects` adds `summary.gens` there through
`extend_mapped_taint` and `extend_generator_origins`. That adds taint but no
pending state, so a later write to that binding in the caller would not be
refused. Every shape I tried is refused first by another rule, so I found no
program that shows it:
- `fn grab { argv A }` called as `grab =mine` is SB5067 at its `argv A`
  (1:11): a function's own taint never leaves its body (DD127, journal 718);
- the same fill in an ERR attempt, `fn grab { argv A; fail 7 }` with
  `: grab =mine` in ERR, is SB5067 at the attempt (4:3);
- `fn grab { A[0]=$(/bin/echo x) }` is SB5021 at 1:16.

If DD127 ever lets a function's own taint reach its caller, this has to be
fixed first.

## Outside this task

DD128's ~~two~~ over-refusing residuals belong elsewhere:
- ~~the arguments-first analysis order, against the runtime's early read of a
  scalar redirect target (dispose.15), belongs to
  [q-stage-capture-redirect-order](q-stage-capture-redirect-order.md);~~
  no longer a residual: journal 758 made the runtime read a target after
  the arguments too ([q-stage-capture-redirect-order](q-stage-capture-redirect-order.md)),
  so dispose.15's SB5114 is exact;
- a loop body that cannot run, because its condition always breaks
  (adjpolicy.7), is still checked as reached and loops back. That is how
  the taint walk treats such a condition, not a rule 9 choice.
  adjpolicy.7 is retired by journal 750: DD143 refuses a `break` in a
  condition (SB4083), so that spelling no longer compiles.
