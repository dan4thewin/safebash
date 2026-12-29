title: "What the release candidate needs"
date: 2026-12-29

# What the release candidate needs

DG asked:

> revisit the backlog, categorize the open items on how desirable they are
> for an initial release candidate. shipping with known bugs is acceptable
> (and given the rate of bug discovery, probably unavoidable) so long as the
> bugs are low impact, e.g., rejecting some obtuse/pathological spelling. the
> biggest priority would be on language-altering or user-visible changes.

Every open task now carries an `rc:` line after `component:`, and AGENTS.md
defines its five values. The tiers are my judgement, open to DG's revision.
Of the 162 open tasks:

| Tier | Tasks | Meaning |
|---|---|---|
| `blocker` | 22 | resolve before the RC |
| `decide` | 9 | needs DG's ruling before the RC |
| `want` | 35 | desirable, not required |
| `known` | 38 | ships as a known issue |
| `post` | 58 | after the RC |

The counts include the docs task I filed in this session and exclude the
stale question I closed (both below). To list a tier, from `notes/tasks`:

```sh
grep -l '^rc: blocker' $(grep -l '^status: open' *.md)
```

## How I placed them

I read DG's test as two questions about each task. Will the RC ship a
language that the task later changes under users' programs? Does its bug
reach programs users plausibly write?

- A decided change to the accepted language or its semantics, one that
  plausible programs meet, is a `blocker`. Shipping first would publish a
  language the next release takes back. Most are refusals DG has already
  ruled on, which turn programs that compile today into errors.
- A narrowing confined to rare spellings is `want`: few users would write
  the program it breaks.
- A bug is a `blocker` when it gives a silently wrong result, bypasses
  taint or crashes on a plausible program. An ICE on an odd spelling is
  `want`. A false or misleading diagnostic is `want` when a common form
  meets it and `known` otherwise.
- Diagnostic wording, duplicate reports and cascades are `known`. The
  program is still accepted or refused correctly; only the message falls
  short.
- An additive widening is `post`: accepting more later breaks no one.
- Effort was not a criterion. Several blockers are large; see "What the
  blockers cost".

Two placements carry the most judgement:

- **sash-convert ships with the compiler.** sash.1 sends Bash users to it.
  I placed its silent changes of meaning, and its output that fails to
  compile, at `want` rather than `blocker`: sash.1 also asks the user to
  review the converted source before compiling it, and the converter does
  not define the language.
- **The specification document is `post`.** sash.1 "describes the compiler
  command, not the full language", the GUIDE describes the architecture and
  the specification outline is a draft. That leaves the tour as the RC's
  only user-facing description of the language, with the DDs as its
  authority. I judged that enough for a first RC and filed a docs pass
  instead (below).

Of the 65 open bugs, 9 are blockers and 1 needs a ruling; 21 are `want`,
29 `known` and 5 `post`. The ninth blocker bug, q-capture-hoisting-order,
appears with the decided changes, since DG's left-to-right ruling (DD86)
decides it. No cleanup task ranks above `post`.

## Blockers (22)

### Decided changes to the language (13)

| Task | Change |
|---|---|
| [retire-command-groups](../tasks/retire-command-groups.md) | Standalone `{ }` groups are refused; `cmd && { … }` and its `\|\|` twin stay as `if` sugar (DG, 2026-10-30 and 11-09) |
| [q-compound-as-condition](../tasks/q-compound-as-condition.md) | An `if`, `while`, `until` or `for` may not produce a consumed result (DD68) |
| [q-arith-test-statement-status](../tasks/q-arith-test-statement-status.md) | Arithmetic mutations have no result, and a comparison may not stand as a statement (DD31) |
| [reject-discarded-status-consumers](../tasks/reject-discarded-status-consumers.md) | A status discarded with `-` may not be consumed (DD55) |
| [reject-nonadjacent-suppression](../tasks/reject-nonadjacent-suppression.md) | `-` suppresses only the command it sits on, not a whole list or an assignment prefix (DD55) |
| [reject-pointless-statements](../tasks/reject-pointless-statements.md) | A statement that only computes an ignored result is refused (DD70) |
| [q-statement-form-residuals](../tasks/q-statement-form-residuals.md) | Statement boundaries, uniform binding lists and local capture/attest pairs (DD71, DD121) |
| [q-exec-in-capture](../tasks/q-exec-in-capture.md) | A process-replacing `exec` that a capture's producer can reach is refused (DD86) |
| [background-external-direct-exec](../tasks/background-external-direct-exec.md) | A lone external background job is exec'd directly, so `$!` names it; the redundant `exec cmd &` is refused |
| [q-stage-capture-redirect-order](../tasks/q-stage-capture-redirect-order.md) | Arguments evaluate before attached redirects |
| [q-capture-hoisting-order](../tasks/q-capture-hoisting-order.md) | Words and expressions evaluate left to right |
| [uniform-caught-attest-prompt-exit](../tasks/uniform-caught-attest-prompt-exit.md) | Caught-attest reads are safe for every subject kind, and a signal dispatches EXIT promptly (DG, 2026-12-10) |
| [recoverable-file-failures](../tasks/recoverable-file-failures.md) | Path-specific failures of the remaining file operations become catchable statuses (DD130); redirects are done |

### Bugs (8)

| Task | Why |
|---|---|
| [bug-discarded-call-loses-attested-global](../tasks/bug-discarded-call-loses-attested-global.md) | P1. Native `- f` loses a global attested before a return when the body also returns early: a silently wrong value |
| [bug-arith-operator-expansion-unconverted](../tasks/bug-arith-operator-expansion-unconverted.md) | A substring or sed expansion inside arithmetic converts to int with no disposition, bypassing DD77 |
| [bug-attest-binder-shadows-visible-name](../tasks/bug-attest-binder-shadows-visible-name.md) | An attest-all binder may reuse a visible name, which DD61 and DD86 forbid; the fix refuses programs that compile today |
| [bug-int-capture-redirect-switches-kind](../tasks/bug-int-capture-redirect-switches-kind.md) | A redirect changes the kind of an int function's capture (DG ruling, 2026-11-06) |
| [bug-int-value-call-leaks-into-status](../tasks/bug-int-value-call-leaks-into-status.md) | An int function's value call overwrites `$?` (DD58) |
| [bug-map-literal-drops-elements](../tasks/bug-map-literal-drops-elements.md) | A map literal silently drops elements it does not recognize, quoted keys among them |
| [bug-readline-error-reported-as-eof](../tasks/bug-readline-error-reported-as-eof.md) | Native `readline` reports a failed read as end of input; q-read-error-channel decides the fix's shape |
| [bug-suppressed-wait-condition-reads-stale-test](../tasks/bug-suppressed-wait-condition-reads-stale-test.md) | `- wait` deciding a condition reads a stale truth value natively and a forced true in C; it closes with reject-discarded-status-consumers |

### A release prerequisite (1)

[apply-source-license-notices](../tasks/apply-source-license-notices.md)
completes the GPLv3 notices on the project's sources, the GCC runtime
library exception where it applies, and Cargo's license metadata. A release
distributes these sources. Its first gate needs the copyright holder
confirmed rather than inferred from Git authorship.

## Awaiting a ruling (9)

| Task | Question |
|---|---|
| [q-read-error-channel](../tasks/q-read-error-channel.md) | What reports a `read`/`readline` I/O error. The answer shapes the readline bug and the rest of recoverable-file-failures |
| [q-random-failure-classification](../tasks/q-random-failure-classification.md) | Whether a failed `random` draw is fatal or a status. A status would oblige every `$(random)` to handle it |
| [q-signal-17-ign](../tasks/q-signal-17-ign.md) | Refuse `signal 17 IGN`, defer it to `exec`, or keep it |
| [q-capture-status-attest-sequence](../tasks/q-capture-status-attest-sequence.md) | Whether a capture's `else` branch may attest it. DG's 2026-10-31 spelling saves the status, attests once and branches |
| [q-collection-splat-conversions](../tasks/q-collection-splat-conversions.md) | Three splat conversions compile today: int cells to text, a text default on an int splat, and `(@m)` filling an array |
| [q-dollar-bracket-literal](../tasks/q-dollar-bracket-literal.md) | Bash's `$[1+2]` prints as text today; rejecting it narrows |
| [q-pipe-stage-never-writes-or-reads](../tasks/q-pipe-stage-never-writes-or-reads.md) | Whether a stage known never to write (left of a pipe) or never to read (right) is an error. DG leans to an error, a narrowing |
| [heap-multi-region-growth](../tasks/heap-multi-region-growth.md) | Growing the heap on demand changes what `--heap-size` means (DD107) |
| [bug-multi-digit-positionals](../tasks/bug-multi-digit-positionals.md) | `${10}` and `${01}` read an unbound name inside a function. The fix must choose between accepting every N and only 1-9 |

## Wanted (35)

### Compiler and runtime (18)

| Task | Why |
|---|---|
| [bug-handling-branch-drops-latch](../tasks/bug-handling-branch-drops-latch.md) | DD126's own `- cmd &` example is a false SB5094 (job latch read out of place) inside an `if` body or an `&&`/`\|\|` group |
| [bug-sb5012-sb5094-nested-body-flow](../tasks/bug-sb5012-sb5094-nested-body-flow.md) | SB5012 (`$?` unavailable here) and SB5094 judge a nested body by the enclosing statement's state |
| [bug-capture-condition-refuses-builtin-pipeline-stage](../tasks/bug-capture-condition-refuses-builtin-pipeline-stage.md) | A legal pipeline with a builtin stage is a false SB4025 (capture condition lacks a status) |
| [bug-quoted-int-cell-redirect-target](../tasks/bug-quoted-int-cell-redirect-target.md) | A quoted int cell in a redirect target is a false SB4030 (undispositioned cell read) |
| [bug-sb5041-text-for-arithmetic-uses](../tasks/bug-sb5041-text-for-arithmetic-uses.md) | A forward call from arithmetic is refused as SB5041 (name used as command and function); the fix widens |
| [bug-job-redirect-holds-displaced-descriptor](../tasks/bug-job-redirect-holds-displaced-descriptor.md) | A background job keeps descriptors it displaced or never uses, so a pipeline or capture waits for the job |
| [bug-map-from-sparse-array](../tasks/bug-map-from-sparse-array.md) | Converting a sparse array to a map pairwise reads dense indices: wrong cells, but a rare form |
| [bug-digit-led-names](../tasks/bug-digit-led-names.md) | Typos such as `${1x}` read a name nothing can bind; one form ICEs |
| [bug-echo-partial-line-before-abort](../tasks/bug-echo-partial-line-before-abort.md) | An `echo` or `write` that aborts can leave a partial line; one write per call (DD55) changes no correct program |
| [bug-read-value-literal-redirect-ice](../tasks/bug-read-value-literal-redirect-ice.md) | An ICE on a redirect attached to a value-splitting `read` |
| [bug-splat-check-skips-capture-bodies](../tasks/bug-splat-check-skips-capture-bodies.md) | An ICE instead of SB5030 (array splat in echo) inside a capture |
| [parse-error-in-function-body-loses-diagnostic](../tasks/parse-error-in-function-body-loses-diagnostic.md) | A parse error inside a function body loses its own diagnostic |
| [bug-heredoc-sentinel-is-a-word](../tasks/bug-heredoc-sentinel-is-a-word.md) | A heredoc whose body holds an apostrophe gets SB4057 (unterminated quote), not SB5002 (no heredocs); the scanner refusal is decided |
| [bug-sed-expansion-extent](../tasks/bug-sed-expansion-extent.md) | An unclosed `${x:s/…` swallows the text after it; the fix refuses a typo |
| [bug-arith-comma-nonfinal-part-unchecked](../tasks/bug-arith-comma-nonfinal-part-unchecked.md) | A decided DD31 narrowing of rare comma spellings |
| [bug-sed-sugar-on-int-escapes-dd105](../tasks/bug-sed-sugar-on-int-escapes-dd105.md) | A decided DD105 narrowing of a rare spelling |
| [rule9-disposal-precision-followups](../tasks/rule9-disposal-precision-followups.md) | Decided DD128 rule 9 narrowings of rare spellings; no taint is lost |
| [q-buffer-capture-eligibility](../tasks/q-buffer-capture-eligibility.md) | An `if ! [[ ]]` makes a capture kernel-backed and so tainted; buffering more would widen |

### Converter (10)

| Task | Why |
|---|---|
| [bug-convert-capture-writes-persist](../tasks/bug-convert-capture-writes-persist.md) | Writes inside a converted capture or last pipeline stage reach the caller: a silent change of meaning |
| [bug-convert-pwd-reads-startup-environment](../tasks/bug-convert-pwd-reads-startup-environment.md) | `$PWD` converts to the startup environment's value, which `cd` never changes |
| [bug-convert-subshell-process-state-escapes](../tasks/bug-convert-subshell-process-state-escapes.md) | `cd`, `exit` and `exec` inside a converted capture act on the whole program |
| [converter-shadowing-local-rename](../tasks/converter-shadowing-local-rename.md) | A dropped `local` that shadowed a global silently writes the global |
| [q-converter-implicit-function-globals](../tasks/q-converter-implicit-function-globals.md) | Needs a ruling: whether a function's assignment without `local` converts to a global |
| [bug-convert-output-fails-to-compile](../tasks/bug-convert-output-fails-to-compile.md) | Output fails to compile without a `# MANUAL:` marker saying why |
| [convert-brace-forms-passthrough](../tasks/convert-brace-forms-passthrough.md) | Bash brace forms pass through verbatim and fail to compile |
| [converter-compound-postfix](../tasks/converter-compound-postfix.md) | Redirects and pipes on compound commands pass through, and sash refuses them |
| [convert-capture-hoisting](../tasks/convert-capture-hoisting.md) | Compound capture bodies pass through and fail SB5113 (capture holds one producer) |
| [convert-glob-scratch-regex-migration](../tasks/convert-glob-scratch-regex-migration.md) | Adopts the DD131/DD132 glob, scratch and regex contracts |

### Gate, audits and release engineering (5)

| Task | Why |
|---|---|
| [spec-harness-hides-compiler-ice](../tasks/spec-harness-hides-compiler-ice.md) | A compiler ICE can pass a spec that expects an error |
| [audit-dd24-use-site-list](../tasks/audit-dd24-use-site-list.md) | A taint use-site audit; what it finds would be blocker-class |
| [audit-run3](../tasks/audit-run3.md) | The next adversarial audit, best run on the RC surface once the blockers land |
| [track-cargo-lockfiles](../tasks/track-cargo-lockfiles.md) | Accepted policy; reproducible release builds |
| [build-provenance-section](../tasks/build-provenance-section.md) | There is no `--version` today; provenance is additive, and its decisions are open |

### Documentation (2)

| Task | Why |
|---|---|
| [tour-every-function-is-called](../tasks/tour-every-function-is-called.md) | The tour does not show SB5116 (function never called) |
| [rc-user-docs-pass](../tasks/rc-user-docs-pass.md) | Filed in this session; see "Documentation" |

## Known issues (38)

Diagnostic wording, hints and precision (21): [bug-builtin-advice-quotes-non-collection](../tasks/bug-builtin-advice-quotes-non-collection.md), [bug-doubled-bracket-in-word-misdiagnosed](../tasks/bug-doubled-bracket-in-word-misdiagnosed.md), [bug-malformed-index-generic-sb4047](../tasks/bug-malformed-index-generic-sb4047.md), [bug-redirected-mapfile-gets-sb4046](../tasks/bug-redirected-mapfile-gets-sb4046.md), [bug-sb4025-advice-misdescribes-rhs](../tasks/bug-sb4025-advice-misdescribes-rhs.md), [bug-sb5073-misdescribes-position](../tasks/bug-sb5073-misdescribes-position.md), [bug-sed-index-capture-advice](../tasks/bug-sed-index-capture-advice.md), [bug-sed-statement-on-collection-quotes-desugared-read](../tasks/bug-sed-statement-on-collection-quotes-desugared-read.md), [diag-introduced-nowhere-in-another-scope](../tasks/diag-introduced-nowhere-in-another-scope.md), [diag-sb5067-advice-omits-failed-path](../tasks/diag-sb5067-advice-omits-failed-path.md), [sb5088-wording-for-non-caught-attest-positions](../tasks/sb5088-wording-for-non-caught-attest-positions.md), [bug-arith-unknown-byte-numeric-literal-message](../tasks/bug-arith-unknown-byte-numeric-literal-message.md), [bug-braced-special-parameter-advice](../tasks/bug-braced-special-parameter-advice.md), [bug-convert-error-note-misses-keyword-insertions](../tasks/bug-convert-error-note-misses-keyword-insertions.md), [bug-sb5032-fires-on-scalar-splat](../tasks/bug-sb5032-fires-on-scalar-splat.md), [bug-write-diagnostics-name-echo](../tasks/bug-write-diagnostics-name-echo.md), [dd94-bracket-close-hint](../tasks/dd94-bracket-close-hint.md), [q-sb5023-names-the-test-not-the-pattern](../tasks/q-sb5023-names-the-test-not-the-pattern.md), [q-suppression-and-stage-residuals](../tasks/q-suppression-and-stage-residuals.md), [q-diagnostic-placeholder-names](../tasks/q-diagnostic-placeholder-names.md), [q-sb4072-closer-diagnostics](../tasks/q-sb4072-closer-diagnostics.md).

Duplicate reports and cascades (6): [bug-return-kind-errors-repeat-per-call](../tasks/bug-return-kind-errors-repeat-per-call.md), [bug-suppressed-slice-condition-reports-twice](../tasks/bug-suppressed-slice-condition-reports-twice.md), [bug-sb5037-cycle-reported-twice](../tasks/bug-sb5037-cycle-reported-twice.md), [bug-parse-error-in-block-cascades-sb4072](../tasks/bug-parse-error-in-block-cascades-sb4072.md), [bug-slice-rejected-source-cascades](../tasks/bug-slice-rejected-source-cascades.md), [suppress-rewalk-of-errored-subtree](../tasks/suppress-rewalk-of-errored-subtree.md).

A misleading diagnostic for a rare or unsupported form (3):

- [bug-sed-statement-on-element-reports-command-not-found](../tasks/bug-sed-statement-on-element-reports-command-not-found.md): SB5011 (command not found); accepting the form would be additive
- [for-map-two-binder-form](../tasks/for-map-two-binder-form.md): an unsupported form
- [regex-literal-double-paren](../tasks/regex-literal-double-paren.md): SB4014 (expected expression); quoting the pattern works

A false refusal with a one-line remedy (2):

- [bug-function-fill-does-not-introduce-global](../tasks/bug-function-fill-does-not-introduce-global.md): SB5055 (collection lacks a declaration) in one layout; declaring the global is the remedy
- [q-sb5055-function-body-judging](../tasks/q-sb5055-function-body-judging.md): the same

Rare spellings and narrow residuals (5):

- [bug-wait-pid-selector-truncation](../tasks/bug-wait-pid-selector-truncation.md): only selectors beyond 2^31
- [q-f2-residuals](../tasks/q-f2-residuals.md): a `wait` selector of zero or less means wait-any; failure paths only
- [bug-arith-comma-classified-compound](../tasks/bug-arith-comma-classified-compound.md): `(( a++, a<3 )) &&`; a DD31 ruling is pending
- [bug-array-literal-elements-not-operand-words](../tasks/bug-array-literal-elements-not-operand-words.md): metacharacters inside array literal elements
- [map-literal-key-cannot-hold-a-brace](../tasks/map-literal-key-cannot-hold-a-brace.md): literal keys only; runtime keys work

Performance only (1):

- [bug-builtin-stderr-backup-restore](../tasks/bug-builtin-stderr-backup-restore.md): unnecessary save/restore syscalls

## After the RC (58)

The C++ and trace experiments (12): [cpp-current-main-roadmap](../tasks/cpp-current-main-roadmap.md), [cpp-language-completion](../tasks/cpp-language-completion.md), [cpp-transpiler-runtime-before-ir](../tasks/cpp-transpiler-runtime-before-ir.md), [cpp-trace-support](../tasks/cpp-trace-support.md), [cpp-spec-mode](../tasks/cpp-spec-mode.md), [cpp-darwin-fault-harness](../tasks/cpp-darwin-fault-harness.md), [sanitizer-host-compatibility](../tasks/sanitizer-host-compatibility.md), [ir-signal-plan-export](../tasks/ir-signal-plan-export.md), [ir-signal-checkpoint-emission](../tasks/ir-signal-checkpoint-emission.md), [ir-trace-augmentor](../tasks/ir-trace-augmentor.md), [sash-trace-execute-runs-without-spec-fixtures](../tasks/sash-trace-execute-runs-without-spec-fixtures.md), [trace-values-after-disposal-and-fd99-specs](../tasks/trace-values-after-disposal-and-fd99-specs.md).

Internal cleanup (15): [extract-instctx-setup](../tasks/extract-instctx-setup.md), [sweep-private-duplicates-of-shared-walkers](../tasks/sweep-private-duplicates-of-shared-walkers.md), [trace-arrvals-c-backend-join](../tasks/trace-arrvals-c-backend-join.md), [arith-nullary-group-representation](../tasks/arith-nullary-group-representation.md), [arithtest-compensations-beside-direct-exprs](../tasks/arithtest-compensations-beside-direct-exprs.md), [codegen-var-key-pair-encoding](../tasks/codegen-var-key-pair-encoding.md), [audit-downstream-preincdec-arms](../tasks/audit-downstream-preincdec-arms.md), [capture-producer-unreachable-arms](../tasks/capture-producer-unreachable-arms.md), [collapse-validate-out-target-predicates](../tasks/collapse-validate-out-target-predicates.md), [dedupe-external-head-predicates](../tasks/dedupe-external-head-predicates.md), [narrow-emit-ir-undecided-nulls](../tasks/narrow-emit-ir-undecided-nulls.md), [stale-native-only-runtime-message-guards](../tasks/stale-native-only-runtime-message-guards.md), [tie-sexpr-operand-predicate-to-lowering](../tasks/tie-sexpr-operand-predicate-to-lowering.md), [q-condition-classifier-pipelinefinish](../tasks/q-condition-classifier-pipelinefinish.md), [emit-c-var-slot-fallback-asymmetry](../tasks/emit-c-var-slot-fallback-asymmetry.md).

Backstop and precision follow-ups, where the front end already refuses (3): [taint-global-summary-followups](../tasks/taint-global-summary-followups.md), [ssa-taint-cell-write-acquisition](../tasks/ssa-taint-cell-write-acquisition.md), [ssa-backstop-inline-taint-sources](../tasks/ssa-backstop-inline-taint-sources.md).

Tooling, the spec harness and the C oracle (12): [bug-filetest-pinned-timestamp-failures](../tasks/bug-filetest-pinned-timestamp-failures.md), [bug-strace-count-injection-drifts-on-restart](../tasks/bug-strace-count-injection-drifts-on-restart.md), [spec-cov306-308-pin-the-wrong-pass](../tasks/spec-cov306-308-pin-the-wrong-pass.md), [spec-db-clause-text](../tasks/spec-db-clause-text.md), [harness-diagnostic-advice-compiles](../tasks/harness-diagnostic-advice-compiles.md), [gate-negative-control](../tasks/gate-negative-control.md), [fuzz-validator](../tasks/fuzz-validator.md), [go-mk-test-deadlock](../tasks/go-mk-test-deadlock.md), [q-complexity-gate-without-index](../tasks/q-complexity-gate-without-index.md), [q-converter-complexity-gate-scope](../tasks/q-converter-complexity-gate-scope.md), [r47-promote-monitoring-rules](../tasks/r47-promote-monitoring-rules.md), [c-backend-link-policy](../tasks/c-backend-link-policy.md).

Research (4): [audit-dd-scope-boundaries](../tasks/audit-dd-scope-boundaries.md), [branch-coverage-ambiguous-arms](../tasks/branch-coverage-ambiguous-arms.md), [research-structural-defect-detectors](../tasks/research-structural-defect-detectors.md), [q-non-fd0-redirects-in-pipe-fed-code](../tasks/q-non-fd0-redirects-in-pipe-fed-code.md).

Additive features, widenings and performance (10): [audit-taint-bypass-report](../tasks/audit-taint-bypass-report.md), [target-user-access-check](../tasks/target-user-access-check.md), [sash-convert-canonicalize-mode](../tasks/sash-convert-canonicalize-mode.md), [future-array-element-mapping](../tasks/future-array-element-mapping.md), [regex-counted-group](../tasks/regex-counted-group.md), [regex-multiline-mode](../tasks/regex-multiline-mode.md), [q-exec-terminates-integer-function](../tasks/q-exec-terminates-integer-function.md), [q-attest-shorthand-int-operand](../tasks/q-attest-shorthand-int-operand.md), [dd39-precompile-literal-regex](../tasks/dd39-precompile-literal-regex.md), [yocto-cross-compilation-integration](../tasks/yocto-cross-compilation-integration.md).

Documentation (2): [specification-document](../tasks/specification-document.md), [docs-dd-examples-bare-lookups](../tasks/docs-dd-examples-bare-lookups.md).

## What the blockers cost

Eleven of the thirteen decided changes are large or complex, as journal
[741](741-nothing-to-discard.md) sized them. Its measure: a change is large
if it needs a new analysis (interprocedural, path-sensitive or over
effects), changes evaluation order or process shape in both backends, or
changes what an existing spelling means. It classed eight as large:
q-exec-in-capture, retire-command-groups, reject-pointless-statements,
q-stage-capture-redirect-order, q-arith-test-statement-status,
q-statement-form-residuals, background-external-direct-exec and
uniform-caught-attest-prompt-exit. It classed
reject-nonadjacent-suppression, reject-discarded-status-consumers and
q-compound-as-condition as complex. As journal 741 read them, those three
turn on one question, where a status is consumed, and would be done
together; bug-suppressed-wait-condition-reads-stale-test closes with the
second. Journal 741 did not size q-capture-hoisting-order, and journal 746
delivered the redirect half of recoverable-file-failures.

q-read-error-channel gates bug-readline-error-reported-as-eof and the
`read`/`readline` part of recoverable-file-failures, so two blockers wait
on it.

The chain DG directed on 2026-12-11 spans tiers.
uniform-caught-attest-prompt-exit, bug-map-literal-drops-elements,
bug-readline-error-reported-as-eof and q-capture-hoisting-order are
blockers; audit-dd24-use-site-list, bug-splat-check-skips-capture-bodies
and bug-map-from-sparse-array are `want`; bug-wait-pid-selector-truncation
is `known`. I left its order as DG set it. The DD24 audit is P1 but `want`:
it looks for bugs rather than fixing a known one, and each bug it finds is
filed and tiered on its own.

## Documentation

No task owned the RC's user documentation. The tour is the only
user-facing description of the language, and sash.1's SEE ALSO names the
README and GUIDE but not the tour. Thirteen blockers change the language.
`mk -p 1 tour-doc` compiles and runs every tour snippet and fails when one's
outcome changes, so a snippet in a retired form is caught mechanically;
prose describing one is not. No release notes or changelog exist. I filed
[rc-user-docs-pass](../tasks/rc-user-docs-pass.md) (`want`) for all three,
to run after the blockers land. The `rc: known` query lists the known
issues its release notes would carry.

## A settled question closed

Checking placements turned up
[reject-literal-nul-patterns-and-source](../tasks/reject-literal-nul-patterns-and-source.md),
whose FLAG still asked DG whether to ban a raw NUL in the source. DD142
settled that on 2026-12-26: a NUL anywhere in the source is SB4081
(invisible or control character in source), pinned by `srctext.6`. Its
other gates had landed by the 2026-12-12 grooming: SB5023 (invalid regex)
for a literal NUL pattern (`rxcompile.1`) and the `r?` refusal of a dynamic
one (`regexvalid.4`), in native and C. It is closed as `pushed`.

## Bookkeeping

AGENTS.md documents `rc` beside `kind` and `component`, and new tasks
carry one. status.md's Focus and Next now point here.
