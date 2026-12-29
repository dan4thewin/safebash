title: Status
modified: 2026-12-29

# Current status

This is the current handoff. Dated history is in [journal/](journal/), each
piece of remaining work has a [task record](tasks/), and earlier versions of
this file are in its git history.

## Focus

**The open backlog is tiered for a first release candidate
([journal 748](journal/748-what-the-release-candidate-needs.md),
2026-12-29).** Every open task carries an `rc:` line, defined in AGENTS.md:
22 `blocker`, 9 `decide`, 35 `want`, 38 `known` and 58 `post`. The blockers
are 13 decided language changes, 8 bugs and the source license notices;
most of the language changes are large. To list a tier, from `notes/tasks`:

```sh
grep -l '^rc: blocker' $(grep -l '^status: open' *.md)
```

Before that, journal 747 made exhausting descriptors or memory (`EMFILE`,
`ENFILE`, `ENOMEM`) fatal at every sash-owned operation
([DD130](decisions/DD130-recoverable-and-fatal-failures.md) rule 3).
Journals 744-746 implemented the journal 741 rulings, refused reads of
unassigned bash or environment names (DD53 rule 5) and made a redirect's
failed open handled wherever its command's result is (DD130 rule 4).

## Awaiting DG

Open `kind: question` tasks, and open tasks whose notes carry a
`FLAG for DG`, wait on his ruling. The nine marked `rc: decide` are the
ones the release candidate needs. To list them, from `notes/tasks`:

```sh
grep -l '^kind: question' $(grep -l '^status: open' *.md)
grep -l 'FLAG for DG' $(grep -L '^kind: question' $(grep -l '^status: open' *.md))
grep -l '^rc: decide' $(grep -l '^status: open' *.md)
```

## Next

The release candidate waits on its 22 blockers. The compiler-backlog pass
([journals 741](journal/741-nothing-to-discard.md)-[743](journal/743-the-separator-is-a-value.md))
left no determined compiler task: each waits on a ruling from DG, on its
blocker, or on a decision to take on large work.

The chain DG directed on 2026-12-11 has eight items left, in order:
[uniform caught attest and prompt EXIT](tasks/uniform-caught-attest-prompt-exit.md),
the [DD24 use-site audit](tasks/audit-dd24-use-site-list.md) (P1),
[splat checks in capture operands](tasks/bug-splat-check-skips-capture-bodies.md),
[sparse map conversion](tasks/bug-map-from-sparse-array.md),
[map-literal drops](tasks/bug-map-literal-drops-elements.md),
[`wait` pid truncation](tasks/bug-wait-pid-selector-truncation.md),
[`readline` error as EOF](tasks/bug-readline-error-reported-as-eof.md), which
now waits on the [read-channel question](tasks/q-read-error-channel.md), and
[hoisting order](tasks/q-capture-hoisting-order.md). Four are RC blockers,
three `want` and one `known`.

65 bugs are open: one P1,
[a discarded call loses an attested global](tasks/bug-discarded-call-loses-attested-global.md)
(native), 30 P2, 25 P3 and 9 P4. To list them by priority, from
`notes/tasks`:

```sh
grep -H '^priority:' $(grep -l '^kind: bug' $(grep -l '^status: open' *.md)) | sort -t: -k3
```

The other open P1s are the DD24 use-site audit and the
[C++ roadmap](tasks/cpp-current-main-roadmap.md).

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
- For [recoverable file handling](tasks/recoverable-file-failures.md),
  redirects are delivered; slurp capture-conditions and the other file APIs
  remain, `read` and `readline` behind the read-channel question.
- The [source license notices](tasks/apply-source-license-notices.md) are
  an RC prerequisite. The [RC documentation pass](tasks/rc-user-docs-pass.md)
  follows the blockers; the
  [public language specification](tasks/specification-document.md) follows
  the RC.
- [Tracking both Cargo lockfiles](tasks/track-cargo-lockfiles.md),
  [hook snapshot agreement](tasks/q-complexity-gate-without-index.md) and
  the [C-oracle link policy](tasks/c-backend-link-policy.md) are accepted
  or open policy with pending implementation.
  [Yocto integration](tasks/yocto-cross-compilation-integration.md) is
  unblocked.

## Last recorded gate

[Journal 747](journal/747-a-hard-limit-is-not-a-status.md)'s gate passed at
rows 8933604-8949299: 15696 checks, 8075 native and 7621 C. 15672 passed and
24 C checks were skipped. Its 26 first-ever ids were `exh.1`-`exh.12` and
`55.186` in both modes. It had no flips, failures, retirements or ghosts.
Compiler, converter and expand units pass 319/34/36. Earlier gates are in
their journals.

<!-- BEGIN: mk-status (regenerated by contrib/status-update.sh) -->
## Current branch: main

## Spec status: 15672 passing / 0 failing of 15696 (spec.db @ 525355da)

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
