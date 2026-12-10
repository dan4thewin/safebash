# Scalar word facts from the checker

**2026-12-02.** Continuing DG's authorized current-main transpiler roadmap,
the AI retained source-linked scalar classifications on
`cpp-current-main-integration`, after `7995a65c`. This is a shared-fact
prerequisite, not a language change, JSON delivery, or generated C++ slice.

## One classifier, final scoped answers

`CheckedTypes.scalar_types` associates source IDs with the current checker's
scalar word classifications. The existing scalar classifier now distinguishes
known types, unconstrained slots, and structural carriers. Its compatibility
wrapper preserves the previous answers used by native checks; this increment
does not implement accepted-but-pending type-policy changes.

On successful checking, the canonical scoped statement pass applies that
same classifier using the final environments. Known collection signatures
therefore supply the actual array/map element type through forwarded slots
and captures that inherit them. Unconstrained slot reads and defaults remain
explicitly unknown, rather than exporting the checker's provisional string
answer as an inferred signature. Quoting still produces a known string.

Array/map initializer and test carriers are not scalar words and receive no
entry. A numeric word remains a string even when its destination is integer.
Binding-valued operand roles also remain independent: the spelling naming
a collection is not its element type or an ordinary evaluated scalar read.
Unidentified nodes receive no fabricated identity; repeated visits must
agree on the classification.

Arithmetic intrinsic arguments use the existing shared reconstruction path.
That builder now preserves the original operand root's source metadata,
without changing its old diagnostic span. `(strlen 123)`, grouped `$third`,
and `(len A)` retain their actual word meanings; occurrence inside arithmetic
does not make all three integer operands. No exporter-private operand grammar
or typing implementation was added.

## Evidence and controls

Two cross-pass API tests join source nodes, checked binding types and the new
table. They distinguish integer destinations from numeric string words,
all four known collection types, forwarded slots, defaults, integer-return
captures, quoted and buffered strings, nested inherited inputs and EXIT.
The second fixture preserves missing/unknown collection signatures and
unknown slot reads, while keeping an outer quoted result string.
The source census checks scalar presence, structural absence, intrinsic-root
links and behavior when IDs are absent.

The original API had no such table, so failure to compile these new assertions
against it would not be behavioral negative evidence. Instead, five isolated
mutations compiled successfully and failed exactly the predicted assertions:

| Mutation | Observed failure |
|---|---|
| Clear the retained table | Both new API tests |
| Remove final slot signatures only from the retention environment | Scoped known-type test |
| Export provisional unknown-slot defaults as known | Unknown-slot test |
| Restore reconstruction's original metadata-dropping constructor | Source-linked intrinsic operand test |
| Label every reconstructed intrinsic operand integer | Intrinsic operand-type test |

Two test-helper drafting errors and an initially non-compiling control closure
were corrected; none counts as negative evidence. All five final mutations
are restored, with exact positive source/compiler/runtime/lock identities.
Small test-helper extractions satisfy the unchanged live complexity rubric.

Both exact source fixtures also pass the real native/C CLI paths before and
after. The known-type fixture prints
`5 6 8 9 red blue 8 7 7 7 8 red 1 data data 7`, then EXIT prints `7`.
The dormant-slot fixture prints nothing. Both exit zero without compiler or
runtime diagnostics. Janet schema-5 and emitted-C artifacts are byte-identical
to the frozen originals.

The ordinary `NEW=0 FLIPS=0 RETIRED=0 TOTAL=13686 SKIPS=13` gate passes:
rows `7951116-7964801`, 6972 native and 6714 C checks, 13673 passing and
thirteen existing skips. The sweep took 370 seconds. Every identity and
status from baseline rows `7937430-7951115` is preserved, without additions,
retirements, ghosts or plan mismatches. Rust tests pass 258/27/20.
Formatting, strict compiler Clippy-with-tests and totality checks pass;
publication uses the ordinary hooks without bypass.

Evidence is in the session's `files/cpp-checked-expression-facts-20261202/`:
frozen before/positive sources and compilers, exact source fixtures,
artifact/execution comparisons, compiled control results and gate records.

## Remaining work

These are scalar word classifications, not every arithmetic-node type or a
complete operation/conversion and collection-construction model.
The [shared-facts owner](../tasks/ir-checked-source-facts.md) remains open
for those joins, mutability, actual private-entry initialization/lifetimes,
function/call-slot identities, result channels, capture provenance and the
driver package. JSON, the independent Rust consumer and generated-code
acceptance remain implementation work under the same authorization.
Native main and the original experiment/reference worktrees remain separate;
this increment does not authorize adoption onto main.
