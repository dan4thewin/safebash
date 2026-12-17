title: "DD#111 — a value intrinsic is exempt inside `$( )` only when it *is* the substitution"
status: accepted

1. A value intrinsic is legal in `$(…)` only as the capture's lone producer,
   where it is rewritten to a value (DD139). It has no ordinary
   statement-position meaning.
2. Capturing a statusless value leaves no result for `-` to discard.
   This includes `arg`/`getenv` with a default (DD101).
3. Bare `arg`/`getenv` supply separate presence status requiring explicit
   handling or discard. Every lookup form's string remains tainted.
4. `$(mkdtemp [DIR])` supplies a direct clean/NUL-free pathname and operational
   creation status (DD135). Ordinary implicit checks or legal handling/discard
   apply without widening the sole-producer rule.

---

# DD#111 — a value intrinsic is exempt inside `$( )` only when it *is* the substitution

## The rule

`status`, `getpid`, `getcpid`, `getenv`, `len`, `join` and the rest of
`VALUE_ONLY_INTRINSICS` produce a value and have no statement-position
meaning. DD#23's machinery makes that SB5073 everywhere — except inside a
command substitution, where `$(status)` is the whole point.

That exemption is now **exactly as wide as the rewrite that justifies it**: an
intrinsic is exempt only when it is the lone top-level statement of the
substitution body. Anywhere else in the body it is SB5073.

```sh
echo "$(status)"                # fine — the intrinsic IS the substitution
echo "$(echo a; status)"        # SB5073
echo "$(status; echo a)"        # SB5073
```

<del>

```sh
x=$(if [[ 1 = 1 ]]; then status; fi)   # SB5073 — nested, so nothing rewrites it
echo "$(echo a; echo $?)"       # fine — `$?` is punctuation, legal anywhere
```

</del>

DD118 governs equality and vacuous tests; DD55 governs status permission~~,
including fresh permission at capture entry~~. Under DD139 a capture is not a
body, so its producer's operands read the surrounding status.

The whole-substitution exemption does not make every prefixed spelling
legal. DG rejected `$(- toupper abc)` and other value-intrinsic captures
with no separate status to discard (DD55, 2026-11-08; journal 590).
The capture consumes their value. DD101's bare `arg` and `getenv` forms
instead supply a separate lookup status. Consume or discard that status,
even when the string is used; `$(- arg N)` / `$(- getenv NAME)` discard
only presence and leave the value tainted. With a default, either
lookup returns only a value, so an inner `-` discards nothing and rejects.
The 2026-11-12/13 lookup changes are implemented in native and C
(`require-getenv-status-handling`, journal 663); general statusless-prefix
rejection remains with `reject-statusless-intrinsic-suppression`. Neither grants new
statement-position meaning to an intrinsic or changes the sole-statement rule.

DD135 adds `$(mkdtemp [DIR])`: a direct constructed pathname plus
operational creation status, not stdout capture or mandatory-consumption
lookup presence. Ordinary unhandled creation failure aborts before
assignment. A legal untyped capture-condition consumes the status; an inner
`-` explicitly discards it. Handled recoverable failure supplies empty
text and failure, never an old pathname. The sole-producer and result-use
rules still apply. The optional parent is an ordinary checked string
operand, not a template; omission selects `/tmp`. Native/C delivery is
recorded in [mkdtemp-value-intrinsic](../tasks/mkdtemp-value-intrinsic.md).

DD132 gives scalar `match`/`sub`/`gsub` a real
match/no-match boolean alongside their text. Captures may discard
that boolean with `$(- sub ...)` / `$(- gsub ...)`, or consume it through
DD88's regex capture-condition extension. This does not exempt other
status-less intrinsics, widen the sole-statement rule, or invent an
unrestricted bare statement form. Substitution sugar explicitly projects
text and discards the boolean. Journal 652 records implementation;
journal 661 records acceptance.

## Why

Variables are not magic in sash. `$?` is not a special parameter the way bash
has one; it is **punctuation sugar for the `status` intrinsic**, and the same
holds for `$$`/`getpid` and friends. The intrinsic is the real thing.

`bareword_shortcut_expansion` (`parse/expr.rs:677`) is what makes `$(status)`
mean anything: it recognises the substitution and rewrites it into the value.
It opens with `let [stmt] = stmts else { return None }` — **one statement
only**.

The validator meanwhile exempted a value intrinsic from SB5073 *anywhere*
inside `$( )`. The exemption was wider than the rewrite. With two statements
nothing rewrote the intrinsic, every compile-time check passed (`status` really
is a registered builtin), and it was dispatched as an external:

```
$ sash -c '/bin/true; /bin/echo "$(echo hi; status)"' -o t && ./t
sash: bug: bare command passed to sash_exec (expected absolute path)
./t: status: command failed (exit 127)
```

An internal assertion message substituted into the program's own output. This
is *verbatim* the failure `bareword_shortcut_expansion`'s own doc comment says
it exists to prevent — the original fix handled the single-statement case and
left the rest.

## Why not widen the rewrite instead

The alternative was to give a bare `status` a statement-position meaning inside
a body, so `$(echo hi; status)` would print `hi` then `0`. Rejected: **that
spelling already exists and already works.** ~~`$(echo hi; echo $?)` prints
exactly that, today, because `$?` is legal punctuation in statement position.~~
Widening would buy a second spelling for the same thing at the cost of
contradicting the rule SB5073 states — that a value intrinsic has no statement
position — everywhere else in the language.

Narrowing keeps one rule with one exception, and the exception is the shape the
parser can actually honour.

## Diagnostic

DD139 (2026-12-13) rejects every statement list in a capture outright.
`enforce-capture-single-producer` folded this message's multi-statement case
into DD139's single diagnostic, SB5113 (journal 716); the lone-intrinsic
rewrite is unchanged.

Same code, SB5073, because it is the same rule. Different wording: the
statement-position message says the intrinsic is "only valid inside a command
substitution", which would be actively misleading for a use that *is* inside
one. The substitution-body message names the real constraint and points at the
capture spelling:

```
`status` is a value intrinsic — inside `$( … )` it is recognised only when it
is the whole substitution, not one statement among several. Capture it first
(`x=$(status)`) and use `$x` here
```

## Scope

Only bodies that would not otherwise be rejected reach this. A body containing
a real external (`$(/bin/true; status)`) is SB5020 on taint first. Bodies built
from builtins are the live path, and were the silent ones.

## Notes

Found by the branch-coverage loop, probing `parse/expr.rs:678` — the
`let [stmt] = stmts` arm itself. The coverage spec for that branch (`cov.204`)
uses `"$()"`, deliberately, so no spec pins the buggy shape.

Specs `23.25`–`23.30` and `23.33` in `spec/commands.sh`. DD139 made
`23.25`–`23.29` located SB5113 refusals, retired `23.32` and respelled `23.31`
as `23.33`, its function form. `23.24`, which pins the exemption, is unchanged
and still passes.
