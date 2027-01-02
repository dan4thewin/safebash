title: Make path-specific file failures catchable and suppressible
status: open
priority: P2
kind: compiler
component: [sash, sash-rt]
rc: blocker
depends: [runtime-failure-classification, q-read-error-channel]
gates:
  - "sash-owned path-specific file failures identified by the DD130 inventory have real recoverable handling; missing handling support is not relabeled fatal"
  - "a command's recoverable redirect-open failure is implicitly checked, caught or suppressed by its owning context in both backends"
  - "a failed open skips the command and later redirects, restores scoped descriptors before continuation and never sends output to the original destination"
  - "fatal causes remain fatal under conditions, negation and suppression; handled file errors never invent a successful default value"
  - "actual failing paths, ordered earlier side effects, diagnostics, captures and saved handler status remain correct"
  - "function result kinds and no-reach into helpers/operand captures remain intact; ERR analysis agrees with the actual handling"
  - "DD88 direct file-read capture-conditions consume real read status: empty completed reads succeed, handled errors bind this attempt's bytes, and unhandled reads remain checked before assignment"
  - "eligible named-predicate capture conditions handle attached redirect failures like ordinary conditions, publishing this attempt's bytes without catching operand/body or capture-I/O failures"
  - "focused native/C specs fail on the original behavior or targeted reversions, and the predicted ordinary gate passes"

## Decision

DG placed path-specific file errors in the recoverable class (DD130,
2026-11-06; journal 581). A failed destination need not prevent useful
work elsewhere. The rule is not limited to output redirection: use the
classification inventory to account for the other sash-owned file APIs
and their actual failure/result contracts.

The concrete current mismatch is:

```sh
- /bin/true > missing/out
echo continued
```

With `missing/` absent, this ~~currently aborts~~ aborted with status 1
instead of continuing, while the equivalent suppressed pipeline stage
continued silently. Both native results were recorded at `a7787b24` in
`q-setup-failure-suppressibility`. Journal 746 repaired the statement form.

## Required handling

For an ordinary path-open failure, the unchecked form still aborts, a
legal condition handles failure, and `-` discards it. No body runs when
its required redirect failed. Restore descriptor mappings before any
continuation; never fall back to writing on the original stdout/stderr.
Stop the redirect list at the first failure, reporting that path, without
pretending to undo files already created or truncated by earlier redirects.

The classification prerequisite matters: `open` can fail for reasons other
than the selected path. Suppression must not discard a classified fatal
fault merely because it came from the same API as a recoverable failure.

Preserve actual value/status contracts for read, capture and other file
operations. If a form has no way to expose its recoverable failure, design
that handling consistently with the existing types before changing it;
do not fabricate empty success or turn a void/int result into a status.
Raise any genuine language-surface fork with DG.

## Direct file-read capture-conditions

DG selected **"yes to capture-condition"** on 2026-11-10 (DD88,
journal 610). This task owns that extension; `dollar-lt-file-policy` is
closed as a decision, not a second implementation owner.

Admit the direct `SlurpFile` RHS in the existing untyped capture-condition
contexts: branches, loops, negation and logical-list consumers. It binds
text and consumes the read's operational status, not a truth value invented
for assignment. Completion is success, including an empty file.

On handled recoverable failure, bind this attempt's bytes, possibly empty
or partial, never the target's old value. An open failure supplies empty
data **and failure**; an error after progress can supply partial data.
Keep existing byte/newline behavior. Ordinary unhandled slurps remain checked
before assignment, and fatal causes remain fatal. A scratch target in the
DD131 model gets its new instance, not a previous one.

Preserve the first-class in-process file read; do not lower the new form to
an external `cat` or introduce a reader command. Share classification and
result handling across native/C and ERR analysis. Release the read's owned
descriptor before recoverable continuation and preserve actual error causes
and progress. No runtime ABI is selected by this policy.

The outer handler does not catch filename-evaluation failures, nested
captures or called-body failures. Taint, adjacency, ownership, declaration
restrictions, source-order evaluation and ordinary status-latch rules remain.
Concatenated RHSs, multi-statement captures and other ineligible values stay
excluded. DD88 separately accepts named-predicate capture-conditions;
`predicate-capture-conditions` owns that extension, with the same existing
redirect-failure boundaries. There is no new `$(- <file)` spelling or
permission for `- text=$(<file)`.

Acceptance must distinguish the independent mechanisms:

- Pin direct-file acceptance and real success/failure in the existing
  consuming contexts, including `$?` and negation, with normal taint checks.
  Empty-file success must not be mistaken for an error or EOF falsehood.
- Exercise missing/unreadable paths and a recoverable read error after
  actual progress. Trace the intended file/failed syscall before claiming
  partial-data coverage; an empty open failure does not prove that path.
  Use a target with prior data to prove that failure does not reuse it.
- Retain unhandled aborts, fatal-fault controls, byte/newline behavior,
  filename-operand no-reach, rejected RHS shapes and ordinary external/
  bare-lookup capture-conditions. DD101's literal-default lookups remain
  value-only; coordinate its pending extension with
  `require-getenv-status-handling`. Do not use a blanket SB5101 exemption in ERR.
- Run focused native/C before-controls and independent reversions for
  classification, status consumption and failure-data publication. Choose
  fresh spec ids from history and predict the full gate only after the
  actual fixture inventory is known.

The initial native evidence is in `dollar-lt-file-policy`. It demonstrates
the current SB4025 refusal and unchecked abort, with a working external
capture control; it is not proof of C behavior or mid-read publication.

## Captured predicate redirects: 2026-12-06 measurement

At integration baseline `6087d80e`, the `setup` route of
`sash-cpp/tests/generated/predicate-capture-publication.sb` compiles normally.
Its `if target=$(predicate 2>missing/file)` enters native ERR with
`ERR:1:0:old\n` and exits 31: the body never ran, but handling was lost and
the old target survived. The frozen C++ consumer had the same defect.
This paragraph reports native execution, not a fresh C execution.

DD88's existing named-predicate rule makes attached redirects behave as in
the ordinary condition. C++ now returns false/status 1 and publishes empty
output, producing `setup:false:1::0\ndone\n` with exit 0 and no diagnostic.
The native discrepancy remains an explicit independent corpus expectation,
not a claimed common-contract pass. No new DG ruling was needed or received.

Capture construction/completion I/O, operands, called-body errors and terminal
transfers still interrupt publication; handling an attached redirect must not
catch them. Restoration can fail after a body completes: replace the saved
result while preserving completed effects, rather than treating prior success
as the final result. C++ has calibrated restoration-failure evidence; no native
restoration-fault measurement is claimed here.

Evidence: session `50f05e21-e838-4197-bd58-4b355f8ff3c5`,
`files/cpp-redirected-results-after-6087d80e/`, including frozen-before
runtime controls and the final generated corpus.
The [forwarded external/exec defect](bug-return-exec-redirect-setup-aborts.md)
retains its narrower result-context owner.

## Related accepted work

DD135 separately delivered [mkdtemp creation](mkdtemp-value-intrinsic.md), with
direct clean/NUL-free output and empty-text-plus-failure on handled
recoverable creation errors. Its constructor-local cause/state classification
and ERR handling do not complete this whole file-API inventory.
[Readonly ERR inputs and local NUL proofs](err-readonly-inputs-and-nul-proofs.md)
can rule out particular argv failures; they do not catch those guards or
complete the remaining operational-failure repairs here.

DD131 supplies a concrete directory-selector
surface: `glob`/`rglob` have operational statuses, succeed on zero
matches, and preserve an ordinary existing destination on operation
error. A scratch construction leaves a fresh empty instance, not the
preceding batch or a partially produced one.
`q-glob-semantics` records their completed implementation and acceptance,
including the accumulation/immutable-scratch model. DD132 adds validated
runtime regex operands, not an exemption from directory failures. Preserve
the delivered open/read/getcwd and partial-progress handling; no
assignment/loop status is invented.
The all-or-nothing collection update does not roll back consumed
input or prior argument/file effects, and fatal causes remain fatal.
External capture failures still preserve this attempt's partial stdout
under DD88; do not extend array atomicity to every scalar producer.
Journals 647/653 record the selector failure repairs; they do not complete
the other file APIs owned here.

This does not extend a prefix into a helper body or argument capture.
DD86 separately settles attached-redirect timing: arguments first in both
standalone commands and stages (2026-11-07; journal 585). Coordinate with
`q-stage-capture-redirect-order`, which ~~owns that pending repair~~ landed
that repair in journal 758: a failed
open does not undo or pretend to skip completed argument effects, and an
earlier open's file stays (rarg.15, stgarg.43). The
direct builtin stderr optimization is independently owned by
`bug-builtin-stderr-backup-restore`; retain its actual-effect proof rather
than suppressing SB5101 around unused machinery.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: accepted but undelivered: DD130 R3 (path-specific file
errors are recoverable) and DD88's slurp capture-condition (journal 610);
status.md:858-862 calls it independent work. ~~`- /bin/true > missing/out; echo
continued` aborts with rc 1~~ (repaired, journal 746), and `if target=$(<
missing/file)` gives SB4025;
if/or-list handling of a plain redirect failure already works. The filed kind
was bug, but most of the work is accepted rules.

~~One live defect is tracked by gate 8~~ (repaired, journal 746): `if
target=$(predicate 2>missing/file)` entered ERR (prints ERR:1, rc 1), while `if predicate 2>missing/file` takes the
false branch (rc 0), contradicting the delivered predicate-capture-conditions
gate ("agree with plain predicate calls"). ~~The dependency
runtime-failure-classification is open.~~ That dependency closed with journal
747.

## Journal 746

Delivered for attached and scoped redirect opens, in native and C:

- gates 2, 3 and 8;
- gates 5, 6 and 9 for those forms.

Every consumer now handles the failure: a condition, `-`, a caught list's
right side, a capture-condition's producer, and `return` forwarding. The
specs are 55.151–55.185. A handled failure skips the body, stops at the
first failed target and restores descriptors.

Remaining:

- gate 7: DD88 direct slurp capture-conditions, still SB4025;
- gate 1 for the other file APIs (`$(< f)`, bulk `read`, `readline`); the
  read and readline error channel awaits DG
  ([question](q-read-error-channel.md));
- ~~gate 4's resource causes, which await DG
  (`runtime-failure-classification`, FLAG 2).~~ Delivered by journal 747:
  `EMFILE`, `ENFILE` and `ENOMEM` are fatal at every sash-owned operation
  (DD130 rule 3). exh.1–12 pin them under conditions, `-`, a forked stage
  and an ERR attempt. Negation reads the same status, which the runtime
  never produces on exhaustion.
