title: DD#58 — Integer Function Capture Syntax
status: implemented

1. Integer functions and intrinsics yield integers through both direct captures
   and arithmetic calls; only integer producers may be arithmetic callees.
2. Direct integer captures consume the returned integer through redirects;
   stdout remains an ordinary side effect, not an alternative result channel.
3. Every returning path of an integer function supplies an integer, including
   compatible forwarding. Constant results are legal; void is not implicit zero.
4. Integer results must be consumed or explicitly discarded, never used as
   statuses, predicates or direct pipeline stages.
5. Capturing a value and discarding that same value is invalid. A stdout
   wrapper must discard the integer separately under ordinary body checks.
6. Under DD136, an integer call cannot establish an ERR
   attempt. It may run inside one; abandonment skips its consumers rather
   than fabricating an integer result.
7. `epochseconds` and `epochuseconds` are nullary integer intrinsics reading
   Unix wall-clock time in seconds and microseconds respectively. They are
   clean values, not monotonic timers or status producers.
8. A function's name is never a variable. Binding it in any form or scope is
   SB4019, and so is reading it as a variable, a splat or a collection
   operand. A bare word inside `$(( ))` is the nullary call, so a string
   function there is SB4030, as `(f)` is.
9. An arithmetic call's operands are integers. They bind a DD141 named
   callee's parameters directly, without a string round trip, and cannot
   feed a `str` parameter (SB4030, DD141 rule 7).

---

> **Amendment — Option C (2026-08-15, commit `a8ac707`).** The original
> rule below — "`$(f)` for a `-> int` function is a type error" — was
> **superseded**. `$(...)` is now **return-type-polymorphic**: it captures
> the callee's declared result — the integer `return` value for a `-> int`
> function, or captured stdout (a string) for a string/void function. So
> `int n=$(f)`, `echo $(f)`, and `"port=$(f)"` all work. Int producers work
> in **both** the `$(f)` capture **and** the `$(( (f) … ))` sexpr, and this
> applies **uniformly** to user `-> int` functions and to int intrinsics
> (`len`, `argc`, `getpid`, `getppid`, `getcpid`, `epochseconds`, `random`,
> `signum`, `status`). The inline text below is corrected accordingly.
> Rationale: this-session decision, journal 052/145 (DG: "len shouldn't be
> different from any other integer intrinsic"). A string producer used
> inside `$(( ))` — the sexpr expects an int producer — is a type error
> (capture it first with `$()`); that is DD#30, not a `$()` restriction.

> **Amendment — the callee denotes a value, or it is rejected (2026-10-09,
> journal 482).** The amendment above names two classes, int producers and
> string producers, and the implementation followed it literally: a
> hand-written deny-list of string intrinsics, with everything else admitted
> as an int producer. There is a **third** class — a name that denotes no
> value at all (`echo`, `cd`, `read`, `break`, `argv`, …) — and nineteen of
> them were admitted and lowered as a read of an unset variable, a silent
> `0`. The rule is now stated over the whole set: **a sexpr callee must be
> an int producer; every other compiler-owned name is a type error**, with
> a distinct message for a statement (nothing to capture) and for a string
> producer (capture it first). The classification lives in
> `resolve::ArithDenotation` and is total over `BuiltinCmd`, so a new
> builtin cannot be added without one.

`-> int` functions return an integer via `return N`. Their return
value is captured in arithmetic context via s-expression call syntax:

    fn f -> int { return 42; }
    fn add -> int { return $(( ${1:?} + ${2:?} )); }

    int x=$((f))                      # zero-arg capture
    int y=$(( (add 3 4) + 1 ))        # call with args — sexpr
    ((x = (add x 5)))                 # reassign with expression
    if (( (add x y) > 10 )); then     # boolean context
    int z=$(( (add (mul 2 3) 4) ))    # nested calls

`$(f)` for a `-> int` function captures its **return value** — see the
Option C amendment at the top (commit `a8ac707`, supersedes the original
"type error" stance). `$(...)` is return-type-polymorphic: it yields the
callee's declared result — the integer `return` for a `-> int` function,
or captured stdout (a string) for a string/void function. The
`$(( (f) … ))` sexpr stays available for using an int producer inside an
arithmetic expression; both surfaces work for every int producer.

Int→string conversion follows DD#30: `echo "$x"` at output.

## Epoch clocks

`$(epochseconds)` returns whole seconds since the Unix epoch.
`$(epochuseconds)` returns whole microseconds since that same epoch.
DG requested the microsecond counterpart on 2026-11-26 and proposed the
`epochuseconds` name. Both follow the existing integer-intrinsic rules:

```sash
int stamp=$(epochuseconds)
int next=$(( (epochuseconds) ))
echo $stamp $next
```

Each evaluation samples `CLOCK_REALTIME` once. Microseconds are computed as
`seconds * 1000000 + nanoseconds / 1000`, dropping sub-microsecond precision;
an unrepresentable signed-64-bit result takes the ordinary arithmetic-overflow
abort rather than wrapping. The runtime returns an integer directly, with
decimal formatting only in string context. Neither clock takes arguments,
introduces input taint, nor supplies a separate status.

These are wall-clock readings, not elapsed-time clocks: clock adjustments can
move them backward, and successive readings need not be distinct. Microsecond
units do not promise microsecond clock accuracy or resolution. `epochseconds`
is unchanged.

## Integer capture has one result channel (DG, 2026-11-06)

A direct capture of an integer function consumes only its returned
integer. Attached redirects do not turn it into a stdout capture or change
its result kind. This preserves Option C, including the uniform treatment
of integer functions and intrinsics; it does not restore arithmetic-only
integer calls or grant new redirect syntax to an intrinsic.

For an `-> int` function f, the required behavior is:

| Form | Meaning |
|---|---|
| `$(f)` | Capture f's returned integer |
| `$(f 2>&1)` | Capture that same integer; apply the redirect to f's I/O |
| `$(f >file)` | Capture that same integer; send f's stdout to the file |
| `$(- f)` or `$(- f 2>&1)` | SB4076: the capture already consumes the integer |

DD55's 2026-11-08 intrinsic ruling applies the same channel distinction
to status-less value intrinsics: `$(- strlen abc)` cannot consume the
integer and also claim to discard a separate status that does not exist.
Ordinary `$(strlen abc)` and arithmetic calls remain legal. This neither
grants intrinsic redirect syntax nor forbids ordinary integer-value
discard such as `- wait`. Intrinsic enforcement is separately queued in
`reject-statusless-intrinsic-suppression` (journal 590).

Quoting/interpolating one of these integer captures renders the integer
under DD#30; it never substitutes the function's stdout instead.
SB4075's connected-writer requirement concerns stdout captures (DD#88),
not integer-value captures: `$(f >file)` does not need a stdout writer
feeding a capture pipe.

Writing to stdout from an integer function remains legal. It is an
ordinary side effect, following the active output destination and any
attached redirects, not a second result selected by capture syntax.
No purity check or stdout prohibition is introduced.

DD70's separate statement-effect check (DG, 2026-11-08) concerns an
unused invocation, not which integers a function may return. A known
effect-free `- f` is pointless; discarding f's integer while retaining
its stdout or other effects remains legal. Constant-returning definitions
and calls whose integer is consumed remain legal.

DD86's process-replacing `exec` rejection (DG, 2026-11-08) applies when
an integer helper is called ~~inside a **stdout-capture body**~~ by a function
that a stdout capture `$(f)` runs (DD139), just as it
does to other helpers. A direct integer-value call is not such a ~~body~~ capture;
`$(f)` and arithmetic call syntax keep their uniform semantics, including
the result-kind rule through redirects. This is not a punctuation-based
ban on `$()`. Enforcement of the `exec` rejection belongs to
`q-exec-in-capture`.

To capture that output, use a non-integer wrapper that explicitly discards
the integer, for example `fn output_f { - f }` followed by `$(output_f)`.
The wrapper is void and its capture collects stdout. ~~An anonymous
body can use an ordinary value discard too, but may not explicitly return
a status (DG, 2026-11-06; DD#55). Bare return and compatible void forwarding
remain legal; `reject-anonymous-capture-status-returns` owns that pending
enforcement separately from the integer-capture repair.~~ DD139 (2026-12-13)
rejects the anonymous-body spelling, so the named wrapper is the way to
capture an integer function's output.
Normal taint and failure rules still apply. The adapter discards one value
and exposes output; it is not an integer-to-string or integer-to-status cast.

**Accepted, implementation pending** in
`bug-int-capture-redirect-switches-kind` (journal 583). The old
redirect-dependent switch to stdout is not an exception to this contract.
DD#55's ordinary no-reach rule and DD130's failure classes remain: a failed
setup cannot manufacture an integer zero or turn an absent return into
success. Under [DD136](DD136-err-call-attempts.md), an
integer helper may execute inside an ERR-owned void/status attempt, but
cannot establish one itself. A recoverable abort abandons that whole call
chain, including the unfinished integer expression.

## Integer return completeness

Under DD#55's return-kind ruling (DG, 2026-11-06), an `-> int` function
supplies an integer on every returning path. Bare return and fall-through
are not implicit integer zero. Compatible integer forwarding remains legal;
a self-tail call is a loop edge, and process termination is not a return.

Constant results, including zero, are legal. The int-only SB4017
"returns 0" check is retired, with no general constant-result check replacing
it. Implemented in journal 577 (`enforce-function-return-kinds` and
`retire-return-ceremony-check`), with native/C checks for integer zero,
missing results and compatible forwarding.

## S-expression call syntax

Inside `$(( ))` and `(( ))`, `(name args...)` where `name` is a
known `-> int` function is a function call. `(expr)` where the first
token is not a known function is arithmetic grouping (unchanged).

The compiler has the function table from the first pass, so
disambiguation is a compile-time decision.

## Name collision

Function names and variable names must not collide: `fn f` and a variable
named `f` coexisting is a compile error. This eliminates ambiguity inside
`(( ))` where `f` could be either.

DD#86 governs scope and shadowing. Function names are global and each has
one source definition, not local shadows or source-order replacements.
Duplicate rejection is implemented by the early SB5109 guard (journal 681),
following DG's 2026-11-06 decision (journal 582).

### Every binder, every read (2026-12-11, journal 695)

~~The rule was enforced in one place: the transform's plain-assignment
handler.~~ Only `f=3` reached that check. A declaration, a `for` or read
target, or an attest binder bound the name silently, and then `$(( f ))`
meant the function while `$f` meant the variable. Reads were never checked
at all: the read sink merged function names into its in-scope set, so that
a nullary `(g)` would pass, and with them `$f`. `$f` read a variable that
does not exist, `$(( f ))` on a string function was a silent 0, and
`(len f)` and `attest f -n` reached the backend and ICEd.

The task left one choice open: which diagnostic each position gets. DD#125
had already settled it ("a rule satisfiable only by breaking another rule is
not advice"). SB5031 would advise assigning `f`, and SB5039, SB4030 and
SB5066 would advise declaring it, but each of those is now SB4019 itself. So:

| position | diagnostic |
|---|---|
| any binder: assignment, declaration, `for`, read/`argv`/`match`/`keys` target, attest predicate binder; any scope | SB4019 "{form} 'f' collides with function 'f' — rename one" |
| `$f`, `${f…}` (no `${f:-…}` opt-out), `@f`, `$(( $f ))`, `$(( f[i] ))`, `(len f)`, an attest subject | SB4019 "`f` is a function, not a variable — call it with `$(f)`", plus ", or a bare `f` inside `$(( … ))`" for an int function |
| a collection operand: `len f`, `join f`, `attest … in f`, `=f` | the same SB4019; the positional rule stands down |
| a bare `f` inside `$(( ))` | the nullary call: an int function's value, else SB4030 as for `(f)` |
| `unset f` | SB4030 naming the function, not advising `f=""` |

The binder check shares DD#125's guard (`validate::check_reserved_names`)
and the read check shares its classifier (`classify_read`), so reserved
names and function names cannot drift apart. A declared clash is reported
once, by the guard; the later reads of the declared name are not a second
fault. Pinned by `58.7` and `58.68`-`58.92` in `spec/types.sh`.

## Interaction with existing syntax

- `int x` remains the declaration keyword (DD#16). `int` is only
  dropped as a keyword for function return types if `-> int` is
  used instead.
- ~~`(( ))` is the arithmetic statement form for reassignment and
  boolean tests.~~ DD31 separates mutation statements from consumed comparison
  contexts. It is NOT a declaration form — `int x` is.
- `$(( ))` is the arithmetic expression form that produces a value.
- DD#17/Option C: `$(func)` is a capture-call whose result **type is the
  callee's return type** — a string for string functions, the integer
  `return` for `-> int` functions. A `-> int` function may ALSO be used
  in `$(( ))` / `(( ))` (arithmetic composition). (DD#58 originally
  narrowed this to "string functions only"; Option C, `a8ac707`, widened
  it back — see the amendment at the top.)

## Non-void enforcement (DD#55 gates 55.13, 55.16)

`-> int` functions are non-void by definition. A bare call `f` in
statement position is a compile error [SB4016] — the return value would
be silently discarded. Capture the value with `$(f)` or arithmetic call
syntax, or explicitly discard it with an in-process `- f`. Boolean
contexts are not value consumers: an int function used as a predicate is
SB4030 (DD#74).

## Integer values are not statuses

DG ruled on 2026-11-05 (journal 573): integer and status results are
different types. Using an integer function's answer as a status is a type
error, in the same family as mixing string and integer values, not an
unhandled-status error.

A direct `-> int` function call is therefore not a legal pipeline stage,
whether bare, negated or prefixed with `-`. The error is SB4030.
Discarding a stage's status does not repair the stage's type mismatch.
The rule holds in every otherwise valid pipeline position and surrounding
handling context.

Likewise, `return f` in a non-int function cannot turn an int f's answer
into a status; redirects or a composite producer do not provide a cast.
Int-to-int return forwarding remains valid. A wrapper must discard the
integer as a value or deliberately produce its own status, rather than
forwarding the integer as one.

Ordinary integer captures, in-process integer-value discard, explicit
numeric status construction (`return N`) and explicit predicate production
(`return (( ... ))`) retain their existing contracts. No new declaration
or conversion syntax is introduced.

Pipeline and return-producer enforcement are implemented in journal 577.
`q-int-function-pipeline-status` covers direct stages;
`enforce-function-return-kinds` covers compatible and incompatible
return-producer forwarding.
