title: "Should the complexity gate cover sash-convert?"
status: open
kind: question
component: [repo, sash-convert]
rc: post

# Should the complexity gate cover sash-convert?

Preserved from [walk-node-complexity](walk-node-complexity.md), originally
raised in journal 427 and carried forward by the 2026-12-12 backlog grooming.
DG has not ruled on extending the compiler-only complexity gate to the
converter.

The isolated converter cleanup in
[journal 713.09](../journal/713.09-shallow-converter-walker.md) reduces the
walker itself without changing gate policy. Closing that implementation task
does not settle this question. Current enforcement still scopes to
`sash/src/`; no scope or threshold changes were made.
