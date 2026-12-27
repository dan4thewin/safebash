title: "Read before it is set"
date: 2026-12-27

# Read before it is set

DG ruled on `q-bash-name-self-reference` and asked a question:

> re: PATH, in the example str PATH=/foo/bar:$PATH, logically there is a read
> of $PATH prior to the setting of PATH which would be an error akin to
> SB5018. explain the ways in which $(random) can fail

As I read the ruling, it is the task's option (c), flow-sensitive definite
assignment, rather than the (b) I had recommended: the read comes before the
assignment in the program's flow. Option (c) also refuses the task's second
row, `echo "[$PATH]"; str PATH=/opt`, which (b) would have admitted. It
applies only to the names behind SB5017 (bash's own names) and SB5018
(imported environment names). Every other name keeps SB5031's scope rule and
its meaningful zero.

## The rule

DD53 rule 5: a read of a listed name is refused unless every path reaching it
has assigned the name. A name bound nowhere keeps journal 744's "is assigned
nowhere" text. A name that a binding can see, but that some path reaches
unassigned, gets:

    '$PATH' can be read here before it is assigned — unlike bash, sash does
    not import PATH from the environment. Read it with $(getenv PATH), or
    assign PATH on every path before this read to use it as an ordinary
    variable

## The analysis

`sash/src/validate/name_flow.rs` is a forward must-analysis over a `u64`
bitset of the listed names that are global. The all-ones state `UNREACHED` is
the meet's identity, so a path that leaves (`exit`, `fail`, `return`, `break`,
`continue`) contributes nothing to what follows.

- A function's entry is the meet of its call sites. What a call assigns is
  the meet of the function's returns and its end, masked to globals that are
  not parameters. `$(f)` runs `f` in-process (DD139), so it counts as a call.
  Forked calls (`f &`, `$(exec f)`, a pipeline stage that is not the
  parent's) assign nothing.
- EXIT starts from the meet of every way main leaves: its end, each `exit`
  (including one in a function), a top-level `return` (which runs EXIT under
  DD128) and each `signal N EXIT`, whose state is the state at that
  statement. ERR starts from nothing, and a call inside ERR assigns nothing,
  because a failure can abandon it part way (DD136).
- Rounds run until no summary narrows (the greatest fixpoint). Then one
  reporting round classifies reads through the existing `ReadSink`.
  `SinkMode::Rejected` now carries the scope, so every read channel journal
  744 covered (words, arithmetic, subscripts, collection operands) shares one
  classification. A producer inside a capture reports nothing of its own,
  because the enclosing statement's check already covers its reads.
- `check_rejected_reads`'s scope walk is replaced by `name_flow::check`.

## Choices made

- **A bare `str PATH` counts as an assignment** of its meaningful zero. The
  author wrote the name explicitly, which as I read the ruling is what
  "explicitly sets it" asks for. This is the only choice that admits a
  program; the boundaries below all refuse.
- **Precision boundaries, all conservative:**
  - `while true { PATH=/a; break }` does not count as assigning, because a
    loop's exit state is its first test's.
  - A `for` variable is not assigned after its loop.
  - A C-for's update starts from the condition's state.
  - Captures in a condition, pattern, redirection or arithmetic assign
    nothing. So does an arithmetic call: `return $(( (setp) ))` does not
    count `setp`'s assignment.
  - All captures in one statement start from that statement's state.
  - Each function body is walked once and unforked, so an `exit` inside it
    narrows EXIT's start even where the call is forked or comes from a
    handler.
  - `unset` neither assigns nor unassigns. `exec` is not terminal.
  - A read target (`readline PATH`) counts as assigning.
- **Pass order.** Four probes that failed under the base binary for another
  reason now stop first at SB5018: an ERR call (SB5102), an unread `for`
  variable (SB5050), an uncaptured `wait` (SB4016), and an unattested
  `$(exec f)` (SB5020).

Consequences for programs:
- ERR must assign a listed name itself before reading it.
- An EXIT read needs the name assigned before every exit and before each
  `signal N EXIT`.
- `(( SECONDS++ ))` and `PATH+=…` are errors until the name has been
  assigned.

One existing behaviour surprised a probe but is unchanged: a name assigned
only inside a function is that function's local (DD86). A read of it outside
the function therefore says "is assigned nowhere".

## Specs

`spec/var_modifiers.sh` gains `rjr.44`-`rjr.62` in both modes (plan 242 to
261). Twelve negatives (`rjr.44`-`rjr.55`) assert the exact position, code
and text. They cover the self-reference, a read before the assignment, `+=`,
`(( SECONDS++ ))`, an `if` without `else`, a loop body, a function called
before the assignment, EXIT after an early `exit`, `signal 15 EXIT`, ERR,
`$(exec f)` and a pipeline stage. Seven positives (`rjr.56`-`rjr.62`) guard
precision.

## Verification

- About 80 probe programs were compiled by the base and new binaries, with
  full stderr compared. Every difference matched the design above.
- On the base binary the twelve negatives are red and the seven positives
  are green.
- A throwaway build selected six stubs through an `NF_STUB` variable:
  declaration order, the `else` meet, `exit` ending a path, a call's
  assignments, a function's entry, and an `exit` inside a function. Each
  positive turned red under its own stub; `rjr.61` also turned red under the
  entry stub, as expected. `rjr.62`, `(( PATH = 5 ))`, rests on the parser's
  desugaring rather than on a flow rule, so it has no stub. The source was
  restored and the rebuilt binary was byte-identical to the one tested.
- fmt, hook-style clippy, `contrib/totality-check.py` and the complexity
  gate are clean. Every new function has cog ≤ 2, and the touched functions
  in `validate.rs` have cog ≤ 3.

## Gate

`mk -p 1 test` passed. `NEW=38 mk -p 1 gate` passed on every prediction:
15600 rows (native 8027, c 7573), none failing, 24 skipped as reported,
38 first-ever ids, no flips and no retirements. The sweep took 450 s.

## `$(random)`

How `$(random)` fails, as DG asked:

- `sash_random` calls `getrandom(2)` with no flags. It blocks rather than
  returning EAGAIN, retries EINTR (`rand.2`) and loops on short reads. A
  zero-byte return becomes EIO.
- Any error prints `<argv0>: random: getrandom: <strerror>`, runs ERR once
  (DD128 rule 7) and exits 1. I probed this under strace injection for
  ENOSYS, EPERM and a zero return. In an `f &` child, the child prints the
  message, ERR does not run, and the parent's `$(waitstatus)` is 1.
- Realistic causes: a kernel older than 3.17 (ENOSYS), or a seccomp filter
  returning EPERM or ENOSYS. EFAULT or EINVAL would mean a runtime bug.
- Rendering the value as a string allocates, so an exhausted heap prints
  "sash: out of memory". Integer use allocates nothing.
- `echo "drew $(random)"` leaves `drew ` on stdout before the abort
  (`bug-echo-partial-line-before-abort`).
- Refused at compile time: `$(- random)` (SB4076, nothing to discard),
  `if r=$(random)` (SB4025, a condition needs a status), `$(random 6)`
  (SB4045, wrong arity) and an unquoted `str s=$(random)` (SB4030).
- Not a failure: blocking early in boot until the kernel's random pool is
  seeded. C mode shares the runtime.

## Noticed

- `slot_usage_map`'s doc comment cited SB5033 for recursion. SB5033 is the
  malformed `@{…}` disposition, and recursion is SB5037. I fixed the
  comment.
