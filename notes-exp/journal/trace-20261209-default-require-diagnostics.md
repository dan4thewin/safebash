# Default `:?` diagnostics

DG asked whether `>${log:?}` with an empty `log` touches the runtime. It
does: `sash_require_value` aborts before any open, and the trace shows only
`exit 1`. The diagnostic was a bare `./prog: `. DG: *"a generic message
would be valuable … if one is supplied, then trace need not additionally
explain it."* So no trace record was added; the abort explains itself.

This was already accepted native policy: DD77 rule 3 and the open P3
`default-require-diagnostics` (journal 617, R3 of `q-f2-residuals`). I
implemented that task rather than a trace-local variant, and left wording,
which the task deferred, as reported choices.

## What changed

- The transform writes the message at compile time from the authored name,
  restored through `SourceNames` (a positional reads `$1`). A literal cell
  index is shown; a computed one is `…` and is not evaluated again.
- An operand that is empty after literal parsing (`''`) counts as absent.
  `""` stays a two-byte custom message, as DD65 says quotes are bytes.
- Arithmetic first reused the word message, so `abc` claimed to be
  "empty" — the exact failure DD77 forbids. `RequireValue` now carries
  `subject` when the message is generated, and both backends call
  `sash_atoi_or_abort_named`, which reports empty, not a valid integer, or
  out of range. The range case uses `integer_shaped`, beside
  `parse_strict_i64` and sharing `radix_prefix`.
- A splat abort now always has a word, so `has_word` needed no backend
  special case; map fill (DD99) got the same treatment.
- The value itself is never echoed: it can be tainted, and the subject is
  enough to find the site.

## Evidence

`rq.1`-`rq.16` in `optional_args.sh`, native and C. On the HEAD build 13 are
red and the 3 controls (custom messages, successful conversion including
`-0x8000000000000000`) green. Reverting name restoration reddens `rq.15`;
reverting the runtime reason reddens `rq.10`, `rq.11` and `rq.14`, the
three reason-distinguishing specs. `require_value` first scored cognitive 7
against the gate's limit and was split into `generic_require`.
