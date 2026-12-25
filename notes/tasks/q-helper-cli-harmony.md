title: "Should the helper tools adopt sash's command-line rules?"
status: open
priority: P3
kind: question
component: [sash-convert, sash-expand, sash-trace]
depends: []
gates:
  - "DG rules which of sash's journal-737 rules each helper adopts"
  - "the adopted rules hold in each helper's CLI tests, with its man page or README updated"

# Helper command lines still differ from sash's

DG, 2026-12-25: "use least surprise for args; needs consistency/coherency,
no silent ignoring". Journal 737 applied that to the whole of `sash`'s
grammar. In the helpers it fixed what was silently ignored, replaced or
panicked, and added `sash`'s spellings for standard streams:

- `sash-convert` refuses a repeated `-o`, a second input and an output
  naming its input; before, each silently replaced something. It no longer
  panics on a non-UTF-8 argument, and gained `-`, `-o -` and `--`.
- `sash-trace-augment` refuses an unrecognized option, which it used to
  read as a file name. It no longer panics on a non-UTF-8 argument, and
  gained `--`.
- Every helper's standard-stream handling follows DD133.

The differences below remain. Three follow rules that are new to `sash` in
journal 737 and on its veto list: refused repeats, the non-UTF-8 refusal
and the text `-o` replace rule. Propagating those before DG rules would
multiply the cost of a veto. The rest predate 737; the pre-737 `sash`
already had help precedence, `-h` and its unknown-option message. Measured
2026-12-25 with the release tools:

| | `sash` | `sash-convert` | `sash-expand` | `sash-trace-augment` |
|---|---|---|---|---|
| help goes to | stdout | stderr, preserved by 713.08 | stdout | stdout |
| `-h` | help | help | refused, 1 | help |
| `--bogus --help` | help, status 0 | refused, 1 | refused, 1 | refused, 2 |
| `--help --bogus` | help, 0 | help, 0 | refused, 1 | help, 0 |
| unknown option | `unrecognized option '--bogus'` and usage | `unknown flag: --bogus` | `unknown option; usage: …` | `unrecognized option '--bogus'` and usage |
| usage-error status | 1 | 1 | 1 | 2 |
| repeated boolean | refused | `--annotate` accepted | `--null` accepted | `--print` accepted |
| non-UTF-8 argument | refused | refused | used as a path | used as a path |
| `-o` over an existing file | removed, then created anew; only a regular file or symlink | `fs::write`: truncated, through a symlink | — | — |

`sash-getopt` is excluded: its interface is util-linux getopt(1)'s, and
matching `sash` would break that compatibility.

My recommendation, if DG keeps the `sash` rules: give every helper help
precedence, `-h`, refusal of repeated options and one unknown-option
message shape; keep each helper's existing usage status and help stream,
since scripts may depend on them; and let `sash-convert -o` reuse the
replace rule of `sash`'s text `-o`. Non-UTF-8 paths are the open choice:
`sash` refuses any non-UTF-8 argument because its messages and IR are
UTF-8, while the two loaders can read such a file without loss.
