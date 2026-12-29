title: "diag: SB5067 advises the adjacent attest a caught-attest body already has"
status: open
priority: P3
kind: bug
component: [sash]
rc: known
depends: []
gates:
  - "gflow.27's SB5067 offers a repair its body does not already follow, such as gflow.32's clean replacement on the failed path"
  - "a spec asserts the revised advice for a caught attest whose failure path returns"

## Finding (journal 718)

Since 2026-12-14 no function's own taint may leave its body (DD#127, journal
718). gflow.27 pins this shape:

```
str x=clean
fn fill {
    x=$(/bin/echo dirty)
    attest x [[ $x == dirty ]] || return 1
    return 0
}
- fill
echo "$x"
```

SB5067 is correct here: the failed attest returns with `x` still tainted.
Its advice is not. Reported at 3:5, it says "Attest it here, in the statement
immediately below (`attest … [[ … ]]`), or fill a local, attest that, and
assign the clean value to `x`". The statement immediately below is already
that attest, so the first suggestion asks for what the program does. The
second works. The direct repair is gflow.32's: a clean whole-subject
replacement on the failed path, `attest x [[ … ]] || { x=safe; return 1 }`
(DD#128).

The ERR-attempt text in `report_abandoned_ownership` already names a failed
attest, so only `escaping_taint_diag`'s text needs the case. Found while
converting specs for journal 718. The advice predates it: prechange gave the
same two suggestions for shared bodies. Journal 718 extends SB5067 to every
function, so more programs now see it. DG deferred the splat-check bug until
after the merge to main, and the AI has handled this one the same way.
