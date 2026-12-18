title: "Deliver the first real JSON-to-C++ executable slice"
status: done
outcome: pushed
priority: P1
depends:
  - emit-ir-json-for-c-transpiler
  - cpp-current-main-runtime-alignment
gates:
  - "real CLI-produced JSON is decoded by an independent Rust consumer and generates compilable C++17"
  - "functions, typed results, branches, C-for continuation, collection slots, external capture, and EXIT/ERR execute correctly"
  - "unsupported versions/features and malformed or missing required facts fail before usable output is published"
  - "independent bytes/status/state assertions and negative controls prove the whole generated chain"
original-path: "notes-exp/tasks/cpp-first-generated-slice.md"

**Adoption context (2026-12-17).** This task keeps its recorded disposition
and owns the same component work in `notes/tasks/`. [Journal 724](../journal/724-cpp-main-adoption.md)
records main integration and successful IR10 acceptance. Measurements
below are historical, not renewed acceptance. [DD139](../decisions/DD139-capture-single-producer.md)
supersedes anonymous-capture requirements; its isolated `$(exec f)` ~~remains
pending under capture-exec-fork~~ is native since
[capture-exec-fork](capture-exec-fork.md) (journal 725). JSON11 lists it in
`isolated_captures`; the C++ consumer refuses it until
[cpp-language-completion](cpp-language-completion.md) delivers it.

DG selected this representative signal-free milestone in
[DD#140.16](../decisions/DD140.16-current-main-and-structured-json-ir.md).
It is the first delivery goal of the [roadmap](cpp-current-main-roadmap.md),
not a claim of full language support.

## Consumer boundary

- [x] Add a standalone Rust CLI under `sash-cpp/`, with its own narrow
  build/package boundary. It reads the published JSON contract and emits
  C++17; it neither imports the compiler crate/AST nor links `libsash_rt.a`.
  Reuse established JSON tooling, not a bespoke parser.
- [x] Decode into typed consumer data with exact i64/string handling.
  Validate version/profile, required fields, unique IDs, reference targets,
  kind/type/signature consistency, and supported capabilities. Reject
  ambiguous duplicate fields and unknown semantic tags rather than defaulting.
- [x] Document the compiler-authored IR trust boundary. A provenance field
  describes the producer run; it is not authentication or proof that
  hand-edited JSON passed source admission. Wire validation is not a
  replacement source taint/type checker.
- [x] Inspect all executable bodies/operands and definitions before emission.
  An unsupported feature hidden in a function, handler, default, redirect,
  or nested capture must not slip through a top-level-only scan.
- [x] Distinguish invalid IR from well-formed but unsupported language.
  Name the offending operation and available source location. No omitted
  bodies, placeholder return zero, TODO-generated code, or partial successful
  translation. Document the first CLI invocation/build route.
- [x] Generate real functions, references, locals, static global backing,
  branches, and loops. Use collision-safe C++ names with readable source-name
  correspondence, including legal source names that are C++ keywords.
  Do not lower through an interpreter or an SSA program-counter switch.
- [x] Consume the producer's actual binding/occurrence types, result classes,
  call targets, signatures, operand roles, capture kind, and source-FD set.
  Do not repeat semantic inference or silently specialize unknown slot types.
- [x] Sequence observable operand evaluation explicitly where C++ does not
  supply the source contract. Reuse checked arithmetic and owned arguments;
  do not inherit C++ evaluation order or signed-overflow behavior accidentally.

## Admitted slice

Use a small corpus rather than one oversized demonstration:

| Capability | Required distinguishing behavior |
|---|---|
| Functions and bindings | Same-named locals in separate bodies stay distinct; actual shared globals and fresh repeated private lifetimes |
| Result kinds | Void, explicit status, and integer results; compatible forwarding and discard; int capture is a returned value, not stdout |
| Structured control | Branches and a C-style loop with an interior continue that still executes the update; ordinary break exits |
| Collections | String/int arrays/maps as required by the fixtures; typed distinct slots and forwarding; sorted key snapshot with live body lookup |
| External interaction | One real external stdout capture, bytes separate from status; success and handled failure retain this attempt's bytes |
| Taint boundary | Normal producer validation, legal adjacent attest/trust where required; no taint bypass used to make the fixtures admissible |
| Terminal behavior | Current exit/fail routes, absent versus empty handlers, completed global writes and interrupted value publication |
| Exact data | Empty values, embedded NUL kept internally, source cstring decoding, and signed-i64 boundaries |

Implement only the value/condition/redirect operations these meaningful
programs actually need, listing their exact admitted tags in the capability
manifest. Additional conformance cases should isolate those operations,
not enlarge the first slice into every builtin family.

Explicitly refuse regex operations/proofs, pipelines, jobs/public wait,
signal handling, ERR call attempts, and any unimplemented general capture
transport or operation. A signal-free program needs no generated checkpoint
calls; literal text resembling a signal operation is not a feature use.
Do not reject ordinary functions merely for returning a constant result.
Until ERR attempts are implemented, observe handler routing/state through
conditions and explicit exit statuses rather than admitting an unsupported
recovery form just to print a report.

## End-to-end acceptance

- [x] For every positive program invoke the real, pinned compiler with
  ordinary validation, save its JSON, run the Rust consumer, compile only
  its generated C++ against this runtime, and execute under a timeout.
  No hand-edited generated output or checked-in hand-written substitution.
- [x] Assert independent exact stdout bytes, stderr/cause where relevant,
  process status, and observable state. Inspect full handler status to
  distinguish 256 from its process byte. NUL assertions must not use a
  shell variable that discards zero bytes.
- [x] Compare the same legal source with current native only where semantics
  are common. Sorted-order differences use their own specified goldens.
  Keep native source admission failures separate from target runtime results.
- [x] Run generated programs with GCC and Clang on Linux. Carry this same
  generated corpus promptly to real Apple Clang/libc++; record that milestone
  separately if access blocks it, without inventing a portability pass.
- [x] Prove refusal using future versions, missing types/results/FD facts,
  dangling identities, and nested unsupported operations. Prove the runtime
  assertions reject wrong bytes/status, omitted continue-update, live key
  traversal, old exit routing, and dropped capture status.
- [x] Use independent reversions for distinct semantic mechanisms. Existing
  hand-written pairs and runtime units remain useful lower-level coverage,
  but a green result there cannot substitute for generated acceptance.

Completion leaves an executable, repeatable source-to-generated-program
command and a documented supported subset. It does not close the runtime
roadmap, regex, process, signal, or language-completion owners.

## Delivered 2026-12-02

[`sash-to-cpp`](../../sash-cpp/transpiler/README.md) is the independent locked
Rust CLI and exact capability manifest. `mk -p 1 slice-test` in `sash-cpp/`
drives real source through the checked JSON 6 producer, consumer, native
comparison and generated C++ execution. `generated-test` replays the frozen
corpus without regeneration. Sixteen source fixtures supply nineteen
executions, including four terminal cases; GCC, Clang, GNU ASan and real
arm64 Apple Clang/libc++ all use the same manifest.

Seventy-two consumer boundary-control groups cover strict decoding, missing
or contradictory facts, source identities and nested unsupported operations.
Eleven separately compiled semantic reversions fail the independent output,
status, state or timeout assertions; every mutation is restored. The source-FD
reversion fails its diagnostic assertion while still exiting 31, not by
demonstrating private-FD reuse. Clang caught a generated negation precedence
bug; grouping both boolean expressions repaired it before the final corpus
was frozen and replayed everywhere.

The ordinary native gate preserves all 13,754 previous identities/statuses:
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13754 SKIPS=22`, rows `8198044-8211797`.
[Journal 724.055](../journal/724.055-first-generated-cpp-slice.md) records the exact
platforms, hashes, controls and admission limits. General/buffered captures,
regex, process/readers, signals and ERR attempts remain explicit later work,
not holes accepted through this first-slice boundary.
