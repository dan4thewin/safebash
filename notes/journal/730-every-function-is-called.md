title: "Every function is called"
date: 2026-12-22

# Every function is called

DG, 2026-12-20, in the message that also ruled on the arithmetic call
grammar ([journal 728](728-the-first-word-decides.md)):

> uncalled functions should simply be rejected like unused variables

[reject-uncalled-functions](../tasks/reject-uncalled-functions.md) offered
him two readings of "called": named by any call site, or reached from a root
through a chain of call sites. He asked whether "reachable from main" meant
any top-level fall-through call or an explicit `fn main()`. There is no
`fn main()`, and I proposed none: "main" is DD#128's top-level statement
list. DG, 2026-12-22:

> go with (ii) as proposed

That adopts reachability and the three details the task left to his veto:
the code SB5116, one error per function that names its unreached callers,
and no escape hatch. [DD#86](../decisions/DD86-variable-scope.md) rule 6
now holds the rule. This entry records how it was built and checked, on the
branch `dd141-named-parameters`, which already holds journals 726-729.

Measured on journal 729's binary (`8d2e668d`, sha256 prefix) and the final
one (`000c6794`):

| Program | 729 | 730 |
|---|---|---|
| `echo hi`, then `fn f { echo f }` (86.87) | prints `hi` | one SB5116 |
| a self tail-call, `return countdown …` (86.88) | `hi` | one SB5116, "except by itself" |
| `helper`, called only by an uncalled `caller` (86.89) | `hi` | two SB5116 |
| `shared`, called by uncalled `first` and `second` (86.90) | `hi` | three SB5116 |
| `echo f` and `(strlen need)` beside `f` and `need` (86.91) | `f`, `4` | two SB5116 |

The third program, saved as `t.sh`, reports both functions:

```text
t.sh:1:1: error [SB5116] function `helper` is called only by `caller`, which is never reached itself — every function must be reached by calls from the top level, EXIT or ERR (DD#86). Call `helper` from a reached function, or remove it
t.sh:2:1: error [SB5116] function `caller` is never called — every function must be reached by calls from the top level, EXIT or ERR (DD#86). Call `caller`, or remove it
```

## The check

`check_uncalled_functions` (`validate.rs`) reuses `take_census`, the call
census (struct `Census`) that DD#127's per-function taint summaries
(`build_summaries`) already rely on. DD#100's collection footprints
(`collection_global_uses`) already follow its `callees` edges transitively,
as SB5116 now does. SB5100 is not among its users: it counts acquisition
sites with a separate walk, `SiteCensus` in `output_taint.rs`. The census
gains two sets:

- `roots`, the functions called from the top level, EXIT or ERR. The census
  already recorded those calls' sites but no edge for them, since only a
  call inside a function had an owner to record.
- `self_calls`, the functions whose bodies call themselves. `record_call`
  already dropped a self-call before recording an edge; it now notes it, so
  the message can say "except by itself".

`reached()` walks `callees` from `roots`. Every function it does not reach
gets one SB5116 at its `fn`, in definition order. `callers_of` names the
functions whose bodies call it. Since those are unreached too, a non-empty
list gives the "called only by" message.

A call is whatever the census records. The specs pin `f &`, a pipeline
stage, an operand of `-`, an `if` condition and a `return f` tail call
(86.95); `$(f)`, `$(exec f)`, a bare arithmetic word (`three` in
`$(( three + (four) ))`) and an arithmetic group (`(four)`) (86.94); and,
under `--trace`, a call in an `NB` note (nb.21). A probe with the final
binary adds `if ! f`, `f || g`, `f && g` and a `while` condition: all count.
Its control, `if ! f` beside an uncalled `g`, refuses only `g`. A word that
only spells the name calls nothing: `echo f`, or `need` as the operand of
`(strlen need)` (86.91). Reachability follows call sites, not control flow,
so a call under `if false` or after `exit 0` (86.93), or in a handler that
never runs (86.92), counts. SB5037 refuses every recursion but a self
tail-call, so the only island a self-call could have kept alive is a
function whose only caller is itself.

The pre-commit complexity gate would have refused my first
`uncalled_fn_diag`: cyclomatic 5 and cognitive 8, against 3× the mean
cognitive score, 4.18. I found that by running the hook's query on the
worktree's hunks before committing, after gate 1. The two message builders
are now `never_called` and `called_only_by_unreached`, and all three
functions score cognitive 2. That split is the only change between gate 1's
binary and the final one. Compiling every probe source I had written, each
with and without `--trace`, the two binaries agreed exactly: 220 compiles
with the same exit status, stdout and stderr, and byte-identical output
binaries. Twenty of them raise SB5116, covering all four message shapes.

## Placement

`prepare_program_with` (`lib.rs`) raises SB5116 after every semantic, type
and transform check, immediately before SB5050. An uncalled body is still
checked, so its own errors come first: SB4030 (`141.62`), SB5055 (`ud.41`)
and SB4079 (`pread.23`) are unchanged. SB5050 then waits until every
function is called, so an unreached function's dead locals are not reported
beside it.

The note-free preparation behind a `--trace` binary's embedded IR (DD#138
rule 8) skips SB5116 as it already skipped SB5050. A function that only a
note calls is called in the program that runs, and nb.21 pins that it
builds.

## Specs

New, in `scope.sh` and both modes: 86.87-86.95.

- 86.87-86.91 are refusals: a lone function, a self tail-call, a helper
  whose only caller is unreached, several unreached callers, and words that
  only spell names. Each asserts the location, the message and that SB5116
  is the only code.
- 86.92-86.95 are accepted programs: EXIT and ERR as roots, a call that never
  runs, the value call forms and the statement call forms.

New in `trace.sh`, native only: nb.21 compiles under `--trace` a program
whose note is the only caller of `relay_head` and `greet`, and so the only
way `head` is reached; nb.22 checks the IR that binary embeds, where those
three functions have no call. `relay_head` and `greet` have no signature,
`head`'s slot is unresolved, `greet`'s `who` has no type, and a scalar word
has none. `ir-json.py` gains the `undecided` check that nb.22 runs.

Running every spec file through a logging wrapper around the new compiler
found 18 `not ok` lines. Five failed only because of the wrapper (cli.41,
cli.43, cli.70, cli.79, ex.58) and pass with the real binary. The other
thirteen defined a function nothing called. Each conversion follows the
spec's subject:

- Where the subject was the uncalled state itself, the spec now asserts
  SB5116 as the only code: slotty.35, slotassign.17, 141.12, migratea.45,
  75.221.
- Where the subject was the body, the spec calls it and keeps its claim:
  - callslot.7 captures `$(need =items)` into `count` and prints it after
    the `(strlen need)` line, so its output becomes `4\n2`;
  - redirproof.12 renames `unused` to `dormant` and calls it under
    `if false`, so its proof is still checked and still writes nothing;
  - unsetkey.27 calls `filter`, which empties the map, so it prints `0`;
  - procflow.14 calls `clean` after the tainted read, so the assignment the
    read must not see still has not run;
  - dd82.2 calls `cat`, which adds `fromfn` to its output. dd82.1 gains the
    same call although its SB5020 already refused it, so that the pair still
    differs only by the attest and dd82.1 carries no second, hidden error.
- The IR fixture shared by jir.13 and jir.14 left four functions uncalled:
  `unconstrained`, `relay_unknown`, `optional` and `variadic`. It now calls
  all four, renames the first two `head` and `relay_head`, and adds
  `three`, called only from arithmetic. Its assertions now pin that every
  function has a signature and every scalar word a type; `relay_head =nums`
  decides the first slot of both `relay_head` and the `head` it forwards
  to. jir.22's `_unused(p)` becomes `literal(p)`, called as `literal word`;
  a nonnumeric word makes `p` a string (DD#141 rule 5). The undecided-IR
  assertions moved to nb.22.

`sash-trace/tests/cli.py`'s fixture defined an uncalled `unused`, so
compiling it failed with SB5116. It renames it `work` and calls it.

## Negative control and reversion stubs

Run natively against journal 729's binary, the edited spec files turned
exactly the predicted ten specs red: 86.87-86.91, which that binary accepts,
and the five that now assert SB5116. Everything else stayed green,
including 86.92-86.95 and nb.21-nb.22, which cannot be red there: that
binary accepts every program they compile.

Four reversion stubs, each run natively and standalone, turned exactly
their predicted specs red:

- **A:** the note-free preparation runs SB5116. nb.21 and nb.22.
- **B:** a self-call counts as a root. 86.88.
- **C:** the census reads only the program's first body, not EXIT or ERR.
  86.92.
- **D:** `callers_of` finds no callers. 86.89 and 86.90.

## Unit fixtures

`prepare_source` stops before SB5116; `prepare_program` runs it, and an
error there exits the unit-test binary. Four fixtures that a full
preparation used defined functions nothing calls. Two of them changed, four
tests changed how they prepare, and no test was added or deleted.

- `LOOP_BODIES`, whose test name promises "unused definitions": I appended
  `NB "$(unused)"`, and the test prepares it with `Notes::Strip`. `unused`
  is uncalled in that preparation, as the test needs, and the program is a
  valid `--trace` program.
- `DIRECT_POLLS` calls `fd_only`.
- `SOURCE` and `EXEC_TARGETS_SOURCE`. My first fix appended calls to these
  shared fixtures, and that dropped deliberate pins. Journal 724.084's
  source-only test pins "the exact dependency set … including an unused
  function": `/bin/ls`, from the uncalled `unused`. Journal 724.083 pins the
  "established descriptor walk through all bodies, including unused
  functions". I restored both fixtures byte for byte and added
  `calling(text, function)`, which appends one call. Only the three
  full-preparation tests use it; the source-only tests use the originals
  again.

`SOURCE` could not use `LOOP_BODIES`' route: `unused_descriptors` redirects
`19>&17`, so a note's capture of it would be kernel-backed and tainted
(DD#127), SB5020 in the kept preparation. The cost is one pin. Journal
724.046's final-SSA assertions held "source descriptors across unused
functions"; in the full preparations they now cover a function that is
called. The asserted descriptor list is unchanged, `[1, 7, 17, 19, 23, 31,
37]`. Only a `--trace` binary's note-free preparation can still carry an
uncalled function into final SSA, and no test pins descriptors there.

## Corpus

The scan below compiles each harvested source with `--emit-ir` and, for
each accepted program, reports a function without a collection signature,
an unresolved slot within its arity, a parameter without a type row, and a
scalar word without a type.

- **Journal 729's harvest,** with the new binary: 3934 sources, 3791 with
  IR at harvest. 3782 are accepted, none with an undecided state. The 9
  newly rejected each report SB5116 alone. They are the programs the
  task's measurement found, 10 uncalled functions in 9 programs, and all
  are spec sources: slotty.35, slotassign.17, 141.12, migratea.45 and
  75.221 now assert SB5116, and redirproof.12, callslot.7, dd82.2 and
  unsetkey.27 now call theirs. With journal 729's binary the same scan
  accepts all 3791 and finds an undecided state in exactly these 9. The
  other 143 sources have no IR at harvest either: 136 spec sources compiled
  only with options or commands the plain export lacks, and 7 are C++
  fixtures. Six of those are refused with SB5011 under that harness's own
  flags too, and `regex-target` compiles only with its
  `--skip-regex-validation` (Consumers).
- **A fresh harvest,** 2026-12-22: 3934 sources, 3790 exported and 144
  without IR. The extra one is nb.21's program, SB5110 without `--trace`.
  None reports SB5116, and none has an undecided state. 46 source hashes
  left and 46 arrived, all accounted for. Left: the 9 old SB5116 sources,
  12 SB5095 programs and 25 accepted ones whose text changes every sweep.
  Arrived: the 12 and 25 again with new text, 8 edited or new sources
  (four fixed specs and 86.92-86.95) and the SB5110 program.

Run as `python3 scan.py SASH CORPUS OUT.json`, where `CORPUS` has the
harvest's `src/` and `ir/` directories:

```python
import json, subprocess, sys, os, glob, collections
from concurrent.futures import ThreadPoolExecutor
sash = sys.argv[1]; corpus = sys.argv[2]; out = sys.argv[3]
srcs = sorted(glob.glob(f"{corpus}/src/*.sb"))
def scan(src):
    h = os.path.basename(src)[:-3]
    had_ir = os.path.exists(f"{corpus}/ir/{h}.json")
    p = subprocess.run([sash, "--emit-ir", src], capture_output=True, text=True)
    if p.returncode != 0:
        import re
        codes = sorted(set(re.findall(r"SB\d{4}", p.stderr)))
        return (h, had_ir, "rejected", codes, p.stderr.strip().splitlines()[:3])
    try:
        f = json.loads(p.stdout)["facts"]
    except Exception as e:
        return (h, had_ir, "badjson", [str(e)], [])
    b = {r["id"]: r["name"] for r in f["bindings"]}
    typed = {r["binding"] for r in f["types"]["bindings"]}
    issues = []
    for r in f["functions"]:
        c = r["collections"]
        if c is None:
            issues.append(f'{r["name"]}:no-signature')
        else:
            for i, s in enumerate(c["slots"][:c["arity"]]):
                if s is None: issues.append(f'{r["name"]}:slot{i}-undecided')
        for prm in (r["scalars"].get("parameters") or []):
            if prm not in typed: issues.append(f'{r["name"]}.{b[prm]}:untyped')
    nw = sum(1 for r in f["types"]["scalar_words"] if r["value"] is None)
    if nw: issues.append(f'none-words={nw}')
    return (h, had_ir, "accepted", issues, [])
with ThreadPoolExecutor(4) as ex:
    res = list(ex.map(scan, srcs))
json.dump(res, open(out, "w"))
cnt = collections.Counter()
for h, had, kind, data, _ in res:
    cnt[(kind, had)] += 1
print("totals:", dict(cnt))
print("accepted with undecided states:")
for h, had, kind, data, _ in res:
    if kind == "accepted" and data: print(" ", h, data)
print("newly rejected (had IR at harvest), by code set:")
by = collections.Counter(tuple(d) for h, had, k, d, _ in res if k == "rejected" and had)
for k, v in by.most_common(): print(" ", v, k)
```

## Consumers

- **sash-trace,** `mk -p 1 test` on the fresh harvest: the CLI test passed
  10 of 10 once its fixture called its function; roundtrip passed 3790;
  `--trace` compiled 3785, with the 5 known rejections (2 SB5112, 3
  SB5020); execution passed 3715, with 70 nondeterministic and 5 known; 2741
  programs printed trace lines.
- **Tour:** `mk -p 1 tour-doc` found 75 snippets, 0 mismatched, and
  re-rendered `docs/tour/README.md` byte for byte.
- **sash-getopt:** its 5 tests pass.
- **sash-cpp:** the 15 examples compile exactly as with journal 729's
  binary. All 160 sources in `tests/generated`, compiled with the
  harness's flags (`--emit-ir --skip-regex-validation`), give the same exit
  status, stderr and IR as with journal 729's binary: 154 accepted and 6
  refused with SB5011, as before.

## Findings

- **The note-free preparation can refuse a valid `--trace` program.** It
  predates SB5116; journal 729's binary behaves identically on every probe.
  DD#138's interim assumed the second preparation, which strips the notes,
  could differ from the first only at the dead-variable gate. But a note's
  call can decide a DD#141 parameter or a DD#100 slot, and a note's forced
  read can dispose of an acquisition (DD#128 rule 9). Without the note, the
  second preparation checks a different program, and its error, printed as
  the compile's result, describes a program the author did not write. Filed
  as
  [bug-note-free-preparation-rejects-valid-trace-programs](../tasks/bug-note-free-preparation-rejects-valid-trace-programs.md),
  with three programs and the fix approach flagged below.
- **My first fixture repair dropped deliberate pins,** described under Unit
  fixtures. Gate 1 ran on that version; gate 2 runs on the repaired one.
- **My first comment on jir.22 misstated DD#141 rule 5.** It said
  `literal word` passes only bare literals, which decide nothing, so `p` is
  a string. Rule 5 says only a bare *numeric* literal decides nothing;
  `word` is a nonnumeric word, which makes `p` a string. Checking this
  entry against the code caught it before any commit, and four probes on
  the final binary confirm that the compiler follows the rule. `lit word`
  beside `lit $i` is SB4030, "this call passes an int to parameter `p` of
  `lit`, which the call at 3:1 made a string". `lit 5` beside `lit $i`
  compiles and prints 5 and 3. With `int q=$p` in the body, `lit word`
  alone is SB4030 "because the call at 2:1 passes one", and `lit 5` alone
  is SB4030 because "its calls pass only bare literals, which decide
  nothing". That last wording is pinned by 141.59, and `decide_param` gives
  it only when no call passes a typed value and some call passes a bare
  numeric literal. The comment now says what the rule says.
- **The complexity gate,** described under The check.

## DDs, docs and tasks

- DD#86: rule 6 gains the rule, and the new section "Every function is
  called" gives DG's ruling, the roots, the call forms, the messages and the
  placement.
- DD#100: an uncalled function's unknown slots now exist only in the
  note-free preparation.
- DD#127: the two sentences on syntactic site counting say "a function that
  never runs or that nothing calls", noting that SB5116 refuses the latter.
- DD#138: the reversible choice on the note-free preparation names both
  skipped gates and links the bug.
- DD#141: rule 5 now says calls or an annotation decide every parameter,
  and the undecided-type bullet records how DG's ruling closed that question.
- `docs/IR.md`: exported IR gives every parameter its row and every
  function a signature; only a `--trace` binary's embedded IR can lack them.
  The old "unused functions" wording now reads "functions that never run".
- Unchanged: DD#119, DD#125 and DD#128 each say an uncalled body is still
  checked, or taints nothing, which stays true with SB5116 reported after
  the body's own errors. DD#122's `pread.23` sentence is likewise unchanged.
- Tasks: `reject-uncalled-functions` closes; `uncalled-function-undecided-types`
  records how SB5116 settles what it left open; `q-sb5055-function-body-judging`
  notes that, for an uncalled body, its choice now decides only which error
  is reported, and stays open for called bodies.

## Decisions made without asking

These are mine, for DG's veto:

- SB5116's placement after every other check but SB5050, and its skip in
  the note-free preparation.
- The message wording, definition order and the `fn` span.
- DD#86 as the rule's home, appended to rule 6.
- The `ParamDecision::Unconstrained` arms stay answers, not ICEs: the IR a
  `--trace` binary embeds still reaches them (nb.22).
- The conversion rule under Specs, each conversion, the jir renames and
  moving the undecided-IR assertions to nb.22.
- The unit-fixture approach, including the reduced final-SSA pin.
- Splitting `uncalled_fn_diag` for the complexity gate.
- No new row in DD#141's table, and DD#119, DD#125, DD#128 and DD#122 left
  unchanged.
- Renaming the `cli.py` fixture's function.

## FLAG for DG

- **The note-free preparation bug's fix.** The bug note sets out three
  approaches:
  - (a) carry `NB` on the wire, as the backlogged
    [trace-nb-wire-representation](../tasks/trace-nb-wire-representation.md)
    proposes. The second preparation, and this class of bug, go away. It
    bumps the IR version, and that task's gate asks for the transpiler
    track's agreement first.
  - (b) seed the second preparation with the first's call-decided facts.
    Every accepted program stays accepted, but the type checker must accept
    decisions from outside, and every future check needs the same audit.
  - (c) let notes stop influencing checks. Simple, but it refuses programs
    that compile today.

  I recommend (a). One coupling: `LOOP_BODIES`' unit test now prepares with
  `Notes::Strip`, so under (a) that test stops compiling, a loud signal to
  re-home it.
- Merging journals 726-730; `main` is still at `b833e429`.
- Still open from 728: `(f a -5)` passes two arguments; the forms rule 9
  newly refuses; the SB4072 recovery ruling; the converter's ln1 and ln2.
- Awaiting his veto from 729, its three contract-changing decisions: the
  advice task's amended gate 1, my reading of the nonadjacent gate 3, and
  the v12 fold-in.
- The root AGENTS.md is still stale on `notes-exp/` and `sash-cpp/`, as
  journal 729 noted. I left it alone.

## Evidence

- **Unit tests:** `mk -p 1 test` passed 321 sash unit tests, and 29 and 34
  in the sister crates, on each gate's tree and once on its own after the
  fixture repair. Two fixtures and four tests changed; no test was added or
  deleted.
- **Static checks:** `cargo fmt --check`, clippy `-D warnings` with tests,
  `contrib/totality-check.py` and the complexity query, run by hand on the
  final tree before committing; the pre-commit hook runs them again.
- **Tour, corpus and consumers:** above.

## Gate

Both gates' rows record `05dd2758`, the branch commit the work sat on.

**Gate 1:** `NEW=20 mk -p 1 gate` passed at rowids 8578968-8594211 on
binary `5e7b0292`, the tree before the fixture repair and the split. The
sweep took 446 s.

- 15244 checks ran, 7843 native and 7401 C, exactly the plan sums.
- 15220 passed. The 24 C skips were the same ids as journal 729's.
- The 20 first-ever ids were 86.87-86.95 in both modes and native nb.21
  and nb.22, as predicted.
- No failures, flips, retirements or ghosts. The comparison controls, the
  static checks and the SB census in both directions passed.
- Historical liveness was 230, as at journal 729's gates.

**Gate 2:** `NEW=0 mk -p 1 gate` passed at rowids 8594212-8609455 on
binary `000c6794`, the final tree. The sweep took 444 s. Since then only
`ir-json.py`'s comment (Findings) and these notes have changed.

- 15244 checks ran, 7843 native and 7401 C, exactly the plan sums.
- 15220 passed, and the 24 C skips were the same ids as gate 1's.
- No failures, flips, first-ever ids, retirements or ghosts. The comparison
  controls, the static checks and the SB census in both directions passed.
- Historical liveness was 230. Its `mk test` passed 321, 29 and 34.

## Not exercised

- The QEMU/AArch64 gate.
- Coverage of the changed lines.
- The reversion stubs in C mode; all four ran natively.
- No stub isolates one call form of 86.93-86.95, or the spelling rule of
  86.91. 86.91 is red on journal 729's binary, but 86.92-86.95 cannot be:
  that binary accepts every program.
- No spec pins the `!`, `||`, `&&` and `while`-condition call forms; only
  the probe under The check covers them.
- The fix for the note-free preparation bug, which waits on DG.

## Next

DG's choice of fix for the note-free preparation, then the merge of
journals 726-730, which is his call.

## Merged to main, 2026-12-22

DG: "accept this work to main, fast forward". Main had not moved since
`b833e429`, an ancestor of the branch. It fast-forwarded to
`dd141-named-parameters` at `2ad69587`, bringing in journals 726-730, and
`origin/main` is now `2ad69587`. The branch is kept, here and on origin.

No second gate ran. Journal 719's merge needed one because main had its own
worktree and spec.db. Here this worktree's spec.db is main's, and gate 2
swept this tree. Since then only these notes and `ir-json.py`'s comment have
changed, and two checks corroborate that:
- Rebuilding from main recompiled `sash` and `sash-convert`. All five
  release binaries came out byte for byte the same, `sash` still `000c6794`.
- The four spec files that run `ir-json.py` passed natively on the final
  tree, just before the fast-forward, each with ran equal to plan: `cli.sh`
  123, `collparam.sh` 197, `misc.sh` 216 and `trace.sh` 22. They do not
  record into spec.db, which still ends at gate 2's rowid 8609455.

The merge's bookkeeping found
[DD141's implementation task](../tasks/dd141-named-parameters.md) still
open. Journal 727 implemented it without closing it. It is closed now as
pushed, and its outcome maps each gate to journal 727's specs.
`docs/sash.1` had nothing to amend.

The tour teaches SB5050 under "Every variable is read" but has no section
for SB5116. I filed
[tour-every-function-is-called](../tasks/tour-every-function-is-called.md)
(P4, docs) rather than write one during the merge. On main, status.md's
block is regenerated: only its branch line changes.

Still awaiting DG: the fix for the note-free preparation, and the other
items under FLAG above.

## The trace bug, explained (2026-12-22)

DG asked for an explanation of the note-free preparation bug. Re-measured on
main's `000c6794`, all three programs in the
[task](../tasks/bug-note-free-preparation-rejects-valid-trace-programs.md)
still fail as recorded. Each compiles and runs, with or without `--trace`,
once its note becomes a `_=` discard. A first control that turned the note
into `:` controlled nothing: `:` now takes only a void-function name (SB5108).

The re-measurement found a silent form. When the note-free program passes,
the build succeeds and the embedded IR records that program's types.
`compile_native` lowers the kept preparation but embeds the stripped one's
IR, so the binary and its IR can disagree. With `NB "$(f $n)"` and `f 5`, the
program as written makes `x` an int, while `--extract … ir` records it as a
string. The task now records this form, with each option's effect on it,
and asks DG whether to gate it. DD#138's bug bullet and status.md name it.

The task said option (c) refuses "the first and third programs". As I read
(c), it also refuses the slot program, whose only deciding call is its note,
so the task now says all three. As read from sash-trace's placement rules,
the augmentor's own notes reach neither form; hand-written notes reach both.
