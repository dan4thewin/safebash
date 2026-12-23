title: "A write has no value"
date: 2026-12-20

# A write has no value

[Journal 728](728-the-first-word-decides.md) found two pre-existing bugs in
how a `(( … ))` statement handled a write inside it. `(( (f (x=7)) ))`
panicked at `transform/expr_handlers.rs:715`. `int x=1; (( x + (x=-1) ))`
printed `rc=0 x=-1` where bash prints `rc=1 x=-1`, because the write ran
before the read. Both came from the hoist: the transform moved an embedded
plain or compound assignment into a store in front of the test. That was
DG's fork A of 2026-08-28
([bug-nested-arith-assign-dropped](../tasks/bug-nested-arith-assign-dropped.md)).
His 2026-11-08 ruling, recorded in
[journal 593](593-writes-do-not-answer.md), superseded it:

> an assignment or mutation shouldn't have a result; a comparison should, I
> think and thus it should be an error to have such as a statement;
> suppression should be rejected

[DD#31](../decisions/DD31-arith-disjoint.md) rules 2 and 4 hold it. Gate 3
of
[q-arith-test-statement-status](../tasks/q-arith-test-statement-status.md)
states the part implemented here: "Parentheses do not give a mutation a
result; a write used as another expression's operand is rejected". The fix
was settled, so this entry records how it was built and checked, on the
branch `dd141-named-parameters`. It also closes
[bug-sb4020-advice-for-nested-mutation](../tasks/bug-sb4020-advice-for-nested-mutation.md),
whose SB4020 told an author already writing a `(( … ))` statement to "use
(( )) statement instead".

Measured on journal 728's binary (`0abd2f2b`) and the final one
(`8d2e668d`):

| Program | 728 | 729 |
|---|---|---|
| `int a=1; (( (a=0) )); echo "$? $a"` | `1 0` | `0 0` |
| `int a=0; if (( (a++), a > 0 )) { echo "y $a" }` | SB5007 and SB4020 | `y 1` |
| `int x=1; (( x + (x=-1) )); echo "$? $x"` | `0 -1` | SB4020 |
| `int a=0; (( 1 + (a=2) )); echo "$? $a"` | `0 2` | SB4020 |
| `int a=0; int b=0; (( (b = (a += 2)) )); echo "$a $b"` | `2 2` | SB4020 |
| `int a=0; while (( (a++) < 3 )) { echo $a }` | SB5007 and SB4020 | SB5007 |
| `int a=0; (( (a=1) )) &` and `- wait; echo $a` | `0` | SB4024 |

Each SB4020 in the last column says "mutation of X cannot supply a value —
perform it as its own `(( … ))` statement", naming the write's target. A
parenthesized write is the bare write: it stores, its status is 0, and the
rules for an assignment statement apply to it, so in the background it is
SB4024 "a variable assignment isn't allowed in a background job".

## Parse

- `classify_arith_expr` is total. `Paren` answers what its content answers,
  and `BinOp` goes through `binop_kind`, total over `IrArithOp`. Its
  catch-all `_ => Test` used to make `(( (a=1) ))` a test whose store the
  transform hoisted. Then the status followed the assigned value,
  evaluation was reordered, and every rule keyed on an assignment statement
  (redirect, pipeline stage, `&`, a condition's comma parts) answered for a
  test instead.
- `lower_arith_mutation_structured` gains a `Paren` arm, so `(( (a=1) ))`
  lowers as `(( a=1 ))`: as a statement, in a `for` loop's init and step,
  and as a condition comma's non-final part.
- `reject_mutation_operand` is the one SB4020 constructor for a write used
  as an operand. It names the target through `ir::mutation_target_in` and
  makes no claim about order (Decisions). `parse/mod.rs` re-exports it for
  validation.
- `reject_nested_mutation` is total over `ArithExpr`:
  - an assignment's value goes through the constructor;
  - a cell assignment's index and value both do. The index arm was missing,
    so `(( v[i++] = 9 ))` fell through to `check_arith_value_mutation`,
    whose text named a `$(( … ))` its author never wrote (31.184);
  - a comma part and a parenthesis recurse (31.195; Findings);
  - a prefix `++`/`--` is an ICE (`PREFIX_INCDEC_INVARIANT`);
  - every other variant is left to validation.
- `arith_comma_group` is extracted from `lower_arith_mutation_structured`
  (Complexity).
- The unit test `reject_nested_mutation_rejects_prefix_incdec` replaces
  validation's `arith_has_incdec_rejects_prefix_incdec`.

## Validate and lower

- `validate_arith_as_statement` pushes SB5007 for a comparison as before,
  then the constructor's SB4020 for a write among the test's operands.
  `classify_arith_expr` sends every top-level write, parenthesized or not,
  to the assignment path, so a write found here is always an operand.
- In a condition, a top-level write is an assignment statement and gets
  `validate_assignment_stmt`'s SB5007. An operand write gets
  `validate_arith_in_condition`'s SB5007. Either way it is one report,
  where 728 added an SB4020 for the same write (31.192, cov.377).
- Deleted from validate.rs: `check_arith_test_placement`,
  `arith_unhoistable_reason` with its three texts, `arith_has_incdec`,
  `arith_has_subscript_assign`, `arith_mutation_under_cond`, the test
  helper `prefix_incdec` and the test above.
- transform/statements.rs: `lower_arith_test_stmt` no longer holds a write.
  `hoist_arith_mutations`, `hoist_mutation_node`, `emit_arith_store` and
  their two unit tests are deleted.
- ir.rs: `ARITH_TEST_HOISTABLE_INVARIANT` is deleted.
  `ARITH_IR_MUTATION_INVARIANT` and its comment now say where each write is
  lowered or refused.
- The ICE text at `transform/expr_handlers.rs:715` names those refusals
  instead of the hoist.
- In sash/src, 9 files change: 296 lines added, 520 deleted.

## IR v12 and its consumers

- IR v12 (journal 727, unmerged) also stops producing
  `arith_compound_assign`. Every compound assignment lowers to an assignment
  statement, and `arith_assign` occurs only as an attest predicate's
  top-level `=` (DD#93). emit_ir's `CompoundAssign` arm joins `PostIncDec`
  and `SubscriptAssign` under `unreachable!`, pinned by the unit test
  `arith_rejects_compound_assign`. docs/IR.md says so and drops the row.
- **sash-cpp transpiler:**
  - `ArithCompoundAssign` is gone from wire/ast.rs, tree.rs and
    checked/references.rs.
  - In emit.rs, `admit_write` admits only a converting attest's root.
  - In emit/expressions.rs, `arithmetic_write` is deleted and the
    `ArithAssign` value arm is `unreachable!`.
  - Two README rows are updated.
- **sash-trace:** print.rs loses its `arith_compound_assign` arm.

## Specs

`spec/arithmetic.sh` goes from plan 567 to 578, and `spec/coverage.sh` from
371 to 368. Both are dual mode. Per mode there are 21 new ids and 13
retired: 42 and 26 per sweep.

| Ids | Group |
|---|---|
| 31.178-31.185 | a write used as an operand is SB4020 with the new text: 178-181 compiled through the hoist, 182-183 were ICEs, 184 named a `$(( … ))`, 185 is the advice task's ar1 shape |
| 31.186-31.190 | a parenthesized write is the bare write: status 0, `++`, a cell, a `for` loop's init and step, SB4024 in the background |
| 31.191-31.194 | conditions and comparisons: a condition comma's parenthesized write is a prelude, an operand write in a condition is one SB5007, and a parenthesized comparison, alone or after a write, is SB5007 as a statement |
| 31.195 | a parenthesized assignment's value is an operand (Findings) |
| cov.377 | a cell write in a condition is SB5007 alone |
| cov.378, cov.379 | SB4020 names the target, a cell as `v[…]` |

Retired, because each asserted what the ruling withdraws:

| Ids | Asserted |
|---|---|
| 31.26, 31.27, 31.31 | an operand assignment applies: `(( 1 + (a=2) ))` sets `a` |
| 31.137-31.140 | the hoist's residual ternary; 31.140 took the status from it |
| cov.257, cov.260, cov.261 | an operand compound assignment applies |
| cov.185 | SB5007 and SB4020 for one write |
| cov.262, cov.263 | the hoist's refusal texts |

Changed in place:

- **31.35 and 31.36** asserted only SB4020, and **31.120** SB4020 with
  "mutation of y". Each now asserts the full sentence, and 31.120 also
  asserts that it does not contain " first". So does 31.178.
- **cov.256, cov.258 and cov.259** keep their assertions under a rewritten
  comment. Each is a parenthesized compound assignment as a statement's
  write, which the `Paren` arm now lowers.

The rule I used: retire and replace a spec whose assertion contradicts the
new contract, and strengthen in place one whose contract stands.

## Negative control and reversion stubs

- On 728's binary, `arithmetic.sh` has 21 red per mode, native and C:
  31.35, 31.36, 31.120 and 31.178-31.195. `coverage.sh` has 3 red per
  mode, cov.377-cov.379.
- `6e7193a8` is the build whose message ended "statement first" (Decisions).
  It turns exactly 31.178 and 31.120 red.
- `5488ee07` stubs `reject_nested_mutation`'s `Paren` arm to `Ok(())`. A
  native run turns exactly `native:31.195` red.

## Corpus

I reused journal 728's 7,580 harvested `-c` programs, compiled each with
`--emit-ir`, and compared exit status, full stderr and the IR's sha256.

The gate-1 binary (`d18b0984`) differs from 728's (`0abd2f2b`) on 46:

- **8 in the IR only.** A parenthesized write is now an assignment
  statement, not a test with a hoisted store: `(( (a=2) ))`,
  `(( (a+=2), 1 ))`, `(( ((a=7)) ))`, `(( (a-=3) ))`, `(( (a+=2) ))`,
  `(( (a+=5) ))`, `for ((i=0;i<2;(i+=1)))` and `(( a=2, (b=3) ))`.
- **10 compiled before and are refused now.** They are exactly the ten
  retired specs that asserted output (31.26, 31.27, 31.31, 31.137-31.140,
  cov.257, cov.260, cov.261).
- **28 in the diagnostic text only:**
  - 13 said "mutation of X not allowed in statement (( )) expression
    context — use (( )) statement instead" and now give the new sentence
    (7 for `y`, 4 `d`, 1 `v[…]`, 1 `b[…]`);
  - 4 gave a hoist text and now give the new SB4020 (2 embedded `++`/`--`,
    1 embedded `a[i]`, 1 under `&&`/`||`/`?:`);
  - 11 gave SB5007 plus a hoist SB4020 and now give SB5007 alone.

The final binary (`8d2e668d`) matches `d18b0984` on all 7,580. The corpus
predates 31.195.

## Trace, re-harvest and slice-test

Run on the gate-1 binary.

- **sash-trace:**
  - harvest: 3791 exported, 143 needing options;
  - cli-test: 10 ok;
  - roundtrip: 3791 ok;
  - compile: 3786 ok, and 5 rejected, all known exceptions (2 SB5112 for
    fd 99, 3 SB5020);
  - execute: 3716 ok, 70 nondeterministic, 5 augmented-build;
  - 2736 programs emitted at least one trace line.
- **Why that equals journal 727's counts.** I checked, and it is a
  coincidence. Over the six spec files changed since 727, each harvest holds
  823 sources and they share 807.
  - 727's 16 others: 13 that no longer compile (10 from this entry; 141.7,
    atint.34 and sx.27 from 728), 2 mktemp-named, and 1 respelled taint.sh
    program.
  - This harvest's 16: 5 new specs here (31.186-31.189, 31.191), 8 from 728
    (sx.71-sx.75, sx.90, and the rewritten 141.7 and atint.34), 2
    mktemp-named, and the respelling.
- **sash-cpp slice-test**, over a frozen corpus of 2402 files: native
  shared-contract 245 cases, consumer boundary 312, regex validator I/O 4,
  generated C++ 246. It printed 106 `ok` lines and no `not ok`.

## Complexity

The `Paren` arm took `lower_arith_mutation_structured` to cc 11, cog 4.
The complexity gate's bars were cc 10.44 and cog 4.18, three times the
means, so a commit touching it would have been refused. Extracting
`arith_comma_group` (cc 2, cog 0) left it at cc 10. Gate 1 ran before the
extraction, and gate 2 after it.

## Findings

- **31.195, found while drafting this entry.** I looked for the spec that
  pins `reject_nested_mutation`'s `Paren` arm and found none.
  - Without the arm, `(( (b = (a += 2)) ))` is still refused, but in the
    wrong words. The assignment's value lowers to `b = $(( a += 2 ))`, so
    `check_arith_value_mutation` reports a `$(( … ))` the author never
    wrote.
  - On 728's binary the program compiled and printed `2 2`.
  - 31.195 asserts the operand sentence, and the stub above turns it red.
    Gates 1 and 2 had already passed without it, so gate 3 added it.
  - Elsewhere, 728's binary gave the same parenthesized assignment SB5007
    for `b` in an `if`. In a `for` slot it compiled and ran. Before `&` it
    compiled, and the job's writes were lost: `echo "$a $b"` after `- wait`
    printed `0 0`. The final binary gives SB4020 for `a` in all three.
- **A `$(( … ))` value keeps its own texts.** A write there is SB4020, as
  before, from `check_arith_value_mutation`, in two texts:
  - `$(( (a=2) + 1 ))` and `$(( 1 + (a=2) ))` give "an assignment or
    `++`/`--` inside `$(( … ))` can't take effect — perform it in a separate
    `(( … ))` statement";
  - `$(( a++ ))` and `$(( b = (a += 2) ))` give "mutation of a not allowed
    in $(( )) expression context — use (( )) statement instead", which
    names `b` for the second.

  The second is the wording the advice task retired from statements. Here
  its advice fits, since the author is not writing a statement, and the
  advice task's gates do not cover it. I left both unchanged. My first draft
  of the q-arith note said the new constructor covered a `$(( … ))` value.
  Measuring showed otherwise, and I corrected the note before committing.
- **R2 does not leak through the hoist.**
  `map m; m[k]=1; int n=0; - (( n = ${m[$(/bin/false)]:-0} )); echo "after $n"`
  still prints `after 0` under `--no-taint`, in both backends.
  - It leaks through the parse-time lowering of a top-level `(( n = … ))`
    into `suppressed { assignment n = arithmetic }`. At `825fea9f`, which
    recorded R2, `classify_arith_expr` already made that form a mutation,
    so the hoist never handled it.
  - `reject-nonadjacent-suppression` and `q-suppression-reach-residuals`
    both blamed `hoist_arith_mutations`. Both are corrected; the done
    task's sentence is struck in place.
  - The parenthesized spelling leaks the same way.
  - `q-arith-test-statement-status` gate 2 still owns refusing the `-`.
- **A stale comment in ssa_taint.rs.** The comment over the
  unreachable-value tests said an `ArithExpr` value was built "by a hoisted
  `$(( … ))`". It was written in `b260c5c7` (2026-09-28). At that commit,
  as now, the only producers outside tests were the for-loop index
  increments in transform/pipelines.rs (`lower_for_array` and
  `lower_for_argv_slice`). The hoist built none. The comment says so now.
- **Three ICEs are SB4020 now:** 31.182's `(( (f (a+=1)) ))`, 31.183's
  `(( v[(i=1)] ))` and journal 728's `(( (f (x=7)) ))`. Each write reached
  the value lowering at `transform/expr_handlers.rs:715`.

## DDs, docs and tasks

- **DD#31:** "Enforcement pending" becomes "Partial enforcement", which
  says what is enforced and what `q-arith-test-statement-status` still
  owns. The comma section adds that parentheses no longer disguise a
  mutation.
- **DD#55:** the same change, for the error model.
- **docs/IR.md:** the v12 note, the removed row, and where `arith_assign`
  occurs.
- **Tasks:**
  - `bug-sb4020-advice-for-nested-mutation` is closed, `pushed`, with a
    Resolution, and its gate 1 is amended (Decisions).
  - `q-arith-test-statement-status` gains a section: gate 3 is met and
    gate 4 half met. cov.259's `(( (a+=2), 1 ))` still compiles, and 31.186
    reads `$?`, so it is one of gate 6's fixtures once gate 1 lands.
  - `bug-arith-comma-nonfinal-part-unchecked` gains a section.
  - `reject-nonadjacent-suppression`: R2's attribution is corrected, and a
    section added.
  - `q-suppression-reach-residuals` (done): R2's misattribution is struck
    in place.
  - `bug-nested-arith-assign-dropped` (done) gains a section saying DD#31's
    ruling superseded fork A.

## Decisions made without asking

- IR v12 also drops `arith_compound_assign`, rather than this becoming v13,
  because v12 is unmerged.
- The consumers lose the write path outright. sash-cpp's
  `arithmetic_write` and its admission walk are deleted, not kept for a
  form no IR carries.
- Retire a contradicted spec and replace it; strengthen an intact one in
  place.
- The message's wording, and that it claims no order. The advice task's
  gate 1 ended "statement first", and "first" was my word when filing it
  (journal 709). It is wrong advice for `(( x = y++ ))`, which reads `y` and
  then increments it, and for a write under `?:`, `&&` or `||`. I amended
  the gate and recorded why.
- An operand write in a condition gets one SB5007, not SB5007 and SB4020.
- How I read `reject-nonadjacent-suppression`'s gate 3: with no hoist left,
  its barrier obligation concerns the parse-time lowering. The gate's text
  is unchanged.
- The `arith_comma_group` extraction.
- Done tasks keep their headers. The residuals task's wrong sentence is
  struck in place.
- The ssa_taint comment.
- Adding 31.195.

## FLAG for DG

- `reject-uncalled-functions` needs his definition of "called". He asked
  whether "reachable from main" means a top-level fall-through call or an
  explicit `fn main()`. The task records the answer: there is no
  `fn main()`, and "main" is the top-level statement list.
  - Rechecking the task before reporting found two errors of mine, both
    now corrected in it. Its examples of an island, `fn f { f }` and two
    functions calling each other, are SB5037 today. The only island that
    compiles is a direct self tail-call like `fn f(x) { return f $x }`.
  - Its 2026-12-20 counts did not reproduce. Re-measured from the call
    targets `--emit-ir` resolves, over 729's harvest: 9 of 3791 programs
    define an uncalled function, 10 functions in all, and both readings
    agree. A syntax-only scan misses `$(( f ))` and reports 18.
- Three of the decisions above change a recorded contract: the advice
  task's amended gate 1, my reading of the nonadjacent gate 3, and the v12
  fold-in.
- Still open from 728:
  - `(f a -5)` passes two arguments;
  - the forms rule 9 newly refuses: `(random % 6)`, `(f - 1)`,
    `(strlen ($s))`, `(g 1; 2)` and `(g x$x)`;
  - the SB4072 recovery ruling;
  - the converter's ln1 and ln2.
- The root AGENTS.md says that `notes-exp/` holds the C++ and trace records
  and that the C++ transpiler is not in main's tree. Main's tree has
  `sash-cpp/` and no `notes-exp/`, and `sash-cpp/AGENTS.md` and status.md
  put those records in `notes/` (`724.*`, DD140.01-DD140.16). I left
  AGENTS.md alone.

  > **Correction (journal 733, 2026-12-23).** This is wrong. The root
  > AGENTS.md had said neither thing since `f44aefcd` (2026-12-17), an
  > ancestor of `b833e429`. The stale text was the session's own copy of the
  > instructions, loaded from an older checkout.
- The branch holds journals 726-729, and `main` is still at `b833e429`.
  Merging is DG's call.

## Evidence

- **Unit tests:** each gate's `mk -p 1 test` passed 321 sash unit tests,
  and 29 and 34 in the sister crates. 728 had 322 sash tests; this entry
  deletes three and adds two.
- **Static checks:** the pre-commit hook, run by hand on the staged tree
  after the extraction: `cargo fmt --check`, clippy `-D warnings` with
  tests, `contrib/totality-check.py` and the complexity gate.
- **Tour:** `mk -p 1 tour-doc` found 75 snippets, 0 mismatched, and its
  re-rendered `docs/tour/README.md` was byte-identical.
- **Corpus, trace and slice-test:** above.

## Gate

All three gates' rows record `ef838e74`, the branch commit the work sat on.

**Gate 1:** `NEW=40 FLIPS=0 RETIRED=26 mk -p 1 gate` passed at rowids
8533300-8548521 on binary `d18b0984` (sha256 prefix), the tree before the
extraction. The sweep took 439 s.

- 15222 checks ran, 7831 native and 7391 C, exactly the plan sums.
- 15198 passed. The 24 C skips were the same ids as journal 728's.
- It found 40 first-ever ids and 26 retirements, as predicted.
- No failures, flips or ghosts. The comparison controls and the static
  checks passed, and the SB census was clean in both directions.

**Gate 2:** `NEW=0 mk -p 1 gate` passed at rowids 8548522-8563743 on
binary `8d2e668d`, after the extraction, in 436 s. It ran the same 15222
checks, and 15198 passed. It found no first-ever ids, failures, flips,
retirements or ghosts.

**Gate 3,** with 31.195: `NEW=2 mk -p 1 gate` passed at rowids
8563744-8578967 on the same binary, in 437 s.

- 15224 checks ran, 7832 native and 7392 C, exactly the plan sums.
- 15200 passed, with the same 24 C skips.
- The two first-ever ids were `native:31.195` and `c:31.195`, as
  predicted.
- No failures, flips, retirements or ghosts. The comparison controls, the
  static checks and the SB census in both directions passed.
- Historical liveness was 230, as at gates 1 and 2.

## Not exercised

- The QEMU/AArch64 gate.
- Coverage of the changed lines.
- The `Paren` stub in C mode.
- Reversion stubs other than the "first" message and the `Paren` arm. The
  negative control shows every new spec red on 728's binary, but not which
  site each one pins. In particular, no stub isolates the `Paren` arms of
  `classify_arith_expr` and `lower_arith_mutation_structured`, or
  validation's call to the constructor.

## Next

DG's definition of "called", then the merge of journals 726-729, which is
his call. In `q-arith-test-statement-status`, gates 1, 2 and 4-7 remain.
