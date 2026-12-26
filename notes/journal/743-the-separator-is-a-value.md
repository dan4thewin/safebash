title: "The separator is a value"
date: 2026-12-26

# The separator is a value

This is the second determined item journal 741 queued:
[join-dynamic-separator](../tasks/join-dynamic-separator.md) (P3). DD106 chose
"reject now, support later" for a non-literal `join` separator and filed this
task; SB5074 was to retire when it landed. Its one open choice, how the SSA
carries the separator, is internal.

- `$(join a "$sep")`, `$(join a $sep)`, `$(join a "$(f)")` and
  `$(join a "${sep}tail")` now join with the separator's **value**, in native
  and C. SB5074 is retired.
- An absent separator is still one space; `""` and a value that is empty at
  run time both concatenate.
- The string-operand rules now cover the slot: SB5070 refuses a splat and
  SB4030 an int. SB5020 already refused a tainted separator.
- SB5070's remedy now writes the joined text at the splat's own position and
  keeps a written `-`. This was wrong before for `sub`, `match` and `rglob`.
- There are 10 new specs per mode, and five existing ones are migrated.

## Representation

The separator used to ride in `SsaValue::ParamExpansion.operand`, a
compile-time `String`. The task offered two shapes: a new variant beside the
literal path, or widening that operand for every `ParamExpansion` consumer.
I took a third that keeps the first's isolation without its second path:
every `join` lowers to a new `SsaValue::TableJoin { array, separator }`, and
the `arrjoin` operator is retired.

- `join_intrinsic` lowers the separator with `expr_to_value`, like any
  operand. An absent separator becomes `SsaValue::Literal(" ")` there, so
  neither back end needs a sentinel for "absent" (DD106's sibling bug).
- Native `handle_table_join` and C `emit_table_join_c` evaluate the separator
  and call the runtime's existing `sash_table_join`, which already took a
  counted separator. `arrvals` shares the emitters with a fixed space.
- The walkers gained their arms: SSA reads/rewrites and its two unit tests,
  `ssa_taint` (`join_taint`), `regex_proof::stable_index`, and
  `retain_args`, `lift_int_func_calls` and `needs_lift`. An integer
  function in the separator, `"$(( (g) ))"`, is lifted like any other
  operand's.
- Deleted: `flag_join_separator`, native `emit_array_join_expansion` and
  `intern_join_separator`, C's `arrjoin_separator` path, and the ICE test
  `join_non_literal_separator_is_a_loud_ice`, which the specs now replace.
  `ir::literal_word_text` keeps its `readline` caller.
- `--emit-ir` needed no change: it exports source structure, not `SsaValue`.

## Rules for the slot

`string_operand_slots` gives `join` slot `1..2`, as `arg` has, so SB4030
reports an int separator with the `toupper` wording and a `join`-shaped
example: ``$(join a "${…}")``. `check_command_splat_operand` scans the same
slot for SB5070, as it scans `rglob`'s directory. The collection operand keeps
its own checks: `check_join_operand`'s SB4030, and SB5062 for a splat.

A reversion stub dropped both extensions. `errors.sh` under native then
failed exactly `jsep.13` and `jsep.14`, and the stubbed compiler printed
`xp qy` for `$(join a @b)` and `x3y` for an int separator. Both rules are
therefore load-bearing; without them the slot would silently accept what
`toupper` refuses.

## The remedy fix

Extending SB5070 exposed how its remedy was written. It always placed the
joined text first and dropped a written `-`:

| Program | Before | Now |
|---|---|---|
| `x=$(- sub "$s" @b z)` | ``$(sub "$(join b SEP)" …)`` | ``$(- sub … "$(join b SEP)" …)`` |
| `if match abc @b` | ``match "$(join b SEP)" …`` | ``match … "$(join b SEP)"`` |
| `rglob r @b x` | ``rglob "$(join b SEP)" …`` | ``rglob … "$(join b SEP)" …`` |
| `$(join a @b)` | (SB5074) | ``$(join … "$(join b SEP)")`` |

The old `sub` advice drops the `-` SB4018 requires there, and points at the
subject slot; the `rglob` advice points at the target array. I treated this
as a bug tightly coupled to the extension and fixed it. A `SplatSite` enum
replaces the `in_cmdsub` flag and records the `-`. `75.252` and `75.253` pin
the first two rows.

## Evaluation order

`join` reads its collection when it runs, after its separator. With
`fn f { a=(y z); write "+"; }`, `$(join a "$(f)")` prints `y+z`, and an
element write is seen the same way (`jsep.15`, `.16`).

I first annotated those specs with DD86 rule 9 and misquoted it. Rule 9 is
"evaluate reached words and their components left-to-right and retain
earlier values before later effects"; rule 10 evaluates arguments before the
command body. As I read them, the earlier value a collection-name operand
retains is its name (DD100), and the contents are read in the body. A
subscript also reads its collection after its key: `${a[$(( (f) ))]}` and
`${m[$(f)]}` both see f's write, on the base and the new binary, native and
C. There, though, the data forces the order; `join` has no such dependency,
so this is a choice, and DD106 now states it as rule 3 for DG's veto.

The general argument-order bug is untouched and still belongs to
[q-capture-hoisting-order](../tasks/q-capture-hoisting-order.md) (P2):
`echo "$s" "$(f)"` prints `y +` where `x +` is required. I added a note there
so its implementation does not snapshot a collection operand without a
ruling.

## Specs

`errors.sh` (plan 779 → 787):
- `jsep.1`-`.3` and `.8` asserted SB5074 and now assert the join: `$sep`,
  `"$sep"`, `"$(echo -)"` and `"${sep}tail"`. They passed before and after,
  so the gate counts no flip.
- `jsep.9` a function's output; `jsep.10` an empty value beside `""` and an
  absent separator, `[xy][xy][x y]`.
- `jsep.11` a tainted separator raises exactly one diagnostic, SB5020;
  `jsep.12` attests it and joins with the run-time value under
  `run_sash_under … env JSEP=,`.
- `jsep.13` SB5070 and `jsep.14` SB4030, each with its remedy text.
- `jsep.15`-`.16` the evaluation order above.

`types.sh` (619 → 621): `75.252` and `75.253`, the remedy rows. `coverage.sh`
keeps 368: `cov.143` exercised the literal path and now exercises the lifted
integer-function separator, `p7q`.

## Docs and records

DD106 is amended in place. Its title, rules and slug change, since "literal"
no longer describes it: the file is now `DD106-join-separator.md`, and nothing
linked the old name. Its status is now implemented, as journals 725 and 737
recorded for DD134 and DD133: all three rules are delivered. (I first kept
it at accepted, misreading the rule that preserves dispositions; that rule
governs formatting repairs, not a delivery.) DD105's note that `join`'s
separator "must be a literal" and DD65's `arrjoin` mention are struck.
`SPEC-outline.md` §7 no longer says "literal separator". The task is closed;
`trace-arrvals-c-backend-join`'s first gate named the deleted
`arrjoin_separator` and now names the surviving `arrvals` arm, with the same
intent.

## Choices for DG's veto

1. `SsaValue::TableJoin` for every `join`, with `arrjoin` retired, rather
   than either of the task's two shapes.
2. An absent separator lowers to the value `" "` in the transform.
3. SB5070 and SB4030 extend to the separator.
4. Rule 3's order: separator first, then the collection, read in the body.
5. The remedy fix, which I treated as a bug and changed for `sub`, `match`
   and `rglob` too.
6. `cov.143` migrated rather than retired.
7. The ICE unit test deleted as a rival of the specs.
8. The DD106 rename and the reworded `trace-arrvals` gate.

## Verification

- **Negative control.** Under native, the pre-change binary fails exactly
  `jsep.1`-`.3`, `.8`-`.16`, `75.252`, `75.253` and `cov.143`, and passes
  every other check in the three files.
- **Reversion stub.** As above: exactly `jsep.13` and `.14`.
- **Standalone runs.** `errors.sh` 787/787, `types.sh` 621/621 and
  `coverage.sh` 368/368, native and C.
- **Units.** `mk -p 1 test` passes 319/34/36; 742's 320 less the deleted
  ICE test.
- **Static checks.** No duplicate or variable-id collisions, plans agree
  with their checks, and the SB census is empty in both directions.

## Gate

The gate passed: the sweep took 444 s, at rows 8840030-8855539. It ran
15510 checks, 7982 native and 7528 C; 15486 passed, and 24 C checks were
skipped. It predicted, and found, the 20 first-ever ids: `jsep.9`-`.16`,
`75.252` and `75.253`, in both modes. There were no flips, retirements,
failures or ghosts. The comparison controls passed, and liveness is 230.
Only notes and docs changed after the sweep began.

## The rest of the pass

This was the last determined item in journal 741's triage. The nineteen open
`kind: compiler` tasks that remain are exactly its skips: none has been filed
since, and as I read their records none has become determined. Each still
waits on a ruling from DG, on its blocker, or on a decision to take on large
or complex work. Journal 741 gives each one's reason.

## Not exercised

I did not run the QEMU gate, sash-trace's campaign or the C++ spec campaign.

## Noticed

- **`[-,]` is SB5023.** `jsep.12`'s attest first used `^[-,]$`; DD39 wants
  the dash escaped, `^[\-,]$`. That is deliberate.
- **toupper's SB4030 example ends in `…`**, `$(toupper "${…}" …)`, though it
  takes one operand. The default example serves every multi-operand command;
  it predates this change, and I left it.
