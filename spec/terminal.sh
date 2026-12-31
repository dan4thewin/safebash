#!/bin/bash
# DD128/DD136: checked handlers and terminal failures outside attempts.
. common.sh
plan=88
setup terminal

set +e

run_sash 'fail 1; ERR { /bin/false }'
[[ $rc = 1 && -z $err && -z $out &&
   $rerr == *"/bin/false: command failed (exit 1)"* ]]; chk errmig.1

run_sash '
fn bad {
    /bin/false
}
fail 1
ERR { bad }'
[[ $rc = 1 && -z $err && -z $out &&
   $rerr == *"/bin/false: command failed (exit 1)"* ]]; chk errmig.2

run_sash 'fail 1; ERR { /bin/false || /bin/false }'
[[ $rc = 1 && -z $err && -z $out &&
   $rerr == *"/bin/false: command failed (exit 1)"* ]]; chk errmig.3

run_sash '
fn bad { cd /sash-dd128-nonexistent-directory }
fail 1
ERR { - echo "$(bad)" }'
[[ $rc = 1 && -z $err && -z $out &&
   $rerr == *"cd: /sash-dd128-nonexistent-directory: No such file or directory"* ]]; chk errmig.4

run_sash 'fail 1; ERR { if /bin/true >out { : } }'
[[ $rc = 1 && -z $err && -z $out && -z $rerr && -f out ]]; chk errmig.5

run_sash "fail 1; ERR { - /bin/echo \$'x\\x00y' }"
[[ $rc = 1 && -z $err && -z $out &&
   $rerr == *"argument contains a NUL byte"* ]]; chk errmig.6

# A stage's argv guard is in the child; the parent handles its process status.
run_sash "fail 1; ERR {
    if /bin/echo \$'x\\x00y' | /bin/cat { - echo unexpected } else { - echo caught }
}"
[[ $rc = 1 && $out = caught && -z $err &&
   $rerr == *"argument contains a NUL byte"* ]]; chk migratea.7

DD128_VALUE=allowed run_sash '
v=$(- getenv DD128_VALUE)
attest v [[ $v == allowed ]]
fail 1
ERR { - /bin/echo "${v:!}" }'
[[ $rc = 1 && $out = allowed && -z $err ]]; chk migratea.8

DD128_VALUE=allowed run_sash '
fail 1
ERR {
    v=$(- getenv DD128_VALUE)
    attest v [[ $v == allowed ]] || v=replaced
    - /bin/echo "$v"
}'
[[ $rc = 1 && $out = allowed && -z $err ]]; chk migratea.9

DD128_VALUE=allowed run_sash '
fail 1
ERR {
    v=$(- getenv DD128_VALUE)
    attest v [[ $v == allowed ]]
    - echo "$v"
}'
[[ $rc = 1 && $out = allowed && -z $err && -z $rerr ]]; chk errmig.7

printf allowed >in
run_sash '
fail 1
ERR {
    v=$(<in)
    attest v [[ $v == allowed ]] || v=replaced
    - echo "$v"
}'
[[ $rc = 1 && $out = allowed && -z $err && -z $rerr ]]; chk errmig.8

# A second fatal fault terminates; arithmetic itself is not banned in ERR.
run_sash '
fail 1
ERR {
    - echo attempted
    int n=1
    int zero=0
    n=$(( n / zero ))
    - echo unseen
}'
[[ $rc = 2 && $out = attempted && -z $err && $rerr == *"division by zero"* ]]; chk migratea.12

run_sash 'fail 1; ERR { str v=good; - echo "${v:?stop}" }'
[[ $rc = 1 && $out = good && -z $err ]]; chk migratea.13

run_sash 'v=good; fail 1; ERR { - echo "${v:?stop}" }'
[[ $rc = 1 && $out = good && -z $err && -z $rerr ]]; chk errmig.9

run_sash 'fail 1; ERR { - /bin/true | - /bin/true }'
[[ $rc = 1 && -z $out && -z $err && -z $rerr ]]; chk errmig.10

run_sash '
fail 1
ERR {
    array pairs=(key value other)
    map values = @{pairs:?odd}
    - echo "${values[key]}"
}'
[[ $rc = 1 && -z $out && -z $err && $rerr == *": odd" ]]; chk errmig.11

# A call is not an acquisition its caller can attest (DD#127, 2026-12-14). The
# front end refuses the escape inside `acquire`; with no caller-side pair,
# signal planning has nothing to defer EXIT to, so the backstop alone also
# refuses EXIT's read. sigguard.2 is the legal capture form. (sigguard.16
# replaced sigguard.1, which accepted the caller's attest.)
sigguard_call='
str v=initial
fn acquire {
    v=$(- getenv DD128_VALUE)
    /bin/kill -USR1 $$
}
signal 10 EXIT
acquire
attest v [[ $v == allowed ]] || v=clean
/bin/true
echo unseen
EXIT { int code=$?; echo "$code:$v" }'
DD128_VALUE=bad run_sash "$sigguard_call"
front_refused=0
[[ $rc != 0 && $err == *'4:5: error [SB5067] `acquire` leaves the global `v` tainted via an assignment'* ]] &&
    front_refused=1
DD128_VALUE=bad SASH_CFLAGS=--no-taint-cst run_sash "$sigguard_call"
[[ $front_refused = 1 && $rc != 0 && $err == *"tainted variable v_"*"used as an argument to 'echo'"* \
   && $err == *'SSA taint backstop'* ]]; chk sigguard.16

run_sash '
fn acquire { /bin/kill -USR1 $$; echo bad }
signal 10 EXIT
v=$(acquire)
attest v [[ $v == allowed ]] || v=clean
/bin/true
echo unseen
EXIT { int code=$?; echo "$code:$v" }'
[[ $rc = 138 && $out = 138:clean && -z $err ]]; chk sigguard.2

DD128_VALUE=bad run_sash '
signal 10 EXIT
v=$(- getenv DD128_VALUE)
if attest v [[ $v == allowed ]] {
    :
} else {
    /bin/kill -USR1 $$
    v=clean
}
/bin/true
echo unseen
EXIT { int code=$?; echo "$code:$v" }'
[[ $rc = 138 && $out = 138:clean && -z $err ]]; chk sigguard.3

# A declaration list's declarators are separate acquisitions (DD#71 rule 3), so
# the window for `v`'s attest begins at `v`. A signal raised while `w` is being
# acquired is prompt, whether `w`'s producer is external or an inlined function;
# one raised inside `v`'s own producer is still held through the attest.
run_sash '
signal 10 EXIT
str w=$(/bin/kill -USR1 $$) v=$(/usr/bin/touch sg17.mark)
attest v [[ $v == "" ]] || v=clean
/bin/true
echo "unseen ${w:!}"
EXIT { if [[ -e sg17.mark ]] { echo held } else { echo prompt } }'
[[ $rc = 138 && $out = prompt && -z $err ]]; chk sigguard.17

run_sash '
fn first { /bin/kill -USR1 $$; echo one }
signal 10 EXIT
str w=$(first) v=$(/usr/bin/touch sg18.mark)
attest v [[ $v == "" ]] || v=clean
/bin/true
echo "unseen ${w:!}"
EXIT { if [[ -e sg18.mark ]] { echo held } else { echo prompt } }'
[[ $rc = 138 && $out = prompt && -z $err ]]; chk sigguard.18

run_sash '
fn first { /bin/kill -USR1 $$; echo one }
signal 10 EXIT
str w=x v=$(first)
attest v [[ $v == one ]] || v=clean
/bin/true
echo "unseen $w"
EXIT { echo "v=$v" }'
[[ $rc = 138 && $out = v=one && -z $err ]]; chk sigguard.19

# EOF skips the body's attest; producer completion is a real signal entry.
run_sash '
signal 10 EXIT
if /bin/true | readline v {
    attest v [[ -n $v ]]
    exit 0
} else {
    /bin/true
    fail 1
}
EXIT { echo "$v" }'
[[ $err == *"signal checkpoint"* && $err == *"EXIT requires it"* ]]; chk migratea.17

SASH_CFLAGS=--no-taint-cst run_sash '
signal 10 EXIT
if /bin/true | readline v {
    attest v [[ -n $v ]]
    exit 0
} else {
    /bin/true
    fail 1
}
EXIT { echo "$v" }'
[[ $err == *"tainted variable"* && $err == *"SSA taint backstop"* ]]; chk migratea.18

DD128_VALUE=bad run_sash '
str v=initial
signal 10 EXIT
signal 10 IGN
/bin/true
v=$(- getenv DD128_VALUE)
fail 1
EXIT { echo "$v" }'
[[ $rc = 1 && -z $out && -z $err ]]; chk migratea.19

# Changing disposition does not erase a previously received EXIT request.
run_sash '
str v=initial
signal 10 EXIT
signal 10 IGN
v=$(- getenv DD128_VALUE)
/bin/true
fail 1
EXIT { echo "$v" }'
[[ $err == *"signal checkpoint"* && $err == *"EXIT requires it"* ]]; chk migratea.20

run_sash '
int parent=$$
str v=initial
fn producer { /bin/kill -USR1 $parent; echo bad; return 7 }
signal 10 EXIT
producer | readline v
attest v [[ $v == allowed ]] || v=clean
EXIT { echo "exit:$v" }
ERR { - echo "err:${v:!}" }'
[[ $rc = 7 && $out = err:bad && -z $err ]]; chk sigguard.8

# Injection at the parent read is after the pipeline's pre-reader polls.
run_sash_under '
signal 10 EXIT
/bin/echo bad | readline v
echo "${v:!}"
fail 1
EXIT { int code=$?; echo "$code:completed" }
' strace -qq -o signal-read.trace -e trace=read -e inject=read:signal=SIGUSR1:when=1
[[ $rc = 138 && $out = 138:completed && -z $err ]] &&
    grep -q SIGUSR1 signal-read.trace; chk migratea.21

run_sash_under '
signal 10 EXIT
if /bin/true | readline v {
    attest v [[ -n $v ]]
    exit 0
} else {
    fail 1
}
EXIT { echo "$v" }
ERR { - echo explicit }
' strace -qq -o signal-transfer.trace -e trace=read -e inject=read:signal=SIGUSR1:when=1
[[ $rc = 1 && $out = explicit && -z $err ]] &&
    grep -q SIGUSR1 signal-transfer.trace; chk migratea.22

# The independent SSA gate must not allow a late attest of inherited input.
SASH_CFLAGS=--no-taint-cst run_sash '
v=$(- getenv DD128_VALUE)
fail 1
ERR {
    attest v [[ $v == allowed ]] || exit 1
    - echo "$v"
}'
[[ $err == *"cannot be attested without a fresh acquisition"* ]]; chk errstate.1

DD128_VALUE=allowed SASH_CFLAGS=--no-taint-cst run_sash '
v=$(- getenv DD128_VALUE)
fail 1
ERR {
    work=$(- getenv DD128_VALUE)
    attest work [[ $work == allowed ]] || work=clean
    - echo "$work:${v:!}"
}'
[[ $rc = 1 && $out = allowed:allowed && -z $err ]]; chk errstate.2

SASH_CFLAGS=--no-taint-cst run_sash '
argv a
fail 1
ERR {
    if attest item in a [[ -n $item ]] { - echo done } else { exit 1 }
}'
[[ $err == *"cannot be attested without a fresh acquisition"* ]]; chk errstate.3

SASH_CFLAGS=--no-taint-cst run_sash '
fn check { if attest item in A [[ -n $item ]] { - echo done } else { exit 1 } }
argv a
fail 1
ERR { check =a }'
[[ $err == *"cannot be attested without a fresh acquisition"* ]]; chk errstate.4

SASH_CFLAGS=--no-taint-cst run_sash '
str v=initial
signal 10 EXIT
v=$(- getenv DD128_VALUE)
/bin/true
fail 1
EXIT {
    attest v [[ $v == allowed ]] || v=clean
    echo "$v"
}'
[[ $err == *"cannot be attested without a fresh acquisition"* ]]; chk migratea.29

# Collection guards check the actual state after mutations.
run_sash '
fail 1
ERR {
   array a=(key value)
   unset a[1]
   map m = @{a:?odd}
   - echo "${m[key]}"
}'
[[ $rc = 1 && -z $out && -z $err && $rerr == *": odd" ]]; chk errmig.12

run_sash '
fail 1
ERR {
   array a=(x)
   unset a[0]
   - /bin/echo @{a:?empty}
}'
[[ $rc = 1 && -z $out && -z $err && $rerr == *": empty" ]]; chk errmig.13

run_sash '
fail 1
ERR {
   array a=(x)
   - match none "^x$" a
   - /bin/echo @{a:?empty}
}'
[[ $rc = 1 && $out = x && -z $err && -z $rerr ]]; chk fillmig.14

run_sash '
fail 1
ERR {
   v=$(arg 999 good)
   attest v [[ $v == good ]] || v=good
   - /bin/echo "$v"
}'
[[ $rc = 1 && $out = good && -z $err ]]; chk migratea.34

SASH_CFLAGS=--no-taint run_sash "fail 1; ERR {
   v=\$(arg 999 \$'x\\x00y')
   - /bin/echo \"\$v\"
}"
[[ $rc = 1 && -z $out && -z $err &&
   $rerr == *"argument contains a NUL byte"* ]]; chk errmig.14

# Implicit argv iteration is bounded by the compiler's loop guard.
run_sash '
fail 1
ERR {
   for v in $(argv 1) {
       attest v [[ $v == good ]] || v=good
       - /bin/echo "$v"
   }
}' good
[[ $rc = 1 && $out = good && -z $err ]]; chk migratea.36

# Failed capture setup never executes the body or completes the assignment.
run_sash_under '
str v=before
fn capture { /bin/echo unseen }
v=$(capture)
ERR { - echo "err:${v:!}" }
' strace -qq -o capture-memfd.trace -e trace=memfd_create \
   -e inject=memfd_create:error=EIO:when=1
[[ $rc = 1 && $out = err:before && -z $err &&
  $rerr == *"capture memfd_create"* ]] &&
   grep -q 'EIO.*INJECTED' capture-memfd.trace; chk errresource.1

run_sash_under '
str v=before
fn capture { /bin/echo unseen }
v=$(capture)
ERR { - echo "err:${v:!}" }
' strace -qq -o capture-dup.trace -e trace="$SASH_DUP_SYSCALL" \
   -e inject="$SASH_DUP_SYSCALL":error=EIO:when=1
[[ $rc = 1 && $out = err:before && -z $err &&
  $rerr == *"capture dup2"* ]] &&
   grep -q 'EIO.*INJECTED' capture-dup.trace; chk errresource.2

# A failed rewind preserves completed body writes, not a fabricated empty result.
run_sash_under '
str phase=before
str v=before
fn capture { phase=body; /bin/echo captured }
v=$(capture)
ERR { - echo "err:$phase:${v:!}" }
' strace -qq -o capture-seek.trace -e trace=lseek \
   -e inject=lseek:error=EIO:when=1
[[ $rc = 1 && $out = err:body:before && -z $err &&
  $rerr == *"capture seek"* ]] &&
   grep -q 'EIO.*INJECTED' capture-seek.trace; chk errresource.3

run_sash '
fail 1
ERR {
   array a=(good)
   a+=(also)
   - /bin/echo @{a:?empty}
}'
[[ $rc = 1 && $out = "good also" && -z $err ]]; chk migratea.37

DD128_VALUE=bad run_sash '
signal 10 EXIT
for v in $(argv 1) {
    if attest v [[ $v == allowed ]] {
        :
    } else {
        /bin/kill -USR1 $$
        v=clean
    }
    /bin/true
}
EXIT { echo "$v" }
' bad
[[ $rc = 138 && $out = clean && -z $err ]]; chk sigguard.11

# Disposal is not resolution (DD#128 rule 9): after the forced read, the
# loop header following the signal stays inside the deferral window.
DD128_VALUE=bad run_sash '
str v=initial
int n=0
signal 10 EXIT
while (( n < 1 )) {
    v=$(- getenv DD128_VALUE)
    (( n++ ))
    /bin/kill -USR1 $$
    _="${v:!}"
}
attest v [[ $v == allowed ]] || v=clean
/bin/true
EXIT { echo "$v" }
'
[[ $rc = 138 && $out = clean && -z $err ]]; chk sigguard.12

run_sash '
signal 10 EXIT
exit 0
EXIT { echo first; /bin/kill -USR1 $$; echo "$(signum):last" }
ERR { - echo unexpected }
'
[[ $rc = 0 && $out = $'first\n10:last' && -z $err ]]; chk sigguard.13

run_sash '
signal 10 EXIT
fail 7
EXIT { echo unexpected }
ERR { - echo first; - /bin/kill -USR1 $$; - echo "$(signum):last" }
'
[[ $rc = 7 && $out = $'first\n10:last' && -z $err ]]; chk migratea.38

# Startup dispatch needs neither a working heap nor an initialized main frame.
run_sash_under '
echo unseen
EXIT { echo wrong }
ERR { - echo startup }
' strace -qq -o startup-heap.trace -e trace=mmap \
    -e inject=mmap:error=ENOMEM:when=1
[[ $rc = 1 && $out = startup && -z $err && $rerr == *"heap mmap"* ]] &&
    grep -q 'ENOMEM.*INJECTED' startup-heap.trace; chk errresource.4

run_sash '
str phase=written
int n=9223372036854775807
(( n++ ))
EXIT { echo wrong }
ERR { int code=$?; - echo "$code:$phase:$n" }
'
[[ $rc = 2 && $out = 2:written:9223372036854775807 && -z $err &&
   $rerr == *"overflow"* ]]; chk errresource.5

# EXIT may fault into ERR; fresh buffered captures in either handler are private.
run_sash '
str phase=main
fn f { echo exit; :; }
EXIT {
    phase=$(f)
    int n=0
    int zero=0
    n=$(( n / zero ))
}
fn g { - echo err; :; }
ERR {
    int code=$?
    str report=$(g)
    - echo "$code:$phase:$report"
}
'
[[ $rc = 2 && $out = 2:exit:err && -z $err &&
   $rerr == *"division by zero"* ]]; chk errresource.6

SASH_CFLAGS=--heap-size=64K run_sash '
str v=before
fn fill {
    int n=0
    while (( n < 4096 )) {
        - echo 0123456789012345678901234567890123456789012345678901234567890123456789
        (( n++ ))
    }
}
v=$(fill)
EXIT { echo wrong }
fn f { - echo cleanup; :; }
ERR { str report=$(f); - echo "$v:$report" }
'
[[ $rc = 1 && $out = before:cleanup && -z $err &&
   $rerr == *"out of memory"* ]]; chk errresource.7

SASH_CFLAGS=--heap-size=64K run_sash '
fn fill {
    int n=0
    while (( n < 4096 )) {
        - echo 0123456789012345678901234567890123456789012345678901234567890123456789
        (( n++ ))
    }
}
fail 7
EXIT { echo wrong }
ERR { - echo attempted; str report=$(fill); - echo "$report" }
'
[[ $rc = 1 && $out = attempted && -z $err &&
   $rerr == *"out of memory"* ]]; chk migratea.39

# Declaration diagnostics must name the actual placement or migration rule.
run_sash 'END { echo old }'
[[ $rc != 0 && $err == *SB4054* && $err == *'`END` is removed'* &&
   $err == *'not automatically equivalent'* ]]; chk handler128.1

run_sash 'ERR { : }; ERR { : }'
[[ $rc != 0 && $err == *SB4055* && $err == *ERR* ]]; chk handler128.2

run_sash 'fn f { ERR { : } }; f'
[[ $rc != 0 && $err == *SB4054* && $err == *ERR* ]]; chk handler128.3

run_sash 'ERR {
fn cleanup { : }
cleanup
}'
[[ $rc != 0 && $err == *':2:1: error [SB5071]'* &&
   $err == *'Move `fn cleanup` to the top level.'* ]]; chk handler128.4

run_sash 'ERR { int n=5; - echo "${n:0:1}" }'
[[ $rc != 0 && $err == *SB4030* && $err == *'substring of int variable'* ]]; chk handler128.5

# Handler bodies get main's parse-time rejections (journal 702). The parser
# returned an EXIT/ERR body without `check_rejected`, so a foreign or retired
# `${…}` operator reached codegen as an ICE, and a backtick ran as text.
run_sash 'str x=hi
echo $x
EXIT { echo `date` }'
[[ $rc != 0 && -z $out && $err == *SB5076* &&
   $err == *'no backtick command substitution'* ]]; chk handler128.18

run_sash 'str x=hi
EXIT { echo ${x^^} }
echo $x'
[[ $rc != 0 && -z $out && $err == *SB4034* &&
   $err == *'the `^^` parameter operator'* && $err != *ICE* ]]; chk handler128.19

run_sash 'str x=hi
str y=x
echo $x $y
EXIT { echo ${!y} }'
[[ $rc != 0 && -z $out && $err == *SB4003* && $err == *'indirect expansion'* &&
   $err != *ICE* ]]; chk handler128.20

run_sash 'array s=(p q)
EXIT { /bin/echo ${s[@]} }
echo hi'
[[ $rc != 0 && -z $out && $err == *SB4038* && $err == *'array splat'* &&
   $err != *ICE* ]]; chk handler128.21

run_sash 'str x=hi
ERR { - echo ${x,,} }
echo $x
fail'
[[ $rc != 0 && -z $out && $err == *SB4034* &&
   $err == *'the `,,` parameter operator'* && $err != *ICE* ]]; chk handler128.22

run_sash 'str x=hi
EXIT { echo ${x&y} }
echo $x'
[[ $rc != 0 && -z $out && $err == *SB4047* &&
   $err == *'unrecognized content `&y`'* && $err != *ICE* ]]; chk handler128.23

# Selection uses the full integer and the cause, not the final exit byte.
run_sash 'fail 256
EXIT { echo wrong }
ERR { int code=$?; - echo "$code" }'
[[ $rc = 0 && $out = 256 && -z $err && -z $rerr ]]; chk migratea.40

run_sash 'fail 3
EXIT { echo wrong }'
[[ $rc = 3 && -z $out && -z $err && -z $rerr ]]; chk migratea.41

run_sash '- /bin/false
ERR { - echo wrong }'
[[ $rc = 1 && -z $out && -z $err && -z $rerr ]]; chk handler128.8

run_sash 'fail 3
EXIT { echo wrong }
ERR { - echo err; exit 0; - echo wrong }'
[[ $rc = 0 && $out = err && -z $err && -z $rerr ]]; chk migratea.42

run_sash 'EXIT { echo exit; exit 0; echo wrong }
ERR { - echo wrong }'
[[ $rc = 0 && $out = exit && -z $err && -z $rerr ]]; chk handler128.10

run_sash 'EXIT { echo exit; fail 9; echo wrong }
ERR { int code=$?; - echo "err:$code" }'
[[ $rc = 9 && $out = $'exit\nerr:9' && -z $err && -z $rerr ]]; chk migratea.43

DD128_VALUE=bad run_sash '
v=$(- getenv DD128_VALUE)
if attest v [[ $v == allowed ]] { : } else { exit 0 }
EXIT { echo "$v" }'
[[ $rc != 0 && $err == *'enters EXIT with unresolved `v`'* &&
   $err == *'EXIT requires it'* ]]; chk handler128.12

DD128_VALUE=allowed run_sash '
v=$(- getenv DD128_VALUE)
attest v [[ $v == allowed ]]
fail 1
ERR { - echo "$v" }'
[[ $rc != 0 && $err == *'ERR incoming `v` may be tainted'* &&
   $err == *'inherited data requires `:!`'* ]]; chk migratea.44

DD128_VALUE=allowed run_sash '
str v=initial
EXIT { v=$(- getenv DD128_VALUE); attest v [[ $v == allowed ]] }
ERR { - echo "$v" }'
[[ $rc != 0 && $err == *'ERR incoming `v` may be tainted'* ]]; chk handler128.14

# An uncalled function's refresh is no ERR input: SB5116 is the only error.
run_sash '
str v=clean
fn unused { v=$(- getenv DD128_VALUE); attest v [[ $v == allowed ]] }
fail 1
ERR { - echo "$v" }'
[[ $rc != 0 && -z $out && $err == *'3:1: error [SB5116] function `unused` is never called'* \
   && $(grep -oE 'SB[0-9]{4}' <<< "$err" | sort -u) = SB5116 ]]; chk migratea.45

# A false refresh path must not permit a late attest of inherited input.
run_sash '
v=$(- getenv DD128_VALUE)
fail 1
ERR {
    if [[ "$$" == impossible ]] { v=$(- getenv DD128_VALUE) }
    attest v [[ $v == allowed ]] || v=clean
    - echo "$v"
}'
[[ $rc != 0 && $err == *'ERR incoming `v` may be tainted'* ]]; chk migratea.46

# Heap-backed capture frames have no unrelated fixed nesting limit.
_captures='fn cap0 { - echo value; : }'
for (( _depth=1; _depth<=65; _depth++ )); do
    _captures+=$'\n'"fn cap$_depth { str v=\$(cap$((_depth-1))); - echo \"\$v\"; : }"
done
run_sash "$_captures
fail 1
ERR { str result=\$(cap65); - echo \"\$result\" }"
[[ $rc = 1 && $out = value && -z $err && -z $rerr ]]; chk migratea.47

# A second allocation fault after failed startup terminates ERR once.
run_sash_under '
fn f { - echo captured; :; }
ERR { - echo attempted; str report=$(f); - echo "$report" }
' strace -qq -o startup-second.trace -e trace=mmap \
    -e inject=mmap:error=ENOMEM:when=1
[[ $rc = 1 && $out = attempted && -z $err &&
   $rerr == *"heap mmap"* && $rerr == *"out of memory"* ]] &&
    grep -q 'ENOMEM.*INJECTED' startup-second.trace; chk errresource.10

# Faulting with both main and EXIT captures live must not divert ERR's output.
run_sash '
fn finish { exit 0; - echo unseen }
str pending=$(finish)
fn f { int n=1; int zero=0; n=$((n / zero)); echo "$n"; }
EXIT {
    str completed=$(f)
    echo "$completed"
}
fn g { - echo cleanup; :; }
ERR { str report=$(g); - echo "${pending:!}:$report" }
'
[[ $rc = 2 && $out = :cleanup && -z $err &&
   $rerr == *"division by zero"* ]]; chk errresource.11

run_sash 'pattern=$(- getenv DD128_PATTERN)
fail 1
ERR { - match x "${pattern:!}" }'
[[ $rc != 0 && $err == *SB5105* ]]; chk regextrust.22

run_sash 'pattern=$(- getenv DD128_PATTERN)
fail 1
ERR { str candidate=${pattern:!}; - match x "$candidate" }'
[[ $rc != 0 && $err == *SB5106* ]]; chk regexproof.50

run_sash 'fail 1; ERR {
    int index=-1
    v=$(- arg $index)
    attest v [[ $v == allowed ]] || v=clean
    - echo "$v"
}'
[[ $rc = 1 && -z $out && -z $err &&
   $rerr == *"argv index out of range (requested -1,"* ]]; chk errmig.15

run_sash 'fail 1; ERR {
    array a
    read a <in
    attest item in a [[ -n $item ]] || unset a
    echo "$(join a)"
}'
[[ $rc = 1 && $out = allowed && -z $err && -z $rerr ]]; chk errmig.16

run_sash 'fn acquire { - /bin/true }
fail 1
ERR {
    v=$(acquire)
    attest v [[ $v == allowed ]] || v=clean
    echo "$v"
}'
[[ $rc = 1 && $out = clean && -z $err && -z $rerr ]]; chk errmig.17

run_sash 'fail 1; ERR { exec /bin/true; echo wrong }'
[[ $rc = 0 && -z $out && -z $err && -z $rerr ]]; chk errmig.18

run_sash 'fail 1; ERR {
    array pairs=(key value)
    map values = @{pairs:?empty}
    if match x "^x$" { - echo "${values[key]}" }
}'
[[ $rc = 1 && $out = value && -z $err && -z $rerr ]]; chk migratea.53

run_sash '
fn check {
    if [[ "$$" == impossible ]] { argv A }
    if attest item in A [[ -n $item ]] { : } else { unset A }
}
argv a
fail 1
ERR { check =a }'
[[ $rc != 0 && $err == *'ERR incoming `a` may be tainted'* ]]; chk migratea.54

# Deliver SIGUSR1 during the next registration, before the acquisition.
DD128_VALUE=bad run_sash_under '
str v=initial
signal 10 EXIT
signal 12 FLAG
v=$(- getenv DD128_VALUE)
attest v [[ $v == allowed ]] || v=clean
/bin/true
EXIT { echo "$v" }
' strace -qq -o pre-acquire.trace -e trace=rt_sigaction \
    -e inject=rt_sigaction:signal=SIGUSR1:when=2
[[ $rc = 138 && $out = initial && -z $err && -z $rerr ]] &&
    grep -q 'rt_sigaction(SIGUSR2' pre-acquire.trace; chk sigguard.15

run_sash '
fn fault { int zero=0; int n=$((1 / zero)); - echo "$n" }
if fault | /bin/cat { : } else { : }
echo parent
EXIT { echo orderly }
ERR { - echo wrong }
'
[[ $rc = 0 && $out = $'parent\norderly' && -z $err &&
    $rerr == *"division by zero"* ]]; chk errresource.12

tally
