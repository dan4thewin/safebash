title: "Converted writes inside a command substitution or a final pipeline stage reach the caller's variables"
status: open
priority: P2
kind: bug
component: [sash-convert]
rc: want
depends: []
gates:
  - "`i3`, `i4`, `ce`, `nest2`, `sc1`, `sc2` and `us1` print bash's output in both backends, or the compiler rejects their converted text"
  - "`nest` never prints `2 2`, before or after the bug-len-capture-local-binding repair"
  - "a capture that writes no inherited name keeps its converted text"
  - "`pl2` and `pl4` carry a `# CHECK:` hint naming DD#20's parent reader, and their converted code is otherwise unchanged"
  - "no conversion that is loud on the base becomes silent; `sc3` and `pl1` stay loud until catalogue item m1 is repaired, then follow the rows above"
  - "round-trip specs (convert, compile, run, compare with bash) fail before the repair and under its reversion"

# Converted writes inside a command substitution or a final pipeline stage reach the caller's variables

Found by [journal 698](../journal/698-sb5055-in-every-scope.md). Silent, with
the same output on `89213fc5` and after journal 698, for both converters and
compilers, in both backends (`--no-taint`).

The sibling
[process-state task](bug-convert-subshell-process-state-escapes.md) has the
same cause for `cd`, `exit` and `exec` redirections.

## Measured

| Id | Bash | Bash output | Converted |
|---|---|---|---|
| `i3` | nested captures, each assigning `a` | `q p` | **`q q`** |
| `i4` | a capture in `f` assigns f's `a` | `z x` | **`z z`** |
| `ce` | a capture appends to a global array | `2 1` | **`2 2`** |
| `nest2` | an inner capture appends to the outer capture's array | `q none` | **`q q`** |
| `nest` | `nest2`, reading `len` | `2 1` | SB5039 (the `len` false positive); `2 2` once that is repaired |
| `sc1` | a capture assigns a global scalar | `b a` | **`b b`** |
| `sc2` | `sc1` inside `f` | `b a` | **`b b`** |
| `us1` | a capture unsets a global scalar | `[] a` | **`[] `** |
| `sc3` | a capture assigns a global integer | `2 1` | SB4030 (catalogue m1) |
| `pl2` | `read` as a pipeline's final stage | `[]` | **`[a]`** |
| `pl4` | a `while read` final stage accumulates a string | `s=` | **`s=ab`** |
| `pl1` | `pl4` counting with arithmetic | `n=0` | SB4030 (catalogue m1) |

```sh
# i3
x=$(a=(p); y=$(a=(q); echo "${a[0]}"); echo "$y ${a[0]}")
echo "$x"

# i4
f() {
  a=(x)
  y=$(a=(z); echo "${a[0]}")
  echo "$y ${a[0]}"
}
f

# ce
a=(r)
x=$(a+=(q); echo "${#a[@]}")
n=${#a[@]}
echo "$x $n"

# nest2
x=$(a=(p); y=$(a+=(q); echo "${a[1]}"); echo "$y ${a[1]:-none}")
echo "$x"

# nest
x=$(a=(p); y=$(a+=(q); echo "${#a[@]}"); n=${#a[@]}; echo "$y $n")
echo "$x"

# sc1 (sc2 is the same three lines inside f() { ... }; f)
s=a
y=$(s=b; echo "$s")
echo "$y $s"

# us1
s=a
y=$(unset s; echo "[${s:-}]")
echo "$y $s"

# sc3
n=1
y=$(n=$((n+1)); echo "$n")
echo "$y $n"

# pl2
echo a | read x
echo "[${x:-}]"

# pl4
s=
printf "a\nb\n" | while read l; do s="$s$l"; done
echo "s=$s"

# pl1
n=0
printf "a\nb\n" | while read l; do n=$((n+1)); done
echo "n=$n"
```

`i3` converts to `x=$(array a=(p); y=$(a=(q); …); …)`: the inner capture
writes the outer capture's `a` bare. `us1` converts `unset s` to `s=""`.

## Cause

Bash runs a command substitution, and every stage of a pipeline, in a
subshell. A write inside one is discarded when it ends. Sash runs both in
the same process, deliberately: a capture's legal writes to inherited
bindings persist (DD86 rule 8, DD88: "capture introduces neither a subshell
nor rollback"), and a final reader stage runs in the parent (DD20's
`lastpipe`, DD122 §4). The compiler is right; the converter translates
bash's isolated write into a persisting one.

For captures the converter's `carry()` (`sash-convert/src/convert.rs`)
decides it. A name that only captures write is each capture's own, which is
correct. A capture that inherits the name writes it bare, so the write lands
on the caller's binding.

## Repair options

For captures (to decide when the task is worked; reversible):

- **(a) faithful.** The capture gets its own copy under a fresh name,
  initialized from the inherited value, and the capture body's mentions are
  rewritten. DD86 rule 2 forbids reusing the name. `ce` shows why the copy
  needs the inherited value: bash's appended array has 2 elements.
- **(b) loud.** Spell the capture's write so the compiler rejects it
  (SB5049 or SB4065), as journal 698's rule set H already does for writes
  it cannot place. Lean: (b) now, (a) later.
- A `# MANUAL:` marker alone is a comment and compiles, so it is not enough.

For a final pipeline stage the sash behaviour is a language decision, not a
converter choice, so the converter cannot make it faithful. DD57 rule 3
annotates such divergences with `# CHECK:` hints. Emit one when a
final-stage reader's target, or a name a `while` final stage writes, is read
after the pipeline. `pl2` and `pl4` already carry the unrelated `readline`
whitespace hint.

## Related

- [bug-len-capture-local-binding](bug-len-capture-local-binding.md) depends
  on this task: repairing it alone would turn `nest` from SB5039 into a
  silent `2 2`.
- [diag-introduced-nowhere-in-another-scope](diag-introduced-nowhere-in-another-scope.md):
  a name only a capture introduces, read after it, is rejected with
  typo wording.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c, native and C. Silently wrong: i3 "q q", i4 "z z", ce "2
2", nest2 "q q", sc1/sc2 "b b", us1 "[] ". Loud: nest SB5039, sc3/pl1 SB4030.
pl2 prints "[a]" and pl4 "s=ab" with only the readline CHECK. Still a
prerequisite of bug-len-capture-local-binding (status.md:93); `nest` is still
SB5039, so the ordering holds.

## DD139, 2026-12-13

[DD139](../decisions/DD139-capture-single-producer.md) rule 2 has refused
every capture row's converted text since
[enforce-capture-single-producer](enforce-capture-single-producer.md)
landed in journal 716. `i3`, `i4`, `ce`, `nest2`, `nest`, `sc1`, `sc2`,
`us1` and `sc3` each keep a multi-statement capture. Each still converts
with status 0, and the compiler then reports only SB5113 "not a statement
list", with and without taint: once per capture, so twice for `i3`,
`nest2` and `nest`. Before enforcement, seven compiled silently, `nest`
drew two SB5039s and `sc3` SB4030. That meets gate 1's "or the compiler
rejects" branch, loudly. Faithfulness then moves to
[convert-capture-hoisting](convert-capture-hoisting.md): each body is
hoisted into a function called as `$(exec f)`, which runs it in a child as
bash does ([journal 714](../journal/714-captures-hold-one-producer.md)).

The Cause's "writes persist" (DD86 rule 8, DD88) now holds only for
`$(f)`, and gate 2 still binds the hoist. An in-process hoist of `nest`
(`fn f2 { A+=(q); echo "$(len A)" }`, called from `f1` as
`str y=$(f2 =a)`) prints `2 2` in native and C at 755ab7be under
`--no-taint`. The hoist needs `$(exec f)` here. DG ruled on 2026-12-13
(DD139's F4) that every converted body is called that way.

[bug-len-capture-local-binding](bug-len-capture-local-binding.md) closed
as superseded by the enforcement task: capture-local bindings no longer
exist. Its dependency on this task (Related, and the 2026-12-12 grooming)
and gate 2's "len repair" are moot; `nest` stays loud until the hoist.
`sc3` keeps its catalogue m1 dependency. The pipeline rows (`pl1`, `pl2`,
`pl4`) are statements, not captures, and DD139 leaves them unchanged.
