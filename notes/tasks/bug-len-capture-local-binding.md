title: "len rejects a collection declared inside an anonymous capture"
status: done
outcome: superseded
superseded-by: enforce-capture-single-producer
closed: 2026-12-13
priority: P2
kind: bug
component: [sash]
depends:
  - bug-convert-capture-writes-persist
gates:
  - "len accepts actual collection bindings owned by anonymous and nested capture bodies"
  - "enclosing collections remain visible without leaking sibling or expired private bindings"
  - "the same holds when the capture introduces the collection by an `argv` or `match` fill, at top level, in a function body and after a preceding loop"
  - "genuinely unknown operands still receive SB5039, including a name introduced only in a different capture or only in a function body"
  - "the check reaches capture bodies through the canonical child scope (`check_cmdsub_reads`), not a second private walk"
  - "real CLI native/C regressions fail before the repair and under its compiled reversion"
  - "the converted `cof`, `cof3`, `f8`, `cap3`, `cap4`, `n2` and `n2b` (Converted programs, below) print bash's output in both backends, and `nest` does not become silently wrong"

# len rejects a collection declared inside an anonymous capture

Found during the current-main integration's private-entry fixture work on
2026-12-02. The frozen `b3dcc48e` compiler rejects this source in both native
and C modes, before code generation:

```sh
fn sizes {
    str captured=$(
        int array numbers
        int map counts
        if [[ $1 == set ]] {
            numbers=(7 8)
            counts=([key]=9)
        }
        echo "$(len numbers):$(join numbers ,):$(len counts):$(join counts ,)"
    )
    echo "$captured"
}
sizes set
sizes empty
```

Both `len` calls receive SB5039, claiming that their declared collection is
"introduced nowhere". DD75's collection-length contract and DD86's private
capture scope do not exclude these bindings.

`validate::check_len_in_scope` extends its known-name set at named functions,
but its expression walk descends into captures with the enclosing set.
`collect_scope_names` intentionally keeps separate private bodies separate.
Use the canonical lexical identities/scope machinery rather than flattening
every capture's declarations into its parent or adding another private walk.

This is independent of the C emitter's integer-collection storage mismatch:
the attempted fixture never reaches that emitter, so its refusal is not a
negative control for the C repair. The final C regression uses the legal
named-body case. This frontend repair remains queued.

## More evidence, 2026-12-11

[Journal 697](../journal/697-global-fill-targets-append.md) found the same
false positive independently and briefly filed a duplicate, now merged here.
On `0a614409` each program below is rejected with SB5039
(`` `len n` — `n` is introduced nowhere ``) in both backends:

| Program | Introduction |
|---|---|
| `str y=$(array n=(a b); echo "in=$(len n)")` | declaration |
| `str y=$(argv 0 b; echo "in=$(len b)")` | `argv` fill |
| `str y=$(- match "b1" "b([0-9])" n; echo "in=$(len n)")` | `match` fill |
| the `match` form inside `fn f { … }` | `match` fill, function body |
| the `match` form after a top-level `for` loop | `match` fill |

The same captures with `$(join n ,)` in place of `$(len n)` compile and run,
so the scope model is right and only the `len` check is wrong.

The walker path is `check_len_operands` → `check_len_in_scope` →
`check_len_in_stmt` → `flag_len_cmdsub`. `check_len_in_stmt` hands the
enclosing `known` set to every `child_bodies()` entry, which includes
`$( … )` bodies, and walks direct expressions against that same set. The
SB5031 walker does not have this fault: `check_stmt_exprs_and_bodies` takes
only `structural_bodies()` and reaches a capture through `check_expr_reads`
→ `check_cmdsub_reads`, which adds `collect_scope_names(body)` first. Its
comment records the identical false positive, `s=$(argv 0 b; echo @b)`,
fixed there and never here — the private-fork failure that
[`sweep-private-duplicates-of-shared-walkers`](sweep-private-duplicates-of-shared-walkers.md)
describes.

Preferred repair: the canonical walker already visits every `len` operand.
`flag_collection_operands` → `ReadSink::flag_operand_name` reports reserved
and function names but leaves `ReadVerdict::Undefined` silent. Raising SB5039
there for `len` would let the private walker be deleted. Check first that this
preserves the `args` and `A`-`E` handling in `flag_len_cmdsub` and every
existing SB5039 position. SB5039 has several raise sites, so specs must
assert its message or position, not the bare code.

`check_cmdsub_reads`'s doc comment still says a capture "runs in a
subshell". DD86 retired that model: legal writes to inherited bindings
persist, and only first introductions are local. Correct it with the fix.

## Converted programs, 2026-12-11

[Journal 698](../journal/698-sb5055-in-every-scope.md)'s converter rule 1
puts a capture's own `array a` inside the capture, as bash's subshell copy
was. These ten bash programs now convert to sash that stops at this SB5039
on a `len` of the capture's array (`f.txt` holds two lines):

| Id | Bash | Bash prints | HEAD's converter |
|---|---|---|---|
| `cof` | `f() { x=$(a=(p q); echo "${#a[@]}"); echo "$x"; }; f; f`, multi-line | `2`, `2` | SB5039 |
| `cof3` | `cof` with `a+=(p q)` | `2`, `2` | SB4065 |
| `f8` | `x=$(a+=(q); echo "${#a[@]}"); echo "$x"` | `1` | SB4065 |
| `cap3` | `x=$(a[2]=q; echo "${#a[@]}")`; `echo "$x"` | `1` | bash's output |
| `cap4` | `x=$(mapfile -t a < f.txt; echo "${#a[@]}")`; `echo "$x"` | `2` | bash's output |
| `n2` | `f() { x=$(mapfile -t a < f.txt; echo "${#a[@]}"); echo "$x"; }; f` | `2` | bash's output |
| `n2b` | `n2` called twice | `2`, `2` | `2`, `4` |
| `nest` | `x=$(a=(p); y=$(a+=(q); echo "${#a[@]}"); n=${#a[@]}; echo "$y $n")`; `echo "$x"` | `2 1` | SB5039 |
| `cap2` | `f() { a=(x y); }; f; n=$(a+=(z); echo "${#a[@]}"); echo "$n"`, multi-line | `3` | SB5039 |
| `d1c` | `f() { a=(x); }; f; x=$(a=(p q); echo "${#a[@]}"); echo "$x"`, multi-line | `2` | SB5039 |

HEAD's converter put the keyword in front of the line and got `cap3`, `cap4`
and `n2` right, so those three moved from correct to loud.

With `$(join a ,)` in place of `$(len a)`, the scope model is already right
for seven of them: `cof`, `cof3`, `f8`, `cap3`, `cap4`, `n2` and `n2b`
compute bash's output. Of the other three, `cap2` stops at SB5055 and `d1c`
at SB5050 (a function's private `array a=(x)` that nothing reads), both
loud. `nest`'s outer capture sees its inner capture's append, `p,q` where
bash's still holds `p` (`2 2` against `2 1`, DD86 rule 8). Fixing this check
alone would make `nest` silently wrong, so
[`bug-convert-capture-writes-persist`](bug-convert-capture-writes-persist.md)
comes first; the last gate records both requirements.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: all five 2026-12-11 rows and the `sizes` program still
give SB5039 "introduced nowhere"; the `join` twin prints in=a,b. The
sash-convert output `cof` still stops at SB5039 2:27. It depends on
bug-convert-capture-writes-persist (open) and is in the status.md chain.

## DD139, 2026-12-13

Superseded by [DD139](../decisions/DD139-capture-single-producer.md). The
false positive needs a collection introduced inside an anonymous capture.
Rule 2 refuses every introduction in a capture, so no legal program has
reached it since
[enforce-capture-single-producer](enforce-capture-single-producer.md)
landed (journal 716). The same bodies compile in functions and reader
loops: `fn h { array n=(a b); echo "in=$(len n)" }; str y=$(h)` captures
`in=2`.

- The private walker (`check_len_in_scope` → `flag_len_cmdsub`) still
  duplicates the canonical read walk. Deleting it stays with
  [sweep-private-duplicates-of-shared-walkers](sweep-private-duplicates-of-shared-walkers.md).
- The converted programs above move to
  [convert-capture-hoisting](convert-capture-hoisting.md), which hoists each
  body into a function. `nest` can no longer turn silently wrong through
  this check.
- `check_cmdsub_reads`'s "subshell" doc comment moves to the enforcement
  task.
