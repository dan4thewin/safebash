title: "Reject a function the program never calls, as SB5050 rejects a variable it never reads"
status: open
priority: P2
kind: compiler
component: [sash, spec]
depends: []
gates:
  - "DG settles what counts as a call (FLAG below)"
  - "an uncalled function is refused with one located diagnostic naming it, in both backends, and specs pin a lone function, a self-call, a mutual pair and a helper whose only caller is uncalled"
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
no `fn main()`, and none is proposed. "Main" is the program's top-level
statement list, which DD#128 calls ordinary main execution and to which
SB5071 confines definitions.

- **(i) Named anywhere.** A function is called if any call site names it:
  a statement, a capture, a pipeline stage or an arithmetic call, at top
  level, in a trap handler or in another function. This is the exact analog
  of SB5050. A self-call counts, so `fn f { f }` survives, and so do two
  functions that only call each other. An island like that keeps DD#141
  parameters and DD#100 slots that no call from a running path decides.
- **(ii) Reachable.** A function is called if a chain of call sites leads to
  it from the top-level statements or from an EXIT or ERR handler. DD#56
  signal handlers name no functions, so those are the only roots.
  Reachability follows call sites, not control flow: a call under
  `if false`, or after `exit 0`, still counts.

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

## Measured, 2026-12-20

Over the sash-trace corpus of 3791 accepted spec programs, 991 define
functions and 8 define an uncalled one, 9 functions in all. Reachability
finds no island that (i) would miss, so the fork changes no current
program; it changes only what the rule guarantees. A rough scan of all 6868
spec programs, rejected ones included, finds about 35 that define an
uncalled function, among them `fnuniq.*`, `slotty.35`, `141.12`,
`migratea.45`, `redirproof.12` and `unsetkey.27`. Many test behaviour inside
an uncalled function on purpose, so each gains a call or is retired.
