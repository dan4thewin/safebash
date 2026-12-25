title: A strictly non-executing sash-expand assignment loader
date: 2026-12-11

# A strictly non-executing sash-expand assignment loader

DG started the loader backlog in a dedicated worktree and confined changes
to `sash-expand/` and notes/docs. Two questions were settled during delivery:

> Keep coverage inside sash-expand/tests; sash-expand is a helper utility
> and not part of the safebash language spec

Actual stock-parser probes also found valid Bash words represented
incorrectly, including continued unquoted words and escaped spaces just after
a closing quote. DG rejected a normalization workaround:

> assume a well behaved subset that parses cleanly via tree-sitter-bash;
> utility should exit with error should anything outside the subset be detected

The AI implemented those boundaries. Stock tree-sitter-bash is used without
a grammar fork or handwritten parser fallback. The main compiler is unchanged.

## Implementation

The CLI accepts a filename, stdin by omission or `-`, `--help`, and `--`
for dash-prefixed paths. It checks all syntax before evaluation and evaluates
the complete input before writing anything. A closed evaluator accepts only
simple assignments, comments, quote-aware words, named variables, `:-` / `:+`
and the four prefix/suffix stripping operators. Unsupported syntax is refused
even in unselected operands. Single-quoted command-looking text and inherited
values remain data.

Stripping operands are opaque `regex` nodes in the stock grammar. They are
reparsed as default-operand syntax with the same parser and refusal checks;
extracting their text as an already-safe literal would conceal nested commands.
The evaluator retains quote provenance for wildcard matching. `*` matches a
sequence and `?` one Unicode scalar; quoted wildcard characters are literal.
Unquoted bracket patterns and tilde are outside the subset. No pathname
expansion, argument splitting, commands, exports, arrays, arithmetic or indirect
expansion are added.

Inherited variables seed evaluation; preceding assignments feed later ones.
Only input-assigned names are emitted, once each, in first-assignment order
with their final values. Raw output is not shell source and embedded newlines
are not escaped. Unicode literal copying and all four stripping boundaries are
character-safe. Lone/unterminated quotes, including missing-token recovery,
produce exit 1 rather than panic.

DD133 applies to final bindings and help. An initial descriptor check
distinguishes inherited closed stdout from other failures before opening input
could reuse fd 1. Public rustix performs unbuffered writes with short-write and
EINTR handling, quiet EPIPE exit 1 and reported other errors. This avoids
standard Rust stdout's surprising successful treatment of EBADF on an open
read-only descriptor. Failed stderr delivery cannot introduce an I/O panic.
There is no buffered destructor whose flush failure can disappear.

> **Correction (journal 737, 2026-12-25).** The initial descriptor check
> could not fire on Linux. Before `main`, Rust's std opens `/dev/null` in
> place of a closed descriptor 0, 1 or 2, so the check always found fd 1
> open; an inherited closed stdout was discarded by that route instead.
> Journal 713.08 had traced the reopen for the converter. Journal 737
> removes the check, and DD133's Implementation section records the
> mechanism.

## Evidence and integration

The existing real-CLI suite now has 30 tests. Its one old unquoted-space
fixture is migrated to a quoted Bash assignment; it is not weakened.
Owned inert fixtures compare quoting, escaping, comments, continuations,
nested selection, pattern quoting and Unicode behavior against Bash.
An additional generated corpus compared 1,336 accepted inert word/value
combinations with Bash and found no mismatches. Arbitrary system configuration
was never sourced.

The original release binary was saved before edits. Running the final suite
against it gives 19 passing / 11 failing tests, including the original Unicode
and lone-quote defects. Six independent temporary reversions each made their
focused assertion red:

1. Disable parser recovery refusal: an unterminated double quote no longer
   produces the required clean input-error exit.
2. Treat opaque stripping patterns as literals: nested command syntax becomes
   successful input, violating the refusal assertion.
3. Restore byte-index stripping boundaries: inherited `é` panics at byte 1.
4. Treat EPIPE as success: the required exit-1 assertion fails.
5. Diagnose EPIPE: the independent silence assertion fails.
6. Discard other stdout write errors: `/dev/full` incorrectly succeeds.

All reversions were removed. The helper suite, formatting and all-target
Clippy pass. Serialized `mk -p 1 test` passes the compiler/converter/helper
suites and component controls.

The first full consumer gate predicted all 13,903 ids new in this worktree's
fresh, independent `spec.db`, with zero flips or retirements. Accounting and
the comparison's independent can-fail controls passed, but native/C `54.1`
failed. Its retained xtrace showed the legacy fixture wrote
`GREETING=Hello ${NAME}` unquoted; the new helper correctly rejected the
resulting command syntax. DG approved a one-line exception in `spec/misc.sh`
to write `GREETING="Hello ${NAME}"`. The integration assertion and its ids
are unchanged; no helper coverage is added to the language suite.

Both standalone `misc.sh` modes pass with checkout binaries prepended:
154 native passes, 135 C passes and 19 existing C skips.
The final consumer gate predicts `NEW=0 FLIPS=2 RETIRED=0 TOTAL=13903`,
the two recoveries being exactly native/C `54.1`.
It passes in 380 seconds: rowids 13904-27806, 13,881 passing, zero failing
and the same 22 skips. Both predicted recoveries occur; there are no new ids,
retirements, ghosts or plan mismatches. The independent regression/recovery
and first-ever-id comparison controls pass. Its prerequisite suites pass
309 compiler, 27 converter and 30 helper tests, plus component gates.

The manual, GUIDE, DD54 and linked input-bug owners describe the delivered
subset. DD133 and its shared task record only the helper's partial delivery;
compiler and converter stdout work remains open. No source outside the helper
is changed except the explicitly approved integration fixture line.
