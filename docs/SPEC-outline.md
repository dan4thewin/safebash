1. Language model
    1. Statements perform actions; expressions yield values. Bindings, mutations, dispatch and `if`/loop statements have no result.
    2. Scalar values, boolean verdicts and command statuses are distinct.
    3. Static code and command identities; no runtime evaluation, source inclusion, aliases or name indirection.
    4. Fixed semantics; no runtime shell options.
    5. No implicit word splitting, environment-variable bindings or argument globbing.
2. Source and words
    1. UTF-8 source; runtime strings may contain arbitrary bytes.
    2. Names: `[A-Za-z_][A-Za-z0-9_]*`; reserved keywords, builtins and intrinsics excluded. `__` is available.
    3. Single quotes are literal; double quotes interpolate. Adjacent fragments concatenate.
    4. Comments start with `#` at source start or after space, tab or newline; run to newline.
        1. A hash glued to `; & | < > (` is an error; expansion closers are not included.
    5. Separate ordinary statements with newline or `;`; completed whole-statement closers need no extra separator.
        1. A closer within a value does not end its containing statement.
    6. Backslash is literal except in `$'...'` and line continuation.
        1. Unquoted or double-quoted backslash-newline disappears; final unquoted backslash disappears.
        2. C-string escapes: `\n \t \r \a \b \e \E \f \v \\ \' \"`.
        3. `\x`: one or two hex digits, at most `7f`; NUL is `\x00`.
        4. `\u`/`\U`: up to four/eight hex digits; valid Unicode scalar, encoded as UTF-8.
        5. Missing digits, invalid scalars, octal escapes and `\c` forms reject; unknown nonnumeric escapes retain backslash.
        6. C-strings also expand inside double quotes.
    7. A dollar starting no recognized word expansion is literal; malformed recognized expansions reject.
3. Values and bindings
    1. Scalars: `str` and signed 64-bit `int`; no implicit string/integer coercion.
        1. Quoting renders an integer as a string.
        2. A new bare numeric-word binding is a string; an integer target accepts an integer literal.
    2. Strings retain interior NUL; lengths and substring positions count bytes.
    3. Authored integers: decimal, `0x`, `0o`, `0b`; valid digits and range required.
        1. Decimal leading zeros reject except `0`; output is decimal.
    4. Declare with `str NAME[=VALUE]` or `int NAME[=VALUE]`; `const` freezes a scalar's value.
    5. First binding fixes type; no redeclaration or shadowing.
    6. Meaningful scalar zeros: `""`, `0`; known but unwritten paths receive them. Unknown names reject.
        1. Names bash defines or imports (`RANDOM`, `IFS`, `HOME`, `PATH`, …) have no special meaning: a read rejects with that note unless every path to it has assigned the name, and an assigned one is an ordinary variable.
    7. Every named binding needs a read. `_` is a repeatable, unreadable discard target.
        1. Each discard site is independent; scalar/list sinks may have different types, and RHS checks/effects still run.
    8. `NAME=VALUE` assigns; assignment replaces, string `+=` concatenates and integer mutation calculates.
        1. Declaration cannot append; append requires an existing mutable target.
        2. Binding values absorb metacharacters as word text.
        3. Binding lists require a separator before the following statement; bindings execute in order.
    9. Main-scope bindings are globals.
4. Scalar expansion
    1. `$x`/`${x}` read a scalar.
    2. Scalar expansion never splits. A quoted word is one string.
    3. Reached words and components evaluate left-to-right; earlier values survive later effects.
    4. Dispositions specify empty/default behavior and preserve the subject's type.
        1. `:-WORD`: default on meaningful zero in word context; integer subjects require an integer-literal default.
        2. String `:?MESSAGE`: require nonempty; otherwise abort.
        3. `:~`: omit an empty string in a list position; integer zero remains `"0"`.
        4. Defaults/messages are literal-only; a literal dollar requires a wholly single-quoted operand.
        5. Omitted or empty `:?` text generates a subject-and-reason diagnostic; nonempty custom text is retained.
    5. Braceless `:-`/`:?`/`:~` work unquoted; use braces for interpolation, bounded concatenation or operand whitespace.
5. Commands and output
    1. A command has a fixed head followed by argument words; arguments retain connector/redirection syntax.
    2. `echo` joins arguments with spaces and adds newline; `write` omits newline. Neither takes flags.
    3. Bare or redirect-only `:` is a successful noop; use `_=` or `array _=(...)` for value/list disposal.
        1. ERR-owned `: VOID_FUNCTION ARG...` attempts one call; it is a resultless statement, not operand disposal.
    4. `cd DIRECTORY` takes exactly one directory.
    5. External command heads resolve to absolute executable regular-file paths at compilation.
        1. Bare names use compile-time `PATH`, skipping relative entries; relative command paths and runtime head expansion reject.
        2. No runtime `PATH` search; explicit `/usr/bin/env` may delegate lookup or per-command environment changes.
    6. External arguments containing interior NUL abort rather than truncate.
6. Results and failure handling
    1. Void operations supply no result.
    2. Operational status zero means success; unhandled, undiscarded failure aborts.
    3. Boolean verdicts, nonvoid function results and lookup-presence statuses require explicit consumption or discard.
    4. Conditions consume boolean/status results, not integer values, void calls, bindings or control-flow statements.
        1. Redirects do not change result kind.
    5. `!` consumes and inverts one boolean/status result; its result must itself be consumed.
    6. `- COMMAND` discards that eligible command/call result only.
        1. No reach into operand evaluation or called bodies; fatal faults remain fatal.
        2. No prefix on assignments (SB4076, with any value), mutations, resultless control flow, declarations or control transfers.
        3. A discarded result cannot also be consumed: not as a condition, a consumed `&&`/`||` operand or a `return` producer (SB4084), nor as a capture condition (SB4025). A pipeline with `-` on every stage has nothing left to consume.
        4. No `!` combined with `-` on the same unit.
    7. Reject known result-only unused work, even with explicit discard; retain useful effects and uncertain cases.
        1. `:` does not make an otherwise pointless enclosing test useful.
    8. `$?` is available only first in a branch entered on a caught failure (`else`, an `elif` condition, `||`'s right side, an `until` body) or at ERR/EXIT entry.
        1. The failure must be a function call's or external command's own, not negated; success branches, loop-repeated positions and later statements have no status (SB5012).
    9. Recoverability follows cause and available recovery state, not setup position or missing handling syntax.
        1. Ordinary path-specific I/O failures are recoverable; fork, heap and arithmetic faults are fatal.
        2. Ordinary result handling does not reach operand/body failures; ERR-owned attempts have the explicit boundary below.
7. Tests and control flow
    1. Boolean `[[...]]`: explicit tests, lazy conjunction/disjunction and negation.
        1. String `==`/`!=` are exact; `<`/`>` use unsigned-byte ordering; quotes do not change comparison semantics.
        2. String operands must be strings; numerical comparisons use arithmetic.
        3. `-n`/`-z` test nonempty/empty; no implicit nonempty test or `=` equality.
        4. `i?` tests integer validity; `p?`/`g?` test nonempty ASCII printable/graphical strings. `0?` tests for NUL in counted contents, false on empty.
        5. `cpath?` tests conservative absolute-path spelling, without normalization or filesystem lookup.
            1. Exactly one leading `/`, single separators, ASCII letters/digits/`.`/`_`/`-` in components; no `.` or `..` component or component-leading `-`.
            2. Root and one trailing slash are valid; all other bytes, including NUL, are rejected.
            3. No existence, file-type, authorization, symlink-containment or arbitrary downstream-interpreter guarantee.
        6. Filename predicates return false before lookup on NUL in any pathname operand, including either operand of `-nt`/`-ot`/`-ef`.
            1. File-age tests use strict nanosecond timestamps; `-ef` compares device/inode identity.
        7. Written-static vacuous string tests reject; variables are not constant-propagated for this rule. File tests remain runtime tests.
        8. Comparison operands absorb metacharacters as word text.
        9. Glued comparison operators require a left operand beginning `$`; otherwise separate operands/operators.
    2. `if COND { ... } [elif COND { ... }]* [else { ... }]`; `else if` nests another `if`.
        1. Next-line `else`/`elif` may cross blank/comment lines, not `;` or another statement.
    3. `while COND { ... }`, `until COND { ... }`, `for NAME in ITEMS { ... }`, `for ((INIT; COND; STEP)) { ... }`.
        1. Word-list `for` requires `in` and a written source item; no semicolon before `in`.
        2. Runtime-empty data is legal; an empty string is one item.
        3. `break [N]`/`continue [N]` target enclosing loops in the current body.
    4. Block rules
        1. `then`/`fi` and `do`/`done` are equivalent delimiters; do not mix delimiter styles within a construct.
        2. Conditions must exist and hold one status producer: a command, a pipeline ending in one, or an `&&`/`||` list of them; never a `;` list, loop, `if` or control transfer (SB4083).
        3. Control-flow bodies introduce no scope or subshell; ordinary loop bindings survive the loop.
        4. Ordinary `const` is scalar-only and unavailable in loop bodies.
    5. `&&`/`||` short-circuit; do not mix them at one list level.
        1. Short-circuited operands do not evaluate.
        2. Left/middle clauses and a consumed tail must supply results; an unconsumed final action need not, and may be a control transfer but not a loop or `if`.
        3. `cmd && { ... }` is `if cmd { ... }`; `cmd || { ... }` is `if cmd { } else { ... }`.
        4. No standalone command groups or subshell groups (SB4082).
    6. Bracketed tests/arithmetic allow newlines and comments; an owed operand permits continuation.
8. Arithmetic and string operations
    1. Integer arithmetic, bitwise operations, comparisons, lazy logic and ternaries.
    2. `((...))` statements mutate without a value/status; bare tests and calculations reject. `$((...))` evaluates without mutation.
        1. Arithmetic values use `$((...))`, not an unwrapped expression.
    3. Arithmetic conditions are truth values: comparisons, or `&&`/`||`/`!` over truth values, including ternary parts and a comma's final part; compare integers explicitly (`(( n != 0 ))`).
        1. Statement commas contain only mutations.
        2. Condition commas permit mutation preludes followed by one truth value.
        3. Postfix `++`/`--` are statement-only; prefix forms and writes used as values reject.
    4. String-to-integer reads require `:-N` or `:?MESSAGE`.
        1. Runtime conversion accepts complete, representable prefixed integers and leading-zero decimal strings.
        2. Invalid, empty, partial or out-of-range conversion selects the fallback or aborts.
        3. `:-N` requires a canonical decimal fallback; `i?` checks validity but does not replace the disposition.
    5. String operations: `strlen VALUE`, `toupper VALUE`, `tolower VALUE`, `basename VALUE`, `dirname VALUE`, `${x:OFFSET:LENGTH}`.
        1. Every string operand must be a string; quote integers explicitly.
        2. Substrings require braces.
    6. Overflow, zero division and negative shifts are fatal; no silent wrap or substitute result.
        1. Literal-expression-proven zero divisors and negative shifts reject, including in dead branches.
        2. Proven overflow remains a runtime fault; minimum integer modulo `-1` is zero.
        3. Shift counts are nonnegative, not masked; large left shifts yield zero, right shifts sign-fill.
9. Collections
    1. Arrays have integer keys; maps have string keys. Elements are uniformly strings or integers.
        1. First binding fixes collection kind as well as element type.
    2. Declarations: `array`, `map`, `int array`, `int map`.
        1. `array a=(VALUE...)`; `map m=([KEY]=VALUE...)`; omitted initializers give empty collections.
        2. Collection introduction requires its keyword or an unambiguous auto-declaring filler.
    3. Arrays may be sparse; `len COLLECTION` counts present entries. Missing cells yield their element-type zero.
        1. Known but unwritten collection paths receive an empty collection.
    4. `$a[K]`/`${a[K]}` read one cell; scalar dispositions apply unchanged.
        1. Direct subscript keys are one ordinary operand word, including adjacent fragments, interpolation, punctuation and nested expansions.
        2. Bare identifiers are literal map keys, not variable reads.
        3. Bare decimal indices are nonnegative and fit `int`; numeric map keys require quoting.
        4. No implicit arithmetic or implicit variable/cell reads; `i+1` and `a[0]` are literal string keys. Quote spaces or an empty key.
        5. In arithmetic, bare `a[EXPR]` accesses an integer-array location using an arithmetic index; dollar-prefixed subscripts import values only.
            1. Bare `m["KEY"]` accesses an integer-map location; the whole key must be quoted. Partial quoting does not select this grammar.
            2. Dollar/braced imports keep their operand-word keys inside arithmetic; string cells still require explicit conversion.
    5. Assignment replaces; array `+=` appends an array-shaped value. No map append.
        1. Whole-value shape must match the target; scalar assignment cannot create a collection.
        2. `unset` clears a declared collection or removes a cell; missing cells are harmless. Scalars cannot be unset.
            1. `unset NAME[KEY]` uses a static collection name and the ordinary key/index grammar and types, including runtime values.
            2. All keys are evaluated once, left to right, and retained before the command applies any deletion or clear.
            3. Deletion changes the current collection but does not read or validate its contents; the key remains an ordinary checked read.
    6. `@a`/`@m` splat collection values into separate words; splats cannot be quoted.
        1. Named-collection iteration uses a sole bare splat.
            1. The binder takes the element type, as if assigned from the current cell; an existing binder of the other type rejects.
        2. External-command collection splats require an explicit empty disposition, regardless of earlier guards.
        3. `@{a:-WORD}` supplies exactly one literal argument when empty, including an empty argument.
        4. `@{a:?MESSAGE}` aborts when empty; `@{a:~}` supplies zero arguments.
        5. Braceless dispositions also work: `@a:-WORD`, `@a:?MESSAGE`, `@a:~`.
    7. `join COLLECTION [SEPARATOR]` produces one string; the separator is an ordinary string value, evaluated before the collection is read, default one space, empty means concatenate.
        1. Join collections explicitly for echo.
    8. Array-to-map assignment reads key/value pairs and requires an odd-tail disposition.
        1. `@{a:-KEY}` makes the trailing item the value of literal `KEY`.
        2. `@{a:?MESSAGE}` aborts on odd count; `@{a:~}` drops the tail.
        3. Empty array produces empty map. Map-to-array conversion requires explicit traversal.
        4. String array to string map only; declare with `map m=@a:DISP` or replace with `m=@a:DISP`. The source stays unchanged.
        5. Duplicate keys keep the last value; replacement removes old keys.
        6. Publish only a complete conversion: failure preserves an existing map; a new map or scratch instance remains empty.
10. Functions and calls
    1. `fn NAME { ... }`; `NAME() { ... }` and `function NAME { ... }` are aliases.
        1. Call with `NAME ARG...`.
    2. Exactly one global, hoisted definition per name, directly in the main statement list; no replacement or overloading.
    3. Named functions can access globals, not caller locals.
        1. Each invocation initializes newly owned locals to meaningful zeros; globals, arguments and collection parameters retain their state.
        2. Named bodies start without caller-status permission.
    4. Function arguments form immutable, zero-indexed `args`.
        1. `$1` denotes `args[0]`; `$#` denotes `len args`; `$0` remains the program name.
        2. No writes to `args`; use `@args`, cell reads, `len` or `join`.
        3. Bare external `@args` requires a statically guaranteed argument.
        4. Named parameters, `fn NAME(a, b)`, bind the leading scalar actuals as immutable, clean, private bindings and never enter `args`, which holds the rest. Their function cannot read `$N`, `${N…}` or `$#`.
        5. Each call gives every named parameter one fixed-size actual; there are no default, optional or keyword parameters.
    5. One inferred scalar-argument contract per function.
        1. Literal positions are contiguous: required prefix, then optional tail.
        2. Bare/`:?` reads require a position; only `:-`/`:~` reads make it optional. Mixed classifications reject.
        3. Whole-argument use or dynamic indexing makes the function variadic; counting alone does not.
        4. Runtime-sized splats/elisions require a variadic callee and a guaranteed fixed prefix.
        5. A named parameter is `int` or `str`, annotated for all or none. Unannotated, its calls decide it; body uses never do.
    6. Unannotated functions return void or status; `-> int` declares an integer result.
        1. Bare `return` and fall-through supply no result.
        2. Every returning nonvoid path supplies the declared/inferred kind; constant results, including zero, are legal.
        3. No implicit last-command return; `return PRODUCER` forwards a compatible kind, including through redirects.
        4. Numeric return operands must be integers; string conversion is explicit.
        5. Integer producers work as `(f ...)` arithmetic calls, not status predicates.
            1. The first word decides: a group starting with a function or compiler-owned name is a call, so `(f - 1)` rejects and `((f) - 1)` subtracts. Another name is grouping; followed by an operand, it is an unknown function.
            2. Whitespace separates arguments, each one integer: a number with its attached sign, a variable, cell or expansion, or a parenthesized expression or call. Integers bind int parameters directly and cannot feed `str` ones.
            3. `len`/`strlen` take one word, never a parenthesized group.
        6. Bare arithmetic names must resolve to bindings or valid nullary integer calls.
    7. Self-tail calls repeat with fresh locals; other recursion rejects. Collection-slot tail rebinding is unsupported.
        1. Evaluate arguments before rebinding the next invocation's arguments/slots.
    8. Scalar arguments precede up to five collection identities, written `=name`, bound as `A` through `E`.
        1. Quoted `=name` is scalar text. A slot aliases the actual collection and preserves immutability.
        2. One collection count and array/map plus string/int signature across every call and forwarding path.
        3. Identities must be distinct and cannot alias a global named by the callee or its transitive callees.
        4. Conditional access, writes, validation, metadata and identity forwarding all count.
        5. Passing identity is not a value read; actual reads count, and write-only outputs still require a reader.
        6. Well-typed whole-collection assignment and array append update the actual's contents without rebinding identity; map append, slot declarations and scalar replacement reject.
        7. Array-to-map conversion resolves both source and destination slots, including forwarding; readonly actuals stay readonly.
11. Captures
    1. `$(...)` captures stdout unless its direct producer yields a typed value.
    2. Value intrinsics occupy their own direct capture, not arbitrary statement positions; a statusless value capture cannot use `-`.
        1. Capturing a value does not create a separate status to discard.
        2. `$(status)` is the keyword form of `$?`; direct getters use the surrounding context.
    3. Integer producers work as `$(f ...)` values.
        1. An integer-producer capture always consumes its integer, including through redirects; stdout remains an ordinary side effect.
    4. A capture holds exactly one producer: a function call, external command, pipeline, value builtin, `$(<PATH)` or `$(exec f ...)`.
        1. Pipeline stages are function calls, externals, `echo`, `write` or `:`; redirects and a leading `-`/`!` keep their meanings.
        2. Everything else rejects, naming the repair: declarations, assignments, lists, compound commands, loops, tests, attest, jobs, effect builtins and empty `$()`.
        3. A capture is not a body: no scope, status, latch, loop, tail or return context; operands, including `$?` and `$!`, read the surrounding context.
        4. `$(f ...)` runs `f` in this process; its permitted effects persist, and `f` starts its own fresh contexts.
        5. `$(exec f ...)` forks: the child evaluates the operands and runs `f`; only tainted output and an external-like status return, reaped privately. Integer functions reject.
        6. An enclosing operation's handling/discard does not reach into its operand captures.
        7. Process-replacing `exec` is forbidden in captured functions and their callees; descriptor-only `exec` and ordinary externals remain legal.
        8. A potentially connected writer is required after redirects.
    5. No stdout/file-capture word-splitting iteration.
12. Input, process and generated values
    1. `readline SCALAR` consumes one newline-delimited record, removing the delimiter and preserving other bytes.
        1. Ordinary scalar targets replace.
    2. `read [SOURCE] ARRAY` consumes stdin, or splits scalar `SOURCE`, on NUL only.
        1. Bulk read is not a while/until condition, including through a pipeline.
    3. Readers take no flags; input acquisition and result handling do not imply validation.
    4. `$(<PATH)` reads a file directly; uncaught read failure aborts before assignment.
    5. Program arguments are indexed from zero; `$(argc)` includes argument zero.
        1. `argv [INDEX] ARRAY` supplies the tail, default index zero, beyond-end empty.
        2. `$(argv [INDEX])` is a source splat only as the sole `for` source.
        3. `$1` and `$#` are function-only; program arguments use the explicit intrinsics.
    6. `$(arg INDEX [DEFAULT])` reads one program argument; `$(getenv NAME [DEFAULT])` reads one environment name.
        1. Without a default: string plus presence status; present-empty succeeds, absent returns empty and false.
        2. Explicit presence handling or discard is mandatory: `$(- arg INDEX)` / `$(- getenv NAME)` discard only status. Using the string is not handling.
        3. With a default: only the selected string; absence selects the default, present-empty never does. No status remains to test or discard.
            1. The default is an ordinary string argument: variables, cells, composed words and calls follow normal type/taint rules; quote integers explicitly.
            2. Evaluate and retain the name/index and default left-to-right before lookup, even when the input is present. Use bare lookup with `||` for a lazy fallback.
        4. Argument-index literals are nonnegative decimal digits, leading zeros allowed; computed indices are integers. Malformed/negative indices remain errors, default or not.
    7. Both `keys` forms snapshot keys in map iteration order; `$(keys MAP)` is legal only as the sole `for` source and snapshots once at loop entry.
        1. Visit each captured key once; source-map insertion, deletion, reinsertion, clearing or replacement does not change that sequence.
        2. Explicit value lookups in the body read the current map, with ordinary missing-cell behavior.
        3. `keys MAP ARRAY` supplies the same independent key snapshot to its destination.
    8. Process/environment values: `getpid` (also `$$`), `getppid`, `getcwd`, `epochseconds`, `epochuseconds` (integer Unix wall-clock microseconds), `random`.
        1. `getcwd` has operational status, as `mkdtemp` does: a removed or unreachable directory fails, a handled failure supplies empty text, and an unchecked one aborts before assignment.
    9. `$(mkdtemp [DIR])` atomically creates a new owner-only directory under `DIR` (default `/tmp`) and returns its absolute pathname.
        1. `DIR` is an ordinary checked string evaluated once; anchor relative parents after operand evaluation without collapsing symlinks or `..`.
        2. Empty/NUL-bearing or unusable parents fail; no parent creation, name template or `TMPDIR` use. Retry collisions, never adopt an existing object or fall back to another directory.
        3. Creation has operational status; unchecked failure aborts before assignment.
        4. A handled recoverable failure supplies empty text and failure, never an old pathname; fatal faults remain fatal.
13. Taint and attestation
    1. Taint tracks unresolved external input on values and live bindings.
    2. Environment, program arguments, descriptor reads and kernel-backed captures introduce taint, including builtin-only pipes.
    3. Literals, clean arithmetic, managed process values, generated `mkdtemp` paths and clean function arguments are clean; memory copies introduce no new taint and erase none.
    4. Every value read is checked, not just external-command arguments; ordinary use requires legal validation or an explicit forced read.
        1. Literal elements, appends and cell writes require clean values.
        2. Passing scalar arguments is a value read; `args` is clean and permits no attest-all.
        3. Lookup handling, discard and defaults do not clear taint; value validation does not handle bare-lookup presence.
    5. `attest SUBJECT [[ PREDICATE ]]` validates unchanged data; unary shorthand and collection-wide forms share the predicate rules.
        1. `attest ELEMENT in ARRAY [[...]]`; `attest KEY VALUE in MAP [[...]]`; binders are predicate-local.
        2. `attest SUBJECT OP` applies unary `OP`; collection shorthand applies it to every binder, including both map binders.
        3. Every subject/binder must be tested, on the left of binary tests; other inputs must be clean.
        4. No captures, intrinsic calls, substitution sugar or arithmetic expansions anywhere in predicates, including indices/defaults.
        5. Evaluate once with short-circuiting; collection validation stops at the first counterexample; empty collections pass.
        6. Validation does not violate constness.
    6. `attest SOURCE (( TARGET = EXPR ))` checks and converts to an integer.
        1. Reference the source; no calls; source and target are distinct scalar names.
        2. Target is a new integer or an existing mutable integer; a failed new target is zero.
        3. Const sources may be validated; failed conversion leaves the source unresolved.
    7. Taint-clearing attest must immediately follow acquisition in the same body/block.
        1. Condition branches, reader-loop entry and source-iteration entry provide their defined adjacency.
        2. Each binding advances adjacency separately; no batch of captures followed by batch attests.
    8. `:!` forces one read past its taint guard; this per-read taint override does not validate or clear the source binding.
        1. `:!~`, `:!-WORD`, `:!?MESSAGE` combine the override with a disposition; array-to-map `:!~` also forces the read.
        2. Braceless forced reads work unquoted; use braces for interpolation, bounded concatenation or operand whitespace.
        3. Substrings and substitution remain braced; other braceless colon text is literal.
        4. Every index is an independent read, including a write's index; forcing the cell read does not override its index's taint guard.
        5. Forcing a read does not establish NUL-freedom or bypass non-taint checks.
    9. Ordinary caught attest must resolve every continuing path.
        1. Success validates; failure must directly replace the whole mutable subject with clean data, or leave the continuation.
        2. Replacement permission is subject-specific and does not enter helpers or children.
        3. Ordinary writes, unset, clean loop rebinding and self-copy through a forced read do not clear live unresolved taint.
        4. Any write over a successful acquisition not yet disposed of is refused, appends and declarations included; resolution, a forced read, a `len` count or the acquisition's own failure disposes of it. A pipeline's failure disposes of its unnegated in-shell last stage's acquisitions, whichever stage failed. A caught attest's failed branch may write its subject, and `_` and scratch are exempt.
        5. Noncontinuing paths retain their real outgoing state and terminal-handler obligations.
    10. Body ownership
        1. Resolve own acquisitions in the producing body; they never leave it through globals/slots, whatever the call count.
        2. A kernel-backed `$(f)`, `$(exec f)` or reader fed `f`'s output acquires it; attest it beside that acquisition. A bare or redirected call acquires nothing.
        3. A body cannot attest received taint.
        4. A function whose own output reaches two or more acquisition sites, followed through wrappers and pipelines, is shared; callers cannot attest its tainted output.
        5. Internally validated, buffer-only output can cross cleanly; a later kernel read is a new acquisition.
        6. Child effects do not change parent bindings; parent readers retain their own effects.
    11. Disabling taint checks does not waive typing, arity, nonaliasing or predicate structure.
14. Scratch bindings
    1. Leading-underscore binding introductions create immutable scratch instances.
        1. The target must not already exist; another source binding site is redeclaration, not shadowing.
        2. Re-executing the same construction site creates a fresh instance, without the prior value or taint.
        3. Skipping construction changes nothing; loop exit does not destroy the instance.
        4. Scalar initialization/capture, readers, loop binders, conversion targets and collection construction share this rule.
        5. A scratch `readline` target is fresh even for an EOF attempt.
        6. No extra `const` is required; typed declarations remain excluded from capture-conditions.
        7. An initializer cannot read its own target, directly or through a helper.
    2. No later assignment, cell write, append, unset or mutation through an alias; value-preserving validation is allowed.
    3. `_` remains discard, not readable scratch. Function names do not acquire scratch semantics.
    4. Caught attest on immutable scratch
        1. Ordinary reads only in the attest-success arm.
        2. Failure may fall through without replacement; the instance remains intact, immutable and unresolved.
        3. Failure-arm and later ordinary-data reads require `:!`.
        4. Permission never escapes the construct, even when failure exits, returns or continues.
        5. Standalone checked attest permits subsequent use; ordinary mutable bindings/consts gain no scratch exception.
15. Regexes and substitution
    1. `[[ SUBJECT =~ PATTERN ]]` tests a regular expression (regex).
        1. Case-sensitive, unanchored matching; `^`/`$` anchor the complete subject.
        2. Internal newlines and global resumption create no new boundaries; `$` has no trailing-newline exception.
    2. Operators: `. * + ? | ( ) [ ] [^ ]`, anchors and counted repetition with authored bounds at most 32; no lookaround or pattern backreferences.
        1. `\d` is ASCII digits, `\w` ASCII letters/digits/underscore, `\s` tab-through-CR plus space; uppercase forms negate.
        2. Dot and negated classes exclude newline; escape opening metacharacters for literal use and `\-` for a literal class hyphen.
        3. Pattern `\xNN` requires exactly two hex digits; quoting does not literalize regex syntax.
    3. Literal pattern operands are checked at compilation.
    4. `match SUBJECT PATTERN` yields a boolean and, in value form, the whole match.
        1. `match SUBJECT PATTERN ARRAY` fills whole match plus up to nine capture groups.
        2. `matchall SUBJECT PATTERN ARRAY` fills groups per match, or whole matches when ungrouped; no scalar form.
    5. `sub SUBJECT PATTERN REPLACEMENT` replaces the first match; `gsub` replaces all.
        1. Both yield text plus matched/no-match boolean; no match returns original text. Unchanged bytes can still mean matched.
        2. Replacement `\0` is the whole match, `\1` through `\9` groups, `\\` a backslash; no other replacement escapes.
        3. `$(- sub ...)`/`$(- gsub ...)` retain text and discard boolean.
    6. Runtime regex validation
        1. `r?` validates the complete candidate using the consumers' dialect; malformed candidates, even literals, give quiet false.
        2. Runtime pattern operands must be immutable and successfully tested by `r?` on every reaching path for that same value/instance. Direct literal patterns are validated statically; a literal argument validates no parameter.
        3. Resource faults remain fatal.
        4. Cleanliness, immutability, freshness and regex validity are independent.
        5. Whole-scalar quoting preserves proof; byte-changing composition requires validation of the finished pattern.
        6. Checked immutable elements may retain proof during iteration; a missing-cell default was not checked.
        7. Reconstructing scratch discards the previous instance's regex proof.
        8. Calls, globals, captures, children and handlers gain no proof merely by naming a previously checked binding.
        9. No forced (`:!`-bearing) pattern reads, even after attest success or with taint checks disabled.
        10. Copies through forced reads are ordinary data and need independent regex validation; forced subject/replacement reads follow ordinary rules.
        11. Scratch's failed-attest and post-merge reads cannot supply regex patterns.
        12. Disabling taint checks does not waive regex-proof rules.
    7. `${x:s/RE/REPLACEMENT/[g]}` projects text; `x =~ s/RE/REPLACEMENT/[g]` mutates without a result.
        1. Slash delimiter and final slash required; fields interpolate; pattern proof still applies.
        2. Comma-chained edits run left-to-right; a pending comma permits newline but requires another edit.
        3. Each edit projects text; no chain-wide boolean.
    8. Regex subjects stop at the first interior NUL; substitution preserves the unexamined suffix.
        1. Empty subjects and terminal positions are valid match positions.
        2. Global operations resume at the previous match's end; after a zero-width match advance one byte, or stop at the subject's end.
    9. Dispatch: `[[ SUBJECT == PAT { ... } ... || { ... } ]]`, or `=~` for regex.
        1. One mode; subject evaluated once, patterns lazily in source order; first matching arm only.
        2. Exact arms may list alternatives; regex arms take one pattern. Optional default; otherwise no match does nothing.
        3. No result or fall-through; reject a written-static subject with entirely static patterns.
16. Directory selection
    1. `glob ARRAY PATTERN...`; `rglob ARRAY DIRECTORY REGEX...`.
    2. Glob: at most one `*`, in the final filename component; literal directory prefix.
        1. No `?`, bracket wildcard, multiple stars or wildcard directory traversal.
        2. Filename patterns must start with literal `.` to select leading-dot entries.
        3. Computed pattern strings obey the same bounds; ordinary computed array elements do not become glob syntax.
    3. Regex selector matches basenames with ordinary regex rules and proof requirements; no hidden-file prefilter.
    4. Both omit `.`/`..`; sort each pattern's batch bytewise, concatenate in source order, retain duplicates.
    5. Results are clean, normalized absolute paths; relative prefixes use current directory, without resolving symlinks.
    6. Successful no-match is success with an empty batch; directory/read/current-directory failures are not empty success or relative fallback.
    7. Array literals, appends and word-list loops accept glob expansions in source order; quote a literal `=~` element.
        1. Assignment, append and iteration sugar use checked results; they do not acquire a status result.
        2. Only bare literal words activate glob sugar; quoted stars and computed strings remain data.
        3. Mixed words with an unquoted source star reject; use explicit `glob` for computed patterns.
17. Array fills
    1. String-array fillers: `read`, `argv`, `keys`, `match`, `matchall`, `glob`, `rglob`.
    2. `slice SOURCE START [COUNT] DEST` copies a string/int array range; names are bare, including function `args` and typed slots, never maps.
        1. Positions are zero-based in present-value splat order, skipping holes; selected keys start at zero.
        2. Nonnegative integer bounds evaluate once, left-to-right; snapshot the source after their effects.
        3. Omitted COUNT selects the remainder; zero COUNT or beyond-end START is empty; oversized COUNT truncates.
        4. Preserve exact strings and integers in an independent batch; ordinary self-source append is legal.
        5. Slicing `args` makes a function variadic without requiring skipped positions; explicit positional reads retain their arity constraints.
        6. Source reads remain checked; copying transfers no taint resolution, regex/nonemptiness proof or special `args` splat exemption.
        7. No result to test, return or discard; runtime negative bounds are terminal.
    3. Ordinary destinations append a complete batch; eligible undeclared targets start empty.
    4. Scratch destinations construct a fresh immutable batch.
    5. Failure publishes no partial batch: an existing ordinary destination is unchanged; a new or scratch destination is empty.
        1. EOF/no-match describes this operation, not accumulated contents.
        2. Publication does not roll back consumed input, argument effects or file operations.
18. Descriptors and process replacement
    1. Evaluate and retain arguments first; then evaluate/apply attached redirects in order; run the body last.
        1. Stop on first redirect failure; do not run the body or undo earlier argument/file effects.
        2. Restore scoped descriptors before continuing after a handled failure.
    2. Filename targets are strings and provably nonempty.
        1. Each string variable/cell component needs its own nonempty default or require disposition, except for the direct immutable-scalar proof below; neighboring literals alone do not suffice.
        2. Explicitly quoted integers qualify; direct captures/intrinsics must be bound before use as targets.
        3. An immutable scalar directly tested by simple `-n`, `cpath?`, `p?`, `g?`, `-e`, `-f`, `-d`, `-r`, `-w`, `-x`, `-s`, `-L` or `-h` may omit its disposition when success holds on every reaching path; captures written in that body may use the proof.
        4. Exactly one read of that binding may have literal neighbors added at the redirect site; quotes/braces preserve identity, but copies, derived values, named helpers and cells do not transfer the proof. A capture holds no test, so it establishes no proof.
        5. Compound predicates, comparisons, false-test deductions and nonempty initializers do not establish this proof; fresh lifetimes need a new test.
        6. Empty defaults, elision, forced reads and taint-disable switches do not establish nonemptiness; ordinary tests do not declassify tainted input.
    3. Redirect/close descriptor numbers are literal integers in `0..2147483647`; `close FD` closes one descriptor.
    4. Descriptor-only `exec` changes descriptors persistently; `exec PROGRAM ...` replaces the process and does not return on success.
    5. Each descriptor-backed `echo`/`write` invocation emits one complete write request after arguments and redirects.
        1. Pipe/FIFO non-interleaving is guaranteed only through `PIPE_BUF`, not for arbitrary output sizes/destinations.
    6. Unhandled operational failures report one contextual, program-prefixed line; handled failures are silent.
        1. Diagnostics use the invoker's stderr, not temporary command redirects; persistent descriptor changes redefine that channel.
        2. A child's own exec-error diagnostic is separate.
19. Pipelines and background jobs
    1. `A | B` connects A's stdout to B's input.
        1. Ordinary stages run in children; stage arguments evaluate there after pipe plumbing, before attached redirects.
        2. User-function filters remain eligible when pipeline output is captured; integer-returning functions are not direct stages.
        3. Direct state-only/control-transfer stages reject; `echo`, `write`, `:` and eligible functions/externals retain their roles.
        4. Every stage after the first reads its pipe; a stage that never reads stdin, or reads it only beneath redirects that move fd 0, rejects.
        5. Beneath a redirect that moves fd 0, reads take what it names, even `/dev/stdin`, not the pipe; `<&0` moves nothing. A stage after the first takes no attached redirect that moves fd 0, and where fd 0 is its pipe, nothing may `close 0` or move it with a descriptor-only `exec`.
    2. Final `read`, `readline` or reader-owning `while` runs in the parent.
        1. The pipe belongs to the designated reader, not parent stdin; other parent reads use ordinary stdin.
        2. Calls, captures, redirects and background bodies do not inherit reader ownership.
        3. Parent-reader stages, and readers a final loop binds to its pipe, take no attached redirects.
        4. Value-splitting `read SRC ARRAY` reads no input: it is neither a stage nor a loop's reader.
    3. Aggregate the worst unsuppressed stage status; any unsuppressed failure fails the pipeline.
        1. `-` excludes one stage's result, not its execution or body checks.
        2. Only the terminal stage permits `!`; invert before aggregation. No whole-pipeline head negation.
        3. A consumed aggregate needs an unsuppressed stage; all-suppressed pipelines are statement-only.
        4. Final reader results may be discarded/negated; reader loops have no result and accept neither prefix.
    4. Pipelines may be whole conditions or final actions, not inline left operands of `&&`/`||`.
    5. Consume concurrently, then close, reap and check.
        1. Early departure cleans nested readers inner-first; partial construction closes pipes and waits for started stages.
        2. Failed construction does not execute its reader or overwrite the reader target.
        3. No forced kills/timeouts; completed consumer effects persist. Producer SIGPIPE follows ordinary status rules.
    6. `COMMAND &` starts a job; no immediate status consumer.
        1. A single external job execs directly; `getcpid` names that command, with no automatic completion report.
        2. Direct `exec COMMAND &` is redundant and rejected; explicit function jobs retain their checked bodies.
        3. Direct state-only actions/control transfers cannot be backgrounded.
        4. Waiting is optional; jobs need not end with their parent.
    7. `wait [SELECTOR]` reaps one child using `wait(2)`/`waitpid(2)` selection; returns pid or `-1`, never implicitly aborts.
        1. Consume its integer or write `- wait`; it does not change `status`.
        2. `$(waitstatus)` reads the reaped outcome, or `-1` when none was reaped.
        3. `$(getcpid)`/`$!` and `waitstatus` are readable only in the immediately following statement under control-flow rules.
        4. Function bodies start without inherited latch permission; captures, including `$(wait)`, use the surrounding context.
    8. Pipes, logical connectors, redirects and `&` do not attach backward across a newline.
20. Capture-conditions
    1. Capture-conditions combine an untyped binding with one eligible producer: `if NAME=$(PRODUCER...) { ... }`, for example.
        1. Eligible producers: external command, named predicate, `$(exec f ...)`, otherwise-legal pipeline, bare `arg`/`getenv`, direct `$(<PATH)`, `$(mkdtemp)`, or value-bearing regex producer.
        2. No typed declaration, general expression, value-only capture or void/integer function capture-condition.
    2. Execute once; bind this attempt's bytes on success and failure, including empty/partial failure output.
        1. Handled `mkdtemp` creation failure binds empty text, never a previous pathname.
    3. Consume the producer's actual result; no assignment status or automatic taint clearance.
    4. A named predicate's same-process effects persist on either outcome; completed empty file reads succeed.
        1. An ERR-owned named predicate capture also establishes an attempt; abandonment binds already-emitted caller-capture output, not unfinished inner values.
    5. Value-bearing regex captures may consume both text and boolean here.
21. Termination and signals
    1. `exit [N]` requests orderly termination; `fail [N]` requests failure termination.
        1. `exit` defaults to zero; `fail` to one; `fail 0` is legal. Cause selects the handler, not numeric status.
    2. Optional, unique main-top-level `EXIT { ... }` and `ERR { ... }`; no function definitions inside them.
        1. Main process only; forked children run neither.
    3. Fall-through, every `exit [N]` and configured EXIT signals select EXIT; uncaught failure, `fail [N]` and first fatal faults select ERR.
        1. An absent selected handler terminates; it does not select the other handler.
        2. Successful process-replacing exec runs neither handler.
    4. Handler fall-through preserves incoming status; explicit termination replaces it.
        1. Full integer status survives until final low-eight-bit process-status conversion.
        2. Incoming `status` is readable in the first evaluated handler expression.
    5. EXIT failure may enter ERR; exit inside either handler terminates directly; fail inside ERR terminates unless an eligible attempt catches it.
        1. No resumption of interrupted main execution or handler re-entry; ERR never transfers to EXIT.
        2. First fatal fault attempts ERR once, including heap exhaustion; another fatal fault terminates. Cleanup is not guaranteed.
    6. Handlers observe actual completed global writes.
        1. EXIT reads must be valid at every reaching orderly entry.
        2. Inherited ERR bindings are readonly, including through same-process helpers, captures and collection aliases; ERR-only working state keeps ordinary mutability.
        3. ERR requires explicit forced reads of potentially tainted incoming globals; fresh acquisitions into writable ERR-owned state may be attested locally.
        4. Partial refresh does not justify attesting inherited input; readonly itself neither validates nor establishes NUL-freedom.
        5. ERR remains checked; an unchecked failure outside an eligible attempt terminates cleanup.
        6. Runtime NUL guards remain terminal; authored `0?` and NUL-excluding predicates need no separate static ERR proof.
        7. Restore invoker stdin/stdout/stderr before entry, not interrupted temporary redirects.
    7. ERR-owned attempts enclose one colon-prefixed void call or caught status-function call, including its arguments and attached redirects.
        1. Explicit `fail` and existing unchecked operational results abandon the full helper chain; locally handled results do not.
        2. Normal returns retain their result; abnormal completion is false even for `fail 0`, before authored negation.
        3. Integer calls cannot establish attempts; no unfinished value is fabricated.
        4. Helpers' conditions, bare void calls and source `-` establish no attempt; children inherit no recovery destination.
        5. Restore attempt-owned scopes and close abandoned readers before waiting; preserve enclosing resources and completed effects, without rollback.
        6. `:?`, argv-NUL/invalid-index guards, unconditional slurp/read failures, fatal faults, explicit exit and failed restoration remain terminal.
        7. Recovery grants no taint clearance or fresh status-read permission to a resultless call; ERR fall-through retains its original entry status.
    8. `signal N IGN|DFL|FLAG|EXIT`: literal signal 1 through 64 except 9/19.
        1. IGN ignores; DFL restores kernel behavior; FLAG records delivery; EXIT records an orderly-exit request.
        2. `$(signum)` starts at zero and records the latest FLAG/EXIT delivery; disposition at delivery governs the request.
        3. EXIT dispatch occurs at safe command/function/loop/reader checkpoints, normally with status `128 + signum`.
        4. Legal adjacent acquisition/resolution defers dispatch, not delivery, ordinary failure or explicit exit/fail.
