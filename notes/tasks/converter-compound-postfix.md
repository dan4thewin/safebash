title: Converter handles compound-command postfix rejections
status: open
kind: component
component: [sash-convert]
rc: want
depends: [align-parser-with-decisions]
gates: []

# Converter: compound-command postfix operators

The parser now rejects redirects, pipes, &&, ||, and & on compound
commands (SB4021–SB4024). The converter (`sash-convert`) must
detect these patterns in input bash and rewrite them to the sash
idiom: wrap in a function, apply the operator to the function call.

## Input patterns to detect

```bash
for x in a b c; do echo $x; done > file
while cond; do work; done | cmd
if cond; then cmd; fi && other
while true; do bg_work; done &
{ cmd1; cmd2; } > file
```

## Output (sash idiom)

```bash
fn __for_1 {
    for x in a b c; do echo $x; done
}
__for_1 > file

fn __while_1 {
    while cond; do work; done
}
__while_1 | cmd

fn __if_1 {
    if cond; then cmd; fi
}
__if_1 && other
```

## Notes

- Generated function names should be unique (`__compound_N` or similar)
- The converter should emit a comment indicating the rewrite:
  `# sash-convert: wrapped compound command for postfix operator`
- For `&` (background), the function call gets `&` appended
- Group `{ }` is also compound — same treatment

## Backlog grooming, 2026-12-12

Rechecked at e2471a1c: the dependency align-parser-with-decisions is done, and
every form still passes through and fails: `for…done > f` SB4021, `while…done
| wc -l` SB4022, `if…fi && x` SB4023, `while…done &` SB4024, `while readline
line; …; done < f.txt` SB4021. Journal 307 ("Open for DG", item 1) cites this
task as the direction of travel. The frontmatter has no priority, and status
`ready` becomes open.

Under DD125 rule 3 the proposed `__for_1`/`__compound_N` names are ordinary
source names, not reserved, so a generated name can collide with a user
definition and be rejected by rule 2's unique-definition restriction.

FLAG for DG: this is the same generated-name decision as
convert-brace-forms-passthrough ("do not pick a scheme without DG") and
converter-shadowing-local-rename. Settle the naming policy, and which task
owns `{ }` groups, once for all three; please also assign a priority.
