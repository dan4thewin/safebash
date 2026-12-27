title: "The name is not special"
date: 2026-12-26

# The name is not special

DG ruled on two questions journal 741 left open. The first is the failure
contract `bug-intrinsic-failure-is-fabricated-success` asked about for
`getcwd`. The second is whether `q-reserved-name-writes` should refuse a
binder of a name bash defines:

> getcwd: (a); bash-like names should get an error like SB5031 if someone
> tried to use one as they would in bash, i.e. without setting it, possibly
> with an addendum that unlike bash, the name is not special. If the author
> explicitly sets it, they should be able to use it.

Option (a) gives `getcwd` an operational status, like DD135's `mkdtemp`
(DD130 rule 7). The second ruling picks neither of the question's options:
the names are not reserved at all.

- An unhandled `$(getcwd)` failure now prints `getcwd: <cause>` and exits 1
  before assignment. Before, it read as an empty directory.
  `if w=$(getcwd) { … }` handles a failure, where it was SB4025 before;
  `$(- getcwd)` discards one.
- Each `$(getcwd)` value is its own string; the runtime used to hand out one
  static buffer.
- A cwd answer that is not absolute (Linux's `(unreachable)/…`) is a failed
  lookup, for `$(getcwd)` and for the glob selectors alike.
- `$(random)` retries an interrupted draw. Any other failure is fatal, where
  it used to fabricate 0. DG has not confirmed this disposition.
- `HOME=/h; echo $HOME` prints `/h`. `IFS=,` is an ordinary assignment.
  `echo $HOME` with `HOME` set nowhere is still SB5018, now saying how sash
  differs from bash.
- The IR is version 14. Its `creation` verdict is now `operation` and covers
  `getcwd`. The C++ runtime and transpiler have `getcwd` parity.

## getcwd's status

DD135's `mkdtemp` was the delivered model, so `getcwd` follows it rather
than a new shape. `IntrinsicVerdict::Creation` is renamed `Operation`,
since the verdict now also covers a lookup, which creates nothing.

The runtime entry is now `sash_getcwd(checked, out_len, out_status)`. On
success it returns a fresh heap copy with status 0; heap exhaustion stays
fatal, through the allocator. On failure it records the errno and returns
empty text with status 1. A checked call instead reports `getcwd: <cause>`
and exits 1.

Both backends lower `getcwd` and `mkdtemp` through one helper each:
`emit_mkdtemp` became `emit_operation`, and the C backend gained
`emit_operation_c`. The transform lifts a `getcwd` capture into a temporary,
as it does for `mkdtemp`. A DD136 attempt treats an unchecked failure as the
attempt's own failure: it is abandoned, as for `mkdtemp`, rather than
running on with an empty directory (`errtry.48`).

Every value context aborts on an unhandled failure. The probes covered an
argument, a concatenation, `[[ ]]` and its dispatch form, and nesting inside
`toupper` and `strlen`. A pipeline stage `echo "$(getcwd)" | /bin/cat`
reports the abort and then `echo: command failed (exit 1)`, the shape
`mkdtemp` already has in that position.

`$(- getcwd)` was legal before, and journal 741's statusless-suppression
rule held it pending this ruling. It stays legal, and now discards a real
status.

## Two bugs on the way

**The static buffer.** `sash_getcwd` returned one static buffer, so a second
read overwrote the first value's text. With the cwd at `/tmp/j744/g`,
`str a=$(getcwd); cd /; str b=$(getcwd)` left `a` holding `/`, a NUL and
`mp/j744/g`. Each read is now a copy (`gcwd.1`).

**The unreachable cwd.** Linux answers `getcwd` with `(unreachable)/…` when
the cwd is outside the process's root. Coreutils `chroot` changes directory
into the new root, so it cannot produce this; I used `unshare -r` and a
small helper that calls `chroot` and then `execv` without one.

On the base binary:
- `$(getcwd)` read `(unreachable)/tmp/j744/g`;
- the glob selectors built paths like `/(unreachable)/tmp/j744/g/t`;
- with the answer injected by strace instead, a handled relative `glob`
  panicked in the runtime (`sash: panic`, exit 99).

DD73's rule 1 forbids that fallback. The selectors and `$(getcwd)` now share
one lookup, `current_directory`, which reports any answer not starting with
`/` as `ENOENT`, the mapping glibc makes. A checked `$(getcwd)` aborts
(`gcwd.6`), and the relative glob fails as an absent cwd does (`globsel.46`).

## random

`sash_random` ignored `getrandom`'s result, so a failed call returned the
zeroed buffer as the number 0. Base printed nothing for
`int r=$(random); (( r != 0 )) && echo nonzero` with one `EINTR` injected.
`sash_random` now uses `mkdtemp`'s `fill_random`, which retries `EINTR` and
turns zero progress into `EIO`. Every other failure prints
`random: getrandom: <cause>` and exits 1.

`random` has one result channel, and no number can stand for a failure, so
I see no handling surface to give it. `$(- random)` was already SB4076
(journal 741). The runtime's errno table had no entry for 38, so an
injected `ENOSYS` would have read `error 38`; it now reads "Function not
implemented".

This is the closed task's recommendation, implemented as the bug's floor.
DG ruled only on `getcwd`, so the FLAG asking him to confirm `random`'s
classification moved to `runtime-failure-classification`, which owns the
inventory.

## Bash's names

Before, SB5017 (`RANDOM`, `IFS`, `SECONDS`, …) and SB5018 (`HOME`, `PATH`,
`PWD`, …) refused every read of these names, whatever bound them. A write
that was never read drew SB5050, and an `IFS` assignment was SB5009. No
program that bound one as a variable compiled.

Now `check_rejected_reads` refuses a read only where SB5031 would refuse an
ordinary name's. It walks the same scopes, seeded with
`bindings::global_names`, so a global binding is visible in every function.
`check_undeclared_reads` now calls that function instead of its own copy of
the loop. A bound name is an ordinary variable: `RANDOM=7` reads back 7, and
`IFS=,` splits nothing.

The refusal keeps its codes and says how sash differs:

    '$IFS' is assigned nowhere — unlike bash, sash gives IFS no special
    meaning (word splitting is eliminated by design). Assign IFS first to
    use it as an ordinary variable

    '$HOME' is assigned nowhere — unlike bash, sash does not import HOME
    from the environment. Read it with $(getenv HOME), or assign HOME first
    to use it as an ordinary variable

Each message names sash's own spelling where one exists:
- `RANDOM` and `SRANDOM`: `$(random)`;
- `EPOCHSECONDS`: `$(epochseconds)`;
- `HOSTNAME`: `$(getenv HOSTNAME)`;
- `PWD`: `$(getcwd)` for the current directory, or `$(getenv PWD)` for the
  inherited value.

The hints for `RANDOM`, `SRANDOM` and `EPOCHSECONDS` are new, and `PWD`
used to offer only `getenv`. `$0` is a positional, which no program can
bind; it stays SB5017 with its `$(arg 0)` advice.

Three edges:
- **No opt-out.** SB5031 accepts `${x:-D}` as an intentional default, but
  `${HOME:-x}` with `HOME` set nowhere is still SB5018. That is how a bash
  script reads the environment, and sash would silently take the default
  every time (`bvb.3`).
- **A function of the name.** `fn RANDOM` binds no variable, so `$RANDOM`
  is SB4019, whose advice to call it can be taken, rather than SB5017.
- **Dead writes.** A write never read is still SB5050, with a note about
  bash. For `HOME`: "Unlike bash, assigning HOME does not change the
  environment of the commands sash runs; use /usr/bin/env HOME=… CMD for
  that (DD#53)". For `RANDOM`: "Unlike bash, sash gives RANDOM no special
  meaning, so the write has no other effect".

## Self-reference

The rule is flow-insensitive, as SB5031 is. So a binder that only reads the
inherited value counts as setting the name. Measured in both backends:

| Program (lines separated by `/`) | Result |
|---|---|
| `str PATH=/usr/local/bin:$PATH` / `echo "[$PATH]"` | `[/usr/local/bin:]` |
| `echo "[$PATH]"` / `str PATH=/opt` / `echo "[$PATH]"` | `[]`, `[/opt]` |
| `(( SECONDS++ ))` / `echo "[$SECONDS]"` | `[1]` |
| `str P=/usr/local/bin:$P` / `echo "[$P]"` | `[/usr/local/bin:]` |

A bash author means the environment's `PATH` in the first row, and gets a
silent `/usr/local/bin:` (DD23 resolves commands at compile time anyway).
`q-bash-name-self-reference` (P3, question) asks DG to choose:
- (a) parity, as now;
- (b) a binder whose value reads the name does not count, for SB5017 and
  SB5018 only;
- (c) a flow-sensitive rule.

I recommend (b).

## The converter

sash-convert hoists a read of an environment name to `$(- getenv NAME)` even
where the script assigns the name. The converted program then fails SB5050,
on base and now alike. `HOME=/tmp/h` with `echo "$HOME"`, and
`PATH=/usr/local/bin:$PATH` with `echo "$PATH"`, are new rows ev4 and ev5 in
`bug-convert-output-fails-to-compile`. That is not a regression, and ruling 2
makes it fixable.

Its new "Recheck, journal 744" section recommends two changes:
- hoist only reads the inherited value can reach, which are those before the
  first assignment, including its own right-hand side;
- mark assignments to environment names and `IFS` with `# MANUAL:`.

Both proposed conversions compile and print bash's output. The section ends
with a FLAG for DG.

`bug-convert-pwd-reads-startup-environment`'s option 1 now notes a second
difference. In a removed or unreachable directory, an unchecked
`$(getcwd)` aborts, while bash's `$PWD` keeps the old path.

## IR 14 and C++

The verdict rename crosses the IR: `--emit-ir` carried `"creation"` for
`mkdtemp`, and both consumers check the version (docs/IR.md requires them to
reject unknown ones). The IR is version 14, as every earlier schema change
bumped it. `getcwd` and `mkdtemp` carry the verdict `operation`.
Current-state mentions of 13 became 14, and historical "since version 13"
statements stay, following the v13 bump.

sash-trace reads no verdicts, so only its version check changed. The C++
runtime gained `try_getcwd()`, mirroring `try_mkdtemp`. The transpiler
routes `getcwd` captures through a new `getcwd_value` and renames its enum
to `Operation`. It also deletes an `intrinsic()` arm for `getcwd`, which
became unreachable. A runtime unit test and generated cases cover caught,
discarded and unchecked failure. The capability manifest and
`cpp-current-main-inventory.json` record it.

## Specs

All new ids run in both modes, 26 per mode:
- **`var_modifiers.sh` `rjr.28`–`.43`** (plan 242):
  - assignment, then a word read;
  - `RANDOM`, and `IFS`;
  - a function's own binding, and a global read in a function;
  - a function-local binding with a top-level read, exactly one SB5018;
  - a disposition, a `for` binder and a parameter;
  - SB4019 for a function of the name;
  - both SB5050 notes, and four refusal messages.
- **`mkdtemp.sh` `gcwd.1`–`.6` and `rand.1`, `.2`** (plan 74):
  - the buffer;
  - checked, argument and condition failures, and the `-` discard;
  - the injected cause;
  - the unreachable answer;
  - `ENOSYS` in a capture and in arithmetic;
  - the `EINTR` retry.

  `rand.2` asserts a nonzero draw; a genuine 0 has probability 2⁻⁶³.
- **`glob.sh` `globsel.46`** (plan 138).
- **`err_attempt.sh` `errtry.48`** (plan 68).

Migrated in place:
- `rjr.1`–`.17`, `.21`, `.26` and `.27` assert the new wording.
- `rjr.18` and `.19` bound `HOME` and `SECONDS` and expected a refusal. They
  now print `b` and `6`.
- `bvb.3` asserts the no-opt-out message.
- `wordsplit.sh` `22.2` (`IFS=:; echo ok`) asserted a bare `-n $err` and now
  asserts SB5050 with the IFS note.

These ids all fail on base and pass in spec.db before and after, so none is
a flip. `ir-json.py` asserts version 14.

`rand.1` draws before `echo` on purpose. `echo "drew $(( (random) % 1 ))"`
prints `drew ` before aborting, in both backends and on base. That is the
open `bug-echo-partial-line-before-abort` (DD55 rule 9), and its task now
records this second trigger.

## Docs and records

- **DD53** gains rule 5, an addendum, and a struck `$HOME` sentence. Rule 5
  says the names have no special meaning, and a read is refused unless the
  program binds the name where the read can see it.
- **DD22** strikes "IFS doesn't exist"; IFS is an ordinary name.
- **DD130** rule 7 names `getcwd` beside `mkdtemp`.
- **DD55** strikes "held until DG rules": `getcwd` keeps its discard.
- **DD73** rule 1 says a non-absolute cwd answer is a failed lookup, with an
  "Unreachable cwd" section.
- **DD104** and the version mentions in AGENTS.md, README.md, GUIDE.md, IR.md
  and the sash-cpp and sash-trace READMEs say 14.
- **AGENTS.md**: the Taint system paragraph says SB5018 refuses a `$HOME`
  the program never assigns.
- **SPEC-outline** gains 3.6.1, bash's names, and 12.8.1, getcwd's status.
- **The tour** says "reading `$HOME` without assigning it is an error",
  and its rendered README is regenerated: 75 snippets, 0 mismatched.

Tasks:
- `q-reserved-name-writes` is closed as decided, with the re-measured
  table.
- `bug-intrinsic-failure-is-fabricated-success` is closed as pushed, with
  each gate mapped to its ids.
- `runtime-failure-classification` lists the `getcwd` and `random` causes,
  and holds `random`'s FLAG.
- `reject-statusless-intrinsic-suppression` no longer holds `getcwd`.
- `q-bash-name-self-reference` is new.
- The two converter tasks are updated as above.

## Choices made

For `getcwd` and `random`:

1. The rename to `Operation`, and `"operation"` in the IR.
2. `random`'s fatal classification (the FLAG).
3. Errno 38's text in the runtime table.
4. `$(- getcwd)` stays legal.
5. One emit helper per backend for both operations.
6. DD73's new sentence, and the shared lookup behind it.
7. IR 14, rather than keeping 13 with a changed string.
8. C++ parity rather than a transpiler refusal of `getcwd`, with the dead
   arm deleted.
9. The specs' homes: `mkdtemp.sh` for its tracer and cleanup, and
   `glob.sh` and `err_attempt.sh` for their cases.

For bash's names:

1. SB5017 and SB5018 kept, rather than folding them into SB5031.
2. No `${NAME:-x}` opt-out.
3. SB4019 for a function of the name.
4. The IFS SB5009 refusal retired.
5. SB5050's notes.
6. The new hints.
7. "Setting" read as SB5031's scope rule, flow-insensitively; see the
   self-reference question.
8. `22.2` retargeted rather than retired.
9. DD53 as the rule's home.
10. The converter recommendation (the FLAG).

## Verification

**Probes.** Ten probes, P1–P10, plus the chroot case, compared base with new
in native and C. Every result matched the design:
- the buffer;
- an unlinked cwd, checked, conditional and discarded;
- injected `ENAMETOOLONG`, `ENOMEM` under `-`, `ENOSYS` and `EINTR`;
- glob in an unlinked cwd, unchanged;
- an ERR attempt;
- every value context.

**Base control.** On base, the five changed spec files fail exactly 50 ids
in each mode, the same 50 in both: the 26 new ones and the 24 migrated
ones.

**Reversion stubs.** Each was restored from a checksummed backup and
rebuilt.

| Stub | Ids that turned red |
|---|---|
| No `/` check in `current_directory` | `mkd.67`, `gcwd.6`, `globsel.46` |
| No checked abort | `gcwd.2`, `.3`, `.5`, `.6` |
| No `EINTR` retry | `rand.2` and the existing `mkd.33`, which shares `fill_random` |
| `flag_rejected_name` ignoring bindings | `rjr.18`, `.19`, `.28`–`.36` |
| Attempts excluding `getcwd` | `errtry.48` |

`errtry.48` survived the second stub because an attempt's emitted code
checks the status itself.

**Standalone runs,** native and C:

| File | Checks |
|---|---|
| `var_modifiers.sh` | 242 |
| `wordsplit.sh` | 155 |
| `mkdtemp.sh` | 74 |
| `glob.sh` | 138 |
| `err_attempt.sh` | 68 |
| `errors.sh` | 787 |
| `coverage.sh` | 368 |
| `cli.sh` | 181 |

Every check passed.

**Units.** `mk -p 1 test` passes 319/34/36.

**Consumers.**
- sash-cpp `slice-test` ran 246 native shared-contract, 313
  consumer-boundary and 247 generated cases, with no `not ok`.
- sash-cpp's clang-format check and inventory self-test pass.
- sash-trace's `check cli-test` passes.

**Static checks.** `mk -p 1 gate-static` passes: no id collisions, plans
agree with their checks, and the SB census is empty both ways.

**Tour.** After the gate, `check` again passed all 75 snippets, and a
second `check --render` left the rendered README unchanged: its only
difference from HEAD is still the one prose hunk.

## Gate

The first gate passed: the sweep took 446 s, at rows 8855540-8871101. It
ran 15562 checks, 8008 native and 7554 C; 15538 passed, and 24 C checks
were skipped. It predicted, and found, the 52 first-ever ids:
`rjr.28`-`.43`, `gcwd.1`-`.6`, `rand.1`, `rand.2`, `globsel.46` and
`errtry.48`, in both modes. There were no flips, retirements, failures or
ghosts. The comparison controls passed, and liveness is 230.

The commit hook then refused the change twice:

- `cargo fmt --check` found two layouts in my validate.rs code, and
  `cargo fmt` fixed them.
- The complexity gate rejected `rejected_read_diag` at cc 10 / cog 5. The
  bars, three times the current means, were 10.49 and 4.14.

I moved the function's per-kind match, unchanged, into `BashName::refusal`
(cc 5 / cog 3). `rejected_read_diag` is now cc 6 / cog 2. The units passed
319/34/36 again.

Then the gated compiler and the refactored one each compiled 149 programs:
each of the 37 names read bare, read as `${N:-d}`, read inside a function,
and written but never read, plus a bare `$0`. Their stderr and exit status
were byte-identical. All 149 were refused with an SB50xx code; the
never-read writes drew SB5050 and its bash note.

A second gate ran on the final source and passed: the sweep took 447 s, at
rows 8871102-8886663. Its counts match the first: 15562 checks, 15538
passed and 24 C checks skipped. It predicted no first-ever ids and found
none. There were no flips, retirements, failures or ghosts, the comparison
controls passed, and liveness is 230. Only notes changed after it began.

## Not exercised

I did not run the QEMU gate, sash-trace's campaign or the C++ spec campaign.

## Noticed

- **"Assigned nowhere" for a function local.** On base and new alike,
  SB5031 says it of a name a function binds and the top level reads, as in
  `fn f { x=1; echo $x }; f; echo $x`. SB5018 now says the same in
  `rjr.33`'s shape. As I read it, "is not set in this scope" would be
  accurate. I left it, since SB5031's wording predates this change.
- **The partial `echo` line** is reachable through `random`, as above.

## Afterword: reporting (2026-12-27)

DG: "these veto lists are irksome. I need neither permission nor prodding to
act." Choices like those above are recorded here for him to read at need, and
reports stay brief. AGENTS.md's decision tree now says so, and asks for a
short gloss on a diagnostic code's first mention in a long response. I
withdrew this journal's two FLAGs, which asked DG to confirm `random`'s
classification and the converter recommendation, and status.md's tally of
veto lists. The converter task's two answered FLAGs no longer match the
FLAG listing, and two open tasks no longer ask for a wording choice to be
reported for veto.
