title: "Bytes, and one grammar"
date: 2026-12-25

# Bytes, and one grammar

DG, 2026-12-25, answering journal 737's three questions:

> 1. accept and document; 2. no backward-compat needed, strive for consistency, if the OS treats a path as legal, I see no reason to demure; 3. drop clone, no bundle, old journal links may go stale - should probably avoid excessive references to specific commits, things important enough to have enduring links should have tags

This entry applies the three answers.
- A standard input closed at startup is now the documented input dual of
  DD133's discard.
- Every tool takes a path as bytes, so a name the OS accepts is no longer
  refused for not being UTF-8. Script and input text must still be UTF-8.
- Reading PATH as bytes fixes a `sash` bug: one PATH directory whose name
  was not UTF-8 made every external command "not found".
- The helpers now share `sash`'s grammar; `sash-getopt` does so within
  getopt(1)'s interface.
- The clone is deleted without a bundle, and AGENTS.md records DG's rule on
  commit citations.

Two findings need DG. The manifest splits a path that holds a newline, and
a command whose first match is at a path that is not UTF-8 is still refused.

## Journal 737's questions

- **A closed stdin: "accept and document".**
  [DD133](../decisions/DD133-cli-stdout-failures.md) gains rule 5, and
  [the task](../tasks/bug-closed-stdin-reads-as-empty.md) is closed as
  decided.
- **Helper harmony: consistency, without backward compatibility.** Every
  helper adopts `sash`'s rules, which overrides my recommendation to keep
  each helper's usage status and help stream.
  [The question](../tasks/q-helper-cli-harmony.md) is closed as decided.
  "If the OS treats a path as legal" reaches `sash` itself, which journal
  737 had made refuse any argument that was not UTF-8.
- **The clone: dropped, without a bundle.** `/mnt/dg/src/safebash-exp-c`
  is deleted. Its backup ref held the only copy of the commit journal
  724.009 cites at line 18, so that citation no longer resolves, as DG
  accepted. AGENTS.md's Key docs section now asks for sparing commit
  citations, and tags for anything that needs an enduring link.

## What changed

### `sash` takes paths as bytes

Every file name and path value is used as given:
- the script operand;
- `-o`;
- `--extract`'s binary;
- the values of `--sysroot=`, `--runtime-lib=` and `--linker=`.

`cli.rs`, `lib.rs`, `native.rs` and `resolve.rs` carry them as `OsStr`,
`OsString` and `PathBuf` from `args_os` to the system calls. The sysroot
code passes an image's name to `unsquashfs` as given and reads its `-ll`
listing as bytes. A message shows such a name with U+FFFD for each invalid
byte (`Path::display`), so diagnostics stay UTF-8 text.

The text the compiler reads must still be UTF-8. `-c`'s operand, a script
file and standard input each fail with status 1 and one message, and
nothing is written:

    sash: LABEL: the script is not valid UTF-8

LABEL is `-c`, the file's name or `standard input`. `sash-convert` uses the
same sentence. `sash-expand`, which reads assignments rather than a script,
says "the input is not valid UTF-8".

A value from a fixed vocabulary is read lossily and refused as an unknown
value. This covers `--target=`, `--heap-size=` and `--extract`'s section,
for example `sash: --target=�: unsupported target (expected aarch64 or
x86_64)`.

### PATH is bytes too: a bug fix

`resolve_command_path` read PATH with `std::env::var`, which fails on a
value that is not UTF-8, and `unwrap_or_default()` turned that failure into
an empty PATH. So one PATH directory whose name was not UTF-8 made every
external command SB5011 "not found", while the shell found them all. It now
splits PATH's bytes, as the kernel does (cli.115, red on journal 737's
binary).

A search now ends in a three-way `PathSearch`:
- `Found`;
- `Missing`;
- `NotUtf8`, when the first runnable match lies under a directory whose
  name is not UTF-8.

The resolved head replaces the command's word as a `String` in the checked
program, and the IR and manifest that carry it are text, so `NotUtf8` is
SB5011 with its own message (cli.116):

    -c:1:1: error [SB5011] command 'cli115tool' is found at '…/pathbad�/cli115tool', which is not valid UTF-8 — a program can only name a command by a UTF-8 path; put a directory with a UTF-8 name that holds it earlier in PATH

An `exec` target gets the same message with "`exec` target" in place of
"command". Taking a later match instead would run a different program from
the one the shell finds. Whether to carry such a path rather than refuse it
is the second question below. `validate.rs`'s `resolve_on_path` counts a
`NotUtf8` match as found, so the user sees the resolver's reason rather than
a bare "not found".

### The helpers share `sash`'s grammar

`sash-convert`, `sash-expand` and `sash-trace-augment` now follow these
rules:
- **Help.** `-h` and `--help` print the help on stdout with status 0. They
  win over any error in the options, wherever they stand.
- **Unknown options.** An unknown option is `unrecognized option 'X'`,
  followed by the help. A near miss gets a hint: "--print takes no value",
  or `sash-convert`'s "-o takes its operand as the next argument".
- **Status.** A usage error exits 1.
- **At most once.** An option given twice is refused, for example
  `--annotate may only be supplied once` or `-0/--null may only be supplied
  once`.
- **Operands.** A second operand is `unexpected operand 'X'`, and an empty
  one is `the input file name is empty`. `-` is standard input, and `--`
  ends the options.
- **Paths.** A path is used as given.
- **`sash-convert -o`** follows `sash`'s text `-o`:
  - `-o -` is stdout.
  - An existing regular file or symlink is removed and created anew, and
    anything else is refused (`cannot remove previous output d: not a
    regular file or symlink`).
  - The output may not be the input. Files are compared by device and
    inode, so a symlink to the input is caught: `output link.bash is the
    same file as the source file in.bash`.

`sash-trace-augment` still requires its FILE, and without one it reports
`no input file` and the help. Each helper keeps its own small parser.

Measured with each tool's binary saved before this work and its current
build:

| invocation | before | now |
|---|---|---|
| `sash-convert --help` | help on stderr | help on stdout |
| `sash-convert --bogus` | `unknown flag: --bogus` | `unrecognized option '--bogus'`, then the help |
| `sash-convert --annotate --annotate in.sh` | accepted | refused |
| `sash-convert $'b\xff.sh'` | refused as not UTF-8 | converted |
| `sash-expand -h` | `unknown option; usage: …`, status 1 | help on stdout, status 0 |
| `sash-expand -0 -0 a.env` | accepted | refused |
| `sash-expand a.env a.env` | the usage line alone | `unexpected operand 'a.env'` |
| `sash-trace-augment --bogus` | status 2 | status 1 |

The sash-trace CLI probe passed 2 of its 10 rows on the old binary and all
10 on the new one. `sash-expand` and `sash-trace-augment` already used a
non-UTF-8 name as a path.

### `sash-getopt` within getopt(1)

getopt(1) reserves status 1 for an error in the arguments being parsed, so
`sash-getopt`'s usage status stays 2. Within that interface, its own
options change as follows:
- **Help** wins over any error in them.
- **A repeat is refused** (`-o/--options may only be supplied once`),
  except for `-l`, which adds more names each time, as in getopt(1).
- **`-s` and `-u`**, accepted and ignored before, are refused.
- **`-T` and `-V`** act only once the helper's own options are all valid,
  and the first of the two given wins:
  - `-V -T` prints the version and exits 0;
  - `-T -V` exits 4;
  - `-V --bogus` exits 2.

  The arguments to parse are never examined: `-T -o a -- -z` exits 4.

`contrib/test-getopt.sh` pins each case through `-T`; `-V` shares its code
path.

### A closed stdin

DD133 rule 5 covers every tool that reads standard input. One already
closed at startup reads as `/dev/null` would, as empty input. A tool that
cannot accept empty input reports the empty input, not a closed descriptor.

The new "Closed standard input" section explains why. Rust's std reopens a
closed descriptor 0 on `/dev/null` before `main`. Detecting the closure
would need the startup hook or `#![no_main]` that journal 737 weighed; DG
chose to document the behaviour instead.

`sash.1`, `sash-convert.1`, `sash-expand.1` and sash-trace's README now
state the rule where they describe input. It replaces the BUGS paragraphs
journal 737 added. DD133's background strikes "preserving help on stderr",
since `sash-convert`'s help is now on stdout.

### Notes

- AGENTS.md said `--emit-source`, `--annotate` and `--nolint` are
  sash-convert flags. Measured, only `--annotate` is: `sash-convert` calls
  the other two unrecognized, and `sash` refuses all three with "use
  sash-convert for source transformations". The sentence now says so.
- AGENTS.md's Spec tests section widens journal 737's xtrace rule from
  subshells and groups to every compound command (measured for `case`,
  `if`, `for` and `while`; see Specs), and Key docs gains the
  commit-citation convention.
- [bug-manifest-splits-newline-path](../tasks/bug-manifest-splits-newline-path.md)
  and
  [non-utf8-resolved-command-paths](../tasks/non-utf8-resolved-command-paths.md)
  are new; both carry a FLAG for DG.

## Specs

`cli.sh` rewrites cli.110 and adds cli.115-cli.118, so its plan goes from
158 to 162. The new ids sit above the database's high-water mark of 114,
and both collision checks are clean.

- **cli.110**, which journal 737 wrote to refuse a non-UTF-8 argument, now
  checks the reverse:
  - a non-UTF-8 script name compiles, and the completion line shows it with
    U+FFFD;
  - a `-o` named `$'\xfe'` is written;
  - non-UTF-8 text from `-c`, from a file and from standard input is each
    refused with status 1 and the message above, and no output appears.
- **cli.115**: a PATH whose first entry is not UTF-8 still resolves a
  command in a later entry, and the program runs.
- **cli.116**: with a non-UTF-8 directory first in PATH holding the
  command, the spec checks the exact SB5011 text for a command (`-c:1:1`)
  and for an `exec` target (`-c:1:6`). With a UTF-8 directory first, the
  command resolves.
- **cli.117**: non-UTF-8 values for `--sysroot=`, `--runtime-lib=` and
  `--linker=`. The linker is a copy of the `native tools/linker` fixture,
  and the archive path it records must equal the archive's real path.
- **cli.118**: a closed stdin against `</dev/null`, for `sash -` (status 0,
  and the empty program runs) and `sash --extract -` (status 1, `sash:
  standard input: not a valid object file: …`). Each pair must be
  identical.

The first run failed cli.110 and cli.118, through the specs themselves.
Under the harness's `set -x`, a redirect on a compound command captures the
trace of everything inside it. `case … esac 2>err` therefore filled `err`
with the arms' trace lines, while a simple command's own redirect does not
capture its trace line (measured).
- cli.110 now builds an argv array in the `case` and runs `sash` once, as a
  simple command.
- cli.118 puts the redirects on each arm's command.

## Choices made without DG

Each is reversible and listed for his veto.

- **Usage status 1 for the three Rust helpers**, matching `sash`;
  `sash-getopt` keeps 2.
- **`sash-getopt` keeps getopt(1)'s interface.** Only its own options
  follow the grammar.
- **Lossy display.** A non-UTF-8 name is shown with U+FFFD in messages and
  in `sash`'s completion line. The name itself is used as given.
- **One content message per kind of text**: "the script is not valid UTF-8"
  in `sash` and `sash-convert`, and "the input is not valid UTF-8" in
  `sash-expand`.
- **A non-UTF-8 first match is SB5011**, not a fall-through to a later
  match, until DG rules on the FLAG.
- **Per-tool parsers** rather than a shared crate. `sash-trace` is a
  separate workspace and `sash-getopt` is C.
- **The repeat message names both spellings** where an option has two
  (`-0/--null`).
- **"standard input"** labels I/O and content errors about `-`.
- **`sash-trace-augment` keeps a required FILE**, with "no input file" as
  the reason.
- **The full help follows a grammar error** in each Rust helper, as in
  `sash`. A refusal of a valid spelling prints its one line alone.
- **`sash-convert -o` adopts `sash`'s replace rule and same-file check.**
- **No completion line in the helpers.** `sash` prints one for a native
  build; the text tools stay silent on success.
- **The AGENTS.md correction**, and the two paragraphs added there.
- **DD133 rule 5's wording**, including that a tool unable to accept empty
  input reports the empty input.
- **Both closures are `decided`**, following
  bug-stdin-alias-slurp-evades-output-ownership's precedent, with a
  Decision section above the original text.
- **P2 for the manifest bug**, since a crafted directory name makes the
  manifest name a real program the binary never runs (below).

## Evidence

- **Negative controls**, with the binaries saved before this work:
  - In `cli.sh`, cli.110, cli.115, cli.116 and cli.117 were red, and
    cli.118 was green, as predicted, since the closed-stdin behaviour is
    unchanged.
  - The helper rows in the table above.
- **Can-fail control for the closed-stdin pins.** A refusing stand-in
  exits 1 when descriptor 0 is missing and otherwise runs the real tool.
  - The `sash` stand-in turned cli.118 red, and nothing else in `cli.sh`.
  - Stand-ins for `sash-convert`, `sash-expand` and `sash-trace-augment`
    turned each helper's closed-stdin test red.
- **A squashfs sysroot, measured by hand** with an image named
  `img$'\xff'.squashfs` that holds `/bin/tool`, `/bin/tool2` and
  `/$'\xff'dir/tool2`:
  - `/bin/tool` compiles.
  - With `/$'\xff'dir` first in PATH, `tool2` is refused with SB5011 as
    found at `/�dir/tool2`.
  - With `/bin` first, `--manifest` prints `/bin/tool2`.

  A unit test in `lib.rs` parses a listing line whose path is not UTF-8.
  I repeated all three measurements on the final binary, `b42a80a8`, with
  the same results and byte-identical SB5011 text.
- **sash-trace**, on a corpus harvested with binary `2bc65065`, before the
  complexity split described under Gate: 3804 documents exported, and 139
  skipped as needing options the plain export does not supply.
  `mk -p 1 test` passed:
  - `check`, and `cli-test` `{'ok': 10}`;
  - roundtrip `{'ok': 3804}`, and traced roundtrip `{'ok': 3799,
    'rejected': 5}`, the five it allows;
  - execute `{'ok': 3729, 'nondeterministic': 70, 'augmented-build': 5}`,
    with 2750 programs carrying at least one trace line.

  Against journal 734's run, the last full one, each `ok` count grew by 5,
  as the export did, and the skipped count by 3; the other counts are
  unchanged.
- **`contrib/test-getopt.sh`** changed after the first gate's build. The
  second gate's `mk test` ran it: 21 of 21.

## Gate

The pre-commit complexity gate refused the first commit. Three functions
this work touched scored above 4.16, three times the mean cognitive
complexity: `normalize_path` at 5, `resolve_command_path` at 6 and
`resolve_exec_target` at 7. Each was reduced:
- `normalize_path` builds its result with one slice join, instead of a
  second loop and an emptiness check.
- `resolve_command_path` hands a runnable match to
  `PathSearch::first_match`, which chooses `Found` or `NotUtf8`.
- `resolve_exec_target` hands its PATH search to `exec_target_search`, and
  an absolute target's SB5095 check is one expression.

The three now score 3, 3 and 2, and the two helpers 1 and 2. Behaviour is
unchanged:
- `normalize_path`'s unit test passes;
- the squashfs measurement repeats exactly (see Evidence);
- journal 737's binary and the final one agree on eight `exec` targets,
  with the same diagnostic for each refused one and the same manifest for
  each accepted one.

The gate ran before the split and again after it. Both sweeps' rows record
journal 737's commit, which the uncommitted work sat on.
- **Before**, `NEW=8 FLIPS=0 RETIRED=0 mk -p 1 gate` passed at rowids
  8701138-8716469 on binary `2bc65065`, in 441 s. Its 8 first-ever ids
  were cli.115-cli.118 in both modes, as predicted.
- **After**, `NEW=0 FLIPS=0 RETIRED=0 mk -p 1 gate` passed at rowids
  8716470-8731801 on binary `b42a80a8`, in 445 s. No file under `sash/src`
  or `spec` is newer than that binary; only these notes changed after it.

Each sweep:
- ran 15332 checks, 7892 native and 7440 C, exactly the plan sums;
- passed 15308. The 24 skips were all C, the same ids as journal 737's;
- had no failures, flips, retirements or ghosts. The comparison controls,
  the static checks and the SB census in both directions passed.

The compiler, converter and expand suites passed 321, 34 and 36 both
times. The compiler's new unit test is the listing line above; the
converter gained four tests and `sash-expand` two, all new rather than
renamed. Historical liveness was 230, as at journal 737's gate.

## Not exercised

- **The QEMU/AArch64 gate.** Nothing in cli.110 or cli.115-cli.118 depends
  on the architecture, but they have not run there.
- **A sysroot image whose name is not UTF-8**, except by the hand
  measurement above. No spec builds one.

## Noticed

- **The manifest splits a path that holds a newline.** Found while writing
  cli.115.
  - `--manifest` writes each resolved path followed by a newline, and so
    does the embedded `.sash_manifest`, rendered once by `manifest_text`.
    A path that contains a newline therefore reads as two entries.
  - `--emit-c` and `--emit-ir` escape it correctly.
  - With a PATH directory named `…/x<LF>/usr/bin` holding a script `ls`,
    `sash -c ls` builds a binary that runs the script. Both manifests list
    `…/x` and `/usr/bin/ls`, a real program it never runs.
  - Journal 737's binary does the same.
  - [The task](../tasks/bug-manifest-splits-newline-path.md) holds the
    measurements and four approaches.
- **`notes/status.md` is 1,593 lines.** AGENTS.md asks for a concise
  handoff. Each session prepends to Focus, Just completed and Last recorded
  gate, and every entry there already names its journal. I have added
  journal 738's entries in the same way and not condensed the file; it is
  an offer, not a change.

## Questions for DG

1. **The manifest's representation** (FLAG in
   [the newline task](../tasks/bug-manifest-splits-newline-path.md)). The
   options are:
   - NUL-terminate every entry;
   - lines by default, with `-0`/`--null` for NUL-terminated entries and a
     refusal by name of a newline path in line mode (my recommendation);
   - escape `\n` and `\\` in lines;
   - refuse such a path, which demurs on a path the OS accepts.
2. **A first match at a path that is not UTF-8** (FLAG in
   [the paths task](../tasks/non-utf8-resolved-command-paths.md)). The
   options are:
   - keep SB5011;
   - a tagged byte form in the IR, `{"bytes": "<hex>"}`, only where a path
     is not UTF-8, under a new IR version (my recommendation);
   - every path as bytes.

   Either change also reaches DD#109 rule 3, which makes a non-UTF-8
   embedded section an extraction error.
3. **`notes/status.md`**: should I condense it to a current handoff,
   leaving the history to the journals it already links?
