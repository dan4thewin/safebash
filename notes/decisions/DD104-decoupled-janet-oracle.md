title: DD#104 — Decoupled, inert compiler capture
status: accepted
depends: [DD15]
supersedes: DD15

1. `--emit-ir` emits inert, versioned JSON; an independent consumer reads
   that capture as a separate program without importing compiler internals.
   The current format is version 12; Janet versions 1-5 are historical.
2. Emit every source-shaped IR node exhaustively, without wildcard fallbacks.
   Tags name structural nodes. A separate linked fact layer retains actual
   compiler answers, not exporter-private inference or executable SSA.
3. Consumers must refuse unsupported versions, unknown tags, missing required
   facts and unsupported constructs. Preserve source identities, honest
   origins, spelling/order, exact integers and absent/empty distinctions.
   Compound updates keep one index and their operator/RHS; commands keep
   explicit best-effort markers; C-style loops keep all four sections.
4. Optional EXIT and ERR bodies have separate fields; absent differs from empty.
5. IR export reaches the shared SSA taint backstop. Existing taint bypasses
   retain their scopes and are recorded as bypasses, not successful checks.
   `--manifest` retains its earlier admission boundary.
6. Producer-filesystem resolution and native Linux lowering observations are
   qualified; unavailable signal planning is explicit. Regex syntax may be
   deferred through the IR-only `--skip-regex-validation` route, with actual
   literal validation in the consumer's selected engine and shared `r?`
   proof remaining in the frontend. No regex certificate or check-history
   protocol is required. Existing provenance does not authenticate edited JSON.
7. `--emit-ir` is the IR's only output. Native binaries do not embed it
   (DD109, 2026-12-23); `--emit-ir` on a binary's extracted source recreates
   it, given the build's IR-relevant options.

---

Settled with DG 2026-09-12.

The Janet backend remains **removed from the compiler**. The oracle idea is
not abandoned — it is *decoupled*. The September decision deferred the
independent oracle to post-beta; it did not retain an in-tree backend.
The current C++ integration instead consumes the inert capture through the
separate [DD16 roadmap](../tasks/cpp-current-main-roadmap.md).
Its producer uses JSON plus checked facts; that does not make the consumer
part of the native compiler.

DD#15 is superseded. Its core claim — two independent implementations
agreeing is epistemically stronger than one implementation matching a
reference — is not repudiated. What changed is *where the second
implementation lives*.

## Why

The oracle stopped paying for itself, and the numbers were unambiguous
once measured rather than assumed:

| mode | passing | failing | skipped |
|---|---|---|---|
| native | 2095 | 0 | 0 |
| c | 1920 | 0 | 27 |
| **janet** | **1366** | **41** | **540** |

Three facts together:

1. **It was not gating.** Those 41 failures are permanently tolerated —
   every sweep report for months reads "41 failing (all janet,
   unchanged)", and the pre-commit hook checks fmt, clippy and
   complexity, never janet. An oracle that cannot fail a commit is not
   an oracle; it is a report nobody reads.

2. **It taxed every new feature anyway.** 540 skips and **300
   `in_modes native,c` guard sites** across 28 spec files exist solely
   to route around janet. The skip ratio sat at **27.7–28.0% on every
   commit sampled** — a flat ~28% surcharge on new spec work, not an
   accelerating one, which is worse than it sounds: a constant rate
   never argues for itself and never goes away.

3. So the project was **paying the coupling cost without collecting the
   benefit.** That asymmetry, not the failure count, is the decision.

DG: *"every change seems to yield more janet bugs/gaps."*

## What the 41 failures actually were

Not noise, and worth recording because a restart should not rediscover
it. Thirteen are DD#56 signal specs; `cf.f9/f10/f12/i2` are the genuine
control-flow gaps. Together they confirm the 2026-08-16 diagnosis in
[the historical primitive-library task](https://github.com/dan4thewin/safebash/blob/6e99b1f1845a7159b0ba5dd33b745d13c1bf2403/notes/tasks/janet-rt-primitive-library.md):
the backend re-implemented
leaf primitives inline (spawning fake `getpid`/`read`/`regex` commands)
instead of calling a real primitive library. That task file also names
the exact trigger for this decision — "only if janet's purpose shifts
from oracle to portable execution target" — which is the fork this DD
takes the other side of.

## The capture

`--emit-ir` emits **data, not a program**. The original Janet comparison
explains why this boundary matters even when data resembles executable code.

- `--janet` emitted *semantics* — "what the program does", idiomatic and
  readable beside the sash. Correct semantics for 34 node types is a
  large, permanently-owed debt.
- `--janet-map` emitted *structure* via `sash/*` **macros** — "how the
  program parsed". Better, but a macro is a program: the consumer's
  preamble must match the compiler's vocabulary exactly, or it breaks.
  It also still had semantics to defer, and so still emitted
  `(sash/TODO stmt:arith-test)` — it could not render a 7-line program.
- `--emit-ir` emits structure as **inert data**, now JSON, with checked
  interpretations in a separate fact layer. There is no executable preamble
  to match. A consumer can decode the data without executing it, but must
  explicitly understand its schema version before interpreting it.

Inertness buys the decoupling. The original structural capture was exhaustive
without implementing another backend. Version 6 preserves that property;
its explicit unavailable capabilities do not imply target execution support.

Two properties are load-bearing, and a change that breaks either is a
bug, not a refactor:

- **Exhaustive, with no `_` arm anywhere.** Including the two halves of
  the `expr` split, which name each other's variants explicitly. Adding
  an IR variant is a compile error at every site that must learn about
  it — never a silent omission. A capture that quietly drops a node is
  worse than no capture.
- **Tags are IR node names, never an interpretation.** `attest` remains
  a `command`, not an `attest` structural tag or a runtime-call template.
  Resolved targets, operand roles and checked result contexts belong in
  linked facts; the consumer need not infer those answers again.
  (Note also that `bless` is dead vocabulary —
  zero source hits; DD#15's amendment text predates the rename. It
  should not be resurrected.) Keeping this layer judgement-free is
  what separates source structure from its checked interpretation.

`ir_version` is stamped so a consumer refuses a capture it does not
understand, rather than misreading it.

## Historical Janet schemas

DD#128 introduced **`:ir-version 2`**: optional terminal bodies in
`:exit-block` and `:err-block`, replacing `:end-block`. An empty declared
handler remains distinct from an absent handler.

The indexed-update repair advanced the capture to **`:ir-version 3`**
(2026-11-13). An arithmetic cell update keeps its operation in the assignment's
`:op`: `:add`, `:sub`, `:mul`, `:div`, `:mod`, `:bit-and`, `:bit-or`,
`:bit-xor`, `:shl` or `:shr`. The assignment contains one `:index` and the
original `:value`, not a second index inside a synthesized RHS cell read.
Postfix `++`/`--` use `:add`/`:sub` with arithmetic literal 1. Ordinary
assignment and `+=` keep `:set` and `:append`; scalar arithmetic mutations
retain their existing expanded representation.

**DD136** advances it to **`:ir-version 4`**. Each
command has a `:best-effort` boolean: true for `: function args...`, false
for ordinary commands, including bare colon. The command still names the
actual function and retains its ordinary arguments and redirects. A consumer
must not interpret a resultless attempt as a normal call or ignored data.

The C++ integration's source-retention prerequisite advances the capture to
**`:ir-version 5`** (2026-12-01). A C-style loop is
`{:kind :c-for :line N :init [...] :condition [...] :update [...] :body [...]}`.
An omitted header clause is an empty list, including the condition: the
synthetic true used for execution is not source text. Clause arithmetic
still uses the existing parsed and normalized nodes. DD68 defines the
shared continuation semantics.

Schema 5 retained the compound-update, handler and attempt fields in both
standalone and embedded artifacts. That interim structural milestone did not
deliver the JSON producer.

## JSON schema 7

[Experiment DD#140.16](DD140.16-current-main-and-structured-json-ir.md)
selects one readable JSON format in place of Janet. The
[wire reference](../../docs/IR.md) documents the full structural and fact
vocabulary, joins, ordering, qualifications and an actual-source example.
The producer uses `serde_json`, explicit total renderers, exact signed
integers, deterministic pretty output and a final newline.

The retained preparation package supplies readable/bound source, lexical
owners/references, actual checked scalar/collection types and signatures,
resolved operations, result kinds, acquisition/input observations and native
lowering observations. Unknown or unqueried facts stay distinct from known
empty answers. No exporter-private naming, typing or taint analysis substitutes
for those shared producers.

DG selected **"use the backstop"** on 2026-12-02. IR serialization follows
the shared SSA taint verifier, retaining `--no-taint-cst` and `--no-taint`
with truthful provenance. Native/C admission is otherwise unchanged;
manifest remains on its earlier path. ~~The driver prepares artifact text
once for stdout or native embedding. Extraction remains a verbatim read.~~
The driver renders the IR text once, for stdout; binaries have not embedded
it since 2026-12-23 (DD109).

The supplemental lowering facts are not a complete CFG or portable signal
plan. JSON7 removes the former regex dialect/proof placeholders: DG's
2026-12-04 boundary keeps source proof checking in the frontend and delegates
literal syntax through `--emit-ir --skip-regex-validation` to the consumer's
selected engine. Ordinary native/C and default export remain unchanged.
Later JSON versions are listed in the wire reference; version 10 follows
DD#139, which gives a capture one producer statement instead of a body,
version 11 lists DD#139 rule 6's isolated `$(exec f)` captures, and version
12 adds DD#141's named function parameters.
Consumers must refuse missing required capabilities
and unsupported nested constructs rather than treating recognized JSON as
permission to execute. The independent generated C++ slice remains a
separate acceptance obligation, not a consequence of a passing JSON producer.

## Where the old code went

Tag **`janet-babel`** (annotated, pushed) is the last commit with the
backends intact. It is a quarry, not a branch — the tag message inventories
what is worth mining. In short: `emit_janet.rs` (~2400 lines) is the
closest thing to a specification of sash semantics in a second language,
and its 1366 passing specs are evidence most of it is right;
`emit_janet_map.rs` holds the `sash/*` vocabulary; the ~300 `in_modes`
guard sites document exactly which constructs janet never reached.

**Do not branch from `janet-babel` to continue the old design.** The
point of `--emit-ir` is that the next attempt consumes a capture instead
of living inside the compiler.

At DG's request, the 32 deferred Janet task records were removed on 2026-11-16.
[Journal 638](../journal/638-backlog-retirement-and-closeouts.md) records
that cleanup; the full records remain retrievable in the
[pre-cleanup task snapshot](https://github.com/dan4thewin/safebash/tree/6e99b1f1845a7159b0ba5dd33b745d13c1bf2403/notes/tasks).
This retires the old backlog, not the independent post-beta oracle idea
or the inert `--emit-ir` contract. Earlier journals' task names are
historical references to those retained Git records.

## Consequences at adoption (2026-09-12)

The task counts and C-task statuses below describe that adoption, not the
current backlog.

- Removed: `emit_janet.rs`, `emit_janet_map.rs`, `sash/janet/sash-rt.janet`,
  `sash/tests/janet_tests.rs`, the `--janet`/`--janet-map` flags, and the
  janet `SASH_MODE`.
- The spec suite carries **no janet dependency**. Specs 104.1–104.4 pin
  the `--emit-ir` surface and shape by string-matching the output; they
  deliberately do not shell out to janet.
- The emitter's parseability is verified **over the whole corpus, not
  per-commit**: 1974 emissions, every one parsed by janet.
- 24 janet-only task files move to `deferred`, pointing here. Six
  `c-janet-*` / `cjanet-*` tasks are **rescoped to c-only, renamed `c-*`
  and stay `ready`** — those are real c-backend gaps, visible as 27
  c-mode skips, and they do not go away with janet. (A seventh was
  already `done`.)
- `oracle_tests.rs` and `sash/src/oracle.rs` go too: despite the neutral
  names, both are janet — the file compiles to janet, runs it, and
  compares against bash. Nothing else used them.
- `spec/cli.sh`'s `cli.13` — "the usage text covers every advertised
  flag" — failed on the removal, which is exactly what it is for.
