title: "Reject process-replacing exec inside stdout captures"
status: done
outcome: pushed
priority: P3
kind: compiler
component: [sash]
rc: blocker
depends: []
gates:
  - "A process-replacing `exec PROGRAM` in any function a capture reaches gets a located SB5118 at the `exec`, naming the capture's position and the shortest call chain, in native, C and `--emit-ir`, with and without taint (cap.104-106)"
  - "The same holds in an integer function and in any function it reaches, for the integer reason (DD58 rule 10, DG 2027-01-01), whether it is called in arithmetic or as `$(h)` (cap.107)"
  - "Reachability is structural: a pipeline stage, a background job, a redirect, a loop or a branch cannot hide the call; captures in handlers, in functions, beside and among an isolated call's operands are each judged (cap.105, cap.108)"
  - "`$(exec f)`'s call is exempt, including through a background job in its child and from an integer function; fd-only `exec` and `exec` in functions nothing reaches are preserved (cap.109, cap.86, cap.97)"
  - "cap.36 is retired as cap.104; before/reversion evidence and a full gate pass with measured predictions"

## Decision settled; enforcement pending

DG chose **"reject exec within capture"** on 2026-11-08. DD86 records the
accepted rule; DD55, DD58 and GUIDE agree. This is batch-531's B34
(`batch-531-findings.md`, section 12). The existing slug and P3 priority
are retained, but this is now an implementation bug, not an unanswered
policy question. Journal 587 records the choice.

Reject the source command `exec PROGRAM ...` in a stdout-capture body,
including an anonymous body or a captured named function. Follow calls
transitively: a helper, including an integer helper evaluated inside the
body, must not hide the forbidden operation. The restriction applies in
assignment, argument and interpolation positions and through control flow,
redirects, suppression, nested captures and forked child bodies. It is
structural and independent of taint, not conditional on proving that one
particular execution loses output.

This does **not** reject ordinary external commands because the runtime
starts them with `execve` in a child. It rejects the explicit source-level
process-replacement operation. The fd-only form, such as `exec >file`,
remains legal under the existing descriptor rules. Ordinary `exec PROGRAM`
outside stdout captures retains its contract.

Keep DD58's semantic distinction: a direct integer-value call is not a
stdout-capture body just because its spelling uses `$()`. The integer and
arithmetic spellings stay uniform, through redirects too. Conversely, an
integer call evaluated *inside* a stdout-capture body does not escape that
body's restriction. Do not copy the existing redirect-dependent kind bug
(`bug-int-capture-redirect-switches-kind`) into this check.

Do not fork a body to make an otherwise forbidden `exec` work. The
capture's global effects, ordinary command forks and result channels stay
unchanged. This is not a blanket prohibition on non-returning paths;
DD128's `exit` and `fail` remain separate, unchanged operations.

## Historical evidence at filing

The following is the original fixture and its recorded native/C result,
not a new measurement against the current typing/taint rules:

```
echo before
str x=$(exec /bin/echo hi)
echo "after [$x]"
```

The program printed `before`, then exited 0 without printing `after`. `hi`
went into the capture, which never completed, so nothing read it. Calling
a function from the capture gave the same result
(`fn f { exec /bin/echo hi }; str x=$(f)`). In this main-process example,
the process that would finish the capture is the one `exec` replaces.
The recorded Bash comparison forks the capture and prints `after [hi]`;
DG did not choose that model for sash.

cap.35 and cap.36 pin the old acceptance/transport behavior. Enforcement
must retire those contracts in favor of located refusal checks at fresh
ids, not silently rewrite their history.

Until journal 546 the output also depended on which capture path the site
took. The purity walk (`capture_purity.rs`) took the bare builtin `exec` for
an in-process write, so a body with nothing else in it took the userspace
buffer path, and the exec'd command wrote `hi` to the program's real stdout
(`before`, `hi`, measured at ab133dd2). A body made impure by an unrelated
external (`fn f { /bin/true; exec /bin/echo hi }`) already printed `before`
only. Journal 546 marks `exec` impure, so both paths agree. That is a fix to
an optimisation, which must be unobservable; it did not itself reject the
source operation.

At filing, hand-parser accepted the example with taint on, while the
reference branch reported SB5020 under its old B114 output classification.
Neither result was enforcement of an `exec` prohibition. Revalidate
fixture legality when implementing this task; an unrelated taint or
return-kind refusal is not coverage of the new rule.

The fd-only control is not affected. `exec >/dev/null` in a capture only
rebinds this process's descriptors. It parses as a redirected statement,
which the purity walk already treats as impure. The recorded controls
print `[]` then `after` in both backends.

Probes: the session archive `files/port-f5-probes.tar.gz` (`q/b34a.sh`-
`b34c.sh`; `px/p1.sh`-`p4.sh` for the two capture paths, `px/f1.sh`-`f4.sh`
for the fd-only form).

## Implementation and regression obligations

Use the shared body/call inventory to distinguish the two `exec` forms and
carry the process-replacement fact through calls. Do not add a private
walker or assume the taint summaries already encode this fact. A diagnostic
for an indirect case should identify the capture and the offending `exec`,
with the call path needed to understand their connection.

Add focused direct, nested and transitive-call refusal cases, including
an integer helper called within a stdout capture. Cover the otherwise
admitted wrapper/process contexts rather than letting an earlier unrelated
diagnostic satisfy the assertion. Assert the rule's code and distinguishing
location/message, and retain taint-disabled controls.

Preserve ordinary external captures, fd-only redirection, legal global
effects and `exec` outside captures, including an ordinary call to a helper
whose captured use must reject. Keep direct integer-value calls consistent
across spellings and redirects. Reuse existing controls where they already
pin these claims instead of adding rival tests.

Before/reversion evidence must show that the new refusal is doing the
work. Measure all affected specs before predicting the full gate; this
recording makes no sweep-count or zero-impact prediction. No compiler,
runtime or spec implementation has been made by accepting the decision.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: DD86 "No process-replacing exec in a capture" (DG
2026-11-08, journal 587) is not implemented. `str x=$(exec /bin/echo hi)`
still compiles, prints only "before" and exits 0 (with --no-taint or an
attest). A `fn f { exec … }` captured as `$(f)`, and an integer helper whose
exec runs inside a capture, are also accepted. cap.35/.36 (misc.sh:947-964)
still pin acceptance; migrate them.

The recorded fd-only control `$(exec >/dev/null)` now gets SB4075 (a capture
with no writer; 5fb0d462, journal 497). A legal fd-only control is `str
x=$(exec 2>/dev/null; echo hi)`, which prints `after [hi]` in both backends.
`fn f -> int { exec /bin/echo hi }` alone gets SB4037, so integer-helper
fixtures need an explicit return after the exec (see
q-exec-terminates-integer-function).

## DD139, 2026-12-13

[DD139](../decisions/DD139-capture-single-producer.md) rule 7 keeps this
task's rule and divides its surface three ways
([journal 714](../journal/714-captures-hold-one-producer.md)):
- This task keeps the transitive refusal: `$(f)` where `f` or a callee runs
  `exec PROGRAM`. That is cap.36's shape and the integer-helper case.
- An `exec`-headed capture whose operand is not a user function, such as
  cap.35's `$(exec /bin/echo hi)`, moves to
  [enforce-capture-single-producer](enforce-capture-single-producer.md). It
  retired cap.35 as cap.37 (journal 716).
- `exec PROGRAM` inside `$(exec f)`'s forked child is allowed: DG ruled F2
  on 2026-12-13, and [capture-exec-fork](capture-exec-fork.md) owns it. A
  `$(g)` inside that child still refuses `exec` in `g` and its callees, and
  stays with this task.

Anonymous capture bodies are refused under DD139 rule 2, so gate 2's
"capture placement, conditional paths, wrappers, nested captures and forked
child bodies" now means the bodies of functions reached from `$(f)`,
including their callees and the captures inside them. It also covers the
function stages of a capture's pipeline producer. Each of those forks
(DD122 rule 4), and F2's allowance does not reach them (DD139's rulings
section has the AI's reading, for DG's veto). Gate 3's fd-only `exec` lives
in functions and at top level.

On 5f27c28d, `fn g { /bin/cat; exec /bin/echo replaced }` with
`str y=$(/bin/echo hi | g)` compiles and collects `hi` and `replaced`
(journal 714, probe p2). The stage's `exec` is one of the shapes this task
must refuse.

The legal fd-only control recorded in the grooming note,
`str x=$(exec 2>/dev/null; echo hi)`, is a statement list and becomes a
rule 2 refusal. Respell it as `fn quiet { exec 2>/dev/null; echo hi }` with
`str x=$(quiet)`. On 755ab7be that prints `after [hi]` in native and C. The
redirect persists past the capture (DD139 rule 5): a later
`- /bin/ls /nonexistent-zz` prints nothing on stderr, while the same
program without the capture shows ls's error. Assert that persistence too,
since `$(f)` sharing effects is the contract.

Enforcement of DD139 rules 1-5 and rule 7's refusal landed with
[journal 716](../journal/716-one-producer-enforced.md). cap.37 replaces
cap.35: `$(exec /bin/echo hi)` now gets rule 7's located SB5113 at 2:9.
cap.36 still pins the transitive acceptance (`fn f { exec /bin/echo hi }`
captured as `$(f)` ends the program at the exec), which remains this task's.
The respelled fd-only control above behaves as recorded on this tree with
`--no-taint`, in native and C: it prints `after [hi]`, and ls's error stays
suppressed. With taint on, `$x` is SB5020, because the descriptor change makes
the capture kernel-backed (DD127). Pinning it is still this task's work.
Probe p2 still compiles and collects `hi` and `replaced` in both backends.
Rule 1 permits a function stage; refusing the `exec` inside it remains this
task's work.

## capture-exec-fork landed (journal 725)

`$(exec f)` now forks. `exec PROGRAM` in `f` or a function it calls
replaces only the child. cap.86 pins the result: the text the child wrote
before the `exec`, then the program's text, with the program's status.
When this task's transitive refusal lands, it must exempt exactly that
child. A `$(g)` inside the child is an ordinary in-process capture, so `g`
and its callees still refuse, as do a capture pipeline's function stages.

cap.97's in-process half now pins the respelled fd-only control in native
and C. `fn quiet { exec 2>/dev/null; echo hi }` with `str t=$(quiet)`
prints `[hi]` through `${t:!}`, and a later `- /bin/ls /nonexistent-zz`
writes nothing to stderr. Gate 3 can cite it. Its isolated half shows the
same redirect staying inside `$(exec quiet)`'s child.

## Done, 2027-01-01 (journal 755)

DG restated the rule as reachability on 2027-01-01: "exec must never
appear in a function reached through capture", a footgun guard rather than
a proof about program flow. He added that an integer function must not
`exec` either, since it could never return its integer, and confirmed that
the redirection form and the explicit fork stay. DD139's reachability
ruling records the AI's readings for veto.

SB5118 (`sash/src/validate/exec_reach.rs`) runs in the structural batch.
Every capture that is not `$(exec f)`'s own call, and every integer
function, is a root. A breadth-first walk over call sites, written
anywhere, finds the shortest chain to each `exec PROGRAM`. The diagnostic
is located at the `exec`. Where the captured call is the producer's whole
command, it advises `$(exec f …)`, keeping a `-`: `$(- exec f …)` (cap.79).

cap.104-108 are red on the pre-change binary and under a stub that returns
no diagnostics, and cap.109's controls stay green under both. cap.104
replaces cap.36. The integer half of
[q-exec-terminates-integer-function](q-exec-terminates-integer-function.md)
is moot, but its question survives for predicate functions; that task
records the finding.
