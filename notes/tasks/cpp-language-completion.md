title: "Complete admitted language emission and close current-main alignment"
status: open
priority: P2
kind: component
component: [sash-cpp]
rc: post
depends:
  - cpp-readable-oracle-output
  - cpp-transpiler-runtime-before-ir
  - cpp-regex-target-alignment
  - ir-signal-checkpoint-emission
gates:
  - "the operation inventory has no unowned or silently omitted current-main language family"
  - "ERR call attempts, remaining values/collections/control forms, and target-qualified operations execute from generated code"
  - "the advertised supported surface matches the actual consumer capability manifest"
  - "common semantics and intentional target differences have independent executable assertions"
original-path: "notes-exp/tasks/cpp-language-completion.md"

**Adoption context (2026-12-17).** This task keeps its recorded disposition
and owns the same component work in `notes/tasks/`. [Journal 724](../journal/724-cpp-main-adoption.md)
records main integration and successful IR10 acceptance. Measurements
below are historical, not renewed acceptance. [DD139](../decisions/DD139-capture-single-producer.md)
supersedes anonymous-capture requirements; its isolated `$(exec f)` ~~remains
pending under capture-exec-fork~~ is native since
[capture-exec-fork](capture-exec-fork.md) (journal 725). JSON11 lists it in
`isolated_captures`; the C++ consumer refuses it until this task delivers it.
[DD141](../decisions/DD141-named-parameters.md)'s named function parameters
are native as of journal 727; the consumer refuses JSON12's parameter nodes
until this task delivers them as well. Since journal 734, JSON13 carries
[DD138](../decisions/DD138-trace-runtime-and-nb.md)'s `NB` notes as the
builtin `nb`; the consumer refuses them before fact validation, and this task
owns that refusal. DG put C++ trace support on the backlog on 2026-12-25,
scope to be decided: [cpp-trace-support](cpp-trace-support.md) owns it, and
this task keeps the refusal until then.

This is the final consumer-coverage owner under the
[coordinator](cpp-current-main-roadmap.md), not a prerequisite for the
[first generated slice](cpp-first-generated-slice.md). It can develop
independent operation families while its completion prerequisites progress.

DG's [readable-oracle rehabilitation](cpp-readable-oracle-output.md) is
complete as of 2026-12-13, with integrated generated-output acceptance in
[journal 724.101](../journal/724.101-readable-output-acceptance.md). It removes that
prerequisite to further feature expansion, not the remaining work below.
Preserve source-shaped output alongside behavior in every later increment;
readability is a delivery requirement, not a separate pretty-printing option.

- [ ] Work from the operation-level baseline inventory, shared producer
  facts, and explicit capability refusals. Assign every remaining entry to
  this owner or a named regex/process/signal/runtime owner.
- [ ] Complete remaining statements, tests/dispatch, expressions, modifiers,
  declarations, string/int cells and collections, defaults/requirements/
  elision, argv/splats, typed returns/forwarding, and legal self-tail control.
  Do not reinterpret a source status as an integer or synthesize a result
  for resultless statements.
- [x] Preserve symmetric arg/getenv text-plus-presence versus defaulted
  text-only lookup, eager defaults, present-empty, and the producer's actual
  arity/result handling. Keep `_=` value sinks distinct from `:`.
- [ ] Complete immutable scratch and ordinary accumulation for all fillers;
  array-to-map replacement, runtime keys/unset, slice, glob/rglob, path
  constructors/tests, and immutable redirect proofs. Reuse shared publication
  and directory enumeration rather than per-builtin approximations.
- [ ] Implement DD136's ERR-owned call attempts and best-effort handling
  from explicit shared facts. Ordinary call result discard still does not
  uncheck operands or bodies. Recoverable attempt boundaries, fatal faults,
  readonly incoming globals, and taint permissions remain distinct.
- [ ] Preserve source byte/string rules, including current cstring escapes,
  non-ASCII bytes, NUL guards at OS boundaries, and exact signed arithmetic.
  Syntax already decoded by the producer is not reparsed by the consumer.
- [ ] Reconcile pending-native changes when they actually land, rather than
  keeping a stale contract forever or independently implementing proposed
  policy. Update the baseline/profile/schema and evidence explicitly.
- [ ] Remove a capability refusal only with positive generated execution,
  required negative/reversion controls, and an updated operation inventory.

Reuse applicable existing spec programs through the real producer and
consumer, but retain exact per-target accounting: compile refusal, runtime
failure, unsupported feature, and intentional difference are not one skip.
Do not run the old source suite and call it a C++ pass because the runtime
examples still pass. New common-semantics tests use independent assertions;
target differences use DD#140.16's explicit rules.

Carry generated coverage to real Linux GCC/Clang and Apple Clang/libc++,
retaining independent sanitizer/Darwin fault-harness limits. Native's
completed Linux x86_64/AArch64 host/target matrix is not evidence that this
Rust-consumer/C++ runtime toolchain has the same supported matrix.
Packaging or additional platform commitments require their own explicit
decision if they become part of the promised interface.

## Core, collections and filesystem increment - 2026-12-09

[Journal 724.091](../journal/724.091-core-collections-filesystems.md) records generated
execution for all four scalar lookup forms, shared list splats/defaults/
requirements/elision, string and shape helpers, typed array construction and
append, sparse typed slices, argv fills/iteration, collection/cell unset,
source-ordinal Array value loops and sorted Map-key snapshots.
Standalone and caught scalar/Array/Map test attests retain checked predicate
identities, short-circuiting and numeric status separately from truth.
The filesystem increment includes predicates, source basename/dirname,
`getcwd`, `cd`, `mkdtemp [parent]`, and the common `glob`/`rglob` selector,
including literal-star sugar in array/append/for lists.

These are delivered subforms, not whole-family completion. At that point,
other typed collection construction/conversion and Array-key forms, arithmetic
defaults/requirements/calls, converting attests, `-t`, self-tail calls, generated signals and ERR
attempts remained explicit limits; the later increments below refine that list.
The [capability manifest](../../sash-cpp/transpiler/README.md)
defines the exact admitted positions. The new campaign is Linux GCC/C++17;
earlier Clang, Apple and sanitizer runs do not certify this increment.

## Compound updates and substring increment - 2026-12-09

[Journal 724.092](../journal/724.092-compound-updates-and-substrings.md) adds scalar/cell
String and Int append, parser-normalized arithmetic cell compound statements
and String scalar/cell substring modifiers. Checked types and assignment facts
remain authoritative. Updates retain the address and original value before RHS
effects and publish only on completion; failed updates do not undo completed
RHS mutations. Substrings reuse the counted-byte runtime and preserve absent
versus empty/zero length, negative bounds, signed extremes and NUL/high bytes.
No producer, JSON or runtime change is needed.

Compound capture conditions, whole-map append, general arithmetic calls/
conversion and the other limits above remain explicit. The added subforms close
specific refusal gaps, not either broad core or collection/filesystem owner.

## Pairwise Map conversion and Keys increment - 2026-12-10

[Journal 724.093](../journal/724.093-map-pairs-and-keys.md) adds checked String
Array-to-Map construction/replacement and command-form Map `keys` fills.
Conversion joins the existing ordinary, slot or argument-collection reference
with actual checked source/target types, preserving all three odd-tail
dispositions and otherwise-legal forced reads. Existing runtime helpers build
the private result; source requirement failures use status 1 and generated
default messages when the literal message is absent or empty. Completed-only
replacement and scratch expiry reuse existing emission.

Keys takes an independently owned, dense sorted snapshot of a checked
String/Int Map and appends the completed batch to a String Array, including
implicit targets and slots. Repeated scratch construction expires prior keys,
including on an empty result. Checked empty Map construction accepts the
producer's normalized empty Array initializer.

Four new source fixtures add ten executions and five malformed-fact controls.
The GCC/C++17 campaign passes 148 fixtures, 221 generated executions, 220
native comparisons, 279 boundary cases, 106 runtime groups and four helper
cases. Eight independently compiled regression mechanisms are restored.
Native sparse conversion and quoted empty-key literal loss have native
repair owners; sorted Keys order is an intentional target difference.
No producer, JSON, runtime or native spec implementation changes are included.
Remaining constructors/conversions, Array-key forms and the limits above keep
this owner and both implementation workstreams open.

## Scalar converting attest increment - 2026-12-11

[Journal 724.095](../journal/724.095-scalar-converting-attests.md) adds standalone and
caught scalar converting attests, using checked canonical subject/target
identities and arithmetic-read types. The existing integer parser supplies
the source-only RHS view; source bytes/type remain unchanged. Caught targets
are zeroed before the attempt, and both forms publish only a completed RHS.
Scratch targets reuse fresh-instance construction. Arithmetic faults and
uncaught helper-body attests are not converted into false results.

Three generated fixtures add eight executions and six malformed-fact controls.
All three documents refuse on the original consumer in translation and
`--check`; six independent compiled regression mechanisms fail their predicted
groups and restore positive. The Int-source post-attest increment distinguishes
actual storage from a leaked parsed-value view.

The coupled native minimum-conversion and source-exemption repairs have six
dual-mode specs with original/reversion proof. DG's relative-path fixture
repair preserves all 732 `errors.sh` assertions in each mode. Native gate
rows 8680453-8694305 pass 13,853 checks with twelve new IDs, no flips or
retirements and the same 22 skips.

Fresh GCC 9.4/C++17 acceptance passes 151 fixtures, 229 generated executions,
228 native comparisons, 288 boundary groups, 106 runtime groups and four
helper cases. All 148 predecessor JSON inputs preserve exact generated C++
and silent `--check`, with their frozen payload/executable identities intact.
No new platform or sanitizer campaign is claimed.

Collection-converting, discarded and forwarded attests still refuse.
General arithmetic String conversion/defaults/requirements/calls, remaining
typed collection and Array-key forms, `-t` and self-tail calls remain.
Generated signals, immediate failure-unit timing and ERR attempts are
separate unfinished work. Neither broad implementation workstream closes.

Completion updates the coordinator, the documented operation vocabulary,
capability manifest, examples, and current status together. Historical
hand-written pairs remain useful runtime controls, not the completion metric.

## Release-candidate language changes - 2026-12-30

[Journal 751](../journal/751-only-a-failure-has-a-status.md) records the C++ side
of RC changes #1–#3 (journals 749–751).

- Source `{ … }` groups are retired (SB4082). The consumer's remaining group
  refusal covers the arithmetic comma carrier, which it admits only in a
  C-for init/update header. A comma statement `(( a = 1, b = 2 ))` and
  DD31's comma condition `while (( a += 1, a < 5 ))` refuse. DD31's boolean
  rule makes the latter the canonical mutate-then-test header, so this gap is
  now likelier to be met.
- DD143 leaves one producer per condition. `control.rs`'s `while (true)`
  fallback for a transfer escaping the condition may now be unreachable; that
  is unverified, so it stays.
- Until only inverts the branch; its body reads the failed condition's status.
- Discard now drops a recoverable redirect setup failure, as native has since
  journal 746 (DD130).
- FLAG for DG: an unhandled pipeline-stage redirect failure ends the program
  with status 2 in C++ and 1 natively. DD#140.03 keeps setup errors' existing
  projection. Should C++ align on native's 1?
