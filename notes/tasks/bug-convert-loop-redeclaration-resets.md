title: "A converted valueless array declaration inside a loop resets the array"
status: done
outcome: pushed
priority: P2
kind: bug
component: [sash-convert]
depends: []
gates:
  - "`dl`, `dl2` and `dl5` print bash's output in both backends"
  - "a declaration with a value inside a loop still resets each iteration (`dl4`), and `dl3` and `dl6` keep their output and converted text"
  - "`dl8` stays loud, or prints bash's output, until q-converter-implicit-function-globals is settled"
  - "existing `spec/convert.sh` text and round-trip specs keep their results"
  - "round-trip specs (convert, compile, run, compare with bash) fail before the repair and under its reversion"

# A converted valueless array declaration inside a loop resets the array

Found by [journal 698](../journal/698-sb5055-in-every-scope.md). Silent, with
the same output on `89213fc5` and after journal 698, in both backends
(`--no-taint`).

## Measured

| Id | Bash | Bash output | Both converters |
|---|---|---|---|
| `dl` | `declare -a a` in a top-level loop, then `a+=(x)` | `1 1\|2 2` | **`1 1\|1 2`** |
| `dl2` | `local -a a` in a function's loop, then `a+=(x)` | `1 1\|2 2` | **`1 1\|1 2`** |
| `dl5` | `declare -a a` in the inner of two loops, then `a+=(x)` | `1 11\|2 12\|3 21\|4 22` | **`1 11\|1 12\|1 21\|1 22`** |
| `dl3` | no declaration, `a+=(x)` in a loop | `1 1\|2 2` | `1 1\|2 2`; SB4065 on `89213fc5` |
| `dl4` | `declare -a a=()` in a loop, then `a+=(x)` | `1 1\|1 2` | `1 1\|1 2` |
| `dl6` | `dl5` without the declaration | `1 11\|2 12\|3 21\|4 22` | the same; SB4065 on `89213fc5` |
| `dl8` | `dl6` inside `f`, called twice | `1 11` … `8 22` | SB4065 |

```sh
# dl
for i in 1 2; do
  declare -a a
  a+=(x)
  echo "${#a[@]} $i"
done

# dl2
f() {
  for i in 1 2; do
    local -a a
    a+=(x)
    echo "${#a[@]} $i"
  done
}
f

# dl5
for i in 1 2; do
  for j in 1 2; do
    declare -a a
    a+=(x)
    echo "${#a[@]} $i$j"
  done
done
```

`dl3` and `dl4` are `dl` without the declaration and with `=()`.

```sh
# dl8
f() {
  for i in 1 2; do
    for j in 1 2; do
      a+=(x)
      echo "${#a[@]} $i$j"
    done
  done
}
f
f
```

## Cause

Bash's valueless `declare -a a` or `local -a a` creates the array once; on
an array that already exists it changes nothing. The converter turns it
into `array a` where it stands. A sash declaration inside a loop body
introduces a fresh empty array on every iteration, so the append never
accumulates.

For an undeclared accumulating write at top level (`dl3`, `dl6`), journal
698's placement already emits `array a` once, before the outermost
enclosing loop. The fix is likely to place a valueless declaration the same
way, before the outermost loop within its own function body, and to leave a
declaration with a value where it is.

An undeclared write inside a function is a different case: in bash it
writes a global. The converter keeps it in place as `array a+=(x)`, which
SB4065 rejects (`dl8`). Hoisting that keyword to the top of the function
body would compile, but it would reset `a` on every call, so `dl8` would
print `1 11` to `4 22` twice, silently. That case belongs to
[q-converter-implicit-function-globals](q-converter-implicit-function-globals.md),
and the fix here must leave it loud.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: dl, dl2 and dl5 are still silently wrong in native and
C; dl3, dl4 and dl6 give the expected output. dl8 now reports SB4065 followed
by a cascaded SB4072, which bug-parse-error-in-block-cascades-sb4072 owns.
dl8's gate still waits on q-converter-implicit-function-globals.

## Completed on sash-convert-713

[Journal 713.04](../journal/713.04-valueless-loop-declarations.md) records
the converter-only repair and actual source-reversion evidence.
Valueless collection declarations move before their outermost loop within
their own lexical scope, including one-line functions. Valued declarations
still reset in place. `dl`, `dl2` and `dl5` now match the independent expected
outputs and Bash in native/C with both annotation settings; `dl3`/`dl6`
retain their results, and `dl8` remains loud with SB4065 in both backends.
That preservation satisfies this task's gate without deciding implicit
function globals. The full gate passes 14474 identities, ten new, with
zero failures, flips, retirements or ghosts.
