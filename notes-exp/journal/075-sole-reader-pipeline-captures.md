title: Sole parent-reader pipeline captures
date: 2026-12-06

# Sole parent-reader pipeline captures

DG's instruction to continue the current-main transpiler roadmap in dependency
order remains active. The implementation starts at `bebcf19b` on
`cpp-current-main-integration`. This increment repairs the last identified
capture-dispatch gap and closes the bounded process/reader owner after
reconciling its remaining refusals. It does not declare the language or
roadmap complete.

## One capture shortcut omitted an existing route

The real producer admitted and native executed:

```sash
str text=$(/bin/echo record | while readline row { echo "${row:!}" })
attest text -n
echo "[$text]"
```

Native printed `[record]` and a newline. The consumer instead refused a
parent-reader pipeline stage. Ordinary statement emission already distinguishes
retained parent-reader pipelines from child-only pipelines. A capture containing
only one pipeline bypassed that dispatch and called child-stage construction
directly.

The repair is three lines in `Emitter::capture`: if the existing retained
reader-pipeline map contains the statement, reuse `stdout_body`. That path
already emits the correct parent reader and owns capture completion. The
negated/direct-value pipeline guard remains before the new branch. No new
analysis, JSON fact, runtime API, reader implementation or capture transport
is introduced.

Only producers fork. The final reader retains parent global effects and the
enclosing capture destination, closes and waits through its existing ownership
path, then completes the capture. Bare anonymous return exits that body, not
the enclosing program; early break does not skip reader cleanup.

## Regression and controls

`capture-reader-pipelines.sb` independently expects:

```text
complete:2:first
second
empty:2:
discard:3:payload
break:4:first
return:5:chosen
done:5
```

The single generated execution covers completed/empty output, parent-side
global increments, a producer returning 7 with only its stage contribution
discarded, early break, bare return and later continuation. Each capture is
solely a pipeline, so a larger body cannot accidentally avoid the shortcut.
Short single-request `write` producers avoid an incidental early-close
SIGPIPE race from native echo's separate newline request.

Frozen-before and independently compiled reversion consumers both refuse the
final source in normal and `--check` modes, with empty stdout and the specific
parent-reader-stage diagnostic. The matching native compiler/runtime executes
the independent expected result. Both negative consumers stop at the first
pipeline; there is no claim of five separately measured negative cases.
Removing the final three-line branch reproduces the reversion source exactly.

An initial fixture also attempted a reader-loop pipeline capture-condition.
The producer refused it with SB4025; that draft is retained privately and is
not positive admission or execution evidence. The permanent fixture uses
ordinary captures. Initial focused/GCC acceptance preceded moving the dispatch
below the existing guard; separate final-source GCC, Clang, ASan and Apple
campaigns provide the final acceptance.

## Final acceptance

| Evidence | Result |
|---|---|
| Generated corpus | 119 source fixtures, 168 C++ executions, 167 native comparisons |
| Consumer boundary | 211 groups on Linux GCC/Clang and actual Apple target-engine admission |
| Runtime/helper controls | 100 runtime groups, fifteen hand-written goldens, four helper-I/O cases |
| Linux final-source campaigns | GCC generated/runtime fault targets, Clang slice, independent GNU ASan slice |
| Apple | Fresh arm64 Apple Clang/libc++ runtime, actual regex admission and complete generated replay |
| Ordinary native gate | 13,786 identities: 13,764 passing and the same 22 C skips |

The accepted GNU ASan command uses `g++ -B/usr/bin` with
`-fsanitize=address -fno-omit-frame-pointer`; no additional sanitizer flags or
environment workaround are claimed. Fault injection remains unsanitized.
The generated/native capture cohorts each retain five calibrated faults and
the no-capture-storage buffer guard. Generated slurp retains seven faults and
its no-process guard; redirected results retain both restoration-failure
routes. The separate runtime fault target passes too.

Apple uses `/private/tmp/sash-cpp-capture-reader-HKZpYNIz` on `rime`.
Its final record verifies 206 non-Markdown project source files, 2,535 corpus
files and 1,222 product files, together with source, wrapper/helper and corpus
identities. The actual target regex helper participates during generation;
this is not Linux admission followed only by Apple replay. Authored sources
and generated C++ are not rewritten during transfer.

The ordinary gate uses `NEW=0 FLIPS=0 RETIRED=0 TOTAL=13786 SKIPS=22`.
Its accepted block is **8,473,564-8,487,349**, with 7,022 native and 6,764 C
identities. An independent ordered ID/status comparison matches the preceding
**8,459,778-8,473,563** block exactly; the registry matches too. Units remain
295/27/20, historical liveness 246, and the sweep took 380 seconds
(385.95 seconds for the complete command). No new native specs or behavior.

## Process ownership, not blanket language support

The [process owner](../tasks/cpp-process-reader-emission.md) now accounts for
the remaining capture/result refusals explicitly. Anonymous status results
remain unsupported, with native enforcement of their accepted rejection still
backlogged. Direct redirected integer captures retain their native defect
owner. Direct slurp conditions retain the pending recoverable-file owner.
The reviewed inner-negated, multi-statement and reader-loop capture conditions
are producer refusals, as are the reviewed non-output-builtin/compound redirect
spellings. A negated final command stage remains a distinct supported form.

Relative exec targets and cwd mutation were already assigned to
[language completion](../tasks/cpp-language-completion.md) by the inventory,
alongside remaining core values, modifiers, collections and self-tail control.
No ownership is moved merely to close this prerequisite. The stale generic
"remaining pipeline subforms" wording is replaced by these concrete boundaries;
unsupported operands/bodies do not become legal inside a pipeline or capture.

Selectors remain with the common runtime owner; signals and ERR attempts
retain their separate owners. The next delivery is the shared source-shaped
[signal-plan bridge](../tasks/ir-signal-plan-export.md), then actual
[checkpoint-placement regression](../tasks/ir-signal-checkpoint-emission.md).
Signal capability remains unavailable in this increment.

## Preservation and evidence

All 215 final production identities match after acceptance. The 209-file
before archive, ten frozen products and 143 unchanged native source files are
verified independently. Protected native/experiment heads, index trees, Git
configurations, products and both reference heads remain unchanged; original
native history still ends at 7,814,405.

Evidence is retained in the session's
`files/cpp-capture-reader-after-bebcf19b/`: before and compiled-reversion
controls, initial versus final manifests, final platform/fault logs, fresh
Apple provenance, exact native-gate accounting and publication checks.
`final-positive.json`, not the initial `positive.json`, identifies the accepted
production source. Publication stays on the integration branch; protected-main
adoption and original-checkout cleanup are separate.
