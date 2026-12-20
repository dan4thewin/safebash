title: "DD#141 — Named function parameters: typed by their calls, outside `args`"
status: accepted
depends: [DD16, DD30, DD58, DD75, DD77, DD81, DD84, DD86, DD98, DD100, DD125]

1. A definition may name its scalar parameters, separated by commas:
   `fn NAME(a, b) { … }`, `fn NAME(int a, str b) -> int { … }`, or
   `NAME(a, b) { … }`. An empty `()` keeps its positional meaning.
2. Annotation is all or none: every parameter carries `int` or `str`, or
   none does. A mixed list is rejected.
3. Named parameters bind the leading scalar actuals by position and never
   enter `args`. `args` holds only the remaining scalar actuals; it stays
   string-only, immutable and clean (DD75), and its arity follows DD81.
   Every call supplies each named parameter with one fixed-size actual;
   runtime-sized splats and elisions feed only the rest. Collection
   actuals `=name` still follow every scalar (DD100).
4. A function with named parameters may not read `$N`, `${N…}` or `$#`.
   `${args[i]}`, `@args` and `$(len args)` reach the rest.
5. An annotation fixes a parameter's type. Otherwise its calls decide it,
   and one signature serves every call (DD100). An actual has the type an
   untyped assignment of the same word would give (DD30):
   - an int actual makes it int: an unquoted int variable or cell in any
     reading spelling, `$(( … ))`, an integer capture (`$(f …)` of an
     `-> int` function, or an integer intrinsic such as `$(len a)`), or a
     forwarded int parameter; and every sexpr operand;
   - a string actual makes it a string: quoted text, a concatenation, a
     nonnumeric word, or a string variable, cell or capture;
   - a bare numeric literal decides nothing. It is a string unless another
     call or the annotation makes the parameter int. An int parameter
     accepts the bare numeric literals an established int target accepts
     (DD30 rule 2), and no other word.

   Calls that disagree are rejected. A parameter of a function no call
   reaches has no type yet, like a DD100 slot of an uncalled function.
6. Body uses are checked against the decided type and never decide it.
   When the calls decided it, a disagreeing use is the error, and its
   message names the deciding call; when an annotation decided it, a
   disagreeing call is the error. An int reaches a string parameter only
   quoted, as `str s=$k` requires.
7. A sexpr call `(f …)` binds integers to int parameters without a string
   round trip. Its operands are arithmetic, so it cannot feed a string
   parameter.
8. Named parameters are immutable, clean, private bindings (DD86). A name
   may not repeat, shadow a global, or collide with `args`, a slot `A`–`E`,
   a function name or a reserved name (DD58, DD100, DD125). Each must be
   read (DD86 rule 5); a bare `_` parameter discards its actual (DD98).
9. There are no default, optional or keyword parameters.

---

Settled with DG on 2026-12-20. Implementation status: pending (branch
`dd141-named-parameters`).

## The question

DG observed:

> I notice $1 and $args[0] behave differently within a function when an int
> arg is passed or the function is called from arithmetic context. Ideally,
> there would be a way for a function to receive, operate upon, and return
> integers without ever converting to strings, and type checked.

The difference was a bug. `$(( ${args[0]} + 1 ))` was already SB4030, but an
undispositioned `$1` in arithmetic fell through to the runtime's lenient
numeric-prefix parse: `$(( $1 + 1 ))` gave 1 for `abc` and 6 for `5abc`.
That contradicted DD30 rule 1, DD75 rule 6 and DD77 rule 1.
[Journal 726](../journal/726-an-argument-is-a-string.md) records the fix,
which makes `$N` a string operand like the cell it is sugar for.

The fix leaves the second half of the observation standing. Every scalar
argument is a string, so an integer crosses into a function as decimal text
and must be converted again with a disposition (`$(( ${1:?} + ${2:?} ))`),
with nothing checking the call.

## Alternatives

The options put to DG:

- **(A) The bug fix alone.** Consistent with DD75 and DD77, but every integer
  argument still round-trips through a string.
- **(B) Declared parameters,** such as `fn add(int a, int b) -> int`: a new
  surface that interacts with `args` and DD81's inference.
- **(C) Inferred integer positions, DD100-style.** An argument position used
  as an integer becomes an int position, `args` cells become typed per
  position, and every call is checked. A position used both ways has no good
  answer.
- **(D) In-body conversion as the idiom,** `int a=$(( ${1:?} ))`: today's
  workaround, with no checking at the call.

DG chose B, and asked for inference within it:

> I like B, but it seems inferred types should still be possible (OCaml
> manages it). with B, the only way to pass an int to a function would be to
> have a declared parameter (optionally typed?) which would not go in the
> args array, thus args can remain string only. seems like we should allow
> named str parameters too with the same absence from args array; I'm
> thinking even with named parameters, we could still pass additional
> strings via args array.

That gives rule 3: `args` never holds an integer, so `$N` and `args` keep one
meaning, and the extras that do not need names still arrive there.

## The calls decide

The first inference sketch typed a parameter from its body uses. DG:

> wouldn't the calls be the deciding factor - there can be only one signature

That is DD100's model for collection slots: one signature, all calls peers.
It is also how sash types everything else. A value has a type where it is
produced; a use is checked against it, never consulted to choose it.
Inferring from uses would let an arithmetic use silently retype a parameter
that every call fills with text. Rule 5 classifies actuals as values are
already classified for untyped assignments (DD30): `x=$k` with an int `k` is
an int, `x=5` is a string.

DG then confirmed what that means for literals:

> so fn add(x, y) -> int {..} works with (( i=(add 3 4) )) but just add 3 4
> needs fn add(int x, int y) -> int ?

Yes. In a sexpr call the operands are arithmetic, so `3` and `4` are
integers. In command form, `n=$(add 3 4)`, they are words, and a bare word is
a string unless something has already made its target an integer: DD30
rule 2's treatment of `x=5`. If every call is a command-form call with
literals, the parameters are strings and the body's `$(( x + y ))` is
SB4030, which tells the author to annotate.

The alternative put to DG was adaptive literals: a literal takes whatever
type the parameter needs, with the body breaking the tie when no call
decides. It would have made `add 3 4` work unannotated, at the price of
reintroducing body-use inference and of typing `f 3` differently from
`x=3`. DG:

> yes to strict

The strict rule is the forward-compatible order. Relaxing it later accepts
only programs that are errors now.

## `$N` in a named function

> yes to reject $N when named params

With named parameters, `$1` would be the first actual *after* them. DD100
Part C orders scalar actuals before collection actuals so that "`$1` is the
first word"; letting `$1` mean the fourth word of `f a b c d` breaks the same
invariant. Rule 4 rejects the spelling instead of redefining it. The rest is
reached through `args` by name.

## Syntax

> syntax, either the parameters are all inferred, or all must have int/str
> maybe - need to have no ambiguity

Rule 2. A mixed list such as `(int a, b)` has two readings: `b` inferred, or
`b` an int as C declares it. Requiring all or none removes the question. The
commas are required; they also keep `int` and `str` from ever reading as
parameter names. An empty `()` already means a positional function in both
spellings, and keeps that meaning.

## Choices made in implementation, for DG's veto

These follow from existing rules or were chosen strict-first:

- Parameters are immutable and clean, like `args` (DD75 rule 6, SB5052). A
  tainted value cannot reach one: passing an argument is a read.
- A parameter is a private binding of its function, so DD86 rule 2 forbids a
  name that shadows a global, and rule 5 requires each to be read. DD98
  rule 1 makes bare `_` a discarding parameter, since a parameter is a binder
  position.
- No defaults, optional parameters or keyword calls (rule 9). Each could be
  added later without changing a valid program.
- A function with a string parameter has no arithmetic call form; capture it
  first, `int r=$(f "x" 3)`.
- An int parameter admits the same bare literals as an established int
  target: an optionally negative decimal within i64, so `007` and `-0` are
  accepted and `+5` and `0x10` are not (measured on 2026-12-20). The draft
  restricted it to canonical decimals, citing DD77 rule 3, but that rule
  governs the `:-N` default; the call follows the assignment it mirrors.

## Amendments

- **DD75 rule 6:** `args` holds the actuals after the named parameters;
  `$N` and `$#` belong to functions without them.
- **DD81 rule 3:** arity is the named count plus the inferred arity of the
  rest.
- **DD16:** an integer can be a function's input as well as its result.
- **DD58:** a sexpr call binds integers to integer parameters directly.

## Artifacts

`--emit-ir` records each function's parameters: spelling, annotation and
decided type. That is a version bump; sash-trace reads the new field, and
the C++ consumer in `sash-cpp/` must adopt or refuse it.
