title: Status
modified: 2026-12-26

# Current status

This is the current handoff. Dated history is in [journal/](journal/), each
piece of remaining work has a [task record](tasks/), and earlier versions of
this file are in its git history.

## Focus

**What a program runs, and how its source says it (journals 739-740,
2026-12-26).** DG ruled that a path a program will run holds only UTF-8 and
no newline. Of my proposals he chose option B for reading a squashfs image,
accepted items 1-5 and 7, and declined item 6, file-trust checks, as scope
creep. [DD23](decisions/DD23-compile-time-path.md) rules 6-10 and its
2026-12-26 addenda record the outcome:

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
- Source text holds no control character but TAB and LF, no invisible one,
  and neither line nor paragraph separator: SB4081,
  [DD142](decisions/DD142-source-text.md). A CRLF file and a leading
  byte-order mark are refused. `sash-convert` copies such characters, and
  sash refuses the result.
- A command name or `exec` target is one bare word if its name has a bare
  spelling, and otherwise one single-quoted or `$'…'` word (rule 10;
  SB5096, SB4074). The parser judges every head except a bare word with a
  bare spelling, so SB5011's "variable or expansion" reason reaches only a
  head with a part known at runtime. A relative `exec` target is SB5051,
  as a relative head is.
- An unquoted backtick is a token with no text, refused with SB5076 where
  it stands ([DD67](decisions/DD67-native-syntax-sugar-policy.md)).

[Journal 739](journal/739-what-runs-as-it-reads.md) fixed the
[newline manifest bug](tasks/bug-manifest-splits-newline-path.md) and closed
the [non-UTF-8 match](tasks/non-utf8-resolved-command-paths.md) as decided.
[Journal 740](journal/740-the-reason-it-gives.md) records DG's acceptance
of both recommendations, the fixes for 739's noticed items, the misreported
heads that writing rule 10 down found, and the backtick placeholder that
judging them exposed. It lists eleven choices made without DG, for his
veto, and one offer, and filed two FLAGs:
[a heredoc read as a word](tasks/bug-heredoc-sentinel-is-a-word.md) and
[backticks in `${…}` operands](tasks/q-backtick-in-expansion-operand.md).

## Awaiting DG

On 2026-12-26, 68 open tasks await DG's ruling: the 28 `kind: question`
tasks and 40 others whose notes carry a `FLAG for DG`. To list them, from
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
the next item. Those still open are among the 67 open bugs: one P1,
[a discarded call loses an attested global](tasks/bug-discarded-call-loses-attested-global.md)
(native), 32 P2, 25 P3 and 9 P4. To list the open bugs by priority, from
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

[Journal 740](journal/740-the-reason-it-gives.md)'s final gate passes on
main at rows 8778106-8793569: 15464 checks, 7959 native and 7505 C. 15440
passed, and 24 C checks were skipped, the same as at journal 739. It
followed two behaviour-preserving fixes the commit hook required, so it
predicted no first-ever ids; the gate before it recorded the 30 expected.
Neither recorded retirements, failures, flips or ghosts. Compiler,
converter and expand units pass 320/34/36. Earlier gates are in their
journals.

<!-- BEGIN: mk-status (regenerated by contrib/status-update.sh) -->
## Current branch: main

## Spec status: 15440 passing / 0 failing of 15464 (spec.db @ 31b5eba0)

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
