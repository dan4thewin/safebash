title: "Captures hold one producer"
date: 2026-12-13

# Captures hold one producer

DG reopened `$( … )` and decided that a capture is a string assignment from
one producer, not an anonymous function body. Functions keep their full
power, and `$(exec f)` runs one call in a forked child.
[DD139](../decisions/DD139-capture-single-producer.md) records the rules.
This entry records the conversation, the measurement DG asked for, the spec
conversions he asked to keep and the bookkeeping. The compiler is unchanged;
[enforce-capture-single-producer](../tasks/enforce-capture-single-producer.md)
owns the implementation.

## The conversation

DG opened with: "I want to revisit captures; declaring variables within
seems dubious; perhaps captures should only permit function calls,
builtins, and external commands/pipelines." The AI traced the
capture-as-body model through DD86, DD88, DD111, DD58 and DD127 and
journals 444 and 701. It offered four options:
- A: keep the anonymous body;
- B: DG's strict form, one command or pipeline;
- C: keep bodies but reject direct effects;
- D: require bodies to be effect-free through their callees.

It recommended B.

DG then set the model: "I want to reason about a capture as a string
assignment and not as a subshell. I don't want to hobble the expressive
power of a function." He added "I think complex $( ) hamper reasoning" and
proposed `x=$(exec f)` as "an explicit fork/exec (thus subshell
equivalent)". The AI restated this in three parts: the function is the unit
of scope and effects, a capture is an assignment from one producer, and
`$(exec f)` is the explicit fork. It also drafted a contract for `$(exec f)`.
It misread DG's `cmd | while readline` remark as letting a capture end in a
reader loop. DG corrected that: the loop introduces no scope "when written
as a statement on its own", and "putting a while loop in a capture is the
sort of thing the new rule should disallow". He limited builtins to "the
value producing ones like len, strlen, random, etc.; not ones that have
alter the program."

The AI delivered the single-producer rule and a builtin table, recommending
that `$(wait)` be rejected. DG ruled: "allow $(wait); the specs are already
convertible without code change, yes?" While the AI was measuring that, he
added "keep the conversions as part of the upcoming commit; any failures
should inform the DD". He also corrected the AI's claim that sash has no
`true` or `false`: "true is : and false is !:". DD69 makes the names
external and gives `! :` as the internal always-fail.

The rules are DG's decisions. The AI made DD139's decisions 1-7, which are
reported for veto:
- the builtin table beyond his examples;
- the `-` and `!` modifiers;
- the diagnostic code;
- precedence;
- the refusal of `$()`;
- evaluating `$(exec f)`'s operands in the child;
- converter placement.

## Are the specs convertible?

The measurement used two session-local tools, which are not committed. One
is a scanner for sash source. The other is a driver that finds each
`run_sash` and `run_sash_under` program in `spec/*.sh` and classifies its
captures against DD139. It can hoist a rejected body into `fn NAME { BODY }`
ahead of the top-level statement that holds it.

Before conversion, 221 capture sites were rejected:
- 193 hoist mechanically, in 181 programs across 26 files: 151 statement
  lists, 9 `if`, 2 `while`, 1 `for`, 4 declarations, 1 assignment, 3
  `&&`/`||` lists, 2 tests, 3 fills, 1 background job and 16 lone rejected
  builtins;
- 23 need something passed in: enclosing locals (12), positionals (5), or
  `$?` and `$!` (6);
- 4 are empty or malformed, and 1 is `$(exec /bin/echo hi)`.

A logging wrapper installed as `sash` recorded every compiled program and
its calling spec line during a two-mode run of a scratch copy of the suite.
That run held 7359 distinct programs:
- 190 rejected-capture programs fall under chk ids the static census lists;
- 13 rejected captures were invisible to the static scan:
  - six `sash-convert` outputs (convert.sh 57.207-57.225);
  - via.29, redirproof.40 and 75.143;
  - mkd.15, mkd.16 and mkd.40;
- one `direct` record: jir.16, which `run_sash_emit_ir` compiles from a
  file;
- 89 did not scan, nearly all deliberate parse-error specs.

The scan's blind spot is wrappers. A program compiled inside one is
attributed to the first `chk` after the wrapper's own `run_sash` call, so
`run_refusal` put the three mkd ids on mkd.1.

As the AI reads the results, the answer to DG's question is yes mechanically
and no for what the specs test. With no compiler change, 193 of the 221
sites hoist, and 147 of the 181 hoisted programs keep every result. But a
hoist changes what a spec tests unless the capture is incidental to its
claim. Call such a spec a vehicle, and a spec that pins the anonymous-body
model itself a subject.
- Fifteen vehicles were hoisted: 14 static programs, with 16 hoists, plus
  jir.16.
- `dqbound.1` was rewritten as a single producer, because hoisting would
  have moved its quote out of the capture it is about.
- The other 166 of the 181 static programs, about 92%, are subjects.
- Four specs first taken for vehicles proved to be subjects on a closer
  reading of their context: lookup.12, outown.26, pipeown.41 and slice.49.
  Their conversions were reverted, although the function forms pass.

The AI's reading of "keep the conversions", reported for veto, was to commit
only the vehicles. The subjects pin behaviour the compiler still ships, so
converting them now would leave that behaviour unasserted until
enforcement. Each subject also needs a disposition by claim (respell, retire
as a rival or keep as a parse test). The enforcement task records them; its
sweep's flips then serve as the census. Hoisting the subjects would also
change 35 results, so the gate could not pass without rewriting those
expectations first.

## What the failures told the DD

No vehicle failed. Hoisting every body in a scratch tree changed 35
results, all in subjects, in 34 programs (via.21 and via.22 share one). They
were found by mapping the sweep's TAP indices through the `.trace` xtrace.

Twenty-six are still rejected, with a different code, message or column.
- In 86.81 and 86.82, the hoisted body's `s` resolves to a later global
  `int s`, so SB5082 becomes SB4030.
- 88.29 and 88.30 at first read as SB4025 lost to SB5020. In fact the hoisted
  spelling's unhandled `$x` fires SB5020 first and masks the rest. With
  `${x:!}` or `--no-taint`, the function form still draws SB4025, with
  DD88's text that a named function must return a status.
- The AI then audited all 35 flips for masking; 86.82 was the only other.

Two are placement artifacts of the converter, and they gave decision 7:
- atpred.4: the function landed between a taint and its adjacent attest
  (SB5088);
- adjresolve.18: the function was hoisted into an `else` block (SB5071).

Seven are semantic:
- csc.1-csc.4 (for example `echo $(int x=1)`) compile clean, because
  SB5050's write collection never enters a capture; their function forms
  draw SB5050. DD139 closes this by construction, since no write spelling
  survives in a producer's operands (`${x:=…}` is SB4034, an arithmetic
  mutation SB4020).
  [bug-sb5050-capture-writes](../tasks/bug-sb5050-capture-writes.md) tracks
  it.
- retkind.31, `$(echo good; return 0)`, compiles clean, and with `return 1`
  the status is silently dropped. The function form draws SB4016. This was
  reject-anonymous-capture-status-returns' gap, now closed as superseded.
- redirproof.37: a DD119 proof at the capture site does not reach the
  function body (SB4030). The repair is `${path:?msg}` inside `f`; DD139
  lists DD119 rules 3-4, proofs crossing into a capture body, among the
  superseded rulings.
- intdisp.4: the body reads its function's collection slot `B`, and the
  plain hoist drew SB5066. A hoisted function receives slots by position, so
  the body's `B` becomes `A` and the call forwards it: `$(f =B)` prints the
  original `5 7 5 8`. That gave decision 7's slot renumbering.

## The vehicles

rarg.5, lazy.10, ex.53, cap.33, jir.16, scratchsig.1, gflow.20, outflow.4,
outown.19, procflow.12, errresource.6, .7, .10, .11 and readsrc.4 now call
named functions, in 9 spec files. No vehicle's expectation changed.
- `capture_purity.rs` gives a called function's body the same purity walk as
  an anonymous body, so buffered and kernel-backed transport are unchanged.
  The errresource ids and ex.53 depend on that.
- jir.16's IR observations are unchanged; its reader's origins become
  `[{stdin}]` instead of `[]`, which `docs/IR.md` leaves non-contractual.
- dqbound.1's `$(echo "a\"; echo b)` became `$(echo "a\" b)`, and its
  expectation changed with the program, from `a\`, newline, `b` to `a\ b`.
  It still shows that a backslash does not escape the closing quote inside a
  capture, DD64's rule.

## Probes

All probes ran against `755ab7be`, in native and C where it mattered:

| Program | Result | Bearing |
|---|---|---|
| `str x=$()` | compiles, `""` | decision 5 rejects it |
| `$(exec f)`, f a function | SB5011, target not found | capture-exec-fork |
| cap.35, cap.36 | pin `$(exec /bin/echo hi)` and `exec` under `$(f)` | enforcement subjects |
| `$(:)` / `$(! :)` | clean `""` / tainted (forked one-stage `!`) | q-buffer-capture-eligibility |
| `if x=$(:)`, `if x=$(! :)` | SB4025 | builtins are not DD88 producers |
| `$(- ! :)` / `$(- f)`, void f | SB4019 / SB4076 | `$(- exec f)` must not draw SB4076 |
| `/bin/sh -c "exit 3" \|\| echo "$(echo "$?")"` | prints 3 | F1 |
| `cd /` or `exec 2>/dev/null` in f, via `$(f)` | persists | rule 5 |
| ev14 / ev13 with `--no-taint` | `in=3` / ` in=0` | F1; captures run left to right |
| splat-check ICEs | still at `ssa.rs:3405`, `stmt_handlers.rs:737`, `:781` | bug-splat-check-skips-capture-bodies |
| DD127 c1/c2 | SB5021; SB4018 with `--no-taint` | docs task below |

cap.35 and cap.36 are collisions rather than failures: `$(exec /bin/echo hi)`
now means rule 7's refusal. jir.19 is another: it pins the IR's `capture`
scope owner (`docs/IR.md`, DD104), which becomes vacant.

## Decisions and FLAGs

DD139 lists decisions 1-7 for veto. The AI also chose these:
- the vehicle-only conversion above;
- ownership. Enforcement owns rules 1-5 and the refusal of a non-function
  `exec` head. [capture-exec-fork](../tasks/capture-exec-fork.md) owns rule 6
  and rule 7 in the child, and q-exec-in-capture keeps the transitive
  refusal.
- priorities: enforcement, `$(exec f)` and converter hoisting at P2, the
  SB5050 bug at P3 and the docs task at P4;
- mkd.40 (`$(mkdtemp | /bin/cat)`) keeps SB5073's builtin-stage refusal
  unless enforcement finds folding it simpler, and reports that choice.

The FLAGs await DG:
- F1, operands read the surrounding `$?` and `$!` (recommend accept);
- F2, `exec PROGRAM` in the isolated child (recommend allow);
- F3, integer functions under `exec` (recommend reject, with the
  `fn out { - f }` wrapper);
- F4, the converter's default (recommend always `$(exec f)`);
- F5, the single-use transposition (recommend B, by meaning).

Enforcement's retirement fork, between narrowing the IR type and keeping
ICEs, also needs his choice.

## Superseded text

Fourteen DDs are struck in place with pointers to DD139: DD86, DD55, DD88,
DD74, DD126, DD111, DD137, DD27, DD14, DD58, DD121, DD24, DD127 and DD119.
`docs/SPEC-outline.md` is reconciled.

DD127's struck `e8` note first offered a named form as the legal spelling.
That was wrong. `fn g { t=$(- getenv HOME); echo x }` with `str q=$(g)` and
the attest of `t` after it is e4's names-outward shape. DG's 2026-12-07
clarification rejects that shape, so the attest belongs inside `g`. The
form compiles today; bug-single-use-taint-escape owns that.

DD127's c1 and c2 spell bare lookups, which DD101 refuses (SB4018) once
taint is off. That drift is DD-wide, so
[a P4 docs task](../tasks/docs-dd-examples-bare-lookups.md) holds the
inventory rather than this change.

## Tasks

- New: enforce-capture-single-producer, capture-exec-fork,
  convert-capture-hoisting, bug-sb5050-capture-writes and the docs task.
- Closed as superseded: reject-anonymous-capture-status-returns and
  bug-len-capture-local-binding.
- Sixteen open tasks have a `## DD139, 2026-12-13` note; DD139's Tasks
  section lists them.

The first triage covered 17 tasks. A later text search over open tasks found
seven more:
- three were annotated: taint-global-summary-followups,
  bug-attest-binder-shadows-visible-name and reject-discarded-status-consumers;
- two were skipped: suppress-rewalk-of-errored-subtree is a historical
  mention, and q-suppression-and-stage-residuals' capture is one external;
- two belong to the convert-713 batch (journal 713):
  bug-convert-prefix-line-misplaced and
  bug-convert-test-capture-drops-collection-keyword. They were left
  unedited; convert-capture-hoisting records the overlap. The second task's
  target output, `$(array a; a[0]=1; echo ${a[0]})`, is itself a rule 2
  refusal.

Four of this change's tasks carry the literal `FLAG for DG:` marker that the
awaiting census counts: enforcement, capture-exec-fork,
convert-capture-hoisting and bug-single-use-taint-escape. 65 open tasks now
await DG: 24 open questions, and 41 other tasks with a FLAG.

## Corrections and lapses

- **The lock.** Journal 713 requires the shared lock around builds,
  standalone specs, gates and build-consuming hooks in participating
  worktrees. The AI's standalone spec runs, the dynamic census sweep and
  its first gate launch all skipped it. It stopped that gate, killed the
  surviving `timeout`/`mk` tree and sweep by PID, and confirmed no spec.db
  row past the history boundary. It relaunched the gate under the lock. The
  standalone runs wrote no spec.db rows.
- The `cmd | while readline` misreading and the true/false claim, above.
- The 88.29/88.30 masking misread, above.
- The e8 "legal spelling", above.
- DD139 and the enforcement task said "15" lone builtins; the census has 16
  (`unset` 4, `cd` 3, `read` 2 and seven singles). Both also said 26 flips
  "keep the same rejection" where the codes, messages or columns differ.
- DD139's Tasks section omitted five annotated tasks until a final review.

## Evidence

The spec history is an independent SQLite backup of main's `spec.db`, with
source boundary rowid 8239239. `NEW=0 FLIPS=0 RETIRED=0 mk -p 1 gate` ran
under the lock at `755ab7be`, with these changes uncommitted, and passed.
- Unit tests: sash 312, sash-convert 27, sash-expand 34, regex 152 and
  sash-getopt 5.
- Static checks pass.
- The sweep took 397 s, covering rowids 8239240-8253669: 14430 rows, native
  7370 and C 7060.
- No failures; 22 skips; no flips, first-ever ids, retirements or ghosts.
- The comparison controls pass, and historical liveness is 246.

Every spec edit predates the sweep, and the binary is the 01:45 build of
`755ab7be`. The census tools and scratch trees remain session-local.

## DG's rulings, 2026-12-13

DG answered the FLAGs and asked for the enforcement options: "F1: accept
while preserving that $(status)/$? must be read right after the status is
produced; F2 allow; F3 reject; F4 always exec, with comment on exec vs no
exec; F5 by meaning; what are the enforcement options?"

DD139's "DG's rulings on the FLAGs" records each ruling; rules 4 and 7 and
decision 8 now state them. DD55, DD86 and DD127 carry the consequences. The
FLAGs in capture-exec-fork, convert-capture-hoisting and
bug-single-use-taint-escape became rulings, and the tasks they touch follow
them. The AI's readings, reported for veto:
- F1's condition is DD55 rule 4 and DD126 rule 4, unchanged. A read in a
  capture's operands belongs to the statement that holds the capture. It is
  legal only where the same read, written directly in that statement, would
  be, and an earlier capture in the statement is an intervening evaluation
  (DD55's 2026-11-06 left-to-right ruling).
- F2 covers `$(exec f)`'s child alone. A `$(g)` inside that child stays
  refused, and so does a function stage of a capture's pipeline producer,
  under DD86's 2026-11-08 "forked child bodies" clause, although F2's reason
  applies to the stage as well (p2). Extending it later would relax a
  refusal and break no program.
- F4's `# CHECK:` comment is unconditional, on every hoisted capture.
- F5 is option B. A multi-statement single-use function's caller attest
  stays legal, and DD127 rule 2's wording stands.

### Probes

Native, `--no-taint`, with the 01:45 build of `755ab7be`; no compiler file
changed between it and `5f27c28d`. Below, `cmd` is `/bin/sh -c "exit 3"` and
`t` is `fn t { /bin/true }`.

| Id | Program | Result |
|---|---|---|
| a1 | `cmd \|\| echo "$(echo "$?")"` | `3` |
| a2 | `cmd \|\| echo "$(t)" "in=$?"` | ` in=0`; SB5012 required |
| a3 | `cmd \|\| echo "[$?]" "$(t)"` | `[0] `; `[3]` required |
| a4 | `if ! cmd { echo first ⏎ echo "$(echo "$?")" }` | SB5012 at 3:16, "already been consumed" |
| a5 | `fn g { echo "got $1" }`, then `cmd \|\| echo "$(g "$?")"` | `got 3` |
| a6 | `- /bin/sleep 0 &` ⏎ `str p=$(echo "$!")` ⏎ `echo "${p:!}" >/dev/null` ⏎ `echo ok` | `ok` |
| a7 | a6 with `echo between` before the capture | SB5094 at 3:14 |
| a8 | `cmd \|\| echo "$(status)"` | `3` |

a2 and a3 are the two rows q-capture-hoisting-order owns. The rest already
behave as F1 requires.

| Id | Program | Result |
|---|---|---|
| e1 | `fn f { echo a; exec /bin/echo b }` ⏎ `f \| /bin/cat` ⏎ `echo after` | `a`, `b`, `after` |
| e2 | `fn f { echo a; exec /bin/sh -c "echo b; exit 4" }` ⏎ `- f \| /bin/cat` ⏎ `echo "st=$?"` | `a`, `b`, `st=0` |
| e4 | e2 without the `-`, then `echo after` | `a`, `b`, then `f: command failed (exit 4)`, exit 4 |
| e5 | `- /bin/sh -c "exit 4" \| /bin/cat` ⏎ `echo "st=$?"` | `st=0` |
| p1 | `str x=orig`; `fn g { x=changed; /bin/cat }`; `/bin/echo hi \| g`, `str y=$(/bin/echo hi \| g)`, and `fn h { x=h1; echo "h-out" }` with `str z=$(h \| /bin/cat)` | `hi`, `y=hi`, `z=h-out`; `x` is `orig` after each |
| p2 | `fn g { /bin/cat; exec /bin/echo replaced }` ⏎ `str y=$(/bin/echo hi \| g)` | `y` is `hi⏎replaced` |

e2's `st=0` is `/bin/cat`'s status: `-` suppresses only `f`'s stage, as e5
shows without the function. e4 shows the replaced stage's own status
reaching the aggregate.

### Correction

While weighing F2, the AI claimed that DD122 could put a pipeline's function
stage in the collecting process. p1 disproves it: every function stage
forks, at top level and in a capture, and the stage's write to `x` never
reaches the caller. The notes follow p1.

### Incidental findings

- Explaining e2 exposed a pre-existing gap. A `$?` read after a pipeline
  whose every stage is suppressed reads 0 instead of drawing SB5012, and
  `return $?` forwards that 0. DD55 makes the read a compile error.
  [bug-sb5012-misses-all-suppressed-pipeline](../tasks/bug-sb5012-misses-all-suppressed-pipeline.md)
  (P2) records it. It needs the all-suppressed classification that
  reject-discarded-status-consumers also needs, so it is filed rather than
  fixed in isolation.
- A second suspicion was wrong. `if /bin/true { /bin/true; echo "st=$?" }`
  draws SB5012, while the same two lines at top level, in a function or in a
  `for` body print `st=0`. In a handling branch that is DD55 rule 4's
  first-expression rule, already recorded as t1 in
  [bug-handling-branch-drops-latch](../tasks/bug-handling-branch-drops-latch.md),
  whose 2026-12-12 grooming reads it as correct; the `while` twin, t4, is the
  missed SB5012 there. Nothing new was filed.

### Enforcement options

[enforce-capture-single-producer](../tasks/enforce-capture-single-producer.md)'s
"Retirement options" sets out four, with the facts at `5f27c28d`:
- A, narrow the capture's type in the parser;
- B, refuse rule 2's shapes in the validator with located diagnostics, then
  convert to a one-producer type for the later passes (IR version 10);
- C, keep `Vec<Statement>` and turn the anonymous-body paths into ICEs;
- D, narrow only SSA's `CmdSubstBody`, and optionally the IR.

The AI recommends B, or D if an IR version bump is unwelcome now. The
choice is DG's, and implementation waits for it.

The three FLAG markers that the rulings answered are gone, and the
enforcement fork keeps its marker. 62 open tasks now await DG: 24 open
questions, and 38 other tasks with a FLAG.

These changes touch notes only. `mk -p 1 gate-static` passed under the lock
at `5f27c28d` with them uncommitted, and every edited or new header parses
as bare YAML.
