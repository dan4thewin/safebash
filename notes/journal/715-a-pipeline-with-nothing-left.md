title: "A pipeline with nothing left"
date: 2026-12-13

# A pipeline with nothing left

DG answered the enforcement question in
[journal 714](714-captures-hold-one-producer.md) with "B": validate, then
narrow. [DD139](../decisions/DD139-capture-single-producer.md) and
[enforce-capture-single-producer](../tasks/enforce-capture-single-producer.md)
record the choice. The validator refuses each non-producer shape with a
located diagnostic naming the repair. One conversion then gives every later
pass a one-producer type, and the anonymous-body machinery is deleted rather
than guarded. The IR moves to version 10.

Journal 714 also found a bug, so under the bug policy it landed first. This
entry records that fix. Enforcement starts next.

## The bug

[bug-sb5012-misses-all-suppressed-pipeline](../tasks/bug-sb5012-misses-all-suppressed-pipeline.md):
`- /bin/sh -c "exit 4" | - /bin/cat` followed by `echo "st=$?"` compiled
and printed `st=0`. DD55 rule 7 says consuming a pipeline's aggregate
requires an unsuppressed stage, and its "Suppression with `-`" section makes
`$?` after `- cmd` a compile error. An all-suppressed pipeline's aggregate
covers no stage, so the 0 was a status nothing produced. In a function,
`return $?` forwarded it.

`leaf_status_after` returned `Discarded` only for a `StmtKind::Suppressed`
statement. A pipeline counted as command-like, so it always left `$?`
available.

## The fix

`ir::Pipeline::has_unsuppressed_stage` is the one classification. It peels
each stage with `Statement::stage_marks`, the same peel that builds
lowering's per-stage suppression mask, so the validator and the backends
cannot disagree about which stages count. A stage's `-` binds outside its
redirect (`Suppressed(Redirected(...))` in the IR), and `stage_marks` sees
it.

In validate.rs, `is_suppressed` became `discards_status`: `- cmd` or a
pipeline with no unsuppressed stage. `taint_multi_stage_pipeline` held an
inline copy of the same test for its abort accounting; it now calls the
shared predicate. [reject-discarded-status-consumers](../tasks/reject-discarded-status-consumers.md)
must use it for its consumer refusals.

As I read DD55, nothing else changes. A partially suppressed pipeline still
reads its aggregate over the remaining stages. An all-suppressed pipeline is
still a legal statement, and an all-suppressed condition still compiles;
rejecting the condition is reject-discarded-status-consumers' work. One
consequence is new. `if - a | - b { echo "$?" }` printed 0 and now draws the
same SB5012 at the read. As before, a branch may read `$?` only as its first
expression.

## Probes

Pre-fix binary against the fixed one, native with `--no-taint`, comparing
full diagnostic text. The fixed compiler gives the same results with taint
enabled and in `--emit-c`.

| Program | Before | After |
|---|---|---|
| `- sh -c "exit 4" \| - cat`; `echo "st=$?"` | `st=0` | SB5012 discarded, at the read |
| `fn f { - false \| - false; return $? }`; `- f` | compiles | SB5012 discarded, at `$?` |
| three suppressed stages, then `$?` | `st=0` | SB5012 discarded |
| `- sh -c "exit 4" >/dev/null \| - cat`, then `$?` | `st=0` | SB5012 discarded |
| `- echo a \| - cat >/dev/null`, then `$?` | `st=0` | SB5012 discarded |
| all-suppressed, then `(( s = $? ))` | prints 0 | SB5012 discarded |
| `if - false \| - false { echo "st=$?" }` and the `while` form | `st=0` | SB5012 discarded |
| `- sh -c "exit 4" \| cat`, then `$?` | `st=0` | same |
| `- sh -c "exit 4" \| sh -c "cat >/dev/null; exit 5"` | aborts, 5 | same |
| `- echo a \| - cat` as a statement | runs | same |
| `- false` then `$?`, at top level and in a function | SB5012 discarded | same |
| `if /bin/true { - a \| - b; echo "st=$?" }` | SB5012 consumed | same |

## Specs

errors.sh gains `55.148`-`55.150`, ids that spec.db had never recorded. Both
collision checks are clean. Each spec loops over no flag, `--no-taint` and
`--no-taint-cst`. The two refusals assert the located SB5012 and the
discarded reason, because SB5012 has several raise sites and reasons:

- `55.148`: top level, with two stages, three stages and a redirected stage.
- `55.149`: `return $?` in a function body.
- `55.150`: the control. A handling branch reads the unsuppressed stage's 3,
  not the suppressed stage's 4. An all-suppressed pipeline still runs as a
  statement.

The pre-fix binary fails `55.148` and `55.149` in both modes and passes
`55.150`. A control pins behaviour that was already right, so it cannot fail
before the fix. The task's last gate had said "each failing on the pre-fix
binary", which no control can do; it now names only the refusals.

## Evidence

The errors.sh plan rises from 732 to 735 per mode.

`NEW=6 mk -p 1 gate` runs `mk -p 1 test` first, which passes 312 sash, 27
converter and 34 expander units. Its static checks are clean: duplicate and
variable ids, plan against `chk`, and the SB census in both directions. The
sweep covers rowids 8,253,670-8,268,105: 7,373 native and 7,063 C checks,
the plan sums, with 14,414 passing and 22 skipped. It records exactly six
first-ever ids, `55.148`-`55.150` in both modes, with no failures, flips,
retirements, plan mismatches or ghosts. The independent comparison
controls pass.

Formatting, Clippy, totality and touched-function complexity pass at
commit.
