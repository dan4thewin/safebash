title: "BUG: seven sash-cpp example sources no longer compile"
status: open
priority: P3
kind: bug
component: [sash-cpp]
rc: post
depends: []
gates:
  - "every sash-cpp/examples/*.sash compiles with the current sash and `mk -p 1 sash-example` passes"
  - "each hand-written .cpp model still mirrors its migrated source"

Found while validating RC change #3 (journal 751). The same seven fail with
the pre-#3 compiler (8bce0798), so the drift predates #3. Neither `mk gate`
nor sash-cpp's `slice-test` runs `sash-example`, which is why nothing caught it.

| Example | Diagnostic |
|---|---|
| `file_report` | SB4018 (`arg`'s lookup status unconsumed) |
| `record_report` | SB4018 (`gsub`'s boolean unconsumed) |
| `regex_report` | SB4018 (`match`'s boolean unconsumed) |
| `rewrite_report` | SB4018 ×6 (`sub`/`gsub` booleans unconsumed) |
| `lifecycle_report` | SB5067 (`collect_workers` leaves `person` tainted via `readline`) |
| `pipeline_report` | SB5067 (same) |
| `stream_report` | SB5067 (same) |

The SB4018 sites need `if x=$(…)` or `$(- …)`, whichever the model means.
The SB5067 sites need an attest of `person` inside `collect_workers`. What it
validates is a content choice, and it has to appear in each `.cpp` model too.
The examples are the readability model, so the `.cpp` side is part of the fix.
