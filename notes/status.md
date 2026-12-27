title: Status
modified: 2026-12-27

# Current status

This is the current handoff. Dated history is in [journal/](journal/), each
piece of remaining work has a [task record](tasks/), and earlier versions of
this file are in its git history.

## Focus

**Runtime-failure classification has its inventory and first repairs
([journal 746](journal/746-the-open-belongs-to-the-command.md), 2026-12-27).**
A redirect's failed open is now handled wherever its command's own result is
handled: under `-`, on a caught list's right side, in a capture-condition, or
when `return` forwards it
([DD130](decisions/DD130-recoverable-and-fatal-failures.md) rule 4). The
runtime now resets an inherited ignored `SIGCHLD` and treats a wait error as
fatal. A bad path operand reports its real errno, where it used to give
"error 0" or act on a NUL-truncated path.
The journal answers DG's mkdtemp-versus-`arg` question with a
recommendation. That question and five other policy cases are flagged in the
[task](tasks/runtime-failure-classification.md).

Earlier the same day, journal 745 began refusing a read of a bash or
environment name that some path reaches unassigned (DD53 rule 5). Journal
744 implemented the journal 741 rulings on `getcwd`, `$(random)` and bash
names. The compiler-backlog pass
([journals 741](journal/741-nothing-to-discard.md)-[743](journal/743-the-separator-is-a-value.md))
records why each remaining compiler task was skipped.

## Awaiting DG

Open `kind: question` tasks, and open tasks whose notes carry a
`FLAG for DG`, wait on his ruling. To list them, from `notes/tasks`:

```sh
grep -l '^kind: question' $(grep -l '^status: open' *.md)
grep -l 'FLAG for DG' $(grep -L '^kind: question' $(grep -l '^status: open' *.md))
```

## Next

The compiler-backlog pass has no determined task left. Each remaining one
waits on a ruling from DG, on its blocker, or on a decision to take on
large work.

The chain DG directed on 2026-12-11 has eight items left, in order:
[uniform caught attest and prompt EXIT](tasks/uniform-caught-attest-prompt-exit.md),
the [DD24 use-site audit](tasks/audit-dd24-use-site-list.md) (P1),
[splat checks in capture operands](tasks/bug-splat-check-skips-capture-bodies.md),
[sparse map conversion](tasks/bug-map-from-sparse-array.md),
[map-literal drops](tasks/bug-map-literal-drops-elements.md),
[`wait` pid truncation](tasks/bug-wait-pid-selector-truncation.md),
[`readline` error as EOF](tasks/bug-readline-error-reported-as-eof.md) and
[hoisting order](tasks/q-capture-hoisting-order.md).

65 bugs are open: one P1,
[a discarded call loses an attested global](tasks/bug-discarded-call-loses-attested-global.md)
(native), 30 P2, 25 P3 and 9 P4. To list them by priority, from
`notes/tasks`:

```sh
grep -H '^priority:' $(grep -l '^kind: bug' $(grep -l '^status: open' *.md)) | sort -t: -k3
```

The other open P1 is the [C++ roadmap](tasks/cpp-current-main-roadmap.md).

## What main holds

- `sash` compiles for x86_64 and AArch64 Linux, on either as compiler host,
  in all four combinations; a cross build names `--runtime-lib` and
  `--linker` ([journal 692](journal/692-aarch64-compiler-host-matrix.md),
  [QEMU guide](../docs/QEMU.md)).
- `--emit-ir` writes JSON IR version 14 ([IR.md](../docs/IR.md)). Its
  consumers are the [C++ transpiler](../sash-cpp/transpiler/README.md),
  which admits a slice of the language, and
  [`sash-trace-augment`](../sash-trace/README.md). A native binary embeds
  its source and manifest, not the IR
  ([DD109](decisions/DD109-artifacts-on-every-compile.md)).
- `sash-convert`, `sash-expand`, `sash-trace-augment` and `sash-getopt`
  follow `sash`'s argument grammar, `sash-getopt` within getopt(1)'s
  interface ([DD133](decisions/DD133-cli-stdout-failures.md), journals 737
  and 738).
- The [language-specification outline](../docs/SPEC-outline.md) is a draft,
  not a shipped-language reference
  ([journal 630](journal/630-language-specification-outline.md)). The
  [tour](../docs/tour/README.md) builds and runs with `mk -p 1 tour`;
  `mk -p 1 tour-doc` regenerates its checked-in edition.

## Deferred work and boundaries

- Accepted DDs are not necessarily implemented; task records carry delivery
  status.
- Coverage is paused pending DG's direction. Resuming needs a fresh union
  and provenance check, not an old cold-line ranking.
- [Multiline regex syntax](tasks/regex-multiline-mode.md) is a deferred
  decision, and the [converter migration](tasks/convert-glob-scratch-regex-migration.md)
  for DD131/DD132 remains open.
- [Failure classification](tasks/runtime-failure-classification.md) waits
  on DG for six policy cases. For
  [recoverable file handling](tasks/recoverable-file-failures.md), redirects
  are delivered; slurp capture-conditions and the other file APIs remain.
- The [public language specification](tasks/specification-document.md) and
  [source license notices](tasks/apply-source-license-notices.md) are
  separate follow-ups.
- [Tracking both Cargo lockfiles](tasks/track-cargo-lockfiles.md),
  [hook snapshot agreement](tasks/q-complexity-gate-without-index.md) and
  the [C-oracle link policy](tasks/c-backend-link-policy.md) are accepted
  or open policy with pending implementation.
  [Yocto integration](tasks/yocto-cross-compilation-integration.md) is
  unblocked.

## Last recorded gate

[Journal 746](journal/746-the-open-belongs-to-the-command.md)'s final gate
passed at rows 8917934-8933603: 15670 checks, 8062 native and 7608 C. 15646
passed and 24 C checks were skipped. It had no failures, retirements, ghosts
or new ids. Its two flips were `ex.29` in both modes, recovering. The first
gate, at rows 8902264-8917933, found the 70 first-ever ids, 35 per mode. It
failed only on `ex.29`, which asserted the superseded rule. Compiler,
converter and expand units pass 319/34/36. Earlier gates are in their
journals.

<!-- BEGIN: mk-status (regenerated by contrib/status-update.sh) -->
## Current branch: main

## Spec status: 15646 passing / 0 failing of 15670 (spec.db @ bfb219af)

_Regenerated 2026-12-27 by `mk status`. Edits inside this block will be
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
