title: "Narrow a condition's carrier from a statement list to one statement"
status: open
priority: P4
kind: cleanup
component: [sash]
rc: post
depends: []
gates:
  - "an `if`/`elif`/`while`/`until` condition is carried as one statement wherever DD143 guarantees it, or the list shape is kept with the reason recorded"
  - "each piece below is classified by probe and construction-site enumeration, then deleted, made an ICE with a test, or kept with a recorded source form"
  - "the predicted ordinary gate passes"

DD143 (journal 750) lets a delimited condition hold one statement, so a
condition list never has more than one entry. The AST still carries each
condition as a `Body` (ir.rs `If`, `ElifClause`, `While`), and lowering
treats it as a list. Some code that served multi-statement conditions may
now have no source form:

- **`lower_stmts`' prefix** (transform/statements.rs:19-27). Only the last
  statement supplies a condition's result; the rest were lowered with the
  context cleared. A condition now has no prefix, but bodies share the
  function.
- **`lower_while`'s push order** (transform/control_flow.rs:542-545). The
  loop context is pushed before the condition, so that a `break`/`continue`
  in it targets this loop. A slot refuses both (SB4083 at slot.13), so that
  route may now be dead. stmt_handlers.rs:570-577 describes the same order.
- **SB5081's condition case** (validate.rs `check_loop_control_context`):
  it judges a `break`/`continue` in a loop's condition as in-loop.
- **The `Statement` result context for a header prefix.** journal 750
  removed its lib.rs fixture row (`if /bin/true prefix; …`) together with
  the source form.

The `--emit-ir` JSON gives `condition` as a body (docs/IR.md, `B`), and
sash-trace and the C++ transpiler read it. Narrowing that shape changes a
consumer-visible format, and keeping it costs nothing at run time. Settle
that before narrowing past the parser. C-style `for` headers are arithmetic
and are not DD143 slots.

Filed during journal 750 as a deferral: the narrowing is mechanical, but it
reaches every pass that walks conditions, and DD143 needed none of it.
