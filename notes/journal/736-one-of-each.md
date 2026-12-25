title: "One of each"
date: 2026-12-25

# One of each

DG, 2026-12-25, answering journal 735's question on combined terminal
modes, journal 734's FLAG on C++ trace support, and the cleanup and the
dd56 wording that journals 733 and 734 reported:

> reject second output flag; c++ trace support to backlog, scope TBD; delete failed builds, completed worktrees, and completed branches; explain "is superseded"

This entry makes a second output mode a driver error, along with the other
CLI inputs that were silently dropped. It puts C++ trace support on the
backlog, deletes the failed C++ build cohort, four worktrees and two merged
branches, and explains what I meant by "superseded".

## What changed

- **A second output mode is refused.** `native::check_mode_flags` now
  looks at every mode given, of `--emit-c`, `--emit-ir`, `--manifest` and
  `--extract`. A second, different one gives "sash: SECOND cannot be used
  with FIRST", and the same one twice gives "sash: MODE may only be
  supplied once". Both exit 1 before anything is read, admitted or
  compiled. `alt_output` keeps its lookup, but with one mode there is
  nothing left to rank, so the note admission and the output cannot
  disagree. `--skip-regex-validation` now requires just `--emit-ir`
  ("sash: --skip-regex-validation requires --emit-ir"), since the
  combinations it excluded are refused first.
- **The same rule for everything else the CLI dropped.** I applied the
  ruling to every input that was given and then ignored (see Choices):
  - `-o` and `-c` at most once ("sash: -o may only be supplied once"). The
    last one used to win.
  - `--sysroot=` and `--heap-size=` at most once ("sash: --sysroot= may
    only be supplied once"). `--sysroot=` was checked at its first value
    and applied at its last, so a bad root surfaced as a command missing
    from the source.
  - One input. A second file, or a file beside `-c`, gives "sash:
    unexpected operand 'X'" and the usage. A second file used to be
    ignored. Beside `-c`, the inline text compiled while its diagnostics
    named the file.
  - `--extract BINARY [SECTION]` refuses whatever follows except `--help`.
    Another mode is refused as above. An option, `-o` or `-c` gives "sash:
    FLAG cannot be used with --extract", an unknown option is unrecognized,
    and a further operand gives "sash: --extract: unexpected operand 'X'".
    Each used to be ignored: with `-o`, nothing was written and the source
    went to stdout.
- **Order.** `check_flags` now runs `--help`, then converter-only flags,
  modes, `--skip-regex-validation`, unrecognized flags and repeated values.
  `parse_cli_args` then refuses a repeated `-o`/`-c` and extra operands,
  and only then checks the sysroot, which moved out of `check_flags`. So a
  repeated `--sysroot=` is refused before either value is checked.
- **Records.** DD#138 rule 6 now says that one invocation runs one output
  and that a second output mode is refused before admission is considered.
  Its journal-735 bullet "Admission follows the output that runs" is struck
  in place, with the ruling after it.
  [q-combined-terminal-modes](../tasks/q-combined-terminal-modes.md) is
  closed as `decided`, with a Ruling section above its unchanged text. The
  man page states the one-input, at-most-once and `--extract` rules and
  the new `--skip-regex-validation` requirement; GUIDE and IR.md follow.
  The QEMU bridge needs no change: `contrib/qemu-spec.py` registers C only
  after a successful `--emit-c`, and a request with two modes now fails.
- **C++ trace support is on the backlog.**
  [cpp-trace-support](../tasks/cpp-trace-support.md) is open at P3, kind
  `component`, gated on DG deciding its scope. It lists three options:
  keep refusing, a note-only sink, or parity with every record DD#138
  rule 2 lists. My earlier recommendation, refuse now and add a note-only
  sink later, is recorded as not ruled on. The consumer keeps refusing
  notes. DD#138's last bullet, cpp-language-completion's FLAG paragraph,
  the inventory's trace-notes gap and trace-nb-wire-representation's struck
  FLAG phrase now point at the task.

## Specs

`cli.sh` runs in both modes, so its eight new ids are 16 rows. `trace.sh`
is native-only.

- **cli.82:** each ordered pair of different compile modes gives exactly
  "sash: SECOND cannot be used with FIRST", status 1 and no stdout.
- **cli.83:** each compile mode twice.
- **cli.84:** `--extract` with each compile mode, in both positions, and
  `--extract` twice.
- **cli.85:** `--no-taint`, `--sysroot=/`, `--heap-size=1M`, `-o` and `-c`
  after the section are each refused by name, and `-o`'s file is never
  written.
- **cli.86:** an unknown option after the section is unrecognized, and a
  second operand is refused.
- **cli.87:** a repeated `-o` writes neither file; a repeated `-c` is
  refused.
- **cli.88:** a second file, and `-c` beside a file, are refused with no
  `SB[0-9]{4}` code in stderr.
- **cli.89:** a repeated `--sysroot=` in both orders, and a repeated
  `--heap-size=`.
- **Rewritten in place.**
  - cli.53's extraction leg asserted that `-o` after the section was
    accepted, with the source printed. It now asserts the refusal, whose
    message names `-o` and not the option-looking operand, which keeps the
    spec's point.
  - irregex.1 drops the combined spellings and asserts the exact message.
  - nb.33 asserted SB5110 in both orders. It now asserts the two exact
    refusals.

## Choices made without DG

Each is reversible and listed for his veto.

- **"Output flag" read as the four modes**, counting `--extract`. `-o`
  with `--emit-c`, `--emit-ir` or `--manifest` stays accepted and ignored:
  the man page says it "does not redirect inspection or C output", and
  cli.53 relies on that. It is a question under Noticed.
- **The ruling extended to every silently dropped input:** a repeated `-o`
  or `-c`, a repeated value option, an extra operand, and anything after
  `--extract`'s section. A repeated value option is refused even when both
  values agree. A repeated boolean flag such as `--no-taint --no-taint`
  stays accepted, since repeating it changes nothing.
- **The message names the second mode**, so `--emit-c --manifest` says
  "--manifest cannot be used with --emit-c".
- **`--extract`'s section is its first operand**, and `--help` there still
  prints the usage.
- **cli.53 and nb.33 rewritten in place**, per journals 734 and 735.
- **C++ trace support is a `component` task**, not a FLAG or a question.
  DG ruled that it goes to the backlog; its scope is the task's first gate.
- **The inventory's owner stays** cpp-language-completion, which keeps the
  refusal until the new task replaces it.
- **sash-cpp/AGENTS.md is unchanged.** Its "Preserve the failed cohort as
  evidence" reads as a rule against reusing a failed cohort's directory.
  The cohort deleted below was recorded in journal 734 first, and DG
  directed its deletion.

## Deletions

**Failed builds.** The ignored `sash-cpp/build` held the cohort that
journal 734's re-run failed in. I removed everything at its top level except
`s734/` (805M), the passing run's build. That was 24 entries, 5632 files and
144M, all with mtimes from 2026-12-23 20:12 to 20:15. They were
`arithmetic_report`, `capture_report`, `consumer-controls/`,
`error_paths`, `file_report`, `generated/`, `greetings`, `job_report`,
`libsash_cpp.a`, `lifecycle.o`, `lifecycle_report`, `numeric_report`,
`option_report`, `pipeline_report`, `platform.o`, `platform_posix.o`,
`record_report`, `regex_report`, `rewrite_report`, `runtime.o`,
`sash-regex-check`, `stream_report`, `string_report` and
`terminal_report`.

**Worktrees.** Each was clean, with an uninitialized `exp` submodule, and
went with `git worktree remove`, without `--force`. The two spec histories'
row boundaries are recorded here because each database went with its
worktree.

| Worktree | Commit | Its spec.db |
|---|---|---|
| `/mnt/dg/src/safebash-convert-713` | `200a340c` | 824M; 7,814,751 rows, rowids 1-8,384,382; last row `52d06f65` at 2026-12-18T01:31:28Z; file sha256 `7cd2f38932182e55…` |
| `/mnt/dg/src/safebash-cpp-work` (36G in all) | `72b64b4f` | 869M; 8,208,559 rows, rowids 1-8,778,190; last row `822f9cf6` at 2026-12-17T17:53:49Z; file sha256 `f27f62d519e0c0a6…` |
| `/mnt/dg/src/safebash-port/base` | `13093856`, detached, in main | not recorded |
| `/mnt/dg/src/safebash-port/branch` | `e98fca88`, detached, not in main | not recorded |

`e98fca88` survives in the bundle
`~/.copilot/session-state/50f05e21-e838-4197-bd58-4b355f8ff3c5/files/port-reference-taint-walker-redesign.bundle`
(sha256 `7fdb8d31f2c1cdbb…`). `git bundle verify` reports it okay. It holds
`refs/heads/taint-walker-redesign` and requires `13093856`, which main
contains. With both worktrees gone, I removed `safebash-port`'s two
symlinks: `cur` pointed to the main checkout and `pre` to
`/tmp/port/f6/preroot`, which no longer existed. Then I removed the empty
directory and ran `git worktree prune`.

**Branches.** `git branch -d` deleted `cpp-current-main-integration`
(`72b64b4f`) and `sash-convert-713` (`200a340c`), both merged into main;
`git push origin --delete` removed both from origin. Origin now holds
`main` and `agent/dd56-signum-keyword`.

**Kept.**
- `agent/dd56-signum-keyword`. The next section explains it; whether to
  delete it is DG's call.
- `/mnt/dg/src/safebash-exp-c`, the independent experiment clone that
  journal 724.024 retained. It is a clone, not a worktree. It is clean, at
  `6b65b662` on `cpp-runtime-first-slice`, which main contains, and
  occupies 2.0G. It also holds `backup/cpp-runtime-before-hand-parser-20261101`
  at `f8c715ab` ("Port standalone C++ runtime to macOS", 2026-10-31), which
  is not in main's repository at all.

  > **Correction (journal 737, 2026-12-25).** That holds for the ref and its
  > tip commit, not for the work. Journal 724.009 rebased all twelve of its
  > commits onto `2fc6a22c`, identical under range-diff, and the rebased tip
  > `3ab0a613` is an ancestor of main. The other eleven original commits
  > remain in main's object store only as unreachable objects.
- `/mnt/dg/src/safebash-exp`, the experiments repository behind the `exp`
  submodule, which is not completed work.

## "Superseded"

The word was mine. Journal 733 says "DD#56 is implemented on main by other
commits, so as I read it the branch is superseded." Here is what I meant.

- **The branch.** `agent/dd56-signum-keyword` holds one commit, `4d8d3ecb`
  (2026-05-06, "DD#56: implement signum keyword, signal builtin, and END
  block"), on `bd95e71a`. Main has 1672 commits since that base.
- **It cannot be applied.** It touches nine files, and six of them, all
  under `sash/src/`, no longer exist: `codegen.rs`, `emit_janet.rs`,
  `lower.rs`, `printer.rs`, `rules/command_resolution.rs` and
  `transform.rs`.
- **Main delivered the same features separately.** `f1e8f45b` (2026-05-11,
  "DD#42 + DD#56: argv/argc builtins and END block signal model") delivered
  the END block, `signal N IGN/DFL/FLAG/EXIT` and `$(signum)`. It also
  closed `notes/tasks/dd56-signum-keyword.md`, the task the branch is named
  after.
- **Main later removed part of it on purpose.** `09a5bd49` (2026-11-05,
  "Implement checked EXIT/ERR terminal handlers (DD128)") removed END.
  DD56 now says "`END` is removed", and terminal.sh pins SB4054's "`END`
  is removed". The branch's only gate, `56.3` (`END { exit 42 }` exits
  42), asserts what main now refuses, and `56.3` is retired.
- **The model differs too.** The branch's handler wrote a volatile flag.
  DD56 now uses atomics, with EXIT dispatched at checkpoints.

Git still counts `4d8d3ecb` as unmerged, because main delivered the work in
different commits. `git branch -d` therefore refuses, and deletion needs
`-D`.

## Evidence

- **Before the change.** The pre-change binary (`1cebd5f2`, journal 735's)
  gave:
  - `--emit-c --manifest -c /bin/true`: status 0, with C printed.
  - `--manifest --emit-ir`: status 0, with IR printed.
  - `--sysroot=/ --sysroot=/nonexistent -c ls`: SB5011, "command 'ls' not
    found — use absolute path or define as function". The first root was
    checked and the second applied.
  - `--heap-size=1M --heap-size=2M`: status 0.
  - `-o first -o second`: only `second` was created.
  - `p.sh -v`: status 0, "sash: p.sh -> p (static binary)".
  - `-c 'x=$HOME' one.sash`: "one.sash:1:3: error [SB5018] $HOME is not
    available directly…", for inline text that never came from the file.
  - `one.sash extra.sash`: "sash: one.sash -> one.sash.out (static
    binary)", status 0, ignoring `extra.sash`.
  - `--extract BIN source --no-taint` and `--extract BIN source -o out`:
    each printed the source with status 0, and created no file.
- **After.** `--emit-c --manifest -c '/bin/true'` gives "sash: --manifest
  cannot be used with --emit-c", and `--emit-c --emit-c` gives "sash:
  --emit-c may only be supplied once", each with status 1.
- **Negative control.** The changed spec files against the pre-change
  binary turned exactly 21 rows red. Those were cli.82-cli.89, cli.53 and
  irregex.1, each in both modes, and native nb.33.
- **Records.** `sash-cpp/tests/check-inventory.py` passes (58 families). The
  touched task and decision headers parse as YAML.
- **The hook's checks.** After the gate, `cargo fmt --check` and `cargo
  clippy --tests -- -D warnings` passed for `sash`.

## Gate

`NEW=16 FLIPS=0 RETIRED=0 mk -p 1 gate` passed at rowids 8655216-8670489
on binary `e775db43`. Its rows record `a225895e`, the main commit the
uncommitted work sat on. The sweep took 443 s. The spec files were last
edited before it started, and no file under `sash/src` or `spec` has
changed since; only these notes have.

- 15274 checks ran, 7863 native and 7411 C, exactly the plan sums.
- 15250 passed. The 24 skips were all C, the same ids as journal 735's.
- The 16 first-ever ids were `cli.82`-`cli.89` in both modes, as
  predicted.
- No failures, flips, retirements or ghosts. The comparison controls, the
  static checks and the SB census in both directions passed.
- The unit suites passed 320, 29 and 34, unchanged from journal 735.
- Historical liveness was 230, as at journal 735's gate.

## Not exercised

- The QEMU/AArch64 gate. The refusals are argument checks that run before
  any target-specific step, and `cli.sh` runs in the compiler's kernel.

## Noticed

- **`-o` and `--heap-size=` are still accepted and ignored in some modes.**
  `-o` does nothing with `--emit-c`, `--emit-ir` or `--manifest`, and
  `--heap-size=` does nothing with `--emit-ir` or `--manifest`; `--emit-c`
  writes it into the C. The man page documents the `-o` case, and cli.53
  relies on it, so it may be deliberate. It is DG's question.
- **A single-dash token is an operand.** Only `-o`, `-c` and `-h` are
  options, as before. `sash -v p.sh` now reports "sash: unexpected operand
  'p.sh'", because `-v` is taken as the script; the pre-change binary said
  "sash: -v: No such file or directory (os error 2)". `sash p.sh -v` used
  to compile `p.sh` and ignore `-v`, and now reports "unexpected operand
  '-v'". Treating an unknown single-dash token as an unrecognized option
  would name the culprit, but would change which filenames sash accepts
  bare. A file whose name starts with a dash would still be reachable as
  `./-v`. `-` and `--` behave as before on both binaries: `-` is read as a
  file of that name, and `--` is an unrecognized option. That is also DG's
  question.
