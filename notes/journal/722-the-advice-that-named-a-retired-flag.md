title: "The advice that named a retired flag"
date: 2026-12-16

# The advice that named a retired flag

On 2026-12-16 DG asked for a side quest: an outline, in nested lists, for a
10-15 minute demo introducing safebash to a technical audience, some of whom
know little or no bash. While verifying the outline's claims against the
tour, I reread the "No word splitting" slide. Its recorded output is SB5009's
message, which told the user to "split a value into an array with
`read -a arr`". SB5057 refuses that spelling ("`read` takes no flags"),
because DD#99 rule 1 retired the flags. The one suggestion the message made
for splitting a value was itself refused, and the demo would have shown it to
an audience.

The tour held a sibling slip. The word-frequency exercise's comment
(`docs/tour/tour.md:1525`) said `read line words`, and a bare-name source is
also SB5057 ("source must be a value (`$words`)"). It now says
`read $line words`.

The record had moved without the message. DD28's paragraph on the
"Replacements the diagnostic names" had already struck `read -a arr`, but it
substituted `read arr`, which reads stdin rather than splitting a value, and
the message itself was never changed. As I read it, that is the shape
[audit-diagnostic-suggested-spellings](../tasks/audit-diagnostic-suggested-spellings.md)
recorded for SB5030: the bug survived being written down.

## The fix

The advice now reads "split a value into an array with
`if matchall $VALUE '[^ ]+' ARRAY { … }` (or `read $VALUE ARRAY` on NUL
boundaries)". A bare `matchall` is SB4018, an unused result, so the advice
names the `if` form. `read $VALUE ARRAY` splits only on NUL, and the message
says so.

I made the whole message's placeholders uppercase (`for NAME in @ARRAY`,
`CMD | while readline NAME { … }`). As I measured it, that is the codebase's
pattern: 25 advice lines use uppercase placeholders against 5 lowercase, and
three of the 5 were this message. The read family's own advice says
`read ARRAY` and `read SRC ARRAY`, DD#99 writes `read [SOURCE] ARRAY`, and
the audit's outcome made the same change for the SB4030 hint because a
lowercase `$var` reads as the user's own variable. `$VALUE` keeps its `$`,
since a bare-name source is exactly the tour comment's mistake.

All four alternatives compile and run as concrete programs. My first probe of
the readline form failed its own attest, because I wrote `[[ $x == [ab] ]]`.
DD66 makes `==` strict exact equality in both forms, so the error was mine,
not the compiler's.

DD28 now matches the message. Rule 2 says to use `matchall` to split a value
on a pattern, `read` to split it on NUL (DD99), or `while readline` to
stream. That restores the `match` half of DG's ruling ("read to array and
match are the mechanisms for that"), which the rule's summary had dropped.
The replacements paragraph strikes `read arr` and `match` in place and lists
what the diagnostic now names.

## Specs

Two new specs in `spec/control_flow.sh` follow the audit's `gs.36`/`gs.37`
pairing: one asserts the message, the other runs what it recommends.

- `fs.16` asserts SB5009, the absence of `read -a`, and the exact new phrase.
- `fs.17` compiles and runs both spellings with real names. `matchall` splits
  "red green  blue" into three elements, dropping the doubled space; `read`
  keeps the value one element, doubled space and all.

On the pre-change binary, `fs.16` was the file's only failure. I then
reworded the placeholders. On the intermediate build, which still had the
lowercase advice, `fs.16` was again the only failure and `fs.17` passed.
`fs.17` passes before the change by design: it pins that the spelling
`fs.16` asserts still compiles, so the pair fails if the advice rots in
either direction. After the rebuild, both modes pass 179/179.

As I read it, nothing caught this because nothing could. `fs.4` and
`peel.34` assert only the message's prefix, and the tour checker compares
outcome classes (`expect err`, `got err`), not whether advice compiles.
[harness-diagnostic-advice-compiles](../tasks/harness-diagnostic-advice-compiles.md)
is the standing gate for the class. It is not built, and its approach still
awaits DG's call, so I recorded this instance there.

`mk -p 1 tour-doc` reports 75 snippets and 0 mismatched, and README.md
changes in exactly two lines: the recorded SB5009 text and the exercise
comment. status.md said the tour has 73 programs; it has 75.

## Stopping a gate

I first started the gate before adding `fs.17` and the placeholder change,
and stopped it once I had reread the audit's precedent. Stopping the shell
left both of the gate's process groups running: the outer `timeout` with
`mk` and `contrib/gate.sh`, and the inner `timeout` leading `spec/run.sh`.
Each `timeout` leads its own group, so I signalled the inner one, then the
outer, and confirmed both groups were gone. No rows had landed
(`MAX(rowid)` was still 8,369,567), and the EXIT traps had removed the
sweep's `mktemp` TSV and fixtures. A sweep left running would have
interleaved its rows with the next one's and broken the row-order
comparison the gate depends on. AGENTS.md's QEMU note already described
the hazard for `qemu-spec.py`; I added the ordinary `mk gate` case beside it.

## The gate

`NEW=4 FLIPS=0 RETIRED=0 mk -p 1 gate` passed at rows 8,369,568-8,384,117,
which record `f5ad4da9`, the commit the uncommitted fix sat on. The swept
binary's sha256 begins `4682cfb5`. It ran 14,550 checks, 7,430 native and
7,120 C, as the plan sums predicted; 14,528 passed and 22 C checks were
skipped. The four first-ever ids are `fs.16` and `fs.17` in both modes.
There were no failures, flips, retirements, plan disagreements or ghosts;
the comparison controls passed, the historical cross-check counts 230, and
the units pass 317/27/34. The sweep took 411 s.
