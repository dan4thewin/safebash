title: "Prepare a current-main implementation base and language inventory"
status: done
outcome: pushed
priority: P1
depends: []
gates:
  - "implementation uses a verified current-main compiler rather than the experiment's October compiler"
  - "every operation has a provenance, compatibility disposition, and delivery owner"
  - "implemented semantics, pending policy, known bugs, and intentional C++ differences remain distinct"
  - "existing experiment history and unrelated work are preserved"
original-path: "notes-exp/tasks/cpp-current-main-baseline.md"

**Adoption context (2026-12-17).** This task keeps its recorded disposition
and owns the same component work in `notes/tasks/`. [Journal 724](../journal/724-cpp-main-adoption.md)
records main integration and successful IR10 acceptance. Measurements
below are historical, not renewed acceptance. [DD139](../decisions/DD139-capture-single-producer.md)
supersedes anonymous-capture requirements; its isolated `$(exec f)` ~~remains
pending under capture-exec-fork~~ is native since
[capture-exec-fork](capture-exec-fork.md) (journal 725). JSON11 lists it in
`isolated_captures`; the C++ consumer refuses it until
[cpp-language-completion](cpp-language-completion.md) delivers it.

This is the first implementation prerequisite in the
[roadmap](cpp-current-main-roadmap.md).
[DD#140.16](../decisions/DD140.16-current-main-and-structured-json-ir.md)
settles the compatibility boundary and consumer direction. After authorizing
the linked-worktree preparation, DG directed **"start work on the plan"**
on 2026-12-01. Implementation follows the published dependency graph in the
isolated integration checkout; adoption onto main remains separate.

- [x] Re-read current main's status, relevant DDs, implementation owners,
  shared operation classifiers, and specs. Start from the roadmap's pinned
  `85299be9` baseline; record the actual tip adopted for implementation.
- [x] Prepare a non-history-rewriting integration branch combining that
  main with the experiment's `sash-cpp/` and `notes-exp/` work. Inspect actual
  unique changes before integration. Preserve main, the original experiment
  ref, untracked work, and historical evidence; do not copy the stale native
  tree over current main or rebase/force-push by implication.
- [x] Account for branch-only native records too, including
  `notes/tasks/reject-literal-nul-patterns-and-source.md`, which is absent
  from the inspected main. Do not assume every unique experiment change
  is under `sash-cpp/` or `notes-exp/`, or promote that old note into a
  current-main implementation claim.
- [x] Record matching producer/runtime artifact provenance. Build the actual
  refreshed compiler through its normal path before calling it the reference.
  Update example harness selection so it cannot silently use an installed
  `sash`, the old `_tmp/sash`, or an unrelated runtime archive.
- [x] Derive an operation-level inventory from the shared compiler's
  statements, expressions, builtins, operand roles, and current spec claims.
  Include nested/default/subscript/capture/handler positions, not just
  command names or the fifteen examples.
- [x] For each entry record source rule and implemented evidence, available
  producer facts, C++ helper coverage, semantic difference or missing work,
  first-slice admission, owning task, and a distinguishing acceptance claim.
  Keep the inventory with this task or its tracked companion, not in an
  unversioned session-only spreadsheet.
- [x] Check the existing hand-written pairs against the new reference.
  Classify intentional target differences separately from invalidated source
  spellings, stale expected results, and implementation defects. Preserve
  historical measurements rather than calling them current passes.
- [x] Demonstrate the inventory can expose a missing operation/fact/owner.
  A feature absent from the first slice is a deliberate refusal with a later
  owner, not a checkbox claiming language completion.

## Completed inventory, 2026-12-01

The tracked companion is
[`cpp-current-main-inventory.json`](cpp-current-main-inventory.json):
57 operation families, 14 retained-fact requirements, and 12 nested/operand
positions. Every operation records the rule, actual source evidence, available
C++ helpers, the gap or difference, a first-slice disposition, a delivery
owner, and a distinguishing acceptance assertion. Assertions describe future
delivery obligations, not already executed generated-code tests.

Run from the integration root:

```sh
python3 sash-cpp/tests/check-inventory.py --self-test
```

The checker uses the normal `sqlite3` freshening shim and the worktree's
native source index. It compares all 192 tokens in fourteen source enums
and four named-operation authorities, then checks required facts, nested
positions, non-enum semantic forms, evidence paths and task owners.
Its in-memory operation, signature-fact and owner omissions each fail for
their intended reason. It never mutates the actual inventory or source.

This is a maintained census, not proof that a future grammar/field change
cannot evade the token comparison. Changes inside an existing variant,
operand semantics and newly encoded spellings still require review.
The inventory is not the JSON wire schema or the consumer's capability
manifest. `required` names a needed first-slice family/subform, not automatic
admission of every shape in that family; the consumer manifest must enumerate
actual support. `refuse`
means deliberately unsupported until its named owner delivers it, and
`internal` identifies recognition/intermediate tags that do not grant
source admission. Subforms are called out explicitly, including plain
negation's one-command pipeline carrier and pending native policies.

The source-pair classifications and taint-summary repair were published as
`8e26925a73068425e891dd30e951d9a6cd51947b`; native main remains
`85299be94d072227b63c53cdc0bff3f57b4a3b41`.
[Journal 724.026](../journal/724.026-checked-current-main-inventory.md) records
the inventory and its controls. Baseline preparation is complete;
`ir-checked-source-facts` and `cpp-current-main-runtime-alignment` are
the next independent delivery roots, not completed by this census.

## Workspace preparation, 2026-12-01

The native repository owns the linked checkout `~/src/safebash-cpp-work`,
branch `cpp-current-main-integration`. It combines native
`85299be94d072227b63c53cdc0bff3f57b4a3b41` with published experiment
`6b65b662d1f0138feaefa86ab498070697b11401` without rewriting either history.
Both original checkouts/refs and the detached reference worktrees are retained.
Native product, build and spec sources were unchanged at that setup milestone.

A fresh local index passes insertion/edit/deletion controls. Matching local
locks, an independent spec-history backup through row 7814405, and newly built
compiler/runtime/C++ outputs avoid shared artifacts. The native gate passes
13636 checks with zero new IDs, flips or retirements and 13 existing skips.
The ordinary GCC C++ target passes 73 runtime groups and fifteen goldens.
[Journal 724.024](../journal/724.024-linked-current-main-worktree.md) records commands,
artifact provenance, the hook-setting correction, and the actual gate block.

Both branch-only native notes are preserved with native bare metadata and
historical qualifications: the NUL-pattern/source request above and
`notes/tasks/q-capture-status-attest-sequence.md`. Neither is promoted to a
newly confirmed current-main finding or implemented policy.

The paired harness now passes `SASH_RT_LIB` through `--runtime-lib` at all
fifteen compilation sites. Its original version silently ignored a nonexistent
archive; the repaired version refuses before producing the first executable.
The default-runtime trace selects only this worktree's rebuilt archive.
With the valid pair, `greetings` and `job_report` match their goldens, but
`stream_report` is rejected by the SSA taint backstop on `person_13`.
Later pairs were not reached by that fail-fast setup run. The independent
measurements below now classify all fifteen; they do not justify bypassing
taint or declaring the remaining inventory complete.

**Removed 2026-12-25.** At DG's direction to delete completed worktrees and
branches, the linked checkout and branch `cpp-current-main-integration`
(last `72b64b4f`, contained in main) are gone, locally and on origin.
[Journal 736](../journal/736-one-of-each.md) records the checkout's spec-history
boundary. The native repository now has no linked or detached worktree. The
independent experiment clone `~/src/safebash-exp-c` is retained; it holds a
backup ref that main lacks, and its removal awaits DG.

## Source-pair classification and frontend repair, 2026-12-01

[Journal 724.025](../journal/724.025-current-main-pairs-and-lexical-globals.md)
records the matching artifact identities, inputs, all fifteen independent
measurements, and the before/after/reversion evidence.

| Pair | Measured current-main result | Delivery disposition |
|---|---|---|
| `greetings` | Exact golden, exit 0, empty stderr | Preserve |
| `job_report` | Exact golden, exit 0, empty stderr | Preserve; jobs remain outside first generated slice |
| `stream_report` | SSA taint refusal on global `person` | Private-reader source migration: `cpp-process-reader-emission` |
| `pipeline_report` | Same global-reader refusal | Same owner |
| `capture_report` | Exact golden, exit 0, empty stderr | Preserve; general capture support still needs explicit admission |
| `lifecycle_report` | Same global-reader refusal | Reader migration plus later `ir-signal-checkpoint-emission` |
| `terminal_report` | Exit 0; two old ERR lines no longer run | Current exit/fail routing: `cpp-current-main-runtime-alignment` |
| `option_report` | Exact golden, exit 0, empty stderr | Preserve |
| `arithmetic_report` | Exact golden, exit 0, empty stderr | Preserve |
| `numeric_report` | Exact golden, exit 0, empty stderr | Preserve |
| `string_report` | Exact golden, exit 0, empty stderr | Preserve |
| `regex_report` | SB4018, unconsumed match boolean | `cpp-regex-target-alignment` |
| `rewrite_report` | Seven SB4018s, unconsumed sub/gsub booleans | `cpp-regex-target-alignment` |
| `record_report` | SB4018, unconsumed gsub boolean | Regex result migration, then `cpp-process-reader-emission` |
| `file_report` | SB4018, unconsumed bare-arg presence | `cpp-language-completion` |

The table preserves the original classification. The subsequent
[terminal migration](../journal/724.027-cause-based-exit-and-fail.md) changes its
golden to the current native two-line result without rewriting either
program. Current native and migrated C++ agree for that pair; the other
source-pair owners remain open.

The reader refusals are valid: a later main loop introduces `person` as a
global, and the final false read leaves unresolved taint which a clean
loop rebind cannot erase. Their investigation nevertheless exposed a native
frontend defect: a private global-name enumeration omitted these binders
from function taint summaries, allowing invalid `--emit-ir` artifacts.
The source checker now uses `bindings::global_names`; its duplicate
collectors are removed. `globintro.1-.3` pin outgoing, incoming, and
shared-function obligations in both modes.

The predicted gate passes at rows 7828042-7841683: 13642 checks,
13629 passing, 13 existing skips, six first-ever IDs, and no flips or
retirements. The defect is repaired on the integration branch, not main.
The original compiler and raw pair outcomes remain the baseline evidence;
the original examples and goldens have not yet been migrated.

Required discrepancy seeds are in the coordinator table. In particular:
END and duplicate collection arguments are no longer legal; declared return
type does not identify an effective status function; source-FD and signal
planning have shared owners; key loops now snapshot; publication and regex
proof/results have changed; the latest cstring shorthand is already implemented.

Do not confuse accepted policy with implementation. At the inspected main,
[DD134's binder change](https://github.com/dan4thewin/safebash/blob/85299be94d072227b63c53cdc0bff3f57b4a3b41/notes/tasks/loop-binder-element-type.md)
is still open. Broader evaluation ordering, parts of file-read recovery,
and regex allocation/reuse also have native owners. Use actual checked facts;
do not independently introduce pending language changes in the C++ emitter.
A discovered contradiction must be resolved or explicitly excluded, not
enshrined as an accidental target difference.

No new target platform, regex validation mechanism, installation layout,
or native-backend architecture is selected here. The selected non-rewriting
integration approach preserves history and keeps adoption onto main a
separate act.
