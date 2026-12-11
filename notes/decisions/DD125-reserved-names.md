title: DD#125 — a name the compiler already understands is not the user's to bind
status: accepted

1. User bindings and function definitions cannot claim compiler keywords,
   builtins or intrinsic names; reads must not advise binding a reserved name.
2. Function names use `[A-Za-z_][A-Za-z0-9_]*`, with the existing collision
   and unique-definition restrictions, even when unused.
3. Leading underscores are ordinary source names. Compiler temporaries must
   avoid all source bindings and prior temporaries rather than reserve a namespace.
4. A bare compiler-owned arithmetic name denotes its nullary call, subject to
   the same denotation and arity checks as the explicit call.
5. Diagnose malformed bindings before semantic checks that assume valid names;
   command-target extraction still follows command-shape validation.

---

Settled with DG (2026-10-09), out of a bug found while probing a `wait` idiom.

> I'm thinking it should be an error to declare any function, variable, or
> collection with the same name as anything the compiler already understands —
> no naming a function as `fn` or `if` or `status`, likewise no variable named
> `cd`.
>
> — DG

## The rule

A declaration, assignment, `for` variable, read target, or `fn` definition may
not take a name the compiler already understands. Violations are **SB5092**.

The reserved set is the union of three groups, assembled in
`resolve::is_reserved_name`:

| group | source | examples |
|---|---|---|
| keywords | `parse::lexer::classify_word_token` | `if` `fn` `for` `in` `do` `str` `int` `attest` `EXIT` `ERR`; `END` remains reserved for its removal diagnostic |
| statement and value builtins | `BuiltinCmd::from_name` | `echo` `cd` `wait` `exit` `read` `unset` `len` `sub` `match` |
| value intrinsics | `resolve::INTRINSICS` | `status` `getpid` `argc` `random` `epochseconds` `getcwd` |

## Function-name spelling (DG, 2026-11-09)

A source function name must match the same ASCII identifier grammar as a
variable name:

```text
[A-Za-z_][A-Za-z0-9_]*
```

The first character is a letter or underscore; subsequent characters may
also be digits. This applies to every accepted function-definition spelling
and to void, status and integer functions alike. A malformed name is an
error at its definition, even when the function is never called.

Thus `read_file`, `_helper2` and `__helper` satisfy the spelling rule;
`read-file`, `a.b`, `%f`, `-x`, `9`, `9z`, `a[0]`, `/bin/true` and `./x`
do not. Non-ASCII names are outside this grammar too. Passing the spelling
check does not bypass the existing reserved-name, name-collision or
single-definition rules. The `__` namespace remains available to source;
compiler temporaries must still avoid it rather than reserve it.

DG chose "yes to conservative names", accepting the identifier rule over
a narrower ban on paths/numerals or arbitrary names with function-first
lookup. The recorded path-name bug let checks inspect an external program
while lowering called a function with that path as its name. Rejecting such
definitions removes the collision; changing lookup precedence is not the
selected remedy. Numeric function names likewise cannot compete with
numeric return operands.

This restricts function names, not external program filenames, arguments
or map keys. It does not change function scope, hoisting, return kinds or
legal return forwarding. Existing integer-operand checks remain necessary:
rejecting an invalid definition is not proof that an out-of-range return
literal is checked correctly.

The cost is that Bash names such as `read-file` need valid replacement
names when converting to sash. No automatic renaming scheme or spelling
normalization is selected; conversion must preserve identities rather
than silently collapse distinct names onto one identifier.

**Implemented** in journal 681. Both function-definition readers,
declaration names and `for` binders share the existing identifier predicate.
Malformed word names receive SB4014 at the name; SB5092 continues to name
reserved-name violations. The converter emits MANUAL guidance for invalid
Bash function names without renaming their definitions or calls. Journal
600 records DG's decision; the two naming implementation owners are closed.

## Why

Not tidiness. sash resolves a bare name differently in three positions, and
without reservation the same name in one program meant two different things:

```sh
fn getpid -> int { return 42 }
echo $(( (getpid) ))   # 3444042 — the intrinsic
echo $(getpid)         # 42      — the user's function
```

An arithmetic sexpr `(name)` gave the intrinsic priority; a `$(name)` word
gave the user's function priority; a bare word in arithmetic consulted only
variables. Three positions, three precedence orders, no rule anyone had
written down. `int getpid=42` was worse: the intrinsic in a sexpr, and SB5050
*dead variable* in the word form, because the declaration's only reader had
silently resolved elsewhere.

Reservation deletes the question instead of answering it. There is no
precedence order to learn because there is no collision to order.

It is also what makes a **bare word in arithmetic** safe to define. `$(( wait
))` can name the intrinsic only because no variable may be called `wait`.
That is the enabling half of DD#126.

### Continuing and closing keywords are included

Structural keywords, including `in` and `do`, have their own lexer tokens
in every position. It is the parser's `expect_word` that admits eight of
those tokens as names: `in`, `do`, `done`, `then`, `fi`, `else`, `elif` and
`esac`. That admission, not context-sensitive lexing, let `int in=5` and
`for in in a b` compile before the reserved-name guard.

These names now reach SB5092. `keyword_to_str` preserves their source
spelling in the diagnostic (spec `31.88`). Opening structural keywords
instead fail to parse with SB4014; this decision does not require uniform
diagnostic precedence. Command-like reserved words such as `return` remain
ordinary `Word` tokens, but are still in the reserved set.

### What is *not* reserved

The nine `__`-prefixed internal opcode spellings (`__table_delete`,
`__let_exit`, the `&`-fork one) are **not** reserved, because they were never
the user's problem. See the next section — they were a leak, and the leak is
closed rather than fenced.

## The leak this exposed, and why reservation was the wrong fix for it

`BuiltinCmd::from_name` used to map nine `__`-prefixed names to internal
opcodes, so `is_reserved_name` covered them and `fn __table_delete` became
SB5092. DG asked the right question: *why do those names exist at all, and
why does a compiler internal leak to and from a script?*

They exist because `SsaInst::Command` carries a redundant pair — a
`name: String` **and** a `kind: BuiltinCmd`. A command the compiler
synthesises (the `&` fork, `unset a[k]`'s table delete, a trap install) has no
source text, but the struct demands a name, so `SsaInst::internal` invented
one by spelling the enum out through `internal_name`.

They leaked because `from_name` classifies names that came from *source*.
Once the invented spellings lived in the same field as source names,
`from_name` was given arms for them too — one function answering for two
populations, and the compiler's private vocabulary became reachable by typing
it.

Nothing ever needed that direction. Every backend dispatches on `kind`, which
is exactly why all nine arms were cold ([journal 379](../journal/379-the-compilers-own-names-written-by-a-user.md)
measured them so). The string is write-only.

So the nine arms were **deleted from `from_name`** rather than reserved.
A `__`-prefixed name typed by a user is now `BuiltinCmd::Other`, an ordinary
unknown command (SB5011), exactly like `__anything_else`. Reserving would have
kept the leak and papered over it with a diagnostic; deleting removes the
namespace. `cov.327`-`cov.330` pass unchanged.

### Compiler temporaries must avoid source names, not reserve them

Coverage work (2026-10-18, journal 526) found legal globals such as
`__strcap_f`, `__intret_f`, `__bodycap_1` and `__args0` overwritten by
compiler storage. Repeated calls also shared one result name, so two results
in a single argument list became `2 2` instead of `1 2`.

Every such binding now uses `VersionState::reserve_temp_name`, including
redirect spills. It avoids all inferred source bindings, including later
declarations, and every prior temporary reservation. Integer results retain
their integer type; captures, redirect targets and argument-array elements
are strings. A counter or a function-name prefix alone guarantees neither
source isolation nor distinct live results. No new source names are reserved.
Specs `functions.sh` `tmpcap.1`-`tmpcap.12`.

## Diagnostic placement

~~SB5092 runs in `lib.rs`'s second validation batch, beside its sibling
`check_reserved_loop_var` (SB5080), **not** in `validate()`. From the earlier
batch it masked better diagnostics: it reads a name out of a shape an earlier
check may already have rejected, so `read -a arr -d :` — a four-argument
`read`, SB5057 — reported "rename the variable `:`" and suppressed the arity
error entirely.~~ The later gate split below retains this ordering only for
command targets, not direct bindings.

## Precedent

`args` (DD#92) and the collection slots `A`..`E` (DD#100) were already
reserved, by `check_reserved_loop_var`/SB5080 and SB5052. DD#125 generalises
what those two did by hand.

## Cost

Measured across `spec/`, `contrib/` and `suites/`: **one** genuine collision,
`fn sub` in `spec/arithmetic.sh`. It turned out to be a bug of its own — see
below.

The forward cost is real and accepted: adding an intrinsic becomes a breaking
change, because a script may already bind that name. DG took that trade for
the guarantee that one name means one thing.

## A spec that had stopped testing its subject

`25.6` claims to test the runtime SUB-overflow trap. It defined `fn sub` and
called `sub a b` — but `sub` is a value intrinsic, so the *call* was SB5073 at
compile time, and the assertion (`rc != 0 && -z $out`) was satisfied by the
compile error. DD#25's SUB trap had no coverage at all, and had not had any
since the intrinsic was added.

This predates DD#125; reservation only made it visible by rejecting the
definition too. The function is now `subtract`, the assertion also requires
`-z $err`, and the trap fires for the first time.

## Amendment 2026-10-09: what reservation bought, and what it broke

Reservation was justified in this DD as the thing that makes a bare
arithmetic word unambiguous. That was a promise, not a behaviour: on the day
DD#125 landed, `$(( getpid ))` still reported SB5031 and `$(( wait ))`
reported SB5031, exactly as before. Two changes collect the payment and fix
the hole the rule itself opened.

### Bare words in arithmetic are nullary calls

`$(( f ))` already called a nullary `-> int` user function — it had for as
long as int functions existed. The *intrinsics* did not, and that asymmetry
was the whole of the gap. DG's rule: consistent bare words.

`parse::arith::bare_word_atom` desugars a bare compiler-owned word into the
very `ArithExpr::FuncCall { args: [] }` node the DD#58 sexpr form builds. The
choice to do this in the parser rather than in the three consumers is the
load-bearing one: validate, `type_check` and the transform each then see
**one** shape, so

- a bare `echo` reports the same SB4030 as `(echo)`,
- a bare `len` reports the same SB4045 arity error as `(len)`,
- `$(( (argc) - argc ))` is one node evaluated twice, not two code paths that
  happen to agree today.

Teaching three passes to special-case `ArithExpr::Var` would have been three
lists for one question — the exact shape that let the sexpr denotation rule
rot into nineteen silent zeros one commit earlier (journal 482).

The lookahead in `bare_word_atom` is load-bearing too. An assignment target
and a `++`/`--` operand are not reads, and `try_assignment`/`try_postfix`
match on `Var`; leaving those as `Var` keeps `(( getpid = 5 ))` on SB5092
rather than a parse error about a stray `=`.

This is why reservation was required. Without it, `getpid` could be both a
variable and an intrinsic, and the parser would have no basis to choose.

### SB5093: reading a reserved name

DD#125 created a dead end the day it landed, and nothing noticed because
every spec about it was about *binding*.

```
$ echo $getpid
error [SB5031] '$getpid' is assigned nowhere — assign it first, …
$ int getpid=1
error [SB5092] `getpid` is a name the compiler already understands …
```

A rule satisfiable only by breaking another rule is not advice. Before
DD#125, `int getpid=5` was legal and SB5031's advice worked; reservation
removed the remedy without touching the diagnostic that recommends it.

SB5093 answers the read side, with advice that differs by what the name
denotes (`resolve::reserved_read_advice`, keyed on `ArithDenotation`):

| denotation  | example   | advice                                       |
|-------------|-----------|----------------------------------------------|
| `Int`       | `getpid`  | write `$(getpid)`, or a bare `getpid` in `$(( … ))` |
| `Str`       | `getcwd`  | capture it with `$(getcwd …)`                |
| `Statement` | `echo`    | a command, not a variable — it denotes no value |
| keyword     | `do`      | a sash keyword, not a variable               |

It is raised ahead of the `${x:-…}` opt-out. `${getpid:-5}` is not an
intentional default; it is a read of a name that can never be bound, and it
quietly produced `5`.

The scalar sink (`$x`) and the splat sink (`@a`) had the same dead end and
near-identical guard lists, and both had to grow the same branch. They now
share `classify_read` → `ReadVerdict`, so a third copy cannot drift.

### The binding gate moved to the front

"Diagnostic placement" above records why SB5092 sits in the second batch: run
early, its *command out-param* extractor reads a name out of a shape an
earlier check may already have rejected, so `read -a arr -d :` reported
"rename the variable `:`" and suppressed SB5057.

The bare-word desugar made that placement wrong for the other half. Bind
`status` and `$(( status ))` now reads the intrinsic, whose SB5012
availability error fires in `validate()` — an earlier batch — and masked
SB5092 entirely. The author was told the status was unavailable, with no hint
that their own declaration caused it.

`check_reserved_names` now takes a `ReservedScope`, and the two halves run in
different phases:

- **`Bindings`** — assignment LHS, declarations, `for` variables, `fn` names.
  Reads a name straight off a well-formed node, so nothing can mis-extract
  it. Runs as the compiler's **first** gate, on its own, exiting immediately:
  a naming violation is logically prior to every semantic check, and once a
  program binds `status` no other diagnostic about `status` is trustworthy.
  Reporting the cause alone is the same judgement the SB5002 retain makes for
  a heredoc's cascade.
- **`CommandTargets`** — `read`/`argv`/`match`/`keys` out-params, the
  DD#93 attest-convert target and DD#61's predicate binders. Stays in the
  second batch, for the reason above.

Pinned by `125.22`, which asserts SB5092 **and** the absence of SB5012.

### Amendment 2026-12-11: predicate binders, operands and `unset`

Applying DD#58's function-name rule to this guard (journal 695) found
three positions this DD's rule had not reached:

- **Predicate binders.** `attest getpid in a [[ -n $getpid ]]` compiled
  clean. DD#61's binders are local to the predicate, so they are rightly
  absent from `command_bound_names`, and `CommandTargets` never saw them.
  They are now SB5092 as a "predicate binder", at the attest.
- **Collection operands.** `len`, `join`, `attest … in NAME` and the `=NAME`
  slot argument name a collection without a `$`. Neither sink above saw them,
  and SB5039, SB4030 and SB5066 each advised declaring `getpid`. A third
  sink, `flag_operand_name`, shares `classify_read`: a reserved operand is
  SB5093, a function's is DD#58's SB4019, and the positional rule stands
  down for any name the sink answered (`read_sink_answers`).
- **`unset`.** `unset status` advised `status=""`, the binding SB5092
  rejects. It now says that `status` is the compiler's name, not a variable.

The same guard now enforces DD#58: a binder of a function's name is
SB4019, in the same walk, so no binding form can be covered by one rule and
missed by the other. Names are restored through `SourceNames` before the
check, so a DD#86-renamed local is reported by its source name.

### Coverage

`58.54`-`58.67` (bare words, in `spec/arithmetic.sh`) and `125.16`-`125.28`
(SB5093, the gate split, predicate binders, `unset` and the collection
operands, in `spec/scope.sh`). DD#58's side is `58.68`-`58.92` in
`spec/types.sh`.
