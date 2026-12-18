title: "Enforce DD139: a capture holds one producer"
status: done
outcome: pushed
priority: P2
kind: compiler
component: [sash]
depends: []
gates:
  - "every DD139 rule 2 shape and every rule 3 refused builtin inside `$( … )` gets one located compile-time refusal naming the repair, in native, C and `--emit-ir`, with taint checking on and off"
  - "every rule 1 producer keeps its result, taint, status, transport and capture-condition eligibility, including redirects, a leading `-` or `!`, `$(<FILE)`, `$(:)`, `$(! :)` and `$(wait)`"
  - "no anonymous body survives validation: scope, status, latch, loop, tail and return context are the surrounding body's, and the producer's operands read its `$?` and `$!` with a direct read's adjacency, SB5012 and SB5094 included (rule 4; DG accepted F1 on 2026-12-13)"
  - "an `exec`-headed capture whose operand is not a user function is refused (rule 7); the transitive callee rule stays with q-exec-in-capture and `$(exec f)` with capture-exec-fork"
  - "SB4045 keeps the lone fill, SB5073's multi-statement refusals fold into the new code, and a parse error inside a capture stays a parse error"
  - "bare return, named status functions and their call-site handling, DD88 named-predicate capture conditions, direct integer captures (DD58) and DD101 lookup handling keep their contracts"
  - "every subject spec follows its family's disposition below, at fresh ids above spec.db history; the vehicle conversions stay green"
  - "the SB census is clean in both directions, a real-CLI reversion of the rule turns its specs red, and the predicted ordinary gate passes"

## Resolution (journal 716)

DG chose option B. `sash/src/capture.rs` holds the one classification.
- `capture::check` runs after parsing and heredoc checks, before
  validation. It refuses every rule 2 shape and rule 3 builtin with SB5113,
  located at the offending statement and naming the repair.
- `capture::convert` then turns `Capture::Parsed(Body)` into
  `Capture::Producer`. Only `Producer::new` builds that carrier, and it ICEs
  on a refused shape. `CaptureRole` (ssa.rs) is the builtin table.
- `ScopeKind::Capture`, `SourceBody` and `CmdSubstBody` are deleted. So
  are the anonymous path of `lower_body` (`capture_body_into`), the
  anonymous body's exit summary (`body_exit_summary`), the DD119 proof
  crossing and the capture rows of the binding checks.
- Two pieces stay. The taint walk keeps its unnamed working frame for the
  one producer, which gives DD127's union. The `$?` and latch checker
  already judged a capture's operands in the surrounding context (journal
  714's a1-a8), so it changed only where `expr_calls_intrinsic` reads the
  new carrier.
- A producer lowers through `CmdSubstProducer`. A function capture keeps
  `capture_func_into`.
- `--emit-ir` is version 10. sash-trace reads it, and jir.21 replaces jir.19.

The migration followed the dispositions below, with 47 respelled at fresh
ids, 106 retired and 42 kept. cap.37-cap.72 pin each refused shape and
builtin once. cap.73-cap.76 pin the codes that keep their place, `$(! :)`
and writes in a producer's operands. The other choices:
- SB4045 keeps the lone fill (75.143).
- mkd.15, mkd.16, via.29 and csc.30 fold into SB5113.
- mkd.40's builtin-stage refusal stays SB5073, since it is not a
  multi-statement case.
- Parse errors stay parse errors (cap.22, cap.23, relex.9, 57.220, 57.222).

Two reversions turned exactly the 75 predicted ids red and no others. The
first misspelled the code. The second made `check` report nothing, and still
nothing refused compiled, because three later layers ICE. The conversion
stops lists and an empty `$()`, and the producer assertion, which reuses the
check's classifier, stops a lone refused statement. The transform's builtin
guard stops `$(exec /bin/echo hi)`, which that assertion cannot judge. The
SB census is clean in both directions. Journal 716 has the gate.

[bug-sb5050-capture-writes](bug-sb5050-capture-writes.md) closed with it.
Rule 6 remains with [capture-exec-fork](capture-exec-fork.md); the
transitive refusal remains with [q-exec-in-capture](q-exec-in-capture.md).
[capture-producer-unreachable-arms](capture-producer-unreachable-arms.md)
owns the two remnants the enforcement left unreachable on purpose.

# Enforce DD139: a capture holds one producer

[DD139](../decisions/DD139-capture-single-producer.md) (DG, 2026-12-12/13)
makes a `$( … )` capture an assignment from one producer, not a body or a
subshell. This task implements rules 1-5 and rule 7's refusal of an
`exec`-headed capture. ~~Until it lands, the compiler accepts anonymous
capture bodies under the superseded rulings; that acceptance is a gap, not
an exception.~~ Journal 716 closed that gap. [Journal 714](../journal/714-captures-hold-one-producer.md)
records the decision and the measurements below.

Owned elsewhere:
- rule 6, `$(exec f ARGS…)`: [capture-exec-fork](capture-exec-fork.md).
  ~~Today `$(exec f)` gets SB5011 ("`exec` target 'f' not found"), so nothing
  accepts that spelling in the meantime.~~ It landed in journal 725.
- rule 7's transitive callee rule, `$(f)` where `f` or a callee runs `exec
  PROGRAM`: [q-exec-in-capture](q-exec-in-capture.md), with cap.36.
- the converter: [convert-capture-hoisting](convert-capture-hoisting.md).
- the dead-write pin: [bug-sb5050-capture-writes](bug-sb5050-capture-writes.md),
  which depends on this task.

## Contract

Rules 1-4 define the producers, the refused shapes, the builtin table and
the not-a-body rule. DD139's decisions reported for veto apply:
- one new diagnostic code, with text by shape. A compound or several
  statements get "move this into a function; capture `$(f)` to share its
  effects or `$(exec f)` to isolate them". A lone refused builtin gets
  "NAME produces no captured value; run it as a statement".
- precedence: SB4045's "fill produces no output" text keeps a lone fill
  such as `$(keys m k)` (75.143). SB5073's multi-statement value-intrinsic
  refusals fold into the new code (mkd.15, mkd.16, via.29). A parse error
  inside a capture stays a parse error. mkd.40, `$(mkdtemp | /bin/cat)`,
  is SB5073's builtin-stage refusal, which decision 4 does not cover; keep
  it unless the shared classification makes folding simpler, and report
  the choice.
- `$()` is refused; the repair is `""`.
- `-` and `!` keep their meanings at the head of a capture.

Classify a capture once, in one shared place. Validation, the type
checker, capture purity (`capture_purity.rs`) and the transform consume
that classification. Do not add a private walker (see
[sweep-private-duplicates-of-shared-walkers](sweep-private-duplicates-of-shared-walkers.md)).

The machinery that exists only for anonymous bodies becomes unreachable:
- the anonymous path of `transform::functions::lower_body`;
- DD126 rule 5's fresh capture latches;
- DD127's anonymous frames and single-use anonymous bodies;
- DD119's proof crossing into a capture;
- the capture rows of DD86's binding checks.

How to retire it is an implementation-strategy fork with IR-schema
consequences (DD104, `docs/IR.md`). Whichever option is chosen, follow
AGENTS.md's "Cold arms: ICE or answer?".

Gate 3 follows DG's acceptance of DD139's F1 on 2026-12-13. Operands read
the surrounding `$?`, reversing DD55's 2026-11-07 capture-body ruling, with
the adjacency a direct read in the enclosing statement has. Today's SB5012
and SB5094 already judge capture operands that way (journal 714, probes
a1-a8). [q-capture-hoisting-order](q-capture-hoisting-order.md) owns the two
in-statement order rows that still fail.

### Retirement options

DG chose **B** on 2026-12-13: validate, then narrow. Under the bug policy,
[bug-sb5012-misses-all-suppressed-pipeline](bug-sb5012-misses-all-suppressed-pipeline.md)
landed first ([journal 715](../journal/715-a-pipeline-with-nothing-left.md)).
The options are kept below as the record of the choice.

Facts at 5f27c28d:
- The AST holds a capture as `ExprKind::CommandSubstitution(Body)`, a
  statement list. 72 non-comment lines in 18 files name it, 24 in
  validate.rs. `$?`, `$!` and `$$` are captures of `status`, `getcpid`
  and `getpid` (DD111). Two desugars build captures internally: `${x//a/b}`
  (`build_one_sed_sub`) and `suppressed_capture_value` in the transform.
- One producer statement can still need the body path. `capture_value`
  sends a pipeline, a redirected or suppressed producer, a statement
  builtin, or a command whose arguments run value calls to
  `SsaValue::CmdSubstBody { body: Vec<Statement> }`. `lower_body(…,
  SourceBody::Capture, …)` lowers it. A narrowed type must still carry that
  one statement.
- The parser cannot tell a builtin, a function and an external apart;
  command resolution does. Any parse diagnostic stops compilation before
  resolution and validation.
- `--emit-ir` (JSON IR version 9) emits `command_substitution {body}`, with
  a `capture {parent, ordinal}` scope owner. sash-cpp and sash-trace consume
  it; jir.19 pins it.

Options:
- **A. Narrow in the parser.** The AST holds one producer from the start,
  so every pass sees the narrow type. But a parse refusal stops compilation
  before any later check, and rule 3's builtin table still needs a check
  after resolution. csc.1-csc.10's precedence shifts, and the internal
  desugars must build the narrow form.
- **B. Validate, then narrow.** The validator refuses rule 2's shapes with
  located, repair-naming diagnostics. A conversion after those checks gives
  the later passes a one-producer type. This is the strongest
  guarantee: no later pass can hold a refused shape. The type change
  reaches those 72 lines. `ScopeKind::Capture`, `SourceBody::Capture` and
  `CmdSubstBody`'s list are deleted. The IR moves to version 10, which
  affects sash-cpp, sash-trace and jir.19.
- **C. Validate and keep `Vec<Statement>`.** The anonymous-body machinery
  becomes ICEs naming DD139, or is deleted where a safe fallback exists.
  This is the smallest diff, with no IR change. But by AGENTS.md's
  orthogonality test, an ICE over the AST the validator inspected
  duplicates the gate. Later passes keep a type that can express rule 2's
  refused shapes.
- **D. Hybrid.** Keep the AST's `Body` and narrow SSA's `CmdSubstBody` to
  one producer with no body scope, and optionally the IR. Alternatively,
  keep IR version 9's shape and let the `capture` scope owner fall vacant.
  Lowering gets the narrow type; binding resolution and type checking
  still walk a list.

Recommendation: B, or D if an IR version bump is unwelcome now. Under any
option, classify once in a shared place with no private walker, preserve
`NodeSource`, and have `capture_purity` consume the classification.

## Inventory at the DD139 commit

A session-local scanner, run after the vehicle conversions, finds 204
refused capture sites under 190 chk ids in 23 spec files:
- 176 that a function can replace directly: 135 statement lists,
  11 compounds (8 `if`, 2 `while`, 1 `for`), 4 declarations,
  1 assignment, 3 `&&`/`||` lists, 2 tests, 3 fills, 1 background job, and
  16 lone refused builtins;
- 23 that need enclosing locals (12), positionals (5) or `$?` (6) passed;
- 4 empty or malformed bodies;
- cap.35's `$(exec /bin/echo hi)`.

By file:
- errors.sh 39, types.sh 27, taint.sh 25, scope.sh 16, collparam.sh 13 and
  taint_switch.sh 11;
- commands.sh, control_flow.sh and coverage.sh 9 each;
- argv.sh, filetest.sh, functions.sh and undeclared.sh 6 each;
- capture_cond.sh and return_kinds.sh 4 each, and pipe_functions.sh 3;
- arith_literals.sh, misc.sh, regex.sh and slice.sh 2 each;
- optional_args.sh, signals.sh and termination.sh 1 each.

A dynamic census of a full sweep found 13 sites in programs the static scan
cannot read:
- six `sash-convert` outputs: convert.sh 57.207, 57.212, 57.220, 57.222,
  57.224 and 57.225;
- via.29, redirproof.40 and 75.143;
- mkd.15, mkd.16 and mkd.40, which the census attributed to mkd.1 because
  `run_refusal` builds them. That is the scanner's known blind spot.

Once the rule exists, the sweep's own flips are the authoritative census.
Reconcile them against these counts before predicting the gate.

## Dispositions

Most subjects pin the anonymous-body model itself. Decide each by its
claim, not its spelling:
- **The claim survives for a function** (scope, status, latches, taint,
  slots). Respell it as a named function, unless an existing function-form
  spec already pins the claim; then retire it as a rival.
- **The claim is about the anonymous body.** Retire it. Pin the refusal
  once per rule 2 shape and rule 3 builtin, not once per retired spec.
- **The claim is about parsing.** Keep it. csc.1-csc.10 pin that a `$( )`
  closer beats DD71 absorb. After this task, `echo $(int x=1)` is refused,
  so assert the new refusal at the declaration, not SB4057 "unterminated".
  cap.22, cap.23 and relex.9 stay parse errors.

Hoisting every body in a scratch tree changed 35 results in 34 subject
programs; via.21 and via.22 share one (journal 714):
- 26 were still rejected, with a different code, message or column:
  - av.c1, av.c2, av.c4, slotty.39, bindscope.41, cf.n19, cf.n20, fs.14;
  - via.21, via.22, via.25, regexresult.37, csfx.7, csc.30, supval.25;
  - 75.212, retkind.28, retkind.29, h128.atpred.6;
  - 86.75, 86.76 and 86.79;
  - 86.81 and 86.82. Hoisted, the body's `s` resolves to the later
    top-level `int s`, so SB5082 becomes SB4030. 86.82's unhandled reads
    show SB5020 first; `--no-taint` reveals its SB4030.
  - 88.29 and 88.30. The hoist appeared to move them from SB4025 to SB5020,
    but their unhandled `$x` fires SB5020 first. With `${x:!}`, the void
    function form still draws SB4025 ("a named function must return a
    status"), so the claim survives for a function.
- atpred.4 and adjresolve.18 were placement artifacts of the conversion;
  they gave DD139 decision 7.
- csc.1-csc.4 compile clean today; see bug-sb5050-capture-writes.
- retkind.31, `$(echo good; return 0)`, compiles clean, and with `return 1`
  the status is silently dropped. The function form draws SB4016. This is
  the gap reject-anonymous-capture-status-returns owned.
- redirproof.37: a DD119 proof at the capture site does not reach a
  function body (SB4030). The function form needs `${path:?msg}`.
- intdisp.4: the body reads its function's slot `B`, and the plain hoist
  drew SB5066. Renumbered to `A` and called as `$(f =B)`, it prints the
  original `5 7 5 8`.

Other specific ids:
- cap.35 becomes rule 7's refusal at a fresh id; retire it. (Journal 716:
  cap.37.)
- ~~cap4075.1 and cap4075.2 (capture_cond.sh:370-375) use `$(a >f; b)`.
  Respell them so the SB4075 claim survives.~~ The `$(a >f; b)` subject was
  cap4075.8 (capture_cond.sh:403); cap4075.1 and cap4075.2 are single
  producers and stay. Journal 716 retired cap4075.8: with one producer, that
  producer is the only possible writer. 88.27 pins the pipeline analog.
- bodyjump.3 and bodyjump.7 (control_flow.sh:1290, 1350) are counted-jump
  subjects of the done bug-counted-jump-crosses-capture-boundary. Their
  capture shapes are refused; retire them, or respell the surviving claim.
  (Journal 716: respelled as bodyjump.8 and bodyjump.9; journal 718 moved
  bodyjump.9 to bodyjump.10.)
- jir.19 (misc.sh:238) pins the IR's `capture` scope owner (`docs/IR.md`
  line 389, DD104), which becomes vacant. (Journal 716: jir.21 pins the
  function owner and a capture node holding only its producer.)
- The six convert.sh outputs follow convert-capture-hoisting if it has
  landed. Otherwise they become refusals, ~~predicted as flips~~ and recorded
  in that task. Re-run the dynamic census first: the convert-713 batch
  (journal 713) may add rows whose output keeps a multi-statement capture,
  such as bug-convert-test-capture-drops-collection-keyword's
  `$(array a; a[0]=1; echo ${a[0]})`. Journal 716 kept them at their ids:
  each asserts its loud SB5113 refusal in the same change, which that task's
  gate accepts, so none flipped. 57.220 and 57.222 still stop at SB4065.

## Inherited from reject-anonymous-capture-status-returns

That task closed as superseded on 2026-12-13, and its preservation
obligations move here:
- bare `return` and fall-through stay legal in functions;
- a named status function keeps its returns, and its call sites keep
  explicit handling or discard, including `$(- status_f)`;
- DD88 named-predicate capture conditions consume the callee's status,
  without carrying condition or suppression context into its body;
- direct integer captures (DD58) and DD101's lookup-status obligation stay.

Do not silently drop a status or turn one into stdout.

## Documentation

When this lands, update the passages that describe anonymous bodies as
current:
- `docs/GUIDE.md` lines 114, 146-148, 185, 236, 276 and 310;
- `docs/IR.md` line 389;
- AGENTS.md's "Named and anonymous body lowering" paragraph;
- `check_cmdsub_reads`'s doc comment (validate.rs), which still says a
  capture "runs in a subshell".

Then drop DD139's "implementation pending" notes, and the "until
enforce-capture-single-producer lands" clauses in the DDs it struck.

Journal 716 did all of this. GUIDE's line numbers above predate that
rewrite.

## Gate

Assert the new code with its distinguishing text, never a bare `-n $err`.
A code with several raise sites needs the message too. Run the SB census in
both directions. Prove the rule by reversion: stub the classification to
accept, rebuild, and count the red specs.

The migration retires many ids, so raise `SPEC_PURGE_MAX` deliberately.
Predict `NEW`, `RETIRED` and `FLIPS` from the disposition table before
sweeping.
