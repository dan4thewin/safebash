title: First generated C++ slice
date: 2026-12-02

# First generated C++ slice

The checked JSON producer now has a real independent consumer. Source goes
through the ordinary `sash` CLI, JSON version 6, `sash-to-cpp`, a C++17 compiler
and the separate C++ runtime to an executing program. The same frozen
generated corpus passes on Linux GCC, Clang, GNU ASan and real arm64 Apple
Clang/libc++. This is the representative signal-free slice, not whole-language
completion.

DG selected current native contracts with named target differences, readable
JSON, an independent Rust consumer and this bounded slice in
[DD16](../decisions/DD16-current-main-and-structured-json-ir.md). DG authorized
the linked integration workspace and then implementation of the roadmap.
The AI implemented the consumer, runtime outcome projection, generated
harness, controls and record reconciliation. No main adoption, new target
policy or broader capture/regex/signal design is selected here.

The producer is published as `fda4f090`; this journal belongs to the subsequent
consumer/runtime commit on `cpp-current-main-integration`. The native main
checkout, original experiment checkout and detached reference worktrees
remain separate. Their preserved identities are checked at publication.

## Independent boundary and real emission

[`sash-cpp/transpiler/`](../../sash-cpp/transpiler/README.md) is a separate
Rust workspace with a committed lockfile and ordinary `serde`/`serde_json`
decoding. It imports neither the compiler AST/crate nor `libsash_rt.a`.
The CLI accepts one JSON file or stdin, with `--check` performing the same
translation without publishing C++. Translation completes in memory before
stdout delivery; unsupported input cannot publish a partial translation.
Quiet EPIPE, other reported output failures and deliberately closed stdout
follow the existing CLI policy.

Strict decoding rejects unknown fields/tags, duplicate keys, missing required
nullable fields and inexact/out-of-range integers. Consistency checks join
source IDs, origins, bindings/owners, checked scalar/collection types,
function/slot signatures, operation targets, operand interpretations,
result/check/capture observations, private entries and canonical source FDs.
Unknown collection signatures are not known-zero signatures. Arithmetic word
carriers retain their source IDs rather than losing their fact joins.

The consumer requires enforced source and SSA taint. Provenance describes
the producer run; it does not authenticate an edited document. These checks
are wire consistency and supported-operation admission, not a second source
taint checker. The consumer scans nested bodies and operands before rendering,
and distinguishes malformed IR from well-formed unsupported operations.
Available source origins appear in operation refusals without inventing exact
locations for coarse/generated nodes.

Emission produces readable real C++ functions, collision-safe names, static
global backing, fresh private locals, owned scalar arguments and typed
collection references. It does not interpret SSA through a program-counter
switch. Ordered temporaries preserve reached operand evaluation; lazy
branches remain lazy. Checked arithmetic avoids inheriting C++ signed
overflow/shift behavior. Return kinds remain void, status or integer; constant
results are legal.

The [capability manifest](../../sash-cpp/transpiler/README.md) is the exact
admission boundary. Important bounds include:

- Ordinary scalar/set and literal collection replacement; staged batches
  publish only after completion. Append fillers and scratch source forms
  remain refused despite their existing runtime primitives.
- Branches, while/until, C-for and string word-list loops; lexical innermost
  break/continue, with continue reaching C-for update. Map-key loops use
  sorted entry snapshots and live body lookups, not runtime live ranges.
- Exact string tests and standalone scalar test attests; caught/converting
  attests, file/shape tests and regex remain refused.
- Integer function captures and sole external stdout captures only in direct
  scalar binding RHSs. General, redirected and buffer-eligible stdout captures
  refuse; none is silently converted into a kernel capture.
- Direct `arg INDEX LITERAL_DEFAULT`, `argc`, `status`, `len COLLECTION` and
  `strlen STRING` values. Bare argument/environment presence, environment
  defaults, arithmetic calls and string conversions are not supplied.
- Temporary ordered redirects, external calls, real global EXIT/ERR
  callbacks, explicit exit/fail and compatible return forwarding. Actual
  pipelines/jobs/readers/wait, self-tail calls, signal relevance and ERR
  attempts remain refused. A singleton negation carrier is not a pipeline
  implementation.

The inventory now records delivered subforms in thirty required families,
not automatic support for every token in those families. It continues to
account for all 57 families, 192 canonical source tokens, fourteen fact
categories and twelve positions. The broader runtime and language owners
remain open.

## One outcome selection

`outcome_status(ProcessResult)` and `outcome_status(PipelineResult)` share
selection with runtime checking. First pipeline setup error wins; empty or
unexplained unstarted inventories cannot mean success; otherwise the first
stage setup error wins, then the rightmost failed stage, then success.
Exit status stays an exit status, a signal projects to `128 + signal`,
setup failure to 2, and success to zero. Fatal fork failure still does not
become a recoverable returned setup result.

Generated external capture drains before waiting, retains output separately
from the outcome, and checks an unhandled result before publishing its target.
Handled failure exposes this attempt's bytes/status; trailing newlines are
trimmed without losing interior NUL. The existing pre-fork argv preparation,
no-allocation/no-parent-unwind child discipline and driver-owned source-FD
reservation lifetime remain.

## Repeatable acceptance

The new `slice-test` target checks consumer formatting/strict Clippy, generates
the corpus through the real producer, exercises consumer boundary controls,
runs existing runtime/golden tests and compiles/runs generated C++.
`generated-test` replays the frozen corpus without regenerating it.
Runtime-only `build`/`test` still need neither Rust nor IR.

Generation marks the manifest incomplete first. It copies each actual source,
requires JSON 6 with enforced source/SSA taint, invokes consumer check and
stdin translation, compiles the matching native program with an explicit
runtime archive, and asserts independent native expectations. Only then is
the complete manifest published. Replay checks source, generated input,
harness and runtime identities before strict-warning compilation and
independent execution assertions. Generated C++ is never hand-edited.

Sixteen source fixtures give nineteen executions:
`functions`, `control`, `collections`, `exact`, `captures`, `publication`,
`terminal` (four cases), `absent-handlers`, `empty-handlers`, `descriptors`,
`inputs`, `operations`, `redirects`, `tail-write`, `tail-capture`, `tail-void`.
Native collection-order chunks alone are normalized; C++ asserts its own
specified sorted output. NUL-containing output is checked as bytes, not in
shell variables.

Distinguishing assertions include fresh second-call state, all four typed
collection slot kinds and forwarding, a continue/update total of 8 with index
5, snapshot traversal through map mutation, empty versus absent cells,
captures containing `A\0B` and failure-7 `F\0G`, retained old targets after
failed capture, full handler entry status 256, fail zero, and actual redirect
file contents. The publication case exits 17 and checks old target/completed
writes; the descriptor case exits 31 with Bad file descriptor.

The accepted Linux commands, from `sash-cpp/`, were:

```sh
timeout 600 mk -p 1 CXX=g++ BUILD=build/gcc slice-test
timeout 600 mk -p 1 CXX=clang++ BUILD=build/clang test generated-test
timeout 600 mk -p 1 'CXX=g++ -B/usr/bin' BUILD=build/asan \
  'SANITIZE=-fsanitize=address -fno-omit-frame-pointer' test generated-test
timeout 600 mk -p 1 CXX=g++ BUILD=build/gcc fault-test
```

GCC is Ubuntu `9.4.0-1ubuntu1~20.04.2`; Clang is Homebrew 20.1.2.
GNU ASan needs `-B/usr/bin` here to avoid the Homebrew linker/system sanitizer
mismatch. The Linux report identifies kernel `5.15.0-1089-azure` on x86_64.
Earlier focused all-category lifecycle/collection UBSan results remain in
journals 027-029; no fresh full UBSan pass is claimed. Its existing zero-fd
fixture/tooling conflict is not hidden by the ASan result.

The same frozen corpus, with no Rust installation or regeneration, was carried
to `rime:/tmp/sash-cpp-slice-G7mYtMPr` and run with:

```sh
timeout 600 mk -p 1 CXX=clang++ BUILD=build/apple test generated-test
```

Apple Clang is 21.0.0 (`clang-2100.0.123.102`), targeting
`arm64-apple-darwin25.5.0`; the recorded host platform is macOS
26.5.2 arm64. All four compiler/sanitizer/host paths pass 74 runtime groups,
fifteen handwritten goldens and nineteen generated executions. The Linux
fault target also passes. The returned Apple manifest is byte-identical to
the final Linux manifest, SHA256:

```text
4ab0ef0d60441e432c54934bba5b97457e42439a100b506f0b8342f0673c6633
```

## Refusal and semantic controls

Seventy-two boundary-control groups cover malformed/unknown/future input,
missing or contradictory facts, duplicate/dangling identities, exact data,
validation bypass and unsupported operations in nested positions.
The initial test inventory is not evidence that every recognized operation
is supported: actual renderer limits are documented separately.

Eleven separately compiled semantic reversions fail the real generated
harness's independent assertions:

| Reversion | Distinguishing failure |
|---|---|
| Wrong bytes | `functions` emits an extra `wrong` line |
| Wrong status | `functions` returns 1 instead of 0 |
| Continue without update | `control` exceeds the execution timeout |
| Persistent private state | The second call retains `<kept>` instead of `<>` |
| Copied collection slots | Caller collections miss the required updates |
| Live key traversal | Newly inserted `c` and replacement `z` are visited |
| Dropped capture status | Failure takes the wrong capture branch |
| Premature target publication | `publication` exits 99 rather than 17 |
| Missing source-FD reservations | `descriptors` reports Invalid argument instead of Bad file descriptor, still status 31 |
| Old exit routing | `terminal` exits 94 rather than 19 |
| Invented successful outcome | `captures` takes the wrong branch and the runtime rightmost-failure assertion fails |

The descriptor control does **not** demonstrate private-FD reuse, entry into
the function body or status 32. Its actual failure is the diagnostic above.
The projection control keeps its bound operand used so strict compiler
warnings do not substitute for the behavioral failure.

The private control driver copies/builds/mutates/restores the consumer,
first matches the positive generated C++ byte-for-byte, and uses the
repository harness rather than a replacement acceptance model. Every private
mutation is restored; the production source is unchanged. Restored private
and production consumers have SHA256:

```text
b9e9fd168544e46f3c88b3f70ee303faea606efe451c3b728ce3820e302ad3c9
```

The first Clang run found a real emitter bug: negating a rendered comparison
without parentheses changed C++ precedence and failed strict warnings.
Both emission sites now generate `!({left})` / `!({condition})`.
The final corpus, all four accepted platform runs and the final semantic
campaign use that repair. The earlier failed Clang log and pre-repair corpus
remain historical evidence, not part of the accepted manifest.

## Native preservation and handoff

From the integration root:

```sh
timeout 900 env NEW=0 FLIPS=0 RETIRED=0 TOTAL=13754 SKIPS=22 mk -p 1 gate
```

The ordinary gate passes with 293/27/20 Rust units and a 381-second sweep:
rows `8198044-8211797`, exactly 13,754 distinct checks, 7,006 native and 6,748 C;
13,732 passing, 22 existing skips and zero failures. New IDs, flips,
retirements, ghosts and plan mismatches are all zero. Static source checks
and independent comparison controls pass; historical liveness is 246.
The managed native status block comes from this sweep.

Machine-local evidence is retained under the session's
`files/cpp-generated-slice-20261202/`: final GCC/Clang/ASan/fault/native logs,
the Apple input/acceptance archives, and
`semantic-controls-final/completion.json`. The normal build tree retains the
frozen manifest, native executions, boundary results and each Linux platform's
acceptance report. These records distinguish final acceptance from the older
pre-Clang and semantic-control campaigns.

The [first-slice owner](../tasks/cpp-first-generated-slice.md) and
[bounded runtime owner](../tasks/cpp-current-main-runtime-alignment.md) close.
The [coordinator](../tasks/cpp-current-main-roadmap.md), full runtime,
regex/proofs, process/readers, shared signal plan, ERR attempts and remaining
language support stay open with explicit refusal at the consumer boundary.
No fresh coverage or additional ARM/QEMU campaign was part of this milestone.
