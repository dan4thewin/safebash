title: "bug: a rejected `slice` source also reports its destination as not a collection"
status: open
priority: P4
kind: bug
component: [sash]
rc: known
depends: []
gates:
  - "a program whose only fault is a rejected `slice` source (s1, s2) reports that SB4030 alone, with no second diagnostic about the destination"
  - "a destination that is really misused after a rejected slice is still diagnosed on its own merits"
  - "the legitimate control (s0) still prints 1,2; specs in both modes assert the cascade is absent"

Found 2026-12-11 while closing
[bug-function-name-read-as-variable](bug-function-name-read-as-variable.md)
(journal 695). The base binary `f86d530c` gives the same diagnostics, and
that change did not touch the functions involved, so by the 2026-10-26 rule
it comes here.

```sh
# s0: control, prints 1,2
array a=(1 2 3)
slice a 0 2 b
echo $(join b ,)

# s1: two errors, and the second is a consequence of the first
fn f { echo hi; }
slice f 0 1 b
echo $(join b ,)
# 2:1: error [SB4030] `slice` needs an indexed array source, not `f`
# 3:8: error [SB4030] `join` needs an array or map as its first operand —
#      `b` is not a collection; declare it with `array`/`map` …

# s2: the same with a scalar source
str s=x
slice s 0 1 b
echo $(join b ,)
```

## Cause

`register_collection_target` (`type_check.rs`) returns as soon as
`collection_fill_element` rejects the source. So the destination is never
declared, and `join b` sees a name that is not a collection. The second
message's advice — declare `b` with `array` — is not the fix; repairing
the source is.

Fix direction, for the implementer to confirm: still register the
destination as a collection when the source is rejected. The element type
is unknown, so an implementation must not let it fabricate a type error of
its own.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: s1 and s2 still report the slice SB4030 at 2:1 followed
by the cascaded "`join` needs an array or map… `b` is not a collection" SB4030
at 3:8; s0 prints 1,2.
