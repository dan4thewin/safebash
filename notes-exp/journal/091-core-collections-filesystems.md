title: Core language, collections and filesystem generation
date: 2026-12-09

# Core language, collections and filesystem generation

DG directed the next implementation focus: core language and
collections/filesystems. The AI extended the source-shaped consumer and
runtime under the existing DDs. This follows the
[validated-IR clarification](../decisions/DD16-current-main-and-structured-json-ir.md#validated-ir-boundary-clarified-2026-12-09):
the producer supplies a legal, valid program and checked facts. No replacement
frontend, native-free preparation prerequisite, native schedule replay or
consumer taint analysis was added.

The [capability manifest](../../sash-cpp/transpiler/README.md) lists the exact
admitted subforms. The [language owner](../tasks/cpp-language-completion.md)
and [whole-runtime owner](../tasks/cpp-transpiler-runtime-before-ir.md) remain
open; this is a substantial increment, not whole-language completion.

## Source-shaped emission

Bare/defaulted scalar `arg` and `getenv` preserve text, presence and default
selection separately. Present-empty input does not select a default. The
generated source-name adapter preserves counted names and first-match
environment lookup rather than applying the stricter public library's name
policy. Operands still evaluate in source order, including an eager default's
effects. Case conversion, joins, shape predicates, source-regex basename/
dirname and path helpers use runtime operations.

Shared list expansion covers splats, literal splat defaults/messages, require
and elision across admitted list positions. An explicit empty splat fallback
is one empty word; populated empty cells survive. Integer scalar/cell elision
retains rendered `0`, rather than using the library's integer-zero elision.
Generated required-value failure projects the public helper's status 2 onto
source status 1. Typed array construction and whole-array append build a
private batch; ordinary publication follows completion, while scratch expiry
precedes operand evaluation.

Argv fills, typed Array/args slices, collection/cell unset and collection
iteration are delivered. Slices count present ordinal positions, produce dense
copies, clamp large counts and snapshot before appending to a possibly aliased
destination. Actual checked binder and element types drive emission.
Map-key loops snapshot sorted keys and leave body reads live.

Source Array value loops are not the public library's live sorted-key range.
They advance by ordinal through the current population. A private generated
adapter retains a collection reference and ordinal, reacquires traversal and
copies the value after mutation; it keeps no invalidatable iterator. C++
storage remains deliberately sorted, while native retains insertion order.
The mutation fixture independently asserts both outcomes. Replacing this
adapter with public `values()` produces the wrong result and is a compiled
negative control.

Standalone and caught scalar/Array/Map test attests retain actual subjects and
predicate ownership. Collection predicates evaluate once per reached cell,
stop on first failure and pass on an empty collection. Predicate-binder types
come from agreeing checked reads and, when present, agreeing binding types;
the emitter does not guess a type from an absent row. Caught Boolean truth
sets numeric status 0/1 separately. Converting, discarded and forwarded
attests remain refused.

## Filesystem and directory ownership

The increment includes file predicates, `cpath?`, cwd lookup/change and
`mkdtemp [parent]`, defaulting to `/tmp`. Filename NUL checks precede missing-
file answers, including both binary operands. `-N` retains inclusive
whole-second comparison; `-nt`/`-ot` retain nanoseconds and missing-side rules;
`-ef` uses device/inode. Temporary-directory creation reserves result storage
before creating an owner-only directory. A caught creation failure publishes
this attempt's empty value; interruption still prevents receiving assignment.

`glob` and `rglob` share directory enumeration, descriptor ownership, path
construction, sorting and completed-batch publication. Glob has one basename
star, a literal directory prefix and the explicit leading-dot rule. Rglob
uses the actual C++ regex engine on basenames, without a glob dotfile filter.
Each pattern batch is sorted bytewise; source-order concatenation retains
duplicates. Empty pattern lists do not enumerate. No-match is success, not an
excuse to turn open/read/getcwd errors into empty output. No partial earlier
batch is published when a later pattern fails.

The enumerator relocates descriptors away from source reservations. A
noncopyable stream owner releases its descriptor exactly once; close failure
is not retried. Directory paths use actual cwd plus lexical dot/dot-dot
normalization and root clamping, not symlink resolution. Close precedes sort
and publication. Ordinary path errors remain recoverable and resource failures
remain fatal under the existing runtime boundaries.

Ten actual syscall-injection cases cover open/read EINTR, later open/read/
getcwd failure, stream-adoption failure, open/relocation descriptor exhaustion,
read allocation failure and stream-close failure. A baseline trace calibrates
each count with reserved source fds 3-9. The ownership checker rejects synthetic
missing/double-close traces, and a deliberately missed injection remains normal
success. These are Linux execution claims, not inferred Darwin evidence.

## Three coupled native repairs

The new legal corpus exposed three native defects, repaired here rather than
treated as target differences:

1. The checker treated numeric `argv N` value slices as out-array fillers,
   corrupting collection/type observations.
2. Reader classification also treated such offsets as target names, creating
   fictitious reader identities such as `"1"`.
3. Native caught Array/Map attests left `$?` stale. C already projected the
   predicate to status 0/1; native now does the same for caught forms.

A cross-pass unit pins the first two facts without a C++-private workaround.
The consumer's supplied native storage check admits the actual String handle
representation for typed collections while preserving strict scalar agreement.
Two dual-mode specs, `atteststatus.1/.2`, pin failed, passed and empty caught
collection status. The original native status output was `failed:0`,
`passed:1`, `empty:1`; repaired native and the existing C route give `1`, `0`,
`0`. No new language rule or wire version was selected.

An independent [capture-body splat guard defect](../../notes/tasks/bug-splat-check-skips-capture-bodies.md)
is backlogged. The invalid `$(echo ... @array)` fixture was replaced with a
legal function using iteration. IR acceptance alone does not legalize source
that an existing DD forbids; no scalar-codegen workaround was added.

## Controls and acceptance

Twenty source fixtures extend the corpus from 119 to 139. Frozen original-
consumer refusals cover their newly admitted forms in both translation and
`--check`. The original native cross-pass assertion fails, and independent
compiled omissions separately lose argv type classification, reader-target
classification and caught-attest numeric status. The status omission turns
exactly the two new native specs red; C remains green. Restoration passes
561 taint checks in each mode and the selected cross-pass assertion.

Five compiled consumer controls independently remove collection-handle storage
acceptance, source-ordinal traversal, caught-attest numeric status, supplied
predicate-binding type agreement and empty-splat fallback. Each fails its
predicted case. The restored private consumer passes all fourteen cases and
returns to its same-path positive hash. Two runtime omissions remove the
multiple-star guard or publish a partial earlier batch; each fails its exact
runtime assertion. The restored private runtime passes all 106 groups and
returns to its same-path positive hash. No private source mutation remains.

The ordinary Linux GCC 9.4.0/C++17 `slice-test fault-test` campaign passes:

| Evidence | Count |
|---|---:|
| Source fixtures | 139 |
| Generated C++ executions | 196 |
| Native comparisons, with explicit target differences | 195 |
| Consumer boundary cases | 265 |
| Actual regex-helper I/O cases | 4 |
| Runtime groups | 106 |

The ordinary native gate passes `NEW=4 FLIPS=0 RETIRED=0 TOTAL=13794 SKIPS=22`,
rows **8639024-8652817**, in a 393-second sweep. All 13,790 preceding identities
retain their status; only the four new `atteststatus.1/.2` mode IDs are added.
No retirements, flips, ghosts or plan mismatches occur. Unit counts are
307/27/20. The touched native functions meet the live complexity rubric
without a bypass.

The reader classifier was flattened after accepted C++ corpus generation.
The actual accepted producer was therefore frozen separately, not relabeled
as the final rebuilt compiler. The final compiler re-exports all 139 frozen
sources using their recorded absolute path spellings and yields byte-identical
JSON and stderr. The two removed exec-path fixture scripts were recreated
exclusively and removed with inode/content checks; no existing shared path
was overwritten. The frozen manifest and all 417 source/JSON/C++ payloads
remain unchanged. Forty-seven other source/product/lock identities match the
pre-flattening positives.

## Evidence corrections and remaining scope

Early invalid attest fixtures, a guessed regex exception type and the initial
global-sort/dedup rglob expectation were test assumptions, not product rules.
DD131 requires per-pattern sorting and duplicates. Predicate mutations first
hit earlier ownership/evidence guards; corrected controls reach the intended
typed-binding check. The fd probe was calibrated from actual syscall traces,
not assumed allocation numbers. An unused predicate-binder source is rejected
by the producer, so it cannot justify fabricating a checked type.

A misplaced private restoration, an incorrect assumption that standalone
failing spec files exit zero, and a nonexistent runtime-test build target were
corrected before the accepted restored runs. An execution-record object/list
read mistake changed no evidence. Earlier failed attempts are retained rather
than rewritten. The ad hoc optimized `Child::finish` warning reproduces on
the unchanged baseline too; the normal configured build is the accepted one.

String substring and arithmetic modifiers/calls, scalar/cell compound
assignment, remaining typed collection construction/conversion and keys
fillers, converting attest, `-t`, self-tail calls, generated signals and ERR
attempts remain explicit limits. The
[uniform-flow/prompt-EXIT owner](../../notes/tasks/uniform-caught-attest-prompt-exit.md)
and immediate failed-attest timing question remain separate. Neither was
selected or implemented here.

Earlier Apple/Clang/sanitizer campaigns and journal 088's 119-input empty-
native-evidence proof remain historical, not silently extended to this
increment. No new coverage or ARM/QEMU campaign ran. Handwritten examples and
protected main/reference checkouts remain separate. Private evidence is in
the session's `cpp-core-collections-20261209/`, including frozen products,
the accepted corpus, actual traces, compiled controls, gate accounting and
final-producer reconciliation.
