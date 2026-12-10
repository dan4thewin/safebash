# Loop destinations and executable body boundaries

**2026-12-02.** Continuing DG's authorized current-main transpiler roadmap
after `5741028a`, the AI retained lexical loop-transfer facts and repaired
the coupled, already-owned body-boundary defect. Work remains isolated on
`cpp-current-main-integration`; native main is unchanged.

## Retain the validator's destinations

The existing SB5081/SB5097 walk now returns `LoopControlAnalysis`. Each
validated `break`/`continue` records its kind and actual source/destination
`NodeSource`, keyed by the transfer's source ID. The driver retains this
alongside the actual taint analysis in `SemanticAnalysis`, without moving
the diagnostic gate or repeating the analysis for export.

The walk uses the same canonical structural/capture body accessors and the
shared `loop_jump_index` decoder. Diagnostics precede decoding: an outside
transfer remains SB5081, while invalid counts inside a loop remain SB5097.
Positive overflow clamps to the outermost loop in the current body.
C-for initialization uses the enclosing stack; condition, body and update
use the new C-for. Named functions and executable captures start fresh.

These are lexical destinations, not CFG blocks or reachability facts.
Unused definitions and structurally visited dead suffixes retain their
source meaning. Repeated/template lowering occurrences remain separate;
a C-for source identity does not by itself identify its update block.
Missing transfer IDs produce no invented entry, and missing destination IDs
remain absent in the retained metadata.

Four API assertions pin the real preparation handoff, readable/bound joins,
unused definitions, normal/source-bypass/full-bypass preparation, malformed
counts, absent IDs and API-only header/nested-definition shapes. The latter
are explicitly not claims about accepted source syntax.

Five independent compiled mutations fail exactly as predicted:

| Mutation | Failed assertions |
|---|---|
| Drop the driver's retained transfers | both preparation assertions |
| Decode every transfer as count one | nested destinations; API header/function boundaries |
| Inherit caller loops in captures | preparation body boundaries |
| Inherit caller loops in a nested function | API header/function boundaries |
| Put C-for initialization inside its new loop | API header/function boundaries |

Every control executes the eight-test `loop_` selector; a compilation error
does not count as a failed assertion. All five mutations are restored.

## Repair the actual body boundary

The real-CLI body fixture exposed a named function's overflowing continue
escaping into its caller's loop, in both native and C. This is the same
lowering defect already owned by
[the counted-capture P1](../../notes/tasks/bug-counted-jump-crosses-capture-boundary.md),
not a new target difference or a reason to reinterpret DD68/DD86.

The canonical `lower_body` already serves named calls, function templates
and anonymous captures. It now takes the caller's loop stack before lowering
the body and restores it afterward. The body's loops start empty; ordinary
caller argument evaluation stays outside that boundary. Return/self-tail
targets and block-keyed jump-state deposits are unchanged. No backend- or
capture-specific duplicate fix is needed.

Seven new `bodyjump` source checks cover named break and overflowing continue,
nested capture cleanup, named stdout capture, integer calls and two-level
caller-stack restoration, self-tail calls, and the original bug's kernel-read
and adjacent-attest shape. All assert exact stdout, zero exit and empty
compiler/runtime stderr.

The historical P1 source predates DD128. Its legal modern counterpart comes
from `adjpolicy.8`, retaining the adjacent global attest and changing the
inner transfer to `break 2`. Before the repair, normal checking falsely
rejects it at the SSA taint backstop; `--no-taint` instead exposes the wrong
runtime output. A private checker initially assumed every before case would
run; the recorded compiler error corrected that assumption rather than being
silently treated as runtime evidence. This became `bodyjump.7`, increasing
the recorded pre-sweep prediction from twelve to fourteen new mode IDs.
The existing ordinary-break control is unchanged.

The six other before cases all compile and run cleanly but print wrong
output. All seven fail on both the frozen compiler and an independently
rebuilt two-statement repair reversion, in native/C with and without taint
checking. The restored implementation passes every configuration.

An earlier combined fixture was invalid SB5020 until its captured value was
adjacently attested; that draft is retained, not counted as compiler evidence.
An integer helper fixture was corrected to `return $total` before its
accepted before-control. The first TAP reporter also wrongly expected IDs
where the harness emits ordinals; mapping ordinals to actual source order
fixed the reporter without rerunning the completed native measurement.

## Preservation and gate

The exact two API source constants also run through the real CLI, including
standalone source/IR/manifest and embedded-artifact checks. The destination
fixture is behaviorally unchanged. The body fixture changes from the wrong
`a`, `a`, `z` output to its complete intended output. Of the compared
artifact payloads, only that fixture's emitted C changes; Janet, manifest
and source bytes stay identical. Reverting only the body repair restores
every original payload, including the old C. This separates the behavior
repair from fact retention.

The ordinary serialized gate passes with
`NEW=14 FLIPS=0 RETIRED=0 TOTAL=13736 SKIPS=13`: rows `8129346-8143081`,
6997 native and 6739 C checks, 13723 passing and thirteen existing C skips.
All 13722 identities/statuses in accepted rows `8115624-8129345` are
preserved; exactly `bodyjump.1-.7` in each mode are added. There are no
failures, ghosts or plan mismatches. Units pass 287/27/20; the sweep takes
377 seconds and the full command 383.17 seconds.

All ten positive source/product identities match after restoring the
controls, including the release CLI and unit executable. Runtime and local
locks are unchanged. Session evidence is in
`files/cpp-loop-control-facts-20261202/`, retaining before/positive sources
and products, exact fixture artifacts, structured source outcomes, complete
xtraces, compiled mutation reports and gate row comparisons.

The [shared-facts owner](../tasks/ir-checked-source-facts.md) remains open.
Contextual output/reader, complete result/consumption and target joins still
precede canonical JSON and the independent generated C++ slice. The artifact
is still Janet schema 5. No fresh coverage, ARM/QEMU campaign or main
adoption is part of this milestone.
