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
