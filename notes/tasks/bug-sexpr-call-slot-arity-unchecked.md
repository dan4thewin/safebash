title: "bug: a sexpr call of a slot function escapes the slot-arity check"
status: done
priority: P1
kind: bug
depends: []
gates:
  - "`fn f -> int { int n=$(len A); return $n }; echo $(( (f) ))` is SB5066"
  - "the same under an arithmetic subscript index, `$(( a[(f)] ))`"
  - "the advice does not say `pass it with =name`: a sexpr cannot pass a collection (`$(( (f =x) ))` is SB4020), so it says to capture first, `int n=$(f =x)`"
  - "`int k=$(f)` and a bare command `f` keep their SB5066"

## Repair on the integration branch, 2026-12-02

Implemented on `cpp-current-main-integration`; native main is unchanged.
`check_stmt_call_args` applies the existing required-slot checker to the
resolver's canonical interpreted arithmetic-call walk, with zero collection
actuals. This includes bare integer-function names, explicit sexprs, indices,
conditions and nested calls, without interpreting intrinsic literal operands
as calls or inheriting the enclosing function's slots.

The diagnostic is SB5066 with advice to capture the call and its collection
arguments in `$(...)` before using the integer in arithmetic. Existing
command/capture advice and DD100's nonaliasing/signature contracts remain.
The mixed command/arithmetic case now receives this earlier diagnostic,
replacing `sx.38` with fresh `callslot.9`.

`callslot.1`-`.6` and `.9` fail against the frozen pre-change compiler in
both native and C. All pass after repair; independently removing only the
arithmetic guard reproduces exactly those failures. `.7` preserves intrinsic
literal meaning; `.8` preserves a legal collection capture followed by
arithmetic. The complete files pass 186 and 484 checks per mode.
[Experiment journal 040](../../notes-exp/journal/040-retained-call-bindings.md)
records the coupled retained-call work and ordinary acceptance gate.

## Historical evidence, 2026-10-29 and 2026-11-02

The following measurements and examples are retained as history, not fresh
executions. In particular, the nested example's colon-argument syntax has
since been retired.

A function whose body uses a collection slot needs every call to pass the
collection (DD100). SB5066 enforces that for a command call and a capture,
but a sexpr call in arithmetic then got no check:

```
fn f -> int { int n=$(len A); return $n }
echo $(( (f) ))
```

| Probe | Form | native | C |
|---|---|---|---|
| v4t | `$(( (f) ))` | ICE `undefined arrlen: A` (codegen/types.rs:284) | prints `4294939979` |
| v4 | `$(( a[(f)] ))` | same ICE | prints `0` |
| v4c | `int k=$(f)` | SB5066 2:9 | SB5066 2:9 |
| v4p | bare `f` (a string fn) | SB5066 2:1 | SB5066 2:1 |

Measured the same on the pre-F5 binary (2320434), on journal 544's
tree, and on the batch-531 branch (whose C prints `4294939947`). So this
is pre-existing, and the branch did not fix it.

Cause: validate.rs `check_call_args_in` → `check_one_call_args` →
`check_slot_arity` visits only `StmtKind::Command` calls, never an
`ArithExpr::FuncCall`. type_check's one-signature check ("called with both
1 and 0 collection arguments", SB4030) catches the sexpr call only when
another call passes a collection (journal 544's p3, spec sx.38). With no
such call there is nothing for it to compare against.

The original proposed direction was `ir::walk_arith_funccalls` (journal 544).
The delivered repair instead uses the interpreted resolver walk, which also
recognizes bare calls and prunes intrinsic word operands. It preserves the
same shared-walker requirement rather than adding a private traversal.

Rechecked during W1b-2 (2026-11-02, journal 559), on 685ea2f1 and the slot
summary implementation. The top-level example still ICEs natively;
`--emit-c` still succeeds. The same holds for a call inside a function:

```
fn inner -> int { : "${A[0]}"; return 7 }
fn outer -> int { : "$(len A)"; return $(( (inner) )) }
argv 1 a
int n=$(outer =a)
echo "$n"
```

The native error is `undefined array: A`, not implicit inheritance of
outer's collection. Generated C was not executed in this recheck. A mixed
command-capture/arithmetic call still gets SB4030 ("both 1 and 0 collection
arguments") in both compilers and both modes. No changed arity verdict or
new lost taint check was observed. W1b-2's mapper tolerates missing actual
arguments without inventing slot bindings; this P1 remained open then.

Not probed then: a `(( … ))` test (`if (( (f) > 0 ))`).
That position is now pinned by `callslot.4`.

Probes: the session archive files/port-f5-probes.tar.gz (b73/v4*.sh,
b73/v4-results.txt); W1b-2's `arity-*` sources and before/after records are
in files/port-w1b2-slots-probes.tar.gz.
