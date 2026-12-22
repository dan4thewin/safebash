title: "Reject a function the program never calls, as SB5050 rejects a variable it never reads"
status: done
outcome: pushed
priority: P2
kind: compiler
component: [sash, spec]
depends: []
gates:
  - "DG settles what counts as a call (settled 2026-12-22: reading (ii), below)"
  - "an uncalled function is refused with one located diagnostic naming it, in both backends, and specs pin a lone function, a self tail-call and a helper whose only caller is uncalled"
  - "specs that define a function only to exercise its body call it or are retired, and DD#86 rule 6, DD#100, DD#119, DD#125, DD#127, DD#128 and DD#141 rule 5 drop or amend what they say about uncalled functions (journal 730: DD#119, DD#125 and DD#128 stay accurate unchanged; see Outcome)"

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

## What counts as a call (DG chose (ii), 2026-12-22)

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
implementing. (Journal 730's corpus scans found no undecided parameter or slot
in an accepted program; see Outcome.)

Details the AI would otherwise decide, open to DG's veto:

- the code is SB5116, free on every branch as of 2026-12-20;
- one error per uncalled function; a function whose only callers are
  themselves uncalled gets an error naming them;
- no escape hatch like `: $v`: call the function or delete it.

## Outcome (journal 730, 2026-12-22)

DG, 2026-12-22: "go with (ii) as proposed". That adopts reachability and the
three details above: SB5116, one error per function that names its unreached
callers, and no escape hatch. Details are in
[journal 730](../journal/730-every-function-is-called.md).

- **Check.** `check_uncalled_functions` (`validate.rs`) walks the census's
  call sites from the top-level statements and the EXIT and ERR bodies; a
  function's calls to itself do not reach it. Each unreached function gets
  one SB5116 at its `fn`, in definition order: "function `f` is never called
  — every function must be reached by calls from the top level, EXIT or ERR
  (DD#86). Call `f`, or remove it". A self tail-call adds "except by
  itself". A function reached only from unreached ones is "called only by
  `g`, which is never reached itself" instead, with "Call `h` from a reached
  function, or remove it".
- **Placement.** `prepare_program_with` raises SB5116 after every semantic,
  type and transform check, immediately before SB5050. An uncalled body's own
  errors therefore come first: SB4030 (141.62), SB5055 (ud.41), SB4079
  (pread.23). A `--trace` build's note-free preparation skips SB5116 as it
  skips SB5050, because a function only a note calls is reached in the
  program as written (nb.21).
- **Specs.** `scope.sh` 86.87-86.95, in both modes: a lone function, a self
  tail-call, a helper whose only caller is unreached, several unreached
  callers, words that only spell a name, EXIT and ERR roots, calls that never
  run, and the value and statement call forms. `trace.sh` nb.21 and nb.22,
  native only. Eleven specs that exercised an uncalled body now assert
  SB5116 (slotty.35, slotassign.17, 141.12, migratea.45, 75.221) or call it
  (callslot.7, redirproof.12, unsetkey.27, dd82.1, dd82.2, procflow.14). The
  IR fixture shared by jir.13 and jir.14, and jir.22's, call their functions;
  nb.22 now pins the IR of functions only a note calls.
  `sash-trace/tests/cli.py`'s fixture calls its function.
- **Docs.** DD#86 rule 6 and its new section "Every function is called";
  DD#100; DD#127; DD#138's reversible choices; DD#141 rule 5 and its
  undecided-type bullet; `docs/IR.md`. DD#119, DD#125 and DD#128 needed no
  change: each says an uncalled body is still checked, or that it taints
  nothing, and each remains true with SB5116 reported after the body's own
  errors. DD#122's pread.23 sentence is likewise unchanged.
- **Undecided types.** No accepted program in either corpus harvest has an
  undecided parameter or slot. The state survives only in the IR a `--trace`
  binary embeds, for a function only a note calls (nb.22).

While implementing this, the AI found that a `--trace` build's note-free
preparation can refuse a valid program. That bug predates SB5116 and is
filed as
[bug-note-free-preparation-rejects-valid-trace-programs](bug-note-free-preparation-rejects-valid-trace-programs.md),
with its fix approach flagged for DG.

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

To reproduce, harvest with `cd sash-trace && mk -p 1 corpus`. That is a
spec campaign, so serialize it with other sweeps. Then run the script below
as `python3 uncalled.py target/trace-corpus/ir`. On this harvest it printed
`programs=3791 with_functions=997 unmapped_ops=0`, then 9 programs and 10
functions under each reading with `differ_programs=0`. After that comes one
row per program: its id, then the functions uncalled under (i), under (ii),
and under (ii) only.

```python
import json, sys, glob, os
def ids(x, owner, m):
    if isinstance(x, dict):
        if 'id' in x: m[x['id']] = owner
        for v in x.values(): ids(v, owner, m)
    elif isinstance(x, list):
        for v in x: ids(v, owner, m)
tot = withfn = 0; rows = []; unmapped = 0
for f in sorted(glob.glob(sys.argv[1] + '/*.json')):
    d = json.load(open(f)); p = d['program']; tot += 1
    tops = p['body']['statements']
    defs = [s['name'] for s in tops if s.get('kind') == 'function']
    if not defs: continue
    withfn += 1
    owner = {}
    for s in tops: ids(s, s['name'] if s.get('kind') == 'function' else None, owner)
    for k, v in p.items():
        if k != 'body': ids(v, None, owner)
    edges = {n: set() for n in defs}; roots = set(); named = set()
    for o in d['facts']['operations']:
        if o['target'].get('kind') != 'function': continue
        node = o['source']['node']
        if node not in owner: unmapped += 1; continue
        c = owner[node]; named.add(o['name'])
        (roots.add(o['name']) if c is None else edges[c].add(o['name']))
    reach, todo = set(), list(roots)
    while todo:
        n = todo.pop()
        if n in reach: continue
        reach.add(n); todo += list(edges.get(n, ()))
    un_i = [n for n in defs if n not in named]
    un_ii = [n for n in defs if n not in reach]
    if un_i or un_ii:
        rows.append((os.path.basename(f)[:-5], un_i, un_ii, [n for n in un_ii if n not in un_i]))
print(f"programs={tot} with_functions={withfn} unmapped_ops={unmapped}")
print(f"(i): programs={sum(1 for r in rows if r[1])} functions={sum(len(r[1]) for r in rows)}")
print(f"(ii): programs={sum(1 for r in rows if r[2])} functions={sum(len(r[2]) for r in rows)}  differ_programs={sum(1 for r in rows if r[3])}")
for r in rows: print(*r, sep='  ')
```

Every node outside `program.body`, which includes the EXIT and ERR
bodies, is mapped to the root, as are the top-level statements that are not
definitions. `unmapped_ops` must be 0, or some call site has no owner and
the counts are wrong.

A rough scan of all 6868 spec programs, rejected ones included, finds about
35 that define an uncalled function, among them `fnuniq.*`, `slotty.35`,
`141.12`, `migratea.45`, `redirproof.12` and `unsetkey.27`. Rejected
programs have no IR, so that count is syntactic and may include functions
called only by a bare arithmetic name. Many test behaviour inside an
uncalled function on purpose, so each gains a call or is retired.
