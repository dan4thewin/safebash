title: "BUG: declarations and subscript assignments bind the asymmetric `NAME =VALUE`, which DD#100 makes a plain word"
status: open
priority: P3
kind: bug
component: [sash]
rc: want
depends: []
gates:
  - "`str a =x`, `int n =3`, `str a=1 b =x`, `a[1] =z` and `m[k] =v` no longer bind: under DD#100 `=x` is a plain word, so each is refused with a diagnostic naming the asymmetric `=`"
  - "the symmetric spellings keep binding: `str a=x`, `str a = x`, `a[1]=z`, `a[1] = z`, `m[k]=v`"
  - "specs pin each refusal by code and message, and scope.sh 86.21-86.24 keep their results"

## What

DD#100 ("`=` was not free — it was over-claimed", journal 261) says `=`
binds only when it is symmetric: glued on both sides (`x=5`) or spaced on
both sides (DD#86's `msg = hi`). The asymmetric shape, spaced on the left
and glued on the right, is a plain word, which is what keeps `echo =a`
printing `=a` (86.21) and frees `=name` as the collection-parameter sigil.

A plain statement follows the rule: `a =x` is the command `a` with the
argument `=x` (SB5011, command not found). Declarations and subscript
assignments do not, and bind instead. Measured identically with the binary
from before journal 754 and the current one:

| Program | Prints |
|---|---|
| `str a =x⏎echo "[$a]"` | `[x]` |
| `int n =3⏎echo "[$n]"` | `[3]` |
| `str a=1 b =x⏎echo "[$a][$b]"` | `[1][x]` |
| `array a⏎a[1] =z⏎echo "[${a[1]}]"` | `[z]` |
| `map m⏎m[k] =v⏎echo "[${m[k]}]"` | `[v]` |

## Where

- `parse_one_decl_assignment` (sash/src/parse/parser.rs:2655) consumes a
  `Tok::Eq` after the name without asking whether it is glued to the name.
- `looks_like_assignment` (parser.rs:4268) applies the symmetry test to a
  plain name at line 4284, but its subscript arm (4276-4277) returns
  `subscript_has_assign_op` without that test.

## Notes

Found while implementing q-statement-form-residuals (journal 754). That
task's binding boundary made `a= x` an empty value followed by a
statement, which is the mirror shape (glued left, spaced right). It left
this one alone because it is DD#100's, not DD#71's.

The fix narrows rare spellings, so the RC can ship without it. The
diagnostic wording is open. The ordinary reading makes `=x` a later
declarator, SB4014 (invalid name), and makes `a[1]` a command; a message
that names the stray `=` would be clearer than either.
