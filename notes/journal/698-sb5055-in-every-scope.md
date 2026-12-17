title: "SB5055 in every scope"
date: 2026-12-11

# SB5055 in every scope

This is the fourth item of DG's backlog chain (journal 695). It is the
second of the two pre-existing bugs that journal 696 found:
[`bug-sb5055-not-enforced-in-function-bodies`](../tasks/bug-sb5055-not-enforced-in-function-bodies.md).

The compiler fix took one change. It also exposed converted Bash that the
compiler now rejects, so `sash-convert`'s keyword placement was redesigned.
Checking those placements found that SB5049 and SB5082 each kept a narrower
idea of a scope than the binding resolver. Those are the three parts below.

## The fault

DD97 rule 1: "An ordinary collection assignment or append requires an
already introduced collection." SB5055 enforced it only at top level.
Measured on `89213fc5`, native and C identical, these all compiled:

| Program | Prints |
|---|---|
| `fn f { a=(x y); echo "$(len a)" }; f` | `2` |
| `fn f { a+=(x); … }` | `1` |
| `fn f { m=(q); - match ab "(a)" m; … }` | `q,a,a` |

A body that is never called compiled the same way. So did a loop in a
function body, a capture at top level, and a capture inside a function.

A second fault was in the same registry. `unset m` of a global before its
first fill (DD30) was an ICE, "unset requires a collection name"
(`cmd_handlers.rs`). It happened at top level, in a loop and in an `EXIT`
handler:

```sh
unset m
- match "a1" "a([0-9])" m
echo "j=$(join m ,)"
```

## Cause

`check_bare_collection_literal` (`transform/stmt_handlers.rs`) raised
SB5055 when the target was not in `state.collections`. One set had two
jobs:

- **The type fact.** `unset`, `len` and the slot paths ask it whether a
  name is a collection. That fact is order-insensitive.
- **DD97's introduction.** SB5055 asks whether the name has been introduced
  yet. That depends on order.

The global seeding served the second job. It excluded the checker's
provisional bare-literal kinds and contained only declarations, so a global
that a fill introduces was not a collection until its fill was lowered.
That is the `unset` ICE. Body and capture entry served the first job,
registering locals from the checked kinds, provisional ones included. That
is the missing SB5055.

## The fix

The two jobs are now two sets:

- `collections` and `assoc_arrays` hold the checker's kinds in every
  scope. Globals come from `state.checked_collections`; locals already did.
- `introduced_collections` holds DD97's introductions in lowering order. A
  declaration anywhere in its scope is introduced up front, for globals in
  `seed_global_collections` and for a body's locals in
  `initialize_body_locals`. A fill introduces its target where
  `collection_fill_target` lowers it. Only SB5055 reads the set.

`FnBodyScope` restores the set when a body's lowering ends, as it already
did `collections`, so each lowering judges SB5055 from its caller's
introductions alone. `lower_loop` likewise rolls the set back before its
second pass, so pass 2 judges what precedes each assignment as pass 1 did.
Reverting that rollback turned nothing red, because pass 1's diagnostic
survives either way; I kept it rather than rely on that.

**Decision (reported): a slot write before its actual's fill is SB5055.**
A DD100 slot write is a write to the caller's actual. Before a body's fill
introduces the actual, the write is SB5055 (`ud.46`), as it already was at
top level. That amends the task's own gate, "DD100 collection slots keep
their current behaviour", which I wrote before measuring this case. A slot
write after the fill is legal (`ud.52`).

## The converter: what the fix exposed

Two HEAD conversions that compiled and matched bash became SB5055 with the
fixed compiler:

- `b5`: bash `f() { local a=(x y); … }` converted to a bare `a=(x y)`.
- `c2`: two functions that each assign `a=(…)` converted with the keyword
  only in the first.

Bash makes an array global unless a function says `local`, and runs a
capture in a subshell. A sash keyword makes a name local to the scope it
sits in (DD86), and a capture shares its enclosing bindings. No single
placement serves every script, so `CollectionPass` now decides each name
over all of its mentions (`carry`/`carry_name` in `sash-convert`):

1. A name that only captures write is each capture's own, introduced at its
   first mention unless an enclosing capture binds it.
2. When the main program's first mention replaces the whole value, it
   introduces the global there and functions write it bare. This does not
   apply beside a fill or a capture write, which would quietly append
   (DD131) or persist (DD86 rule 8) where bash's did not.
3. Otherwise the first mention carries the keyword. For an append, that
   means a separate `array a` line, which is right only for a main-program
   global with no fill or capture write beside it. Anywhere else the
   append keeps `array` inline and is rejected (SB4065).
4. A function or capture whose first mention replaces a name it cannot see
   from outside introduces its own, as `local` would.

Placement follows the write. An accumulating write's keyword goes once,
before the outermost statement around it, so loop passes and `&&`
continuations keep their batches. A fill's keyword goes right before the
fill, because converted `mapfile` appends (DD131) where bash's replaced.
Only redirects, lists, pipelines, negations and `if`/`while`/`elif`
conditions move it outward, since none of those can hold a declaration
(SB4025). A one-line function's keyword line lands in front of the
definition, which has always made the name a global. A repeated declaration
in one scope converts without its keyword (SB5049).

Under `--no-taint`, HEAD's converter and compiler against the new pair, on
the 27 new convert specs:

| HEAD → now | Specs |
|---|---|
| loud → bash's output | `.199`, `.201`, `.203`, `.204`, `.208`, `.209`, `.211`, `.212`, `.218`, `.223` |
| silently wrong → bash's output | `.210` (`1` for `2`), `.213` and `.214` (fills appended across passes) |
| bash's output, both | `.200`, `.202`, `.206`, `.215`, `.224`, `.225` |
| loud, both | `.205`, `.216`, `.217`, `.219`-`.222` |
| bash's output → SB5049 | `.207` (below) |

`57.207`'s text is identical under both converters:
`y=$(array a=(s t); …)` followed by a main-program `a=(r)`. HEAD's compiler
let the capture's `array a` declare main's own binding (G1 below). It
matched bash only because main then replaced the value. The conversion is
now rejected, which the spec records.

Probes outside the specs moved the same way. `p7`, `g1`, `g2`, `cap1` and
`mw1` went from SB4065 to bash's output; `m4` went from a silent `2|1`
(bash `2|3`) to SB5055. Three conversions that HEAD got right now stop at
SB5039: `cap3`, `cap4` and a single-call `n2`, each a `len` of a capture's
own array. Rule 1 put `array a` in the capture, where HEAD had put it in
front of the line. That trips the known SB5039 false positive, which is next
in the chain. The same rule makes a called-twice `n2b` loud where HEAD
printed `2|4` against bash's `2|2`.

**Regressions caught before landing.** Each was a loud HEAD conversion that
an intermediate design made silent:

- after gate 2, `l2` (an append in a top-level loop) and `g3` (an append on
  an `&&` continuation line) printed `n=1` where HEAD said SB4065;
- an earlier design's per-scope keyword lines made `s8`, `m1` and `n1`
  compute wrong values where HEAD was loud.

All five now give bash's output or stay loud as on HEAD.

## One set of bindings for SB5049 and SB5082

The resolver binds names position-independently (DD86 rule 1). A global is
every name main introduces by any binder. A capture inherits every binding
of its enclosing body, including one introduced after the capture. Three
validator paths had their own narrower model, so the type checker was handed
two introductions of one binding. Where the types differed, it panicked
("checked binding cannot change type"). Where they agreed, it silently
merged a local into the enclosing variable.

- **SB5049's global list** (`check_no_shadow`) was a private
  `collect_top_level_decls` that held only declarations and assignments.
  It also descended into argument captures. A function's `array a` for a
  fill-introduced global therefore declared the global itself (`86.71`
  printed `1`). An `int` for a reader target was an ICE (`86.72`). A `for`
  variable was clobbered (`86.73`). A capture-owned name was wrongly treated
  as global (`86.74`). It now uses `bindings::global_names`, and
  `bindings::owned_names` is shared by the resolver and the validator.
- **G1: captures were scanned positionally.** `check_redeclaration` scanned
  a capture with copies of the enclosing maps, so a name the enclosing body
  introduces later was invisible. A capture's typed declaration of such a
  name is now SB5049, with its own message (`capture_shadow_diag`). It was
  an ICE when the types differed (`86.75`, and inside a function or a
  nested capture, `86.77` and `86.78`) and silent when they agreed (`86.76`,
  `86.79`).
- **G2: a capture's write did not reach the enclosing scan.** A bare write
  to an inherited binding now returns to the enclosing maps, so a later
  enclosing declaration is SB5082, as after the same write in place. A
  capture's `s=foo` followed by main's `int s=3` was an ICE (`86.81`). So
  was a capture's `readline` target (`86.82`) under `--no-taint`; with taint
  checking on, HEAD stopped first at the unattested read (SB5020).
- **G3: SB5082 counted only attest conversions.** It now uses the shared
  command-binding list, so reader and fill targets count. A `readline`
  target followed by `int` was an ICE under `--no-taint` (`86.83`), and an
  `argv` fill followed by `array a=(z)` silently reset the array, printing
  `3` and then `1` (`86.84`). This had drifted since journal 565's
  `note_attest_binding`.

**Reported:** three probes outside the specs move to SB5049, each as DD86
rule 2 or G1 requires:

- `fn f { str i=x }; f; for i in 1 2 { … }` compiled on HEAD, with `f`
  declaring the loop's global;
- `x=$(int s=1; …); str s=r` was the `86.75` ICE;
- `x=$(int s=1; …); s=r` was SB4030, because the capture's `int` had
  declared main's `s`.

## Specs

`spec/undeclared.sh` `ud.38`-`ud.55`, both modes:

| Ids | Form |
|---|---|
| `.38`-`.46` | SB5055 in a body, for an append, before a body's fill, in an uncalled body, in a loop's first pass, in a capture (two forms), in a capture in a function, and a slot write before the fill |
| `.47`-`.52` | controls: after a body's fill, after a fill in a loop, a capture's fill of a body local, declared locals, an inherited declared local, a slot write after the fill |
| `.53`-`.55` | `unset` before the first fill: top level, loop, `EXIT` handler |

The negatives assert the message text, not only the code.

`spec/scope.sh` `86.71`-`86.84`, both modes, are listed above; `86.80` is
the sibling-capture control. `spec/convert.sh` `57.199`-`57.225` are native
only, and each one that compiles round-trips its output in both backends.

## Negative controls and reversions

- **Compiler.** On `89213fc5`, exactly 12 ids per mode are red:
  `ud.38`-`.46` and `.53`-`.55`. Making SB5055 read `collections` again
  turns 15 red. Removing the fill's introduction turns `ud.47`, `.48`, `.49`
  and `.52` red. Removing the body-local declarations turns `.50` and `.51`
  red.
- **Scope.** The HEAD validator turns `86.71`-`.79` and `86.81`-`.84` red.
  The old global walker alone turns `.71`-`.74` red. Counting only attests
  turns `.82`-`.84` red, no write propagation turns `.81`-`.82` red, and no
  inheritance turns `.75`-`.79` red.
- **Converter.** HEAD's converter, with the new compiler, turns 17 red:
  `57.199`-`.201`, `.203`, `.204`, `.208`-`.218` and `.223`. `.202`,
  `.206`, `.224` and `.225` guard behaviour HEAD already had. `.205` and
  `.219`-`.222` pin loudness HEAD already had, so their control is the
  stubs. `.207` passes with HEAD's converter, whose text is identical;
  HEAD's compiler accepts that text (G1).

The 16 converter stubs, each rebuilt and run under `convert.sh`:

| Stub | Red |
|---|---|
| no rule 2 | `.201` |
| rule 2 even beside a fill | `.221` |
| rule 2 even beside a capture write | `.207`, `.222` |
| rule 3's append never rejected | `.205`, `.219`-`.222` |
| …rejected without its scope clause | `.205` |
| …without its fill clause | `.219` |
| …without its capture-write clause | `.220` |
| no rule 4 | `.200`, `.208` |
| rule 4 ignoring whether the name is global | `.207`, `.221`-`.223` |
| …global only by a top-level first keyword | `.207`, `.221`, `.222` |
| …global only by a main-program mention | `.223` |
| rule 4 ignoring inheritance | `.224` |
| no rule 1 | `.212` |
| rule 1 ignoring inheritance | `.225` |
| no one-line escape | `.206`, `.218`, `.223` |
| repeated declarations keep their keyword | `.202`, `.203` |

Rule 4 treats a name as global when the main program mentions it, or when
its first mention carries a keyword at top level. The last three rule-4
stubs drop one or both clauses.

Fourteen matched my predictions exactly. I predicted no reds from dropping
the main-program clause, because it decides only in programs that are loud
anyway, and got three; the combined stub, which drops both clauses, gained
the same three. The programs do stay loud with the same first diagnostic.
Main's `a=(r)` gains a second `array`, though, and those specs pin the
converted text. After the stubs, `convert.rs` matched its saved copy byte
for byte, and `convert.sh` passed 280/280 standalone.

## Found on the way

Filed as tasks; each is pre-existing unless stated.

- **A function body is judged where its definition sits.**
  `fn h { g=(q) }; - match ab "(a)" g; h` is SB5055, but with the fill
  before `fn h` the same body compiles and prints `q`. Functions are
  hoisted (DD86 rule 6), so which rule applies is DG's question:
  [`q-sb5055-function-body-judging`](../tasks/q-sb5055-function-body-judging.md).
- **A function's fill does not introduce its global for the caller.**
  `fn f { - match ab "(a)" g }; f; g=(q)` is SB5055 at `g=(q)`, while the
  top-level `- match ab "(a)" g; g=(q)` prints `q`. `FnBodyScope` discards
  the call's introductions.
  [`bug-function-fill-does-not-introduce-global`](../tasks/bug-function-fill-does-not-introduce-global.md).
- **A bash function's assignment writes a global; a converted one is
  local.** Silent on both converters:
  - `f() { n=$((n+1)); echo "$n"; }; f; f` prints `1 1` against bash's
    `1 2`;
  - its string twin prints `x x` against `x xx`;
  - a multi-line `a[$(($1))]=x` prints `1|1` against `1|2`.

  Six collection forms are loud on both converters: a function's
  assignment, append, element write, `mapfile` or `read -a`, read by main
  or by a sibling function. The append is SB4065. The others stop where
  main or the sibling reads a name that only `f` binds (SB5039, SB5031),
  which the SB5039 fix for capture-local bindings does not change.

  In a one-line function, an element write or append prints bash's output.
  There is no line for its keyword, so the converter puts it in front of the
  definition, which makes the name global. This task's placement turned the
  one-line append from SB4065 into bash's output. Whether a name is shared
  therefore depends on line layout.
  [`q-converter-implicit-function-globals`](../tasks/q-converter-implicit-function-globals.md).
- **"Introduced nowhere" for a name another scope introduces.** SB5031,
  SB5039 and SB4030 call a name that another function or a capture
  introduces "assigned nowhere (possible typo)" or "introduced nowhere".
  The rejections are intended. The wording sends the reader hunting for a
  typo, and converted bash reaches it whenever a global write becomes a
  local binding. An element read `${m[k]}` is also advised to write the
  scalar `${m:-DEFAULT}`.
  [`diag-introduced-nowhere-in-another-scope`](../tasks/diag-introduced-nowhere-in-another-scope.md).
- **A write inside a bash subshell persists in sash.** Bash runs `$( )`
  and every pipeline stage in a subshell. Sash runs a capture, and a final
  reader stage, in the same process (DD86 rule 8, DD88, DD20). Silent on
  both converters and in both backends:
  - `x=$(a=(p); y=$(a=(q); …); echo "$y ${a[0]}")` prints `q q` against
    `q p`;
  - a capture's `a=(z)` inside a function prints `z z` against `z x`;
  - a capture's `a+=(q)` beside a global prints `2 2` against `2 1`;
  - a capture's `s=b`, or its `unset s` (converted to `s=""`), changes the
    caller's `s`;
  - `echo a | read x` sets `x`, and a `while read` final stage keeps what
    it accumulates, where bash discards both. That sash behaviour is
    DD20's, so the task's answer there is a `# CHECK:` hint.

  `nest` is the same shape and loud only through SB5039, so fixing SB5039
  alone would make it silent. `nest2`, which reads an element instead of
  `len`, is already silent: `q q` against `q none`.
  [`bug-convert-capture-writes-persist`](../tasks/bug-convert-capture-writes-persist.md)
  therefore precedes the SB5039 item.
- **`cd`, `exit` and `exec` redirections in a substitution act on the whole
  program.** The script-directory idiom
  `here=$(cd "$(dirname "$0")" && pwd)` leaves a converted program in the
  script's directory. A following `echo hi > out.txt` then writes beside the
  script instead of in the caller's directory. `x=$(echo a; exit 0)` ends
  the program silently with status 0. `x=$(exec 2>/dev/null; …)` discards
  stderr for the rest of the run, including the program's own abort message.
  Same converted text and output on HEAD, in both backends. Sash's semantics
  are deliberate (DD86, DD88). DD38's coercion table already names save and
  restore for bash's directory isolation, but the converter applies neither
  that nor a rejection. `( … )`, and `umask`, `trap`, `shift` or `export` in
  a substitution, are already loud.
  [`bug-convert-subshell-process-state-escapes`](../tasks/bug-convert-subshell-process-state-escapes.md).
- **A valueless `declare -a` in a loop resets the array.** Bash's is a
  no-op. `for i in 1 2; do declare -a a; a+=(x); …; done` prints `1 1|1 2`
  against `1 1|2 2`, on both converters. A `local -a` in a function's loop,
  and a declaration in the inner of two loops, do the same. An undeclared
  append in a function's nested loops is SB4065. It must stay loud: hoisting
  its keyword to the function body would reset the array on every call,
  silently.
  [`bug-convert-loop-redeclaration-resets`](../tasks/bug-convert-loop-redeclaration-resets.md).
- **Expansions after whitespace in a string stay unconverted.**
  tree-sitter-bash starts a node that follows whitespace-only string
  content on the whitespace, and the converter tests that node's text for a
  leading `${` or backtick. Journal 289 fixed the same folding for `$name`
  alone. Each braced family `convert_expansion` rewrites stays as written
  and is loud: `" ${#a[@]}"`, `"$s ${#s}"` and `"${#s}	${#s}"` keep
  `${#…}` (SB4038), and `" ${1}"` is SB5024. A backtick substitution is
  silent: `` echo " `echo y`" `` prints the backticks where bash prints
  ` y`. Same output on HEAD.
  [`bug-convert-whitespace-folded-expansions`](../tasks/bug-convert-whitespace-folded-expansions.md).
- **A converted fill appends where `mapfile` replaced.** A function's
  `mapfile` called twice prints `2|4` against `2|2`, and `5` against `2`
  beside a main-program `a=(r)`. Same output on HEAD. This is evidence for
  [`convert-glob-scratch-regex-migration`](../tasks/convert-glob-scratch-regex-migration.md).
- **SB5039 evidence.** Ten converted programs stop at SB5039 on a `len` of a
  capture-written array, including `cap3`, `cap4`, `n2` and `n2b` above.
  With `join` in place of `len`, seven compute bash's output. `cap2` and
  `d1c` stay loud (SB5055, and SB5050 for a function's dead private array),
  and `nest` gives the C-class `2 2`. They are now in
  [`bug-len-capture-local-binding`](../tasks/bug-len-capture-local-binding.md).
- **Twelve converted collection forms fail to compile**, `cl1`-`cl12` in
  [`bug-convert-output-fails-to-compile`](../tasks/bug-convert-output-fails-to-compile.md).
  Every one is loud.

## Gate

| Gate | Rows | Checks | New ids |
|---|---|---|---|
| 1 | 7897822-7911810 | 13989 | 36: `ud.38`-`.55`, both modes |
| 2 | 7911811-7925809 | 13999 | 10: `57.199`-`.208` |
| 3 | 7925810-7939817 | 14008 | 9: `57.209`-`.217` |
| 4 | 7939818-7953861 | 14044 | 36: `86.71`-`.84` in both modes, `57.218`-`.225` |

Each gate passed with no failures, flips or retirements. Gate 2 was
superseded when `l2` and `g3` turned up after it. The final gate,
`NEW=36 mk -p 1 gate`, passes with 14022 passing and 22 C skips. Its 36
first-ever ids are exactly the predicted ones. Across the task, 91 ids are
added and none retired. Compiler, converter and expand units pass 309/27/20.
The label `89213fc5` is the pre-commit HEAD under which the working-tree
sweeps ran.
