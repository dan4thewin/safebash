# Current-main alignment and the first generated C++ slice

**2026-12-01.** DG requested a critical survey, then a task-recorded plan
to align the transpiler with current native main, improve the IR for
human readers and reliable consumption, and reach a real end-to-end slice.
The AI surveyed the producer draft, runtime and governing records, presented
the consequential choices together, and recorded DG's acceptance:
**"accept recommendations".** No compiler or runtime implementation was
authorized by this planning step.

## What the survey established

The existing work is a substantial independent C++17 runtime, not a
transpiler. It has process/descriptor/capture/lifecycle machinery, checked
integers, counted strings, sparse collections, regex operations, and fifteen
hand-written pairs. There is no IR reader/emitter. Historical fixture,
compiler, sanitizer, fault and real-Mac results remain the evidence recorded
by their original journals; they were not rerun for this assessment.

Three different baselines had been easy to conflate:

| Responsibility | Revision |
|---|---|
| Native main being aligned with | `85299be94d072227b63c53cdc0bff3f57b4a3b41` |
| Native code embedded in the experiment | `2fc6a22c328d3f67b431c4f619e3fa8b914d318e` |
| Native reference last supplied to the pairs | `09a5bd497cae238b7412ea8357943e541b590c1d` |
| C++ runtime at the survey | `3dddff75b981d485ef41fd2ab50bdf73d84bc9d3` |

The producer draft's source-shaped tree, shared semantic facts, one artifact
path, exact values, honest locations, and first-class C-for requirements
were useful. Its C/runtime-not-selected framing, END examples, legal
duplicate-collection example, declared-result-only requirement, and type
checker description were stale. Current main already retains `CheckedTypes`
and emits Janet schema 4. Effective result kinds, occurrence facts,
source-FD inventory, and shared signal planning still need an explicit seam.

Current-main drift is wider than that draft: termination causes, separate
void/status/int results, strict identities, fresh lifetimes, actual globals,
taint/read boundaries, accumulating fillers, immutable scratch, regex proof
and text/boolean results, lookup symmetry, ERR attempts, key snapshots, map
replacement/unset/keys, slice, path operations/proofs, and cstrings.
The coordinator records this seed inventory, with an operation-level
inventory as the first implementation prerequisite.

The experiment also carries a native raw-NUL backlog note absent from
current main. The baseline owner must account for branch-only records, not
assume all unique work lives under the two experiment directories.

Not every accepted native DD is implemented. DD134's element-typed loop
binder still has an open native task, as do broader ordering and recovery
work. The consumer must use actual shared checked facts rather than infer
its own desired future language. Known bugs are not compatibility rules.

## DG's choices

[DD#16](../decisions/DD16-current-main-and-structured-json-ir.md) records:

- Current-main semantics by default, retaining named sorted-order,
  ECMAScript, counted-subject, and standard-iteration differences.
- Sorted entry snapshots for source map-key loops, revising DD7's old
  live-source-loop choice while keeping useful safe live library ranges.
- One canonical pretty deterministic JSON IR, replacing Janet under a new
  version; source-shaped structure and names plus linked semantic facts.
- An independent Rust JSON reader/emitter under `sash-cpp/`, generating
  C++17 without importing native compiler internals.
- A representative signal-free first slice rather than another hand-written
  demonstration or waiting for the entire runtime.
- Revision and publication of the formerly protected producer draft together
  with this planning set.

The slice includes functions/results, branches, a C-for with meaningful
continue behavior, collection passing, a real external stdout capture with
separate status handling, and current EXIT/ERR exit/fail routing. Regex,
pipelines/jobs, signals and ERR call attempts initially refuse explicitly.
They have later owners rather than implied partial support.

## Delivery and ownership

The [coordinator](../tasks/cpp-current-main-roadmap.md) contains the dependency
table and contract inventory. Its first ready owner prepares a current-main
implementation base without rewriting history or disturbing original refs.
After that, source/fact retention and bounded runtime migration are separate
tracks. JSON export depends on the former; the generated slice joins both.

The old producer task is revised in place, retaining its stable filename.
A new source/fact prerequisite owns C-for, correspondence, locations, and
shared analysis retention; the producer owns schema and artifact integration.
The broad runtime task retains its historical milestones and remaining
library responsibilities but no longer blocks the first slice on all
formatting, path, process, or signal work.

Later process/reader and regex owners combine the relevant runtime machinery
with real generation. The signal bridge uses the native shared analysis
instead of a second consumer taint/control checker. Its existing regression
task now depends on that implementation and checks the actual generated
chain. Language completion owns remaining emitter families, including
DD136 ERR attempts, and closes the operation inventory.

These task boundaries and the non-rewriting integration approach are the
AI's reversible implementation organization, not additional DG language
choices. No branch integration was performed.

## The remaining decision gate

Retaining ECMAScript while adopting DD132 requires target-consistent literal
admission, quiet `r?`, and immutable/all-reaching-path proof. A native Plan 9
certificate cannot be reused as though it proved ECMAScript validity.
The regex task therefore requires a concrete producer/target-validator
interface and deployment proposal before implementation. A target-aware
producer/validator and a separated target-validation phase have different
host/toolchain implications. No new public flag, linked dependency, or
silent Plan 9/ECMAScript intersection was selected.

This mechanism question is explicitly later: the agreed first slice refuses
regex, so it need not wait for that public-interface decision.

## Required evidence, not claimed implementation

The decisive acceptance chain is real source -> actual CLI JSON -> independent
Rust consumer -> generated C++ -> host compilation -> execution. Independent
expected bytes, statuses and state are primary; native comparison is limited
to common semantics. Structural JSON assertions and hand-written pairs alone
cannot prove the seam. Refusal controls and independent semantic reversions
must make each relevant gate fail when its mechanism is removed.

The first Linux generated corpus uses GCC and Clang, then the same corpus
goes promptly to real Apple Clang/libc++. Existing sanitizer/Darwin harness
limitations remain explicit. Native's delivered Linux ARM host/target matrix
does not establish the external toolchain's platform support.

The planning set changes experiment tasks, decisions, status, and contributor
guidance only. Native main, its unrelated `notes/dat`, product sources,
lockfiles and existing built artifacts remain outside scope. No product
build, sweep, coverage run, toolchain/dependency change or generated-program
execution belongs to this documentation-only step. The host lacked PyYAML,
so documentation validation uses a disposable session-local virtual
environment; the repository and shared Python installation are unchanged.

The completed documentation check parses task/decision metadata, verifies
the acyclic dependency graph and the first slice's four-owner prerequisite
closure, resolves local/pinned Git references, renders Markdown, and checks
the exact 21-path scope and protected native/artifact identities. This
experiment checkout has no installed pre-commit or pre-push hook; no hook
execution or compiler/runtime validation is claimed for publication.
