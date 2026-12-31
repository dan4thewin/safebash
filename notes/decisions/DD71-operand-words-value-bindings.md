title: "DD#71 — Operand words: `=~`/`==` RHS and assignment values are plain words; value positions aren't connectable commands"
status: accepted
implemented: 2026-07-04 (Cluster A — see journal 128; commits 9424d66,60c667b,e9fc520,1c2e74f,000dd5a)

1. Comparison operands and binding values are ordinary operand words.
   Use ordinary quoting and expansion rules; regex interpretation belongs
   to the operation, not a separate word grammar.
2. Bindings and mutations have no value or status to consume, suppress or
   forward. Capture-conditions consume their eligible producer's result,
   not an assignment result.
3. Adjacent bindings execute left-to-right, one write before the next
   value evaluation. They create neither scope nor an environment prefix,
   and need a separator before a following statement.
4. A whole-statement closer supplies a boundary; an operand's closing quote,
   expansion or initializer does not. Each binding separately advances
   attest adjacency.
5. Exact dispatch arms may list several patterns; regex arms take one.
   Static regexes are validated at compile time, dynamic ones at runtime
   under the ordinary failure-handling contract.

---

Decided with DG 2026-07-04, out of the DD#66 dispatch follow-up. Started
as "how does a `=~` regex include a space?" and generalised into a single
lexing principle plus a language-identity choice about assignments. Builds
on DD#62 (`==` exact / `=~` regex), DD#63 (regex builtins; `=~` is sugar
for `match()`), DD#66 (dispatch form), and the DD#55/DD#70 error model.

## Principle

**`=~` is sugar for `match(subject, pattern)`, and the pattern is an
ordinary string handed to regcomp.** It follows that the RHS of `=~` gets
**no unique handling** — it is a normal *operand word*, exactly like the
RHS of `==`. The operator difference (strcmp vs regcomp) lives entirely in
lowering, never in parsing. The bespoke regex collector
(`parse_regex_rhs`/`regex_rhs_step`/`regex_punct_char`) is deleted.

## Operand words

An **operand word** is a single word that:

- consumes to the next **unquoted whitespace** (or the enclosing closer),
- treats regex/shell metacharacters (`( ) { } [ ] | ^ $ . * + ?` …) as
  **ordinary characters** — in operand position none of them is a shell
  operator (no pipe/subshell/brace-group there),
- still honours **`$`/~~`` ` ``~~/quotes** as sub-structure starters
  (expansions, command substitution, quoting) — so interpolation and
  quoting are the established behaviours,
- includes a **literal space only when quoted/~~escaped~~** (`'a b'`,
  `"a b"`, ~~`a\ b`~~), because whitespace is the word terminator.

DD64 governs literal backslashes; DD67 retires backtick substitution.

So `[[ $x =~ ^(a|b)$ ]]` works bare, `[[ $x =~ 'a b' ]]` matches a space,
and `[[ $x =~ foo bar ]]` is *not* a silent `foobar` — it is `foo`, then a
dangling `bar` (a clean error / a second dispatch pattern), never a silent
miscompile.

### Why this is the whole fix, not a patch

The two `=~` defects (silent space-drop; quoted-regex rejected — see
`bug-regex-rhs-space-quote`) both **vanish by construction** once the RHS
is an operand word: there is no bespoke path left to drop spaces or ignore
quote tokens. The DD#66 dispatch-arm `{` disambiguation heuristic (the
`regex_rhs_step` whitespace-gap check) also disappears: a counted
repetition `a{2,3}` is one word (no internal space); a dispatch arm `{` is
whitespace-separated, so consume-to-whitespace stops before it naturally.

## Lexer scope — where operand words apply

The absorb-to-whitespace behaviour is a **lexer mode** scoped to *value
positions that are not themselves a connectable command*:

| position | operand word? | terminator |
|---|---|---|
| `[[ ]]` comparison operands (both sides) | **yes** | whitespace / `]]` |
| dispatch arm patterns (`pat { … }`) | **yes** | whitespace(→`{`) / `]]` |
| assignment / declaration RHS (`x=`, `int x=`, `const`, array elements) | **yes** | whitespace / `;` / newline |
| command arguments (`echo a b`) | **no** | `\| & ; < >` stay operators |
| the `[[ ]]` boolean skeleton (`&& \|\| ! ( )`) | **no** | structural operators |

The discriminator is **"can the thing to the left legally take a command
connector?"** A command can (`echo foo | cat` is a real pipe), so command
args keep operator lexing. A `[[ ]]` operand and an assignment value
cannot, so they absorb metacharacters. This also means only the *operand*
slots inside `[[ ]]` are absorb-mode — the boolean connectives that
structure the test stay operators.

## Assignments are value bindings, not commands

The assignment case is licensed by a language-identity choice: **an
assignment (and typed declaration) is a value binding, not a command.** It
has no result or exit status, and cannot be the source of a pipe, a
background job, or a `&&`/`||` chain. Empirically these forms already do
not work in sash (`x=hi && echo $x` prints empty; `a=foo | cat` loses the
assignment to a subshell), so nothing useful is lost. Consequently
`a=foo|cat`, `a=foo&`, `a=foo&&bar` are the **literal values**
`foo|cat` / `foo&` / `foo&&bar`; `;`/newline still sequence statements and
whitespace still bounds the value. It does not by itself separate a binding
list from a following command: `a=foo bar` requires `a=foo; bar` or a
newline under the 2026-11-09 rule below. The original permission to split
that spelling into two statements is retired; operand-word lexing is not.

The dual of this — **a boolean context must be fed a boolean/exit-status;
a value binding used there is a compile error** — is the DD#70 extension
filed as `reject-nonstatus-in-boolean-context` (that is where
`x=… && …` / `if x=…; then` become clean rejects instead of silently
empty).

**Suppression adjacency (DG, 2026-11-08).** Reject `- x=$(cmd)` rather
than treating it as shorthand for `x=$(- cmd)`: `-` belongs directly on
the command whose result is discarded, not on its value binding. The same
rule covers append and cell assignments; declarations retain their
existing refusal. DD55 records the full rule ~~and pending
`reject-nonadjacent-suppression` enforcement~~; journal 753 enforces it
(SB4076). DD88/DD101's explicit
capture-condition exceptions remain handling forms, not permission for
an assignment-level `-`.

**No-result writes (DG, 2026-11-08).** DD31 applies the same contract to
arithmetic mutations: a write neither returns its assigned value nor
manufactures a success status. It cannot supply an operand value to
another calculation or create fresh `$?`/`$(status)` permission.
Capture conditions consume the captured operation's result, not an
assignment result. ~~Arithmetic enforcement is queued in
`q-arith-test-statement-status`;~~ Journal 751 implements arithmetic
enforcement; ~~ordinary assignment-prefix enforcement
remains with `reject-nonadjacent-suppression`~~ journal 753 enforces
ordinary assignment prefixes.

## Statement boundaries and binding lists (DG, 2026-11-09)

**A visible whole-statement boundary needs no extra separator.** An
otherwise legal statement may follow a completed brace-bodied construct,
a keyword construct ending in `fi` or `done`, or a self-delimiting
statement form such as `(( n += 1 ))`. The final `]]` of a dispatch or
full attest predicate likewise provides its statement's boundary.
The existing result-use rules still apply: this does not legalize an
unused test or calculation.

```sash
if /bin/true { echo yes } echo done
fn greet { echo hello } greet
int n=0; (( n += 1 )) echo "$n"
```

The delimiter must close the **whole construct**, in its grammatical
role. `else`/`elif` and other legal continuations still attach to their
construct; a closer does not discard an operator or legal redirect.
An enclosing closer or end-of-file also ends the final statement without
a preceding semicolon. This preserves `fn greet { echo hello }`.
Ordinary commands remain open-ended: `echo one echo two` is one command,
not two inferred commands.

DD68 permits a brace-form `else`/`elif` to follow its preceding body
across newlines and comments, but not across `;` or another statement.
That clause-only exception does not attach next-line operators, redirects
or background marks to a completed statement. It is implemented in
`q-clause-on-next-line` (journal 682); the other separator/binding-list work ~~remains in
`q-statement-form-residuals`~~ is implemented in `q-statement-form-residuals` (journal 754).

**One or more adjacent assignments form a binding list.** Plain
assignments and typed declarations use the same boundary rule: before
another statement, write `;` or a newline, unless an enclosing closer
or end-of-file already supplies the boundary.

```sash
a=one b=two; echo "$a $b"
str c=one d=two; echo "$c $d"
int n=1 m=2; echo "$n $m"
```

Reject `a=one b=two /bin/echo hi` rather than silently starting the
command. A declaration does not run a following command either.
Its legal bare declarators remain legal: `str a b` declares two names.
Do not guess where a command begins by looking up known command or
function names among the declarators.

Bindings execute in source order, with each write completed before the
next binding is evaluated. This is neither simultaneous assignment nor
a transaction, and introduces no scope or environment prefix. Each
binding keeps its existing type, declaration, const, name and ownership
rules. Binding lists have no result or status; they create no new
condition, pipeline, background or logical-list form. DD88/DD101's
existing capture-condition productions remain separate.

**A value's closer is not a statement boundary.** Quotes, `${...}`,
`$(...)`, `$((...))` and collection initializers close operands inside
their surrounding binding or command. Thus `a=$(f) echo "$a"` still
needs a separator, as does a declaration followed by a command after
its final initializer. Quoting or parenthesizing the last value does
not create an exception.

**Capture/attest pairs are not a batch.** The binding-list syntax does
not make all its acquisitions adjacent to later attests. DD121 measures
adjacency per binding, for declarations and plain assignments alike:
finish a capture's adjacent resolution before starting the next pair.
Clean captures and DD91's explicit `:!` reads retain their existing
contracts; this is not a new requirement to attest every `$()` expression.

~~Enforcement is pending in the existing P4 `q-statement-form-residuals`,
now implementation work.~~ DD53 retains `/usr/bin/env` for environment
prefixes; DD68 retains the real body forms and conditional-block sugar.
General command groups remain retired. Journal 599 records the ruling~~;
no diagnostic number or internal representation is selected here~~.

SB4085 (binding list form refused) enforces it (journal 754):

- A statement after a binding list or declaration without `;` or a
  newline is refused at the statement's first word, which the message
  names. Before a command, the advice names `/usr/bin/env NAME=VALUE CMD`
  (DD53). A value's own closing quote, `$((…))` or `$(…)` leaves the
  list open.
- `a= x` has an empty value, so `x` starts a statement, and the message
  says so. A `(` after `a= ` cannot begin a collection literal, which
  touches its operator (`a=(…)`). A glued empty value still binds `""`
  before a later binding (`a= b=1`), and an enclosing closer ends it
  (`if c { a= }`).
- A list of two or more bindings is not an `&&`/`||` operand. The
  column is the second binding's, and the advice offers conditional-block
  sugar or a separate statement. A single binding or declarator remains
  an operand (`cmd && str c=1`).
- A declaration reads each later word as a declarator name. A word that
  cannot be a name (a quoted word, an expansion, a keyword) ends the
  declaration and is SB4085. A word that could be a name stays one: a path
  is SB4014 (invalid name), and a builtin or function name keeps SB5092
  (name shadows builtin) or SB4019 (name collision). Each adds the advice
  to end the declaration first.
- Per-binding adjacency now covers declaration lists, including a bare
  declarator (DD121). Each declarator also has its own signal window
  (DD128 §5).

Specs: errors.sh 71.10-71.24, taint.sh bfb.39-bfb.42, terminal.sh
sigguard.17-sigguard.19, and convert.sh 57.264-57.268 (DD53's conversion).

## Multi-exact dispatch arms (falls out of the operand rule)

Because a `[[ ]]` operand consumes to whitespace, a dispatch arm may carry
**multiple space-separated exact patterns**: `[[ $x == a b c { … } ]]`
runs the group if `$x` is `a`, `b`, or `c` (first-match-wins across the
arm). This gives `==` the OR-of-exacts it structurally lacks (DD#66 keeps
`|` out of `==`), so plain alternation stays in the readable `==` form
instead of forcing `=~ ^(a|b|c)$`. **Backends need no change** —
`CaseItem.patterns` is already a `Vec` and native/c/janet already lower
multi-pattern arms; this is parser-only. `=~` arms stay single-regex
(regex expresses alternation internally as `(a|b)`; a space in a `=~`
pattern is quoted like any operand word).

## Quote semantics (confirmed)

Quotes are **shell-level string construction, not regex-literalisation.**
`[[ $x =~ '^(a|b)$' ]]` builds the string `^(a|b)$` and regcomp still sees
it as an alternation — quotes protect the metacharacters from the *shell*
(word-splitting), they do **not** make regex metacharacters literal. This
deliberately diverges from bash's "a quoted substring matches literally"
rule, in favour of the simpler "the pattern is just a string arg to
`match()`" model.

## Dynamic regex and immutable-value proof

An interpolated pattern (`[[ $y =~ "$x" ]]`, `=~ $pat`) is supported when
its value meets DD132's proof rule. A static pattern is validated at
compile time (DD39/DD63, `regex_validate.rs`); a dynamic pattern compiles
at runtime only after its immutable value has been successfully validated.

DD132 requires successful `r?` proof for the exact
immutable runtime pattern before any regex consumer. Invalid candidates
are quiet false at the predicate; literal regex use stays statically
validated. Ordinary operand-word lexing is unchanged, but assembled or
transformed patterns need validation of their final value. Neither
quoting nor a taint override manufactures proof; `:!`-bearing pattern
reads are forbidden. Implementation, evaluation and acceptance are recorded
in `q-glob-semantics`; the former consumer-side invalid-data interface is
superseded.

## Removed / added

- **Removed:** `parse_regex_rhs`, `regex_rhs_step`, `regex_punct_char`
  (sash/src/parse/parser.rs) and the `{` whitespace-gap heuristic.
- **Added:** an operand-word lexer mode (absorb to whitespace / closer,
  quote- and `$`-aware) shared by `[[ ]]` operands/patterns and
  assignment/declaration RHS. `==` and `=~` RHS parse through the same
  routine.
- **Related fixes:** `bug-regex-rhs-space-quote` (superseded — resolved by
  construction), `bug-dispatch-literal-star-wildcard` (`*` is a literal
  operand; `||` is the only default — same "no pattern language" spirit),
  and the multi-exact arm feature.

## Implementation

Spec-first, per `operand-word-absorb-mode` (lexer mode + delete the
collector + multi-exact) and `reject-nonstatus-in-boolean-context` (the
DD#70 dual). SB codes assigned at implementation (the reject joins the
SB401x must-consume family; keep adjacent per DD#70). Migration: existing
unquoted-`=~` specs are unaffected (bare metachars still work); new specs
cover quoted spaces, dynamic patterns, multi-exact arms, and the assignment
literals.

## Addendum (2026-10-26): a declaration stops where an assignment does

"An assignment (and typed declaration) is a value binding", but only the
untyped assignment ended at a list or pipe operator. A typed declaration took
every word to the end of the statement as another assignment, so
`int n=1 && /bin/echo ok` read `&&` as a name and said SB4014 "expected
variable name in declaration" (batch-531 B28). A declaration now stops at an
`|`, `&`, `&&` or `||` token, as an untyped assignment does, and gets the same
verdicts: SB4025 "a declaration is a value binding, not a boolean or exit
status" as an `&&`/`||` operand, SB4022 as a pipeline stage and SB4024 under
`&`. The value-word rule above is unchanged, since only an operator token ends
the declaration: `str s=a|b`, `str s=a&` and `str s=a&&b` are still literals.

In a control-flow header the `{` that opens the body ends a declaration too,
as it ends a command's words there (DD#68). The declaration took it as its
next name and said SB4014, so `if int n=$(cmd) { … }` now gets DD#88's
SB4025, which the keyword spelling `if int n=$(cmd); then` already got.
At that implementation's landing, outside a header a `{` did not end a
declaration (decide-and-report): `int n=1 { … }` stayed SB4014, while
the untyped `s=x { echo hi }` split into a binding and a group.
Group retirement (journal 749) rejects both: a `{` now ends a declaration
everywhere, and either spelling is SB4082, whose advice concerns the
block (end the binding, then write the commands without braces) rather
than the valid variable name.
The 2026-11-09 boundary rule above settles the separate non-group
assignment/declaration asymmetry; ~~`q-statement-form-residuals` owns its
pending implementation~~ journal 754 implements it. `s=x /bin/echo hi` and
`str a=1 "$a"` are SB4085, and `int n=1 /bin/echo hi` stays SB4014 with
advice to end the declaration (errors.sh 71.10, 71.20, 71.21). Neither
refusal changes the operand-word rule.

Specs: errors.sh 71.1-71.8 and brace.sh bc.h20-bc.h22 (71.9, the
statement-level SB4014, retired with it). Journal 537.
