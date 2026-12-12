title: Line-safe default output and lossless null records
date: 2026-12-11

# Line-safe default output and lossless null records

DG asked for a concrete example of the loader manual's embedded-newline
warning, then noticed the same literal newline was accepted in single quotes
but rejected in double quotes. The AI reproduced the discrepancy and inspected
the stock parser's tree: single-quoted contents occupied one node, while
double-quoted text used separate content nodes with literal LF bytes in the
gaps. The evaluator's gap check incorrectly rejected those bytes. The parser
itself represented the form cleanly; this was an evaluator bug, not an accepted
subset limitation.

DG then raised the usability problem of multiline records. Discussion first
considered stripping literal newlines, then DG selected replacing them with
spaces and requested implementation. The agreed contract is:

1. Evaluate all assignments with their original values, including literal
   newlines from either quote form, inherited variables and expansions.
2. Default output replaces each final-value LF with one ASCII space and
   ends each record with LF. Consecutive LF bytes become consecutive spaces;
   existing spaces, tabs and CR bytes are untouched.
3. `-0` / `--null` preserves values exactly and ends each record with one NUL,
   with no extra LF. Output framing does not alter evaluation or help text.
4. Quote-aware backslash-newline continuations remain syntax: when removed
   during evaluation, null output does not recreate them.

The AI implemented serialization only after evaluation. Double-quoted node
gaps accept and preserve literal LF bytes, while still rejecting other
unaccounted text and removing legal continuations. No source normalization,
parser fork or handwritten parser fallback is added.

## CLI and coverage

The flags work with file input, implicit stdin, explicit `-`, and `--`.
Options may appear before or after a filename. `--` protects a filename named
`--null`; empty input emits no records. Existing final-binding order, duplicate
assignment handling, strict refusal and DD133 output failures are retained.

The helper CLI suite grows from 30 to 34 tests. Four focused cases pin:
default LF-to-space replacement with surrounding whitespace and both quote
forms; exact null output and both aliases/input forms; evaluation before
framing, demonstrated by stripping a newline acquired from the environment;
and literal double-quoted newline gaps before, between and after expansions
versus backslash-newline continuations. The owned Bash comparison fixtures now
use NUL framing on both sides so evaluated values remain directly comparable.
Stdout failure controls also run in null mode and with null-plus-help.

The pre-change binary gives 27 passing / 7 failing CLI tests. Independent
temporary regressions each turn the corresponding focused case red:

1. Restore raw LF bytes in default output.
2. Normalize newlines while assigning, before later pattern stripping.
3. Use LF instead of NUL for null-mode record separators.
4. Drop double-quoted literal-newline gaps as if they were continuations.

All regressions are removed. Helper formatting, all-target Clippy and the
34-test real-CLI suite pass. The ordinary `mk -p 1 test` and full consumer
gate use `NEW=0 FLIPS=0 RETIRED=0 TOTAL=13903`: no language-spec fixture,
assertion or id changes are needed.
Both pass. The gate takes 385 seconds, recording rowids 27807-41709:
13,881 passing, zero failing and the same 22 skips. There are no flips,
new ids, retirements, ghosts or plan mismatches; the independent comparison
controls pass. Compiler/converter/helper counts are 309/27/34, with component
gates also green.

DD54, the manual, GUIDE and the loader owner record the new serialization
contract. Changes remain within `sash-expand/` and notes/docs.

DG subsequently caught ambiguous manual wording that appeared to reject all
inherited variables. The manual now states explicitly that inherited variables
are accepted, but their names and values must be valid UTF-8. Behavior is unchanged.
