title: "Reject literal NUL in regex patterns; consider banning raw source NUL"
status: done
outcome: pushed
priority: P2
kind: question
component: [sash]
depends: []
gates:
  - "NUL-valued regex patterns diagnose explicitly rather than compiling a prefix"
  - "the scope of a source-wide raw-NUL ban is settled with DG"
  - "escaped NUL string values remain supported"
  - "focused real-CLI specs pin static and dynamic pattern rejection in both backends"

**Historical native handoff imported from the C++ experiment on 2026-12-01.**
The implementation descriptions and source spellings below belong to that
earlier reference, not a fresh current-main finding. Reconcile this request
against current DDs and specs during the
[baseline inventory](cpp-current-main-baseline.md).
In particular, the source-wide raw-NUL question is not an adopted policy.

## Requested

DG requested this native backlog item during the C++ regex unit:

> add a backlog task for native to disallow a literal NUL in a pattern
> (and probably everywhere, since $'\x00' is availalbe)

Do not implement native behavior changes as part of the C++ runtime unit.

## Pattern boundary

The Plan 9 `regcomp9` interface is C-string based. The native wrappers
copy the counted pattern and append a terminator, but an interior NUL can
still make the engine compile only a prefix. Diagnose a NUL byte in an
evaluated regex pattern instead of allowing that silent interpretation.
Cover literal/static patterns and dynamic/computed patterns at their
respective validation/runtime boundaries.

A regex escape such as ordinary quoted `'\x00'` carries backslash/x/digits
to the engine; it is not the same as a literal zero byte in the pattern.
Keep those two inputs distinct.

## Broader source question

DG also proposed rejecting raw NUL bytes throughout source text. Settle
that scope before implementing a blanket source rejection.
Distinguish a raw zero byte in the source file from `$'\x00'` or `$'\0'`,
which explicitly construct NUL-bearing **string values**. The latter
remain useful for counted strings and DD#99 records; do not ban produced
NUL values everywhere.

This is separate from DD#63's deliberately retained native **subject**
boundary at the first interior NUL. Do not silently reopen or change that
behavior while implementing pattern/source admission.

## Evidence and completion

The counted native wrappers are `sash_regex_match`, `sash_regex_match_str`,
`sash_regex_match_into`, `sash_regex_matchall_into`, and `sash_regex_replace`
in `sash-rt/src/lib.rs`; inspect the current literal-validation path too.
Add focused specs for the exact diagnostic, including bytes after the NUL,
an empty prefix, and computed patterns. Keep escaped NUL string-value
controls, and use an independent expected failure rather than another
backend as the only oracle.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: status `pending` becomes open. The pattern half is
delivered: SB5023 "pattern contains null byte" (regex_validate.rs:39;
rxcompile.1 at regex.sh:713-716, added at 2bf0550f, dual-mode); sash_is_regex
(sash-rt lib.rs:2864-2867) rejects NUL, and DD132 R3 makes r? proof mandatory
(journals 648/661; regexvalid.4 covers the edge shapes). A literal function
argument containing NUL gives SB5106, and escaped `$'\x00'` values remain
supported. Raw NUL in source is accepted: inside a double-quoted echo string
it compiles and prints the byte, and in a comment it compiles. The filed kind
task maps to question.

FLAG for DG: only gate 2 is undecided, the scope of a source-wide raw-NUL ban
(the task says it is "not an adopted policy"). Settle it, or close the task
since the pattern half is delivered?

## Closed, journal 748

DD142 settles gate 2, the only one the grooming above left open. DG decided
it on 2026-12-26 (journals 739 and 740): a raw NUL anywhere in the source,
comments and strings included, is SB4081, and a `$'…'` escape still puts
one in a string (DD142 rules 1 and 5). `srctext.6` pins the refusal. The
other gates were already delivered: `rxcompile.1` pins SB5023 for a literal
pattern and `regexvalid.4` the `r?` refusal of a dynamic one, in native and
C alike.
