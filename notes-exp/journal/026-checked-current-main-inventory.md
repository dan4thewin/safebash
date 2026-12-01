# A tracked current-main operation and fact inventory

**2026-12-01.** Continuing DG's direction to start the accepted roadmap,
the AI completed the baseline inventory after publishing the lexical-global
repair as `8e26925a73068425e891dd30e951d9a6cd51947b`. Work remains in the
linked integration branch; native main, the original experiment checkout,
and historical reference worktrees remain unchanged.

The tracked `notes-exp/tasks/cpp-current-main-inventory.json` contains
57 operation families, 14 required checked-fact categories, and 12 operand/
nested positions. JSON was chosen as a small reversible record format:
the same rows contain readable rules and assertions plus mechanically
checked coverage/owner references. It is not the future wire schema or an
implementation of the Rust consumer.

Each operation records source authority and actual implementation evidence,
available C++ helpers, the mismatch or missing work, first-slice disposition,
delivery owner, and an assertion capable of distinguishing the intended
behavior. `required` names a needed family/subform, not blanket admission of
every shape; the consumer's manifest must enumerate its actual support.
`refuse` is explicit initial capability refusal, not a silent skip.
Recognition-only and parser-intermediate tags are separately marked.

The inventory covers declarations/assignments, all expression and arithmetic
shapes, calls/results, control flow, collection roles, tests, attestation,
captures/readers/processes, descriptors, handlers, and every builtin/intrinsic
spelling from the actual shared tables. Non-enum surfaces such as trusted
reads, splat dispositions, self-tail calls, capture transports, fresh scratch
and ERR attempts have their own entries. Nested captures, defaults, indices,
arithmetic imports, dispatch patterns, redirect targets, collection literals
and C-for clauses cannot be omitted merely by listing command names.

Important distinctions remain explicit:

- Native source key loops already take snapshots. The actual
  `try_dispatch_array` caller constructs one; a live generic table-loop
  helper was not evidence otherwise. C++ adds its selected sorted order.
- Current `GroupOrigin::Braced` is still produced; accepted general-group
  retirement is a pending native owner. An AST tag/comment is not a new
  promise to implement that source surface in the first C++ slice.
- DD134 binder typing and the evaluation-order/file-recovery owners are not
  silently promoted from accepted policy into implemented native facts.
- C++ helper presence does not establish semantic compatibility. In
  particular integer elision, lookup presence, substitution booleans,
  terminal routing and scratch/publication need explicit owners.
- Native regex proofs cannot certify ECMAScript. Target regex admission
  remains after the signal-free first slice.

`sash-cpp/tests/check-inventory.py` uses only Python's standard library and
the normal `sqlite3` source-index shim. One query reads fourteen enums and
four named-operation authorities from the refreshed integration index.
The census finds 192 tokens and requires every one to have a disposition;
stale tokens also fail. Required facts, semantic forms, positions, evidence
paths and task owners are checked separately. All 80 Rust symbol citations
were also matched to their actual indexed definitions.

The positive run passes. In-memory negative controls remove the if/while
operation, the required signature fact, and an operation's owner. Each
produces the corresponding specific failure. The first run also caught two
mistyped citation paths; those were corrected. The fact-control expectation
was then corrected to include the actual operation-qualified diagnostic.
No actual inventory/source mutation is used by these controls.

The check is deliberately narrower than semantic completeness. A new field,
changed operand contract, or spelling encoded inside an existing variant
still requires review; the tool does not pretend otherwise. It is a
developer baseline check, not a native-index dependency for ordinary C++
library tests or for the future independent consumer.

No product or spec source changed after the accepted repair gate:
13642 checks, 13629 passing and 13 existing skips, rows 7828042-7841683.
The inventory/checker have their own direct acceptance controls; no new
native sweep, coverage run, C++ runtime build or platform campaign is
claimed. The baseline owner is complete. Shared checked source facts and
bounded runtime alignment are now ready; JSON production and generated
execution remain later milestones in the same authorized plan.
