title: "The cells inside arithmetic tests"
date: 2026-12-12

# The cells inside arithmetic tests

DG asked to fix
[bug-arith-test-scalar-subscript-crash](../tasks/bug-arith-test-scalar-subscript-crash.md),
the P1 found during backlog grooming. The contract is already settled:
subscripting a scalar is SB5068, regardless of where that read appears.
DD80's direct cell reads and DD123's disposition parity do not turn a scalar
into a collection.

## Two omissions, not one

The task identified the first omission. `subscript_subjects` combined
`direct_exprs` with its own arithmetic-test branch. The first deliberately
does not yield an arithmetic test's imports; the second used
`walk_arith_subscripts`, which deliberately visits only bare arithmetic
subscripts and prunes imports. `${s[0]}` fell between them.

I used the existing `ir::walk_own_exprs` instead of rebuilding its traversal
at this call site. It visits imported expressions inside arithmetic tests
and stops at capture bodies, whose statements the enclosing walk already
visits. Bare arithmetic subscripts and assignment lvalues retain their
separate subject checks.

That alone did not fix the task's defaulted case. The focused trace still
showed `if (( ${s[0]:-0} > 0 ))` compiling and exiting 139. A plain cell is
`ExprKind::Subscript`, but a disposition-bearing cell is
`ExprKind::ParameterExpansion` with `index: Some(...)`. `push_expr_subject`
recognized only the former. It now recognizes both, for every indexed
parameter expansion, not just `:-` or just arithmetic tests. Ordinary
scalar parameter expansions have no index and are unaffected.

Both repairs use the existing binding-aware scalar/collection decision.
There is no backend change, parser change, new walker or new language rule.
The broader
[direct_exprs cleanup](../tasks/arithtest-compensations-beside-direct-exprs.md)
remains open: I did not change that getter's deliberate contract or resolve
DG's FLAG about it. Its existing higher-level helper supplies what this
check needs.

## Evidence

`spec/types.sh` adds thirteen dual-mode checks:

| Specs | Claim |
|---|---|
| 75.230-75.234 | The five filed string/int, checked-list, if, while and defaulted forms are SB5068 compile errors. |
| 75.235-75.237 | Braceless imports, imports inside a bare subscript's index, and a capture inside a function are checked; the capture's one error is reported once. |
| 75.238-75.239 | A real string collection still owes conversion (SB4030); its converted cell still prints `yes`. |
| 75.240-75.242 | Word-context defaulting, an arithmetic require on an int subject, and a forced/elided read also reject a scalar cell. |

The collection refusal needs a checked comparison. My first transcription
of at6 as a bare comparison got SB5007 before type checking; the corrected
`(( ... )) && echo yes` reaches the intended SB4030. The task's abbreviated
source now includes that context.

The unchanged compiler at `c395ffe1` fails exactly the eleven new rejection
checks in each backend; both collection controls and every pre-existing
types check pass. With both repairs, all 619 checks pass in each backend.
I then reverted both compiler changes, verified the compiler source matched
HEAD, rebuilt, and got exactly those eleven failures per backend again.
The repair was restored before the full gates.

The per-mode plan rises from 606 to 619. Predictions are 26 first-ever IDs,
14,374 total checks, zero flips and zero retirements. The pre-sweep history
boundary is rowid 8,181,619.

`timeout 900 mk -p 1 test` passed. Then
`NEW=26 FLIPS=0 RETIRED=0 TOTAL=14374 timeout 1800 mk -p 1 gate`
passed, including its repeated unit gate and static checks. The 406-second
sweep occupies rowids 8,181,620-8,195,993: 7,342 native and 7,032 C checks,
14,352 passing and 22 skipped, with no failures. There are exactly 26
first-ever IDs, no flips, retirements, plan mismatches or registry ghosts.
The independent regression/recovery comparison controls pass. Both
workspace lockfiles are unchanged.
