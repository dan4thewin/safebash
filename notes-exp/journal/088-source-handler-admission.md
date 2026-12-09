title: Source-owned handler admission
date: 2026-12-09

# Source-owned handler admission

Under DG's [backend-independence direction](../decisions/DD16-current-main-and-structured-json-ir.md#backend-independence-clarified-2026-12-08),
the AI removed the consumer's requirement for native handler-input observations.
Source handler bodies and checked global bindings/types already drive C++
emission. This unit changes two presence conditions, not handler generation,
language behavior, signal timing, the producer or JSON9.

## Required source, supplemental native evidence

Previously `validate_lowering` required exact equality between source handler
presence and native handler-input presence. It now requires only that a
supplied observation name a handler that exists in the source program.
An empty native array is valid even when EXIT or ERR is present.

JSON9 still requires the `handler_inputs` field. Supplied rows still reject
duplicate handlers/bindings, non-global inputs and invalid native variable
references. These checks are consistency checks, not a complete native-SSA
integrity verifier. The source global inventory, actual checked storage types,
required ERR imports and enforced source/SSA taint provenance are unchanged.
An empty native array cannot substitute for the ERR-import fact.

No second handler or global analysis was introduced. The existing emitter
declares checked globals, emits the source EXIT/ERR bodies, installs only
source-present callbacks and initializes their status from shutdown.

## Boundary and independent controls

Five new controls clear native handler inputs from `empty-handlers`, `terminal`,
`job-handler`, `err-operation` and `reader-terminal`, requiring byte-identical
C++ and silent successful `--check`. Three malformed-input controls pin the
required field and refusal of orphan EXIT/ERR entries. A ninth clears native
inputs while removing required ERR imports, which must still refuse.

The frozen `b2bda236` consumer fails exactly the five empty-evidence positives.
Independent original `--check` runs produce byte-identical refusal diagnostics.
The current consumer passes all nine controls and the complete 237-case
frozen-input suite.

A broader experiment clears `origins`, `private_initializations`,
`scratch_constructions`, `capture_results`, `stage_redirects`, `handler_inputs`,
`observations` and `exiting_signals` in every frozen document. It retains
`exec_targets`: despite the legacy namespace, these are canonical source
resolution facts, not native execution observations.
The original consumer preserves all 72 handler-free fixtures and refuses
all 47 handler-bearing fixtures. The repair preserves exact C++ bytes and
silent `--check` for all 119. None of these fixtures has exiting signals;
this is not signal support or a proof about arbitrary edited documents.

Two independently compiled mutations use private sources and a separate Cargo
target under the shared gate lock:

| Mutation | Exact failed cases |
|---|---|
| Restore mandatory native handler completeness | The five empty-evidence positives |
| Ignore orphan-handler presence | The two orphan EXIT/ERR refusals |

Both match their predictions. The private positive and both restored
nine-case cohorts pass; every private source is restored and both restored
binaries match the original private positive exactly. All eight live positive
source/product/lock identities remain unchanged. Formatting, strict Clippy and
the locked release build pass.

## Acceptance and remaining work

The ordinary `NEW=0 FLIPS=0 RETIRED=0 TOTAL=13790 SKIPS=22` gate passes at
rows 8597654-8611443. All 13,790 preceding identities/statuses are unchanged:
7,024 native passes, 6,744 C passes and the same 22 C skips. Units are
305/27/20; the spec sweep takes 388 seconds, the whole command 394.33 seconds.

Fresh GCC 9.4.0/C++17 acceptance passes 168 generated executions, 167 native
comparison cases, 237 consumer boundary cases, 100 runtime groups and four
regex-helper I/O cases across 119 fixtures, in 214.48 seconds.
Known native differences retain their independent expectations.
No new Clang, Apple, sanitizer, coverage or ARM/QEMU run is claimed.
The frozen-input run supplies exact generated-byte preservation; fresh
exec-fault inputs use independently allocated temporary paths.

Only the handler completeness dependency closes. Late ERR imports, synthetic
immutable properties, required scratch/regex/terminal/SSA-taint checks and the
native-free CLI/export/build route remain with the
[frontend owner](../tasks/cpp-backend-independent-frontend.md).
The producer still enters native lowering and depends on native compilation.
Native signal timing, main adoption and the independent trace track are unchanged.

The capability manifest's obsolete 111/149/148 fixture/execution/comparison
counts and 202-case boundary count are reconciled to this measured run.
Earlier cross-platform campaigns remain historical, not silently rerun claims.

Evidence: session `files/cpp-source-handler-admission-20261209/`, including the
baseline and frozen original consumer, focused and all-evidence-empty controls,
private compiled mutations/restorations, the complete frozen-input run and
ordinary/fresh-C++ acceptance logs.
