#!/bin/bash
# bug-peel-family-classifiers: a classifier that matches a statement's or a
# capture producer's kind looks through `-`, `!` and a redirect with the one
# shared peel (`Statement::peel_wrappers`), or a wrapper bypasses its check,
# changes its diagnostic or reaches an ICE. The task's rows: B43 peel.1,
# B45 peel.2-4, B48 peel.5-9, B50 peel.10-11, B121 peel.12-19 and its
# Suppressed half peel.21-23, B27/B44 peel.24-26 and peel.37, B42
# peel.27-28, B46 peel.29, join peel.30, function locals peel.31, N1
# peel.32-33, N2 peel.34 (with control_flow.sh's fs.4), N3 peel.35-36, and
# SB4030's copy of the predicate traversal peel.38-41. peel.20, a redirected
# list tail, is retired: DD#74's tail rule ignores the tail's form, and the
# stub that breaks the rule reddened it with 74.30-32 (journal 720).
. common.sh
plan=40
setup peel
set +e

run_sash 'x=$(- len nosuch); echo "$x"'
[[ $rc != 0 && -z $out && $err == *SB5039* && $err == *'`len nosuch`'* ]]; chk peel.1

run_sash 'array a=(x y); str sep=,; x=$(- join a $sep); echo "$x"'
[[ $rc != 0 && -z $out && $err == *SB5074* && $err == *"fixed at compile time"* ]]; chk peel.2

run_sash 'x=$(- join); echo "$x"'
[[ $rc != 0 && -z $out && $err == *SB5040* && $err == *"got 0 argument(s)"* ]]; chk peel.3

run_sash 'array a=(x); x=$(- join a , extra); echo "$x"'
[[ $rc != 0 && -z $out && $err == *SB5040* && $err == *"got 3 argument(s)"* ]]; chk peel.4

run_sash 'map m=([a]=1); x=$(- keys m); echo "$x"'
[[ $rc != 0 && -z $out && $err == *SB5025* && $err == *"cannot be joined into a scalar"* ]]; chk peel.5

run_sash 'map m=([b]=2 [a]=1); for k in $(- keys m) { echo "$k" }'
[[ $rc = 0 && ( $out = $'a\nb' || $out = $'b\na' ) && -z $err ]]; chk peel.6

run_sash 'for a in $(- argv 1) { echo "[${a:!}]" }' 'p q' '' tail
[[ $rc = 0 && $out = $'[p q]\n[]\n[tail]' && -z $err ]]; chk peel.7

run_sash 'int n=0; for a in $(- argv) { _="${a:!}"; (( n += 1 )) }; echo "$n"' p q
[[ $rc = 0 && $out = 3 && -z $err ]]; chk peel.8

run_sash 'x=$(- argv 1); echo "${x:!}"' p q
[[ $rc != 0 && -z $out && $err == *SB5025* && $err == *'$(argv) is an array splat'* ]]; chk peel.9

run_sash "x=\$(- sub abc b '\\q'); echo \"\$x\""
[[ $rc != 0 && -z $out && $err == *SB4033* && $err == *'invalid escape `\q` in a sub replacement'* ]]; chk peel.10

run_sash 'x=$(echo "$(- gsub abc b "\q")"); echo "$x"'
[[ $rc != 0 && -z $out && $err == *SB4033* && $err == *'invalid escape `\q` in a gsub replacement'* ]]; chk peel.11

# A redirect cannot manufacture a function's missing returned status, even
# when its own setup would fail before the function ran.
run_sash 'fn f { echo x }; if f >predicate-out { echo yes } else { echo no }'
[[ $rc != 0 && -z $out && $err == *SB4037* && $err == *'function `f` is used as a predicate but does not `return` on every path'* && ! -e predicate-out ]]; chk peel.12

run_sash 'fn f { echo x }; if f >missing/predicate-out { echo yes } else { echo "e $?" }; echo after'
[[ $rc != 0 && -z $out && $err == *SB4037* && $err == *'function `f` is used as a predicate but does not `return` on every path'* ]]; chk peel.13

run_sash 'fn f { echo x }; f >missing/predicate-out || echo "h $?"; echo after'
[[ $rc != 0 && -z $out && $err == *SB4037* && $err == *'function `f` is used as a predicate but does not `return` on every path'* ]]; chk peel.14

run_sash 'fn f { echo x }; if ! f >negated-out { echo yes } else { echo no }'
[[ $rc != 0 && -z $out && $err == *SB4037* && $err == *'function `f` is used as a predicate but does not `return` on every path'* && ! -e negated-out ]]; chk peel.15

run_sash 'fn f { echo x }; if /bin/true && f >list-out { echo yes } else { echo no }'
[[ $rc != 0 && -z $out && $err == *SB4037* && $err == *'function `f` is used as a predicate but does not `return` on every path'* && ! -e list-out ]]; chk peel.16

run_sash 'fn f { echo x }; f >or-out || echo fallback'
[[ $rc != 0 && -z $out && $err == *SB4037* && $err == *'function `f` is used as a predicate but does not `return` on every path'* && ! -e or-out ]]; chk peel.17

run_sash 'fn f { echo x }; while f >loop-out { echo once; break }'
[[ $rc != 0 && -z $out && $err == *SB4037* && $err == *'function `f` is used as a predicate but does not `return` on every path'* && ! -e loop-out ]]; chk peel.18

run_sash 'fn f { echo payload; return 0 }
if f >status-out { echo yes }
if ! f >>status-out { echo wrong } else { echo no }
f >>status-out || echo wrong
if f >missing/status-out { echo wrong } else { echo "open:$?" }
/bin/cat status-out'
[[ $rc = 0 && $out = $'yes\nno\nopen:1\npayload\npayload\npayload' && -z $err && -z $rerr ]]; chk peel.19

# A discarded result is not the predicate's result: the existing void-discard
# refusal keeps its own code.
run_sash 'fn f { echo x }; if - f { echo yes }; echo after'
[[ $rc != 0 && -z $out && $err == *SB4076* && $err != *SB4037* ]]; chk peel.21

run_sash 'fn f { echo x }; if /bin/true && - f { echo yes }; echo after'
[[ $rc != 0 && -z $out && $err == *SB4076* && $err != *SB4037* ]]; chk peel.22

run_sash 'fn f { echo x }; if - f >discarded-out { echo yes }; echo after'
[[ $rc != 0 && -z $out && $err == *SB4076* && $err != *SB4037* && ! -e discarded-out ]]; chk peel.23

# Previously repaired siblings: the collection is read only through the
# builtin operand, including nested bodies and suppressed captures.
run_sash 'map m; m[a]=1; - keys m k; echo $(join k)'
[[ $rc = 0 && $out = a && -z $err ]]; chk peel.24

run_sash 'map m=([a]=1); if /bin/true { keys m k; echo "${k[0]}" }'
[[ $rc = 0 && $out = a && -z $err ]]; chk peel.25

run_sash 'map m=([a]=1); /bin/true && keys m k; echo "${k[0]}"'
[[ $rc = 0 && $out = a && -z $err ]]; chk peel.26

run_sash 'array a; a[0]=1; x=$(- len a); echo "$x"'
[[ $rc = 0 && $out = 1 && -z $err ]]; chk peel.27

run_sash 'array a=(1 2); echo "$(- len a)"'
[[ $rc = 0 && $out = 2 && -z $err ]]; chk peel.28

run_sash 'array a; a[0]=1; x=$(- len @a); echo "$x"'
[[ $rc != 0 && -z $out && $err == *SB5062* && $err == *'`len` resolves its operand as a variable name'* && $err == *"not a splat"* ]]; chk peel.29

run_sash 'array a=(x y); echo "$(- join a ",")"; echo "$(- join a "")"'
[[ $rc = 0 && $out = $'x,y\nxy' && -z $err ]]; chk peel.30

# A function's locals, its collection slot and `args` are operands like any
# other under `-`.
run_sash 'fn f {
    array owned=(x y)
    echo "$(- len owned) $(- len A) $(- len args) $(- join args ,)"
}
array input=(a b c)
f p q =input'
[[ $rc = 0 && $out = "2 3 2 p,q" && -z $err ]]; chk peel.31

# N1: a negated last stage still owns the capture's stdout, so a redirect
# that sends it elsewhere leaves the capture nothing to read (SB4075), as it
# does without `!`. The capture condition compiled and bound the empty string.
run_sash 'if x=$(/bin/echo a | ! /bin/cat >abandoned-out) { echo "y[${x:!}]" } else { echo "n[$?][${x:!}]" }
echo after'
[[ $rc != 0 && -z $out && ! -e abandoned-out \
   && $err == *':1:6: error [SB4075] this redirect sends the command'*'leaving the `$( … )` capture with nothing to read'* ]]; chk peel.32

# ...and a redirect that keeps stdout leaves the capture fed.
run_sash 'if x=$(/bin/echo a | ! /bin/cat 2>kept-err) { echo "y[${x:!}]" } else { echo "n[$?][${x:!}]" }
echo after'
[[ $rc = 0 && $out = $'n[1][a]\nafter' && -z $err && -z $rerr ]]; chk peel.33

# N2: a for-loop source names the command beneath `-` and a redirect, as it
# names a bare one; it said "a command substitution".
run_sash 'for v in $(- /bin/echo a 2>/dev/null) { echo "$v" }'
[[ $rc != 0 && -z $out \
   && $err == *':1:10: error [SB5009] `$(/bin/echo)` in a for-loop is a single scalar'* ]]; chk peel.34

# N3: an attest predicate names what a redirected capture runs, as it does
# for the bare capture (taint.sh's atpred.1 and atpred.7); it said "runs
# something other than one plain command".
run_sash 'fn f { echo b }
x=$(- arg 1)
attest x [[ $x == $(f 2>e) ]]
echo "$x"' b
[[ $rc != 0 && -z $out && $err == *:3:19:*SB5098* \
   && $err == *'`$(f …)` calls function `f`'* ]]; chk peel.35

SASH_CFLAGS=--no-taint run_sash 'x=$(- arg 1)
attest x [[ $x == $(/bin/echo b 2>e) ]]
echo "$x"' b
[[ $rc != 0 && -z $out && $err == *:2:19:*SB5098* \
   && $err == *'`$(/bin/echo …)` runs `/bin/echo`'* && $err != *SB5020* ]]; chk peel.36

# B27 without a wrapper: a global map read only by a `keys` in a function
# body is read, as at top level. Journal 645's `walk_stmt_tree` fixed it; it
# was SB5050, "`m` is assigned but never read".
run_sash 'map m=([k]=v); fn f { keys m x; echo "${x[0]}" }; f'
[[ $rc = 0 && $out = k && -z $err && -z $rerr ]]; chk peel.37

# SB4030's copy of the predicate traversal: B121's fix taught SB4037's to
# look beneath a redirect, and type_check kept its own, so a redirected
# `-> int` predicate compiled where its unredirected control is SB4030
# (functions.sh's 74.38, 74.40, 74.42-74.44). Both now share
# `for_each_introduced_predicate_call`. One spec per arm: an `if` condition,
# a `!` in a `while` condition, a statement's `&&` left operand, and an
# operand of a list inside a condition.
run_sash 'fn f -> int { return 7 }
if f >/dev/null { echo y }'
[[ $rc != 0 && -z $out \
   && $err == *':2:4: error [SB4030] int function `f` used in boolean context'* ]]; chk peel.38

run_sash 'fn f -> int { return 7 }
while ! f 2>/dev/null { break }
echo done'
[[ $rc != 0 && -z $out \
   && $err == *':2:9: error [SB4030] int function `f` used in boolean context'* ]]; chk peel.39

run_sash 'fn f -> int { return 7 }
f >/dev/null && echo y'
[[ $rc != 0 && -z $out \
   && $err == *':2:1: error [SB4030] int function `f` used in boolean context'* ]]; chk peel.40

run_sash 'fn f -> int { return 7 }
if /bin/true && f 2>/dev/null { echo y }'
[[ $rc != 0 && -z $out \
   && $err == *':2:17: error [SB4030] int function `f` used in boolean context'* ]]; chk peel.41

set -e
tally
