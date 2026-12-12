title: "sash-convert: migrate dropped ${var:OP} modifiers → native builtins/forms"
status: open
priority: P3
kind: component
component: [sash-convert]
depends: [vet-var-modifiers]
gates:
  - "`${x^^}`/`${x,,}` → `$(toupper x)`/`$(tolower x)`"
  - "`${x^}`/`${x,}` (first-char case) → toupper/tolower on the first char + concat, or MANUAL if not 1-to-1"
  - "`${x#pat}`/`${x##pat}`/`${x%pat}`/`${x%%pat}` → `$(sub …)` (or `$(basename)`/`$(dirname)` where the pattern is `.*/`/`/[^/]*$`)"
  - "`${x/pat/rep}`/`${x//pat/rep}` → `$(sub x pat rep)`/`$(gsub x pat rep)` (glob→regex where needed)"
  - "`${x:=default}` → `x=${x:-default}` (assign-default desugar)"
  - "`${x:+alt}` → `[[ -n $x ]] && …` form or a conditional; MANUAL if not 1-to-1"
  - "`${x:?msg}` → an explicit emptiness check + error; MANUAL (murky under sash's no-unset model)"
  - "ambiguous/non-1-to-1 cases fall back to a MANUAL annotation (never emit wrong code)"

# sash-convert: migrate the dropped `${var:OP}` modifiers

DD#65 dropped the `${var:OP}` operators from the safe subset; the sash
compiler now rejects them with **SB4034** (`is_dropped_param_operator`,
`check_rejected_param_expansion` in `parse/parser.rs`). Per the DD#65
decision (DG, 2026-07-04), **replacement/migration is sash-convert's job**,
not the compiler's — the compiler diagnostic only points at the builtin
families generically.

This task implements the mechanical bash→sash-native rewrites in
`sash-convert` so a user with legacy bash var-modifiers gets an automatic
migration to the kept forms and the string builtins.

## Dropped → replacement map

| dropped bash              | native replacement                          |
|---------------------------|---------------------------------------------|
| `${x^^}` / `${x,,}`       | `$(toupper x)` / `$(tolower x)` (builtins)  |
| `${x^}` / `${x,}`         | first-char case (toupper/tolower + concat), else MANUAL |
| `${x#p}` `${x##p}`        | `$(sub x 'p_regex' '')` or `$(basename x)` when `p`=`*/` |
| `${x%p}` `${x%%p}`        | `$(sub x 'p_regex$' '')` or `$(dirname x)` when `p`=`/*` |
| `${x/p/r}` `${x//p/r}`    | `$(sub x p r)` / `$(gsub x p r)` (glob→regex) |
| `${x:=d}`                 | `x=${x:-d}` (assign-default desugar)         |
| `${x:+a}`                 | `[[ -n $x ]] && a` / conditional, else MANUAL |
| `${x:?m}`                 | explicit emptiness check + error (MANUAL)    |
| `${arr[@]/p/r}` `[@]//`   | `for x in @arr; do … $(sub/gsub $x p r) …; done` |
| `${arr[@]#p}` `[@]##`     | `for x in @arr; do … $(sub $x '^p_regex' '') …; done` |
| `${arr[@]%p}` `[@]%%`     | `for x in @arr; do … $(sub $x 'p_regex$' '') …; done` |
| `${arr[@]^^}` `[@],,`     | `for x in @arr; do … $(toupper/tolower $x) …; done` |

Note the kept forms are unchanged and need no rewrite: `${x:-default}`
(now a full interpolating word, `:- ≡ "…"`), `${x:off:len}` (substring),
`${x:s/re/sub/[g]}` (sed — stays `/`//` operator internally).

## Notes

- Follow the converter's existing MANUAL-annotation convention (see
  `converter-case-to-dispatch`, `dd57-convert-*`): when a form is not an
  unambiguous 1-to-1 rewrite, emit a MANUAL annotation rather than
  guessing — never emit wrong code.
- `toupper`/`tolower` are builtins; `basename`/`dirname`/`sub`/`gsub` are
  the DD#63 regex-string family (all already implemented in the compiler).
- The compiler-side reject (SB4034) is done; this task is purely the
  converter's migration support.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: the dependency vet-var-modifiers is done (DD65), and
all 13 dropped forms still pass through unchanged with no MANUAL, each giving
SB4034. Status `ready` becomes open.

New loud row vm1, reproduced: `z=dflt; y=${x:-$z}; echo "$y"` (bash prints
dflt) passes through unchanged and gives SB4070 with no MANUAL. The
output-fails-to-compile catalogue has no `:-`/SB4070 row.

Drift: (1) `${x:?msg}` is kept, not dropped. DD65 strikes `:?` from the
dropped set (DD65:59-63, 85) and DD77 restores it, so the `:?` gate and table
row (lines 13, 40) are obsolete. (2) The builtin spellings changed: `$(toupper
"$x")`/`$(tolower "$x")` take a value; `sub`/`gsub` return text plus a
boolean, so a text-only use needs `$(- sub "$x" re '')` or it is SB4018;
`basename`/`dirname` take values. (3) `:-` defaults are literal-only (DD65
rule 1, SB4070), so lines 46-47 ("kept forms … need no rewrite") are false,
and `${x:=d}` → `x=${x:-d}` holds only for a literal d.
