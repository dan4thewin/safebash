title: "bug: reading the inherited stdin through an explicit open (`< /dev/stdin`) evades SB5100"
status: done
outcome: not-a-bug
priority: P2
kind: bug
component: [sash]
depends: []
gates:
  - "DG rules how an input open that may name the inherited stdin counts for output ownership (the FLAG below)"
  - "ds3-ds6 below draw the ruled verdicts in both backends, pinned by fresh-id specs with a before-control and a reversion stub"
  - "DD127 records the ruling beside its explicit-input-open rule"

## Re-closed as not a bug, 2026-12-16 (journal 723)

DG revisited his ruling, which was committed but not yet pushed, by
setting out the principle it is to serve: "I want to avoid treating
/dev/stdin as special - we mustn't treat the script author as hostile,
rather we want to protect against accidents and mistakes; if they type
/dev/stdin, we should take that as intentional". He accepted the AI's
proposal R2 ("yes to R2"), and DD#122 rule 8 now reads:
- A read beneath a redirect of fd 0 reads what the redirect names,
  `/dev/stdin` included, as a new source. DD#127's explicit-open rule is
  unchanged. Such a read does not read the pipe.
- A stage after the first whose only reads are beneath such redirects is
  SB4079, like one that never reads.
- SB4078 keeps a redirect of fd 0 attached to the stage itself, and a
  bare `exec`'s redirect of fd 0 or a `close 0` where fd 0 is the pipe.

So the finding's premise no longer holds. A read through `/dev/stdin` is
meant as a new source, and a second judgment of the producer's output
through it is intended. DD#122's 2026-12-16 addendum accepts that double
judgment (pread.64). Hence `not-a-bug`.

What changed in the record below, measured on journal 723's tree:
- ds1 and ds3-ds6 are SB4079, not SB4078. Each refused stage reads its
  stdin only through a redirect. ds1 is refused at 3:7 (base: SB4078 at
  2:27).
- pread.47-50 pin ds3-ds6 at fresh ids, replacing pread.1-4. All four are
  red on the strict base `8d28339a`, which drew SB4078. A native
  reversion stub that counts such a read as reading the pipe turns them
  and eleven other specs red.
- ds0, ds7 and ds8 are unchanged.
- DD#127's stdin paragraph and census bullet strike the 2026-12-15 text
  and record R2.
- The slurp residual closed as decided, with its option 4.

The gates hold under the new ruling.

## Resolution (journal 721)

The gates:
1. DG ruled on 2026-12-15, choosing none of the four options below: "so
   /dev/stdin is not guaranteed to be that device at runtime (consider
   broken/adversarial enviroment). if we ascribe no special significance to
   the source of the redirect in consume, then nothing proves that raw is
   being read. I think we should require that the pipe is read; any
   redirect that displaces the pipe read seems like it's an error". Asked
   how strictly to read
   "displaces", he answered: "use the strict interpretation, file a backlog
   task to explore non-fd-0 redirects as pertains to this".
   [Journal 721](../journal/721-every-stage-reads-its-pipe.md) implements it
   as DD#122 rule 8. Every pipeline stage after the first must read its pipe.
   An fd-0 redirect or `close 0` anywhere that pipe-fed code runs is SB4078,
   whatever its source, `<&0` included. A later stage that never reads its
   stdin is SB4079. A redirect on a reader that a pipe-reading loop binds is
   SB4077 (rule 5). The new-source rule itself is unchanged in both passes,
   so they cannot come to disagree about one read, as the census-only change
   below would have made them.
2. pread.1-4 pin ds3-ds6 as SB4078 in both backends, with fresh ids. On
   base `0cbd0dfd` all four compile and print `hello hello`, which is the
   before-control. A reversion stub that suppresses every SB4078 turns
   exactly 21 specs red: pread.1-17, p518.30, rdr.58, 14.73 and outown.70.
3. DD127's stdin paragraph and its census bullet record the ruling
   (DD127:883 and DD127:917-922). The census bullet strikes the text that
   awaited it.

Two residuals have their own tasks. A slurp, `$(</dev/stdin)`, still reads
the inherited stdin as a new source. It is pre-existing on base and filed as
`bug-stdin-alias-slurp-evades-output-ownership`. The non-fd-0 redirects that
DG asked to explore are in `q-non-fd0-redirects-in-pipe-fed-code`.

## Finding (journal 718)

DD#127 treats an explicit input open (`< FILE`) as a new read source, still
tainted. `output_taint::redirect_reads_new_input` implements that for both
the taint walk and the acquisition-site census. When FILE names the
inherited stdin (`/dev/stdin`, `/dev/fd/0`), the read is in fact the piped
producer's output. Neither pass can see that. The read's attest is judged as
the reader's own acquisition, and the read is not counted as one of the
producer's sites.

Every program below starts with `fn raw { /bin/echo hello }`. "Prechange" is
the binary at `33e3fac1`, and "current" is journal 718's.

| probe | rest of the program | prechange | current |
|---|---|---|---|
| ds0 | `fn consume { readline l; attest l [[ $l == hello ]]; echo "$l" }`, `raw \| consume`, `str z=$(raw)`, `echo "${z:!}"` | SB5100 3:7 | SB5100 3:7 |
| ds1 | ds0 with `readline l < /dev/stdin` | prints `hello hello` | prints `hello hello` |
| ds3 | ds1, then `attest z [[ -n $z ]]` and `echo "$z"` instead of `:!` | SB5100 5:1 | prints `hello hello` |
| ds4 | ds3 reading `< /dev/fd/0` | SB5100 5:1 | prints `hello hello` |
| ds5 | ds3 with `consume` capturing `str v=$(/bin/cat < /dev/stdin)` | SB5100 5:1 | prints `hello hello` |
| ds6 | `fn c1 { readline l < /dev/stdin; attest l [[ $l == hello ]]; echo "$l" }`, `fn c2 { readline m < /dev/stdin; attest m [[ -n $m ]]; echo "$m" }`, `raw \| c1`, `raw \| c2` | prints `hello hello` | prints `hello hello` |
| ds7 | ds6 without the two redirects | SB5100 4:7, 5:7 | SB5100 4:7, 5:7 |

ds8, ds3 with a direct `readline l`, refuses at 3:7 and 5:1.

ds6 is pre-existing. Two differing attests judge one producer's output,
which is the case DG described SB5100 as solving (DD#127, 2026-12-14).
ds3-ds5 are new with journal 718 and regress against main. Before it,
`raw`'s two calls made it shared, so the outside `attest z` was refused.
The acquisition-site census follows the new-source rule and counts only
`$(raw)`. Prechange's refusal was a side effect of counting calls. It
accepted the in-body `attest l` as the reader's own, as the current binary
still does.

No taint is lost. Every read stays tainted and is attested adjacently. What
is lost is SB5100's guarantee that a shared producer's output has one
judgment. ds2, `raw | readline l < /dev/stdin`, is already SB4022, since a
pipeline's final reader takes no redirect. No spec redirects from a stdin
alias, and sash-convert emits none.

## Why journal 718 left it

The new-source rule is deliberate. DD#127's stdin paragraph says "an
explicit stdin open introduces a new read source, still tainted, while
descriptor dups retain inherited-input obligations. This is source
ownership, not a physical descriptor-alias or isolation proof." The taint
walk (`validate::taint_redirected`) and the census (`Feed::redirected` in
output_taint.rs) both apply it through
`output_taint::redirect_reads_new_input`. Changing it needs DG's ruling.

A census-only change would restore prechange's single SB5100 at ds3's 5:1.
The two passes would then disagree about one read, though: `l` would count
as one of `raw`'s sites and still be judged as the reader's own acquisition.
The AI rejected that.

## Repair question

FLAG for DG: The options I see each apply to both passes:
1. Count conservatively. Any explicit input open in a body fed a producer's
   output may name the inherited stdin. It counts as a site for whatever
   feeds that stdin, and it carries those origins beside its own. This is
   sound for any target, including a symlink or `< $p`. It also refuses a
   plausible consumer that reads a header file and its stdin and attests
   the stdin line, when the producer has no other site. Neither prechange
   nor the current binary refuses that shape.
2. Resolve literal aliases. A read from `/dev/stdin`, `/dev/fd/0`,
   `/proc/self/fd/0` or `/proc/thread-self/fd/0` reads the inherited stdin,
   not a new source, so ds3 and ds6 refuse like their direct twins ds8 and
   ds7. A symlink, a relative path or a dynamic target still evades it.
3. Refuse literal aliases outright, with a diagnostic that says to read
   stdin directly. Neither pass changes, because the refused spelling never
   reaches them. The residual is option 2's, and a new SB code is needed.
4. Accept it as a documented limitation in DD#127. An attest still guards
   every read; only the single-judgment property can be evaded, through an
   alias. ds3-ds5 stay accepted.

My recommendation is option 3, with DD#127 recording option 4's residual for
non-literal targets. In sash, `< /dev/stdin` reopens the input a direct read
already reads (from its start, when that input is a regular file). Its only
analysis effect is to move ownership. Refusing it with advice follows sash's
habit of one canonical spelling, as SB5018 does for bare `$HOME`. It also
leaves DD#127's deliberate source-ownership rule intact. If DG prefers to
keep the spelling, option 2 gives the same coverage by modelling it instead.

DG deferred the splat-check bug until after the merge to main, and the AI
has handled unrelated pre-existing bugs found along the way the same way.
ds3-ds5 are different: journal 718's change caused them, and they regress
against main, so DG may want this one repaired first.
