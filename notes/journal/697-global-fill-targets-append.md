title: "Global fill targets append"
date: 2026-12-11

# Global fill targets append

This is the third item of DG's backlog chain (journal 695). It is the
first of the two pre-existing bugs that journal 696 found:
[`bug-loop-autodeclared-fill-target-resets`](../tasks/bug-loop-autodeclared-fill-target-resets.md).

## The fault

DD131 rule 5 says an ordinary fill destination appends each operation's
complete batch. Rule 6 restarts only a scratch construction site. On
`e4b39bd7`, an undeclared top-level target instead restarted empty each
time a re-executed fill site ran. Native and C were identical:

- in a top-level `while`, `until` or C-style `for`, in body and condition
  position and in nested loops, for every filler (`read`, `argv`, `keys`,
  `match`, `matchall`, `glob`, `rglob`). The task's table has the forms:
  `2 2 2 end=2` where `2 4 6 end=6` is required;
- in a loop inside an `EXIT` handler;
- in a `while readline` loop fed by a pipeline.

The probes also showed it was not confined to loops.
`fn f { - match "a$1" "a([0-9])" G }; f 1; f 2; - match b1 "b([0-9])" G`
printed `b1,1`, not `a1,1,a2,2,b1,1`. The first top-level fill site
emptied a global that two calls had already filled.

## Cause

`autodeclare_bulk_target` (`transform/stmt_handlers.rs`) emits an empty
collection `Assign` at the fill site when the target is not yet in
`state.collections`. Two ways reach that site with the registration
missing:

- `lower_loop` lowers a body twice and restores `state.collections` before
  pass 2. That restore is journal 265's segfault fix: without it, pass 1's
  registration made pass 2 skip the initializer entirely. With it, pass 2
  places the `Assign` inside the loop, where it runs on every iteration.
- A function body is lowered under its own state, so its registration of a
  global target is invisible to main's later fill site.

In both cases the `Assign` lands where the DD131 contract has no reset at
all.

## The fix

A global table target gets no auto-declaration `Assign`.
`autodeclare_bulk_target` still registers the name and returns early when
`ssa.globals` records it as a `Table`. The table needs no initializer:

- Every table global already has static, zero-initialized storage, which
  is an empty table: `define_globals`/`global_initializer` natively, and
  `static i64 {base}_empty[5]` in the C backend. It lives for the whole
  program, so the empty collection is the target's state before its first
  fill, exactly as DD131 requires.
- A `lookup` of a name never defined in SSA yields version 0, which is the
  global slot. Phis treat an absent name as version 0 as well.
- `ssa_taint` treats an unknown version as clean, and a published fill's
  taint is the source joined with `append_to`, so taint still accumulates.

The other target kinds keep their initializers, and none of them is
reachable by the new early return:

- `restart_scratch` registers a scratch name first and constructs it fresh
  (DD131 rule 6).
- `initialize_body_locals` registers a function's private targets at entry
  and skips globals (DD86 rule 3).
- A DD100 slot resolves to its caller's name.

`--emit-c`, renumbered so temporary numbering does not count, differs
between base and fixed only by the removed reset: `X_ptr`/`X_len` set to a
new `sash_table_new` table. A declared target and a scratch target produce
byte-identical C.

Validation already modelled fills as appends. A tainted fill followed by a
clean fill, then a read of `${ARR[0]}`, is SB5020 on base too. The
generated program now agrees with the check that was already applied to it.

Converted Bash is not exposed by this change. For a replacement-intent
`mapfile -t lines` in a top-level `while`, `sash-convert` emits an
explicit `array lines` declaration inside the loop. A declaration keeps its
own reset, and after its two review items are finished the converted
program prints `2|2` on both binaries. `read -r -a parts` likewise gets a
declaration in the loop, or a MANUAL item when the read is the loop
condition. Replacement-intent translation in general stays with
[`convert-glob-scratch-regex-migration`](../tasks/convert-glob-scratch-regex-migration.md).

## Spec contract changes

Four existing specs pinned the reset. Each assertion moves to a fresh id
with the same program, asserting accumulation, so no id's history compares
the old contract with the new one:

| Retired | Fresh | Was | Now |
|---|---|---|---|
| `14.39` | `14.72` | `n=1` three times | `n=1 n=2 n=3` |
| `pipeown.2` | `pipeown.44` | `two:2` | `two:4` |
| `pipeown.36` | `pipeown.45` | `two:1:6` | `two:2:6` |
| `pipeown.38` | `pipeown.46` | `two:from-file` | `two:from-file from-file` |

`14.39` was journal 265's "the slot stays valid on every iteration"
segfault control (`spec/commands.sh`). The three `pipeown` specs are
journal 527's reader-ownership cases (`spec/pipe_functions.sh`): each
nested or redirected bulk reader reads its own input, not the outer loop's
pipe. Their counts were incidental. All four were written before DD131's
append rule landed on 2026-11-18, and they kept passing afterwards only
because of this bug. The ownership claims still hold, since the outer loop
still sees both of its records. Each fresh id also asserts `-z $err`.
`14.37`, `14.38` and `14.40`, the other segfault controls, are unchanged
and green.

I listed `14.39` in the task before starting. The first gate found the
three `pipeown` specs; that is recorded under Gate.

## Specs

`fillacc.32`-`.45` in `spec/fillers.sh` run in both modes:

| Id | Form |
|---|---|
| `.32` | `while` body: `len` after each batch, then `join` |
| `.33` | `until`, C-style `for`, a fill under `if` in a loop body |
| `.34` | nested `while` loops |
| `.35` | the fill as the `while` condition |
| `.36`-`.40` | `read`, `argv` (runtime argument), `keys`, `matchall`, `glob` + `rglob` |
| `.41` | function calls fill a global, then the first top-level fill site |
| `.42` | a loop in an `EXIT` handler |
| `.43` | a `while readline` loop fed by a pipeline |
| `.44` | control: zero-trip loop stays empty; scratch `_m` is fresh per pass |
| `.45` | control: a function-private target is fresh per call (DD86 rule 3) |

On `e4b39bd7`, and on an independent reversion that removes only the new
`ssa.globals` condition and is rebuilt, the same 16 ids per mode are red in
both modes: `fillacc.32`-`.43`, `14.72` and `pipeown.44`-`.46`. The
controls `fillacc.44` and `.45` stay green. The restored fix was rebuilt
and checked against a positive control (`pipeown.44`'s program prints
`two:4`) before the second gate.

## Classified on the way

- **A fill inside a capture is visible to the parent** when it writes an
  inherited binding. After a top-level `- match "z1" "z([0-9])" m`,
  `str x=$(- match "a1" "a([0-9])" m; echo hi)` leaves `m` as
  `z1,1,a1,1`. DD86 rule 8 makes that deliberate: legal same-process
  writes to inherited bindings persist.
- **A capture-local or function-local name read at top level is SB5039.**
  That is consistent with DD86: a name first introduced inside a capture
  or function body is local to it.

## Found on the way: an SB5039 false positive

`str y=$(array n=(a b); echo "in=$(len n)")` is rejected with SB5039,
though DD86 puts `n` in the capture's own scope. The same happens for
`argv` and `match` introductions, at top level and in function bodies;
`$(join n ,)` in the same position compiles. `check_len_operands` runs a
private walker that hands capture bodies the enclosing scope. The SB5031
walker fixed the identical false positive in `check_cmdsub_reads`, and the
fork never received that fix. It is the pre-existing
[`bug-len-capture-local-binding`](../tasks/bug-len-capture-local-binding.md),
found on 2026-12-02. I first filed a duplicate, then merged its fill-form
repros and walker trace into that task. It is next in the chain after the
SB5055 item.

## Gate

The first gate, `NEW=30 RETIRED=2` at rows 7869916-7883868, failed. Six
ids flipped from passing to failing: `pipeown.2`, `.36` and `.38` in both
modes. Those are the reader-ownership specs above, which also pinned the
reset. My standalone runs had covered only the two files I had edited; the
full sweep is what found the third. The run's other checks matched the
predictions: 30 first-ever ids, and the retirement of `14.39` in both
modes.

After the three moved to fresh ids, `NEW=6 RETIRED=6 mk -p 1 gate` passes
at rows 7883869-7897821. The sweep has 13953 checks: 13931 pass and 22 are
C skips, with no failures or flips. Its six first-ever ids are
`pipeown.44`-`.46`, and its six retirements are `pipeown.2`, `.36` and `.38`,
each in both modes. Across the two runs the task adds 36 ids and retires 8.
Compiler, converter and expand units pass 309/27/20. The label `e4b39bd7`
is the pre-commit HEAD under which the working-tree sweeps ran.
