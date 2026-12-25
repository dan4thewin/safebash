title: "Should sash refuse more than one terminal output mode?"
status: done
outcome: decided
kind: question
component: [sash, spec]
priority: P3
depends: []
gates:
  - "DG rules whether --emit-ir, --emit-c and --manifest may be combined"
  - "if refused, specs pin the refusal and nb.33 asserts it; if kept, the man page states the precedence and contrib/qemu-spec.py follows it"

# Combined terminal modes are silently accepted

## Ruling

DG chose option 2 on 2026-12-25: "reject second output flag"
([journal 736](../journal/736-one-of-each.md)). A second terminal mode is a
driver error, whether it differs from the first or repeats it:
`sash --emit-c --manifest -c '/bin/true'` now prints
"sash: --manifest cannot be used with --emit-c" and exits 1. `--extract`
counts as a mode for this check. `cli.82` and `cli.83` pin the refusal, and
`nb.33` asserts it in both orders instead of SB5110. No precedence remains,
so `alt_output` picks the one mode given and the QEMU bridge needs no
change: it registers C only from a successful `--emit-c`.

The original question follows unchanged.

Found 2026-12-24 while admitting notes to `--manifest`
([journal 735](../journal/735-data-not-notes.md)).

The CLI accepts several of `--emit-ir`, `--emit-c` and `--manifest` and runs
one: `--emit-ir`, else `--emit-c`, else `--manifest`. The rest are ignored
without a word. Measured at `cc8abf13` with journal 735's changes:
`sash --emit-c --manifest -c '/bin/true'` prints C with status 0, and
`--manifest --emit-ir` prints IR. The man page says "Use one of
--emit-c, --emit-ir or --manifest instead of native compilation".

`--trace` with any of the three is already refused as a driver error:
"sash: --trace is native-only and cannot be used with --emit-ir", status 1.

Journal 735 made note admission follow the precedence (`alt_output` in
`lib.rs`), so `--emit-c --manifest` refuses a note with SB5110 instead of
admitting it and reaching the C backend's ICE. `nb.33` pins both orders.

The QEMU bridge (`contrib/qemu-spec.py`, `sash_arguments`) takes the last
terminal flag as the mode, not sash's precedence. It uses that mode to
register C that `--emit-c` printed, and refuses to compile C it did not
register. Under the bridge, `--emit-c --manifest` on a valid program would
print C that `cc` then cannot compile. No spec makes that request.

## Options

1. **Keep the precedence.** The man page states it, and the bridge follows
   it.
2. **Refuse a second terminal mode** as a driver error, as `--trace` is
   refused with them. `nb.33` would then assert that error rather than
   SB5110, and the bridge would need no precedence.

The AI recommends option 2: the man page already asks for one, and a
dropped output is easy to miss.
