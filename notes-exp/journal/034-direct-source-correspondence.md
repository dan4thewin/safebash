# Direct AST identity without invented source precision

**2026-12-01.** DG selected direct AST metadata rather than a parallel
structural-path correspondence index. The AI implemented that prerequisite
on `cpp-current-main-integration`, following retained resolver ownership in
`c955d2d3`. This is not a language change, JSON delivery, or main adoption.

## Metadata travels with the node

Statements, expressions, arithmetic, tests and real bodies now share a
metadata-bearing `Node<K>` carrier. Declaration targets retain the same
source record. Parsing assigns deterministic IDs once, before command or
lexical resolution. Clones and source-preserving rewrites retain them.
The IDs describe occurrences within one parse, not persistent identities
across source edits or an execution-order promise.

Canonical traversal visits main, EXIT and ERR, including command heads,
defaults, indices, captures, arithmetic and tests. Real structural bodies
remain distinct from inline statement lists; no fictitious body node is
introduced around a pipeline stage or wrapper. Omitted C-for clauses have
identified generated empty bodies; an explicitly empty handler has its
actual source range, and an absent handler remains absent.

Diagnostic `Span` is separate from `NodeSource`. Origins are exact half-open
line/byte-column ranges when the scanner retains the original extent,
enclosing locations for reconstructed text, or generated. Arithmetic's
positionless token stream does not gain invented offsets. Exact re-lexed
capture ranges survive UTF-8 prefixes; reconstructed arithmetic captures
remain enclosing. These are byte columns, not absolute byte offsets.

Existing structural equality remains unchanged: statement/word comparison
still includes diagnostic spans, while arithmetic/test/body comparison uses
the old structural content. Metadata does not change those comparisons.
Lowering-only synthetic nodes have no source ID.

Resolver owners now link directly to the main body, function definition,
capture expression or attest statement that owns them. Globals remain shared
across main/EXIT/ERR, and structural loops/branches add no scope. PATH
resolution records the original command spelling while changing only the
head's expression kind; replacing the whole head would lose correspondence.

This migration necessarily touches parser, canonical walkers, validators,
lowering and both artifact/backend adapters. Twenty touched functions needed
small flattening/helper extractions to meet the unchanged complexity rubric.
Pratt precedence and cursor consumption, traversal order, and binary-test
operand construction order are preserved. No new private recursive walker,
gate exemption, runtime change or source-admission policy was introduced.

## Independent checks

Three new API tests and extended existing ownership assertions pin the
cross-pass contract:

- An independently counted fixture has exactly 43 nodes: eleven bodies,
  eight statements, twelve expressions, three arithmetic nodes, six tests,
  and three declaration targets. Its IDs are unique and contiguous.
- Exact UTF-8/re-lexed capture extents differ from reconstructed arithmetic
  origins. Generated omitted clauses differ from explicitly empty handlers.
- Repeated parsing, cloning, PATH resolution and lexical binding preserve
  IDs/origins. Actual checked bindings retain their owners; independently
  selected function, capture and predicate nodes match the owner links.

Five separately compiled mutations establish that these assertions detect
loss, rather than merely executing the metadata code:

| Mutation | Observed failing assertions |
|---|---|
| Omit arithmetic source-node visitation | Node census and origin/ID tests |
| Label reconstructed text as an exact range | Origin honesty test |
| Drop non-global owner-node links | Binding-owner join and correspondence |
| Stop retaining the original PATH-command spelling | Original-spelling assertion |
| Replace the resolved command head with a fresh expression | ID/origin correspondence despite retained spelling |

Every mutation is restored independently. The final source, ordinary compiler,
runtime archive and both local locks match the frozen positive identities.
The old compiler has no metadata API; failure to compile a new API test
against it would not be behavioral negative evidence.

Two legal real-CLI fixtures run before and after in native and C modes.
The ownership fixture covers same-spelled locals, globals, nested/sibling
captures, predicate binders, discards and handlers. The control-flow fixture
covers C-for continuation, integer captures/sexprs, nested tests, a ternary,
signed minimum and a PATH-resolved command. All eight executions give their
independently expected stdout, status zero and empty stderr. On identical
source paths, both `--emit-ir` and `--emit-c` outputs are byte-identical.
The artifact is still Janet schema 5.

## Gate and remaining work

The ordinary preservation gate passes with
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13678 SKIPS=13`: rows `7910074-7923751`,
6968 native and 6710 C checks, 13665 passing and thirteen existing skips.
The sweep took 373 seconds, with no failures, ghosts or plan mismatches.
An independent exact comparison against baseline rows `7896396-7910073`
finds no changed, added or retired identities/statuses. All sixty frozen
source/compiler/runtime/lock identities still match after the gate.
The ordinary Rust runs pass 250/27/20 tests; strict Clippy and totality
also pass. Twenty touched-function violations were repaired rather than
bypassing the unchanged complexity rubric. Publication uses the ordinary
commit and push hooks.

The inventory checker now names `ArithExprKind` and `TestExprKind`, the
actual variant authorities behind the metadata-bearing aliases. Its
57-family/192-token/14-fact/12-position inventory and three omission controls
pass; all ninety Rust symbol citations and 315 local documentation links
resolve. The inventory distinguishes delivered correspondence from the remaining
context-owned args/A-E, scratch construction/mutability/private lifetimes,
occurrence types, complete targets/roles/channels and serialized owner links.
The [shared-facts task](../tasks/ir-checked-source-facts.md) remains open,
as do runtime alignment, JSON production and the independent generated slice.
