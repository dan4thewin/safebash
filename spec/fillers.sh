#!/bin/bash
# DD131 trial: complete batches append without replacing existing elements.
set -eu
. common.sh
setup fillers
plan=49
echo "1..$plan" >&3

set +e

run_sash 'array a=(old)
argv 1 a
attest v in a [[ -n $v ]]
echo "$(join a ,)"
argv 2 a
attest v in a [[ -n $v ]]
echo "$(join a ,)"' one two
[[ $rc = 0 && $out = $'old,one,two\nold,one,two,two' && -z $err && -z $rerr ]]; chk fillacc.1

run_sash 'map m=([first]=1 [second]=2); array a=(old)
keys m a
unset m[first]; m[third]=3
keys m a
echo "$(join a ,)"'
[[ $rc = 0 && $out = old,first,second,second,third && -z $err && -z $rerr ]]; chk fillacc.2

run_sash "array a=(old); read \$'one\\x00two\\x00' a; read '' a; echo \"\$(join a ,)\""
[[ $rc = 0 && $out = old,one,two && -z $err && -z $rerr ]]; chk fillacc.3

printf 'one\0two\0' > input
run_sash 'array a=(old)
if read a < input {
    attest v in a [[ -n $v ]]
    echo "data:$(join a ,)"
}
if read a < /dev/null {
    echo unexpected
} else {
    echo "eof:${a[0]:!},${a[1]:!},${a[2]:!}"
}'
[[ $rc = 0 && $out = $'data:old,one,two\neof:old,one,two' && -z $err && -z $rerr ]]; chk fillacc.4

run_sash 'array a=(old)
if match "12" "([0-9])([0-9])" a { echo "yes:$(join a ,)" }
if match no "^z" a { echo unexpected } else { echo "no:$(join a ,)" }'
[[ $rc = 0 && $out = $'yes:old,12,1,2\nno:old,12,1,2' && -z $err && -z $rerr ]]; chk fillacc.5

run_sash 'array a=(old)
if matchall ab12cd34 "[0-9]+" a { echo "yes:$(join a ,)" }
if matchall none "[0-9]+" a { echo unexpected } else { echo "no:$(join a ,)" }'
[[ $rc = 0 && $out = $'yes:old,12,34\nno:old,12,34' && -z $err && -z $rerr ]]; chk fillacc.6

run_sash 'argv 1 a; attest v in a [[ -n $v ]]
map m=([key]=value); keys m b
read "word" c
if match word "or" d { : }
if matchall none "[0-9]+" e { : }
echo "$(len a):$(join b):$(join c):$(join d):$(len e)"' argument
[[ $rc = 0 && $out = 1:key:word:or:0 && -z $err && -z $rerr ]]; chk fillacc.7

run_sash 'fn fill { read "next" A }; fn relay { fill =A }
array a=(old); relay =a; echo "$(join a ,)"'
[[ $rc = 0 && $out = old,next && -z $err && -z $rerr ]]; chk fillacc.8

run_sash 'array a=(first)
for v in @a {
    echo "$v"
    if [[ $v == first ]] { read "second" a }
}'
[[ $rc = 0 && $out = $'first\nsecond' && -z $err && -z $rerr ]]; chk fillacc.9

run_sash 'array a=(first); array _snapshot=(@a)
read "second" a
echo "$(join _snapshot ,)"; echo "$(join a ,)"'
[[ $rc = 0 && $out = $'first\nfirst,second' && -z $err && -z $rerr ]]; chk fillacc.10

run_sash "array a=(\$'a\\x00b' old); read \$'\\x00next\\x00' a
echo \"\$(strlen \${a[0]}):\$(len a):[\${a[2]}]:\${a[3]}\""
[[ $rc = 0 && $out = '3:4:[]:next' && -z $err && -z $rerr ]]; chk fillacc.11

run_sash 'array a=(one two three); unset a[1]; read "next" a
echo "${a[0]}:${a[2]}:${a[3]}:$(len a)"'
[[ $rc = 0 && $out = one:three:next:3 && -z $err && -z $rerr ]]; chk fillacc.12

run_sash 'int array n=(1 2 3); unset n[0]; n+=($((4)) 5)
echo "${n[1]}:${n[2]}:${n[3]}:${n[4]}"'
[[ $rc = 0 && $out = 2:3:4:5 && -z $err && -z $rerr ]]; chk fillacc.13

run_sash 'array a=(); a[10]=ten; read "next" a; read "" a
echo "${a[10]}:${a[11]}:$(len a)"'
[[ $rc = 0 && $out = ten:next:2 && -z $err && -z $rerr ]]; chk fillacc.14

run_sash 'array a=(); a[9223372036854775807]=last; read "" a
ERR { - echo "${a[9223372036854775807]}:$(len a)" }
read "next" a
echo unexpected'
[[ $rc = 2 && $out = last:1 && -z $err && $rerr == *"arithmetic overflow"* ]]; chk fillacc.15

run_sash 'argv 1 a
if attest v in a [[ $v == safe ]] { : } else { read "safe" a }
echo "$(join a ,)"' unsafe
[[ $rc != 0 && $err == *SB5089* ]]; chk fillacc.16

run_sash 'map m=([safe]=value); argv 1 a
if attest v in a [[ $v == safe ]] { : } else { keys m a }
echo "$(join a ,)"' unsafe
[[ $rc != 0 && $err == *SB5089* ]]; chk fillacc.17

run_sash 'argv 1 a
if attest v in a [[ $v == safe ]] { : } else { - match safe "safe" a }
echo "$(join a ,)"' unsafe
[[ $rc != 0 && $err == *SB5089* ]]; chk fillacc.18

run_sash "ERR { array a=(\$'a\\x00b'); read \"safe\" a; - /bin/echo @{a:-empty} }; fail 7"
[[ $rc = 1 && -z $out && -z $err &&
   $rerr == *"argument contains a NUL byte"* ]]; chk errmig.39

run_sash 'ERR { array a=(old); read "safe" a; - /bin/echo @{a:-empty} }; fail 7'
[[ $rc = 7 && $out = 'old safe' && -z $err && -z $rerr ]]; chk fillacc.20

run_sash 'fn writer { /bin/echo dirty }
writer | read a
argv 1 a
attest v in a [[ -n $v ]]
echo "$(join a ,)"
writer | read b
echo "${b[0]:!}"' safe
[[ $rc != 0 && $err == *SB5100* ]]; chk fillacc.21

SASH_CFLAGS=--no-taint-cst run_sash 'argv 1 a
if attest v in a [[ $v == safe ]] { : } else { read "safe" a }
echo "$(join a ,)"' unsafe
[[ $rc != 0 && $err == *tainted* ]]; chk fillacc.22

run_sash "array a=(); a[9223372036854775806]=old
ERR { - echo \"\${a[9223372036854775806]}:\${a[9223372036854775807]}:\$(len a)\" }
read \$'first\\x00second' a
echo unexpected"
[[ $rc = 2 && $out = old::1 && -z $err && $rerr == *"arithmetic overflow"* ]]; chk fillacc.23

printf -v batch 'new\\x00%.0s' {1..200}
SASH_CFLAGS=--heap-size=96K run_sash "array a=()
int i=0
while (( i < 400 )) { a+=(old); (( i++ )) }
ERR { - echo \"\${a[399]}:\${a[400]}:\$(len a)\" }
echo ready
read \$'$batch' a
echo unexpected"
[[ $rc != 0 && $out = $'ready\nold::400' && -z $err && $rerr == *40960* ]]; chk fillacc.24

run_sash 'array a=(); int i=-2; a[$i]=past; read "next" a
echo "${a[$i]}:${a[0]}:$(len a)"'
[[ $rc = 0 && $out = past:next:2 && -z $err && -z $rerr ]]; chk fillacc.25

run_sash 'array a=(); a[9223372036854775806]=old; read "new" a; read "" a
echo "${a[9223372036854775806]}:${a[9223372036854775807]}:$(len a)"'
[[ $rc = 0 && $out = old:new:2 && -z $err && -z $rerr ]]; chk fillacc.26

run_sash 'fn fill { argv 1 A; attest v in A [[ -n $v ]] }
argv 1 a
fill =a
echo "$(join a ,)"' data
[[ $rc != 0 && $err == *SB5088* ]]; chk fillacc.27

run_sash 'int array n=(1); n+=(word); echo "${n[1]}"'
[[ $rc != 0 && $err == *SB4030* && $err == *"non-numeric element"* ]]; chk fillacc.28

run_sash 'array a=(one two three); unset a[0]; a+=(four five)
echo "$(join a ,)"'
[[ $rc = 0 && $out = two,three,four,five && -z $err && -z $rerr ]]; chk fillacc.29

run_sash 'int array a=(99); a=(4 $((5)))
int map m=([old]=99); m=([new]=7)
echo "${a[0]}:${a[1]}:$(len a):${m[new]}:$(len m)"'
[[ $rc = 0 && $out = 4:5:2:7:1 && -z $err && -z $rerr ]]; chk fillacc.30

SASH_CFLAGS=--no-taint-cst run_sash 'argv 1 a
if attest v in a [[ $v == safe ]] { : } else { - match safe "safe" a }
echo "$(join a ,)"' unsafe
[[ $rc != 0 && $err == *tainted* ]]; chk fillacc.31

SASH_CFLAGS=--heap-size=256K run_sash 'array a
int i=0
while (( i < 1000 )) { a+=(left right); (( i++ )) }
echo "${a[0]}:${a[1999]}:$(len a)"'
[[ $rc = 0 && $out = left:right:2000 && -z $err && -z $rerr ]]; chk appendperf.1

run_sash "fn grow { read \$'new\\x00next' A }
array a=(zero one two)
unset a[2]; grow =a
echo \"\${a[2]}:\${a[3]}:\$(len a)\"
unset a[3]; unset a[2]; a[10]=ten; grow =a
echo \"\${a[10]}:\${a[11]}:\${a[12]}:\$(len a)\"
a=(); int neg=-2; a[\$neg]=negative; a[9223372036854775807]=last
unset a[9223372036854775807]; grow =a
echo \"\${a[\$neg]}:\${a[0]}:\${a[1]}:\$(len a)\"
unset a; grow =a
echo \"\${a[0]}:\${a[1]}:\$(len a)\"
unset a[0]; unset a[1]; grow =a
echo \"\${a[0]}:\${a[1]}:\$(len a)\""
[[ $rc = 0 && $out = $'new:next:4\nten:new:next:5\nnegative:new:next:3\nnew:next:2\nnew:next:2' && -z $err && -z $rerr ]]; chk appendperf.2

run_sash "fn grow { read \$'e\\x00f\\x00g\\x00h\\x00i\\x00j\\x00k\\x00l\\x00m\\x00n\\x00o\\x00p' A }
array a=(a b c d); array _snapshot=(@a)
for v in @a {
    echo \"\$v\"
    if [[ \$v == b ]] { unset a[2]; grow =a }
}
echo \"\$(join _snapshot ,):\$(len a)\""
[[ $rc = 0 && $out = $'a\nb\nd\ne\nf\ng\nh\ni\nj\nk\nl\nm\nn\no\np\na,b,c,d:15' && -z $err && -z $rerr ]]; chk appendperf.3

# The complete batch is ready before the destination's entry reservation fails.
printf -v batch 'new\\x00%.0s' {1..200}
SASH_CFLAGS=--heap-size=64K run_sash "array a=()
int i=0
while (( i < 400 )) { a+=(old); (( i++ )) }
ERR { - echo \"\${a[399]}:\${a[400]}:\$(len a)\" }
echo ready
read \$'$batch' a
echo unexpected"
[[ $rc = 1 && $out = $'ready\nold::400' && -z $err && $rerr == *"out of memory (requested 40960 bytes)"* ]]; chk appendperf.4

# ── Re-executed fill sites keep accumulating ─────────────────────────────
# An auto-declared ordinary target is empty before its first fill, and every
# later batch appends (DD131 rule 5). A global's own storage starts as that
# empty collection. The auto-declaration used to be lowered as an
# empty-table assignment at the fill site. That assignment re-ran on every
# loop iteration, and at the first fill after a function had filled the same
# global, discarding the earlier batches.

# fillacc.32 while body: each iteration appends one complete batch
run_sash 'int i=0
while (( i < 3 )) { (( i++ )); - match "a$i" "a([0-9])" m; write "$(len m) " }
echo "end=$(join m ,)"'
[[ $rc = 0 && $out = '2 4 6 end=a1,1,a2,2,a3,3' && -z $err && -z $rerr ]]; chk fillacc.32

# fillacc.33 until, C-style for, and a fill nested under `if` in a loop body
run_sash 'int i=0
until (( i == 2 )) { (( i++ )); - match "u$i" "u([0-9])" u }
for (( k = 1; k <= 2; k++ )) { - match "c$k" "c([0-9])" c }
int j=0
while (( j < 2 )) { (( j++ )); if (( j > 0 )) { - match "f$j" "f([0-9])" f } }
echo "$(join u ,) $(join c ,) $(join f ,)"'
[[ $rc = 0 && $out = 'u1,1,u2,2 c1,1,c2,2 f1,1,f2,2' && -z $err && -z $rerr ]]; chk fillacc.33

# fillacc.34 nested loops: inner-loop batches accumulate across outer iterations
run_sash 'int i=0
while (( i < 2 )) { (( i++ )); int j=0; while (( j < 2 )) { (( j++ )); - match "a$i$j" "a([0-9]+)" m } }
echo "$(join m ,)"'
[[ $rc = 0 && $out = 'a11,11,a12,12,a21,21,a22,22' && -z $err && -z $rerr ]]; chk fillacc.34

# fillacc.35 a fill in the loop condition, re-evaluated on every pass
run_sash 'int n=0
while match "a$n" "a([0-9])" m { n=$((n + 1)); if (( n == 3 )) { break } }
echo "$n $(join m ,)"'
[[ $rc = 0 && $out = '3 a0,0,a1,1,a2,2' && -z $err && -z $rerr ]]; chk fillacc.35

# fillacc.36 read's split form
run_sash 'int i=0
while (( i < 3 )) { (( i++ )); read "r$i" ARR }
echo "$(join ARR ,)"'
[[ $rc = 0 && $out = 'r1,r2,r3' && -z $err && -z $rerr ]]; chk fillacc.36

# fillacc.37 argv; each fill is attested before the next appends, since
# DD#128 rule 9 refuses an append to an undisposed acquisition
run_sash 'int n=0
while (( n < 3 )) { (( n++ )); argv 1 q; attest v in q [[ $v == zz ]] }
echo "$(join q ,)"' zz
[[ $rc = 0 && $out = 'zz,zz,zz' && -z $err && -z $rerr ]]; chk fillacc.37

# fillacc.38 keys
run_sash 'map t=([k]=v)
int i=0
while (( i < 3 )) { (( i++ )); keys t ks }
echo "$(join ks ,)"'
[[ $rc = 0 && $out = 'k,k,k' && -z $err && -z $rerr ]]; chk fillacc.38

# fillacc.39 matchall
run_sash 'int i=0
while (( i < 2 )) { (( i++ )); - matchall "a${i}a${i}" "a([0-9])" m }
echo "$(join m ,)"'
[[ $rc = 0 && $out = '1,1,2,2' && -z $err && -z $rerr ]]; chk fillacc.39

# fillacc.40 glob and rglob
mkdir -p fill-loop && : > fill-loop/x.fl && : > fill-loop/y.fl
run_sash 'int i=0
while (( i < 3 )) { (( i++ )); glob g "fill-loop/*.fl"; rglob r fill-loop "^x[.]fl$" }
echo "$(len g) $(len r)"'
[[ $rc = 0 && $out = '6 3' && -z $err && -z $rerr ]]; chk fillacc.40

# fillacc.41 a function's fills of an undeclared global survive the first
# top-level fill site, which used to empty it
run_sash 'fn f { - match "a$1" "a([0-9])" G }
f 1
f 2
- match "b1" "b([0-9])" G
echo "$(join G ,)"'
[[ $rc = 0 && $out = 'a1,1,a2,2,b1,1' && -z $err && -z $rerr ]]; chk fillacc.41

# fillacc.42 an EXIT handler's loop
run_sash 'EXIT { int j=0; while (( j < 2 )) { (( j++ )); - match "e$j" "e([0-9])" q }; echo "exit=$(join q ,)" }
echo main'
[[ $rc = 0 && $out = $'main\nexit=e1,1,e2,2' && -z $err && -z $rerr ]]; chk fillacc.42

# fillacc.43 a pipeline's reading loop
run_sash '/usr/bin/printf "p1\nq2\n" | while readline l {
  attest l [[ $l =~ ^[a-z][0-9]$ ]]
  - match "$l" "([a-z])([0-9])" m
  echo "in=$(join m ,)"
}'
[[ $rc = 0 && $out = $'in=p1,p,1\nin=p1,p,1,q2,q,2' && -z $err && -z $rerr ]]; chk fillacc.43

# fillacc.44 controls: a zero-trip loop leaves its target empty, and a
# leading-underscore scratch target is still constructed fresh per execution
run_sash 'int i=0
while (( i < 0 )) { - match "z1" "z([0-9])" z }
while (( i < 3 )) { (( i++ )); - match "a$i" "a([0-9])" _m; write "${_m[1]}:$(len _m) " }
echo "zero=$(len z)"'
[[ $rc = 0 && $out = '1:2 2:2 3:2 zero=0' && -z $err && -z $rerr ]]; chk fillacc.44

# fillacc.45 control: a function-private target accumulates within a call,
# and each call still starts a fresh private lifetime (DD86 rule 3)
run_sash 'fn f {
  int i=0
  while (( i < 2 )) { (( i++ )); - match "a$i" "a([0-9])" m }
  echo "$(join m ,)"
}
f
f'
[[ $rc = 0 && $out = $'a1,1,a2,2\na1,1,a2,2' && -z $err && -z $rerr ]]; chk fillacc.45

tally
