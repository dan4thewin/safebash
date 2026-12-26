title: "Nothing to discard"
date: 2026-12-26

# Nothing to discard

DG, 2026-12-26: *"backlog rejection of << ; no action on backticks; start
working through the open compiler backlog, skip anything not fully
determined, or requiring large/comples changes; capture in the journal
rationale for each skip"*.

- The heredoc FLAG is ruled: option (a), in the backlog.
- The backtick question is closed as decided, with no change.
- Of the 24 open `kind: compiler` tasks, three were determined and small,
  and they are delivered. A source `-` is now refused in three places: on
  a capture whose builtin returns only its value, on a control transfer,
  and before a compound.
- Two more are determined and come next. The other nineteen are skipped,
  each with its reason in the triage below.
- Classifying the value-only builtins found that `$(getcwd)` and
  `$(random)` turn a runtime failure into a value. That is a new P2 bug,
  with a FLAG on `getcwd`'s handling surface.
- Checking gate rows closed `bug-reserved-names-in-arithmetic`, which
  journal 726 had fixed. Its open question became `q-reserved-name-writes`.

## The two rulings

[bug-heredoc-sentinel-is-a-word](../tasks/bug-heredoc-sentinel-is-a-word.md)
now has option (a) as its gate: `<<` and `<<-` become a scanner fatal. The
task stays open in the backlog. Until it lands, h1 and h2 behave as its
table shows.

[q-backtick-in-expansion-operand](../tasks/q-backtick-in-expansion-operand.md)
is done, with outcome decided. As I read "no action", every row keeps its
result: o1-o5 and o7 stay text, and o6 (cov.364) stays SB5076.
[DD67](../decisions/DD67-native-syntax-sugar-policy.md)'s backtick section
records the ruling.

## Reading the scope

As I read "the open compiler backlog", it means the open tasks whose header
says `kind: compiler`, 24 when I started. The 67 open `kind: bug` tasks are
a different list, ordered by the bug policy, and I left them alone.

I counted a task as fully determined when DG's record or a DD settles the
behaviour it delivers. A task that carries a `FLAG for DG`, or whose
approach DG deferred, is not. An open choice of internal representation
does not make a task undetermined: the decision tree makes that choice
mine, to report.

I judged size by the shape of the change rather than its gate count. A
change counts as large if it needs a new analysis (interprocedural,
path-sensitive or over effects), changes evaluation order or process shape
in both backends, or changes what an existing spelling means.

## Triage

| Task | P | Verdict | Why |
|---|---|---|---|
| [reject-statusless-intrinsic-suppression](../tasks/reject-statusless-intrinsic-suppression.md) | P3 | delivered | DD55 R3 (journal 590) settles it: one classification and one refusal |
| [reject-control-transfer-suppression](../tasks/reject-control-transfer-suppression.md) | P3 | delivered | Journal 591 settles it: five builtins and one refusal |
| [retire-suppression-on-compounds](../tasks/retire-suppression-on-compounds.md) | P3 | delivered | DD55 and DD70 settle it: one check on the finished statement |
| [regex-literal-argument-validation](../tasks/regex-literal-argument-validation.md) | P2 | next | DG selected the contract (DD132 R3, 2026-12-04). The change is in `regex_proof`'s certification of synthetic argument arrays; its spec impact is not yet measured |
| [join-dynamic-separator](../tasks/join-dynamic-separator.md) | P3 | next | DD106 accepts the feature ("reject now, support later"). Its open choice, how the SSA carries the separator, is internal |
| [audit-taint-bypass-report](../tasks/audit-taint-bypass-report.md) | P2 | skipped: not determined | A FLAG asks DG to pick the report's shape |
| [ssa-backstop-inline-taint-sources](../tasks/ssa-backstop-inline-taint-sources.md) | P3 | skipped: not determined | A FLAG asks whether its deferral stands now that journal 726 closed the hole |
| [bug-sb5041-text-for-arithmetic-uses](../tasks/bug-sb5041-text-for-arithmetic-uses.md) | P3 | skipped: not determined | A FLAG asks whether it owns DD81/DD86 forward-definition hoisting, which is itself large |
| [q-sb5023-names-the-test-not-the-pattern](../tasks/q-sb5023-names-the-test-not-the-pattern.md) | P3 | skipped: not determined | DG accepted the goal and deferred the approach to when the task is undertaken; choosing it is his |
| [dd39-precompile-literal-regex](../tasks/dd39-precompile-literal-regex.md) | P3 | skipped: not determined | No cache or ownership design is recorded, and choosing one is a design fork |
| [recoverable-file-failures](../tasks/recoverable-file-failures.md) | P2 | skipped: blocked | It depends on runtime-failure-classification |
| [runtime-failure-classification](../tasks/runtime-failure-classification.md) | P2 | skipped: large | It needs an inventory of every sash-owned runtime failure, shared by the runtime, both backends and ERR's effect analysis. Its first gate may surface policy choices |
| [uniform-caught-attest-prompt-exit](../tasks/uniform-caught-attest-prompt-exit.md) | P2 | skipped: large | Path-sensitive caught-attest read safety for three subject kinds, EXIT checks at every completion and signal entry, and a change to where signal dispatch may run |
| [background-external-direct-exec](../tasks/background-external-direct-exec.md) | P3 | skipped: large | It changes a background job's process shape in the runtime and both backends, with a refusal that must ship with it |
| [q-stage-capture-redirect-order](../tasks/q-stage-capture-redirect-order.md) | P3 | skipped: large | It moves argument evaluation ahead of redirects for commands and pipeline stages in both backends, and the acquisition-site census with it |
| [q-arith-test-statement-status](../tasks/q-arith-test-statement-status.md) | P3 | skipped: large | New refusals across arithmetic statements and commas, coordinated with the comma tasks, and a migration of historical status-source fixtures |
| [q-statement-form-residuals](../tasks/q-statement-form-residuals.md) | P4 | skipped: large | Statement-boundary rules for assignments and declarators, and per-binding attest adjacency (DD121) |
| [reject-pointless-statements](../tasks/reject-pointless-statements.md) | P3 | skipped: large | It needs an effect analysis of statements, operands and bodies, in which an uncertain effect blocks the refusal |
| [rule9-disposal-precision-followups](../tasks/rule9-disposal-precision-followups.md) | P3 | skipped: complex | Path-precision changes to DD128 rule 9 disposal in skipped operands, in EXIT and on abort paths |
| [q-exec-in-capture](../tasks/q-exec-in-capture.md) | P3 | skipped: large | It needs a new interprocedural may-exec analysis. That analysis is context-sensitive: `$(exec f)`'s child is exempt, but a `$(g)` inside that child is not |
| [retire-command-groups](../tasks/retire-command-groups.md) | P3 | skipped: large | `&& { }` and `\|\| { }` must equal their `if` forms through every pass, and every former group placement needs a refusal and a fixture migration |
| [reject-nonadjacent-suppression](../tasks/reject-nonadjacent-suppression.md) | P3 | skipped: complex | It ends `-`'s reach over a whole list. `- a \|\| b` is one suppressed list today; DG's Q3 ruling (journal 589) makes it a refusal. It also refuses `-` before an assignment and must keep the arithmetic hoisting's no-reach barrier |
| [reject-discarded-status-consumers](../tasks/reject-discarded-status-consumers.md) | P3 | skipped: complex | It refuses a discarded status wherever one is consumed: conditions, logical-list decisions, capture conditions, status returns and all-suppressed pipelines |
| [q-compound-as-condition](../tasks/q-compound-as-condition.md) | P3 | skipped: complex | It refuses a consumed `if`, `while`, `until` or `for` through the same positions, plus negation |

As I read the last three, they turn on one question: where a status is
consumed. The first two records say to coordinate their checks and the
55.145-55.147 migration. So they would be done together, not one at a
time.

## Delivered: where `-` has nothing to discard

DD55 gives a source `-` one job: it discards the failure of the one command
it prefixes. Three rulings applied that to forms with no failure of their
own to discard, and each waited for enforcement. All three refusals are
located at the `-`. All three hold whatever the taint switches.

### A capture whose builtin returns only its value

[reject-statusless-intrinsic-suppression](../tasks/reject-statusless-intrinsic-suppression.md)
enforces DD55 R3 (journal 590):

```text
t.sh:1:9: error [SB4076] `strlen` returns only its value, which the capture consumes, so `-` has nothing to discard — use `$(strlen …)` without `-`
t.sh:1:9: error [SB4076] a defaulted `getenv` lookup returns only text, which the capture consumes, so `-` has nothing to discard — use `$(getenv …)` without `-`
```

`ssa::capture_value_only` classifies a call by its results, using the
canonical tables rather than a list of names. The call yields one value:
an integer or text by `resolve::arith_denotation`, or `argv`'s splat by its
capture role. It also has no second result channel by the existing
`intrinsic_verdict`. The value-only builtins are `len`, `strlen`, `wait`,
`keys`, `join`, `toupper`, `tolower`, `basename`, `dirname`, `argv`,
`argc`, `status`, `epochseconds`, `epochuseconds`, `random`, `getpid`,
`getppid`, `getcpid`, `waitstatus`, `signum`, and a lookup with a literal
default. Several keep their discard: the regex family (DD132), `mkdtemp`
(DD135), and a bare `arg` or `getenv`, whose presence status `-` discards
(DD101). `getcwd` is held for the FLAG below.

Validation raises the refusal: `check_cmdsub_arity` calls
`inert_capture_discard`. The defaulted-lookup arm moved there from the
transform's `check_intrinsic_capture`, so one place states the rule, and
`check_intrinsic_capture` now returns early for a suppressed capture.
`call_spelling` became `pub(crate)` for the message.

supval.36-47 name ten of the builtins. They place the capture in two `int`
declarations (`strlen`, `wait`), a quoted and an unquoted `echo` operand, a
call's argument, a function body (`join args`), two `for` word lists
(`argv`, `keys`), an `else` branch (`status`), an array literal, an
interpolation and a `[[ ]]` operand. Each asserts that the refusal is the
program's only diagnostic.

### A control transfer

[reject-control-transfer-suppression](../tasks/reject-control-transfer-suppression.md)
enforces journal 591's ruling for `return`, `exit`, `fail`, `break` and
`continue`. `BuiltinCmd::control_transfer`, total over the enum, sorts them
into `ControlTransfer::{Return, Termination, Loop}`, and the message gives
each kind its reason:

```text
t.sh:1:8: error [SB4076] `-` has nothing to discard on `return` — a `return` hands its status to the caller, which may discard it at the call (`- f`). Drop the `-`
t.sh:1:1: error [SB4076] `-` has nothing to discard on `exit` — it ends the program, and no prefix makes it resumable. Drop the `-`
t.sh:1:14: error [SB4076] `-` has nothing to discard on `continue` — a loop transfer has no failure of its own. Drop the `-`
```

dashxfer.1-9 pin a bare `return`, a status `return`, a `return` that
forwards a call's status, `exit` before a statement it would have skipped,
`fail`, `break`, `continue 2` in a nested loop, `exit` in an EXIT handler,
and `break 1` under `--no-taint`. exfail.40 and exfail.41 replace exfail.14
and exfail.17, which showed `- fail` and `- exit 7` ending the program as
the unprefixed forms do.

### A compound

[retire-suppression-on-compounds](../tasks/retire-suppression-on-compounds.md)
refuses `-` before a `{ }` group, an `if`, a `while`, `until` or `for`
loop, and a `[[ ]]` dispatch:

```text
t.sh:1:1: error [SB4014] `-` suppresses one command, and a `{ }` group is a compound — put the `-` on each command inside whose failure you mean to discard: `{ - cmd }`
t.sh:1:1: error [SB4014] `-` suppresses one command, and a `[[ ]]` dispatch is a compound — put the `-` on each command inside whose failure you mean to discard: `[[ $x == pat { - cmd } ]]`
```

The parser judges the finished statement, in `check_rejected`, through
`suppression_target_error`. That function is total over `StmtKind` and
also raises the transfer refusal. A list is judged at its leftmost operand
(`dash_target`), so `- { a } || b` is refused, while `- a || b` stays one
suppressed list for `reject-nonadjacent-suppression`. `case` keeps its
existing SB4029.

The specs: dashcmp.1-7 pin `if`, `for`, a dispatch, a `while` nested two
deep, a group in EXIT, a loop in ERR, and an `until` reader stage. Each
asserts it is the program's only diagnostic. bng.26 replaces bng.25
(`- until`), pf.88 and pf.89 replace pf.47 and pf.48 (a suppressed reader
loop as the last stage), and p518.31 replaces p518.23 (`- { a | b }`).

## The intrinsic that fabricates success

Classifying `getcwd` found that it has no failure path:

| Probe | Result |
|---|---|
| `cd` into a directory, remove it, then `$(getcwd)` | `[]`, exit 0 |
| the same under an injected `getcwd` `ERANGE` | `[]`, exit 0 |
| `$(random)` under an injected `getrandom` `ENOSYS` or `EINTR` | `r=0`, exit 0 |

The glob path shares `sash_getcwd` and already aborts on the same cause.
[bug-intrinsic-failure-is-fabricated-success](../tasks/bug-intrinsic-failure-is-fabricated-success.md)
is filed as a P2 bug against DD73 rule 3 and DD130 rule 5, and
`runtime-failure-classification` cross-references it.

**FLAG for DG** in the task. The floor is settled: an unhandled failure
must not continue with fabricated text. Whether a program may handle a
`getcwd` failure is not:

- (a) An operational status, like DD135's `mkdtemp`. This is my
  recommendation. A capture condition or a `$(- getcwd)` continues with
  empty text and a failure status, and an unhandled failure aborts.
- (b) No handling surface. Every failure aborts, and `$(- getcwd)` becomes
  SB4076.

For `random` I see no fork. My recommendation is to retry `EINTR` and to
treat every other cause as a fatal fault. Until DG rules,
`capture_value_only` holds `getcwd`, so `$(- getcwd)` compiles as it did.

## Migrating the specs

These specs kept their claim under a new spelling:

- capwalk.5-7 located `$(- join a ,)`; they now locate `$(join a ,)`, two
  columns earlier.
- atpred.5 and 75.185 put `-` on a `toupper` capture; they now use
  `match`, which has a status to discard.
- Both halves of cap.99 read `$(- wait)`; they now read `$(wait)`.
- errmig.54 put `-` before `{ echo data | read a }`. It now reads
  `- echo data | read a`, where the `-` lands on the pipeline's first
  stage.
- noreach.12 spells its operand barrier as `$(- getenv "$(/bin/false)")`,
  because a bare lookup's presence status is a legal discard.

25 ids per mode are retired:

- 81.54, the `$(- join args)` variadic case; supval.40 pins the refusal.
- bng.25, exfail.14, exfail.17, p518.23, pf.47 and pf.48, each replaced as
  listed above.
- migratea.59, .61 and .62, which put `-` on a `toupper`, `basename` and
  `strlen` capture to show that it does not discard a failing capture in
  the operands. regexresult.27 keeps that claim for a head that has a
  status to discard.
- peel.1-9 and peel.27-31, whose programs are all SB4076 at the `-` now.
- supval.32, which compiled `$(- status)`; supval.44 pins the refusal.

DD55, DD58, DD70, DD74, DD81, DD111, DD122, DD128 and DD130 now say
"implemented (journal 741)" where they said "enforcement pending". They
also strike the retired ids. Under DD55 R3 they record that the
classification follows result channels and holds `getcwd`.

## Closing the reserved-names bug

[bug-reserved-names-in-arithmetic](../tasks/bug-reserved-names-in-arithmetic.md)
stayed open after journal 726 fixed it; 726's Next named the closure. I
checked its gates on this binary:

- Gates 1-4: all 30 programs, native and `--emit-c`, give the expected
  code and no ICE.
- Gate 5: journal 726's sentinel fired under its stub and was then
  removed.
- Gate 6: rjr.1-27 pin the read channels in both modes.

Its FLAG asked whether a binder should be refused too. That question moved
to the new [q-reserved-name-writes](../tasks/q-reserved-name-writes.md),
with eleven measured programs. Every binder is refused today, either at its
read (SB5017, SB5018) or as unused (SB5050). The options are (a) no action
and (b) refuse the binder at the name. As I read DD125's principle, (b)
follows from it. The `arith_to_ssa` unbound-fallback ICE follow-up moved
to `bug-digit-led-names`. Journal 726's other open points are not touched.

[batch-531-findings](../tasks/batch-531-findings.md) B42 is ticked. On
journal 740's binary, `$(- len HOME)` was already SB5018 and `$(- len a)`
printed `[2]`, so 726 had fixed its ICE half. SB4076 now precedes both.
B43, B45, B46 and B48 note that their peel pins are retired, and the tally
is 12 unchecked and 123 checked.

## Choices for DG's veto

1. The compound refusal is judged on the finished statement, not as a
   fatal at the `-`. A fatal inside a `{ }` body would cascade into a
   spurious SB4072 (`bug-parse-error-in-block-cascades-sb4072`, deferred).
2. A rule that already refuses a form keeps it: `! - {` (SB4019),
   `- { } 2>f` (SB4021), `a | - exit` (SB4022), `- exit &` (SB4024),
   `- exit 2>f` (SB4046) and `$(- exit)` (SB5113).
3. Codes: SB4014 for compounds and dispatch, beside the other "`-`
   suppresses a command, and X is not one" refusals. SB4076 for transfers
   and value-only captures, the code DD55's discard refusals already use.
4. A `[[ ]]` dispatch counts as a compound. `case` keeps SB4029. A list is
   judged at its leftmost operand.
5. `getcwd` is held pending the FLAG. `argv` and `keys` count as
   value-only.
6. Validation raises the value-only refusal in its structural phase, and a
   structural error stops validation before the semantic checks. So SB4076
   now precedes SB5018, SB5040, SB5062, SB5025, SB5098, SB4030 and SB5039
   for the same program. `$(- status)` and `$(- waitstatus)` report it
   beside SB5012 and SB5094.
7. The respellings, as listed in "Migrating the specs".
8. The retirements, as listed there.
9. `bug-reserved-names-in-arithmetic` is closed. Its FLAG moved to
   `q-reserved-name-writes`, which leans to (b).
10. No spec names `len` for SB4076; see Noticed.

## Verification

- **Negative control.** All 34 new ids per mode fail on journal 740's
  binary.
- **Reversion stubs** (native runs, counts per mode):

  | Stub | Red | Specs |
  |---|---|---|
  | `capture_value_only` returns false | 15 | supval.36-47, lookup.25, .26, .71 |
  | `control_transfer` returns `None` | 11 | dashxfer.1-9, exfail.40, .41 |
  | `suppression_target_error`'s result discarded | 22 | the 11 compound and 11 transfer specs |

- **Controls.** All 34 refused programs compile and run in both backends
  without their `-`. dashxfer.9 and supval.45 ran with `--no-taint`.
  dashcmp.4 and dashxfer.4 print nothing, correctly.
- **Wrappers.** Each wrapper's own rule fires first:
  - a group, list or job inside a capture, and `$(exec toupper b)`:
    SB5113;
  - a pipeline stage or `!`: SB5073, and `- !`: SB4019;
  - a capture as an arithmetic operand: SB4035, and in a `:-` default:
    SB4070;
  - a redirect on an intrinsic or a transfer: SB4046.
- **Transfers.**
  - A `- f` call-site discard compiles.
  - `$(- exit)` and `$(- return)` are SB5113.
  - `- exit 3 && /bin/true` is SB4076.
  - `$(- getenv HOME)`, `$(- arg 1)` and the `- wait` statement compile.
- **Taint switches.** A group, a value-only capture and a `return` under
  `-` give the same refusal with `--no-taint` and with `--no-taint-cst`.
- **Refactor.** The `call_spelling` change gave the same full diagnostic
  text over 259 programs.

## Gate

The gate passed in 440 s, at rows 8793570-8809051: 15482 checks, 7968
native and 7514 C. 15458 passed, and 24 C checks were skipped. It
predicted, and found, the following:

- 68 first-ever ids, 34 per mode;
- 50 retirements, 25 per mode;
- no flips, failures or ghosts.

That is 15464 + 68 - 50. The comparison controls passed, and liveness is
230. Compiler, converter and expand units pass 320/34/36, getopt 21, and
regex 152/152.

After the gate, the only change to a spec or source file was to comments in
errors.sh. errors.sh then reran 779/779 in both modes.

## Not exercised

As I read the change, it adds compile-time refusals and does not change
code generation for a program that still compiles. So I did not run the
QEMU gate, sash-trace's campaign or the C++ transpiler.

## Noticed

- **The supval comments** cited DD#122 rule 5 for DD#55's rule. They also
  described `wait`'s value as a status, where DD126 makes it the reaped
  pid. Both are fixed.
- **Stale peel citations.** batch-531's B43, B45, B46 and B48 cited peel
  ids this journal retires; they are annotated.
- **A doubled prefix.** `- - /bin/true` and `$(- - toupper b)` report
  SB5011 "command '-' not found" at the first `-`, on journal 740's binary
  too. The parser documents that fallthrough (parser.rs, the comment in
  `parse_suppressed`), and pcold.1 pins a lone `-` the same way. As I read
  it, a message naming the doubled prefix would help more, but the
  behaviour is deliberate, so I left it.
- **No spec names `len`.** peel.27 and peel.28 pinned `$(- len a)` and are
  retired. supval covers ten other builtins, and the classification is one
  function, so I added no per-builtin specs. One for `len` is cheap if DG
  wants it.
- **No task owns journal 726's harness question:** whether the spec
  harness's `$err` filter should keep a panic's lines.
