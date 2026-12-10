title: Source-owned parent-reader selection
date: 2026-12-09

# Source-owned parent-reader selection

Under DG's [backend-independence direction](../decisions/DD16-current-main-and-structured-json-ir.md#backend-independence-clarified-2026-12-08),
the AI removed C++ emission's native reader-launch/completion dependency.
Checked source already identifies the final reader and its verdict
participation. No new producer analysis, wire version, reader ownership
policy or signal-timing choice was needed.

## Source meaning, not native visits

The preceding accepted 119-fixture corpus contains 29 source parent-reader
pipelines in 15 fixtures, with 38 native launch visits. All agree: 24 final
reader loops, three ordinary final readline commands, one negated readline
and one discarded readline. The existing real-source boundary fixture also
covers bulk `read`, absent as a final reader from that frozen corpus.

`Checked::reader_pipeline` uses the final source statement, its existing
stage mark and the checked operation target. Both `read` and `readline`
have target `Builtin::Read`; the operation is keyed by the command statement,
not its head expression. A reader command participates unless discarded;
a reader loop contributes no reader verdict. Other stages take the ordinary
child-stage path. Existing input/target facts still select the reader's input
and canonical target, including slots.

The existing one-wrapper `stage_parts` helper is shared with checking.
It does not recursively peel or admit new stage shapes. Ordinary pipelines
and sole parent-reader captures both use the same source query; migrating
only the former would leave captures dependent on native observations.
`Checked.reader_pipelines` is gone. Close-before-wait, producer checking,
truth versus numeric status and transfer ownership are unchanged.

JSON9 still requires `observations`, but these programs do not require its
native launch/completion rows. Supplied launches must have valid source
pipeline origins and unique sites. Every retained site needs normal completion,
not a preserved-status cleanup record. Repeated visits must agree, then their
verdicts must agree with checked source. Existing conflict/completeness
diagnostics retain precedence. Discarded lowering probes may still leave
orphan completions.

## Boundary and independent controls

Four new controls clear native observations from `readers`, `reader-forward`,
`reader-transfers` and `capture-reader-pipelines`, requiring byte-identical
C++ and silent successful `--check`. The existing real-source reader group
now checks the same property for direct line and bulk reads. A new refusal
flips every normal completion's verdict consistently: repeated native visits
still agree, but contradict source.

All five empty-evidence groups fail on the frozen `75c0135e` consumer,
which tries to emit the final reader as an unsupported child stage.
Separate original `--check` runs fail with exactly the translation diagnostics.
The current consumer also still rejects a missing observations field;
optional evidence is not an optional JSON9 field.

The complete frozen-input suite passes 228 boundary cases, reproducing all
119 accepted C++ files without regenerating expectations. The first invocation
used the repository root instead of the prescribed `sash-cpp/` cwd: the mk-helper
selection control then picked the native mkfile. The corrected invocation
passes without changing product code or working around the harness.

Two independently compiled controls use private source and Cargo targets under
the shared gate lock:

| Mutation | Exact failed cases |
|---|---|
| Return no source reader when native observations are empty | All five empty-evidence groups; the contradictory-verdict refusal still passes |
| Ignore final native/source verdict agreement | Only the new contradictory-verdict refusal, incorrectly accepted with status 0 |

The six-case private positive and both restored cohorts pass. Every failure
set matches its prediction, every private source is restored, and the live
source/product/lock identities remain unchanged. Formatting, strict Clippy
and the locked release build pass.

## Acceptance and remaining work

The ordinary `NEW=0 FLIPS=0 RETIRED=0 TOTAL=13790 SKIPS=22` gate passes at
rows 8583864-8597653. All 13,790 preceding identities/statuses are unchanged:
7,024 native passes, 6,744 C passes and the same 22 C skips. Units are
305/27/20; the spec sweep takes 385 seconds.

The fresh GCC 9.4.0/C++17 slice passes 168 generated executions, 167 native
shared-contract cases, 228 consumer boundary cases, 100 runtime groups and
four regex-helper I/O cases across 119 fixtures. This is ordinary GCC
acceptance, not a new Clang, Apple or sanitizer campaign. All 13 frozen
positive source/product/lock identities remain unchanged. The earlier
frozen-input run supplies the exact generated-byte preservation proof;
fresh exec-fault fixtures use independently allocated temporary paths.

This closes only the reader emission dependency. Other admission joins,
synthetic properties, late ERR imports and migration of required scratch,
regex, terminal and SSA-taint checks remain with the
[frontend owner](../tasks/cpp-backend-independent-frontend.md).
The CLI still enters native preparation; actual source-to-C++ compilation
without native lowering, Cranelift and the native runtime is not delivered.
Native signal timing, main adoption and the independent trace track are
unchanged.

Evidence: session `files/cpp-source-reader-completion-20261209/`, including
the source/native baseline, frozen original consumer, translation/check
controls, private mutation sources/targets, restoration reports, the
frozen-input boundary run and the ordinary/fresh-C++ acceptance logs.
