title: "DD#139 — A capture holds one producer; `$(exec f)` isolates a function call"
status: accepted
depends: [DD14, DD55, DD58, DD86, DD88, DD122, DD126, DD127, DD128]

1. A `$( … )` capture holds exactly one producer:
   - a user-function call;
   - an external command;
   - a pipeline whose stages are function calls, external commands, `echo`,
     `write` or `:`;
   - one value-producing builtin (rule 3);
   - a file slurp, `$(<FILE)`;
   - `$(exec f ARGS…)` (rule 6).

   Redirects attached to the producer or its stages keep their existing
   meanings and restrictions, as do a leading `-` or `!`. Pipeline stages keep
   their existing process placement (DD122).
2. Anything else in a capture is rejected with one located diagnostic. It
   names the repair: move the work into a function, then capture `$(f)` to
   share its effects or `$(exec f)` to isolate them. This covers:
   - declarations and assignments;
   - statement lists and `&&`/`||` lists;
   - `if` (including `cmd && { … }` and `cmd || { … }`), `case` and
     `[[ … { … } ]]`;
   - loops, including `cmd | while readline …`;
   - tests, `attest` and `NB`;
   - background jobs;
   - an empty `$()`.
3. The builtins allowed alone are those that only produce a value:
   - output: `echo`, `write`, `:`;
   - strings and collections: `len`, `strlen`, `join`, `sub`, `gsub`,
     `toupper`, `tolower`, `basename`, `dirname`, and the value forms of
     `keys`, `match` and `argv`;
   - lookups and process state: `arg`, `argc`, `getenv`, `status`, `getpid`,
     `getppid`, `getcpid`, `waitstatus`, `signum`, `getcwd`, `epochseconds`,
     `epochuseconds`;
   - generators and reaping: `random`, `mkdtemp`, `wait`.

   A builtin is rejected if it binds, unbinds or validates a name, or changes
   descriptors, signal dispositions, the working directory, the process or
   control flow. That rejects `unset`, `read`, `readline`,
   `mapfile`/`readarray`, every fill form, `matchall`, `slice`, `glob`,
   `rglob`, `attest`, `cd`, `close`, `signal`, `exec` (rule 7), `exit`,
   `fail`, `break`, `continue`, `return`, `[[ ]]` and `NB`. Each allowed
   builtin keeps its existing operand, position and result rules.
4. A capture is an assignment from its producer, not a body or a subshell.
   `x=$(P)` has exactly the effects of running P at that point, plus the
   assignment. A capture has no scope, binding, status, latch, condition,
   loop, tail or return context of its own. The producer's operands read the
   surrounding context, including `$?` and `$!`, with the adjacency a direct
   read in the enclosing statement has. A status is readable only in the
   first evaluated handling expression (DD55 rule 4, SB5012). A latch is
   readable only in the immediately following statement (DD126 rule 4,
   SB5094). A called function keeps its own fresh contexts.
5. `$(f ARGS…)` runs `f` in this process. Its effects persist (DD86). Its
   result kind, taint and capture-condition eligibility are unchanged (DD58,
   DD88, DD101, DD127).
6. `$(exec f ARGS…)`, as the whole capture, isolates one call.
   - A forked child evaluates the operands and runs user function `f` with
     stdout on the capture.
   - Only the output and the exit status come back. No binding, taint
     resolution, working directory, descriptor, signal disposition or latch
     crosses back.
   - The text is tainted.
   - The status behaves as an external command's: it is implicitly checked,
     can be discarded with `-`, and is a DD88 capture-condition producer.
   - The capture reaps the child privately; `$!`, `getcpid`, `waitstatus` and
     `wait` never see it.
   - EXIT and ERR never run in the child (DD128).
   - Integer functions are rejected.
7. Process-replacing `exec PROGRAM` is rejected (SB5118) in every function
   a capture's producer reaches (DD86, 2026-11-08; DG, 2027-01-01). A call
   counts wherever it is written, including a pipeline producer's stages, a
   background job and a branch that never runs. The exception is
   `$(exec f)`'s call: in its forked child, `f` and its callees may `exec`,
   because the parent, not the replaced child, collects the output (DG,
   2026-12-13). A capture inside that child, or among that call's operands,
   is judged on its own: `$(g)` there still rejects `exec` in `g` and its
   callees. fd-only `exec` is unaffected. Integer functions are refused the
   same way, for their own reason (DD58 rule 10). A capture headed by `exec`
   whose operand is not a user function is rejected; capture the external
   command directly.
8. A background job that can still write to the capture is rejected
   (SB5119) in every function an in-process capture reaches, through its
   producer or the value calls among its operands, by rule 7's structural
   reach (DG, 2027-01-01). The capture reads its text when its producer
   finishes, without waiting for the job, so what the job wrote afterwards
   would be lost. A `wait` does not excuse it. The job's own redirects
   decide, judged as SB4075 judges whether a producer can write to its
   capture: `>FILE` and `>&2` let it run; `2>&1 >/dev/null` does not. As in
   rule 7, `$(exec f)`'s call and its operands are exempt, because the
   child's pipe stays open until the job closes it, and a capture inside
   that child is judged on its own. Integer functions count only where a
   capture reaches them. The rule covers the unintentional case: a
   descriptor duplicate (`$(f 2>&1)`, `exec 3>&1`) or a special device
   (`/dev/stdout`) reaching the capture is out of scope, as is a special
   device truncating it (DG, 2027-01-01).

---

# DD#139 — A capture holds one producer; `$(exec f)` isolates a function call

~~**Accepted. Rules 1-5 and rule 7's non-function refusal are implemented;
rule 6 and the rest of rule 7 are pending.**~~
~~**Accepted. Rules 1-6, rule 7's non-function refusal and its allowance in
`$(exec f)`'s child are implemented; rule 7's transitive refusal is
pending.**~~
**Accepted and implemented.**
- [`enforce-capture-single-producer`](../tasks/enforce-capture-single-producer.md)
  implemented rules 1-5 and rule 7's refusal of an `exec`-headed capture
  whose operand is not a user function
  ([journal 716](../journal/716-one-producer-enforced.md)).
  `sash/src/capture.rs` refuses every other shape with SB5113, which names
  the repair. It then narrows each capture to its one producer, so no later
  pass holds a body. The anonymous-body machinery is deleted, and the JSON IR
  ~~is~~ became version 10.
- [`capture-exec-fork`](../tasks/capture-exec-fork.md) ~~owns~~ implemented
  rule 6 and rule 7's allowance in the child
  ([journal 725](../journal/725-the-call-that-runs-apart.md)). ~~Until it
  lands, `$(exec f)` draws SB5011 ("`exec` target 'f' not found"), so no
  program depends on the spelling.~~ Since JSON IR version 11, the
  `isolated_captures` fact lists each `$(exec f)`.
- [`q-exec-in-capture`](../tasks/q-exec-in-capture.md) ~~keeps~~
  implemented rule 7's transitive refusal, and DD58 rule 10's, as SB5118
  ([journal 755](../journal/755-no-exec-where-a-capture-reaches.md)).
  `sash/src/validate/exec_reach.rs` walks the call graph from every capture
  and integer function; see
  [DG's reachability ruling](#dgs-reachability-ruling-2027-01-01).
- [`bug-capture-loses-unwaited-job-text`](../tasks/bug-capture-loses-unwaited-job-text.md)
  implemented rule 8 as SB5119, sharing SB5118's search
  ([journal 756](../journal/756-no-job-holds-a-reached-capture.md)); see
  [DG's job ruling](#dgs-job-ruling-2027-01-01).
  [`bug-sb5119-misses-aliased-capture-descriptors`](../tasks/bug-sb5119-misses-aliased-capture-descriptors.md)
  ~~owns the jobs it cannot see~~ is closed: DG ruled descriptor duplicates
  and special devices out of scope.
- [`convert-capture-hoisting`](../tasks/convert-capture-hoisting.md) owns
  the converter. Until it lands, the compiler refuses the converter's
  output for a capture body that is not one producer.

~~Until they land, the compiler still accepts anonymous capture bodies under
the superseded rulings listed below. That acceptance is a gap, not an
exception.~~ Journal 716 closed that gap: no anonymous capture body
compiles.

DG decided this on 2026-12-12/13.
[Journal 714](../journal/714-captures-hold-one-producer.md) records the
conversation, the spec conversions DG asked for and their measurements.

## DG's decisions

- "I want to revisit captures; declaring variables within seems dubious;
  perhaps captures should only permit function calls, builtins, and external
  commands/pipelines."
- "I want to reason about a capture as a string assignment and not as a
  subshell. I don't want to hobble the expressive power of a function."
- "I think complex $( ) hamper reasoning. I thought the f & and wait was
  sufficient for isolation, but now I think something explicit for a capture
  might help, say x=$(exec f) where f must be a function and the exec is an
  explicit fork/exec (thus subshell equivalent)."
- "need to clarify what I meant by cmd | while readline - I meant that
  introduces no new scope when written as a statement on its own, not within
  a capture. putting a while loop in a capture is the sort of thing the new
  rule should disallow. when I say builtins within a capture, I mean only the
  value producing ones like len, strlen, random, etc.; not ones that have
  alter the program."
- "allow $(wait); the specs are already convertible without code change,
  yes?"
- "keep the conversions as part of the upcoming commit; any failures should
  inform the DD"
- "true is : and false is !:"
- "F1: accept while preserving that $(status)/$? must be read right after
  the status is produced; F2 allow; F3 reject; F4 always exec, with comment
  on exec vs no exec; F5 by meaning" (2026-12-13; see
  [DG's rulings](#dgs-rulings-on-the-flags-2026-12-13)).
- "this is about preventing a footgun, rather than proving facts about
  program flow. Can we simplify this to "exec must never appear in a
  function reached through capture"? It also seems to me that an
  int-returning function must not exec either - doing so means it could
  never return an int." (2027-01-01)
- "I did mean the process-replacing form; the redirection form and the
  explicit fork are still needed" (2027-01-01; see
  [DG's reachability ruling](#dgs-reachability-ruling-2027-01-01)).

## Why

DG's reason is readability: a capture should read as a string assignment,
and a complex `$( … )` hampers reasoning. A function is the unit of scope
and effects, and it keeps its full power.

The history supports this. Since DD86 (2026-09-28) modelled a capture as an
anonymous function body, nearly every question about that body has needed
its own ruling:
- its locals and inherited bindings (DD86, 2026-09-28/29 and 10-18);
- status returns (11-06);
- status entry (11-07);
- process replacement (11-08);
- latches (DD126 rule 5);
- loop and tail borrowing (DD27 rule 5, DD86 10-29);
- single-use taint (DD127);
- redeclaration and binding checks (DD86, 12-11).

Each ruling then needed its own enforcement. The backlog still holds the gaps
(see [Tasks](#tasks)): status returns are accepted, status entry is not
checked, `len` and SB5050 miss capture-owned names, and the splat check skips
capture bodies. Every answer those rulings gave already holds for a named
function. Removing the construct removes the questions.

## The model

- `x=$(P)` runs P with its stdout collected, then assigns. Reading the
  capture means reading P. There is no second place to look for scope,
  status or control flow.
- `$(f)` shares effects: f runs here, as if called as a statement. `$(exec
  f)` isolates them: f runs in a child, as `f &` does, but its output comes
  back as the value. DG's earlier `f &` plus `wait` gave isolation without a
  captured value.
- A standalone `cmd | while readline x { … }` is unchanged. It introduces no
  scope (DG); only its appearance inside a capture is rejected.
- `$(wait)` is allowed. A capture is not a body, so the reap happens in the
  surrounding body and sets that body's DD126 latches, as a direct
  `int r=$(wait $p)` statement does today.
- `true` is `:` and `false` is `! :` (DG). `$(:)` captures an empty string
  with status zero~~, and `$(! :)` is the failing producer~~. `$(! :)` has no
  legal use (journal 716, cap.75), because its `!` keeps its meaning (DD70,
  DD88):
  - unattested, its text is tainted (SB5020), since the one-stage `!`
    pipeline forks;
  - attested, the unused `!` result is SB4018;
  - `$(- ! :)` is SB4019;
  - `if x=$(! :)` is SB4025.

  A failing capture comes from a status function, `fn no { return 1 }`
  with `if x=$(no) { … } else { … }`, or from an external command, such as
  `$(/bin/false)`.

## Examples

```sash
# Rejected: a declaration and a statement list inside a capture
str y=$(array n=(a b); echo "in=$(len n)")

# Legal: the function owns the binding; y is "in=2"
fn h { array n=(a b); echo "in=$(len n)" }
str y=$(h)

fn build { cd "$1"; /bin/pwd; echo built }
# $(f) shares effects: afterwards this process is in $dir too
str shared=$(build "$dir")
# $(exec f) isolates effects: the cd stays in the child; only the
# output and the status come back
str isolated=$(exec build "$dir")
```

~~Today the first spelling fails with a false `len` diagnostic (SB5039),~~
The first spelling draws SB5113 at its `$(` ("a capture holds one producer,
not a statement list — move this into a function; …"), and the function
form captures `in=2`. Both captures of `build` read the kernel, so their
text needs an attest before use.

## `$(exec f)` in detail

- **Operands.** The child evaluates the operands, as forked pipeline stages
  do (DD122 rule 3), so everything after `exec` happens in the child. The
  child starts as a copy of the surrounding context; reads see the same
  values. Effects of evaluating an operand, such as a nested `$(g)` that
  writes a global, stay in the child. A reap in an operand finds none of
  the parent's children, as in a forked stage today: `echo "$(wait $p)" |
  /bin/cat` prints `-1`. A `$?` or latch read in an operand reads the
  surrounding context under rule 4's adjacency, as `$(f "$?")` does.
- **Status.** The status is `f`'s returned status, or zero when a void `f`
  completes. A failure that aborts the child is a nonzero exit, which the
  parent's implicit check reports unless `-` or a capture condition handles
  it. The child's own diagnostics go to the inherited stderr. `exit N` or
  `fail N` in the child ends only the child, with status N, as in DG's
  "subshell equivalent"; neither EXIT nor ERR runs there. `-` applies even
  to a void `f`, whose child can still exit nonzero. Today `$(- f)` on a void
  `f` draws SB4076 ("returns nothing, so `-` has nothing to discard");
  `$(- exec f)` must not, and does not (cap.79).
- **Taint.** The bytes arrive through a kernel read, so they are tainted
  (DD127); attest after the capture as usual. `f` is checked as an ordinary
  function. Nothing it binds or resolves returns, so ~~its single-use
  call-site permission (DD127) has nothing to map back~~ only its output
  reaches the caller. Since 2026-12-14 `$(exec f)` is one of `f`'s output
  acquisition sites, like `$(f)` (DD127 rules 3-4). ~~The site census gains
  that arm when rule 6 lands~~ The site census has had that arm since
  [capture-exec-fork](../tasks/capture-exec-fork.md) (journal 725, cap.89).
- **Transport.** Always kernel-backed. A compiler-owned buffer copy never
  applies, because the producer is another process.
- **Integer functions.** `int n=$(exec f)` is rejected because an integer
  result cannot cross back. To capture an integer function's stdout instead,
  wrap the call: `fn out { - f }`, then `$(exec out)`. DG rejected a
  stdout-only meaning for `$(exec f)` on an integer `f` (F3).
- **Process replacement.** `exec PROGRAM` in `f`, or in a function it calls,
  replaces the child (F2). The text is what the child wrote before the
  replacement, followed by PROGRAM's output; the status is PROGRAM's exit
  status. A `$(g)` inside the child is an ordinary capture, so rule 7 still
  rejects `exec` in `g` and its callees: there the replaced process is the
  one collecting `g`'s output.
- **Jobs.** A job the child starts belongs to the child, and the parent's
  `wait` never finds it (cap.99). DD122 and DD126 do not say whether the
  child waits for its jobs before it exits. The AI's choice, reported for
  veto with the implementation (journal 725): it does not, and exits when
  `f` returns. When no job holds a descriptor for the capture's pipe, the
  capture completes as soon as `f` returns; a job that holds one delays the
  text's end until it exits or closes it, as in bash. (A redirected job can
  hold one it should not:
  [bug-job-redirect-holds-displaced-descriptor](../tasks/bug-job-redirect-holds-displaced-descriptor.md).)
  Waiting would delay every such capture by its slowest job, even one that
  holds nothing. An in-process `$(f)`, by contrast, reads its text when `f`
  returns, so rule 8 refuses a job there that holds the capture (SB5119),
  and `$(exec f)` is the isolation its advice names.
- **Non-function operands.** `$(exec /bin/echo hi)` and `$(exec
  >/dev/null)` are rejected; capture the external directly.

## Superseded rulings

The following are struck in place in their DDs, with a pointer here.
- **DD86, 2026-09-28/29 and 10-18.** A capture as an anonymous function
  body, owning its new locals and inheriting live bindings, and accepting
  ordinary function-body statements. The "writes persist" ruling survives,
  as a property of the called function in `$(f)`.
- **DD55/DD74/DD86, 2026-11-06.** Anonymous bodies may return void but not
  statuses. `return` is now rejected in a capture.
- **DD55/DD86, 2026-11-07.** Capture bodies do not inherit status. The
  producer's operands now read the surrounding context, with DD55 rule 4's
  and DD126 rule 4's adjacency (F1, accepted by DG on 2026-12-13); a called
  function still starts fresh.
- **DD86/DD14/DD55, 2026-11-08.** Its anonymous-body part is replaced by
  rule 2 and rule 7's non-function `exec` refusal. Its "forked child bodies
  cannot bypass" clause no longer reaches `$(exec f)`'s child (F2). The
  transitive callee rule stands for `$(f)` (rule 7).
- **DD86, 10-29 and 12-11.** Loop enclosure inside a capture body, and the
  capture rows of the binding checks.
- **DD126 rule 5.** Fresh latches for anonymous bodies.
- **DD27 rule 5.** A capture body borrowing a tail loop; moot.
- **DD127.** Anonymous single-use bodies. `$(f)` is a call site of `f` ~~and
  counts toward its single-use permission~~. Since 2026-12-14 a tainted `$(f)`
  is one of `f`'s output acquisition sites; call counts no longer matter.
- **DD111 rule 1.** "Elsewhere in a capture body"; moot.
- **DD137 rule 10.** Slice inside an ordinary capture body. `slice` is now
  rejected in a capture.
- **DD88 rule 4.** Multi-statement bodies. These are rejected outright
  instead of being refused only as capture conditions.
- **DD58, DD121 and DD24.** Their anonymous-body clauses; moot.
- **DD119 rules 3-4.** A redirect proof crossing into a capture body, or
  established inside one. A capture's producer and redirects belong to the
  surrounding body, and a capture holds no test.
- **DD68, DD74, DD128, DD131 and DD135.** Their mentions of capture entries,
  capture locals, capture barriers and anonymous capture bodies; moot
  (journal 716).

## Decisions the AI made, reported for veto

1. Table membership beyond DG's examples:
   - `mkdtemp` produces a value, although it creates a directory;
   - the slurp `$(<FILE)`;
   - `echo`, `write` and `:` as lone producers and as pipeline stages;
   - `wait`, per DG.
2. `-` and `!` keep their meanings at the head of a capture: `$(- f)`,
   `$(! :)`. Redirects attached to the producer belong to it. Today's other
   rules on them stand, for example
   [`reject-statusless-intrinsic-suppression`](../tasks/reject-statusless-intrinsic-suppression.md).
3. One new diagnostic code, SB5113 since journal 716, with text chosen by
   shape:
   - a compound or several statements: "move this into a function; capture
     `$(f)` to share its effects or `$(exec f)` to isolate them";
   - a lone rejected builtin: "NAME produces no captured value; run it as a
     statement".
4. Precedence:
   - SB4045's specific "fill produces no output" text keeps a lone fill such
     as `$(keys m k)`;
   - SB5073's multi-statement value-intrinsic refusals fold into the new
     code;
   - parse errors inside a capture stay parse errors.

   SB5073's refusal of a value intrinsic as a pipeline stage, `$(mkdtemp |
   /bin/cat)`, is not a multi-statement case. It keeps its text (mkd.40,
   journal 716).
5. `$()` is rejected. ~~It compiles today as an empty string;~~ It compiled
   as an empty string before journal 716; the repair is `""`.
6. `$(exec f)`'s operands are evaluated in the child (DD122 rule 3), not
   before the fork.
7. Converter placement. A hoisted capture becomes a top-level function:
   - defined after the functions it calls, and before its first use (a use
     before the `fn` resolves as an external, then SB5041);
   - never between a taint and its adjacent attest (DD121);
   - always at the top level (definitions are main-list-only, SB5071).

   Enclosing locals, positionals and `$?` become arguments. Enclosing
   collection slots are forwarded with `=name` and renumbered: the hoisted
   function's first forwarded collection is its own `A` (DD100).
8. The F4 comment. Each hoisted site gets a `# CHECK:` line, always emitted
   rather than only under `--annotate`, like the converter's other
   behavioural notes. It says that `$(exec f)` keeps bash's subshell
   isolation, at the cost of a fork and tainted text. `$(f)` would share
   f's effects (`cd`, writes, descriptors) and avoid the fork; it also
   avoids the taint when f's output is a compiler-owned buffer copy (DD127
   rule 1). The line is placed like the converter's other prefix lines
   ([bug-convert-prefix-line-misplaced](../tasks/bug-convert-prefix-line-misplaced.md)).

## DG's rulings on the FLAGs, 2026-12-13

DG: "F1: accept while preserving that $(status)/$? must be read right after
the status is produced; F2 allow; F3 reject; F4 always exec, with comment on
exec vs no exec; F5 by meaning".

- **F1, status entry: accepted, with adjacency preserved.** The producer's
  operands read the surrounding `$?` and `$!` (rule 4). This reverses the
  example in DD55's 2026-11-07 ruling, `/bin/sh -c "exit 3" || echo "$(echo
  "$?")"`, which was to require SB5012 but was never enforced; it prints 3
  and stays legal.

  The AI's reading, reported for veto: DG's condition is DD55 rule 4 and
  DD126 rule 4, unchanged. A read in a capture's operands belongs to the
  statement that holds the capture. It is legal only where the same read,
  written directly in that statement, would be. Within a statement, DD55's
  2026-11-06 left-to-right ruling makes an earlier capture an intervening
  evaluation.

  F1 needs no new machinery. Journal 714's probes show today's SB5012 and
  SB5094 already judging capture operands this way. A capture's `$?` in the
  second statement of a handling branch is SB5012, and its `$!` after an
  intervening statement is SB5094. Two `$?` rows of
  [q-capture-hoisting-order](../tasks/q-capture-hoisting-order.md) ~~stay
  open there~~ were open there, and journal 751 closed the first:
  - ~~`cmd || echo "$(t)" "$?"` compiles where it must be SB5012;~~ journal
    751's status walker makes it SB5012, because a capture that may run
    before the read can replace the status (as.17);
  - `cmd || echo "[$?]" "$(t)"` reads `$(t)`'s status where it must read
    `cmd`'s. This row stays open.
- **F2, process replacement in the isolated child: allowed.** The 11-08
  refusal is structural, but its motivating failure was an `exec` replacing
  the process that would finish the capture. In `$(exec f)`'s child the
  parent stays to collect the output, as in bash's `$(exec cmd)`. Rule 7 and
  "`$(exec f)` in detail" state the result.

  The AI's reading, reported for veto: the allowance covers `$(exec f)`
  alone, as ruled. A function stage of a pipeline producer stays refused
  under 11-08's "forked child bodies" clause, although F2's reason applies
  to it equally. Every function stage forks (DD122 rule 4); with `g` ending
  in `exec /bin/echo replaced`, `$(/bin/echo hi | g)` ~~captures both lines
  today~~ captured both lines until SB5118. ~~Extending the allowance later
  would relax a refusal and break no program.~~ DG's
  [reachability ruling](#dgs-reachability-ruling-2027-01-01) settles it: the
  refusal guards a footgun and is structural, so the stage stays refused
  (cap.106).
- **F3, integer functions under `exec`: rejected.** The `fn out { - f }`
  wrapper captures an integer function's stdout.
- **F4, the converter's default: always `$(exec f)`, with a comment.** It is
  faithful to bash's subshell. Every hoisted result costs a fork and is
  tainted; most converted captures need an attest anyway. The comment
  contrasts `$(exec f)` with `$(f)` (decision 8 below).
- **F5, the single-use transposition: by meaning.** DG's 2026-12-07 rule
  bounds DD127's single-use exemption by "that function's body being written
  at the capture site". Under rule 2 that spelling exists only for a
  one-producer body. Read by meaning, the transposition bounds what crosses,
  not the body's syntax. The caller may attest a ~~single-use~~ function's
  captured output, whatever its body; no named storage or internal read
  crosses. ~~DD127 rule 2's wording stands.~~ Since 2026-12-14 the permission
  is keyed on acquisition sites, not calls: it holds while the output reaches
  no other acquisition site, and for every function nothing else crosses
  (DD127, journal 718). The literal reading, which would treat a
  multi-statement ~~single-use~~ function's output like a shared producer's
  (SB5100), is not taken.
  [bug-single-use-taint-escape](../tasks/bug-single-use-taint-escape.md)
  has the probes.

Enforcement's retirement fork had four options:
- narrow the capture's type in the parser;
- narrow it after validation;
- keep `Vec<Statement>` with ICEs;
- narrow only the lowering.

[enforce-capture-single-producer](../tasks/enforce-capture-single-producer.md)
sets them out. DG chose B on 2026-12-13: validate, then narrow. The validator
refuses each shape with a located diagnostic that names the repair; one
conversion then gives every later pass a one-producer type. The
anonymous-body machinery is deleted rather than guarded, and the IR moves
to version 10.

## DG's reachability ruling, 2027-01-01

The release-candidate review reopened rule 7's transitive refusal, which
the 11-08 ruling had framed as following the capture's body through calls.
DG restated it as reachability, a guard against a footgun rather than a
proof about program flow, and added integer functions, whose integer a
replacement would never return (DD58 rule 10). He then confirmed that only
the process-replacing form is meant: "the redirection form and the explicit
fork are still needed".

The AI's readings, reported for veto with the implementation (journal 755):
- "The explicit fork" is `$(exec f)`, so F2's allowance stands (cap.86).
  Its call is not an edge. A capture written among its operands is not that
  call, and is judged on its own.
- Reachability is structural: a call counts wherever it is written. That
  covers a function stage of a pipeline producer (F2's reading above) and
  a background job. Both fork, so their `exec` would replace only a child,
  as in F2; the footgun framing refuses them anyway, as it does ~~an
  `exec PROGRAM &` written in a reached function~~ an `exec` that a
  background list runs there (`a && exec PROGRAM &`). A lone
  `exec PROGRAM &` is SB4086 since journal 757, a parse error.
- Integer functions are roots in their own right, so an arithmetic call
  needs no edge. `$(( (h) ))` and `int n=$(h)` are refused alike, and a
  capture of the integer does not add the capture reason.
- `exec` directly in a top-level, EXIT or ERR list is not in a function, so
  neither rule reaches it.

SB5118 (`sash/src/validate/exec_reach.rs`) runs in the structural batch. It
is located at the `exec`, names the capture's position or the integer
function, and shows the shortest call chain. It names what reaches the
`exec` rather than what the `exec` would replace, since along a forked edge
it replaces only a child. Where the captured call is the producer's whole
command, it advises isolating it, keeping a `-`: `$(- exec f …)`.
~~cap.104-109 pin it; cap.104 replaces cap.36.~~ cap.105-109 and cap.115
pin it. cap.115 replaces cap.104 (journal 757), which replaced cap.36:
cap.104's `exec PROGRAM &` is SB4086 now.

## DG's job ruling, 2027-01-01

Probing SB5118 found that an in-process `$(f)` loses what a job `f` started
writes after `f` returns. The capture reads its memfd then, without waiting
for the job, so the text depended on scheduling
([bug-capture-loses-unwaited-job-text](../tasks/bug-capture-loses-unwaited-job-text.md)).
The AI offered three repairs: collect every job's text with a new transport,
as bash and `$(exec f)` do; refuse an unredirected job wherever an
in-process capture reaches, in SB5118's structural framing; or refuse every
job there. It recommended the first. DG chose the second: "2". That also
refuses cap.92's waited shape, which had worked.

The AI's readings, reported for veto with the implementation (journal 756):
- "Unredirected" means that the job can still write to the capture, judged
  by SB4075's walker from the capture's fd 1. A pipeline job is judged by
  its last stage, and descriptors in the order written, so
  `2>&1 >/dev/null` still holds the capture. A list job and `(( … )) &` are
  refused without looking inside.
- Reach is SB5118's, so a job counts wherever its function is reached: as a
  middle stage, under a redirected call such as `f >/dev/null`, or in a
  branch that never runs.
- Integer functions count only where a capture reaches them. Unlike an
  `exec`, a job in one called outside any capture writes where the program
  does (cap.114).
- A capture's own operands run in this process with the capture in place,
  so a value call among them is reached (cap.112). `$(exec f …)`'s operands
  run in its child and are exempt, with the call.
- ~~`exec PROGRAM &` in a reached function draws both SB5118 and SB5119.~~
  A lone `exec PROGRAM &` in a reached function is SB4086 alone (journal
  757). A list job's `exec` there (`a && exec PROGRAM &`) draws both SB5118
  and SB5119 (cap.116).

SB5119 shares SB5118's search in `sash/src/validate/exec_reach.rs`. It is
located at the job, names the capture's position and the shortest call
chain, and advises a redirect (`>FILE`, `>&2`). Where the captured call is
the producer's whole command, it also advises isolating it as
`$(exec f …)`. cap.110-114 pin it. cap.92 became a refusal, and
~~cap.99, cap.104 and cap.105~~ cap.99 and cap.105 redirect their jobs;
journal 757 retired cap.104.

The walker starts from fd 1, so it misses a job that reaches the capture
through another descriptor: under `$(f 2>&1)`, through an `exec 3>&1`
alias, or by `>/dev/stdout`.
[bug-sb5119-misses-aliased-capture-descriptors](../tasks/bug-sb5119-misses-aliased-capture-descriptors.md)
~~owns that, with a FLAG for DG~~ took that to DG, with
[bug-dev-stdout-truncates-capture](../tasks/bug-dev-stdout-truncates-capture.md):
reopening `/dev/stdout` truncates an in-process capture's memfd. DG ruled:

> I'm satisfied that SB5119 addresses the unintentional case; fd dups and special devices are out of scope

Both were closed as `wontfix`, and rule 8 states the scope. The
over-refusals above are the structural framing's cost, as with SB5118.

## Measurement

Measured on 2026-12-12/13 at `755ab7be`, with the real CLI in both backends;
journal 714 has the method.

- **Static census.** 193 rejected capture bodies in 181 spec programs.
  - Reasons: 151 statement lists, 12 compounds (9 `if`, 2 `while`, 1 `for`),
    4 declarations, 1 assignment, 3 `&&`/`||` lists, 2 tests, 3 fills,
    1 background job, and 16 lone rejected builtins (`unset` 4, `cd` 3,
    `read` 2, one each of `attest`, `break`, `close`, `fail`, `mapfile`,
    `signal`, `slice`).
  - Not hoistable mechanically: 23 that need enclosing locals, positionals
    or `$?` passed explicitly; 4 empty or malformed bodies; 1 `$(exec
    /bin/echo hi)`.
- **Vehicles and subjects.** Only 15 programs use a complex capture as an
  incidental vehicle for some other claim. All 15 were converted to
  functions in the same commit as this DD, with no change to any
  expectation, and pass in both modes.
  - `dqbound.1` was rewritten to a single producer.
  - The other ~92% are subjects: they pin the anonymous-body model itself.
    ~~They stay unconverted for `enforce-capture-single-producer` to
    migrate.~~ Journal 716 migrated them: 47 were respelled at fresh ids,
    106 retired and 42 kept. The refusal matrix `cap.38`-`cap.75` pins each
    rule 2 shape and rule 3 builtin once.
  - Four first classified as vehicles (`lookup.12`, `outown.26`,
    `pipeown.41`, `slice.49`) proved to be subjects, though their function
    forms pass.
- **No vehicle failed.** Hoisting every body in a scratch tree changed 35
  results in 34 subject programs (`via.21` and `via.22` share one). They
  inform this DD:
  - 26 are still rejected, with a different code, message or column.
    In `86.81`/`86.82` the hoisted body's `s` resolves to a later global
    `int s`, so SB5082 becomes SB4030.
    `88.29`/`88.30` appeared to move from SB4025 to SB5020, but the hoisted
    spelling's unhandled `$x` fires SB5020 first and masks the rest. With
    `${x:!}` or `--no-taint`, the function form still draws SB4025, with
    DD88's text that a named function must return a status.
  - 2 are converter placement artifacts: `atpred.4` (a function placed
    between a taint and its attest, SB5088) and `adjresolve.18` (hoisted into
    an `else` block, SB5071). They gave decision 7.
  - 7 are semantic:
    - `csc.1`-`csc.4` (for example `echo $(int x=1)`) compile clean because
      SB5050's write collection never enters a capture. The function form
      draws SB5050. DD139 closes this by construction: no write spelling
      survives in a producer's operands (`${x:=…}` is SB4034, an arithmetic
      mutation SB4020).
      [`bug-sb5050-capture-writes`](../tasks/bug-sb5050-capture-writes.md)
      ~~tracks it~~ closed with journal 716. `csc.1`-`csc.4` now assert
      SB5113 at the declaration. `cap.76` pins SB4034, SB4020 and the
      function form's SB5050.
    - `retkind.31`, `$(echo good; return 0)`, compiles clean, and with
      `return 1` the status is silently dropped. The function form draws
      SB4016 (a status "which a capture cannot handle"). This is the
      reject-anonymous-capture-status-returns gap.
    - `redirproof.37`: a DD119 proof at the capture site does not reach the
      function body (SB4030). The repair is `${path:?msg}` inside `f`.
    - `intdisp.4`: the body reads its function's collection slot `B`, and
      the plain hoist drew SB5066. A hoisted function receives slots
      positionally, so the body's `B` becomes `A` and the call forwards it:
      `$(f =B)` prints the original `5 7 5 8`.
- **Dynamic census.** 7359 distinct programs reached the compiler in a full
  sweep. It found 13 rejected captures that the static scan cannot see:
  - six `sash-convert` outputs (`57.207`-`57.225`);
  - `via.29`, `redirproof.40`, three `mkd.*` and `75.143`.

  89 programs did not scan, almost all deliberate parse-error specs. Programs
  built by wrapper functions are attributed to the next `chk`, a known blind
  spot.
- **Collisions.** `cap.35`/`cap.36` pin today's `$(exec /bin/echo hi)` and
  `$(f)`-with-`exec` acceptance. The first spelling now means rule 7's
  refusal, so those specs are enforcement subjects. `jir.19` pins the IR's
  `capture` scope owner (`docs/IR.md`, DD104), which becomes vacant.
  Journal 716 retired `cap.35` as `cap.37`, which pins SB5113 at the
  `exec` operand; `cap.36` ~~stays with~~ was retired by
  `q-exec-in-capture` as `cap.104` (journal 755), itself retired as
  `cap.115` (journal 757). `jir.21`
  replaces `jir.19`: the function `third` now owns `item`.
- **Related findings.**
  - `$(! :)` is tainted, because a one-stage `!` pipeline takes the forked
    path (`capture_purity.rs`).
  - `if x=$(:)` and `if x=$(! :)` are SB4025, because builtins are not DD88
    producers.
  - `cap.75` pins all four refusals of `$(! :)` (journal 716; see "The
    model").

## Tasks

New:
- [`enforce-capture-single-producer`](../tasks/enforce-capture-single-producer.md),
  done ([journal 716](../journal/716-one-producer-enforced.md))
- [`capture-exec-fork`](../tasks/capture-exec-fork.md),
  done ([journal 725](../journal/725-the-call-that-runs-apart.md))
- [`convert-capture-hoisting`](../tasks/convert-capture-hoisting.md)
- [`bug-sb5050-capture-writes`](../tasks/bug-sb5050-capture-writes.md),
  done (journal 716)
- [`bug-capture-loses-unwaited-job-text`](../tasks/bug-capture-loses-unwaited-job-text.md),
  done ([journal 756](../journal/756-no-job-holds-a-reached-capture.md))
- [`bug-sb5119-misses-aliased-capture-descriptors`](../tasks/bug-sb5119-misses-aliased-capture-descriptors.md),
  closed `wontfix` (DG, 2027-01-01)
- [`bug-dev-stdout-truncates-capture`](../tasks/bug-dev-stdout-truncates-capture.md),
  closed `wontfix` (DG, 2027-01-01)

Closed as superseded:
- `reject-anonymous-capture-status-returns`
- `bug-len-capture-local-binding`. The `len` false positive is capture-only;
  the same bodies in functions and reader loops compile.

Annotated, with their surviving scope noted:
- `q-exec-in-capture`, since done
  ([journal 755](../journal/755-no-exec-where-a-capture-reaches.md))
- `bug-sb5012-sb5094-nested-body-flow`
- `bug-splat-check-skips-capture-bodies`
- `diag-introduced-nowhere-in-another-scope`
- `q-capture-hoisting-order`
- `q-compound-as-condition`
- `bug-sb4025-advice-misdescribes-rhs`
- `bug-single-use-taint-escape`
- `bug-convert-capture-writes-persist`
- `bug-convert-subshell-process-state-escapes`
- `q-buffer-capture-eligibility`
- `taint-global-summary-followups`
- `bug-attest-binder-shadows-visible-name`
- `reject-discarded-status-consumers`
- `bug-int-capture-redirect-switches-kind`
- `sweep-private-duplicates-of-shared-walkers`
