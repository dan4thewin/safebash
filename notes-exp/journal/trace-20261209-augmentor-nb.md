title: "Trace augmentor: NB notes replace stderr echoes"
date: 2026-12-09

# Augmentor switched to NB

With trial [DD#138](../../notes/decisions/DD138-trace-runtime-and-nb.md)
implemented, the augmentor now writes `NB "…"` notes and its output is
compiled with `sash --trace`. Record texts lost their `+ ` prefix; the
runtime supplies time and pid. The AI made the change; DG's decisions are
those recorded in DD#138.

## What the switch removed

NB leaves status and the latches untouched, is not a redirect, and does not
use fd 2. So three stderr-draft rules went, each a measured workaround:

- writing a record only just before a status-setting statement (notes now
  also end bodies);
- no records in functions reachable from buffer-eligible captures;
- no records under fd-2 redirects, or anywhere after `exec 2>`.

The restriction around attests stays, because DG ruled that NB must not
separate a capture from its attest. The status/latch-read restriction was
dropped: the checker treats notes as transparent there.

## A wrong assumption corrected

The first NB run rejected two corpus programs with SB5020. A store note read
a value assigned from a constant, but a constant write does not resolve a
binding's earlier unresolved taint (DD#128): `trusted=$(arg …)` followed
later by `trusted=changed` still cannot be read. The rule is now syntactic
and conservative: read a value only if every write to that binding anywhere
in the program is a constant assignment (or the next statement attests it).
This is not a taint analysis, and it reads fewer values than the compiler
would allow.

## Evidence

Against the second harvest (3,607 IR documents), under the shared lock:

- Print round trip: 3,607 identical, as before.
- `--trace` compile of augmented output: 3,605. The two others use fd 99
  themselves and are refused by SB5112; they are the only documented
  exceptions. The two single-use-escape programs listed against the stderr
  draft now compile.
- Execution: all 3,530 deterministic programs give identical stdout, stderr
  and status to the original, compared unfiltered; 2,579 write notes.
- The first execution run reported 3,121 stdout differences. The harness had
  used `/bin/sh -c 'exec ./prog 99>log'`; dash reads `99>` as an argument and
  a stdout redirect. Switching the wrapper to bash fixed it. That accident is
  also evidence the execute harness can fail.
- Controls (each red): quote escaping (roundtrip), bare words (CLI fixture),
  attest placement (304 rejected), constant-value predicate (154 rejected),
  every-write rule (155 rejected).

The augmentor is a separate workspace; no compiler source changed in this
step, so the native gate's last pass (rowids 8514937-8528737) still applies.

## Follow-up: a note before a function definition

DG's `_tmp/tnl.sb` lost the store note for `log=…` written just before
`fn expire_logs`. The attest check walked into the function body, found
`attest day`, held the note past the definition, and the compound-crossing
rule then dropped it. A definition executes nothing where it stands, so it
is now neither restricted nor compound. The corpus results are unchanged
(3,607 round trip; 3,605 compile with `--trace`; 3,530 deterministic
programs identical). Two other gaps DG saw there are scope and policy, not
bugs, and are put to DG: function locals (`day`) get no store notes, and a
derived clean value (`log`) is printed without its value.

## Follow-up: locals and values

DG: "yes to locals", and asked whether `log`, built only from reads the
compiler accepted, is safe for NB when the augmentor assumes no adversarial
input. Yes. Store notes now cover function-local scalars, and show the value
unless the store itself performs a tainting acquisition (from the IR's
`acquisitions` facts: tainting values, non-buffer outputs, file reads) and
is not attested next. That replaced the constant-bindings rule.

Two corpus programs then failed SB5020: a binding holding an unresolved
acquisition is rewritten cleanly and the note reads it. DD#128 rule 9 and §3
keep it tainted ("tainted means unresolved under the required protocol, not
necessarily that the current bytes are externally supplied"). Both are
compiler regression specs built to pin that bookkeeping (taint.sh's
while-condition loop-flow case; regexresult.44's helper rewriting
`trusted`). DG judged them pathological and their exposure by the augmentor
useful, so they are documented exceptions rather than an NB taint
exemption. Results: 3,607 round trip; 3,603 compile with `--trace`; 3,528
deterministic programs identical, 2,577 with notes. The new `value-rule`
control turns 158 programs red.

## Follow-up: refusing the overwrite

DG: overwriting an unresolved value outside the caught-attest branch has no
valid use and should be refused. A probe measured it (49 programs, 64 sites,
all spec fixtures apart from three `:!`-only sites in the tour's
`check.sb`). DG accepted `:!` and failed acquisitions as exempt, kept
`len`-only use legal, and backlogged the language change for main as
`notes/tasks/refuse-overwrite-of-unresolved-taint.md`.
