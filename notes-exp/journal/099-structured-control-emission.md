title: Structured generated functions and control flow
date: 2026-12-12

# Structured generated functions and control flow

DG requested the next [readability rehabilitation](../tasks/cpp-readable-oracle-output.md)
task. The AI implemented the [structured-control owner](../tasks/cpp-structured-control-emission.md),
following shared support, source names and expression-first rendering.
The goal remains ordinary generated C++ that exposes the source algorithm,
not merely shorter output or a second display mode.

## Implementation

Ordinary conditions and while/until headers now use the expression renderer.
Simple C-for init, condition and update sections occupy a recognizable C++
header. More complex condition/header work retains its necessary local
sequencing rather than being hoisted or silently dropped. Short-circuit
operands remain lazy, and reached checked arithmetic still executes.

The shared source adapter's `source_test(bool)` projects a test's truth into
source status. It does not replace the independent full numeric status
returned by functions and readers. False-with-zero reader EOF remains distinct
from an ordinary false test.

Checked scalar signatures determine whether a function needs an argument
vector. Real void/status/int functions and exact typed collection references
remain; unused scalar vectors disappear from declarations and calls together.
Fresh private locals still receive meaningful-zero initialization.

Loop emission uses retained lexical destinations and the actual C++ scopes
the emitter constructs. Ordinary break/continue is direct when those scopes
match. Counted outer transfers and reader callback boundaries retain explicit
routing. A C-for continue executes the destination's update once; exits do
not. A callback cannot return or jump past its reader's close/wait/check
completion. Transfers resume afterward, including through nested readers.
Bodies without relevant transfers no longer declare pending-transfer state.

These are consumer rendering changes using existing checked facts, not new
source validity analysis, native-plan replay or a producer/wire redesign.
The reusable adapter remains in `sash/source.hpp`.

## Evidence

Three inert authored fixtures extend the existing generated suite:

- `readable-control` pins natural signatures, conditions and loop headers,
  direct ordinary transfers, full status versus truth, fresh locals and the
  absence of unused machinery.
- `control-header-effects` pins lazy/effectful headers, evaluation order,
  condition transfers and ordered multi-write C-for sections.
- `control-counted` pins counted destinations in nested loops and captures.
  Its shape assertions also inspect the existing `reader-transfers` fixture
  to pin machinery for transfers through reader callback completion.

Eight focused executions and all three new generated-shape assertion groups
pass. The frozen original consumer fails all three shape assertions. The
checks inspect actual output without fixing incidental temporary numbers.

Four independently compiled regressions each produce their predicted failing
execution: bypassing a C-for update on continue, choosing the wrong counted
destination, returning before reader completion and eagerly evaluating a lazy
condition. The four-case private positive passes before and after the controls;
all private mutations are restored and live source/product identities retained.
The ordinary corpus supplies broader capture, redirect, handler and publication
preservation coverage.

## Acceptance and boundary

Fresh Linux GCC 9.4.0/C++17 acceptance passes 158 fixtures, 244 generated
executions, 243 native comparisons, 303 consumer-boundary groups, 106 runtime
groups and four regex-helper I/O cases. Consumer formatting, strict Clippy and
the locked build pass.

The ordinary native preservation gate passes with
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13853 SKIPS=22`: rows 8735865-8749717 contain
13,831 passes and 22 existing C skips, with no failures, additions, flips or
retirements. Rust units are 309/27/20. The native compiler/runtime and all
three lockfiles retain their accepted identities.

Evidence is in the session's `cpp-readable-control-20261212/` directory,
including the original consumer, focused campaigns, four compiled regression
patches/results, `acceptance-baseline.json`, `predictions-final.json`,
`gate-01.log` and `slice-final.log`. The fresh accepted corpus/build are
`corpus-readable-control-final` and `readable-control-final` under
`sash-cpp/build/`.

Only the structured-control owner closes. Its completion makes the
[integrated readability review](../tasks/cpp-readable-output-acceptance.md)
ready; that owner and the coordinator remain open. No operational script was
executed or added as a fixture. Main adoption, the independent trace track,
generated signals, immediate failure-unit timing, ERR attempts, fresh coverage,
renewed platform campaigns and `notes-exp/` consolidation remain outside this
increment.
