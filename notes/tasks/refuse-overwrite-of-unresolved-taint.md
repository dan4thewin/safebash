title: "Refuse overwriting an unresolved acquisition"
status: done
outcome: pushed
priority: P2
kind: compiler
component: [sash]
depends:
  - DD128-exit-err-adjacent-attest
gates:
  - "DD128 is amended first: rules 8-9 and section 3 replace retention through ordinary writes with refusal, under the exemptions below"
  - "an ordinary write, re-acquisition, reader target or for binder over a binding with unresolved taint is refused with a new SB code, naming the unresolved acquisition and the fixes"
  - "the caught-attest failure branch, an acquisition's own failure branch (`x=$(cmd) || x=default`, `else`), `:!`-consumed values, failed acquisitions and count-only (`len`) uses are not refused"
  - "SB5020 reads, DD127 summaries, DD136 recovery and native/C agreement are otherwise unchanged; the D/E specs below are rewritten deliberately, with predicted flips"
  - "new specs are red on the pre-change binary, and independent reversions of each exemption turn their specs red"

# Refuse overwriting an unresolved acquisition

## Resolution (journal 719)

DD128 rule 9 now refuses (SB5114) a write over an undisposed successful
acquisition. On 2026-12-14 DG settled the two questions the implementation
raised: "refuse appends, and capture-consistent". An append counts as a
write, and an unnegated pipeline's failure edge is its in-shell last
stage's, whichever stage failed.
[Journal 719](../journal/719-disposal-before-overwrite.md) implements the
rule and lists the choices I made without asking, for DG's veto.

The gates:
1. DD128 rule 9 is rewritten, and §3 gains "Overwriting an undisposed
   acquisition (rule 9)", with four known residuals. Rule 8 needed no
   change: it says how taint is resolved, and rule 9 names resolution as
   one disposal. DD121, DD127 and DD91 now agree with it.
2. Every write kind over an undisposed acquisition is SB5114, naming the
   acquisition and the fixes: re-acquisition, appends, declarations,
   `unset`, cell writes, reader and fill targets, `for` binders, and a
   helper's write relayed at its call. dispose.1-.6, .10, .11, .14 and .15
   pin these by location.
3. The exemptions stay legal: the caught attest's failure branch
   (dispose.7), an acquisition's own failure edge (.8, and .9 for a
   pipeline), `:!` and `len` (.12, .13 in a forked stage, .19 on a cell),
   `_` and scratch bindings (.16, .17). A failed attest disposes of nothing
   (.6), and a scratch cell write draws DD131's SB5103 alone (.18).
4. The full sweep is green in both modes. Over the 3,647 programs the suite
   compiles, comparing full stderr and status with the prechange binary,
   10 are newly refused: eight spec fixtures and the tour's checker
   (harvested twice). Two that were already refused, errtaint.21 and .24,
   now report SB5114 before the SB5067 they assert. Each refused spec was
   rewritten to keep its claim and its id, so the gate predicts no flips.
5. On the prechange binary every new refusal is red and every new positive
   is green. Each of 23 reversion stubs reverts one part of the rule, and
   every positive turns red under the stub of the part that keeps it legal.

Corrections to the measurement below:
- The probe had none of the `:!`, failed-acquisition or `len` exemptions,
  and did not cover `unset`, arithmetic or slot writes, so its counts do
  not predict the final rule's.
- `argv x; argv x` is not a dead store: a filler appends.
- docs/tour/check.sb was not legal through `:!`. Its only `:!` was inside
  the branch that displays output, so the path-sensitive rule refused it,
  and the checker was rewritten. A real script needed the change.

[rule9-disposal-precision-followups](rule9-disposal-precision-followups.md)
owns the permissive residuals and one gap I could not demonstrate.

## Decision (DG, 2026-12-09)

DD128 rule 9 keeps taint through ordinary writes, so `v=$(getenv X); v=known`
leaves `v` "tainted" with clean bytes (§3: "unresolved under the required
protocol"). DG: *"there is no valid use for overwriting a tainted value
outside of the caught attest branch - it should be refused."* Settled:

- An unread variable is already SB5050; nothing new is needed there.
- `x=$(cmd) || x=default` stays legal: a write on the acquisition's own
  failure branch (`||`, or the `else` of `if x=$(cmd)`). It does not
  resolve taint; the compound still needs its adjacent attest.
- No re-acquisition: `x=$(a); x=$(b); attest x` is refused.
- No discarded-input carve-out (YAGNI), but:
- A forced read `:!` discharges the acquisition's obligation for this rule
  (explicit acceptance), so `while readline x { … ${x:!} … }` stays legal.
  It still does not resolve taint for ordinary reads.
- A failed acquisition leaves no obligation (no data arrived): the failing
  read that ends `while readline b { attest b }` does not make the next
  `readline b` an overwrite. Ordinary reads of it stay checked.
- Count-only use stays legal: `read ARR < f; echo "$(len ARR)"` has valid
  uses (DG: "keep those as-is"), so `len` also discharges.

## Measurement

Found from the trace augmentor's NB store notes, which exposed two corpus
programs reading DD128-retained taint
(`notes/journal/724.104-trace-20261209-augmentor-nb.md`). A probe build refused
writes over unresolved taint (assignments, `+=`, array-literal replacement,
re-acquisition, `read`/`readline`/`mapfile`/`argv` targets, `for` binders),
exempting only the caught-attest branch, the acquisition's own `||`/`else`
branch, `_` and scratch bindings. Over the 3,607 programs the spec suite
compiles (plus the C++ corpus and tour): 49 programs, 64 sites.

| class | sites | shape | disposition |
|---|---|---|---|
| A | about 40 | reader loops consuming each value only through `:!` (incl. cells), re-read next iteration; ~~the tour's `check.sb` (3 sites)~~ (refused; see Resolution) | legal: `:!` discharges |
| B | about 12 | a failed read ends a loop or `if`, then the binding is read again | legal: failed acquisition |
| count-only | 4 | `read ARR < f` / `read b` then only `len` | legal: `len` discharges |
| append | 1 | `argv x; argv x` (c4a9bc): a filler appends (DD131 rule 5), so this is not a dead store | refused: appends count (DG, 2026-12-14) |
| D | 7 | helper/ERR overwrites: DD136 `predicate` specs, `regexresult.44`, `b186b…`, `f4545…`, `reader-forward` | refused; rewrite specs |
| E | 5 | DD128 loop-flow fixtures (`adjpolicy.7`, `loopflow`-family, `1c2ae…`, `6ae45…`) | refused; rewrite as negatives |

~~So about 13 sites, all spec fixtures, would be refused; no real script is.~~
(False: the tour's checker was refused; see Resolution.)
The probe did not cover `unset`, arithmetic writes or collection-slot writes.

## Implementation notes

The probe added `SlotCx::check_overwrite(name, span, tainted, diags)` in
`sash/src/validate.rs`, called from `taint_scalar_assignment`,
`taint_array_literal_assignment` (whole-subject), `taint_command` before
`taint_reader_target`, and `for_pass` before rebinding. A new
`SlotCx::acquisition_fallbacks` list was extended in
`taint_uncaught_list` (right of `||`, from `stmt_taints(left)`) and in
`taint_if`'s `else` (from `block_taints` of each condition). It skipped
`probing`, `_`, scratch bindings and positional digits (`tainted_read_target`
reports `$(argv 1)`'s `1` as a target). The `:!`, failed-acquisition and
`len` exemptions are not in the probe: they need the checker to record
whether an unresolved origin was consumed by a forced read or count, and
whether it came from a successful acquisition. Helper writes arrive through
DD127 summaries and must be refused at the call, as SB5020 is.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: DG decided this on 2026-12-09 (recorded in the task);
journal 694 and status.md ~140-160 list the owner as open. DD128 R9 is not
amended and still says ordinary writes preserve taint. `str x=$(- getenv A);
x=$(- getenv B); attest x [[ -n $x ]]` is still accepted. The depends entry
names a decision file, not a task; the real prerequisite is this task's own
DD128 amendment gate. The cited validate.rs insertion points still exist:
SlotCx 11804, taint_scalar_assignment 8537, taint_array_literal_assignment
8652, taint_command 8977, taint_reader_target 9059, for_pass 8366,
taint_uncaught_list 8307, taint_if 7981, stmt_taints 5897, block_taints 8279
and tainted_read_target 9131. The filed kind was work.
