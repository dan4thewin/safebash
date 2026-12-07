title: "Trace augmentor: bounded investigation and unaccepted proposal"
date: 2026-12-07

# Trace augmentor investigation

DG requested an independent investigation alongside the transpiler track.
The AI read the setup handoff and bootstrap, the native and experiment
instructions/status, journal prologue, tracing owner and journal 056,
the single-use taint clarification, JSON9 reference and consumer manifest.
This checkout is `trace-augmentor-experiment` at `1650b7cd`; no other
checkout, parent session or additional agent was used.

**No tracing design is adopted by this entry.** There is no source printer,
new builtin, debug runtime or change to existing `--trace`. The proposal
below requires DG's decisions. The first implementation milestone remains
uninstrumented checked JSON9 to normalized sash, not the whole tracing task.
Combined status and C++ roadmap files remain with the parent.

## Bounded findings

- JSON9 retains source structure, readable names, checked lexical identities,
  scalar/element types, function results/signatures, collection-call mappings,
  global storage identities, capture classification and resolved commands.
  `docs/IR.md` is the current wire reference. Exported declaration categories
  such as `declare`/`readonly` and flags are not current source spellings:
  the printer must invert them to `str`, `int`, `const`, `array`, etc.
  The parser's actual mapping is `sash/src/parse/parser.rs:1222-1260`.
- Literal strings are decoded counted UTF-8 data, not source tokens.
  DD115 supplies an encoding for controls, NUL, quotes, backslashes and
  Unicode. Blind JSON quoting, shell-style backslash quoting or copying
  decoded text into a quoted token is not sufficient. Checked integer
  operands must not be reconstructed by treating every word as a string.
- Emit the retained resolved command, not `source_name`, to avoid another
  PATH selection. Command-bearing exec has its separate JSON9 retained
  target; it is not just the first authored argument. The initial proposed
  slice below refuses exec rather than claiming that bridge is implemented.
- `sash-cpp/transpiler/src/wire.rs:1-194` already demonstrates strict
  unique-key/exact-integer decoding, required nullable fields and explicit
  version recognition. It is crate-private. Its public `check_ir` runs the
  C++ translator, not a backend-neutral schema check
  (`transpiler/src/lib.rs:7-23`). Do not invoke that API as a normalizer's
  validator or copy its backend admission and semantic emission.
- Acquisitions and input visits are not an exported trace-site cleanliness
  schedule. Binding/call facts identify storage, but do not by themselves
  authorize a payload read at every write. No consumer taint analysis or
  single-use global/slot escape is justified by those tables.
- Portable signal planning remains unavailable. Native recompilation can
  rerun its own planner; the augmentor must not substitute a private plan,
  and current C++ signal refusal is not removed by this experiment.
- Existing DD32 tracing writes backend branch/loop labels through fd 2
  (`sash/src/codegen/entry.rs:484-532`). Its `SASH_TRACE` activation is
  separate (`sash-rt/src/lib.rs:1621-1651`). It is not the proposed private
  recorder or a suitable sink to reuse by changing its behavior.
- Foreground `sash_run` calls fork/exec/wait
  (`sash-rt/src/lib.rs:959-968`); pipeline code separately reaps and selects
  stage contributions (`sash/src/codegen/inst_handlers.rs:640-696`).
  Runtime fork, exec and wait entry points are at `lib.rs:698-766`.
  A hook only around `sash_run` would miss routes. Raw signal-death versus
  ordinary-exit evidence must be recorded before wait-status projection.
- Native private-fd allocation already skips the compiler-supplied source
  set (`sash-rt/src/lib.rs:149-157,222-252`). The observation channel needs
  independent ownership: existing diagnostic snapshots intentionally rebind
  after persistent exec redirects, whereas the proposed trace sink must not.
  Fatal entry runs through `terminal_dispatch` (`lib.rs:450-470`); emergency
  recording there cannot depend on allocating payloads.

## Real-CLI syntax feasibility probes

Three original sources and three hand-reconstructed counterparts were
exported, compiled and executed using this checkout's own `target/release/sash`
and companion runtime. The entire campaign held the handoff's shared gate
lock, with a 180-second outer timeout and individual command deadlines.
Neither Cargo products nor spec history were changed.

| Pair | Independent expectation and retained observations |
|---|---|
| Core | Integer function `twice 3`, explicit word-list loop, scalar declarations and `write`; exact output hex `783a360a793a360a6100620a27225cc3a9`, empty stderr, status 0. NUL, LF, apostrophe, quote, backslash and UTF-8 survive alternative DD115 escape spellings. |
| Captures | Named builtin-only buffer capture plus external `/usr/bin/printf` capture and legal adjacent scalar attest; exact stdout `buffered:kernel\n`, empty stderr, status 0. Classifications remain output/buffer-eligible true and false respectively. |
| Handlers | Completed scalar replacement, main `exit 7`, separate EXIT/ERR bodies moved to the end of normalized text; exact stdout `after\nexit:7\n`, empty stderr, status 7. |

For each pair the exported `program` structures are equal after removing
only `id` and `origin`; binding, function and type fact tables are equal
without filtering; acquisition classifications agree. Every export reports
all five validation fields enforced and signal planning unavailable.

Evidence remains local under `target/trace-investigation-20261207/`:
the six `.sb` inputs, emitted JSON, binaries, stdout/stderr and `results.json`.
These are ignored investigation artifacts, not a new test harness or accepted
fixtures. They are **hand-reconstructed syntax probes**, not output of an
implemented IR printer, a general equivalence proof, failed-attest evidence,
an ERR execution test or a tracing acceptance campaign.

## Batched proposal for DG

Everything in this section is an AI recommendation, not an accepted rule.

### First delivery and independent tool

Recommend a standalone Rust CLI `sash-trace-augment` under `sash-trace/`,
with its own Cargo workspace, taking JSON9 on stdin or from a file and
emitting normalized source only after complete admission/rendering.
Require both taint checks enforced. Never import the compiler crate,
splice original text, execute input, resolve PATH, or use C++ translation
as admission. A schema-only shared library is an alternative to an
independent wire decoder, but extracting the parent-owned consumer wire
modules needs coordination before any edits; do not silently do that here.
Python would reduce bootstrap cost, at the price of manually enforcing
more of the typed wire contract.

Proposed first slice: scalar string/int declarations and ordinary scalar
assignment; counted literals, interpolation and scalar/positional reads;
side-effect-free arithmetic; named fixed-scalar-argument functions with
void/status/int results and compatible explicit returns; `echo`, `write`,
no-op, resolved absolute external commands; simple conditions, if/else,
while and explicit word-list for; single-command stdout/value captures
and standalone scalar test attests; ordinary exit/fail and separate handlers.
This is a proposed acceptance scope, not support established by three probes.
Status forwarding, loop edges and omitted-versus-empty handlers require
their own positive/negative cases before inclusion.

Initially refuse collections/slots and their writes, indexed mutations,
compound arithmetic writes, redirects, pipelines/readers/jobs/wait latches,
exec/cd, regex operations, ERR attempts, signal operations/relevance,
unsupported operators and general/nested capture bodies. Refuse them
throughout unused functions, handlers and lazy operands too. This scope is
smaller than the C++ manifest and is not a permanent cap on the tracing task.
The alternative is a broader first printer delivery with more acceptance
work before any recorder experiment.

Acceptance should combine independent expected output/status/file state,
structural and checked-fact correspondence with explicit origin/ID mapping,
and normalization idempotence. Include malformed/unknown/missing/bypassed
input, unsupported forms hidden in unused bodies, and deliberate broken
quoting/dropped-node/wrong-target controls. Equality of two compilations alone
is insufficient; exact JSON byte equality is not promised across normalization.

### Later observation contract

Recommend an experimental resultless `observe EVENT_ID [VALUE]` builtin:
literal event metadata and an already-evaluated scalar binding read first,
not arbitrary expressions, captures, status getters or reevaluated indexes.
Statement-only; reject condition/discard uses. The compiler must keep
payload reads checked while making the observation itself neutral to
results/latches, adjacency, capture purity/writer counting and signal windows.
Its lowered counted ABI should distinguish event metadata, i64 and string
payloads, not render application strings through argv or printf.

Require explicit compile-time opt-in plus a compatible debug runtime;
otherwise instrumented uses refuse rather than silently disappear. The
new builtin's namespace reservation is itself a language choice for DG.
Keep ordinary non-instrumented builds free of new data logging. A defined
disabled builtin is the alternative, but could silently run the wrong
artifact and needs checked-payload semantics even when disabled.

Recommend native Linux on this x86_64 host as the first recording backend,
using a feature variant of the shared Rust runtime rather than another
execution engine. C emission can be the next independently verified adapter
to that runtime. C++ recording, Darwin and cross-architecture campaigns are
not implied. Native+C together provides an earlier differential oracle but
widens the initial compiler changes. No change to DD32 or existing `--trace`.

Recommend a dedicated caller-supplied, preopened local regular-file sink,
opened for append, copied to an unreserved private CLOEXEC fd at startup.
The supplied descriptor's ownership/collision contract must be explicit;
do not steal a source-reserved fd. Do not follow later application fd-2
rebinding. An explicit path is easier to launch but gives the runtime file
creation/path policy; a pipe allows live collection but adds backpressure,
SIGPIPE and record-atomicity obligations.

Recommend direct counted-byte emission with bounded scratch and
self-identifying chunk frames for long values, process identity plus
per-process sequence/part offsets, and detection of incomplete frames/events.
Preserve full payloads while the sink works; no inherited queue, global
cross-process order claim, invented completion or silent truncation.
Storage growth and blocking latency are real costs. Buffering reduces
syscalls but adds fork replay, exec/shutdown drains and snapshot ownership;
bounded truncation is an alternative only with explicit length/loss fields.
Frame details remain a reversible implementation choice subject to controls.

Recommend invalid/missing configured sink refusal before main when recording
is requested. After startup, recorder I/O failure should disable recording
in that process without changing application status or entering application
ERR. Report loss through a still-available independent channel where possible;
after total sink failure a final loss record cannot be guaranteed. The reader
must identify incomplete evidence rather than claim a complete trace.
Fail-stop recording is more auditable but intentionally changes application
behavior; silently best-effort startup would conceal misconfiguration.

Use an artifact-keyed sidecar mapping original document/node/origin to
normalized ranges and event IDs. Recompilation gives fresh node IDs; do not
pretend they retain original identity. Runtime records need explicit site
context at execution boundaries: a prior source breadcrumb alone can
misattribute nested operand calls, pipeline stages or inlined functions.
If source-preserving recompilation cannot carry that context honestly,
coordinate the required frontend/IR change before broadening the slice.

Recommend scalar-global store observation first, with explicit refusal of
unsupported write shapes rather than a whole-language claim. Record a
tainted acquisition's pending/withheld metadata without reading its payload;
observe its current value only after legal successful attestation.
Clean failed-path replacement is its own completed store, not evidence that
the original value was observed. Early termination leaves pending observation
unresolved; emergency records remain allocation-free.

For collection cells and helper/slot writes, DG must choose whole-binding
snapshots at legal boundaries versus exact-store observation with retained
evaluated target/value support. Snapshots avoid reevaluating indexes but
can be large and cannot impersonate individual intermediate writes.
Exact-store support has a larger compiler contract. Source temporaries,
repeated index evaluation and a consumer taint checker are not substitutes.
No data read may rely on the backlogged single-use named-storage escape.

Record fork/launch, exec attempts/failures and actual reaps separately from
source traversal. Successful source exec has no returning completion event;
absence of an exec-failure record alone is not proof of success. Unstarted
stages have no status, unreaped jobs may remain unknown, and concurrent
processes have no invented total order. No wrapper or wait is introduced.

## Next boundary

Present this batch to DG before implementing its consequential choices.
The normalizer milestone can proceed independently of the parent's portable
signal-plan work once its interface and admitted slice are selected.
No full gate, fault campaign, coverage, QEMU or remote campaign is claimed
by this investigation. Implementation acceptance retains the shared lock,
real CLI, negative/reversion controls and ordinary gates.
