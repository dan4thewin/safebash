title: DD#55 — Implicit Exit Checks and Error Handling Model
status: implemented

1. Keep operational failure statuses, boolean answers, integers and void
   distinct. Recoverable failures abort when unchecked; fatal faults cannot
   become resumable results (DD130). An absent lookup (`arg`, `getenv`) is
   an answer with a consumption obligation; a failed operation (commands,
   captures, `mkdtemp`, `getcwd`, slurp, redirects, `cd`) takes the
   implicit check.
2. Source `-` discards one eligible adjacent command result, not operand or
   body failures. A discarded result cannot also be captured, tested or
   forwarded as that same result.
3. Bindings, mutations and control-flow statements produce no result or fresh
   status permission. Discard does not legalize them, control transfers or
   known pointless computation (DD31/DD68/DD70). A status slot holds one
   producer (DD143).
4. A status read (`$?`, `$(status)`) is legal only as the first expression
   evaluated in a branch entered on a caught failure: an `else` body, an
   `elif` condition, `||`'s right side or an `until` body, and at ERR/EXIT
   entry. The failure must report a status of its own: every command that
   can fail there is a function call or an external command, not negated.
   Success branches and loop-repeated positions have no status to read, and
   status never carries between statements.
   Evaluation is left-to-right; function bodies start with fresh status and
   latch availability. A capture is not a body: its producer's operands,
   like direct intrinsic reads, use the surrounding context, with the same
   adjacency (DD139).
5. Every returning function path supplies its declared/inferred kind.
   Compatible forwarding preserves kind; constant results are legal, and
   non-void call results require compatible consumption or explicit discard.
   DD88 named-predicate captures bind stdout and consume the returned status,
   without ordinary handling reaching operand/body failures; DD136 defines
   the ERR-owned call exception.
   Bare `arg`/`getenv` lookup status likewise requires handling or discard;
   defaulted forms return only tainted text (DD101).
6. A capture holds one producer and never a `return` (DD139).
   Process-replacing exec is excluded (SB5118) from every function a
   capture reaches, and from integer functions and their callees (DD58),
   but allowed in `$(exec f)`'s child; the status of `$(exec f)` is checked
   like an external command's. Direct integer captures retain their integer
   channel through redirects.
7. Pipelines aggregate the worst unsuppressed stage status. Consuming the
   aggregate requires an unsuppressed stage; direct integer calls are not stages.
   Capturing output preserves otherwise-legal stage eligibility, including
   user functions used as filters.
   Parent readers stream before waiting; early exits close and wait without
   forced kills. Construction failures close pipes and wait for already-started
   stages.
8. Single-external background jobs exec directly; their pid names the command.
   `exec` heading a whole job is redundant and refused (SB4086), whatever its
   operand; a list's or a function job's `exec` still replaces that child.
   Explicit function jobs retain their own checked body and process identity.
   Reaping is optional and uses DD126's pid and separate child-status latch.
9. Each fd-backed `echo`/`write` submits its complete output in one request,
   after arguments and redirects succeed. `PIPE_BUF` bounds pipe/FIFO
   non-interleaving, not output size or all-or-nothing completion.
10. EXIT handles orderly termination at every status; ERR handles failure,
    including `fail 0`. Both are once-only main-process roots over actual
    globals, never child handlers or continuations of the interrupted program.
    Fatal dispatch itself allocates nothing (DD128).
11. Under DD136, ERR-owned `: VOID_FUNCTION` and caught
    status calls can abandon their entire helper chain on explicit `fail`
    or an existing unchecked operational result. Unconditional guards,
    fatal faults and `exit` remain terminal; source `-` gains no reach.

---

No `set -e` at runtime. The compiler inserts implicit exit checks for
recoverable operational failures: nonzero command status or a path-specific
I/O error. DD130 distinguishes these from
fatal faults, which abort rather than produce a resumable result.
`- cmd` discards that operation's result, including a recoverable failure
of its attached redirect; it does not suppress every failure in its
operands or body.

**DD132's regex revision is implemented and accepted (2026-11-18).**
It moves malformed runtime regex data to `r?` (quiet false), requires
successful proof before an immutable pattern is consumed, and gives
`sub`/`gsub` a match/no-match boolean alongside their text. The historical
`regcomp` consumer path below is not an exception to that prerequisite.
Fatal faults and ordinary I/O
failures retain DD130's classification.

**DD130's classification extension remains accepted.** Fork failure is
uniformly fatal under DD136. Broader cause-specific file-I/O handling
remains separately owned; this delivery does not implement every missing
handling surface.

**Answers and operations** (DG, 2026-12-27; journals 746 and 747). Rule 1
draws its line between an answer and an operational failure. An absent
lookup is not a failure: absence is a normal answer that the text cannot
show, because it looks exactly like a present empty value. So `arg` and
`getenv` (DD101) carry a compile-time obligation to consume or discard the
answer. A failed operation has an errno that no program wants to read as
a normal answer, so it takes the implicit check: an unhandled one aborts,
and a condition or `-` continues. `read` and `readline` have an answer but
no I/O-error channel; that gap is a
[separate question](../tasks/q-read-error-channel.md).

## Terminal handlers (DD#128)

An uncaught main-process failure enters **ERR**, not EXIT. Normal
fall-through, every explicit `exit [N]` and a configured EXIT signal enter
**EXIT**. Explicit `fail [N]` enters ERR. Defaults are 0 for `exit` and 1
for `fail`; `fail 0` is legal. Handler selection is independent of the full
i64 status, which is preserved until process exit truncation (DD#89).
Children run neither handler.

Both builtins are terminal operations, not returned statuses that `if`,
`||` or `-` can consume to resume execution. An `exit` inside either handler
terminates directly; a `fail` inside EXIT enters ERR, while a `fail` inside
ERR terminates without re-entry unless it abandons an eligible DD136 call
attempt. The original terminal revision was accepted in journal 575 and
implemented in journal 576.

EXIT is ordinary checked code: its uncaught failure enters ERR. ERR is
checked too. [DD136](DD136-err-call-attempts.md)
replaces SB5101's static prohibition with terminal unchecked failure and
explicit ERR-owned call attempts. `: cleanup args...` attempts one void
function; a caught status call supplies a failure continuation. Both include
arguments and attached redirects, abandon the entire attempted helper chain,
and preserve completed application effects. A condition inside a helper
still handles only its ordinary result. Neither a bare void call nor source
`-` establishes an attempt.

Only explicit `fail` and existing unchecked operational results recover.
An argv-NUL guard, `:?`, invalid-index guard or currently unconditional
slurp/read failure remains terminal, even inside an attempt. Mandatory
compile-time ERR NUL proofs retire with SB5101; runtime guards remain.
DD135's implemented readonly-import and `0?` contracts remain independent
of taint and recovery.

Arithmetic faults, heap exhaustion, fork failure and `EMFILE`/`ENFILE`/`ENOMEM`
from sash-owned operations are fatal faults (DD130 rule 3).
A first fault in main or EXIT attempts ERR once without allocating for dispatch;
a fault in ERR terminates. Neither handler resumes interrupted code or
re-enters itself, and ERR cannot transfer back to EXIT. Falling off a handler
preserves its entry status; explicit `exit N` or `fail N` replaces it as
described above. `$?` is available as the first evaluated expression on entry
under the usual handling rule.

## What gets checked

Anything that can fail due to external state or data:

- External commands whose caller remains to check them (fork/exec → wait →
  check status); single-external-command background jobs instead exec
  directly, as specified below
- Builtins that wrap syscalls (`cd`, `echo`/`printf` via `write(2)`)
- Runtime calls with recoverable operational failures; invalid regex
  candidates instead return quiet false at `r?` before consumer use (DD132)
- Command substitution (`x=$(cmd)` — check before assignment)
- Direct file reads (`x=$(<file)` — check before assignment)
- DD135's direct `x=$(mkdtemp)` creation — check before assignment

DD88's accepted 2026-11-10 extension lets a direct file read supply its
real operational result to a capture-condition. A completed empty read
is success; a recoverable error is failure, with this attempt's bytes
bound to the target, not its previous value. Ordinary unhandled reads,
fatal faults, operand checks and taint rules remain unchanged.
Implementation is pending in `recoverable-file-failures`; this is not
a result on assignment itself or a new suppression spelling.

DD135's `mkdtemp` similarly has a real operational creation status beside
its direct generated value. An untyped capture-condition handles it; an
inner `-` may explicitly discard it. Handled recoverable creation failure
binds empty text and failure, never stale path data. The successful path is
clean and NUL-free, without a kernel stdout capture. Native/C delivery is
recorded in [mkdtemp-value-intrinsic](../tasks/mkdtemp-value-intrinsic.md).

### Builtin output is one write request (DG, 2026-11-09)

DG chose **"yes to a single write"** for `echo`, and for `write` without
the final newline (journal 605).

An fd-backed invocation submits its complete output in **one write
request**: all argument bytes, inter-argument separators and, for `echo`,
the final newline. Do not issue separate writes for words, interpolated
components, spaces or the newline. This applies to standalone, redirected
and child/stage execution alike; it is not a background-only special case.
The existing byte and formatting rules remain, including interior NULs,
real empty arguments and optional-argument elision. It adds no flags or
newline to `write`.

Evaluate and retain the arguments under DD86's source-order and
arguments-before-attached-redirects rules. A later mutation or reused
formatting buffer cannot change earlier captured bytes. The builtin emits
none of its own output until argument evaluation and redirect setup have
succeeded. This does not undo effects performed by argument expressions or
earlier operations.

The concurrency guarantee is deliberately bounded. A pipe/FIFO request
whose **total byte count**, including separators and newline, is at most
`PIPE_BUF` is not interleaved with another writer. Larger requests may
interleave; other destinations have no blanket line-atomicity guarantee.
`PIPE_BUF` limits that guarantee, not permitted output length. There is no
launch-order guarantee, global writer lock or serialization across
invocations. This follows the
[POSIX write contract](https://pubs.opengroup.org/onlinepubs/9799919799/functions/write.html).

One request is not an all-or-nothing transaction: a syscall may fail or
transfer only a prefix. Interrupted/short-write handling must account for
actual progress and must not silently lose a suffix while reporting
complete success. DD55/DD130 still govern operation failures and legal
catching/suppression; allocation failure while staging remains fatal.
This decision selects neither retry mechanics nor a new errno/status ABI.

Compiler-owned buffer captures remain buffer copies, not forced kernel
writes. DD127's read-boundary taint rule and capture eligibility do not
change. A contiguous staging buffer versus a write vector is an
implementation choice; neither permits an ordinary per-fragment fallback.

**Implementation pending:** the existing P2
`bug-echo-partial-line-before-abort` owns operand staging and single-request
emission together. R2 in `q-f2-residuals` is settled as policy only. The
current native/C emitters still write fragments separately.

## What does not get checked

- Variable assignment (`x="hello"`)
- Arithmetic evaluation (`(( x = x + 1 ))`)
- Pure string operations
- Literal regex ~~(validated at compile time, can't fail at runtime)~~
  Static validation excludes syntax failure, not allocation faults.

## Suppression with `-`

`- cmd` suppresses the implicit check. The command runs, its exit
status is discarded. `$?` is not available after `- cmd` — reading
`$?` after `-` is a compile error. You said you don't care; you
don't get to inspect it. The same holds after a pipeline whose every
stage is `-`: its aggregate covers no stage (rule 7). That read compiled
and saw 0 until 2026-12-13
([journal 715](../journal/715-a-pipeline-with-nothing-left.md)).

The operation's recoverable attached-redirect failure is discarded too
(DD130). A fatal fault is never discarded or inverted into a normal
result. Function result-kind restrictions and the no-reach rule remain.

Discard eligibility and statement usefulness are separate. DD70's
2026-11-08 rule rejects known result-only computation when its result is
ignored, whether expressed with `-` or an equivalent `test || :`.
Observable effects and uncertainty prevent that rejection; intentional
`:` remains permitted. This does not change result kinds or ban constant
function results. Enforcement is queued in `reject-pointless-statements`.

### Command adjacency (DG, 2026-11-08)

DG: **"reject the - not adjacent to the command"**. A source `-` must
directly prefix the command or call whose result it discards. It cannot
prefix an assignment and reach through that binding to a command in its
value or index:

```bash
- x=$(/bin/false)    # rejected, not an alias
x=$(- /bin/false)    # discard /bin/false's status, capture its stdout
```

The rejection also covers append and cell assignments (`- x+=...`,
`- a[i]=...`, `- a[i]+=...`), whether or not their value contains a
capture. Declarations retain their existing refusal. DD71's value
bindings do not acquire a discardable result from an operand.

A prefix belongs to one command, not a whole `&&`/`||` list. In
`- a || b` or `- a && b` it belongs only to `a`; it cannot discard `b`'s
result. To discard `b`, put a separate `-` directly before `b`. A
pipeline-head `-` likewise belongs only to its first stage. Binding and
consumption are distinct checks: the subsequent ruling below rejects
`- a || b` and `- a && b` because their left status is consumed.

Adjacency is necessary, not sufficient: result-kind and context
restrictions still apply. `[[ ... ]]` and `(( ... ))` are single forms,
not compound bodies; adjacency alone does not license a prefix. DD31's
subsequent 2026-11-08 ruling rejects arithmetic prefixes. Operand captures
remain checked, including inside an arithmetic write; lowering that write
cannot create permission to suppress a command nested in its expression.

The ban on compound prefixes is enforced: `-` before ~~a `{ }` group,~~ an
`if` (including a conditional block), a loop or a `[[ ]]` dispatch is SB4014
at the `-`, naming where the prefix belongs (`retire-suppression-on-compounds`,
journal 741). Since the group's retirement, `- { … }` is the group's own
SB4082 (journal 749).
DD88/DD101 capture conditions remain
legal handling forms; they do not license an outer assignment `-`.
No body, operand, taint or fatal-fault boundary changes.

~~**Partial enforcement:** bindings containing `arg`/`getenv` lookups reject
an outer prefix, including quoted and concatenated values (DD101; journal 663).
`reject-nonadjacent-suppression` still owns the other assignment refusals,
command-local list binding/classification and remaining arithmetic-operand
reach repair.~~ **Enforced** (journal 753). A `-` before any binding is
SB4076 at the `-`, whatever its value: scalar, append, cell or index, as a
statement, a condition, a list operand or a `return` producer. The advice
says where a `-` could stand instead: on a captured command whose status the
capture's own `-` could discard (`x=$(- cmd)`), inside a bare lookup capture,
or nowhere. Where a condition, `&&`, `||` or `return` takes that status, it
says to drop the `-` and names the consumer. A `-` before several bindings
(`- x=1 y=…`) stands before the first alone. With SB4084, no `-` now reaches
a list operand or an arithmetic test, and lowering asserts both (ICEs).
Journal 588 records the original policy.

### A discarded status cannot be consumed (DG, 2026-11-08)

DG chose **reject** for testing a result after `-` discards it. A source
`-` removes that command's result from the available status producers;
it does not supply an always-successful replacement or leave the original
status available to a consumer.

Reject a directly suppressed command in `if`, `elif`, `while` or `until`,
and wherever its status decides an `&&`/`||` continuation. This includes
middle clauses and the final clause when the whole list is a condition.
For example, both `- a || b` and `if a || - b { ... }` reject. A final
`a || - b` at statement level remains legal: nothing consumes `b`'s
result. Existing result-kind restrictions still apply.

Capture conditions obey the same rule: `if x=$(- cmd) { ... }` rejects.
Remove `-` when the captured command's status is needed. A pipeline used
as a condition must have at least one stage whose status was not
explicitly discarded. Thus an all-suppressed condition pipeline rejects,
including inside a capture condition. A partially suppressed pipeline
remains legal: the condition uses the aggregate over its unsuppressed
stages, not the excluded statuses.

DD74's `return <producer>` explicitly consumes its producer's status too.
It cannot forward a discarded status, including a suppressed final list
clause or an all-suppressed pipeline. A body may still discard a command
and then return a fresh authored status, such as `- cmd; return 0`.
This is not a ban on constant results or on discard inside a predicate
function's body.

This is not a blanket ban on `-` anywhere inside a condition. A legal
`$(- cmd)` used as a text operand discards status but supplies stdout;
testing that text consumes the enclosing test's boolean, not the
discarded status. Normal taint, type and body-boundary rules remain.
Ordinary discard, stdout captures without a status consumer and
all-suppressed pipelines at statement level remain legal.

Handling and discard are not interchangeable compiler flags: an ordinary
condition or return producer disables an implicit abort because it
**consumes** status, not because the author wrote `-`. Preserve those
forms, existing `!`/`-` refusals and `$?` availability rules. This does
not reset process exit bookkeeping or child outcomes. In particular,
`- wait` discards its pid, not DD126's separate `waitstatus` output.

~~**Partial enforcement:** DD101's lookup capture-conditions reject
source-discarded results (journal 663). `reject-discarded-status-consumers`
still owns the general source-level refusals and preservation controls. Q3 in
`q-suppression-and-stage-residuals` is settled as a policy question;
journal 589 records the decision. No new diagnostic code is selected here.~~

**Implemented (journal 752).** The parser refuses a discarded status in the
slot that would consume it: SB4084, at the `-` of a suppressed command or
`- wait`, or at the first stage of an all-suppressed pipeline, naming the
consumer (a condition, `&&`, `||` or `return`). `- wait`'s advice treats the
result as a pid. SB4084 reports only a status the `-` discarded. A command
with none to lose keeps the rule that says why: a value intrinsic or splat
(SB5073), a void function (SB4076, SB4037), `slice`, `NB`, a refused name
and an expansion head. An int call has advice of its own, since its int was
never a status. An all-suppressed pipeline is reported only when every stage
had a status, and a void function's stage has its child's exit status. A
call's class comes from the parser's first pass, so a call before its
definition is judged the same way. A capture condition over a discarded
status is SB4025 at the assignment, as DD101's lookup forms have been since
journal 663. Earlier refusals of overlapping spellings (SB4016, SB4019,
SB4024, SB4025 with SB4076, SB4037, SB4053) keep their codes. `- a &`, a
redirected `- a 2>f` statement and a partially suppressed pipeline stay
legal. ~~An assignment head's `-` still covers its whole list
(`- x=$(cmd) || b`) until `reject-nonadjacent-suppression` makes it
command-local; `return - x=…` is SB4014 meanwhile.~~ An assignment head's
`-` is SB4076 since journal 753, `return - x=…` included, so no `-` covers
a list.

### No inert prefix on a value-intrinsic capture (DG, 2026-11-08)

DG rejected `-` on a captured value intrinsic that has no separate
status to discard:

```bash
str x=$(- toupper abc)    # rejected
str x=$(toupper abc)      # consume the string value
```

The capture consumes the intrinsic's value. If that is its only result,
`-` has nothing left to discard. This applies to string and integer value
intrinsics, including an otherwise valid use inside an argument or
interpolation. Neither wrapping the capture nor attaching redirects
creates another result channel; existing placement and redirect-syntax
restrictions remain.

This is a result-channel rule, not a test of whether particular arguments
make failure likely. DD101's bare `arg` and `getenv` forms have a real
lookup status in addition to the value. Consume it through a legal
capture-condition or discard it inside `$(- arg N)` / `$(- getenv NAME)`;
capturing the string alone is not handling. Unhandled bare lookups are compile
errors, independently of taint or an enclosing condition. Supplying a literal
default handles absence and makes either lookup value-only, so
`$(- arg N DEFAULT)` / `$(- getenv NAME DEFAULT)` have no status to discard.
All four forms remain tainted. The November 12/13 lookup revisions are
implemented in native and C (`require-getenv-status-handling`, journal 663).
An external command's status is likewise distinct from captured stdout.

DD135's `mkdtemp` also has a separate status, for creation rather than lookup
presence: it is implicitly checked unless legally handled or discarded.
`$(- mkdtemp)` consumes the value and discards that real status, retaining
empty text on handled creation failure. The constructor is implemented
(DD135); it does not make a prefix meaningful on a statusless intrinsic.

Under DD132, scalar `match`/`sub`/`gsub` also have a real second
result: a boolean beside the text. A text capture may explicitly discard
that boolean with `$(- sub ...)`, or consume it as a regex
capture-condition (DD88). This is not permission for an inert prefix
on `toupper`, `strlen` or another status-less producer. Substitution
sugar explicitly projects text and discards the boolean; assignment
and mutation themselves still have no result.

Nor does this ban ordinary explicit value discard: `- int_fn` discards
that call's integer, and `- wait` discards its returned pid (DD126).
Neither form simultaneously captures the value it discards.
The child outcome saved in `waitstatus` is not a status returned by `wait`.
No new statement-position meaning is granted to value-only intrinsics.

Ordinary operand and body failures retain the no-reach rule, apart from
DD136's explicit ERR-owned attempts. Heap exhaustion and
other fatal faults remain fatal under DD130; they do not supply a status
for this prefix to discard. Recoverable attached-redirect handling still
requires an otherwise legal handling form and does not change result kind.

**Implemented (journal 741):** a `-` on a capture whose builtin returns
only its value is SB4076 at the `-`, in every placement the capture may
take (errors.sh supval.36-supval.47). The classification follows result
channels in the canonical builtin tables, not a name list: bare lookups,
`mkdtemp` and the regex family keep their discard. ~~`getcwd` is held until
DG rules on its failure contract
(`bug-intrinsic-failure-is-fabricated-success`).~~ `getcwd` keeps its
discard too: DG gave its failure an operational status (DD130 rule 7,
journal 744).
Journal 590 records the ruling. Control-word/no-op prefixes and discarded
tests are tracked separately in `q-suppression-and-stage-residuals`;
the control-transfer ruling follows.

### No prefix on a control transfer (DG, 2026-11-08)

DG chose **reject** for source `-` on `return`, `exit`, `fail`, `break`
and `continue`. Drop the prefix, not the transfer:

```bash
- exit 3                 # rejected
exit 3                   # orderly termination with status 3
```

The rule covers bare and valued returns, return producers and compatible
forwarding, explicit/default exit or fail statuses, and counted loop
transfers wherever those forms are otherwise legal. It applies inside
named bodies~~, captures~~ and handlers as well as ordinary statement lists
(DD139 rejects every transfer in a capture).
Wrapping the transfer or attaching redirects does not make the prefix
legal; independent placement, typing and return-kind restrictions remain.

`return` may pass a result to the body's caller; it does not yield a
separate result to discard at the return statement. A prefix cannot turn
`exit`/`fail` into a resumable failure or cancel a loop transfer. Operand
failures retain their ordinary checks and fatal-fault behavior.

This does not reject discard at a non-void function's **call site**:
`- f` remains result-kind-legal when f returns a status or integer, even
though its body uses `return`. DD70 separately checks whether the
invocation is pointless. Ordinary return-producer handling, compatible
tail forwarding, constant results and DD128's terminal routing are unchanged.

DD130 still classifies recoverable file failures independently of syntax.
It permits discard only where the handling form is otherwise legal, so
an attached redirect is not an exception to this prefix rejection.
The no-op `:` is not a control transfer: DD70 preserves it as an
intentional no-op and retains the meaningful `- : >optional.log` file
operation. Arithmetic prefixes are separately rejected by DD31's
2026-11-08 result/context rule; discarded-test usefulness follows DD70.

**Implemented (journal 741):** `-` on any of the five transfers is SB4076
at the `-`, naming the transfer and why it has nothing to discard
(errors.sh dashxfer.1-dashxfer.9; termination.sh exfail.40/.41 replace
exfail.14/.17, which ran the prefixed forms). Q1's control-transfer cohort
in `q-suppression-and-stage-residuals` is settled. Its other forms follow
DD70 and the arithmetic ruling below; their enforcement remains queued
with their own owners. Journal 591 records the decision.

### Assignments and mutations have no result (DG, 2026-11-08)

DD31/DD71 require assignments and arithmetic mutations to produce no
result, not an always-successful status. Reject their source `-` prefixes.
An arithmetic comparison does produce a result and must be consumed in a
permitted context; a bare or suppressed arithmetic comparison is an
error. Bare arithmetic tests/calculations are likewise not statements.

A write cannot supply an operand value to another calculation, and
parentheses cannot give it a result. It establishes no fresh `$?` or
`$(status)` permission. Legal operand reads of an already available
status still obey the handling rules below. DD88/DD101 capture conditions
consume the captured operation's result, not the binding's.

This does not make operand failures unchecked or arithmetic faults
recoverable. It is independent of DD70's effect/use check and does not
retire discard for other eligible operations.

~~**Partial enforcement:**~~ **Enforced.** A write used as another
calculation's operand is
refused, and parentheses give a write no result (DD31; journal 729).
~~`q-arith-test-statement-status` still owns the rest of the arithmetic
contract, including the fresh status permission a write still leaves and
source `-` on arithmetic.~~ Journal 751 enforces the rest: a write leaves no
status, and source `-` on arithmetic is SB4014. ~~Ordinary assignment prefixes and the no-reach
repair retain their owner in `reject-nonadjacent-suppression`.~~ Journal 753
refuses ordinary assignment prefixes (SB4076), so no `-` reaches an
arithmetic operand. Journal 593 records the policy.

### Control-flow statements have no result (DG, 2026-11-09)

DD68 distinguishes statement and expression contexts: `if`, `while`,
`until` and `for` perform control flow but supply no value or status.
Their last condition/body command is not an implicit result. Reject
using such a result in a condition, through `!`, in a status return,
or to decide a logical-list continuation.

Use the actual consumer boundary (DD74), not a blanket ban on list
operands: an otherwise legal unconsumed final action remains a
statement (since DD143, a control transfer but not a compound).
Ordinary inner conditions still supply their own handling
status; no fresh status permission follows the compound's completion.
Body checks, explicit returns inside bodies, function-call results,
capture output and pipeline aggregates remain under their existing
contracts. This is not a new way to catch a body failure.

~~`q-compound-as-condition` owns pending enforcement.~~ DD143 enforces
it as SB4083 (journal 750). The earlier
compound-suppression ban is enforced (journal 741); a `-` cannot give a
statement a result. Journal 597.

## Explicit handling

Three patterns for a command that can fail:

| Pattern | Meaning |
|---------|---------|
| `cmd` | Implicit check — abort on nonzero |
| `- cmd` | Suppressed — don't care, `$?` unavailable |
| `cmd \|\| action` / `if cmd` / `while cmd` | Explicit handling — `$?` available where the failure is handled |

`$?` is scoped to the handling expression (`||` RHS, ~~`if`/`while`
body~~ an `else` body, an `elif` condition or an `until` body), not
available as a general-purpose variable in subsequent
statements. Furthermore, `$?` (or `$(status)`) is only valid as the
**first expression evaluated** in the handling branch — once another
command executes, the status is consumed and unavailable. This
prevents stale-status bugs where `$?` refers to something other
than the command that caused entry to the branch.

### Only a caught failure has a status (DG, 2026-12-30)

An unhandled failure aborts, so no failing status survives to be read
unless something caught it. DG drew the consequence: a status read makes
sense only in a branch entered because a failure was caught, or in ERR.
Rule 4 states it, and the first-expression rule still applies there.

```sash
/bin/false || echo "$?"           # 1: the right side of || handles the failure
if f { … } else { echo "$?" }     # f's own status
until f { echo "$?" }             # each failed attempt's status
if f { echo "$?" }                # SB5012: a success branch reads only 0
while f { echo "$?" }             # SB5012: success, and repeated
if [[ -n $x ]] { … } else { echo "$?" }  # SB5012: a test fails with no status of its own
/bin/true; echo "$?"              # SB5012: status does not carry to the next statement
```

A then body, `&&`'s right side, a loop or `for` body, an `if !` then body and
a dispatch arm are refused. A success leaves `0`, and `!` turns a failure into
a success. A builtin, a test, `read` or a lookup fails with a fixed or absent
status, so its failure carries nothing to read. Only a function call or an
external command reports a status of its own. In a pipeline or an `&&` chain,
every command that can fail must be one. A loop position runs again, so it
would read another attempt's status.

An `until` body runs because its condition failed. It reads that status
itself, not a negation's `0`: `until f` is not `while ! f`. Arithmetic
writes leave no status (DD#31). `x=$(- cmd)` gives the next position no
status either, because the capture's result was discarded.

Journal 751 implements the rule in `validate/status_flow.rs`, one walker
for SB5012 (status not available) and SB5094 (latch not available).

### Conditional-block shorthand (DG, 2026-11-09)

`cmd && { a; b }` is exactly `if cmd { a; b }`; the previously accepted
`cmd || { a; b }` is exactly ~~`if ! cmd { a; b }`~~
`if cmd { } else { a; b }` (DG, 2026-12-29). DD70 records the
grammar: these are `if` bodies, not general command groups.

The command's result selects the body once, and a skipped body does
nothing. Normal condition/result-kind rules apply to that command;
handling its result does not reach into its operands or a called body.
Every executed body statement keeps its ordinary checks, including the
last one. The shorthand must not catch a bare body command's failure.

Bindings, taint flow, `return`, `break` and `continue` behave exactly as
in the corresponding `if`, with no new function or process boundary.
`$?`, `$(status)` and the DD126 latches follow that same `if` flow,
~~including negation's status transformation in the `||` spelling~~ so
the `||` block, an `else` body, reads the command's own failing status.
There is no special raw-status exception for a braced failure block, nor
new permission after the construct.

~~**Enforcement pending:** `retire-command-groups` owns both shorthands
and removal of general source groups (journal 596).~~ Both shorthands and
the removal of general source groups are implemented (journal 749). DD68's
subsequent no-result ruling applies to these `if` shorthands too;
consuming the construct's own result is rejected. ~~That enforcement
remains in `q-compound-as-condition` (journal 597).~~ It is SB4083
(DD143, journal 750; ruling in journal 597).

### Evaluation order (DG, 2026-11-06)

DD86 now requires left-to-right evaluation of words and their component
expressions. A later capture cannot run ahead of an earlier `$?` read:
`cmd || echo "[$?]" "$(f)"` reads the status that entered the branch before
calling `f`. Reversing the arguments makes `$?` no longer the first
expression, so it is SB5012, not permission to read the capture's status.

This ruling is accepted but its enforcement remains pending in
`q-capture-hoisting-order` (journal 580). ~~Capture entry state is separately
settled below: evaluation order does not grant a body its caller's status.~~
DD139 settles capture entry: a capture is not a body, and its operands read
the surrounding status.

### Capture bodies do not inherit status (DG, 2026-11-07)

**Superseded by [DD139](DD139-capture-single-producer.md) rule 4
(2026-12-13), accepted by DG with rule 4's adjacency kept.** The example
below was never enforced; it prints `3` today and stays legal: the operand
`$?` is the first expression evaluated in the handling branch. A capture's
`$?` anywhere a direct `$?` would be refused is refused too (SB5012).

~~DG chose **no inheritance**. An anonymous capture body starts with status
unavailable, like a named function body. It cannot read the caller's `$?`,
even when the capture is the first expression of an outer handling branch.
Only the body's own flow can make a status read legal under this DD.~~

<del>

```sash
/bin/sh -c "exit 3" || echo "$(echo "$?")"  # required: SB5012
```

</del>

~~The boundary applies at every nested executable capture body, whether it
appears in an assignment, argument or interpolation. Redirects and outer
conditions or suppression do not grant entry permission. A handling branch
established inside the body still receives its own status normally.~~

~~When the caller's status is needed, read it at a legal outer handling
position into an ordinary binding, then use that binding inside the
capture. DD86's lexical access and global effects are unchanged. Fresh
availability is not a fabricated zero result or subshell-style state
isolation.~~ A function called by a capture still starts with status
unavailable; pass the status as an argument when it needs one.

The direct value intrinsic `$(status)` is a read in its surrounding
context, not an anonymous executable body: `/bin/false || echo "$(status)"`
still reads that failure's status. `$?` and the arithmetic spelling of
`status` obey the same availability rule. ~~Putting any spelling inside an
executable body cannot bypass its fresh entry state.~~

~~DD126's fresh-function-context rule for `$!`/`$(getcpid)` and
`$(waitstatus)` applies to anonymous bodies too. The body's own spawn/reap
operations can establish fresh latches; a caller's latch cannot be borrowed.~~
Direct intrinsic value reads retain their surrounding context.

~~**Accepted, implementation pending** in
`bug-sb5012-sb5094-nested-body-flow` (journal 586).~~ That task keeps its
reader-body and `-`-wrapped compound rows; its capture rows become DD139
refusals. It also owns the
existing errors caused by checking a body's internal reads against its
enclosing statement. This ruling does not change function result kinds,
capture-condition legality or the rejection of anonymous status returns.

### Attached redirects follow arguments (DG, 2026-11-07)

DD86 requires arguments to be evaluated before the command's attached
redirects, in standalone commands and pipeline stages alike. Targets are
then evaluated and redirects applied in redirect order, before the command
body runs. Stage arguments remain in the child (DD122).

An outer condition or `-` still does not handle failures inside argument
captures or value calls. A recoverable redirect failure skips the command,
not the argument effects that already happened; DD130's failure classes
and restoration requirements remain. ~~Enforcement of the timing rule is
pending in `q-stage-capture-redirect-order` (journal 585).~~ Enforced since
journal 758 (`q-stage-capture-redirect-order`).

<del>

## `local` declarations

`local x=$(cmd)` — the capture's exit check fires regardless of
`local`. sash does not swallow exit codes in declaration context.
This is an explicit departure from bash, where `local` is the
command and its success masks the substitution's failure.

</del>

DD86 retires `local`; declaration initializers retain their ordinary operand
checks without a keyword-specific exception.

## Command substitution

`x=$(cmd)` — implicit check fires on cmd's exit status. If cmd
fails, the program aborts. `x` is never assigned.

`x=$(- cmd)` — suppressed. cmd runs, output captured, exit status
discarded. `x` gets whatever output cmd produced before it exited.

`x=$(cmd) || x=default` — explicit handling. If cmd fails, the
`||` branch executes.

### A `-` discards one status (2026-10-30; replaces the 2026-10-20 correction)

A `-` discards the status of the one command or call it prefixes, and
nothing else. It does not reach into a user function's body ~~or an
anonymous `$( … )` body~~, and it does not reach a capture or an `-> int`
call among the operands. Each of those is checked where it runs, as it
would be without the `-`. DG ruled this on 2026-10-29
(`notes/tasks/q-suppression-on-user-functions.md` Q1 and Q4), and F6
landed it (addendum 2026-10-30, "a `-` does not reach").

Suppression does not change the produced value or its type: ~~a captured
`-> int` function still yields its integer return (DD#58), and a string
function still yields stdout. Sole value intrinsics retain their value
position.~~ The kind rules above reject consuming and discarding the same
integer, and reject status-less intrinsic prefixes. Structural arity checks,
taint and status availability remain in
force; this is not a validation bypass.

(The 2026-10-20 correction said the opposite: the prefix covered argument
evaluation and the called body, and `return $(- self …)` suppressed every
later iteration of the tail loop. Journal 530 built that. Journal 547
retired the tail-loop half (SB4076), and journal 548 the rest.)

## Pipelines

An int-valued function is not a status producer and cannot be called
directly as a stage, including with `-` (SB4030, DD#58). Suppression does
not make an ill-typed stage legal. This type boundary was settled by DG
on 2026-11-05 and implemented in journal 577
(`q-int-function-pipeline-status`). The rules below apply to legal stages.

Capturing a pipeline's output does not narrow its otherwise-legal stage
eligibility (DG, 2026-11-12). A user function behaving as a filter remains
legal whether or not the pipeline's output is captured. In a capture-condition
the consumed result is the pipeline aggregate, not a direct function
capture's result. DD88's direct `if text=$(f)` exclusion ~~and the ban on
anonymous status returns remain~~ remains, and DD139 rejects `return` in a
capture outright. No filter or purity annotation is introduced;
existing writer, taint, no-reach and fatal-failure rules are unchanged.

Pipefail always on (DD#20). Implicit check fires on the pipeline's
aggregate status. Per-segment suppression with `-`:

```
- cmd1 | cmd2       # cmd1 failure suppressed, cmd2 checked
cmd1 | - cmd2       # cmd1 checked, cmd2 failure suppressed
- cmd1 | - cmd2     # both suppressed
```

In unchecked statement position:
If any unsuppressed segment fails, the program aborts. SIGPIPE is
the programmer's responsibility — use `- cmd` on the producing
side or choose tools that don't trigger it (`sed -n 1p` over
`head -1`).

Per-segment `!` negation is the companion operator (DD#70 addendum
2026-08-31): `cmd1 | ! cmd2` inverts the **terminal** segment's status
(0↔nonzero) before it joins the worst-of below. Only the terminal segment
may be negated (a non-terminal `!` is SB4040); `-` and `!` don't combine on
one segment (SB4019).

### Aggregate is context-independent; position decides the consequence (2026-07-24)

The pipeline's truth value is **one** definition everywhere: the worst
exit status over its **non-suppressed** segments (pipefail). *Position*
decides only the consequence, never the aggregate:

- **statement position** — a nonzero aggregate aborts (routes to ERR).
- **condition position** (`if` / `while` / `until` test, ~~operand of `!`~~) —
  the aggregate is the truth value; it does not abort.

The pipeline grammar below excludes whole-pipeline `!`; terminal-stage
negation is a separate operation.

The 2026-11-08 consumer rule requires a nonempty set of unsuppressed
stages when that aggregate is consumed. An all-suppressed pipeline is
still a legal statement, but not a condition or status return producer.
This changes which forms are admitted, not the aggregation of legal
partially suppressed pipelines.

So `if /bin/false | /bin/true; then …` takes the **else** branch — a
first-segment failure counts, exactly like bash `set -o pipefail`. A
`-` on **any** segment (first, middle, or last) excludes only that
segment's status from the aggregate; the segment still **runs** (it is a
real pipe stage — `echo x | - grep y` runs grep, it is not dropped).

This corrects a prior implementation bug where a pipeline in a non-abort
context silently ignored its **first** segment (an undocumented
`i == 0 && !checked` skip that conflated leading-`-` suppression with
condition context), and where a non-first `-` dropped the stage entirely.

### Parent-reader pipelines stream before checking (2026-10-18, DG)

DD#122's parent reader consumes concurrently with its producers. Only after
the consumer completes or leaves its scope does it close the read end, reap
the producers and evaluate their aggregate. Waiting before consuming can
deadlock on pipe capacity; it is not required by the error model.

Consumer effects before a producer's eventual failure remain visible. Early
completion may cause producer SIGPIPE, handled by the same suppression and
pipefail rules above. Successful cleanup preserves a nonlocal return or loop
transfer's existing status; checked producer failure still follows the normal
abort path. Abort/explicit exit closes all outstanding readers before reaping
and retains its triggering status for the selected handler. No forced kills
or termination timeouts.

An authored `$(wait)` can reap a pending producer; the owning reader retains
that status for its aggregate instead of attempting a second wait and reporting
a spurious 127. The public wait pid/status result is unchanged.

### Pipeline construction failure (2026-10-17, DG)

If pipe creation or a later fork fails, stop constructing the pipeline,
close its pipes, and wait for the stages already started. Do not send
SIGKILL or otherwise force their termination: as DG put it, "we can't know
the harm a SIGKILL could cause - close and wait". Waiting may take as long
as those stages need; that is deliberate, not a reason to add a kill timeout.
DD130 determines the failure's class before any catching or suppression
decision. Fork failure is fatal; other construction failures must be
classified by their actual cause. A fatal construction failure cannot
become a false condition or a suppressed success after cleanup.

Both backends check allocation/fork results before consuming pipe outputs or
recording a pid. A failed capturing pipeline skips its reader/loop entirely;
construction failure is not EOF and must not clear or overwrite the consumer's
target. Child fd wiring or redirect failure prevents that stage's body from
running.

A single external `$(command)` uses the same checked pipeline construction.
Uncaught recoverable failure enters ERR; a caught recoverable failure keeps
the capture's actual output/status contract, including empty output when
the command never ran. `$(- command)` may discard that recoverable result,
not a fatal construction fault. Failed setup never executes the command.
The capture drains its private pipe before waiting and does not replace an
enclosing lastpipe reader. The lifecycle machinery is implemented; the
DD130 failure-class routing remains pending.

### `&&` / `||` / `!` do not take a pipeline operand

A pipeline may be an **entire** condition (`if a | b; then …`, `while a | b`),
but it may **never** be combined inline with `&&`, `||`, or `!`:

- `a | b && c` / `a | b || c` — **SB4023**.
- `! a | b` — **SB4040** (DG 2026-08-19).

The reason is **reviewability, not semantics**. bash's precedence resolves all
of these unambiguously (`|` binds tighter than `!` and `&&`/`||`), so the exit
status is well-defined. But **sash is meant to be easier to review than bash**:
a non-expert reviewer shouldn't have to know operator-vs-pipe precedence to see
what `&&` tests or how far `!` reaches. So sash rejects the inline forms and
requires the explicit shape:

```
if a | b; then c; fi                  # instead of  a | b && c
if a | b; then :; else c; fi          # instead of  a | b || c
f() { if a | b; then return 0; fi; return 1 }   # instead of  ! a | b
if ! f; then …                        #   (wrap the pipeline in a predicate fn)
```

A pipeline as the **consequent** (`cmd && a | b`), a trailing redirect
(`a | b > f`), and a background pipeline (`a | b &`) remain legal — only the
inline `pipeline &&/||/!` combinations are rejected. `!` on a single unit (one
command, `[[ ]]`, `(( ))`) is fine, and binds only that unit — `! X && Y` is
`(!X) && Y` (DD#70).

## Background processes (`cmd &`)

**Direct command identity (DG, 2026-11-08).** A background job consisting
of one external command execs that command directly in the background
child. There is no implicit sash wrapper that forks a second process,
waits for it and reports its failure. Arguments and attached redirects do
not require such a wrapper.

`$(getcpid)` / `$!` names the command's process. A signal addressed to
that pid reaches the command itself, not an intermediate sash process.
This is a process pid, not a process-group or descendant-tree handle;
the command's own signal behavior still applies.

After a successful exec, no sash wrapper remains to print
`command failed (exit N)` when the command later exits nonzero. Its own
stderr is unaffected. The parent can still reap its actual outcome
through `wait` and `$(waitstatus)`, without an automatic diagnostic,
parent abort or ERR dispatch merely because the child failed.
DG chose simpler signalling over the automatic completion diagnostic.

An explicit user function retains the checked-wrapper option:

```sh
fn job {
    /path/to/command arg
}
job &
```

Here the background child runs the function, and its ordinary command
check still reports a failure. `$!` names that function's process; the
parent reaps its outcome. Signalling that wrapper can leave its external
command running. This is now an explicit choice, not a hidden process
added to every external job. Do not elide the function boundary merely
because its inlined body contains only one external command.

This ruling changes single-external-command jobs, not the execution of
background functions, builtins, pipelines or multi-command lists. It adds
no process-tree signalling, parent-side failure reporter or automatic
wait. An otherwise legal `- cmd &` also uses the direct child and does
not reintroduce a wrapper. Result-kind, operand/body and redirect rules
remain.

**No redundant job prefix (DG, 2026-11-09).** Reject `exec cmd &` when
the job consists of that one external command. The direct-exec default
already supplies the same process identity; write `cmd &`. Arguments,
attached redirects and an additional mark do not justify retaining the
redundant `exec`. The diagnostic should point at it and say to drop
`exec`, not `&`: making a foreground replacement would change the program.

This is a rule about the direct job form, wherever it appears. It is not
a blanket ban on `exec` in forked code. An otherwise legal `exec` inside
a user function or multi-command body can still replace that body's
process meaningfully. For example, `fn replace { exec /path/to/command }`
followed by `replace &` keeps that explicit replacement, whereas
`fn launch { exec /path/to/command & }` contains a redundant direct job
and is rejected. Ordinary foreground `exec` and the existing fd-only
rules remain; pipeline-stage `exec` is still rejected.

A failed fork is fatal in the parent (DD130), not a child's returned status.
If exec itself fails, the child still reports the exec errno and exits
127; removing the wrapper removes the extra status-abort line, not that
startup diagnostic. Other pre-exec failures retain their existing
operation-specific rules and DD130 classification. The parent observes
an actual child's completion under the existing process-status rules.
A successfully forked background process runs independently and
can outlive the sash program. `wait` is optional.

~~**Implementation pending:** `background-external-direct-exec` owns this
process-model change and its redundant-prefix refusal. They must land
together: do not remove the current direct-PID spelling while ordinary
jobs still have wrappers. The compiler still has the behavior recorded
by the historical Q2 probes in `q-suppression-and-stage-residuals`.
Journals 594 and 595 record the accepted policy, not an implementation.~~
**Implemented together (journal 757, 2027-01-01).** A job that is one
external command, `-`-marked or redirected, is exec'd by the job's child
itself. The parser refuses `exec` heading a whole job with SB4086, pointing
at the `exec` and advising `cmd &`. It cannot classify names, so `exec echo
hi &` and `exec f &` are refused as well. A list's `exec` (`a && exec cmd &`)
and an `exec` inside a function job still replace their child. Being a parse
error, SB4086 pre-empts SB5118 and SB5119 on the same job.

**Amended by DD#126 (2026-10-09).** `wait` no longer returns a status and is
no longer subject to the implicit check: it is an int intrinsic yielding the
reaped **pid**, or `-1` on `ECHILD`, and it never aborts. The reaped child's
exit is read through `$(waitstatus)`. A bare `wait` statement is SB4016 — the
unconsumed-value rule, not the implicit-check rule.

## User-defined functions

Each function name has one source definition (DD#86; DG, 2026-11-06).
A repeated definition is an error regardless of body, signature, result
kind or use. The early SB5109 guard implements duplicate rejection
(journal 681).

### Return kinds (DG, 2026-11-06)

Return kind is independent of the numeric value returned:

| Kind | Normal returns |
|---|---|
| Void | Bare `return`, fall-through, or forwarding a void callee |
| Status | An explicit status on every returning path |
| Integer (`-> int`) | An explicit integer on every returning path |

Bare `return` supplies no result; it is not shorthand for `return 0`.
Status and integer functions may neither use a bare return nor fall off
the end on a returning path. Mixed result kinds are errors, regardless of
whether a caller uses the function as a predicate or discards its answer.
Paths that terminate the process are not returning paths.

Compatible `return g` forwarding remains legal and preserves g's result
kind, including through a redirect. A self-tail call is a loop edge, not
an exit that supplies zero. No implicit void/status/integer conversion is
introduced by forwarding.

**Constant results are legal.** There is no same-result check, and the
int-only "returns 0" ceremony rule (SB4017) is retired. In an unannotated
function, `return 0` produces a status; in an `-> int` function it produces
an integer. Neither means void, even when it is the only result.

Implemented together in journal 577 (`enforce-function-return-kinds` and
`retire-return-ceremony-check`). Journal 574 records DG's ruling.

### Void functions

Bare returns, fall-through and compatible void forwarding supply no result.
Bare call at the call site is fine; an in-process `-` has nothing to discard.

### Non-void functions

A status or integer result makes a function non-void. Call sites must
consume or explicitly discard that result:

- `if myfunc` / `myfunc || handle` — handling a status, not an integer
- `if text=$(myfunc)` — capturing stdout and handling the predicate's status
  (DD88; accepted 2026-11-12, implementation pending)
- value capture or arithmetic composition — consuming an integer
- `- myfunc` — discarding the function's own answer
- bare `myfunc` — **compile error** (unhandled non-void return)

These call-site obligations do not disappear for a constant result.
`-` still does not reach into the body or repair a type mismatch.
Meeting the result-handling obligation is necessary, not sufficient:
DD70 also rejects an invocation known to do nothing beyond producing an
ignored result. That does not restrict constant-returning definitions or
calls whose results are used.

DD88's named-predicate capture form applies in every existing capture-condition
context, including otherwise-legal redirects. It invokes the function once,
retains this attempt's output on a false return and preserves same-process
effects and taint. The body remains independently checked.
[`predicate-capture-conditions`](../tasks/predicate-capture-conditions.md)
owns implementation. ~~This is not `getenv`'s exception to mandatory
handling.~~ DD101 now requires explicit handling or discard for bare lookup
status too; defaulted lookups instead return only a value. That lookup
contract is implemented separately (`require-getenv-status-handling`,
journal 663); named-predicate captures are implemented and accepted on main
with DD136, without completing the separate file-read extension.

### Anonymous capture returns (DG, 2026-11-06)

**Superseded by [DD139](DD139-capture-single-producer.md) (2026-12-13).**
A capture holds one producer, so `return` of any kind is rejected there,
together with every other statement.

~~An anonymous `$( ... )` body may not explicitly return a status. Reject
`return 3`, `return 0`, `return $?` and status-producing forwarding such as
`return status_f`, a command, test, pipeline or list producer. Redirects
and nesting inside the body's control flow do not change that result kind.
The status must not be silently dropped, converted into the captured value,
or given an implicit failure check in place of the required rejection.~~

~~Bare `return`, fall-through and compatible void forwarding remain legal:
they supply no result. This is a result-kind restriction, not a ban on the
`return` keyword or on constant results. Process termination is not a return.~~

If a body needs to return a status, give it a name. Its ordinary call sites
must handle or discard that status; `$(- status_f)` captures its stdout and
explicitly discards its returned status. ~~A named function called from an
anonymous body keeps its own return contract. A `-` on the first statement
inside a capture discards only that statement's result, not the body's return.~~

No anonymous-result handling syntax is added. Direct integer captures
(DD#58), ordinary command/pipeline captures and DD#88/DD#101's existing
capture-conditions are unchanged; ~~user-function and multi-statement
capture-conditions remain excluded.~~ DD88 now accepts named-predicate
capture-conditions; ~~anonymous multi-statement bodies remain excluded.~~
DD139 rejects anonymous multi-statement bodies outright.

~~**Accepted, implementation pending** in
`reject-anonymous-capture-status-returns` (journal 584).~~ That task is
superseded by `enforce-capture-single-producer`, which implemented the DD139
refusal (journal 716). `q-status-function-ceremony` is closed as a policy question, not as a fix.

### Process replacement inside captures (DG, 2026-11-08)

DD86 rejects source-level `exec PROGRAM ...` inside a stdout-capture body,
directly or through called functions; under DD139 that means `$(f)` and its
callees. Suppression or a handling context
cannot make that operation legal. Ordinary external-command captures remain
legal under their existing rules, as does fd-only `exec >file` inside a
called function. ~~Fd-only `exec` directly in a capture~~ DD139 rejects a
capture headed by `exec` unless it names a user function.

This is a source restriction, not a new failure class or a change to
DD128's `exit`/`fail` routing. ~~Enforcement remains pending in
`q-exec-in-capture` (journal 587).~~ `q-exec-in-capture` enforces it as
SB5118 (journal 755); journal 587 records the decision. DG restated it on
2027-01-01 as reachability from a capture, and extended it to integer
functions and their callees (DD58 rule 10). DG allowed `exec PROGRAM` in
`$(exec f)`'s forked child on 2026-12-13 (DD139 rule 7, ~~owned by~~ delivered
by `capture-exec-fork` in journal 725, cap.86): there the parent collects
the output.

### Bare call of int-typed function

Compile error. Capture the integer, use it in arithmetic, or explicitly
discard it with `-`. A bare call silently discards the value; using the
function directly as a predicate or pipeline stage is a type error.

An integer-function capture consumes only the returned integer, including
through redirects (DD#58; DG, 2026-11-06). `$(- f)` and `$(- f 2>&1)` are
both SB4076: redirecting I/O does not make the already-consumed integer
available to discard. Stdout remains a legal side effect. A non-integer
wrapper can discard the integer with a statement `- f` and expose stdout
through its own capture. Redirect-preserving enforcement is pending in
`bug-int-capture-redirect-switches-kind`.

### `return $?`

Valid only in handling position: `cmd || return $?`. Propagates
the failure to the caller, making the function non-void, which
requires explicit handling at every call site.

`- cmd; return $?` is a compile error — `$?` is unavailable
after `-`.

## Comparison with bash `set -e`

Bash `set -e` has known blind spots:

- Functions called from `if` lose errexit for their entire body
- `local x=$(cmd)` swallows exit codes
- `(( 0 ))` kills the script
- Subshells inherit errexit inconsistently

sash has none of these. Checks are inserted per-operation by the
compiler. Condition position is recognized syntactically. ~~`local`
doesn't swallow.~~ Arithmetic mutations produce no result; arithmetic
comparisons supply a condition result, not an implicit failure check.
Bare `(( 0 ))` is rejected by DD31, not a way to set a failing status.
~~The remaining arithmetic enforcement is tracked in
`q-arith-test-statement-status`.~~ Journal 751 implements the rest.

## Compound-condition catch + list/body abort (2026-08-19, DG)

Externalizing `true`/`false` unmasked a pre-existing bug and two design
questions; DG resolved them:

- **`&&`/`||` operands in a condition are CAUGHT.** `if a && b` / `while
  a || b` treat the whole `&&`/`||` aggregate as the condition — every
  operand's failure is caught, never aborted. Previously only the operand
  whose block terminated the condition's `Branch` was unchecked (the left of
  each `&&`/`||`, via the short-circuit block); the **right** operand sat in a
  `Goto`-terminated block and aborted. Fix: in `transform/statements.rs::
  lower_list_stmt`, when the List is in a *caught* position (`in_condition >
  0` — a condition, or the left of an enclosing `&&`/`||`), uncheck the right
  operand's terminal command too.

- ~~**`if a; b` is `a; if b`** (DG). A `;` list's non-final member is a **bare
  command** whose status is discarded → it **aborts** (bare-command-uncaught).
  Only `&&`/`||` operands (logical parts of one boolean) are caught; a `;`
  sequence is not. So `if a; b` runs `a` (aborts on failure), then `if b`.~~
  A condition holds one producer (DD143): `if a; b` is SB4083, written
  `a; if b`, where `a` is a statement with its ordinary check.

- **A failing FINAL command in an if/else BODY aborts** (DG). Its status is
  discarded, exactly like a top-level `false` — bare-command-uncaught. The old
  `bc.e1`/`bc.e2` rc-0 expectation was a non-aborting-builtin artifact.

Coupled fix: the `||` arm reset `$?=0` after the right side ("the list
succeeded") — correct for a top-level guard (`a || fallback`), but wrong in a
condition, where `if false || false` must take the else. The reset is now
skipped in a caught position (the aggregate's real status is the condition
value). native+c; janet emits conditions from the AST (pre-existing
control-flow gap, `cf-backend-gaps-brace-surfaced` — brace.sh is native-only).
spec brace.sh bc.a6b/a7/a8/a9/e1/e2, errors.sh cc.1-4. Journal 153.

## Addendum (2026-10-26): the condition is the last status-setting instruction

A condition catches the status of its operand and nothing else. Three scans
decided which instruction that was: the transform's, which clears the
operand's abort, and one in each backend, which marks the operand's redirect
open(2) failure as caught (DD#70). Each listed the instructions it recognised
and passed over the rest. A `[[ … ]]`, a `readline` or `read`, a `match`, an
`attest … in`, the dispatch form or a `return [[ … ]]` in condition position
was therefore skipped, and the scan settled on whatever command came before
it. That command's failure, and its redirect failure, went unchecked.

The operand is now the **last instruction in the condition's block that sets
the status** the block's `Branch` or `Loop` reads. `ssa::condition_operand_index`
is the one definition. The transform clears the abort of that instruction
only~~, and both backends treat that instruction's redirect alone as caught
(`ssa::condition_inst_index`)~~. Since journal 758 no backend scans for it:
a redirect is a scope the transform builds, which records condition
position on itself and on the command it brackets. The operand's
classifier, `ssa::sets_condition_status`, is total over `SsaInst`.

Behaviour that changes, all of it previously silent:

- A command or a redirect failure **before** such a condition aborts, as it
  would before any other statement. That includes the non-final member of
  `if a; [[ … ]]`, which this DD already treats as `a; if [[ … ]]`.
- A failed capture **inside** a `[[ … ]]` operand aborts: the capture is an
  argument of the test, not the condition. A function capture there already
  aborted. An external capture can only reach a test operand under
  `--no-taint`, where `while [[ $(cmd) … ]]` used to loop on `cmd`'s failure.
- `cmd > /bad; if [[ … ]]` no longer "catches" `cmd`'s failed open.

Unchanged, and pinned now because no other spec reaches those arms of the
classifier: a pipeline as the condition, and a redirected function call.
The inlined call ends the caller's block in a `Branch` on the redirect,
whose operand is the redirect scope. Both already kept the abort of the
command before them.

A `$?` assignment (`return N`, DD#74) sets the status too. No program can
tell that arm from its opposite, because each producer ends its block in a
`Goto` or `Return`, or opens a fresh block in which nothing before the
assignment sets the status; a unit test in `ssa.rs` pins it instead. A reader's
`PipelineFinish` is also counted, but cannot reach the scan. Reader cleanup,
which runs before the scan and is its only producer, never leaves one in a
block that ends in a `Branch` or `Loop`: on such an edge it adds a bridging
`Goto` block (`notes/tasks/q-condition-classifier-pipelinefinish.md`).

Ported from the batch-531 reference branch (finding B85), as-is. Specs:
errors.sh 55.89-55.106. Journal 536.

For Bash conversion, DG selected a `# CHECK:` review hint for captures in
conditional test operands on 2026-11-10 (DD#57; journal 609), not an
automatic `$(- ...)` rewrite. The compiler rule above stays unchanged.
Converter implementation is queued in `q-convert-capture-in-condition-operand`.

## Addendum (2026-10-26, DG): what may run under `&`, and where `-` reaches

DG: *"I don't see reserved words being meaningful within a pipeline or in
combination with &."* A background job runs in a forked child, and it has no
status until it is reaped (DD#126). Both facts give SB4024, raised at parse
time, so it comes before anything a later pass would say about the statement.

**What a job may run.** A statement whose effect lands on the process that runs
it would act on the child and be lost.
- Compounds (DG's reserved words). `if … &` and `{ … } &` were already
  SB4024; they now are too when ~~a `!` or~~ a list hides them (~~`! { … } &`,
  `a && ! { … } &`~~ `a && if … &`). A `!` can no longer hide one: `! { … }`
  is SB4082 (journal 749), and `!` on an `if` or loop is SB4083, refused
  before the `&` (DD143, journal 750).
- `return`, `break`, `continue`, `exit` (decide-and-report: DG's "reserved
  words" read as including the control words). `return N &` returned into the
  caller's code in the child, `break &`/`continue &` ran the rest of the loop
  and program in each child (batch-531 B11), and `exit N &` exited only the
  child.
- The rest of the class (decide-and-report): an assignment or typed
  declaration, an arithmetic write `(( n = 1 ))`, `cd`, an `exec` with no
  command, and `attest`, `argv`, `read`, `readline`, `keys`, `match`,
  `matchall`, `close`, `unset`, `signal`, `wait`. Most compiled and lost the
  effect with the child; the others drew an unrelated code (a declaration
  SB4014, B28; a bare `wait &` SB4016; `match`/`matchall` SB4018; `keys m ks &`
  a false SB5050 on `m`). Three miscompiled. After `attest x … &` the parent's
  read of `x` compiled as attested (C printed the unattested value, native an
  empty one). After `argv ar &` or `read ar &` the parent read a collection
  nothing had filled (batch-531 B13): the native binary segfaulted and the C
  one printed a garbage length. The classifier is
  `ssa::BuiltinCmd::acts_on_its_process`, shared with the stage gate (DD#122
  addendum 2026-10-26).
- Still legal: `cmd &`; `a | b &` (§Pipelines above; it drew a false SB4022,
  B23); and `a && - b &`. The accepted 2026-11-08 rule in
  §Background processes makes a single external job exec directly, with
  `$!` naming its command. The old implicit wrapper and its automatic
  failure diagnostic are ~~being~~ retired (journal 757); an explicit
  function can retain them. DG's 2026-11-09 follow-up rejects redundant
  direct `exec cmd &` (SB4086); write `cmd &`. This does not ban an
  otherwise legal `exec` inside a function or multi-command body. A
  pipeline stage's child already becomes its command, and the parent
  checks it, so `exec` there changes nothing and `a | exec b` remains
  SB4022.

**Who may read its status.** A job as a condition's last statement, or as a
return producer, is SB4024: the consumer would act on a status the job never
produced. `if /bin/false & { … }` took the branch (B26), and
`return /bin/true &` made `if f` true (n4). A terminal `!` in a job inverts a
status nobody reads: `a | ! b &` is SB4018 (DD#70 addendum 2026-10-26).

**Where `-` reaches.** ~~At a statement's head `-` takes the whole statement,
a trailing `&` included (DD#126).~~ The command-adjacency ruling above
supersedes whole-list reach. What follows the `&` is a new statement, as
it is without the `-`: `- a & && b`, `- a & || b`, `- a & | b`, `- a & >f` and
`- a & &` are SB4014, as `a & && b` is. The parser folded the statement a
second time and joined what followed the `&` to the job: three of them
compiled (`- a & && b` ran `b`, and `- a & &` ran the job inside a second
job), and `| b` and `>f` reached an ICE. As a list operand or a pipeline stage
`-` takes that operand alone. It used to take the rest of the statement, so
`a && - b || c` slipped past SB4053 (DD#95; B24), and `a && - b &`
backgrounded `b` alone: in `cd /tmp && - /bin/true &` the `cd` ran in the
parent. The job is now the whole list, as in `a && b &`, so that `cd` is
SB4024. The check looks through the `-` as well: `a && - cd /tmp &`, an
assignment or `(( n = 1 ))` behind `-`, and a suppressed final reader
(`a | - readline y &`, `a | - read ar &`) are SB4024. The first three compiled
and lost their effect with the child; the readers drew the compound-stage
SB4022. `-` prefixes a command: on `attest`, a declaration, `fn`/`function`
or either handler declaration it is SB4014 at the `-`. These drew SB5011
"command '-' not found" or an unrelated SB4014. ~~`- until` now parses like
`- while`.~~ Current resultless-compound rules reject those prefixes
(SB4014, journal 741).

**Background failure ownership.** Under the accepted direct-exec rule,
an exec failure is reported by the child as an errno diagnostic followed
by exit 127; there is no implicit wrapper to add `command failed (exit 127)`.
The parent obtains the outcome by reaping through DD#126's latch, not by
an implicit check. A successfully exec'd command's later nonzero exit
likewise produces no sash completion diagnostic. An explicit function
wrapper retains its ordinary body checks. The old unmarked job's extra
status line is historical implementation behavior, retained in Q2's
evidence; ~~until `background-external-direct-exec` lands~~ journal 757
removed it. F2
(2026-10-28, batch-531 B20, journal 539) implemented background fork failure
~~as `fork: error N`, status 1, abort unless checked or suppressed, with `$!`
set to -1.~~ DD130 now requires a fatal path instead, so no handling branch
continues after the failed fork. That change remains in
`bug-fork-failure-reporting-by-form`. DD128's main-process-only handlers
and once-only fatal dispatch remain; END's old silent exception is gone
(historical row e1).

Specs: errors.sh 55.107-55.144, 71.4, bng.18, ~~bng.25~~ (retired by
journal 741; bng.26 pins the refusal), ~~csfx.4-csfx.8~~ (retired by
journal 750; slot.5 and slot.6 pin the `!` refusal); pipe_functions.sh
pf.52. Journal 537.

## Addendum (2026-10-29, batch-531 port F5): a body called from a condition is checked

The set -e comparison counts "functions called from `if` lose errexit for
their entire body" among bash's blind spots, and says sash has none of
them. DD86 says the condition context stops at a body. The transform
disagreed: `in_condition` stayed raised while an inlined body was lowered.
So a function called as an `if` or `while` condition, under `!`, as the
left operand of `||`, as an `-> int` call in an arithmetic condition, or as
`$(h)` inside `[[ ]]` ran its whole body unchecked, and its failures were
swallowed (B83). An anonymous `$( … )` body in a condition command's
arguments leaked the same way (B83b; DD139 now rejects such bodies).

Every function ~~and capture~~ body is now lowered outside the condition
context. An unhandled failure inside it aborts, as it would at top level.
The call's own status is still the condition's. When the body runs as a
forked pipeline stage (`if a | h`), the abort ends that child, with its own
report, and the condition consumes the child's failure.

Suppression is not part of this change. ~~Whether `-` should apply to a user
function at all is `q-suppression-on-user-functions` (DG, 2026-10-28).~~
The following F6 rulings settle command-local result discard.

Specs `errors.sh` 55.76-55.87; journal 542.

## Addendum (2026-10-30, batch-531 port F6): a non-void function's answer is handled or discarded

This records the F6 implementation of the 2026-10-29 and 2026-10-30 rulings
in `q-suppression-on-user-functions` (Q3, and Q2 for in-process calls), and
batch-531 B15. The contract is kept current below; the 2026-11-06 return-kind
and ceremony changes are implemented in journal 577, as stated under
User-defined functions.

**Three classes.** A function returns an int (`-> int`), a status, or
nothing (void), under the kind-based contract above. Journal 577 replaces
F6's numeric/bare-zero classification with that contract. A forwarded result
keeps its kind; `return g >file` does not turn a void g into a status
producer. Incompatible forwarding, including int-to-status, is a type
error, enforced by `enforce-function-return-kinds`.

**One definition per name.** DG's 2026-11-06 ruling replaces F6's
definition-in-force behavior: duplicate source definitions are rejected,
including same-kind and identical definitions (DD#86). Every call and
template must describe the same single body and its result kind.

Journal 681 implements the early SB5109 guard and removes the template
table's duplicate-count filter. The seven old redefinition contracts
(`nonvoid.8`, `.19`, `.25`-`.29`) are retired at fresh `fnuniq` IDs.
Classification of forward references to unique definitions (`nonvoid.9`)
is preserved. The integer-call-redefinition reproducers now reject at
their duplicate definitions rather than selecting inconsistent bodies.

**A status function's status is handled or discarded (B15).** A call is
handled as a condition (`if`, `while`, the left side of `&&` or `||`), or
its status is discarded with `-`. Anywhere else it is SB4016, "function 'f'
returns a status — handle it with `if` or `||`, or discard it with `-`": a
bare statement, the tail of a list (`/bin/true && f`), a background job
(`f &`), in a function body or in EXIT/ERR. Reading `$?` afterwards does not
handle it. An unhandled capture `$(f)` binds the output but does not consume
the status, so it remains SB4016, with the advice `$(- f)` (`$(- f …)` when it
has arguments). ~~A capture as a condition, `if x=$(f)`, stays SB4025 (DD#88),
and the SB4016 at the same position is dropped.~~ DD88's accepted November 12
extension makes that condition a consumer of f's status; implementation is
delivered and accepted on main, tracked in `predicate-capture-conditions`.
A redirected capture of a
status function, `$(s 2>&1)`, likewise needs explicit status handling/discard;
the current statement path gives it the bare-call text. This is not a rule
that a redirect converts an integer capture into a stdout capture (DD#58).

**`-` on a void function is SB4076** (new): "function 'f' returns nothing,
so `-` has nothing to discard — call it without `-`". A capture of an int
function binds the int, so `$(- f)` on one is SB4076 too: "`$(f)` binds the
int that function 'f' returns, so `-` has nothing to discard — capture it
without `-`". The same refusal is required with attached redirects, such
as `$(- f 2>&1)`; that extension is pending in
`bug-int-capture-redirect-switches-kind`. A stage or job has its own process
status, so `- v | /bin/cat` and `- v &` stay legal for a void v (nonvoid.24).

**Return completeness replaces ceremony.** SB4017 is retired by DG's
2026-11-06 ruling. An explicit integer zero is valid, including alongside
integer forwarding; forwarding a void result into an integer function is
still invalid, but because its kind is wrong. The new kind/completeness
guards must be in place before removing the old check, or in the same
change. Journal 547 records the original guard and its specs; the removal
task is `retire-return-ceremony-check`.

**Deleted.** The suppressed int self-tail specialization (journal 530)
lowered `return $(- f …)` inside an int f as a second, suppressed copy of
the loop. That spelling is now SB4076, so nothing reaches it. It is gone,
with `TailLoop.entry_readonly`.

The other F6 call-site choices remain: `f &` as SB4016, ~~SB4025 superseding
SB4016,~~ and SB4076 for `$(- int_f)`. Advice must reflect DD88's accepted
named-predicate consumer. Definition-in-force
replacement is superseded by DD#86's unique-definition rule. Redirects
preserve both a forwarded result's kind and an integer capture's result
channel; their implementation owners are identified above. The following
F6 unit settled whether `-` reaches into a body or an argument capture.
`notes/tasks/q-nonvoid-classifier-residuals.md` now records the resolved
questions and the still-open enforcement tasks.

Specs: errors.sh nonvoid.1-nonvoid.29. Rewritten to the rule: errors.sh
rdr.39, supval.1-supval.6, supval.9-supval.12, supval.14-supval.17,
supval.22 and supval.28; functions.sh 74.55-74.60, 74.64b, 74.67, tmpcap.19
and tmpcap.20; coverage.sh cov.330; pipe_functions.sh pf.71; taint.sh
div.2; types.sh constw.19. Journal 547.

## Addendum (2026-10-30, batch-531 port F6 unit B): a `-` does not reach

DG ruled on 2026-10-29 that a `-` on a call discards only the function's
returned value (`q-suppression-on-user-functions` Q1 and Q4). Taken with
DD#86 (a body is a function body, checked once), the rule for every `-` is:
**a `-` discards the returned answer of the one command or call it prefixes,
and nothing else.** Discarding an integer in a value context does not
convert it to a status or make a status-only context legal (DD#58).
These are checked as if the `-` were absent:

- the body of a called function, whether the call is a statement (`- f`),
  an `-> int` call, a job (`- f &`), a capture (`$(- f)`), a stage, or an
  int call inside `(( ))`;
- a capture among the command's operands, for an external, a builtin, a
  value intrinsic or a `[[ ]]` test, and the body of a function captured
  there (`- echo $(g)`);
- ~~a capture or `-> int` call in the operands of a suppressed `(( ))` test.~~
  DD31 rejects the prefixed form itself; legal arithmetic operands remain checked.
  ~~Until `reject-nonadjacent-suppression` makes a list prefix command-local,
  an assignment head's `-` still reaches a later test in its list
  (a command head's list is SB4084 since journal 752), and that test's
  operands stay checked (noreach.14).~~ Since journal 753 no `-` reaches a
  later test in its list, and the test's lowering asserts it (an ICE).

So `fn f { /bin/false; echo x; return 1 }; - f` now aborts at the
`/bin/false`; it used to print `x` and carry on. `f`'s `return 1` is still
discarded (noreach.2). Under a capture condition a function stage that fails
makes the condition false (noreach.6, .13), because the child aborts and the
condition sees a failed stage.

**Mechanism.** The transform keeps a suppression depth on `VersionState`.
`lower_suppressed_stmt` raises it around the command it lowers, and every
site that emits a status check reads it as it emits. Lifting a command's
operands and arguments, lowering a `(( ))` test's operands, and inlining any
body run at depth zero (`functions::unsuppressed`, `lower_inlined_body`). A
suppressed capture `$(- cmd …)` passes a flag to its own command instead of
raising the depth, so the depth never reaches its operands. The old
`SuppressionScope` unchecked every block allocated during the suppressed
statement after the fact. That is what reached into bodies, and it is
deleted.

**Pins**, by reversion stub in both modes: removing the take in
`lower_inlined_body` turns noreach.1, .3, .4, .6 and .15 red; ~~removing the
`(( ))` operand barrier turns noreach.14 red;~~ (that barrier is an ICE and
noreach.14 is retired since journal 753) removing both takes (the one
in `unsuppressed`, which every barrier calls, and the one in
`lower_inlined_body`) turns all six red plus supval.21, noreach.7, .8, .10,
.11, .13 and .16. supval.7, .8, .18-.20 and noreach.5, .9, .12 are the
`$(- X …)` shapes, which the flag design and the deleted scope cover. They
fail on the pre-unit binary, which is their negative control.

Decide-and-report (DG may veto): the rule's reach as listed, including a
stage's operand capture aborting only its stage child. F6 left assignment
prefixes, arithmetic-write operands, status-less value intrinsics and
compound prefixes unchanged; the historical probes remain in
`notes/tasks/q-suppression-reach-residuals.md`.

DG's 2026-11-08 adjacency ruling above rejects the assignment prefixes,
including the void-function-capture route, and the no-reach rule requires
arithmetic-write operands to stay checked. ~~Enforcement is queued in
`reject-nonadjacent-suppression`;~~ Journal 753 enforces both; compound
refusal is enforced (journal 741). DG also rejected R3's status-less
value-intrinsic captures
(journal 590); journal 741 enforces that too. ~~The historical
noreach.12 spelling needs review when that rule lands: a refusal for an
inert prefix cannot stand in for proof of the operand barrier.~~
noreach.12 now spells the barrier as `$(- getenv "$(/bin/false)")`. A
bare lookup's presence status is a legal discard, so the operand failure
still has to abort.
DD31 also rejects arithmetic prefixes (journal 593; SB4014 since journal
751). ~~Review historical arithmetic barrier fixtures, including
noreach.14, with `q-arith-test-statement-status`; an earlier source
refusal is not proof that a lowering barrier works.~~ ~~Journal 751 moved
noreach.14 to `- /bin/true && (( ${m[$(/bin/false)]:-0} != 0 )) && echo
yes`, where the `-` reaches the test through its list, and re-proved it:
without the barrier the program prints `after` and exits 0. A write
reached the same way still loses its operand's failure, as at base:
`- /bin/true && (( n = ${m[$(/bin/false)]:-0} ))` continues with `n` 0
under `--no-taint`.~~ Journal 752 refuses that command head's list
(SB4084), so noreach.14 now reaches the test from an assignment head:
`- x=$(/bin/echo a) && (( ${m[$(/bin/false)]:-0} != 0 )) && echo yes`.
Re-proved by stub: without the barrier it prints `after` and exits 0. ~~A
write reached the same way still loses its operand's failure, as at base:
`- x=$(/bin/echo a) && (( n = ${m[$(/bin/false)]:-0} ))` continues with
`n` 0 under `--no-taint`. `reject-nonadjacent-suppression` owns that repair.
Once a list prefix binds only its adjacent command, no `-` reaches
arithmetic, and that task reconsiders the barrier and noreach.14.~~
Journal 753 refuses the assignment head's `-` (SB4076; 55.210), so no `-`
reaches arithmetic. The barrier is an ICE now, and noreach.14 is retired.

Specs: errors.sh noreach.1-noreach.16. Rewritten to the rule: errors.sh
supval.7, supval.8 and supval.18-supval.21. Journal 548.

**F6 unit C history (2026-10-30, batch-531 B84).** Journal 549 repaired
status retention on the then-accepted whole-list suppression route: its
unchecked right operand's status was no longer reset to zero.
`- /bin/false || /bin/false` changed from exit 0 to exit 1. Specs
errors.sh 55.145-55.147 record that repair, not an enduring permission to
suppress a whole list.

DG's 2026-11-08 rule closes R6's binding question: the prefix belongs to
the adjacent command only. Result-kind checks must inspect that command,
not an unprefixed later operand (R7). DG also rejected consuming the
discarded status (Q3, journal 589), so these leading-prefix logical lists
must reject. The adjacency and consumer enforcement tasks must coordinate
review of 55.145-55.147, use fresh ids for changed contracts and preserve
genuine status-retention coverage on legal routes.

Journal 752 does that review. A command head's list is SB4084 (55.189),
so 55.145-55.147 are retired. Fresh ids pin retention on the legal routes.
A final `a || - b` ends the program, or a background job's
`$(waitstatus)`, with b's own status, as a lone `- b` does (DD126;
55.197-55.199). On that operand route the `||` reset ran after b and
turned its discarded failure into 0. It now runs before b, so an operand
that sets no status (`- wait`) still clears the left failure (55.201).
~~55.200 pins the assignment head's whole-list route, which keeps B84's
retention until `reject-nonadjacent-suppression` removes that route.~~
Journal 753 removes that route (SB4076) and retires 55.200. No `-` reaches
an `&&`/`||` list now; its lowering asserts that (an ICE), and B84's clause
is gone.
