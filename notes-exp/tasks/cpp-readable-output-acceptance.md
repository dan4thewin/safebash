title: Gate the readability of actual generated C++
status: open
priority: P1
kind: work
depends:
  - cpp-generated-support-library
  - cpp-source-name-emission
  - cpp-structured-control-emission
gates:
  - "representative actual translations meet the agreed source-shaped targets"
  - "readability assertions fail on the original or independently regressed emitter"
  - "behavioral acceptance and precise remaining limits accompany readability evidence"

# Gate the readability of actual generated C++

Acceptance owner for [readable-oracle rehabilitation](cpp-readable-oracle-output.md).
Execution coverage did not detect the emission drift. Hand-written examples
remain useful models but cannot certify what `sash-to-cpp` produces.

- [ ] Establish a small representative set: scalar composition, named calls,
  checked arithmetic, branches/C-for, typed collections and capture/pipeline/
  redirect boundaries. Use safe authored programs and existing fixtures.
- [ ] Review the generated C++, not hand-edited replacements. Pin meaningful
  source-shape properties in the existing harness without freezing incidental
  temporary numbering or treating a line-count threshold as readability.
- [ ] Keep required sequencing visible and explain exceptional scaffolding;
  simple cases must not pay every complex case's cost.
- [ ] Preserve independent execution expectations for common semantics and
  explicit target differences. Use the existing before/reversion discipline.
- [ ] Reconcile the capability manifest, runtime header packaging, examples,
  coordinator and current status. Report actual platform evidence; portable
  C++17 emission alone is not a new macOS execution claim.

DG's operational example may be regenerated privately for inspection only,
without execution or modification of the original files. The ordinary output,
not a separate display mode, must satisfy both portability and oracle roles.

## Partial evidence, 2026-12-12

Shared-support, source-name, expression-first and structured-control increments
now have actual generated-output assertions in the existing consumer harness.
The expression increment adds inert scalar composition, checked arithmetic,
fixed lists, qualified calls, counted NUL data and lazy operands, plus
failure/publication witnesses. Its campaign is recorded in
[journal 098](../journal/098-expression-first-emission.md).

The structured-control increment adds natural signatures and conditions,
recognizable while/until/C-for headers and direct ordinary transfers where
C++ scopes permit them. Three new output-shape assertions fail on the original
consumer; four independent compiled regressions detect lost updates, wrong
counted destinations, premature reader returns and eager conditions.
[Journal 099](../journal/099-structured-control-emission.md) records its
158-fixture Linux campaign and preservation gate.

These bounded assertions do not replace the representative integrated review
above. All implementation prerequisites are complete; this acceptance owner
and the coordinator remain open. No new macOS execution claim follows.
