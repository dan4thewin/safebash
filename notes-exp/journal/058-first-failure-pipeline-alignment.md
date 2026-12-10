title: First-failure pipeline alignment
date: 2026-12-04

# First-failure pipeline alignment

The process/reader owner starts with a concrete discrepancy between current
native and the earlier C++ runtime. For stage exits `[3, 7]` followed by
`[7, 3]`, both integration native and protected-main native print `3` then
`7`. The old C++ runtime prints `7` then `3`: it selects the rightmost
failure instead of the first failure in source order.

DG confirmed the scope and directed alignment:

> the change is to our runtime code? if yes, then align

[DD03](../decisions/DD03-external-pipeline-outcomes.md) now records that
choice, retaining the original rightmost decision as superseded history.
[DD16](../decisions/DD16-current-main-and-structured-json-ir.md), active
runtime guidance and roadmap descriptions agree. This changes our runtime,
not the C++ standard library or the native compiler.

## One selector, both consumers

`select_failure` now remembers a failed stage only while no earlier failed
stage has been selected. `check(PipelineResult)` and
`outcome_status(PipelineResult)` continue to share that selector.
Individual exits and signals remain available; status numbers are not a
severity ranking, and completion order does not select the aggregate.

The scan must not return immediately on an ordinary stage failure.
A later setup error still takes precedence, and a later unexplained
unstarted stage must not become a plausible completed pipeline.
Top-level setup/cleanup precedence, fatal fork propagation, empty-pipeline
guards, signal encoding and close-before-wait ownership are unchanged.

Existing runtime groups now pin `[7,0,0] -> 7`, `[7,3,2] -> 7`,
`[0,4,0] -> 4` and `[3,7,9] -> 3`, while asserting each individual exit.
An earlier SIGTERM beats a later ordinary exit 7. A constructed later
per-stage setup error wins without relying on the top-level error list.
An unexplained missing stage remains invalid after an earlier failed exit.
Checked capture of `[7,3]` reports 7 before publishing output; the target
remains unchanged, while the inspectable API retains bytes and both exits.
No public API or runtime test group was added.

The final assertions fail against the frozen pre-change archive.
The standalone aligned probe prints exactly `3\n7\n`, with no stderr.
Two independently compiled private selector mutations also fail:
an immediate return hides the later setup error, and numeric-maximum
selection fails the first-in-source-order assertion. Production sources
and archives were not mutated for these controls.

## The coupled showcase migration

Closeout found an old `pipeline-rightmost` assertion in the error showcase.
Against the aligned runtime, its checked case exited 7 while the harness
still expected 2. This was a missed dependent fixture, not another runtime
selection defect.

The scenario is now `pipeline-first-failure`; its stage exits remain
`[7,3,2]`, and the checked expectation is 7. The caught case still prints
all three outcomes, and the discarded case still continues. The
[error-path tour](../../sash-cpp/docs/error-path-tour.md) uses the new name
and explains the first-stage selection. No showcase case was added or
removed.

Both complete Linux showcase runs pass all 169 cases, under GCC and Clang.
A private copy of the renamed example linked to the frozen old archive
fails the migrated assertion with actual exit 2 versus expected 7.
GNU ASan passes the 85 basic cases. Formatting and shell syntax pass;
the five ShellCheck findings are byte-for-byte unchanged after removing
the filename field, not a claim that the existing script is lint-clean.

The three changed showcase cases also pass on the actual Apple host.
An extra attempt to run the entire basic catalog there stopped at the
unchanged `wait-no-status-caught` Linux expectation. The ignored-SIGCHLD
wrapper returns normally on both the retained pre-change Apple executable
and the aligned one. That attempt is not a full catalog pass or a new
aggregation regression: `--basic` removes fault injection, not every Linux
process assumption. No unrelated wait behavior was changed.

## Acceptance

Accepted runtime/generated commands, from `sash-cpp/`:

```sh
timeout 600 mk -p 1 CXX=g++ BUILD=build/gcc slice-test
timeout 600 mk -p 1 CXX=clang++ BUILD=build/clang test generated-test
timeout 600 mk -p 1 'CXX=g++ -B/usr/bin' BUILD=build/asan \
  'SANITIZE=-fsanitize=address -fno-omit-frame-pointer' test generated-test
timeout 600 mk -p 1 CXX=g++ BUILD=build/gcc fault-test
```

Actual Apple replay uses the same isolated staging directory with
`CXX=/usr/bin/clang++ BUILD=build/apple test generated-test`.
Each of GCC, Clang, GNU ASan and Apple passes 74 runtime groups, fifteen
handwritten goldens, four regex-helper I/O cases and 22 generated executions.
GCC additionally performs 21 native common-contract comparisons and
93 consumer boundary groups. This unit's non-GCC generated runs replay
the frozen GCC corpus; they do not repeat journal 057's separate
selected-engine admission campaigns. No new UBSan campaign is claimed.

The complete Linux showcase commands are:

```sh
timeout 600 mk -p 1 CXX=g++ BUILD=build/gcc build error-demo
timeout 600 mk -p 1 CXX=clang++ BUILD=build/clang build error-demo
```

The ordinary native preservation gate also passes:

```sh
timeout 900 env NEW=0 FLIPS=0 RETIRED=0 TOTAL=13774 SKIPS=22 mk -p 1 gate
```

Rows `8225572-8239345` contain exactly 13,774 identities: 7,016 native and
6,758 C, with 13,752 passes, 22 existing skips and no failures.
All preceding identities/statuses are preserved, with no flips, new IDs,
retirements, ghosts or plan mismatches. Rust units are 293/27/20.
The sweep takes 389 seconds; the complete command takes 395.78 seconds.
The managed native-status block comes from that sweep. No native source
or spec changed afterward.

Two private reporting mistakes were corrected without rerunning accepted
work: the runtime-group parser initially selected the wrong log boundary,
and the Apple showcase summary assertion expected plural `cases` for a
single `case`. The raw successful logs, rather than either parser mistake,
supply the counts above.

## Remaining process work

This is a prerequisite, not generated pipeline/reader completion.
The consumer still refuses real multi-stage pipelines and unsupported
capture/process forms. The [process owner](../tasks/cpp-process-reader-emission.md)
retains all nine delivery obligations.

Current C++ launch/read paths own local `Child` instances and directly call
`waitpid`. There is no existing shared retained-status registry to reuse:
public wait and reader completion need one process-local outcome authority,
not competing reapers. Generated child bodies also need concurrent launch,
stage-local evaluation and descriptor isolation; the existing synchronous
external-exec handshake cannot simply wrap arbitrary child work.
The registry/generated-child architecture is not selected by this change.

Continue in dependency order under DG's existing roadmap authorization.
Signals, ERR attempts and the common glob/rglob selector keep their owners.
Ordinary-native regex certification, tracing experiments, main adoption,
fresh coverage and another QEMU campaign remain outside this unit.

Machine-local evidence is retained in the session's
`files/cpp-process-readers-20261204/`: frozen before sources/archive,
native and C++ aggregation results, selector controls, platform logs,
showcase before/current controls, Apple input/delta records and the ordinary
gate manifest. Original evidence is retained separately from aligned results.
