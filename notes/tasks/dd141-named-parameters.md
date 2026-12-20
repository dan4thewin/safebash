title: "Implement DD141: named function parameters, typed by their calls"
status: open
priority: P2
kind: compiler
component: [sash, sash-trace, sash-cpp, spec]
depends: []
gates:
  - "`fn f(a, b)`, `fn f(int a, str b) -> int` and `f(a, b) {}` parse; a mixed annotation, a missing comma, an empty segment or a repeated name is refused, and `()` stays positional"
  - "named parameters bind the leading scalar actuals and never enter `args`; the rest keep DD81 arity, and a splat or elision cannot fill a named parameter"
  - "`$N`, `${N…}` and `$#` in a function with named parameters are refused under a new code, with advice naming the parameter or `args`"
  - "calls decide an unannotated parameter's type as an untyped assignment of the same word would; a bare numeric literal decides nothing; disagreeing calls are refused, and a disagreeing body use names the deciding call"
  - "an int parameter carries an integer end to end, through inlined, int-function, sexpr, tail-call, pipeline-stage, `$(exec f)` and ERR-attempt calls, in native and C"
  - "parameters are immutable, clean, private bindings that must be read; `_` discards; shadowing a global, `args`, a slot, a function or a reserved name is refused"
  - "`--emit-ir` records each function's parameters at a bumped IR version; sash-trace reads it; the C++ consumer adopts or refuses it"
  - "real-CLI specs in both modes with a negative control and reversion stubs; DD75 rule 6, DD81 rule 3, DD16, DD58, sash.1 and the GUIDE are amended; the predicted gate passes"

# Implement DD141

[DD141](../decisions/DD141-named-parameters.md) was settled with DG on
2026-12-20, after [journal 726](../journal/726-an-argument-is-a-string.md)
fixed the `$N` bug that prompted it. The implementation runs on branch
`dd141-named-parameters`, after that journal's commits.
