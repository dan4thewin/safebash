title: "DD examples still spell bare lookups that DD101 refuses"
status: open
priority: P4
kind: docs
component: [repo]
rc: post
depends: []
gates:
  - "every DD example that is meant to compile, or to fail for one named rule, handles or discards each bare `$(getenv NAME)` and `$(arg N)` lookup, or uses a default"
  - "an example that asserts another code still draws that code in both backends once its lookups are handled"
  - "examples written before DD101 stay as history only when struck or labeled, not as current spellings"

## Finding, 2026-12-13

While correcting DD127's e8 note for DD139
([journal 714](../journal/714-captures-hold-one-producer.md)), I saw that
DD127's c1 and c2 use bare `$(getenv HOME)`:

```
fn f { A[0]=$(getenv HOME) }
```

```
str t=$(getenv HOME)
```

At `755ab7be` both still draw the SB5021 that DD127's verdict table
records. With `--no-taint`, each also draws DD101's SB4018 ("`getenv`
returns text and a lookup status"). The example therefore does not isolate
the rule it illustrates: if SB5021 stopped firing, the program would still
fail, for a reason the DD does not discuss. This is the masking shape
AGENTS.md warns about for specs.

`require-getenv-status-handling` (done) asked for "executable reference
examples" to be reviewed; these escaped it.

## Inventory

A plain grep for `$(getenv NAME)` or `$(arg N)` with no `-` and no
default finds 60 lines in 23 DD files. DD101 has 10, DD60 and DD61 6 each,
and DD88, DD42 and DD127 4 each. Many are legitimate: capture conditions
(`h=$(getenv X) || h=DEF` consumes the status), DD101's own descriptions of
the forms, and struck history. Classify each before changing it; do not
rewrite a capture condition that already consumes the status.
