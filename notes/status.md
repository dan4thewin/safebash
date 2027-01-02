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
reaches, and `$(exec f)` collects such text. DG ruled descriptor duplicates
and special devices out of scope, closing the two bugs its probes found. #9,
[direct-exec background jobs](tasks/background-external-direct-exec.md),
landed in [journal 757](journal/757-a-lone-job-is-its-command.md): a job
that is one external command execs it in the job's child, so `$!` is the
command, no wrapper reports its status, and `exec cmd &` is SB4086. The C++
consumer still wraps; [its parity](tasks/cpp-direct-external-job-exec.md)
is a task of its own. #10,
[stage redirect order](tasks/q-stage-capture-redirect-order.md), landed in
[journal 758](journal/758-one-order-for-every-redirect.md): every attached
redirect, a stage's included, is opened in source order after the
arguments, each target evaluated at its turn, and JSON IR v16 retires the
`stage_redirects` fact that reported the old stage timing. Next is #11,
[capture hoisting order](tasks/q-capture-hoisting-order.md).

Every open task carries an `rc:` tier, defined in AGENTS.md: 12 `blocker`,
11 `decide`, 36 `want`, 40 `known` and 61 `post`. The blockers are the 4
remaining language changes, 7 bugs and the source license notices.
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

After #10:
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

68 bugs are open: one P1,
[a discarded call loses an attested global](tasks/bug-discarded-call-loses-attested-global.md)
(native), 29 P2, 27 P3 and 11 P4. The other open P1s are the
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
- `--emit-ir` writes JSON IR version 16 ([IR.md](../docs/IR.md)). Its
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

[Journal 757](journal/757-a-lone-job-is-its-command.md)'s gate passed at
rows 9139531-9155496: 15966 checks, 8218 native and 7748 C. 15942 passed
and 24 C checks were skipped. Its 26 first-ever ids and 10 retirements
matched the prediction, with no flips, failures or ghosts. After a
behaviour-neutral extraction for the complexity gate, a rerun passed at rows
9155497-9171462 with no new ids, retirements or flips. Compiler, converter
and expand units pass 325/34/36.

<!-- BEGIN: mk-status (regenerated by contrib/status-update.sh) -->
## Current branch: main

## Spec status: 15964 passing / 0 failing of 15988 (spec.db @ ecfdad0f)

_Regenerated 2027-01-02 by `mk status`. Edits inside this block will be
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
