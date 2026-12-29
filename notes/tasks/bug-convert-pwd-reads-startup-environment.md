title: "The converter reads bash's `$PWD` from the environment, which a sash `cd` never changes"
status: open
priority: P2
kind: bug
component: [sash-convert]
rc: want
depends: []
gates:
  - "DG chooses the conversion for `$PWD` and `$OLDPWD` (options below)"
  - "every row under What converts to a program that prints what bash prints, or that fails loudly"
  - "the converter's path predicate accepts `/`"
  - "specs in spec/convert.sh pin pw1 and pw2, and fail on the base binary"

# The converter reads bash's `$PWD` from the environment

Found by journal 699, while probing hoist placement for
[`bug-convert-prefix-line-misplaced`](bug-convert-prefix-line-misplaced.md).

## What

Bash's `$PWD` is a shell variable that `cd` maintains. The converter turns it
into `$(- getenv PWD)` with a path attest (`KNOWN_ENV_VARS`,
sash-convert/src/known_externals.rs). DD#53 rule 1 keeps sash bindings and
the environment apart, with no mirroring, so a sash `cd` never changes the
environment's `PWD`. After any `cd` the converted program reads the
directory it started in. Measured on `7652c548`, run from `/tmp/mci/ps`:

| Id | Bash | Bash prints | Converted program prints |
|---|---|---|---|
| pw1 | `cd /tmp; echo "$PWD"` | `/tmp` | `/tmp/mci/ps` (silent) |
| pw2 | `cd /tmp` / `echo "$PWD"` | `/tmp` | `/tmp/mci/ps` (silent) |
| pw3 | either, started from `/` | `/tmp` | aborts: `attest: pwd = '/' failed the gate` |

`$OLDPWD` is the same kind of variable. The converter reads it from the
environment too, where it is the parent shell's previous directory.

pw3 is a second fault. The shared path predicate `^/[\w./\-]+$` (used for
`HOME`, `PWD`, `OLDPWD` and `SHELL`) needs a character after the slash, so it
rejects the root directory. It is loud, but it fails a legal value.

## Options for `$PWD`

Sash has `$(getcwd)`, the process's actual directory (specs cov.344-349).
It is the **physical** path, from getcwd(2). Bash's `$PWD` is the
**logical** one: it keeps a symlink that `cd` went through.

1. **`$(getcwd)`, with a CHECK that it is the physical path.** It follows
   every `cd`. It differs from bash under a symlinked directory, and in a
   removed or unreachable one: there an unchecked `$(getcwd)` aborts (DD130
   rule 7, since journal 744), while bash's `$PWD` keeps the old path.
2. **`$(getcwd)` only when the script contains a `cd`, else the
   environment.** The read depends on code elsewhere in the script, and a
   function called from several places blurs it.
3. **A MANUAL marker for every `$PWD`.** Always loud, but it fails a lot of
   scripts that never `cd`.

For `$OLDPWD`, sash keeps no previous directory, so a MANUAL marker seems
the only honest conversion.

Recommendation: 1 for `$PWD`, a MANUAL marker for `$OLDPWD`, and `*` in
place of `+` in the path predicate.

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: pw1/pw2 silently print the startup directory; pw3, run
from /, aborts with "attest: pwd = '/' failed the gate"; `$OLDPWD` becomes
`$(- getenv OLDPWD)`. The predicate `^/[\w./\-]+$` is still at
known_externals.rs:45/50/55.

FLAG for DG: gate 1 needs DG's choice of conversion for `$PWD`/`$OLDPWD`
(options 1-3; the task recommends option 1, a MANUAL for `$OLDPWD`, and `*` in
the predicate). pw1/pw2 stay silently wrong until then.
