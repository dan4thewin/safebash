title: "len rejects a collection declared inside an anonymous capture"
status: open
priority: P2
kind: bug
depends: []
gates:
  - "len accepts actual collection bindings owned by anonymous and nested capture bodies"
  - "enclosing collections remain visible without leaking sibling or expired private bindings"
  - "genuinely unknown operands still receive SB5039"
  - "real CLI native/C regressions fail before the repair and under its compiled reversion"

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
