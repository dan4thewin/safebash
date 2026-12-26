title: Status
modified: 2026-12-26

# Current status

This is the current handoff. Dated history is in [journal/](journal/), each
piece of remaining work has a [task record](tasks/), and earlier versions of
this file are in its git history.

## Focus

**The open compiler backlog pass is done (journals 741-743, 2026-12-26).**
DG directed a pass over the open `kind: compiler` tasks that skips anything
not fully determined, or large or complex. It delivered five tasks.
[Journal 741](journal/741-nothing-to-discard.md) gives each skip its reason
and delivers the first three. A source `-` is now refused where it has
nothing to discard:

- on a capture whose builtin returns only its value, such as
  `$(- strlen s)` (SB4076);
- on `return`, `exit`, `fail`, `break` and `continue` (SB4076);
- before a `{ }` group, an `if`, a loop or a `[[ ]]` dispatch (SB4014).

[Journal 742](journal/742-the-argument-is-not-the-proof.md) delivers the
fourth. On every route, a literal function argument no longer certifies
the regex parameter it binds
([DD132](decisions/DD132-validated-regex-immutable-scratch.md) rule 3). It
also fixes the `--skip-regex-validation` export route, which had refused a
retained `rglob` default instead of leaving its syntax to the consumer.

[Journal 743](journal/743-the-separator-is-a-value.md) delivers the last:
`join`'s separator is any string value
([DD106](decisions/DD106-join-separator.md), amended). Absent, it is still
a space, and it is evaluated before the collection is read. SB5074 is
retired; SB5070 and SB4030 now cover the separator.

The nineteen open compiler tasks that remain are all skips: five not
determined, one blocked, and thirteen large or complex.

Journal 741 also records two rulings. A heredoc becomes a scanner fatal,
which is [in the backlog](tasks/bug-heredoc-sentinel-is-a-word.md), and
backticks in `${…}` operands stay as they are.

## Awaiting DG

On 2026-12-26, 67 open tasks await DG's ruling: the 28 `kind: question`
tasks and 39 others whose notes carry a `FLAG for DG`. Journal 741 added
two: whether a program may handle a
[`getcwd` failure](tasks/bug-intrinsic-failure-is-fabricated-success.md)
(a P2 bug, which also asks DG to confirm `random`'s disposition), and
whether [binding a reserved name](tasks/q-reserved-name-writes.md) is
refused at the binder. To list them all, from `notes/tasks`:

```sh
grep -l '^kind: question' $(grep -l '^status: open' *.md)
grep -l 'FLAG for DG' $(grep -L '^kind: question' $(grep -l '^status: open' *.md))
```

Most journals since 720 also list the choices made without DG, for his
veto; journal 741 lists ten, journal 742 five and journal 743 eight.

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

67 bugs are open: one P1,
[a discarded call loses an attested global](tasks/bug-discarded-call-loses-attested-global.md)
(native), 32 P2, 25 P3 and 9 P4. To list them by priority, from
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
- `--emit-ir` writes JSON IR version 13 ([IR.md](../docs/IR.md)). Its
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
- [Failure classification](tasks/runtime-failure-classification.md) and
  [recoverable file handling](tasks/recoverable-file-failures.md) are
  independent work.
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

[Journal 743](journal/743-the-separator-is-a-value.md)'s gate passed at
rows 8840030-8855539: 15510 checks, 7982 native and 7528 C. 15486 passed,
and 24 C checks were skipped. It predicted, and found, twenty first-ever
ids, ten per mode, with no failures, flips, retirements or ghosts.
Compiler, converter and expand units pass 319/34/36. Earlier gates are in
their journals.

<!-- BEGIN: mk-status (regenerated by contrib/status-update.sh) -->
## Current branch: main

## Spec status: 15486 passing / 0 failing of 15510 (spec.db @ 79ebe7df)

_Regenerated 2026-12-26 by `mk status`. Edits inside this block will be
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
