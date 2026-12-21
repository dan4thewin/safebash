title: "Reject a function the program never calls, as SB5050 rejects a variable it never reads"
status: open
priority: P2
kind: compiler
component: [sash, spec]
depends: []
gates:
  - "DG settles what counts as a call (FLAG below)"
  - "an uncalled function is refused with one located diagnostic naming it, in both backends, and specs pin a lone function, a self tail-call and a helper whose only caller is uncalled"
  - "specs that define a function only to exercise its body call it or are retired, and DD#86 rule 6, DD#100, DD#119, DD#125, DD#127, DD#128 and DD#141 rule 5 drop or amend what they say about uncalled functions"

# Reject uncalled functions

DG, 2026-12-20, in the message that also ruled on the arithmetic call
grammar ([journal 728](../journal/728-the-first-word-decides.md)):

> uncalled functions should simply be rejected like unused variables

This closes [the undecided-types question](uncalled-function-undecided-types.md):
its premise was a parameter or slot that no call reaches.

The unused-variable rule is SB5050 (DD#86). It is syntactic: a global is
dead when no read names it anywhere in the program, even a read inside a
function nothing calls, and a function local is dead when nothing in its
function reads it.

## FLAG for DG: what counts as a call

The AI offered two readings, and DG asked whether "reachable from main"
means any top-level fall-through call or an explicit `fn main()`. There is
no `fn main()`, and none is proposed. "Main" is what DD#128 calls "the
program's top-level statement list": the only place SB5071 lets a `fn`
stand, and the "ordinary main-process code" of DD#128's routing table, as
distinct from the EXIT and ERR bodies.

- **(i) Named anywhere.** A function is called if any call site names it:
  a statement, a capture, a pipeline stage or an arithmetic call, at top
  level, in an EXIT or ERR handler or in another function. This is the
  exact analog of SB5050. A self-call counts. SB5037 already refuses every
  recursion except a direct self tail-call, so the only island is a
  function like `fn f(x) { return f $x }`, which compiles today with
  nothing calling it. An island like that keeps DD#141 parameters and
  DD#100 slots that no call from a running path decides. A function called
  only by an uncalled one also counts as called, so (i) reports such a
  chain one link per compile.
- **(ii) Reachable.** A function is called if a chain of call sites leads to
  it from the top-level statements or from an EXIT or ERR handler. DD#128
  already requires every whole-program pass to visit both handler bodies
  "for their executable statements and calls". DD#56 signal handlers name
  no functions, so those are the only roots. Reachability follows call
  sites, not control flow: a call under `if false`, or after `exit 0`,
  still counts.

The AI recommends (ii). Every reachable function then has a call on a path
from a root, every call supplies every named parameter (DD#141 rules 3 and
9), and `ParamDecision::Unconstrained` cannot survive in an accepted
program. The AI expects the same of DD#100 slots, to be confirmed while
implementing.

Details the AI would otherwise decide, open to DG's veto:

- the code is SB5116, free on every branch as of 2026-12-20;
- one error per uncalled function; a function whose only callers are
  themselves uncalled gets an error naming them;
- no escape hatch like `: $v`: call the function or delete it.

## Measured

~~2026-12-20: over the sash-trace corpus of 3791 accepted spec programs, 991
define functions and 8 define an uncalled one, 9 functions in all.
Reachability finds no island that (i) would miss.~~ The script behind these
figures was not kept, and the measurement below, on a later harvest, does
not reproduce them.

2026-12-21, over the corpus as re-harvested for journal 729's trace campaign
(3791 programs, IR v12, `target/trace-corpus/ir`): 997 define functions, and
9 define an uncalled one, 10 functions in all. Calls are the user-function
targets that `--emit-ir` resolves in `facts.operations`, each mapped to its
enclosing definition or to a root; that set includes the bare arithmetic
call `$(( f ))`. A scan of the syntax alone missed that form and reported 18
programs. Both readings find the same 10 functions, so the fork changes no
current program; it changes only what the rule guarantees.

A rough scan of all 6868 spec programs, rejected ones included, finds about
35 that define an uncalled function, among them `fnuniq.*`, `slotty.35`,
`141.12`, `migratea.45`, `redirproof.12` and `unsetkey.27`. Rejected
programs have no IR, so that count is syntactic and may include functions
called only by a bare arithmetic name. Many test behaviour inside an
uncalled function on purpose, so each gains a call or is retired.
