title: "The first word decides"
date: 2026-12-20

# The first word decides

[Journal 727](727-the-calls-decide.md) filed
[sexpr-call-signed-operands](../tasks/sexpr-call-signed-operands.md): inside
`$(( ))`, `(f -5)` parsed as `f() - 5`, and `(g 1 -5)` passed one argument,
`1 - 5`. DG ruled:

> the sexpr is badly wrong. in arith context, a set of parens starting with
> an int returning function should pass whitespace-separated args to the
> function. a nested set of parens would be an expression to evaluate
> before passing. each argument must be or evaluate to a single number
> before passing to the function. is this fully coherent?

I judged it coherent and named three forks, which he settled:

> F1: first-token; F2: strict; F3: one word, no paren group

This entry implements the ruling as
[DD#58](../decisions/DD58-int-function-capture.md) rule 9, on the branch
`dd141-named-parameters`. DD#58's subsection "The first word decides; an
argument is one value" holds the rule, a before-and-after table, the
refusals with their specs, and the choices made in implementation. This
entry records how it was built and checked.

What a program now looks like, measured on the final binary. The first
three lines print `-1 -3 2`; each of the last three is refused on its own:

```sh
fn add(x, y) -> int { return $(( x + y )) }
(( i = (add 3 -4) ))        # the sign belongs to the number
(( j = (add (i - 1) i) ))   # an expression argument is parenthesized
(( k = ((add 1 2) - 1) ))   # an operator on the result goes outside the call
(( i = (add 3 - 4) ))       # SB4020: expected an argument for `add`, found `-`
(( i = (add i-1 2) ))       # SB4020: `i-1` is not a single value
(( i = (add-1 2) ))         # SB4020: `add` is followed by `-`
```

## Parse

**Two passes.** Whether `(name …)` is a call now depends on every function
the program defines, and a call may precede the definition it names (sx.74).
`parse()` therefore runs `parse_items` twice. The first pass carries
`FnNames::collecting()` and parses no arithmetic: `parse_arith_str` returns
`Literal(0)`. Its program's `function_defs()` supply the names, and the
second pass carries `FnNames::knowing(names)`.

`FnNames` (lexer.rs) holds the names in an `Rc<BTreeSet>`, and
`is_callee` adds the compiler-owned names (`resolve::arith_denotation`).
`Scanner::with_origin` takes it as a required argument, so a nested scanner
cannot be built without its parent's names. That covers a command
substitution's scanner, a string's and the tail re-lex. `Scanner::new` is
now test-only.

`assert_names_known` is an ICE check that both passes saw the same
top-level functions. Its unit test is
`names_known_rejects_a_name_the_program_does_not_define`. The invariant
holds by construction:

- `function_defs()` yields only top-level definitions, the only ones SB5071
  accepts, and no arithmetic contains one.
- Every parse-time consumer of an arithmetic parse either wraps the result
  or applies a check that `Literal(0)` passes. Those checks are
  `expansion_mutation_brief`, `reject_nested_mutation` and
  `lower_arith_command`'s classification.
- So the first pass's diagnostics are a subset of the second's.

**The collector keeps gaps.** `scan_arith_content` gathers `$(( … ))` text
from the shell scanner. It used to keep a space only where
`needs_separator_space` allowed one, which was never before `(`, `)`, `))`,
`;` or a newline. So `(f (a))` reached the arithmetic parser as `(f(a))`,
and a call across lines lost its line break. Now every gap survives as one
space (`push_gap`, `keeps_gap`). `tokenize_arith` also returns each token's
byte range, so the parser can tell `(f -1)`, `(f - 1)` and `(f-1)` apart.

**The grammar.** `try_parse_sexpr` skips DD#94 terminators, trivia wherever
an operand is owed, and reads the name.
- **A callee.** A function or a compiler-owned name starts a call whatever
  follows it. If the next token is written against the name, the result is
  `name_glue_error`.
- **Any other name.** It starts a call only in `(x)` or beside an operand,
  `(x 3)` (`opens_unknown_call`), so validation still names the unknown
  function (SB5011). Otherwise the group is grouping.
- **The arguments.** `parse_call_args` and `at_call_arg` skip line breaks
  and refuse `;` and `,`. `parse_call_arg` reads one operand
  (`parse_prefix_atom`) or a signed literal, a `-` written against a
  number. A token written against the argument raises `not_one_value`.
- **The 64-bit minimum.** `-9223372036854775808` reaches `parse_unary`'s
  existing peephole, which folds it (sx.72).
- **Choosing the message.** `call_arg_error` handles a token that cannot
  start an argument, trying in order:
  - `complete_call_error`, for an intrinsic already at full arity;
  - `not_one_value`, for a word of several tokens;
  - SB4045 via `word_operand_error`, for the operand of `len` or `strlen`;
  - "expected an argument", with `result_hint`'s `((f) - …)`.

Every refusal is reported at the `$((`, like the other arithmetic parse
errors.

## Validate and lower

- `arity_phrase` moved from validate.rs to ssa.rs, so the parser's
  `complete_call_error` and validation's SB4045 describe arity alike.
- `word_operand_complaint` (ssa.rs) is SB4045's text for a `len` or `strlen`
  operand. Validation's `arith_operand_shape_complaint` uses it for an
  operand of the wrong shape, `(strlen (s+1))`. The parser uses it for an
  operand of more than one word, `(strlen s+1)`.
- `intrinsic_operand_kind` (transform/expr_handlers.rs) no longer unwraps
  `Paren`. That unwrap is what made `(strlen ($s))` measure `$s`; it is now
  SB4045 (F3).
- Three bindings.rs unit fixtures spelled `(strlen ($x))` and now spell
  `(strlen $x)`.
- `parse_arith_str` is `pub(super)`. It now needs `FnNames`, and nothing
  outside `parse` called it.

## Specs

`spec/arithmetic.sh` gains sx.71-sx.90 (plan 547 to 567), dual mode, so 40
new ids. spec.db held no rows for them: gate 1 counted sx.71-sx.89's 38 as
first-ever, and gate 3 sx.90's two.

| Ids | Group |
|---|---|
| sx.71-sx.75 | accepted: signed literals, the 64-bit minimum, a call across lines, a call before its definition, the recommended rewrites |
| sx.76, sx.77 | arity, SB5042 and SB5043 |
| sx.78, sx.79 | an operator where an argument belongs |
| sx.80, sx.81 | an operator after a complete intrinsic call |
| sx.82 | a `len` operand that is not one word |
| sx.83-sx.86 | an argument that is not one value |
| sx.87 | a name written against what follows |
| sx.88, sx.89 | `;` and `,` |
| sx.90 | accepted: a `;` before the name is DD#94 trivia |

SB4020 is raised at many sites, so every refusal asserts its full message.

Changed in place:

- **sx.27,** `(strlen ($s))`, now expects SB4045 instead of 5. I flipped
  the contract under the same id rather than retiring it.
- **Four programs** used a spelling the rule refuses and were rewritten.
  Each tests something else, so its assertion is unchanged:

  | Spec | Before | After |
  |---|---|---|
  | 81.61 | `(f ${1:?}-1 9)` | `(f (${1:?}-1) 9)` |
  | 141.7 | `(fact n-1 n*acc)` | `(fact (n-1) (n*acc))` |
  | atint.23 | `(strlen (($t)))` | `(strlen $t)` |
  | atint.34 | `(strlen ($t))` | `(strlen $t)` |
- **`arith_literals.sh`:** a comment that cited sx.27's old behaviour.

## Negative control

On the base compiler (`3b0c0deb`), 19 of the 20 new specs are red. The one
that passes is sx.75, which pins the spellings the diagnostics recommend
and is designed to pass on both, as its comment says. sx.27's new
assertion is red on base too. sx.90 is also red on the binary with the
wrong fix described under Findings, and only sx.90 is.

## Corpus

To find what else the narrowing reaches, I harvested 7,580 distinct `-c`
programs from a native run of every spec file. I compiled each with
`--emit-ir` and compared exit status, full stderr and the IR's sha256
between binaries.

- A binary with only the `FnNames` threading, and no grammar change,
  matched base on all of them.
- The gate-1 binary (`4234f5c0`) differed from base on exactly five
  programs, the five specs above whose spelling the rule refuses:

  | Spec | Program | Base | Rule 9 |
  |---|---|---|---|
  | 81.61 | `(f ${1:?}-1 9)` | SB5043 | SB4020, plus a false SB4072 |
  | sx.27 | `(strlen ($s))` | prints 5 | SB4045 |
  | 141.7 | `(fact n-1 n*acc)` | compiles | SB4020, plus a false SB4072 |
  | atint.34 | `(strlen ($t))` | compiles | SB4045 |
  | atint.23 | `(strlen (($t)))` | SB5020 | SB4045 |
- The final binary (`0abd2f2b`) matched `4234f5c0` on all 7,580. The
  corpus predates sx.90; its program, `(; g 2 5)`, prints 10 on both.

## Complexity

Running the pre-commit hook on the staged tree flagged
`scan_arith_content` at cc 5, cog 6. The bar is 3× the mean, and the
cognitive bar was 4.19. Extracting its gap handling as `push_gap` (cc 3,
cog 2) left it at cc 3, cog 3.

## Findings

- **A `;` before the name, which I misread.** Drafting this entry, I saw
  `try_parse_sexpr` skip a `;` before the name as well as a line break,
  where DD#58's veto list said line breaks. So `(; g 2 5)` printed 10, and
  base had refused it with "expected `)`". I took that for a slip in the
  code: I made it skip line breaks only, added sx.90 asserting the refusal
  and started gate 3. Then I read `parse_prefix`. DD#94 rule 2 makes a `;`
  or a line break a continuation wherever an operand is owed, and a group
  owes its content, as `(; 3)` = 3 shows on base and branch alike. The code
  had followed DD#94, and the veto item was too narrow. I stopped that gate
  before it recorded a row, restored the code and rewrote sx.90 to pin
  `(; g 2 5)` = 10.
  - Stopping the shell did not stop the gate. Its `timeout` had been
    reparented to init, so I killed the process tree by PID. `run.sh`
    writes its rows at the end of the sweep, and spec.db held none past
    gate 2's block.
- **Hoisting,** two pre-existing bugs that predate rule 9:
  - `fn f(n) -> int { return $(( n + 1 )) }; int x=0; (( (f (x=7)) ))`
    panics at `transform/expr_handlers.rs:715` ("arith mutation in a value
    context is rejected by validate (SB4020) or hoisted…").
  - `int x=1; (( x + (x=-1) )); echo "rc=$? x=$x"` prints `rc=0 x=-1`,
    where bash prints `rc=1 x=-1`. The write runs before the read, so the
    sum is -2 rather than 0, and the statement's status follows its value.

  Base behaves identically. Rule 9 refuses one more spelling of the panic:
  `(f x=7)` was the same ICE on base and is now SB4020 (sx.86). Gate 3 of
  [q-arith-test-statement-status](../tasks/q-arith-test-statement-status.md)
  (DG, 2026-11-08) already rules that a write used as another expression's
  operand is rejected, so the fix is settled. It is journal 729.
- **The SB4072 cascade.** New parse errors inside a function body bring the
  false SB4072 that
  [bug-parse-error-in-block-cascades-sb4072](../tasks/bug-parse-error-in-block-cascades-sb4072.md)
  already describes. Its rows a1-a4 record them. `(strlen +x)` in a
  function got worse (a3): validation's SB4045 alone became the parser's
  SB4045 plus the false SB4072. The recovery approach awaits DG's ruling.
- **The converter.** `${#a[i + 1]}` converts to `$(strlen ${a[i + 1]})`,
  which is SB4041, and `${#a[i+1]}` to a form that is SB4030. Bash prints 3
  for both. The output is the same at `3b0c0deb`. Recorded as ln1 and ln2
  in
  [bug-convert-output-fails-to-compile](../tasks/bug-convert-output-fails-to-compile.md).
- **SPEC-outline had missed DD#141.** Added.
- **`(strlen s)` measures the text "s".** DD#102 rules 1 and 3 make a bare
  word literal text, in the call spelling too, so this is deliberate and
  not filed.

## DDs, docs and tasks

- **DD#58:** rule 9 rewritten, and the subsection above, with its veto
  list.
- **DD#141:** rule 7 now says each operand is one arithmetic value.
- **docs/SPEC-outline.md:** 10.4.4-5, 10.5.5 and 10.6.5.1-3, and DD#141's
  entries.
- **Tasks closed as decided:** `sexpr-call-signed-operands`, and
  `uncalled-function-undecided-types`. For the second, DG ruled "uncalled
  functions should simply be rejected like unused variables".
- **Tasks filed:**
  [reject-uncalled-functions](../tasks/reject-uncalled-functions.md), which
  awaits DG's definition of "called", and
  [arith-nullary-group-representation](../tasks/arith-nullary-group-representation.md).
- **Tasks appended:** the SB4072 and converter tasks above.

## Decisions made without asking

DD#58's "Choices made in implementation, for DG's veto" lists six:

- the two-pass parse;
- `;` between arguments is an error;
- `(x 3)` is SB5011;
- `(x)` stays a nullary call;
- terminators before the name are skipped, as DD#94 skips them before any
  operand;
- the parser raises SB4045 with validation's text.

Also mine:

- the collector keeps gaps;
- `parse_arith_str` is narrowed;
- the wording of `complete_call_error` and of "not a single value";
- sx.27 flipped in place;
- the four rewritten specs keep their assertions;
- the SPEC-outline additions;
- the uncalled-types task closed as decided, with the new task filed;
- the `push_gap` extraction.

## FLAG for DG

- `(f a -5)` passes two arguments, `a` and -5, as the statement `f a -5`
  does. If `a - 5` was meant, only the callee's arity catches the slip.
- The rule narrows. `(random % 6)`, `(f - 1)`, `(strlen ($s))`,
  `(g 1; 2)` and `(g x$x)` compiled before and are refused now. In the
  corpus that touched five programs, all specs, all rewritten.
- `reject-uncalled-functions` needs his definition of "called".
- The SB4072 recovery ruling.
- The branch holds journals 726-728; `main` is still at `b833e429`.
  Merging is DG's call.

## Evidence

- **Unit tests:** `mk -p 1 test` passed 322 sash unit tests, and 29 and 34
  in the sister crates.
- **Static checks:** the pre-commit hook, run by hand on the staged tree:
  `cargo fmt --check`, clippy `-D warnings` with tests,
  `contrib/totality-check.py` and the complexity gate.
- **Tour:** `mk -p 1 tour-doc` found 75 snippets, 0 mismatched, and its
  re-rendered `docs/tour/README.md` was byte-identical.
- **Corpus:** above.

## Gate

**Gate 1:** `NEW=38 mk -p 1 gate` passed at rowids 8487680-8502885 on
binary `4234f5c0` (sha256 prefix). That was the tree before the complexity
extraction. Its rows record `3b0c0deb`, the branch commit the work sat on.

- 15206 checks ran, 7823 native and 7383 C, exactly the plan sums.
- 15182 passed. The 24 C skips were journal 727's.
- It found 38 first-ever ids, as predicted.
- No failures, flips, retirements or ghosts. The comparison controls and
  the static checks passed, and the SB census was clean in both directions.

**Gate 2:** `NEW=0 mk -p 1 gate` passed at rowids 8502886-8518091 on
binary `0a089f4c`, the tree after the complexity extraction. It ran the same
15206 checks; 15182 passed. It found no first-ever ids, failures, flips,
retirements or ghosts.

**Gate 3,** on the final tree with sx.90: `NEW=2 mk -p 1 gate` passed at
rowids 8518092-8533299 on binary `0abd2f2b`. A first launch was stopped
before it wrote any rows (Findings).

- `mk -p 1 test` passed 322 sash unit tests, 29 sash-convert and 34
  sash-expand.
- 15208 checks ran, 7824 native and 7384 C, exactly the plan sums.
- 15184 passed, with the same 24 C skips.
- The two first-ever ids were `native:sx.90` and `c:sx.90`, as predicted.
- No failures, flips, retirements or ghosts. The comparison controls, the
  static checks and the SB census in both directions passed.

## Not exercised

- The QEMU/AArch64 gate.
- Coverage of the new lines.
- Reversion stubs. The negative control shows every refusal spec red on
  base, but not which site each one pins. The parser and validation share
  SB4045's text by design: validation raises sx.27's, and the parser
  sx.61's and sx.82's. A parse error on a later line masks validation's
  SB4045 but not the parser's, which is how I told them apart.

## Next

Journal 729: the hoisting fix. Then DG's definition of "called".
