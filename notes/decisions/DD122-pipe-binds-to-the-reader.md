title: "DD#122 — a pipe binds to the reader, not to fd 0"
status: accepted
date: 2026-10-03

1. A pipe binds lexically to its designated reader, not to the parent's
   fd 0. Unpiped readers and ordinary commands inside a parent reader
   loop use ordinary stdin; forked stages receive pipeline stdin.
2. Each reader owns its pipe and pending producers. Nested pipelines
   preserve outer ownership; calls, captures, redirects and background
   bodies do not inherit an ambient reader binding. A `!` over a reader
   is no boundary: `cmd | until ! readline x { … }` reads the pipe.
3. Forked stages perform pipe plumbing, then evaluate and retain their
   arguments in the child, then apply attached redirects and run
   (DD#86). Operand work is not moved into the parent.
4. Eligible output commands, externals and user functions may be forked
   stages, subject to DD#55/DD#58's result-kind rules. `read`/`readline`
   and reader-owning `while` loops run only as final parent stages;
   bulk `read` cannot itself be a loop condition (DD#99). A value split
   (`read SRC ARRAY`) reads no input, so it is no reader: as a stage it
   is SB4022, and a final loop that reads only through one is SB4073.
5. Final `read`/`readline` commands may discard their own status with `-`
   or negate it where consumed; unsuppressed producer status still
   contributes. A consumed pipeline needs an unsuppressed status-producing
   stage. Final readers take no attached redirects, and neither does a
   reader that a final loop binds to the pipe, on any descriptor (SB4077).
   A final loop is resultless and accepts neither `-` nor `!`, and a
   pipeline ending in one fills no status slot (DD#143); its body
   checks and the producer-status aggregate remain separate (DD#55/DD#70).
6. Start producers and consume concurrently; close the reader, reap,
   then evaluate producer status. Exiting reader scopes closes and
   reaps them inner-first; ordinary loop continuation retains its reader.
   Terminal cleanup preserves the triggering status, and children do
   not adopt parent producers. No forced killing or timeout is added.
7. Every fd-backed read introduces taint regardless of producer or marks
   (DD#127); reader ownership does not confer trust.
8. Every forked stage after the first must read its pipe. A redirect is
   taken as meant: a read beneath a redirect of fd 0 reads what the
   redirect names, `/dev/stdin` included, and not the pipe; `<&0` and
   `0>&0` move nothing. A stage that never reads its stdin, or reads it
   only beneath such redirects, is SB4079. An external, a command whose
   name is not a literal, or `exec` with a program counts as reading.
   SB4078 is a redirect of fd 0 on the stage itself, or a bare `exec`'s
   redirect of fd 0 or a `close 0` where fd 0 is the pipe: in the stage,
   the functions it reaches, its captures and its background jobs. Reads
   follow DD#86's order: a redirected command's arguments, then each
   target beneath the redirects before it, then the command beneath them
   all, a stage's in its child. Both rules are flow-insensitive. They are
   reported after the type check and the transform, and before the SSA
   checks; `--no-taint` keeps them.

---

# DD#122 — a pipe binds to the reader, not to fd 0

## The rule

DG, 2026-10-03:

> `readline` or `while readline` without a leading pipe would read fd 0;
> `cmd | while readline v` would read the output of `cmd`; a `/bin/cat`
> within that `cmd | while` would read fd 0.

Three clauses, one rule: **a pipeline delivers its data to a named reader,
not to a file descriptor.**

| what | reads |
|---|---|
| `readline v` / `read a`, no pipe | fd 0 |
| `cmd \| readline v` / `cmd \| read a` | the pipe |
| `cmd \| while readline v; do … done` | the `readline` reads the pipe |
| a command *inside* that loop body | fd 0 |
| `cmd \| /bin/cat` (a forked stage) | the pipe, as fd 0 |

The last two lines are the ones that look inconsistent and are not. A
pipeline *stage* is forked, so it inherits the pipe as its stdin, exactly as
bash does. A command in a reader-loop's **body** is not a stage — the loop
runs in the parent, so the command inherits the parent's stdin. Nothing
rebinds fd 0 in the parent, ever.

## Stage arguments and attached redirects (DG, 2026-11-07)

**Arguments first** applies here too (DD86, journal 585). A forked stage
establishes its pipeline descriptors, evaluates its arguments in that
child, then processes its own attached redirects and runs the command.
Argument captures can therefore read pipeline-fed stdin, but not the
command's later `< file`. Their own capture routing and inner redirects
keep their scopes; an outer active redirect is still inherited. (Since
2026-12-15 a stage after the first takes no `< file` at all, by rule 8, so
the `< file` case arises only on a first stage, whose argument captures
read the enclosing stdin.)

Pipeline plumbing is not an attached command redirect. This ruling does
not move argument work into the parent, rebind a parent reader's fd 0 or
change lexical reader ownership. ~~Enforcement remains pending in
`q-stage-capture-redirect-order`; the present stage implementation still
installs attached redirects before argument captures. Until it lands, the
acquisition-site census takes a redirected stage's argument reads both
ways, leaning toward refusing in each layer. For rule 8 they
run beneath the redirects, as native runs them, and read no pipe
(pread.70). For DD#127's ownership they run before them, as the ruling
has it, and acquire the stage's stdin (pread.71). That arises only on a
first stage, such as an inner pipeline's inside pipe-fed code. When the
order lands, pread.70 compiles and pread.71's SB5100 becomes exact
(journal 723).~~ Enforced since journal 758 (`q-stage-capture-redirect-order`),
and the census walks a stage's argument reads in the statement order, one
way only: before its redirects, acquiring the stage's stdin. pread.70's
program compiles and reads the pipe (pread.83), and pread.71's SB5100 is
exact.

## Why the loop runs in the parent

This is the whole reason the rule exists.

```sash
int n=0
/bin/printf 'a\nb\nc\n' | while readline v; do (( n = n + 1 )); done
echo "n=$n"
```

**sash prints `n=3`. bash prints `n=0`**, because bash makes every pipeline
stage a subshell and the increments die with it. That is bash's most
notorious gotcha, and safebash does not reproduce it: the loop is lowered
into the parent and the pipe is handed to the `readline` inside it.

Keeping that property is what forces the rest of the design. The loop cannot
be forked, so fd 0 cannot be redirected to the pipe — a parent-wide fd
change would leak to every later statement. The pipe therefore has to attach
to the thing that reads it.

## Consequences

### 1. A reader binds to its own pipeline and no other

The read-family emitters take a lexical binding from `VersionState::pipe_reader`,
installed only while lowering the pipeline's final stage. A negative fd encodes
its owned reader site; codegen resolves that site's record, not an ambient fd.

The original post-lowering repoints walked **every block lowered so far**,
reaching backwards:

```sash
/bin/printf 'x\n' | while readline a; do echo "A=$a"; done
readline mid                       # no leading pipe — must read fd 0
echo "MID=[$mid]"
/bin/printf 'y\n' | while readline b; do echo "B=$b"; done
```

`MID` came out **empty**, aimed at the first loop's exhausted pipe. Delete
the first pipeline and the identical statement reads fd 0 correctly. Exit 0,
no diagnostic, both backends.

Scoping those scans to newly lowered instructions was not sufficient. They
still stole reads from inlined functions, command substitutions and redirected
commands, and the loop scan missed bulk `read` entirely.

Binding now happens when each reader is emitted, not in a later SSA scan.
Nested pipelines save/restore the lexical binding; calls, captures, redirected
commands and background children suspend it. A reader in a called function
uses that function's stdin, and `< file` keeps meaning the file. A bulk read
in a bounded loop body binds just as a scalar `readline` does. The old scan
helpers are removed.

### 2. Every reader owns its pipe and pending children

The first scoping repair still kept one ambient captured fd. An inner reader
overwrote it: an outer `one\ntwo\n` pipeline with an inner reader printed only
the `one` iteration, then mistook the inner pipe's EOF for the outer's.
Each reader now has a unique site, private fd and pending-child array in both
backends. Its negative fd encodes that site, including through nested calls.
The runtime record uses `-1` for an absent or closed pipe; fd 0 is never an
absence sentinel.

DG, 2026-10-18:

> why wouldn't each consumer simply keep doing reads until EOF or sigpipe,
> and only then evaluate child status?

**Start producers, consume concurrently, close the reader, wait, then evaluate
producer status.** Waiting first deadlocked once output filled a pipe. Reader
effects before a producer's eventual failure are normal streaming effects,
not a reason to spool or postpone consumption.

A single `readline` finishes after its record; `read` drains to EOF. A loop
consumes until its condition finishes or control leaves it. Normal completion,
`break`, escaping `continue`, `return` and tail calls close and reap the scopes
they leave, inner first. Ordinary loop continuation retains its reader.
Closing an early consumer may give its producer SIGPIPE; DD#55's existing
per-stage suppression and aggregate-status rules still apply.

Terminal dispatch to EXIT or ERR closes all outstanding readers before reaping,
preserving the triggering status. A forked child closes inherited reader fds
without adopting its parent's children. An authored `wait` may reap an owned
producer; its status is retained for the owning pipeline's later aggregate,
without changing the public wait result. No path force-kills producers or adds
a forced termination timeout.

### 3. The final stage must consume the pipe (SB4022 / SB4073)

If the pipe binds to a reader, a final stage with no reader receives
nothing. Two shapes could reach that state and both are now rejected at
parse time.

**A compound final stage — SB4022.** `cmd | { … }`, `| if`, `| for`.
These *do* read the pipe, because they are forked, but a fork is exactly
what the parent-process lowering exists to avoid:

```sash
/bin/printf 'a\n' | { readline g; }          # ran, read a line, g unset
/bin/printf 'a\n' | if readline g; then … fi # took the branch, g unset
```

The read succeeded, the branch was right, the data silently vanished. That
is the bundling **DD#38** rejects `( … )` for — `( readline g; )` is SB4014
in every position — arriving through a different syntactic door. It now gets
DD#38's answer and SB4022's existing advice: *wrap it in a function*, which
is a legal stage and is byte-for-byte equivalent in bash too.

A non-final compound was already SB4022 (the `|` parses as a postfix on the
compound). This completes the rule to both positions.

**A `while` with no reader — SB4073.** `cmd | while (( n < 1 )); do
/bin/cat; done` ran the loop in the parent, and nothing bound the pipe, so
the producer's output went nowhere. It is consistent with the rule and is
almost certainly a mistake, so it is an error rather than a silent discard.

The transform's `is_while_read` stays structural — `matches!(StmtKind::
While(_))` — because SB4073 now guarantees what it used to assume.

### 4. Legal final stages, exhaustively

- an ~~ordinary~~ eligible command — forked, inherits the pipe as fd 0
- a user function — the same, inlined as a forked compound child
- `readline NAME` — DD#99 scalar lastpipe, parent
- `read ARRAY` — DD#99 NUL-split lastpipe, parent
- `while` — parent, ~~with a `readline`/`read` in its condition or body~~

The stage restrictions below qualify command eligibility. DD#99 excludes
bulk `read` from loop conditions; `readline` in the condition or a legal
reader in the body can own the pipe.

The reader search (`Statement::binds_a_pipe_reader`) deliberately does not
descend into a nested ~~`Pipeline`~~ multi-stage `Pipeline`, a `Function`
definition, or a `Redirected` body: a reader in any of those binds to
something else, and the transform's lexical context follows those
boundaries. A one-command pipeline, `parse_negated`'s `!` sugar, is no
boundary, since lowering runs it in place (addendum 2026-12-15).

## Notes

The rule was implemented before it was written down. The pipe-attachment
defects above were all found by reading the code and inferring the design
from it, which produced the wrong model twice — once concluding that a
`/bin/cat` inside a reader loop *should* see the pipe. DG's three clauses
settled it. This DD exists so the next reader does not have to guess.

## Addendum (2026-10-26): what a stage may be, and the final reader's marks

§4 lists the legal final stages. It did not say what an earlier stage may be,
or which marks the final reader may carry. SB4022's principle settles both: a
stage runs in a forked child, so a builtin whose effect lands on the process
that runs it would act on the child, and the effect would be lost.

**An in-process builtin is SB4022 as a stage, in any position, the last
included (batch-531 B12).** That means `return`, `break`, `continue`, `exit`,
`cd`, `wait`, `close`, `unset`, `signal`, `argv`, `keys`, `match` and
`matchall`, plus `read`/`readline` anywhere but last. (`attest`, like
`[[ … ]]`, was already SB4022 as a statement form.) Nearly all of them
compiled and died at run time with "bug: bare command passed to sash_exec".
`argv`, `match` and `matchall` were native ICEs. The rest drew another code:
`keys` a false SB5050, an earlier `readline` SB5020, an earlier `read` SB5069.
`exec` as a stage is SB4022 too, with a message of its own: the stage is
already a forked child, so `exec` would replace or rewire that child, not the
program. `echo`, `write`, `:`, an external command and a user function stay
legal stages. The classifier is `ssa::BuiltinCmd::acts_on_its_process`. It is
total over the enum, and the `&` gate shares it (DD#55 addendum 2026-10-26).
B12 named the control words. The rest of the class is decide-and-report.

An assignment stage is now called "a variable assignment" in the message. It
used to be called "`(( … ))`" (B19).

**The final reader beneath its marks.** The reader is the last stage whose
statement, beneath its `-`/`!` marks (`Statement::stage_marks`), is a
`readline` or a `read`.

- `a | - readline x` and `a | - read ar` are legal. DD#55's `-` runs the
  reader unchecked, and its verdict does not join the producers' status, so a
  condition's verdict is the earlier stages' alone (decide-and-report).
  `- readline` died with the bare-command bug natively, and gcc rejected its
  C output. `- read` was a native ICE, and its C binary printed a garbage
  length.
- `a | ! readline x` and `a | ! read ar` are legal where a condition or a
  return producer consumes them. The reader's verdict is inverted before it
  joins. In a condition `! read` was a native ICE, and its C binary printed a
  garbage length. At statement level a negated reader is SB4018, as is any
  terminal `!` that nothing consumes (DD#70 addendum 2026-10-26).
- A redirect on the final reader is SB4022 (decide-and-report). The reader
  reads the pipe in the parent, so the redirect has nothing to attach to, and
  no backend lowered it. On `readline` the native binary died of the
  producer's SIGPIPE and gcc rejected the C output. On `read` native ICEd, and
  in C the producer died of SIGPIPE. So `stage_marks` peels only the `-`/`!`
  marks, while `stage_body` also peels a redirect for classifiers that ask
  what a stage runs.
- A `while` final stage ~~may carry `-` but~~ does not accept `!`, which ~~is SB4022~~
  (decide-and-report) is SB4083 since DD#143: a loop has no status for `!` to
  invert (errors.sh slot.7; the SB4022 arm is deleted, journal 750). The
  loop's own status never joins the pipeline's, so `!` would have nothing to
  invert. Both forms used to ICE. ~~This SB4022 and~~ SB4073 (a last-stage loop
  that never reads the pipe) ~~name~~ names the loop the user wrote: SB4073
  said `while` for an `until`.

DD#55's later compound-prefix ban also rejects `-` on the final loop:
SB4014 since journal 741 (pf.88, ~~pf.89~~; errors.sh dashcmp.7). pf.89, the
suppressed loop in an `if` condition, is retired by journal 750: that
pipeline fills no status slot, so SB4083 comes first (slot.9).
DD#55/DD#70 treat it as resultless: its body remains checked, and
unsuppressed producer status supplies the separate pipeline aggregate.
That aggregate is checked, never consumed: a pipeline ending in a loop
fills no status slot (DD#143, SB4083).
This does not withdraw the status-handling forms on final
`read`/`readline` commands above.

A mark on a reader no longer changes its taint (DD#24 addendum 2026-10-26).

Specs: pipe_functions.sh pf.35-pf.68 (pf.52, `a | b &`, is DD#55's;
~~pf.47, pf.48~~ are retired by journal 741 for pf.88, pf.89; ~~pf.45,
pf.68~~ by journal 750 for errors.sh slot.7);
coverage.sh cov.182 (now pins SB5069 with `&&`, since `read A | read B` is
SB4022 by pf.46); taint.sh 24.22-24.25, ~~24.28, 24.29~~ 24.30-24.32
(re-expressed 2026-12-14, journal 718). Journal 537.

## Addendum (2026-12-15): every stage after the first reads its pipe

`bug-stdin-alias-read-evades-output-ownership` found a stage that reads its
pipe by another name. In `fn consume { readline l < /dev/stdin; attest l …;
echo "$l" }` with `raw | consume`, DD#127 treats the `<` as a new read
source. So the read was not one of `raw`'s acquisition sites, and SB5100's
guarantee that a shared producer's output has one judgment could be evaded.
The task's repair options were to count every input open conservatively,
resolve or refuse the literal aliases, or document the gap. DG chose none
of them. DG, 2026-12-15:

> so /dev/stdin is not guaranteed to be that device at runtime (consider
> broken/adversarial enviroment). if we ascribe no special significance to
> the source of the redirect in consume, then nothing proves that raw is
> being read. I think we should require that the pipe is read; any redirect
> that displaces the pipe read seems like it's an error

> use the strict interpretation, file a backlog task to explore non-fd-0
> redirects as pertains to this

DG narrowed this on 2026-12-16 before it was published: a redirect is
taken as meant (that addendum). What only the strict reading required is
struck below.

Rules 5 and 8 implement it. There are three diagnostics:

- **SB4078: a displaced pipe.** ~~A redirect of fd 0, or `close 0`, where fd 0
  is the pipe into a forked stage after the first.~~ A redirect of fd 0 on a
  forked stage after the first, or a bare `exec`'s redirect of fd 0 or a
  `close 0` where fd 0 is the pipe into one (narrowed 2026-12-16). That
  covers the stage itself, any function it reaches (through calls, including
  DD#58 arithmetic value calls, to any depth), and its captures and
  background jobs, which inherit fd 0. ~~Every redirect of fd 0 counts:
  `< FILE`, `< /dev/stdin`, `<&3`, `exec 0< FILE`, even `<&0`.~~ The
  diagnostic sits at the redirect and names the stdin it displaces. It also
  names every stage that reaches it, with the call chain when it is more
  than one call deep. One displacement is one diagnostic, however many
  stages reach it. `close 0` is refused because the next descriptor opened
  would take the pipe's place.
- **SB4079: an unread pipe.** A forked stage after the first in which
  nothing reads fd 0. What counts as reading:
  - an external, which inherits fd 0;
  - a command whose name is not a literal;
  - `exec` with a program;
  - `read` or `readline`, unless bound to a nested pipe or a value split;
  - a call to a function that reads its own stdin.

  Intrinsics such as `echo`, `write` and `:` do not count, and since
  2026-12-16 neither does a read beneath a redirect of fd 0, which reads
  what the redirect names. A stage whose
  pipe is displaced gets SB4078 alone. Applied to a stage that never reads
  at all, the ruling also settles the right half of
  `q-pipe-stage-never-writes-or-reads`; journal 721 lists that reading for
  DG's veto. `/usr/bin/yes | g`, where `g` only echoes, used to die of
  SIGPIPE and is now SB4079. An unread stage is
  refused even in a function nothing calls (pread.23).
- **SB4077: a redirected loop reader.** The parser refuses a redirect on a
  reader that a final-stage loop binds to the pipe, on any descriptor.
  Lowering suspends the loop's binding across every redirect, so the reader
  read its own stdin instead. Under `< FILE` it read the file (the retired
  pipeown.37 and pipeown.46 pinned that). Under `2>` it read the loop's own
  stdin, not the pipe. As the loop's own condition it drew SB4073. A
  redirected *call* in the loop body stays legal. The call runs on the
  loop's stdin, not its pipe (pread.34-36).

~~The rules are strict and flow-insensitive. Reading the pipe first does not
license a later redirect (taint.sh's outown.70). Moving the pipe to fd 3 and
back, with `exec 3<&0` and then `/bin/cat 0<&3`, does read the pipe, yet is
still refused (pread.10).~~ The rules are flow-insensitive. Since
2026-12-16 a redirect of fd 0 on a command within the stage, other than a
bare `exec`'s, is legal wherever the stage also reads its pipe (outown.25,
pread.58, pread.60 and pread.63). A bare `exec 0<` stays SB4078 even after
a read of the pipe. The copy read back through `0<&3` after `exec 3<&0` is
a read beneath a redirect like any other, so it is SB4079 (pread.54).
Descriptors other than fd 0 belong to
`q-non-fd0-redirects-in-pipe-fed-code`, which DG asked for. These are
unaffected:

- a first stage, whose stdin is the enclosing one;
- a final loop's body, which runs on the loop's stdin;
- an fd-0 redirect outside a pipeline, in a function too (pread.32 and
  pread.33);
- a copy of fd 0 to another descriptor (pread.30).

**Where the faults are found and reported.** The acquisition-site census
(`output_taint.rs`) already walks every stage, call and capture with its
stdin, so it records the pipe faults too (`Fd0`, `StagePipes`). They are
reported after the type check and the transform. An `-> int` stage (SB4030)
or a stage name defined as a function after its use (SB5041) is the real
cause, and an unread pipe only its consequence. A reversion stub that
reported them with the validation diagnostics turned pread.37,
functions.sh's 81.40 and return_kinds.sh's retkind.33, .34 and .36 red in
both backends. They come before the SSA checks and SB5050. `--no-taint`
keeps them: the census computes them, but they are no taint question. The
parser raises SB4077, because the reader scope is syntactic.

**Two bugs found on the way were fixed with it, both mandatory.**

- `parse_negated` represents `! X` as a one-command pipeline, and the reader
  search treated every pipeline as a boundary. So `cmd | until ! readline x
  { … }` was a false SB4073 ("never reads it … add one"), and pre-existing.
  A one-command pipeline is now transparent (rule 2; pf.85-87;
  `bug-negated-reader-loop-false-sb4073`).
- A value split counted as a pipe reader. `raw | read $s arr` and a final
  loop reading only through one compiled. The split read nothing, so both
  backends died of the producer's SIGPIPE. Now `Command::is_value_split`
  decides once, for both the reader classifiers and the taint pass's read
  targets. A split as a stage is SB4022, a loop over one is SB4073, and a
  stage whose only read is one is SB4079 (rule 4; pread.24-26). A split in a
  reader loop's body stays legal (pread.27).

~~**Residuals.**~~ **An accepted double judgment (2026-12-16).** A
`$(<PATH)` slurp is a capture, not a redirect, so SB4078
does not reach it. In a pipe-fed stage, a slurp of the inherited stdin
(`/dev/stdin`, `/dev/fd/0`, or a symlink or dynamic path to it) still reads
the pipe as a new source. When the stage also reads its stdin directly, the
pipe is then judged at two sites, and SB5100 cannot see it. When the slurp
is the stage's only read, SB4079 refuses the stage
(`bug-stdin-alias-slurp-evades-output-ownership`). DG's 2026-12-16
principle takes the path at its word, so the two judgments are accepted, as
for `readline b < /dev/stdin` beside a direct read (pread.64 and pread.76).
That task closed as decided.

Retired, each with a same-program successor pinning the refusal:

| Old id | New id |
|---|---|
| errors.sh rdr.49 | rdr.58 |
| commands.sh 14.33 | 14.73 |
| pipe_functions.sh p518.10 | p518.30 |
| pipe_functions.sh pipeown.37 | pipeown.48 |
| pipe_functions.sh pipeown.46 | pipeown.49 |
| taint.sh ~~outown.25~~ | ~~outown.70~~ |

The narrowed rule admits outown.25's program again (`file`, then `hello`),
so on 2026-12-16 outown.70 was retired and outown.25 restored verbatim.

Rewritten so their point no longer depends on a displaced or unread pipe:
errors.sh 21.2 and 21.3 (an `echo` last stage), p518.9 (its failing open
moves to fd 7), and stgarg.33 and stgarg.34 (the redirected stage moves
first; both retired by journal 758, succeeded by stgarg.38 and stgarg.39).
New specs are pipe_functions.sh pf.85-87 and pread.1-45. Journal
721. On 2026-12-16 pread.1-7 and pread.10-15 were retired, and pread.9,
pread.16 and pread.17 rewritten (that addendum).

## Addendum (2026-12-16): a redirect is taken as meant

The 2026-12-15 rule was committed but not yet pushed when DG set out the
principle it is to serve. DG, 2026-12-16:

> I want to avoid treating /dev/stdin as special - we mustn't treat the
> script author as hostile, rather we want to protect against accidents and
> mistakes; if they type /dev/stdin, we should take that as intentional

The AI's reply took the "strict interpretation" ruling to cover SB4077, a
redirect on a reader that a final loop binds. How far SB4078 reached had
been the AI's own reading of "any redirect that displaces the pipe read".
It refused every redirect of fd 0 anywhere a pipe-fed stage reaches, even
beside a direct read of the pipe, on exactly the evasion argument the
principle sets aside. It also refused a pipe-fed function that calls an
ordinary helper reading a config file. The AI put two options to DG:

- **R1**: keep the breadth, and reword its rationale as accident
  protection. A redirect from `/dev/stdin` beside a direct read would stay
  refused, though the principle takes it as intentional, while a slurp of
  the same path compiles.
- **R2**: keep SB4078 only where something replaces fd 0 for a whole stage
  or for the rest of a body. Every other redirect of fd 0 reads what it
  names, as a new source under DD#127, and does not count as reading the
  pipe.

DG: "yes to R2 and push after; 2> seems pointless on readline; moving a la
3<&0 is not something I would encourage, but I wouldn't write a lot of code
to prevent it either". Rule 8 records the result.

**The rules.**

- SB4078 keeps two cases. One is a redirect of fd 0 attached to a stage
  after the first, the classic `a | b < f` slip (pread.16, pread.17,
  pread.74, p518.30, rdr.58, 14.73). The other, where fd 0 is the pipe, is
  a bare `exec`'s redirect of fd 0 or a `close 0` (pread.8, pread.9,
  pread.72). The bare `exec` stays because the rules ignore statement
  order. In `exec 0< config; readline c` they would count `readline c` as
  reading the pipe, which nothing ever reads. The rewrite is to redirect
  each read instead. A rule that followed statement order would also cover
  it, but is a much larger change, and was not proposed.
- Every other redirect of fd 0 reads what it names. A read beneath one does
  not read the pipe, so SB4079 refuses a stage whose only reads are beneath
  such redirects (pread.47-50, pread.52-57, pread.59, pread.61, pread.62).
  That keeps `readline l < /dev/stdin` refused as a stage's only read.
  Unless `/dev/stdin` has a special meaning, it cannot be told from
  `readline c < config`, the accident SB4079 exists for; the fix is to drop
  the redirect. Beside a direct read of the pipe, such a redirect is legal
  (outown.25, pread.58, pread.60, pread.63, pread.64).
- `<&0` and `0>&0` copy fd 0 onto itself and move nothing, so a read
  beneath one reads the pipe (pread.51, pread.73). SB4077 still refuses
  `<&0` on a final loop's reader.
- What counts as reading is otherwise unchanged; an external counts,
  whatever its arguments.

**Two layers, each leaning toward refusing.** The census applies a
command's redirects twice:
- Ownership (DD#127) follows the last redirect of fd 0. An open there
  starts a new source; a dup keeps the inherited stdin and its producers.
- Rule 8 follows the first redirect of fd 0 that is not `<&0` or `0>&0`.
  Nothing beneath it reads the pipe.

So `/bin/cat 0<&3` after `exec 3<&0` still acquires its stdin's producer
for ownership, yet reads no pipe for rule 8 (pread.54).

**An accepted double judgment.** A redirect of `/dev/stdin` beside a
direct read (pread.64), or a slurp of it (pread.76), reads the pipe again
as a new source. The producer's output is then judged at two sites, and
SB5100 cannot see it. Taking the path at its word accepts that. The R2
proposal read the same principle as closing
`bug-stdin-alias-slurp-evades-output-ownership` with its option 4, and DG
accepted the proposal. The task's other options each broke part of the
principle:
- Refusing every slurp treats every path as suspect.
- Refusing the stdin paths makes `/dev/stdin` special.
- Counting a slurp as a read of the stage's stdin, the AI's earlier
  recommendation, does not take `config` at its word either. `$(<config)`
  beside a direct read would then be a false SB5100, so the AI withdrew it.

`$(/bin/cat config)` beside a direct read stays SB5100, because an external
inherits fd 0 and may read it. `bug-stdin-alias-read-evades-output-ownership`
re-closes as not a bug.

**Descriptors other than fd 0.** As the AI reads DG's remarks, they answer
three of `q-non-fd0-redirects-in-pipe-fed-code`'s four questions:
1. SB4077 keeps refusing a redirect that leaves fd 0 alone, such as
   pread.41's `2>` ("2> seems pointless on readline").
2. No route that moves the pipe to another descriptor and back is traced
   or admitted ("not something I would encourage"). `exec 3<&0` followed by
   `/bin/cat 0<&3` is now SB4079, not SB4078 (pread.54).
3. No other redirect gets a rule of its own ("I wouldn't write a lot of
   code to prevent it either"). `exec 3<&0` still displaces nothing
   (pread.30). A slurp of `/dev/fd/3` beside a direct read is the accepted
   double judgment.

The fourth, SB4077's advice for a lockstep read, stays open there.

**A pre-existing ordering bug, fixed with it.** DD#86 orders a redirected
command's evaluation: its arguments, then each redirect's target beneath
the redirects before it, then the command beneath them all (DG,
2026-11-07). The census walked a redirected statement's targets beneath
none of its redirects, and its arguments beneath all of them. On main at
`0cbd0dfd`, before rule 8, that gave two wrong verdicts. In both, `g` reads
and attests its stdin:
- With `raw` printing `a` and `b`,
  `fn f { readline a; attest a [[ -n $a ]]; /bin/echo "got=$(g)" < pread-in; echo "$a" }`
  compiled and printed `got=b`, then `a`: `raw`'s output reached two
  attests. It is now SB5100 (pread.67).
- With `raw` printing `hello` and `p` mapping `file` to an output path,
  `fn f { readline a; attest a [[ -n $a ]]; /bin/cat < pread-in > "${p[$(g)]:?m}"; echo "$a" }`
  drew a false SB5100, though `g` reads the file. It now compiles and
  prints `hello` (pread.75).

The strict rule refused both programs anyway, so in pipe-fed code the bug
could change at most which diagnostic was reported. Under R2 it decides the
verdict there again. The census now follows DD#86's order (pread.66-69,
pread.75).

**The taint walk had the same bug.** While preparing journal 723, the AI
found that the taint walk gave every target of a redirected command the
stdin the command was given, whatever redirects came before it. A capture
or value call in a target after `< FILE` then relayed its callee's reads of
stdin as reads of the pipe's producer. Where that producer was shared, `g`'s
attest of the file was a false SB5100 (pread.77, and pread.79 for a value
call). Beside a direct read, it was a second SB5100 next to the right one
(pread.78). On `0cbd0dfd` the census made the same mistake, so the two
walks agreed, and both were wrong. The taint walk now gives each target the
stdin beneath the redirects before it, as the census does; a target before
the redirect still reads the pipe (pread.80, pread.81). A redirected stage
of an inner pipeline takes the same route through the taint walk
(pread.82).

**Choices the AI made, for DG's veto.**
- A bare `exec 0<` beneath a call's or a stage's redirect displaces only
  what that redirect names, which the redirect's restore puts back. So it
  is not SB4078 (pread.65, pread.74).
- SB4079 reports once per stage. It names every redirect beneath which the
  stage reads, with the call chain when it is more than one call deep
  (pread.52, pread.53, pread.62). Under the strict rule, one redirect drew
  one SB4078 for every stage that reached it.
- ~~Until `q-stage-capture-redirect-order` lands, a redirected stage's
  argument reads are taken both ways (the stage-arguments section above;
  pread.70, pread.71).~~ Retired when the order landed (journal 758).
- The messages:
  - SB4078 on a stage: "this redirect takes the place of the pipe into its
    pipeline stage — every pipeline stage after the first must read its
    pipe (DD#122), and nothing beneath this redirect can; drop the
    redirect, or read the file outside the pipeline".
  - On a bare `exec`, it names the stdin it takes the place of, and adds
    that "an `exec` keeps its redirect for the rest of the stage; put the
    redirect on the commands that need it instead".
  - SB4079 says that the stage "never reads its stdin", or "reads its
    stdin only through a redirect, at 2:27" ("through redirects, at A, B"),
    "so nothing reads the pipe into it". It advises dropping the
    redirect, or running the stage as a statement of its own.
- `<&0` counting as a read of the pipe was in the proposal DG accepted.

**Specs.** pread.1-7 and pread.10-15 pinned the strict reading and are
retired. pread.47-60 succeed them; pread.57, pread.58 and pread.60 redesign
pread.13's and pread.15's programs, because an external in each counted as
reading the pipe. pread.9, pread.16 and pread.17 are rewritten for the new
messages, outown.70 is retired and outown.25 restored. pread.61-82 are new.
Journal 723.
