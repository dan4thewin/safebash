title: "The open belongs to the command"
date: 2026-12-27

# The open belongs to the command

DG asked:

> commence with the runtime-failure-classification tasks, with special
> attention to inconsistencies like mkdtemp needing no status handling vs.
> $(arg N) requiring it - is there a more consistent choice or is the
> existing behavior justified?

The parent task asks for an inventory of every sash-owned runtime failure
path, by operation, cause and the state it leaves behind. I took that
inventory from the actual producers in `sash-rt/src/lib.rs`, native codegen,
`emit_c.rs` and the DD136 attempt analysis, and probed each family in
native and C. Four families of these paths were bugs that existing rules
already decide, and this session fixes them. The rest are either settled
or need a ruling.

## mkdtemp versus `arg N`

As I read DD55 rule 1, the split is principled. Its line falls between an
**answer** and an **operational failure**:

- *Answers carry a compile-time obligation* to consume or discard them:
  lookup presence for `arg`/`getenv` (DD101) and status function results.
  When a lookup comes back absent, nothing has failed. Absence is a normal
  answer that the text cannot show, because it looks exactly like a
  present empty value. DG's own words on this, in journal 629: "the
  intrinsic isn't failing, but the lookup … fails".
- *Operational failures carry the implicit check*: an unhandled one aborts,
  and a condition or `-` continues. Examples are externals, captures,
  `mkdtemp`/`getcwd` (DD130 rule 7), slurp, redirects and `cd`. A failed
  `mkdtemp` is a failed operation with an errno. No program wants to read
  that as a normal answer.

There are three options:

- **(A) Recommended:** keep the split, and record the criterion in DD55
  together with its current members.
- **(B)** Give `mkdtemp` an obligation. This splits `$(mkdtemp)` from
  `$(mktemp -d)`, and it demands ceremony that only restates what the
  implicit abort already does.
- **(C)** Give lookups the implicit check. This reverses DD101 and DG's
  ruling recorded in journal 629.

Under (A), three inconsistencies remain, all in `read`/`readline`, which
have an answer (record or EOF) but no I/O-error channel:

- `readline` reports a read error such as `EISDIR` as EOF
  (`bug-readline-error-reported-as-eof`).
- A bulk `read a < /` aborts with "sash: read failed", even under `if`.
  The message names neither argv0 nor the cause.
- A bare `readline` statement drops its answer without any obligation,
  and `$?` reads 0 after EOF.

## The bugs

**1. Unchecked contexts did not handle a redirect's open failure.** DD130
makes an attached redirect part of its command's failure surface (the
DD70 addendum: "Under a legal `-`, it is discarded and execution
continues"). The guards asked only whether the command sat in a
condition, so each of these aborted while the same command's ordinary
failure was handled:

- `- cmd > missing`, including on `:`, readline, read, status calls and
  fd-only `exec`;
- the right side of a caught `&&` list, in `if` and in `while`;
- a capture-condition's producer, which is `recoverable-file-failures`
  gate 8;
- `return` forwarding, which is `bug-return-exec-redirect-setup-aborts`;
- `$(- cmd 2>missing)`.

The fix is one predicate, `ssa::redirect_failure_handled(in_condition,
checked) = in_condition || !checked`. A command is unchecked under `-`,
under a capture-condition, and wherever `uncheck_last_condition_inst`
consumes the result. `ReadLine`/`ReadArray` gained the `checked` field that
`Command` already had. Three sites decide:

- the per-instruction guard for attached redirects, in native and in C;
- `scope_checked` for bracketed scopes (read, readline, prepared commands,
  fd-only `exec` with an executing target);
- `inline_function_body` for function-call scopes.

A handled failure is silent. It restores descriptors, skips the body,
leaves a read target untouched and does not take an attempt's recovery
jump. Suppression still stops at a called body (55.163/55.164).
`attempts.rs` uses the same predicate, so DD136's ERR analysis matches
what ships.

**2. An inherited `SIGCHLD=SIG_IGN` fabricated statuses.** Linux reaps
the children itself, `waitpid` fails with `ECHILD`, and `sash_wait`
returned 127, which a condition read as an ordinary false. The fix has two
parts:

- `sash_startup` resets `SIGCHLD` to the default, so children inherit the
  default too.
- Any other wait failure is now fatal, like a failed fork. The child's
  verdict is unknown, so `||` must not see one.

**3. "error 0".** These paths returned -1 without setting errno:

- a dynamic redirect target or `cd` operand that does not fit in
  `PATH_MAX`, which now reports `ENAMETOOLONG`;
- an empty `cd`, which now reports `ENOENT`, the kernel's answer for
  `chdir("")`.

**4. A NUL in a dynamic redirect target or `cd` operand acted on the
prefix.** The runtime copied the counted string into a C string and
silently opened or moved to the truncated path. `check_path_arg` now fails
with `EINVAL` before the syscall. DD135 already makes a filename test
false on an interior NUL before lookup, and `mkdtemp` fail on a
NUL-bearing parent.

## Choices made

These are reversible and recorded here:

- the startup `SIGCHLD` reset;
- a fatal wait error with status 1;
- `EINVAL` for a NUL path;
- `ENOENT` for an empty `cd`;
- the `PATH_MAX` bound: `redirect_s` failed at 4095 bytes, and `cd` at
  4096. Both now accept 4095 bytes plus the NUL;
- a `-`-discarded failure inside an attempt continues rather than
  recovering, because the discard is the nearer handler.

`emit-ir` is unchanged. Its read facts remain target and fd
(`docs/IR.md`).

## Specs and controls

`errors.sh` adds 55.151–55.185:

- 55.151–55.162 cover the forms above;
- 55.163–55.169 guard the boundaries: neither `-` nor a capture-condition
  reaches into a called body, an unhandled list or capture still aborts, an
  operand failure is not forwarded, and a failed `execve` (127) or an argv
  NUL (1) stays terminal;
- 55.170–55.176 cover the runtime fixes, with strace injection on `wait4`
  for 55.176;
- 55.177–55.185 repeat the forms through a bracketed scope.

55.26 and 55.62 asserted DD70's superseded rule, so I rewrote them in
place.

**Negative control.** The base-commit binaries, in both modes, turned
exactly the predicted 29 specs red: 55.26, 55.62, 55.151–162 and
55.170–184. The guards 55.163–169 and 55.185 passed.

**Reversion stubs.** Each turned only its predicted specs red:

- reducing the predicate to `in_condition`: 12 specs, and later `ex.29`;
- dropping the `suppressed` test in `inline_function_body`: 55.153 and
  55.157;
- each runtime fix: its own one or two specs.

At first, reducing `scope_checked` to its old form turned nothing red: no
spec pinned the scoped path. That empty result is why the 55.177–185 block
exists. Afterwards, the same stub turns 55.177–184 red.

**The first gate failed** on an unpredicted flip: `ex.29` in `exec.sh`
asserted that `- exec 9> ex_missing/file` aborts. It dated from journal 517,
before DD130, and was a third copy of the superseded rule. My search for
such specs had matched only targets with a leading slash. It is rewritten
in place to assert continuation. The base binaries and the predicate stub
each turn exactly `ex.29` red in both modes. The second gate predicted
FLIPS=2 and passed at rows 8917934-8933603. It ran 15670 checks with no
failures, and the two flips were `ex.29`.

Process note: stopping a slow `sqlite3` shim call in the middle of a
refresh truncated `.indexnudge-rust.db` to 0 bytes. The next call rebuilt
it from scratch. Run many index queries as one query, never one call per
range. Between the two gates, status.md's generated block showed the failed
sweep. The second gate's own `test` → `status` prerequisite wrote it, not
the failed gate, whose `&&` guard held (journal 518).

## Needs a ruling

1. Principle (A) above.
2. `EMFILE`/`ENFILE`/`ENOMEM` from redirect open, fd save and pipe
   creation. The precedents conflict:
   - every open errno is recoverable today;
   - an fd-save failure is fatal;
   - pipe2 `EMFILE` is recoverable (p518.21);
   - fork `EAGAIN` is fatal.

   As I read DD130's criterion, a failure that leaves descriptor state
   clean is recoverable.
3. Record `random`'s classification. Journal 744 made its failures fatal,
   but no DD rule records that yet.
4. The `read`/`readline` error channel, the bare-`readline` obligation, and
   `$?` after EOF.
5. Whether to reject `signal 17 IGN` at compile time. With it, the kernel
   reaps every child itself, so every external now dies with a fatal
   `wait: error 10` (`ECHILD`). Before this change it reported a
   fabricated 127.
6. The restated gate 3 of `bug-builtin-stderr-backup-restore`.

Still open elsewhere: the DD88 slurp capture-condition (`if t=$(< f)` is
still SB4025) and the other file APIs in `recoverable-file-failures`. The
inventory itself is in `runtime-failure-classification`.
