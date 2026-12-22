#!/bin/bash
# spec/taint_switch.sh — DD#82 taint bypass switches: --no-taint (full) and
# --no-taint-cst (front end off, SSA backstop on). Compile flags are
# injected via SASH_CFLAGS (common.sh).
set -eu
. common.sh
setup taint_switch
plan=82
echo "1..$plan" >&3

set +e

# sw.1 control: with both layers on, a tainted read is rejected (SB5020)
run_sash 'echo $(- getenv HOME)'
[[ $rc != 0 && -z $out && $err == *SB5020* ]]; chk sw.1

# ── --no-taint: full bypass (CST + SSA) ──
export SASH_CFLAGS=--no-taint
# sw.6 the switch disables TAINT only — a language rule ($@, SB5045) still fires
run_sash 'echo "$@"'
[[ $rc != 0 && -z $out && $err == *SB5045* ]]; chk sw.6
# sw.7 a clean program is unaffected by the switch
run_sash 'echo hello'
[[ $rc = 0 && $out = hello && -z $err ]]; chk sw.7
# sw.2 a tainted scalar compiles & runs (leaks) under full bypass
run_sash 'x=$(- arg 1); echo $x' hello
[[ $rc = 0 && $out = hello && -z $err ]]; chk sw.2
# sw.3 a tainted join compiles & runs under full bypass
run_sash 'argv 1 a; echo $(join a)' one two
[[ $rc = 0 && $out = "one two" && -z $err ]]; chk sw.3

# sw.12 the failing path of a *caught* attest-all, joined back with a later
# read of the subject, must still see a valid array
# (`bug-caught-attest-all-fail-path-undefined-handle`, SIGSEGV in
# `sash_table_len`). DD#121 rejects this source outright, so `--no-taint` is
# the only way it is still reachable — which is exactly why it is pinned here.
#
# The read must be a splat (`for v in @a`), not `len`/`join`: only the splat's
# `arrlen` lowering goes through `codegen::types::find_array_slot`, the
# name-keyed lookup that used to be able to select a version defined solely in
# the passing block.
#
# REPEATED ON PURPOSE. The defect was decided by `HashMap` iteration order at
# *compile* time, so one source produced two different binaries and a single
# compile missed it ~40% of the time. Six compiles take it under 1%. Re-running
# one binary proves nothing — each iteration must compile afresh.
_ok=1
for _ in 1 2 3 4 5 6; do
    run_sash 'argv 1 a
if attest v in a [[ $v == IMPOSSIBLE ]]; then echo p; else echo f; fi
for v in @a; do echo "$v"; done' one
    [[ $rc = 0 && $out = "f
one" && -z $err ]] || _ok=0
done
[[ $_ok = 1 ]]; chk sw.12
# sw.13 the passing path of the same form still retags and reads correctly —
# guards the fix (an alias, not a fresh copy) against breaking the clean case
run_sash 'argv 1 a
if attest v in a [[ -n $v ]]; then echo p; else echo f; fi
for v in @a; do echo "$v"; done' one two
[[ $rc = 0 && $out = "p
one
two" && -z $err ]]; chk sw.13

# sw.20-sw.23 the NO-ELSE caught attest. DD#121 R2 rejects it outright
# (SB5089: it falls through with the subject still tainted), so `--no-taint`
# is the only way `merge_attest_branches`'s no-else arm is reachable at all —
# it merges the then-branch against the untaken fall-through edge from the
# condition block. Found cold by the union coverage ranking, in code added
# two commits earlier; the arm compiles and runs correctly, it simply had no
# spec. Same reason sw.12/sw.13 live here.

# sw.20 scalar, attest passes: then-branch runs and the subject reads back
run_sash 'str x=$(- arg 1)
if attest x [[ -n $x ]]; then echo "then-taken"; fi
echo "got=$x"' val
[[ $rc = 0 && $out = "then-taken
got=val" && -z $err ]]; chk sw.20
# sw.21 scalar, attest fails: nothing catches it, so it falls through the
# merge and the subject still reads back
run_sash 'str x=$(- arg 1)
if attest x [[ -n $x ]]; then echo "then-taken"; fi
echo "got=$x"' ""
[[ $rc = 0 && $out = "got=" && -z $err ]]; chk sw.21
# sw.22 collection, attest-all passes: the splat read after the merge sees a
# valid array
run_sash 'argv 1 a
if attest v in a [[ -n $v ]]; then echo p; fi
for v in @a; do echo "$v"; done' one two
[[ $rc = 0 && $out = "p
one
two" && -z $err ]]; chk sw.22
# sw.23 collection, attest-all FAILS with no else — the shape that was a
# SIGSEGV in `sash_table_len` when a version defined solely in the passing
# block could be selected by the name-keyed `find_array_slot` lookup.
#
# REPEATED ON PURPOSE, for the reason sw.12 gives: that defect was decided by
# compile-time `HashMap` iteration order, so one source produced two different
# binaries and a single compile missed it ~40% of the time. Each iteration
# must compile afresh.
_ok=1
for _ in 1 2 3 4 5 6; do
    run_sash 'argv 1 a
if attest v in a [[ $v == IMPOSSIBLE ]]; then echo p; fi
for v in @a; do echo "$v"; done' one
    [[ $rc = 0 && $out = "one" && -z $err ]] || _ok=0
done
[[ $_ok = 1 ]]; chk sw.23
# sw.24-sw.25 `attest … && CMD`. DD#121 rejects it (SB5089: `&&` has no
# failure branch), so this is the only way `try_lower_attest_list`'s `And`
# arm runs — it synthesises `if attest V [[t]] { CMD }`, a no-else `If`, and
# so reaches the same merge arm as sw.20-sw.23 by a different route. Also
# found cold by the union ranking.

# sw.24 attest passes: the right side runs, and the subject reads back
run_sash 'str x=$(- arg 1)
attest x [[ -n $x ]] && echo "ok=$x"
echo "got=$x"' val
[[ $rc = 0 && $out = "ok=val
got=val" && -z $err ]]; chk sw.24
# sw.25 attest fails: `&&` short-circuits, the right side is skipped, and
# control falls through the merge
run_sash 'str x=$(- arg 1)
attest x [[ -n $x ]] && echo "ok=$x"
echo "got=$x"' ""
[[ $rc = 0 && $out = "got=" && -z $err ]]; chk sw.25

run_sash 'str s=$(- arg 1)
if attest s (( n = s * 2 )) { (( n += 3 )); echo "then:$n" }
echo "after:$n"' 7
[[ $rc = 0 && $out = $'then:17\nafter:17' && -z $err && -z $rerr ]]; chk ifcv.1

run_sash 'str s=$(- arg 1)
if attest s (( n = s * 2 )) { echo "then:$n" }
echo "after:$n"' bad
[[ $rc = 0 && $out = "after:0" && -z $err && -z $rerr ]]; chk ifcv.2

unset SASH_CFLAGS

# ── --no-taint-cst: front end off, SSA backstop remains ──
export SASH_CFLAGS=--no-taint-cst
# DD#127: the backstop derives taint from the actual kernel-read path,
# independently of the source classifier. Builtin writers are no exception.
run_sash 'echo hi | readline x
echo "$x"'
[[ $rc != 0 && -z $out && $err == *"taint backstop"* ]]; chk sw.26

run_sash 'write hi | read a
echo ${a[0]}'
[[ $rc != 0 && -z $out && $err == *"taint backstop"* && $err == *"tainted array a[...]"* ]]; chk sw.27

run_sash 'fn f { /bin/echo hi }
x=$(f)
echo "$x"'
[[ $rc != 0 && -z $out && $err == *"taint backstop"* ]]; chk sw.28

# sw.4 the SSA backstop still rejects an assigned tainted source
run_sash 'x=$(- getenv HOME); echo $x'
[[ $rc != 0 && -z $out ]]; chk sw.4
# sw.5 the SSA backstop catches a value propagated through echo
run_sash 'y=$(- getenv HOME); x=$(echo $y); echo $x'
[[ $rc != 0 && -z $out ]]; chk sw.5
# sw.8 the SSA backstop catches an operand propagated through a transform
# builtin ($(toupper …)) — cmd_subst_taint propagates operand taint (DD#82)
run_sash 'y=$(- getenv HOME); x=$(toupper $y); echo $x'
[[ $rc != 0 && -z $out ]]; chk sw.8
# sw.9 the SSA backstop rejects a pipeline laundered through a leading
# builtin (`echo ig | /bin/cat f | read x`). It could not: `clean_pipe` was
# hardcoded `true` for every lastpipe read, so the backstop was inert for
# this shape and the front-end pass was the only layer — and it missed it.
run_sash 'echo ig | /bin/cat /etc/hostname | readline x
echo "$x"'
[[ $rc != 0 && -z $out ]]; chk sw.9
# sw.10 the SSA backstop rejects a tainted ARRAY at a subscript read. This is
# one of several tainted-array origins the backstop classifies: the array
# literal is an `Assign` whose value carries the cmdsub's taint. (The bulk-fill
# origins DD#61 names — `read`/`argv`/split/map fills — were CST-only until
# 2026-09-30, when they were given real SSA versions; sw.14-sw.19 below.)
# Assert the message so this cannot pass on the scalar backstop.
run_sash 'array a=($(- getenv HOME))
echo ${a[0]}'
[[ $rc != 0 && -z $out && $err == *"tainted array a[...]"* ]]; chk sw.10
# sw.11 control: a CLEAN array subscript is not false-positived by the
# backstop with the CST pass off — the reject above is about taint, not about
# arrays being unclassifiable at SSA.
run_sash 'array a=(x y)
echo ${a[0]}'
[[ $rc = 0 && $out = x && -z $err ]]; chk sw.11
# sw.14-sw.19 the four bulk fills. Each fills a collection IN PLACE, so before
# 2026-09-30 none defined an SSA version and `taint_of_name` never saw the
# taint: the backstop was inert for every one. They now define a version after
# the autodeclare, so the fill's version strictly exceeds the (clean) empty
# declaration and a later `AttestRetag` strictly exceeds the fill.
# sw.14 ArgvFill
run_sash 'argv 1 a
for v in @a { /bin/echo $v }' one two
[[ $rc != 0 && -z $out ]]; chk sw.14
# sw.15 ReadArray
run_sash 'array g=()
read g
for v in @g { /bin/echo $v }'
[[ $rc != 0 && -z $out ]]; chk sw.15
# sw.16 SplitValue — the taint follows the SOURCE being split
run_sash 'array g=()
read $(- getenv HOME) g
for v in @g { /bin/echo $v }'
[[ $rc != 0 && -z $out ]]; chk sw.16
# sw.17 MapFromArray — the taint follows the source array
run_sash 'array a=()
argv 1 a
map m = @{a:-X}
/bin/echo ${m[k1]}' k1 v1
[[ $rc != 0 && -z $out ]]; chk sw.17
# sw.18 control: an attest clears a bulk fill. No separate attest-clears check
# is needed — `AttestRetag` defines a still-higher CLEAN version and
# `taint_of_name` takes the max.
run_sash 'argv 1 a
attest v in a [[ -n $v ]]
for v in @a { /bin/echo $v }' one two
[[ $rc = 0 && $out = "one
two" && -z $err ]]; chk sw.18
# sw.19 control: DD#60 — a length/count MEASURES a tainted collection rather
# than reading it, so it stays clean. The sink side knew this; the propagation
# side did not, and `n=$(len a)` on a tainted array wrongly tainted `n` the
# moment the fills above started carrying taint.
run_sash 'array a
argv a
n=$(len a)
echo "n=$n"' x y
[[ $rc = 0 && $out == n=* && -z $err ]]; chk sw.19

# ── SSA taint backstop: the read positions the four-arm match never saw ────
# Moved here from taint.sh 2026-09-30. These ran under a normal compile and
# reached the backstop only because the front-end taint pass did not descend
# into a `$( … )` body — the vehicle every negative below used. That gap is
# closed (bug-taint-escape-in-cmdsub-body), so under a normal compile validate
# now rejects them FIRST, with a located SB code, and the backstop message
# never appears. Testing the backstop therefore requires turning the front end
# off explicitly, which is what `--no-taint-cst` is for. That flag alone
# suffices: DD#139 then retired the capture body, and bkstp.20-bkstp.28 write
# the body specs' statements at top level, as bkstp.13-bkstp.19 always did.
#
# The front-end behaviour these used to assert incidentally was covered by
# `cbt.*` in taint.sh; DD#139 left it to `cbt.11` and `capwalk.1`.
# `check_inst_uses` enumerated 4 of 19 `SsaInst` variants and ended in
# `_ => {}`, so `SsaInst::Test` and `SsaInst::RedirectPush` were never checked
# at all — both are listed in `classify_inst_def`, the write side, which has
# been exhaustive since it was written. The front-end pass did not descend
# into a `$( )` body (notes/tasks/bug-taint-escape-in-cmdsub-body.md), which is
# what made the gap reachable. Enumeration now lives in
# `SsaInst::taint_reads`, total over the enum with no wildcard.

# bkstp.20 NEGATIVE — a tainted REDIRECT TARGET. Inside a `$( )` body
#          (bkstp.1) this compiled, and the binary wrote a file named by the
#          environment. :? proves nonempty (DD#119), not trusted: only the
#          backstop refuses it.
run_sash 'str h=$(- getenv TARGET)
echo pwned > ${h:?target}'
[[ $rc != 0 && -z $out && $err == *"taint backstop"* \
   && $err == *'used as a redirect target'* ]]; chk bkstp.20

# bkstp.21 NEGATIVE — a tainted TEST OPERAND. Inside a `$( )` body (bkstp.2)
#          this compiled, and the binary branched on external input.
run_sash 'str h=$(- getenv TARGET)
if [[ -n $h ]] { echo yes }'
[[ $rc != 0 && -z $out && $err == *"taint backstop"* \
   && $err == *'used as a test operand'* ]]; chk bkstp.21

# bkstp.3 POSITIVE — an `attest` predicate reads its tainted subject by
#         design, and the caught forms reach SSA as a bare `SsaInst::Test`,
#         structurally identical to a user-written `[[ ]]`. Without
#         `TestOrigin` marking it, making `Test` a sink rejects every
#         caught-attest program — it took out 24.13 and bfb.1-6 in one sweep.
run_sash 'str v=$(- arg 1)
if attest v [[ $v =~ ^[0-9]+$ ]] { /bin/echo "ok $v" } else { v=none }' 42
[[ $rc = 0 && $out = "ok 42" && -z $rerr ]]; chk bkstp.3

# bkstp.4 POSITIVE — an attested value is still usable as a redirect target.
#         A `Redirect`'s target is an unlowered `ir::Expr`, never an
#         `SsaValue`, so the check resolves by bare NAME via `taint_of_name`;
#         an over-broad name match would reject this.
run_sash 'str v=$(- arg 1)
attest v [[ $v =~ ^[a-z/]+$ ]]
/bin/echo pwned > ${v:?no}
/bin/echo done' /dev/null
[[ $rc = 0 && $out = "done" && -z $rerr ]]; chk bkstp.4
# bkstp.22-bkstp.28 build a tainted array and read it. As bkstp.5-bkstp.12
#         (less bkstp.8) they were built inside a `$( )` body. The vehicle
#         used to be `@{a:-$t}` -- a tainted scalar spliced through a splat
#         default. That spelling is SB4070 since 2026-09-30 (a disposition
#         default is a literal), so the tainted element is now spliced
#         directly and the splat carries a literal `z`.
# bkstp.22 NEGATIVE -- an unvouched tainted element reaches `echo`.
run_sash 'array a=( )
str t=$(- getenv T)
array b=( $t @{a:-z} )
echo $b[0]'
[[ $rc != 0 && -z $out && $err == *"taint backstop"* \
   && $err == *'tainted array b[...]'* ]]; chk bkstp.22

# bkstp.23 POSITIVE — a CLEAN splat default still derives clean. Guards the
#          fix against the lazy over-approximation of tainting every splat
#          that carries any word at all.
run_sash 'array a=( )
array b=( @{a:-ok} )
echo $b[0]'
[[ $rc = 0 && $out = "ok" && -z $rerr ]]; chk bkstp.23
# bkstp.24 NEGATIVE -- DD#91 scopes `!` to its own subject's read. `@{a:!-z}`
#          forces the ARRAY read, not the unrelated `$t` beside it, so the
#          element's taint still counts.
run_sash 'array a=( )
str t=$(- getenv T)
array b=( $t @{a:!-z} )
echo $b[0]'
[[ $rc != 0 && -z $out && $err == *"taint backstop"* \
   && $err == *'tainted array b[...]'* ]]; chk bkstp.24

# bkstp.8 POSITIVE — `@{a:-}` has `has_word` false and its `word` field is a
#         placeholder the program never wrote. Examining it would reject
#         valid programs for a value that does not exist.
run_sash 'array a=( x )
array b=( @{a:-} )
/bin/echo $b[0]'
[[ $rc = 0 && $out = "x" && -z $rerr ]]; chk bkstp.8

# bkstp.25 POSITIVE — DD#91 `${t:!~}`. `elide_taint` reads the flag and answers
#          Clean, so the array derives clean and the later read is allowed.
#          The pair below differs by exactly one character.
run_sash 'str t=$(- getenv HOME)
array a=( ${t:!~} )
echo $a[0]'
[[ $rc = 0 && $out = "$HOME" && -z $rerr ]]; chk bkstp.25

# bkstp.26 NEGATIVE — the same elide WITHOUT the `!`. `:~` says what to do
#          when the value is absent; it overrides no taint guard, so the array is
#          tainted and reading it is caught.
run_sash 'str t=$(- getenv HOME)
array a=( ${t:~} )
echo $a[0]'
[[ $rc != 0 && -z $out && $err == *"taint backstop"* \
   && $err == *'tainted array a[...]'* ]]; chk bkstp.26
# bkstp.27 NEGATIVE -- taint carried across a second splat. `c`'s own word is
#          the clean literal `z`, so `splat_taint` can only reach the right
#          answer via `b` itself, which is the one read this spec isolates.
run_sash 'array a=( )
str t=$(- getenv HOME)
array b=( $t @{a:-z} )
array c=( @{b:-z} )
echo $c[0]'
[[ $rc != 0 && -z $out && $err == *"taint backstop"* \
   && $err == *'tainted array c[...]'* ]]; chk bkstp.27
# bkstp.28 POSITIVE -- `@{b:!-z}` is an attest-all for the splat's own read, so
#          `c` derives clean and keeps `b`'s elements. The counterpart to
#          bkstp.24: there `!` did NOT cover an unrelated word, here it DOES
#          cover the subject it names.
run_sash 'array a=( )
str t=$(- getenv HOME)
array b=( $t @{a:-z} )
array c=( @{b:!-z} )
echo $c[0]'
[[ $rc = 0 && $out = "$HOME" && -z $rerr ]]; chk bkstp.28

# bkstp.13-bkstp.18 cover the forced read through a MAP construction (DD#99
#         `map m = @{a:DISP}`). `SsaInst::MapFromArray` originally had no field
#         for the `!`, because its `mode` collapses `:~` and `:!` into one
#         value -- they share the ODD-COUNT behaviour, which is orthogonal to
#         the taint override. So the override was dropped at lowering and the
#         backstop disagreed with the front end, which DD#91 forbids: the
#         program compiled past `validate` and then died at the *use* with an
#         internal message naming an SSA version and carrying no SB code.
#         These need no `$( )` vehicle -- `--no-taint-cst` already leaves the
#         backstop as the only judge.
# bkstp.13 POSITIVE -- `@{a:!~}` forces the read, so the map derives clean and its
#          VALUE is readable.
run_sash 'str t=$(- getenv HOME)
array a=( k $t )
map m = @{a:!~}
/bin/echo ${m[k]}'
[[ $rc = 0 && $out = "$HOME" && -z $rerr ]]; chk bkstp.13
# bkstp.14 NEGATIVE -- the same construction one character apart. `:~` says
#          what to do with an odd trailing element; it overrides no taint guard.
run_sash 'str t=$(- getenv HOME)
array a=( k $t )
map m = @{a:~}
/bin/echo ${m[k]}'
[[ $rc != 0 && -z $out && $err == *"taint backstop"* ]]; chk bkstp.14
# bkstp.15 POSITIVE -- the KEY side of the same map. A map taints as one unit,
#          but keys and values reach the use site by different routes
#          (`SsaValue::TableKey` vs a subscript), so both are pinned.
run_sash 'str t=$(- getenv HOME)
array a=( $t v )
map m = @{a:!~}
for k in $(keys m) { /bin/echo $k }'
[[ $rc = 0 && $out = "$HOME" && -z $rerr ]]; chk bkstp.15
# bkstp.16 NEGATIVE -- the key route without the override.
run_sash 'str t=$(- getenv HOME)
array a=( $t v )
map m = @{a:~}
for k in $(keys m) { /bin/echo $k }'
[[ $rc != 0 && -z $out && $err == *"taint backstop"* ]]; chk bkstp.16

# Snapshot input uses the reaching version, not a later attested map.
run_sash 'str t=$(- getenv HOME)
array a=( $t v )
map m = @{a:~}
keys m ks
attest k v in m [[ -n $k && -n $v ]]
/bin/echo "${ks[0]}"'
[[ $rc != 0 && -z $out && $err == *"taint backstop"* &&
   $err == *"a keys source"* ]]; chk bkstp.19

# bkstp.17 POSITIVE -- mode 0 (`:-KEY`). The override is carried in its own field
#          rather than a third `mode`, so it must hold for every disposition,
#          not just the `:~` that shares mode 2 with it.
run_sash 'str t=$(- getenv HOME)
array a=( k $t )
map m = @{a:!-z}
/bin/echo ${m[k]}'
[[ $rc = 0 && $out = "$HOME" && -z $rerr ]]; chk bkstp.17
# bkstp.18 POSITIVE -- mode 1 (`:?MSG`), the other half of that argument. The
#          count is even, so the abort path is not taken and the map is built.
run_sash 'str t=$(- getenv HOME)
array a=( k $t )
map m = @{a:!?e}
/bin/echo ${m[k]}'
[[ $rc = 0 && $out = "$HOME" && -z $rerr ]]; chk bkstp.18

# bkstp.29-bkstp.33 a slurped file path (`$(<PATH)`) is a use of whatever
#         names it. The front end refuses a tainted one (taint.sh 60.73-60.77),
#         but the SSA instruction never offered its path to the backstop, so
#         with the front-end check off each negative compiled clean and opened
#         the file the environment named (journal 726).
# bkstp.29 NEGATIVE -- the whole path
run_sash 'str t=$(- getenv HOME)
y=$(<$t)
echo "${y:!}"'
[[ $rc != 0 && -z $out && $err == *"taint backstop"* &&
   $err == *'used as a slurped file path'* ]]; chk bkstp.29
# bkstp.30 NEGATIVE -- part of the path
run_sash 'str t=$(- getenv HOME)
y=$(<$t/x)
echo "${y:!}"'
[[ $rc != 0 && -z $out && $err == *"taint backstop"* &&
   $err == *'used as a slurped file path'* ]]; chk bkstp.30
# bkstp.31 NEGATIVE -- quoted and braced, in a declaration
run_sash 'str t=$(- getenv HOME)
str y=$(<"${t}")
echo "${y:!}"'
[[ $rc != 0 && -z $out && $err == *"taint backstop"* &&
   $err == *'used as a slurped file path'* ]]; chk bkstp.31
# bkstp.32 NEGATIVE -- the capture inside a larger string
run_sash 'str t=$(- getenv HOME)
y="pre$(<$t)"
echo "${y:!}"'
[[ $rc != 0 && -z $out && $err == *"taint backstop"* &&
   $err == *'used as a slurped file path'* ]]; chk bkstp.32
# bkstp.33 POSITIVE -- the forced read takes the path through
printf hello > bkstp33.txt
run_sash 'str t=$(- arg 1)
y=$(<${t:!})
echo "${y:!}"' bkstp33.txt
[[ $rc = 0 && $out = hello && -z $err && -z $rerr ]]; chk bkstp.33
unset SASH_CFLAGS

# DD#127/W4: child definitions belong to that process, not its parent or
# siblings. Since 2026-12-14 the front end refuses each child's own fill in its
# body, whatever process runs it (DD#127), so W4 is observable only to the SSA
# backstop: each program is refused at its fill, then compiled and run with
# the backstop alone. procflow.7-14 are the backstop's negatives.
# (procflow.15-20 replaced procflow.1-6, which ran with both gates enabled.)
w4_child() {
    local source=$1 expected=$2 refused=0
    run_sash "$source" dirty
    [[ $rc != 0 && -z $out && $err == *'2:11: error [SB5067] `fill` leaves the '* ]] &&
        refused=1
    SASH_CFLAGS=--no-taint-cst run_sash "$source" dirty
    [[ $refused = 1 && $rc = 0 && $out = "$expected" && -z $err && -z $rerr ]]
}

w4_child 'str x=clean
fn fill { x=$(/bin/echo dirty) }
- echo hi | fill
echo "$x"' clean; chk procflow.15

w4_child 'array a=(clean)
fn fill { argv 1 a }
fill &
- wait
echo "${a[0]}"' clean; chk procflow.16

w4_child 'array a=(clean)
fn fill { argv 1 a }
fill | /bin/cat
echo "${a[0]}"' clean; chk procflow.17

w4_child 'array a=(clean)
fn fill { argv 1 a }
fn show { echo "${a[0]}" }
fill &
show &
- wait
- wait
echo "${a[0]}"' $'clean\nclean'; chk procflow.18

w4_child 'array a=(clean)
fn fill { argv 1 a }
fn middle { fill &; - wait; echo "${a[0]}" }
middle &
- wait
echo "${a[0]}"' $'clean\nclean'; chk procflow.19

w4_child 'array a=(clean)
fn fill { argv 1 a; echo ready }
fn show {
    readline line
    attest line [[ $line == ready ]]
    echo "${a[0]}"
}
fill | show
echo "${a[0]}"' $'clean\nclean'; chk procflow.20

# Exercise the independent backstop, not the validator's existing barrier.
export SASH_CFLAGS=--no-taint-cst
run_sash 'array a=()
fn clean { a=(safe) }
argv 1 a
clean &
- wait
echo "${a[0]}"' dirty
[[ $rc != 0 && -z $out && $err == *"tainted array a[...]"* && $err == *"SSA taint backstop"* ]]; chk procflow.7

run_sash 'array a=()
fn clean { attest item in a [[ -n $item ]] }
argv 1 a
clean &
- wait
echo "${a[0]}"' dirty
[[ $rc != 0 && -z $out && $err == *"tainted array a[...]"* && $err == *"SSA taint backstop"* ]]; chk procflow.8

run_sash 'array a=()
fn show { echo "${a[0]}" }
argv 1 a
show &
- wait' dirty
[[ $rc != 0 && -z $out && $err == *"tainted array a[...]"* && $err == *"SSA taint backstop"* ]]; chk procflow.9

run_sash 'fn read_child {
    str value=clean
    if /bin/true { value=$(/bin/echo dirty) }
    echo "$value"
}
fn middle { read_child &; - wait }
middle &
- wait'
[[ $rc != 0 && -z $out && $err == *"tainted variable value_"* && $err == *"SSA taint backstop"* ]]; chk procflow.10

# A function producer is a child; the final named reader is still the parent.
run_sash 'fn producer { echo data }
producer | read a
echo "${a[0]}"'
[[ $rc != 0 && -z $out && $err == *"tainted array a[...]"* && $err == *"SSA taint backstop"* ]]; chk procflow.11

# Lifting a command stage's argument creates a child too, not just fn stages.
run_sash 'array a=()
argv 1 a
fn f { a=(safe); echo ready; }
/bin/echo $(f) | /bin/cat
echo "${a[0]}"' dirty
[[ $rc != 0 && -z $out && $err == *"tainted array a[...]"* && $err == *"SSA taint backstop"* ]]; chk procflow.12

run_sash 'array a=()
fn clean { a=(safe) }
fn show { echo "${a[0]}" }
argv 1 a
clean &
show &
- wait
- wait' dirty
[[ $rc != 0 && -z $out && $err == *"tainted array a[...]"* && $err == *"SSA taint backstop"* ]]; chk procflow.13

# Lowering a definition must not make its never-executed assignment current;
# the only call comes after the read.
run_sash 'str x=$(/bin/echo dirty)
fn clean { x=safe }
echo "$x"
clean'
[[ $rc != 0 && -z $out && $err == *"tainted variable x_"* && $err == *"SSA taint backstop"* ]]; chk procflow.14
unset SASH_CFLAGS

# DD#128's binding continuity must also hold with the source taint gate off.
# DD#139 retired adjssa.10 (an anonymous capture body inheriting a failed
# attest's permission; adjssa.6 pins the function form) and adjssa.16 (a
# capture body's reset of the enclosing function's locals).
export SASH_CFLAGS=--no-taint-cst
run_sash 'x=$(- arg 1)
x=safe
echo "$x"' dirty
[[ $rc != 0 && $err == *'tainted variable x_'* && $err == *'SSA taint backstop'* ]]; chk adjssa.1

run_sash 'x=$(- arg 1)
x=${x:!}
echo "$x"' dirty
[[ $rc != 0 && $err == *'tainted variable x_'* && $err == *'SSA taint backstop'* ]]; chk adjssa.2

run_sash 'argv 1 a
a=(safe)
echo "${a[0]}"' dirty
[[ $rc != 0 && $err == *'tainted array a[...]'* && $err == *'SSA taint backstop'* ]]; chk adjssa.3

run_sash 'argv 1 a
unset a
echo "${a[0]:-missing}"' dirty
[[ $rc != 0 && $err == *'tainted array a[...]'* && $err == *'SSA taint backstop'* ]]; chk adjssa.4

# Discharging the predecessor cannot bless newly acquired bytes.
run_sash 'x=$(- arg 1)
attest x [[ $x == allowed ]] || x=$(- arg 2)
echo "$x"' dirty other
[[ $rc != 0 && $err == *'tainted variable x_'* && $err == *'SSA taint backstop'* ]]; chk adjssa.5

run_sash 'str x
fn reset { x=safe }
x=$(- arg 1)
attest x [[ $x == allowed ]] || reset
echo "$x"' dirty
[[ $rc != 0 && $err == *'tainted variable x_'* && $err == *'SSA taint backstop'* ]]; chk adjssa.6

run_sash 'fn reset { unset A }
argv 1 a
reset =a
echo "${a[0]:-missing}"' dirty
[[ $rc != 0 && $err == *'tainted array a[...]'* && $err == *'SSA taint backstop'* ]]; chk adjssa.7

run_sash 'fn buffered { echo safe }
x=$(- arg 1)
x=$(buffered)
echo "$x"' dirty
[[ $rc != 0 && $err == *'tainted variable x_'* && $err == *'SSA taint backstop'* ]]; chk adjssa.8

run_sash 'x=$(- arg 1)
for x in safe { echo "$x" }' dirty
[[ $rc != 0 && $err == *'tainted variable x_'* && $err == *'SSA taint backstop'* ]]; chk adjssa.9

# Later attests must not clean an earlier collection read or derived value.
run_sash 'argv 1 a
echo "${a[0]}"
attest item in a [[ -n $item ]]' dirty
[[ $rc != 0 && $err == *'tainted array a[...]'* && $err == *'SSA taint backstop'* ]]; chk adjssa.11

run_sash 'argv 1 a
array b=(@a)
attest item in a [[ -n $item ]]
echo "${b[0]}"' dirty
[[ $rc != 0 && $err == *'tainted array b[...]'* && $err == *'SSA taint backstop'* ]]; chk adjssa.12

run_sash 'argv 1 a
for v in @a { echo "$v" }
attest item in a [[ -n $item ]]' dirty
[[ $rc != 0 && $err == *'tainted variable v_'* && $err == *'SSA taint backstop'* ]]; chk adjssa.13

run_sash 'argv 1 a
map m = @{a:~}
attest item in a [[ -n $item ]]
echo "${m[key]}"' key dirty
[[ $rc != 0 && $err == *'tainted array m[...]'* && $err == *'SSA taint backstop'* ]]; chk adjssa.14

run_sash 'x=$(- arg 1)
attest x [[ $x == allowed ]] || x=$(- arg 2)
y=$x
echo "$y"' dirty other
[[ $rc != 0 && $err == *'tainted variable y_'* && $err == *'SSA taint backstop'* ]]; chk adjssa.15
unset SASH_CFLAGS

set -e
tally
