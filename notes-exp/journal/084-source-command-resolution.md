title: Source-owned command resolution
date: 2026-12-09

# Source-owned command resolution

Under DG's [backend-independence direction](../decisions/DD16-current-main-and-structured-json-ir.md#backend-independence-clarified-2026-12-08),
the AI moved resolved dependencies and replacing-exec targets into the existing
shared source resolver. This continues journals 082-083's ownership extraction;
it does not yet deliver the complete native-free source-to-C++ path.

## One resolver, retained answers

The canonical resolver already walks command substitutions and structural
bodies, including unused functions and handlers. It now returns
`ResolvedCommands`: a sorted dependency set and exec targets keyed by their
actual source node. `CheckedSource` retains that result alongside the readable
and bound programs. There is no separate dependency walker.

The structural validator and resolver share the existing exec admission
helper. Bare targets resolve externally through absolute PATH directories,
even for a spelling such as `echo`. Authored absolute targets retain their
spelling; relative slash-containing targets still reject. Readable exec
operands remain authored words. Fd-only exec contributes neither a target
row nor an executable dependency.

Native lowering consumes resolved command heads and retained exec targets.
The old native lookup/dependency funnel and both SSA-owned fact collections
are removed. A command-bearing exec without its source fact now fails an
internal invariant rather than reaching codegen as a bare command.
Repeated native visits do not re-resolve or record the same source operation.

Manifests and JSON9 read the shared facts directly. The JSON locations remain
`/facts/external_dependencies` and `/facts/native_lowering/exec_targets`;
the latter is explicitly a source-owned fact in a legacy namespace.
This changes ownership, not the serialized schema or admission ordering.
Producer resolution does not establish executable availability on a C++
target host.

## Coupled defects and the common success builder

The old native helper recorded bare exec dependencies but returned early for
absolute targets. Consequently `exec /bin/echo ...` could be absent from the
manifest. Recording at source resolution closes that omission, including
function, repeated, unreachable and background occurrences.

The background placeholder also exposed a false dependency: its synthetic
`true` was resolved through PATH despite never running. The initial narrow
repair was superseded by correcting `Statement::true_cmd` itself. Its other
production caller, `CFor::loop_parts`, actually executes the omitted condition;
an executable named `true` earlier on PATH could prevent `for ((;;))` from
entering its body.

The common builder now constructs the in-process `:` primitive. Authored
`true` remains an ordinary external command. `ex.58` checks the exact manifest
with no usable PATH; `cforir.20` puts a deliberately false `true` on PATH and
requires the implicit condition to succeed while the authored command fails.
Their IDs exceed the database's historical high-water marks.

This necessarily changes the background placeholder's exported command and
removes the artificial external invocation, dependency and associated native
observations from omitted C-for conditions. It is not the separately
backlogged signal-timing redesign.

## Ownership and regression controls

Source-only preparation pins the exact dependency set and source identities,
including an unused function, capture, pipeline, handler, bare and absolute
exec, fd-only exec and omitted loop condition. An export assertion clears
native SSA and requires both resolution payloads to remain unchanged.
Compiled against the original production implementation, that assertion
reports both JSON pointers as native-dependent.

A separate assertion deliberately replaces a retained target before lowering
and requires native SSA to use that target, not the authored bare name.
This corrupted package is inspected internally, not executed.

Five independently compiled final-tree mutations use a private source copy,
independent Cargo target and the shared gate lock:

| Mutation | Observed failures |
|---|---|
| Omit every exec dependency | Exact source dependency assertion; `ex.11` and `ex.58` in both modes |
| Omit only authored absolute exec dependencies | Exact source dependency assertion; only `ex.58` in both modes |
| Omit source exec targets | Source identity, native consumption and export assertions; existing exec-bearing signal-poll fixture reaches the missing-target invariant |
| Re-resolve the authored bare operand in native lowering | Only the native-consumption assertion |
| Restore synthetic external `true` | Exact source dependency assertion; `ex.58`, `cforir.6` and `cforir.20` in both modes |

Two predictions were too narrow. The all-exec omission also removes the bare
target already pinned by `ex.11`; its trace shows successful compilation with
an empty manifest. The target-loss mutation also reaches the invariant from
the existing signal-poll fixture. Both original predictions and actual results
remain in the evidence rather than being presented as first-pass matches.

Two private-control mistakes are also retained. The first standalone spec run
stopped in `common.sh::setup`: its `realpath ../target/release` needs that
directory even when `SASH` names an independent target. Creating the private
directory repaired only the control layout. The first re-resolution mutation
incorrectly searched PATH for absolute operands as well; its two collateral
panics disappear when the control preserves the old absolute-path fast path.
The corrected mutation fails exactly the intended native-consumption assertion.
Neither mistake changed product source or weakened a spec.

All mutations are restored. The private source matches the positive snapshot,
the deleted resolver remains absent, all thirty preparation assertions pass,
and rebuilt private native/C runs pass all 73 exec and 171 control-flow checks
per mode. The live fifteen source/spec identities and seven product/lock
identities remain unchanged throughout the campaign.

The frozen original compiler independently fails only `ex.58` in the final
exec file and only `cforir.20` in the final control-flow file, in both modes.
Its loop failure is PATH-selected false. In contrast, the final-tree synthetic
reversion reports `sash: bug: bare command passed to sash_exec (expected
absolute path)` in both modes and skips the implicit-condition loop, because
native re-resolution has been removed. The archived traces confirm both
mechanisms; they are not interchangeable before-results.

## Preservation and completion boundary

The two legal fixtures from journal 082 preserve eight frozen-before/current
native/C executions: exact stdout, status zero and empty stderr.
All fourteen ordinary JSON, C++-route JSON, C, manifest and embedded
source/IR/manifest payloads are byte-identical. These fixtures contain neither
changed synthetic form; no artifact exception is hidden in that comparison.

The ordinary `NEW=4 FLIPS=0 RETIRED=0 TOTAL=13790 SKIPS=22` gate passes at
rows 8542494-8556283: 7,024 native checks and 6,766 C checks, 13,768 passing
and the same 22 existing skips. The four first-ever identities are exactly
`ex.58` and `cforir.20` in each mode. All 13,786 preceding identities/statuses
are preserved, with no flips, retirements, ghosts or plan mismatches.
Compiler/converter/expansion units pass 305/27/20; the sweep takes 387 seconds.
Formatting, strict compiler Clippy, totality and all 39 touched-function
complexity checks also pass without a bypass.

Fresh proof-local GCC 9.4/C++17 `slice-test` passes 168 generated executions,
167 native comparisons, 211 consumer boundary cases, 100 runtime groups and
four regex-helper I/O cases. The campaign uses this worktree's current
compiler/runtime and retains the existing explicit native-difference
expectations. It does not rerun Clang, Apple, sanitizer, coverage or ARM
campaigns. The fifteen source/spec identities and seven product/lock identities
still match the accepted positives; the four protected checkouts and shared
lock inode remain unchanged.

The inventory and its operation/fact/owner omission controls pass. Its only
changes are the three target-fact description/evidence fields; all 295 Rust
citations (234 unique) resolve in the fresh index. Eight changed Markdown
documents render, all 315 local links resolve and all six anchored links
name existing headings.

The [whole-path owner](../tasks/cpp-backend-independent-frontend.md) remains
open. Private initialization, capture/reader/admission joins and required
scratch/regex/terminal/SSA-taint checks still need backend-independent
producers and enforcement. The actual CLI still enters native preparation.
Neither a source-only preparation API nor a consumer reading native-produced
JSON is the required native-free source-to-C++ acceptance.

Frozen products, exact patches, traces, preservation results and control
outcomes remain in the session's `files/cpp-frontend-resolution-20261209/`.
