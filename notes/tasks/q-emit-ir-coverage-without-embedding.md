title: "Should every spec compile still render the IR now that binaries do not embed it?"
status: done
outcome: decided
priority: P3
kind: question
component: [sash, spec]
depends: []
gates:
  - "DG chooses how the IR emitter is exercised, or accepts the loss"
  - "unless the loss is accepted, the chosen form runs in mk gate and its sweep-time cost and emitter coverage are measured"

# The emitter lost its every-compile exercise

[DD#109](../decisions/DD109-artifacts-on-every-compile.md) made every native
compile embed the IR. Its rationale was coverage as much as convenience:
`emit_ir.rs` is deliberately exhaustive (DD#104), but exhaustiveness only
proves at build time that each arm exists, while escaping, nesting and node
shape are checked only where something renders them. With the IR embedded,
every spec compile rendered its whole IR, so a variant that failed to render
failed every build. When DD#109 was written, the emitter was the compiler's
largest coverage hole: 30.8% of regions, 409 missed lines and 35 functions
never run.

On 2026-12-23 DG removed the IR from binaries for size
([journal 731](../journal/731-the-ir-leaves-the-binary.md)). Now a native
compile does not render the IR at all. What still renders it:

- specs that pass `--emit-ir`: the flag appears 40 times across nine spec
  files (measured 2026-12-23);
- sash-trace's campaign (`cd sash-trace && mk -p 1 test CORPUS=…`). As the AI
  reads `sash-trace/tests/harvest.sh`, it re-runs the native spec suite to
  harvest every compiled program and exports each with `--emit-ir`, skipping
  those that need options. Neither `mk test` nor `mk gate` runs it.

The AI has not measured how much emitter coverage was lost; `mk cov` at
`7ce33305` and after the change would.

## Options

- **(a) Accept the loss.** No cost. A render fault in a construct that no
  `--emit-ir` spec uses stays hidden until someone exports such a program or
  runs the campaign.
- **(b) The spec harness also exports.** `run_sash` runs `--emit-ir` on each
  program it compiles, in one mode, and fails the spec if export fails where
  native compilation succeeded. It must skip compiles that `--emit-ir`
  refuses by design, such as `--target`. A `--trace` compile exports without
  that flag since IR version 13 carries its notes (journal 734). The cost
  falls on tests only. Measured per program on 2026-12-23: 2.2 ms against a
  17.4 ms native compile for `echo hi`, 7.2 ms against 25.1 ms for
  `docs/tour/tour.sb`, and 190 ms against 196 ms for `docs/tour/check.sb`.
  Spec programs are mostly small. Across roughly 7,000 `run_sash` call sites
  the AI estimates tens of seconds per sweep, unmeasured.
- **(c) Native compiles render the IR and discard it.** This restores
  DD#109's "fails every build" property for every user build. Every user
  build pays the render time, not the size. Measured against the embedding
  build at `7ce33305`: no measurable difference for `echo hi`, about 3 ms
  for `tour.sb`, and 54 ms of 250 ms for `check.sb`.
- **(d) A coverage-only switch.** A hidden flag or environment variable makes
  native compiles render and discard, and `mk cov` and `mk gate` set it.
  Users pay nothing, but the compiler gains a test-only path, and gated
  builds differ from shipped ones.
- **(e) The sash-trace campaign joins `mk gate`.** This is the strongest
  check, because a printed program must also recompile and behave the same.
  It is also the most expensive: at least one more native spec sweep,
  unmeasured.

The AI leans toward (b). It restores the every-program exercise at test time
only, keeps user builds as fast as they now are, and adds no compiler path.
The lean is pending a measured sweep cost.

## DG's answer, 2026-12-23

> I expect when the transpiler is further along, it will become the means by
> which the IR is tested, by virtue of adding another binary for each spec.

As the AI reads this, DG chose none of (b)-(e). The every-spec exercise is to
return as a C++ mode of the spec suite, one more binary per spec beside
native and C, and the gap in (a) stands until then. The work, and this
task's second gate, move to [cpp-spec-mode](cpp-spec-mode.md). DG may veto
the reading. DG confirmed it the same day: "cpp-spec-mode, reading - yes".

That mode tests more than (b) would have. (b) proves only that every
program's IR renders. A C++ binary built from the IR that agrees with native
proves the IR carries the program's meaning. The two checks arrive at
different times: rendering returns in full once the mode exports every spec
program, because export happens before the transpiler can refuse anything,
while meaning is checked only for programs the transpiler admits.
