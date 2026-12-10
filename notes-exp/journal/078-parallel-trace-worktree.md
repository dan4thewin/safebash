title: Parallel trace experiment worktree
date: 2026-12-07

# Parallel trace experiment worktree

DG requested a second Copilot session, in a new window of the existing tmux
session, so the transpiler and
[IR-driven runtime tracing experiment](../tasks/ir-driven-runtime-tracing.md)
can progress independently.

The AI created `trace-augmentor-experiment` at published integration commit
`1650b7cd9ec9aed053609d4e8eaf86a3352dffb8`, in the linked worktree
`/home/dg/src/safebash-trace-work`. Starting from integration rather than
protected main gives the trace consumer the delivered JSON9 producer.
The transpiler remains in `/home/dg/src/safebash-cpp-work` on
`cpp-current-main-integration`, with signal export/checkpoint placement
still its next delivery. No implementation dependency between those tracks
was added.

## Independent development state

The new worktree has its own root/runtime lockfiles, copied byte-for-byte
from integration, and its own checked-out, tracked consumer lockfile.
The initial attempt to copy the consumer lock stopped on the existing-file
guard; inspection established that it was already tracked and identical,
so nothing was overwritten.

SQLite backup seeded an independent `spec.db`: history ends at row 8501135,
with 13786 registered identities. That is inherited comparison history,
not a new sweep. A fresh index covers all 89 tracked Rust files, with
3351 compiler functions carrying both complexity metrics and no parse-error
flags. The databases, lockfiles and native products have distinct inodes
from the integration worktree.

`CARGO_BUILD_JOBS=2 timeout 900 mk -p 1 build` built the new compiler,
runtime and helpers. A real-CLI function/capture program exports JSON9
and executes with the expected output and status. Its actual archive-open
trace selects only the new worktree's default runtime archive.
The consumer and C++ runtime were not rebuilt for this setup.
No product source, schema, spec, dependency version or coverage setting changed.

## Session and coordination

Copilot was launched as a fresh interactive session, named `trace-augmentor`,
in tmux window `0:1` (`@42`, pane `%42`), leaving the parent window selected.
The new session ID is `e9d4daa8-5d63-40fd-80ab-5c56fa4f93cb`.
Its verified startup reached the folder-trust prompt; permission to proceed
remains with DG. No model or permission override was supplied, and the
queued handoff has not yet been consumed at this checkpoint.

The focused handoff and bootstrap/launch evidence live under parent session
`50f05e21-e838-4197-bd58-4b355f8ff3c5`,
`files/trace-augmentor-setup-20261207/`. The child receives access to that
directory, not the parent's entire historical session.

Both tracks use its `shared-gates.lock` with `flock --exclusive --close`
for `mk test`, spec sweeps, standalone specs and shared-resource/fault
campaigns. Held-lock refusal and released-lock success were checked.
Separate-worktree builds can overlap; mutation campaigns retain the lock
through their builds and runs. This is cooperative coordination for these
two sessions, not isolation from other users of the host.

The AI chose trace-prefixed journal filenames under `notes-exp/journal/`
to avoid competing for the transpiler's numeric sequence. The parent owns
combined status/roadmap updates during independent development. Shared
frontend/schema changes require coordination, not edits to the other
worktree or an incompatible private interface.

The handoff starts with a bounded normalized-source round-trip investigation
and a batched proposal for the task's open choices. Builtin spelling,
runtime selection, sink/framing/failure policy and the initial backend
slice remain undecided. Existing `--trace` stays intact; no trace
implementation or replacement adoption is claimed. The new worker must
not interpret unavailable signal planning as an empty plan or use the
backlogged single-use global/slot taint escape as intended language behavior.
