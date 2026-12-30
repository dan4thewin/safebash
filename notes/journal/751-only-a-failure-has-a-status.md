title: "Only a failure has a status"
date: 2026-12-30

# Only a failure has a status

Change #3 of the thirteen RC blockers (journal 748):
`q-arith-test-statement-status`. DG reasoned from DD55's abort. An unchecked
failure aborts, so no failing status survives unhandled. That makes
`$(status)` meaningful only in a branch entered after a caught failure, or in
ERR, and, as he recalled, only first in that branch. He also proposed that an
arithmetic condition be a truth value: `if (( n ))` becomes
`if (( n != 0 ))`.

He asked what I meant by "every refused read is a constant 0", since such
reads are rejected. The phrase described what those reads returned before
this change. After it, they are compile errors. He ruled:

> yes to narrowing and booleans with sub-rules

## The rules

**Only a caught failure has a status** (DD55 rule 4). A status read (`$?`,
`$(status)`) is legal only as the first expression evaluated in a branch
entered on a caught failure, and at ERR/EXIT entry. The branches are:
- an `else` body;
- an `elif` condition;
- `||`'s right side;
- an `until` body.

The failure must report a status of its own. Every command that can fail
there must be a function call or an external command, and none may be
negated. Anywhere else the read is SB5012 ("status not available"), with
the reason:
- a success branch has no status: a then body, `&&`'s right side, a
  `while`/`for` body, a dispatch arm, and an `if !`'s then body;
- a position a loop repeats has none;
- a status never carries between statements;
- a capture or call that may run before the read clobbers it.

A read does not consume the status within its statement: `echo "$? $?"` in
an else body prints `3 3`.

The latches follow the same evaluation order (DD126 rule 4). A call that may
run first clobbers `$(getcpid)`. A call or a `wait` clobbers
`$(waitstatus)`. Either clobber is SB5094 ("latch not available").

**An arithmetic condition is a truth value** (DD31 rule 6). A truth value is
a comparison, or `&&`/`||`/`!` over truth values. A ternary's three parts and
a comma's final part must be truth values too. A constant condition is `:`
or `! :`. The sub-rules:
- A write leaves no status, so `-` on an arithmetic statement is SB4014
  ("`-` has nothing to discard").
- A bare test or calculation is SB5007 ("arithmetic result unused").
- In a statement comma, each non-final part must be a mutation. The final
  part is checked as a statement of its own.

`until` used to lower as `while !`, so its body read the negation's status,
which was 0. Now it inverts only the branch, and its body reads the
condition's own status.

| Program | Before (8bce0798) | Now |
|---|---|---|
| `int a=0; (( a ))` | ran | SB5007 "value a as bare statement has no effect" |
| `int a=0; (( a + 1 ))` | ran | SB5007 |
| `int n=0; - (( n += 1 )); echo $n` | `1` | SB4014 "`-` has nothing to discard on an arithmetic statement" |
| `/bin/true && echo $?` | `0` | SB5012 |
| `int a=0; if (( a )) { echo y } else { echo n }` | `n` | SB5007 "an arithmetic condition must be a comparison, or `&&`, `\|\|`…" |
| `int a=0; (( a, a++ )); echo $a` | `1` | SB5007 "non-final comma expression a must be a mutation" |
| `if /bin/false { echo t } else { echo $? }` | `1` | `1`, still legal |
| `fn f { return 3 }` then `if ! f { echo $? }` | `0` | SB5012 |
| 31.13's `int x=0; (( x = 0 )); _=$x; echo $?` | `0` | SB5012 |
| `fn f { return 3 }` then `until f { echo $?; break }` | `0` | `3`, the condition's own status |

## Where SB5012 fires

There is one diagnostic code with eight reasons. Every spec that pins a
reason asserts its text.

| Reason | Example | Message says | Pinned by |
|---|---|---|---|
| no command yet | `echo $?` as the first statement | "no preceding command" | as.1, cov.15, cov.91 |
| discarded | `- /bin/false`, then `echo $?` | "explicitly discarded" | 55.15, 55.148, 55.149 |
| scope ended | `echo $?` after an `if … else …` | "the preceding handling scope has ended" | diagmsg.2 |
| sequential | `/bin/true`, then `echo $?` | "does not carry past the statement that set it" | st.9, st.10, st.15, st.16, 31.196, cap.103, cov.353 |
| success only | `if /bin/true { echo $? }` | "runs only when its condition succeeds" | st.4-st.7 |
| uninformative | `if [[ $v == b ]] { … } else { echo $? }` | "may report no status of its own" | st.8, st.11-st.13 |
| loop repeats | `else { for x in a b { echo $? } }` | "a loop repeats this position" | st.14 |
| clobbered | `else { echo "$(t)" $? }` | "a capture or call that may run before this read" | as.10, as.13, as.17 |

The first three reasons predate this change. All eight were re-probed on the
final binary.

## Choices made while implementing

- **One walker.** `validate/status_flow.rs` (845 lines) replaced 35 functions
  in validate.rs: the `check_dq_*` family and the latch checks. It walks each
  statement in evaluation order (DD86, journal 580):
  - an index before its value;
  - operands left to right;
  - each ternary alternative from the state after its condition.

  Clobbering is monotone. Within a statement, a call or capture that may run
  before the read on any path clobbers it. The same two operands are legal in
  one order and SB5012 in the other (as.9 and as.10). An unordered check
  would refuse the legal order too.
- **`until`** lowers through a new `BuiltinCmd::InvertBranch`. It flips only
  the test result, whereas `!` (`NegateTestResult`) also flips the status.
  - Native: `emit_invert_branch` in codegen/dispatch.rs.
  - The C oracle: `__test_result = 1 - __test_result;`.
  - IR: version 15 adds the builtin `invert_branch` (docs/IR.md).
- **The converter.** sash-convert's new `arith_conditions.rs` adds the
  comparison bash leaves implicit:
  - `(( n ))` becomes `(( n != 0 ))`, and `(( !n ))` becomes
    `(( n == 0 ))`;
  - a looser operator gets parentheses: `(( (a & b) != 0 ))` and
    `(( (a ? b : 0) != 0 ))`;
  - a constant condition becomes `:` or `! :`;
  - in a comma, only the last element is converted.

  It applies to `if`/`elif`/`while`/`until` conditions, C-style `for` tests,
  and `&&`/`||` operands whose status is consumed. Its `is_boolean` mirrors
  the compiler's `is_arith_boolean`. It does not hoist an assignment out of
  a condition. cv751.11's output `(( (c = a - 5) != 0 ))` is refused by sash
  with SB5007 "mutation of c not allowed in condition".
- **A discard inside a capture.** `t=$(- cmd); echo $?` reports "does not
  carry past the statement", not "explicitly discarded", because the `-` is
  inside the capture (cap.103). Both texts are accurate, so I kept the
  walker's.
- **A barrier stays a barrier.** I tried converting
  `lower_arith_test_stmt`'s `unsuppressed` barrier into an ICE, then reverted
  it. Legal list-reach forms reach it, for example
  `- /bin/false && (( n != 0 )) && echo A`. Source `- (( … ))` is SB4014
  now, so noreach.14 moved onto list reach to keep testing the barrier.
  reject-nonadjacent-suppression records when the ICE becomes possible.
- **`is_arith_boolean`'s comma arm** is `unreachable!`. The parser refuses a
  parenthesised or nested comma with SB4020 ("malformed arithmetic") on base
  and now (probes cm1-cm8). A top-level comma's final part is split off
  before the check. `should_panic` tests pin the arm. This came from the
  boolcomma stub, which turned nothing red.
- **Kept ids.** Where a spec's claim survived and only its vehicle used a
  refused form, the spec kept its id with a new program:
  - 31.23, 31.186;
  - predcap.3, dd101.6, lazy.8, cforir.6, cforir.20, capext.19 and the
    mkdtemp ids;
  - cov.351, cov.353;
  - errtry.16, errtry.17, cap.77, cap.79, peel.33 and exh.*;
  - regexresult.1, 2, 4, 5, 8, 10 and 22, atteststatus.1 and 2.

  31.57 and cov.2 now assert their own messages.

## Consequences

- On the programs where both apply, SB5012 masks SB4016 ("unhandled function
  status") and SB4018 ("unconsumed status"), as it did on base.
- **Capture hoisting** (q-capture-hoisting-order):

  | Row | Base | Now |
  |---|---|---|
  | row 1 `/bin/sh -c "exit 3" \|\| echo "[$?]" "$(t)"` | `[0] ` | `[0] `, still open |
  | row 2, the capture before the read | ` [0]` | SB5012 |
  | ev13 | ` in=0` | SB5012 |
  | ev14 | `in=3` | `in=3`, correct |

  The same-word `"$(- t)$?"` is SB5012 too. Row 1 still prints `[0]`
  because the capture is hoisted before the read.
- **The int-value-call leak persists**
  (bug-int-value-call-leaks-into-status). A program ending
  `_=$(( (count) ))` exits 7, and EXIT's `$(status)` reads 7.
- **The list-reached `-`.** Every adjacent `-` on arithmetic is SB4014,
  including R2's `- (( n = … ))`. A `-` that reaches arithmetic through its
  list still loses R2's operand failure, as at base.
  reject-nonadjacent-suppression owns that.
- **Group refusals** (bug-arith-comma-classified-compound). `- (( a++ ))` is
  SB4014. d02 is still SB4023 ("`&&`/`||` on a compound"), because the parser
  refuses the comma list before the `-`.
- **DD126.** A `while` body has no `$?`, so `waitstatus` is the only way to
  read a reaped child's status.
- **DD103.** A bare `(( zz ))` is SB5007 before the name is resolved.
  `if (( zz != 0 ))` still reports SB5031 ("name assigned nowhere").
- **Docs.** I found no invalid `if (( n ))` spelling in the tracked docs or
  examples. The tour's 75 snippets pass.
- **sash-cpp examples.** Seven example sources fail to compile:
  - SB4018: file, record, regex and rewrite;
  - SB5067 ("taint escapes function"): lifecycle, pipeline and
    stream_report.

  The base binary fails the same seven with the same codes, so the drift
  predates #3. Neither `mk gate` nor sash-cpp's slice-test compiles them.
  Filed as bug-cpp-examples-stale-sources.

## The C++ side of #1-#3

The transpiler had not followed #1 (journal 749), #2 (journal 750) or this
change, so all three were brought over here.
- **Wire.** wire.rs, consumer.py and generated.py expect version 15.
- **`until`.** control.rs emits `!(cond)` with no status projection, so the
  body reads the condition's own status, as native does.
- **Discarded redirect setup.** statements.rs counts `Use::Discard` as
  handling a recoverable redirect-setup failure (DD130). Native has done this
  since journal 746. exec-setup's pin was removed. DD140.14 and two stale
  sash-cpp/README.md claims now say that discard drops it.
- **DD143.** The header checks follow it, and the group fixtures use the
  comma carrier. 40 generated `.sb` fixtures changed.
- **Open questions.**
  - The consumer still refuses a comma statement, and a comma condition
    outside a C-style `for` header.
  - DD143's `while (true)` fallback may be unreachable. I did not verify
    that, so I kept it.
- **FLAG for DG.** An unhandled pipeline-stage redirect failure exits 2 in
  C++ and 1 natively. DD140.03 ("other setup errors do not acquire a new
  numeric projection") and sash-cpp/README.md's setup-error policy document
  status 2, so 2 may be deliberate. cpp-language-completion.md carries it.
- **Harness** (`mk -p 1 slice-test` from sash-cpp/, outside `mk gate`):
  - fmt and clippy are clean;
  - 106 runtime checks ok, with no failures;
  - 246 native shared-contract;
  - 313 consumer boundary;
  - 4 regex validator I/O;
  - 247 generated C++.

## sash-trace

`cd sash-trace && mk -p 1 test` was failing before this change.
- **print.rs** escaped only `is_control()` characters, so its output tripped
  SB4081 ("invisible character") on srctext.7 and srctext.8. It had been
  broken since journal 739. An `unseen(c)` predicate now drives the
  escaping. It covers controls, U+2028/U+2029 and the Unicode 15
  DEFAULT_IGNORABLE table, mirroring legible.rs.
- **A control.** cli.py's new `unseen_controls` check is red on the old
  print.rs and green on the fix.
- **known-exceptions.list.** Two hashes followed their specs' new sources:
  - ex.46: e19921ee0cb2de4e → 69a88790025bdaf4;
  - ex.47: 882bdf9d560c7aad → 4fbb53c366217814.

  exh.2 (33761eb342f23106) was added; it had been unlisted since c1433ccd.
- **Result**, in about 69 s:
  - cli 10/0;
  - roundtrip ok 3862;
  - trace compile 3856, plus 6 allowed;
  - execute 3783 ok, 73 nondeterministic, 6 allowed.

## Specs

| | Ids | Rows |
|---|---|---|
| Added | 67 | 123 |
| Retired | 8 | 16 |

- **Added**:
  - arithmetic.sh:
    - 31.196, a write's status does not carry;
    - 31.197-31.209, comma parts in every position;
    - 31.210-31.221, truth-value conditions and how they compose;
    - 31.222-31.225, `-` on a write or comparison, and a bare test or
      calculation;
    - as.9-as.17, evaluation order, including the latches;
  - errors.sh: st.1-st.16, where a status may be read;
  - misc.sh: cap.103;
  - convert.sh: cv751.1-cv751.11, native-only. Each pins the converted text
    and round-trips it through bash and both backends.
- **Retired, with where each contract went**:

  | Retired | Now |
  |---|---|
  | 31.13 | 31.196 |
  | 88.4 | st.6 |
  | 88.15 | st.7 |
  | diagmsg.3, diagmsg.4 ("already consumed") | st.3, st.9 |
  | nonvoid.3 | st.10 |
  | lookup.55, lookup.56 | st.15, st.16 |
- **Migrated**:
  - 31.23 and cov.351 read an `exit 3`;
  - 31.191 is `if (( (a++), a > 0 ))`;
  - cov.259 is `(( (a+=2), b = 1 ))`.

  In all, 22 spec files changed.
- **Prediction**: NEW=123, RETIRED=16, FLIPS=0, for a total of 15841 (8153
  native, 7688 C). I first predicted 121 new rows and corrected it to 123 by
  recounting the ids per file and mode.

## Controls

- **Base binary** (journal 750's, 8bce0798):
  - arithmetic.sh, native: 33 of the 39 new ids fail. The six that pass are
    legal forms whose contracts already held: 31.221, as.9, as.11, as.12,
    as.14 and as.15;
  - errors.sh: 14 of 16 fail. st.1 and st.3 pass, because those reads were
    already legal;
  - cv751: 11 of 11 fail;
  - cap.103 fails in both modes.
- **Stubs**: 22 reversion stubs, applied one at a time. The unstubbed build
  of the same harness turned nothing red.

  | Stub | What it disables | Red |
  |---|---|---|
  | seq | the sequential refusal | 31.196, as.4, st.9, st.10, st.15, st.16 |
  | success | the success-branch refusal | st.4-st.7 |
  | uninf | the uninformative refusal | st.8, st.11-st.13 |
  | loop | the loop refusal | st.14 |
  | clobber | the clobber refusal | as.10, as.13, as.17 |
  | latch | latch clobbering | as.16 |
  | order | operand order (reversed) | as.9, as.10, as.15, as.16 |
  | until | `until`'s entry state | st.2 |
  | else | an else body's failure state | 34, including st.1, 3, 8, 11-14 and many 55.x |
  | rule6 | DD31 rule 6 | 31.210-31.220 |
  | comma | comma-part mutation | 31.197-31.207, plus 17 older ids |
  | bare | the bare test/calculation refusal | 31.208, 31.209 |
  | dash | SB4014 on arithmetic | acm.13 at first; 31.222 and 31.223 once added |
  | operand | a write as an operand | 17 older SB4020 ids |
  | cvbool | the converter's comparison | cv751.1-cv751.11, 57.163 |
  | tern | ternary alternatives' start state | as.11 |
  | idxorder | index before value | as.12-as.14 |
  | booland | `&&`/`\|\|` composition | 31.221, 31.132 |
  | boolnot | `!` composition | 31.221 |
  | boolternary | ternary composition | 31.221 |
  | boolparen | parenthesised truth values | 31.221, aclose.9, aclose.10 |
  | boolcomma | a comma's final part | none at first; see below |
- **Gaps the stubs found**, all fixed:
  - `-` on a write or comparison had no pin. 31.222 and 31.223 pin it.
  - The boolcomma stub turned nothing red. Its arm became `unreachable!`,
    pinned by `should_panic` tests.
  - A plain bare test or calculation had no pin of its own. 31.224 and
    31.225 pin them.
- **Standalone**: arithmetic.sh was 614/614 before 31.224 and 31.225 were
  added. errors.sh was 870/870 and misc.sh 218/218.
- **Gate**: passed at rows 9012232-9028072. It ran 15841 checks, 8153
  native and 7688 C; 15817 passed and 24 C checks were skipped. Its 123
  first-ever ids are the predicted 67: 56 in both modes and the 11
  native-only cv751 ids in convert.sh. Its 16 retirements are the
  predicted 8 in both modes. Both were checked by identity as well as by
  count. There were no flips, failures or ghosts. The compiler, converter
  and expand units pass 322/34/36.

## Hand-off

#4 of the thirteen,
[discarded-status consumers](../tasks/reject-discarded-status-consumers.md),
is next.

## Notes updated

- DD amendments, with superseded text struck in place:
  - DD55: rule 4 is rewritten, and a section explains why only a caught
    failure has a status;
  - DD31: rule 6 and a section on why conditions are truth values;
  - DD126: rule 4 follows evaluation order, and a `while` body has no `$?`;
  - DD88: a negated capture condition has no status in either branch.
    88.4 and 88.15 are retired;
  - DD139: as.17 closes q-capture-hoisting-order's second row;
  - DD140.14: source discard drops redirect-setup failure, in C++ as well;
  - DD24, DD71 and DD103: their examples and enforcement status;
  - DD104: the IR is version 15.
- docs:
  - SPEC-outline.md 6.8, 6.8.1, 8.2, 8.3 and 8.3.2 state the new rules;
  - the tour says where `$(status)` is available, and its README was
    regenerated;
  - sash-cpp/README.md: discard drops redirect setup (two places);
  - version 15 in AGENTS.md, README.md, docs/GUIDE.md, docs/IR.md and
    status.md.
- AGENTS.md also gained a `validate/status_flow.rs` entry and where
  sash-cpp's tests run.
- Tasks:
  - closed as pushed: q-arith-test-statement-status and
    bug-arith-comma-nonfinal-part-unchecked;
  - new: bug-cpp-examples-stale-sources;
  - journal 751 sections: bug-arith-comma-classified-compound,
    bug-int-value-call-leaks-into-status, q-capture-hoisting-order,
    reject-nonadjacent-suppression and the cpp-* tasks;
  - ownership updates: q-suppression-and-stage-residuals,
    q-suppression-reach-residuals and reject-pointless-statements.
