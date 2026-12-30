title: "Should a discarded failure set the program's exit status?"
status: open
priority: P3
kind: question
component: [sash, sash-cpp]
rc: decide
depends: []
gates:
  - "DG rules whether a program or background job whose last statement discards a failure exits with that status or 0, and one answer covers a lone `- cmd`, `a || - b`, a pipeline's discarded last stage and a void call whose body ends in one"
  - "native, C and the C++ consumer give that exit, with specs for each position"

## Finding (journal 752)

A discarded failure sets the exit status in some positions and not others.
Native, C and the C++ consumer agree on every row:

| Program | Exit |
|---|---|
| `- /bin/false` | 1 |
| `/bin/false \|\| - /bin/false` | 1 (0 at base; journal 752) |
| `- /bin/false`, then `- wait` | 1 |
| `fn v { - /bin/false }`, then `v` | 1 |
| `/bin/true \| - /bin/false` | 0 |
| `- /bin/false \| - /bin/false` | 0 |
| `- /bin/false`, then `echo done` | 0 |

A background job's `$(waitstatus)` follows the same rule. `- /bin/false &`
reads 1, and `/bin/false || - /bin/sh -c "exit 3" &` reads 3 (0 at base).

The realistic case is a cleanup step the author chose to ignore. A program
that ends with `echo "work done"` and then `- /usr/bin/pkill -x helper`
exits 1 when no helper is running. So does one ending in `- /bin/kill $p`
after `$p` has already been reaped.

## Sources

- DD126, "What this changes about program exit status", calls `- wait`'s
  former 127 an accident. An available-but-unconsumed status at program end
  is the exit status, but "the author wrote `-` … they said 'I do not care'".
  126.36 pins the explicit spelling, `exit $(waitstatus)`.
- DD55 rule 4: only a caught failure has a status. A discarded one has none
  for `$?` to read (SB5012).
- DD55 says its consumer refusals do "not reset process exit bookkeeping or
  child outcomes". I read that as limiting what those refusals change, not
  as ruling on this.

## Options

1. **Keep.** A discarded status that comes last sets the exit status. The
   pipeline rows then need to change to match: `/bin/true | - /bin/false`
   exits 0 while a lone `- /bin/false` exits 1.
2. **Discarded means gone.** A program that ends in a discarded failure
   exits 0, as `- wait` already does under DD126, and so does a job that
   ends in one. Propagating the failure takes explicit handling, such as
   `cmd || fail $(status)`. 55.197-55.199 would flip to 0.

My recommendation is 2. It follows DD126's reasoning and DD55 rule 4, and it
makes every row above consistent. With either answer, the int-function rows
in `bug-int-value-call-leaks-into-status` (`- g` exits 3) still need that
bug's repair.
