title: "BUG: `${n:?msg}` on an int is typed as a string, unlike `$n` and `${n:-…}`"
status: done
priority: P2
kind: bug
depends: []
gates:
  - "`${n:?msg}` on an int has n's type, as `${n:-…}` already does: d1, e4, e5, e6, d4 and d5 become SB4030, like their `$n` twins"
  - "d6 compiles and prints 6, and k4 prints `[5]`"
  - "x1 `int n=5` / `exit ${n:?bad}` compiles and exits 5"
  - "specs pin d1 and d6 in both backends"

## Delivered, 2026-12-02

The shared `parameter_expansion_type` classifier now preserves the subject's
type for `:?`, using the same binding lookup as `:-`. This repairs both
integer admission and string-context rejection, including cells, forwarded
slots and nested captures. Truly unconstrained slots remain unknown rather
than becoming strings in the retained metadata.

`spec/types.sh` `intdisp.1`-`.5` pin typed and inferred assignments, zero,
the exit sink, test rejection, collection initializers and slot/capture
propagation. All five fail against the original compiler and an independently
compiled final-tree reversion in both modes; the other 518 type checks pass
in each control. The extended retained-type API assertion independently
fails for an unconstrained required slot and passes after restoration.

All named gates above were also executed through the real CLI in both modes:
d1/e4/e5/e6/d4/d5 reject with SB4030; d6 prints `6`, k4 prints `[5]`, and
x1 exits 5. The handled x3 integer return still returns 5.
The predicted 13714-check ordinary gate passes with exactly ten new mode
identities and no changed or retired prior results.

Delivered on `cpp-current-main-integration`; native main is unchanged.
[Experiment journal 042](../../notes-exp/journal/042-integer-require-types.md)
records this coupled prerequisite of shared checked-fact retention.
`bug-return-status-string-operand` remains open: no return exception,
arithmetic-conversion policy, runtime require trigger or elision rule changed.

## Original finding, 2026-10-25

The observations and probe IDs below describe the pre-repair compiler.

`expr_type` types `${n:-…}` as n's type but `${n:?msg}` as a string. So for
an int `n`, the `:?` form slips past every check that asks whether an operand
is an int. That includes D1's rule (DD#30's addendum of 2026-10-25: a
whole-int operand of `[[ ]]`, a dispatch or an attest predicate is SB4030) and
the assignment checker. Every program starts with `int n=5`:

| Id | Program | Today | The `$n` or `${n:-0}` twin |
|---|---|---|---|
| d1 | `if [[ ${n:?bad} == 5 ]] { echo T } else { echo F }` | prints `T` | d3 `$n`, d2 `${n:-0}`: SB4030 |
| e4 | `if [[ -n ${n:?bad} ]] { echo T }` | prints `T` | SB4030 |
| e5 | `attest n [[ ${n:?bad} == 5 ]]` / `echo "$n"` | prints `5` | SB4030 |
| e6 | `[[ ${n:?bad} == 5 {echo five} \|\| {echo other} ]]` | prints `five` | SB4030 |
| d4 | `str s=${n:?bad}` / `echo "[$s]"` | prints `[5]` | d7 `str s=$n`: SB4030 |
| d5 | `s=${n:?bad}` / `s+=x` / `echo "[$s]"` | prints `[5x]` | k1 `s=$n`, k2 `s=${n:-0}`: SB4030 (`s` is inferred int) |
| d6 | `int m=${n:?bad}` / `m+=1` / `echo "$m"` | SB4030 "cannot assign string value to int variable `m`" | k3 `int m=${n:-0}`: prints `[5]` |

d6 (and k4, `int m=${n:?bad}` / `echo "[$m]"`) is a false rejection; the
other rows are false acceptances. Both backends agree. The fault is
pre-existing; D1's walker reaches these operands, and `expr_type` answers
String.

The cause is one match arm in `type_check::parameter_expansion_type`:
`":-" | "-" => env.var_type(&pe.name)`. `:?` falls through to String.
The checker asks `expr_type` and now supplies lowering's type map directly
(journal 565); the separate `infer_types` walker was deleted. This expression
classification remained unchanged until the repair above.

The arm's `"-"` alternative is unreachable from source: `${n-0}` and
`${n?bad}` (no colon) are SB4034 (e3, e2). `${n:~}` is SB5046 (e1).

## Fix

The type-preservation requirement is settled by the existing subject-type
rule and DG's 2026-11-06 explicit-conversion ruling (DD89, journal 579).
Add `":?"` to that arm.
`${n:?msg}` yields `$n` or aborts, so its type is n's type, as `${n:-…}`'s
already is. This is a prerequisite for removing the return operand guard's
string-disposition exception, not another language-policy question.
The repair above implements that correction.

## Related

- DD#30's addendum of 2026-10-25 cites this task.
- B5 in `batch-531-findings` is closed (journal 565): END received the
  same operand checks. The `:?` classification gap remained in both roots
  until the shared correction above.
- The int sink (`a875d58`) asks `expr_type` too, so `int n=5` /
  `exit ${n:?bad}` is a false SB4030, "that operand is string-typed", in both
  backends, while `exit ${n:-0}` exits 5. Found 2026-10-27 in the F1+F4 port
  (`files/port-f1f4-probes.tar.gz`, `rt3/` x1, x2). The same arm fixes it.
  `bug-return-status-string-operand` now depends on this repair under DG's
  explicit-conversion ruling: `return ${n:?bad}` returns 5 today (x3)
  and must not become a false rejection.

Found during the batch-531 port (step D1, probing the operand spellings the
new rule must reach). Filed under DG's rule for the port that questions and
uncovered cases become backlog tasks.
