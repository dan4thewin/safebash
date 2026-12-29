title: "What reports a `read`/`readline` I/O error?"
status: open
priority: P2
kind: question
component: [sash, sash-rt]
rc: decide
depends: []
gates:
  - "DG decides the error channel for `read` and `readline`, the bare-`readline` obligation and `$?` after end of input"
  - "the readline bug below is repaired against that ruling"

## Question

DG queued this for discussion on 2026-12-27. It was FLAG 4 of
`runtime-failure-classification` (journal 746).

`read` and `readline` have an answer, a record or end of input, but no
channel for an I/O error. Under DD55 rule 1's line between answers and
operations, that leaves four inconsistencies:

- `readline` reports a read error such as `EISDIR` or `EIO` as end of
  input, and the program continues with status 0
  ([bug](bug-readline-error-reported-as-eof.md)).
- A bulk `read a < /` aborts with `sash: read failed`, even under `if`.
  The message names neither argv0 nor the cause.
- A bare `readline` statement drops its answer without any obligation.
- `$?` and `$(status)` read 0 after end of input.

Since journal 747, `EMFILE`, `ENFILE` and `ENOMEM` from `readline` are
fatal, as at every sash-owned operation (DD130 rule 3). The other causes
need this ruling.
