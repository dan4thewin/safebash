title: Preserve recognizable source names in C++
status: open
priority: P1
kind: work
depends:
  - cpp-first-generated-slice
gates:
  - "ordinary source function and binding spellings survive generation"
  - "keywords, reserved identifiers and generated-name collisions remain unambiguous"
  - "canonical identities and lexical ownership still determine every reference"

# Preserve recognizable source names in C++

Part of [readable-oracle rehabilitation](cpp-readable-oracle-output.md).
The emitter currently turns `expire_logs` into `f36_expirex5flogs` and
prefixes every binding with an ordinal. Source identities must remain
authoritative internally without obscuring ordinary emitted names.

- [ ] Allocate names from supplied source spellings and checked ownership.
  Preserve underscores and legal names; disambiguate only actual C++ or
  generated-symbol conflicts.
- [ ] Cover C++ keywords/reserved identifiers, source names resembling
  generated temporaries or parameters, and distinct lexical bindings.
- [ ] Reserve generated names against source names, including capture-local
  and predicate-local bindings. Never assume a source prefix is unavailable.
- [ ] Keep ordinary reusable local names in distinct C++ scopes where safe.
- [ ] Assert the actual generated spellings and execute collision cases,
  including calls and nested captures, through the real serialized boundary.

Do not derive binding identity from a sanitized name or change source naming
rules to simplify C++ generation. A different C++ spelling is not a new
source binding or a reason to reset storage.
