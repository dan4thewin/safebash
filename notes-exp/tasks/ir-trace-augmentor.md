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
   (The AI applies the same rule to the other adjacency-restricted getters,
   `$!` and `$(waitstatus)`; DG to confirm.)
4. **The compiler checks the result.** The augmentor is not a second taint,
   type or flow checker. A placement the compiler rejects is an augmentor
   bug to fix, never a reason to add `:!` or a bypass.

## Acceptance

- [ ] Printer round trip: original and printed source agree on output,
  status and file effects, and their exported IR agrees structurally
  (ignoring node IDs and origins) with equal checked facts. Printing the
  printed source again is stable.
- [ ] Augmented programs produce the original stdout and status, with the
  expected trace lines on stderr.
- [ ] Cases include captures, attests, status reads, handlers, pipelines,
  loops and functions; refusals are explicit and named.
- [ ] Negative controls: a deliberately misplaced echo and a broken string
  encoding must be caught by the harness.

## Known draft limitations

Plain stderr echo is a stand-in for the draft. Its known issues:

- output follows whatever fd 2 currently names, including after
  `exec 2>file` or inside a command's stderr redirect;
- an echo sets `$?` (mitigated by the placement rule above);
- a redirected echo inside a capture body may change that capture's
  buffer/kernel transport, even though output is unchanged.

DG expects these to be solved later through runtime support for a dedicated
echo-like builtin (perhaps named `NB`). Its design is not part of the draft.
