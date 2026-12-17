title: "Backlog grooming: one vocabulary, 21 closures, ten new tasks"
date: 2026-12-12

# Backlog grooming

DG asked:

> do backlog grooming, for everything not already done, normalize the status
> value to open or done, use an outcome field for pushed/superseded/wontfix
> etc., evaluate tasks for continuing relevancy, organize by whether the task
> is to implement a spec/decision for the native compiler, for another
> component, or describes a bug; choose other categorization for the remainder

At `e2471a1c`, `notes/tasks/` held 620 files. 456 read `status: done`. The
other 164 used thirteen values, `open` among them, and every one of the 164 is
groomed here. The 456 done headers are untouched.

## The vocabulary

DG chose the two status values and an outcome field. The value lists below
are mine, and they are open to his revision. [AGENTS.md](../../AGENTS.md)
now records them beside the frontmatter rules.

- `status` is `open` or `done`. Blocked, deferred and awaiting-ruling work
  stays `open`; the note says why.
- `outcome`, on a closure only, is one of the following:
  - `pushed`: its gates landed on main.
  - `superseded`: `superseded-by:` names the owning task or DD.
  - `obsolete`: the premise is gone.
  - `wontfix`: only where DG recorded it.
  - `not-a-bug`.
  - `decided`: a question DG ruled on.
- `kind` sorts the open work into DG's three categories, plus five of my own
  for the remainder:
  - `compiler`: implement an accepted spec or DD in the native toolchain,
    which is sash, the C oracle, `--emit-ir` and sash-rt.
  - `component`: the same for another component.
  - `bug`: contradicts a contract, crashes or misreports. A bug that awaits
    a ruling stays a bug.
  - `question`, `tooling`, `cleanup`, `audit` and `docs`.
- `component` is an inline list with the primary first: `sash`, `sash-rt`,
  `sash-convert`, `sash-expand`, `sash-trace`, `sash-getopt`, `sash-cpp`,
  `spec` or `repo`.

Priorities, dependencies and gates are kept as filed. A task closes only on a
recorded source of truth: DG's own record, a journal, or commits on main.
Where only a probe supports closing, the task stays open and its note says
`FLAG for DG:`.

| Old status | Tasks | Now |
|---|---|---|
| `open` | 118 | 117 open; 1 done (obsolete) |
| `ready` | 11 | 10 open; 1 done (decided) |
| `next`, `deferred`, `blocked` | 4 each | open |
| `pending` | 2 | open |
| `todo`, `backlog` | 1 each | open |
| `complete` | 4 | done (pushed) |
| `closed` | 8 | done: 3 not-a-bug, 2 obsolete, 1 wontfix, 1 pushed, 1 decided |
| `superseded` | 5 | done: 2 superseded, 2 wontfix, 1 obsolete |
| `wontfix`, `resolved` | 1 each | done (wontfix; decided) |

Four of the five old `superseded` headers named no successor. One now names
DD127, as its own 2026-11-16 reconciliation recorded; the other three carry the
outcome their records support.

## Method

The 164 tasks fell into eight batches by area:
- A: the converter (17).
- B: tooling, harness and repository (24).
- C: cleanup, audits and refactors (21).
- D: language questions and DD features (24).
- E: statement, suppression and return rules (18).
- F: runtime, regex and diagnostics (18).
- G and H: bugs (21 each).

A read-only agent rechecked each batch against the code at `e2471a1c`, the
DDs, the journals, `spec.db`, and probes compiled in both backends. Each
proposed a header and a dated note per task.

I verified every proposed closure against its cited record, and re-ran the
probe behind every newly found bug in native and C. Closures resting on
probes alone were refused. One script then applied all 164.

The notes on open tasks are the agents' rechecks. I spot-checked them rather
than re-deriving each. One figure needed correcting: the
[filetest owner](../tasks/bug-filetest-pinned-timestamp-failures.md) quoted
"34 of 36 runs" without saying that this covers only the ten days before
the fix. In spec.db, each of native ft.2, ft.3 and ft.5 failed in 2 of its
840 runs before the fix, and in none of 26 since.

Each groomed file ends with `## Backlog grooming, 2026-12-12`. Open tasks
start it "Rechecked at e2471a1c:" and closures "Closed: <outcome>."

A pyyaml check parses all 630 headers. Every status is `open` or `done`, and
the 174 groomed headers keep to the vocabulary. Each open task's `depends` and
each `superseded-by` names an existing task or DD, and every task a grooming
note links exists. Two closures keep filed values outside the vocabulary:
r47-validate-rs-per-rule-tests says `priority: P7`, and
resolve-guards-unreachable-by-earlier-pass says `depends: none`.

## Closures

| Task | Outcome | Record |
|---|---|---|
| arith-cmdsub-support | decided | DD72 rule 3 and its F14 addendum make `$(( $(cmd) + 1 ))` SB4035 |
| bare-collection-name-operand-asymmetry | decided | DD100:440-455, DG 2026-09-11 (marked provisional) |
| q-sb5035-random-ban-vestigial | decided | journal 447: defaults made literal, SB5035 deleted |
| bug-regex-literal-dash-in-bracket | not-a-bug | DD39 clarification, DG 2026-09-11: write `\-` |
| chk-discards-failure-evidence | not-a-bug | 2026-10-14: `setup()` xtraces every spec file |
| join-map-reject | not-a-bug | DG reversal 2026-09-11; DD75:353-357 |
| brush-rerun | obsolete | journal 621 removed the external suites |
| r47-validate-rs-per-rule-tests | obsolete | DG 2026-10-14; target deleted in journal 304 |
| refactor-dd93-rename-complexity | obsolete | DG 2026-09-12, journal 269: "close, hold at 3x" |
| resolve-guards-unreachable-by-earlier-pass | obsolete | row 1's arm is deleted; row 2's keeps its return, with the rationale in code |
| dd75-args-model-polish | pushed | journal 269; `cc9aea51` |
| enforce-function-return-kinds | pushed | `649c19b2`, journal 577 |
| explicit-exit-and-fail | pushed | `0d0a8210`, journal 576 |
| q-int-function-pipeline-status | pushed | `649c19b2`, journal 577 |
| retire-return-ceremony-check | pushed | `649c19b2`, journal 577: SB4017 removed |
| audit-string-keyed-builtin-dispatch | superseded | by collapse-validate-out-target-predicates (journal 507) |
| bug-validator-taints-clean-pipe-while-reader | superseded | by DD127: every kernel read taints (journal 560) |
| argv-dynamic-index | wontfix | DG, journal 390: constant fill start |
| cohort-complexity-cog-cc | wontfix | DG, journal 269: hold at 3x |
| dd36-decimal-conversion | wontfix | DG, journal 271: `dtoi`/`itod` are YAGNI |
| multi-assignment-and-capture-trio | wontfix | DG 2026-09-12: DD88 solved the real problem; the rest has no driver |

`enforce-function-return-kinds` also left an open question behind: whether a
redirect-free `exec PROGRAM` ends a returning path for SB4037. Journal 577
lists self-tail edges and `exit`/`fail` as the paths that need no result, and
`exec` is not among them, so an integer helper needs an unreachable `return`
after its exec. That question now has an open owner,
[q-exec-terminates-integer-function](../tasks/q-exec-terminates-integer-function.md).

## New tasks

The rechecks found nine bugs. Each new file records its reproducer in native
and C, and the located cause.

| Task | P | Finding |
|---|---|---|
| [bug-arith-test-scalar-subscript-crash](../tasks/bug-arith-test-scalar-subscript-crash.md) | P1 | `${s[0]}` on a scalar inside `(( ))` compiles clean and segfaults in both backends. An int subject ICEs natively, and its C is rejected by gcc |
| [bug-capture-condition-refuses-builtin-pipeline-stage](../tasks/bug-capture-condition-refuses-builtin-pipeline-stage.md) | P2 | a capture condition requires all-external stages, against DD88 rule 1 and DG's 2026-11-12 ruling |
| [bug-sb4020-advice-for-nested-mutation](../tasks/bug-sb4020-advice-for-nested-mutation.md) | P3 | the advice names the statement form already written |
| [bug-return-kind-errors-repeat-per-call](../tasks/bug-return-kind-errors-repeat-per-call.md) | P3 | each arithmetic call repeats the body's SB4037 or SB4030, because `lower_body` checks the body once per lowering |
| [bug-convert-test-capture-drops-collection-keyword](../tasks/bug-convert-test-capture-drops-collection-keyword.md) | P3 | every whole-node test rewrite drops the keyword `CollectionPass` inserted |
| [bug-sed-statement-on-collection-quotes-desugared-read](../tasks/bug-sed-statement-on-collection-quotes-desugared-read.md) | P3 | the diagnostic quotes the desugared `$a` read |
| [bug-sed-statement-on-element-reports-command-not-found](../tasks/bug-sed-statement-on-element-reports-command-not-found.md) | P3 | `a[0] =~ s/x/y/` is SB5011, while `a[0] = y` works |
| [bug-redirected-mapfile-gets-sb4046](../tasks/bug-redirected-mapfile-gets-sb4046.md) | P3 | a redirected `mapfile` or `readarray` gets SB4046, a parse error, instead of SB5060's retirement message |
| [bug-sb5032-fires-on-scalar-splat](../tasks/bug-sb5032-fires-on-scalar-splat.md) | P4 | a scalar's `@x` is called an unsafe array splat |

Two findings joined existing owners rather than new files:
- An `-eq` beside a capture fails conversion with SB5019 and no MANUAL marker.
  It shares row nb1's whitespace split in
  [bug-convert-output-fails-to-compile](../tasks/bug-convert-output-fails-to-compile.md).
- `# ATTEST:` after-line comments land inside strings, like the CHECK lines
  that [bug-convert-prefix-line-misplaced](../tasks/bug-convert-prefix-line-misplaced.md)
  already owns. The test-capture fault that journal 701 said it would file
  is the keyword bug above.

## The open backlog

Of 630 tasks, 477 are done and 153 open. Their primary components:
- sash: 114.
- sash-convert: 19.
- spec: 8.
- repo: 7.
- sash-rt: 5.

| Kind | P1 | P2 | P3 | P4 | none | Total |
|---|---|---|---|---|---|---|
| bug | 4 | 35 | 25 | 6 | 0 | 70 |
| compiler | 0 | 7 | 18 | 1 | 0 | 26 |
| question | 0 | 2 | 18 | 4 | 0 | 24 |
| cleanup | 0 | 2 | 2 | 5 | 1 | 10 |
| tooling | 0 | 3 | 4 | 0 | 1 | 8 |
| audit | 1 | 1 | 2 | 0 | 2 | 6 |
| component | 0 | 1 | 4 | 0 | 1 | 6 |
| docs | 0 | 0 | 3 | 0 | 0 | 3 |
| total | 5 | 51 | 76 | 16 | 5 | 153 |

The five open P1s:
- the new scalar-subscript segfault;
- [arithmetic `(strlen $t)` skips taint](../tasks/bug-arith-strlen-operand-skips-taint.md),
  which status.md already queues next;
- the [peel-family classifiers](../tasks/bug-peel-family-classifiers.md);
- [`return` status operands](../tasks/bug-return-status-string-operand.md);
- the [DD24 use-site audit](../tasks/audit-dd24-use-site-list.md).

As I read the bug policy, the segfault joins the strlen taint skip at the
head of that queue.

## Awaiting DG

61 open tasks need a ruling from DG: the 24 `question` tasks, and 37 others
whose note says `FLAG for DG:`. The flagged tasks below include eleven of the
questions. As I read them, they group as follows.

**Language and semantics.**
- [q-attest-shorthand-int-operand](../tasks/q-attest-shorthand-int-operand.md):
  (a) or (b).
- [q-capture-status-attest-sequence](../tasks/q-capture-status-attest-sequence.md):
  confirm the else adjacency, or order a revert.
- [q-f2-residuals](../tasks/q-f2-residuals.md): nonpositive `wait` selectors.
- [q-pipe-stage-never-writes-or-reads](../tasks/q-pipe-stage-never-writes-or-reads.md):
  (a) or (b).
- [q-condition-classifier-pipelinefinish](../tasks/q-condition-classifier-pipelinefinish.md):
  (a), (b) or (c).
- [q-suppression-and-stage-residuals](../tasks/q-suppression-and-stage-residuals.md):
  Q4 and Q6, (a) or (b) each.
- [for-map-two-binder-form](../tasks/for-map-two-binder-form.md): close the
  language half?
- [bug-reserved-names-in-arithmetic](../tasks/bug-reserved-names-in-arithmetic.md):
  should writes and declarations of reserved and environment names, such as
  `int RANDOM=4`, be rejected?
- [bug-multi-digit-positionals](../tasks/bug-multi-digit-positionals.md) and
  [bug-arith-comma-classified-compound](../tasks/bug-arith-comma-classified-compound.md):
  (a) or (b) each.
- [bug-sed-expansion-extent](../tasks/bug-sed-expansion-extent.md): (a) or
  (b), and the DD63 addendum its gate 5 requires.
- [bug-array-literal-elements-not-operand-words](../tasks/bug-array-literal-elements-not-operand-words.md):
  Q1 and Q2.
- [map-literal-key-cannot-hold-a-brace](../tasks/map-literal-key-cannot-hold-a-brace.md):
  may literal-entry keys hold braces, or are they rejected loudly?
- [bug-sed-statement-on-element-reports-command-not-found](../tasks/bug-sed-statement-on-element-reports-command-not-found.md):
  accept `a[0] =~ s/…/…/`, or refuse it accurately.
- [heap-multi-region-growth](../tasks/heap-multi-region-growth.md): adopt
  growth and amend DD107, or close.
- [reject-literal-nul-patterns-and-source](../tasks/reject-literal-nul-patterns-and-source.md):
  the scope of a source-wide NUL ban.
- [bug-sb5041-text-for-arithmetic-uses](../tasks/bug-sb5041-text-for-arithmetic-uses.md):
  keep it as the owner of forward-definition hoisting, or file a dedicated
  task?

**Diagnostics.**
- [bug-sb4025-advice-misdescribes-rhs](../tasks/bug-sb4025-advice-misdescribes-rhs.md):
  Q1 and Q2.
- [bug-sb5037-cycle-reported-twice](../tasks/bug-sb5037-cycle-reported-twice.md):
  R1 or R2.
- [bug-malformed-index-generic-sb4047](../tasks/bug-malformed-index-generic-sb4047.md):
  which diagnostic.
- [bug-parse-error-in-block-cascades-sb4072](../tasks/bug-parse-error-in-block-cascades-sb4072.md):
  the recovery approach.
- [parse-error-in-function-body-loses-diagnostic](../tasks/parse-error-in-function-body-loses-diagnostic.md):
  supersede it by q-sb4072-closer-diagnostics?
- [bug-negated-reader-loop-false-sb4073](../tasks/bug-negated-reader-loop-false-sb4073.md)
  and [bug-builtin-stderr-backup-restore](../tasks/bug-builtin-stderr-backup-restore.md):
  restated gates.
- [suppress-rewalk-of-errored-subtree](../tasks/suppress-rewalk-of-errored-subtree.md):
  a span-skip guard, no change, or the recommended debug-only assertion.

**Converter.**
- [bug-convert-output-fails-to-compile](../tasks/bug-convert-output-fails-to-compile.md):
  the per-group recommendations.
- [bug-convert-pwd-reads-startup-environment](../tasks/bug-convert-pwd-reads-startup-environment.md):
  options 1-3.
- [q-converter-implicit-function-globals](../tasks/q-converter-implicit-function-globals.md):
  A, B or C.
- [convert-brace-forms-passthrough](../tasks/convert-brace-forms-passthrough.md),
  [converter-compound-postfix](../tasks/converter-compound-postfix.md) and
  [converter-shadowing-local-rename](../tasks/converter-shadowing-local-rename.md):
  one generated-name policy for all three.
- [convert-glob-scratch-regex-migration](../tasks/convert-glob-scratch-regex-migration.md):
  the migration policy.
- [bug-convert-line-continued-dollar-expansions](../tasks/bug-convert-line-continued-dollar-expansions.md):
  raise it to P2?
- [sash-convert-canonicalize-mode](../tasks/sash-convert-canonicalize-mode.md):
  where the mode lives.

**Tooling, cleanup and audits.**
- [audit-taint-bypass-report](../tasks/audit-taint-bypass-report.md): the
  report's shape.
- [audit-downstream-preincdec-arms](../tasks/audit-downstream-preincdec-arms.md):
  restate gate 1.
- [arithtest-compensations-beside-direct-exprs](../tasks/arithtest-compensations-beside-direct-exprs.md):
  yield the payloads, or keep the compensations?
- [trace-arrvals-c-backend-join](../tasks/trace-arrvals-c-backend-join.md):
  does the backend-contract gate stand?
- [codegen-var-key-pair-encoding](../tasks/codegen-var-key-pair-encoding.md)
  and [extract-instctx-setup](../tasks/extract-instctx-setup.md): choose,
  or close.
- [walk-node-complexity](../tasks/walk-node-complexity.md): should the
  complexity gate cover sash-convert?
- [audit-run3](../tasks/audit-run3.md): schedule run-3.
- [branch-coverage-ambiguous-arms](../tasks/branch-coverage-ambiguous-arms.md)
  and [bug-filetest-pinned-timestamp-failures](../tasks/bug-filetest-pinned-timestamp-failures.md):
  close?
- [fuzz-validator](../tasks/fuzz-validator.md): re-pick the oracle.
- [harness-diagnostic-advice-compiles](../tasks/harness-diagnostic-advice-compiles.md):
  (a), (b) or (c).
- [specification-document](../tasks/specification-document.md) and
  [spec-db-clause-text](../tasks/spec-db-clause-text.md): the DECIDE gates.

The 13 questions without a flag wait as filed. Five open tasks have no
priority; converter-compound-postfix asks for one.

## Gate

The change touches notes and AGENTS.md only, so the gate's predictions were
`NEW=0 FLIPS=0 RETIRED=0` and the plan sum, 14348 (7329 native and 7019 C).
Its unit phase passes 310 compiler, 27 converter and 34 sash-expand tests, and
the static checks pass. The sweep took 397 s, at rowids 8167272-8181619:
14348 rows and distinct ids, none failing and 22 skipped. It found no flips,
new ids, retirements or ghosts, and both comparison controls held. The gate
passed.

## Addendum: where the regex docs went

DG asked whether the regex documentation had disappeared in a rewrite. As I
read the history, it had. docs-regex-dialect-writeup delivered it as the
manual's REGULAR EXPRESSIONS section (c1447640, with DG's group-repeat addition
in 4fe07a28), and c15d14b3 (journal 623) removed it when the manual became a
compiler reference. specification-document kept only a pointer to the frozen
text, 7e8150b5:docs/sash.1 lines 889-1134. At DG's suggestion it now has a
fifth gate requiring the write-up, and a section listing what only that text
holds. What survives elsewhere (SPEC-outline §15, the tour, the interior-NUL
limitation in sash.1) covers use rather than the dialect. regex-counted-group's
header note, which still pointed at the manual, now points there too.

Rechecking the old claims, I found two that the carried text must correct.
Its POSIX-class entry names the wrong trailing literal (`]`, not `:]`). And
the unquoted spelling no longer fails quietly: it fails to parse,
because DD59's addendum reads a doubled `[[`/`]]` in a word as a test
delimiter, and in every context I tried the diagnostic names the wrong cause.
The tour's advice on what to quote does not mention that trigger either. I
filed it as bug-doubled-bracket-in-word-misdiagnosed (P3) without
investigating further, with one unverified lead: an assignment followed by a
test with no separator reached validation, which as I read DD71's 2026-11-09
rule it should reject.

There are now 631 tasks: 477 done and 154 open, 71 of them bugs. The change
touches notes only, and the compiler is unchanged since the gate above, so I
did not rerun it.
