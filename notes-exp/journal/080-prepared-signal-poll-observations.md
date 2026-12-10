title: Prepared signal poll observations
date: 2026-12-08

# Prepared signal poll observations

DG directed recording [uniform caught-attest flow and prompt EXIT](../../notes/tasks/uniform-caught-attest-prompt-exit.md)
in the main backlog, then resuming the transpiler against that direction.
[Journal 079](079-uniform-attest-prompt-exit-handoff.md) records the policy
handoff. This increment retains current native observations without
implementing that native change or choosing the immediate failed-arm boundary.

## Implementation

`SsaProgram::signal_polls` retains typed boundary, acquisition, external
before/after, pipeline before/after, command-bearing exec-before and
reader-finish observations. Each has its final prepared instruction position,
actual optional origin and deferral; reader completion retains the reader ID.

Boundary roles move with their original explicit checkpoint during insertion.
Inserted acquisition polls have their own role, even in a boundary block.
That role denotes planner-inserted acquisition/resolution protection polls,
not an assertion that the referenced instruction acquires a value.
The shared direct-poll classifier now returns typed optional edges; the
pending-signal analysis consumes their presence just as it consumed its old
Boolean pair. Native placement, instruction order and protection are unchanged.

This is an internal snapshot, not source-shaped executable planning.
Templates and non-executable retained instructions remain represented.
Missing source/invocation identities stay absent; repeated visits of one
source call are not flattened. JSON9 still marks planning unavailable and
the independent consumer still refuses signals.

The contextual preparation fixture now uses a legal stdout-producing wrapper,
not the old global-taint escape. Its nested call remains protected during
an unpublished RHS while the later call is not. That measures today's broad
native policy; it does not prescribe that policy for C++.

## Verification and remaining work

The focused assertions cover actual instruction/role/deferral/origin joins,
unique edge observations, boundary cardinality, mixed acquisition/boundary
blocks, two distinct reader sites, fd-only exec exclusion, absent sources,
FLAG/no-signal absence and the distinct contextual visits.
All twenty touched functions meet the live complexity rubric after small
installation and assertion-helper extractions.

All five focused preparation tests pass on the final fixtures. Eight isolated,
independently compiled controls fail the predicted assertions: lost acquisition
roles, post-polls, deferral, source origins, fabricated origins, conflated
reader IDs, lost instruction indices and conflated contextual visits.
Restored positives pass, with private and live source identities preserved.

Both exact fixtures execute through the frozen-before and current CLI in
native and emitted-C modes, with normal taint checking and their matching
runtime archives. The contextual fixture prints `2 payload` followed by a
newline. The direct-poll fixture prints `allowed`, `line`, `other` and
`payload`, each on its own line, then successfully replaces the process with
`/bin/true`. All eight executions exit zero with empty runtime stderr.
All twelve paired artifact payloads are identical: emitted IR, emitted C,
manifest and native embedded source/IR/manifest for each fixture.

The serialized ordinary gate passes with `NEW=0 FLIPS=0 RETIRED=0
TOTAL=13786 SKIPS=22`: rows 8501136-8514921, native 7022 plus C 6764,
13764 passing and 22 existing skips. Every identity and status matches the
preceding row block; there are no additions, retirements, ghosts or plan
mismatches. Units pass 300/27/20; the sweep takes 393 seconds.
Formatting, strict compiler Clippy and totality pass. No fresh coverage or
target-platform campaign ran, and no delivered-signal timing claim follows
from the signal-free execution of these fixtures.

The inventory and its operation/fact/owner omission controls pass. All 279
Rust citation occurrences (224 unique) resolve; ten changed Markdown
documents render and all 226 local link targets exist. Anchors are not checked.
The 145 frozen source/build identities differ only at the three intended
Rust files; the runtime and all three lockfiles remain byte-identical.
Private evidence is in this session's
`files/cpp-signal-plan-after-cdfa861e/poll-retention/`, including the controls,
fixture preservation, complexity measurement and exact row-order comparison.

The [export owner](../tasks/ir-signal-plan-export.md) remains open for
source-edge projection and public planning; [generated placement and execution](../tasks/ir-signal-checkpoint-emission.md)
follow it. Native uniform-flow enforcement and the immediate failed-arm
dispatch choice remain with the explicit native backlog owner.
