title: DD#23 — External Command Resolution
status: partial

1. Resolve external command heads to absolute executable regular-file paths
   at compile time, using the build host or the selected directory/image sysroot.
2. Relative paths in command heads and `exec` targets are errors (SB5051);
   PATH search skips relative entries. Literal absolute heads and exec
   targets undergo the same executable-file check.
3. Resolution precedes semantic checks and reaches every executable capture
   body through the shared expression traversal.
4. Record resolved external dependencies in the manifest. Runtime execution
   does not search PATH; explicit `/usr/bin/env` delegation may do so.
5. Runtime `[[ -x path ]]` remains a test, not a compile-time command head.
6. A sysroot resolves as the kernel would resolve it mounted at `/`: one
   component at a time, every symlink followed inside the root (an absolute
   target restarts at the root's top), `..` taken from the directory reached
   and clamped at the root, and at most 40 links. A directory sysroot never
   reads the host's tree.
7. An image is listed once, by `unsquashfs -lln` (squashfs-tools 4.4 or
   later), before compilation starts. Every line must be an entry exactly as
   printed, the root first and no path twice, or the image is refused as a
   usage error. A symlink's target is the size column's length of bytes after
   ` -> `, and may not hold `->`.
8. Every path a program runs is UTF-8 and legible: no control characters, no
   Default_Ignorable code points, no whitespace but the space, and no
   trailing space. A path holding `/` is also in its one plain spelling: no
   `..`, empty or `.` component, and no trailing `/`. A command name, command
   path or `exec` target written in the source that breaks this is SB5117,
   whose message gives the plain spelling except for `..`.
9. A PATH search places the name under each absolute directory, written in
   its plain spelling. The first runnable match decides: if its path breaks
   rule 8 (not UTF-8, illegible, or through a `..`), the name is SB5011, and
   no later match is taken.
10. A command name or `exec` target is one bare word if the name has a bare
    spelling, and otherwise one single-quoted or cstring word, of which only
    a cstring can hold `'`. Among others, a name holding a space, a quote,
    `$` or `=`, or ending in `\`, has no bare spelling. Any other constant
    spelling, such as quotes or an escape the name does not need, a bare
    word for a name with no bare spelling, double quotes, or pieces, is
    SB5096, and its message gives the spelling to write. A command head that
    reads as an assignment to a non-name (`a-b=1`, `9x="y"`) keeps SB5011's
    assignment message. An empty name is SB4074, a part known only at runtime
    is SB5011, and a rule 8 fault is SB5117, whatever the quoting.

---

Sash does not walk PATH at runtime. External commands are resolved to
absolute paths at compile time.

## Compile-time resolution

The compiler resolves bare command names to absolute paths:

    grep → /usr/bin/grep

Resolution searches the build host or a target sysroot:

    sash compile script.sh                          # build host
    sash compile --sysroot=/mnt/target script.sh    # target root
    sash compile --sysroot=image.squashfs script.sh # squashfs image

Unresolved commands are fatal compile errors.

## Absolute paths in source

Sash-native scripts use absolute paths directly:

    /usr/bin/grep pattern file

An absolute path skips the PATH search, but it is held to the same
standard — see the SB5095 addendum below.

Function definitions cannot claim a path as a name. DD#125's accepted
2026-11-09 identifier rule rejects `/bin/true`, `./x` and every other
slash-containing function name at the definition, rather than allowing
checks to inspect an external while lowering calls a function.
Journal 681 implements the definition-name guard (SB4014).
This does not restrict external filenames or change their resolution.

## Existence testing

`[[ -x /path/to/binary ]]` replaces bash's `command -v`. No
`command` builtin in sash-native — it's a coercion target only.

## Coercion from bash

    # bash:
    if command -v docker >/dev/null; then docker build .; fi

    # sash (coerced):
    if [[ -x /usr/bin/docker ]]; then /usr/bin/docker build .; fi

The path comes from compile-time resolution. `command -v` is
eliminated; `[[ -x ]]` tests runtime existence.

## The env escape hatch

When a command genuinely can't be resolved at compile time (not on
the build host, runtime-only tool), use `env`:

    /usr/bin/env some-tool args

`env` is itself resolved at compile time. It performs PATH lookup at
runtime. The delegation is explicit, visible, auditable. Sash never
walks PATH — it delegates to a program whose job is to walk PATH.

## Manifest

In resolve mode, the compiler emits a dependency manifest listing
every external binary the compiled script requires.

## Security argument

When the sash binary runs atop a dm-verity squashfs, the absolute
paths in the binary + the hash tree guarantee exactly which code
executes. No PATH injection, no symlink tricks, no search ambiguity.

## Runtime

`sash_exec` takes an absolute path only. If the argument contains no
slash, that's a compiler bug — the runtime should not attempt PATH
search.

## See also

- DD#53 — Env var isolation ~~(PATH not readable unless via getenv+bless)~~
  Explicit getenv input follows current attest/forced-read rules.
- DD#45 — Export rejected (can't modify inherited PATH)

## Clarification (DG, 2026-06-21)

- **No bare externals reach the back-end.** Every external is mapped to an
  absolute path; this resolution must run **ahead of the front-end checks**
  (validate/taint/type-check), not in the transform as it does today. See
  `advance-dd23-resolution`.
- ~~**Taint source = `execve(2)`/`execveat(2)`.** Any captured output that
  passed through an exec is tainted (e.g. `printf`, `pwd` — real programs).
  In-process internal builtins (echo, getcwd, getpid, …) and inlined user
  functions are clean; `getenv`/`argv`/`arg` are tainted external input.
  See `tighten-cmdsub-taint-execve`.~~ DD127 makes every kernel-backed read
  tainted, including builtin output; buffer copies introduce no taint.
- **--sysroot incl. squashfs** is part of resolution (build host default,
  or a target dir / squashfs image root).

## Addendum (2026-09-03) — relative external paths are rejected (SB5051)

DG hit two coupled gaps while running an arg-parser with
`PATH=.:$PATH ./sash 17` (a `sash-getopt` capture). `sash-getopt` resolved to
the **relative** path `./sash-getopt` (a `.`-in-PATH match), and:

1. The CST taint pass (`command_name_is_taint_source`) detected externals with
   `name.starts_with('/')` — **absolute only** — so the relative-path capture
   was **not** flagged. Only the fail-closed SSA taint backstop (basename-based)
   caught it, producing an "SSA taint backstop" reject where a clean **SB5020**
   should have fired. That divergence is the symptom; the root is that a
   relative external path exists at all, which DD#23 forbids.

**Rule (reaffirming DD#23's "absolute path only / no search ambiguity"):**

- **Resolution never yields a relative path.** `resolve_command_path` searches
  only **absolute** PATH entries; a relative dir (`.`, `..`, an empty entry =
  cwd) is skipped. A command found solely via a relative dir is unresolved →
  **SB5011**.
- **A source-written relative external head is a compile error — SB5051.** A
  literal command head that contains `/` but does not start with `/` (`./x`,
  `../x`, `a/b`) is rejected uniformly in every position (top-level, `$( )`,
  pipeline stage). An **absolute** `/x` path is unaffected; a bare unknown name
  is still "not found" (**SB5011**), which is distinct from a relative-path
  error.
- ~~**CST taint hardening (defense-in-depth).** `command_name_is_taint_source`
  now uses `contains('/')` (not `starts_with('/')`), so a relative external
  would be tainted even if one ever slipped the rejection. The SSA backstop was
  already fail-closed (basename → tainted unless a known clean builtin/user fn).~~
  The historical classifier is replaced by DD127's read-boundary rule.

Impl: `resolve.rs` (`resolve_command_path` dir-skip; `resolve_command` SB5051;
`is_valid_command` defers relative heads so `resolve` owns the diagnostic),
`validate.rs` (`command_name_is_taint_source` → `contains('/')`). Specs
`errors.sh` relpath.1–6 (×3 modes). SB5051 is a new code.

## Addendum (2026-10-09) — an absolute command head must be an executable
## file (SB5095)

DG, on reading the DD#126 §2 journal: *"the /nonexistent should be caught
at compile time, yes?"* — and then: *"reject any path that doesn't resolve
(or is not executable - directory, device, mode 444 ...); new code"*.

### The asymmetry

Three spellings of "this program is not here", and only two were caught:

| head | before |
|---|---|
| `nonexistent_binary_xyz` | **SB5011** at compile time |
| `./nonexistent_binary_xyz` | **SB5051** at compile time |
| `/nonexistent_binary_xyz` | **compiled**, then 127 at runtime |

The uncaught one is the spelling the author was most explicit about.
`is_resolvable_external` returns false for any name containing `/`, so an
absolute head was never looked at — even though `resolved_path_exists`
(sysroot- and squashfs-aware) sat beside it and was already the answer for
every bare name. `--manifest` went further and listed
`/nonexistent_binary_xyz` as a dependency: a requirement the compiler knew
could not be met, asserted as fact.

### The rule

A **literal absolute command head** must name something the resolution root
reports as a **regular file with at least one execute bit**. Anything else
is **SB5095**, and the diagnostic names which fault it is:

- `no such file`
- `it is a directory`
- `it is not a regular file` (device node, socket, FIFO)
- `mode 0444 grants no execute permission`
- ~~`its symlink chain does not terminate`~~ `its symlinks loop or chain past
  the kernel's 40-link limit` — a 41-link chain ends, and the kernel's ELOOP
  cannot tell it from a loop (journal 739)

"Command not found" would have been the wrong sentence for four of those
five — a reader told that about a mode-0644 file goes looking for the file.

The resolution root is the same one the PATH search uses: the build host, or
`--sysroot=<dir>`, or `--sysroot=<image.squashfs>`. Symlinks are followed
(`/bin/sh -> dash` is a program), ~~in the image as well as on the host~~
every one in the path, in either kind of sysroot, as rule 6 says. Until
journal 739 an image followed only a path's last link, and a directory
sysroot read absolute targets from the host.

The rule applies uniformly in every position a command head appears —
top-level, pipeline stage, `$( )`, `&`, `-` — exactly as SB5051 does, and
to an `exec` target, where it matters most: ~~a failed `exec` has already torn
down the process image that would have reported it.~~ DD14 specifies failure
reporting in the still-running process; successful replacement does not return.

### Scope boundaries

- **`[[ -x /path ]]` is untouched.** This DD names it as *the* runtime
  existence test replacing `command -v`; rejecting it would delete the
  escape the DD prescribes. SB5095 reads command heads, not test operands.
- **Globs are untouched.** A head containing `*`, `?`, `[` or `$` is not a
  literal path, and `validate`'s `is_valid_command` already exempts it. The
  only failure SB5095 cannot afford is a false reject.
- **Relative heads still get SB5051, bare names still get SB5011.** Three
  distinct facts, three codes (`errors.sh` cmdpath.15-16 pin the
  distinction).

### The PATH search got the same rule

`resolve_command_path` tested `is_file()`, so a *present but unrunnable*
candidate won the search: a mode-0444 `cptool` early in PATH shadowed the
real one later, and the failure arrived at `exec` time with the shadowing
path already baked into the binary. It now requires an executable, which is
the shell's own rule, and keeps looking otherwise (`cmdpath.17`).

### What this costs, and why it is still right

**The chain-alternatives example is withdrawn.** This DD used to offer

    /usr/bin/grep pattern file || /bin/grep pattern file

which only makes sense if an absolute path may be absent. As DG and I read
it, that example is at odds with this DD's own spine: a hand-written
two-entry fallback *is* the search ambiguity the security argument forbids.
The sanctioned escapes remain `--sysroot` (resolve against the target, not
the build host) and `/usr/bin/env tool` (delegate the search, explicitly).

**It tightens cross-compilation.** Compiling for a root you do not have now
requires `--sysroot` or `env`. That obligation was always implied — a bare
name has been resolved against the build host since DD#23 was written — but
an absolute head used to slip it.

**It costs a spec idiom, and that needed a replacement rather than a
shrug.** Roughly a dozen specs provoked the runtime's exec-ENOENT branch by
naming a path that was never there. Those programs no longer compile, and
the branch is still live — a program can be removed, replaced or unmounted
between build and run. `spec/common.sh` grows `run_sash_vanish`, which
stages a real program, lets the compiler see it, and deletes it before the
binary runs. That is the honest shape of the case: the spec *is* the program
that disappeared.

### Deferred

DG: *"maybe add a `--target-user` switch to do fine-grained access
checking"*. The check today is coarse — *some* user can execute this. Which
user is a question the compiler cannot answer without being told who the
target runs as. Filed as `notes/tasks/target-user-access-check.md`.

Impl: `lib.rs` (`FileKind`/`PathFacts`/`PathMiss`/`root_path_facts`, and the
squashfs listing moved from `unsquashfs -l` to `-ll` so it can report type
and mode at all; journal 739 moved these to `sysroot.rs` and the listing to
`-lln`), `resolve.rs` (`command_path_fault`,
`resolved_path_executable`, the SB5095 arm in `resolve_command`),
`validate.rs` (`check_exec_target`). Specs `errors.sh` cmdpath.1-17.
SB5095 is a new code.

## Addendum (2026-10-27) — resolution reaches every `$( … )` body (B37)

~~Resolution is a rewrite that the taint pass depends on: a capture is a
taint source when its head contains a `/`
(`validate::command_name_is_taint_source`), and a bare head is left clean
because it might be a user function. So a command that resolution never
reaches keeps its bare head and reads as clean.~~ This records the classifier
before DD127, not a clean-producer exception to the current read boundary.

`resolve.rs` walked statements with a private copy of the expression walk,
and the copy skipped three places that the checkers' walk
(`Statement::cmdsub_bodies`) visits: a parameter expansion's index,
`$(( … ))` leaves and `(( … ))` tests. A command there stayed bare for the
checkers. The transform resolves heads again as it lowers
(`transform/resolution.rs`), so the program still ran the real `cat`:
`b=${m[$(cat f)]:-d}` compiled and used the file's content unattested.
Other shapes were caught only by the SSA backstop, which reports no
position.

The rule: resolution walks the same `$( … )` bodies, in the same order, as
the checkers. It reaches them through `Statement::cmdsub_bodies_mut`, the
mutable twin of `cmdsub_bodies` in `ir.rs`, and `ir::cmdsub_twin_tests`
pins the two walks to identical results, so there is no private walk left
to drift. One visible consequence: when an indexed assignment's value and
index both name a missing absolute program, the value's SB5095 is now
reported first, as SB5011's already was.

Impl: `ir.rs` (`cmdsub_bodies_mut`, `own_expr_roots_mut`,
`push_cmdsub_bodies_mut`, `walk_arith_expansion_roots_mut`,
`walk_test_operands_mut`), `resolve.rs` (`resolve_stmt`). Specs `taint.sh`
capres.1-20. Journal 538.

## Addendum (2026-12-26) — kernel-faithful sysroots and legible executed paths (SB5117)

DG, on the paths a program runs: *"In the case of what a safebash script
itself will later execute (and will be listed within the manifest), I think
strictness is justified: only UTF-8 and no newlines. Suggest other
constraints if any."* I proposed seven items and four ways to read an image;
DG ruled *"B; 1-5,7 yes; 6 no (scope creep)"*. Rules 6-9 above are the
outcome. Item 7, the source-text rule, is DD142. Journal 739.

### Two resolvers, and neither was the kernel's

An image and a directory sysroot were resolved by different code, and each
departed from the kernel that will run the program. Measured on the journal
738 binary:

- **A name could forge an image's listing.** The `unsquashfs -ll` output was
  split on newlines and a line that did not parse was dropped, so a directory
  path holding a newline followed by a whole entry line made the image appear
  to hold a program it does not (sq.16). The name and target of a symlink
  were split at the first ` -> `, so a symlink *named* `tool2 -> nothing`
  replaced the real `tool2`'s entry, and neither resolved (sq.19).
- **An image followed only a path's last link.** A merged-usr image
  (`/bin -> usr/bin`) refused `/bin/sh`, and a PATH search through `/bin`
  listed a later directory's program (sq.22, sq.23). `..` was taken from the
  text (sq.26), a target ending in `/` was looked up as part of a name
  (sq.27), and a chain stopped at 8 links where the kernel allows 40 (sq.28).
- **A directory sysroot read the host.** It handed `sysroot ++ path` to the
  host's own resolution, so an absolute symlink target, or a `..` past the
  root's top, was read on the build host, and the manifest listed programs
  the target does not have (sq.22, sq.24, sq.25, sq.27, sq.29).
- **Smaller faults.** A relative image operand starting with `-` was read by
  `unsquashfs` as an option (sq.30). SB5095 quoted a setuid file's mode
  without its setuid bit (sq.10). An image accepted a written head ending in
  `/` and listed it with the slash.

Rule 6 replaces both resolvers with one walk (`sysroot.rs`), which does what
the kernel does with the root mounted at `/`. A directory sysroot is read one
component at a time with `symlink_metadata` and `read_link`, never through
the host's own resolution.

### How an image is read (option B)

The options were (A) to query `unsquashfs` per path; (B) one strict listing;
(C) a squashfs reader in Rust, a new dependency tree with its compression
codecs; and (D) a pseudo-file listing (`-pf`), rejected on measurement. B
keeps the single listing and makes it sound:

- `-lln` prints numeric owners, so an entry line starts `MODE UID/GID`. The
  root comes first, and a directory comes before its contents.
- A name is found by position, so it may hold a space or ` -> ` (sq.19). A
  symlink's target is the size column's count of bytes after ` -> `.
- A line that is not an entry exactly as printed, or a path listed twice,
  refuses the whole image as a usage error. No part of it is trusted.

Why a name cannot forge an entry: a name holding a newline is listed first as
the last component of its own entry, because a directory precedes its
contents. The text after the newline then runs to the end of that line,
holding no `/`, or, for a symlink, reaches a `/` only in the target, after
` -> `. An entry line needs `MODE UID/` before its first `/`, and that holds
no `>`. So the line after the newline never parses, and the image is refused
(sq.16).

Why a target cannot forge one: a target holding a newline leaves its line
shorter than its length. Taking that length from the line's end, the parsed
target begins one byte early, and the byte before it is `>`; two bytes
early, and the byte before it is `-`; three or more, and the parsed target
holds `->`. The first two fail the ` -> ` that must precede a target, and the
third is refused because a target may not hold `->` (sq.17, sq.18). A NUL
truncates a printed target the same way.

Residual: squashfs-tools before 4.5.1 prints a name holding `/` or NUL
unchecked, which a crafted image can contain; the argument above needs
names without them. sash does not check the installed version. `-lln` itself
needs 4.4.

### What a program may run

| Item | Rule | Disposition |
|------|------|-------------|
| 1 | No control characters (`Cc`) | accepted, rule 8 |
| 2 | No `Default_Ignorable_Code_Point` | accepted, rule 8 |
| 3 | No whitespace but U+0020, and no trailing space | accepted, rule 8 |
| 4 | One plain spelling: no `//`, `.`, `..` or trailing `/` | accepted, rules 8-9 |
| 5 | Not doing: ASCII-only, NFC, confusables, metacharacter bans, length limits | agreed |
| 6 | File-trust checks (owner, writability) and symlink/shebang provenance | declined, scope creep; not filed |
| 7 | The same standard for source text | accepted, DD142 |

The rules read the path the program executes, not the symlink targets along
it. Spelling is a property of the text, so it is judged before the file is
looked for: a written path that names nothing is refused for its spelling
alone (cmdpath.18). `..` is refused rather than resolved, because the kernel
takes it from wherever a symlink before it leads, so the text cannot say
which program runs (cmdpath.19, cli.120).

A written name, path or `exec` target is **SB5117**, and the message gives
the plain spelling except for `..` (cmdpath.18-22). A PATH match keeps
**SB5011**, as journal 738's non-UTF-8 match does (DG: keep SB5011). Its
directory is joined in its plain spelling silently (cli.119), and a first
match through `..`, or at a path that does not read as what it is, refuses
the name (cli.120, cli.121). Every diagnostic that echoes a name or path
writes each unseen character as its `$'…'` escape and names it, so the
message cannot carry a terminal control sequence of its own.

SB5095's message now names its subject in both positions: `command path`
or `` `exec` target ``. A 41-link chain ends, so the old clause "its symlink
chain does not terminate" was false of it; the clause now covers both causes
of the kernel's ELOOP (sq.28, struck in place above). ENOTDIR still reports
"no such file", in every root (sq.27).

Impl: `sysroot.rs` (`Walk`, `resolve_in_root`, `parse_listing`,
`read_squashfs_listing`), `legible.rs` (the three classes and the escape),
`resolve.rs` (`executed_path_fault`, `PathFault`, `resolve_command_path`).
Specs `cli.sh` sq.16-30 and cli.119-121, `errors.sh` cmdpath.18-23,
`exec.sh` ex.59-63.

## Addendum (2026-12-26) — how a command name is written (rule 10)

Rule 10 gathers a rule that had lived only in journals, DD#14's `exec`
bullet and the parser's comments. DG set it on 2026-10-10 (journal 488): a
quoted head "should only be used when there is no unquoted way to say the
command name". On 2026-10-11 (journal 493) he split its diagnostics by
constancy and made an empty name SB4074, and one code, SB5096, took both
directions of the one rule. Journal 517 held compiler-owned intrinsics to
it and accepted a whole `$'…'` word where quoting is needed; journal 739
held `exec` targets to it.

Journal 740 found it applied only to a head whose spelling held a quote
character. An unquoted constant that is not one bare word reached the
general SB5011, whose reason, "a variable or expansion can't be resolved at
compile time", is true of none of them. Measured on journal 739's binary
and the new one:

| Head | Was | Now |
|------|-----|-----|
| `ech$\\o`, `$\\x` | SB5011 | SB5096: write `ech\o`, `\x` |
| `echo$\n` | SB5011 | SB5117 (rule 8) |
| `echo$`, `=1` | SB5011 | SB5096: write `'echo$'`, `'=1'` |
| `a$\'b` | SB5096: write `'a'b'` | SB5096: write `$'a\'b'` |
| `9x="y"`, `a-b='x'` | SB5096: write `'9x=y'` | SB5011's assignment message |
| `'x\'`, `$'x\\'` | SB5096: write `x\` | accepted |
| `=`, `==`, `x\;` | runs | SB5096: write `'='`, `'=='`, `'x\'` |
| `$`, on PATH | SB5011, not found | SB5096: write `'$'` |
| `'$'`, `exec '$'`, on PATH | SB5011, not found | runs |
| `exec ./x` | SB5011, not found | SB5051, as the head `./x` is |

The parser now judges every head that is not one bare word: one quoted,
escaped with a `$\X` cstring (DD#115 rule 5), or spelled in pieces, as a
literal `$` (DD#64 rule 4) or an `=` leaves it. A head that reads as an
assignment to a non-name is exempt by that reading, whatever its value's
quoting, so `a-b=1` keeps its message without the old proxy of looking for
a quote character (qhead.20), and SB5011's reason is again true of every
head that receives it (qhead.21). `'a'b'` is not one word, so a name
holding `'` is advised as a `$'…'` word. A trailing `\` continues the line
or, at the end of the file, vanishes (DD#64 rule 2), so a bare `x\` alone
on its line does not name `x\`: followed by `echo hi`, it reads as `xecho`.
That is where the old advice for `'x\'` led, and only a spelling that hangs
on what follows, such as `x\;`, named it. Such a name now has no bare
spelling, so its quoted forms are accepted.

A bare word is judged too when its name has no bare spelling. A lone `$`,
`=` or `==`, or `x\` before a separator, reads as the name it spells. So `=`
ran beside `'='`, and once `'x\'` was accepted, `x\;` beside it: one name
had two spellings (qhead.47-51). The spelling SB5096 gives is then
searched for like any other name. The PATH search skipped a name holding
`$`, so `'$'` was not found while it stood on PATH (qhead.52). And an
`exec` target spelling a relative path is SB5051 under rule 2, as a head
is; it was reported not found, though nothing had searched for it
(relpath.7).

Impl: `parse/parser.rs` (`normalize_command_head`, `head_is_judged`,
`superfluous_quoted_head_diag`, `wrong_quoted_head_diag`), `parse/lexer.rs`
(`has_bare_spelling`), `validate.rs` (`malformed_assignment_target`, shared
with the parser, and `is_valid_command`'s PATH search), `resolve.rs`
(`check_path`, shared by heads and `exec` targets). Specs `errors.sh`
qhead.20-21, qhead.34-52 and relpath.7.
