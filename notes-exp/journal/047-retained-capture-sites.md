# Keep capture provenance beside the actual transport

**2026-12-02.** Continuing DG's authorized current-main transpiler roadmap,
the AI retained stdout-capture source links after `5757c1e7` on
`cpp-current-main-integration`. This is a bounded shared-fact prerequisite,
not a new capture policy, optimization, or serialized interface. Native main
and the original experiment remain separate.

## Retain the lowering decision

`CaptureSource` records the source body's available node metadata and the
current lowering origin. It lives on the actual `CaptureStart` instruction,
beside its existing `buffered` choice, or on `PipelineCapture::Value` for
the direct external route. That route drains a pipe and has no paired
runtime capture slot; none is invented for metadata.

Named/external intermediate values carry the body metadata through lifting,
suppressed reconstruction and capture-condition reconstruction. Named and
anonymous capture producers snapshot the origin where they actually emit
the storage operation, before entering the captured body. Thus the enclosing
body is the caller's, not the captured callee's definition.

One source capture can have several lowerings. The repeated-call fixture
has an unused buffered function template and two kernel-backed executable
instances, all linked to the same source body but distinct lowering origins
and enclosing body-entry instances. Current lowering has not registered
every function body while constructing that template. The retained facts
describe those actual choices; an exporter must not choose one transport
merely from source identity or lexical `ScopeKind::Capture`.

Integer returns remain integer results, not captured stdout. Optimized echo,
value intrinsics and defaulted input lookup do not acquire fictitious
storage-capture sites. Transport eligibility, runtime calls, slot allocation,
suppression, completion/publication and source admission are unchanged.
Native/C consumers ignore the new metadata. The existing derived SSA
equality includes the new fields; the inspected literal folders and phi
merger do not compare these capture carriers. No new equality abstraction
or metadata-insensitive optimizer was introduced.

## Evidence

Two API assertions exercise the real retained preparation path. The first
joins thirteen readable/bound source capture bodies to nine actual storage
sites, including assignment and argument captures, explicit discard, a
handled external, nesting, redirects and a named kernel-backed function.
It distinguishes buffer/kernel/pipe routes and the nested capture's enclosing
body. Four direct-value substitutions have no storage site. The second
pins the repeated/template distinction described above.

Six independently compiled mutations fail exactly their predicted assertions:

| Mutation | Failed assertion |
|---|---|
| Lose named-capture source metadata | source/transport joins |
| Lose anonymous-body source metadata | both |
| Lose direct-pipe source metadata | source/transport joins |
| Lose capture-condition reconstruction metadata | source/transport joins |
| Omit the current lowering origin | both |
| Reuse the first origin for a repeated source body | repeated/template distinction |

Every control verifies the exact source mutation and unaffected identities,
compiles a distinct test binary, and executes both assertions. All mutations
are restored. The API constants are byte-identical to the frozen CLI
fixtures, not merely similar programs.

Before/current CLIs each pass eight output paths, four native/C executions
and six embedded source/IR/manifest comparisons. Output, status and runtime
diagnostics are unchanged; standalone Janet/C/manifest bytes match. No
separate paired-`CaptureEnd` assertion or complete capture-channel model is
claimed from these tests.

The initial test draft assumed a block vector and a single-root graph API;
compilation rejected both assumptions. The final observers use the existing
block map and root-slice traversal. The first complexity check rejected the
nested boolean branch in the observer; matching the two transport cases
directly satisfies the unchanged rubric. Final formatting, strict Clippy
including tests and totality checks pass, as do all 47 touched functions.

The serialized ordinary gate passes with
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13722 SKIPS=13`: rows `8088180-8101901`,
6990 native passes, 6719 C passes and the same thirteen C skips. The sweep
takes 374 seconds; the complete command takes 412 seconds. Compiler,
converter and expander units pass 278/27/20. Exact comparison with accepted
rows `8074458-8088179` preserves every identity and status.
All 21 positive source/product identities match after restoration and the
gate. The snapshot precheck initially treated the intentionally changed
unit binary as unchanged from the preceding milestone; correcting that
private assertion required no product change.

Evidence lives in the session's `files/cpp-capture-lowering-facts-20261202/`:
before/positive snapshots, exact CLI sources and artifacts, fixture identity,
six compiled controls and patches, complexity and gate/restoration records.
No new spec IDs, runtime changes, coverage measurement or ARM campaign.

## Still open

The [shared-facts owner](../tasks/ir-checked-source-facts.md) remains open
for complete result/conversion and consumption joins, frontend output-owner
witnesses, file/direct-value provenance, validation/target qualification
and source-linked control destinations. Storage-site provenance is not the
whole capture model. The artifact remains Janet schema 5; runtime alignment,
canonical JSON, the independent Rust consumer and generated C++ acceptance
continue under DG's existing authorization.
