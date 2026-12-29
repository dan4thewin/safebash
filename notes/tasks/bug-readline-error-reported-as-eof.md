title: "BUG: native readline reports a failed read as ordinary EOF"
status: open
priority: P2
kind: bug
component: [sash-rt, sash]
rc: blocker
depends: [q-read-error-channel]
gates:
  - "readline distinguishes a real read failure from EOF and never silently publishes success or an ordinary absent-record result"
  - "interrupted reads follow the existing retry/signal contract rather than becoming EOF"
  - "ordinary and pipeline reader paths, partial progress, target publication and ERR routing are accounted for under DD99, DD122, DD130 and DD131"
  - "real-CLI native/C before and reversion controls pin the failed syscall separately from redirect setup and preserve actual EOF"

## Reproducer

Found during the current-main C++ reader increment at `3148713b`.
With stdout captured by a pipe, this valid source duplicates its write-only
stdout onto stdin; descriptor setup succeeds, but `read(0, ...)` cannot.

```sh
str text=kept
ERR { echo "ERR:$?:${text:!}" }
if readline text 0<&1 { echo present } else { echo "absent:$?" }
```

The native program exits 0, prints `absent:0`, and emits no diagnostic.
The equivalent bulk `read values 0<&1` enters ERR with status 1, preserves
the prior array, and reports `sash: read failed`. These are fresh native
executions, not a C-backend measurement or a partial-progress probe.

`sash-rt/src/lib.rs::sash_read_line` breaks whenever the result is not
`Ok(1)`. It therefore merges every read error, including interruption,
with EOF. `sash_read_all` already distinguishes EOF, retries interruption
and calls `sash_panic_read` on other errors.

The C++ runtime reports the failed read rather than reproducing the silent
EOF. This is a known native defect, **not an intentional target difference
or a passed common-contract comparison**. No native repair is included in
the reader-emission increment.

Evidence: session `50f05e21-e838-4197-bd58-4b355f8ff3c5`,
`files/cpp-parent-readers-20261205/reader-io-errors-before.json`, with both
source files and compiled native/C++ probes beside it.

Coordinate the eventual handling/publication repair with
[recoverable file failures](recoverable-file-failures.md); do not silently
choose a new status interface or weaken DD130 because the current runtime
loses the error. Inspect the buffered pipeline reader independently rather
than assuming this single function accounts for every read path.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: the readline-error row still prints `absent:0`, rc 0,
with no diagnostic, now also measured in C. Bulk `read values 0<&1` prints
"sash: read failed", ERR:1:1. sash-rt/src/lib.rs:2137 `if !matches!(n, Ok(1))
{ break; }` is unchanged.

## Journal 747

`EMFILE`, `ENFILE` and `ENOMEM` from `readline` are now fatal (DD130 rule 3,
exh.10). Every other cause still becomes EOF. The repair waits for DG's
ruling on the error channel ([question](q-read-error-channel.md)): the
first gate needs one, and the current interface has none.
