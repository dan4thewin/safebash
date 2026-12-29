title: "Should the converter make a bash function's assignment without `local` a global?"
status: open
priority: P2
kind: question
component: [sash-convert]
rc: want
depends: []
gates:
  - "DG has chosen how the converter represents a function's assignment without `local` (A, B or C below)"
  - "`s2`, `s3`, `igs2one`, `igs3one` and `w2b` print bash's output in both backends, or carry a `# MANUAL:` marker under C"
  - "`igc1`-`igc6`, `cl4` and `dl8` print bash's output or stay loud"
  - "`igc2one`, `igc3one`, `w2bone` and `gm1` keep printing bash's output"
  - "nothing loud on `89213fc5` becomes silent"
  - "round-trip specs (convert, compile, run, compare with bash) fail before the repair and under its reversion"

# Should the converter make a bash function's assignment without `local` a global?

Found by [journal 698](../journal/698-sb5055-in-every-scope.md).

In bash, a function's assignment without `local` (or `declare` without `-g`)
writes a global. In sash, DD86 rule 1 lets a function write a top-level
binding, but a name that only the function introduces is its own. Rule 3
resets it to a meaningful zero on every entry. The converter keeps the
assignment where bash had it, so a value bash shares between calls, or with
main, stays private to each call.

## Measured

`--no-taint`; `f.txt` holds two lines. Each row is the same on `89213fc5`
and after journal 698, converter and compiler alike, except where noted.
The silent rows print the same in the C backend.

| Id | Bash output | Converted |
|---|---|---|
| `s2` | `1\|2` | **`1\|1`**; `n=$((${n:?n is not an integer}+1))` in `f` |
| `s3` | `x\|xx` | **`x\|x`** |
| `igs2one` | `1\|2` | **`1\|1`** |
| `igs3one` | `x\|xx` | **`x\|x`** |
| `w2b` | `1\|2` | **`1\|1`**; `array a` in `f`'s body |
| `igc1` | `2` | SB5039 at main's `len a`; `array a=(x y)` in `f` |
| `igc2` | `2` | SB4065 at `array a+=(x)` in `f`, then a cascaded SB4072 |
| `igc3` | `x` | SB5031 at main's read |
| `igc4` | `2` | SB5039 |
| `igc5` | `2` | SB5039, with SB5057 and a `# MANUAL:` marker for `read -r -a` |
| `igc6` | `2\|y` | SB5031 at `g`'s read |
| `cl4` | `y` | SB5031; `-g` is dropped (also in [the catalogue](bug-convert-output-fails-to-compile.md)) |
| `dl8` | `1 11` … `8 22` | SB4065 (see [the loop task](bug-convert-loop-redeclaration-resets.md)) |
| `igc3one` | `x` | `x`; `array a` in front of the definition |
| `w2bone` | `1\|2` | `1\|2`, the same way |
| `igc2one` | `2` | `2`, the same way; SB4065 on `89213fc5` |

```sh
# s2; s3 replaces the body with s="${s}x" and echo "$s"
f() {
  n=$((n+1))
  echo "$n"
}
f
f

# igs2one; igs3one is the same with s3's body
f() { n=$((n+1)); echo "$n"; }
f
f

# w2b
f() {
  a[$(($1))]=x
  echo "${#a[@]}"
}
f 0
f 1

# igc1
f() {
  a=(x y)
}
f
echo "${#a[@]}"

# igc2
f() {
  a+=(x)
}
f
f
echo "${#a[@]}"

# igc3
f() {
  a[0]=x
}
f
echo "${a[0]}"

# igc4; igc5 replaces the body with: read -r -a a <<< "x y"
f() {
  mapfile -t a < f.txt
}
f
echo "${#a[@]}"

# igc6
f() {
  a=(x y)
  echo "${#a[@]}"
}
g() {
  echo "${a[1]}"
}
f
g

# cl4
f() { declare -g a=(x y); }; f; echo "${a[1]}"

# igc3one, w2bone, igc2one
f() { a[0]=x; }; f; echo "${a[0]}"
f() { a[$(($1))]=x; echo "${#a[@]}"; }; f 0; f 1
f() { a+=(x); }; f; f; echo "${#a[@]}"
```

`dl8`'s source is in the loop task.

## What the converter does today

`carry()` in `sash-convert/src/convert.rs` decides where each collection
keyword goes, and its doc lists the rules. As I read it with the rows above:

- A scalar assignment takes no keyword, so in a function it is the
  function's own binding in every form (`s2`, `s3`).
- A function's whole-value assignment or fill introduces its own, as
  `local` would (`igc1`, `igc4`-`igc6`, `cl4`).
- An element write in a multi-line function puts `array a` in the body
  (`w2b`, `igc3`).
- An append in a multi-line function carries the keyword itself,
  deliberately, so that SB4065 rejects it, rather than the array emptying
  on every call (`igc2`, `dl8`).
- In a one-line function there is no line for an element write's or
  append's keyword, so `place()` puts it in front of the definition, which
  makes the name a global (`igc3one`, `w2bone`, `igc2one`). Whether those
  names are shared therefore depends on line layout.
- When main's first mention replaces the whole value, main introduces the
  global, and functions write it bare (`gm1` prints bash's `3`). Main's
  `n=0` makes a scalar global the same way (`gm2`), but it converts as a
  string, so the function's `n=$((n+1))` is SB4030. That is m1 in the
  catalogue.

```sh
# gm1
a=(r)
f() {
  a+=(x)
}
f
f
echo "${#a[@]}"

# gm2
n=0
f() {
  n=$((n+1))
  echo "$n"
}
f
f
```

## Options

- **A. Hoist every one.** For each name a function assigns without `local`,
  emit a top-level declaration in front of the definitions, typed as the
  function's writes require, and keep the function's write as a plain
  assignment. That extends what main's own first assignment already does
  (`gm1`), and it matches bash. A program that also uses the name as another
  function's `local`, or with a different type, fails loudly (SB5049, or a
  type error) rather than silently. It changes the converted text of every
  function that uses a scratch variable without `local`, even where nothing
  observes the difference.
- **B. Hoist only where it is observable.** Hoist when the name is read
  outside the function, read before it is written in the function, or
  accumulated. That keeps scratch variables local, but it needs call-order
  reasoning, and every case the analysis misses is silent.
- **C. Keep them local and mark them.** Emit a `# MANUAL:` marker wherever
  a function assigns a name without `local`. The silent rows become marked
  rather than right, and the one-line placement becomes an exception to
  explain.

I recommend A, because every failure it leaves is loud. Under each option I
would treat `cl4`'s explicit `-g` as a global.

A related diagnostic: when main or another function reads a name that only
`f` introduces, the rejection is right, but SB5031 and SB5039 say the name
is introduced or assigned "nowhere". That wording is filed separately as
[`diag-introduced-nowhere-in-another-scope`](diag-introduced-nowhere-in-another-scope.md).

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: no DG answer is recorded (status.md:93-95), and all
rows reproduce. Silent: s2 1|1, s3 x|x, igs2one 1|1, igs3one x|x, w2b 1|1.
Loud: igc1/igc4 SB5039, igc2 SB4065+SB4072, igc3/igc6/cl4 SB5031, igc5
SB5039+SB5057+MANUAL, gm2 SB4030. Correct: igc3one, w2bone, igc2one, gm1.

FLAG for DG: choose option A, B or C (task line 167); the task recommends A
because every failure it leaves is loud. dl8 in
bug-convert-loop-redeclaration-resets also waits on this answer.
