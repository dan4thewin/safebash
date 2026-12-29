title: "Run the spec suite through the C++ transpiler as another binary per spec"
status: open
priority: P3
kind: tooling
component: [spec, sash-cpp, sash]
rc: post
depends: []
gates:
  - "each spec program native compiles is also exported with --emit-ir and, where sash-to-cpp admits it, built and run as C++ against the same assertions"
  - "transpiler refusals are visible in the sweep's accounting, not silent passes"
  - "DG settles whether the mode runs in every mk gate, given its cost"
  - "mk cov measures the IR emitter's coverage with the mode"

# Another binary per spec

DG, 2026-12-23, answering
[q-emit-ir-coverage-without-embedding](q-emit-ir-coverage-without-embedding.md):

> I expect when the transpiler is further along, it will become the means by
> which the IR is tested, by virtue of adding another binary for each spec.

The AI read this as no interim measure: the IR's every-spec exercise returns
with this mode, and the gap stands until then. DG confirmed the reading the
same day: "cpp-spec-mode, reading - yes".

That day binaries stopped embedding the IR
([DD#109](../decisions/DD109-artifacts-on-every-compile.md),
[journal 731](../journal/731-the-ir-leaves-the-binary.md)), so ordinary
compiles no longer render it. The spec suite already builds each program
twice, `SASH_MODE=native` and `SASH_MODE=c`. This adds a third binary, built
from `--emit-ir` output by `sash-to-cpp` and the C++ runtime.

Not started. The timing is DG's: "when the transpiler is further along".
[cpp-language-completion](cpp-language-completion.md) owns what the
transpiler admits.

## What it would check

- **Rendering.** Every program the mode exports exercises `emit_ir.rs`,
  whether or not the transpiler then admits it.
- **Meaning.** An admitted program's C++ binary must satisfy the same
  assertions as native. A divergence localises a fault to the IR, the
  transpiler or the C++ runtime, as the C oracle localises one to a backend.

## Measured, 2026-12-23

On this 32-CPU machine, for `echo hi`, a native compile took 18 ms,
`--emit-ir` 3 ms, `sash-to-cpp` 2 ms and the C++ compile 1.1 s. The C++
compile used `sash-cpp/tests/generated.py`'s flags (`c++ -std=c++17 -Wall
-Wextra -Wpedantic -Werror`, no optimisation). Building `libsash_cpp.a` once
took 8.7 s. The C++ binary printed the same output as native. The
transpiler refused `docs/tour/tour.sb` with `unsupported: intrinsic
"getpid"`.

At about a second per program, several thousand spec programs add roughly
two CPU-hours per sweep. That is an estimate: the AI has not counted the
programs a sweep compiles. The gate's two existing modes take about 7.5
minutes (journal 731).

## To settle when the work starts

- Which specs join. C mode skips `convert.sh` and `trace.sh` and guards some
  checks to native. This mode must also skip compiles that `--emit-ir`
  refuses by design: `NB`, `--trace`, `--target`, `--runtime-lib` and
  `--linker`.
- How refusals count. The transpiler refuses, among others, signal
  handlers, `group`, `$(exec f)`, DD141's named parameters and NB
  ([capability manifest](../../sash-cpp/transpiler/README.md)). C mode's
  skips are the nearest precedent.
- Whether the mode runs in every `mk gate` or is opt-in, like the
  sash-trace campaign.
