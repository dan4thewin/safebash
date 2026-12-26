title: "The argument is not the proof"
date: 2026-12-26

# The argument is not the proof

This is the first of the two determined items journal 741 queued:
[regex-literal-argument-validation](../tasks/regex-literal-argument-validation.md)
(P2). DD132's accepted 2026-12-04 refinement says a literal function argument
does not certify the parameter it binds. The C++ consumer's export route
adopted that first. Native/C compilation and default IR export kept the old
exemption until this task.

- Native/C compilation and default IR export now refuse a regex parameter
  whose only support is a literal argument.
  `fn f { if [[ abc =~ $1 ]] { … } }; f "^a"` is SB5106 at the call, whether
  the literal is valid or malformed.
- One kind of synthetic array still certifies its literal elements: the
  array that retains a command operand's splat. Its default, as in
  `rglob _paths . @{_p:-'^a'}`, is a direct pattern word.
- The same condition hid a pre-existing bug on the `--skip-regex-validation`
  export route: that retained default was refused with SB5106, although
  DD104 rule 6 defers literal syntax to the consumer. It is fixed.
- There are four new specs per mode, and `regexproof.51` is migrated.

## The old condition

`Checker::array` (`regex_proof.rs`) records proof facts for each element of
an array built in SSA. Its `literals` flag decides whether a literal element
that passes static validation counts as proved unconditionally:

    let literals = self.syntax == Plan9
        && immutable_bindings.contains(name)
        && !source_bindings.contains(name);

Every immutable synthetic array qualified. Two producers build such arrays,
with different meanings:

- `materialize_args` builds a call's `args` array, both for an inlined body
  and for a function's callee setup. Its literal elements are arguments,
  which rule 3 says certify nothing.
- `retain_args` builds one array per command-operand splat, so the operand's
  value survives later effects. A literal there is the operand's own default,
  written at the pattern position: a direct pattern word, which rule 3 keeps
  statically validated.

## The change

`retain_args` records each array it builds in a new
`SsaProgram::retained_words` set, and `Checker::array` now sets
`literals = retained_words.contains(name)`. A call's `args` array is never in
the set, so every call route loses the certification: inlined, template,
int-function and capture calls alike.

I chose a positive set of retained arrays over a negative set of call arrays.
A synthetic array added later then fails closed, with SB5106, instead of
certifying literals silently.

## The skip-route bug

The old condition's first clause made certification Plan 9 only. Under
`--emit-ir --skip-regex-validation`, which checks with Consumer syntax, no
array certified its literals, a retained default included. So
`rglob _paths . @{_p:-'^a'}`, which native accepts (`rglob.13`, `.14`), was
refused with SB5106 on the route meant to feed the C++ consumer.

As I read the record, this was a bug rather than a choice:

- DD104 rule 6 defers regex syntax on that route, "with actual literal
  validation in the consumer's selected engine".
- IR.md says the consumer validates direct literal pattern uses.
- Journal 724.057's "Direct literal syntax checks defer in Consumer mode"
  was about argument arrays no longer certifying.
- The C++ consumer already validates an `arrvals_default` operand
  (`emit/filesystem.rs`, `emit/regex.rs`).
- The guard arrived with the route's adoption, and nothing records the
  refusal as deliberate.

So the retained set now applies with both syntaxes. Under Consumer syntax a
literal default is accepted, and its syntax is left to the consumer.

Probes before 742, after the main change and after this fix:

| Program | Native, default export | Skip, before the fix | Skip, after |
|---|---|---|---|
| retained default `'^a'` | accepted | SB5106 | accepted |
| retained default `"["` | SB5023 | SB5106 | accepted, deferred |
| `rglob.13`'s program | accepted | SB5106 | accepted |
| source array `(a)`, default, no `r?` | SB5106 | SB5106 | SB5106 |
| non-literal default | SB4070 | SB4070 | SB4070 |
| `match abc @{_p:-'^a'}` | SB5070 | SB5070 | SB5070 |
| literal argument | SB5106 (accepted before 742) | SB5106 | SB5106 |

So `rglob` is the only regex position a retained default reaches.

I then built the C++ consumer and its `sash-regex-check` from this tree, in a
scratch directory, and fed it the skip route's IR:

- `--check` refuses the deferred malformed default: "invalid target regex
  … Unexpected character in bracket expression", at 2:19.
- It accepts the valid default. The generated C++ compiles, and the program
  prints the same path as the native binary.

## Specs

In `regex.sh` (plan 335):

- `regexproof.51` keeps its program,
  `fn select { if match a "$1" { echo matched } }; select a`, which compiled
  and printed `matched`. It now expects SB5106 at the call, 1:49.
- `regexproof.106`: a valid and a malformed literal, at two calls, give one
  SB5106 at each call and nothing else. The malformed one is not a static
  syntax error.
- `regexproof.107`: a local `r?` admits both literals. The malformed one
  takes the authored false path, and a literal that is only printed is data.
- `regexproof.108`: under `--no-taint`, a call in a capture and a call in a
  pipeline stage are both refused.

In `cli.sh` (plan 181):

- `irregex.11`: a valid and a malformed retained default. Default export
  validates the syntax (SB5023 for `'['`), and the skip route accepts both.
  A source array's literal element is still SB5106 under skip.

Existing specs already pinned the rest:

- explicit caller proof (`regexproof.25`, `.28`, `.32`);
- an unvalidated caller value (`.20`);
- the retained default natively (`rglob.13`, `.14`);
- direct static syntax (`39.36`-`.41`, `rglob.9`, `.17`).

## Docs and records

- DD132's refinement paragraph says the native change is implemented. Its
  "not yet removed" sentence is struck. It describes the retained-default
  exception and that default's deferral on the skip route.
- DD140.16, GUIDE.md (two places), IR.md, sash.1 and SPEC-outline.md now
  describe one rule for every route.
- `sash-cpp/transpiler/README.md` no longer says native keeps the old
  behaviour.
- `notes/tasks/cpp-current-main-inventory.json` loses its `pending_native`
  row, which said native still certifies literal arguments. The developer
  census, `check-inventory.py --self-test`, passes: 58 families, with all
  three omission controls.
- The task is closed, `outcome: pushed`.

## Choices for DG's veto

1. A positive `retained_words` set, not a negative set of call arrays, so
   that a future synthetic array fails closed.
2. I treated the skip-route refusal as a bug, on the record above, and fixed
   it without asking.
3. `certificate()` still passes `literals = true` for an elided scalar
   source and for a splat's own default. Both are literals written at the
   pattern position itself, which rule 3 keeps statically validated.
   Arguments never reach those arms, so I left them alone.
4. `irregex.11` lives in cli.sh's irregex family, beside `irregex.2`'s
   direct positions, not in regex.sh.
5. I removed the inventory row rather than rewriting it as delivered.

## Verification

- **Negative controls.**
  - The pre-742 binary fails `regexproof.51`, `.106` and `.108` in both
    modes, and passes `.107`.
  - The binary built before the skip-route fix fails only `irregex.11` of
    cli.sh's 181 checks, in both modes. Under skip, it refuses both
    defaults with SB5106.
- **Reversion stubs** (native measurement sweeps):
  - Restoring the old condition failed exactly `regexproof.51`, `.106` and
    `.108`: 7968 passed and 3 failed.
  - Dropping the `retained_words` insert failed exactly `rglob.13` and
    `.14`. `rglob.17` stays green, because its SB5023 comes from the static
    pass, not from the proof checker.
- **Standalone runs.** regex.sh passes 335/335 and cli.sh 181/181, in both
  modes.
- **Units.** `mk -p 1 test` passes 320/34/36.

## Gate

The gate passed in 447 s, at rows 8824540-8840029: 15490 checks, 7972
native and 7518 C. 15466 passed, and 24 C checks were skipped. It predicted,
and found, the two first-ever ids of `irregex.11`, with no flips,
retirements, failures or ghosts. The comparison controls passed, and
liveness is 230.

An earlier gate, before the skip-route fix and `irregex.11`, had also
passed: 15488 checks, with the six first-ever ids of `regexproof.106`-`.108`.
The fix and the new spec came after it, so I ran the gate again; the figures
above are from that second run.

## Not exercised

I did not run the QEMU gate, sash-trace's campaign or the C++ spec campaign.
The consumer ran only on the two retained-default programs above.

## Noticed

- **A capture's call location.** In `regexproof.108`, the call inside
  `str v=$(f "^a")` is reported at 2:1, where the statement starts, not at
  the call itself, 2:9. The pre-742 binary places a refused mutable
  argument's capture call the same way, so this predates 742. I did not
  chase it.
- **A double-quoted default keeps its quotes.** The probe's `@{_p:-"["}`
  reached the consumer as the three bytes `"["`. DD65 makes `"` an
  ordinary byte in a disposition operand; only a wholly single-quoted
  operand is stripped. So it is deliberate, and `irregex.11` uses `'['`.
- **A loop variable is not a proof subject.** `for p in @args { r? $p … }`
  is refused on both binaries: DD132 rule 3 needs an immutable pattern.
  Copying into scratch works, as `regexproof.33` shows.
