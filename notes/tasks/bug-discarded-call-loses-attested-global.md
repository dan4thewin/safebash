title: "bug: native `- f` loses a global attested before a return when the body also returns early"
status: open
priority: P1
kind: bug
component: [sash]
rc: blocker
depends: []
gates:
  - "the m17 program below prints `in[dirty]` then `[dirty]` natively, as the C oracle already does"
  - "the failed-gate path (`[[ $x == clean ]]`) prints `[safe]` after `- fill`"
  - "u5 below prints `[left]` natively, as C does"
  - "a spec pins both paths after `- fill` in both modes, with a before-control red on the current native binary"

## Finding (2026-12-14, AI, while re-expressing gflow.13 for N1)

The program below is legal. Natively it prints `in[dirty]` and then `[]`:
the caller sees the global `x` empty after a discarded call. The C oracle
prints `in[dirty]` then `[dirty]`. It is pre-existing: the binary at
`33e3fac1` behaves the same, so the N1 work did not introduce it.

    str x=clean
    fn fill {
        x=$(/bin/echo dirty)
        attest x [[ $x == dirty ]] || { x=safe; return 1 }
        /bin/echo "in[$x]"
        return 0
    }
    - fill
    echo "[$x]"

| Variant | Native |
|---|---|
| as above (m17) | `in[dirty]`, `[]` |
| no `echo` inside (m4/g27b) | `[]` |
| failed gate, `[[ $x == clean ]]` (g27c) | `[]` (expected `[safe]`) |
| two `- fill` calls (m19) | `[]` `[]` |
| `if fill { … } else { … }` (m15) | `t[dirty]` — correct |
| `fill \|\| :` (m21) | `[dirty]` — correct |
| `\|\| { x=safe }`, no `return` (m14) | `[dirty]` — correct |
| attest a local, then `x=$y` (m18) | `[dirty]` — correct |
| no attest: `/bin/true \|\| { x=safe; return 1 }` (m8) | `[dirty2]` — correct |

A second shape, with no caught attest at all (u5), loses the value even on
the path that never reaches the attest:

    str x=""
    fn fill {
        if [[ $1 == left ]] { x=left; return 0 }
        x=$(/bin/echo right)
        attest x [[ -n $x ]]
        return 0
    }
    - fill left
    echo "[$x]"

| Variant | Native | C |
|---|---|---|
| u5 as above | `[]` | `[left]` |
| u1: both paths `x=$(…); attest x`, early return in the `if` | `[]` | `[left]` |
| u6: u1 with `- fill right` (fallthrough taken) | `[]` | `[right]` |
| u3: u1 called as `fill left \|\| :` | `[left]` | `[left]` |
| u4: attest only in the early-return branch; plain fallthrough | `[left]` | `[left]` |
| u7: no fallthrough write | `[left]` | `[left]` |
| u2: no capture, no attest | `[left]` | `[left]` |
| u8/m18: attest a local, then `x=$y` | `[left]` | `[left]` |
| v1: `x=$(…); attest x; return 0`, no early return | `[left]` | `[left]` |

The `33e3fac1` binary gives the same native results for u1, u5 and u6.

As I read these, the loss needs three things together: a discarded (`-`) call;
a callee whose top level attests a global it has just acquired and then returns;
and an early `return` elsewhere in that body (in an `if` branch or a `||`
group). Then the caller loses the global on every path, including one that
never reaches the attest. Look at how native lowering joins the global's
versions across the callee's returns for the discard path. Since `|| :` is
correct, compare the two call-result lowerings.
