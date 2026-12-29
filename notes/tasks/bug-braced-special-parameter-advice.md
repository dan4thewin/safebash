title: "Bug: a braced special parameter (`${#}`, `${?}`, `${-}`, `${!}`, `${$}`) is described as an operator, indirection or no variable"
status: open
priority: P4
kind: bug
component: [sash, spec]
rc: known
depends: []
gates:
  - "each braced special's diagnostic names the special parameter it spells and the sash spelling that works, or says that sash has none"
  - "the rejection codes are unchanged unless DG rules otherwise; a spec pins each message in both backends"

## What

bash reads `${#}`, `${?}`, `${-}`, `${!}` and `${$}` as the braced forms of
`$#`, `$?`, `$-`, `$!` and `$$`. sash rejects all five, which is not in
question here. The messages describe something else. Measured 2026-12-20 on
branch `dd141-named-parameters`:

| Program | Diagnostic |
|---|---|
| `echo ${#}` | SB4034 the `#` parameter operator (in ${…}) isn't part of sash — use the string builtins (toupper/tolower, sub/gsub, basename/dirname) or the :- / :? / :off:len / :s/ forms |
| `echo ${?}` | SB4034 the `?` parameter operator (in ${…}) isn't part of sash — … |
| `echo ${-}` | SB4034 the `-` parameter operator (in ${…}) isn't part of sash — … |
| `echo ${!}` | SB4003 indirect expansion ${!} is rejected — sash resolves every variable reference at compile time |
| `echo ${$}` | SB4047 `${$}` names no variable — a braced expansion starts with a variable name (`${x}`, `${x:-…}`) |

None of the five is an operator, an indirection, or a missing name. The
comment at `parse/expr.rs` `names_no_variable` keeps their codes deliberately,
so this task concerns the text only.

## Direction

Name the special and its working spelling. In a function, `${#}` is `$#`, and
at top level it is `$(argc)` (SB5024's advice). `${?}`, `${!}` and `${$}` are
`$?`, `$!` and `$$` (DD#111 sugar). `$-` has no sash equivalent.

FLAG for DG: accepting the braced spellings as synonyms is the other
resolution. That would change the language surface, so it needs a ruling; the
text fix does not.

Found while auditing SB4038's `${#…}` advice. `${#@}` and `${#*}` now advise
`$#`, but `${#}` itself reports SB4034.

The brace-less `$#[0]` (spec 80.92) takes the SB4038 route instead. It echoes
`${#[0]}` and gives the generic advice ("a string's byte length is
`$(strlen VALUE)` and a collection's count is `$(len NAME)`"). Before this
branch it advised `$(len )`, with no operand. Naming `$#` as the argument
count would serve it the same way as the braced five.
