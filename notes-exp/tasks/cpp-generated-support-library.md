title: Move generated C++ support into the library
status: done
priority: P1
kind: work
depends:
  - cpp-first-generated-slice
gates:
  - "generated translation units include shared support instead of copying its definitions"
  - "source adapters retain their distinct status and ownership contracts"
  - "generated execution and packaging work with the matching runtime headers"

# Move generated C++ support into the library

First bounded implementation under
[readable-oracle rehabilitation](cpp-readable-oracle-output.md).
At the start, `transpiler/src/support.cpp` contributed 190 lines to every
program, including helpers unused by that program.

- [x] Move reusable definitions into a matching runtime support header,
  retaining source adapters separately from public host-library semantics.
- [x] Emit the include and program, not another copy of that implementation.
- [x] Preserve state ownership, source status projections, capture completion,
  redirect cleanup, reader transfers and source-ordinal collection traversal.
- [x] Account for the new header in generated artifact provenance and the
  existing build/replay workflow.
- [x] Pin the actual output boundary, demonstrate the original emitter fails
  that assertion, and execute the existing generated corpus after the move.

This is packaging, not an execution-model or public-runtime ABI change.
Do not silently replace source adapters with similarly named library helpers
whose contracts differ. Removing this preamble is not sufficient to close the
overall readability owner; expression expansion and mangled names remain.

## Delivered, 2026-12-11

`include/sash/source.hpp` owns the unchanged adapters; default output now
includes it. All 151 frozen inputs preserve their program bodies, and fresh
C++17 generation/execution passes. Removing the header from a private copy
of the fresh provenance inventory produces the expected replay refusal.
[Journal 096](../journal/096-readable-oracle-rehabilitation.md) records the
before-control, complete acceptance and inspection-only example reduction
from 358 to 170 lines.
