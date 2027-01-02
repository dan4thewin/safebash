title: Quoted integer cells are refused as redirect filenames
status: open
priority: P2
kind: bug
component: [sash]
rc: want
depends: []
gates:
  - "quoted integer-cell filenames follow DD119 without requiring a string disposition"
  - "native and C execution preserve the selected integer's decimal filename and target evaluation order"
  - "unguarded string cells, empty filenames and forbidden direct captures remain rejected"
  - "before and reversion controls distinguish the integer-cell repair from an earlier unrelated refusal"

## Finding

During attached-stage redirect work on `cpp-current-main-integration`, the
ordinary frozen native compiler at `0188f118` rejected all three quoted
integer-cell targets in the fixture. The relevant declarations and commands
were:

```sash
fn emit { echo function }
int array paths=(1 2 3)
: | emit >"late-function-${paths[$((0))]}.txt"
: | echo builtin-late >"late-builtin-${paths[$((1))]}.txt"
: | /bin/echo external-late >"late-external-${paths[$((2))]}.txt"
```

Each target received SB4030, "undispositioned cell read". The compilation
failed before any generated program or C++ consumer ran. These are excerpts
from the larger measured fixture, not a separately executed reduction.
No C-backend result is claimed.

[DD119](../decisions/DD119-redirect-target-provably-non-empty.md), current
rule 2, expressly permits integer variables and cells when quoted as
strings. Literal neighbors must not excuse unguarded **string** reads,
but that does not justify refusing these integer reads. This is a native
admission discrepancy, not an intentional C++ difference.

## Repair boundary

Use the shared checked collection element type, including forwarded slots,
rather than treating every cell as a potentially empty string. Preserve
the normal taint and target-expression checks and actual evaluation order.
The [general stage-order change](q-stage-capture-redirect-order.md) ~~remains
a separate owner~~ landed separately in journal 758.

The completed [capture-index repair](bug-redirect-target-index-capture-ice.md)
does not own this refusal: the measured indices above are arithmetic, not
command captures. Keep that repair's accepted guarded-index behavior.

Frozen source and compiler diagnostics are retained in the session evidence
cohort `cpp-stage-redirects-20261204/integer-targets/pipeline-redirects/`.
No native behavior repair is included in the C++ redirect increment.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: unchanged. SB4030 "undispositioned cell read — a cell
behaves like a string variable and may be empty" at 3:11, 4:24 and 5:30. A
reduced `int array p=(1 2 3)` with `>"f-${p[0]}.txt"` is also SB4030, while
the `int n` + `>"g-$n.txt"` control works. DD119 rule 2 permits quoted integer
cells.
