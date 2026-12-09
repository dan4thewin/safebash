title: "Experiment: IR-driven trace augmentor"
status: open
kind: feature
depends:
  - emit-ir-json-for-c-transpiler
gates:
  - "checked JSON IR prints as equivalent, compilable sash source"
  - "the draft inserts stderr echo lines at meaningful places without changing program behavior"
  - "status reads, adjacency-restricted getters and attests keep their placement; the echo moves after them"
  - "actual CLI execution compares original and augmented stdout/status, with the trace on stderr"

# IR-driven trace augmentor

DG's idea: an external tool reads the [checked JSON IR](../../docs/IR.md),
prints equivalent sash source and inserts echo lines in meaningful places.
Recompiling that source with the ordinary compiler yields a traced program.
The source need not be identical to the original — comments, layout and
escape spellings are not recoverable — but it must be equivalent.

This replaces an earlier version of this task and its journals, which had
drifted to an end-state design (a debug runtime, private sink, record
framing and runtime argv hooks) before a draft existed. See the
[reset journal](../journal/trace-20261207-augmentor-reset.md).

Existing `--trace` ([DD32](../../notes/decisions/DD32-honest-trace.md)),
source embedding and extraction remain unchanged.

## Draft

1. **IR to equivalent source.** Print the whole wire vocabulary. Printing
   needs only a spelling, not an implementation of the node's behavior, so
   do not copy the C++ consumer's admission limits. Refuse, rather than
   approximate, only a node with no legal source spelling. Emit retained
   resolved command paths rather than re-resolving names. Invert exported
   declaration categories to current keywords, and re-encode decoded
   strings using DD115 escapes.
2. **Echo lines** to stderr (`echo ... >&2`) at meaningful places:
   function entry, each branch arm, loop bodies and stores to globals.
   Not every local or scratch operation.
3. **Placement-restricted constructs.** `$?`/`$(status)` reads and `attest`
   have placement restrictions; an inserted echo must not separate them
   from what they depend on. When the insertion point reaches one, the
   echo moves to after it. A value is echoed only after its legal attest.
   (DG accepted applying the same rule to the other adjacency-restricted
   getters, `$!` and `$(waitstatus)`.)
4. **The compiler checks the result.** The augmentor is not a second taint,
   type or flow checker. A placement the compiler rejects is an augmentor
   bug to fix, never a reason to add `:!` or a bypass.

## Acceptance

The draft is implemented in [`sash-trace/`](../../sash-trace/README.md);
[its journal](../journal/trace-20261207-augmentor-draft.md) records the
evidence. The corpus is every program the native spec suite compiles,
plus the C++ generated corpus and tour: 3,607 IR documents.

- [x] Printer round trip: all 3,607 re-export to the same program tree and
  checked facts, ignoring only locations and the authored spelling of
  resolved commands. Node IDs match too. Printing again is byte-stable.
  All 3,530 deterministic programs that ran give the same stdout, status
  and stderr.
  File effects are not compared.
- [x] Augmented programs: 3,605 compile, and all deterministic ones give
  the original stdout and status. With trace records removed, stderr is
  identical. 2,409 emit at least one record.
- [x] The corpus covers captures, attests, status reads, handlers,
  pipelines, loops and functions; refusals are explicit and named.
- [x] Reversion controls: broken quoting, unchecked bare words, restricted
  placement, the status gate and both quiet rules each turn their harness red.

Two documented exceptions remain (`sash-trace/tests/known-exceptions.list`):
programs relying on the single-use global escape that
[DG has ruled out](../../notes/tasks/bug-single-use-taint-escape.md).

## Known draft limitations

Plain stderr output is a stand-in. Measured consequences and the rules
the draft adopted to stay behaviour-preserving:

- It sets status. Records are written only immediately before a statement
  that sets status itself; otherwise they are dropped. Many store records
  (for example a constant initialization followed by a declaration) are lost.
- It is a redirect. Any redirect makes a capture body kernel-backed, and
  kernel-captured output is tainted, so callers were rejected (SB5020 in
  88 corpus programs). Code reachable from a buffer-eligible capture gets no
  records.
- It follows fd 2. Records went into `2>&1` captures and redirected files.
  Code reachable under an fd-2 redirect gets no records; a program that
  persistently redirects fd 2 gets none at all.
- Values are read only when constant or immediately after their attest;
  the augmentor does not judge taint. Store records with values are not
  atomic across concurrent processes.

DG expects runtime support for a dedicated echo-like builtin (perhaps named
`NB`) to remove these limits. Its design is not part of the draft.

## Findings for the IR

- The wire does not distinguish a braced group from the parser's split of
  `(( a, b ))` (`GroupOrigin`). Semantics do not depend on it, but parse-time
  position checks do; the printer chooses by content and position.
- `CMD &` carries a parser-synthesized right operand `true`, exported as an
  external operation (`/usr/bin/true`). It is not executed or listed as a
  dependency; `docs/IR.md` does not mention it.
- Inside double quotes a `:-`/`:?` operand is read literally up to `}`,
  quote characters included: `"${foo:-"x"}"` prints `"x"`. The printer
  writes such operands unchanged.

## Next: `--trace` debug runtime and `NB` (DG, 2026-12-08/09)

DG's decisions, replacing the plain-echo stand-in. Open points are marked.

- Drop the existing trace: DD32's branch/loop sites, the `SASH_TRACE`
  runtime switch and specs `tr.1`-`tr.5`. There is no runtime switching.
- `--trace` links a debug variant of the native runtime that records what
  would otherwise need strace: changing directory, fork and exec of external
  programs, plus exec failure, child reaping (status or signal) and the
  program's own exit. Native only.
- `NB WORD…` behaves like the old `:` no-op form: its words are evaluated
  normally, with no special evaluation restrictions (pathological and
  side-effect cases are out of scope for the experiment). It writes its
  record only to the trace sink, never to stdout or capture contents.
- Without `--trace`, a program containing `NB` does not compile.
- `NB` must not be placed between a capture and its adjacent attest.
- Sink: if a known high-numbered fd is open at launch, write there;
  otherwise open that fd onto a unique file in `/tmp`. Best effort; failure
  is silent. NB records and runtime records share the sink.
- NB leaves status untouched (DG). For now NB stays out of exported IR and
  the embedded IR is prepared without notes (DG's option b); the wire
  representation is [backlogged](../../notes/tasks/trace-nb-wire-representation.md).
  DG chose fd 99 and a time value in each record.

Implemented as trial [DD#138](../../notes/decisions/DD138-trace-runtime-and-nb.md);
see [its journal](../journal/trace-20261209-trace-runtime-and-nb.md). The
augmentor's switch from `write … >&2` to `NB` is next.
