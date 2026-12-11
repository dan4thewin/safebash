title: Native attest conversion and isolated spec fixtures
date: 2026-12-11

# Native attest conversion and isolated spec fixtures

This delivery belongs to `cpp-current-main-integration`, after the ordinary
merge `660e8390` of adopted main. It does not update the independently active
main checkout. The C++ delivery account is
[experiment journal 095](../../notes-exp/journal/095-scalar-converting-attests.md);
this record covers the two coupled native defects and DG's fixture-path request.

## Signed minimum

[DD93 Part D](../decisions/DD93-attest-ergonomics.md) accepts the complete
signed-i64 range. The strict input predicate already accepted the minimum,
but runtime `atoi_checked` accumulated its magnitude in `i64`, overflowing
before applying the negative sign. A valid converting attest therefore
failed in both native and emitted C.

Magnitude parsing now uses checked `u64` accumulation. Sign application uses
`i128`, followed by a checked conversion to `i64`. This retains the lenient
parser's existing whitespace, prefix, partial-digit and zero behavior while
accepting the negative minimum and rejecting values outside the signed range.
The strict predicate and C++ parser needed no change.

`aconv.1` through `aconv.3` pin decimal, hexadecimal, octal and binary minimum
conversion, including caught success and below-minimum rejection/zeroing.
All three fail on the original runtime and its independently compiled
reversion, in both modes. A direct before/after parser comparison preserves
2,541 cases and corrects 72 signed-minimum cases.

## Only the canonical source is exempt

The checker previously skipped the bare-String arithmetic rule for the
entire converting predicate. An unrelated String denominator was therefore
accepted even though DD93 validates only the named source.

The existing predicate inventory now retains each predicate's command.
Type checking uses the shared `attest_subject` lookup to exempt exactly that
canonical source; the existing arithmetic walkers still check other reads.
Structural mutation checking continues to recognize the whole predicate,
including malformed forms awaiting their own diagnostics. No second source
classifier or private expression walk was added.

`aconv.4` through `aconv.6` assert `SB4030` and the named unrelated String
operand for bare, dollar and braced reads, named-body identities and an
earlier conversion that must not retype another source. Braced scalar
arithmetic normalizes to a dollar-variable node; this is not claimed as
coverage of an imported-operand arm.

All three fail on the original compiler and the independent source-exemption
reversion in native and C. The minimum reversion fails exactly `.1`-`.3`;
the exemption reversion fails exactly `.4`-`.6`. Both restored arithmetic
files pass all 490 checks, with private sources/products restored and live
integration inputs preserved.

## Relative fixture paths

DG asked why a shared gate lock was needed instead of temporary-directory
isolation, then directed: "use relative paths". `spec/common.sh` already
creates and enters a private `mktemp -d` directory for each file/mode.
The fixed `/tmp/sash_` names in `errors.sh` bypassed that isolation.

All 89 references to 13 such names now use relative paths, including setup,
generated source, assertions and cleanup. The final file is byte-identical
to the previous file with just `/tmp/sash_` replaced by `sash_`. Plans, spec
IDs and expected outputs/diagnostics are unchanged. The unrelated `cd /tmp`
rejection input stays.

Final native and C runs, launched independently, each pass 732 checks.
Shell syntax and whitespace checks pass. No harness change, extra temporary
directory, historical lock cleanup or complete parallel-suite safety claim
is involved. Unknown-ownership leftovers at old shared paths are not removed.

## Gate and evidence

The final gate matches its prediction: twelve first-ever mode IDs, no flips
or retirements, 13,853 total checks and the same 22 skips. Rows
8680453-8694305 contain 7,063 native and 6,790 C results: 13,831 passing,
22 skipped and no failures. All 13,841 preceding identities/statuses are
preserved. Rust unit counts remain 309/27/20.

The changed runtime file passes formatting. A separate whole-runtime
formatting check reports one pre-existing layout mismatch in the unchanged
`sash-rt/src/lib.rs`; its bytes match HEAD and are left outside this repair.
The ordinary gate passes. Its clean runtime rebuild exactly matches the
independently restored native-control archive; the differing pre-gate archive
identity remains recorded rather than relabeled as the accepted product.

Evidence is retained in the session's `files/cpp-resume-20261211/`, including
frozen original products, exact original/reversion failure sets, restored
identities, parser comparison and final relative-fixture logs. Concurrent
main changes are accounted for separately; the original preservation
baseline is not overwritten.
