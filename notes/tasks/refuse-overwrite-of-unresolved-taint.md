title: "Refuse overwriting an unresolved acquisition"
status: open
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
(`notes-exp/journal/trace-20261209-augmentor-nb.md`). A probe build refused
writes over unresolved taint (assignments, `+=`, array-literal replacement,
re-acquisition, `read`/`readline`/`mapfile`/`argv` targets, `for` binders),
exempting only the caught-attest branch, the acquisition's own `||`/`else`
branch, `_` and scratch bindings. Over the 3,607 programs the spec suite
compiles (plus the C++ corpus and tour): 49 programs, 64 sites.

| class | sites | shape | disposition |
|---|---|---|---|
| A | about 40 | reader loops consuming each value only through `:!` (incl. cells), re-read next iteration; the tour's `check.sb` (3 sites) | legal: `:!` discharges |
| B | about 12 | a failed read ends a loop or `if`, then the binding is read again | legal: failed acquisition |
| count-only | 4 | `read ARR < f` / `read b` then only `len` | legal: `len` discharges |
| dead store | 1 | `argv x; argv x` (c4a9bc) | refused |
| D | 7 | helper/ERR overwrites: DD136 `predicate` specs, `regexresult.44`, `b186b…`, `f4545…`, `reader-forward` | refused; rewrite specs |
| E | 5 | DD128 loop-flow fixtures (`adjpolicy.7`, `loopflow`-family, `1c2ae…`, `6ae45…`) | refused; rewrite as negatives |

So about 13 sites, all spec fixtures, would be refused; no real script is.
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
