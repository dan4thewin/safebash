title: "The calls decide"
date: 2026-12-20

# The calls decide

[Journal 726](726-an-argument-is-a-string.md) made `$1` a string operand
like the cell it is sugar for, and filed
[DD#141](../decisions/DD141-named-parameters.md) with the design DG
settled. This entry records DD#141's implementation, on the branch
`dd141-named-parameters` at DG's direction ("proceed with bug fix and DD141
on a branch"). DD#141 quotes the design discussion; the decisive replies
were:

> wouldn't the calls be the deciding factor - there can be only one
> signature

> yes to reject $N when named params; syntax, either the parameters are all
> inferred, or all must have int/str maybe - need to have no ambiguity

> yes to strict

What a program now looks like (specs 141.1, 141.4, 141.5):

```sh
fn add(x, y) -> int { return $(( x + y )) }
(( i = (add 3 4) ))     # sexpr operands are ints, so the call makes x, y int
fn p(int x) { echo $(( x * 3 )) }
p 5                     # an annotated int accepts a bare literal
fn hdr(name) { echo "$name: $(len args) ${args[0]} ${args[1]}" }
hdr "T" a b             # name is "T"; args holds a and b
```

That answers DG's earlier question: `fn add(x, y)` works under
`(( i = (add 3 4) ))`, while the statement `add 3 4` alone decides nothing,
because a bare numeric literal is not a type. The parameters stay strings,
and `$(( x + y ))` is refused until an annotation or another call makes
them int.

## Parse

`ir::Param { source, span, name, annotation }` and `Function.params` carry
the list; `Function::is_named()` distinguishes the two kinds of function.
Each parameter is a source node of its own (`SourceNodeKind::Parameter`,
walked by `walk_statement_binder_sources` beside declaration targets).
`parse_param_list` and `parse_param_item` accept both spellings,
`fn NAME(…)` and `NAME(…) {`, with `int` and `str` as the annotations. An
empty `()` keeps its positional meaning (141.22).

New code SB4080 covers every malformed list: mixed annotation, a default
value, an empty entry or trailing comma, a missing comma, `int` or `str`
with no name after it, a list left open at the end of its line, and
anything else where a parameter belongs. A name that is not an identifier
stays SB4014.

The line rule is mine and is on DD#141's veto list. The base compiler took
`fn f(` ⏎ `)` and `fn f(;)` as empty lists; both are now SB4080 (141.65).
Bash rejects both spellings too ("syntax error near unexpected token",
measured), so no converted program can contain them. Relaxing the rule later
would accept only programs that are errors now.

## Bind

`Resolver::parameter` gives each parameter a private binding owned by its
function (`__add_x`), owns its node, and records a target reference. Three
things were wrong in my first lowering and were fixed before any commit:

- **A DD#119 hole.** `redirect_proof::record_target` requires the target to
  be in `source_bindings`, which did not list parameters. In an uncalled
  function, `> $p` therefore escaped the nonempty-target proof. The type
  checker defers a string binding to that proof, so nothing else refused
  it. Every parameter is now a source binding. Probes n01 and n02 give
  SB4030, including in an uncalled function.
- **The witness.** `nonempty_witness` requires `immutable_bindings`
  membership, so `[[ -n $p ]]` could not prove `> $p` until parameters
  joined that set (probe r16).
- **Reservation.** `reserved_names` starts from the type map, which has no
  entry for an undecided parameter, so a temporary such as `__intret_f`
  could collide with function `intret`'s parameter `f`. `reserve_stmt_names`
  now reserves every parameter. Probe r15 names an uncalled parameter
  `result` against `__arith_result`.

## Validate

`ScalarSignature` in `function_facts.rs` now has `params`. Its `arity` and
`defects` describe `args` only, and `call_arity()` adds the parameters, so
SB5042 and SB5043 count both.

- **SB5115 (new):** `$N`, `${N…}` or `$#` in a named function. The advice
  says what the actual became: the parameter to read by name, the `args`
  cell beyond them, or, for a `_` parameter, that the actual is discarded.
  For `$#` it offers `$(len args)`, which counts only the actuals after the
  named parameters.
- **SB5087:** a runtime-sized splat or elision reaching a named parameter:
  "parameter `a` of function 'f' takes exactly one actual".
- **SB5066:** still refuses a scalar actual after a collection actual. For a
  named callee its reason now says the leading words bind the parameters and
  the rest are `args`, since a source position is no longer an `args` index.
- **DD#86's binder rules:** SB5049 for a repeated or shadowing name, or one
  redeclared in the body; SB5050 for a parameter never read; SB4044 for a
  write; SB5080 for `args` or a slot name; SB4019 for a function's name.
  A bare `_` parameter discards its actual (DD#98).

## Types

The checker keeps a `ParamDecision` per parameter: `Annotated`,
`Called { ty, by }`, `Conflict`, `LiteralOnly` or `Unconstrained`. It also
classifies each actual as `Literal`, `Int`, `Str` or `Unknown`. A call may
forward a parameter, or a variable typed only on a later pass, so the
decisions join `check_body_types`' existing fixpoint. A class only rises
(unknown, then string, then int) and a conflict reads as int, so the loop
converges. Probes t08 and t09, mutual and non-tail recursion that forwards
parameters, terminate in the checker; SB5037 then rejects them in lowering,
as before.

All the type errors are SB4030:

- calls that disagree;
- a call that disagrees with an annotation;
- a body use that disagrees with the decided type;
- a sexpr call to a `str` parameter.

Each message ends with a note naming what decided the type. A note is a
capitalized sentence appended after the message's own full stop. The
earlier chained " — " clauses read poorly in probe t07.

An int parameter accepts the bare literals an int target accepts (DD#30
rule 2). `007` and `-0` are accepted (141.17); `+5` and `0x10` are refused.

## Lower

`bind_params` defines each parameter with its checked type and assigns it
the actual, so an int is copied as an int and never round-trips through a
string. The remaining actuals become `args` through `materialize_args` as
before. A parameter the call does not supply (an arity error already
reported, or the definition's template) gets its meaningful zero from
`param_zero`.

Every version of a name shares one storage slot, so a self-tail call
rebinds the parameters as a parallel assignment. Each new value is computed
into a temporary from `reserve_temp_name`, and `args` is rebuilt while the
parameters still hold this iteration's values. Spec 141.6 swaps two
parameters and rotates three through `return f …`.

For positional programs the change is byte-identical. Before the IR change,
`/tmp/d141cmp/one.sh` compared `--emit-c` and `--emit-ir` (stdout, stderr
and status) from the base and new compilers over 3669 harvested spec
programs: 0 diffs. As positive controls, probe r06 differed and positional
pos00 did not. After IR 12 changed every function node by design,
`--emit-c` alone was compared again: 0 diffs.

## IR 12

`--emit-ir` is version 12 (docs/IR.md):

- **Function node:** gains `parameters`,
  `[{id, kind: "parameter", name, annotation, origin}]`. `name` is the
  source spelling, and `annotation` is `"int"`, `"string"` or null, in the
  IR's type vocabulary.
- **Scalar signature:** `facts.functions[].scalars.parameters` lists the
  parameters' binding ids in order. `arity` and `defects` describe `args`
  only.
- **Per parameter:** each has a `bindings` row, a target `references` row
  and membership in `binding_properties.immutable`. It has a
  `types.bindings` row only once a type is decided, by annotation or call.
  As IR.md says of other bindings, a missing row is not a default type.

My first emitter left the facts naming parameter nodes that the tree
lacked. `spec/ir-json.py`'s `load()` rejects dangling nodes. Emitting the
parameter nodes fixed it.

`ir-json.py` gains a `parameters` check, and `jir.22` (native; c skips)
runs it. Four mutations of the real JSON each fail it:

- the annotation dropped;
- the signature order swapped;
- the uncalled parameter typed;
- a parameter missing from the immutable set.

The unmodified JSON passes.

## Consumers

**sash-cpp** decodes version 12 and refuses named parameters with an
`unsupported:` error before fact validation. `refuse_named_parameters` sits
in `Checked::new` beside `refuse_isolated_captures`, following 2ea882f7's
precedent for `$(exec f)`. Adoption belongs to
`notes/tasks/cpp-language-completion.md`, and the inventory JSON records it.
`consumer.py` gains:

- the `missing-parameters` and `missing-scalar-parameters` mutations;
- a `REFUSALS` dict that pins the exact message;
- an UNSUPPORTED `named-parameters` entry.

The `slice-test` campaign passed: consumer fmt and clippy clean, the
consumer boundary 312 cases, native shared contract 245, generated C++ 246.
`check-inventory.py` passes its self-test and its plain run (58 families,
193 tokens, 14 facts, 12 positions).

**sash-trace** decodes version 12, and `print.rs`'s `parameter()` prints the
list as written: `fn add(x, y) -> int {`, `fn p(int x, str s) {`. After a
fresh `mk -p 1 corpus` (3791 programs, 143 needing options),
`mk -p 1 test CORPUS=../target/trace-corpus` exited 0:

- cli-test: 10 ok;
- roundtrip: 3791 ok;
- trace roundtrip: 3786 ok, plus the 5 known exceptions;
- execute: 3716 ok, 70 nondeterministic, plus the 5 known exceptions.

Run alone, the 26 named-parameter programs executed 26 ok. `sash --trace`
on a named function records its fork, exec and reap on fd 99 as usual.

## Two pre-existing bugs fixed

**SB5087's advice named a retired spelling.** The fixed-arity message said
to "accept a variable number with `: @args`". DD#81 rule 4 replaced that
spelling: `: @args` is now SB5108, with an SB4072 cascade. The advice now
says `array _=(@args)` (DD#81 rule 4), in `cmd_handlers.rs`, and the
history comment in `function_facts.rs` matches. No spec asserted the old
text. 141.23 runs the advised spelling in a named variadic function.

**`tl.6` was racy.** Its program was
`echo ig | /bin/cat /etc/hostname | readline x`. cat never reads its stdin,
so under load it can exit before the forked echo writes. The checked echo
then dies of SIGPIPE, and DD#55's implicit check aborts the run. The trace
showed
`rerr='./test_bin: echo: command failed (exit 141)'`, and spec.db held one
earlier `c:tl.6` failure in 956 runs. The fix is DD#55's own advice, a `-`
on the producer, which keeps DD#24's laundering shape, the point of the
block. Under six busy loops the old form failed 5 of 2000 runs and the new
one 0 of 2000. I scanned every spec for other executed pipelines with a
stage that never reads stdin; the rest are compile-time refusals (tl.1-tl.4,
sw.9, bng.19, pread.*).

## Specs

`spec/named_params.sh` is a new dual-mode file with 65 checks, `141.1` to
`141.65`, following the per-DD convention of `peel.sh` and `slice.sh`.
spec.db held no `141.x` rows.

| Ids | Group |
|---|---|
| 141.1-141.27 | runtime positives |
| 141.28-141.34, 141.65 | parameter-list syntax |
| 141.35-141.42 | naming |
| 141.43-141.46 | positionals |
| 141.47-141.52 | binding and arity |
| 141.53-141.62 | types |
| 141.63-141.64 | taint and privacy |

`jir.22` in `misc.sh` pins the IR.

## Negative control

On the base compiler (`e5b347ff`), 64 of the 65 are red. The one that
passes is 141.22, the `()`-stays-positional guard designed to pass on
both, as the file header says. Base refuses `jir.22`'s program with SB4014
"expected ')' after '('".

## Reversion controls

I made two stubs: SB5115's `flag_named_positional` returned early, and the
named SB5087 finder was forced to `false`. Exactly the six predicted specs
went red, 141.43-141.48. Restored, all passed. The `ir-json.py` mutations
above are the IR's controls.

## Complexity

The gate simulation flagged `reserve_stmt_names` at cc 11, cog 3.
Extracting its literal walk as `reserve_literal_operands` (cc 3, cog 2)
left it at cc 9, cog 1, and the simulation then reported no violators.

## Findings

- **Sexpr calls and signs.** `(f -5)` parses as `f() - 5`, and
  `(g 1 -5)` passes one argument, `1 - 5`. This is so on base and branch
  alike. Filed as a question,
  [sexpr-call-signed-operands](../tasks/sexpr-call-signed-operands.md);
  I recommend refusing the ambiguous forms.
- **An uncalled function's undecided types.** An undecided parameter, like
  a DD#100 slot of an uncalled function, is accepted as an arithmetic
  operand but refused by an int target. DD#141 rule 5 adopted the slot's
  behaviour, so the asymmetry came with it. Filed as a question,
  [uncalled-function-undecided-types](../tasks/uncalled-function-undecided-types.md).
- **A C-oracle warning.** An empty `args` table leaves an unused `__tN_w`
  in `--emit-c` output, visible only under gcc `-Wall`, beside an unused
  `_blk_0` label that base also emits. Named functions produce more empty
  tables. The harness does not compile with `-Wall`, so I did not file it.

## DDs, docs and tasks

- **DD#141:** status, a Diagnostics table mapping each rule to its codes,
  an Artifacts section, and the veto list.
- **Amended in place:** DD#75 rule 6, DD#81 rule 3, DD#16 rule 4 (new) and
  DD#58 rule 9 (new).
- **Version lines:** DD#104 and DD#139.
- **docs:** `docs/IR.md` for version 12. `docs/GUIDE.md` gains a paragraph
  on call-decided parameter types, the version, and named parameters in the
  C++ consumer's unsupported list; README.md and AGENTS.md have the version.
- **sash-cpp:** its docs and the C++ tasks.
- **Notes:** a DD#141 note in
  `bug-parse-error-in-block-cascades-sb4072.md`, and the two question tasks
  above.

## Decisions made without asking

DD#141's "Choices made in implementation, for DG's veto" lists them:

- parameters immutable and clean;
- DD#86's shadow and must-read rules, and `_` as a discard;
- no defaults;
- no arithmetic call form for a function with a string parameter;
- DD#30 rule 2's literals rather than the draft's canonical decimals;
- the DD#100 precedent for undecided parameters;
- SB5115's advice variants;
- the line rule;
- SB5031 for a parameter read outside its function;
- the IR spelling `"string"`;
- the spec placement.

Also mine:

- the C++ consumer refuses rather than adopts;
- the type notes are sentences;
- the C warning above stays unfiled;
- the `tl.6` fix is its own commit.

## FLAG for DG

- The two question tasks above.
- The line rule rejects two spellings base accepted. Both are bash syntax
  errors, but it is still a narrowing.
- The branch holds journals 726 and 727; `main` is still at `b833e429`.
  Merging is DG's call.

## Evidence

- **Unit tests:** `mk -p 1 test` exited 0, with 321 sash unit tests and 29
  and 34 in the sister crates.
- **Static checks:** `cargo fmt --check`, clippy `-D warnings`,
  `contrib/totality-check.py` and the complexity simulation were all clean.
- **Standalone spec runs:** `named_params.sh` passed 65 in native and in c.
  Sixteen neighbouring files passed in both modes. `misc.sh`, `cli.sh` and
  `collparam.sh` passed natively after the IR change.
- **Gate:** see below.

## Gate

`NEW=132 mk -p 1 gate` passed at rowids 8472512-8487679 of main's
spec.db, on binary `b80e3920` (sha256 prefix). Its rows record `e5b347ff`,
the branch commit the then-uncommitted work sat on.

- 15168 checks ran, 7804 native and 7364 C, exactly the plan sums.
- 15144 passed. 24 C checks were skipped: journal 725's 23, plus `c:jir.22`,
  which skips by design like its `jir.*` neighbours.
- It found 132 first-ever ids, as predicted: 65 per mode for `141.x`, plus
  `native:jir.22` and `c:jir.22`.
- No failures, flips, retirements or ghosts. The comparison controls and
  the static checks passed, and the SB census was clean in both directions
  with SB4080 and SB5115 included.
- `mk -p 1 test` inside the gate passed 321/29/34.

## Not exercised

- The QEMU/AArch64 gate.
- Generated C++ for named parameters, which the consumer refuses by design.

## Next

DG's review of the branch, and his rulings on the two questions.
