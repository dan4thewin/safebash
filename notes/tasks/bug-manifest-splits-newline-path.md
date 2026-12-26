title: "The manifest splits a resolved path that contains a newline"
status: done
outcome: pushed
priority: P2
kind: bug
component: [sash, spec]
depends: []
gates:
  - "DG chooses the manifest's representation (the FLAG below)"
  - "`--manifest` and the embedded `.sash_manifest` never show a path that contains a newline as two entries: it is carried without loss or refused by name, as ruled"
  - "fresh-id specs pin both in both modes, red on journal 738's binary"

# The manifest splits a resolved path that contains a newline

## Fixed, journal 739: a path the program runs holds no newline

DG ruled on the paths a program runs: *"I think strictness is justified:
only UTF-8 and no newlines."* That is option 4 below, applied before any
manifest is written, so the manifest's format is unchanged. DD#23 rule 8
holds every executed path to legibility, and a newline is a control
character. A command path, command name or `exec` target written with one
is SB5117 (cmdpath.20, cmdpath.21). A command first found under a PATH
directory that holds one is SB5011 (cli.121), and so is the crafted
`…/x<LF>/usr/bin` below. Each message shows the newline as `\u000A`;
journal 738's SB5095 printed it raw, splitting the diagnostic as well.
The history below is kept as found.

## As found

Found while writing journal 738's PATH specs. `sash.1` promises the
manifest "one absolute path per line", and DD#23's security argument rests
on it naming exactly what the program runs. A path the OS accepts may hold
a newline. Measured 2026-12-25 with a command `nltool` in a PATH directory
named `nl<LF>dir`:

| artifact | result |
|---|---|
| native build | compiles; the binary runs `nltool` |
| `--emit-c` | the literal is `"…/nl\ndir/nltool"`, correct |
| `--emit-ir` | `"…/nl\ndir/nltool"`, a correct JSON escape |
| `--manifest` | two lines, `…/nl` and `dir/nltool` |
| `--extract BINARY manifest` | the same two lines, from `.sash_manifest` |

A reader of either manifest sees two entries and not the one that runs.
A crafted name does worse. With a PATH directory `…/x<LF>/usr/bin` holding
a script `ls`, `sash -c ls` builds a binary that runs the script, while
both manifests list `…/x` and `/usr/bin/ls`, a real program it never runs
(measured the same day). Journal 737's binary writes the same bytes, so
this predates journal 738. The driver renders the text once for both uses
(DD#109 rule 2), in `manifest_text` in `lib.rs`, joining paths with
newlines.

FLAG for DG: every fix either changes the manifest's format or refuses a
path the OS accepts, so the approach is a consequential fork:

1. **NUL-terminate every entry.** Lossless for any path, matching
   `sash-getopt`'s NUL-separated output. A line reader needs `xargs -0` or
   `mapfile -d ''`, and a terminal shows the entries run together.
2. **Lines by default; `-0`/`--null` for NUL-terminated entries**, as
   `sash-expand -0` and `find -print0` do. In lines, a path that holds a
   newline is refused by name, with the advice to use `-0`. The embedded
   section would need one fixed form, presumably NUL, with `--extract`
   rendering it. Readable by default and lossless on request, at the cost
   of one more option in `sash`'s grammar.
3. **Escape in lines:** `\n` and `\\`. Lossless and readable, but every
   reader must unescape, and a path that holds a backslash changes
   spelling.
4. **Refuse it.** Keep the format, and refuse a dependency whose path holds
   a newline, at resolution or in the manifest. This demurs on a path the
   OS accepts, against DG's 2026-12-25 "if the OS treats a path as legal,
   I see no reason to demure".

Recommendation: 2. It keeps the readable default, carries every path when
asked, and never misreports. A NUL form would also carry the bytes of a
path that is not UTF-8, which is one half of
[non-utf8-resolved-command-paths](non-utf8-resolved-command-paths.md).
