title: Source-owned contextual ERR imports
date: 2026-12-09

# Source-owned contextual ERR imports

Under DG's [whole-path backend-independence direction](../decisions/DD16-current-main-and-structured-json-ir.md#backend-independence-clarified-2026-12-08),
the AI moved contextual ERR-import ownership into checked source preparation.
This removes a native-data dependency, not a safety check. JSON9, language
admission, synthetic immutability and signal timing are unchanged.

## The existing source authority

`validate::err_imports` already takes only the bound source `Program`. It
collects main/EXIT accesses and transitive global footprints through the
canonical census, collection-global-use analysis and shared source traversal.
These mechanisms already participate in source checking; no second import
analysis or consumer-private approximation was needed.

`prepare_source` now calls that collector after successful semantic/type
checking when the source has ERR, retaining the result in
`CheckedSource.binding_facts`. Native lowering's existing `BindingFacts`
clone carries it into SSA. The driver no longer recollects imports at
`check_terminal_or_exit`, and the exporter reads the source-owned set rather
than the native copy.

Three distinctions remain:

- No ERR means `None`/JSON `null`; present ERR means a set/array, including a
  genuinely empty one. An empty ERR body can still import main's bindings.
- Contextual readonly imports are not universally immutable globals.
  Const/scratch declarations and lowering-created argument collections are
  separate properties.
- Having the import inventory is not proof that ERR respects it.
  `terminal::check_err` still runs at the same late native gate, followed by
  the same conditional signal-entry checking. Scratch, regex, dead-variable
  and SSA-taint gate placement is unchanged.

The direct partial-fact `check_binding_facts` API still leaves imports absent.
It is the completed source-preparation package that promises the inventory.
Missing required native imports still trigger the existing invariant guard;
they are never silently interpreted as an empty set.

## Assertions and independent controls

Three existing preparation assertions were extended; no test identity was
added. The source-only case requires all five imports from its shared
function/capture/handler fixture and separately checks absent ERR versus
present-empty imports. The export case clears the native import copy along
with native names and const/scratch facts, requiring unchanged frontend JSON.

The native-consumption case prepares main's `answer` binding with an empty
ERR body. It first proves the canonical set contains `answer`, then removes
that member before lowering. SSA must preserve the deliberately retained
empty set, not recover `answer` from the unchanged AST. Existing global and
descriptor mutation assertions remain in that test.

The source-retention and export assertions fail against the frozen original
production code. That original-before run predates the native-consumption
extension; it is not evidence for the later assertion. Native consumption is
pinned separately by an independently compiled recollection control.

Four compiled mutations ran in an archived source tree with its own Cargo
target, never the live checkout or target:

| Mutation | Exact failing assertions |
|---|---|
| Remove source retention | Source-only, export, native consumption and final SSA |
| Export the native import copy | Export only |
| Recollect imports inside native lowering | Native consumption only |
| Make native lowering panic | Export, native consumption and final SSA; source-only still passes |

Every predicted set matched. The private positive and all four restored
cohorts pass all four assertions. Private source bytes, the live implementation,
products and locks were verified restored/unchanged. The lowering sentinel
has three positive witnesses, so source-only success is not a silent
non-running control.

Formatting, strict release Clippy, totality and all 31 selected
preparation/contextual-import assertions pass. The seven touched functions
meet the live complexity rubric. Two real-CLI fixtures preserve eight
before/current native/C executions and all fourteen ordinary,
consumer-profiled and embedded artifact payloads. One fixture has both
handlers and the five contextual imports.

After these controls, final source review moved a misplaced semantic-check
doc comment onto `run_semantic_checks` and gave the late gate its own
description. Only documentation comments changed after the controls;
the final build and source identities are recorded separately.

## Acceptance

The serialized ordinary gate passes with the predicted
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13790 SKIPS=22`. Rows 8611444-8625233
preserve every identity and status from rows 8597654-8611443: 7,024 native
passes, 6,744 C passes and the same 22 C skips. There are no failures, flips,
new identities, retirements, ghosts or per-file plan mismatches. The independent
comparison controls pass, and historical liveness remains 246. Unit counts
are 305/27/20; the sweep takes 390 seconds, the complete gate 432.21 seconds.

The fresh GCC 9.4.0/C++17 slice also passes: 119 fixtures, 168 generated
executions, 167 native shared-contract cases, 237 consumer boundary cases,
100 runtime groups and four regex-helper I/O cases, in 216.81 seconds.
Generation, boundary checks and replay use newly allocated build/corpus paths,
not the preceding milestone's outputs.

Independent acceptance accounting verifies the exact row block and preceding
statuses, log counters, fixture/product hashes and all twelve final identities.
The shared lock retains its original inode, and the preceding accepted corpus
and regex helper remain unchanged. The earlier compiled-control snapshots
remain separate from the final comment-corrected source and compiler.

## Coordination and remaining work

The committed trace-track overlap in `bfc99385` was read only for the three
shared preparation/export/validation files. Its note keep/strip preparations
will need facts from their respective checked source programs when the tracks
are eventually combined. That work was not adopted or edited here; the old
trace-owner acknowledgment is not fresh clearance for another interface.
The existing shared lock serializes campaigns and index access.

The [whole-path owner](../tasks/cpp-backend-independent-frontend.md) remains
open. Synthetic immutable metadata, required native-dependent safety checks,
native-free CLI/export/build and source/runtime signals still need delivery.
The endpoint remains actual source-to-C++ compilation and execution with
native lowering, Cranelift and the native runtime unavailable, not merely
an independent consumer of a native-produced document.

Evidence: session `files/cpp-frontend-err-imports-20261209/`, including the
original-before control, four private mutation patches/results, restored
positives, preservation payloads and separate controlled/final identities.
