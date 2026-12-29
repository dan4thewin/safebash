title: "Non-executing redirects on value-splitting read reach the native SplitValue invariant"
status: open
priority: P2
kind: bug
component: [sash]
rc: want
depends: []
gates:
  - "The real CLI handles attached literal and nonliteral non-executing redirects on read SOURCE TARGET without a panic, including condition and ordinary statement positions."
  - "Preserve source-value evaluation before redirect targets, ordered setup, body failure boundaries, and ordinary/scratch publication."
  - "Add focused native/C source regressions and prove them against the before compiler and a repair reversion."

## Evidence, 2026-12-05

Found while extending the independent C++ consumer's parent readers on
`cpp-current-main-integration`, based on `3148713b`. The native compiler
and runtime are unchanged by that increment.

```sh
str data=one
array records=(kept)
read $data records < /dev/null
echo "$(len records)"
```

Native compilation, `--emit-c`, and `--emit-ir` panic with exit 101.
The same native compile also fails on the immutable before compiler:

```text
ICE: 1 redirect(s) reached an instruction that cannot carry them
```

The instruction is `SplitValue`, not an fd-backed `ReadArray`. A separate
`if read $data records < missing/file` control also panics before export.
The same stdin form without SOURCE is a different operation and does not
reproduce this invariant failure.

`transform::statements::attach_redirects_to_last_inst` accepts `ReadArray`
and `ReadLine`, but explicitly refuses `SplitValue`. The read source
materializer already has a scoped redirect route for executing operands;
the literal-target path still reaches this attach-to-instruction route.
Repair that routing without inventing a new source rejection or changing
the evaluation-order contract.

The completed [computed read-source repair](bug-read-source-capture-unlowered.md)
retains its own result; this is a distinct attached-redirect shape, not a
reopened command-substitution lowering claim.

Source, diagnostic, and immutable-before evidence are retained in the session
cohort `files/cpp-parent-readers-20261205/`. No native repair is included in
the C++ reader increment, and no generated common-contract assertion claims
that this crashing source form was admitted.

## Broader target shape, 2026-12-05

The subsequent ordering increment at `7ff1d48b` also reaches the same
SplitValue invariant with a nonliteral, non-executing `${path:-reader.out}`
target. Thus the title's former literal-only description was too narrow;
the stable task slug is retained. The scoped route used by an executing
array-index target works, but choosing it in a C++ acceptance fixture is not
a native repair or proof that every value-read redirect is admitted.

The rejected source and diagnostic are retained under session
`files/cpp-command-redirect-facts-after-7ff1d48b/ordered-new-sources/reader-argument-order/source-rejected.sb`.
Cover both literal and parameter/default targets when repairing the shared
routing; keep source evaluation before setup and operand failures outside the
recoverable setup boundary.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: the ICE persists in native, --emit-c and --emit-ir
(rc 101) at transform/statements.rs:721: "1 redirect(s) reached an instruction
that cannot carry them — SB4046 … SplitValue". The `< /dev/null`, `if read
$data records < missing/file` and `"${path:-reader.out}"` variants ICE the
same way.
