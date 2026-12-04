title: Target regex admission and generated semantics
date: 2026-12-04

# Target regex admission and generated semantics

DG directed the roadmap to continue in dependency order. This milestone
extends the first generated slice with regex while retaining the isolated
`cpp-current-main-integration` worktree. Its starting commit is `4345354c`;
native main, the original experiment and detached references are not adopted
or rewritten.

## The selected boundary

DG rejected a producer/consumer trust protocol or a ledger of deferred checks.
The transpiler should mechanically convert checked source structure, not
repeat the compiler's binding, taint or all-reaching-path reasoning.
Literal syntax belongs to the selected C++ implementation; shared language,
immutability and successful same-value `r?` proof stay in the frontend.

The investigation also exposed automatic certification of literal function
arguments: an unguarded parameter use admitted `'^a'` but rejected `'['`,
whereas a locally guarded use admitted both. DG selected actual `r?` proof
for parameter patterns regardless of literal caller bytes, and then directed:

> add the change to the backlog, proceed with the transpiler as though it were implemented

The [native owner](../../notes/tasks/regex-literal-argument-validation.md)
therefore remains open. Ordinary native/C and default IR export retain their
old admission; the C++ export route already applies the stricter rule.
Genuine caller-side proof for an unchanged immutable value still propagates.
Malformed `r?` candidates and print-only strings remain data, not static
pattern uses. This does not require redundant checks in every callee.

The AI chose an IR-only `--skip-regex-validation` switch and a small validator
executable built by the selected C++ toolchain. Neither choice introduces
a target-profile protocol, new regex grammar or private consumer proof pass.
[DD16](../decisions/DD16-current-main-and-structured-json-ir.md) records the
boundary; [DD132](../../notes/decisions/DD132-validated-regex-immutable-scratch.md)
records the intended parameter rule and its ordinary-native implementation gap.

## Producer and wire

`regex_validate::Syntax` distinguishes native Plan9 syntax from explicitly
consumer-deferred syntax. Structural validation and the shared regex prover
receive the same mode. Direct literal syntax checks defer in Consumer mode;
forced-pattern reads, mutable/unproved values, reaching paths, fresh instances,
replacement syntax and taint checks do not. Synthetic immutable argument
arrays no longer gain certificates from literal bytes in that mode.

`--skip-regex-validation` requires `--emit-ir` without `--emit-c` or
`--manifest`. It is not a native compilation bypass. JSON7 removes
`qualifications.regex_dialect` and `capabilities.target_regex_proofs`;
it does not replace them with certificates. Existing taint-bypass provenance,
the consumer's bypass refusal and unavailable signal planning remain.
One prepared payload still supplies standalone and embedded artifacts.

Ten new dual-mode CLI assertions, `irregex.1-.10`, cover flag restrictions,
all eight static pattern positions, argument proof, guarded malformed data,
print-only data, explicit proof forwarding, wrong-path/composed/mutable
refusals, trust-read refusal, independent taint and replacement validation.
All ten fail against the frozen before compiler in both modes. Its additional
`jir.9`/`jir.10` failures are exactly the JSON6-versus7 artifact assertion,
not unrelated native regressions.

Two independently compiled reversions pin the mechanisms: restoring native
syntax validation fails only `irregex.2`; restoring implicit literal-argument
certification fails only `irregex.3`, in each complete 123-check CLI mode run.
Both are restored and rebuilt; the positive compiler/runtime/source/lock
identities match afterward.

## Actual selected-engine validation

`sash-regex-check` reads one counted pattern from stdin and uses the same
runtime ECMAScript construction as the generated executable. Empty stderr
and status 0 mean valid; status 1 with a diagnostic means malformed;
other outcomes are infrastructure failure. The consumer deduplicates exact
decoded literal bytes, invokes the executable directly, waits/reaps it and
requires complete input delivery for every exit status. Missing helpers,
early input closure, noisy success and malformed failure replies cannot
become successful admission.

`sash-to-cpp [--regex-validator PROGRAM] [--check] FILE` selects that helper;
the default name is `sash-regex-check` on PATH. An executable wrapper can
reach another host's actual library without shell interpretation of the
option itself. The build always supplies its local helper without replacing
an explicit target selection. Translation, including `--check`, completes
before publishing any C++.

A genuine helper bug appeared during I/O controls: the initial iostream
input path treated EBADF as empty valid input. Counted `fread` followed by
`feof`/`ferror` checks now reports unreadable stdin. Before/after syscall
traces retain that distinction. Four permanent controls exercise empty input,
`[`, 4096 `a` bytes followed by `[`, and write-only `/dev/null` as stdin.
The last must fail as input infrastructure, never validate fabricated data.

## Runtime and generated behavior

Runtime `is_regex` returns quiet false only for invalid pattern data.
Allocation and engine resource errors propagate, including `error_space`,
`error_complexity` and `error_stack`. Counted subjects retain interior NUL;
literal NUL in a pattern is explicitly invalid, while the engine's textual
`\x00` spelling remains available. No cache or linear-time bound is claimed.

`RegexText { text, matched }` and `match_result`/`sub_result`/`gsub_result`
separate result bytes from truth. Empty successful output is true; a missed
substitution returns the original subject and false. Existing string-only
library APIs remain available. Standard iteration retains original anchors
and boundaries, final empty matches and the nonempty retry after an empty
match; the old native suffix-anchor bug is not a target-difference claim.

The generated consumer now handles `r?`, `=~`, scalar regex values, regex
fills, const/scratch construction and `==`/`=~` dispatch. Dispatch retains
its subject once and short-circuits both later arms and alternatives within
an arm. Private capture batches append only after successful construction;
normal misses do not clear ordinary targets. Scratch expires the preceding
instance before each new construction.

The generated `source_replacement` adapter translates evaluated bytes:
literal dollars become `$$`, `\0` becomes `$&`, and `\1` through `\9` become
`$01` through `$09`. Thus `\10` is group 1 plus literal zero, not group 10.
Escaped, unknown and trailing backslashes, NUL and non-ASCII bytes retain
their source meaning. The runtime's generic APIs still use standard C++
replacement notation. Source evaluation, template adaptation and C++ literal
escaping remain separate.

## Acceptance and negative controls

The extended corpus has nineteen sources and 22 generated executions.
Twenty-one common-contract executions also run through the native compiler;
`regex-target.sb` has independent target-specific C++ expectations.
`regex.sb` and `regex-templates.sb` pin proof/use, text/verdict, publication,
both dispatch laziness dimensions and computed templates.

Accepted Linux commands, from `sash-cpp/`:

```sh
timeout 600 mk -p 1 CXX=g++ BUILD=build/gcc slice-test
timeout 600 mk -p 1 CXX=clang++ BUILD=build/clang test
timeout 600 mk -p 1 'CXX=g++ -B/usr/bin' BUILD=build/asan \
  'SANITIZE=-fsanitize=address -fno-omit-frame-pointer' test generated-test
timeout 600 mk -p 1 CXX=g++ BUILD=build/gcc fault-test
```

Separate Clang-helper generation and Clang replay also pass, using
`build/generated-clang`; it is not merely replay of GCC-admitted literals.
GCC and Clang pass 74 runtime groups, fifteen handwritten goldens,
four actual-helper I/O cases, 93 consumer boundary groups and the generated
corpus. GNU ASan passes the runtime and GCC-corpus replay; no new blanket
UBSan result is claimed.

Actual Apple acceptance uses macOS 26.5.2 (build 25F84), Apple Clang
21.0.0 (`clang-2100.0.123.102`), arm64 target `apple-darwin25.5.0`.
The runtime and local helper pass 74 groups and four I/O controls.
An SSH executable wrapper selects that actual helper for separate
`build/generated-apple` admission: 21 native comparisons and 93 boundary
groups pass. The target-approved frozen corpus then executes all 22 cases
on the Mac. The local wrapper hash is not the remote engine identity:

```text
92d3f4185252c2018a43a133d192e18493e33e1719a422af768eccd82bba8751  Apple helper
2dca6689dfa6809bea2d75e6ac49345a9752483776c3dc8d2c9fcdc98570fbc3  Apple archive
```

Ten separately compiled private C++ controls are rejected by independent
assertions:

| Mutation | Observed failure |
|---|---|
| Validate different literal bytes | Eleven malformed literal cases admit |
| Derive truth from text | Empty success and missed substitution give wrong answers |
| Skip evaluated-template translation | Groups, dollars, backslashes and sugar produce wrong bytes |
| Replace instead of append | Existing destination contents disappear |
| Omit scratch reset | A repeated construction retains the old instance |
| Run later matched arms | Extra arm output appears |
| Evaluate later pattern alternatives | Unreached division runs, status 2 |
| Abort on invalid `r?` | Malformed data aborts instead of taking false |
| Treat allocation failure as invalid | Runtime allocation-propagation assertion fails |
| Treat engine resource failure as invalid | Runtime resource-propagation assertion fails |

Wrong-output controls can exit zero; the harness still rejects them.
The first private resource-control invocation omitted the required helper
argument, so the runtime harness ran its default suite and failed for an
unrelated exec. That result was not accepted. The corrected driver uses
`runtime-tests --regex HELPER` and a guarded resume retaining the eight
completed controls. All ten finish; private sources are restored and
production source is unchanged. Restored private and production consumers
both hash to `71f966c4e38c83e3361691660f0eab505c486d3394f9fc88361649e044fb8b70`.

## Ordinary gate and handoff

```sh
timeout 900 env NEW=20 FLIPS=0 RETIRED=0 TOTAL=13774 SKIPS=22 mk -p 1 gate
```

The ordinary gate passes with 293/27/20 Rust units and a 391-second sweep:
rows `8211798-8225571`, exactly 13,774 distinct checks, 7,016 native and
6,758 C. There are 13,752 passes, 22 existing skips and no failures.
Exactly twenty first-ever mode IDs are `irregex.1-.10`; all preceding
statuses are retained, with no flips, retirements, ghosts or plan mismatches.
The independent comparison controls pass; historical liveness is 246.
Formatting, strict compiler Clippy, totality and all 27 touched-function
complexity checks pass without bypass.

The inventory and all three omission controls pass. Final record checks cover
18 changed Markdown documents, 431 local links, six heading links, 251 Rust
citations (197 unique) and twelve acyclic delivery owners. The manual renders
without warnings, and the documented build/check/translate/execute route
produces the independently expected bytes and status. Its first private
comparison mistakenly used the older whole-command log, including mk output,
against program-only stdout; correcting that comparison required no product
or documentation change.

The [regex owner](../tasks/cpp-regex-target-alignment.md) closes.
Its conditional `rglob` clause moves alongside `glob` to the existing
[common-selector runtime owner](../tasks/cpp-transpiler-runtime-before-ir.md#remaining-directory-selectors).
The AI chose that staging because both need the same enumeration/publication
path and the remaining-runtime task already depends on regex. No extra walker
or dependency cycle is introduced; both selectors still refuse today.
The inventory retains every canonical operation under an explicit C++ delivery
owner. Its initial native-backlog entry used a native path in that C++ owner
field; the checker refused it. The correction retains the native task as
evidence and names this regex delivery as the C++ boundary owner.

Process/reader generation is next under the existing authorization.
Signals, ERR attempts and remaining source families keep their later owners.
Ordinary-native argument certification, tracing experiments, main adoption
and fresh coverage remain separate.

Machine-local evidence is in the session's `files/cpp-regex-20261204/`:
the producer and C++ control completion manifests, frozen before/positive
artifacts, validator read-fault traces, GCC/Clang/ASan/fault and Apple logs,
target-helper identities, native gate log and publication records.
