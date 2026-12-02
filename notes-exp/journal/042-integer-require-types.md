# Integer require dispositions retain their subject type

**2026-12-02.** Continuing DG's authorized current-main transpiler roadmap,
the AI reached the existing
[`bug-expr-type-int-disposition`](../../notes/tasks/bug-expr-type-int-disposition.md)
while tracing the actual shared conversion/type authorities. This bounded
native prerequisite follows `279c248b` on `cpp-current-main-integration`.
DD30 and DG's DD89 explicit-conversion ruling already settle the correction;
no new language decision was needed.

## Correct the authority before retaining its answer

`parameter_expansion_type` preserved the subject's type for `:-`, but
classified every `:?` expression as String. It therefore rejected valid
integer assignments and integer sinks, admitted integer values into string
contexts, and inferred string concatenation for later `+=` writes.
It also falsely claimed a concrete String type for a required element of
an unconstrained collection slot.

The repair adds `:?` to the existing type-preserving arm. The same binding
lookup supplies known scalar/element types and unknown-slot answers to all
callers. Forwarded slots and nested captures need no separate special case.
No lowering, runtime require trigger, elision behavior or return-conversion
exception changed. In particular, zero remains representable through an
integer require expression; a string subject does not become an integer
merely because its destination expects one.

The existing unknown-slot retention API test now includes a required slot
element. This is a cross-pass metadata invariant, not a second source-behavior
test. The end-to-end correction belongs to five fresh `intdisp.1`-`.5`
checks in `spec/types.sh`:

- typed assignment, braceless spelling, integer zero and an exit value;
- inferred integer assignment followed by arithmetic `+=`;
- rejection of a whole required integer in a string test;
- forwarded integer array/map cells, a collection initializer and a capture;
- rejection of a required integer slot element as a string initializer.

## Evidence

The original compiler fails exactly those five new checks in each backend;
all 518 pre-existing type checks pass. The extended API test fails because
the required unconstrained slot is recorded as String; the other selected
retained-scalar test passes.

After the repair, all 523 type checks pass in native and C, and both selected
API tests pass. Removing only the new `:?` classifier alternative from the
final source and recompiling independently reproduces exactly the same five
source failures per mode and the unknown-slot API failure. Restoring it and
rebuilding reproduces all nine frozen positive source/spec/compiler/runtime/
lock identities, including the compiler's exact bytes.

Every historical owner gate was also executed through the real CLI in both
modes: d1/e4/e5/e6/d4/d5 reject with SB4030; d6 prints `6`, k4 prints `[5]`,
and x1 exits 5. A handled x3 integer return still returns 5.
The first private result-framing attempt treated the compiler's success
banner as part of the numeric return-code field. Separating compiler stdout
from the four result fields fixes that probe; no product change was needed.

The ordinary serialized gate passes
`NEW=10 FLIPS=0 RETIRED=0 TOTAL=13714 SKIPS=13`, rows
`8019586-8033299`: 6986 native passes, 6715 C passes and the same 13 C skips.
The sweep takes 373 seconds, the complete command 393.83 seconds.
Rust unit counts remain 267/27/20. An independent comparison with accepted
rows `8005882-8019585` preserves all 13704 prior identities and statuses,
adds exactly `intdisp.1`-`.5` in both modes and retires nothing.
There are no failures, ghosts or plan mismatches.

Evidence is in the session's `files/cpp-checked-interpretations-20261202/`:
the baseline and original compiler reference, focused before/current/reversion
results, frozen positive compiler/identities, historical owner-case results
and ordinary gate.

## Still open

The native bug owner closes on this integration branch, not on main.
[`bug-return-status-string-operand`](../../notes/tasks/bug-return-status-string-operand.md)
still owns removal of the string-disposition return exception, explicit
conversion migration and its remaining numeral/producer work.

The [shared-facts owner](../tasks/ir-checked-source-facts.md) remains open
for full element/arithmetic/conversion interpretation and the remaining
channel, capture, descriptor, validation and driver-package joins.
The intermediate artifact is still Janet schema 5. Runtime alignment,
canonical JSON, the independent Rust consumer and generated C++ acceptance
remain active work under the same authorization.
