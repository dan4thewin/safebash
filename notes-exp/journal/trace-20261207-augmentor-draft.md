title: "Trace augmentor: first draft"
date: 2026-12-07

# Trace augmentor: first draft

DG directed the draft: print equivalent sash from checked JSON IR and insert
stderr echo lines at meaningful places, moving them after status reads and
attests (and, as accepted, after `$!` and `$(waitstatus)`). He accepted the
AI's reversible choices — a standalone Rust tool in `sash-trace/`, its own
JSON decoder, `+ …` records with source lines, and `mk` harnesses — and said
"proceed". The AI implemented it in this session.

The [task](../tasks/ir-trace-augmentor.md) and the
[tool README](../../sash-trace/README.md) state the current contract; this
entry records how it was reached and the evidence.

## Corpus

A wrapper around this worktree's compiler kept every source the native spec
suite compiled successfully (`sash-trace/tests/harvest.sh`). With the C++
generated corpus and tour, 3,729 sources; 3,607 export with plain
`--emit-ir`, and the other 122 need options the plain export does not supply.
A second harvest from scratch gave the same totals; a few hashes differ
because some spec sources embed per-run temporary paths.

## Printer

The first version, written from `docs/IR.md`, round-tripped 3,104 programs.
Failures were all spelling: the IR carries decoded values and parser
normalizations, not tokens. What had to be learned, each from a failing group:

- Unquoted literal rules depend on position. Assignment values and `=~`
  operands keep punctuation (`a=foo&&bar`, `^(a|b)+$` arrive as concatenated
  literals); argument words do not. An empty value is `x=`.
- Inside double quotes, `$'…'` starts a literal part that absorbs following
  text, so a literal needing escapes is written as one cstring run.
  Unquoted, `$'…'` is a separate `single_quoted` part. Backslash is literal.
- Plain splats are `@a`; `@{a}` is rejected (SB5033). Attest-all drops its
  `in`; `attest x ((…))` keeps arithmetic form. A substring with a negative
  offset is `${s:(-2)}`. Negative arithmetic literals print as hex.
- Mixed `&&`/`||` in `[[ ]]` needs explicit parentheses (SB4053); there is
  no test-paren node. Arithmetic assignment subscripts print without `$(( ))`.
- Subscript quoting differs between an assignment target (quotes removed:
  `m["a[0]"]`) and an expansion (balanced brackets literal: `${m[a[0]]}`).
  A single `'` subscript needs the `$\'` shorthand.
- `CMD &` has a synthesized right operand `true`; the printer checks for it
  and prints `CMD &`.
- `group` covers both `{ … }` and the parser's split of `(( a, b ))`; the
  wire does not say which. Only parse-time position checks depend on it, so
  the printer chooses by content and position.

At delivery, 3,606 of 3,607 re-exported to the identical program tree and
checked facts (node IDs included; locations and authored command spellings
ignored), and printing the re-exported document reproduced the same text.
The refusal was `"${foo:-"x"}"`; see the follow-up below.

## Augmentation

Making the augmented programs compile and behave exposed the real costs of
plain `echo >&2`. Each was measured, then answered with a mechanical rule:

| Measured | Rule adopted |
|---|---|
| 86-88 programs: SB5020 at a caller of `$(f)` once `f` contained a record | Any redirect makes a capture body kernel-backed (`capture_purity.rs`), and kernel output is tainted. Functions reachable from a buffer-eligible capture, and capture bodies themselves, get no records. |
| About 45 programs: SB5020 reading a tainted global in a store record | Read a value only when it is constant or attested by the next statement. Taint is the compiler's judgement; the augmentor does not repeat it. |
| `int n=$(f)` followed by assignments exited 42, augmented 0 | Status flows across statements that do not set it. Write records only just before a statement that sets status itself; otherwise drop them. |
| Records reported a later value or the wrong moment | Drop a pending store record that would cross a compound statement or a rewrite of its binding. |
| Records in stdout through `$(f 2>&1)` and `2>` files | No records in functions reachable under an fd-2 redirect; none at all if `exec` redirects fd 2. |
| Pipeline stages' records interleaved mid-line | `echo` writes text and newline separately; `write "…$\n"` of one literal is one write call. |
| SB5088 when an attest in a following `if` arm was separated | An attest anywhere in the next statement counts as restricted. |

A suspected runtime duplication of output was the harness: a store value
containing newlines was stripped only up to its first line. Values are now
bracketed. Bug policy was applied to the `CMD &` placeholder too: strace
confirms it is not executed, and it is not listed as a dependency.

Final, against the second harvest: 3,604 augmented programs compile. All
3,529 that are deterministic with empty input give the original stdout and
status, and identical stderr once records are removed; 2,409 of them emit
records. 75 programs vary between two runs of the original and are not
compared. Two programs (`66a5d…`, `f4545…`) fail SB5088: a function acquires
global `value` and the caller attests it after the call. That relies on the
admission DG ruled out in
[the single-use bug](../../notes/tasks/bug-single-use-taint-escape.md); a
record inside the function is legal under the clarified rule. They are
listed as documented exceptions, not worked around.

## Controls

`mk controls` edits a private copy (its own target directory), disables one
mechanism, and requires its harness to fail. The first run passed every
control vacuously: a relative `CARGO_TARGET_DIR` resolved under the copy, the
stub binary was never found, and the harness exited nonzero. Controls now
count as red only when the harness ran and reported a summary. The
`bare-words` control then stayed green — no corpus literal exercises that
refusal — so a CLI fixture test (`tests/cli.py`) now covers the refusals,
including malformed documents and unsupported nodes in uncalled functions.

All six turn red: broken quote escaping (roundtrip differs/rejected),
unchecked bare words (CLI fixture), restricted placement disabled (402
rejected), status gate disabled (status difference), quieting for buffered
captures disabled (136 rejected) and for fd-2 redirects disabled (output
differences).

## Not done

No compiler, runtime or spec change was made, so no native gate was
required; the copied `spec.db` history is untouched. The augmentor's
harnesses are separate `mk` targets in `sash-trace/`. Execution uses empty
stdin, no arguments and an isolated directory, so many programs exercise
only some of their paths; file effects are not compared. The `NB` builtin,
any IR change for group origin, and adoption remain DG's decisions.

## Follow-up: the quoted-operand refusal

DG asked about the one printer refusal, then approved removing it. Inside
double quotes the lexer reads a `:-`/`:?` operand literally up to `}`, quote
characters included: `"${foo:-"x"}"` has the operand `"x"` and prints `"x"`.
The printer had refused `"` there on the AI's unverified assumption that it
would end the string. Probes confirmed `"${foo:-a"b}"` and `"${foo:-"}"`
keep `a"b` and `"`. The printer now writes such operands unchanged and still
refuses `}` (impossible there) and `$` (SB4070).

All 3,607 corpus documents now round-trip; 3,605 augmented programs compile,
and all 3,530 deterministic ones keep stdout, status and non-trace stderr
(2,409 with records). The two single-use programs remain the only documented
exceptions. All six reversion controls stay red.
