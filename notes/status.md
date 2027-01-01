title: Status
modified: 2027-01-01

# Current status

This is the current handoff. Dated history is in [journal/](journal/), each
piece of remaining work has a [task record](tasks/), and earlier versions of
this file are in its git history.

## Focus

**The release candidate's 13 decided language changes, one at a time, in
[journal 748](journal/748-what-the-release-candidate-needs.md)'s order.**
DG reviews each before it starts. #1,
[retiring command groups](tasks/retire-command-groups.md), landed in
[journal 749](journal/749-a-brace-only-delimits-a-body.md): `cmd && { … }` is
`if cmd { … }`, `cmd || { … }` is `if cmd { } else { … }`, and every other
source `{ … }` is SB4082. #2,
[DD143](decisions/DD143-condition-slot-one-producer.md), landed in
[journal 750](journal/750-what-a-condition-tests.md): a condition, `!`'s
operand, `return`'s producer and a consumed `&&`/`||` operand each hold one
status producer, so a `;` list, an `if`, a loop or a control transfer there
is SB4083. #3,
[arithmetic statement status](tasks/q-arith-test-statement-status.md), landed
in [journal 751](journal/751-only-a-failure-has-a-status.md): only a caught
failure has a status, so `$?` is readable only first in a branch that handles
one, and an arithmetic condition is a truth value (`if (( n != 0 ))`). #4,
[discarded-status consumers](tasks/reject-discarded-status-consumers.md),
landed in [journal 752](journal/752-a-discard-leaves-nothing-to-test.md): a
status that `-` discards cannot be consumed, so `- a || b`, `if - a`,
`return - a` and an all-suppressed pipeline in those slots are SB4084, and a
discarded capture condition is SB4025. #5,
[non-adjacent suppression](tasks/reject-nonadjacent-suppression.md), landed
in [journal 753](journal/753-a-binding-has-nothing-to-discard.md): a binding
has no status, so a `-` before one is SB4076 whatever its value, and the
advice names where a `-` could stand instead. #6,
[pointless statements](tasks/reject-pointless-statements.md), is postponed
(DG, 2026-12-31) with its FLAG on the inert `-` in `- v &`. #7,
[statement-form residuals](tasks/q-statement-form-residuals.md), landed in
[journal 754](journal/754-a-binding-list-ends-where-it-says.md): a binding
needs `;` or a newline before the next statement (SB4085), so
`s=x /bin/echo hi` is refused with advice naming `/usr/bin/env` (DD53), and
each declarator of a list has its own attest adjacency and signal window. #8,
[`exec` in captures](tasks/q-exec-in-capture.md), landed in
[journal 755](journal/755-no-exec-where-a-capture-reaches.md): a
process-replacing `exec` is SB5118 in an integer function and in any
function a capture or an integer function reaches, wherever the call is
written; fd-only `exec` and the child of `$(exec f)` stay legal. Its probes
found that an in-process `$(f)` lost what a background job wrote after `f`
returned. DG chose a refusal, landed in
[journal 756](journal/756-no-job-holds-a-reached-capture.md): a job that can
still write to an in-process capture is SB5119 in any function the capture
reaches, and `$(exec f)` collects such text. Next is #9,
[direct-exec background jobs](tasks/background-external-direct-exec.md).

Every open task carries an `rc:` tier, defined in AGENTS.md: 16 `blocker`,
11 `decide`, 36 `want`, 40 `known` and 60 `post`. The blockers are the 6
remaining language changes, 9 bugs and the source license notices. Two of
those bugs are new, each with a FLAG for DG:
[SB5119 misses a job](tasks/bug-sb5119-misses-aliased-capture-descriptors.md)
that reaches the capture through another descriptor, and
[reopening `/dev/stdout`](tasks/bug-dev-stdout-truncates-capture.md)
truncates an in-process capture.
To list a tier, from `notes/tasks`:

```sh
grep -l '^rc: blocker' $(grep -l '^status: open' *.md)
```

## Awaiting DG

Open `kind: question` tasks, and open tasks whose notes carry a
`FLAG for DG`, wait on his ruling; the eleven `rc: decide` ones matter for
the release candidate. From `notes/tasks`:

```sh
grep -l '^kind: question' $(grep -l '^status: open' *.md)
grep -l 'FLAG for DG' $(grep -L '^kind: question' $(grep -l '^status: open' *.md))
grep -l '^rc: decide' $(grep -l '^status: open' *.md)
```

## Next

After #9:
[stage redirect order](tasks/q-stage-capture-redirect-order.md),
[capture hoisting order](tasks/q-capture-hoisting-order.md),
[uniform caught attest](tasks/uniform-caught-attest-prompt-exit.md),
[recoverable file failures](tasks/recoverable-file-failures.md) and the
postponed #6.
DG's 2026-12-11 chain also still holds
[splat checks in capture operands](tasks/bug-splat-check-skips-capture-bodies.md),
[sparse map conversion](tasks/bug-map-from-sparse-array.md),
[map-literal drops](tasks/bug-map-literal-drops-elements.md),
[`wait` pid truncation](tasks/bug-wait-pid-selector-truncation.md) and
[`readline` error as EOF](tasks/bug-readline-error-reported-as-eof.md),
the last behind the [read-channel question](tasks/q-read-error-channel.md).

70 bugs are open: one P1,
[a discarded call loses an attested global](tasks/bug-discarded-call-loses-attested-global.md)
(native), 31 P2, 27 P3 and 11 P4. The other open P1s are the
[DD24 use-site audit](tasks/audit-dd24-use-site-list.md) and the
[C++ roadmap](tasks/cpp-current-main-roadmap.md). To list bugs by priority,
from `notes/tasks`:

```sh
grep -H '^priority:' $(grep -l '^kind: bug' $(grep -l '^status: open' *.md)) | sort -t: -k3
```

## What main holds

- `sash` compiles for x86_64 and AArch64 Linux, on either as compiler host,
  in all four combinations; a cross build names `--runtime-lib` and
  `--linker` ([journal 692](journal/692-aarch64-compiler-host-matrix.md),
  [QEMU guide](../docs/QEMU.md)).
- `--emit-ir` writes JSON IR version 15 ([IR.md](../docs/IR.md)). Its
  consumers are the [C++ transpiler](../sash-cpp/transpiler/README.md),
  which admits a slice of the language, and
  [`sash-trace-augment`](../sash-trace/README.md). A native binary embeds
  its source and manifest, not the IR
  ([DD109](decisions/DD109-artifacts-on-every-compile.md)).
- `sash-convert`, `sash-expand`, `sash-trace-augment` and `sash-getopt`
  follow `sash`'s argument grammar, `sash-getopt` within getopt(1)'s
  interface ([DD133](decisions/DD133-cli-stdout-failures.md)).
- The [language-specification outline](../docs/SPEC-outline.md) is a draft,
  not a shipped-language reference. The [tour](../docs/tour/README.md)
  builds and runs with `mk -p 1 tour`; `mk -p 1 tour-doc` regenerates its
  checked-in edition.

## Deferred work and boundaries

- Accepted DDs are not necessarily implemented; task records carry delivery
  status.
- Coverage is paused pending DG's direction. Resuming needs a fresh union
  and provenance check, not an old cold-line ranking.
- [Recoverable file handling](tasks/recoverable-file-failures.md) has
  redirects delivered; slurp capture-conditions and the other file APIs
  remain, `read` and `readline` behind the read-channel question.
- [Multiline regex syntax](tasks/regex-multiline-mode.md) is a deferred
  decision; the [converter migration](tasks/convert-glob-scratch-regex-migration.md)
  for DD131/DD132 and
  [Yocto integration](tasks/yocto-cross-compilation-integration.md) are open.
- The [source license notices](tasks/apply-source-license-notices.md) are
  an RC prerequisite; the [RC documentation pass](tasks/rc-user-docs-pass.md)
  follows the blockers, and the
  [public language specification](tasks/specification-document.md) follows
  the RC.
- [Lockfile tracking](tasks/track-cargo-lockfiles.md),
  [hook snapshot agreement](tasks/q-complexity-gate-without-index.md) and
  the [C-oracle link policy](tasks/c-backend-link-policy.md) are accepted
  or open policy awaiting implementation.

## Last recorded gate

[Journal 756](journal/756-no-job-holds-a-reached-capture.md)'s re-gate
passed at rows 9123581-9139530: 15950 checks, 8210 native and 7740 C. 15926
passed and 24 C checks were skipped. There were no new ids, flips,
retirements, failures or ghosts. Its first gate, at rows 9107631-9123580,
recorded cap.110-114 as the 10 first-ever ids, checked by identity.
Compiler, converter and expand units pass 325/34/36.

<!-- BEGIN: mk-status (regenerated by contrib/status-update.sh) -->
## Current branch: main

## Spec status: 15926 passing / 0 failing of 15950 (spec.db @ 112bc402)

_Regenerated 2027-01-01 by `mk status`. Edits inside this block will be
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
