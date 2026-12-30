title: Status
modified: 2026-12-30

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
one, and an arithmetic condition is a truth value (`if (( n != 0 ))`). Next
is #4, [discarded-status consumers](tasks/reject-discarded-status-consumers.md).

Every open task carries an `rc:` tier, defined in AGENTS.md: 19 `blocker`,
10 `decide`, 34 `want`, 38 `known` and 60 `post`. The blockers are the 10
remaining language changes, 8 bugs and the source license notices. To list
a tier, from `notes/tasks`:

```sh
grep -l '^rc: blocker' $(grep -l '^status: open' *.md)
```

## Awaiting DG

Open `kind: question` tasks, and open tasks whose notes carry a
`FLAG for DG`, wait on his ruling; the ten `rc: decide` ones matter for the
release candidate. From `notes/tasks`:

```sh
grep -l '^kind: question' $(grep -l '^status: open' *.md)
grep -l 'FLAG for DG' $(grep -L '^kind: question' $(grep -l '^status: open' *.md))
grep -l '^rc: decide' $(grep -l '^status: open' *.md)
```

## Next

After #4: [non-adjacent suppression](tasks/reject-nonadjacent-suppression.md),
[pointless statements](tasks/reject-pointless-statements.md),
[statement-form residuals](tasks/q-statement-form-residuals.md),
[`exec` in captures](tasks/q-exec-in-capture.md),
[direct-exec background jobs](tasks/background-external-direct-exec.md),
[stage redirect order](tasks/q-stage-capture-redirect-order.md),
[capture hoisting order](tasks/q-capture-hoisting-order.md),
[uniform caught attest](tasks/uniform-caught-attest-prompt-exit.md) and
[recoverable file failures](tasks/recoverable-file-failures.md).
DG's 2026-12-11 chain also still holds
[splat checks in capture operands](tasks/bug-splat-check-skips-capture-bodies.md),
[sparse map conversion](tasks/bug-map-from-sparse-array.md),
[map-literal drops](tasks/bug-map-literal-drops-elements.md),
[`wait` pid truncation](tasks/bug-wait-pid-selector-truncation.md) and
[`readline` error as EOF](tasks/bug-readline-error-reported-as-eof.md),
the last behind the [read-channel question](tasks/q-read-error-channel.md).

65 bugs are open: one P1,
[a discarded call loses an attested global](tasks/bug-discarded-call-loses-attested-global.md)
(native), 30 P2, 25 P3 and 9 P4. The other open P1s are the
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

[Journal 751](journal/751-only-a-failure-has-a-status.md)'s gate passed at
rows 9012232-9028072: 15841 checks, 8153 native and 7688 C. 15817 passed and
24 C checks were skipped. Its 123 first-ever ids were the predicted 67 (56 in
both modes, 11 native-only) and its 16 retirements the predicted 8 in both
modes; it had no flips, failures or ghosts. Compiler, converter and expand
units pass 322/34/36.

<!-- BEGIN: mk-status (regenerated by contrib/status-update.sh) -->
## Current branch: main

## Spec status: 15817 passing / 0 failing of 15841 (spec.db @ 8bce0798)

_Regenerated 2026-12-30 by `mk status`. Edits inside this block will be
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
