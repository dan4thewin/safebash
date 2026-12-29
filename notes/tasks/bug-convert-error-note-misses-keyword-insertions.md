title: "Bug: a converter ERROR note says \"passed through unconverted\" over a line that gained an `array` keyword"
status: open
priority: P4
kind: bug
component: [sash-convert, spec]
rc: known
depends: []
gates:
  - "an ERROR span into which the names collector inserts an `array` keyword (or an `array NAME; ` statement or prefix line) gets the \"parts inside it that did parse were converted\" outcome, or the insertion is withheld from the span"
  - "the note's outcome is decided from every patch that lands inside the span, whichever pass produced it, not from the walk's own patch count"
  - "a spec pins both shapes below (inside a function and at top level), and a control pins a span with no insertion still saying \"passed through unconverted\""
  - "the positional nested cell `${a[a[$1]]}` inside a larger ERROR span has a recorded disposition: rewritten, or named in the note"

# A converter ERROR note says "unconverted" over a converted line

Found 2026-12-20 while journal 726 was being written. Pre-existing: the base
converter (`/tmp/cvc/sash-convert.base`, built for that entry's comparisons)
and the branch's give byte-identical output.

## The shape

```
$ cat p1.sh
f() { a=(1 2 3); echo "${a[a[$1]]}"; }; f 1
$ sash-convert p1.sh
# MANUAL: could not parse `() { a=(1 2 3); echo "${a[a[$1]]}"; }; f 1` — passed through unconverted
f() { array a=(1 2 3); echo "${a[a[$1]]}"; }; f 1
```

The top-level form does the same:

```
# MANUAL: could not parse `a=(1 2 3); x=${a[a[$1]]}; echo "$x"` — passed through unconverted
array a=(1 2 3); x=${a[a[$1]]}; echo "$x"
```

The note says the span passed through unconverted, but the line under it
gained `array `. That is the exact mismatch journal 726's wording fix (spec
`57.257`) set out to remove.

## Why the count misses it

`convert_error_node` (convert.rs, the `patches.len() > before` test after the
child walk) decides the outcome from the patches its own recursion pushed.
The `array ` keyword is not one of them. `convert` runs the names collector
first: `pass.finish(&mut patches, &mut prefix_lines)` pushes
`Patch::insert_at(…, "array ")` for `Carry::Rejected` and
`Introduction::Inline` before `walk_node` starts, so the keyword is already in
the vector when `before` is taken. Both observed cases are that keyword. The
same `finish` also emits an `array NAME; ` statement and an `array NAME`
prefix line for the other introductions, and `take_prefix_patches`' guidance
is pushed before the walk too. The count cannot see any of them, but whether
those others arise inside an ERROR span is unprobed.

## Neighbouring observations

- **The quoted span starts mid-line.** The first note quotes
  `() { … }; f 1`, dropping the leading `f`, because the ERROR node begins
  after the name tree-sitter did parse. That is the node's span, so it is
  accurate, but it reads as a mangled copy of the line. Worth deciding
  whether the note should quote the whole line instead.
- **The positional nested cell is not rewritten.** `${a[a[0]]}` alone is its
  own ERROR node and is rewritten by the DD#80 handler (spec `57.176`).
  `${a[a[$1]]}` instead makes tree-sitter fail over the whole statement, so it
  falls into the limitation that
  [convert-silent-passthrough-on-parse-error](convert-silent-passthrough-on-parse-error.md)
  recorded as left alone on 2026-09-27: a nested cell inside a larger
  unparseable span is not rewritten. No open task owns that limitation.

## Severity

Loud, not silent. sash rejects both emitted programs: the function form with
SB4030 ("non-integer index on indexed array 'a'") and the top-level form with
SB5024 ("$1 is function-local"). So no wrong program compiles. The defect is
that the note misdescribes the line it annotates.
