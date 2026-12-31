title: DD#53 — Env var isolation
status: implemented

1. Sash bindings and environment variables are separate namespaces with no
   implicit mirroring.
2. Read environment data through `getenv`: explicitly handle/discard bare
   lookup status, or supply an eager string default for absence. Every form
   remains tainted; present-empty never selects the default (DD24/DD101).
3. Delegate per-command environments to `/usr/bin/env`. A sash binding is
   resultless and needs a separator before a following command (DD71).
4. `cd` requires exactly one directory argument, literal or computed.
5. Names bash defines (`RANDOM`, `IFS`, `SECONDS`, …) or imports from the
   environment (`HOME`, `PATH`, `PWD`, …) have no special meaning. Reading
   one is refused (SB5017/SB5018, naming any sash alternative) unless every
   path to the read has already assigned it, so a binder that reads its own
   name (`str PATH=/x:$PATH`, `PATH+=…`, `(( SECONDS++ ))`) is refused too.
   An assigned one is an ordinary variable. A function starts from all of
   its calls, EXIT from every point that leaves for it, and ERR from nothing.

---

Sash variables and environment variables are completely separate
namespaces. There is no implicit mirroring in either direction.

## Reading env vars

The explicit environment read is `$(getenv NAME [DEFAULT])`.
The result is tainted (DD#24) and ~~must be blessed before use.~~ requires
legal attest or an explicit forced read under DD91/DD93.

Without DEFAULT, DD101 requires explicit handling of lookup status through
a legal capture-condition, or discard inside `$(- getenv NAME)`. Using the
string does not consume that status, and taint validation does not replace
presence handling. An ordinary eager string DEFAULT instead handles absence
and yields only the selected tainted string. Present-empty does not select it.
Mandatory handling and the default form are implemented in native and C
(`require-getenv-status-handling`, journal 663); journal 674 records general
eager defaults.

`$HOME` in sash source refers to a sash variable named `HOME`. It
does NOT implicitly read the `HOME` environment variable. If no sash
variable named `HOME` has been assigned, ~~`$HOME` is empty.~~ ~~its read is
subject to the ordinary undeclared-name check.~~ its read is SB5018, which
says that sash does not import `HOME` and offers `$(getenv HOME)` (rule 5).
A program that assigns `HOME` reads its own variable.

Scripts that need env values must be explicit:

<del>

```bash
home=$(getenv HOME)
bless home [[ -d $home ]]
```

</del>

The current `attest` spelling appears in the `cd` example below.

Auto-bless patterns in `known_externals.rs` provide conservative
validation for common env vars, but the explicit `getenv` call is
still required.

## Writing env vars

There is no mechanism to push sash variable changes back to the
environment. No `export`, no `declare -x`, no `sash_setenv`.

The `export` keyword is a compile error (SB5001, DD#45 amendment).

## Per-command env vars

Delegate to `/usr/bin/env`:

```bash
/usr/bin/env FOO=bar /usr/bin/grep pattern file
```

Sash has no prefix-assignment syntax for env vars. The coercion from
bash `FOO=bar cmd` prepends `/usr/bin/env`. This keeps all env var
manipulation outside the compiler and runtime.

DD71's 2026-11-09 boundary rule also rejects `FOO=bar cmd` as an
implicit sequence of a sash binding and a command. Write `FOO=bar; cmd`
for that sequence, or use a newline; neither form sets the command's
environment. One or several bindings follow the same rule, with or
without a declaration keyword. ~~Enforcement is pending in
`q-statement-form-residuals`;~~ SB4085 (binding list form refused)
enforces it (journal 754, errors.sh 71.10-71.15), and its advice before a
command names `/usr/bin/env NAME=VALUE CMD`. `/usr/bin/env` remains the
explicit environment mechanism.

sash-convert coerces a bash prefix on an external command into that
spelling, including empty values, pipeline stages, a leading redirect and
a prefix inside a capture. A prefix on a function, a bash builtin or a
computed command has no `/usr/bin/env` meaning, and neither does an
append, array-literal or subscript entry. Such a line is left as written
with a `# MANUAL:` note naming the reason. A capture in an entry is not a
binding, so it gets no attest hint (convert.sh 57.264-57.266).

## Rationale

The bash model — where shell variables and env vars share a namespace,
with `export` flagging which ones propagate — is a source of confusion
and security bugs. Sash makes the boundary explicit:

- Env vars are external input → tainted by default
- Sash vars are program state → ~~clean unless assigned from tainted source~~
  unresolved taint persists until legal resolution (DD128)
- The boundary crossing is always visible in source ~~(`getenv` + `bless`)~~
  through getenv and attest.
- Auditors can grep for `getenv` to find every env-var dependency

## Supersedes

The implicit getenv fallback from experiment 027.

## See also

- DD#24 — Taint quarantine and bless (getenv as taint source)
- DD#42 — getenv and argv as builtins (explicit-origin forms)
- DD#45 — Export rejection amendment (SB5001)

## Addendum 2026-09-12 — getenv reports a lookup status

`$(getenv NAME)` now carries a **lookup status**: unset is a failure, set
(including set-to-empty) is a success. This makes unset and `NAME=""`
distinguishable, which they were not before. ~~Uncaught is allowed.~~
For this bare form, the value is `""` for both absence and present-empty, but
status must now be explicitly handled or discarded (DG, 2026-11-12).
Taint remains independent.
The defaulted form added by DG on 2026-11-13 instead resolves absence
within the lookup and returns only a string.
See [DD#101](DD101-getenv-lookup-status.md).

Note the examples above use `bless`, which DD#93 renamed to **`attest`**.

## Addendum 2026-09-25 — `cd` requires its directory (SB4066)

Env isolation has a consequence for `cd` that was never written down: with no
implicit `$HOME`, a bare `cd` has nowhere to go. Both backends answered that
silently — `$? = 0` and `test_result = 1`, i.e. **success**, with the working
directory unchanged, where bash goes to `$HOME`. A second argument was dropped
just as quietly (`cd /tmp /var` chdir'd to `/tmp`). Neither form had a spec.

`cd` now takes **exactly one argument**; zero or more than one is **SB4066**.
Unlike `close`'s fd (SB4052), the argument need **not** be a literal — a path
is not a runtime-chosen descriptor, so `cd $dir` stays legal. A script that
wants the home directory must say so under the usual rules:

```bash
h=$(- getenv HOME)
attest h [[ -d $h ]]
cd $h
```

Here presence is deliberately discarded; the directory attest checks the
value instead. The explicit `-` satisfies DD101 without weakening taint.

This closes the last of the "defensive" silent-no-op branches in the two
filesystem/fd builtins: the guards in `handle_cd`, `handle_close`, `emit_cd_c`
and `emit_close_builtin` are now assertions naming the validator code that
makes them unreachable.

Impl: `validate.rs` (`check_cd_arg` → SB4066, dispatched from
`check_command_head` beside `check_close_arg`), `codegen/inst_handlers.rs`,
`emit_c.rs`. Specs `spec/errors.sh` cd.1–cd.3 (both backends). SB4066 is a new
code.

## Addendum 2026-12-26 — bash's names are ordinary names (journal 744)

DG: "bash-like names should get an error like SB5031 if someone tried to use
one as they would in bash, i.e. without setting it, possibly with an addendum
that unlike bash, the name is not special. If the author explicitly sets it,
they should be able to use it."

Before, every read of a listed name was refused, even where the program bound
the name itself. `str HOME=/x; echo "$HOME"` drew "$HOME is not available
directly — use $(getenv HOME)", and `int RANDOM=5; echo "$RANDOM"` drew
"$RANDOM does not exist in sash". A bare `IFS=,` was refused at the binder
(SB5009). No DD reserved these names; they were reserved in effect, and
`q-reserved-name-writes` asked whether to say so at the binder.

Now the refusal is the read that SB5031 would refuse for any other name, and
it says how bash differs:

    '$HOME' is assigned nowhere — unlike bash, sash does not import HOME from
    the environment. Read it with $(getenv HOME), or assign HOME first to use
    it as an ordinary variable

Bash's own names (SB5017) say "sash gives RANDOM no special meaning" instead.
Where sash has its own spelling, the advice names it: `$(random)`,
`$(epochseconds)`, `$(getenv HOSTNAME)`, or `$(getcwd)` for `PWD`
(`rjr.40`-`rjr.43`). `IFS` adds "(word splitting is eliminated by design)".
`$0` is unchanged (SB5017, `$(arg 0)`). Further:

- A bound name is an ordinary variable in every read channel: words,
  arithmetic, subscripts and collection operands (`rjr.18`, `rjr.19`,
  `rjr.28`-`rjr.36`).
- A binder that is never read is SB5050, as for any name, with a note that
  the write has no bash effect. For an environment name, it does not change
  the environment of the commands sash runs, and `/usr/bin/env NAME=… CMD`
  does that; for a shell name, the write has no other effect (`rjr.38`,
  `rjr.39`). The `IFS` binder refusal is gone (`22.2`).
- A function of the same name makes the read SB4019, as for any function
  name (`rjr.37`).
- A default does not opt out: `${HOME:-none}` with no `HOME` bound is still
  SB5018 (`bvb.3`).
- ~~"Binds" is SB5031's scope rule, which is flow-insensitive. A binder that
  reads its own name, `str PATH=/usr/local/bin:$PATH`, compiles and reads the
  meaningful zero, giving `/usr/local/bin:`, exactly as an ordinary name
  does. Whether such a binder should count is
  [`q-bash-name-self-reference`](../tasks/q-bash-name-self-reference.md).~~
  The addendum below makes the rule flow-sensitive.

No DD listed bash's shell names before; rule 5 is their first record.

## Addendum 2026-12-27 — assigned before it is read (journal 745)

DG, on [`q-bash-name-self-reference`](../tasks/q-bash-name-self-reference.md):
"in the example str PATH=/foo/bar:$PATH, logically there is a read of $PATH
prior to the setting of PATH which would be an error akin to SB5018." That
is the task's option (c): a read of a listed name is refused unless every
path reaching it has assigned the name. Other names keep SB5031's scope rule
and its meaningful zero.

A read that a binding can see, but that some path reaches unassigned, says
so:

    '$PATH' can be read here before it is assigned — unlike bash, sash does
    not import PATH from the environment. Read it with $(getenv PATH), or
    assign PATH on every path before this read to use it as an ordinary
    variable

A name bound nowhere keeps the "is assigned nowhere" text above. The analysis
(`validate/name_flow.rs`) tracks only the listed names:

- A statement's reads see the state before it. A declaration assigns its
  names in order, so `str PATH=/bin X=$PATH` is legal (`rjr.56`), and a bare
  `str PATH` assigns its meaningful zero. `+=` and `(( SECONDS++ ))` read
  first (`rjr.46`, `rjr.47`).
- An `if` without `else`, a loop body and a dispatch without a default may
  not run (`rjr.48`, `rjr.49`). An arm that leaves by `exit`, `fail`,
  `return`, `break` or `continue` does not weaken what follows (`rjr.58`).
- A function starts from what every call to it has assigned (`rjr.50`,
  `rjr.60`). A call, including `$(f)`, which runs `f` in-process (DD139),
  then assigns what every return of `f` has assigned (`rjr.59`). A forked
  call (`f &`, `$(exec f)`, a pipeline stage) assigns nothing (`rjr.54`,
  `rjr.55`).
- EXIT starts from what every exit has assigned: the end of the program,
  each `exit` (including one in a function), a top-level `return`, and each
  `signal N EXIT`, which can leave at any later point (`rjr.51`, `rjr.52`,
  `rjr.61`).
- ERR starts from nothing, as a failure can reach it from anywhere, and a
  call in ERR assigns nothing, since a failure can abandon it part way
  (DD136). ERR must assign a listed name itself before reading it
  (`rjr.53`).

Its precision boundaries, all conservative (they refuse, never admit):
`while true { PATH=/a; break }` does not count as assigning; a `for`
variable is not assigned after its loop; a capture in a condition, pattern,
redirection or arithmetic assigns nothing, nor does an arithmetic call
(`$(( (f) ))`); `unset` neither assigns nor unassigns.
