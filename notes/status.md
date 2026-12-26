title: Status
modified: 2026-12-26

# Current status

This is the current handoff. Dated history is in [journal/](journal/), each
piece of remaining work has a [task record](tasks/), and earlier versions of
this file are in its git history.

## Focus

**What a program runs, and its own text, read as they are (journal 739,
2026-12-26).** DG ruled that a path a program will run holds only UTF-8 and
no newline. Of my proposals he chose option B for reading a squashfs image,
accepted items 1-5 and 7, and declined item 6, file-trust checks, as scope
creep. [DD23](decisions/DD23-compile-time-path.md) rules 6-9 and its
2026-12-26 addendum record the outcome:

- A sysroot, directory or image, resolves as the kernel would with it
  mounted at `/`: one component at a time, with at most 40 links. A
  directory sysroot no longer reads the host's tree, and an image no longer
  follows only a path's last link.
- An image is listed once by `unsquashfs -lln` and parsed strictly. A
  listing that does not parse exactly refuses the image, so a crafted name
  or target can no longer forge an entry.
- Every path a program runs is UTF-8 and legible, in its one plain
  spelling. A command name, path or `exec` target written otherwise is
  SB5117; a PATH match that breaks the rule is SB5011. A path holding a
  newline no longer splits the manifest.
- Source text holds no control character but TAB and LF, and no invisible
  one: SB4081, [DD142](decisions/DD142-source-text.md). A CRLF file and a
  leading byte-order mark are refused.
- A quoted `exec` target is judged as a quoted command head is (SB5096,
  SB4074; [DD14](decisions/DD14-process-primitives.md)).

The [newline manifest bug](tasks/bug-manifest-splits-newline-path.md) is
fixed, and the [non-UTF-8 match](tasks/non-utf8-resolved-command-paths.md)
is closed as decided. [Journal 739](journal/739-what-runs-as-it-reads.md)
records the work, its gate and the choices made without DG. Two are his to
rule on: refusing U+2028 and U+2029 as well (DD142 rule 2, a trial), and
whether the converter should escape what SB4081 refuses
([q-convert-unseen-source-chars](tasks/q-convert-unseen-source-chars.md)).

## Awaiting DG

On 2026-12-26, 67 open tasks await DG's ruling: the 28 `kind: question`
tasks and 39 others whose notes carry a `FLAG for DG`. To list them, from
`notes/tasks`:

```sh
grep -l '^kind: question' $(grep -l '^status: open' *.md)
grep -l 'FLAG for DG' $(grep -L '^kind: question' $(grep -l '^status: open' *.md))
```

Most journals since 720 also list the choices made without DG, for his
veto.

## Next

The fourteen-item chain DG directed on 2026-12-11 has eight items left, in
order:
[uniform caught attest and prompt EXIT](tasks/uniform-caught-attest-prompt-exit.md),
the [DD24 use-site audit](tasks/audit-dd24-use-site-list.md) (P1),
[splat checks in capture operands](tasks/bug-splat-check-skips-capture-bodies.md),
[sparse map conversion](tasks/bug-map-from-sparse-array.md),
[map-literal drops](tasks/bug-map-literal-drops-elements.md),
[`wait` pid truncation](tasks/bug-wait-pid-selector-truncation.md),
[`readline` error as EOF](tasks/bug-readline-error-reported-as-eof.md) and
[hoisting order](tasks/q-capture-hoisting-order.md). Journals 695-720
record the six items done.

Working the chain found further bugs, and the bug policy put each ahead of
the next item. Those still open are among the 66 open bugs: one P1,
[a discarded call loses an attested global](tasks/bug-discarded-call-loses-attested-global.md)
(native), 32 P2, 24 P3 and 9 P4. To list the open bugs by priority, from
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

[Journal 739](journal/739-what-runs-as-it-reads.md)'s gate passes on main
at rows 8731802-8747207: 15406 checks, 7929 native and 7477 C. 15382
passed, and 24 C checks were skipped. Its 74 first-ever ids were the 37
new specs in each mode, as predicted; it recorded no retirements,
failures, flips or ghosts. Compiler, converter and expand units pass
320/34/36. Earlier gates are in their journals.

<!-- BEGIN: mk-status (regenerated by contrib/status-update.sh) -->
## Current branch: main

## Spec status: 15382 passing / 0 failing of 15406 (spec.db @ 6a24c4c7)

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
