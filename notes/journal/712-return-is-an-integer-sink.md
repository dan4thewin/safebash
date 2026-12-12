title: "A return is an integer sink"
date: 2026-12-12

# A return is an integer sink

DG directed the remaining
[return-operand P1](../tasks/bug-return-status-string-operand.md).
The policy was already settled: journal 579 chose explicit arithmetic for
string-valued return dispositions, and DD89 applies it to status and
`-> int` results alike. The integer `:?` typing prerequisite is already on
main through journal 694. This implements that decision, not a new one.

## Remove the exception, not the conversion

`check_int_sink_operands` now calls the same `integer_operand` predicate for
`return` as for the other numeric sinks. The return-only `:-`/`:?` exception
is gone. A string containing `5` is still a string; a string cell remains a
string through a collection slot. Both need `$(( ... ))` before returning
a number. Already-integer dispositions remain accepted.

The impossible `LegacyReturnDisposition` admission variant and its JSON
renderer are removed. Retained numeric-input fixtures now spell their
conversions explicitly and distinguish the arithmetic result from its
checked default. Unconstrained collection signatures stay unknown.
The producer's `integer_operands` facts now contain only checked literals
and typed values; docs/IR.md reflects that narrower contract.

I enumerated the disposition constructors rather than treating the rejected
spelling as evidence that their lowering was dead. `source_carrying_value`
still creates `DefaultValue` and `RequireValue` for scalar and cell subjects.
Integer defaults are canonicalized there; explicit arithmetic canonicalizes
string defaults through `canonicalize_numeric_default`. Function lifting
preserves the required-value carrier and rewrites default control flow.
The migrated string-return cases and new integer-return controls exercise
these surviving routes in native and C. No lowering arm is removed.

## Numeral shape is not integer range

The old parser accepted a return word as a value only when it parsed as
i64. That fixed signed literals but sent overflow to command lookup.
`is_decimal_numeral` now recognizes an optional single sign followed by
ASCII digits. `int_sink_literal_value` independently checks representability.
Oversized return numerals therefore receive SB4030 with the existing
"`return` takes an integer result" role, not SB5011 or a backend failure.

Nonnumerals still head producers. The four historical spellings `-x`,
`--1`, `+-1` and `-1x` are tested with real external executables, not illegal
source function names. An explicit path also preserves access to a numeric
external basename. DD125 continues to reject numeric function definitions.
The DD74 account of the old range-based split is reconciled with this repair.

## One literal backstop

Native's `int_literal_or_zero_init` moved to `ssa.rs`, and C calls it too.
The lowering-only empty initializer still means zero. A nonempty invalid or
out-of-range literal is an ICE, rather than C emitting lenient `sash_atoi`
and silently accepting it.

Every production `SsaValue::Expr` constructor is accounted for:
`arith_to_ssa` renders an i64 literal, the binary and unary folders render
i64 results, and arithmetic negation, short-circuit lifting and the
integer-call fallback manufacture `0`, `1` or `-1`. Arbitrary text occurs
only in unit fixtures. The variant's old opaque-placeholder comment is
corrected. Both backend entry points have invariant assertions for malformed
`Literal` and `Expr` carriers, including an overflowing decimal.

## Evidence

The function plan rises from 266 to 277 per mode:

| Specs | Claim |
|---|---|
| 74.70-74.74 | Preserve 74.57-74.61's default, abort, valid-value and caller-flow assertions with explicit arithmetic. |
| 74.75-74.76 | Reject unsigned, signed and very large overflow numerals at the integer sink. |
| 74.77-74.81 | Reject string dispositions in status/integer functions and through a collection slot. |
| 74.82-74.84 | Preserve integer dispositions, integer slots and both i64 boundaries. |
| 74.85-74.86 | Preserve nonnumeral external producers and numeric basenames reached through explicit paths. |

The unchanged compiler at `d23625f9` fails exactly the seven new rejection
checks in each backend; the other 270 checks pass. C's new invariant test
fails because it emits `sash_atoi("1x", 2)`. The existing native guard passes,
including its expanded `Expr` and overflow cases.

After the repair, both modes pass all 277 checks and all four targeted
backend/retained-fact units pass. An actual source reversion stub then
bypassed the return-disposition guard, restored range-based parsing and
made the shared literal backstop return zero on a failed parse. Rebuilding
reproduced exactly the seven failures per mode; both backend units failed
on the silent zero. The three production files were restored byte-for-byte
before acceptance.

The historical task matrix independently passes 17 checks per backend:
ordinary and quoted strings, stdout captures and concatenations are SB4030;
missing nonnumeral producers are SB5011; numeric function definitions are
SB4014; direct integer and explicit-arithmetic return controls are unchanged.

`timeout 900 mk -p 1 test` passes 312 sash, 27 converter and 34 expander
units, plus the runtime and harness gates. The final
`NEW=34 FLIPS=0 RETIRED=12 TOTAL=14430 SKIPS=22 timeout 1800 mk -p 1 gate`
passes over rowids 8,224,810-8,239,239: 7,370 native and 7,060 C checks,
14,408 passing and 22 skipped. It records exactly 34 first-ever IDs and the
12 predicted retirements (`74.57`-`74.61` and `74.68`, both modes), with no
failures, flips, plan mismatches or ghosts. The independent comparison
regression/recovery controls pass.

Formatting, Clippy, totality and touched-function complexity pass. Cargo
build/test/lint calls used `--locked`, including mk and hook invocations
through a session-only wrapper; both workspace lockfiles are unchanged.
