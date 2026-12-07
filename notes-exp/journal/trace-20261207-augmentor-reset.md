title: "Trace augmentor reset to an echo-insertion draft"
date: 2026-12-07

# Trace augmentor reset

DG started an independent trace-augmentor session on its own worktree
(`trace-augmentor-experiment`). Its first pass, run on `gpt-6.1-sol`,
investigated the existing task and produced a batched proposal: a
statement-only observation builtin, a debug runtime variant, a preopened
private sink, counted record framing, a source-mapping sidecar and a
restricted printer slice modeled on the C++ consumer's admission table.

DG judged that this had drifted from what he had in mind, and **switched the
session's model to `claude-opus-5.5` when asking for the reevaluation**.
His direction: a first-draft augmentor should simply put echo lines in
meaningful places, which presumes it can produce equivalent (not identical)
source from the IR.

## What drifted

- The previous task, recorded from an earlier discussion, jumped to an end
  state. Its gates — out-of-band sink, capture isolation, allocation-free
  fatal records, runtime argv/reap hooks — were mostly AI elaboration around
  the builtin, and they made a draft look like a large runtime project.
- The first pass added more of the same rather than questioning it.
- It also limited the printer to a slice resembling the C++ manifest.
  That limit has no basis here: the C++ consumer refuses forms it cannot yet
  execute, while a printer only needs a spelling. The printer should cover
  the whole wire vocabulary.

## DG's direction for the draft

- Print equivalent source from JSON IR and insert echo lines.
- The draft may use stderr.
- `$?`/`$(status)` and `attest` have placement restrictions; when the
  insertion point reaches one, the echo moves to after it.
- The other plain-echo issues (fd 2 rebinding, status clobbering, capture
  transport) will probably be solved by runtime support for a dedicated
  echo-like builtin, maybe called `NB`. That is later work.

## Records

DG asked to discard the old task and journals. Removed:
`tasks/ir-driven-runtime-tracing.md`, `journal/056-runtime-tracing-experiment.md`
and `journal/trace-20261207-initial-investigation.md` (commit `bb2cb83e`).
Git history retains them. The new owner is
[the augmentor task](../tasks/ir-trace-augmentor.md). The experiment status
paragraph was updated so its links stay valid.

The first pass's hand-reconstructed probes (three original/normalized source
pairs agreeing on output, status, structure and checked facts) remain
useful evidence that printing is feasible. They are not an implemented
printer. Their artifacts are local only, under `target/`.

## AI application, for DG to confirm

`$!` and `$(waitstatus)` have the same kind of adjacency restriction as
`$?` (SB5094 rejects an intervening statement). The new task applies the
same move-after rule to them, marked as the AI's application.
