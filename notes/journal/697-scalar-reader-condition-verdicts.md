title: Scalar-value reader condition verdicts
date: 2026-12-13

# Scalar-value reader condition verdicts

This native/C repair was exposed while completing C++ readability acceptance
on `cpp-current-main-integration`. It does not update the independently active
main checkout. The C++ work and complete generated sample are recorded in
[experiment journal 101](../../notes-exp/journal/101-readable-output-acceptance.md).

[DD99](../decisions/DD99-read-family.md) already requires a bulk reader's
truth to describe this attempt's input, not accumulated array contents.
Scalar-value `read VALUE ARRAY` lowers to `SplitValue`, but neither backend
set its Boolean condition result. It could therefore branch on a prior
result despite completing the split.

The native and C emitters now publish truth from the counted input length.
Nonempty bytes, including a NUL-only value, are true; empty input is false.
Ordinary arrays still accumulate complete batches, and scratch construction
still expires the previous instance before the attempt. No runtime ABI,
source admission, numeric-status or taint rule changes.

`SplitValue` was also classified as not supplying a condition result.
The backward condition-operand scan could consequently select an earlier
external command and remove its implicit failure check. Adding `SplitValue`
to the existing shared classifier fixes that independently of backend truth.

Three new specs in `spec/wordsplit.sh` cover the two defects:

| Spec | Required observation |
| --- | --- |
| `readval.1` | Nonempty/empty/nonempty attempts yield true/false/true while an ordinary populated array retains and accumulates contents. |
| `readval.2` | NUL-only input yields one field and true; a following empty scratch attempt yields zero fields and false. |
| `readval.3` | A preceding `/bin/false` aborts with its own diagnostic before the reader condition or any later output. |

All three fail against the original compiler in both modes. Independent
compiled reversions isolate the mechanisms: the classifier loss fails only
`.3` in both modes, native truth loss fails native `.1`/`.2`, and C truth
loss fails C `.1`/`.2`. Restored source and product identities match the
positive controls; each repaired wordsplit file passes 155 checks.

The predicted ordinary gate passes at rows 8749718-8763576:
`NEW=6 FLIPS=0 RETIRED=0 TOTAL=13859 SKIPS=22`.
It records 13,837 passes and the same 22 skips, with all 13,853 previous
identities/statuses preserved and exactly the six new `readval` mode IDs.
Rust units remain 309/27/20.

Frozen products, control results, restoration identities and gate logs live
in the session's `files/cpp-readable-acceptance-20261213/`. This implements
the existing reader contract; no new DD or unrelated native repair is needed.
