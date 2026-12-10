# The current-main pairs expose a second global-name collector

**2026-12-01.** DG directed **"start work on the plan"**. The AI began
the baseline owner in the linked `cpp-current-main-integration` checkout,
at `14ff2b6c7b3ea7d95454a2f170d29db0c4979a75`. Native main and the original
experiment checkout remain unchanged. This supersedes the earlier
setup-only authorization; it does not authorize adopting the branch onto main.

## Fifteen independently measured source pairs

Each source was compiled separately with the frozen current-main compiler
and this checkout's explicit runtime archive, without disabling taint.
Successful outputs were executed under deadlines and compared with the
existing independent goldens. One failure could not hide later examples.

| Sources | Current-main outcome | Disposition and owner |
|---|---|---|
| `greetings`, `job_report`, `capture_report`, `option_report`, `arithmetic_report`, `numeric_report`, `string_report` | Exact golden bytes, status 0, empty stderr | Passing baseline examples, not generated-code acceptance |
| `stream_report`, `pipeline_report`, `lifecycle_report` | Late SSA taint refusal on `person` | Valid source refusal; private reader naming/source migration belongs to `cpp-process-reader-emission` |
| `regex_report`, `rewrite_report`, `record_report` | SB4018: unconsumed match/substitution boolean | Source/result migration belongs to `cpp-regex-target-alignment` |
| `file_report` | SB4018: unconsumed bare `arg` presence | Lookup migration belongs to `cpp-language-completion` |
| `terminal_report` | Runs successfully, but only the first two old golden lines remain | Settled exit-routing drift; `cpp-current-main-runtime-alignment` |

The numeric pair used arguments `08 0` and `SASH_CPP_NUMERIC_RATE=0x7`;
the string pair used `COUNT=08`. The refused regex and rewrite inputs were
respectively `COUNT=08;EMPTY=;RATE=0x7` and `COUNT=08;RATE=7`.
The file fixture wrapper was not executed: compilation failed first.
No source or golden was changed to obtain these classifications.

The terminal pair now prints:

```text
main: saved 17
EXIT: incoming 0
```

Its `exit 256` inside EXIT terminates directly, with process status 0 after
the final byte truncation. It does not enter ERR or produce the old remaining
two lines. This follows DD128; the old C++ behavior must migrate.

## A valid refusal, but a real frontend defect

DD86 makes a main-list loop binder a global, including when its introducing
loop appears after a function definition. Thus the reader named `person`
inside these functions is not private: it denotes the same global as the
later main-loop binder.

The final false `readline` leaves a fresh tainted acquisition. DD128 does
not permit an ordinary clean loop rebind to erase unresolved taint.
Consequently the original SSA refusal was correct. Renaming an intended
private reader is a fixture migration, not permission to weaken taint.

However, `check_taint` built function interfaces with its own
`collect_global_names`/`record_global_name` pair. That enumeration omitted
loop binders, unlike `bindings::global_names`, the authority that had already
resolved these names. The summary therefore lost both outgoing acquisitions
and incoming read obligations for the same actual global. `--emit-ir`, which
exits before the later SSA taint backstop, accepted the minimized bad sources.
This is a producer defect, not an intentional target difference.

The repair makes `check_taint` use `bindings::global_names` and removes the
two private collectors. It also brings attest-conversion target membership
under the canonical enumeration; no separate user-visible conversion-target
defect is claimed. No runtime, loop transfer, binding policy, or SSA rule
changed.

## Distinguishing evidence

`taint.sh` adds `globintro.1-.3`, with per-mode plan 559:
single-use outgoing taint surviving a later clean loop rebind; received
global taint checked at a call; and the shared-body SB5067 firewall.
The third uses a trusted final read to remove a rival later-read refusal.

All three new source-diagnostic assertions fail with the original compiler
in both modes; its other 556 checks pass. The repaired compiler passes
559/559 in each mode. Ten minimized sources were also checked through both
`--emit-ir` and `--emit-c`, including unchanged function-local and
capture-local controls. Refusals require the intended code, failure status,
and no artifact on stdout.

Restoring only the incomplete enumeration makes exactly the same three
new specs fail in each mode and again admits all three invalid IR probes.
After restoring the repair, source, specs, compiler, runtime, and both
lockfiles match their positive snapshots byte-for-byte; the IR refusals
are restored too.

The predicted ordinary gate passes:
`NEW=6 FLIPS=0 RETIRED=0 TOTAL=13642 SKIPS=13 mk -p 1 gate`.
Rows 7828042-7841683 contain 6950 native and 6692 C checks:
13629 passing, the same 13 existing skips, no failures, flips, retirements,
ghosts, or plan discrepancies. The sweep took 372 seconds. Static and
comparison controls pass, including the independent regression/recovery
control. No coverage run or renewed platform campaign was performed.

The frozen pre-repair compiler SHA256 is
`8a888aaa1cdd6aab5ec19340ae25de7dd216c2c52403ba9364877941f77c3429`;
the unchanged runtime archive is
`7154f46fba44a2c7575e2e52a0a258bd0ab0aac6b9bb16a0bd50f08bebc93d3d`.
Raw pair results, sources, artifact-path controls, before/after/reversion
logs, identities, and the gate log are retained in the session evidence
directory `cpp-baseline-20261201`.

The complete operation/fact/owner inventory remains the immediate
prerequisite. Neither the old handwritten C++ passes nor this frontend
repair constitutes a JSON producer, Rust consumer, migrated runtime, or
generated end-to-end slice.
