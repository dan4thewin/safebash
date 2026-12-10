title: Named-predicate capture conditions
date: 2026-12-06

# Named-predicate capture conditions

This increment follows `651e5d64` in DG's authorized
[current-main roadmap](../tasks/cpp-current-main-roadmap.md).
The AI implemented eligible single-producer named-predicate capture conditions,
including redirected calls, through the existing memory/kernel capture paths.
No native implementation, runtime API, checked fact or JSON schema changes.

## Bytes, status and truth

[DD88](../../notes/decisions/DD88-capture-condition.md) supplies the rule:
invoke the eligible producer once, bind each completed attempt's output,
and consume its condition result without reaching into operands or bodies.
A false result still publishes this attempt's bytes, including empty output;
it does not preserve an earlier successful value.

The emitter's `CapturedValue` now carries the rendered value/type and an
optional condition result. Ordinary words consume the value. Conditional
assignment consumes the separately retained truth rather than reconstructing
it from `last_status == 0`.

That distinction is observable: a predicate forwarding `readline _` can return
false at EOF while its numeric status is zero. Status values also retain their
full signed width: 257 and -257 are not process-exit bytes. The capture body
saves a `SourceStatus` before completion and restores numeric status afterward.
Actual truth survives both buffered and kernel-backed routes. Reading fd input
does not itself force kernel stdout transport; the retained output-acquisition
fact remains authoritative.

Generic redirected conditions carry truth outside descriptor callbacks.
Named calls use the existing canonical call preparation, including typed A-E
collection arguments, before evaluating/applying redirects. This follows DG's
arguments-first rule, not native's still-backlogged partial lifting.
Generic discarded/forwarded redirected commands remain outside this increment;
the existing specialized reader/exec paths retain their own handling.

Private entry, lexical input inheritance and separate loop/reader/return
contexts remain. Body, operand, setup and explicit terminal failures interrupt
the attempt without publishing its partial output. Completed global effects
are not rolled back. A condition is not permission to suppress those failures.
No typed-declaration, multi-statement, anonymous-status or value-only capture
condition is invented.

## Coupled until repair

Native lowering and the existing control-flow contract implement `until COND`
as `while ! COND`, including negation's numeric status projection. C++ had
inverted only its loop decision, leaving the producer's unnegated status
visible inside the body.

An independent before probe, not dependent on new capture admission, uses a
predicate that prints `attempted` and returns 23. Both programs exit zero;
native prints `attempted\nbody:0\n`, while the frozen C++ consumer produces
`attempted\nbody:23\n`. The emitter now shares `negate_condition` between
ordinary negation and until. No native loop code changes.

## Permanent evidence

Six source fixtures add ten execution routes:

| Fixture | Claim |
|---|---|
| `predicate-capture-values` | Once-only effects, true/false/empty output, NUL/CR/LF handling, full positive and negative status |
| `predicate-capture-flow` | While/until, logical continuations, negation, short circuiting and completed target publication |
| `predicate-capture-readers` | Forwarded EOF false with status zero, buffered versus redirected kernel output, until projection |
| `predicate-capture-contexts` | Lexical arguments/slots, nested captures, child-effect isolation, explicit wait and reader isolation |
| `predicate-capture-redirects` | Stable arguments, canonical collection slots, captured/external/plain redirected conditions, false and true results |
| `predicate-capture-publication` | Four interrupted routes plus completed false publication |

The interrupted routes require ERR status 31 and exact output:
`ERR:1:9:old` for body failure, `ERR:2:5:old` for operand failure,
`ERR:1:0:old` for failed setup, and `ERR:0:9:old` for explicit `fail 0`,
each followed by LF. The first three also require their specific single-line
diagnostic; `fail 0` requires none. Completed false instead publishes
`unpublished` with status 257 and proceeds normally.

The redirected argument fixture deliberately has separate native and C++
expectations: native observes `new` in the first argument after lifting the
later mutation; C++ retains `old`. Both retain the same slot/body effects and
redirected files. This is evidence for the open native ordering owner, not a
new target-language difference or normalized common-contract agreement.

All six final fixtures are producer-admitted and refused by the frozen old
consumer with `unsupported: general capture condition`, status 1 and no
generated stdout.

Six mechanisms were compiled in isolated consumer copies:

| Mutation | Permanent assertion that fails |
|---|---|
| Reconstruct captured truth from numeric zero | Reader EOF takes the true path |
| Narrow retained status to an unsigned byte | 257 becomes 1; -257 becomes 255 |
| OR redirected truth with numeric-zero status | Redirected EOF takes the true path |
| Clear the receiving scalar before evaluating its RHS | All four interrupted routes expose an empty target instead of `old` |
| Omit until's status projection | The loop body sees 23 instead of zero |
| Replace the redirect callback's result with false | A successful redirected external command takes the false path |

These are nine selected failed assertions, with successful translation and C++
compilation and unchanged expected process statuses, not build-failure
controls. Five previously built mutant consumers and patches were hash-checked
before reuse; the sixth was compiled separately. All mutated C++ outputs were
freshly emitted and compiled against the final corpus/runtime. Production
source and accepted product identities remained unchanged.

## Final platform cohort

The complete corpus is **108 sources, 140 generated C++ executions and
139 native comparisons**, with **200 consumer boundary groups**, four
actual-helper I/O cases and the unchanged 98 runtime groups. The target-specific
regex fixture retains its independent C++ oracle and native dialect refusal.

Initial full GCC, Clang and supported GNU ASan campaigns passed. Review then
added the successful redirected external condition: the existing generic
redirect cases had all selected false. A separate final 199-file freeze differs
only in that fixture and its harness expectation, not production code.
The full Linux campaigns, all six before refusals and all six mutation
mechanisms were exercised against those final bytes. Initial evidence remains.

Final GCC 9.4.0, Clang 20.1.2 and GNU ASan each generate and execute their own
corpus in distinct directories. ASan uses `g++ -B/usr/bin` with
`-fsanitize=address -fno-omit-frame-pointer`, without a special environment
override. Consumer formatting/strict Clippy and runtime/hand-written controls
are included in these `slice-test` campaigns.

Actual Apple runtime/helper preparation, target-engine admission, consumer
boundaries and unchanged generated C++ execution pass in
`rime:/private/tmp/sash-cpp-predicates-wVDD8W6B`.
Measured target: macOS 26.5.2, build 25F84, Darwin arm64,
Apple Clang 21.0.0 (`clang-2100.0.123.102`).
Provenance records all 199 source files, 2,225 corpus files and 1,044 products;
local and remote corpus bytes agree. A Linux-admitted regex corpus is not
substituted for actual Apple admission.

## Native preservation and remaining scope

The serialized ordinary gate predicts and passes
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13782 SKIPS=22`:
rows **8,418,424-8,432,205**, 7,020 native and 6,762 C,
13,760 passing and the same 22 C skips. Units remain 295/27/20.
The sweep takes 387 seconds; the complete command takes 393.052 seconds.
An independent comparison against rows 8,404,642-8,418,423 confirms all
13,782 ID/status pairs, including exact skip identities, are unchanged.
No native source/spec addition or retirement belongs to this increment.

The inventory and all three omission controls pass. Nine updated documents
have 371 valid local links, including one checked heading fragment; all 268
Rust citation occurrences (214 unique) resolve in the refreshed index.
The twelve-owner dependency graph remains acyclic. Both original checkouts'
heads, indexes, configurations and thirteen protected files remain unchanged,
as do the two reference heads and native history boundary 7,814,405.

The [capability manifest](../../sash-cpp/transpiler/README.md), inventory,
owners and current statuses distinguish this delivery from remaining file
slurps, anonymous status results and other unsupported subforms. Ordinary
checked slurps are next in the [process/reader owner](../tasks/cpp-process-reader-emission.md);
direct slurp conditions retain the native recoverable-file policy owner.
Selectors, signals and ERR attempts retain their separate delivery owners.

Evidence remains in the session's
`files/cpp-predicate-captures-after-651e5d64/`: frozen before/positive inputs
and consumer binaries, distinct final cohort, platform acceptance, compiled
controls, native gate and publication/preservation records. The three current
`sash-cpp` guide edits intentionally follow the accepted source freeze; all
non-documentation accepted input remains identical. This is an isolated
integration-branch delivery, not adoption onto protected native main.
