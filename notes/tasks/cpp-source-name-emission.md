title: Preserve recognizable source names in C++
status: done
outcome: pushed
priority: P1
depends:
  - cpp-first-generated-slice
gates:
  - "ordinary source function and binding spellings survive generation"
  - "keywords, reserved identifiers and generated-name collisions remain unambiguous"
  - "canonical identities and lexical ownership still determine every reference"
original-path: "notes-exp/tasks/cpp-source-name-emission.md"

**Adoption context (2026-12-17).** This task keeps its recorded disposition
and owns the same component work in `notes/tasks/`. [Journal 724](../journal/724-cpp-main-adoption.md)
records main integration and successful IR10 acceptance. Measurements
below are historical, not renewed acceptance. [DD139](../decisions/DD139-capture-single-producer.md)
supersedes anonymous-capture requirements; its isolated `$(exec f)` ~~remains
pending under capture-exec-fork~~ is native since
[capture-exec-fork](capture-exec-fork.md) (journal 725). JSON11 lists it in
`isolated_captures`; the C++ consumer refuses it until
[cpp-language-completion](cpp-language-completion.md) delivers it.

# Preserve recognizable source names in C++

Part of [readable-oracle rehabilitation](cpp-readable-oracle-output.md).
The previous emitter turned `expire_logs` into `f36_expirex5flogs` and
prefixed every binding with an ordinal. Source identities must remain
authoritative internally without obscuring ordinary emitted names.

- [x] Allocate names from supplied source spellings and checked ownership.
  Preserve underscores and legal names; disambiguate only actual C++ or
  generated-symbol conflicts.
- [x] Cover C++ keywords/reserved identifiers, source names resembling
  generated temporaries or parameters, and distinct lexical bindings.
- [x] Reserve generated names against source names, including capture-local
  and predicate-local bindings. Never assume a source prefix is unavailable.
- [x] Keep ordinary reusable local names in distinct C++ scopes where safe.
- [x] Assert the actual generated spellings and execute collision cases,
  including calls and nested captures, through the real serialized boundary.

Do not derive binding identity from a sanitized name or change source naming
rules to simplify C++ generation. A different C++ spelling is not a new
source binding or a reason to reset storage.

Completed on `cpp-current-main-integration`; see
[journal 724.097](../journal/724.097-readable-source-names.md). The scoped allocator,
generated-program namespace, qualified source calls and header-macro hygiene
preserve ordinary spellings without changing checked identities or ownership.
Two inert fixtures execute against independent native/C++ expectations; the
actual-name assertion fails on the frozen original consumer. Fresh acceptance
passes 153 fixtures, 231 generated executions and 292 boundary groups, alongside
the unchanged 13,853-check native gate. Expression materialization, function
signatures and control-flow scaffolding retain their separate owners.
