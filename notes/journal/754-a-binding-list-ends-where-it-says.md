title: "A binding list ends where it says"
date: 2026-12-31

# A binding list ends where it says

Change #7 of the thirteen RC blockers (journal 748):
`q-statement-form-residuals`. DG settled its policy on 2026-11-09 (journal
599):

> yes to no extra separators when there are clear boundaries and yes to ;
> after >=1 assignment. a capture followed by an attest should be a unit
> rather than multiple catures in one statement followed by multiple attests

DD71 owns the grammar, DD121 the adjacency and DD53 the converter's
`/usr/bin/env` spelling. At base (3b08f937) a binding ran on into the next
statement. `s=x /bin/echo hi` ran the command and then bound `s`, which reads
like bash's environment prefix and is not one. A declaration's captures could
be attested as a batch after it. DG replied to the brief:

> proceed

## The rule

- **SB4085** (binding needs a separator) is new. One binding or several,
  plain or declared, needs `;` or a newline before the next statement. It is
  reported at the word that starts that statement. Before a command, the
  advice names DD53's `/usr/bin/env NAME=VALUE CMD`.
- **Boundaries that need no separator** are unchanged. They are a completed
  brace body, a function definition, a mutating `(( ))`, an enclosing closer
  and EOF (71.24). A value's own closer is not one: a closing quote, `$((…))`
  or `$(…)` leaves the list open (71.13).
- **An empty value** ends at the space after `=`.
  - `a= x` binds "" and `x` starts a statement, so SB4085 says why.
  - `a= x=2` binds both.
  - `a= (` cannot open a literal.
  - Before `}`, `)`, `;`, a newline or EOF, `a=` is legal. Base read the
    closer in `if /bin/true { a= }` as the value (SB4014).
- **A list of bindings is not an `&&`/`||` operand.** SB4085 points at the
  second binding and offers `cmd && { …; … }`. One binding is still a legal
  operand.
- **A declaration reads each later plain word as a name.**
  - `int n=1 /bin/echo hi` is still SB4014 (invalid name), now with advice
    to end the declaration before a command.
  - A later declarator named after a builtin, SB5092 (name shadows builtin),
    gets the same advice. So does one named after a function, SB4019 (name
    collision).
  - A keyword, a quoted word or a `$` form cannot be a name, so it ends the
    declaration with SB4085, worded for a declaration.
- **Adjacency is per binding** (DD121). Any later binding intervenes, clean or
  not, so only a list's last binding can be attested by the next statement.
  An earlier one is read through `:!`, or its list ends after it. Plain lists
  already behaved this way; declarations did not.
- **A signal window covers one pair** (DD128 rule 11). A signal raised during
  an earlier declarator's acquisition is no longer held until a later
  declarator's attest. See "The signal window" below.

| Program | Before (3b08f937) | Now |
|---|---|---|
| `s=x /bin/echo hi; echo "[$s]"` | `hi`, then `[x]` | SB4085 at `/bin/echo`, with the environment advice |
| `a=one b=two /bin/echo hi`, then reads | `hi`, then `[one][two]` | the same |
| `a= x; echo "[$a]"` | `[x]` | SB4085 at `x`: "`a=` with a space after it has an empty value" |
| `str x=""; a= x=2; echo "[$a][$x]"` | `[x=2][]` | `[][2]` |
| `str a= x; echo "[$a]"` | `[x]` | SB5050 (dead variable) on `x`, now a declarator |
| `a= (1 2)` | SB5055 (collection needs a declaration) | SB4085 at `(`: a literal touches the `=` |
| `/bin/false && a=1 b=2`, then reads | `[][2]`: only `a` was conditional | SB4085 at `b`, with the brace advice |
| `int n=1 /bin/echo hi` | SB4014 at `/bin/echo` | the same, with the advice |
| `str a=$(- getenv HOME) b=clean; attest a …` | compiles | SB5088 (attest not adjacent) |
| the same with `b=$(- getenv PATH)`, attesting `a`, then `b` | SB5088 on `b` only | SB5088 on both |

One row changes the meaning of a program base accepted, without a
diagnostic: `a= x=2` now binds both names, as bash does. Every other row is
now refused. In the other direction, `if /bin/true { a= }` and
`str a= b=2` compile now, though base refused both.

## Choices made while implementing

- **Precedence.** SB4085 is judged at the binding, before the owners that
  judge the whole statement. A prefix spelling therefore gets the environment
  advice where base gave another code:

  | Spelling | Base |
  |---|---|
  | `… \| LC_ALL=C sort` | SB4022 (assignment as a pipeline stage) |
  | `! LC_ALL=C grep …` | SB4025 (not a condition) |
  | `- LC_ALL=C sort …` | SB4076 (`-` has nothing to discard) |
  | `$(LC_ALL=C sort …)` | SB5113 (capture holds one producer) |

  A binding with nothing after it keeps its owner: `! a=1`, `- a=1` and
  `a=1 b=2 && cmd` are unchanged.
- **The operand column** is the second binding, which the message names,
  because one binding alone is a legal operand. `/bin/false || str c=1 d=2`
  is reported at 1:23.
- **A regex mutation** is not a binding, and its payload delimits itself, as
  `(( ))` does. So `v =~ s/a/b/ /bin/echo` stays SB4032 (malformed
  substitution). `v=x v =~ s/x/y/` is a binding followed by a statement and
  needs `;`; base accepted it.
- **No lookup** decides where a declaration ends, as the task requires.
  `str a b` stays two declarators.
- **Spec tools.** The converter roundtrips run `printenv` and `uname -s`.
  They are not in `qemu-spec.py`'s `tools` list (641–645). Nor are
  `/usr/bin/env` and `uname`, which specs and common.sh already run, so I take
  the list as a check rather than the guest's inventory. The QEMU gate has not
  run them.
- **The signal fix**, and the IR content it changes, is covered in "The
  signal window" below.

## The converter

The parser migration deleted the lowerer that held DD53's coercion. Since
then `sash-convert` passed `FOO=bar grep p f` through unchanged, and sash
refused it. The coercion is back, in `sash-convert/src/convert/environment.rs`.

- **An external command's entries** become `/usr/bin/env NAME=VALUE CMD`.
  That holds in a pipeline stage, in a capture and after a leading redirect.
  The insert runs after the command's own rewrites, so a herestring keeps its
  entries: `FOO=3 cat <<< "hello"` becomes
  `echo "hello" | /usr/bin/env FOO=3 cat`.
- **A MANUAL note**, with the line unchanged, marks entries that
  `/usr/bin/env` cannot carry: those before a function (even one defined
  later), a bash builtin or a computed command, and a `+=`, array or
  subscript entry. `read`, `mapfile`, `readarray` and `:` with arguments
  keep their existing conversions.
- **An entry is not a binding.** `inject_attest_hints` no longer emits an
  attest for one. `extract_command_args` no longer takes the prefix for the
  command name, so `v=$(LC_ALL=C uname -s)` gets its automatic attest.
- **tree-sitter-bash 0.25 merges lines.** It parses two or more bindings and
  a newline, even across blank lines and comments, as the next command's
  environment. So base turned `a=1 b=2⏎let x=1` into
  `(( a=1, b=2, x=1 ))`, and a `[[` or `export` after such a list lost its
  conversion. The converter now inserts `;` at those newlines and re-parses,
  then deletes the inserted `;`, so the output keeps the input's spelling.
- **A capture that is not its list's last binding** gets a MANUAL note,
  rather than an attest that could not compile (DD121). Lists get no
  attest-all.
- **Corpus.** Of the repository's 67 `.sh` and `.bash` files, 40 convert
  differently, in about 310 `/usr/bin/env` lines. The other five hunks are
  base misparses the normalization repairs: gate.sh, common.sh, two in
  convert.sh, and trace.sh. Of 44 probe programs, 37 differ, all as intended.

## The signal window

While I checked the task's signal-resolution gate, I found a pre-existing
DD128 bug. Take `str w=$(X) v=$(Y)` followed by `attest v`. Unless `Y` was an
inlined function, a signal raised while `w` was acquired was held until
`v`'s attest.

**Mechanism.**
- Validation recorded the whole declaration's span as each pair's
  acquisition site.
- The planner (`collect_guards` and `source_starts` in signals.rs) takes
  every origin with that span as a candidate start. It walks back from the
  attest to the nearest candidate.
- `lower_body` enters an inlined body with the call's statement span. An
  inlined `Y`'s body entry was therefore a candidate, and the window began
  there. Otherwise it began at the declaration, and so covered `w`.

| Probe | Spelling | Base | Now |
|---|---|---|---|
| p11 | `str w=$(/bin/kill -USR1 $$) v=$(/usr/bin/touch mark)` | held | prompt |
| p12 | `str w=$(first) v=$(/usr/bin/touch mark)` | held | prompt |
| p13–p15 | p11 split in two declarations, or p11 or p12 as a plain list | prompt | prompt |
| p8 | `str w=$(/bin/kill -USR1 $$) v=$(second)` | prompt | prompt |
| p6, p7 | `str w=x v=$(first)` and its single-declarator twin; the signal is in `v`'s own producer | held | held |

**Fix.** A declaration with more than one declarator lowers each declarator
in its own origin. The origin spans from the declarator's start, has the
declarator's target as its source, and is a child of the statement's origin.
Validation records the last declarator's start as the site. A lone
declarator keeps the statement's origin, so single declarations are
unchanged.

**Rejected alternatives.**
- Re-emitting the statement's origin at the last declarator would match too,
  but it claims the statement starts twice.
- A new SSA instruction would need an arm in every total walker.
- Splitting the declaration in the AST would change `--emit-ir`'s structure.

**Consequences.**
- `--emit-ir` gains an origin row per declarator of such a list. The schema
  (v15) is unchanged, so I did not bump the version.
- In such lists, SB5102 (ERR writes inherited binding) and SB5103 (immutable
  scratch modified) cite the declarator's start rather than the statement's.

**The check fails closed.** When the planner finds no start for a guard, the
guard stays inert. `ssa_taint` reads the planned deferral after planning (lib.rs 236
and 242), so the unguarded read is refused. Stub K cleared the candidates, and
sigguard.3's program became SB5020 (tainted use without attest) instead of
an unattested read. A mismatched span can cost a refusal, never safety.

## Specs

| File | Ids | Modes | Rows |
|---|---|---|---|
| errors.sh | 71.10–71.24 | both | 30 |
| taint.sh | bfb.39–bfb.42 | both | 8 |
| terminal.sh | sigguard.17–sigguard.19 | both | 6 |
| convert.sh | 57.264–57.268 | native | 5 |

- **Changed fixtures.**
  - commands.sh fd.11: SB5011 (command not found) became SB4085.
  - types.sh lit64.5: `int n=;` was SB4014 and is now SB4030 (string assigned
    to int), as `int n=""` already was.
  - errors.sh csfx.19 now pins SB5011 at 1:31, because the `2` after a
    completed brace body starts its own statement.
- **Prediction**: NEW=49, FLIPS=0, RETIRED=0, a total of 15930 (8200 native,
  7730 C).

## Controls

- **Census.** First, every spec file standalone in native mode: only fd.11
  and lit64.5 changed. Second, a twin census comparing full diagnostic text
  at base and now over 8,912 compiler invocations. 22 differ:
  - 3 intended: fd.11, lit64.5, and scope.sh's `int n=1 /bin/echo hi`
    gaining the advice;
  - 19 artifacts of the census wrapper in cli.sh: its `-o` renaming,
    temporary names, and the same-file and remove-output checks.
- **Base binary.**
  - Of the 24 ids written before the signal fix, 20 fail.
  - 71.12, 71.24, bfb.41 and bfb.42 pass; they pin preserved behaviour.
  - sigguard.17 and .18 fail in both modes, and .19, the held case, passes.
- **Reversion stubs**, each against the new binary:

  | Stub | Disables | Red |
  |---|---|---|
  | A | `begins_statement` | 71.10, 71.11, 71.13, 71.14, 71.15, 71.20, fd.11 |
  | B | `binding_list_operand` | 71.19 |
  | C | the empty-value clause | 71.15, 71.17 |
  | D | `stmt_taints`' declaration arm | bfb.39, bfb.40 |
  | E | the `/usr/bin/env` insert | 57.264, 57.266, 57.267 |
  | F | the newline normalization | 57.267, 57.268 |
  | G | the mid-list note | 57.268 |
  | H | `manual_reason` | 57.265 |
  | I | per-declarator origins | sigguard.19, both modes |
  | J | the validation site as the statement's span | sigguard.17, .18, both modes |

  Stub K is the fail-closed diagnostic above, not a gate.
- **Gate**: `NEW=49 mk -p 1 gate` passed. Rows 9059831–9075760 hold 15930
  checks: 15906 passing, 24 skipped, none failing. It found 49 first-ever ids,
  as predicted, with no flips or retirements. Units are unchanged: 325
  compiler, 34 convert, 36 expand.
- **At commit.** The hook's complexity gate refused four functions this
  change modified, each above 3× the mean cognitive complexity (4.06):
  - NameGuard's `check_stmt` (cc 11, cog 9) lost its declaration arm to
    `check_declaration`;
  - `parse_binding_value` (9, 9) became an emptiness predicate,
    `binding_value_is_empty`, and a collection helper,
    `parse_collection_value`;
  - `parse_declaration_assignments` (7, 6) moved its continuation test into
    the loop condition, `declarator_follows`;
  - `parse_simple_or_assignment` (7, 6) moved its binding branch to
    `parse_binding_statement`.

  None changes behaviour, and no touched function is now above cog 3.
  rustfmt also reflowed two converter lines. A second gate,
  `NEW=0 mk -p 1 gate`, passed on that tree at rows 9075761–9091690: the same
  15930 checks and counts, with no first-ever ids, flips or retirements.
- **Not mine.** `sash-rt/src/lib.rs:2049` is not rustfmt-clean at base. The
  hook checks only sash, sash-convert and sash-expand, so I left it.

## Filed

- **bug-asymmetric-eq-binds-in-declarations** (P3, rc: want). DD100 makes
  `=x` a plain word, yet `str a =x`, `int n =3` and `a[1] =z` bind.
- **bug-convert-quoted-slash-pattern-misparse** (P3, rc: want).
  tree-sitter misreads `${s/'a/b'/x}`, and the converter then silently
  rewrites later single-quoted strings. Found through trace.sh:179.
- **bug-convert-output-fails-to-compile**, rows:
  - at1: a one-line function's attest lands outside its body;
  - ac1: a tainted capture used as an argument is never hoisted;
  - ac2: `FOO=$(whoami) printenv FOO` becomes an `/usr/bin/env` operand,
    which is SB5020.
- **bug-parse-error-in-block-cascades-sb4072**, rows b1–b5: SB4072 (`}`
  closes nothing) cascades after an SB4085 inside a block.

## Hand-off

#8 of the thirteen, [`exec` in captures](../tasks/q-exec-in-capture.md), is
next.

## Notes updated

- DD71: rule 3's separator and rule 4's boundaries are enforced by SB4085.
  The struck claims point here.
- DD53: SB4085, and the converter coercion with its MANUAL cases.
- DD68: the brace-body boundaries are enforced, and 71.24 pins the closers.
- DD70: csfx.19 pins SB5011 at the `2`.
- DD121: per-binding adjacency in declarations (bfb.39–42) and the signal
  windows (sigguard.17–19).
- DD128: rule 11 makes each binding its own pair. The body records the fix
  and its fail-closed property.
- docs/IR.md: per-declarator origins.
- Tasks: q-statement-form-residuals closed as pushed, a pointer in
  q-unreachable-statements, and the new tasks and rows above.
