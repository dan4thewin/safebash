title: "Implement DD141: named function parameters, typed by their calls"
status: done
outcome: pushed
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

## Outcome, 2026-12-22

[Journal 727](../journal/727-the-calls-decide.md) implemented DD141 but
left this task open. DG had main fast-forwarded to the branch at `2ad69587`
on 2026-12-22
([journal 730](../journal/730-every-function-is-called.md), "Merged to
main"), so it is closed now. The gates map to journal 727's record and
`spec/named_params.sh`, which runs in both modes:

- **Parsing:** list syntax is 141.28-141.34 and 141.65; 141.22 keeps `()`
  positional.
- **Binding and arity:** 141.47-141.52.
- **SB5115:** 141.43-141.46.
- **Call-decided types:** 141.53-141.62.
- **Ints end to end:** among 141.1-141.27, the inlined (141.3, 141.4),
  int-function and sexpr (141.1, 141.2, 141.10, 141.14), tail (141.6,
  141.7), pipeline-stage (141.8), `$(exec f)` (141.9) and ERR-attempt
  (141.16) calls.
- **Immutable, clean, private:** naming is 141.35-141.42, and taint and
  privacy 141.63-141.64.
- **IR:** version 12, with `jir.22`. sash-trace decodes it, and the C++
  consumer refuses named parameters, which journal 727 lists for DG's veto.
- **Controls and docs:** the negative control, two reversion stubs, the
  DD75, DD81, DD16 and DD58 amendments, the GUIDE, and the predicted gate.

`docs/sash.1` had nothing to amend. It documents the command line: no
function syntax, no positional parameters and no IR version number.
