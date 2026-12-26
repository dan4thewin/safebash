title: Status
modified: 2026-12-26

# Current status

This is the current handoff. Dated history is in [journal/](journal/), each
piece of remaining work has a [task record](tasks/), and earlier versions of
this file are in its git history.

## Focus

**DG's two rulings from journal 741 are implemented
([journal 744](journal/744-the-name-is-not-special.md), 2026-12-26).**

- `getcwd` has an operational status, like `mkdtemp` (DD130 rule 7). An
  unhandled failure prints `getcwd: <cause>` and exits 1;
  `if w=$(getcwd)` handles one, and `$(- getcwd)` discards one. Each value
  is its own string. An unreachable cwd is a failed lookup, for
  `$(getcwd)` and the glob selectors alike
  ([DD73](decisions/DD73-glob-absolute-paths.md)).
- `$(random)` retries an interrupted draw, and any other failure is fatal.
  DG has not confirmed that disposition.
- Bash's names (`HOME`, `PATH`, `RANDOM`, `IFS`, …) are not special
  ([DD53](decisions/DD53-env-isolation.md) rule 5). A program that binds
  one has an ordinary variable. A read the program never binds is still
  SB5017 or SB5018, now saying how sash differs from bash.
- The IR is version 14: its `creation` verdict is now `operation` and
  covers `getcwd`. The C++ runtime and transpiler have `getcwd` parity.

Before that, the pass over the open compiler backlog
([journals 741](journal/741-nothing-to-discard.md)-[743](journal/743-the-separator-is-a-value.md))
delivered five tasks: a source `-` with nothing to discard is refused, a
literal argument no longer certifies a regex parameter, and `join`'s
separator is any string value. Journal 741 gives each skip its reason. The
nineteen open compiler tasks that remain are all skips: five not
determined, one blocked, and thirteen large or complex. Journal 741 also
records two rulings: a heredoc becomes a scanner fatal, which is
[in the backlog](tasks/bug-heredoc-sentinel-is-a-word.md), and backticks in
`${…}` operands stay as they are.

## Awaiting DG

On 2026-12-26, 67 open tasks await DG's ruling: the 28 `kind: question`
tasks and 39 others whose notes carry a `FLAG for DG`. Journal 744 closed
the two that journal 741 added, and raised three items:
- whether a binder that reads the name counts as setting it, as
  `str PATH=/usr/local/bin:$PATH` does now
  ([the question](tasks/q-bash-name-self-reference.md) recommends (b));
- `random`'s fatal disposition, in
  [failure classification](tasks/runtime-failure-classification.md);
- the converter's handling of assigned environment names, in
  [bug-convert-output-fails-to-compile](tasks/bug-convert-output-fails-to-compile.md).

To list them all, from `notes/tasks`:

```sh
grep -l '^kind: question' $(grep -l '^status: open' *.md)
grep -l 'FLAG for DG' $(grep -L '^kind: question' $(grep -l '^status: open' *.md))
```

Most journals since 720 also list the choices made without DG, for his
veto: journals 741, 742 and 743 list ten, five and eight, and journal 744
lists nineteen.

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

66 bugs are open: one P1,
[a discarded call loses an attested global](tasks/bug-discarded-call-loses-attested-global.md)
(native), 31 P2, 25 P3 and 9 P4. To list them by priority, from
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

[Journal 744](journal/744-the-name-is-not-special.md)'s final gate passed
at rows 8871102-8886663: 15562 checks, 8008 native and 7554 C. 15538
passed, and 24 C checks were skipped. There were no failures, flips,
retirements, ghosts or new ids. The 52 first-ever ids, 26 per mode, were
found by that journal's first gate, at rows 8855540-8871101. Compiler,
converter and expand units pass 319/34/36. Earlier gates are in their
journals.

<!-- BEGIN: mk-status (regenerated by contrib/status-update.sh) -->
## Current branch: main

## Spec status: 15538 passing / 0 failing of 15562 (spec.db @ 0f2666a0)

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
