title: "bug: SB4020's advice for a nested arithmetic mutation names the statement the author already wrote"
status: done
outcome: pushed
priority: P3
kind: bug
component: [sash]
depends: []
gates:
  - "for ar1 and the forms of 31.117, 31.119 and 31.120, SB4020's advice says to perform the inner mutation as its own `(( ))` statement, without claiming an order (amended in journal 729; see Resolution)"
  - "the rejection and its code are unchanged (DD31 rules 2 and 4); the message still names `mutation of <target>` and does not contain `inside` (31.119)"
  - "a spec pins the new advice by its distinguishing text, red under a reversion to the old message"

## Resolution (journal 729)

Every operand write in a `(( … ))` statement or an attest predicate now goes
through one constructor, `reject_mutation_operand` (parse/arith.rs). Its
SB4020 message says "mutation of X cannot supply a value — perform it as its
own `(( … ))` statement". Measured in both backends, ar1 gives it at 3:1 for
`m`, and 31.117, 31.119 and 31.120 give it at 1:19, 1:27 and 1:19 for `y`.
The locations and the code are unchanged; the message still names the target
and does not contain `inside`. A `$(( … ))` value keeps its own two SB4020
texts, which are outside this task's gates.

Gate 1 originally ended "statement first". That word was the AI's at filing
(journal 709), and it is wrong advice wherever the write does not come first.
`(( x = y++ ))` reads `y` and then increments it, so a separate `(( y++ ))`
first gives `x` the new value. A write in a `?:` arm or a `&&`/`||` operand
is conditional and has no fixed order. The message makes no ordering claim,
and the gate is amended to match. DG accepted the amendment on 2026-12-23
("journal 729: 3 changes OK").

31.178 pins the advice and asserts that it does not contain " first", and
31.120 does the same on the postfix shape. A stub that put "first" back
turned exactly those two red. The 728 compiler, which still had the old
message, fails 31.120 as well: it refuses that program with SB4020 at the
same location, so only the text differs. 31.185 covers ar1's shape. The fix
landed with the hoisting removal (`q-arith-test-statement-status` gate 3);
see [journal 729](../journal/729-a-write-has-no-value.md).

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
