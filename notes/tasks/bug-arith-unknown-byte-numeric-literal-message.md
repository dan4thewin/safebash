title: "Bug: an unknown byte in arithmetic is reported as an \"invalid numeric literal\""
status: open
priority: P4
kind: bug
component: [sash, spec]
rc: known
depends: []
gates:
  - "a byte that begins no numeric literal (`\"`, `'`, a backtick, `@`) reports what it is, without the 0x/0o/0b advice"
  - "`16#ff` keeps the numeric-literal message (aclose.14); the ruling for a `.` after a digit (`1.5`) is recorded"
  - "`(len @a)`, `(len @{a})` and `(len \"a\")` point at the bare name, `(len a)`"
  - "a spec pins each byte class's message text in both backends"

## What

DD#72 rule 3 makes an unknown byte in arithmetic an error. The tokenizer's
fallback (`push_arith_token`) emits it as a `BadLit`, and
`arith_bad_literal_error` reports every `BadLit` it does not recognise as a
malformed numeric literal. The code is right; the text is wrong for any byte
that begins no number. Measured 2026-12-20 on branch
`dd141-named-parameters`; each row is SB4035 at the `$((`:

| Program | Message |
|---|---|
| `echo $(( 1 @ 2 ))` | invalid numeric literal '@' — use 0x/0o/0b prefixes; leading-zero octal and base#digits are not supported |
| `echo $(( 'a' + 1 ))` | invalid numeric literal ''' — … |
| `` echo $(( `echo 3` + 1 )) `` | invalid numeric literal '`' — … |
| `str s=3` / `int n=$(( "$s" + 1 ))` | invalid numeric literal '"' — … |
| `int x=1` / `echo $(( x . 2 ))` | invalid numeric literal '.' — … |
| `echo $(( 1.5 + 1 ))` | invalid numeric literal '.' — … |
| `echo $(( 16#ff ))` | invalid numeric literal '#' — … |

The last row is correct as it stands. `collect_arith_content` rejoins
`16#ff` as `16 # ff`, so the `#` arrives alone, and the base#digits advice is
exactly the right advice for it (aclose.14 pins it). `1.5` is arguably a
numeric literal too, though sash has no fractional numbers to point at.

Journal 740 (2026-12-26) took the backtick row out of the fallback.
`arith_bad_literal_error` gives a backtick an arm of its own: SB5076, still at
the `$((` (1:6 in the row's program), saying that sash has no backtick command
substitution and naming what works in arithmetic. 67.12 pins it, so the first
gate already holds for the backtick.

The same rows inside an sexpr's first argument (`(strlen "$s")`) reported
SB4020 "expected `)`" until the M1 fix on the same branch, which admits a
malformed operand into the call's argument list. They now report this
message, so fixing it here fixes both positions.

M1 also moved a collection operand spelled as a splat or a quoted name onto
this message. Each row below is SB4035 at the `$((`, after `array a=(1 2)`;
before M1 each reported SB4020 "expected `)` in arithmetic expression":

| Program | Message |
|---|---|
| `echo $(( (len @a) ))` | invalid numeric literal '@' — … |
| `echo $(( (len @{a}) ))` | invalid numeric literal '@' — … |
| `echo $(( (len "a") ))` | invalid numeric literal '"' — … |

`len` takes the bare collection name, so these deserve that advice
(`(len a)`). Value context already says so: `$(len @a)` is SB5062.

## Direction

Distinguish the `BadLit` producers instead of letting the fallback speak for
all of them. `scan_arith_number` and `scan_radix_literal` produce real
malformed literals, and both begin with a digit. The unknown-byte fallback
produces a single character. A quote could say that arithmetic has no
quoting. A backtick now has its own message (journal 740), which echoes F14's
nested-`$( … )` advice. `#` keeps its current text.

The message wording is a reversible choice. Decide it, and report it to DG.
