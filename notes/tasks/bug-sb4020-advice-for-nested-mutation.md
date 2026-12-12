title: "bug: SB4020's advice for a nested arithmetic mutation names the statement the author already wrote"
status: open
priority: P3
kind: bug
component: [sash]
depends: []
gates:
  - "for ar1 and the forms of 31.117, 31.119 and 31.120, SB4020's advice says to perform the inner mutation as its own `(( ))` statement first"
  - "the rejection and its code are unchanged (DD31 rules 2 and 4); the message still names `mutation of <target>` and does not contain `inside` (31.119)"
  - "a spec pins the new advice by its distinguishing text, red under a reversion to the old message"

## What

Found during backlog grooming on 2026-12-12 (journal 709), at e2471a1c.

```sh
int n=0
int m=0
(( n = (m += 1) ))
echo "$n $m"
```

(ar1) gives, at 3:1 in both backends, SB4020 "mutation of m not allowed in
statement (( )) expression context — use (( )) statement instead". The
program already is a `(( ))` statement, so the advice sends the author back to
what they wrote. The same advice appears for `(( x = y -= 2 ))` (31.117),
`(( a[0] = y++ ))` (31.119) and `(( x = y++ ))` (31.120). Those specs pin only
`mutation of y`, plus 31.119's `!= *"inside"*`.

The rejection is right: under DD31 rule 2 a compound assignment cannot supply
a value, and under rule 4 parentheses do not give a write a result. Only the
advice is wrong. What works is the control below: the inner mutation as its
own statement, then the read.

## Control

`(( m += 1 ))` then `(( n = m ))` prints `1 1`.

## Cause

`reject_nested_mutation` (parse/arith.rs:251-270); the message is at 260-262.

Not owned by bug-arith-comma-classified-compound (open, P3) or
bug-nested-arith-assign-dropped (done, P1). q-arith-test-statement-status
references this task.
