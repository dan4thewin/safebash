title: "What runs, as it reads"
date: 2026-12-26

# What runs, as it reads

DG, 2026-12-26, on journal 738's two questions:

> I recant... no PR reviewer is going to accept executables with newlines in their names.  my thinking was focused on the filenames given as arguments to the tools, and that no paranoia was justified.  In the case of what a safebash script itself will later execute (and will be listed within the manifest), I think strictness is justified: only UTF-8 and no newlines. Suggest other constraints if any.

I proposed seven items, and four ways (A-D) to read an image's names
soundly. DG ruled:

> B; 1-5,7 yes; 6 no (scope creep); condense staus.md

This entry implements the ruling.
- **Executed paths.** Every path a program runs must be UTF-8 and legible,
  and a path holding `/` must be in its one plain spelling. A path written in
  the source that breaks this is the new SB5117. A PATH match that breaks it
  stays SB5011 (DD23 rules 8-9).
- **Source text.** A program's own text meets the same standard: a control
  character other than TAB and LF, or an invisible character, anywhere in
  the source is the new SB4081 (DD142).
- **One resolver.** Both kinds of sysroot now resolve a path as the kernel
  would with the root mounted at `/`. Each old resolver departed from the
  kernel in its own ways, which the specs below measure (DD23 rule 6).
- **A strict listing.** An image's listing is parsed strictly (option B),
  so a name in the image can no longer forge an entry (DD23 rule 7).
- **`exec`'s target** follows a command head's quoting rules (DD14).
- **`notes/status.md`** is condensed from 1637 lines to 156.

Two items need DG. I added the line and paragraph separators to SB4081 for
his veto. The other is what `sash-convert` should do with the characters
SB4081 refuses.

## The ruling

| Item | Rule | Disposition |
|------|------|-------------|
| 1 | No control characters (`Cc`) | accepted, DD23 rule 8 |
| 2 | No `Default_Ignorable_Code_Point` | accepted, rule 8 |
| 3 | No whitespace but U+0020, and no trailing space | accepted, rule 8 |
| 4 | One plain spelling: no `//`, `.`, `..` or trailing `/` | accepted, rules 8-9 |
| 5 | Not doing: ASCII-only, NFC, confusables, metacharacter bans, length limits | agreed |
| 6 | File-trust checks (owner, writability) and symlink/shebang provenance | declined, scope creep; not filed |
| 7 | The same standard for source text | accepted, [DD142](../decisions/DD142-source-text.md) |

The ways to read an image were:
- (A) query `unsquashfs` once per path;
- (B) one listing, parsed strictly;
- (C) a squashfs reader in Rust, with its compression codecs;
- (D) a pseudo-file listing (`-pf`), which I had rejected on measurement.

DG chose B. [DD23's addendum](../decisions/DD23-compile-time-path.md)
records the ruling, the arguments and the bugs. Journal 738's two questions
close with it:
- [The manifest's newline task](../tasks/bug-manifest-splits-newline-path.md)
  is done, outcome `pushed`. A path holding a newline can no longer be run,
  so no manifest entry can hold one (cli.121, cmdpath.20, cmdpath.21).
- [The non-UTF-8 match task](../tasks/non-utf8-resolved-command-paths.md) is
  done, outcome `decided`. "Only UTF-8" keeps SB5011 for a first match at a
  path that is not UTF-8, and rule 9 states it.

## What changed

### One resolver, the kernel's

`sysroot.rs` holds everything that reads a sysroot. `Walk` resolves a path
one component at a time, in either kind of root:
- it follows every symlink inside the root, and an absolute target restarts
  at the root's top;
- it takes `..` from the directory reached, and clamps it at the root;
- it follows at most 40 links, the kernel's MAXSYMLINKS.

A directory sysroot is read with `symlink_metadata` and `read_link`, one
component at a time, never through the host's own resolution. An image is
walked over the tree its listing describes.

Measured on journal 738's binary, the old resolvers departed from the
kernel in these ways:
- **An image followed only a path's last link.** A merged-usr image
  (`/bin -> usr/bin`) refused `/bin/onlyhere`. A PATH search through `/bin`
  listed a later directory's program instead (sq.22, sq.23).
- **The image resolver took `..` from the text**, so it refused
  `lnk/../tool` as the decoy `/tool` (sq.26).
- **The image resolver read a target's trailing `/` as part of a name**
  (sq.27).
- **The image resolver stopped at 8 links**, where the kernel allows 40
  (sq.28).
- **A directory sysroot read the host.** It handed `sysroot ++ path` to the
  host's resolution. An absolute symlink target, or a `..` past the root's
  top, was therefore read on the build host, and the manifest listed
  programs the target does not have (sq.22, sq.24, sq.25, sq.27, sq.29).
- **A relative image operand starting with `-`** was read by `unsquashfs`
  as an option (sq.30).
- **SB5095 quoted a setuid file's mode without its setuid bit**, `0644`
  where the file is `4644` (sq.10).
- **An image accepted a written head ending in `/`**, and listed it with
  the slash.

### A strict listing

The image is listed once with `unsquashfs -lln`, which prints numeric owners
(squashfs-tools 4.4 or later). `parse_listing` accepts a listing only if
every line is an entry exactly as `unsquashfs` prints one, the root comes
first and no path appears twice. Anything else refuses the whole image as a
usage error, naming the line.
- **A name** is found by position, so it may hold a space or ` -> `.
- **A symlink's target** is the size column's count of bytes after ` -> `,
  and may not hold `->`.

DD23's addendum gives the argument that neither a name nor a target can
forge an entry, and its residual (below). This fixes two forgeries, measured
on journal 738's binary:
- The old parser split the output on newlines and dropped a line it could
  not parse. A directory path holding a newline followed by a whole entry
  line therefore made the image appear to hold `/fake`, a program it does
  not (sq.16).
- A symlink named `tool2 -> nothing` replaced the real `tool2`'s entry, and
  neither resolved (sq.19).

### What a program may run: SB5117

`legible.rs` sorts a character into one of three classes: a control
character, an invisible one (`Default_Ignorable_Code_Point`, from Unicode
15.0's table) or whitespace other than the space. It also writes a message's
escape (`\uHHHH`). `resolve.rs`'s `executed_path_fault` judges a path in two
steps:
1. its first character in one of those classes, or a trailing space;
2. for a path holding `/`, its shape: a `..`, empty or `.` component, or a
   trailing `/`.

`PathFault` gives the message its why, its reason and its fix.

A name, path or `exec` target written in the source that breaks rule 8 is
SB5117. The fix gives the plain spelling except for `..`. Spelling is a
property of the text, so it is judged before the file is looked for. Two
examples, measured on the final binary:

```
-c:1:6: error [SB5117] `exec` target '/bin//true' holds an empty component (`//`) — a program's manifest lists each path it runs in one spelling; write '/bin/true'
-c:1:1: error [SB5117] command path '/usr/bin/tr\u000Aue' holds U+000A, a control character — a program's manifest lists the paths it runs, so each must read as what it is; give the program a plain path, such as a symlink to it with a plain name
```

A PATH search places the name under each absolute directory in its plain
spelling, so `/x/./bin/` lists `/x/bin/tool`. The first runnable match
decides. If its path breaks rule 8, the name is SB5011 and no later match is
taken:

```
-c:1:1: error [SB5011] command 'env' is found at '/usr/bin/../bin/env', which holds a `..` component — the kernel takes `..` from wherever a symlink before it leads, not from the text; put a directory with a plain path that holds it earlier in PATH
```

Several messages changed:
- **Escaped names.** Every diagnostic that echoes a name or path now
  escapes an unseen character in it, including SB5011's "not found" message
  for a command (`validate.rs`). A message can no longer print a raw newline
  or carry a terminal control sequence of its own.
- **SB5095 names its subject in both positions**, `command path 'P'` or
  `` `exec` target 'P' ``. A command head's message began with the bare
  path.
- **SB5095's loop clause.** "its symlink chain does not terminate" was false
  of a 41-link chain. It is now "its symlinks loop or chain past the
  kernel's 40-link limit", which is true of both causes of the kernel's ELOOP
  (sq.6, sq.28, cli.44).

### What a program may say: SB4081

`unseen_source_char` (`parse/parser.rs`) runs first in `parse`, for a file
and for `-c` alike. It reports only the first such character, before the
lexer sees the text. The message names the character by code point at the
line and byte column every parse diagnostic uses, and gives the `$'…'`
escape that puts it in a string. A carriage return and a leading byte-order
mark instead advise how to save the file:

```
crlf.sh:1:8: error [SB4081] the source holds U+000D, a control character (a carriage return) — a line ends in LF alone; save the file with LF line endings
bom.sh:1:1: error [SB4081] the source starts with U+FEFF, an invisible character (a byte-order mark) — UTF-8 needs none, and sash does not skip one; save the file as UTF-8 without a BOM
zw.sh:1:8: error [SB4081] the source holds U+200B, an invisible character — it can make the code read differently from how it runs; remove it, or write `$'\u200B'` to put one in a string
ls.sh:1:7: error [SB4081] the source holds U+2028, a whitespace character other than space (a line separator) — a line ends in LF alone, and an editor may break the line here where sash does not; remove it, or write `$'\u2028'` to put one in a string
```

The lexer's sed-payload scanner no longer treats a CR as a line end, since
none reaches it. `advance_line_col` is now shared with the check.

### `exec` targets

`exec`'s first word now goes through `normalize_exec_target`, which shares
`judge_constant_head` with `normalize_command_head`. On journal 738's
binary, every quoted target was refused as an expansion (SB5011), so a path
holding a space could not be a target at all. Now:
- a single-quoted path holding a space runs (ex.59);
- quotes the target does not need are SB5096 (ex.60);
- an empty target is SB4074 (ex.61);
- a bare target spelled in pieces, such as `a-b=1`, has no bare spelling
  and is SB5096 (ex.62). Quoted, it resolves like any target (ex.63).

`exec /bin//true` compiled; it is now SB5117 (cmdpath.22). A name no
program may run goes to SB5117 whatever its quoting, since neither SB5096
message is true of it.

### Code layout

- `sysroot.rs` (792 lines, 6 unit tests) takes the resolver and listing
  code out of `lib.rs`, which loses 503 lines. `lib.rs`'s 10 listing tests
  went with the code they tested:
  - `listing_requires_the_cache_to_be_primed` moved to `sysroot.rs`;
  - `the_image_root_itself_is_not_an_entry` is inverted, as
    `the_root_must_come_first`;
  - `a_malformed_mode_string_does_not_panic` is now
    `every_column_out_of_shape_is_refused`, since such a line now refuses
    the image;
  - the other claims are specs: sq.10-12 and sq.21 for the special bits,
    sq.17-19 for names and targets, sq.20 for device sizes, sq.25 for `..`
    at the root and sq.29 for a name that is not UTF-8.
- `legible.rs` (172 lines, 3 unit tests) holds the classes and the escape.
- In `parse/parser.rs`, an `ArgRule` (`Plain`, `Unset`, `Exec`) replaces
  the `unset: bool` that `parse_command_words`, `parse_command_element` and
  `parse_command_arg` threaded through. `parse_unset_target` is split out.

### Documentation and tasks

- DD23 gains rules 6-9 and the addendum, and its old ELOOP clause is struck
  in place.
- DD14's rule 3 and its target discipline cover the quoted target.
- DD142 is new.
- `docs/sash.1` covers SB4081 under DESCRIPTION, and the new rules under
  `--sysroot` and COMMAND RESOLUTION.
- [q-convert-unseen-source-chars](../tasks/q-convert-unseen-source-chars.md)
  is a new question for DG (below).
- The two tasks above are closed.

### `notes/status.md`

`notes/status.md` went from 1637 lines (104,702 bytes) to 156 (7,310 bytes):
- a focus paragraph;
- how to list what awaits DG;
- the remaining eight items of the 2026-12-11 chain;
- the open bug counts;
- what main holds;
- the deferred work and boundaries;
- the last gate;
- the generated `mk-status` block, byte-identical;
- a reading map.

Before cutting, I checked that each standing claim lives elsewhere, in a
task, a DD or a journal. Two claims were stale:
- the `spec-outline` and `peel-wip-80958ae7` branches no longer exist;
- `docs/SPEC-outline.md` is on main.

The earlier text remains in git history.

## Specs

37 new ids per mode, all above the database's high-water marks. Both
collision checks are clean.
- **`cli.sh`, plan 162 to 180.**
  - sq.16-21, what a listing may hold: a newline in a name, forged or
    innocent (sq.16); a newline in a target (sq.17); a target holding `->`
    (sq.18); names holding a space or ` -> ` (sq.19); block devices, one
    with a three-digit major, a FIFO and a socket (sq.20); the setgid and
    sticky bits (sq.21).
  - sq.22-29, one resolver, each run against an image and a directory built
    from one tree: links within the root (sq.22); a PATH search through
    them (sq.23); nothing leads out (sq.24); `..` at the root (sq.25); `..`
    after a link (sq.26); a trailing `/` (sq.27); 40 links and 41 (sq.28); a
    name that is not UTF-8 (sq.29).
  - sq.30: an image operand starting with `-`.
  - cli.119-121, PATH matches: the plain join; `..`; and a control,
    invisible or non-space whitespace character, including a newline.
  - Changed: sq.6 and cli.44 (the ELOOP clause), sq.10 (`4644`) and
    cli.116 (the advice).
- **`errors.sh`, plan 721 to 735.**
  - cmdpath.18-23, SB5117: `//`, `.` and a trailing `/`, with the plain
    spelling (cmdpath.18); `..` (cmdpath.19); a path that does not read as
    what it is (cmdpath.20); a bare name likewise (cmdpath.21); an `exec`
    target (cmdpath.22); the controls (cmdpath.23).
  - srctext.1-8, SB4081: a CR (srctext.1); a leading BOM (srctext.2);
    U+FEFF elsewhere (srctext.3); the other controls, in a comment and in
    code (srctext.4); invisible characters (srctext.5); a NUL (srctext.6);
    the controls, a TAB, NBSP and an escaped invisible character
    (srctext.7); the line and paragraph separators (srctext.8).
- **`exec.sh`, plan 73 to 78.** ex.59-63, the quoted target above.

## Choices made without DG

Each is reversible and listed for his veto.

- **U+2028 and U+2029 are SB4081** (DD142 rule 2, a trial). Item 7 as
  approved named controls and invisible characters. These two are
  whitespace, but an editor may break a line at one where sash does not,
  which is a carriage return's hazard.
- **SB4081 reports alone, before lexing.** Every later diagnostic would be
  about text the reader has not got.
- **SB4081's column counts bytes**, as every parse diagnostic's does.
- **A new code, SB5117, for a written path.** SB5011 keeps a PATH match, as
  DG kept it for journal 738's non-UTF-8 match.
- **`..` is refused, not resolved.** The kernel takes it from wherever a
  symlink before it leads, so the text cannot say which program runs.
- **Spelling is judged before existence.** A written path that names
  nothing is refused for its spelling (cmdpath.18).
- **The PATH join is silent.** A PATH entry not in its plain spelling is
  harmless, so it is joined in its plain spelling without a diagnostic
  (cli.119).
- **The first match decides.** An illegible first match refuses the name
  rather than letting a later match through, as journal 738 did for a
  non-UTF-8 match.
- **The wording**:
  - SB5095's subject, `command path`;
  - the ELOOP clause;
  - every SB5117, SB4081 and SB5011 message above;
  - `\uHHHH` as the escape in messages.
- **ENOTDIR still reads "no such file"** in every root (sq.27).
- **`-lln` rather than `-ll`**, so an owner holding a space cannot shift
  the columns. It requires squashfs-tools 4.4.
- **No check of the squashfs-tools version** (the residual below).
- **The `Default_Ignorable_Code_Point` table is Unicode 15.0's**, written
  out in `legible.rs` rather than taken from a crate.
- **A bare `exec` target holding `=` is SB5096**, as one with no bare
  spelling, since a target has no assignment reading.
- **The status.md layout and cut**, the two closures' outcomes, and the
  question task's recommendation.

## Evidence

- **Negative controls**, with journal 738's commit built separately:
  - `cli.sh`: 22 red. These were sq.6, sq.10, sq.16-30, cli.44, cli.116 and
    cli.119-121. Of these, sq.6, sq.20, sq.21 and cli.44 differ only in
    wording, and cli.116 in its advice. The rest are behaviour.
  - `errors.sh`: 13 red. These were cmdpath.18-23, srctext.1-6 and
    srctext.8. srctext.7, the control, was green.
  - `exec.sh`: 5 red, ex.59-63.
  - A binary built before the U+2028/2029 extension turned only srctext.8
    red.
  - The newline cases added late (cli.121, cmdpath.20 and cmdpath.21) are
    red on journal 738's binary too.
- **Measured messages.** Each message quoted above comes from the final
  binary, and so does SB5095's subject. On journal 738's binary,
  `/etc/passwd` as a head gave `'/etc/passwd' is not an executable program`.
  The same binary now gives `command path '/etc/passwd' is not an executable
  program`. The `exec` form is unchanged.
- **My own review** found three faults, fixed before the gate:
  - a spec header cited the wrong DD;
  - DD142 rule 3 claimed an escape for the CR and BOM messages, which have
    none;
  - cmdpath.21 picked its expected reasons by index.
- **The pre-commit dry run** on the staged work passed fmt, clippy,
  totality and the complexity gate. The highest score among the touched and
  new functions is `check_command_head`'s, at cc 10 and cog 3, against
  thresholds of 10.47 and 4.15 (three times the means).

## Consequences

From DD142 and DD23, measured on journal 738's binary:
- **A CRLF file is refused.** It used to compile, and the CR reached the
  program as part of each line's last word.
- **A leading byte-order mark is named.** It used to be refused as part of
  the word it joined: `command 'echo' not found`, with an invisible U+FEFF
  raw in the message ahead of `echo`.
- **An emoji written with VS16 (U+FE0F) or joined with ZWJ (U+200D) is
  refused** raw, in strings and comments alike. `$'\uFE0F'` and `$'\u200D'`
  spell them.
- **A PATH entry such as `$DIR/../bin` refuses a command it holds first.**
- **Converted text can be refused.** `sash-convert` copies a raw control
  from its bash input, and sash then refuses the result with SB4081.

## Gate

`NEW=74 FLIPS=0 RETIRED=0 mk -p 1 gate` passed at rowids 8731802-8747207
on binary `8d6f4a64`, in 446 s. Its rows record journal 738's commit,
which the uncommitted work sat on. No file under `sash/src` is newer than
that binary, and the three spec files were last written before the sweep
began.

The sweep:
- ran 15406 checks, 7929 native and 7477 C, exactly the plan sums;
- passed 15382. The 24 skips were all C, the same ids as journal 738's;
- recorded 74 first-ever ids, the 37 above in each mode, as predicted;
- had no failures, flips, retirements or ghosts. The comparison controls,
  the static checks and the SB census in both directions passed.

The compiler, converter and expand suites passed 320, 34 and 36. The
compiler's figure is journal 738's 321, less the ten listing tests, plus
`sysroot.rs`'s six and `legible.rs`'s three. `sash-getopt` passed 21 of
21. Historical liveness was 230, as at journal 738's gate.

## Not exercised

- **The QEMU/AArch64 gate.** As I read them, the walk, the listing parser
  and the new specs do not depend on the architecture, but they have not
  run there.
- **squashfs-tools before 4.5.1.** Those versions print a name holding `/`
  or NUL unchecked, which a crafted image can contain, and the argument that
  a name cannot forge an entry needs names without them. The residual is
  argued, not measured; this machine has 4.6.1.
- **`sash-trace`.** Its suite was not run. The IR's format is unchanged.
- **`sash-convert`.** The question task records its current behaviour,
  measured; nothing in it changed.

## Noticed

- **SB5011's two advice texts differ.** A command's is "use absolute path
  or define as function", without an article. An `exec` target's is "use an
  absolute path or a command on PATH".
- **A bytecode cache is tracked.** `contrib/__pycache__/totality-check.cpython-312.pyc`
  has been tracked since 2026-10-04, and nothing ignores `__pycache__`.
- **Mojibake in a doc comment.** At `sash/src/parse/expr.rs:1972-1973`, two
  em dashes are encoded twice (`c3 a2 c2 80 c2 94`): `â` followed by the C1
  controls U+0080 and U+0094. In a sash program, SB4081 would refuse those
  controls.
- **No DD states the head-quoting rules.** Journals 492-517 introduced
  SB5096 and SB4074, and DD14 now cites them for `exec`'s target. No DD,
  and not `docs/sash.1`, states them for a command head.

Each is small. I have changed none of them, since each is outside this
ruling; any of them is an offer.

## Questions for DG

1. **The line and paragraph separators** (DD142 rule 2, a trial). Should
   SB4081 keep refusing U+2028 and U+2029, or narrow to item 7 as approved,
   so that they pass as other whitespace does? I recommend keeping the
   refusal, for the reason above.
2. **What `sash-convert` does with a character SB4081 refuses**
   ([the question](../tasks/q-convert-unseen-source-chars.md)). The options
   are:
   - (A) leave it: the converter copies the character and sash refuses it
     with a precise message (my recommendation, since converted text should
     not differ from its input in a way the author did not write);
   - (B) write the character as its `$'…'` escape inside a quoted string;
   - (C) refuse it in the converter, at the bash file's own line and
     column.
