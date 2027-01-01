# sash-to-cpp

An in-tree, independent Rust consumer of [sash JSON IR version 15](../../docs/IR.md),
emitting C++17 against [sash-cpp](../README.md). It imports neither
the compiler crate nor its AST and does not link the native Rust runtime.
This is the signal-free first slice plus regex, bounded generated pipelines
and parent readers, background jobs and wait latches, plus close, lazy
persistent redirects, general process replacement and kernel-backed or
compiler-managed buffer captures in admitted word positions and eligible
named-predicate capture conditions and ordinary checked file slurps.
This is not the whole language or a
replacement for `sash --emit-c`.

**IR10 adoption (2026-12-17).** The consumer and corpus now follow main/DD139.
[Journal 724](../../notes/journal/724-cpp-main-adoption.md)
records the new measured acceptance and main adoption. The dated
pre-adoption results below are preserved, not re-labelled as IR10 evidence.
IR10 carries one `producer` statement per `command_substitution`, with
expression-keyed acquisitions/results and no capture body/scope/origin kind.
DD127's `abandoned_shared` origin is now `abandoned`; old documents are not
silently upgraded.

Generated C++ must also be a human-comprehensible oracle. Current output
preserves ordinary source names and renders simple expressions, fixed argument
lists, function signatures and loop headers directly, retaining sequencing
and transfer machinery where required.
[Integrated readability acceptance](../../notes/tasks/cpp-readable-output-acceptance.md)
is complete for the documented subset; later capabilities must preserve that
standard. The hand-written examples remain the style target, not a substitute
for reviewing actual output.

## Build and use

From the repository root:

```sh
mk -p 1 build &&
cd sash-cpp &&
mk -p 1 CXX=c++ consumer build &&
../target/release/sash --emit-ir --skip-regex-validation tests/generated/functions.sb > build/functions.json &&
transpiler/target/release/sash-to-cpp --regex-validator build/sash-regex-check --check build/functions.json &&
transpiler/target/release/sash-to-cpp --regex-validator build/sash-regex-check build/functions.json > build/functions.cpp &&
c++ -std=c++17 -Wall -Wextra -Wpedantic -Werror -Iinclude \
  build/functions.cpp build/libsash_cpp.a -o build/functions &&
./build/functions
```

The native build supplies the producer and the native comparison tools. The
consumer has its own Cargo workspace and tracked lockfile; it can also be
built alone with `cargo build --release --locked` in this directory.
Runtime-only `mk build` and `mk test` in `sash-cpp/` do not require Rust.
Compilation of already generated C++ on another host needs only that host's
C++17 compiler and matching sash-cpp runtime, not the producer or consumer.
Generated programs include `sash/source.hpp`, which owns the source-language
adapters and includes `sash/runtime.hpp`. Copy the matching include tree and
link the matching runtime archive; the generated file no longer embeds that
support implementation. The adapters preserve source-specific status and
ownership rules without changing the public host-library contracts.
Resolved external command paths must also exist on the execution host.

```text
sash-to-cpp [--regex-validator PROGRAM] FILE
sash-to-cpp [--regex-validator PROGRAM] --check FILE
sash-to-cpp --help
```

`FILE=-` reads stdin. Ordinary translation writes C++ to stdout. `--check`
performs the complete translation, including literal regex validation, but
discards the resulting C++; it does not compile or execute the generated
program. Errors return status 1. No C++ bytes are published
until decoding, consistency checks, capability admission and rendering all
succeed. Shell output redirection can still create or truncate its own file.
Broken-pipe output is quiet with status 1, other output errors are reported
with status 1, and deliberately closed stdout is accepted as discard.

## Semantic boundary

Input is compiler-authored IR, with both source and SSA taint checks
`enforced`. The consumer rejects bypassed input rather than implementing a
second taint checker. Validation provenance describes the producer run; it
does not authenticate hand-edited JSON. Wire consistency checking is not a
replacement for source admission, alias checking, or source immutability.

Decoding is strict: the version/profile, required nullable fields, exact i64
values, unique object keys and node IDs, known fields/tags, identity joins,
types, signatures, operation targets, result facts and source-FD inventory
are checked. Missing is not empty, unknown is not string, and an unknown
collection signature is not known zero arity. Every structural body and
operand is visited, including unused definitions and handlers.

Malformed or inconsistent documents are reported as `invalid IR: ...`.
Unsupported versions, capabilities and operations are reported as
`unsupported: ...`, with the operation/source location where available.
There is no partial translator, dropped-node fallback, fabricated return
zero, interpreter, or SSA program-counter switch.

Names in the tree are readable source spellings. References use the retained
binding identity and ownership, never a guess from a mangled name. Checked
scalar-word interpretations can attach to either expression or arithmetic
carriers; reconstruction retains the carrier's identity. Calls use retained
targets, effective void/status/int results and typed collection-slot mappings.
Status results retain numeric status separately from condition truth;
integer results remain distinct checked i64 values.

Ordinary function and binding spellings, including underscores, also survive
in the generated C++. Independent lexical scopes reuse their local names.
C++ keywords, reserved spellings and collisions with fixed emitter/support
names receive safe escapes or suffixes; source names take precedence over
dynamic temporaries and traversal/reader scaffolding. A `sash_generated`
namespace isolates source globals from library declarations, and qualified
source calls exclude C++ argument-dependent lookup. After the support include,
the file undefines its emitted source identifiers so target-header macros
cannot rewrite them. Generator-owned macros such as `INT64_C` stay reserved.
These are output-naming rules, not new source-language restrictions.

Literal/read composition, concatenation and simple lazy arithmetic remain
expressions. Checked arithmetic still calls the runtime helpers, and strings
retain their counted-byte representation. Fixed argument lists use ordered
braced initialization; effectful operands retain earlier reads before later
mutations or failures. Captures, dynamic list expansion and multi-step lazy
operands keep the local sequencing they require. Assignment publishes only a
completed value, and discarding an arithmetic value does not skip its checks.

Ordinary conditions and while/until/C-for headers remain recognizable C++.
Headers with setup or nonlocal transfers retain the local sequencing they
need. Checked scalar signatures omit unused argument-vector parameters;
typed collection references and void/status/int results remain distinct.
Direct break/continue is used only when its retained lexical destination
matches the actual C++ scope. Counted transfers and reader callbacks retain
explicit routing, and reader cleanup/producer checks precede the resumed
transfer. C-for continue still executes the destination's update once.
Bodies without relevant transfers do not declare pending-transfer state.

Private declarations come from the body's checked lexical owner and each
owned binding's checked type, with ordinary C++ value initialization at entry.
Globals, enclosing locals, arguments, slots and predicate binders are not
reinitialized there. Native private-initialization rows no longer supply
this inventory: an empty array produces identical C++. JSON15 still requires
the field and checks supplied rows for valid origins, ownership, types and
duplicates.

Captures have no private declarations or body-entry origins under DD139.
The producer's operands read the enclosing lexical/status/latch context;
named callees retain their own fresh function contexts.

Capture value-versus-stdout selection uses the expression's existing frontend
acquisition fact. Direct values use the parent expression's checked scalar
type; stdout captures require a checked string type. Buffer eligibility,
taint and separate status/verdicts remain independent. Native capture-result
rows are consistency evidence, not emission inputs: empty evidence preserves
generated C++, while supplied rows must agree with the source identity,
origin, containing capture expression, channel and type. JSON15 still requires the field;
missing or unresolved source acquisition facts refuse rather than default.

Parent-reader selection and verdict participation use the final checked source
operation/loop and stage marks. A captured named function may execute a
parent-reader pipeline; DD139 rejects read/readline stages and reader loops
directly inside the capture's own pipeline producer.
Final `read`/`readline` participates unless discarded; a final reader loop does
not contribute a reader verdict. Native launch/completion visits are consistency
evidence, not emission inputs. JSON15 still requires `observations`, but clearing
that array leaves these programs' generated C++ unchanged. Supplied launches
require normal completion at every site; repeated visits must agree with each
other and the source. Discarded-probe orphan completions remain allowed.

Handler presence comes from the source program; global storage comes from
checked bindings and types. Native handler-input rows are optional consistency
evidence: empty evidence preserves generated C++, while supplied entries must
name existing handlers and pass the existing duplicate, global-binding and
native-variable checks. JSON15 still requires the field. Canonical contextual
ERR imports now come from checked source preparation, independently of native
copies. They and source/SSA taint-enforcement provenance remain required.
Source checking now rejects scratch writes through collection arguments,
including forwarding, `unset` and mutations through captured named calls. Readonly scratch
calls and mutable actuals remain legal; the native SSA write guard is retained.
Caught-scratch read permissions still depend on native regex proof.

Native lowering observations are not a portable execution plan. Resolved
dependencies and exec targets now come from shared source resolution, even
though JSON15 retains exec targets under `native_lowering`. The producer
supplies absolute paths; the consumer independently rejects relative or
NUL-containing paths in edited JSON and does not resolve PATH again.
Producer preparation, remaining safety checks (including ERR readonly checking)
and synthetic immutable-binding properties still depend on native compilation.
That is allowed: the consumer's input is legal IR representing a valid program,
generated and validated by an upstream producer. A native-free source-to-IR
pipeline is not required under
[DD#140.16](../../notes/decisions/DD140.16-current-main-and-structured-json-ir.md#validated-ir-boundary-clarified-2026-12-09).
The consumer does not re-prove source-language validity.
Absent portable signal planning cannot be interpreted as a safe empty plan.

DG explicitly selected arguments-first throughout C++: evaluate and retain
arguments, then evaluate each attached target and apply that redirect before
advancing, then run the command or body. This covers ordinary commands,
stages, function calls and readers. Stages still evaluate after child
plumbing; enclosing redirects and capture routing remain active. An operand
failure is not caught as setup failure, and completed argument/file effects
are not rolled back. Native timing/snapshot rows remain schema-checked
observations but do not control emission. No ordinary-command timing table
is required. The native implementation repair remains
[backlogged](../../notes/tasks/q-stage-capture-redirect-order.md).

## Regex boundary

The producer's `--skip-regex-validation` route defers engine syntax, not
language, immutability, taint or successful-`r?` flow checking. Parameter
patterns require actual proof, even when called with literal bytes. Genuine
caller proof propagates through unchanged immutable values; malformed
literal candidates passed to `r?` can take the authored false path.
Native/C admission applies the same rule since journal 742. A retained
command operand's literal splat default, such as `rglob`'s `@{p:-'^a'}`, is a
direct pattern word: the consumer validates its syntax.

The consumer always checks direct literal pattern uses with the actual
selected C++17 ECMAScript engine. Build `sash-regex-check` with the same
toolchain/library as the generated program; `mk build` builds it alongside
the runtime. Without `--regex-validator`, the consumer looks for that name
on PATH. An explicit executable wrapper can invoke a different host's
helper. No shell is used to interpret the program argument, and no regex
proof certificate or second flow checker is needed.

The helper takes one counted pattern on stdin: status 0 with empty stderr
means valid, 1 with a diagnostic means malformed, and other outcomes mean
infrastructure failure. The consumer checks complete input delivery and
never treats a missing/broken/noisy helper as successful admission. The
helper also reports unreadable stdin rather than validating a truncated
or fabricated empty pattern. Literal uses in unused bodies and alternatives
are checked; plain strings and `r?` candidates are not literal-use checks.
Dynamic runtime `r?` is quiet for malformed data, not for resource failures.

Source replacement templates are adapted **after evaluation**, separately
from C++ literal encoding. Literal dollars remain literal; `\0` means the
whole match, `\1` through `\9` the corresponding group, and `\10` group 1
followed by literal `0`. Counted NUL/non-ASCII bytes and computed backslashes
survive. The generic C++ runtime APIs retain their own standard replacement
notation. Regex operations return text and matched truth independently:
empty successful text is true, and a substitution miss retains the subject
with false.

## Capability manifest

These are JSON `kind` spellings, not new source syntax. A listed tag is
admitted only in the positions and subforms described here; recognition by
the decoder alone does not grant support. The complete wire vocabulary is
larger than this manifest.

| Tags or operation | Admitted subforms and limits |
|---|---|
| `body`, `declaration_target`, `declaration`, `assignment` | Checked string/int scalars and string/int arrays/maps, including const and retained scratch construction. Set assignments and whole-array append build privately before publication; scratch expires its preceding instance before operand evaluation. Scalar/cell `+=` concatenates strings or adds checked integers. Normalized arithmetic cell updates retain the selected index/key and original value before RHS effects, then publish only the completed result. Writes remain resultless. Whole-map append and export declarations refuse. |
| `literal`, `single_quoted`, `simple_expansion`, `double_quoted`, `concat` | Counted decoded UTF-8 bytes, including NUL, empty strings, scalar references and function positionals. Components and argument words evaluate explicitly in source order. Supported list positions share splat/default/require/elision expansion; populated empty cells survive and an explicit empty splat fallback gives one empty word. Literal-star sugar is limited to array/append/for lists. |
| `parameter_expansion`, `subscript` | Scalar/cell references, including trusted reads. String scalar/cell word `:-` and `:?` retain the subject once with literal fallback/message text; counted NUL is not empty. String substrings use normalized signed literal bounds and count bytes: omitted length returns the remainder, explicit empty/zero length returns empty, and signed bounds clamp. List `:~` elides empty strings but keeps rendered integer `0`. Required-value failure uses source status 1. Map keys are checked strings; array indexes are checked integers or exact i64 literals. Admitted key/index captures run once before the read or RHS. Compound textual array indexes, unsupported integer/managed-argument modifiers and arithmetic string conversion refuse. |
| `array`, `assoc_array` | Typed literal constructors for assignment/declaration and whole-array append; associative entries retain source order and last-write behavior. String array lists compose ordinary words, splats and literal-star batches. Construct privately and swap for replacement or append a completed batch. A checked empty Map also accepts the producer's normalized empty Array initializer. Reader/argv/slice/keys/regex/selector fills and pairwise conversion are listed separately; other whole collection copy/conversion families refuse. |
| String Array-to-Map | Checked pairwise construction/replacement from ordinary String Arrays, function `args` or checked collection slots. `:-KEY` supplies an odd trailing value's literal key, including an explicit empty key; `:~` drops the trailing element; `:?MSG` requires even population. Omitted/empty requirement messages identify the source and odd-count failure; failure uses source status 1 and cannot be caught by an outer call's discard. Empty input replaces with an empty Map. Sparse input pairs present elements in target traversal order, duplicate keys keep the last value, and counted bytes survive. The source stays unchanged; only a completed private Map replaces the destination. Scratch expiry precedes construction. Other source/destination kinds refuse. |
| `function`, `command`, `return_producer` | Real named functions with meaningful-zero fresh locals, shared static globals, owned scalar arguments and typed collection references/forwarding. Void/status/int results and compatible forwarding remain distinct. Status forwarding includes admitted tests, arithmetic predicates, negation, lazy lists and capture conditions, retaining numeric status separately from truth. Unknown collection signatures and self-tail calls refuse; constant results are legal. DD141's named parameters are refused, not an admitted extension. |
| `if`, `while`, `c_for` | Ordinary branches, while/until and a four-section C-for. They are statement forms, not fabricated result producers. Until only inverts the branch: its body reads the failed condition's own status (DD55), unlike `while ! COND`. Continue executes the C-for update. |
| `for` | Owned word lists with shared splat/glob expansion, argv slice snapshots, source Array value traversal and structural `keys MAP` iteration. Array value loops advance by ordinal through the current population; their private adapter reacquires traversal and copies each value after body mutations. This is not the public library's next-greater-key range. Map loops use a sorted entry snapshot with live body lookups. All binder types come from actual checked facts. Array-key iteration and unsupported binder shapes refuse. |
| `list`, `suppressed`, `negated`, `pipeline` | Lazy `and`/`or`, admitted result discard and one-command condition negation, including compatible named-status forwarding. Logical forwarding outside a status function explicitly refuses. Real pipelines admit external, echo/write/no-op and void/status function stages with per-stage discard/negation and attached redirects, plus final parent `read`/`readline` or reader-loop consumers. Arguments run inside each child after plumbing and are retained before attached targets/redirects. Marks affect contributions, not execution or raw outcomes. Aggregate status selects the first effective failure in source order; parent setup/cleanup errors take precedence outside marks, while recoverable child errors participate. Reader selection and verdict participation come from checked source operations and stage marks, not native completion visits. Background lists launch admitted bodies without an implicit wait; inherited lexical inputs remain accessible, while parent loop/reader/return destinations do not. Integer stages refuse; no compound-discard shortcut. |
| `arith_test`, `arithmetic` | Checked integer expression/condition evaluation and compatible arithmetic-predicate status forwarding. A source `(( … ))` write, parenthesised or not, arrives as an ordinary assignment statement (DD#31 rule 4), so JSON15's only `arith_assign` is the checked scalar converting-attest root assignment, admitted separately below. |
| Arithmetic children | `arith_literal`, `arith_var`, `arith_dollar_var`, `arith_binary`, `arith_unary`, `arith_ternary`, `arith_comma`, `arith_paren`, `arith_expansion`, `arith_subscript`, plus the converting-attest root `arith_assign` above. Checked arithmetic preserves i64 faults; lazy branches evaluate only reached operands. Direct arithmetic subscripts require int arrays. Retained `wait`, `status`, `getcpid` and `waitstatus` operations admit their arithmetic call/nullary carriers. Other `arith_call` forms, arithmetic string conversion and legacy implicit return conversion refuse. |
| `test`, `test_unary`, `test_binary`, `test_not`, `test_and`, `test_or` | Unary `-n`/`-z`/`r?`/`i?`/`p?`/`g?`/`0?`/`cpath?`, the file predicates below, binary exact-string comparisons and `=~`, with lazy Boolean composition. Only `=~` is regex matching. Tests are consumed conditions, compatible status forwarding or explicit discard, not standalone results; `-t` refuses. |
| Filesystem predicates | `-e`, `-f`, `-d`, `-r`, `-w`, `-x`, `-s`, `-L`/`-h`, `-c`, `-p`, `-k`, `-b`, `-g`, `-u`, `-G`, `-O`, `-S`, `-N`, plus binary `-nt`/`-ot`/`-ef`. Evaluate operands in source order and reject filename NUL before lookup. `-N` uses inclusive whole-second comparison; `-nt`/`-ot` retain nanoseconds and missing-side behavior; `-ef` compares device/inode. |
| `case` | Source dispatch with `==` or `=~`, not Bash case/esac. Retain the subject once, evaluate only reached patterns, execute only the first matched arm, and preserve explicit default. Admitted subject/pattern captures obey those same evaluation boundaries. |
| `match`, `matchall`, `sub`, `gsub` | Scalar captures of match/sub/gsub retain text and matched truth. Command match optionally fills a string array; matchall requires one. Private capture batches append to ordinary targets or publish after fresh scratch construction. Misses preserve ordinary targets. Conditions, legal explicit discard and compatible forwarding retain their result kind. |
| `read`, `readline` | `readline TARGET` fills a string scalar; `read TARGET` fills a string array from its retained stdin/pipeline input; `read VALUE TARGET` splits an admitted counted string on NUL. Bulk results append complete private batches or publish after retained scratch expiry. EOF truth is independent of numeric status and survives named-function forwarding. Attached reader redirects temporarily suspend the lexical pipe reader. Unsupported value operands and target types refuse. |
| `argv`, `slice`, `keys` | Argv fills publish a private string batch; argv value slices/loops are not out-array reader targets. Slice snapshots ordinal present positions of checked string/int Arrays or args into a dense typed private batch, with optional count. Numeric operands evaluate once in source order; negative bounds fail. Command `keys MAP TARGET` snapshots checked String/Int Map keys into a dense, independently owned, sorted String Array batch. Ordinary destinations append, scratch destinations expire before operands, and source/destination aliasing does not expose a partial batch. Map slicing, Array `keys` and unsupported target kinds refuse. |
| `glob`, `rglob` | Shared owned directory enumeration produces lexical absolute paths, sorts each pattern batch bytewise, preserves duplicates and publishes only after every pattern succeeds. Glob permits one basename star, literal directory prefixes and explicit leading-dot matching; rglob applies actual target regexes to basenames without an extra dotfile filter. Empty pattern lists do not enumerate. No-match succeeds; directory errors are not empty success. Ordinary targets accumulate; scratch expires before operands. |
| `cd`, `getcwd`, `mkdtemp` | Checked cwd change with ordinary handling/discard. `getcwd` and `mkdtemp [parent]` (default `/tmp`) yield counted text plus an operational status (DD#130 rule 7): caught failure publishes this attempt's empty value, while interrupted operands leave the target untouched. Creation allocates result storage before making an owner-only directory. |
| `echo`, `write`, `:` | Existing output formatting and operand effects; no-op still evaluates its words. No inferred success can hide a runtime failure. |
| `wait`, `getcpid`, `waitstatus` | Wait supplies an integer PID, not an ordinary command status, through admitted value/arithmetic forms or explicit statement discard. Its separate wait-status latch retains the reaped outcome. Omitted/nonpositive source selectors use native's current wait-any behavior; positive selectors retain runtime range checking. Public wait can reap a reader's producer without losing its private completion or replaying the result publicly. |
| `close` | One literal nonnegative i32 fd present in the retained source-FD inventory. Bare failure checks status 1; conditions, explicit discard and status forwarding preserve the result. Closing does not rebind saved invoker channels. |
| `exec` | Fd-only redirects and empty exec, including in functions and handlers. Admitted persistent targets, including arithmetic, evaluate lazily immediately before application. Operand failures propagate independently of setup handling; the whole list commits descriptor bindings and invoker channels only after successful setup, without rolling back earlier file effects. Command-bearing exec uses the retained absolute, NUL-free JSON15 target in main, named/integer functions, handlers, jobs and function-stage bodies. Authored bare names use that retained external path. Replacement preserves the current PID without another fork. Its attached redirects are temporary, arguments-first and applied one target at a time. Recoverable setup is status 1 and supports compatible handling/forwarding; discard drops it (DD130). Source argv/NUL errors (1) and exec syscall failures (127) are terminal, not inspectable results. DD139's isolated `$(exec f)` is refused, not an admitted extension. |
| `exit`, `fail`, `return`, `break`, `continue` | Current cause-based terminal routes and matching named-function returns/forwarding. Counted loop transfers use retained destinations within the executable body, including across nested reader callbacks. Readers close/wait and check producer outcomes before resuming pending return/break/continue; C-for continue executes the destination's update once. Unresolved or body-external destinations refuse, never target the nearest loop implicitly. Captures contain no return or control-flow body. |
| `attest`, `unset` | Standalone and caught scalar/Array/Map test attests retain checked subjects, owners and typed predicate reads. Collection predicates evaluate once per reached cell and stop at the first failure; empty collections pass. Scalar converting attests parse a checked String/Int source, evaluate the call-free integer RHS only on success and publish its completed Int target. The source's bytes/type stay unchanged. Caught conversion resets the target to zero before the attempt; statement conversion retains an existing target until publication. Caught truth projects to numeric status 0/1. Collection-converting, discarded and forwarded attests refuse. Cell and whole-collection unset preserve typed identity; scalar unset refuses. |
| `command_substitution` | One admitted `producer` statement: a named call, external command, eligible value builtin or permitted pipeline, with supported wrappers/redirects. Otherwise-supported word positions include binding RHSs, arguments, interpolation, collection elements, keys/indexes and test/dispatch operands. Direct integer function values and admitted value intrinsics are distinct from stdout; regex values and parser-normalized substitution sugar/chains remain admitted. Expression-keyed acquisition facts select real memory buffering or kernel storage; the consumer does not infer eligibility. Reached operands evaluate once in source order into owned values; outer condition/discard does not handle their failures. The producer executes in place and has no capture-owned bindings or control context. A named callee retains its own function scope. Eligible named-predicate conditions preserve bytes, full status and actual truth independently, publishing each completed true/false attempt even when empty. DD139 rejects anonymous lists, declarations, loops, readers and returns; moving them into a named function is source migration, not a new consumer feature. |
| `slurp_file` | Ordinary checked `$(<file)` in otherwise-admitted word positions. Evaluate the filename once in source order, render admitted integer filenames, read in-process, close successfully, then strip trailing LF and publish the owning string. Empty input succeeds; counted NUL/CR data survives. Filename NUL rejects. File-I/O errors project to source status 1 without catching operand/allocation failures or replacing the receiving value. Direct slurp capture conditions remain outside this slice. |
| Value intrinsics | Bare/defaulted `arg` and `getenv`, `argc`, `status`, `getcpid`, `waitstatus`, `len`, `strlen`, `join`, `toupper`, `tolower`, source-regex `basename`/`dirname`, and the path/regex values above use retained operand/value facts. Bare lookups keep text plus presence; defaults select on absence, not present-empty. Source getenv's counted-name/first-match adapter is distinct from the stricter public library helper. Arbitrary statement spellings and remaining intrinsic families refuse. |
| External `command`, `redirected` | Resolved external calls and temporary ordered redirects around admitted commands/readers. External, named, echo/write/no-op calls support legal discard and compatible void/status/int forwarding. Saved results survive descriptor callbacks; status retains its actual truth independently. Conditions and status forwarding handle returned setup/restoration failures as false/status 1, replacing any completed result without rolling back effects. Discard drops a recoverable setup failure (DD130); void/int forwarding still checks attached setup. Named calls retain canonical typed collection arguments. Arguments precede ordered target evaluation/application; operand/body failures remain outside redirect handling. Other redirected builtin/compound forms refuse. Stage redirects retain typed errno/public status 2; existing reader/exec paths retain their own handling. Source-FD reservations precede private allocation and survive handlers. |
| Program `exit` / `err` fields | Absent and explicitly empty handlers remain distinct. Generated private callbacks read actual globals and full incoming status. Completed writes survive; an interrupted scalar RHS stays unpublished. Uncaught operational errors in generated ERR terminate once without re-entry, continuation or an escaping host exception. No ERR attempt/recovery form. |

Other operations are explicit refusals, including
`group`, direct slurp conditions, signal operations/relevance and best-effort/ERR
attempts. Native-only `--trace` (DD138) is not a C++ capability; an `NB` note, carried as
the builtin `nb`, is refused before fact validation.
Isolated `$(exec f)`, listed in `isolated_captures`, is refused before
operation validation: its written head is the isolation word, not replacement.
DD141's named function parameters are refused before fact validation: their
leading actuals bind outside `args`, which the consumer does not model.
Pipelines and capture producers still require admitted operands and called bodies;
they do not bypass the table's self-tail, value or control-form limits.
This is a capability limit, not a new native-language rejection. No clean
buffer-backed capture is silently replaced with a taint-producing kernel read.

In-process stdout producers use an owned string buffer or seekable kernel storage,
not an implicit fork around the producer. Memory capture diverts runtime fd-1 writes without
rebinding stdout or allocating capture descriptors. Kernel capture suspends
that routing through descriptor restoration. Generated children detach copied
buffer state; parent-reader callbacks retain their parent's destination.
Completed global mutations survive; the receiving scalar is published only
after the producer and capture complete.
Source captures remove trailing LF bytes, while the raw runtime API preserves
them. NUL and CR remain ordinary counted bytes. Capture-I/O outcomes become
source status 1; callback failures and terminal exit/fail keep their own causes
and statuses. A capture creates no return, loop or reader context: its operands
read the enclosing context, while its named callee has the usual separate
function context. Background writers require an explicit wait in the owning
function if their later
bytes must be included; capture completion does not join jobs automatically.

Operand captures reuse those paths rather than a separate lowering or runtime
API. Earlier word values survive later capture effects; lazy test/dispatch
alternatives still run only when reached. A failed operand interrupts its
enclosing operation before publication, even under an outer condition or
discard. Scalar/cell replacement and private collection construction retain
their existing completion boundaries. This implements C++'s selected ordering,
not the separately pending [native word-order repair](../../notes/tasks/q-capture-hoisting-order.md).

Scalar/cell compound updates share the checked assignment-value path. Retain
the cell address and original value before evaluating the RHS, including when
that RHS replaces the whole collection. A failed computation must not insert
a previously absent cell or publish an incomplete update. Completed RHS
mutations are not rolled back. Negative Array indices fail before compound
RHS effects under DD#140.07; native's different behavior is recorded separately.
Existing arithmetic helpers preserve overflow, division and shift checks.
This does not admit compound capture conditions or create assignment results.

Substring emission decodes the producer's normalized decimal fields, not source
syntax. The existing counted-byte runtime handles negative offsets/lengths and
signed extremes without negating INT64_MIN. String scalars, Array/Map cells and
forwarded collection slots share this path; missing-cell reads do not insert.

Scalar `attest SOURCE (( TARGET = EXPR ))` uses the existing complete signed-i64
parser, including zero and INT64_MIN. Only the canonical source receives a
temporary parsed-integer view while rendering the RHS; its retained checked
type and ordinary storage do not change. Const sources, private function-local
names and repeated scratch targets reuse their existing identity/lifetime
paths. A failed parse skips the RHS and returns false/status 1 when caught,
or raises the ordinary attest failure when uncaught. Arithmetic faults remain
fatal and do not become false attest results. Completed RHS publication is
separate from the caught target's initial reset, so ERR observes the correct
prior or zero value. General arithmetic String defaults/requirements/conversion
remain outside this increment.

Named-predicate capture conditions carry captured bytes, full signed status
and actual Boolean truth separately. A forwarded reader can return false at
EOF with numeric status zero; neither that truth nor a status such as 257 or
-257 is narrowed to a process exit byte. Completed true and false attempts
publish their own output, including empty bytes. A handled attached redirect
failure completes false/status 1: failed setup binds empty output, while a
restoration failure preserves completed effects and replaces any saved success.
Capture construction/completion I/O, operand, body and terminal failures still
interrupt publication. Generic redirected conditions and compatible forwarding
retain their result outside descriptor callbacks; named calls prepare canonical
scalar/collection arguments before applying redirects. Reading fd input does
not itself force kernel stdout capture: the retained output-acquisition fact
selects transport.

Named status forwarding reuses those condition paths, then retains an owning
numeric-status/Boolean-truth pair before cleanup. Returned tests, arithmetic
predicates, negation, lazy lists and capture conditions therefore keep the
same evaluation, handling and publication boundaries as ordinary conditions.
EOF falsehood does not imply numeric zero: a reader can retain a preceding
command's nonzero status. Operand and called-body failures still interrupt,
rather than selecting a logical fallback. Logical forwarding requires a
checked named status body. Anonymous capture bodies and their results are
retired by DD139, not unsupported future forwarding forms.

Redirected integer forwarding preserves the integer, never its process-byte
projection; void forwarding creates no result. Failed setup for either remains
checked rather than fabricating an integer or status. Legal source discard
discards the command's result, not its attached setup. This bounded delivery
does not implement the pending general file-recovery policy.
Direct redirected integer-value captures remain refused at the producer's
[capture-kind defect](../../notes/tasks/bug-int-capture-redirect-switches-kind.md);
forwarding a redirected integer inside a function is a distinct admitted form.

Ordinary file slurps use `sash::read_file`, not an external command or a
stdout-capture body. Filename storage remains owned through the read. The
read itself leaves command status unchanged, and outer handling/discard
does not turn file or operand failure into successful empty output.
Source taint/attest rules remain unchanged. The native
[recoverable-file owner](../../notes/tasks/recoverable-file-failures.md)
still owns direct slurp conditions and handled partial-byte publication.

Parent readers stream concurrently rather than spool complete producer output.
When a captured named function executes a parent-reader pipeline, retained
reader facts select the parent path, not child-only stage emission.
Global updates survive; the function's loop transfers and returns cross
reader cleanup before capture publication. A direct capture of that reader
pipeline is rejected by DD139.
Retained input observations join the actual target reference, including A-E
slots; a nearby pipe is not authority for a helper's input. Nested readers
restore the outer buffered reader, and bulk reads drain its prefetched bytes.
Standalone `readline` consumes exactly one record without read-ahead and
preserves the prior scalar on read/allocation failure.

The source adapter projects ordinary temporary-redirect setup/restoration,
fd-backed bulk-read errors and unhandled attached-reader setup errors to
status 1, matching measured native behavior. Explicit discard does not
suppress attached reader setup failure. Handled reader setup failure
has false truth/status 1; callback read errors are not mistaken for failed
redirect setup. Stage redirects retain status 2 and failed exec retains 127.
Persistent fd-only exec also projects setup failure to status 1. Its source
discard does not suppress setup failure; conditions/negation can handle it.
This follows measured current native behavior, not the pending general
file-recovery policy. Success atomically rebinds saved invoker stdio, including
diagnostics and EXIT/ERR; close and empty exec leave those snapshots unchanged.
Enclosing temporary scopes restore their descriptors without reverting the
new invoker snapshots. Persistent
targets use declared-destination callbacks so all destination snapshots precede
effects without eagerly evaluating later targets.

Command-bearing exec instead uses temporary attached redirects without
rebinding invoker channels. Conditions, negation, logical handling and
compatible return forwarding can consume failed redirect setup; they do not
catch failed replacement. Source argv/NUL errors terminate with 1 and exec
syscall failures with 127, including under discard and inside ERR. Named
functions retain their enclosing child's typed error publication. The public
runtime `StageContext::exec` argument-error status remains 2.
Native's [forwarded external/exec setup defect](../../notes/tasks/bug-return-exec-redirect-setup-aborts.md)
is explicitly backlogged: DG directed keeping the correct C++ forwarding.
Native captured-predicate attached setup also still enters ERR without
publishing this attempt; the [file-failure owner](../../notes/tasks/recoverable-file-failures.md)
records that discrepancy. The corpus asserts both native differences separately.
This does not implement the pending native exec-in-stdout-capture rejection
or add a transitive consumer analysis; direct integer calls are not stdout
captures.

Two native defects remain separate: [non-executing value-read redirects panic
before IR export](../../notes/tasks/bug-read-value-literal-redirect-ice.md),
and [scalar readline can report a real error as EOF](../../notes/tasks/bug-readline-error-reported-as-eof.md).
The consumer neither claims common-contract acceptance of the crashing form
nor copies the silent EOF error.

Ordinary external jobs keep a wrapper process here; `$!` names that
wrapper. Native now execs a single external job directly and refuses a
redundant `exec cmd &` with SB4086 (journal 757);
[C++ parity](../../notes/tasks/cpp-direct-external-job-exec.md) is not
implemented yet. Command-bearing exec replaces its current process, including
inside a job's named callee; `$!` then names the replacement. Jobs do not inherit parent cleanup destinations
or run parent handlers, but they retain actual lexical positionals, locals,
collection slots and the physical pre-fork last-child PID. Permission to
read those latches remains frontend-owned. Outer discard never suppresses
argument/body failures, and main completion does not join outstanding jobs.

Two native findings remain separately owned:
[positive PID selector truncation](../../notes/tasks/bug-wait-pid-selector-truncation.md)
and [handling-branch latch loss](../../notes/tasks/bug-handling-branch-drops-latch.md).
The consumer neither truncates an out-of-range PID nor reimplements the
frontend's latch-permission analysis.

## Repeatable acceptance

These are the existing acceptance procedures. Journal 724 records the passing
IR10 adoption campaign: 160 fixtures, 246 generated executions, 245 native
shared-contract cases and 306 consumer-boundary groups, with the separate
runtime and helper controls. Historical coverage below is not remeasured.

After building the native compiler/runtime, run from `sash-cpp/`:

```sh
timeout 600 mk -p 1 CXX=g++ BUILD=build/gcc slice-test
timeout 600 mk -p 1 CXX=clang++ BUILD=build/clang CORPUS=build/generated-clang slice-test
```

`slice-test` checks consumer formatting/strict Clippy, builds the locked
consumer, and runs its boundary controls, the runtime suite, handwritten
goldens and the generated corpus. `generate` invokes the real producer under
normal taint admission and explicit syntax delegation, translates with the
selected regex helper, runs independent native
expectations, and freezes each `.sb`, `.json` and `.cpp` with a complete
manifest. A failed generation leaves the manifest incomplete.

`generated-test` compiles and executes the frozen C++, without regeneration
or hand edits. It rejects mismatched input/harness/runtime identities.
`CORPUS`, `BUILD`, `CONSUMER`, `SASH`, `SASH_RT_LIB` and `REGEX_VALIDATOR`
select explicit products; the native comparison passes its runtime through
`--runtime-lib`. Build always supplies its local regex helper; an explicit
validator selection is not overwritten. Ordinary runtime tests also pin
empty, malformed, long and unreadable input against that actual local helper.

### Historical pre-adoption coverage

The December 13 JSON9 campaign's 160 [source fixtures](../tests/generated/)
had 246 C++ executions. The following coverage and counts describe that
recorded baseline, including capture-body spellings since retired by DD139;
the migrated cohort must be measured independently:
fresh locals and typed calls, C-for continuation, four collection slot types,
snapshot versus live lookup, exact counted values, capture/status handling,
atomic target publication, source descriptors, ordered redirects, inputs,
forwarding, EXIT/ERR, regex proof/use, dispatch laziness, scratch/append
publication, evaluated templates, generated pipeline stages, isolated child
effects, large binary pipeline captures, per-stage marks, typed failed exec,
source-order selection, child-local argument/body failures, arguments-first
ordering independent of native timing observations, sequential target/open
failure, handled redirect errors, counted string defaults, exact standalone
reads, nested streaming readers, reader truth/status forwarding, complete-batch publication,
counted transfers, producer-before-return failure checks, terminal cleanup,
job/PID ownership, inherited lexical inputs, distinct wait/ordinary statuses,
public wait before reader completion, job/foreground redirect failures,
persistent descriptor transactions, close handling/forwarding, saved-channel
rebinding, nested temporary scopes, checked persistent setup under discard,
lazy target failures, resolved bare-name exec, general replacement and actual
main/job/stage PID preservation, attached setup forwarding, terminal NUL/exec
failures and operational failure inside generated ERR. General captures add
nested/structured bodies, repeated private entry, anonymous return/forwarding,
reader isolation, waited jobs, closed stdout, exact binary bytes and
failure/terminal publication boundaries. Buffer fixtures add real memory
transport, mixed memory/kernel nesting, child detachment, parent-reader
output, closed-stdout operation and the same publication boundaries.
Operand fixtures add stable earlier values across later effects, reached-only
lazy captures, typed integer results versus stdout, captured keys/indexes,
lexical inputs, child isolation and seven failure/publication routes.
Predicate fixtures add independent bytes/truth/full status, false-with-zero
EOF forwarding, completed-empty publication, while/until/logical/negated
consumers, lexical and child contexts, redirected collection calls, retained
true/false results and four interrupted publication routes.
Slurp fixtures add empty/LF-only and multichunk binary files, integer filenames,
once-only ordered filename effects, lexical slot/nested captures, preserved
status and seven completion/failure routes.
Core/collection fixtures add complete scalar lookups, counted source-name
lookup behavior, string/shape helpers, splat dispositions, typed list
construction/append, sparse slices, argv fills/iteration, unset, ordinal
mutation during Array loops and lazy scalar/collection test attests.
Filesystem fixtures add predicates, path values/cwd/temporary directories,
glob/rglob, mixed literal-star lists, scratch expiry and failed-batch
nonpublication.
Compound fixtures add scalar/cell String and Int append, normalized arithmetic
cell updates, retained keys/old values across RHS mutations and eleven failure
routes. Substring fixtures distinguish omitted/empty/zero lengths and retain
negative bounds, signed extremes, counted NUL/high bytes and typed cell reads.
Pair-conversion and Keys fixtures add dense/empty/sparse pairs, duplicate and
empty keys, odd-tail dispositions, forwarded/swapped slots, function arguments,
forced reads, scratch revisits and seven required-conversion failure routes.
They pin source preservation, complete-only replacement, append versus snapshot
ownership, default diagnostics and ERR-visible publication state.
Scalar-conversion fixtures add signed extrema, zero, invalid input, const
sources, prior-target reads, repeated scratch construction and named/capture
contexts. They pin caught zeroing, source-only substitution and its scope,
delayed publication, arithmetic-fault precedence and uncaught helper-body
failure.
Readability fixtures pin lexical source spellings, direct expressions and fixed
lists, natural signatures/conditions/loop headers and needed-only transfer
machinery. Lazy/effectful headers, counted destinations and reader callbacks
retain independent execution expectations alongside those shape assertions.
The inert report also pins the complete ordinary source shape. Simple
reader conditions and streaming headers render directly; scratch attempts
retain fresh setup, and discarded verdicts do not discard the read.
A producer/consumer handshake distinguishes streaming from eager spooling;
large output and early-close SIGPIPE are also asserted.
245 executions also run natively; the target-specific regex fixture
has independent C++ expectations instead. Assertions in [generated.py](../tests/generated.py)
are independent expected bytes/status/file state, not regenerated goldens.
Only native collection-order chunks are normalized; C++ order is asserted.
Five fixtures have explicit native-only file-state expectations for its
pending ordering repair: `redirect-argument-order`, `redirect-partial-order`,
`pipeline-redirect-before-arguments` and
`pipeline-redirect-builtin-arguments`, plus `exec-argument-order`. Their C++
expectations enforce DG's rule. `exec-setup` separately asserts native's
premature ERR entry at forwarded setup failure and C++'s required continuation.
`operand-order` also has an explicit native stdout expectation for the pending
word-order repair; C++ retains earlier values rather than copying native's
capture hoisting.
`predicate-capture-redirects` independently asserts the native argument-order
discrepancy while retaining C++'s required earlier value.
`collection-iteration` independently asserts native insertion-order traversal
and C++ sorted storage under the same source-ordinal loop rule; the public
live-key range is not substituted for that source rule.
`compound-order` separately retains the native scalar append ordering defect;
C++ snapshots the earlier values. `compound-failure`'s negative-index route
asserts C++'s DD#140.07 refusal before RHS effects and native's completed negative
cell store as distinct target expectations.
`collection-pairs` separately asserts the native
[sparse-conversion defect](../../notes/tasks/bug-map-from-sparse-array.md);
C++ pairs present elements rather than reading missing numeric indices.
`collection-keys` retains the intentional native-versus-sorted snapshot order.
The [quoted empty-key literal loss](../../notes/tasks/bug-map-literal-drops-elements.md)
occurs before JSON export; the Keys fixture supplies that key through an explicit
cell store, without claiming a producer repair.
The named native defect expectations are not common-contract agreement; the
collection-order and negative-index differences are intentional. No blanket
skip or output normalization conceals the differences.

The preceding Linux GCC, Clang and real arm64 Apple Clang/libc++ campaigns
each admitted literals with their actual helper, then executed their frozen
corpus. The preceding GNU ASan campaign generated and executed its own corpus.
External fixture paths must exist on each execution host;
the fixtures use shared `/usr/bin/printf`, `/usr/bin/true`, `/bin/cat` and
`/bin/test` paths.
That harness had 307 boundary-control groups and four
actual-helper I/O controls. The runtime had 106 groups.
The recorded ordinary GCC 9.4.0/C++17 run covers those counts and all 160
fixtures; no new Clang, Apple or sanitizer run is claimed.
[Journal 724.101](../../notes/journal/724.101-readable-output-acceptance.md)
records integrated readability acceptance, the complete generated report,
direct reader headers and five independently compiled regression controls.
The coupled native/C scalar-reader repair makes truth describe the current
input and preserves earlier command checking.
[Journal 724.099](../../notes/journal/724.099-structured-control-emission.md)
records the preceding structured-control rendering, three original-emitter shape failures
and four independently compiled control-flow regressions.
[Journal 724.098](../../notes/journal/724.098-expression-first-emission.md)
records the preceding expression-first increment;
[journal 724.097](../../notes/journal/724.097-readable-source-names.md) and
[journal 724.096](../../notes/journal/724.096-readable-oracle-rehabilitation.md)
record source names and shared support. These increments and the integrated
review close the rehabilitation, not whole-language or platform completion.
[Journal 724.095](../../notes/journal/724.095-scalar-converting-attests.md)
records the earlier scalar converting attests, original-consumer refusals and six compiled
regression mechanisms, plus the coupled native minimum/type-check repairs.
The first scope-restoration control was ineffective; the corrected permanent
fixture changes Int source storage after the attest and detects the stale view.
All 148 predecessor JSON inputs reproduce their frozen C++ exactly with silent
`--check`; their manifest, 444 payloads and 148 executable identities are preserved.
[Journal 724.093](../../notes/journal/724.093-map-pairs-and-keys.md)
records the preceding pairwise Map conversion and command Keys, original-consumer refusals
and eight compiled regression mechanisms. Its original four-versus-five
early-publication prediction mismatch and corrected confirmation are retained.
That campaign preserved its 144 predecessor JSON inputs with exact C++ and
silent `--check`, plus their manifest, 432 payloads and 144 executable identities.
[Journal 724.092](../../notes/journal/724.092-compound-updates-and-substrings.md)
records the preceding compound/substring emission, frozen-before refusals and
five compiled regression mechanisms, including the corrected early-publication
prediction.
That campaign preserved its 139 predecessor JSON inputs, manifest, payloads
and executable identities.
[Journal 724.091](../../notes/journal/724.091-core-collections-filesystems.md)
records the preceding core increment, three coupled native repairs, compiled
consumer/runtime loss controls and ten calibrated directory-fault injections with
ownership-checker controls. The earlier accepted producer and the final native
compiler retain separate identities; the frozen corpus is not relabeled.
[Journal 724.088](../../notes/journal/724.088-source-handler-admission.md) records
the earlier handler-input dependency removal. Its 119 frozen inputs preserve
exact C++ bytes and silent `--check` with the eight native execution-evidence
arrays empty, retaining canonical source exec targets. This does not make
the producer native-free or replace its required safety checks.
Five compiled runtime and three consumer mutations pin whole-file draining,
counted data, filename NUL, reserved descriptors, checked close, source LF
trimming, status projection and once-only filename evaluation. The frozen old
consumer refuses all three final slurp fixtures.
[Journal 724.072](../../notes/journal/724.072-ordinary-file-slurps.md) records
the four-platform cohort, coupled native NUL-path repair and removal of a
vacuous partial-pipeline assertion. Consumer read errors still throw rather
than return a partial `PipelineCapture`; no runtime contract was changed to
make that discarded control fail.
Six earlier independently compiled consumer mechanisms fail nine selected permanent
predicate assertions: numeric-zero truth, narrowed status, redirected
truth/status conflation, early publication on four interrupted routes,
missing until status projection and loss of a redirected true result.
The frozen old consumer refuses all six final predicate fixtures.
[Journal 724.071](../../notes/journal/724.071-predicate-capture-conditions.md)
records the final four-platform cohort, unchanged native gate and the
coupled until repair.
Four earlier independently compiled consumer mutations fail the permanent operand
assertions: reversed arguments, eager test junctions, unchecked kernel outcome
and early scalar publication. The frozen old consumer refuses the five final
operand fixtures. [Journal 724.070](../../notes/journal/724.070-ordered-operand-captures.md)
records their acceptance, portable-path correction and unchanged native gate.
Five earlier runtime mutations
pin memory diversion/restoration, kernel suspension, child detachment and
parent-reader ownership. A compiled consumer substitution of kernel storage
for a buffer fails the permanent storage guard. That increment's frozen old
consumer refuses its five buffer fixtures.
[Journal 724.069](../../notes/journal/724.069-compiler-managed-buffer-captures.md)
records this delivery and the coupled native/C single-echo completion repair:
four new specs fail against both the old compiler and a compiled reversion.
Three earlier runtime and four consumer compiled mutations pin capture-I/O
isolation/status, anonymous return ownership, source LF trimming and the exact
then-current operand-capture refusal. That refusal control is superseded by
the operand delivery and its behavioral controls above.
`mk -p 1 generated-fault-test` adds Linux-only, unsanitized capture storage
faults against both generated and native programs: creation, restoration,
rewind, drain and EINTR retry. It also runs the buffer fixture under armed
memfd failure, requiring zero capture-storage calls and exact successful output.
Three earlier negative controls prove the harness
rejects an ineffective injection, injection at initial binding instead of
restoration, and a false successful status.
The same target also calibrates seven generated file-read faults: open EIO/EINTR,
first and EOF-confirmation read EIO/EINTR, and final close EIO. It requires
complete publication or exact unchanged-target ERR output and verifies no
extra process or pipe is used.
[Journal 724.068](../../notes/journal/724.068-general-kernel-captures.md) records
that increment's acceptance, all seven frozen-before fixture refusals and the
structural-keys admission regression repaired during implementation.
Seven earlier runtime and four emitter compiled mutations
pin replacement's terminality, typed child publication, actual PID preservation,
argument/target ordering, forwarded setup and generated ERR failure handling.
[Journal 724.067](../../notes/journal/724.067-process-replacement-and-generated-err.md)
records those controls, the matched frozen-before refusals and ERR abort,
the strengthened NUL assertion and 94-group runtime acceptance.
Nine earlier independently compiled controls pin lazy
runtime evaluation/failure boundaries, command/stage/reader emission order
and resolved exec-target retention/source joins.
[Journal 724.066](../../notes/journal/724.066-ordered-redirects-and-exec-targets.md)
records those controls and their original 92-group runtime acceptance.
Eleven earlier compiled controls pin the
persistent transaction, atomic channel replacement, final handler cleanup,
close checking/inventory, setup status and the then-current target refusal;
[journal 724.065](../../notes/journal/724.065-persistent-descriptors.md)
records the corrected controls and frozen-before refusals.
Eight earlier independently compiled controls pin jobs,
wait state, inherited inputs/PIDs and ordinary redirect error projection;
[journal 724.064](../../notes/journal/724.064-generated-jobs-and-wait-latches.md)
records their evidence. Ten earlier compiled controls pin the
reader increment; [journal 724.063](../../notes/journal/724.063-generated-parent-readers.md)
records their original frozen-input provenance and the final portable-fixture
acceptance. Four earlier compiled consumer controls, two runtime
controls and two native metadata controls pin the redirect extension; see
[journal 724.062](../../notes/journal/724.062-generated-stage-redirects.md).
Eight earlier compiled runtime mutations, six frozen-before
mark refusals and two matching old-consumer/runtime behavioral failures pin
the stage-mark extension; see
[journal 724.061](../../notes/journal/724.061-generated-stage-marks.md).
Five earlier private runtime mutations, two independent
metadata reversions, a parent-argument emitter mutation and frozen-before
consumer refusals pin the generated-stage increment; see
[journal 724.060](../../notes/journal/724.060-concurrent-generated-stages.md).
[Journal 724.057](../../notes/journal/724.057-target-regex-alignment.md) retains
the regex extension's ten compiled controls and two frontend reversions;
[journal 724.055](../../notes/journal/724.055-first-generated-cpp-slice.md)
retains the original first-slice evidence.
Runtime support beyond this manifest remains independently owned by the
[roadmap](../../notes/tasks/cpp-current-main-roadmap.md).
