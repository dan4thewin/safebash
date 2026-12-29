title: "A heredoc becomes a word a user can also write, and its body is read as source"
status: open
priority: P3
kind: bug
component: [sash]
rc: want
depends: []
gates:
  - "`/bin/echo __HEREDOC__` prints `__HEREDOC__`: no word a user can write reads as a heredoc"
  - "every `<<` and `<<-` reports SB5002 and nothing from its would-be body (h2 is not SB4057)"
  - "option (a), DG's ruling: `<<` and `<<-` are a scanner fatal, and the `__HEREDOC__` sentinel, `check_heredocs` and `heredoc_in` are gone"
  - "fresh-id specs pin h1 and h2 in both modes; cov.14, cov.101 and cov.102 still pass"

# A heredoc becomes a placeholder word

## Ruled, journal 741: option (a), backlogged

DG, 2026-12-26: *"backlog rejection of <<"*. `<<` and `<<-` become a
scanner fatal, as recommended below, and the work waits in the backlog.
Until it lands, h1 and h2 behave as the table shows.

## What

| Id | Program | Now | Expected |
|---|---|---|---|
| h1 | `/bin/echo __HEREDOC__` | SB5002 at 1:1, "sash has no heredocs or here-strings …" | prints `__HEREDOC__` |
| h2 | `/bin/cat <<EOF` / `it's` / `EOF` | SB4057 at 2:3, unterminated `'` | SB5002 alone |
| h3 | `/bin/cat <<EOF` / `hi` / `EOF` | SB5002 at 1:1 | unchanged |

h1 and h2 reproduce on the base of journal 740 (31b5eba0). Found during
journal 740, while looking for other placeholder words like the backtick's.

## Cause

`scan_heredoc_sentinel` (lexer.rs:859) skips the `<<`, an optional `-` and the
delimiter word, and returns `Tok::Word("__HEREDOC__")`: an ordinary word, the
same as the one a user writes. The body lines after it are lexed as source.
`check_heredocs` (validate.rs:2331) finds the word as a command name or
argument (`heredoc_in`, 2340), and `run_structural_checks` (lib.rs:404)
reports its SB5002 alone, so the body's cascade goes unreported. A scanner
fatal in the body stops the parse first, so in h2 the SB5002 never appears.

The backtick had the same shape until journal 740 gave it a token of its own
(`Tok::Backtick`).

## Fix

- (a) Make `<<` and `<<-` a scanner fatal, SB5002, through
  `scanner_fatal` (parser.rs:80), which reports one fatal and drops the rest.
  The scan stops at the `<<`, as it does at an unterminated quote, since the
  body is not sash source. `check_heredocs`, `heredoc_in` and lib.rs's batch
  for them go.
- (b) An out-of-band `Tok::Heredoc`, refused by the parser where it stands,
  as `Tok::Backtick` is. That fixes h1. It fixes h2 only if the scanner also
  skips the body to its delimiter line, which needs heredoc rules sash has no
  other use for.

Recommendation: (a). A program with a heredoc then reports SB5002 and
nothing else, without a sentinel any text can imitate. Either option changes
the path that finish-heredoc-removal's second gate kept on purpose: "the
lexer's `__HEREDOC__` sentinel + validate's SB5002 rejection remain the single
path for `<<` / `<<-`".

DG chose (a) on 2026-12-26 (above).
