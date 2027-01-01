# In-tree C++ runtime and transpiler

This project is independent of the Rust compiler and its existing C backend.
Code lives here; journal, tasks, decisions, and status share `../notes/`.
Historical C++ journals retain their suffixes under `724.`, trace journals use
`724.102`–`724.107`, and the former experiment decisions are DD140.01–DD140.16.
Journal 724 records the completed main/IR10 adoption acceptance. Do not treat
old branch-local measurements as a fresh gate or whole-language completion.

Translate parsed source into recognizable C++ functions/control flow, with
most operational behavior in libraries/runtime. The consumer receives legal IR
representing a valid program; an upstream producer may use the native pipeline
to generate, validate and vouchsafe it. A native-free source-to-IR path is not
required. Reuse supplied checked identities/types; do not replay native SSA or
poll plans or duplicate source-language checking in the consumer. Existing
wire/capability checks and target-specific regex validation remain.
DD#140.16's December 9 clarification supersedes
`../notes/tasks/cpp-backend-independent-frontend.md`; do not resume that
frontend redesign as a transpiler prerequisite.

Generated C++ is also the human-comprehensible oracle. Review actual default
translations against `examples/*.cpp`, not only their execution results.
Reusable source adapters belong in `include/sash/source.hpp`, separate from
the public host-library API; do not copy their definitions into generated
files. The readability rehabilitation owner is
`../notes/tasks/cpp-readable-oracle-output.md`.

The emitter's `Names` allocator maps canonical identities within checked
lexical scopes; never recover identity from a C++ spelling. Keep fixed
emitter/support identifiers in `emit/names.rs::GENERATED`, and allocate
dynamic temporaries, traversal elements and reader names through `Names`.
Source calls stay qualified inside the generated-program namespace to exclude
C++ argument-dependent lookup. Source-identifier `#undef`s follow the support
include; do not undefine generator-owned macros such as `INT64_C`.

Expression emission uses `emit/values.rs::Value` to distinguish retained values,
delayed reads and ordered evaluations. Keep ordinary composition direct; use
the shared sequencing helpers before later effects can invalidate a read or
overtake a checked failure. Reached discarded ordered values, including
arithmetic and reads, must still execute.

Control rendering uses checked scalar signatures and retained lexical jump
destinations. Direct break/continue requires a matching actual C++ scope;
callback transfers resume only after reader cleanup and producer checks.
Preserve C-for update-on-continue and keep full numeric status distinct from
condition truth. Do not allocate transfer state in bodies that do not need it.

Develop producer and consumer together in a linked integration worktree owned
by the native repository, not by copying native edits into the old experiment
clone. The compiler stays under `../sash/`; the consumer still crosses only
the serialized IR boundary. Keep each worktree's index, locks, spec history,
compiler/runtime outputs, and C++ build directories independent. Serialize
spec sweeps across worktrees. Retain the old clone and refs until their
removal is explicitly authorized.

Private mutation/checkouts also need their own Cargo `--target-dir`, even
when builds are serialized. Sharing the live target can reuse test artifacts
from another source tree, including its embedded manifest path or mutation.
Restore and verify ordinary product identities before the native gate.

Use C++17, `std::map`, ECMAScript `std::regex`, and Linux memfd capture.
Darwin uses private mkstemp files unlinked before the in-process body;
shared-memory fds cannot service that byte-write contract. Linux has no
temporary-file fallback.
DG makes consequential design decisions; see `../notes/decisions/DD140.*`.
DD#140.16 now governs current-main alignment and the first generated slice.
The coordinator is `../notes/tasks/cpp-current-main-roadmap.md`;
the old runtime-task slug remains the whole-library completion owner.
The consumer is an independent Rust CLI in `transpiler/`, reading canonical
JSON and emitting C++17 without importing compiler internals. The integration
producer implements JSON version 15, documented in `../docs/IR.md`.
`transpiler/README.md` is the exact delivered capability manifest, not a
whole-language claim. Handler presence comes from the source program and global
storage from checked bindings/types, not native handler-input observations.
JSON15 still requires that array and validates supplied rows; empty native
evidence does not waive required ERR imports or taint provenance.
Bounded runtime alignment, the first generated slice,
regex, marked/redirected generated pipelines, parent readers, jobs/latches,
close, lazy persistent targets, general process replacement and kernel-backed
or compiler-managed buffer captures in admitted word positions, eligible
named-predicate capture conditions, ordinary checked file slurps and generic
redirected discard/compatible forwarding are delivered. Named status forwarding
also covers admitted tests, arithmetic predicates, negation, lazy lists and
capture conditions through the shared condition emitter.
DD139 permits only one producer per capture. A parent-reader pipeline can run
inside a captured named function; read/readline stages and reader loops are
not legal directly inside the capture's own producer. Do not send a function's
parent reader through child-only stage emission.
Captured bytes, full signed status and Boolean truth remain distinct,
including false-with-zero reader EOF. Slurps read in-process, preserve counted
bytes and apply source LF trimming
only after complete read/close; filename NUL is rejected. Direct slurp conditions,
remaining selector subforms, generated signals and ERR attempts retain their
owners. Anonymous capture statements/returns are retired, not queued features.
Native `$(exec f)` (DD139 rule 6) is delivered; the consumer refuses a
nonempty JSON15 `isolated_captures` before operation validation, and C++
isolation remains with `cpp-language-completion`. DD141's named parameters
are refused before fact validation, with the same owner. `--trace` remains native-only (DD138);
JSON15 carries `NB` notes as the builtin `nb`, and the consumer refuses them before fact validation.
Do not treat the old native tree or hand-written
pairs as current-main/generated-code evidence.

Build and exercise changes with `mk -p 1 test` in this directory. Use distinct
`BUILD` directories when changing compilers or sanitizer flags. `mk -p 1
sash-example` additionally attempts all fifteen sash examples with the real
CLI. Its defaults select this worktree's compiler and runtime; `SASH_RT_LIB`
is passed as `--runtime-lib`, not an environment-only selector. The old
source pairs still require current-main reconciliation, independently of
the C++ tests. Ordinary C++ tests do not require a Rust build or IR input.
Their complete measured dispositions are in the baseline task. Keep its
tracked operation/fact inventory current when changing the producer surface:
from the integration root, run
`python3 sash-cpp/tests/check-inventory.py --self-test` against the local
native index. This developer census is not a dependency of runtime tests
or the independent consumer, and does not replace semantic review.
`mk -p 1 fault-test` adds Linux strace probes; run it without sanitizer
instrumentation. The native command helper is deliberately unsanitized.
Runtime child fixtures catch `std::exception` and exit 1. An inner assertion
failure can therefore masquerade as the expected failure status, even after
the operation printed a matching diagnostic substring. Assert the expected
diagnostic count/bytes or another independent observation too.

After building the native compiler/runtime, `mk -p 1 slice-test` additionally
builds/checks the independent consumer, generates the real source/JSON/C++
corpus, and runs boundary and execution assertions. `generated-test` replays
that frozen corpus without regeneration, including on Darwin. Keep distinct
compiler/sanitizer `BUILD` directories; never hand-edit generated C++ or
manifest hashes. A changed consumer/harness/runtime requires ordinary
regeneration and affected acceptance, not a newly blessed old corpus.
Use genuinely unused `BUILD` and `CORPUS` paths for each acceptance cohort:
generated execution preserves existing case work directories, so stale files
can falsely fail absence assertions. Preserve the failed cohort as evidence.
Authored external paths must exist on every execution host; correct a
nonportable fixture at its source, never by rewriting emitted C++ or installing
target aliases.

Generate C++ inputs with `sash --emit-ir --skip-regex-validation`. The
frontend retains language, immutability, `r?` flow and taint checking; the
consumer always checks direct literal uses with `sash-regex-check`, built
with the selected C++ toolchain. `REGEX_VALIDATOR` selects an explicit
executable or wrapper for generation/boundary checks; standalone translation
uses `--regex-validator PROGRAM` or finds `sash-regex-check` on PATH.
When the target library differs, run that target's actual helper during
generation, not only during replay. Keep a distinct corpus and record both
wrapper and target-helper identities. No regex proof protocol or duplicate
consumer flow analysis is needed.

The build selects Linux or Darwin automatically. Shared POSIX launch,
I/O, descriptor restoration, and child ownership stay in
`src/platform_posix.cpp`; host adapters only supply their OS primitives.
Darwin pipe flag setup is non-atomic under the selected single-threaded
model and must own both endpoints before either fallible flag operation.
Do not retry ordinary close on either supported host.

Supply the compiler-computed script-fd set at `run` entry, before private
allocation; 0/1/2 are implicit. Private pipes, captures, backups, and diagnostic
copies must skip every reserved number, including closed ones. Their actual
numbers are runtime/OS choices, not IR identities. Temporary redirect
destinations and duplication sources require metadata; a late reservation
of a still-owned private fd is an explicit setup error.

Use `Redirect` factories and the void `redirected` callback for ordered
temporary scopes. Save all affected destinations before file effects,
restore closed state and fd flags, and preserve the body exception.
Earlier truncation/writes are not rolled back. Runtime diagnostics use
saved invoker stderr, never temporarily rebound fd 2; closed invoker stderr
has no fallback. Restore invoker stdio before EXIT or ERR and again on
EXIT -> ERR. Keep source reservations allocation-free and independent of
snapshot construction so startup ERR cannot lose them. The initializer list
is borrowed through the full synchronous `run` call, including handlers.
The JSON producer exports the canonical source-FD set and the generated
driver consumes it.

Private function declarations use the body's checked lexical owner
and each owned binding's actual checked type. Value-initialize those locals
on entry; do not reset globals, enclosing locals, args, slots or predicate
binders. Native initialization visits are optional evidence, not the
declaration inventory. JSON15 still requires the array field and validates
any supplied rows; an empty array must not change generated code.
Captures have no lexical owner, private declarations or body-entry origin.
Their producer operands use the enclosing context; a called function still
owns its normal fresh entry and control/latch contexts.

Capture channels likewise come from the existing frontend acquisition keyed
by the capture expression:
`Value` consumes the parent expression's checked scalar type; `Output`
captures stdout and must be string-typed. Do not infer the channel from command
names or native capture-result visits. JSON15 requires `capture_results`, but
empty evidence must preserve generated code. Supplied observations still need
consistent expression/parent identities, origins, channels and scalar types.
Buffer eligibility, acquisition taint and separate status/verdicts stay distinct.

Persistent redirects snapshot the whole destination set, apply the ordered
list, replace all three invoker snapshots atomically, then commit the bindings.
Failure restores descriptors and flags, not earlier file effects. Construct
all replacement snapshots in named owners before any swap; exchange fd values,
not intrusive ownership-list nodes. Rebinding after handler entry must also
invalidate the restored flag so final driver cleanup restores the new channels.
Source `close` requires a reserved literal fd and returns operational status
0/1; neither close nor empty exec rebinds invoker channels.
The generated adapter preserves native's status-1 persistent setup failure,
which remains checked under `- exec`; do not copy close's discard behavior
onto redirect setup. Lazy `RedirectStep` callbacks declare their destination
before effects. Snapshot the full destination set first, then evaluate and
apply one target at a time. Evaluate callbacks outside the setup-error catch;
operand exceptions restore descriptors but must not become handled setup
failure. Require each returned redirect to match its declared destination.

Complete fallible private pipe relocation in named owners before returning
an aggregate of noexcept moves. Invoker snapshots are directly initialized
members, not fallible aggregate elements: the used GCC toolchain leaked
earlier owners on a later initialization failure. The fd-limit fixtures
pin both released kernel fds and cleared ownership/reservation state.

Fd-exhaustion fixtures initialize ordinary exception/vptr metadata before
lowering limits. Otherwise this host's GCC UBSan tries to read mappings
through a low fd it cannot relocate and loops inside sanitizer code.
The independent cold/warm control is recorded in journal 724.021; keep all
sanitizer categories and the real allocation failures enabled.
Redirection fault probes use a child-free baseline and actual injection
records. Their Python assertions ignore inherited optimization settings;
an ineffective-injection negative control must still fail.

Real macOS validation uses Apple Clang/libc++ and `BUILD=build/apple`;
`BUILD=build/apple-asan` with the ordinary ASan flags also works.
Tests require Plan 9 mk and `timeout` on PATH. Linux-only fault/catalog
targets reject Darwin, rather than silently skipping their probes.
Use parenthesized global POSIX signal-set function calls such as
`(::sigemptyset)(&set)` to tolerate Darwin's function-like SDK macros.

`mk -p 1 error-demo` runs the error-path showcase without sanitizers.
`bash examples/error_paths.sh --basic BUILD` needs no strace; `--list`
lists cases and `--case NAME` selects one. Traced cases use a Linux
subreaper so fatal cleanup examples cannot orphan their helper children.
Calibrate fault sites from baseline traces after the entry marker, verify
the actual injected syscall, and keep negative controls capable of failing.

Use the selected single-threaded fork/exec model. Prepared external launches
prepare argument storage before fork; their minimal pre-exec child must not
allocate or unwind parent objects. Generated `Stage` callbacks instead evaluate
arguments/bodies after fork and plumbing, and may allocate there.
Launch them concurrently without awaiting exec confirmation; a stage may
depend on later stages or its parent reader. `StageContext::exec` replaces
that child directly, without another fork.
`spawn` instead starts an unjoined, unmarked job and returns its PID without
owning completion. Never add an implicit wait at launch or main shutdown.
Close inherited private descriptors and invalidate their copied owners before
generated evaluation, preserving invoker diagnostics. A borrowed `LineReader`
belongs to its creating process. Child completion uses the dedicated lifecycle
boundary and `_exit`, never inherited handlers or parent-frame unwinding.
Keep normal exit, signal termination, and setup failure distinguishable.
Fork failure is fatal under DD#140.16/native DD130, never a returned `SetupError`.
The private launch exception must bypass inspectable wrappers, close pipes
and reap started children before ERR, and use status 1. Main/EXIT enter
ERR once; a fork fault in ERR reports and terminates directly.

Returned external pipeline results retain every stage outcome. Checking uses
the first effective failed stage in source order, matching native, not the
largest numeric status. Stage discard/negation affects selection, never the
raw outcome or evaluation. Recoverable child setup/exec errors participate
in that selection; parent setup/cleanup errors are recorded separately and
the first takes precedence outside marks (experiment DD#140.03).
Record error origin at its producer. Preserve typed errno evidence and exec's
status-127 projection/diagnostic; do not make all setup errors ordinary exits.
Marks do not reach into argument or function-body checks.
`StageContext::redirect` transports quiet typed redirect failures with public
status 2; argument/target evaluation stays outside that setup catch.
DG explicitly selected arguments-first throughout C++: retain all arguments,
then evaluate and apply each attached target in order, stopping at failure.
This includes ordinary commands, stages, function calls and readers; stages
stay in their child after plumbing. Native timing/snapshot rows remain
schema-checked observations, not translation inputs. Do not add an ordinary
timing table or preserve native partial-lifting bugs. Keep measured native
differences explicit in the corpus and the existing native repair owner.
Command-bearing exec uses JSON15's retained resolved target, never a second
PATH lookup or the authored bare word. The shared source resolver supplies
absolute paths; the consumer still independently rejects relative or
NUL-containing targets in edited JSON.
`exec_program` replaces the current process without another fork, including
from separately rendered functions. Keep the active child's typed failure
publication across those calls. Source argv/NUL failures are terminal status 1;
exec syscall failures are terminal 127. Public `StageContext::exec` retains
argument-error status 2. Do not make replacement failures catchable command
results. Attached redirect setup is separate: temporary scopes return status 1
to a compatible consumer, including forwarding, but source discard still
checks it. Replacement does not rebind saved invoker channels.
Unstarted stages have no invented exit status. Close every remaining parent
endpoint before waiting for any child, including partial construction and
consumer unwinding.
Detected parent setup failure skips pending actions as an optimization, not
a promise that no generated evaluation or reader has run. Retain completed
effects and typed child setup errors.

External/generated-stage capture drains a pipe into exact counted bytes and
returns
them separately from pipeline outcomes; it does not rebind parent stdio
or depend on in-process capture storage. General in-process capture uses
memfd on Linux and unlinked regular files on Darwin. Checking
precedes assignment; consumer read/allocation exceptions escape even from
the inspectable form instead of becoming EOF or a child verdict.

`try_capture_stdout` isolates construction/completion I/O errors from its
void callback. Keep callback execution outside both catches: generated source
projects only returned capture-I/O errors to status 1. Body exceptions retain
their causes/statuses, completed globals survive and incomplete RHS values
remain unpublished. Raw bytes retain trailing LF; the source adapter strips
them. A capture collects one producer in place, without a new scope or
loop/reader/return context; a named callee retains its own ordinary contexts.
Never substitute kernel storage
for a producer-classified buffer capture.
`capture_buffer` diverts runtime fd-1 output into a counted string without
rebinding stdout or allocating capture descriptors. Preserve the enclosing
destination on completion and exceptions. Kernel captures suspend that routing
until descriptor restoration completes; generated children detach their
inherited buffer pointer before evaluation. Do not suspend parent-reader
callbacks: their output still belongs to the parent's buffer. The consumer
selects transport from the retained acquisition fact, not a new purity walk.
`generated-fault-test` calibrates actual capture storage syscalls; for stdout
restoration the destination must already name capture storage. Merely finding
that storage anywhere in a `dup2` line also matches initial binding.
Its buffer guard arms storage failure while running the actual generated and
native buffer fixture, rejects any memfd creation, and checks exact output.

Command-backed reader callbacks receive an explicit `LineReader &`; do not
rebind parent stdin. Close their pipe before waiting for the producer,
including during unwinding and partial launch failure.

Generated readers use retained stdin/pipeline observations joined to the
actual target reference, including A-E slots. Parent-reader selection and
verdict participation come from checked source operations/loops and stage marks,
in ordinary pipelines and pipelines inside captured named functions. Final read/readline
contributes unless discarded; final reader loops do not contribute a reader
verdict. Do not recover this meaning from native launch/completion visits.
JSON15 still requires `observations`, but an empty array must preserve emission
for these programs. Supplied launches require normal completion at every site,
not merely one per source node. Discarded lowering probes may leave orphan
completions; repeated real lowerings must agree with each other and the source.

Keep reader condition truth separate from numeric status through forwarding.
EOF falsehood does not imply numeric zero; retain the preceding command status
where the reader leaves it unchanged. Logical forwarding outside a checked
status body must refuse, not silently lose its result.
Pending return/break/continue crosses callbacks only after close/wait and
producer checking, using the retained destination rather than the nearest
loop. C-for continue reaches that loop's update exactly once. Explicit
exit/fail still use terminal unwinding.

Standalone `readline` must not read ahead; build the record privately so an
I/O/allocation error preserves its target. Persistent `LineReader` buffering
stays, and bulk read drains its prefetched data. Generated bulk fills append
private batches or publish after retained scratch expiry.
The source adapter projects ordinary temporary-redirect setup/restoration,
fd-backed bulk reads and unhandled attached-reader setup errors to status 1;
do not change generic SetupError, stage-redirect or exec statuses.
`try_redirected` must invoke its callback outside both setup and restoration
catches so body failures cannot become handled redirects. Its returned error
can follow a completed body. Generated conditions/status forwarding must then
replace the saved result with false/status 1, without rolling back completed
effects; success retains the full status/truth pair or integer.
Discard and void/int forwarding still check attached setup. Named-predicate
capture conditions publish completed handled failures, including empty bytes
after failed setup. Capture-I/O, operand, body and terminal failures remain
separate publication barriers. Do not copy the native captured-setup or
external-return setup defects into generated code.

Public `wait_child` and private completion share one kernel-reap path.
Retain a successful reap in the matching existing `Child`, without allocating;
clear its pending PID so later PID reuse cannot overwrite the cached outcome.
Only private completion consumes that cache; public waits never replay it.
Public EINTR returns immediately, while private ownership waits retry.
Forked children must not adopt parent owners or their cached statuses.
This does not replace generated-child descriptor/handler isolation.
Generated source waiting updates only its wait-outcome latch, never ordinary
command status. Its omitted/nonpositive selector maps to native's current
wait-any behavior; positive selectors keep the runtime's range check.
Do not copy native's unchecked PID narrowing.

Generated jobs clear parent control/reader destinations, not inherited
lexical positionals, locals or collection slots. Preserve the physical
pre-fork last-child PID: the parent's new PID assignment occurs after fork.
Latch permissions remain frontend-owned. Ordinary external jobs keep a
wrapper here, although native now execs a single external job directly
(journal 757); `../notes/tasks/cpp-direct-external-job-exec.md` owns parity.
Command-bearing exec, including through a named
callee, replaces that child. Unjoined jobs have no pipeline outcome owner, so their unhandled
setup failures must report locally. Neither an outer discard nor job
completion may suppress body/argument checks or invoke parent handlers.

Later-fork/read injection uses a live producer that cannot exit before the
selected entry. strace counts restarted syscall entries too. Higher child
close ordinals use the static supervisor's `--close-prelude`; injecting them
directly into a dynamically loaded parent can fail before `main`.

`tests/capture_faults.sh` selects the first/second positive data read by fd
after the marker, using one finite large binary producer. Its no-memfd
probe first proves injection works on a real memfd capture, then requires
no memfd call from pipe capture; an uncalled syscall was not injected.
The runtime test executable alone overrides allocation to fail a collector
request without exhausting host memory; matching delete overloads remain
paired and the fault is disabled outside its scope.

The storage fixture pins regular-file shape, zero links before body writes,
Darwin privacy, and invalid-TMPDIR failure before body execution. That
invalid directory must not break Linux memfd or external-only pipe capture.

Keep generated-code examples source-shaped: real functions, ordinary control
flow, and standard C++ values. Preserve command outcomes for caught/discarded
uses; checking an outcome is what raises an aborting exception.

Collections remain ordinary `Array<T>`/`Map<T>` standard-map aliases.
The reference producer's 2026-11-02 DD#100 contract requires distinct
collection identities per call and access through passed/forwarded slots,
not overlapping global names during that call. Paired examples conform;
the C++ library retains ordinary references and alias-safety fixtures
rather than adding source-admission checks or copying parameters.
Use `cell`, `set_cell`, and `unset` for source cell accesses: reads are
owned typed-zero values without insertion, and negative array indices fail.
Population length counts stored empty/zero cells.
Generated compound updates retain the selected index/key and an owned copy of
the old value before RHS effects. Use the checked assignment facts and shared
arithmetic renderer; string append is concatenation, integer append is checked
addition. Publish only after successful computation, without inserting missing
cells early or rolling back completed RHS effects. A whole-collection
replacement during the RHS must not invalidate the retained old cell.
Source map-key loops must use independent sorted entry snapshots under
DD#140.16; body cell reads remain live. Source Array value loops instead advance
by ordinal through the current population. Their private `source_values`
adapter copies each value and reacquires traversal after body mutations;
it does not retain an invalidatable iterator. Sorted C++ storage remains
an intentional difference from native insertion order.
The existing live `values`/map-only `keys` ranges are safe library APIs,
not a substitute for either source-loop contract.
They retain a copied key and advance via `upper_bound`, so current-cell
deletion through an alias is safe. Do not accept a temporary in a borrowed
live range. Completed argument vectors remain independent values.
Keep scalar/cell dispositions shared and lazy, and preserve empty splat
cells unless the source explicitly elides the entire empty collection.
Prepare owned arguments before executing the command: before fork on the
prepared-external route, inside the child for a generated stage. NUL is
rejected at the existing exec boundary, not silently removed by collection
helpers.

Keep source integers as `std::int64_t`. Use the checked `add`, `sub`, `mul`,
`neg`, `div`, `mod`, `pow`, `shl`, and `shr` functions for fallible arithmetic,
not raw signed operators or a numeric wrapper. ArithmeticError is distinct
from command outcomes; discarding a returned integer never suppresses it.
Retain DD#25 shifts: reject negative counts, never mask large counts,
sign-fill right shifts, and treat discarded left-shift bits as bits rather
than overflow. The implementation uses bounded checks and unsigned bits.
Keep comparisons and lazy `&&`/`||`/`?:` source-shaped, and sequence operands
when their effects or failures make order observable.
`parse_int` is shared by `is_int`, `int_or`, and `int_required` for scalar
strings and string cells. Keep DD#77's complete, signed-i64 grammar and
allocation-free parsing. Invalid or out-of-range input follows disposition,
not ArithmeticError; valid zero must not default. Required messages are
lazy and use the existing status-2 renderer in the public library. Generated
word requirements adapt that failure to source status 1 without catching
operand or allocation failures. Integer word elision retains rendered `0`;
do not substitute the library's zero-eliding helper. EXIT remains checked. Generated
ERR wraps operational failures in a terminal source adapter: report once,
terminate without re-entry or continuation, and do not leak an exception into
the host. This is not ERR attempt/recovery support. Hand-written host ERR
callbacks retain their separate escaping-exception contract.

Pass ordinary C argc/argv explicitly to `arg`/`argv`; snapshots own their
strings, include argv0 by default, and reindex slices from zero. Optional
arg defaults are eager and test presence, not emptiness. `getenv` returns
an owned optional string: missing is an ordinary lookup result, never an
automatic abort (DD#101), and present-empty stays present. Reject NUL names
and surface actual allocation/metadata failures rather than inventing absence.
These helpers add no source taint/admission checks or environment mirroring.
Generated `getenv` uses a separate counted-name adapter to preserve native
source lookup behavior, including first-match and NUL-name semantics. Do not
weaken the public library helper's stricter name contract to implement it.

String operations take counted values, not variable names. Use the shared
`strlen`/`substring`/`toupper`/`tolower`/`is_print`/`is_graph` helpers for
scalars and string-cell reads. Slice offsets and optional signed lengths
count bytes, clamp bounds, and distinguish omission from explicit zero.
Negative offset counts from the end; negative length trims the remainder.
Generated substring operands are normalized decimal fields from the producer:
decode their i64 values without reparsing source syntax. An explicit empty
length is zero, not an omitted length.
Do not negate signed minima. Slices and case results own their bytes;
case conversion changes ASCII letters only and preserves NUL/high bytes.
Print/graph require nonempty ASCII `0x20..0x7e` / `0x21..0x7e`; false is
an ordinary result. No locale dependence, implicit trimming, Unicode
normalization, malformed-number repair, or hidden helper checkpoints.

Regex helpers use ordinary compiled ECMAScript `std::regex` values.
`match` searches; `match_text` owns its whole match; out-array `match`
stores whole plus groups, while `matchall` stores flattened groups or
whole matches without groups. Empty/unmatched groups keep their slots.
Subjects are fully counted, including NUL: this is a deliberate difference
from current native DD135's NUL refusal, not a native bug fix. Older first-NUL
comparisons remain historical.
Use standard regex_iterator progress and original anchor context, not
re-anchored suffix searches or immediate one-byte empty-match skips.
Existing helper out-arrays build owned captures locally and swap once;
no-match clears that helper target and exceptions preserve it. Current
source fillers instead require a private batch followed by ordinary
accumulation or fresh immutable scratch publication; no-match must not
clear an ordinary source destination. Generated regex fills now use that
private-batch/append path and expire scratch at its retained construction site.
`is_regex` supplies quiet false for malformed candidates using the actual
target dialect, while allocation and engine-resource faults propagate.
Shared immutable-value/all-reaching-path proof remains in the frontend;
literal function arguments alone are not proof on the C++ export route.
Reject literal NUL in patterns
with an explicit diagnostic directing to `\x00`; do not silently truncate
or rewrite them.
Copy-allocation faults use the host string capacity's exact allocation
size; first prove scalar search and the complete standard iterator walk
succeed under that fault. A broad size threshold can block libc++'s
executor before the intended owned-copy boundary.
No hidden checkpoints or backtracking/resource guarantees.

`sub`/`gsub` return owned first/global replacements using standard C++
notation: `$&`, `$1` through `$99`, `$$`, and per-match prefix/suffix context.
Backslashes remain literal data; computed templates use the same rules.
Keep subjects and templates counted through NUL/high bytes. Use the
standard iterator and explicit-range match formatter: this host's
convenience replacement overload truncated NUL-bearing formats.
Preserve unmatched input and return owned unchanged input on a normal miss,
never as an exception fallback. Destination-borrowed views remain valid
until evaluation completes. The consumer's `source_replacement` adapts
evaluated native templates, not the generic runtime APIs (experiment DD#140.12).
Use `match_result`/`sub_result`/`gsub_result` for separate text and matched
truth without repeating the operation; successful empty text is not a miss.
The existing string-only APIs remain available to C++ library callers.
Replacement allocation faults derive their exact size from the completed
output capacity, not the borrowed template's capacity. First prove the
search/complete iterator walk succeeds under that same fault.

NUL reads return owned dense string arrays for counted strings, string
cells, borrowed fds, and command-backed readers. Retain DD#99 terminator
semantics: real empty records survive, a final NUL adds no synthetic field,
and empty input/EOF returns an empty owned batch. Whole-value assignment
replaces; source fillers must use ordinary accumulation or fresh immutable
scratch under DD131/DD140.16. Newline/CR/high bytes
remain data; convert other separators upstream. The current source pair
uses `$'\x00'`, not the reference compiler's retired `$'\0'` escape.
Use `LineReader::read()` inside an existing callback so prefetched bytes
are not lost. Raw `read(fd)` borrows and never closes/reflags the descriptor.
The simple bulk collector temporarily holds the full input plus owned
fields and shares the scalar splitter. I/O/allocation errors publish no
partial result, but consumed bytes are not rolled back; producer failure
after completed assignment does not undo that assignment. Existing
close-before-wait cleanup and explicit checkpoint placement remain unchanged.
Field-copy faults use the healthy field's exact allocation size and a
complete small-field control; collector faults start inside the callback,
after launch. A nonblocking pipe with its writer held open pins real
post-prefix EAGAIN rather than manufacturing EOF.

Use the producer's actual checked loop-binder type, not the C++ range's
value type. Since journal 725 the producer binds an int collection's
elements as ints (DD134), including through `@A` slots; the consumer reads
that from the checked binding. Do not hard-code either binder rule in the
consumer.

Function-result discard follows native DD#55's 2026-10-30 no-reach rule:
ignoring a returned int/status must not catch failures inside the function,
its arguments, or nested calls. Conditions leave called bodies checked too.
Keep ordinary result handling at the call site, not in an inherited unchecked
mode. DD136's ERR-owned recovery attempt is a distinct, separately planned
construct, not a reason to broaden ordinary suppression.

Source examples follow current DD127's output-acquisition-site ownership:
output attestation belongs at its legal acquisition, and own taint never
escapes through globals or slots. Do not use the historical single-call
exception to bypass adjacency, or add runtime taint checks to C++ helpers.
Preserve independent expectations when adapting source rules.

The current accepted terminal contract is
[DD#140.15](../notes/decisions/DD140.15-checked-exit-explicit-err.md), adopting
DD#140.16's current-main revision and superseding DD140.05. Current exit/fail routing
is implemented (journal 724.027); DD136 attempts remain separate. END is removed,
not aliased.
Source function definitions are allowed only directly at program top level;
no handler or other nested source scope may contain one.

`run` borrows optional EXIT/ERR callbacks; use `nullptr` for absence, never
substitute the other handler. Bodies may return full-i64 fall-through status
or void for zero. Route by cause and complete integer, not the process byte.
Fall-through, every ordinary explicit exit, and cooperative signals select
EXIT; explicit fail (including zero) and uncaught failure select ERR.
`exit_program` defaults to zero; silent `fail_program` defaults to one.
Exit within either handler and fail within ERR terminate directly.
Checked EXIT can fail into ERR once. Successful cleanup preserves entry
status; only the final process boundary truncates it. Fatal arithmetic/heap/fork
faults attempt ERR once, even
from EXIT; a fault in ERR terminates without allocating another handler.

Use actual process-global source storage and generated handler functions,
not a hypothetical final-state snapshot. Default-initialize backing storage;
execute source initializer expressions inside the body. Preserve completed
writes and leave interrupted assignments unpublished. Ordinary C++ unwinding
closes readers/captures before dispatch; do not port native linked stacks.
Keep parent handlers out of fork children.

ERR source operations use current DD136 call-attempt/best-effort ownership,
including applicable operands, setup and called bodies; ordinary result
discard still does not reach into callees. The first generated slice refuses
unimplemented ERR attempt forms rather than inventing a broad catch. Invalid
unhandled operational host ERR exceptions escape the C++ caller, rather
than receiving automatic cleanup policy. Source admission, incoming-taint
rules and top-level placement belong to the checked producer; the first
consumer refuses ERR attempts rather than approximating their semantics.
Do not add runtime taint checks or a temporary validator.

Signal handlers only store lock-free most-recent/pending-EXIT integers;
do not conflate them or clear the pending request with `clear_signum`.
`checkpoint(deferred)` is the current runtime's dispatch primitive: defer
dispatch, not receipt, through protected publication/adjacent-attest boundaries.
DG's [prompt-EXIT direction](../notes/tasks/uniform-caught-attest-prompt-exit.md)
does not protect arbitrary unpublished RHS or recovery calls merely because
they lead to later resolution. Native still uses broader protection; do not
copy it as the portable contract. DG's December 10 ruling makes the caught
attest and its immediate call-free `fail`, uncaught fallback attest or legal
clean whole-subject replacement one dispatch-free unit. Primary success ends
the unit at the attest; otherwise resume permitted dispatch after the action,
before later logging/recovery. Fail and failed uncaught fallback take ERR,
not pending EXIT. No action is mandatory; unresolved/no-action paths keep
ordinary/forced-read checks. Helper-bearing RHSs or failure operands do not
inherit protection merely by appearing first, and const/scratch cannot be
replaced. See [DD#140.15](../notes/decisions/DD140.15-checked-exit-explicit-err.md#signals-and-consumer-obligations).
Retain actual reader false/completion and function-return edges, and
check EXIT's actual incoming states through shared language checks. Never defer
failure or explicit exit/fail. Polls during either handler cannot redispatch.
Current low-level execute/read/capture APIs leave polls to callers; that is
not the architecture for all future source adapters. Put operational behavior
in libraries/runtime, with necessary source-structural function/loop glue,
not native instruction replay or dynamic taint guesses. Signal-free IR must
emit no unconditional checkpoint clutter. Blocking work retries EINTR, without
automatic cancellation, a latency bound, or force-kill.

The producer exports the canonical source-FD inventory. Required signal
semantics must likewise come from parsed constructs and shared language facts,
not native poll masks or inlining visits. Preserve source admission and local
protection without a second consumer flow checker. JSON15 still marks
`signal_plan` unavailable and the consumer still refuses signals; do not
remove that refusal before real source/runtime execution is supported.
The existing signal owner and checkpoint regression own that delivery.
