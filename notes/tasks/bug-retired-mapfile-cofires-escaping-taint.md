title: "bug: a retired `mapfile` filling a global in a function also gets SB5067, whose attest advice cannot be followed"
status: open
priority: P4
kind: bug
component: [sash]
rc: known
depends: []
gates:
  - "mf4, mf5 and mf6 report SB5060 alone"
  - "SB5067 still fires for a live fill (`read`, `readline`, `argv`) that leaves a global tainted"
  - "a spec pins one of the forms by code, red under a reversion"

## What

Found on 2026-12-30 while re-probing SB4084 (journal 752). Base d50329c9
gives the same results.

```sh
array b=()
fn f { mapfile b }
f
echo $(len b)
```

(mf4) reports SB5067 at 2:8 ("`f` leaves the global `b` tainted via
`mapfile` — taint may not escape a function body (DD#127) … Attest it here,
in the statement immediately below …"), followed by SB5060 at the same
position ("`mapfile` is retired (DD#99) …"). mf5 (`fn f { mapfile b; return
0 }`) and mf6 (`fn f { - mapfile b }`) do the same. Under the #4 tree,
`fn f { return - mapfile b }` does too; base reports SB4014 there.

## Control

When the target is not a global, `fn f { mapfile b }` / `f` (mf1) reports
SB5060 alone. So does `readarray` (mf3), apart from an unrelated SB5031.

## Rule

DD99:378-381 has SB5060 name the replacement so that a retired builtin does
not fall through to a misdirecting diagnostic. SB5067's advice is to attest
the fill, which assumes the program goes on using `mapfile`. Following it
still leaves SB5060.

## Cause

Not traced. `escaping_taint_diag` (validate.rs, the SB5067 site near 12894)
names `mapfile` as a taint source. `tainted_read_target` (8983) lists it with
the live fills. bug-redirected-mapfile-gets-sb4046 is the sibling where
another rule pre-empts SB5060.
