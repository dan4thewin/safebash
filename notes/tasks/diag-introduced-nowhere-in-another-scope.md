title: "SB5031, SB5039 and SB4030 say \"introduced nowhere\" for a name another function or capture introduces"
status: open
priority: P3
kind: bug
component: [sash]
rc: known
depends: []
gates:
  - "when another function introduces the name, the message says so and names the function (`d1`, `d2`, `d3`, `d6`, `d7`)"
  - "when a capture introduces it, the message says the name belongs to that capture (`d4`, `d5`)"
  - "a name introduced nowhere keeps the typo wording (`d6u`, `d7u`)"
  - "a subscripted read is not advised to write the scalar `${name:-DEFAULT}` form (`d7`, `d7u`)"
  - "codes and rejections are unchanged"
  - "specs assert the new text at each of the four raise sites, naming the site's distinguishing text rather than the bare code"

# SB5031, SB5039 and SB4030 say "introduced nowhere" for a name another function or capture introduces

Found while filing journal 698's follow-ups (via
[q-converter-implicit-function-globals](q-converter-implicit-function-globals.md)).
The same on `89213fc5` and after journal 698 (`--no-taint`).

The rejections are intended. A function's or a capture's own binding is not
readable outside it (DD86 rule 1; the gates of the done
[bug-sb5031-blind-to-cmdsub-body-decls](bug-sb5031-blind-to-cmdsub-body-decls.md)
and of [bug-len-capture-local-binding](bug-len-capture-local-binding.md)).
The wording is the fault. "Assigned nowhere (possible typo)" and
"introduced nowhere … fix the typo" are false when the name is assigned in
plain sight a few lines up. That matters most for converted bash, where a
function's or a substitution's write to a global becomes a local binding,
and the message sends the reader looking for a spelling mistake.

## Measured

| Id | Program | Diagnostic |
|---|---|---|
| `d1` | `f` assigns `s`; main reads `$s` | SB5031 `'$s' is assigned nowhere (possible typo) — assign it first, or write ${s:-DEFAULT} …` |
| `d2` | `f` declares `array a`; main reads `len a` | SB5039 `` `len a` — `a` is introduced nowhere (not a variable, array, map, loop variable, or `args`); this reads as 0 … `` |
| `d3` | `d2`, main splats `@{a:-z}` | SB5031 `` `@a` splats `a`, which is introduced nowhere — declare it … `` |
| `d4` | a capture assigns `s`; main reads `$s` | SB5031, as `d1` |
| `d5` | a capture declares `array a`; main splats it | SB5031, as `d3` (plus the capture's own `len` false positive, the len task) |
| `d6` | `f` declares `array a`; main attests over it | SB4030 `` `attest … in a` — `a` is introduced nowhere (not a variable, array, or map); declare it, or fix the typo `` |
| `d6u` | `d6`'s attest over an unknown `zz` | the same text: the control |
| `d7` | `f` declares `map m`; main reads `${m[k]}` | SB5031, as `d1`, advising `${m:-DEFAULT}` |
| `d7u` | `${zz[k]}` with no `zz` | the same text: the control |

```sh
# d1
f() {
  s=x
  echo "$s"
}
f
echo "$s"

# d2 (d3 replaces the last line with: /bin/echo @{a:-z})
f() {
  array a=(x y)
  echo "$(len a)"
}
f
echo "$(len a)"

# d4
y=$(s=x; echo "$s")
echo "$y $s"

# d5
y=$(array a=(x y); echo "$(len a)")
echo "$y"
/bin/echo @{a:-z}

# d6 (d6u is the last two lines with zz for a)
f() {
  array a=(x y)
  echo "$(len a)"
}
f
attest v in a [[ -n $v ]]
echo done

# d7 (d7u is the single line: echo "${zz[k]}")
f() {
  map m=([k]=v)
}
f
echo "${m[k]}"
```

## Raise sites

At the time of filing:

- `undefined_scalar_diag`, `sash/src/validate.rs` ~12759 (SB5031 scalar
  read; also used for a subscripted read, hence `d7`'s scalar advice).
- `undefined_splat_diag`, `sash/src/validate.rs` ~10510 (SB5031 splat).
- `flag_len_cmdsub`, `sash/src/validate.rs` ~12485 (SB5039).
- `attest_unknown_name_error`, `sash/src/type_check.rs` ~2995 (SB4030).
  SB4030 has many other sites, so its spec must assert this text.

Each site needs to know which other scope, if any, introduces the name.
`bindings.rs` already resolves every scope's own bindings once (DD86 rule
7), so the lookup belongs there rather than in a private walk.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: journal 698 (~306-313) reconfirms that the rejections
are intended but the wording sends the reader hunting for a typo. With
--no-taint, d1-d7u give the texts in the task's table, and d5 also emits
SB5039 `len a`. Raise sites have moved: undefined_scalar_diag
(validate.rs:13495), undefined_splat_diag (11154), flag_len_cmdsub (13211) and
attest_unknown_name_error (type_check.rs:3175). Related open tasks:
bug-len-capture-local-binding and q-converter-implicit-function-globals. The
filed kind was diagnostic-quality.

## DD139, 2026-12-13

d4 (`y=$(s=x; echo "$s")`) and d5 (`y=$(array a=(x y); echo "$(len a)")`)
are statement lists, so
[DD139](../decisions/DD139-capture-single-producer.md) rule 2 refuses them
([journal 714](../journal/714-captures-hold-one-producer.md)). The refusal
belongs to [enforce-capture-single-producer](enforce-capture-single-producer.md).
Since it landed in journal 716, d4 and d5 each draw SB5113 "not a
statement list" at 1:3, alone, in native and C, with and without taint. A
capture introduces no name, so gate 2 has nothing to describe and the
"other scope" is always a function. Hoisted into `g()` and captured as
`y=$(g)`, d4 and d5 become d1's and d3's case. With `--no-taint` on
755ab7be they draw exactly d1's and d3's SB5031 texts, and d5's body reads
`len a` without the capture false positive.

[bug-len-capture-local-binding](bug-len-capture-local-binding.md), cited in
the table's d5 row and in the grooming note's related tasks, closed on
2026-12-13 as superseded by DD139. Its `flag_len_cmdsub` raise site is
unchanged.
