---
title: "Generate process, reader, capture, and job control with shared ownership"
status: open
priority: P2
kind: feature
depends:
  - cpp-first-generated-slice
gates:
  - "generated pipelines/readers preserve streaming, stage outcomes, and lexical cleanup"
  - "jobs, public wait, replacing exec, and persistent descriptors retain current-main semantics"
  - "capture transport preserves the producer's acquisition and result classification"
  - "unsupported process forms are removed from the capability refusals only with execution proof"
---

This owner combines the missing process runtime mechanisms and their
consumer mapping. It takes over the corresponding unchecked items in the
[runtime roadmap](cpp-transpiler-runtime-before-ir.md); it does not wait
for unrelated formatting/path helpers.

DG settled pipeline aggregation on 2026-12-04: align our C++ runtime with
native's first failing stage in source order, not the former rightmost
choice or the largest numeric status. Keep all stage outcomes and first
setup-error precedence. The shared runtime selector and existing assertions
now implement that choice; [journal 058](../journal/058-first-failure-pipeline-alignment.md)
records the prerequisite. This does not by itself complete generated
pipeline support.

The current C++ launch/reader paths own local `Child` objects whose `wait`
calls `waitpid` directly. They do not yet have the shared status retention
needed when public wait reaps a producer before its reader finishes.
Extend that ownership with one process-local source of retained outcomes;
do not add independent public-wait and reader-reap paths.

- [ ] Emit ordinary external and eligible builtin/function stages with the
  source stage's process boundary. Keep argument/setup/body/result handling
  distinct, including per-stage negation/discard and aggregate status.
- [ ] Preserve separate setup/cleanup failures and stage outcomes. Follow
  the current failure taxonomy, not an assumption that all setup errors
  are catchable or all nonzero statuses are fatal.
- [ ] Emit parent-side streaming readers using explicit owned fd/child
  regions. Start producers, consume concurrently, close before waiting.
  Cover nesting, early EOF, false conditions, break, counted continue,
  return, terminal transfer, and failing cleanup.
- [ ] Preserve lexical reader ownership across functions, captures,
  redirects, and forked children. A child never adopts the parent's pending
  children or invokes its handlers.
- [ ] Integrate public wait/status latches with reader completion and jobs
  without double reaping or inventing statuses for unstarted processes.
  Use the verified current-main background-exec/PID contract; do not copy
  an older wrapper model from historical pairs.
- [ ] Add persistent redirect/replacing-exec support with the same source-FD,
  invoker-channel, ordering, and cleanup rules as temporary redirects.
  Apply current source restrictions on exec in captures.
- [ ] Support structured general captures, including nested/later writers
  and terminal exits, with source-correct completion and publication.
  Preserve raw capture bytes versus source trailing-newline treatment.
- [ ] Implement a real compiler-managed buffer path before admitting a
  capture that the shared producer classifies as a clean buffer copy.
  Memfd/file/pipe reads are kernel acquisitions even when all writers are
  generated C++; neither writer identity nor a pathname makes them clean.
- [ ] Keep source functions/control flow visible, with narrow ownership
  scopes and explicit transfer results where needed. No hidden interpreter
  or eager spool substituted for a streaming reader.

Coordinate ordinary/scratch filler publication with the common runtime
alignment primitive, and use the actual checked source binder types.
The source/fact and JSON owners retain the shared compiler analyses.
Do not implement speculative pending-native policies as an implicit part of
process generation; classify discrepancies through the baseline inventory.

Generated tests must include a handshake that fails under eager spooling,
large output, early closure/SIGPIPE, nested scopes, source/private fd
collisions, partial launch, public wait before reader finish, and actual
fault injection at verified operations. Preserve the no-automatic-force-kill
rule and bound the test harness instead of changing program semantics.

This owner exposes the execution boundaries needed by the
[signal-plan bridge](ir-signal-plan-export.md); it does not invent poll
placement itself. Regex and ERR call-attempt admission retain their owners.
