title: Status
modified: 2026-12-25

# Current status

## Focus

**Every path is bytes, and one grammar (2026-12-25).** DG accepted and
documented the closed stdin. He asked for consistency without backward
compatibility, and for any path the OS treats as legal to be accepted. He
had the clone dropped without a bundle, asking for sparing commit citations
and tags for anything that needs an enduring link. Every tool now takes a
path as bytes; script and input text must still be UTF-8. Reading PATH as
bytes fixes a `sash` bug: one PATH directory whose name was not UTF-8 made
every external command SB5011 "not found". `sash-convert`, `sash-expand`
and `sash-trace-augment` follow `sash`'s grammar, and `sash-getopt` follows
it within getopt(1)'s interface.
[DD133](decisions/DD133-cli-stdout-failures.md) rule 5 says a standard
input closed at startup reads as `/dev/null` would. The
[closed stdin](tasks/bug-closed-stdin-reads-as-empty.md) and
[helper harmony](tasks/q-helper-cli-harmony.md) tasks are closed as
decided. The clone is deleted, and AGENTS.md records the citation rule.
[Journal 738](journal/738-bytes-and-one-grammar.md) records the work, its
gate and the choices made without DG. It ends with three questions: how
the manifest should carry a
[path that holds a newline](tasks/bug-manifest-splits-newline-path.md),
whether a
[first match at a non-UTF-8 path](tasks/non-utf8-resolved-command-paths.md)
should stay refused, and whether to condense this file.

**Every argument means what it says (2026-12-25).** DG ruled that
arguments follow least surprise, consistently, with nothing silently
ignored. He had the dd56 branch deleted without a bundle and asked whether
bundling the clone's backup ref has value. `sash`'s command line is now one
table-driven grammar in `sash/src/cli.rs`. Help wins; options and operands
come in any order; `-` is standard input and `--` ends the options. Each
option may appear once, and only where it has an effect, and the usage
follows grammar errors only. The text modes and `--extract` honour `-o`,
and an output that is one of the inputs is refused, compared by device and
inode. Seven bugs are fixed, four of them panics; `sash p.sh -o p.sh` used
to replace the script with its own binary.
[DD133](decisions/DD133-cli-stdout-failures.md) is implemented for `sash`,
which completes it. The helpers stop dropping what they ignored, and the
QEMU bridge mirrors the new operand rules.
[Journal 737](journal/737-least-surprise.md) records the work, its gate,
the choices made without DG and the clone answer. It ends with three
questions: a [closed stdin](tasks/bug-closed-stdin-reads-as-empty.md),
[helper harmony](tasks/q-helper-cli-harmony.md), and whether to delete the
clone, with or without a 140 KB bundle. DG answered them; journal 738
applies the answers.

**A second output mode is refused (2026-12-25).** DG ruled that a second
output flag be rejected, that C++ trace support go to the backlog with its
scope open, and that failed builds, completed worktrees and completed
branches be deleted. He also asked what "superseded" meant. Any two of
`--emit-c`, `--emit-ir`, `--manifest` and `--extract`, or one of them
twice, now exit 1 before anything is read, so the note admission and the
output cannot disagree. The same rule refuses the other inputs the CLI
dropped: a repeated `-o`, `-c`, `--sysroot=` or `--heap-size=`, a second
input, and anything after `--extract`'s section.
[DD138](decisions/DD138-trace-runtime-and-nb.md) rule 6 now says one
invocation runs one output, and
[q-combined-terminal-modes](tasks/q-combined-terminal-modes.md) is closed.
[cpp-trace-support](tasks/cpp-trace-support.md) is open at P3; its scope is
its first gate. The failed C++ build cohort, four worktrees and two merged
branches are deleted. [Journal 736](journal/736-one-of-each.md) records the
work, its gate, the choices made without DG and what "superseded" meant for
`agent/dd56-signum-keyword`. DG answered its four questions; journal 737
applies the answers.

**`--manifest` admits notes, and the embedded sections are data
(2026-12-24).** DG ruled that `--manifest` should admit notes, that the
sections should read cleanly in readelf, and that build provenance should go
to the backlog with its decisions open. `--manifest` now checks a program
with a note as `--trace` does (SB5112) and prints the manifest that
program's `--trace` build embeds. `--emit-c` still refuses a note (SB5110).
One `alt_output` helper picks both the terminal output and the note
admission: `--emit-ir`, else `--emit-c`, else `--manifest`. `.sash_source`,
`.sash_manifest` and `.sash_artifacts` are now unallocated `SHT_PROGBITS`
sections, so `readelf -a` no longer warns about them and
`readelf -p .sash_source` prints the source. Older binaries still extract.
[build-provenance-section](tasks/build-provenance-section.md) asks DG what
provenance to embed; his ruling on combined terminal modes is journal 736's.
[Journal 735](journal/735-data-not-notes.md) records the work, its gate and
the choices made without DG.

**A hand-written NB note survives `--emit-ir` (2026-12-23).** DG ruled
that a hand-written `NB` line should survive `sash-trace-augment` and the
transpiler. IR version 13 carries a note as an ordinary command naming the
builtin `nb`. `--emit-ir` checks a program with any note as `--trace` does
(SB5112), and a note-free program exports as before. `--emit-c` still
refuses a note (SB5110); `--manifest` did too until journal 735. sash-trace
prints a hand-written note, and its `execute` harness requires the note's
records to survive. The C++ consumer refuses a note (`unsupported: NB trace
notes`); C++ trace support is now [on the backlog](tasks/cpp-trace-support.md).
The same entry rebuilt the C++ consumer suite's `unknown-signature` case,
which SB5116 had broken since journal 730.
[Journal 734](journal/734-the-note-survives.md) records the work, its gate,
the choices made without DG and that FLAG;
[trace-nb-wire-representation](tasks/trace-nb-wire-representation.md) is
closed.

**Native binaries no longer embed the IR (2026-12-23).** DG directed it:
the IR dominated binary size (93% of `check.sb`'s 1,734,536 bytes) and can
be recreated from the embedded source.
[DD109](decisions/DD109-artifacts-on-every-compile.md) now embeds only the
source and the manifest, plus a `.sash_artifacts` index so that an empty
program's binary still identifies as a sash output. `--extract BIN ir` is
refused with the recipe `sash --extract BIN > prog.sh; sash --emit-ir
prog.sh`, and `--emit-ir`'s output is unchanged. Removing the note-free
preparation also closed the
[trace bug](tasks/bug-note-free-preparation-rejects-valid-trace-programs.md)
journal 730 found. [Journal 731](journal/731-the-ir-leaves-the-binary.md)
records the work, its gate and the choices made without DG. DG answered the
emitter-coverage question without an interim measure: the C++ transpiler,
once further along, is to test the IR as another binary per spec
([cpp-spec-mode](tasks/cpp-spec-mode.md)).
[Journal 733](journal/733-the-stale-copy-was-mine.md) records his rulings
of the same day.

**The DD141 branch is on main (2026-12-22).** DG had main fast-forwarded
from `b833e429` to `dd141-named-parameters` at `2ad69587`. The merge
brings in journals 726-730 (the entry below). Gate 2 of journal 730 swept
this tree in this worktree, whose spec.db is main's, so no second gate
ran. Rebuilt from main, the release binaries match the gated ones byte for
byte ([journal 730](journal/730-every-function-is-called.md), "Merged to
main"). [DD141's task](tasks/dd141-named-parameters.md), which journal 727
left open, is closed. A
[tour section for SB5116](tasks/tour-every-function-is-called.md) is
filed.

**Journals 726-730 ran on branch `dd141-named-parameters` (2026-12-20 to
2026-12-22).** DG noticed `$1` and `${args[0]}` behaving
differently when an int is passed. An undispositioned `$N` in arithmetic
took the runtime's lenient numeric-prefix parse, against DD30 rule 1, DD75
rule 6 and DD77 rule 1, so it was fixed as a bug: `$N` is SB4030 unless it
carries a disposition, like the cell it is sugar for. The converter gives a
converted positional the `${N:?…}` disposition already ruled for converted
strings (DD67, DD77). [Journal 726](journal/726-an-argument-is-a-string.md)
records the work, its controls and the gate, and lists the choices made
without DG for his veto. DG then settled
[DD141](decisions/DD141-named-parameters.md), named parameters whose types
the calls decide, and [journal 727](journal/727-the-calls-decide.md)
implements it on the same branch. DD141's veto list names the choices made
without him. DG then ruled on the two questions it surfaced.
[Journal 728](journal/728-the-first-word-decides.md) implements the first:
in an arithmetic call the first word decides and each argument is one
value (DD58 rule 9). It also found two bugs in how a `(( … ))` test held a
write. [Journal 729](journal/729-a-write-has-no-value.md) fixes them as
gate 3 of [q-arith-test-statement-status](tasks/q-arith-test-statement-status.md)
rules: parentheses give a write no result, and a write used as an operand
is refused. The second question was rejecting uncalled functions. DG ruled
that every function must be reached through a chain of call sites from the
top level, EXIT or ERR, and [journal 730](journal/730-every-function-is-called.md)
implements that as SB5116 (DD86 rule 6). It also found that the note-free
preparation behind a `--trace` binary's embedded IR could refuse a valid
program, or embed types that differ from the binary's. Journal 731 closed
that [bug](tasks/bug-note-free-preparation-rejects-valid-trace-programs.md)
by removing the embedded IR.

**Converter repairs are on main (2026-12-18).** DG directed folding
`sash-convert-713` into main. Merge `ae999396` is on main, with both
histories retained; journal 736 deleted the merged branch and its worktree.
The six repairs and four non-capture follow-ons are complete
([713.01](journal/713.01-source-anchored-converter-guidance.md)
through [713.09](journal/713.09-shallow-converter-walker.md)).
Integration preserves current DD139 capture refusals and main's newer
compiler, C++ and trace work. Capture hoisting waited on
`$(exec f)`, which [journal 725](journal/725-the-call-that-runs-apart.md)
delivers, so [hoisting](tasks/convert-capture-hoisting.md) is unblocked; no
native behavior is changed for converter acceptance.
[713.10](journal/713.10-converter-main-integration.md) records integration
and acceptance: 14,718 checks, 14,696 passing, 22 existing skips, no
failures or flips. That acceptance ran in the converter worktree against
its own spec database, whose row boundary journal 736 records.

**The whole C++ branch is adopted (2026-12-17).** DG directed folding
`sash-cpp/` and its notes into main. Adoption merge `f44aefcd` joins main
`49b46e3d` and `cpp-current-main-integration` at `822f9cf6`; main was
fast-forwarded and pushed. The independent consumer and corpus now use IR13
(IR10 at adoption) and current DD139/DD127/DD128/DD122 rules.
[Journal 724](journal/724-cpp-main-adoption.md) records the distinct native,
C++ and trace acceptance results. This is not whole-language completion.
Native-only tracing, generated C++ signals, ERR attempts and `$(exec f)`
(native since journal 725; the consumer refuses it) remain outside the
admitted C++ slice.

The records are consolidated: C++/trace journals use `724.*`, decisions use
DD140.01–DD140.16, and task slugs remain in `notes/tasks/`. The
[old C++ status](journal/724.108-cpp-status-before-adoption.md) and each
record's original path/baseline preserve history. The
[readability acceptance](journal/724.101-readable-output-acceptance.md),
[native attest/fixture repair](journal/724.696-attest-conversion-and-fixture-isolation.md)
and [reader-condition repair](journal/724.697-scalar-reader-condition-verdicts.md)
remain dated branch evidence. The adoption's new native gate has 14,614
checks (14,592 passing, 22 skips); fresh C++ acceptance has 160 fixtures
and 246 generated executions. That campaign used its own integration
history, not main's independent spec database.

**A redirect is taken as meant (DD122, 2026-12-16).** DG set out the
principle the pipe-read rule serves: the script author is not hostile, so a
redirect, `/dev/stdin` included, is taken as intentional. Of the two options
I put to him, he chose R2. Every forked stage after the first must still
read its pipe, but a read beneath a redirect of fd 0 reads what the redirect
names. SB4078 keeps only a redirect of fd 0 on the stage itself and, where
fd 0 is the pipe, a bare `exec`'s redirect of fd 0 or a `close 0`. SB4079
refuses a stage that never reads its stdin, or reads it only beneath such
redirects. The census and the taint walk now both follow DD#86's order for
a redirected command: its arguments, then each target beneath the
redirects before it, then the command beneath them all. Each had walked
the targets beneath none of them.
[The `/dev/stdin` read](tasks/bug-stdin-alias-read-evades-output-ownership.md)
re-closes as not a bug, and
[the slurp](tasks/bug-stdin-alias-slurp-evades-output-ownership.md) closes
by its option 4, which accepts the double judgment.
[Journal 723](journal/723-a-redirect-is-taken-as-meant.md) records the work
and lists the choices DG did not make, for his veto. It also corrects
[journal 721](journal/721-every-stage-reads-its-pipe.md), which gave
SB4078's breadth to DG: that was my reading, and his "use the strict
interpretation" answered my question about a reader loop in the parent,
which became SB4077's reach on every descriptor. Still open:
- [non-fd-0 redirects](tasks/q-non-fd0-redirects-in-pipe-fed-code.md)'
  Q4, SB4077's advice for a lockstep read;
- [q-pipe-stage](tasks/q-pipe-stage-never-writes-or-reads.md)'s right
  half, which journal 721 reads as settled, awaiting DG's veto. Its note
  records a stage whose only read never runs: it compiles, and its
  producer's SIGPIPE becomes a race, exiting 141 in 997 of 1,000 runs;
- [redirect timing](tasks/q-stage-capture-redirect-order.md), which gains
  a gate: until it lands, a stage's argument reads are taken both ways, and
  pread.71's SB5100 over-refuses;
- [execute without fixtures](tasks/sash-trace-execute-runs-without-spec-fixtures.md)
  (P3), which FLAGs four options.

**The peel family is fixed (2026-12-15).** DG asked me to "tackle the peel
bug, make such use of the WIP code as seems worthwhile", and
[the task](tasks/bug-peel-family-classifiers.md) is closed. A classifier
that matched a statement's or a capture producer's kind now looks through
`-`, `!` or a redirect as its question requires. One loop,
`Statement::peel_wrappers`, serves three views: `Value` (what a capture
binds), `Predicate` (the call a condition tests) and `Stage` (what a stage
or producer runs). The private peels are gone, and validate and type_check
share one predicate traversal; type_check's own copy had let
`if f >/dev/null` on an `-> int` function escape SB4030. The design and
most of the moves are session 80958ae7's patch, which I ported onto DD139;
branch `peel-wip-80958ae7` still holds it. Three pre-existing bugs gained
tasks:
[`- wait` deciding a condition](tasks/bug-suppressed-wait-condition-reads-stale-test.md)
(P2; the backends disagree),
[SB5073's position wording](tasks/bug-sb5073-misdescribes-position.md) and
[a doubled `slice` report](tasks/bug-suppressed-slice-condition-reports-twice.md)
(both P3). sash-trace's harvest now clears its corpus first.
[Journal 720](journal/720-one-peel-three-views.md) records the work and
lists the choices DG did not make, for his veto.

**The DD139 branch is on main (2026-12-14).** DG had main fast-forwarded
from `755ab7be` to `safebash-tmp` at `457da06f`. The merge brings in DD139,
the site-based SB5100 and DD128 rule 9 (the three entries below). The gate
then passed in main's own worktree, with its predicted counts
([journal 719](journal/719-disposal-before-overwrite.md)).

**A write over an undisposed acquisition is refused (DD128 rule 9,
2026-12-14).** DG ruled on 2026-12-09 that there is no valid use for
overwriting a tainted value outside a caught attest's failure branch. On
2026-12-14 he ruled that appends count and that a pipeline's failure edge is
capture-consistent. SB5114 now refuses any write over a successful
acquisition that nothing has disposed of. Resolution, a forced read or `len`
count, or the acquisition's own failure disposes of it; disposal alone
resolves nothing.
[Journal 719](journal/719-disposal-before-overwrite.md) records the rewrites,
23 reversion stubs and the probes, and
[the task](tasks/refuse-overwrite-of-unresolved-taint.md) is closed. Eight
spec fixtures and the tour's checker are newly refused; each was rewritten,
and the specs keep their ids. Two permissive residuals and a
gap I could not demonstrate went to a P3
[follow-up](tasks/rule9-disposal-precision-followups.md). The runtime reads
a scalar redirect target before the arguments' captures, against DG's
ruling; [redirect timing](tasks/q-stage-capture-redirect-order.md) holds the
evidence.

**A function's output is attested where it is acquired (DD127,
2026-12-14).** DG ruled that SB5100 exists so that one producer's output is
never judged by differing attests, and that the single-call exception never
let a function break taint adjacency inside itself. A function is now shared
only when its own output reaches two or more acquisition sites (captures or
fed readers), counted structurally through wrappers and pipelines, however
often it is called. Own taint never leaves its body through a global or a
slot: that is SB5067 for every function.
[Journal 718](journal/718-counting-where-output-lands.md) records the census,
the spec conversions and the controls, and
[single-use escape](tasks/bug-single-use-taint-escape.md) is closed. The
site-based count opened one apparent regression,
[reading stdin through `/dev/stdin`](tasks/bug-stdin-alias-read-evades-output-ownership.md),
re-closed as not a bug (journal 723, above). Three
pre-existing bugs gained tasks:
[a discarded call loses an attested global](tasks/bug-discarded-call-loses-attested-global.md)
(P1, native),
[an int value call leaks into `$?`](tasks/bug-int-value-call-leaks-into-status.md)
and [SB5067's advice omits the failed path](tasks/diag-sb5067-advice-omits-failed-path.md).

**Captures hold one producer, and the compiler enforces it (DD139,
2026-12-14).** DG redesigned `$( … )` as a string assignment from one
producer, not a subshell or scope: a function call, an external command or
pipeline, one value builtin, `$(<FILE)`, or `$(exec f)`, which runs one call
in a forked child. [Enforcement](tasks/enforce-capture-single-producer.md)
landed in [journal 716](journal/716-one-producer-enforced.md) by DG's option
B, and is committed as `ca69511c`. Structural validation refuses every other
shape with a located SB5113 that names the repair. One conversion then
narrows each capture to its producer, the anonymous-body machinery is
deleted, and `--emit-ir` became version 10 (11 since journal 725). The
spec migration respelled 47 specs, retired 106 and added 40; two reversion
controls each turned exactly the 75 predicted ids red.
[SB5050's capture-write gap](tasks/bug-sb5050-capture-writes.md) closed by
construction (cap.76). [`$(exec f)`](tasks/capture-exec-fork.md) landed in
journal 725: it forks, and only the text and the status come back. The
converter's [hoisting](tasks/convert-capture-hoisting.md) waited on it and
coordinates with the `sash-convert-713` batch. DG's rulings on
DD139's FLAGs (F1-F5) stand as
[journal 714](journal/714-captures-hold-one-producer.md) records them. A
`$(keys k)` or `$(argv)` nested in a producer's operand still ICEs, now at
the capture-producer guard; the
[splat-check task](tasks/bug-splat-check-skips-capture-bodies.md) owns it. A
P4 [docs task](tasks/docs-dd-examples-bare-lookups.md) records DD examples
that still spell bare lookups.

**The `return` operand P1 is fixed (2026-12-12).** DG directed
[the remaining repair](tasks/bug-return-status-string-operand.md).
DD89's explicit-conversion rule now covers string return dispositions;
already-integer operands and legal external producers remain unchanged.
Oversized decimal words get SB4030 rather than command lookup, and both
backends share the checked-literal backstop.
[Journal 712](journal/712-return-is-an-integer-sink.md) records acceptance.
The arithmetic `strlen` and scalar-subscript P1s remain closed
([711](journal/711-length-is-a-read.md),
[710](journal/710-cells-inside-arithmetic-tests.md)), and the peel-family
classifiers are fixed ([720](journal/720-one-peel-three-views.md)); broader
`direct_exprs` cleanup and the remaining chain stay open.

**Backlog handoff.** Of 652 tasks, 492 are done and 160 open: 70 bugs,
26 compiler, 25 questions, 11 cleanup, 11 tooling, 7 component, 6 audit and
4 docs. 63 open tasks await DG's ruling: the 25 questions and 38 other
FLAGs. [Journal 709](journal/709-backlog-grooming.md) records the grooming;
[AGENTS.md](../AGENTS.md) holds the status/outcome/kind vocabulary. The lost
regex write-up is required by the
[specification task](tasks/specification-document.md), not yet restored.

**DG directed a fourteen-item backlog chain (2026-12-11).** It is worked in
order, each item with the full completion procedure:

1. P1 compiler correctness:
   [function names read as variables](tasks/bug-function-name-read-as-variable.md)
   (done, [journal 695](journal/695-function-names-every-binder-every-read.md)),
   [match-capture ICE](tasks/bug-match-out-array-capture-operand-ice.md)
   (done, [journal 696](journal/696-match-operands-that-capture.md)),
   [peel-family classifiers](tasks/bug-peel-family-classifiers.md)
   (done, [journal 720](journal/720-one-peel-three-views.md)) and
   [`return` status operands](tasks/bug-return-status-string-operand.md)
   (done, [journal 712](journal/712-return-is-an-integer-sink.md)).
2. Taint enforcement:
   [single-use escape](tasks/bug-single-use-taint-escape.md)
   (done, [journal 718](journal/718-counting-where-output-lands.md)),
   [unresolved-taint overwrite](tasks/refuse-overwrite-of-unresolved-taint.md)
   (done, [journal 719](journal/719-disposal-before-overwrite.md)),
   [uniform caught attest](tasks/uniform-caught-attest-prompt-exit.md) and the
   [DD24 use-site audit](tasks/audit-dd24-use-site-list.md).
3. [Splat checks in capture bodies](tasks/bug-splat-check-skips-capture-bodies.md),
   which DD139 moves to producer operands.
4. Silent wrong data:
   [sparse map conversion](tasks/bug-map-from-sparse-array.md),
   [map-literal drops](tasks/bug-map-literal-drops-elements.md),
   [`wait` pid truncation](tasks/bug-wait-pid-selector-truncation.md),
   [`readline` error as EOF](tasks/bug-readline-error-reported-as-eof.md) and
   [hoisting order](tasks/q-capture-hoisting-order.md).

The match-capture work found two pre-existing bugs. Under the bug policy they
came next, before the peel-family classifiers:
[top-level loops reset an auto-declared fill target](tasks/bug-loop-autodeclared-fill-target-resets.md)
(done, [journal 697](journal/697-global-fill-targets-append.md)) and
[SB5055 is not enforced in function bodies](tasks/bug-sb5055-not-enforced-in-function-bodies.md)
(done, [journal 698](journal/698-sb5055-in-every-scope.md)).
Journal 697 met a third:
[`len` rejects a collection declared inside an anonymous capture](tasks/bug-len-capture-local-binding.md)
(SB5039; superseded by DD139). Journal 698 found five bugs, which come first:
[expansions after whitespace in a string stay unconverted](tasks/bug-convert-whitespace-folded-expansions.md)
(done, [journal 699](journal/699-blanks-the-grammar-folds.md)),
[a function's fill does not introduce its global](tasks/bug-function-fill-does-not-introduce-global.md),
which waits on DG's
[function-body judging question](tasks/q-sb5055-function-body-judging.md),
[a converted loop redeclaration resets](tasks/bug-convert-loop-redeclaration-resets.md),
[converted capture writes persist](tasks/bug-convert-capture-writes-persist.md)
and [a converted `cd`, `exit` or `exec` redirection in a substitution acts on the whole program](tasks/bug-convert-subshell-process-state-escapes.md).
Journal 699 fixed two more converter bugs on the way
([bracket splats in a list](tasks/bug-convert-bracket-splat-multiword.md),
[`$[ … ]` arithmetic](tasks/bug-convert-dollar-bracket-arithmetic.md))
and found three that come before the rest of 698's:
[a named splat beside other words in a for-in header compiles](tasks/bug-named-splat-not-sole-for-source.md)
(done, [journal 700](journal/700-the-splat-sb5027-did-not-count.md)),
[a converted CHECK, MANUAL or hoisted line can land inside a string](tasks/bug-convert-prefix-line-misplaced.md)
(paused at journal 701)
and [a converted `$PWD` reads the startup environment](tasks/bug-convert-pwd-reads-startup-environment.md),
which waits on DG's choice of target. It also asks whether sash should
[reject `$[`](tasks/q-dollar-bracket-literal.md) (P3).
Probing the prefix-line task found two compiler bugs, fixed first:
[SB5068 and SB5079 miss a capture's own scalars](tasks/bug-scalar-subscript-capture-scope.md)
and [SB5070 skips capture bodies](tasks/bug-collection-splat-operand-capture-body.md)
(both done, [journal 701](journal/701-what-a-capture-owns.md)). Journal 701
found that [SB5061 misdescribes declarations](tasks/bug-sb5061-misdescribes-declarations.md)
and asks DG about
[placeholder names in diagnostics](tasks/q-diagnostic-placeholder-names.md).
[Journal 702](journal/702-the-whole-value.md) fixed SB5061 for every source
but an int array, and four bugs found on the way (all done):
[whole assignments to fill targets](tasks/bug-fill-target-whole-assignment.md),
[scalar expansions classed as splats](tasks/bug-init-shape-scalar-expansions.md),
[SB5064 and a fill target's literal](tasks/bug-sb5064-misses-collection-literal-on-fill-target.md)
and [handler bodies skipping parse rejections](tasks/bug-handler-bodies-skip-parse-rejections.md).
It found that
[an int splat cannot fill an int literal](tasks/bug-int-splat-into-int-collection-literal.md),
which SB5061 advised. [Journal 703](journal/703-the-cells-as-they-are.md)
fixed it, closing the SB5061 task, and fixed
[a named splat as a map literal's pair value](tasks/bug-map-literal-pair-value-splat.md)
(P1), found on the way (both done). It asks DG three
[collection-splat conversion questions](tasks/q-collection-splat-conversions.md)
(P3).
[Journal 704](journal/704-declared-then-filled.md) fixed
[SB4064 misdescribing a keys splat](tasks/bug-sb4064-misdescribes-keys-splat.md)
(done). [Journal 705](journal/705-asking-what-the-name-is.md) fixed
[the keys advice for an operand that names no map](tasks/bug-keys-advice-on-non-map-operand.md)
(done), and the positions where a top-level slot or `args`, or a
collection read as a scalar or a number, went unjudged. It found that
[arithmetic `(strlen $t)` skips taint](tasks/bug-arith-strlen-operand-skips-taint.md)
(P1, now fixed in [journal 711](journal/711-length-is-a-read.md)), that
[an attest binder may shadow a visible name](tasks/bug-attest-binder-shadows-visible-name.md)
(P2), and that
[SB5062's `len` and `join` advice quotes a non-collection](tasks/bug-builtin-advice-quotes-non-collection.md)
(P3). It asks DG whether `f =args` should be legal, and files a P4
[hardening task](tasks/tie-sexpr-operand-predicate-to-lowering.md).
DD139 closed the SB5039 item, so capture writes no longer gate it. DG's
[implicit function globals](tasks/q-converter-implicit-function-globals.md)
question is also open. A P3
[wording task](tasks/diag-introduced-nowhere-in-another-scope.md) joins the
backlog.

**The `sash-expand` assignment loader is adopted on `main`.** DG directed
merging the finished `sash-expand` branch at `16ded9a7`. Its journals land
renumbered as [706](journal/706-sash-expand-assignment-loader.md) and
[707](journal/707-sash-expand-newline-framing.md);
[journal 708](journal/708-sash-expand-adoption.md) records the merge and
main's gate.

**Earlier adoption boundary (2026-12-10).** Shared JSON IR and native tracing
were adopted on main; C++ was then kept separate. The whole-branch adoption
above supersedes that boundary, not the historical evidence below.
DG authorized the changes outside `sash-cpp/` from
`cpp-current-main-integration` at `7049ad4b`. The single-parent adoption
does not claim the omitted C++ history was merged.
[Journal 694](journal/694-main-ir-and-trace-adoption.md) records the scope,
coupled harness repairs and fresh main acceptance.

[JSON13](../docs/IR.md) now supplies the source-shaped tree, canonical
identities/types/operations and retained source facts on main. Shared source
preparation owns names, const/scratch facts, contextual ERR imports, globals,
descriptors and resolved command dependencies/exec targets. Native lowering
consumes those facts rather than reconstructing them. Export reaches the
shared SSA taint backstop and records bypasses explicitly. Native binaries
have embedded no IR since 2026-12-23
([DD109](decisions/DD109-artifacts-on-every-compile.md)); `--emit-ir`
recreates it from the extracted source. Existing upstream native-dependent
checks remain; a native-free producer and duplicate consumer validity analysis
are not required. Portable signal plans are still unavailable.

[DD138](decisions/DD138-trace-runtime-and-nb.md) replaces the old branch/loop
trace with the native debug runtime and `NB` notes.
[`sash-trace-augment`](../sash-trace/README.md) is an independent serialized-IR
consumer. Its corpus works without `sash-cpp/`; required tour inputs still
fail loudly when missing. Since [journal 734](journal/734-the-note-survives.md),
exported IR carries a hand-written note (IR13) and the augmentor keeps it;
the C++ consumer refuses one. Binaries embed no IR (DD109).

The [ARM trace-staging owner](tasks/trace-runtime-qemu-staging.md) is complete:
explicit ordinary/trace archive pairs, checked guest-local read-only inputs
and genuine omitted-option default selection. Fresh focused x86-to-ARM and
ARM-hosted execution extend the historical matrix, not replace it.
`nb.13` now respects DD138's existing cross-process ordering freedom without
weakening exact record/reap/status assertions.

That earlier adoption preserved all 133 experiment records byte-for-byte
from `7049ad4b`, with consolidation postponed. This adoption now moves the
expanded record set into `notes/`, preserving branch-relative baselines and
measurements rather than treating them as current acceptance. The in-tree
[C++ capability manifest](../sash-cpp/transpiler/README.md) and
[roadmap](tasks/cpp-current-main-roadmap.md) own current limitations; the
[archived status](journal/724.108-cpp-status-before-adoption.md) preserves the
pre-adoption handoff. The
[readable-oracle rehabilitation](tasks/cpp-readable-oracle-output.md)
is complete on the integration branch; language expansion, generated signals
and ERR attempts retain separate unfinished owners. Shared support, source
names, direct expressions, structured control flow and simple reader headers
had branch acceptance on actual generated programs.
The [before-and-after sample](journal/724.100-readable-cpp-before-and-after.md)
shows all four implementation rehabs;
[journal 724.101](journal/724.101-readable-output-acceptance.md) closes that
review under the then-current JSON9 contract. Its evidence is historical;
the JSON10 adoption gate remains pending.

Native [single-use taint escape](tasks/bug-single-use-taint-escape.md) and
[unresolved-taint overwrite](tasks/refuse-overwrite-of-unresolved-taint.md)
are closed by journals [718](journal/718-counting-where-output-lands.md) and
[719](journal/719-disposal-before-overwrite.md).
[Uniform caught-attest/prompt EXIT](tasks/uniform-caught-attest-prompt-exit.md)
remains open. DG's immediate failure-action unit is settled, not implemented:
the caught attest plus its immediate call-free fail, uncaught fallback attest
or legal clean whole-subject replacement is dispatch-free; later recovery is
interruptible. [Word order](tasks/q-capture-hoisting-order.md),
[redirect timing](tasks/q-stage-capture-redirect-order.md),
[sparse map conversion](tasks/bug-map-from-sparse-array.md),
[empty-key literal loss](tasks/bug-map-literal-drops-elements.md) and
[literal-argument regex certification](tasks/regex-literal-argument-validation.md)
likewise retain their existing owners.

**Previous main adoption (2026-12-01).** DG requested adoption on
2026-12-01. The unattended batch, complete Linux ARM matrix and cstring
changes were fast-forwarded together through `da7edfa2`; all three feature
branches are retained.

**Named NUL and fixed-width cstring escapes are implemented.**
DG's `\@` denotes one NUL byte, in `$'\@'` or `$\@`. Short forms such as
`$\n` consume exactly one named designator in ordinary words and double
quotes. Numeric escapes still require `$'…'`; invalid shorthand gets SB4063.
Both forms share the existing decoder and preserve counted-string/NUL guards.

[DD115](decisions/DD115-ansi-c-escape-set.md) and
[DD64](decisions/DD64-no-shell-backslash.md) record the complete contract.
The converter preserves Bash's former literal spellings, including literal
dollars before line continuations. A separate pre-existing
[continued-variable conversion gap](tasks/bug-convert-line-continued-dollar-expansions.md)
is backlogged. [Journal 693](journal/693-cstring-short-escapes.md) records
the original-binary controls, four independent reversions and accepted
13636-check gate: 13623 passing and the same 13 existing C skips.

## Recent work

**The complete x86_64/AArch64 Linux compiler-host/target matrix is delivered
on `main`.**
The [P1 coordinator](tasks/cross-compile-and-setjmp-on-mac.md) and
[compiler-host owner](tasks/aarch64-compiler-host-matrix.md) are complete.
`--target=aarch64|x86_64` defaults to the compiler host; cross builds require
explicit `--runtime-lib=FILE` and `--linker=PROGRAM`. These are native-only
options. `--sysroot` still selects the external-command resolution root,
not a C SDK or output ISA.

All four combinations have full native/C acceptance: ordinary x86_64,
x86_64-to-AArch64 under QEMU, native ARM hardware compiling for itself,
and native ARM hardware cross-compiling for x86_64 execution. Each records
13603 checks: 13590 passing and the same 13 existing C skips, with no failures.
The ARM compiler's 240/27/20 Rust tests and component gates pass.
Compiler-local CLI checks remain in the compiler kernel, distinct from
target-runtime checks and IPC fixtures.

DG directed the remaining runs to `rerd` and stopped nonessential QEMU.
The native ARM sweep takes 4m10s (6m44s including cold build/unit/gate);
the reverse sweep takes 20m46s (20m57s overall), with 96 complete cohorts
and 17600 acknowledged ARM compiler requests. All 183 measured source/lock
entries, tools, exact IDs/statuses, history isolation and shutdown are verified.
The working VM checkout/tools remain available; QEMU is stopped.
The interrupted emulated run's 81 cohorts are preserved, not accepted as a
full sweep. Private SSH transport supplied the final execution evidence;
it is not a shipped interface.

[Journal 692](journal/692-aarch64-compiler-host-matrix.md) records the complete
matrix, archived evidence from both endpoints and the first-direction
harness-snapshot qualification. The public QEMU adapter supports all three
placements with actual controls/focused cohorts; only its first-direction
full sweep is claimed. Independent compiler/program deadlines and fixture
repairs retain the original runtime limits and assertions.
[Journals 686-691](journal/686-aarch64-first-cross-compilation-roadmap.md)
record the roadmap, interface, QEMU readiness, runtime/jump support, native
driver and first target gate. [Yocto integration](tasks/yocto-cross-compilation-integration.md)
is unblocked, since both of its prerequisites are delivered. It, lockfile
enforcement, C-oracle link policy and fresh coverage remain separate.

DG's twenty-item unattended backlog batch is on `main`.
Nineteen selected owners are complete: duplicate definitions,
integer-call redefinitions, function names, declaration/loop-binder names
and keyword documentation. SB5109 rejects repeats before name-keyed
analysis; malformed names receive located SB4014. Converter naming hints
preserve identities. [Journal 681](journal/681-unattended-naming-guards.md)
records that first cohort. Next-line brace clauses and required `for`
lists are now implemented too, including omitted-list Bash conversion.
[Journal 682](journal/682-unattended-clause-and-loop-syntax.md) records
the gate and independent boundary/converter regression proofs.
Four converter owners are now complete too: option-flags MANUAL annotations,
current empty-splat guidance, conditional capture-operand CHECK hints and
one-digit positional suffix conversion.
[Journal 683](journal/683-unattended-converter-boundaries.md) records that
cohort. Seven diagnostic/C-literal owners now pass their before/reversion
controls and full gate: redirect advice, attest near-miss diagnostics,
substring spelling, status-unavailability reasons, negative-index advice,
exec-target classification and signed C minimum literals.
[Journal 684](journal/684-unattended-diagnostics-and-c-literals.md) records
the evidence. The SB5041 wording owner is deferred because its current
forward-call rejection contradicts DD81/DD86 hoisting; a wording-only
change would hide the larger resolution defect. The complexity-index
availability guard is implemented too: staged compiler paths require the
index unless explicitly bypassed, including empty additions, deletions and
renames. [Journal 685](journal/685-unattended-required-complexity-index.md)
records the actual-hook controls and final gate. All twenty selected owners
are accounted for: nineteen completed, one deferred. Checked-input snapshot
agreement remains separately queued.

Computed sources for `read SOURCE ARRAY` are repaired on main. Every source
uses shared value materialization before splitting, preserving once-only
evaluation, regex-result discard, taint, failure boundaries and redirect
timing. The [read-source owner](tasks/bug-read-source-capture-unlowered.md)
is complete; [journal 680](journal/680-computed-read-sources.md) records
the regression proof and full gate. Broader evaluation ordering and
negated-test capture buffering remain separately owned.

The [DD137 array-slice filler](decisions/DD137-array-slice.md) is accepted
and implemented on main following DG's 2026-11-28 adoption decision.
`slice SOURCE START [COUNT] DEST` selects present values in splat order,
preserves string/int type, and publishes an independent batch through the
existing accumulating/scratch rules. The tour now demonstrates sparse-array
snapshots and function-argument tails.
[Journal 679](journal/679-slice-tour-and-acceptance.md) records acceptance
and main landing; [journal 677](journal/677-provisional-array-slices.md)
retains the implementation evidence. The
[slice owner](tasks/research-array-slice.md) is complete.

`$(mkdtemp [DIR])` is also implemented on main: an ordinary checked
string selects the existing parent; omission retains `/tmp`. Relative parents
produce absolute paths without changing symlink/`..` interpretation.
[Journal 678](journal/678-mkdtemp-parent-directory.md) records delivery.

DG accepted the complete `err-attempt-trial` branch and directed its main
landing on 2026-11-26. [DD136 ERR-owned call attempts](decisions/DD136-err-call-attempts.md)
are no longer provisional. ERR-owned
`: void_helper` and caught status calls can abandon a recoverably failed
helper chain; ordinary suppression and terminal guards retain their limits.
Independent `_=` sinks replace colon's operand disposal. Named-predicate
capture conditions, failed-path taint/adjacency and fatal-fork cleanup are
included. The [trial owner](tasks/err-call-attempt-trial.md) and
[journal 664](journal/664-err-owned-call-attempts.md) record the scope and
evidence. [Journal 676](journal/676-accept-err-attempts.md) records acceptance
of all twelve branch commits and the main landing. The original trial
branch is retained; the integrated owner is complete.

DD101's symmetric `arg`/`getenv` contract is implemented in native and C.
Bare lookups require explicit presence handling or source discard; defaults
return only text, applying on absence but not present-empty input.
All four forms remain tainted. Converter hoists, incidental fixtures and
the tour are migrated. The [lookup owner](tasks/require-getenv-status-handling.md)
and B47's wrapped-lookup validation gap are complete;
[journal 663](journal/663-symmetric-input-lookups.md) records delivery.
Defaults now accept general string values, evaluated eagerly in source order
before the lookup, including when the supplied input wins. Ordinary type,
taint and failure checks remain; `:-`/`:?` are still literal-only.
[Journal 674](journal/674-general-lookup-defaults.md) records that extension
on main.
The broader suppression and file-read capture work remain separately owned.

The accepted DD131/DD132 selector, immutable-scratch, accumulating-filler and
validated-regex package is on main, including the append optimization and
expanded tour ([journal 661](journal/661-accept-glob-scratch-regex.md)).
The original `glob-scratch-trial` branch is retained.

[Converter migration](tasks/convert-glob-scratch-regex-migration.md) remains
open: unchanged sequential mapfile translations can silently retain old
entries, and names/proofs/result consumption need adaptation. Adoption
does not claim that repair or select its policy.
[Regex allocation/reuse](tasks/dd39-precompile-literal-regex.md) remains
separately owned. The
[Bash-compatible assignment loader](tasks/sash-expand-bash-assignment-loader.md)
is implemented on main ([journal 708](journal/708-sash-expand-adoption.md)).
[Runtime-key unset](tasks/runtime-indexed-unset.md) and the
[map-iteration deletion repair](tasks/bug-map-iteration-deletion-skip.md)
are implemented on main. DG selected snapshot-at-entry for
direct key loops; body value lookups remain live. Unset evaluates and
retains ordinary runtime keys before applying any deletion or clear.
[Journal 667](journal/667-snapshot-key-loops-runtime-unset.md) records
delivery and the updated DD75/DD80 contracts.

Existing string maps can now be replaced from string arrays, including
through direct and forwarded collection slots. Well-typed whole-collection
assignment updates the actual's contents without rebinding its identity.
Conversion publishes only a complete result: failure preserves an existing
map and leaves fresh construction empty. This is delivered on
main; [journal 668](journal/668-existing-map-and-slot-assignment.md)
records the implementation and the dependent converter/fixture repairs.
The independently frontend-covered
[SSA cell-write acquisition omission](tasks/ssa-taint-cell-write-acquisition.md)
remains separate P3 hardening.

Collection keys now use ordinary operand words in reads, assignments and
unset, including dollar/braced imports inside arithmetic. Bare arithmetic
cells retain arithmetic indices and admit wholly quoted map keys. Shared
key checking and lazy, once-only arithmetic lowering repair the associated
defects on main;
[journal 670](journal/670-operand-word-collection-keys.md) records delivery.
The [broader evaluation-order task](tasks/q-capture-hoisting-order.md)
remains open.

`cpath?` now validates conservative absolute-path spelling in ordinary
tests and scalar/collection attests on main. It checks
counted ASCII components without filesystem lookup or normalization;
it does not establish authorization or downstream interpreter safety.
[Journal 671](journal/671-conservative-path-predicate.md) records delivery.

Directly tested immutable scalars now have a bounded DD119 redirect
exemption on main: one proved read, optionally with literal
neighbors added at the redirect site. Lexically nested captures can use
the enclosing proof of that same binding. Copies, named helpers and cells
do not transfer it, and capture proofs do not escape to parents or siblings.
Taint and caught-read permissions remain independent.
[Journal 672](journal/672-direct-immutable-redirect-proofs.md) records the
original implementation; [journal 673](journal/673-lexical-capture-redirect-proofs.md)
records the capture-scope repair.

This is a current handoff,
not a second journal: keep the dated account in [journal/](journal/) and
delivery boundaries in the individual [task records](tasks/).

## Outline and tour

[Language-specification outline](../docs/SPEC-outline.md): one terse nested
list, treating still-pending DD rules as complete for this draft
only. Original snapshot `2ef86c2a` remains available; the pedagogically
reordered draft and accepted-policy updates are now committed on `spec-outline`.
[Journal 630](journal/630-language-specification-outline.md) records the outline;
[journal 631](journal/631-symmetric-input-lookups.md) records the lookup change.
This is not a shipped-language reference or a completed specification.

The [GitHub tour](../docs/tour/README.md) contains recorded output from all
75 programs in the authored [presenterm tour](../docs/tour/tour.md).
Run `mk -p 1 tour` to build and launch the presentation, or
`mk -p 1 tour-doc` to regenerate the checked-in GitHub edition.
`target/tour/check` checks the same snippets without publishing.
Lookup examples now distinguish presence from validation and explain
ordinary eager defaults; recorded converter output uses explicit presence
discard.
Three examples cover the accepted checked-disposal, void-attempt and
predicate-attempt rules, including partial output.
Keyboard/reload instructions are explicitly presenterm-only; intentional
failures have terse comments on the responsible lines. Its map counter uses
keyed `+=`; the new wholly quoted arithmetic map-cell syntax is not
demonstrated there.
The forced-read slide explains `:!` as a per-read taint override, not validation:
ordinary checks or a content-independent operation such as `strlen` can justify it.
PID/status examples use named intrinsics with their punctuation aliases noted;
familiar function positionals are paired with the canonical `args` forms.
Attest examples lead with `p?`/`g?`, with a compound predicate for optional
printable input. The expanded glob section demonstrates explicit selectors,
pattern lists, dotfiles, ordering, duplicates, list sugar and failure handling.
NUL-only `read` gathers and copies actual filenames containing spaces and
newlines from `find -print0`. Scratch is introduced beside the glob loaders:
ordinary targets gather batches, whereas scratch supplies only the current
directory's result. A separate second construction site is rejected.
The numeric import counts bad records without inventing fallback values.
Regex examples cover
whole-subject anchors guarded with `! 0?` against NUL truncation, `r?`,
immutable runtime-pattern proofs, fresh captures,
`rglob` and text-plus-Boolean results before the convenience spellings.
The selector/scratch/regex features are accepted on main; the converter-review
caveat remains explicit.
[Journal 656](journal/656-tour-globs-scratch-regex.md) records the expansion.
[Journal 657](journal/657-motivated-read-and-scratch.md) records the
NUL filename and numeric-import examples.
[Journal 658](journal/658-scratch-starts-with-the-loader.md) replaces the
rollout analogy with the bulk-loader contrast.
[Journal 659](journal/659-regex-tour-nul-guard.md) pairs the regex NUL
limitation with its guard and the combined-attest guidance.

## Just completed

- **Every path is bytes, and one grammar.** Under DG's ruling, every tool
  takes a path as bytes. Reading PATH as bytes fixes a bug: one PATH
  directory whose name was not UTF-8 made every external command SB5011.
  The Rust helpers follow `sash`'s grammar, and `sash-getopt` follows it
  within getopt(1)'s interface. DD133 rule 5 documents the closed stdin,
  both questions are closed as decided, and the clone is deleted without a
  bundle. The choices made without DG are listed for his veto, with three
  questions. [Journal 738](journal/738-bytes-and-one-grammar.md) records
  it.
- **Every argument means what it says.** Under DG's ruling, `sash` parses
  one table-driven grammar: it refuses what it used to ignore, honours `-o`
  in every mode and refuses an output that is one of its inputs. Seven bugs
  are fixed, four of them panics, and DD133 is implemented. The helpers and
  the QEMU bridge follow. The dd56 branch is deleted, and the entry answers
  the clone question. The choices made without DG are listed for his veto,
  with three questions. [Journal 737](journal/737-least-surprise.md)
  records it.
- **A second output mode is refused.** Under DG's ruling, two output
  modes, or one twice, are a driver error, and so is every other input the
  CLI used to drop. C++ trace support is a backlog task whose scope is
  open. The failed C++ build cohort, four worktrees and two merged
  branches are deleted, and the entry explains what "superseded" meant for
  the dd56 branch. The choices made without DG are listed for his veto,
  with four questions. [Journal 736](journal/736-one-of-each.md) records
  it.
- **`--manifest` admits notes; the sections are data.** Under DG's ruling,
  `--manifest` checks a program with notes as `--trace` does and prints its
  manifest, and one helper keeps the output and the admission in step. The
  three embedded sections are now `SHT_PROGBITS`, which readelf reads
  without complaint. Build provenance and combined terminal modes become
  question tasks. The choices made without DG are listed for his veto.
  [Journal 735](journal/735-data-not-notes.md) records it.
- **A hand-written note survives export.** Under DG's ruling, IR version
  13 carries an `NB` note as the builtin `nb`. `--emit-ir` holds a program
  with notes to the `--trace` rules, sash-trace prints the note and checks
  that its records survive, and the C++ consumer refuses it. The consumer
  suite's `unknown-signature` case, broken by SB5116 since journal 730, is
  rebuilt as an IR mutation. The choices made without DG are listed for
  his veto, with a FLAG on C++ trace support.
  [Journal 734](journal/734-the-note-survives.md) records it.
- **DG's rulings recorded.** DG answered ten waiting items on 2026-12-23,
  and each is recorded where it applies. The NB wire form is wanted;
  journal 734 lands it. DD58's `(f a -5)` and its narrowing are accepted.
  The false SB4072 is deferred. The converter recommendations are
  accepted, with implementation deferred. Journal 729's three changes,
  journal 731's choices and the cpp-spec-mode reading are confirmed.
  AGENTS.md needed no fix: the stale copy three journals reported was this
  session's own, loaded from an older checkout, and AGENTS.md gains
  procedure instead. Seventeen concluded branches are deleted (16 local,
  16 on origin); three are kept as questions.
  [Journal 733](journal/733-the-stale-copy-was-mine.md) records it.
- **sash-trace's execute gets a private /tmp.** At DG's direction,
  `execute.py` runs its whole campaign in new user and mount namespaces,
  with an empty tmpfs mounted noatime on /tmp. The 38 directories each
  campaign leaves there go with it, and the 152 already leaked are
  removed. Without unprivileged user namespaces `execute` exits 2. The
  figures are unchanged, and `cli-test` gains an isolation probe. A first
  version bound a directory in the checkout instead, where this Copilot CLI
  session's file watcher read every new directory and made `-N /tmp`
  depend on timing. [Journal 732](journal/732-a-private-tmp-for-execute.md)
  records it.
- **The IR leaves the binary.** At DG's direction, native binaries embed
  only `.sash_source`, `.sash_manifest` and a new `.sash_artifacts` index;
  `check.sb`'s binary drops from 1,734,536 to 128,552 bytes. `--extract
  BIN ir` is refused with the `--emit-ir` recipe, and `--emit-ir`'s output
  is byte-identical on the 156 of 163 corpus programs both compilers
  accept. Removing the note-free preparation fixed the trace bug journal
  730 found. 109.13-109.15 in both modes and native nb.23-nb.25 pin the
  work; jir.9 and 109.2 in both modes and native nb.22 retired.
  [Journal 731](journal/731-the-ir-leaves-the-binary.md) records it.
- **Every function is called.** DD86 rule 6 now refuses a function that no
  chain of call sites reaches from the top level, EXIT or ERR: SB5116, one
  error at each such `fn`, naming its unreached callers or its self-call.
  It runs after every other check but SB5050. Exported IR now gives every
  parameter a type and every function a signature. 86.87-86.95 in both
  modes and native nb.21 pin the work (nb.22 retired with journal 731);
  the specs and the sash-trace CLI fixture that defined an uncalled
  function now assert SB5116 or call it. It found that the note-free
  preparation could refuse a valid `--trace` program; journal 731 closed
  that bug. [Journal 730](journal/730-every-function-is-called.md)
  records it.
- **A write has no value.** Parentheses no longer give a write a result:
  `(( (a=1) ))` is the assignment `(( a=1 ))`, with status 0, and the
  rules for an assignment statement apply to it, so `(( (a=1) )) &` is
  SB4024. A write used as another calculation's operand, in a `(( … ))`
  statement or an attest predicate, is SB4020 "mutation of X cannot supply
  a value — perform it as its own `(( … ))` statement". In a condition it
  is one SB5007. That meets `q-arith-test-statement-status` gate 3, closes
  the SB4020 advice bug and turns three ICEs into SB4020. The transform's
  hoist, which ran such a write before the test that held it, is deleted.
  IR v12 also stops producing `arith_compound_assign`, and sash-cpp and
  sash-trace drop it. 21 new ids per mode (31.178-31.195, cov.377-cov.379)
  pin the work, and 13 per mode retire with the behaviour they asserted.
  Two reversion stubs and a negative control back them.
  [Journal 729](journal/729-a-write-has-no-value.md) records it.
- **The first word decides.** DD58 rule 9 is implemented: a parenthesized
  arithmetic group that starts with the name of a function the program
  defines, or a name the compiler owns, is a call whatever follows, and
  each argument is one value. `(add 3 -4)` passes -4, and `(add 3 - 4)`
  and `(add i-1 2)` are SB4020. The parser runs twice, so a call may
  precede its definition. 20 new ids per mode (sx.71-sx.90) pin the work;
  sx.27's contract flipped in place, and four specs were respelled. It
  found the two hoisting bugs that journal 729 fixes.
  [Journal 728](journal/728-the-first-word-decides.md) records it.
- **The calls decide a parameter's type.** DD141 is implemented on branch
  `dd141-named-parameters`. `fn add(x, y)` and `add(int x, str y) {` bind
  leading actuals to immutable, private parameters; `args` holds the rest.
  Unannotated types come from the calls, and literals alone decide nothing.
  An int travels as an int through binding and self-tail calls.
  SB4080 refuses a malformed list and SB5115 a `$N` or `$#` in a named
  function; existing binder, arity, taint and type codes cover the rest.
  `--emit-ir` is version 12, with parameter nodes and facts. sash-trace
  prints the lists, and the C++ consumer refuses them before fact
  validation. 65 new ids per mode (`141.1`-`141.65`) and `jir.22` pin the
  work. SB5087's advice no longer names the retired `: @args`, and `tl.6`'s
  SIGPIPE race is fixed. [Journal 727](journal/727-the-calls-decide.md)
  records it.
- **An argument is read as a string.** `$N` in arithmetic is SB4030 unless
  it carries a disposition, with advice for the index form. Rejected names
  (`RANDOM`, `SECONDS`, `$0`, environment variables) are refused in every
  read position. Unresolvable `len` operands, `strlen` arity in `(( ))` and
  malformed sexpr operands report diagnostics instead of ICEs or SB4020,
  and SB4038 names the replacement for each `${#…}` spelling. One walk
  serves SB5024 and SB5045; the drifted copies had let a top-level
  `${m[$1]:?}` or `$(<$1)` reach codegen. A `$(<…)` path inside an assigned
  value is a taint escape in the SSA backstop. 47 specs migrate from `$N`
  to `${N:?}`. The converter emits that disposition and fixes older defects
  the same corpus exposed. 109 new ids per mode and 26 converter ids pin
  the work. Four new tasks record what was found but not fixed.
  [Journal 726](journal/726-an-argument-is-a-string.md) records it.
- **`$(exec f)` isolates a call.** DD139 rule 6 is implemented in native,
  C and `--emit-ir`, which is now version 11 with an `isolated_captures`
  fact. A forked child evaluates the operands and runs `f`; only the text
  and the status come back, and the status behaves as an external
  command's. `exec PROGRAM` in the child replaces only the child (F2), and
  an integer `f` is SB4030 with the `fn out { - f }` advice (F3). Two
  capture bugs found on the way are fixed: a forked child kept the capture
  frames it inherited, and a background job in a buffered capture lost its
  output. 23 new ids (cap.77-99), seven reversion stubs and a negative
  control pin the work. The child does not wait for its jobs; that choice
  is listed for DG's veto. A background job that holds copies of
  descriptors it displaced or never uses, delaying a reader's end of file,
  is a new P2 [bug task](tasks/bug-job-redirect-holds-displaced-descriptor.md)
  with a FLAG for DG. The C++ consumer refuses `isolated_captures`, and
  sash-trace reads IR11.
  [Journal 725](journal/725-the-call-that-runs-apart.md) records it.
- **Loop binders take their element type.** DD134 is implemented:
  `for v in @a` over an int collection binds integers in both backends,
  through slots too, and a mismatched existing binder is SB4030. 14 new ids
  per mode (134.1-134.14), a negative control and a reversion stub pin it.
  The C++ consumer needed no change. The tour's "Passing collections" now
  uses `(( sum += v ))`. Journal 725 records it.

- **A redirect is taken as meant.** At DG's choice of R2, a read beneath a
  redirect of fd 0 reads what the redirect names, `/dev/stdin` included, so
  SB4079 refuses a later stage that reads its stdin only beneath one, or
  never. SB4078 keeps only an fd-0 redirect on such a stage itself, and a
  bare `exec`'s or a `close 0` where fd 0 is the pipe. The census and the
  taint walk now walk each redirect target beneath the redirects before it,
  as DD#86 orders. 36 new ids per mode pin the work (pread.47-82), 11 of
  them successors that run retired specs' programs byte for byte.
  outown.25 is restored, and 14 ids per mode retire. Six R2 stubs, three
  taint stubs and a negative control (31 pipe_functions specs and
  outown.25 red on base, in both backends) pin its parts. A stage whose
  only read never runs still compiles, and its producer's SIGPIPE is a
  race; that is listed for DG's veto.
  [Journal 723](journal/723-a-redirect-is-taken-as-meant.md) records it.
- **SB5009 advises spellings that compile.** Found while verifying a demo
  outline against the tour: to split a value, SB5009 still offered
  `read -a arr`, which SB5057 refuses, although DD28 had struck it. It now
  names `if matchall $VALUE '[^ ]+' ARRAY { … }` or `read $VALUE ARRAY`,
  with uppercase placeholders throughout. fs.16 pins the message and fs.17
  runs both spellings. DD28's rule 2 and replacements paragraph now match,
  and the tour's exercise comment no longer gives `read` a bare-name source.
  [Journal 722](journal/722-the-advice-that-named-a-retired-flag.md) records it.
- **Every stage reads its pipe.** At DG's ruling, SB4078 refuses a
  displaced pipe, SB4079 an unread one, and SB4077 a redirected reader in a
  final loop. The `/dev/stdin` regression and a false SB4073 under `!` are
  closed, and a value split no longer counts as a reader. 55 new ids per
  mode pin the work, six of them successors that run retired specs'
  programs, and five specs were rewritten. Six reversion stubs and a
  negative control (43 of the first 54 red on base, in both backends) pin
  its parts, and sash-trace round-trips the 16 new and rewritten programs
  that export. After the commit, a full-text probe found a split before the
  last stage advised to use `read ARRAY` there, which is refused too;
  pread.46 pins the fix.
  [Journal 721](journal/721-every-stage-reads-its-pipe.md) records it.
- **The peel family is fixed.** At DG's direction, one wrapper peel with
  three views replaces the classifiers' private peels, so a form under `-`,
  `!` or a redirect no longer skips its check, draws another form's
  diagnostic or reaches an ICE. One predicate traversal replaces validate's
  and type_check's copies. The design and most of the moves are session
  80958ae7's patch, ported onto DD139. peel.sh's 40 specs, three reversion
  stubs and four controls pin it; one control showed the patch's peel.20 to
  be a rival, and it is retired. The work fixed three faults outside the
  task's table (N1-N3) and filed three pre-existing bugs. Trace campaign 4
  matches its prediction, on a harvest that now clears its corpus.
  [Journal 720](journal/720-one-peel-three-views.md) records it.
- **A write over an undisposed acquisition is refused.** At DG's ruling,
  SB5114 refuses re-acquisition, appends, declarations, `unset`, reader and
  fill targets and `for` binders over an acquisition nothing has disposed
  of. Nineteen dispose specs pin the refusals and exemptions, and 23
  reversion stubs pin each part. Eight spec fixtures and the tour's checker
  are newly refused; each was rewritten, and the specs keep their ids.
  Trace runs reconcile exactly with journal 718's harvest; dispose.8's and
  .9's augmented programs are new known exceptions, since a store note
  reads an `else` fallback's kept taint. A
  [P3 task](tasks/trace-values-after-disposal-and-fd99-specs.md) explores
  tracing such values and moving ex.46/ex.47 off fd 99.
  [Journal 719](journal/719-disposal-before-overwrite.md) records it.
- **Output is attested where it is acquired.** At DG's ruling, SB5100 counts
  where a function's output is acquired instead of how often it is called,
  and SB5067 now refuses own taint left in a global or slot by any function.
  The spec conversion retired 67 ids per mode and added 80; the negative
  control and three reversion stubs turned the predicted ids red. Trace
  runs reconcile exactly with journal 717's harvest.
  [Journal 718](journal/718-counting-where-output-lands.md) records it.
- **Spec fixtures stay private.** At DG's direction from the C++ branch, six
  spec files name their fixtures relative to `setup()`'s private directory.
  sash-trace's harvested programs no longer share /tmp files, and four
  execute runs on a fresh corpus match the per-program prediction. Each run
  then left 38 empty mkdtemp directories in /tmp; journal 732 gave execute
  a private /tmp.
  [Journal 717](journal/717-fixtures-stay-private.md) records the port.
- **Backlog groomed.** The 164 tasks that were not `done` now use `open` or
  `done`; 21 close with a recorded `outcome` and the rest carry a `kind`,
  `component` and a dated recheck at `e2471a1c`. The recheck found nine bugs,
  among them a P1 segfault, and moved one question off a closed task.
  [Journal 709](journal/709-backlog-grooming.md) records the scheme and the
  closures, and lists the 61 open tasks awaiting DG's rulings.
- **`sash-expand` adopted on main.** The finished branch merges whole: a
  strictly non-executing Bash assignment loader on stock tree-sitter-bash,
  line-safe default output with exact `-0` / `--null` records, and DD133
  helper stdout handling. The UTF-8 and lone-quote defects close; the
  stdout owner stays open for sash and sash-convert. The branch's journals
  are renumbered [706](journal/706-sash-expand-assignment-loader.md) and
  [707](journal/707-sash-expand-newline-framing.md);
  [journal 708](journal/708-sash-expand-adoption.md) records the merge.
- **Asking what the name is.** A slot (`A`..`E`) or `args` at top level is
  now SB5065 or SB5024 wherever the resolver meets it: `unset A[0]` had
  dumped core, and `join`, `(len A)`, `A[0]` and the write targets had
  ICEd. SB5064 covers every scalar-sigil read of a collection, `${a}` and
  the operator forms included; `${a}` had printed a pointer's bytes. In
  arithmetic a collection operand is SB4030, and the operands of `(s)`,
  `(g s)` and `(wait s)` are judged like any other. SB5080 judges attest
  binders. The `keys` advice of SB5025, SB5073, SB5062 and SB4030 asks what
  the operand is, and offers a repair only where one can work.
  [Journal 705](journal/705-asking-what-the-name-is.md) records 66 new and
  six edited specs per mode, native/C base controls, 24 reversion stubs and
  a 560-program corpus comparison.
- **Declared, then filled.** A keys splat as a collection's value,
  `array x=$(keys m)`, is now SB5025, which quotes the declaration as
  written and names the fill its kind can take: `array x; keys m x`, or
  `keys m _x` for a scratch name. SB4064 had advised `x=(…)`, which SB5025
  rejects; an argv splat's sentence now renders the user's names too.
  SB5025 no longer offers a keys operand that SB5062 rejects, and SB4030 no
  longer points an int map at a conversion that builds strings.
  [Journal 704](journal/704-declared-then-filled.md) records 12 specs per
  mode, native/C base controls and eight reversion stubs.
- **The cells as they are.** An int collection's splat now fills an int
  collection literal: `int array x=(@s)`, which SB5061 advises, copies the
  source's cells as integers in both backends, with no text round trip,
  through a new runtime entry. In an int literal the splat's `:-` default
  must be an integer literal, as an int scalar's is. A named splat as a map
  literal's pair value is now SB5025; it had stored the joined text, or ICEd
  with a disposition. [Journal 703](journal/703-the-cells-as-they-are.md)
  records 23 specs per mode, native/C base controls and eight reversion
  stubs.
- **The whole value.** SB5061 now answers by the declared kind and the
  source: a scalar declaration of a splat is SB5025, an array source is
  advised the `( … )` list form, and a map source names DD#75. A whole
  assignment to a collection that a fill introduced is now judged; it had
  read a string pointer as a length, or segfaulted. A scalar `${…}` into an
  array is judged as `$y` is, and SB5064 sees a literal assigned to a fill
  target. EXIT and ERR bodies get the parser's rejected-construct check;
  a backtick had printed its placeholder, and rejected `${…}` operators had
  ICEd. [Journal 702](journal/702-the-whole-value.md) records 26 new and
  four strengthened specs per mode, native/C base controls and ten
  reversion stubs.
- **A capture owns its scalars and its splat operands.** SB5068 and SB5079
  now see a scalar declared inside a capture or an attest predicate, using
  the binding resolver's scopes. Indexing or splatting one had compiled and
  then run out of memory, segfaulted or ICEd. SB5070 now checks every
  statement in a capture body and judges each subject by its binding, not
  its spelling. [Journal 701](journal/701-what-a-capture-owns.md) records
  14 specs per mode, native/C base controls and two reversion stubs.
- **Every splat is a `for` header's sole source.** SB5027 now holds `@a`,
  `@args` and `@{a:!}` to DD#69 rule 5, as it held `$(argv)` and
  `$(keys m)`. A named splat beside another word had compiled and run as
  one joined word. The message names the splat that fired it, at the
  splat. `@a` beside a glob is rejected too, per DG's 2026-11-17 glob
  settlement. [Journal 700](journal/700-the-splat-sb5027-did-not-count.md)
  records six specs per mode, three stubs and four catalogued conversions.
- **Converted expansions after a folded blank.** tree-sitter-bash starts an
  expansion in a string on the blank before it; the converter now reads
  each node from its opening token, so folded expansions convert and keep
  their separators. `$[ … ]` converts to `$(( … ))`, and a bracket splat
  converts by the list it stands in.
  [Journal 699](journal/699-blanks-the-grammar-folds.md) records ten specs,
  six stubs and four filed tasks.
- **SB5055 holds in every scope.** A bare collection literal or append in a
  function body, called or not, a loop or a capture is now SB5055, as at
  top level. So is a slot write before its actual's fill. `unset` of a
  global before its first fill is no longer an ICE. `sash-convert` now
  places `array`/`map` per name over all its mentions. SB5049 and SB5082 use
  the binding resolver's scopes: seven ICEs and five silent compilations are
  now diagnostics, and one false rejection compiles.
  [Journal 698](journal/698-sb5055-in-every-scope.md) records 91 new ids,
  native/C base controls, 16 converter stubs and six new tasks.
- **Global fill targets append on every execution.** An undeclared fill
  target was re-emptied on each pass of a top-level `while`, `until` or
  C-style `for`, in `EXIT`-handler and pipeline reader loops, and at the
  first top-level fill after a function had filled it. Every filler now
  appends, as DD131 rule 5 requires: a table global gets no
  auto-declaration `Assign`, because its storage already starts empty.
  Scratch, declared and function-private targets are unchanged. Four specs
  that pinned the reset moved to fresh ids: `14.39` became `14.72`, and
  `pipeown.2`/`.36`/`.38` became `pipeown.44`-`.46`.
  [Journal 697](journal/697-global-fill-targets-append.md) records the 14
  new `fillacc` ids, native/C base controls and an independent reversion.
- **Out-array `match` operands may capture.** In `match S P ARR` and
  `matchall`, a capture in the subject or a certified pattern subscript no
  longer reaches the backends unlowered. Both operands lift left to right.
  The subject is retained when a later lift could rewrite it; the pattern is
  never retained, so SB5106 still reads its certificate.
  [Journal 696](journal/696-match-operands-that-capture.md) records eleven
  new ids, native/C base controls and five reversion stubs.
- **Function names are never variables.** A binder that collides with a
  function, in any form or scope, now gets SB4019's collision diagnostic.
  That includes DD#61 predicate binders, which DD#125's guard had missed.
  Every read of `f` gets SB4019 "is a function, not a variable":
  `$f`, `${f…}`, `@f`, `len`/`join f`, attest subjects and operands, and `=f`.
  A bare `f` in `$(( ))` or `(( ))` is the call `(f)` is, so a string
  function gets SB4030 instead of a silent 0. `unset f` names the function.
  [Journal 695](journal/695-function-names-every-binder-every-read.md) records
  31 new ids, native/C base controls and twelve reversion stubs.
- **Computed read sources materialize before splitting.**
  Clean substitutions no longer trigger the SSA taint backstop or reach
  codegen unlowered. Shared lowering preserves source effects and the
  existing accumulating/scratch publication rules, without a taint escape
  or backend change. [Journal 680](journal/680-computed-read-sources.md)
  records native/C original-binary and reversion controls.
- **The complete ERR-attempt branch is accepted on main.**
  DD136 and its companion rules are no longer provisional. All twelve
  branch commits are included, through the microsecond epoch clock.
  The original branch is retained, and independent backlog work stays open.
  [Journal 676](journal/676-accept-err-attempts.md) records the acceptance.
- **Microsecond epoch clock delivered.**
  `int now=$(epochuseconds)` returns clean Unix wall-clock microseconds in
  native and C, with the same arithmetic and quoted-string forms as
  `epochseconds`. It is not a monotonic timer; the seconds clock is unchanged.
  [Journal 675](journal/675-epoch-microseconds.md) records the implementation
  and its focused and full-gate evidence on `err-attempt-trial`.
- **General input-lookup defaults delivered.**
  `arg` and `getenv` accept variables, cells and computed string words as
  defaults. Shared lowering retains earlier operands before later effects
  and evaluates every argument before the lookup, in native and C.
  Present-empty input, value-only results, taint and literal dispositions
  retain their existing contracts.
  [Journal 674](journal/674-general-lookup-defaults.md) records the delivery.
  The intermittent `-N` timestamp-spec failure has an explicit
  [investigation owner](tasks/bug-filetest-pinned-timestamp-failures.md).
  Journals 691-692 repaired its fixtures, and native ft.2/3/5 have passed all
  26 runs since; DG has yet to say whether that closes it or the earlier x86
  failures need separate attribution.
- **Immutable redirect proofs include lexical captures.**
  A nested capture can use the enclosing proof of the same live immutable
  binding, fixing the false SB4030 after an outer attest. Copies, named
  helpers, cells and parent/sibling escape remain outside the allowance;
  taint checks and fresh lifetimes are unchanged.
  [Journal 673](journal/673-lexical-capture-redirect-proofs.md) records
  the native/C controls, three independent reversions and full gate.
- **Conservative path predicate delivered.**
  `cpath?` shares one counted-byte validator across native and C.
  Root/trailing slash are allowed; dot/dot-dot components, leading
  hyphens, repeated separators and bytes outside the allowlist reject.
  Existing attest and ordinary-test taint semantics remain unchanged.
  [Journal 671](journal/671-conservative-path-predicate.md) records the
  before-controls, four reversions and exact full gate.
- **Operand-word keys and quoted arithmetic map cells delivered.**
  The second arithmetic-import grammar and position-dependent key checker
  are removed. Key/value typing, taint and rvalue-only imports remain;
  lazy arithmetic preserves earlier values, status and once-only subjects.
  Both key defects close, while general evaluation ordering stays open.
  [Journal 670](journal/670-operand-word-collection-keys.md) records the
  native/C before-controls, ten reversions and corrected gate.
- **Negated-test capture buffering remains backlogged.**
  The existing P3 [buffer-eligibility task](tasks/q-buffer-capture-eligibility.md)
  includes outer-negated tests represented as one-command pipelines.
  The separate [read-source lowering bug](tasks/bug-read-source-capture-unlowered.md)
  is now repaired, without changing buffer eligibility.
  [Journal 669](journal/669-capture-buffer-and-read-source-backlog.md)
  retains the original evidence; [journal 680](journal/680-computed-read-sources.md)
  records the bounded repair.
- **Existing-map conversion and whole-collection slot assignment delivered.**
  Shared type/shape checks and private conversion publication cover direct,
  forwarded and permuted slots without relaxing readonly or taint rules.
  Converter integer operands receive explicit stringification where needed.
  [Journal 668](journal/668-existing-map-and-slot-assignment.md) records the
  before-controls, eight independent reversions and corrected full gate.
- **Snapshot key loops and runtime-key unset delivered.**
  Direct key loops retain their entry sequence despite map mutation;
  explicit body lookups remain live. Runtime unset uses static collection
  identities and ordinary checked indices, retaining all keys before
  mutation. Both owners close after native/C controls and the corrected
  gate. Mutable loops allocate snapshots; immutable maps avoid the copy.
  [Journal 667](journal/667-snapshot-key-loops-runtime-unset.md) records
  the implementation, exact-version taint guard and counter-fixture proof.
  The changes remain on `err-attempt-trial`, with main unchanged.
- **Nonliteral `unset` targets diagnose instead of crashing.**
  Early alias and taint analyses share fallible target decoding; checked
  typing and lowering retain their invariants. The earlier runtime-key
  SB5063 refusal is now superseded by the extension above.
  [Journal 665](journal/665-unset-validation-ice.md) records the repair.
- **ERR-owned call attempts delivered provisionally.**
  `: void_helper` and caught status calls in ERR recover from the selected
  narrow failure set after abandoning the helper chain and restoring owned
  resources. `_=` supplies checked disposal. Named-predicate captures,
  failed-path adjacency and fatal-fork cleanup are included; DDs, GUIDE,
  outline and both tour editions agree. DD136 stays provisional on
  `err-attempt-trial`, with main unchanged.
  [Journal 664](journal/664-err-owned-call-attempts.md) records delivery.
- **Symmetric input lookups delivered.**
  Bare `arg` and `getenv` expose presence with required handling/discard;
  defaulted forms are value-only. Present-empty, taint, operand/body
  boundaries, status reads and invalid-index failures are preserved.
  B47 is repaired through the canonical wrapped-call classifier.
  Converter hoists, fixtures, current DD/backlog guidance and both tour
  editions agree. [Journal 663](journal/663-symmetric-input-lookups.md)
  records the implementation and its acceptance evidence.
- **DD131/DD132 accepted and brought to main.**
  DG's adoption settles the former trial boundary. Current DD rules, GUIDE,
  tour and task pointers agree; existing journals and the evaluated trial
  branch are retained. The integrated owner and both glob repairs close,
  with remaining converter migration given its own owner.
  [Journal 661](journal/661-accept-glob-scratch-regex.md) records the closeout.
- **`:!` is a forced read, not a trusted read.**
  DDs, maintained docs, both tour editions and source/spec comments now
  describe the per-read taint override without implying validation.
  Behavior, identifiers, examples and existing historical records are
  unchanged. [Journal 660](journal/660-forced-read-terminology.md)
  records the wording change.
- **Regex validation now shows the NUL guard.**
  `0?` detects NUL, so `! 0?` precedes the anchored regex. The example
  accepts a plain word and rejects newline and NUL variants; tainted
  input uses both checks in one attest.
  [Journal 659](journal/659-regex-tour-nul-guard.md) records the correction.
- **Scratch tour is grounded in bulk loading.**
  The rollout pair is removed. Per-directory log counts introduce fresh
  scratch results beside accumulating ordinary loaders, followed by a
  rejected second construction site and the ordinary gathering alternatives.
  That revision brought the tour to 70 programs; all 69 retained programs and outputs were
  unchanged. [Journal 658](journal/658-scratch-starts-with-the-loader.md)
  records the revision.
- **Tour expanded for selectors, scratch and validated regexes.**
  Fifteen new programs and a fuller glob example demonstrate the recently
  delivered features and their important contrasts. The GitHub edition is
  regenerated from the single authored deck; the native helpers and
  presenterm configuration are unchanged.
  [Journal 656](journal/656-tour-globs-scratch-regex.md) records the examples
  and verification. The later adoption does not repair the converter.
- **Append scan/clone costs removed.**
  Maintained next-index metadata and whole-batch capacity reservation permit
  allocation-free publication by transferring owned keys. ERR still sees
  the old logical destination on failure; aliases and live iteration retain
  the same header. The matched 4,000 two-cell append workload drops from
  about 328 ms to 2.7-2.9 ms. At 1,000 iterations its configured-heap passing
  endpoint drops from 324 KiB to 164 KiB in both backends, not a peak-memory
  measurement. [Journal 655](journal/655-append-reservation-and-index-cache.md)
  records costs, sparse/deletion behavior and independent failure controls.
- **Integrated trial evaluated before adoption.**
  Eight practical scenarios run in both backends, with reviewed migration
  examples and 58 resource configurations across 17 workloads. Before the
  optimization above, two-cell append at 4,000 iterations took about 328 ms
  rather than main's 2.5-2.7 ms, with a roughly doubled 1,000-iteration
  configured-heap bracket. Repeated
  scalar regex operations exhaust 64 MiB before 4,000 iterations on original main
  too, separately from the trial's append cost. All 29 affected DD paths
  are accounted for; journal 661 records DG's acceptance.
  [Journal 654](journal/654-glob-scratch-regex-evaluation.md) records the
  original evaluation and recommendation. DG subsequently commissioned
  the append optimization and accepted the native package; converter
  compatibility remains a separate follow-up.
- **Regex directory selection delivered.**
  `rglob` matches basenames with validated immutable regexes and shares
  sorted, atomic publication with `glob`. Both accept pattern-list splats;
  empty expansion performs no directory work but retains operand effects.
  Directory/pattern snapshots, list/default proofs, independent native/C
  calls and runtime release/failure boundaries are pinned.
  [Journal 653](journal/653-regex-directory-selection.md) records the unit.
- **Regex results and executable redirect indices delivered.**
  Scalar `match`/`sub`/`gsub` bind text plus matched/no-match truth; direct
  capture-conditions consume both, otherwise explicit discard is required.
  Substitution sugar and basename/dirname remain text projections.
  Guarded cell-index captures preserve arguments-first, ordered redirect
  evaluation and stage-child ownership. FD-only `exec` keeps changes only
  after the complete redirect list succeeds.
  [Journal 652](journal/652-regex-results-and-redirect-indices.md) records
  the two failed draft gates, diagnostic repairs and final acceptance.
- **Caught-scratch permissions enforced.**
  SB5107 limits ordinary reads to the caught attest's success arm, including
  negated/logical forms; failed data stays intact and permits forced data reads.
  Ordinary bindings retain R2, and handlers receive actual incoming
  restrictions. Forced-read splice metadata and signal deferral through acquisition,
  but not indefinitely after failed predicates, are repaired.
  [Journal 651](journal/651-caught-scratch-permissions.md) records the unit.
- **Immutable runtime regex proofs enforced.**
  SB5106 requires a successful check of the same immutable value on every
  reaching path, including helper, collection and process uses. Caught
  scratch regex proofs cannot escape their lexical arm through copies.
  Five older fixtures and the tour's mutable fence pattern were migrated;
  all 56 tour examples still render identically.
  [Journal 650](journal/650-immutable-regex-proofs.md) records the unit.
  Journal 651 supplies the ordinary-read/failure follow-up, and journal 652
  supplies regex result channels.
- **Forced regex-pattern reads rejected.**
  SB5105 covers every existing consumer, including substitution sugar,
  nested indices, arithmetic and capture bodies, independently of taint
  switches. Forced subject, replacement and `r?` candidate reads remain legal.
  The ERR fixture now distinguishes this earlier refusal from its original
  dynamic-regex safety rule. [Journal 649](journal/649-regex-pattern-trust-guard.md)
  records this prerequisite; journal 650 supplies the immutable-value proof.
- **Quiet regex validity implemented.**
  `r?` tests the complete counted candidate with the real engine; invalid
  syntax is quiet false, while allocation failure remains fatal.
  Trailing backslashes and overflowing repetition counts now reject.
  Temporary candidate/program storage is reclaimed. Journals 650-652 supply
  proof and result handling; journal 653 supplies `rglob`.
  [Journal 648](journal/648-quiet-regex-validity.md) records the unit and
  the independently filed map-literal element-loss defect.
- **Coarse directory selectors implemented.**
  Explicit `glob` and bare-word array/append/loop sugar share bounded
  patterns, bytewise per-pattern sorting, absolute paths and private
  publication. Quoted/computed list words remain data; earlier word/list
  values survive later capture effects. The full gate caught an append
  allocation regression, repaired by consuming private metadata, avoiding
  redundant initialization and using allocation-before-publication for
  one-cell batches. [Journal 647](journal/647-coarse-directory-selectors.md)
  records controls, three contract migrations and the remaining costs.
- **Ordinary array fillers accumulate atomically.**
  `argv`, array `read`, `keys`, `match` and `matchall` append complete
  private batches, preserving aliases and the prior contents on error.
  Sparse append no longer overwrites surviving keys; integer literal
  append/replacement preserves integer-cell encoding. Old taint and
  ownership survive clean fills, including through helpers and ERR analysis.
  [Journal 646](journal/646-atomic-accumulating-fillers.md) records
  migration, genuine late-failure controls and the then-unoptimized costs.
- **Immutable scratch construction implemented.**
  Source sites create fresh scalar/collection instances; mutation and
  initializer self-reads reject through helpers and mapped slots too.
  Allocation-free resets precede fallible work, and scratch collection
  fills publish only completed private batches. The later DD132 proof and
  caught-read units are recorded above.
  [Journal 645](journal/645-immutable-scratch-construction.md) records
  the native/C delivery, failure-state controls and branch boundary.
- **Const validation separated from writes.** Otherwise-legal full/shorthand,
  standalone/caught attests and conversion sources now accept consts.
  Real writes retain SB4044 and the lowering invariant; taint, adjacency,
  ownership and ordinary failed-path obligations are unchanged.
  [Journal 644](journal/644-glob-trial-and-const-validation.md) records
  delivery and the three newly settled trial details.
- **Tour eval diagnostic corrected.** SB4001 now ends lookup for its rejected
  command head, without hiding independent missing-command errors. The existing
  dynamic-execution classifier remains the single authority.
  [Journal 643](journal/643-eval-diagnostic-cascade.md) records the repair,
  before/reversion proof and regenerated tour.
- **Plan 9 regex boundaries repaired.** `^`/`$` anchor the original
  regex subject, not internal lines or resumed suffixes; `$` has no
  trailing-newline exception. Global operations include empty/terminal
  matches without searching past the first NUL or altering its suffix.
  Capture layout, leftmost-longest selection and dot/negated-class newline
  exclusions remain unchanged. No engine dependency or flag was added.
  The still-built `sash-regex` helper follows the same cursor contract.
  [Journal 642](journal/642-regex-subject-boundaries.md) records delivery
  and closes the [P1](tasks/bug-regex-line-anchors.md).
- **Direct temporary-directory values and tour cleanup delivered.**
  `$(mkdtemp)` creates an exclusive owner-only directory under fixed `/tmp`;
  its clean, NUL-free pathname and operational status are returned directly.
  Ordinary failure aborts before assignment; handled failure binds empty text
  and failure, with fatal allocation still checked before creation.
  The tour uses the constructor and direct guarded cleanup argv, preserving
  sibling-file staging and atomic publication.
  [Journal 641](journal/641-mkdtemp-and-tour-cleanup.md) records delivery
  and completes DD135 without changing the IR schema.
- **Readonly ERR imports and local NUL proofs delivered.** SB5102 rejects
  inherited writes through same-process calls and aliases while preserving
  fresh private and ERR-only state. The localized SB5101 prover follows
  actual values, predicate outcomes and every reaching path; runtime argv
  guards and taint remain independent.
  [Journal 640](journal/640-readonly-err-and-local-nul-proofs.md) records
  before/reversion evidence, the corrected draft-gate failures and acceptance.
- **Counted-NUL predicate and filename guards delivered.** `0?` tests NUL
  presence, false on empty; existing full and shorthand attests use it without
  new taint exemptions. Every filename predicate rejects a NUL-bearing
  operand before lookup, including either side of `-nt`/`-ot`/`-ef`.
  [Journal 639](journal/639-counted-nul-and-filename-guards.md) records
  the native/C implementation, before/reversion controls and ordinary gate.
- **Backlog reconciled.** Removed 32 deferred Janet records; closed five
  completed and three superseded items. The cleanup left 148 non-terminal
  records, not 148 independent ready jobs. The empty-splat converter task now
  owns its still-obsolete guidance, not an unchosen language extension.
  [Journal 638](journal/638-backlog-retirement-and-closeouts.md) records
  evidence, historical retrieval and three proposed workstreams.
- **Single-source interactive and static tour delivered.**
  The root README highlights the GitHub edition and interactive launch command
  before its small example.
  The native checker now renders a GitHub edition with literal combined
  output, hidden setup omitted, and disclosed stable sample values.
  Publication replaces the old edition only after every expected outcome
  matches. The converter example uses the same native runner as the rest.
  [Journal 637](journal/637-static-tour-generation.md) records the generator,
  publication controls and ordinary gate.
- **Review set captured in seven coherent commits on `spec-outline`.**
  Completed compiler/runtime repairs, three policy packages, the reordered
  outline, tour deck and native helpers have distinct publication records.
  [Journal 636](journal/636-publishing-outline-tour-and-policy-work.md)
  records the grouping, current evidence and remaining boundaries.
- **ERR input/path policy implemented.**
  [DD135](decisions/DD135-err-readonly-inputs-nul-and-mkdtemp.md) adopts
  readonly inherited ERR bindings, contains-NUL `0?` (false on empty),
  NUL-rejecting filename tests, local ERR byte proofs and clean fixed-`/tmp`
  `mkdtemp`. All three delivery units are recorded above.
  [Journal 635](journal/635-err-inputs-nul-and-mkdtemp.md) records the decision
  and accounts for the earlier uncommitted code.
- **Native tour helpers delivered.** The `.sb` sources compile into
  `target/tour/` and use the presenterm configuration's native runner.
  A coupled runtime repair stops `readline` splitting long records at
  4,096 bytes. [Journal 634](journal/634-tour-helpers-in-safebash.md) records
  the original side-by-side port and its evidence; journal 636 records
  the current helper versions and publication.
- **Indexed updates repaired.** A write evaluates its key
  once; a compound update retains the old cell value before RHS effects.
  Arithmetic updates and ordinary indexed `+=` share the lowering. The inert
  IR is schema 3. [Journal 633](journal/633-indexed-updates-evaluate-once.md)
  records the repair and its evidence.
- **Loop-binder typing policy accepted.** DD134: `for v in @a` over an
  int collection binds integers, following ordinary assignment from a cell.
  [Journal 632](journal/632-loop-binder-element-type.md) records the ruling,
  and [journal 725](journal/725-the-call-that-runs-apart.md) implements it
  ([loop-binder-element-type](tasks/loop-binder-element-type.md)).
- **Symmetric input lookups accepted.** DD101 gives bare `arg`/`getenv`
  text plus presence status requiring handling or discard. Both literal-default
  forms return only text; defaults apply on absence, never present-empty.
  All four remain tainted. Implementation is queued in the expanded
  [require-getenv-status-handling](tasks/require-getenv-status-handling.md);
  [journal 631](journal/631-symmetric-input-lookups.md) records the ruling.
- **Named predicate capture policy accepted.** DD88 now permits an
  otherwise-legal predicate call to bind stdout and consume its explicit
  returned status, without weakening body checks, taint or same-process
  effects. Compiler implementation is queued in
  [predicate-capture-conditions](tasks/predicate-capture-conditions.md);
  [journal 628](journal/628-predicate-capture-conditions.md) records the ruling.
- **Decision rules made readable.** All 121 decision documents now begin with
  a concise numbered list of current requirements; superseded body claims are
  struck, with history and metadata retained. DG confirmed that capturing a pipeline
  does not exclude otherwise-legal user-function filters.
  [Journal 627](journal/627-current-decision-principles.md) records the pass.
  The earlier [metadata/naming repair](journal/626-note-record-conventions.md)
  and [top-level pruning](journal/625-top-level-notes-pruning.md) remain intact.
- **Public references refreshed.** README, architecture/review guides and
  `sash(1)` now describe the shipped system. Added `sash-getopt(1)`,
  `sash-expand(1)` and `sash-convert(1)`. The legacy grep sample/harness,
  Goose runners and external suites were retired; current tests remain.
  See [journal 622](journal/622-architecture-and-review-guides.md),
  [623](journal/623-compiler-command-manual.md) and
  [624](journal/624-companion-command-manuals.md).
- **Fresh-clone runtime build repaired.** Public rustix APIs and the shared
  Linux Rust syscall shim replace private runtime APIs. This is not a claim
  of full AArch64 compiler/runtime or cross-compilation delivery; those
  remain with the prioritized platform roadmap above.

## Deferred work and boundaries

- [Multiline regex syntax](tasks/regex-multiline-mode.md) is a deferred
  decision, not an implemented flag. Literal-regex allocation/reuse and
  diagnostic improvements remain separate from the completed default-anchor
  and validation-before-use work.
- [Converter migration](tasks/convert-glob-scratch-regex-migration.md) remains
  open after native DD131/DD132 acceptance; the language trial itself is complete.
- DD135's three implementation owners are complete. The broader
  [failure classification](tasks/runtime-failure-classification.md) and
  [recoverable file handling](tasks/recoverable-file-failures.md) remain
  independent work; constructor-local error classification does not close them.
- The [public language specification](tasks/specification-document.md) and
  [source license notices/Cargo metadata](tasks/apply-source-license-notices.md)
  are separate follow-ups, not completed by the documentation refresh.
- [Tracking/enforcing both Cargo lockfiles](tasks/track-cargo-lockfiles.md)
  remains separate implementation work, not an ARM prerequisite. The existing
  [C-oracle link-policy question](tasks/c-backend-link-policy.md) is also
  independently owned rather than blocking the prioritized native roadmap.
- The [Bash-compatible `sash-expand` loader](tasks/sash-expand-bash-assignment-loader.md)
  is implemented on main, using stock tree-sitter-bash syntax and a
  restricted evaluator, with `/etc/os-release` as the concrete use case. Its
  [UTF-8 processing](tasks/bug-expand-utf8-value-processing.md) and
  [lone-quote](tasks/bug-expand-lone-quote.md) defects close. The
  [CLI stdout-error](tasks/bug-stdout-write-failure-panics.md) and
  [converter annotation](tasks/bug-convert-annotate-midline.md) work that
  remained is closed too, by journals 737 and 713.01.
- Accepted DDs are not necessarily implemented; task records carry delivery
  status. [DD131](decisions/DD131-directory-selectors-scratch-collections.md)
  and [DD132](decisions/DD132-validated-regex-immutable-scratch.md) are now
  both accepted and implemented; that does not close unrelated pending DD work.
- The indexed-update fix does not complete the general
  [expression-order repair](tasks/q-capture-hoisting-order.md).
- Coverage remains paused pending DG's direction. Resumption requires a
  fresh union and provenance check, not the pre-port cold-line ranking.
  DD135 does not resume that work or unrelated implementation tasks.

## Last recorded gate

[Journal 738](journal/738-bytes-and-one-grammar.md)'s gate passes on main
at rows 8716470-8731801, on binary `b42a80a8`. Its rows record journal
737's commit, which the then-uncommitted work sat on.
- It ran 15332 checks: 7892 native and 7440 C.
- 15308 passed, and the same 24 C checks as journal 737's were skipped.
- As predicted, it recorded no first-ever ids, retirements, failures,
  flips or ghosts. An earlier sweep at rows 8701138-8716469, before three
  functions were split for the complexity gate, recorded the 8 first-ever
  ids, cli.115-cli.118 in both modes.
- Compiler, converter and expand units pass 321/34/36.

[Journal 737](journal/737-least-surprise.md)'s gate passes on main at rows
8685814-8701137, on binary `c388e39f`. Its rows record `57764ac9`, the
main commit the then-uncommitted work sat on.
- It ran 15324 checks: 7888 native and 7436 C.
- 15300 passed, and the same 24 C checks as journal 736's were skipped.
- As predicted, its only flips were regexresult.25's two recoveries, and
  it recorded no first-ever ids, retirements, failures or ghosts.
- An earlier sweep, rows 8670490-8685813, recorded the 50 first-ever ids,
  cli.90-cli.114 in both modes. It failed regexresult.25, which passed
  both taint switches at once; the spec now passes `--no-taint` alone.
- Compiler, converter and expand units pass 320/30/34.

[Journal 736](journal/736-one-of-each.md)'s gate passes on main at rows
8655216-8670489, on binary `e775db43`. Its rows record `a225895e`, the
main commit the then-uncommitted work sat on.
- It ran 15274 checks: 7863 native and 7411 C.
- 15250 passed, and the same 24 C checks as journal 735's were skipped.
- As predicted, it recorded 16 first-ever ids, cli.82-cli.89 in both
  modes, and no retirements, failures, flips or ghosts.
- Compiler, converter and expand units pass 320/29/34.

[Journal 735](journal/735-data-not-notes.md)'s gate passes on main at
rows 8639958-8655215, on binary `1cebd5f2`. Its rows record `cc8abf13`,
the main commit the then-uncommitted work sat on.
- It ran 15258 checks: 7855 native and 7403 C.
- 15234 passed, and the same 24 C checks as journal 734's were skipped.
- As predicted, it recorded 4 first-ever ids, native nb.32, nb.33 and
  109.16 and C 109.16, and no retirements, failures, flips or ghosts.
- Compiler, converter and expand units pass 320/29/34.

[Journal 734](journal/734-the-note-survives.md)'s gate passes on main at
rows 8624704-8639957, on binary `897d81d2`. Its rows record `55d74a8c`,
the main commit the then-uncommitted work sat on.
- It ran 15254 checks: 7852 native and 7402 C.
- 15230 passed, and the same 24 C checks as journal 731's were skipped.
- As predicted, it recorded 6 first-ever ids, native nb.26-nb.31, and no
  retirements, failures, flips or ghosts.
- Compiler, converter and expand units pass 320/29/34.

[Journal 731](journal/731-the-ir-leaves-the-binary.md)'s gate passes on
main at rows 8609456-8624703, on binary `281ae20e`. Its rows record
`7ce33305`, the main commit the then-uncommitted work sat on.
- It ran 15248 checks: 7846 native and 7402 C.
- 15224 passed, and the same 24 C checks as journal 730's were skipped.
- As predicted, it recorded 9 first-ever ids and 5 retirements, and no
  failures, flips or ghosts.
- Compiler, converter and expand units pass 321/29/34.

[Journal 730](journal/730-every-function-is-called.md)'s two gates pass on
branch `dd141-named-parameters` at rows 8578968-8609455 of main's spec.db.
Their rows record `05dd2758`, the branch commit the then-uncommitted work
sat on.
- Gate 2, on binary `000c6794`, ran 15244 checks: 7843 native and 7401 C.
  15220 passed, and the same 24 C checks as journal 729's were skipped.
- Gate 1, on `5e7b0292`, recorded the 20 predicted first-ever ids; gate 2
  recorded none. Neither had failures, flips, retirements or ghosts.
- Compiler, converter and expand units pass 321/29/34.
- Main was fast-forwarded to this work on 2026-12-22 without a further
  sweep. Rebuilt from main, the release binaries match gate 2's byte for
  byte.

[Journal 729](journal/729-a-write-has-no-value.md)'s three gates pass on
branch `dd141-named-parameters` at rows 8533300-8578967 of main's spec.db.
Their rows record `ef838e74`, the branch commit the then-uncommitted work
sat on.
- Gate 3, on binary `8d2e668d`, ran 15224 checks: 7832 native and 7392 C.
  15200 passed, and the same 24 C checks as journal 728's were skipped.
- Gate 1, on `d18b0984`, recorded 40 first-ever ids and 26 retirements;
  gate 2 recorded none, and gate 3 the two for 31.195. All were predicted,
  and no gate had failures, flips or ghosts.
- Compiler, converter and expand units pass 321/29/34.

[Journal 728](journal/728-the-first-word-decides.md)'s three gates passed
at rows 8487680-8533299, all recording `3b0c0deb`. Gate 3, on `0abd2f2b`,
ran 15208 checks (7824 native, 7384 C); 15184 passed, with journal 727's
24 C skips. Its 40 first-ever ids were sx.71-sx.90 in both modes: 38 at
gate 1 and sx.90's two at gate 3. Units passed 322/29/34.

[Journal 727](journal/727-the-calls-decide.md)'s gate passes on branch
`dd141-named-parameters` at rows 8472512-8487679 of main's spec.db, on
binary `b80e3920`; its rows record `e5b347ff`, the branch commit the
then-uncommitted DD141 work sat on.
- It ran 15168 checks: 7804 native and 7364 C.
- 15144 passed; 24 C checks were skipped, journal 725's 23 plus `c:jir.22`.
- As predicted, it recorded 132 first-ever ids (`141.1`-`141.65` in both
  modes, and `jir.22`) and no retirements, failures, flips or ghosts.
- Compiler, converter and expand units pass 321/29/34.

[Journal 726](journal/726-an-argument-is-a-string.md)'s gate passes on
branch `dd141-named-parameters` at rows 8457476-8472511 of main's spec.db.
Its binary's sha256 begins `3e1fd8b3`; its rows record `b833e429`, the main
commit the then-uncommitted work sat on.
- It ran 15036 checks: 7738 native and 7298 C.
- 15013 passed, and the same 23 C checks as journal 725's were skipped.
- As predicted, it recorded 244 first-ever ids and no retirements,
  failures, flips or ghosts.
- Compiler, converter and expand units pass 321/29/34.
- The commit hook's clippy then refused a `manual_strip` in the
  converter's new `map_key`. Its equivalent `strip_prefix` form was re-run
  through every spec file that uses `sash-convert`, in each mode, all
  green; no new sweep was recorded.

[Journal 725](journal/725-the-call-that-runs-apart.md)'s second gate, at
rows 8442684-8457475, ran 14792 checks on binary `a73bda03`, with 14769
passing and no first-ever ids. Its first gate, at rows 8427892-8442683, ran
the same 14792 checks on `f712e6dd`, the binary before three refactors. Its
196 first-ever ids were 134.1-14 and cap.77-99 in both modes, and 122 ids
from journal 713.10's converter merge, whose sweeps ran in another worktree.

Journal 723's gates precede them at rows 8384118-8427891, all recording
`8d28339a`; its third gate ran 14596 checks. Journal 722's gate ran at rows
8369568-8384117 (14550 checks), and
[journal 721](journal/721-every-stage-reads-its-pipe.md)'s gates 2-5 at
rows 8311388-8369567.

The branch sweeps that journals 714-719 cite by rowid lived in the dropped
worktree's spec.db, whose rowids 8239240-8354045 overlap main's numbering.
In main's spec.db the same numbers hold its post-merge gate (journal 719),
the peel's gates (journal 720) and journal 721's. Journal 719 gives the
archive's path.

<!-- BEGIN: mk-status (regenerated by contrib/status-update.sh) -->
## Current branch: main

## Spec status: 15308 passing / 0 failing of 15332 (spec.db @ a39d99a5)

_Regenerated 2026-12-25 by `mk status`. Edits inside this block will be
overwritten; edit outside the BEGIN/END markers._
<!-- END: mk-status -->

## Reading map

[README](../README.md) introduces the language and build.
[GUIDE](../docs/GUIDE.md) describes the shipped architecture;
[REVIEW](../docs/REVIEW.md) is the invariant/evidence checklist.
[AGENTS](../AGENTS.md) holds contributor procedure.
[Decisions](decisions/) are language authority; [tasks](tasks/) own remaining
work; [journals](journal/) preserve the narrative; [audit/](../audit/)
holds the audit records.

The [parser-migration postmortem](parser-migration-postmortem.md) is retained
for its decision-authority lessons, not as current technical guidance.
The full former status is available at
[`f02477dd`](https://github.com/dan4thewin/safebash/blob/f02477dd31e67a0fe6fe3c4a359935569c4715d8/notes/status.md).
