title: "BUG: single-use taint exemption exceeds legal capture-site transposition"
status: done
outcome: pushed
priority: P2
kind: bug
component: [sash]
depends: []
gates:
  - "single-use capture wrappers and their transposed bodies have the same taint permissions; by DD139's F5 ruling a multi-statement wrapper's caller-attested output stays legal"
  - "neither named nor anonymous bodies return normally with their own unresolved global or slot taint"
  - "caller attestation of captured output cannot authorize an unchecked read inside the producer"
  - "legal adjacent caller attests of single-use output and internal named-storage resolution remain supported"
  - "real CLI native/C before and reversion controls pin both refusals and preservation cases"

## Resolution (journal 718)

On 2026-12-14 DG narrowed the permission further, and
[DD127](../decisions/DD127-taint-across-function-boundaries.md) quotes him:
a single captured call moves the attest of the function's output to the
capture, and the exception "is not intended to allow f to break taint
adjacency rules within the function iself". He also judged SB5100 too broad
and chose to count the sites where output is acquired ("option 1"). Journal
718 implements both:
- No function's own taint leaves its body through a global or a slot,
  however many call sites it has. SB5067 reports it at the acquisition, and
  at a caller's ERR attempt when an abort leaves it behind (the `--emit-ir`
  origin `abandoned {owner}`, renamed from `abandoned_shared`).
- A function is shared only when its own output reaches two or more
  syntactic acquisition sites: taint-introducing captures and reader
  commands, a pipe reader counting like a capture. A call writing to stdout
  or redirected is not a site. The count passes through wrappers and names
  the innermost producer. Only a shared function's output draws SB5100 at an
  outside attest.

The gates, with "prechange" meaning the binary at `33e3fac1`:
1. A wrapper and its transposed body agree. The `fn f { /bin/echo payload }`
   capture in the examples below still compiles and prints `payload`.
   cap.11, cap.17 and cap.18 keep a multi-statement wrapper's
   caller-attested output legal (F5). `fn f { /bin/echo a; /bin/echo b }`
   still prints `a` and `b`; captured twice, it still draws SB5100 at both
   attests.
2. No named body returns with its own global or slot taint. In the examples
   below, the global `load` (bad1) is SB5067 at 2:11, the stdout-captured
   `load` (bad2) at 3:5 and the `fill =values` slot (bad4) at 1:11.
   gflow.24, gflow.25 and 100.65 pin those three shapes. 100.64, 100.66,
   bfb.33-.38, cov.376, gflow.26-.28 and gflow.31 cover the variants;
   errtaint.21 and .24 cover the abort path. Anonymous bodies no longer
   exist: the transposed capture (bad3) is SB5113 at 2:12 (DD139 rule 2).
3. The caller's attest covers only the captured output. outown.69 pins the
   unchecked inner read as SB5020 at 1:41, alone. Prechange already refused
   it, but no spec pinned it until now.
4. Legal forms stay legal. outown.36-.38, .63-.65 and .68 are one-site
   caller attests; the first three replaced outown.2-.4, whose second "use"
   was a bare call. 100.63 has the filler attest its own slot, and gflow.32
   resolves a global with a clean replacement on the failed path. Both
   repairs in the examples below compile and print.
5. Controls. On the eight changed spec files, the prechange binary turned
   70 ids red in native and the same 70 in C: 69 fresh ids plus outown.1,
   which kept its id because only its message changed. The 11 fresh ids
   green on prechange are the preservation cases: 24.30, 24.31, cforir.21,
   cforir.22, errtaint.22, errtaint.23, gflow.29, gflow.30, gflow.32,
   100.63 and outown.69. Three source stubs, each a full native sweep, then
   restored and rebuilt byte-identical:
   - exempting one-call functions from both firewall checks: 41 red, all
     fresh;
   - sharing no function: 23 red, 20 fresh plus the older SB5100 pins
     adjpolicy.3, fillacc.21 and outown.1;
   - sharing every function with a site: 23 red, 9 fresh plus 14 older
     caller-attest pins, cap.6, cap.8, cap.10, cap.11, cap.17, cap.18,
     errmig.17, outown.19, pf.11, predcap.7, regexproof.62, scratchsig.1,
     sigguard.2 and sigguard.8.
   Every id that was red on prechange is red under at least one stub.

DD127 strikes edge case `e4`, now SB5067 in `fill`; `e8` was struck with
DD139 (below).

## DG's clarified rule, 2026-12-07

DG:

> a single-use function is the equivalent of that function's body being
> written at the capture site - only what is legal with that transposition
> is the extent of the exemption

For `foo=$(f)`, the comparison is with `foo=$(BODY)`, not with moving
`BODY` into the caller's surrounding statement list. The capture still has
an executable body and its ordinary acquisition, use and adjacency rules.
Single-use status grants no permission absent from that transposed form.

The caller acquires the captured output as `foo` and may attest it at the
ordinary adjacent position. This does not let the function return normally
with its own unresolved taint in globals or collection slots, or let the caller's
attest authorize an earlier unchecked read inside the producer.
Received taint, existing shared-output restrictions, syntactic call counting
and the self-tail exclusion keep their separate rules.

This is a native compiler backlog task, not an experiment-only language
difference. Enforcement and reconciliation of the broader current DD127
wording are deferred; no compiler change is made by this recording.

## Examples

These are the required outcomes under DG's clarification, not claims that
the current compiler already enforces them.

### Allowed: capture the single-use wrapper's output

```sash
fn f { /bin/echo payload }
str foo=$(f)
attest foo [[ $foo == payload ]]
echo "$foo"
```

Its transposed form has the same permission:

```sash
str foo=$(/bin/echo payload)
attest foo [[ $foo == payload ]]
echo "$foo"
```

The captured result is the caller's acquisition. `f` does not acquire an
unresolved named value and export it.

### Rejected: leave a global tainted for the caller to attest

```sash
str value
fn load { value=$(/bin/echo payload) }
load
attest value [[ $value == payload ]]
echo "$value"
```

There is no caller-side output capture here. The one call site does not
turn the call into a new acquisition of `value` or make the outside attest
adjacent to the capture inside `load`.

Capturing the function's stdout does not repair that escape:

```sash
str value
fn load {
    value=$(/bin/echo payload)
    echo done
}
str marker=$(load)
attest value [[ $value == payload ]]
echo "$marker $value"
```

Transposition leaves the same invalid boundary:

```sash
str value
str marker=$(
    value=$(/bin/echo payload)
    echo done
)
attest value [[ $value == payload ]]
echo "$marker $value"
```

The caller captured `marker`, not `value`. The acquisition of `value`
belongs to the enclosed body; its attest must remain there. Neither
single-use naming nor anonymity permits that named-storage escape.
Likewise, reading an internally acquired local before its own legal attest
cannot be rescued by attesting the outer captured result later.

### Rejected: the same escape through a collection slot

```sash
fn fill { argv A }
array values=()
fill =values
attest item in values [[ -n $item ]]
echo "${values[0]:-none}"
```

`fill` acquired the slot's contents. Its sole call does not transfer that
attestation permission to the caller. This is the shape of DD127's current
`e4` example; its recorded permission is broader than DG's clarification.

### Allowed repairs: resolve the named acquisition inside its body

For the global example, keep the caller's `load` and final `echo`, but
replace the definition and remove the outside attest:

```sash
fn load {
    value=$(/bin/echo payload)
    attest value [[ $value == payload ]]
}
```

For the slot example, replace `fill` and remove the outside attest:

```sash
fn fill {
    argv A
    attest item in A [[ -n $item ]]
}
```

Normal body-local validation resolves these acquisitions. Neither repair
needs a single-use named-storage exception.

## Existing mismatch and implementation work

[DD127](../decisions/DD127-taint-across-function-boundaries.md) currently
allows the broader exception in its opening, main rule, names-outward
table, edge cases, rationale and examples (`e4` and anonymous-body `e8`).
Do not use current admission of both a wrapper and its transposed body as
proof of correctness: both spellings can share the same overbroad rule.

At integration commit `6126ac2f`, the real CLI accepted the private
`protected-call.sb` example: `load` captures external output into global
`value`, calls `bridge`, returns, and the caller attests `value`. Emitted C
has deferred polls in that helper visit and undeferred polls in a later
visit. This establishes current admission and emitted planning only; that
discussion probe was not linked or executed.
Evidence is in session `50f05e21-e838-4197-bd58-4b355f8ff3c5`,
`files/cpp-signal-plan-examples-6126ac2f/protected-call.{sb,c}`.

The preparation assertion at that commit,
`prepared_signal_calls_keep_different_protection_for_the_same_source_site`
in `sash/src/lib.rs`, also relied on a single-use body leaving a global
tainted for its caller. Its earlier measurements remain historical evidence,
not a valid language example under this clarification. The replacement uses
a legal stdout-producing wrapper with the receiver's attest outside the
capture. That uncaught-attest fixture still has differently protected live
visits under today's broad RHS deferral; it does not justify retaining that
deferral as the portable contract.

- Reconcile DD127 and dependent current-rule descriptions in place,
  including the named-storage and anonymous-body cases. Preserve historical
  measurements rather than rewriting their verdicts.
- Correct the shared producer's boundary enforcement and summaries without
  a second consumer taint analysis or a new caller-context exception.
- Cover the example pairs, internal unchecked reads, slots, nested
  single-use wrappers and shared callees. Preserve legal caller captures,
  internal attests, received-taint checks and existing explicit trust rules.
- Keep the legal replacement contextual fixture distinct from the historical
  global-export example. Neither current admission of the latter nor current
  broad deferral in the former selects a portable planner design.
  The [signal-plan owner](../../notes-exp/tasks/ir-signal-plan-export.md)
  retains that mapping work; no architecture or hidden ABI is selected here.
- Measure affected existing specs before choosing fresh IDs and gate
  predictions. Use original-binary and independent reversion controls;
  do not treat an unrelated diagnostic as proof of the boundary.

[DD128](../decisions/DD128-exit-err-adjacent-attest.md)'s strict resolution,
handler inputs and signal/failure precedence remain independent obligations.
The [uniform caught-attest and prompt-EXIT owner](uniform-caught-attest-prompt-exit.md)
records the intended resolution/protection change separately. It does not
grant a named-storage escape.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: bad1-bad4 (the global `load`, the stdout-captured
`load`, the transposed anonymous capture and the `fill =values` slot) compile
and print `payload`, `done payload`, `done payload` and a slot value, so the
overbroad permission is live for named and anonymous bodies and for slots. The
allowed wrapper capture and the in-body repair compile. Listed in status.md
Focus item 2. Kept as kind bug: DG's 2026-12-07 rule states the exemption's
intended extent and the excess is a taint escape, though DD127 still grants
the broader permission (e4, e8) and reconciling it is part of this task.

## DD139, 2026-12-13

[DD139](../decisions/DD139-capture-single-producer.md) rule 2 refuses a
capture that is not one producer
([journal 714](../journal/714-captures-hold-one-producer.md)). The
compiler has enforced it since
[enforce-capture-single-producer](enforce-capture-single-producer.md)
landed in journal 716:
- The transposed `str marker=$( value=$(…); echo done )` example (bad3)
  is a rule 2 refusal: SB5113 "not a statement list" at 2:12, alone, in
  native and C, with and without taint. Its claim survives in the named
  `load`/`marker` form (bad2).
- DD127's anonymous-body `e8` is struck. Its named form, `fn g { t=$(-
  getenv HOME); echo x }` with `str q=$(g)` and `attest t` after it, is
  bad2's shape; DD127's e8 note now says so.

At 755ab7be, bad1-bad4 still compile in native and C, printing `payload`,
`done payload`, `done payload` and the program path (`argv A` includes
argv[0], DD60). e8's named form prints `clean`, then `x /home/zz` under
`HOME=/home/zz`. Its in-body repair, attesting `t` inside `g`, also
compiles and prints the same.

DG ruled DD139's F5 on 2026-12-13: "F5 by meaning". DG's rule compares
`foo=$(f)` with `foo=$(BODY)`, and under DD139 that spelling exists only
when `BODY` is one producer. Read by meaning, the transposition bounds what
crosses, not the body's syntax. The caller's adjacent attest covers a
single-use function's captured output, whatever its body; no named storage
and no internal read cross. So:
- `fn f { /bin/echo a; /bin/echo b }` with `str x=$(f)` and `attest x [[ -n
  $x ]]` stays legal; it compiles today and prints both lines. Called twice,
  the same program draws SB5100 ("`f` is shared … Capture and attest inside
  `f`, then export through a compiler-owned buffer"), which stays right for
  a shared producer.
- bad1, bad2 and bad4 stay refusals; bad3 becomes a DD139 rule 2 refusal.
- The literal reading, which would refuse the multi-statement wrapper's
  caller attest as for a shared producer, is not taken. It would have
  matched DG's 2026-10-31 motivating case, "encapsulating a
  command/pipeline as the sole body of a function" (DD127). The AI's
  recommendation of B cited DG's "I don't want to hobble the expressive
  power of a function" against it.

DD127 rule 2's wording stands, and DD127's Provenance now records both
rulings. Gate 1's transposed form can be spelled only for one-producer
bodies, so pin the multi-statement wrapper directly as an allowed case.
