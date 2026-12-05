title: Arguments-first redirects and resolved exec targets
date: 2026-12-05

# Arguments-first redirects and resolved exec targets

This increment follows persistent descriptors at `7ff1d48b` in DG's
authorized [current-main roadmap](../tasks/cpp-current-main-roadmap.md).
DG directed: **"Apply the settled arguments-first rule consistently in C++;
backlog later"**. The AI implemented that rule across the admitted emitter
paths, lazy persistent targets, and the resolved exec-target handoff in JSON9.
The [process owner](../tasks/cpp-process-reader-emission.md) remains open for
general replacement and general/buffer captures.

## One ordering rule, not another timing table

Every admitted ordinary command, stage, function call and reader evaluates
and retains arguments before attached redirects. It then evaluates one target,
applies that redirect, and advances only on success. The body runs after setup.
Stages still evaluate in their child after pipeline plumbing; enclosing
redirects, capture routing and lexical reader ownership retain their scopes.

Native's partial implementation is not the C++ contract. JSON9 keeps the
schema-checked native stage timing/snapshot observations, but they no longer
direct emission. Removing all such observations or changing valid timing/masks
produces identical C++. No ordinary-command timing table was introduced.
The [native ordering owner](../../notes/tasks/q-stage-capture-redirect-order.md)
now includes the measured ordinary-command partial-lifting failures, not only
the historical standalone-capture/stage split.

Argument failures leave attached redirect files untouched. Once arguments
complete, a later target/setup failure preserves their effects and earlier
file effects, while skipping later targets and the body. Operand failures
remain outside setup handling; a condition on the command does not catch a
fatal arithmetic target.

## Lazy persistent targets preserve the transaction

The new `RedirectStep` contains a declared destination fd and an
`std::function<Redirect()>` evaluator. The lazy `try_redirect_permanently`
overload validates declarations/callbacks and snapshots every unique
destination before effects. It evaluates a callback outside the setup-error
catch, requires the returned redirect to use the declared fd, and applies it
before evaluating the next callback.

Callback exceptions propagate while descriptor state rolls back. Application
and redirect-validation failures return the existing setup error. Neither
case rolls back earlier truncation/writes. Only complete success publishes
all invoker snapshots and commits descriptor bindings; an empty list still
does not rebind. The eager initializer-list API remains available.

Generated fd-only exec uses these steps for admitted target expressions,
including arithmetic inside an index. Other expression limits remain:
general captures and slurps are not newly admitted. Setup projects to source
status 1 and still checks under `- exec`; this does not adopt the separately
pending file-recovery policy.

## Retain the actual replacement target

`SsaProgram::record_exec_target` records the resolved operand immediately after
`resolve_exec_target_arg`, with the current lowering source identity.
`native_lowering.exec_targets` exports node rows of `{source, path}`.
Equal repeated visits deduplicate, conflicting values assert, and missing
source identity is not fabricated. Fd-only exec has no target row.

Bare targets use the producer's PATH, including external `echo`; slash-containing
targets remain verbatim and are not universally absolute. Readable/bound source
metadata and authored target words stay intact. The consumer requires an
absolute, NUL-free retained path and does not resolve it again.

This extends the existing direct-job replacement to authored bare names.
Successful replacement preserves that child's PID. General foreground,
function/handler replacement and attached redirects on the bounded replacing
form still refuse. JSON9 closes a fact-handoff prerequisite, not those emitter
and lifecycle obligations.

## Independent source expectations and controls

Nine new sources extend the corpus from 66/69/68 sources/C++ executions/native
comparisons to **75/78/77**. Four native-only file-state overrides expose the
pending ordering repair:

| Fixture | C++ rule | Current native observation |
|---|---|---|
| `redirect-argument-order` | Preserve `argument.out` containing `keep` plus newline | Truncate it before argument failure |
| `redirect-partial-order` | Preserve the same contents | Truncate before the later argument overflow |
| `pipeline-redirect-before-arguments` | Do not create `early.err` or `early.out` | Create both empty files |
| `pipeline-redirect-builtin-arguments` | Do not create either file | Create both empty files |

The conditional and reader controls already preserve their files natively.
No blanket ordering skip or output normalization is added; existing bounded
collection-order normalization remains separate. Ordinary/reader argument
failures assert status 31, `ERR:2` plus newline, one arithmetic diagnostic,
and independent file state. The handled stage failures instead finish at
status 0 with `argument:2` and `done`, retaining their arithmetic diagnostic.

The final frozen-before C++ campaign uses the exact old public headers,
consumer and archive. It has **four explicit unsupported refusals, one
executed failure and four preservation passes**, not nine red executions.
The failure is the builtin-stage fixture's premature file creation.
All nine frozen native comparisons satisfy their explicit native expectations.
These nine `before-matched-*` reruns supersede preliminary rows that mixed old
products with final headers.

Nine independently compiled mutations fail logical assertions:

| Mutation | Discriminating result |
|---|---|
| Evaluate persistent targets eagerly | Wrong target ordering/channel observation |
| Catch callback operand exceptions as setup errors | Operand/setup distinction lost |
| Drop declared/returned destination matching | Malformed destination accepted |
| Apply stage redirects before arguments | External and builtin stage files created too early |
| Apply ordinary redirects before arguments | Ordinary/partial/conditional files truncated too early |
| Apply reader redirects before its source value | `reader.out` created before argument failure |
| Omit producer exec facts | Preparation assertion loses its two retained targets |
| Record exec facts before resolution | Preparation assertion sees the authored bare target |
| Lose producer source identity | Preparation assertion loses the source/fact join |

The three positive runtime/emitter/producer controls pass. Emitter mutations
retain the expected exit/stdout/diagnostic results: the file assertions are
what distinguish them. Mutating a function-stage arm is not a separately
executed function-stage witness. The first source-identity mutation draft
failed to compile; only the corrected, independently compiled failure counts.
All private source mutations are restored.

The source/execution inventory equality guard also rejects an omitted fixture.
Its first private control expected the wrong Python exception class; correcting
that control required no product change.

A reader draft using nonliteral but non-executing `${path:-reader.out}` reached
the known native SplitValue redirect invariant. Its
[existing owner](../../notes/tasks/bug-read-value-literal-redirect-ice.md)
now records that broader shape. The final reader fixture takes the already
working executing-target route, without claiming the native defect repaired.
Rejected drafts remain evidence, not accepted programs or extra coverage.

## Platform and native preservation

GCC and Clang admit separate corpora with their actual regex helper and pass
169 consumer boundary groups. The runtime/generated suites pass on both,
supported GNU ASan and actual Apple Clang/libc++: 92 runtime groups, fifteen
handwritten goldens, four helper I/O cases and 78 generated executions.
GNU ASan replays the GCC corpus; it is not another target-admission campaign.
The ordinary Linux fault target passes. The recorded full-UBSan low-fd host
limitation remains; no full UBSan, fresh coverage or ARM/QEMU run is claimed.

Apple uses macOS 26.5.2 arm64, Apple Clang 21/libc++, and its actual target
regex helper via a private forwarding wrapper. All 166 transferred source
paths were compared with the accepted positive freeze; the target corpus
manifest matches its local copy. Runtime/helper products, executables and
execution-file identities are recorded separately. No emitted-source edits,
target path aliases or external-command workarounds were used.

The first native quality chain stopped during units, before any spec rows:
two assertions used artifacts from the private producer-control source copy.
One retained that copy's manifest path for runtime discovery; another retained
its source-identity mutation. The controls had reused the integration Cargo
target serially, which was insufficient isolation.

The private driver now uses its own target directory. Cargo refused a package
clean because the integration target lacked a valid `CACHEDIR.TAG`; no directory
was deleted or retagged to bypass that safeguard. Touching the live compiler
source timestamp, without changing its bytes, forced ordinary rebuilding.
The restored product hashes match the accepted positive freeze. The failed
unit-only gate is retained separately; it is not a passing sweep or a newly
discovered live compiler defect.

The corrected ordinary gate passes
`NEW=0 FLIPS=0 RETIRED=0 TOTAL=13774 SKIPS=22` at rows
`8349538-8363311`, following `8335764-8349537`: 7,016 native and 6,758 C
checks, 13,752 passing and the same 22 C skips. Units are 295/27/20; the sweep
takes 387 seconds. There are no failures, flips, additions, retirements,
ghosts or plan mismatches; comparison controls pass and historical liveness
is 246. Independent comparison verifies every identity/status pair and the
exact skip set by row boundaries, never by the shared dirty-tree commit hash.

Evidence is in session `files/cpp-command-redirect-facts-after-7ff1d48b/`:
before/positive freezes, corrected control results, Linux/Apple provenance,
both native gate logs and preservation records. All 216 unchanged frozen paths
still match; the three frozen C++ documentation files change intentionally.
Protected original heads, index trees, configurations, thirteen products/files
and native history remain unchanged. Only the integration branch receives
this increment; main adoption and original-checkout cleanup remain separate.
