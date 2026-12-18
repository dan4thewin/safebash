title: "Bug: a final-stage loop that reads under `!` (`until ! readline x`) is a false SB4073"
status: done
outcome: pushed
priority: P3
kind: bug
component: [sash]
depends: []
gates:
  - "w5 and w7–w10 compile and read their input in both backends: w5, w7, w8 and w10 print `got a`, `got b`, `after`; w9 prints `after`"
  - "a final-stage loop that really does not read its input is still SB4073 (pf specs unchanged)"
  - "specs pin w7, w9 and w10 in both backends"

## Resolution (journal 721)

[Journal 721](../journal/721-every-stage-reads-its-pipe.md) fixed this
while it implemented DD#122 rule 8. The bug blocked that work, because
SB4077 searches the same reader scope. The fix is the one proposed under
Fix direction. `binds_a_pipe_reader` and SB4077's `redirected_pipe_reader`
now share one walker, `find_in_reader_scope` (ir.rs), which stops only at a
multi-stage pipeline. A one-command pipeline is the `!` sugar, which
lowering runs in place, so it is no boundary. DD#122 rule 2 records that a
`!` over a reader is no boundary.

The gates:
1. w7, w8 and w10 print `got a`, `got b`, `after` in both backends. w9 as
   written is now SB5050 1:32, "variable `x` is assigned but never read",
   because its body never reads `x`. The false SB4073 had masked that
   genuine diagnostic. With `x` read, w9 prints `after` (pf.86). w5 compiles
   and prints `got a`, `got b`, `after`. On the FLAG: DG ruled on
   2026-10-30 that a `-` never prefixes a compound, so I read w5's final
   verdict as that refusal and moved it to `retire-suppression-on-compounds`.
   Journal 721 records that reading for DG's veto.
2. Loops that really do not read are still SB4073. pf.31, pf.32 and pf.67
   pass unchanged, and pread.26 adds a loop whose only `read` is a value
   split.
3. pf.85 (w7), pf.86 (w9, reading `x`) and pf.87 (w10) pin the fix in both
   backends. All three are SB4073 on base `0cbd0dfd`. A reversion stub that
   restores the old boundary at every pipeline turns exactly pf.85-87,
   pread.40 and pread.43 red.

## Found

2026-10-27, while porting F1+F4 (journal 537). It is **pre-existing**: the
same programs are SB4073 at `8e28c61` (before F1+F4). There SB4073 called
every loop a `while`; F1+F4 made it name the keyword (pf.67, pf.68).

A loop as a pipeline's last stage must read the pipe (DD#122), and SB4073
rejects one that never does. These loops do read it, under `!`, and are
rejected anyway, with the advice to "add one":

| Id | Program | Result |
|---|---|---|
| w7 | `/bin/printf "a\nb\n" \| until ! readline x { echo "got ${x:!}" }` then `echo after` | SB4073 1:24 "this `until` is a pipeline's last stage but never reads it — … add one, or drop the `\|`" |
| w8 | w7 with the builtin `printf` | SB4073 1:19 |
| w9 | `/bin/printf "a\nb\n" \| while ! readline x { echo never; break }` | SB4073 1:24 |
| w10 | `/bin/printf "a\nb\n" \| while /bin/true { if ! readline x { break }; echo "got ${x:!}" }` | SB4073 1:24 |
| w5 | w7 with `- until` | SB4073 1:26; at `8e28c61` SB4014 1:32 "expected expression" |

These work:

| Id | Program | Result |
|---|---|---|
| w11 | `/bin/printf "a\nb\n" \| while /bin/true { readline x \|\| break; echo "got ${x:!}" }` then `echo after` | `got a`, `got b`, `after` |
| u1 | `until ! readline x { echo "got ${x:!}" }`, no pipeline | compiles and runs |

Probes: `files/port-f1f4-probes.tar.gz`, directory `fr/` (w5, w7–w11,
ir/u1).

## Cause (read, not yet confirmed by a fix)

`parse_negated` (sash/src/parse/parser.rs) represents `! X` as a
one-command Pipeline with its negation flag set. `binds_a_pipe_reader`
(sash/src/ir.rs) returns false for every Pipeline, so a `readline` under `!`
is not seen as reading. Its one caller, `reject_nonconsuming_final_stage`
(parser.rs), then raises SB4073. F1+F4 modified that caller but not
`binds_a_pipe_reader`, which is where the fix belongs. So this goes to the
backlog under DG's rule for the port (fix a known bug in a function the port
modifies; file the others).

`bug-sb4025-advice-misdescribes-rhs` has the same root: a one-command `!`
pipeline is treated as a pipeline.

## Fix direction

Treat a one-command negated pipeline (the `!` sugar) as transparent in
`binds_a_pipe_reader`. The `!` inverts the status, and the reader still
reads. Then run w5 and w7–w10 to verify, in both backends; the abort path and
the DD#122 reader cleanup are what to watch.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c, native and C: w7 (1:24), w8 (1:19), w9 (1:24), w10
(1:24) and w5 (1:26) are still false SB4073 for loops that do read their input
under `!`; w11 prints got a, got b, after; u1 compiles and runs.

Gate 1's w5 expectation (a pipe-final `- until` compiles) conflicts with DG's
2026-10-30 ruling that a `-` never prefixes a compound, owned by
retire-suppression-on-compounds (DD55:1133-1134: "Current resultless-compound
rules reject those prefixes"). `- while /bin/false { : }` and `- until !
readline x { ... }` still compile, so w5 should end as that refusal, not as a
compiling reader.

FLAG for DG: restate gate 1 without w5, or with w5 as
retire-suppression-on-compounds' refusal?
