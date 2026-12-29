title: "Experiment: IR-driven trace augmentor"
status: open
kind: component
component: [sash-trace]
rc: post
depends:
  - emit-ir-json-for-c-transpiler
gates:
  - "checked JSON IR prints as equivalent, compilable sash source"
  - "the draft inserts stderr echo lines at meaningful places without changing program behavior"
  - "status reads, adjacency-restricted getters and attests keep their placement; the echo moves after them"
  - "actual CLI execution compares original and augmented stdout/status, with the trace on stderr"
original-path: "notes-exp/tasks/ir-trace-augmentor.md"

**Adoption context (2026-12-17).** This task keeps its recorded disposition
and owns the same component work in `notes/tasks/`. [Journal 724](../journal/724-cpp-main-adoption.md)
records main integration and successful IR10 acceptance. Measurements
below are historical, not renewed acceptance. [DD139](../decisions/DD139-capture-single-producer.md)
supersedes anonymous-capture requirements; its isolated `$(exec f)` ~~remains
pending under capture-exec-fork~~ is native since
[capture-exec-fork](capture-exec-fork.md) (journal 725). JSON11 lists it in
`isolated_captures`; the C++ consumer refuses it until
[cpp-language-completion](cpp-language-completion.md) delivers it.

# IR-driven trace augmentor

DG's idea: an external tool reads the [checked JSON IR](../../docs/IR.md),
prints equivalent sash source and inserts echo lines in meaningful places.
Recompiling that source with the ordinary compiler yields a traced program.
The source need not be identical to the original — comments, layout and
escape spellings are not recoverable — but it must be equivalent.

This replaces an earlier version of this task and its journals, which had
drifted to an end-state design (a debug runtime, private sink, record
framing and runtime argv hooks) before a draft existed. See the
[reset journal](../journal/724.103-trace-20261207-augmentor-reset.md).

Existing `--trace` ([DD32](../decisions/DD32-honest-trace.md)),
source embedding and extraction remain unchanged.

## Draft

1. **IR to equivalent source.** Print the whole wire vocabulary. Printing
   needs only a spelling, not an implementation of the node's behavior, so
   do not copy the C++ consumer's admission limits. Refuse, rather than
   approximate, only a node with no legal source spelling. Emit retained
   resolved command paths rather than re-resolving names. Invert exported
   declaration categories to current keywords, and re-encode decoded
   strings using DD115 escapes.
2. **Trace lines** at meaningful places: function entry, each branch arm,
   loop bodies and scalar stores, global or function-local (DG, 2026-12-09:
   "yes to locals"). Not scratch operations.
   The first draft used stderr echoes; since trial DD#138 the augmentor
   writes `NB` notes and the result is compiled with `sash --trace`.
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
[its journal](../journal/724.102-trace-20261207-augmentor-draft.md) records the
evidence. The corpus is every program the native spec suite compiles,
plus the C++ generated corpus and tour: 3,607 IR documents.

- [x] Printer round trip: all 3,607 re-export to the same program tree and
  checked facts, ignoring only locations and the authored spelling of
  resolved commands. Node IDs match too. Printing again is byte-stable.
  All 3,530 deterministic programs that ran give the same stdout, status
  and stderr.
  File effects are not compared.
- [x] Augmented programs (`NB`, compiled with `--trace`): 3,603 compile, and
  all 3,528 deterministic ones give identical stdout, stderr and status,
  compared unfiltered. 2,577 emit at least one note (2026-12-09, after
  local store notes and derived values). Re-harvested after merging the C++
  integration branch (2026-12-10): 3,650 documents all round-trip; 3,646
  compile; all 3,571 deterministic programs identical, 2,611 with notes.
- [x] The corpus covers captures, attests, status reads, handlers,
  pipelines, loops and functions; refusals are explicit and named.
- [x] Reversion controls: broken quoting, unchecked bare words, attest
  placement and the store-value rule each turn their harness red. (The stderr draft's status-gate and quiet-rule controls retired with
  those rules.)

Four documented exceptions remain (`sash-trace/tests/known-exceptions.list`):
two programs use fd 99 themselves, which `--trace` reserves (SB5112), and
two read a binding whose clean rewrite DD#128 still counts as unresolved.
DG judged exposing the latter useful; the language-side answer is
[refusing such overwrites](refuse-overwrite-of-unresolved-taint.md).

## Known limitations

With `NB`, the stderr draft's status, capture-classification and fd-2 rules
are gone ([journal](../journal/724.104-trace-20261209-augmentor-nb.md)). Remaining:

- Store notes cover global and function-local scalars. A note shows the
  value unless the store itself performs a tainting acquisition that is not
  attested next; the compiler still judges every read.
- Nothing is inserted inside `$( … )` bodies.
- Programs using fd 99 cannot be traced.
- The runtime's limits are DD#138's (native only, whole-line interleaving,
  no record for an unreaped job). Exported IR has carried notes since
  version 13 ([journal 734](../journal/734-the-note-survives.md)).

## Findings for the IR

- The wire does not distinguish a braced group from the parser's split of
  `(( a, b ))` (`GroupOrigin`). Semantics do not depend on it, but parse-time
  position checks do; the printer chooses by content and position.
- ~~`CMD &` carries a parser-synthesized right operand `true`, exported as an
  external operation (`/usr/bin/true`). It is not executed or listed as a
  dependency; `docs/IR.md` does not mention it.~~ Resolved by the C++ track
  (`88f440fa`): synthetic success is an in-process `:` with a generated
  origin, which the printer recognizes.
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
  the embedded IR is prepared without notes (DG's option b; binaries stopped
  embedding IR on 2026-12-23, DD109, and the note-free preparation went with
  it); the wire representation is [backlogged](trace-nb-wire-representation.md).
  DG chose fd 99 and a time value in each record.

Implemented as trial [DD#138](../decisions/DD138-trace-runtime-and-nb.md);
see [its journal](../journal/724.106-trace-20261209-trace-runtime-and-nb.md). The
augmentor writes `NB` notes ([journal](../journal/724.104-trace-20261209-augmentor-nb.md)).
