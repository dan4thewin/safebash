title: Source-owned program properties
date: 2026-12-09

# Source-owned program properties

The next bounded unit under DG's
[backend-independence direction](../decisions/DD16-current-main-and-structured-json-ir.md#backend-independence-clarified-2026-12-08)
moves canonical global identities and source-FD reservations into checked
source preparation. The AI reused their existing collectors, rather than
adding an exporter scan or another analysis.

## One source authority

`prepare_source` now calls `bindings::global_names` and
`ir::program_referenced_fds` after successful source checking and retains
their results in `CheckedSource`. This preserves implicit global collection
and the established descriptor walk through all bodies, including unused
functions, captures, handlers, dup sources and literal close operands.
Ordinary numeric data is not a descriptor.

Native lowering receives those sets instead of collecting them again.
It still projects source globals into its own coarse storage representation
using `CheckedTypes`. JSON9 separately projects the same checked identities
and actual scalar/collection types, and exports the retained descriptor
vector directly. Neither JSON group depends on the native copy.

The collection-seeding path is unchanged: declared collection kinds are not
interchangeable with every provisional checked bare-literal classification.
Synthetic immutable argument collections also remain lowering-owned; source
const/scratch names alone would omit them. The late ERR import set remains
the terminal checker's actual result, preserving absent versus empty imports.
External dependencies and other native observations have not moved.

No language rule, CLI admission, JSON version or consumer behavior changes.
The [whole-path owner](../tasks/cpp-backend-independent-frontend.md) stays
open: scratch/regex/terminal/SSA-taint admission and remaining consumer joins
still need backend-independent producers and enforcement. A source-only
preparation function is not yet a native-free source-to-C++ build.

## Independent ownership controls

The new exporter assertion first checks nonempty, exact global-storage and
descriptor payloads, then clears only the native copies and exports again.
Its fixture covers all three storage categories and descriptor uses in
ordinary/unused functions, nested capture, EXIT and ERR. The old production
implementation fails precisely the two intended JSON pointers:
`/facts/binding_properties/global_storage` and `/facts/source_fds`.

The source-only preparation assertion now pins both retained sets. A second
new assertion deliberately changes those retained facts before native
lowering, proving that lowering consumes them rather than rescanning the AST.
These are internal ownership invariants; no deliberately corrupted package
is compiled or executed as a user program.

Six independent final-tree mutations in a private source copy fail their
selected assertion, with exactly one test executed each time:

| Mutation | Observed failure |
|---|---|
| Export global keys from SSA | Only the global-storage JSON pointer changes |
| Export descriptors from SSA | Only the source-FD JSON pointer changes |
| Recollect native globals from the AST | `native lowering re-derived globals` |
| Recollect native descriptors from the AST | `native lowering re-derived FDs` |
| Omit the source global collection | Exact retained-global assertion fails |
| Omit the source descriptor collection | Exact retained-descriptor assertion fails |

Every private mutation is restored. All four source files match the live
positive exactly, and all 28 `prepared_` assertions pass in the restored copy.
The campaigns use the shared gate lock and an independent Cargo target;
the live source and compiler never contain a mutation.

## Preservation

The two legal fixtures from journal 082 again preserve independently authored
stdout, status zero and empty stderr in frozen-before/current native and C
executions. Ordinary JSON, C++-profile JSON, emitted C, manifest and embedded
source/IR/manifest remain byte-identical: fourteen payloads. Runtime and all
three lockfiles retain their identities.

## Acceptance

The serialized ordinary gate passes with
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13786 SKIPS=22`.
Rows 8528708-8542493 contain exactly the preceding 13,786 identities and
statuses: 13,764 passing, the same 22 skips, no additions, retirements or
flips. Native contributes 7,022 checks and C contributes 6,764. The sweep
takes 389 seconds. Compiler/converter/expand units pass 303/27/20, as do
formatting, strict Clippy and totality.

Fresh proof-local C++ build and corpus directories pass `slice-test` with
GCC 9.4/C++17: 168 generated executions, 167 native comparisons, 211 consumer
boundary cases, 100 runtime groups and four regex-helper I/O cases.
This reruns ordinary Linux acceptance, not Clang, Apple, sanitizer, coverage
or ARM campaigns. The nine accepted source/product/lock identities remain
unchanged through all acceptance work.

The maintained inventory and its three omission controls pass. All 290
structured Rust citations (230 unique) resolve in the current index.
Evidence, frozen products, mutation patches and exact preservation results
remain in the session's `files/cpp-frontend-program-properties-20261209/`.
