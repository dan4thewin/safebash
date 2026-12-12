title: Make sash-expand a Bash-compatible assignment-file loader
status: done
priority: P2
kind: work
depends: []
gates:
  - "The real CLI supports --help, file input, and stdin when no filename or - is supplied"
  - "Supported assignment words follow Bash quoting, escaping, comments and continuation rules; UTF-8 is preserved"
  - "Stock tree-sitter-bash supplies syntax; a strict non-executing evaluator rejects unsupported constructs and all ERROR/missing-token recovery"
  - "Expansions use inherited values and preceding assignments; output contains each file-assigned name once with its final value"
  - "The existing UTF-8 and lone-quote defects are repaired with real CLI evidence; stdout handling follows DD133"
  - "Focused real-CLI compatibility/refusal tests, original-binary controls and independent reversions pass in sash-expand/tests; the ordinary predicted gate preserves language consumers, and the manual and DD54 accurately describe delivery"

## Goal and scope

DG described the goal on 2026-11-19 as:

> a close approximation of bash sourcing a file followed by env-like output of the variables within

The concrete use case is `/etc/os-release`. DG questioned the current
file-only CLI, lack of `--help`, and interpolation inside single quotes,
then suggested the tree-sitter Bash parser and requested this backlog record.
This was recorded as queued work; delivery is recorded below.

Keep [DD54's data-loading boundary](../decisions/DD54-source-pipeline.md):
configuration is not executed. This does not add `source`/`.` to native
sash, invoke Bash on user input, or round-trip the resulting variables
through the caller's environment.

The [os-release format](https://www.freedesktop.org/software/systemd/man/latest/os-release.html)
uses shell-compatible assignments but explicitly does not support variable
expansion. Correctly reading those files is the basic use case, not a reason
to remove the expander's broader safe parameter operations. Readers should
use the later entry if a file repeats a key, although authors should not
repeat keys.

## Intended behavior

- Accept `sash-expand [FILE]`: an omitted filename or `-` reads stdin;
  `--help` describes the command rather than opening a file of that name.
- Parse assignment words rather than trimming physical lines and removing
  one outer quote pair. Single quotes preserve literal contents; double
  quotes allow expansion with Bash's context-dependent backslash rules.
  Handle mixed quoted/unquoted word pieces, comments at shell comment
  positions, and cleanly parsed line continuations without corrupting data.
- Retain the safe expansion family: simple references, defaults, alternates
  and prefix/suffix stripping. Supported forms must follow Bash semantics,
  including expansion of selected default/alternate operands, rather than
  silently treating their contents as literal text. Assignment values do
  not undergo command-argument word splitting or pathname expansion.
- Seed evaluation from inherited variables and apply assignments in source
  order. Emit `KEY=value` records for file-assigned names only, once per
  name with the final value. A later assignment wins; ordinary assignments
  need no export marker to appear. Do not dump unrelated inherited variables
  or emit an intermediate-assignment event stream. DG's 2026-12-11 output
  refinement maps each final-value LF to one space in default LF-delimited
  output; `-0` / `--null` preserves values with NUL record separators.
  Neither output mode changes evaluation or other whitespace.
- Reject actual commands, command substitutions and other unsupported
  syntax, including when nested in a value. Quoted text which merely
  resembles executable syntax remains data. Unsupported input must not
  become a successful empty value, a skipped node or a Rust panic.

This is a restricted Bash assignment evaluator, not complete Bash sourcing
or an os-release-only parser. Additional forms such as export declarations,
arrays, arithmetic and indirect expansion are not selected by this record.
State the supported subset and pattern/character rules explicitly when
implementing it; do not infer full Bash compatibility from parser acceptance.
The native language's intentionally different word rules are not the
compatibility authority for this Bash-input helper.

## Parser and evaluator

Use stock `tree-sitter-bash` for syntax instead of another handwritten shell
parser. `sash-convert/Cargo.toml` already uses `tree-sitter` and
`tree-sitter-bash`; its parser setup is in `sash-convert/src/convert.rs`.
Reuse that dependency family, not the converter's translation rules or its
recover-and-preserve handling of input it cannot parse.

Tree-sitter supplies a concrete syntax tree, not cooked strings or evaluated
variables. The helper still needs explicit quote/escape processing,
parameter evaluation and a variable table. Accept a closed set of complete
forms, accounting for both named nodes and operator tokens; do not merely
extract assignment nodes from a larger executable program. Reject `ERROR`
nodes and inserted missing tokens before accepting the input.

The tradeoff is a larger helper binary in exchange for reusing Bash syntax
machinery already in the build. No tree-sitter dependency is reintroduced
into the native compiler, and the historical grammar fork is not revived.

On 2026-12-11, actual parser probes found valid Bash words represented
incorrectly by stock 0.25, including `A=hello\<newline>world` and an escaped
space immediately following a closing quote. DG directed:

> assume a well behaved subset that parses cleanly via tree-sitter-bash;
> utility should exit with error should anything outside the subset be detected

Do not normalize those inputs or introduce a parser fallback. Reject them
with the other unsupported forms and document the limitation.

## Existing owners and delivery

The [UTF-8 processing bug](bug-expand-utf8-value-processing.md) and
[lone-quote panic](bug-expand-lone-quote.md) belong in this rework. Their
historical reproducers remain useful, but preserving interpolation inside
single quotes is no longer a repair constraint. Keep both records open
until their actual regressions are proved fixed.

[DD133](../decisions/DD133-cli-stdout-failures.md) governs output errors,
including help and final-variable output. Coordinate the expander's portion
with [the shared stdout owner](bug-stdout-write-failure-panics.md); this
helper's repair does not close the outstanding sash/converter work.

DG clarified the test boundary on 2026-12-11:

> Keep coverage inside sash-expand/tests; sash-expand is a helper utility
> and not part of the safebash language spec

This supersedes this task's original requirement to add language specs.
Use the real checkout helper in its existing Cargo CLI suite. Cover file/stdin
parity, quoting and escaping, comment/data distinctions, selected nested
expansions, Unicode literals and inherited values, reassignment, inherited-only
names, malformed syntax and forbidden nested constructs. Include literal
command-looking text as a preservation control. Compare the supported subset
against Bash using owned, inert fixtures, not by sourcing arbitrary system
configuration during tests.

Migrate existing assertions that encode the old non-Bash format rather than
weakening their checks. No new language-spec ids are needed; predict the
ordinary consumer gate separately and prove the parser/evaluator refusal
boundaries as well as successful output. Update
`docs/sash-expand.1` and the relevant DD54 description with the implemented
contract; do not advertise this backlog as shipped behavior.

## Delivery, 2026-12-11

Implemented in the dedicated `sash-expand` worktree and adopted on main by
merge ([journal 708](../journal/708-sash-expand-adoption.md)). Stock syntax
trees feed a closed, quote-aware evaluator; regex-shaped stripping operands
are reparsed with the same stock parser before evaluation. No input is
executed and no parser workaround is added. Final bindings, help/stdin, all
four Unicode-safe stripping operations, parser recovery refusal and DD133
output handling are implemented. Patterns use Unicode scalar `?`, wildcard
`*`, and explicit quoting; unquoted bracket patterns and tilde are outside
the subset.

Coverage stays in `sash-expand/tests` as directed. DG separately approved
one line in the existing `spec/misc.sh` integration fixture: quote its
`GREETING="Hello ${NAME}"` assignment. This preserves the same integration
assertion and ids rather than adding helper tests to the language suite.

[Journal 706](../journal/706-sash-expand-assignment-loader.md) records
the original-binary controls, independent reversions, compatibility corpus
and predicted consumer gate. This closes the two linked input defects;
the shared stdout owner remains open for sash and sash-convert.

The output-format refinement and double-quoted literal-newline repair are
recorded in [journal 707](../journal/707-sash-expand-newline-framing.md).
This supersedes the first delivery's always-raw LF-delimited output.
