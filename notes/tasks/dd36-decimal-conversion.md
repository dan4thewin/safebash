title: dtoi/itod decimal conversion builtins
status: done
outcome: wontfix
kind: compiler
component: [sash, sash-rt]
severity: feature
gates: [36.1, 36.2, 36.3, 36.4]

DD#36: dtoi(digits, string) and itod(digits, int) for fixed-point
decimal conversion with explicit scale.

## SUPERSEDED (2026-09-13)

`dtoi`/`itod` removed as YAGNI (DG). Gates 36.1–36.4 no longer describe
behaviour that exists; 36.1/36.4 were repurposed to pin SB5011, 36.2/36.3
retired. See DD#36 (superseded) and DD#103.

## Backlog grooming, 2026-12-12

Closed: wontfix. DG: "I have changed my mind. dtoi and itod are YAGNI"
(journal 271:3-5). Commit 2c850ae0 (2026-09-12) removed both builtins and
their sash-rt helpers, and DD36 is superseded. Probe: `$(dtoi 2 "1.50")` gives
SB5011. Specs 36.1/36.4 (types.sh:738, 742) pin SB5011; 36.2/36.3 are retired.
The "See … DD#103" pointer is not a replacement owner: DD103 addresses the
arithmetic hole the removal exposed, and nothing replaces decimal conversion.
