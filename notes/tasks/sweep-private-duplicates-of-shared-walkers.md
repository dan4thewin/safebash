title: "Sweep for other private duplicates of shared walkers"
status: open
priority: P2
kind: cleanup
component: [sash]
rc: post
depends: []
gates:
  - "every module-private function whose body duplicates a `crate::ir` / `crate::ssa` walker is listed"
  - "each is either deleted in favour of the shared one, or its divergence is justified in writing"
  - "any behaviour difference found is treated as a bug, not a style issue"

# A fix reached the original and not the copy — twice now

`bug-arith-default-blind-under-subscript` (journal 456): `type_check.rs` held a
**private duplicate** of `ir::walk_arith_expansions`. The shared one was made
total for `ArithExpr::Subscript`/`SubscriptAssign` — its comment names the
hazard explicitly — and the copy never got the fix. Result: an ICE natively and
a silent `sash_atoi("abc")` under `--emit-c`.

`notes/journal/441-the-second-implementation.md` is the same failure in
codegen: `emit_exec_static_argv` had a stale fork of `build_argv_fixed`, which
hid a splat/elide ICE and a missing NUL guard.

Two instances, two different subsystems, same mechanism: **the fork existed, so
the fix had somewhere not to reach.** Neither was found by reading the copy —
both were found while reading something else nearby.

## The work

Enumerate module-private functions that re-implement a walker or builder that
already exists in `ir.rs`, `ssa.rs`, or the codegen helpers. Name collisions are
the cheapest signal (that is how this one surfaced — two functions named
`walk_arith_expansions`), but a renamed copy will not show up that way, so the
index's `block_dupes` view and a read of each pass's local helpers are both
needed.

For each: delete in favour of the shared one, or write down why it must differ.
A divergence nobody can justify is a bug waiting for the next fix to miss it.

One instance is already filed on its own: `type_check::check_subscript_types`
walks expressions privately for DD#80's key-type check and ends in `_ => {}`.
SB4041 runs on `ir::walk_all_exprs` instead. The private walker misses most
index positions, giving a native ICE and a silent C miscompile
(`bug-subscript-key-check-skips-positions`). Like the first two, it was found
while probing something nearby.

## What to watch for when deleting

The one in `type_check.rs` looked interchangeable with
`ir::walk_arith_expansions` and was not — the shared name descends into each
`Expr` via `walk_expr_tree`, while the copy stopped at the root. The
behaviour-preserving target was `walk_arith_expansion_roots`. Check which of a
pair the callback actually assumes before swapping; picking the descending form
would have quietly *widened* coverage, which is a different change.

## A fourth instance, found and fixed (B37, journal 538)

`resolve.rs` resolved command heads inside `$( … )` bodies through its own
walk (`resolve_expr`, `resolve_each`, `resolve_test_expr`), which missed a
parameter expansion's index, the leaves of `$(( … ))` and `(( … ))` tests. A
command there kept a bare head, which the taint pass reads as clean. The walk
is deleted in favour of `Statement::cmdsub_bodies_mut`, a twin of the
checkers' `cmdsub_bodies` pinned by `ir::cmdsub_twin_tests`.

Unlike the first two, it was not a fork: it predates the shared walk
(d4fdc63, 2026-06-22, against 93d4ac1, 2026-09-29) and shares no name with
it, so the name signal above would not have found it. Compare what each walk
reaches, not only what it is called.

## A fifth instance, found and fixed (B120, journal 539)

A function pipeline stage set up its call through its own copy of the
inliner's argument handling. The copy took the caller's positional array
before lowering the arguments, so an argument reading the caller's `$1` or
`$#` found no array: an ICE in both backends, and a wrong `$#` in C. F2
deleted the copy: `build_function_pipeline_stage` now calls
`inline_function_call` inside `enter_forked_child`/`exit_forked_child`
(stgarg.1-9).

## `Program::function_defs` and the scans it could replace (F3, journal 541)

F3 added `ir::Program::function_defs` and moved the transform's
`register_functions` and `bindings::resolve` onto it (B8, B16). Journal 566
corrects its scope: SB5071 permits program-level definitions only, not END
definitions. The shared helper remains; the extra definition root is gone.
- `resolve.rs`'s recursive `collect_functions` is deleted in journal 566;
  command resolution uses `function_defs`. Handler commands still resolve.
- `type_check.rs`'s scans are repaired in journal 565:
  `infer_collection_signatures` and `type_check` use `function_defs`, and
  `infer_types` is deleted. Collection calls in both roots share global
  metadata; `typeflow.23`, `.24`, `.27` and `.28` pin that traversal.
- Predicate-definition collection, undeclared-read function names, scope
  enumeration and taint definition checks use only program-level definitions.
  Journal 566 removes their obsolete definition traversal.
- `validate.rs` `collect_functions` runs before SB5071 rejects a misplaced
  `fn`, so it keeps recursing for diagnostics, including invalid source.
  It does not grant placement permission and is not a candidate.

## Instances six and seven, found and fixed in F5 (B53, journal 543; B73, journal 544)

- `analyze_arity` inferred a function's signature from its own copy of the
  body walk: eleven `sig_scan_*` functions ending in `_ => {}`. The copy
  missed positional reads in six positions (an assignment index, a
  dispatch pattern, a redirect target, …), so calls drew a false SB5043.
  It now runs `ir::walk_scoped_stmts` and `ir::walk_own_exprs`.
- Arithmetic had three private call walkers. type_check's
  `walk_arith_funccalls` spelled out its recursion behind a `_ => {}` that
  swallowed `Subscript`/`SubscriptAssign`, so a sexpr under a subscript
  index escaped every type_check rule (`$(( a[(toupper x)] ))` printed `1`).
  validate's `walk_arith_intrinsic_calls` had had the same wildcard until
  `bug-sb5012-blind-to-arith-status-reads` repaired it in place, and that
  repair never reached type_check's copy: this task's title pattern, a
  third time. All three are gone. `ir::walk_arith_funccalls` runs over
  `ir::walk_arith_nodes`, whose descent is the total `ArithExpr::children`.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: seven instances were fixed one at a time (journals 441,
456, 538, 539, 541/565/566, 543, 544), and the check_subscript_types instance
is done (journal 670). Gate 1's enumeration of all module-private duplicates
has never been done or recorded. Status `next` becomes open.

Open tasks citing this pattern: bug-len-capture-local-binding,
bug-multi-digit-positionals and tie-sexpr-operand-predicate-to-lowering.
Another instance was subscript_subjects' private expression-walk composition,
which omitted imports inside ArithTest while the walk_expr_tree path for
`$(( ))` reached them. Journal 710 replaces that composition with the
existing `ir::walk_own_exprs` and also recognizes indexed ParameterExpansion
subjects (bug-arith-test-scalar-subscript-crash). Bare arithmetic subjects
still need their separate shared walker; no new private traversal remains.

## DD139, 2026-12-13

[bug-len-capture-local-binding](bug-len-capture-local-binding.md) closed
as superseded by [DD139](../decisions/DD139-capture-single-producer.md).
Since [enforce-capture-single-producer](enforce-capture-single-producer.md)
landed (journal 716), no legal program introduces a collection inside a
capture. Its private walker in `validate.rs` (`check_len_operands` →
`check_len_in_scope` → `check_len_in_stmt` → `flag_len_cmdsub`) still
duplicates the canonical read walk, and deleting it stays with this task.
The other two citing tasks are unchanged
([journal 714](../journal/714-captures-hold-one-producer.md)).

## Wrapper peels, 2026-12-15

[Journal 720](../journal/720-one-peel-three-views.md) made
`Statement::peel_wrappers` the one peel through `-`, `!` and a redirect,
with a view per question (`Value`, `Predicate`, `Stage`). It deleted:
- validate's `peel_capture_wrappers`, which looked through `-` and a
  redirect but not `!`, and whose doc cited the removed
  `unwrap_subst_wrappers`;
- a copy of it in `transform/stmt_handlers.rs`;
- validate's predicate traversal (`collect_predicate_uses_stmt`,
  `mark_if_predicates`, `mark_condition_predicate`,
  `mark_predicate_operand`) and type_check's copy of it
  (`stmt_predicate_positions`, `if_predicate_positions`,
  `condition_predicate`, `predicate_operand`). Both now run
  `Statement::for_each_introduced_predicate_call`.

The type_check copy is this task's pattern again. The peel fix reached
validate's traversal, so a redirected void predicate became SB4037, and
type_check's copy kept the old shape: a redirected int function in a
condition, or as a list's left operand, still compiled where SB4030 should
fire (peel.38-.41).

Seven statement-shape predicates still match the wrappers by hand, and six
of them look through only part of the set. I read each. I did not establish
whether each omission is justified, and the list is what I came across, not
a census:
- `classify_producer` (function_facts.rs) looks through a redirect only.
  Its `Status` doc lists a negation among the shapes that yield a status
  the caller can see, and says nothing about `-`.
- `check_void_suppression` (transform/statements.rs) receives the statement
  under a `-` and looks through a redirect. SB4019 refuses `- !`.
- `leaf_status_after` (validate.rs) looks through a redirect only. Its
  comment cites DD#55 (spec 55.15) for not looking through `-`.
- `stmt_backgrounds_job` and `stmt_reaps_child` (validate.rs) look through
  `-` and a redirect, not `!`. I did not check whether `!` can reach
  either.
- `check_cmd_at` (validate.rs) looks through `-` and hands every other
  shape to `check_stmt_bodies` at `CmdPos::Statement`. That loss of
  position is [bug-sb5073-misdescribes-position](bug-sb5073-misdescribes-position.md).
- `stmt_always_ends` (validate.rs) recurses through all three wrappers; its
  `_ => false` arm is unaudited.

Gate 1's enumeration of module-private duplicates is still undone.

## Redirect targets, 2026-12-16

[Journal 723](../journal/723-a-redirect-is-taken-as-meant.md) found this
task's pattern in DD#86's order for a redirected command: its arguments,
then each target beneath the redirects before it, then the command beneath
them all. Two walks implement that order: the census's
`OutputTaint::walk_redirected` (output_taint.rs) and validate's
`taint_redirect_inputs`. They share only `redirect_reads_new_input`, which
the census reaches through `Feed::beneath` and `shape_paths`, and validate
through its own `beneath`.

Before journal 723, both walks gave every target the stdin the command was
given, so they agreed and both were wrong. The census fix reached one walk,
and the taint walk kept the bug. On the R2 gate's binary, a capture in a
target after `< FILE` drew a false SB5100 (pread.77). Journal 723 fixed it
there too. pread.66-69 and .75 pin the census's order, and pread.77-82 the
taint walk's.

I extracted no shared helper. As I read the two walks, they carry different
state, a `Feed` and a `SlotCx`, so what they could share is the order
itself. Gate 2 still applies to the pair: either one shared walk of the
order replaces both, or their divergence is justified in writing.

## Journal 726, 2026-12-20

Three more instances of this task's pattern.

- **The positional pair.** SB5024 (`check_positionals_expr`) and SB5045
  (`dollar_at_expr`) each walked positionals in their own copy, and both
  copies missed a positional used as a map index under a disposition (in a
  value, in `$(( … ))` and in `(( … ))`) and as a slurped path. errors.sh's `e.dd46` header records the base failures: panics, a
  C-backend miscompile and a clean compile. They are now one walk,
  `walk_param_names_in`, over `ir::walk_own_exprs`.
- **`check_scalar_splat` missed journal 710's repair to its sibling.**
  Journal 710 moved `subscript_subjects` onto `walk_own_exprs`. Its SB5079
  twin, whose doc said the walk was `check_scalar_subscript`'s, kept the old
  composition and its `(( … ))` blind spot. Fixed the same way, along with
  `check_len_in_stmt` (types.sh `aseam.1`-`aseam.2`).
- **The converse hazard.** A self-recursive callback handed the descending
  walk reports twice: `check_elide_arith` raised SB5046 twice through a
  `(( … ))` test. It now takes `walk_arith_expansion_roots`.

The sibling expression walkers `check_elide_expr`, `check_argv_splat_expr`
and `type_check::walk_value_default` were made total rather than replaced.
As I read them, each carries state that depends on position. `check_elide_expr`
tracks whether a position may elide, and `check_argv_splat_expr` whether it is
a scalar or a list. `walk_value_default` stops at `$(( … ))`, which the
arithmetic pass owns. So gate 2 applies to them: their divergence from
`walk_expr_tree` is position state, not a second copy of the structure.
