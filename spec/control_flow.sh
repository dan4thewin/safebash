#!/bin/bash
# spec/control_flow.sh — while / dispatch / for runtime behavior.
# Covers transform/control_flow.rs SSA lowering paths and the
# matching Cranelift codegen for loops, [[ ]] dispatch, and for-in.
set -eu
. common.sh
setup control_flow
plan=193
echo "1..$plan" >&3

set +e

# --- while loops ---

# cf.w1 while with arithmetic condition
run_sash 'int i=0; while (( i < 3 )); do echo $i; (( i++ )); done'
[[ $rc = 0 && $out = $'0\n1\n2' && -z $err ]]; chk cf.w1

# cf.w2 while with command condition
run_sash 'int i=3; while [[ "$i" != 0 ]]; do echo $i; (( i-- )); done'
[[ $rc = 0 && $out = $'3\n2\n1' && -z $err ]]; chk cf.w2

# cf.w3 while body modifies variable read by condition
run_sash 'int n=5; int sum=0; while (( n > 0 )); do (( sum += n )); (( n-- )); done; echo $sum'
[[ $rc = 0 && $out = "15" && -z $err ]]; chk cf.w3

# cf.w4 while reads multiple bindings
run_sash 'int i=0; int j=10; while (( i < j )); do (( i++ )); (( j-- )); done; echo "$i $j"'
[[ $rc = 0 && $out = "5 5" && -z $err ]]; chk cf.w4

# cf.w5 while-true with explicit break is not allowed in sash; use until
# This tests the loop terminator wiring.
run_sash 'int i=0; while (( i < 1 )); do echo once; (( i++ )); done'
[[ $rc = 0 && $out = "once" && -z $err ]]; chk cf.w5

# cf.w6 nested while loops
run_sash 'int i=0; while (( i < 2 )); do int j=0; while (( j < 2 )); do echo "$i $j"; (( j++ )); done; (( i++ )); done'
[[ $rc = 0 && $out = $'0 0\n0 1\n1 0\n1 1' && -z $err ]]; chk cf.w6

# cf.w7 while with no iterations (condition false on entry)
run_sash 'int i=10; while (( i < 0 )); do echo never; (( i-- )); done; echo done'
[[ $rc = 0 && $out = "done" && -z $err ]]; chk cf.w7

# --- dispatch statements ([[ ]] dispatch form, DD#66 — replaces case) ---

# cf.c1 dispatch with single matching arm
run_sash 'x=hello; [[ $x == hello { echo greeted } ]]'
[[ $rc = 0 && $out = "greeted" && -z $err ]]; chk cf.c1

# cf.c2 dispatch with default arm (||)
run_sash 'x=foo; [[ $x == bar { echo bar } || { echo other } ]]'
[[ $rc = 0 && $out = "other" && -z $err ]]; chk cf.c2

# cf.c3 dispatch with multiple arms, first matches
run_sash 'x=one; [[ $x == one { echo 1 } two { echo 2 } three { echo 3 } ]]'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk cf.c3

# cf.c4 dispatch with multiple arms, middle matches
run_sash 'x=two; [[ $x == one { echo 1 } two { echo 2 } three { echo 3 } ]]'
[[ $rc = 0 && $out = "2" && -z $err ]]; chk cf.c4

# cf.c5 regex dispatch with alternation ^(a|b|c)$ (=~ replaces the a|b|c arm)
run_sash 'x=b; [[ $x =~ ^(a|b|c)$ { echo abc } || { echo other } ]]'
[[ $rc = 0 && $out = "abc" && -z $err ]]; chk cf.c5

# cf.c5b regex alternation with a NON-matching subject falls through to ||
run_sash 'x=q; [[ $x =~ ^(a|b|c)$ { echo abc } || { echo other } ]]'
[[ $rc = 0 && $out = "other" && -z $err ]]; chk cf.c5b

# cf.c6 regex prefix dispatch (the glob `h*` becomes the regex `^h`)
run_sash 'x=hello; [[ $x =~ ^h { echo h-prefix } || { echo other } ]]'
[[ $rc = 0 && $out = "h-prefix" && -z $err ]]; chk cf.c6

# cf.c7 regex `.` IS a single-char wildcard (unlike the *-only glob it
#       replaces): `^.b$` matches `ab`.
run_sash 'x=ab; [[ $x =~ ^.b$ { echo wildcard } || { echo star-only } ]]'
[[ $rc = 0 && $out = "wildcard" && -z $err ]]; chk cf.c7

# cf.c8 regex `[0-9]` IS a real character class (unlike the literal `[...]`
#       of the *-only glob it replaces): `^[0-9]$` matches `5`.
run_sash 'x=5; [[ $x =~ ^[0-9]$ { echo charclass } || { echo star-only } ]]'
[[ $rc = 0 && $out = "charclass" && -z $err ]]; chk cf.c8

# cf.c9 dispatch with no matching arm and no default is a no-op
run_sash 'x=z; [[ $x == a { echo a } b { echo b } ]]; echo done'
[[ $rc = 0 && $out = "done" && -z $err ]]; chk cf.c9

# cf.c10 dispatch arm body spanning multiple statements
run_sash 'x=a; [[ $x == a { echo one; echo two } || { echo other } ]]'
[[ $rc = 0 && $out = $'one\ntwo' && -z $err ]]; chk cf.c10

# cf.c11 dispatch with a quoted (interpolated) subject
run_sash 'x=hello; [[ "$x" == hello { echo hi } ]]'
[[ $rc = 0 && $out = "hi" && -z $err ]]; chk cf.c11

# cf.c12 dispatch with an empty arm body
run_sash 'x=skip; [[ $x == skip { } || { echo nope } ]]; echo done'
[[ $rc = 0 && $out = "done" && -z $err ]]; chk cf.c12

# cf.c13 the removed `case` keyword is a compile error (DD#66)
run_sash 'x=a; case $x in a) echo a ;; esac'
[[ $rc != 0 && -z $out && -n $err ]]; chk cf.c13

# cf.c14 `case` reject fires regardless of the fall-through terminators used
#        (`;&`/`;;&` are gone with case — DD#66)
run_sash 'case x in a) echo a ;& b) echo b ;;& *) echo c ;; esac'
[[ $rc != 0 && -z $out && -n $err ]]; chk cf.c14

# --- for loops ---

# cf.f1 for with literal word list
run_sash 'for x in a b c; do echo $x; done'
[[ $rc = 0 && $out = $'a\nb\nc' && -z $err ]]; chk cf.f1

# cf.f2 for with single-item list
run_sash 'for x in solo; do echo $x; done'
[[ $rc = 0 && $out = "solo" && -z $err ]]; chk cf.f2

# cf.f3 for over array expansion (sash-native bare splat — DD#41)
run_sash 'array a=(one two three); for x in @a; do echo $x; done'
[[ $rc = 0 && $out = $'one\ntwo\nthree' && -z $err ]]; chk cf.f3

# cf.f4 for over the user-arg slice via $(argv 1) (was top-level "$@", which ICEd)
run_sash 'for x in $(argv 1); do attest x [[ $x =~ . ]]; echo "$x"; done' alpha beta gamma
[[ $rc = 0 && $out = $'alpha\nbeta\ngamma' && -z $err ]]; chk cf.f4

# cf.f5 an accumulating loop is written with the ARITHMETIC header, whose
#       variable is a genuine int. This used to be `for x in 10 20 30` with
#       `(( sum += x ))`, which only worked because a word-list loop variable
#       had no type at all; a word list binds words, so that is now SB4030
#       (DD#86, spec 86.56). The arithmetic header is the form that means a
#       counting loop.
run_sash 'int sum=0; for (( i = 10; i < 40; i += 10 )); do (( sum += i )); done; echo $sum'
[[ $rc = 0 && $out = "60" && -z $err ]]; chk cf.f5

# cf.f6 nested for loops
run_sash 'for i in 1 2; do for j in a b; do echo "$i$j"; done; done'
[[ $rc = 0 && $out = $'1a\n1b\n2a\n2b' && -z $err ]]; chk cf.f6

# cf.f7 for over an empty user-arg slice runs zero iterations
run_sash 'for x in $(argv 1); do attest x [[ -n $x ]]; echo never; done; echo done'
[[ $rc = 0 && $out = "done" && -z $err ]]; chk cf.f7

# cf.f8 C-style for in arithmetic context
run_sash 'for (( i=0; i < 3; i++ )); do echo $i; done'
[[ $rc = 0 && $out = $'0\n1\n2' && -z $err ]]; chk cf.f8

# cf.f9 C-style for with multiple init/update
run_sash 'for (( i=0, j=10; i < 3; i++, j-- )); do echo "$i $j"; done'
[[ $rc = 0 && $out = $'0 10\n1 9\n2 8' && -z $err ]]; chk cf.f9

# cf.f10 for-loop variable persists after loop ends (sash semantics)
run_sash 'for x in a b c; do :; done; echo $x'
[[ $rc = 0 && $out = "c" && -z $err ]]; chk cf.f10

# --- DD#134: a collection loop binds its collection's element type ---

# 134.1 iterating an int array binds ints: the header binds each element as
#       `v=${a[K]}` does, so the binder is usable in arithmetic as it stands.
run_sash 'int array a=(1 2 3)
int s=0
for v in @a { (( s += v )) }
echo $s'
[[ $rc = 0 && $out = "6" && -z $err && -z $rerr ]]; chk 134.1

# 134.2 an int map's values bind ints too.
run_sash 'int map m=([x]=4 [y]=5)
int s=0
for v in @m { (( s += v )) }
echo $s'
[[ $rc = 0 && $out = "9" && -z $err && -z $rerr ]]; chk 134.2

# 134.3 a collection slot takes its element type from the function's single
#       inferred signature (DD#100): here `@A` is an int array.
run_sash 'fn add_up { int s=0; for v in @A { (( s += v )) }; echo $s }
int array a=(1 2 3)
add_up =a'
[[ $rc = 0 && $out = "6" && -z $err && -z $rerr ]]; chk 134.3

# 134.4 ...including a forwarded slot, typed by the outer call.
run_sash 'fn add_up { int s=0; for v in @A { (( s += v )) }; echo $s }
fn relay { add_up =A }
int array a=(1 2 3)
relay =a'
[[ $rc = 0 && $out = "6" && -z $err && -z $rerr ]]; chk 134.4

# 134.5 a vouched header `@{a:!}` over an int array binds ints as well.
run_sash 'int array a=(5 6)
int s=0
for v in @{a:!} { (( s += v )) }
echo $s'
[[ $rc = 0 && $out = "11" && -z $err && -z $rerr ]]; chk 134.5

# 134.6 the loop visits present cells only: a hole left by `unset` before the
#       loop is skipped, through the int binder's raw cell read.
run_sash 'int array a=(1 2 3 4)
unset a[2]
int s=0
for v in @a { (( s += v )) }
echo "$s $(len a)"'
[[ $rc = 0 && $out = "7 3" && -z $err && -z $rerr ]]; chk 134.6

# 134.7 an int binder renders its cell exactly, negative and largest values
#       included.
run_sash 'int array a=(-2 0 9223372036854775807)
for v in @a { echo "$v" }'
[[ $rc = 0 && $out = $'-2\n0\n9223372036854775807' && -z $err && -z $rerr ]]; chk 134.7

# 134.8 the binder keeps its type after the loop (a variable does not change
#       type, DD#86), so the last element is still an int.
run_sash 'int array a=(3 4)
for v in @a { : }
echo $(( v * 2 ))'
[[ $rc = 0 && $out = "8" && -z $err && -z $rerr ]]; chk 134.8

# 134.9 over an empty int collection the binder keeps an int's meaningful
#       zero.
run_sash 'int array a=()
for v in @a { echo never }
echo "after=$v"'
[[ $rc = 0 && $out = "after=0" && -z $err && -z $rerr ]]; chk 134.9

# 134.10 an int binder has an int's restrictions: a substring is SB4030, as it
#        is for any int variable.
run_sash 'int array a=(31 42)
for v in @a { echo ${v:0:1} }'
[[ $rc != 0 && -z $out && $err == *'2:20: error [SB4030] substring of int variable `v`'* ]]; chk 134.10

# 134.11 an existing `str` binder cannot take an int collection's elements,
#        just as `v=${a[K]}` could not; a header cannot convert, so the repair
#        iterates a fresh variable and converts in the body. The other
#        direction is 86.40.
run_sash 'str v=start
int array a=(1 2)
for v in @a { echo "$v" }
echo "$v"'
[[ $rc != 0 && -z $out && $err == *'3:10: error [SB4030] cannot bind int elements of `a` to string loop variable `v` — a collection loop binds each element as `v=${a[K]}` does'* && $err == *'iterate with a fresh variable `VAR` and convert it in the body: `v="$VAR"`'* ]]; chk 134.11

# 134.12 a slot is typed by the function's signature, so a string collection
#        passed as `@A` cannot bind an existing `int` loop variable either.
run_sash 'fn first_num { int v=0; for v in @A { : }; echo $v }
array b=(x)
first_num =b'
[[ $rc != 0 && -z $out && $err == *'1:34: error [SB4030] cannot bind string elements of `A` to int loop variable `v` — a collection loop binds each element as `v=${A[K]}` does'* && $err == *'`v=$(( ${VAR:-0} ))`'* ]]; chk 134.12

# 134.13 DD#134 rule 4: `@args` still binds strings (arguments are words), so
#        arithmetic on its binder still needs a disposition.
run_sash 'fn add_args { int s=0; for v in @args { (( s += v )) }; echo $s }
add_args 1 2'
[[ $rc != 0 && -z $out && $err == *'error [SB4030] bare string `v` in arithmetic'* ]]; chk 134.13

# 134.14 ...and so does `$(keys m)`, even over an int map: its keys are
#        strings.
run_sash 'int map m=([1]=5)
int s=0
for k in $(keys m) { (( s += k )) }
echo $s'
[[ $rc != 0 && -z $out && $err == *'3:22: error [SB4030] bare string `k` in arithmetic'* ]]; chk 134.14

# --- inside-function positionals stay clean (DD#46) ---

# cf.f11 the args joined into a string via `$(join args)` (was `"$@"`,
# dropped by DD#75/DD#81 — `$@` looks scalar but splats).
run_sash 'fn greet { echo $(join args); }; greet alpha beta gamma'
[[ $rc = 0 && $out = "alpha beta gamma" && -z $err ]]; chk cf.f11

# cf.f12 for over @args iterates the function's own args (was `$@`)
run_sash 'fn each { for x in @args; do echo "$x"; done }; each a b c'
[[ $rc = 0 && $out = $'a\nb\nc' && -z $err ]]; chk cf.f12

# cf.f13 $# inside a function is the caller's arg count
run_sash 'fn n { array _=(@args); echo "$#"; }; n a b'
[[ $rc = 0 && $out = "2" && -z $err ]]; chk cf.f13

# cf.f14 $1 inside a function is the caller's first arg
run_sash 'fn one { echo "$1"; }; one alpha'
[[ $rc = 0 && $out = "alpha" && -z $err ]]; chk cf.f14

# --- DD#46 top-level positional rejection (directed to DD#60 builtins) ---

# cf.dd46.1 top-level $@ rejected (SB5045; directs to $(argv 1))
run_sash 'echo "$@"'
[[ $rc != 0 && -z $out && -n $err ]]; chk cf.dd46.1

# cf.dd46.2 top-level $1 rejected (use $(arg 1))
run_sash 'echo "$1"'
[[ $rc != 0 && -z $out && -n $err ]]; chk cf.dd46.2

# cf.dd46.3 top-level $* rejected (SB5045; directs to $(argv 1))
run_sash 'echo "$*"'
[[ $rc != 0 && -z $out && -n $err ]]; chk cf.dd46.3

# cf.dd46.4 top-level $# rejected (use $(argc))
run_sash 'echo "$#"'
[[ $rc != 0 && -z $out && -n $err ]]; chk cf.dd46.4

# cf.dd46.5 top-level $0 rejected (use $(arg 0))
run_sash 'echo "$0"'
[[ $rc != 0 && -z $out && -n $err ]]; chk cf.dd46.5

# cf.dd46.6 top-level for-in over "$@" rejected (was an ICE — bug closure)
run_sash 'for x in "$@"; do echo "$x"; done'
[[ $rc != 0 && -z $out && -n $err ]]; chk cf.dd46.6

# --- if/elif chains (covers flatten_elif) ---

# cf.i1 if/elif/else chain — first arm matches
run_sash 'int x=1; if (( x == 1 )); then echo one; elif (( x == 2 )); then echo two; else echo other; fi'
[[ $rc = 0 && $out = "one" && -z $err ]]; chk cf.i1

# cf.i2 if/elif/else chain — middle arm matches
run_sash 'int x=2; if (( x == 1 )); then echo one; elif (( x == 2 )); then echo two; else echo other; fi'
[[ $rc = 0 && $out = "two" && -z $err ]]; chk cf.i2

# cf.i3 if/elif/else chain — else arm runs
run_sash 'int x=99; if (( x == 1 )); then echo one; elif (( x == 2 )); then echo two; else echo other; fi'
[[ $rc = 0 && $out = "other" && -z $err ]]; chk cf.i3

# ── `until` — the classic `until COND; do …; done` form ──────────────
# spec/brace.sh 57-63 covers the DD#96 brace form (`until (( … )) { … }`)
# only. The `do … done` spelling reaches the same lowering by a different
# parser path, and nothing exercised it outside the deleted Rust suite.
# cf.u1 until counts down — the body runs while the condition is false
run_sash 'int x=3
until (( x <= 0 )); do
    echo "$x"
    x=$(( x - 1 ))
done
echo done'
[[ $rc = 0 && $out = "3
2
1
done" && -z $err ]]; chk cf.u1

# cf.u2 a condition already true at entry runs the body zero times —
# `until` is the negation of `while`, not a do-while.
run_sash 'int x=0
until (( x <= 0 )); do
    echo body
    x=$(( x - 1 ))
done
echo after'
[[ $rc = 0 && $out = "after" && -z $err ]]; chk cf.u2

# cf.u3 `if` nested in `while`, guarded by a chain of `||`-joined [[ ]].
# Separate tests, not one test with `||` inside it — SB4053 rejects that.
run_sash 'int i=0
while (( i < 6 )); do
    if [[ "$i" == "0" ]] || [[ "$i" == "2" ]] || [[ "$i" == "4" ]]; then
        echo "even $i"
    fi
    (( i = i + 1 ))
done'
[[ $rc = 0 && $out = "even 0
even 2
even 4" && -z $err ]]; chk cf.u3

# --- `until` with a condition that does not finish in the header ----
# cf.u1/u2 only ever used `(( ))`, where the condition is evaluated and
# branched on in the SAME block. `until` was desugared by appending a
# NegateTestResult sigil to the loop *header*, which is only the right
# block for that shape. A user-function condition is inlined into fresh
# blocks, so the header ended in a `Goto` into the callee and the negate
# ran on the PREVIOUS iteration's value, which the callee then overwrote:
# `until f` silently behaved exactly like `while f`.

# cf.u4 a predicate that succeeds ends an `until` loop before it starts.
run_sash 'fn p { return 0 }
int n=0
until p; do
    (( n = n + 1 ))
    if (( n > 2 )); then break; fi
done
echo "n=$n"'
[[ $rc = 0 && $out = "n=0" && -z $err ]]; chk cf.u4

# cf.u5 ...and one that fails keeps it running. Together with cf.u4 this
# pins both rows: swapping them is exactly the old inverted behaviour.
run_sash 'fn p { return 1 }
int n=0
until p; do
    (( n = n + 1 ))
    if (( n > 2 )); then break; fi
done
echo "n=$n"'
[[ $rc = 0 && $out = "n=3" && -z $err ]]; chk cf.u5

# cf.u6 the same bug by a second route: a piped `until` reaches lowering
# through lower_pipe_while_read, which never applied the header patch at
# all, so the negation was not merely misplaced but absent. A successful
# read must end the loop immediately.
run_sash '/bin/printf "a\nb\n" | until readline v; do
    attest v [[ -n $v ]]
    echo "got-$v"
done
echo done'
[[ $rc = 0 && $out = "done" && -z $err ]]; chk cf.u6

# cf.u7 the external-command condition, which was always correct — a
# regression shield for the forms the fix moved the sigil away from.
run_sash 'int k=0
until /bin/true; do
    (( k = k + 1 ))
    if (( k > 5 )); then break; fi
done
int j=0
until /bin/false; do
    (( j = j + 1 ))
    if (( j > 2 )); then break; fi
done
echo "$k $j"'
[[ $rc = 0 && $out = "0 3" && -z $err ]]; chk cf.u7

# --- nested @-splat loops (DD#100/DD#69) ----------------------------
# Every array-for loop used to share ONE synthesized index variable, so an
# inner splat loop destroyed the outer loop's index and the outer loop ran
# exactly once. Each loop now gets its own index, keyed on its header block.

# cf.n1 two different arrays: the outer loop must run to completion
run_sash 'array b=(1 2 3); array c=(p q); for x in @b; do for y in @c; do echo "$x$y"; done; done'
[[ $rc = 0 && $out = $'1p\n1q\n2p\n2q\n3p\n3q' && -z $err ]]; chk cf.n1

# cf.n2 the same array nested inside itself
run_sash 'array b=(1 2 3); for x in @b; do for y in @b; do echo "$x$y"; done; done'
[[ $rc = 0 && $out = $'11\n12\n13\n21\n22\n23\n31\n32\n33' && -z $err ]]; chk cf.n2

# cf.n3 three deep
run_sash 'array b=(1 2); array c=(p q); array e=(X Y); for x in @b; do for y in @c; do for z in @e; do echo "$x$y$z"; done; done; done'
[[ $rc = 0 && $out = $'1pX\n1pY\n1qX\n1qY\n2pX\n2pY\n2qX\n2qY' && -z $err ]]; chk cf.n3

# cf.n4 nested map splat
run_sash 'map m=([k]=1 [j]=2); map n=([p]=x [q]=y); for a in @m; do for b in @n; do echo "$a$b"; done; done'
[[ $rc = 0 && $out = $'1x\n1y\n2x\n2y' && -z $err ]]; chk cf.n4

# cf.n5 nested argv splat (a separate lowering, same shared-index defect)
run_sash 'fn f { for x in @args; do for y in @args; do echo "$x$y"; done; done; }; f a b'
[[ $rc = 0 && $out = $'aa\nab\nba\nbb' && -z $err ]]; chk cf.n5

# cf.n6 a counter and both loop variables survive the nest
run_sash 'array b=(1 2 3); array c=(p q); int n=0; for x in @b; do for y in @c; do (( n += 1 )); done; done; echo "$n $x $y"'
[[ $rc = 0 && $out = "6 3 q" && -z $err ]]; chk cf.n6

# cf.n7 outer splat, inner literal list (the literal form was always correct)
run_sash 'array b=(1 2); for x in @b; do for y in a b; do echo "$x$y"; done; done'
[[ $rc = 0 && $out = $'1a\n1b\n2a\n2b' && -z $err ]]; chk cf.n7

# --- break / continue inside @-splat loops --------------------------
# lower_for_array/lower_for_argv_slice never pushed state.loop_stack, so
# handle_break_stmt's `depth > 0` guard silently dropped both. The index
# increment now lives in a latch block that `continue` targets.

# cf.n8 break leaves an array-splat loop
run_sash 'array b=(1 2 3); for x in @b; do echo "$x"; break; done'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk cf.n8

# cf.n9 continue skips the rest of the body without hanging
run_sash 'array b=(1 2 3); for x in @b; do if [[ $x == 2 ]]; then continue; fi; echo "$x"; done'
[[ $rc = 0 && $out = $'1\n3' && -z $err ]]; chk cf.n9

# cf.n10 break in the inner loop leaves only the inner loop
run_sash 'array b=(1 2 3); array c=(p q); for x in @b; do for y in @c; do echo "$x$y"; break; done; done'
[[ $rc = 0 && $out = $'1p\n2p\n3p' && -z $err ]]; chk cf.n10

# cf.n11 break 2 leaves both loops
run_sash 'array b=(1 2 3); array c=(p q); for x in @b; do for y in @c; do echo "$x$y"; break 2; done; done'
[[ $rc = 0 && $out = "1p" && -z $err ]]; chk cf.n11

# cf.n12 break in an argv splat loop
run_sash 'fn f { for x in @args; do echo "$x"; break; done; }; f a b c'
[[ $rc = 0 && $out = "a" && -z $err ]]; chk cf.n12

# cf.n13 a value assigned before the break escapes the loop
run_sash 'array b=(1 2 3); int n=0; for x in @b; do (( n += 1 )); if [[ $x == 2 ]]; then break; fi; done; echo "$n"'
[[ $rc = 0 && $out = "2" && -z $err ]]; chk cf.n13

# --- SB5080: reserved names as a for variable (DD#100 Part B) -------
# DD#86 exempts a for variable from the shadowing gate ("a for variable is
# not a declaration"), and SB5052 only gates *writes*, so a loop variable
# could take a reserved name. Inside a function that gave one name two live
# meanings: $A read the loop variable, len A / ${A[0]} read the slot.

# cf.n14 a collection-slot letter cannot be a for variable
run_sash 'fn f { for A in @B; do echo "$A"; done; }; array a=(p q); array b=(x y); f =a =b'
[[ $rc != 0 && -z $out && $err == *SB5080* ]]; chk cf.n14

# cf.n15 nor can the immutable args array
run_sash 'fn f { for args in @A; do echo "$args"; done; }; array a=(1 2); f =a'
[[ $rc != 0 && -z $out && $err == *SB5080* ]]; chk cf.n15

# cf.n16 a lowercase name that merely looks like a slot is fine
run_sash 'array b=(1 2); for e in @b; do echo "$e"; done'
[[ $rc = 0 && $out = $'1\n2' && -z $err ]]; chk cf.n16

# The same two names as an `attest` binder (journal 705), which SB5080 did
# not gate: inside a function `$A` read the binder while `len A` read the slot.

# cf.n24 a slot letter as an attest-all binder (this printed 3, the slot's
# length)
run_sash 'fn f { array a=(x); attest A in a [[ $A == x ]]; echo "$(len A)"; }
array b=(1 2 3)
f =b'
[[ $rc != 0 && -z $out && $err == *SB5080* \
   && $err == *'`A` is a reserved collection-slot name (DD#100)'* ]]; chk cf.n24

# cf.n25 …a map attest-all's value binder
run_sash 'fn f { map m=([a]=1); attest k A in m [[ -n $k && -n $A ]]; echo "$(len A)"; }
array b=(1 2 3)
f =b'
[[ $rc != 0 && -z $out && $err == *SB5080* \
   && $err == *'`A` is a reserved collection-slot name'* ]]; chk cf.n25

# cf.n26 …and a caught attest's binder
run_sash 'fn f {
  array a=(x)
  if attest A in a [[ $A == x ]]; then echo "$(len A)"; else exit 1; fi
}
array b=(1 2 3)
f =b'
[[ $rc != 0 && -z $out && $err == *SB5080* \
   && $err == *'`A` is a reserved collection-slot name'* ]]; chk cf.n26

# cf.n27 `args` as a binder gave the immutable argument array a second
# meaning: `$args` read the binder, `${args[0]}` the array
run_sash 'fn f { array a=(p); attest args in a [[ $args == p ]]; echo "${args[0]:-none}"; }
f'
[[ $rc != 0 && -z $out && $err == *SB5080* \
   && $err == *'`args` is the reserved function-argument array (DD#92)'* ]]; chk cf.n27

# cf.n28 …at top level too, where the name is reserved all the same
run_sash 'array a=(x)
attest args in a [[ $args == x ]]
echo ok'
[[ $rc != 0 && -z $out && $err == *SB5080* \
   && $err == *'`args` is the reserved function-argument array'* ]]; chk cf.n28

# --- SB5081: break/continue with no enclosing loop ------------------
# An empty loop_stack made both a silent no-op that compiled and did nothing.

# cf.n17 break at top level
run_sash 'echo hi; break'
[[ $rc != 0 && -z $out && $err == *SB5081* ]]; chk cf.n17

# cf.n18 a function body starts a fresh loop context
run_sash 'fn f { break; }; f'
[[ $rc != 0 && -z $out && $err == *SB5081* ]]; chk cf.n18

# cf.n19-cf.n20 (journal 542): a loop outside a capture does not enclose a
# `break`/`continue` inside it. Both used to branch out of the open capture and
# lose all later output (B60); SB5081 then refused them at the `break`, because
# a `$( )` body was a function body (DD#86). DD#139 refuses both shapes first,
# at the capture: it holds one producer, not a statement list. The ids stay as
# B60 leak guards. A `break` now reaches a capture only inside a function, whose
# body starts a fresh loop context (cf.n18); cf.n29 is the hoisted repair.

# cf.n19 break in a capture inside a for
run_sash 'for x in a b { str s=$(echo $x; break); echo "[$s]" }
echo end'
[[ $rc != 0 && -z $out && $err != *SB5081* \
   && $err == *':1:22: error [SB5113] a capture holds one producer, not a statement list'* ]]; chk cf.n19

# cf.n20 continue in a capture inside a while
run_sash 'int n=0
while (( n < 3 )) { n+=1; str s=$(echo y$n; continue); echo "[$s]" }
echo end'
[[ $rc != 0 && -z $out && $err != *SB5081* \
   && $err == *':2:33: error [SB5113] a capture holds one producer, not a statement list'* ]]; chk cf.n20

# cf.n29 control: a loop wholly inside a captured function still encloses its
# break. (DD#139 retired cf.n21, which wrote the loop in the capture itself.)
run_sash 'fn first_pair { for y in 1 2 { echo $1$y; break } }
for x in a b { str s=$(first_pair $x); echo "[$s]" }
echo end'
[[ $rc = 0 && $out = $'[a1]\n[b1]\nend' && -z $err ]]; chk cf.n29

# cf.n22-cf.n23 (journal 542): a `while`/`until` condition belongs to its own
# loop, as SB5081 already judged, so a `break` there leaves that loop. It used
# to leave the enclosing `for` instead (B101).

# cf.n22 while
run_sash 'for i in 1 2 {
  while break {
    echo "in $i"
  }
  echo "after while $i"
}
echo done'
[[ $rc = 0 && $out = $'after while 1\nafter while 2\ndone' && -z $err ]]; chk cf.n22

# cf.n23 until
run_sash 'for i in 1 2 {
  until break {
    echo "in $i"
  }
  echo "after until $i"
}
echo done'
[[ $rc = 0 && $out = $'after until 1\nafter until 2\ndone' && -z $err ]]; chk cf.n23

# --- SB5097: the loop COUNT on break/continue ------------------------
# SB5081 rejects a `break`/`continue` that would be a silent no-op for want of
# an enclosing loop. The optional count reached the same no-op by a second
# route and nothing stopped it: the transform guarded on `n > 0 && depth > 0`,
# so `continue 0` fell straight through and did nothing, where bash fails the
# builtin ("loop count out of range") and abandons the loop. Two neighbouring
# spellings were worse than a no-op — `continue $k` crashed the compiler in
# `literal_name_of`, and `continue abc` became `continue 1` via `unwrap_or(1)`.
#
# `continue N` was not specified at all before this block (only `break 2` was),
# which is how all of it survived in twin copies of the same handler.

# cf.lc1 `continue 2` in nested `while` — byte-identical to bash
run_sash 'int i=0
while (( i < 3 )) {
  i=$(( i + 1 )); int j=0
  while (( j < 3 )) { j=$(( j + 1 )); if (( j == 2 )) { continue 2 }; echo "i=$i j=$j" }
}'
[[ $rc = 0 && $out = $'i=1 j=1\ni=2 j=1\ni=3 j=1' && -z $err ]]; chk cf.lc1

# cf.lc2 `break 2` in nested `while`
run_sash 'int i=0
while (( i < 3 )) {
  i=$(( i + 1 )); int j=0
  while (( j < 3 )) { j=$(( j + 1 )); if (( j == 2 )) { break 2 }; echo "i=$i j=$j" }
}
echo done'
[[ $rc = 0 && $out = $'i=1 j=1\ndone' && -z $err ]]; chk cf.lc2

# cf.lc3 `continue 2` in nested `for` — `for` pushes its loop context before
#        its single lowering pass, unlike `while`
run_sash 'for a in 1 2 3 {
  for b in x y z { if [[ $b == y ]] { continue 2 }; echo "$a$b" }
}'
[[ $rc = 0 && $out = $'1x\n2x\n3x' && -z $err ]]; chk cf.lc3

# cf.lc4 a count deeper than the nesting CLAMPS to the outermost loop, as bash
#        does — this is not an error
run_sash 'int i=0
while (( i < 3 )) { i=$(( i + 1 )); if (( i == 2 )) { continue 9 }; echo $i }'
[[ $rc = 0 && $out = $'1\n3' && -z $err ]]; chk cf.lc4

# cf.lc5 a bare `continue` inside a `while`. `lower_while` lowers the body
#        twice and pushes the loop context only after pass 1, so this reaches
#        the handler once with an empty stack; emitting nothing there is
#        correct, because pass 1's instructions are discarded.
run_sash 'int i=0
while (( i < 3 )) { i=$(( i + 1 )); if (( i == 2 )) { continue }; echo $i }'
[[ $rc = 0 && $out = $'1\n3' && -z $err ]]; chk cf.lc5

# cf.lc6 `continue 0` is the silent no-op SB5081 exists to prevent
run_sash 'int i=0
while (( i < 3 )) { i=$(( i + 1 )); if (( i == 2 )) { continue 0 }; echo $i }'
[[ $rc != 0 && -z $out && $err == *SB5097* && $err == *"silent no-op"* ]]; chk cf.lc6

# cf.lc7 `break 0` likewise — the twins share one rule
run_sash 'int i=0
while (( i < 3 )) { i=$(( i + 1 )); if (( i == 2 )) { break 0 }; echo $i }'
[[ $rc != 0 && -z $out && $err == *SB5097* && $err == *"silent no-op"* ]]; chk cf.lc7

# cf.lc8 `00` parses to zero too — the check is on the value, not the spelling
run_sash 'int i=0
while (( i < 3 )) { i=$(( i + 1 )); if (( i == 2 )) { continue 00 }; echo $i }'
[[ $rc != 0 && -z $out && $err == *SB5097* ]]; chk cf.lc8

# cf.lc9 a non-numeric count silently MEANT `continue 1` before this rule
run_sash 'int i=0
while (( i < 3 )) { i=$(( i + 1 )); if (( i == 2 )) { continue abc }; echo $i }'
[[ $rc != 0 && -z $out && $err == *SB5097* && $err == *"not a number"* ]]; chk cf.lc9

# cf.lc10 a non-literal count ICEd the compiler in `literal_name_of`
run_sash 'int i=0
int k=2
while (( i < 3 )) { i=$(( i + 1 )); if (( i == 2 )) { continue $k }; echo $i }'
[[ $rc != 0 && -z $out && $err == *SB5097* && $err != *"internal error"* ]]; chk cf.lc10

# cf.lc11 extra arguments were silently ignored; bash fails with "too many"
run_sash 'int i=0
while (( i < 3 )) { i=$(( i + 1 )); if (( i == 2 )) { continue 1 2 }; echo $i }'
[[ $rc != 0 && -z $out && $err == *SB5097* && $err == *"at most one"* ]]; chk cf.lc11

# cf.lc12 a quoted count is not a literal — write the number
run_sash 'int i=0
while (( i < 3 )) { i=$(( i + 1 )); if (( i == 2 )) { continue "2" }; echo $i }'
[[ $rc != 0 && -z $out && $err == *SB5097* ]]; chk cf.lc12

# --- SB5009: a for-in source must denote a COLLECTION ----------------
# DD#28 eliminates word splitting, so a source holding ONE scalar could only
# ever run a single iteration. The rule used to be keyed on the bare `$v`
# shape alone; every other spelling of a scalar fell through it, and a value
# intrinsic fell all the way past lowering. `resolve` exempts an intrinsic
# name from the DD#23 path check, so `for v in $(getcwd)` COMPILED CLEAN and
# then aborted the program at runtime — "bare command passed to sash_exec",
# exit 127 — which is verbatim the failure DD#111 fixed in the other
# direction. fs.1 is that bug's guard.

# fs.1 a nullary value intrinsic as a for-in source
run_sash 'for v in $(getcwd) { echo "$v" }'
[[ $rc != 0 && -z $out && $err == *SB5009* ]]; chk fs.1

# fs.2 …and it is the whole family, not one name
run_sash 'for v in $(getpid) { echo "$v" }'
[[ $rc != 0 && -z $out && $err == *SB5009* ]]; chk fs.2

# fs.3 quoting does not make a scalar a collection — the reverse of the
# quoted-SPLAT rule (SB5026), which denies what quoting here used to grant.
run_sash 'for v in "$(getcwd)" { echo "$v" }'
[[ $rc != 0 && -z $out && $err == *SB5009* ]]; chk fs.3

# fs.4 an intrinsic taking arguments is still a scalar. This one used to be
# SB5020 (getenv is tainted); the source-shape rule is the more specific
# complaint and now fires first. The `-` does not hide the head from the
# message (bug-peel-family-classifiers N2): it said "a command substitution".
run_sash 'for v in $(- getenv HOME) { echo "$v" }'
[[ $rc != 0 && -z $out \
   && $err == *':1:10: error [SB5009] `$(getenv)` in a for-loop is a single scalar'* ]]; chk fs.4

# fs.5 `$(join a)` returns ONE joined string, so it is a scalar even though
# its argument is a collection.
run_sash 'array a=(x y)
for v in $(join a) { echo "$v" }'
[[ $rc != 0 && -z $out && $err == *SB5009* ]]; chk fs.5

# fs.6 one element of an array is a scalar
run_sash 'array a=(x y)
for v in ${a[0]} { echo "$v" }'
[[ $rc != 0 && -z $out && $err == *SB5009* ]]; chk fs.6

# fs.7 an arithmetic expansion is a number
run_sash 'for v in $(( 1 + 1 )) { echo "$v" }'
[[ $rc != 0 && -z $out && $err == *SB5009* ]]; chk fs.7

# fs.8 a `$( )` capture is ONE value however many lines it holds, so a command
# substitution is a scalar source like any other. This used to be accepted and
# lowered to a pipe-and-read loop that split the capture on newlines — word
# splitting by another name, which DD#28 eliminates. It never matched bash
# either: bash word-splits `a b c` into three iterations, sash ran exactly one
# binding the whole string (the old spec pinned `out = "[a b c]"` and called the
# divergence deliberate).
run_sash 'for x in $(echo a b c) { attest x [[ -n $x ]]; echo "[$x]" }'
[[ $rc != 0 && -z $out && $err == *SB5009* ]]; chk fs.8

# fs.9 …and a one-element LITERAL list is still a list, not a scalar
run_sash 'for v in solo { echo "$v" }'
[[ $rc = 0 && $out = "solo" && -z $err ]]; chk fs.9

# ── fs.10–fs.13: the four shapes the old line-stream lowering miscompiled ──
# Each compiled clean and produced a wrong answer. fs.11-fs.13 are now SB5009,
# and DD#139 refuses fs.10's statement list before that rule sees it. The
# rule is deny-by-default, so these are rejected by the general case rather
# than by four special cases. (`cmd | while readline v` — spec 14.46 in
# commands.sh — is the streaming replacement the diagnostic names.)

# fs.10 a statement SEQUENCE was lowered as a PIPELINE: `$(echo a; echo b)`
# became `echo a | echo b`, so only `b` survived. bash prints both. A capture
# now holds one producer (DD#139), so the sequence is SB5113, not SB5009.
run_sash 'for k in $(echo a; echo b) { attest k [[ -n $k ]]; echo "[$k]" }'
[[ $rc != 0 && -z $out && $err != *SB5009* \
   && $err == *':1:10: error [SB5113] a capture holds one producer, not a statement list'* ]]; chk fs.10

# fs.11 a real PIPELINE inside the capture is not a `StmtKind::Command`, so the
# stage builder returned None and the loop silently dropped it — zero
# iterations, no diagnostic. bash prints `[a]`.
run_sash 'for k in $(echo a | cat) { attest k [[ -n $k ]]; echo "[$k]" }'
[[ $rc != 0 && -z $out && $err == *SB5009* ]]; chk fs.11

# fs.12 a USER FUNCTION capture took the raw name with no DD#23 resolution and
# reached `sash_exec` bare: the compiled program aborted at runtime with
# "sash: bug: bare command passed to sash_exec". Same class as the test-operand
# ICE (bug-fn-capture-in-test-operand-ice), a third position missing the lift.
run_sash 'fn g { echo a }
for k in $(g) { attest k [[ -n $k ]]; echo "[$k]" }'
[[ $rc != 0 && -z $out && $err == *SB5009* ]]; chk fs.12

# fs.13 `$(< file)` was exempted as "a stream of lines, like an external
# command" — the same mistake. It already ran exactly one iteration binding the
# entire file, embedded newlines and all.
run_sash 'for k in $(< /etc/hostname) { attest k [[ -n $k ]]; echo "[$k]" }'
[[ $rc != 0 && -z $out && $err == *SB5009* ]]; chk fs.13

# fs.14 a collection capture combined with another command is answered in the
# author's terms, not by the source-shape rule, which would answer "iterate an
# array instead" — not the problem. DD#139 gives one answer for `keys` and the
# `argv` splat alike: a capture holds one producer, not a statement list, and
# SB5113 names the repair. It replaced their own multi-statement texts, `keys`'s
# SB5073 and the splat's SB5025 (argv.sh's retired av.c1-av.c2). Piped instead,
# either is SB4022 at the stage. Pins that SB5009 does NOT also fire.
run_sash 'map m
m[k]=1
echo ${m[k]}
for k in $(keys m; /bin/echo e) { echo "[$k]" }'
[[ $rc != 0 && $err != *SB5073* && $err != *SB5009* \
   && $err == *':4:10: error [SB5113] a capture holds one producer, not a statement list'* ]]; chk fs.14

# fs.15 a REDIRECT on the captured command does not change what the capture
# is. The source-shape rule has to see through `StmtKind::Redirected` to the
# command underneath, or `$(cmd 2>/dev/null)` reads as "not a command" and
# falls out of the rule entirely — the same silent single-iteration bind that
# fs.11-fs.13 each pinned for a different wrapper.
run_sash 'for k in $(/bin/echo a 2>/dev/null) { attest k [[ -n $k ]]; echo "[$k]" }'
[[ $rc != 0 && -z $out && $err == *SB5009* ]]; chk fs.15

# fs.16 SB5009's advice for splitting a value names spellings the language
# accepts. It used to offer `read -a arr`, a flag DD#99 retired (SB5057), so
# the one suggestion for splitting a value was itself refused.
run_sash 'words="one two three"
for w in $words { echo [$w] }'
[[ $rc != 0 && -z $out && $err == *SB5009* && $err != *'read -a'* \
   && $err == *"split a value into an array with \`if matchall \$VALUE '[^ ]+' ARRAY { … }\` (or \`read \$VALUE ARRAY\` on NUL boundaries)"* ]]; chk fs.16

# fs.17 …and both of those spellings compile and run. `matchall` splits on the
# pattern, dropping the doubled space; `read` splits only on NUL, so the value
# stays one element, doubled space and all.
run_sash 'str words="red green  blue"
if matchall $words '\''[^ ]+'\'' arr { for w in @arr { echo "m:$w" } }
read $words one
for w in @one { echo "r:$w" }'
[[ $rc = 0 && -z $err && -z $rerr \
   && $out == $'m:red\nm:green\nm:blue\nr:red green  blue' ]]; chk fs.17

# Loop-control integers must not allocate decimal strings on each iteration.
# The small heap leaves ample room for the table, but not 20000 counter strings.
SASH_CFLAGS="${SASH_CFLAGS:-} --heap-size=64K" run_sash 'array a=(red blue)
int n=0
while (( n<10000 )) { for x in @a { _=$x }; (( n++ )) }
echo $n'
[[ $rc = 0 && $out = 10000 && -z $err && -z $rerr ]]; chk loopint.1

SASH_CFLAGS="${SASH_CFLAGS:-} --heap-size=64K" run_sash 'map m=([k]=red [j]=blue)
int n=0
while (( n<10000 )) { for x in @m { _=$x }; (( n++ )) }
echo $n'
[[ $rc = 0 && $out = 10000 && -z $err && -z $rerr ]]; chk loopint.2

# An immutable map avoids snapshot copies, isolating the key-loop counter.
SASH_CFLAGS="${SASH_CFLAGS:-} --heap-size=64K" run_sash 'map _m=([k]=red [j]=blue)
int n=0
while (( n<10000 )) { for k in $(keys _m) { _=$k }; (( n++ )) }
echo $n'
[[ $rc = 0 && $out = 10000 && -z $err && -z $rerr ]]; chk loopint.17

SASH_CFLAGS="${SASH_CFLAGS:-} --heap-size=64K" run_sash 'int n=0
while (( n<10000 )) {
    for x in $(argv 1) { attest x [[ -n $x ]]; _=$x }
    (( n++ ))
}
echo $n' red blue
[[ $rc = 0 && $out = 10000 && -z $err && -z $rerr ]]; chk loopint.4

# Even an empty collection rechecks its bound once per enclosing iteration.
SASH_CFLAGS="${SASH_CFLAGS:-} --heap-size=64K" run_sash 'array a
int n=0
while (( n<10000 )) { for x in @a { _=$x }; (( n++ )) }
echo $n'
[[ $rc = 0 && $out = 10000 && -z $err && -z $rerr ]]; chk loopint.5

# Compiler counters must not overwrite user variables, including later ones.
run_sash 'str __ai1=first
str __ai1_=second
array a=(x y)
for x in @a { echo $x }
str __ai1__=later
echo "$__ai1 $__ai1_ $__ai1__"'
[[ $rc = 0 && $out = $'x\ny\nfirst second later' && -z $err && -z $rerr ]]; chk loopint.10

run_sash 'str __fi1=start
str __argc1=bound
for x in $(argv 1) { attest x [[ -n $x ]]; echo $x }
str __fi1_=future_i
str __argc1_=future_b
echo "$__fi1 $__argc1 $__fi1_ $__argc1_"' red blue
[[ $rc = 0 && $out = $'red\nblue\nstart bound future_i future_b' && -z $err && -z $rerr ]]; chk loopint.11

run_sash 'array a=(red blue)
for __ai1 in @a { echo $__ai1 }'
[[ $rc = 0 && $out = $'red\nblue' && -z $err && -z $rerr ]]; chk loopint.12

run_sash 'for __fi1 in $(argv 1) {
    attest __fi1 [[ -n $__fi1 ]]
    echo $__fi1
}' red blue
[[ $rc = 0 && $out = $'red\nblue' && -z $err && -z $rerr ]]; chk loopint.13

run_sash 'for __argc1 in $(argv 1) {
    attest __argc1 [[ -n $__argc1 ]]
    echo $__argc1
}' red blue
[[ $rc = 0 && $out = $'red\nblue' && -z $err && -z $rerr ]]; chk loopint.14

run_sash 'array a=(red blue)
for x in @a { echo $x }
for __ai1 in tail { echo $__ai1 }'
[[ $rc = 0 && $out = $'red\nblue\ntail' && -z $err && -z $rerr ]]; chk loopint.15

run_sash 'str n=7
array a=(red blue)
for x in @a {
    attest n (( __ai1 = n ))
    echo "$x $__ai1"
}'
[[ $rc = 0 && $out = $'red 7\nblue 7' && -z $err && -z $rerr ]]; chk loopint.16

# ── DD#95: `&&` / `||` inside `[[ ]]` short-circuit ──
# The right operand runs only when the left one has not decided the result:
# a capture there never runs and an expansion that can abort is never
# evaluated. Before 2026-10-31 (journal 550) the whole test was lifted and
# evaluated before the branch, so each negative below aborted or ran the
# capture.

# lazy.1 a decided `||` never evaluates a right-hand `${y:?}`
run_sash 'x=a
str y=""
if [[ $x == a || ${y:?unset} == b ]] { echo yes }
echo done'
[[ $rc = 0 && $out = $'yes\ndone' && -z $err && -z $rerr ]]; chk lazy.1

# lazy.2 ... nor a zero divisor (quoted: a whole-int operand is SB4030, DD#30)
run_sash 'x=a
int z=0
if [[ $x == a || "$(( 10 / z ))" == 1 ]] { echo yes }
echo done'
[[ $rc = 0 && $out = $'yes\ndone' && -z $err && -z $rerr ]]; chk lazy.2

# lazy.3 a decided `&&` skips its right operand the same way
run_sash 'x=b
str y=""
if [[ $x == a && ${y:?unset} == b ]] { echo yes } else { echo no }
echo done'
[[ $rc = 0 && $out = $'no\ndone' && -z $err && -z $rerr ]]; chk lazy.3

# lazy.4 a skipped capture never runs: no output, no global write
SASH_CFLAGS=--no-taint run_sash 'g=old
fn f { g=new; echo tried >&2; echo b }
x=a
if [[ $x == a || $(f) == b ]] { echo "yes $g" }
echo "after $g"'
[[ $rc = 0 && $out = $'yes old\nafter old' && -z $err && -z $rerr ]]; chk lazy.4

# lazy.5 control: an undecided left operand runs the capture, and its write
# survives the merge
run_sash 'g=old
fn f { g=new; echo b }
x=b
if [[ $x == a || $(f) == b ]] { echo "yes $g" }
echo "after $g"'
[[ $rc = 0 && $out = $'yes new\nafter new' && -z $err && -z $rerr ]]; chk lazy.5

# lazy.6 a negated junction is still lazy, and `!` flips its result
SASH_CFLAGS=--no-taint run_sash 'fn g { echo tried >&2; echo b }
x=a
if [[ ! ( $x == a || $(g) == b ) ]] { echo yes } else { echo no }
echo done'
[[ $rc = 0 && $out = $'no\ndone' && -z $err && -z $rerr ]]; chk lazy.6

# lazy.7 the statement form is lazy too
run_sash 'x=a
str y=""
[[ $x == a || ${y:?unset} == b ]] && echo ok
echo done'
[[ $rc = 0 && $out = $'ok\ndone' && -z $err && -z $rerr ]]; chk lazy.7

# lazy.8 control: the operand that ran last sets the result and `$?`
run_sash 'x=a
y=c
[[ $x == a && $y == b ]] || echo "alt $?"
[[ $x == b || $y == c ]] && echo "and $?"
if [[ $x == a && ( $y == b || $y == c ) ]] { echo nest1 }
if [[ ! ( $x == a && $y == b ) ]] { echo neg1 $? }
if [[ ! ( $x == a && $y == c ) ]] { echo bad } else { echo neg2 }
echo end'
[[ $rc = 0 && $out = $'alt 1\nand 0\nnest1\nneg1 0\nneg2\nend' \
   && -z $err && -z $rerr ]]; chk lazy.8

# lazy.9 control: a loop condition re-runs its right operand on every
# iteration it is reached, and sees the left operand's current value (the
# counters are quoted: a whole-int operand is SB4030, DD#30)
run_sash 'int i=0
fn f { i+=1; echo $i }
while [[ "$i" != 9 && $(f) != 3 ]] { echo "body $i" }
echo "out $i"
int j=0
fn h { j+=1; echo $j }
until [[ "$j" == 9 || $(h) == 3 ]] { echo "ubody $j" }
echo "uout $j"'
[[ $rc = 0 && $out = $'body 1\nbody 2\nout 3\nubody 1\nubody 2\nuout 3' \
   && -z $err && -z $rerr ]]; chk lazy.9

# lazy.10 control: a predicate function and a captured condition
run_sash 'fn both { return [[ $1 == a && $2 == b ]] }
fn zed { echo z }
if both a b { echo t1 }
if both a c { echo bad } else { echo f1 }
y=q
fn f { if [[ $y == b || $(zed) == z ]] { echo cap }; }
x=$(f)
echo "[$x]"'
[[ $rc = 0 && $out = $'t1\nf1\n[cap]' && -z $err && -z $rerr ]]; chk lazy.10

# A skipped intrinsic that would abort (an invalid index, not absence) is not run.
SASH_CFLAGS="${SASH_CFLAGS:-} --no-taint" run_sash 'x=a; int bad=-1
if [[ $x == a || $(- arg $bad) == b ]] { echo yes }
echo done'
[[ $rc = 0 && $out = $'yes\ndone' && -z $err && -z $rerr ]]; chk lookup.59


# ── DD#66: a dispatch evaluates lazily, in source order ──────────────────
# The subject is evaluated once, before any pattern; a pattern only once every
# pattern before it has missed; the first match runs its arm and nothing after
# it is evaluated. A `$( )` in either position was an ICE in both backends:
# every test was built before any capture in it was lowered.

# dsplazy.1 a captured subject is evaluated once, however many arms it meets
SASH_CFLAGS=--no-taint run_sash 'fn f { echo hit >&2; echo c }
[[ $(f) == a { echo A } b { echo B } c { echo C } || { echo other } ]]
echo done'
[[ $rc = 0 && $out = $'C\ndone' && -z $err && $rerr = hit ]]; chk dsplazy.1

# dsplazy.2 a pattern after the arm that matched is never evaluated
SASH_CFLAGS=--no-taint run_sash 'fn g { echo tried >&2; echo b }
x=a
[[ $x == a { echo A } "$(g)" { echo G } || { echo other } ]]
echo done'
[[ $rc = 0 && $out = $'A\ndone' && -z $err && -z $rerr ]]; chk dsplazy.2

# dsplazy.3 control: a pattern that is reached runs, and can select its arm
SASH_CFLAGS=--no-taint run_sash 'fn g { echo tried >&2; echo b }
x=b
[[ $x == a { echo A } "$(g)" { echo G } || { echo other } ]]
echo done'
[[ $rc = 0 && $out = $'G\ndone' && -z $err && $rerr = tried ]]; chk dsplazy.3

# dsplazy.4 within one arm, an alternative after the one that matched is not
# evaluated, and one reached after a miss is
SASH_CFLAGS=--no-taint run_sash 'fn g { echo tried >&2; echo b }
x=a
[[ $x == a "$(g)" { echo "hit $x" } || { echo other } ]]
x=c
[[ $x == a "$(g)" c { echo "hit $x" } || { echo other } ]]'
[[ $rc = 0 && $out = $'hit a\nhit c' && -z $err && $rerr = tried ]]; chk dsplazy.4

# dsplazy.5 a pattern capture's write is visible in the arm it selects, in
# the default when it misses, and after the dispatch
run_sash 'g=old
fn f { g=new; echo b }
x=b
[[ $x == a { echo "A $g" } "$(f)" { echo "F $g" } || { echo "O $g" } ]]
echo "after $g"
g=old
x=z
[[ $x == a { echo "A $g" } "$(f)" { echo "F $g" } || { echo "O $g" } ]]
echo "after $g"'
[[ $rc = 0 && $out = $'F new\nafter new\nO new\nafter new' && -z $err \
   && -z $rerr ]]; chk dsplazy.5

# dsplazy.6 the subject is compared as it was before any pattern ran: a
# pattern capture that rewrites the subject's variable does not move it
run_sash 'x=a
fn f { x=b; echo b }
[[ $x == "$(f)" { echo "matched $x" } a { echo "A $x" } || { echo "other $x" } ]]
echo "after $x"'
[[ $rc = 0 && $out = $'A b\nafter b' && -z $err && -z $rerr ]]; chk dsplazy.6

# dsplazy.7 ... an int subject the same way (quoted: a whole-int operand is
# SB4030, DD#30)
run_sash 'int n=5
fn bump { n=9; echo 9 }
[[ "$n" == 9 { echo nine } "$(bump)" { echo "bumped $n" } || { echo "other $n" } ]]
echo "after $n"'
[[ $rc = 0 && $out = $'other 9\nafter 9' && -z $err && -z $rerr ]]; chk dsplazy.7

# dsplazy.16 a capture in the subject, under each operator and inside a word.
# (DD#139 retired dsplazy.8, which also captured an anonymous body there.)
run_sash 'fn f { echo a }
[[ $(f) == a { echo A } || { echo other } ]]
[[ $(f) =~ ^a$ { echo RA } || { echo other } ]]
[[ "x$(f)" == xa { echo XA } || { echo other } ]]'
[[ $rc = 0 && $out = $'A\nRA\nXA' && -z $err && -z $rerr ]]; chk dsplazy.16

# dsplazy.9 an int-function subject, directly and through arithmetic (quoted:
# a whole-int operand is SB4030, DD#30)
run_sash 'fn n -> int { return 5 }
[[ "$(n)" == 5 { echo five } || { echo other } ]]
[[ "$(( (n) + 1 ))" == 6 { echo six } || { echo other } ]]'
[[ $rc = 0 && $out = $'five\nsix' && -z $err && -z $rerr ]]; chk dsplazy.9

# dsplazy.10 a literal subject against dynamic patterns
run_sash 'y=lit
fn f { echo lit }
[[ lit == "$y" { echo L1 } || { echo other } ]]
[[ lit == x "$(f)" { echo L2 } || { echo other } ]]'
[[ $rc = 0 && $out = $'L1\nL2' && -z $err && -z $rerr ]]; chk dsplazy.10

# dsplazy.11 without a default: an arm a capture selects writes a variable
# read after the merge, and no match is a no-op
run_sash 'fn f { echo q }
x=q
[[ $x == a { echo A } "$(f)" { y=1; echo "Q $y" } ]]
echo "y=$y"
x=zz
[[ $x == a { echo A } "$(f)" { echo Q } ]]
echo done'
[[ $rc = 0 && $out = $'Q 1\ny=1\ndone' && -z $err && -z $rerr ]]; chk dsplazy.11

# The subject is evaluated afresh on each loop iteration, and in EXIT.
SASH_CFLAGS=--no-taint run_sash 'fn f { echo hit >&2; echo a }
for i in 1 2 {
  [[ $(f) == a { echo "A$i" } || { echo "O$i" } ]]
}
EXIT { [[ $(f) == a { echo endA } || { echo endO } ]] }
echo main'
[[ $rc = 0 && $out = $'A1\nA2\nmain\nendA' && -z $err \
   && $rerr = $'hit\nhit\nhit' ]]; chk h128.dsplazy.12

# dsplazy.13 a failing capture is not run when an earlier arm matched
SASH_CFLAGS="${SASH_CFLAGS:-} --no-taint" run_sash 'x=b
[[ $x == b { echo B } "$(/bin/sh -c "echo a; exit 3")" { echo P } || { echo other } ]]
echo done'
[[ $rc = 0 && $out = $'B\ndone' && -z $err && -z $rerr ]]; chk dsplazy.13

# dsplazy.14 ... and, when reached, aborts before selecting anything
SASH_CFLAGS="${SASH_CFLAGS:-} --no-taint" run_sash 'x=a
[[ $x == b { echo B } "$(/bin/sh -c "echo a; exit 3")" { echo P } || { echo other } ]]
echo done'
[[ $rc = 3 && -z $out && -z $err && $rerr == *"command failed (exit 3)"* ]]; chk dsplazy.14

# dsplazy.15 an external subject runs exactly once too, and a suppressed one
# is a value like any other
SASH_CFLAGS="${SASH_CFLAGS:-} --no-taint" run_sash '[[ $(/bin/sh -c "echo once >&2; echo c") == a { echo A } b { echo B } c { echo C } || { echo other } ]]
[[ $(- /bin/sh -c "echo a; exit 3") == a { echo S } || { echo other } ]]
echo done'
[[ $rc = 0 && $out = $'C\nS\ndone' && -z $err && $rerr = once ]]; chk dsplazy.15


run_sash 'fn choose {
  if [[ $1 == a ]] { echo a }
  # A comment-only line is not a barrier.

  elif [[ $1 == b ]] { echo b }
  else if [[ $1 == c ]] { echo c }
  else { echo d }
}
choose a
choose b
choose c
choose d'
[[ $rc = 0 && $out = $'a\nb\nc\nd' && -z $err && -z $rerr ]]; chk clausenl.2

run_sash 'if /bin/true {
  if /bin/false { echo wrong }
  else { echo inner }
}
# The outer closer, not the inner one, owns this else.
else { echo wrong }
echo after'
[[ $rc = 0 && $out = $'inner\nafter' && -z $err && -z $rerr ]]; chk clausenl.3

run_sash 'if /bin/true { echo before }
str next=after
echo $next
if /bin/false { echo wrong }
echo independent'
[[ $rc = 0 && $out = $'before\nafter\nindependent' && -z $err && -z $rerr ]]; chk clausenl.4

run_sash 'for x
# A newline is allowed before in.
in a b; do echo "$x"; done
for y
in c d { echo "$y" }'
[[ $rc = 0 && $out = $'a\nb\nc\nd' && -z $err && -z $rerr ]]; chk forhead.4

run_sash 'for x in "" { echo "empty=[$x]" }
array a=()
for y in @a { echo "$y" }
for z in $(argv 1) { attest z [[ -n $z ]]; echo "$z" }
echo done'
[[ $rc = 0 && $out = $'empty=[]\ndone' && -z $err && -z $rerr ]]; chk forhead.5

# C-for keeps the update separate: both fall-through and continue reach it.
run_sash 'int i=0 trips=0 total=0
for (( i=0; i<5; i++ )) {
  (( trips++ ))
  if (( trips>8 )) { break }
  if (( i%2==0 )) { continue }
  (( total+=i ))
}
echo $i $trips $total'
[[ $rc = 0 && $out = '5 5 4' && -z $err && -z $rerr ]]; chk cforir.1

run_sash 'int i=0 j=0 trips=0 outer=0 inner=0
for (( i=0; i<3; i++, outer++ )) {
  for (( j=0; j<2; j++, inner++ )) {
    (( trips++ ))
    if (( trips>5 )) { break 2 }
    continue 2
  }
}
echo $i $j $trips $outer $inner'
[[ $rc = 0 && $out = '3 0 3 3 0' && -z $err && -z $rerr ]]; chk cforir.2

# Counts beyond the nesting depth still select the outer loop.
run_sash 'int i=0 trips=0
for (( i=0; i<3; i++ )) {
  while (( 1 )) {
    (( trips++ ))
    if (( trips>5 )) { break 2 }
    continue 9
  }
}
echo $i $trips'
[[ $rc = 0 && $out = '3 3' && -z $err && -z $rerr ]]; chk cforir.3

run_sash 'int i=0 trips=0
for (( i=0; i<3; i++ )) {
  for word in x y {
    echo $word
    (( trips++ ))
    if (( trips>5 )) { break 2 }
    continue 2
  }
}
echo $i $trips'
[[ $rc = 0 && $out = $'x\nx\nx\n3 3' && -z $err && -z $rerr ]]; chk cforir.4

# An inner continue must not run the outer update.
run_sash 'int i=0 j=0 trips=0
for (( i=0; i<2; i++ )) {
  for (( j=0; j<2; j++ )) {
    (( trips++ ))
    if (( trips>8 )) { break 2 }
    continue
  }
  echo $i $j
}
echo $i $j $trips'
[[ $rc = 0 && $out = $'0 2\n1 2\n2 2 4' && -z $err && -z $rerr ]]; chk cforir.5

# Omitted clauses stay omitted; a comma condition still runs its write prelude.
run_sash 'int i=0 trips=0
for (( ; i++, i<4; )) { (( trips++ )); continue }
echo $i $trips
for (( ;; )) { echo empty:$?; break }'
[[ $rc = 0 && $out = $'4 3\nempty:0' && -z $err && -z $rerr ]]; chk cforir.6

# An omitted condition is success, not an invocation of PATH's `true`.
mkdir loop_condition_bin
printf '#!/bin/sh\nexit 1\n' >loop_condition_bin/true
chmod +x loop_condition_bin/true
PATH="$PWD/loop_condition_bin:$PATH" run_sash '- /bin/false
for ((;;)) { echo implicit:$?; break }
if true { echo wrong } else { echo explicit:$? }'
[[ $rc = 0 && $out = $'implicit:0\nexplicit:1' && -z $err && -z $rerr ]]; chk cforir.20
rm loop_condition_bin/true
rmdir loop_condition_bin

run_sash 'int seeded=0 checked=0 updated=0 i=0 trips=0
fn seed -> int { (( seeded++ )); return 0 }
fn more -> int { (( checked++ )); return $(( i<3 )) }
fn advance -> int { (( updated++ )); return $(( i+1 )) }
for (( i=(seed); (more); i=(advance) )) {
  (( trips++ ))
  if (( trips>5 )) { break }
  continue
}
echo $seeded $checked $updated $i $trips'
[[ $rc = 0 && $out = '1 4 3 3 3' && -z $err && -z $rerr ]]; chk cforir.7

run_sash 'int i=0 j=0 updated=0
for (( i=0; i<3; i++, updated++ )) {
  for (( j=0; j<3; j++, updated++ )) { break 2 }
}
echo $i $j $updated'
[[ $rc = 0 && $out = '0 0 0' && -z $err && -z $rerr ]]; chk cforir.8

run_sash 'int updated=0
fn early {
  int n=0
  for (( ; n<1; updated++ )) { return }
  echo wrong
}
early
early
echo $updated'
[[ $rc = 0 && $out = 0 && -z $err && -z $rerr ]]; chk cforir.9

# Neither orderly nor fatal termination passes through the update.
run_sash 'int i=0
EXIT { echo exit:$i }
ERR { echo wrong }
for (( ; i<3; i++ )) { exit 7 }'
terminal_ok=0
[[ $rc = 7 && $out = exit:0 && -z $err && -z $rerr ]] && terminal_ok=1
run_sash 'int i=0
EXIT { echo wrong }
ERR { echo fail:$i }
for (( ; i<3; i++ )) { fail 9 }'
[[ $terminal_ok = 1 && $rc = 9 && $out = fail:0 && -z $err && -z $rerr ]]; chk cforir.10

# The update's read occurs after the continue, not on the dead body suffix.
tainted_update='str text=""
int i=0 trips=0
fn width -> int { return $(strlen "$text") }
for (( i=0; i<10; i+=(width) )) {
  (( trips++ ))
  if (( trips>3 )) { break }
  if (( i<1 )) {
    text=$(/bin/echo dirty)
    continue
  }
  text=clean
}'
run_sash "$tainted_update"
source_refused=0
[[ $rc != 0 && $err == *SB5020* ]] && source_refused=1
run_sash_emit_ir "$tainted_update"
[[ $source_refused = 1 && $rc != 0 && $err == *SB5020* && -z $out ]]; chk cforir.11

# The SSA backstop must also see the continuing branch at update entry.
SASH_CFLAGS=--no-taint-cst run_sash "$tainted_update"
[[ $rc != 0 && $err == *'tainted variable'* && $err == *'SSA taint backstop'* && -z $out ]]; chk cforir.19

run_sash 'str text=""
int i=0 trips=0
fn width -> int { return $(strlen "$text") }
for (( i=0; i<2; i+=(width) )) {
  (( trips++ ))
  if (( trips>3 )) { break }
  text=$(/bin/echo hi)
  attest text [[ $text == hi ]]
  continue
}
echo $i $trips'
[[ $rc = 0 && $out = '2 1' && -z $err && -z $rerr ]]; chk cforir.12

# Branch assignments must remain visible to continuing updates.
run_sash 'int stride=0 i=0 trips=0
for (( i=0; i<5; i+=stride )) {
  (( trips++ ))
  if (( trips>6 )) { break }
  if (( i<2 )) { stride=2; continue }
  stride=3
}
echo $i $trips $stride'
[[ $rc = 0 && $out = '5 2 3' && -z $err && -z $rerr ]]; chk cforir.13

# Leaving a parent reader must finish its producer before the outer update.
run_sash 'int i=0 trips=0
for (( i=0; i<2; i++ )) {
  /bin/echo x | while readline row {
    attest row [[ $row == x ]]
    (( trips++ ))
    if (( trips>4 )) { break 2 }
    echo "$i:$row"
    continue 2
  }
}
echo $i $trips'
[[ $rc = 0 && $out = $'0:x\n1:x\n2 2' && -z $err && -z $rerr ]]; chk cforir.14

# Header introductions remain private function bindings, fresh on each call.
run_sash 'fn count {
  int trips=0
  for (( i=0; i<2; i++ )) {
    (( trips++ ))
    if (( trips>3 )) { break }
    if (( i==0 )) { continue }
    echo $i
  }
  echo "done:$i:$trips"
}
count
count'
[[ $rc = 0 && $out = $'1\ndone:2:2\n1\ndone:2:2' && -z $err && -z $rerr ]]; chk cforir.15

# A distinct C-for node does not become an eligible pipeline reader stage.
run_sash '/bin/echo x | for (( i=0; i<1; i++ )) { readline row; echo "${row:!}" }'
[[ $rc != 0 && $err == *SB4022* ]]; chk cforir.16

# A dead continue is not a new reaching path into the update. `refill` reads
# a tainted global, so a reachable update reports its call (cforir.21). (Until
# 2026-12-14, as cforir.18, `refill` acquired the taint itself; DD#127 now
# refuses that in its body, so received taint carries the probe.)
run_sash 'str text=$(/bin/echo dirty)
int i=0
fn refill -> int { /bin/echo "$text"; return 0 }
for (( ; i<1; i=(refill) )) { break; continue }
echo "[${text:!}]"'
[[ $rc = 0 && $out = '[dirty]' && -z $err && -z $rerr ]]; chk cforir.22

run_sash 'str text=$(/bin/echo dirty)
int i=0
fn refill -> int { /bin/echo "$text"; return 1 }
for (( ; i<1; i=(refill) )) { continue }
echo "[${text:!}]"'
[[ $rc != 0 && $err == *'4:1: error [SB5020] `refill`, called here with `text` tainted'* ]]; chk cforir.21

# Counted transfers clamp within a called body, not its caller's loops.
run_sash 'fn stop {
  for inner in a b { echo "$inner"; break 2 }
  echo function-end
}
for outer in first second {
  stop
  echo "$outer"
  break
}
echo done'
[[ $rc = 0 && $out = $'a\nfunction-end\nfirst\ndone' && -z $err && -z $rerr ]]; chk bodyjump.1

run_sash 'fn step {
  for inner in a b { echo "$inner"; continue 999999999999999999999999999999 }
  echo function-end
}
for outer in first second {
  step
  echo "$outer"
  break
}
echo done'
[[ $rc = 0 && $out = $'a\nb\nfunction-end\nfirst\ndone' && -z $err && -z $rerr ]]; chk bodyjump.2

# Each nested captured call owns its loops, and each capture completes.
# (DD#139 retired bodyjump.3, which wrote both bodies in the captures.)
run_sash 'fn leaves {
  for leaf in a b { echo "$leaf"; break 99 }
  echo leaf-end
}
fn middles {
  for middle in m n {
    str inner=$(leaves)
    echo "$middle:$inner"
    continue 99
  }
  echo middle-end
}
for outer in first second {
  str captured=$(middles)
  echo "$outer:$captured"
  break
}
echo done'
[[ $rc = 0 && $out = $'first:m:a\nleaf-end\nn:a\nleaf-end\nmiddle-end\ndone' && -z $err && -z $rerr ]]; chk bodyjump.8

run_sash 'fn text {
  for word in a b { echo "$word"; break 99 }
  echo function-end
}
for outer in first second {
  str captured=$(text)
  echo "$outer:$captured"
  break
}
echo done'
[[ $rc = 0 && $out = $'first:a\nfunction-end\ndone' && -z $err && -z $rerr ]]; chk bodyjump.4

# An integer call restores the caller's two-loop destination stack.
run_sash 'fn number -> int {
  int total=0
  for word in one two {
    if [[ $word == one ]] { continue 2 }
    (( total+=1 ))
  }
  return $total
}
int iteration=0
for (( iteration=0; iteration<2; iteration++ )) {
  for outer in a b {
    echo "$iteration:$outer:$(number)"
    continue 2
  }
}
echo "done:$iteration"'
[[ $rc = 0 && $out = $'0:a:1\n1:a:1\ndone:2' && -z $err && -z $rerr ]]; chk bodyjump.5

# A self-tail entry retains its own target without inheriting caller loops.
run_sash 'fn replay {
  for word in a b { echo "$1:$word"; break 9 }
  if [[ $1 == first ]] { return replay last }
  echo function-end
}
for outer in once twice {
  replay first
  echo "$outer"
  break
}
echo done'
[[ $rc = 0 && $out = $'first:a\nlast:a\nfunction-end\nonce\ndone' && -z $err && -z $rerr ]]; chk bodyjump.6

# A counted transfer clamped inside a captured function still reaches the
# function's end, carrying the acquisition it left unresolved: since
# 2026-12-14 that is refused in the body (DD#127), and the caller's attest no
# longer resolves it (bodyjump.10 replaced the accepting bodyjump.9).
# adjpolicy.13 is the uncounted `break`; bodyjump.6 pins the clamp at run
# time. (DD#139 retired bodyjump.7, which wrote the loop in the capture
# itself.)
run_sash 'str x=clean
fn g {
    for j in c d {
        if [[ $j == c ]] { x=$(/bin/echo dirty); break 2 }
    }
    echo hi
}
for k in a b { _="$k"
    y=$(g)
    attest x [[ $x == dirty ]]
    x=clean
}
echo "$x $y"'
[[ $rc != 0 && $err == *'4:28: error [SB5067] `g` leaves the global `x` tainted via an assignment'* ]]; chk bodyjump.10

set -e
tally
