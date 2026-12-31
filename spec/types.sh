#!/bin/bash
# spec/types.sh — type system: strings, ints, arrays, maps, qualifiers
set -eu
. common.sh
setup types
plan=621
echo "1..$plan" >&3

set +e

# A require disposition keeps an integer subject's type in every context.
run_sash 'int n=5
int m=$n:?bad
m+=1
int zero=0
int kept=${zero:?bad}
echo "$m $kept"
exit ${n:?bad}'
[[ $rc = 5 && $out = '6 0' && -z $err && -z $rerr ]]; chk intdisp.1

run_sash 'int n=5
inferred=${n:?bad}
inferred+=1
echo "$inferred"'
[[ $rc = 0 && $out = 6 && -z $err && -z $rerr ]]; chk intdisp.2

run_sash 'int n=5
if [[ ${n:?bad} == 5 ]] { echo wrong }'
[[ $rc = 1 && $err == *SB4030* && $err == *'int value'* ]]; chk intdisp.3

# ... including a slot forwarded into a function a capture runs. intdisp.6
# replaces intdisp.4, whose capture body declared `inner` itself (DD#139).
run_sash 'fn bump {
int inner=${A[key]:?bad}
inner+=1
echo "$inner"
}
fn inspect {
int cell=${A[0]:?bad}
int array result=(${B[key]:?bad} ${A[0]:?bad})
str text=$(bump =B)
echo "$cell ${result[0]} ${result[1]} $text"
}
fn relay { inspect =A =B }
int array numbers=(5)
int map amounts=([key]=7)
relay =numbers =amounts'
[[ $rc = 0 && $out = '5 7 5 8' && -z $err && -z $rerr ]]; chk intdisp.6

run_sash 'fn inspect { str text=${A[key]:?bad}; echo "$text" }
int map amounts=([key]=7)
inspect =amounts'
[[ $rc = 1 && $err == *SB4030* && $err == *'cannot assign int value to string'* ]]; chk intdisp.5

# Checked types must be the types lowering uses, including collection slots
# and attest conversions (B1; the DD128 handler-typing prerequisite).
run_sash 'fn bump { x=${A[0]}; x+=1; echo "$x"; }
int array a=(5)
bump =a'
[[ $rc = 0 && $out = 6 && -z $err && -z $rerr ]]; chk typeflow.1

run_sash 's=5
attest s (( n = s ))
n+=1
echo "$n"'
[[ $rc = 0 && $out = 6 && -z $err && -z $rerr ]]; chk typeflow.2

# The normal body walk owns capture operands; a second pass must not
# report the same error again (B2).
run_sash 'int n=5
str s=$(toupper $n)
echo "$s"'
[[ $rc != 0 && $err == *SB4030* && $err == *toupper* && $(printf '%s\n' "$err" | grep -c SB4030) = 1 ]]; chk typeflow.3

# An attest conversion writes an int, but cannot retype an existing
# binding or make a later declaration cease to be a redeclaration (B4).
run_sash 's=5
str n=word
attest s (( n = s ))
echo "$n"'
[[ $rc != 0 && $err == *SB4030* && $err == *'`n`'* ]]; chk typeflow.4

run_sash 's=5
attest s (( n = s ))
int n=7
echo "$n"'
[[ $rc != 0 && $err == *':3:1: error [SB5082]'* && $err == *'`n`'* && $err == *'earlier binding (line 2)'* ]]; chk typeflow.5

run_sash 's=5
n=word
attest s (( n = s ))
echo "$n"'
[[ $rc != 0 && $err == *SB4030* && $err == *'`n`'* ]]; chk typeflow.6

# Handler bodies pass the complete checker (B5, DD128).
run_sash 'EXIT { int n=5; n+=1; echo "$n"; }'
[[ $rc = 0 && $out = 6 && -z $err && -z $rerr ]]; chk h128.typeflow.7

run_sash 'fn count -> int { return 7; }
EXIT {
v=$(count)
v+=1
echo "$v"
}'
[[ $rc = 0 && $out = 8 && -z $err && -z $rerr ]]; chk h128.typeflow.25

run_sash 'EXIT { int n=5; echo "${n:0:1}"; }'
[[ $rc != 0 && $err == *SB4030* && $err == *'substring of int variable'* ]]; chk h128.typeflow.9

run_sash 'EXIT { array a=(x); echo "${a[foo]}"; }'
[[ $rc != 0 && $err == *SB4030* && $err == *'indexed array'* ]]; chk h128.typeflow.10

run_sash 'EXIT { int n=5; [[ $n == 5 ]] && echo yes; }'
[[ $rc != 0 && $err == *SB4030* && $err == *'int value in a `[[ ]]` test, which compares strings'* ]]; chk h128.typeflow.11

# Global and inferred types do not depend on function-definition order or
# which side of a loop first mentions a variable (B6).
run_sash 'fn finish { exit $n; }
int n=0
finish
echo unreachable'
[[ $rc = 0 && -z $out && -z $err && -z $rerr ]]; chk typeflow.12

run_sash 'fn show { echo "${m[key]}"; }
map m=([key]=value)
show'
[[ $rc = 0 && $out = value && -z $err && -z $rerr ]]; chk typeflow.13

run_sash 'fn bad { n=word; }
int n=5
bad
echo "$n"'
[[ $rc != 0 && $err == *SB4030* && $err == *'cannot assign string value to int variable `n`'* ]]; chk typeflow.14

run_sash 'int i=0
while (( i < 2 )) {
  y=$z
  y+=1
  echo "$y"
  int z=1
  (( i++ ))
}'
[[ $rc = 0 && $out = $'1\n2' && -z $err && -z $rerr ]]; chk typeflow.15

# Int-function predicates are equally invalid in a function body, including
# one a capture runs. B7 pinned this for capture bodies, which DD#139 retired:
# typeflow.29 replaces typeflow.16's `if`, and functions.sh's 74.43 covers
# typeflow.17's `&&` operand.
run_sash 'fn value -> int { return 1; }
fn g { if value { echo bad; } }
x=$(g)
echo "$x"'
[[ $rc != 0 && $err == *':2:11: error [SB4030] int function `value` used in boolean context'* ]]; chk typeflow.29

run_sash 'fn value -> int { return 1; }
EXIT {
if value { echo bad; }
}'
[[ $rc != 0 && $err == *SB4030* && $err == *'int function `value` used in boolean context'* ]]; chk h128.typeflow.26

# An int collection's element type does not make the collection itself a
# legal scalar conversion target.
run_sash 'int array a=(1)
s=5
attest s (( a = s ))
echo $(len a)'
[[ $rc != 0 && $err == *SB4030* && $err == *'conversion target'* && $err == *'collection'* ]]; chk typeflow.19

run_sash 'fn leaf { x=${A[key]}; x+=1; echo "$x"; }
fn relay { leaf =A; }
int map m=([key]=5)
relay =m'
[[ $rc = 0 && $out = 6 && -z $err && -z $rerr ]]; chk typeflow.20

# Collection signatures include cleanup calls, sharing the same globals
# as the main body. Function definitions remain program-top-level only.
run_sash 'fn bump { x=${A[0]}; x+=1; echo "$x"; }
EXIT {
int array a=(5)
bump =a
}'
[[ $rc = 0 && $out = 6 && -z $err && -z $rerr ]]; chk h128.typeflow.27

run_sash 'int map m=([key]=5)
fn leaf { x=${A[key]}; x+=1; echo "$x"; }
fn relay { leaf =A; }
EXIT {
relay =m
}'
[[ $rc = 0 && $out = 6 && -z $err && -z $rerr ]]; chk h128.typeflow.28

run_sash 'fn show { echo "${A[0]}"; }
int array a=(5)
show =a
EXIT { array b=(word); show =b; }'
[[ $rc != 0 && $err == *SB4030* && $err == *'collection slot `A` has conflicting types'* && $err == *'int array'* && $err == *'string array'* ]]; chk h128.typeflow.23

run_sash 'fn bump { x=${A[key]}; x+=1; echo "$x"; }
fn caller { bump =m; }
EXIT { int map m=([key]=5); caller; }'
[[ $rc = 0 && $out = 6 && -z $err && -z $rerr ]]; chk h128.typeflow.24

# Array literals may put each element, including the final one, on its own line.
run_sash 'array a=(
one
two
)
echo $(join a)'
[[ $rc = 0 && $out = "one two" && -z $err ]]; chk alayout.1

# Default-type checks must descend into a parameter expansion's cell index.
run_sash 'array a=(x); int i=0; echo ${a[${i:-oops}]:!}'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *default* ]]; chk alayout.2

# dflt.1 …and into a slurped file path. The check stopped short of the path,
#        and the string default PANICKED the SSA lowering (journal 726).
run_sash 'int n=0; y=$(<${n:-hello}); echo "${y:!}"'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *'default for int `n`'* ]]; chk dflt.1

# --- (( … )) and the arithmetic roots: three walks that missed (journal 726) ---
# `direct_exprs` yields nothing for a `(( … ))` test, so a walk composed from it
# and `walk_expr_tree` never saw the test's `${…}` imports; the `$(( … ))`
# spelling was rejected all along. Separately, the int-default walk stopped at
# arithmetic while the arithmetic check looked only at roots, so a default
# nested in a root's cell index was checked in neither spelling.

# aseam.1 SB5079 through a (( )) test: compiled clean and segfaulted. Once only.
run_sash 'str s=x; map m=([p]=5); (( ${m[@s]:-0} > 1 )) && echo y'
[[ $rc != 0 && -z $out && $err == *SB5079* && $(grep -c SB5079 <<<"$err") = 1 ]]; chk aseam.1

# aseam.2 SB5039 through a (( )) test: the unchecked `len` operand ICE'd in codegen
run_sash 'array a=(5 6); (( ${a[$(len nosuch)]:-0} > 1 )) && echo y'
[[ $rc != 0 && -z $out && $err == *SB5039* && $err == *'`len nosuch`'* ]]; chk aseam.2

# aseam.3 an int default in a root's quoted map key, (( )): ICE'd in lowering
run_sash 'int n=0; map m=([p]=5); (( ${m["${n:-hello}"]:-0} > 1 )) && echo y'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *'default for int `n`'* ]]; chk aseam.3

# aseam.4 an int default in a root's array index, $(( )): ICE'd in lowering
run_sash 'int n=0; array a=(5 6); echo $(( ${a[${n:-hello}]:-0} + 1 ))'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *'default for int `n`'* ]]; chk aseam.4

# aseam.5 control: a literal int default in a root's map key applies (key 7)
run_sash 'int n=0; map m=([7]=5); echo $(( ${m["${n:-7}"]:-0} + 1 ))'
[[ $rc = 0 && $out = 6 && -z $err ]]; chk aseam.5

# aseam.6 control: a literal int default in a root's array index, (( ))
run_sash 'int n=0; array a=(5 6); (( ${a[${n:-1}]:-0} > 1 )) && echo y'
[[ $rc = 0 && $out = y && -z $err ]]; chk aseam.6

# aseam.7 control: a known `len` operand in a (( )) test's cell index
run_sash 'array a=(5 6 7); if (( ${a[$(len a)]:-9} > 8 )); then echo y; fi'
[[ $rc = 0 && $out = y && -z $err ]]; chk aseam.7

# --- DD#0 (implicit): bash control-flow constructs must apply
# compile-time analyses uniformly. A type error at top level must
# still fire when the same statement is wrapped in a block, List
# (&&/||), Pipeline, etc. Regression for journal 056.

# 0.1 type-check descends into a `cmd && { … }` block (once a `{ … }` group,
# now retired). Asserts the specific code: this read `-n $err`, which would
# keep passing on an unrelated *parse* error, and briefly did while the group
# surface was being reworked.
run_sash 'int x=5
/bin/true && { x=hello; }'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 0.1

# 0.2 type-check descends into left side of `&&`
run_sash 'int x=5
x=hello && /bin/true'
[[ $rc != 0 && -z $out && -n $err ]]; chk 0.2

# 0.3 type-check descends into right side of `&&`
run_sash 'int x=5
/bin/true && x=hello'
[[ $rc != 0 && -z $out && -n $err ]]; chk 0.3

# 0.4 type-check descends into pipeline stages
run_sash 'int x=5
x=hello | /bin/cat'
[[ $rc != 0 && -z $out && -n $err ]]; chk 0.4

# 12.1 string length ($(strlen x); the ${#x} sugar is retired — DD#75 §4)
run_sash 'x="hello"; echo $(strlen $x)'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk 12.1

# 12.2 null-terminated for C interop
run_sash 'x="hello"; /usr/bin/printf "%s\n" "$x"'
[[ $rc = 0 && $out = "hello" && -z $err ]]; chk 12.2

# 12.3 O(1) length — $(strlen x) is a counted-string read, no scan
run_sash 'x="hello world test"; echo $(strlen $x)'
[[ $rc = 0 && $out = "16" && -z $err ]]; chk 12.3

# 12.4 string interpolation in assignment (Concat in value position): the c
# backend lowers it via sash_concat.
run_sash 'b=world; a=hello$b; echo $a'
[[ $rc = 0 && $out = "helloworld" && -z $err ]]; chk 12.4

# 16.1 int stores machine-width
run_sash 'int x=9223372036854775807; echo $x'
[[ $rc = 0 && $out = "9223372036854775807" && -z $err ]]; chk 16.1

# 16.2 fn -> int return type, captured via $(( )) sexpr (DD#58)
run_sash 'fn add -> int { return $(( ${1:?} + ${2:?} )); }
int x=$(( (add 3 4) ))
echo "$x"'
[[ $rc = 0 && $out = "7" && -z $err ]]; chk 16.2

# 16.3 no implicit int-to-string conversion
run_sash 'int x=5; x="hello"'
[[ $rc != 0 && -z $out && -n $err ]]; chk 16.3

# 30.1 no implicit string-to-int
run_sash 'x="hello"; int y=$x'
[[ $rc != 0 && -z $out && -n $err ]]; chk 30.1

# 30.2 $(( )) is explicit string-to-int — DD#77 D1: the bare string operand
# now needs a disposition (`${x:?…}` validates + converts).
run_sash 'x="42"; int y=$(( ${x:?nan} )); echo $y'
[[ $rc = 0 && $out = "42" && -z $err ]]; chk 30.2

# 30.3 x=5 is a string (one byte long)
run_sash 'x=5; echo $(strlen $x)'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk 30.3

# 30.4 int x=5 required for integer
run_sash 'int x=5; echo $(( x + 1 ))'
[[ $rc = 0 && $out = "6" && -z $err ]]; chk 30.4

# 30.5 DD#30-refine: reassigning a bare numeric literal to an already-int var
# is accepted (aligns `x=5` with `int x=5` once x is known int).
run_sash 'int x=0; x=5; echo $x'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk 30.5
# 30.6 negative literal to known-int
run_sash 'int x=0; x=-3; echo $x'
[[ $rc = 0 && $out = "-3" && -z $err ]]; chk 30.6
# 30.7 += bare literal to known-int (arith add)
run_sash 'int x=4; x+=3; echo $x'
[[ $rc = 0 && $out = "7" && -z $err ]]; chk 30.7
# 30.8 DD#76 int-collection cell accepts a bare numeric literal (like init).
run_sash 'int array a=(1 2); a[1]=99; echo ${a[1]}'
[[ $rc = 0 && $out = "99" && -z $err ]]; chk 30.8
# 30.9 boundary: a bare arith EXPRESSION (not a literal) still needs $(( ))
run_sash 'int x=0; x=5+1'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 30.9
# 30.10 a NEW (untyped) var stays a string — `y=5` is not int (DD#30 unchanged)
run_sash 'y=5; int z=$y'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 30.10
# 30.11 scalar string `+=` accumulates ("abcd", not a plain set).
run_sash 's=ab; s+=cd; echo $s'
[[ $rc = 0 && $out = "abcd" && -z $err ]]; chk 30.11

# 33.1 indexed array integer keys
run_sash 'array a=(one two three); echo ${a[1]}'
[[ $rc = 0 && $out = "two" && -z $err ]]; chk 33.1

# 33.2 map string keys
run_sash 'map m=([name]=Alice); echo ${m[name]}'
[[ $rc = 0 && $out = "Alice" && -z $err ]]; chk 33.2

# 33.3 string key on array → compile error
run_sash 'array a=(one two); echo ${a[foo]}'
[[ $rc != 0 && -z $out && -n $err ]]; chk 33.3

# 33.4 integer key on map → compile error
run_sash 'map m=([a]=1); echo ${m[0]}'
[[ $rc != 0 && -z $out && -n $err ]]; chk 33.4

# 33.5 dynamic integer index ${a[$i]} expands the variable (read)
run_sash 'array a=(x y z); int i=1; echo ${a[$i]}'
[[ $rc = 0 && $out = "y" && -z $err ]]; chk 33.5

# 33.6 dynamic string key ${m[$k]} expands the variable (read)
run_sash 'map m=([a]=1 [b]=2); k=b; echo ${m[$k]}'
[[ $rc = 0 && $out = "2" && -z $err ]]; chk 33.6

# 33.14 non-brace dynamic integer index $a[$i] reads like ${a[$i]} (decision B,
# 2026-06-21 — deliberately diverging from bash, where $a[$i] is ${a[0]} plus
# literal "[$i]").
run_sash 'array a=(x y z); int i=2; echo $a[$i]'
[[ $rc = 0 && $out = "z" && -z $err ]]; chk 33.14

# 33.15 non-brace dynamic string key $m[$k] reads like ${m[$k]}
run_sash 'map m=([a]=1 [b]=2); k=b; echo $m[$k]'
[[ $rc = 0 && $out = "2" && -z $err ]]; chk 33.15

# 33.7 dynamic index assignment a[$i]=v (write, indexed)
run_sash 'array a=(x y z); int i=1; a[$i]=ZZ; echo ${a[1]}'
[[ $rc = 0 && $out = "ZZ" && -z $err ]]; chk 33.7

# 33.8 dynamic key assignment m[$k]=v (write, map)
run_sash 'map m=([a]=1); k=b; m[$k]=2; echo ${m[b]}'
[[ $rc = 0 && $out = "2" && -z $err ]]; chk 33.8

# 33.11 bare string-key ASSIGNMENT on an indexed array → compile error
# (subscript-sigil invariant, DD#75 §4: enforce on write as on read 33.3)
run_sash 'array a=(x y z); a[i]=Q; echo ${a[0]}'
[[ $rc != 0 && -z $out && -n $err ]]; chk 33.11
# 33.12 literal + sigilled index assignments still work (not over-rejected)
run_sash 'array a=(x y z); int i=1; a[$i]=P; a[2]=Q; echo ${a[$i]}${a[2]}'
[[ $rc = 0 && $out = "PQ" && -z $err ]]; chk 33.12

# 33.9 flat map literal map m=(a 1 b 2) → reject; require [k]=v form
run_sash 'map m=(a 1 b 2); echo ${m[a]}'
[[ $rc != 0 && -z $out && $err == *SB4031* ]]; chk 33.9

# 33.10 keys + dynamic subscript idiom iterates key/value pairs
run_sash 'map m=([a]=1 [b]=2); for k in $(keys m); do echo "$k=${m[$k]}"; done'
[[ $rc = 0 && $out = $'a=1\nb=2' && -z $err ]]; chk 33.10

# 35.1 stackable: const int (DD#86: `local` axis retired; a fn-local const int)
run_sash 'fn f { const int x=5; echo $x; }; f'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk 35.1

# 35.2 const on array → compile error
run_sash 'const array a=(1 2 3)'
[[ $rc != 0 && -z $out && -n $err ]]; chk 35.2

# 35.3-35.9 SB4044: a const/readonly variable cannot be reassigned. Validate
# rejects every write channel, after bindings resolve and independent of
# textual order; lowering's `VersionState::define` only ICEs if one ever
# slips past it. Front-end rejects — all modes.
# 35.3 plain reassignment
run_sash 'const x=1; x=2'
[[ $rc != 0 && -z $out && $err == *SB4044* ]]; chk 35.3
# 35.4 append (+=)
run_sash 'const x=1; x+=2'
[[ $rc != 0 && -z $out && $err == *SB4044* ]]; chk 35.4
# 35.5 arithmetic increment `(( x++ ))`
run_sash 'const x=1; (( x++ ))'
[[ $rc != 0 && -z $out && $err == *SB4044* ]]; chk 35.5
# 35.6 arithmetic assignment `(( x=… ))`
run_sash 'const x=1; (( x=5 ))'
[[ $rc != 0 && -z $out && $err == *SB4044* ]]; chk 35.6
# 35.7 re-declaration of a const is SB5049, not SB4044. The user did not
# reassign anything, so "cannot be reassigned" described the wrong act; this
# is one name declared twice in one scope (DD#86), which is what SB5049 says.
# Both codes used to fire. SB4044 still covers a bare `x=2` (35.3).
run_sash 'const x=1; const x=2'
[[ $rc != 0 && -z $out && $err == *SB5049* && $err != *SB4044* ]]; chk 35.7
# 35.8 `readline` into a const: validate covers this channel like the others
# (it used to reach the lowering backstop, which reported 1:1; constw.1-2)
run_sash 'const x=1; readline x'
[[ $rc != 0 && -z $out && $err == *SB4044* ]]; chk 35.8
# 35.9 no false positive: declaring then reading a const is fine
run_sash 'const x=1; echo $x'
[[ $rc = 0 && $out = 1 && -z $err ]]; chk 35.9

# Every channel that writes a const is SB4044 at the
# writing statement (batch-531 F13). Validate used to enumerate only some
# channels and walk in textual order; the rest reached a lowering backstop
# that reported 1:1, or nothing caught them at all (constw.8).

# constw.1 a reader stage writes the const
run_sash 'const x=1
echo x | readline x
echo "$x"'
[[ $rc != 0 && -z $out && $err == *':2:10: error [SB4044]'* ]]; chk constw.1

# constw.2 the same inside a function, writing a global const
run_sash 'const s=a
fn f {
  echo x | readline s
}
f
echo "$s"'
[[ $rc != 0 && -z $out && $err == *':3:12: error [SB4044]'* ]]; chk constw.2

# constw.3 a `for` variable
run_sash 'const i=1
for i in a b {
  echo "$i"
}'
[[ $rc != 0 && -z $out && $err == *':2:1: error [SB4044]'* ]]; chk constw.3

# DD86: validating unchanged bytes is not a write (retires constw.4).
export CONST_VALUE=007 CONST_BAD=bad
run_sash 'const h=$(- getenv CONST_VALUE)
attest h [[ $h =~ ^[0-9]+$ ]]
echo "$h"'
[[ $rc = 0 && $out = 007 && -z $err && -z $rerr ]]; chk constval.1

# constw.5 an attest conversion's target
run_sash 'const n=1
s=$(- getenv X)
attest s (( n = s ))
echo "$n"'
[[ $rc != 0 && -z $out && $err == *':3:1: error [SB4044]'* ]]; chk constw.5

# constw.6 a collection fill is a write too, so it is SB4044 like the rest;
# it used to be the type mismatch SB4030
run_sash 'const x=1
map m=([k]=v)
keys m x
echo "$x"'
[[ $rc != 0 && -z $out && $err == *':3:1: error [SB4044]'* \
   && $err != *SB4030* ]]; chk constw.6

# constw.7 a fill in a function defined before the const
run_sash 'fn f { match abc b x; echo "${x[0]}" }
const x=1
f
echo "$x"'
[[ $rc != 0 && -z $out && $err == *':1:8: error [SB4044]'* ]]; chk constw.7

# constw.8 a write in a function defined before the const; nothing caught it
run_sash 'fn f { x=2 }
const x=1
echo "$x"'
[[ $rc != 0 && -z $out && $err == *':1:8: error [SB4044]'* ]]; chk constw.8

# constw.9-constw.18: a const is bound once per entry to its scope, so none
# of these reassigns one. Each used to be a false SB4044.

# constw.9 two functions, each with its own local `x`
run_sash 'fn f {
  const x=1
  echo "$x"
}
fn g {
  x=2
  echo "$x"
}
f
g'
[[ $rc = 0 && $out = $'1\n2' && -z $err ]]; chk constw.9

# constw.11 a const in a self-tail-calling function, bound once per iteration
run_sash 'fn f {
  const x=$1
  echo "$x"
  if [[ $x != ccc ]] {
    return f "${x}c"
  }
}
f c'
[[ $rc = 0 && $out = $'c\ncc\nccc' && -z $err ]]; chk constw.11

# constw.12 a const in an `if` body, merged with the path that skips it
run_sash 's=a
if [[ $s == a ]] {
  const x=1
  echo "$x"
}
echo done'
[[ $rc = 0 && $out = $'1\ndone' && -z $err ]]; chk constw.12

# constw.13 the same in an `else` body
run_sash 's=b
if [[ $s == a ]] {
  echo yes
} else {
  const x=1
  echo "$x"
}
echo done'
[[ $rc = 0 && $out = $'1\ndone' && -z $err ]]; chk constw.13

# constw.14 a function whose output is redirected
run_sash 'fn f {
  const x=1
  echo "$x"
}
f >constw.out
/bin/cat constw.out'
[[ $rc = 0 && $out = 1 && -z $err ]]; chk constw.14

# constw.15 the `else` of an attest condition
run_sash 's=$(/bin/echo a)
if attest s [[ $s == a ]] {
  echo "$s"
} else {
  const x=1
  echo "no $x"
  s=other
}
echo "$s done"'
[[ $rc = 0 && $out = $'a\na done' && -z $err ]]; chk constw.15

# constw.16 an int function's tail call, which loops
run_sash 'fn descend -> int {
const k=$1
int n=$((${1:?}))
echo "k=$k" >&2
if (( n == 0 )) { return 7 }
int next=$((n - 1))
return $(descend $next)
}
echo $(descend 2)'
[[ $rc = 0 && $out = 7 && $rerr = $'k=2\nk=1\nk=0' && -z $err ]]; chk constw.16

# constw.17 a self-tail-calling function run as a capture
run_sash 'fn f {
  const k=$1
  if [[ $k != ccc ]] {
    return f "${k}c"
  }
  echo "$k"
}
str s=$(f c)
echo "s=${s:!}"'
[[ $rc = 0 && $out = s=ccc && -z $err ]]; chk constw.17

# constw.18 the same run as a background job
run_sash 'fn f {
  const k=$1
  if [[ $k != ccc ]] {
    return f "${k}c"
  }
  echo "$k"
}
f c &
- wait'
[[ $rc = 0 && $out = ccc && -z $err ]]; chk constw.18

# constw.19 constw.16 with the tail call suppressed. That once lowered a second,
# suppressed specialization of the loop; `-` on a capture that binds an
# `-> int` function's int now has nothing to discard (SB4076, DD#55
# 2026-10-29), so the spelling is rejected and the specialization is gone.
run_sash 'fn descend -> int {
const k=$1
int n=$((${1:?}))
echo "k=$k" >&2
if (( n == 0 )) { return 7 }
int next=$((n - 1))
return $(- descend $next)
}
echo $(descend 2)'
[[ $rc != 0 && -z $out && $err == *':7:8: error [SB4076]'* \
   && $err == *"binds the int that function 'descend' returns"* ]]; chk constw.19

# constw.20-constw.21: a const bound in a dispatch's default arm, merged with
# the arms that skip it. Each used to be a false SB4044: the merge keeps the
# default arm's versions, so its phi looked like a second binding of the const.

# constw.20 the default arm is not taken
run_sash 'x=foo
[[ $x == foo { echo a; }
   || { const y=1; echo "c$y"; } ]]
echo done'
[[ $rc = 0 && $out = $'a\ndone' && -z $err ]]; chk constw.20

# constw.21 the default arm is taken
run_sash 'x=zzz
[[ $x == foo { echo a; }
   || { const y=1; echo "c$y"; } ]]
echo done'
[[ $rc = 0 && $out = $'c1\ndone' && -z $err ]]; chk constw.21

# Const validation also accepts clean subjects and shorthand predicates.
run_sash 'const text=abc
attest text p?
echo "$text"'
[[ $rc = 0 && $out = abc && -z $err && -z $rerr ]]; chk constval.2

# Conversion validates the source without changing its bytes or string type.
run_sash 'const text=$(- getenv CONST_VALUE)
attest text (( number = text ))
echo "$text:$number"
echo "$(strlen "$text")"'
[[ $rc = 0 && $out = $'007:7\n3' && -z $err && -z $rerr ]]; chk constval.3

# A terminating failure arm permits the ordinary const's successful merge.
run_sash 'const text=$(- getenv CONST_VALUE)
if attest text [[ $text == 007 ]] {
  echo "ok:$text"
} else { exit 8 }
echo "after:$text"'
[[ $rc = 0 && $out = $'ok:007\nafter:007' && -z $err && -z $rerr ]]; chk constval.4

# Negation swaps the successful conversion arm, not the source's constness.
run_sash 'const text=$(- getenv CONST_VALUE)
if ! attest text (( number = text )) { exit 8 } else {
  (( number += 1 ))
  echo "$text:$number"
}
echo "$text"'
[[ $rc = 0 && $out = $'007:8\n007' && -z $err && -z $rerr ]]; chk constval.5

run_sash 'const text=$(- getenv CONST_VALUE)
attest text i? || exit 9
echo "$text"'
[[ $rc = 0 && $out = 007 && -z $err && -z $rerr ]]; chk constval.6

# Retags do not stop ordinary body entry or self-tail entry constructing a const.
run_sash 'fn again {
  const text=$1
  attest text -n
  echo "$text"
  if [[ $text != xx ]] { return again "${text}x" }
}
again x
again xx'
[[ $rc = 0 && $out = $'x\nxx\nxx' && -z $err && -z $rerr ]]; chk constval.7

# Sibling functions retain distinct lexical const identities. constval.18
# replaces constval.8, whose sibling captures declared `text` in their own
# bodies (DD#139).
run_sash 'fn first_text {
  const text=$(- getenv CONST_VALUE)
  attest text i?
  echo "$text"
}
fn second_text {
  const text=$(- getenv CONST_VALUE)
  attest text -n
  echo "$text"
}
first=$(first_text)
second=$(second_text)
echo "$first:$second"'
[[ $rc = 0 && $out = 007:007 && -z $err && -z $rerr ]]; chk constval.18

run_sash 'const text=$(- getenv CONST_BAD)
attest text i?
echo "$text"'
[[ $rc = 1 && -z $out && -z $err &&
   $rerr == *"attest: text = 'bad' failed the gate"* ]]; chk constval.9

# Failed validation preserves the candidate and still requires a forced read.
run_sash 'const text=$(- getenv CONST_BAD)
if attest text i? { echo "good:$text" } else {
  echo "rejected:${text:!}"
  exit 6
}'
[[ $rc = 6 && $out = rejected:bad && -z $err && -z $rerr ]]; chk constval.10

# Only the actual write is SB4044, not the preceding value-preserving attest.
run_sash 'const text=$(- getenv CONST_VALUE)
attest text i?
text=changed
echo "$text"'
[[ $rc != 0 && -z $out && $err == *':3:1: error [SB4044]'*
   && $err != *':2:1: error [SB4044]'* ]]; chk constval.11

# A conversion's const source is legal; its const target is still a real write.
run_sash 'const number=0
const text=$(- getenv CONST_VALUE)
attest text (( number = text ))
echo "$text:$number"'
[[ $rc != 0 && -z $out && $err == *':3:1: error [SB4044]'*
   && $(printf '%s\n' "$err" | grep -cF '[SB4044]') = 1 ]]; chk constval.12

run_sash 'const text=$(- getenv CONST_BAD)
if attest text i? {
  echo "$text"
} else {
  text=0
}
echo "$text"'
[[ $rc != 0 && -z $out && $err == *':5:3: error [SB4044]'*
   && $err != *':2:4: error [SB4044]'* ]]; chk constval.13

# Constness supplies neither adjacency nor permission to attest received taint.
run_sash 'const text=$(- getenv CONST_VALUE)
echo intervening
attest text i?
echo "$text"'
[[ $rc != 0 && -z $out && $err == *SB5088* && $err != *SB4044* ]]; chk constval.14

run_sash 'fn check { attest text i? }
const text=$(- getenv CONST_VALUE)
check
echo "$text"'
[[ $rc != 0 && -z $out && $err == *SB5088* && $err != *SB4044* ]]; chk constval.15

# Ordinary consts do not acquire scratch's unresolved-fall-through exception.
run_sash 'const text=$(- getenv CONST_VALUE)
if attest text i? { echo "$text" }'
[[ $rc != 0 && -z $out && $err == *SB5089* && $err != *SB4044* ]]; chk constval.16

run_sash 'const text=$(- getenv CONST_BAD)
if attest text i? { echo "$text" } else {
  echo "$text"
  exit 6
}'
[[ $rc != 0 && -z $out && $err == *SB5020* && $err != *SB4044* ]]; chk constval.17

# DD#36 (fixed-point dtoi/itod) is SUPERSEDED — the pair was dropped as YAGNI
# (DG 2026-09-13). They are now ordinary unknown tokens: SB5011 everywhere, with
# no removed-builtin special case. 36.2/36.3 retired with them.
# 36.1 dtoi is gone — an unknown command, in every position
run_sash 'int x=$(dtoi 2 "3.14"); echo $x'
[[ $rc != 0 && -z $out && $err == *SB5011* ]]; chk 36.1

# 36.4 itod likewise — value position and statement position alike
run_sash 'int x=314; echo $(itod 2 $x)'
[[ $rc != 0 && -z $out && $err == *SB5011* ]]; chk 36.4

# 36.5 $(len arr) is int-typed — assignable to an int var (was wrongly typed
#      string → SB4030). len yields an array's element count.
run_sash 'array a=(x y z); int n=$(len a); echo $n'
[[ $rc = 0 && $out = "3" && -z $err ]]; chk 36.5

# 36.6 $(epochseconds) is int-typed too.
run_sash 'int n=$(epochseconds); echo $((n > 0))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk 36.6

# 36.7 a string-returning value function stays string: `int n=$(toupper s)` is
#      still a type error (SB4030) — the int whitelist wasn't over-broadened.
run_sash 'int n=$(toupper hi)'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 36.7

# 41.1 array declaration
run_sash 'array arr=(a b c); echo ${arr[0]}'
[[ $rc = 0 && $out = "a" && -z $err ]]; chk 41.1

# 41.2 map declaration
run_sash 'map m=([k]=v); echo ${m[k]}'
[[ $rc = 0 && $out = "v" && -z $err ]]; chk 41.2


# --- DD#58 integer function capture syntax ---

# 58.1 $((f)) captures zero-arg -> int function
run_sash 'fn f -> int { return 42; }
int x=$((f))
echo "$x"'
[[ $rc = 0 && $out = "42" && -z $err ]]; chk 58.1

# 58.2 $(( (add a b) )) sexpr call with args
run_sash 'fn add -> int { return $(( ${1:?} + ${2:?} )); }
int x=$(( (add 3 4) ))
echo "$x"'
[[ $rc = 0 && $out = "7" && -z $err ]]; chk 58.2

# 58.3 nested sexpr calls
run_sash 'fn dbl -> int { return $(( ${1:?} * 2 )); }
fn add -> int { return $(( ${1:?} + ${2:?} )); }
int x=$(( (add (dbl 3) 4) ))
echo "$x"'
[[ $rc = 0 && $out = "10" && -z $err ]]; chk 58.3

# 58.4 ((x = f)) assignment form
run_sash 'fn f -> int { return 42; }
int x=0
((x = f))
echo "$x"'
[[ $rc = 0 && $out = "42" && -z $err ]]; chk 58.4

# 58.5 if ((f > 0)) boolean context
run_sash 'fn f -> int { return 1; }
if ((f > 0)); then echo yes; else echo no; fi'
[[ $rc = 0 && $out = "yes" && -z $err ]]; chk 58.5

# 58.6 $(f) on a -> int function captures the RETURN value (Option C): `$(f)`
#      is equivalent to `$((f))`. A string var receives it as a string.
run_sash 'fn f -> int { return 42; }
x=$(f); echo $x'
[[ $rc = 0 && $out = "42" && -z $err ]]; chk 58.6

# 58.7 function/variable name collision is error. SB4019 has several sites
#      (parse rules among them), so the message pins this one.
run_sash 'fn x { echo hi; }
x=hello'
[[ $rc != 0 && -z $out && $err == *':2:1: error [SB4019]'* \
   && $err == *"variable 'x' collides with function 'x' — rename one"* ]]; chk 58.7

# --- a function's name is never a variable (DD#58, "Name collision") ---
#
# The collision check used to live in the transform's plain-assignment
# handler, so only `x=hello` (58.7) reached it. A declaration, a `for` or
# `read` target, or an attest binder bound the name silently, and then
# `$(( f ))` meant the function while `$f` meant the variable. The naming
# guard now covers every binder in every scope.

# 58.68 a typed declaration, and its later `$f` is not a second report:
#       a declared clash is the guard's alone (it printed v=3)
run_sash 'fn f { echo hi; }
int f=3
echo "v=$f"'
[[ $rc != 0 && -z $out && $err == *':2:1: error [SB4019]'* \
   && $err == *"variable 'f' collides with function 'f' — rename one"* \
   && $(grep -c SB4019 <<< "$err") = 1 ]]; chk 58.68

# 58.69 likewise a string declaration
run_sash 'fn f { echo hi; }
str f=3
echo "v=$f"'
[[ $rc != 0 && -z $out && $err == *':2:1: error [SB4019]'* \
   && $err == *"variable 'f' collides with function 'f' — rename one"* ]]; chk 58.69

# 58.70 every name of a multi-name declaration, not just the first
run_sash 'fn f { echo hi; }
int a=1, f=2'
[[ $rc != 0 && -z $out && $err == *':2:1: error [SB4019]'* \
   && $err == *"variable 'f' collides with function 'f' — rename one"* ]]; chk 58.70

# 58.71 a `for` variable, named as one so the author knows which to rename
run_sash 'fn f { echo hi; }
for f in a b { echo $f }'
[[ $rc != 0 && -z $out && $err == *':2:1: error [SB4019]'* \
   && $err == *"\`for\` variable 'f' collides with function 'f' — rename one"* ]]; chk 58.71

# 58.72 a function-local declaration, reported under its source spelling
#       (DD#86 renames the local before this check runs)
run_sash 'fn f { echo hi; }
fn g { str f=1; echo $f; }
g'
[[ $rc != 0 && -z $out && $err == *':2:8: error [SB4019]'* \
   && $err == *"variable 'f' collides with function 'f' — rename one"* ]]; chk 58.72

# 58.73 a command's out-parameter, here a function-local `readline` target
run_sash 'fn f { echo hi; }
fn g { readline f; }
g'
[[ $rc != 0 && -z $out && $err == *':2:8: error [SB4019]'* \
   && $err == *"variable 'f' collides with function 'f' — rename one"* ]]; chk 58.73

# 58.74 a C-style `for` binds `f` in two clauses carrying the loop's span;
#       one fact at one place is reported once
run_sash 'fn f { echo hi; }
for (( f = 0; f < 2; f++ )) { echo x }'
[[ $rc != 0 && -z $out && $err == *':2:1: error [SB4019]'* \
   && $(grep -c SB4019 <<< "$err") = 1 ]]; chk 58.74

# 58.75 a DD#61 attest predicate binder
run_sash 'fn f { echo hi; }
array a=(1 2)
attest f in a [[ -n $f ]]'
[[ $rc != 0 && -z $out && $err == *':3:1: error [SB4019]'* \
   && $err == *"predicate binder 'f' collides with function 'f' — rename one"* ]]; chk 58.75

# 58.76 and either binder of the map form
run_sash 'fn v { echo hi; }
map m=([k]=x)
attest k v in m [[ -n $k && -n $v ]]'
[[ $rc != 0 && -z $out && $err == *':3:1: error [SB4019]'* \
   && $err == *"predicate binder 'v' collides with function 'v' — rename one"* ]]; chk 58.76

# 58.77 reading a function's name: there is no variable to read (it printed
#       v=). SB5031's "assign it first" is no advice, since that is SB4019.
run_sash 'fn f { echo hi; }
echo "v=$f"'
[[ $rc != 0 && -z $out && $err == *':2:6: error [SB4019]'* \
   && $err == *'`f` is a function, not a variable — call it with `$(f)`'* \
   && $err != *SB5031* ]]; chk 58.77

# 58.78 `${f:-…}` is no opt-out: it is not an intentional default, it reads
#       a name that can never be bound
run_sash 'fn f { echo hi; }
echo "${f:-d}"'
[[ $rc != 0 && -z $out && $err == *SB4019* \
   && $err == *'`f` is a function, not a variable'* ]]; chk 58.78

# 58.79 the splat read
run_sash 'fn f { echo hi; }
for x in @f { echo $x }'
[[ $rc != 0 && -z $out && $err == *':2:10: error [SB4019]'* \
   && $err == *'`f` is a function, not a variable'* ]]; chk 58.79

# 58.80 inside `$(( ))` only the bare word is a call (58.1); `$f` is a read
run_sash 'fn f { echo hi; }
int n=$(( $f + 1 ))
echo $n'
[[ $rc != 0 && -z $out && $err == *SB4019* \
   && $err == *'`f` is a function, not a variable'* ]]; chk 58.80

# 58.81 `len` takes a collection name, so `(len f)` is a read, never a call.
#       It was a native ICE (`undefined arrlen: f`) and a C garbage value.
run_sash 'fn f { echo hi; }
int n=$(( (len f) ))
echo "$n"'
[[ $rc != 0 && -z $out && $err == *':2:7: error [SB4019]'* \
   && $err == *'`f` is a function, not a variable'* && $err != *ICE* ]]; chk 58.81

# 58.82 an int function is also advised to its bare arithmetic call
run_sash 'fn g -> int { return 1; }
echo "v=$g"'
[[ $rc != 0 && -z $out && $err == *SB4019* \
   && $err == *'call it with `$(g)`, or a bare `g` inside `$(( … ))`'* ]]; chk 58.82

# 58.83 the attest subject is a read too; it was an ICE (no codegen slot)
run_sash 'fn f { echo hi; }
attest f -n'
[[ $rc != 0 && -z $out && $err == *':2:1: error [SB4019]'* \
   && $err == *'`f` is a function, not a variable'* && $err != *ICE* ]]; chk 58.83

# 58.84 a bare string function in `$(( ))` is the same nullary call as `(f)`
#       and gets the same SB4030. It read a variable that does not exist, so
#       it printed n=0 and never ran f.
run_sash 'fn f { echo hi; }
int n=$(( f ))
echo "n=$n"'
[[ $rc != 0 && -z $out && $err == *':2:7: error [SB4030]'* \
   && $err == *"\`f\` can't be called in an arithmetic sexpr — it yields a string"* ]]; chk 58.84

# 58.85 two reads in one word share its span; one report
run_sash 'fn f { echo hi; }
echo "$f ${f}"'
[[ $rc != 0 && -z $out && $err == *SB4019* \
   && $(grep -c SB4019 <<< "$err") = 1 ]]; chk 58.85

# 58.86 `unset` of a function names it, rather than advising `f=""`, which
#       is SB4019
run_sash 'fn f { echo hi; }
unset f'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'`unset f` — `f` is a function, not a variable; `unset` removes an array or map'* \
   && $err != *'f=""'* ]]; chk 58.86

# 58.87 a collection operand: SB5039 advised declaring `f`, which is SB4019
run_sash 'fn f { echo hi; }
int n=$(len f)
echo $n'
[[ $rc != 0 && -z $out && $err == *':2:13: error [SB4019]'* \
   && $err == *'`f` is a function, not a variable'* && $err != *SB5039* ]]; chk 58.87

# 58.88 `join`'s operand
run_sash 'fn f { echo hi; }
str s=$(join f ,)
echo $s'
[[ $rc != 0 && -z $out && $err == *':2:14: error [SB4019]'* \
   && $err == *'`f` is a function, not a variable'* && $err != *SB4030* ]]; chk 58.88

# 58.89 an attest-all's collection
run_sash 'fn f { echo hi; }
attest x in f [[ -n $x ]]'
[[ $rc != 0 && -z $out && $err == *':2:1: error [SB4019]'* \
   && $err == *'`f` is a function, not a variable'* && $err != *SB4030* ]]; chk 58.89

# 58.90 a passed collection: SB5066 advised `array f=(…)`
run_sash 'fn f { echo hi; }
fn g { echo $(len A); }
g =f'
[[ $rc != 0 && -z $out && $err == *':3:3: error [SB4019]'* \
   && $err == *'`f` is a function, not a variable'* && $err != *SB5066* ]]; chk 58.90

# 58.91 control: the read check knows every function, not only those defined
#       so far -- a bare call to one defined later still runs
run_sash 'fn g { echo $(( h * 2 )); }
fn h -> int { return 3; }
g'
[[ $rc = 0 && $out = "6" && -z $err ]]; chk 58.91

# 58.92 the `(( … ))` statement is the same bare call, by its own entry: it
#       read a variable that does not exist, so the else branch ran and f
#       never did
run_sash 'fn f { echo hi; }
if (( f > 0 )) { echo t; } else { echo e; }'
[[ $rc != 0 && -z $out && $err == *':2:4: error [SB4030]'* \
   && $err == *"\`f\` can't be called in an arithmetic sexpr — it yields a string"* ]]; chk 58.92

# 58.8 $(( (f) + 1 )) sexpr in expression
run_sash 'fn f -> int { return 10; }
int x=$(( (f) + 1 ))
echo "$x"'
[[ $rc = 0 && $out = "11" && -z $err ]]; chk 58.8

# 58.9 Option C: `int n=$(f)` on a -> int function captures the return value
#      (identical to `$((f))`) — the `$()`/`$(())` unification. (Was a silent
#      0, then briefly SB4018; now it just works.)
run_sash 'fn f -> int { return 42; }
int n=$(f); echo $n'
[[ $rc = 0 && $out = "42" && -z $err ]]; chk 58.9

# 58.30 `n += $(f)` likewise captures + adds the return value (n: 0 → 42).
run_sash 'fn f -> int { return 42; }
int n=0; n+=$(f); echo $n'
[[ $rc = 0 && $out = "42" && -z $err ]]; chk 58.30

# 58.31 the arithmetic form is equivalent — same result.
run_sash 'fn f -> int { return 42; }
int n=$((f)); echo $n'
[[ $rc = 0 && $out = "42" && -z $err ]]; chk 58.31

# 58.32 Option C in a command ARGUMENT: `echo $(f)` prints the return value,
#       and it works embedded in a double-quoted string too.
run_sash 'fn f -> int { return 42; }
echo "port=$(f)"'
[[ $rc = 0 && $out = "port=42" && -z $err ]]; chk 58.32

# 58.33 `$(f arg…)` passes positional args to the int function.
run_sash 'fn add -> int { return $(( ${1:?} + ${2:?} )); }
int n=$(add 3 4); echo $n'
[[ $rc = 0 && $out = "7" && -z $err ]]; chk 58.33

# 58.34 a sexpr call arg that is itself a PARENTHESISED arith expression
# `(dbl (2 + 1))` computes dbl(3)=6. Regression guard for
# bug-arith-sexpr-nested-cmdsub-arg: the `$(( ))` content collector must count
# individual parens, so the `))` of `(2 + 1))` are two single closes, not the
# arith terminator (which truncated the content and yielded a silent 0).
run_sash 'fn dbl -> int { return $(( ${1:?} * 2 )); }
int x=$(( (dbl (2 + 1)) )); echo $x'
[[ $rc = 0 && $out = "6" && -z $err ]]; chk 58.34
# 58.35 the same nested-paren sexpr arg works in a `(( ))` condition
run_sash 'fn dbl -> int { return $(( ${1:?} * 2 )); }
if (( (dbl (2 + 1)) == 6 )); then echo yes; else echo no; fi'
[[ $rc = 0 && $out = "yes" && -z $err ]]; chk 58.35

# --- DD#30 unset semantics ---

# 30.40 unset var (scalar) → compile error
run_sash 'x=hello; unset x'
[[ $rc != 0 && -z $out && -n $err ]]; chk 30.40

# 30.41 unset arr[N] removes element
run_sash 'array a=(one two three); unset a[1]; echo ${a[0]} ${a[2]}'
[[ $rc = 0 && $out = "one three" && -z $err ]]; chk 30.41

# 30.42 unset map[key] removes key
run_sash 'map m=([a]=1 [b]=2); unset m[a]; echo ${m[b]}'
[[ $rc = 0 && $out = "2" && -z $err ]]; chk 30.42

# 30.43 unset arr clears collection (canonical length $(len a); DD#75 §4).
run_sash 'array a=(one two three); unset a; echo $(len a)'
[[ $rc = 0 && $out = "0" && -z $err ]]; chk 30.43

# 30.44 the unset target is a BINDING, not a value. A quoted target slipped
# past the scalar rejection (30.40) entirely: `unset "x"` compiled clean and
# silently did nothing, because the check skipped any operand it could not
# read as a name.
run_sash 'x=hello; echo $x; unset "x"'
[[ $rc != 0 && $err == *SB5063* ]]; chk 30.44

# 30.45 a sigilled target is a value, not a binding → rejected
run_sash 'array a=(x); n=a; echo "$(len a)$n"; unset $n'
[[ $rc != 0 && $err == *SB5063* ]]; chk 30.45

# 30.46 `unset arr[N]` is not a no-op. 30.41 above asserts only the two
# *untouched* neighbours, so it passed while the delete matched nothing: an
# indexed array keys its entries by the 8 raw bytes of an i64, and `unset`
# deleted with the ASCII key "1". The length and the emptied slot pin it.
run_sash 'array a=(one two three)
unset a[1]
echo "n=$(len a) 0=${a[0]} 1=[${a[1]}] 2=${a[2]}"'
[[ $rc = 0 && $out = 'n=2 0=one 1=[] 2=three' && -z $err ]]; chk 30.46

# 30.47 index 0 is not special
run_sash 'array a=(x y z)
unset a[0]
echo "n=$(len a) 0=[${a[0]}] 1=${a[1]}"'
[[ $rc = 0 && $out = 'n=2 0=[] 1=y' && -z $err ]]; chk 30.47

# 30.48 deleting every element empties the array
run_sash 'array a=(x y)
unset a[0]
unset a[1]
echo "n=$(len a)"'
[[ $rc = 0 && $out = "n=0" && -z $err ]]; chk 30.48

# 30.49 a deleted index is writable again — the length counts live entries,
# not a high-water mark
run_sash 'array a=(x y z)
unset a[1]
a[1]=Q
echo "n=$(len a) 1=${a[1]}"'
[[ $rc = 0 && $out = "n=3 1=Q" && -z $err ]]; chk 30.49

# --- DD#30: `[[ ]]` compares strings, so an int operand is not converted ---
# A whole-int operand would be an implicit int->string conversion, which DD#30
# rules out: the same SB4030 that `str s=$n` gets. Quoting converts (`"$n"`);
# `(( … ))` compares numbers. SB4030 has many raise sites, so each spec asserts
# the code together with the message that names the position.

# 30.50 an int variable in a binary test
run_sash 'int n=5; [[ $n == 5 ]] && echo y'
[[ $rc != 0 && -z $out && $err == *'[SB4030] int value in a `[[ ]]` test, which compares strings'* ]]; chk 30.50

# 30.51 a unary test's operand
run_sash 'int n=5; [[ -z $n ]] || echo y'
[[ $rc != 0 && -z $out && $err == *'[SB4030] int value in a `[[ ]]` test'* ]]; chk 30.51

# 30.52 the check descends into `&&`, and the error points at the int operand
run_sash 'int n=5; str s=x; [[ $s == x && $n == 5 ]] && echo y'
[[ $rc != 0 && -z $out && $err == *':1:33: error [SB4030] int value in a `[[ ]]` test'* ]]; chk 30.52

# 30.53 `$(( … ))` is an int expression, and `[[ ]]` does not convert it
run_sash '[[ $(( 10 / 2 )) == 5 ]] && echo y'
[[ $rc != 0 && -z $out && $err == *'[SB4030] int value in a `[[ ]]` test'* ]]; chk 30.53

# 30.54 an `-> int` function's capture (ice.3 is the quoted form)
run_sash 'fn f -> int { return 7 }
[[ $(f) == 7 ]] && echo y'
[[ $rc != 0 && -z $out && $err == *'[SB4030] int value in a `[[ ]]` test'* ]]; chk 30.54

# 30.55 a cell of an int array
run_sash 'int array a=(1 2); [[ ${a[0]} == 1 ]] && echo y'
[[ $rc != 0 && -z $out && $err == *'[SB4030] int value in a `[[ ]]` test'* ]]; chk 30.55

# 30.56 `$$` is an int: DD#111 makes it `$(getpid)`
run_sash '[[ $$ == 0 ]] || echo y'
[[ $rc != 0 && -z $out && $err == *'[SB4030] int value in a `[[ ]]` test'* ]]; chk 30.56

# 30.57 a DD#66 dispatch subject
run_sash 'int n=5; [[ $n == 5 { echo five } 6 { echo six } ]]'
[[ $rc != 0 && -z $out && $err == *'[SB4030] int value in a `[[ ]]` dispatch, which matches strings'* ]]; chk 30.57

# 30.58 a dispatch pattern: the subject is a string, so the pattern is the int
run_sash 'str s=5; int n=5; [[ $s == 5 { echo five } $n { echo n } ]]'
[[ $rc != 0 && -z $out && $err == *'[SB4030] int value in a `[[ ]]` dispatch'* ]]; chk 30.58

# 30.59 an `attest` predicate
run_sash 'int n=5; attest n [[ -n $n ]]; echo "$n"'
[[ $rc != 0 && -z $out && $err == *'[SB4030] int value in an `attest` predicate, which tests strings'* ]]; chk 30.59

# 30.60 the DD#93 Part B shorthand builds the same test, so the message shows
# the predicate written out in full
run_sash 'int n=5; attest n -n; echo "$n"'
[[ $rc != 0 && -z $out && $err == *'[SB4030] int value in an `attest` predicate'* \
   && $err == *'written out in full: `attest n [[ -n "$n" ]]`'* ]]; chk 30.60

# 30.61 a test in a function body
run_sash 'fn f { int n=5; [[ $n == 5 ]] && echo y }
f'
[[ $rc != 0 && -z $out && $err == *'[SB4030] int value in a `[[ ]]` test'* ]]; chk 30.61

# 30.66 a capture that is itself an operand is checked for its own type only:
# its producer is visited as a statement of its own, so a mistake inside it is
# reported once (30.62 pinned this for a capture body, which DD#139 retired)
run_sash 'int n=5
[[ "$(toupper ${n:0:1})" == 5 ]] && echo outer'
[[ $rc != 0 && -z $out && $err == *':2:15: error [SB4030] substring of int variable `n`'* \
   && $(grep -cF '[SB4030]' <<<"$err") = 1 ]]; chk 30.66

# 30.63 quoting converts: `"$n"` is a string
run_sash 'int n=5; [[ "$n" == 5 ]] && echo y'
[[ $rc = 0 && $out = y && -z $err ]]; chk 30.63

# 30.64 so does interpolating into a word
run_sash 'int n=5; [[ x$n == x5 ]] && echo y'
[[ $rc = 0 && $out = y && -z $err ]]; chk 30.64

# 30.65 a quoted dispatch subject and pattern
run_sash 'int n=6; int m=6
[[ "$n" == 5 { echo five } "$m" { echo m } ]]'
[[ $rc = 0 && $out = m && -z $err ]]; chk 30.65

# --- DD#65: per-element array ops dropped → `for x in @a` loop + sub/gsub ---
# (the `${arr[@]OP}` forms now reject SB4034; see var_modifiers.sh vm.dr16-18)

# Per-element substitution via loop + sub (formerly 33.16).
run_sash 'array a=(foo bar baz); for x in @a; do echo $(- sub $x ba BA); done'
[[ $rc = 0 && $out = $'foo\nBAr\nBAz' && -z $err ]]; chk migratea.97

# Per-element prefix stripping (formerly 33.17).
run_sash 'array a=(pre_one pre_two three); for x in @a; do echo $(- sub $x "^pre_" ""); done'
[[ $rc = 0 && $out = $'one\ntwo\nthree' && -z $err ]]; chk migratea.98

# Per-element suffix stripping (formerly 33.18).
run_sash 'array a=(file.txt doc.txt note.md); for x in @a; do echo $(- sub $x "\.txt$" ""); done'
[[ $rc = 0 && $out = $'file\ndoc\nnote.md' && -z $err ]]; chk migratea.99

# --- DD#62 section A: [[ ]] operands are pre-lowered SsaValues ---
# Subscript operands carry their map-vs-indexed key-ness from transform
# (subscript_to_value), so a dynamic map key ${m[$k]} resolves as a STRING
# key inside [[ ]] instead of the old codegen guessing integer-key from the
# subscript syntax. Regression for the deleted lower_subscript key-type bug.

# 62.11 map literal key as a [[ ]] operand
run_sash 'map m=([k]=v); if [[ ${m[k]} == v ]]; then echo yes; fi'
[[ $rc = 0 && $out = "yes" && -z $err ]]; chk 62.11

# 62.12 map dynamic key ${m[$k]} resolves as a string key (the bug fix)
run_sash 'map m=([a]=1 [b]=2); k=b; if [[ ${m[$k]} == 2 ]]; then echo yes; fi'
[[ $rc = 0 && $out = "yes" && -z $err ]]; chk 62.12

# 62.13 same dynamic-key operand with != (exact inequality, DD#62)
run_sash 'map m=([a]=1 [b]=2); k=b; if [[ ${m[$k]} != 1 ]]; then echo yes; fi'
[[ $rc = 0 && $out = "yes" && -z $err ]]; chk 62.13

# 62.15 DD#118: -n on a map element (the implicit form is retired)
run_sash 'map m=([a]=x); k=a; if [[ -n ${m[$k]} ]]; then echo yes; fi'
[[ $rc = 0 && $out = "yes" && -z $err ]]; chk 62.15

# 62.14 indexed dynamic key ${a[$i]} stays integer-keyed in [[ ]].
run_sash 'array a=(10 20 30); int i=2; if [[ ${a[$i]} == 30 ]]; then echo yes; fi'
[[ $rc = 0 && $out = "yes" && -z $err ]]; chk 62.14

# --- subscript append a[i]+=v (read-modify-write).
# 33.40 indexed literal-index append concatenates onto the current element
run_sash 'array a=(1 2 3); a[0]+=9; echo ${a[0]}'
[[ $rc = 0 && $out = "19" && -z $err ]]; chk 33.40

# 33.41 indexed dynamic-index append
run_sash 'array a=(x y); int i=1; a[$i]+=z; echo ${a[1]}'
[[ $rc = 0 && $out = "yz" && -z $err ]]; chk 33.41

# 33.13 map subscript append
run_sash 'map m=([k]=ab); m[k]+=cd; echo ${m[k]}'
[[ $rc = 0 && $out = "abcd" && -z $err ]]; chk 33.13

# 33.42 `echo @a` is a clean compile error (SB5030), not an ICE — echo joins
# its args, so an array splat there would flatten the array (DD#22/DD#69 §3);
# the user writes the explicit `echo $(join a)`.
run_sash 'array a=(one two three); echo @a'
[[ $rc != 0 && -z $out && $err == *SB5030* ]]; chk 33.42

# 33.43 the directed-to explicit join compiles and prints the joined string
run_sash 'array a=(one two three); echo $(join a)'
[[ $rc = 0 && $out = "one two three" && -z $err ]]; chk 33.43

# 33.23 `$(join)` with no args is a clean SB5040 (was a compiler ICE panic)
run_sash 'echo $(join)'
[[ $rc != 0 && -z $out && $err == *SB5040* ]]; chk 33.23
# 33.24 `$(join arr x y)` with >2 args rejects (extras were silently dropped)
run_sash 'array a=(1 2); echo $(join a x y)'
[[ $rc != 0 && -z $out && $err == *SB5040* ]]; chk 33.24

# 33.44 the reject also fires for a mixed splat (`echo x @a y`)
run_sash 'array a=(one two); echo x @a y'
[[ $rc != 0 && -z $out && $err == *SB5030* ]]; chk 33.44

# 33.45 $(keys m) is an array splat: in command-arg position it is SB5025
# (the DD#60/#75 context rule, same as $(argv)) — not a silent space-join.
run_sash 'map m=([a]=1 [b]=2); printf "%s\n" $(keys m)'
[[ $rc != 0 && -z $out && $err == *SB5025* ]]; chk 33.45
# 33.46 $(keys m) in scalar-assignment context → SB5025 (array splat in scalar)
run_sash 'map m=([a]=1 [b]=2); x=$(keys m); echo $x'
[[ $rc != 0 && -z $out && $err == *SB5025* ]]; chk 33.46

# 33.47 the SB5025 splat message names the map the program actually declares.
# It used to quote a fixed exemplar `$(keys m)` whatever the map was called,
# so the backticked "your expression" named a map nobody had written.
run_sash 'map config=([a]=1 [b]=2); echo $(keys config)'
[[ $rc != 0 && -z $out && $err == *'`$(keys config)`'* && $err != *'$(keys m)'* ]]; chk 33.47
# 33.48 a non-name operand is SB5062's to report, not SB5025's to paraphrase.
# `keys` takes a bare map name, so `$(keys "config")` can never work — quoting
# it back inside "valid only as a for-in source" would suggest a `for` line
# that is itself rejected. Same diagnostic in every position, too: the for-in
# form already said SB5062 while command-arg position said SB5025.
run_sash 'map config=([a]=1 [b]=2); echo $(keys "config")'
[[ $rc != 0 && -z $out && $err == *SB5062* && $err != *SB5025* ]]; chk 33.48
# 33.49 …and the for-in position agrees, rather than reporting the context rule
run_sash 'map config=([a]=1 [b]=2); for k in $(keys "config") { echo $k; }'
[[ $rc != 0 && -z $out && $err == *SB5062* ]]; chk 33.49

# 33.19–33.21 join arr SEP — DD#75: array first, separator second.
run_sash 'array a=(x y z); echo $(join a ",")'
[[ $rc = 0 && $out = "x,y,z" && -z $err ]]; chk 33.19
run_sash 'array a=(x y z); echo $(join a ", ")'
[[ $rc = 0 && $out = "x, y, z" && -z $err ]]; chk 33.20
run_sash 'array a=(x y z); echo $(join a)'
[[ $rc = 0 && $out = "x y z" && -z $err ]]; chk 33.21
# 33.22 join on a NON-array operand is a clean compile error, never a segfault
run_sash 's=hi; echo $(join s ",")'
[[ $rc != 0 && -z $out && -n $err ]]; chk 33.22

# DD#75 §2 — polymorphic `len`: dispatch on the operand's TYPE, not the `$`
# sigil (array/map → count; string → byte length; undefined → compile error).
# 75.1 strlen on a string → byte length (was garbage: arrlen on a non-table)
run_sash 's=hello; int n=$(strlen $s); echo $n'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk 75.1
# 75.2 len on an array → element count
run_sash 'array a=(1 2 3); int n=$(len a); echo $n'
[[ $rc = 0 && $out = "3" && -z $err ]]; chk 75.2
# 75.3 len on a map → entry count
run_sash 'map m=([x]=1 [y]=2); int n=$(len m); echo $n'
[[ $rc = 0 && $out = "2" && -z $err ]]; chk 75.3
# 75.4 the `${#s}` string-length sugar is retired → SB4038. It fires at parse,
#      before a name has a type, so a bare name's advice gives both readings:
#      `strlen` for a string, `len` for a collection (DD#75 §2). It once
#      offered only `$(len s)`, which a string is refused (SB4030).
run_sash 's=hello; int n=${#s}; echo $n'
[[ $rc != 0 && -z $out && $err == *SB4038* \
   && $err == *'the `${#…}` length sugar (`${#s}`) is retired — a string'"'"'s byte length is `$(strlen $s)` (`(strlen $s)` inside `$(( ))`); a collection'"'"'s count is `$(len s)` (`(len s)`)'* ]]; chk 75.4
# 75.5 the `${#a}` array-length sugar → the same two readings
run_sash 'array a=(1 2 3); int n=${#a}; echo $n'
[[ $rc != 0 && -z $out && $err == *SB4038* \
   && $err == *'(`${#a}`) is retired — a string'"'"'s byte length is `$(strlen $a)`'* && $err == *'a collection'"'"'s count is `$(len a)` (`(len a)`)'* ]]; chk 75.5
# 75.6 `${#a}` inside $(( )) is retired too → the same two readings
run_sash 'array a=(x y z w); echo $(( ${#a} + 1 ))'
[[ $rc != 0 && -z $out && $err == *SB4038* \
   && $err == *'(`${#a}`) is retired — a string'"'"'s byte length is `$(strlen $a)`'* && $err == *'a collection'"'"'s count is `$(len a)` (`(len a)`)'* ]]; chk 75.6
# 75.245-75.249 every other spelling gets its own class's advice. 75.245 and
#      75.246 once quoted `${#a}` rather than the spelling written, and offered
#      `$(len a)` even for a cell; the others offered `$(len 1)`, `$(len @)`
#      and `$(len a:-x)`.
# 75.245 `${#a[@]}` is always a count
run_sash 'array a=(x yy); echo ${#a[@]}'
[[ $rc != 0 && -z $out && $err == *SB4038* \
   && $err == *'the `${#…}` length sugar (`${#a[@]}`) is retired — use `$(len a)` in value context or `(len a)` inside `$(( ))`'* ]]; chk 75.245
# 75.246 `${#a[$i]}` measures one cell's text
run_sash 'array a=(x yy); int i=1; echo ${#a[$i]}'
[[ $rc != 0 && -z $out && $err == *SB4038* \
   && $err == *'(`${#a[$i]}`) is retired — use `$(strlen ${a[$i]})` in value context or `(strlen ${a[$i]})` inside `$(( ))`'* ]]; chk 75.246
# 75.247 `${#1}` measures an argument's text
run_sash 'fn f { echo ${#1}; }
f abc'
[[ $rc != 0 && -z $out && $err == *SB4038* \
   && $err == *'(`${#1}`) is retired — use `$(strlen $1)` in value context or `(strlen $1)` inside `$(( ))`'* ]]; chk 75.247
# 75.248 `${#@}` is the argument count
run_sash 'fn f { echo ${#@}; }
f a b'
[[ $rc != 0 && -z $out && $err == *SB4038* \
   && $err == *'(`${#@}`) is retired — the argument count is `$#` (`$(len args)`)'* ]]; chk 75.248
# 75.249 an operator form names no single operand, so the advice gives shapes
run_sash 'str a=x; echo ${#a:-x}'
[[ $rc != 0 && -z $out && $err == *SB4038* \
   && $err == *'(`${#a:-x}`) is retired — a string'"'"'s byte length is `$(strlen VALUE)` and a collection'"'"'s count is `$(len NAME)` (`(strlen …)` / `(len …)` inside `$(( ))`)'* ]]; chk 75.249
# 75.250 the cell spelling 75.246 names works in both contexts
run_sash 'array a=(x yy); int i=1; echo $(strlen ${a[$i]}) $(( (strlen ${a[$i]}) + 1 ))'
[[ $rc = 0 && $out = "2 3" && -z $err ]]; chk 75.250
# 75.251 both count spellings 75.248 names work. Counting alone does not make
#      a function variadic (DD#81 rule 4), so `@args` marks it.
run_sash 'fn f { array _=(@args); echo $# $(len args); }
f a b'
[[ $rc = 0 && $out = "2 2" && -z $err ]]; chk 75.251

# DD#75 §3 — `keys` is map-only (an indexed array's keys are trivially
# 0..len-1; a scalar has none). Only maps have non-trivial string keys.
# 75.7 keys on a map → the string keys (still works)
run_sash 'map m=([a]=1 [b]=2); for k in $(keys m); do echo "$k"; done'
[[ $rc = 0 && $out = $'a\nb' && -z $err ]]; chk 75.7
# 75.8 keys on an indexed array → compile error (was blank/null output)
run_sash 'array a=(x y z); for k in $(keys a); do echo "$k"; done'
[[ $rc != 0 && -z $out && -n $err ]]; chk 75.8
# 75.9 keys on a scalar → compile error
run_sash 's=hi; for k in $(keys s); do echo "$k"; done'
[[ $rc != 0 && -z $out && -n $err ]]; chk 75.9

# DD#75 §4 — retire the [@]/[*] bracket-subscript collection forms; `@a` is
# the sole splat. Each retired form → compile error; the canonical spelling
# works. (These are parse-level rejects: ${a[@]} shares the arrvals repr with
# @a, so they are distinguished only at parse.)
# 75.10 braced splat ${a[@]} → reject (use @a)
run_sash 'array a=(x y z); for w in ${a[@]}; do echo "$w"; done'
[[ $rc != 0 && -z $out && -n $err ]]; chk 75.10
# 75.11 braced star ${a[*]} → reject
run_sash 'array a=(x y z); for w in ${a[*]}; do echo "$w"; done'
[[ $rc != 0 && -z $out && -n $err ]]; chk 75.11
# 75.12 non-brace $a[@] → reject
run_sash 'array a=(x y z); for w in $a[@]; do echo "$w"; done'
[[ $rc != 0 && -z $out && -n $err ]]; chk 75.12
# 75.13 length ${#a[@]} → reject (use $(len a))
run_sash 'array a=(x y z); int n=${#a[@]}; echo $n'
[[ $rc != 0 && -z $out && -n $err ]]; chk 75.13
# 75.14 keys ${!a[@]} → reject (use $(keys m))
run_sash 'array a=(x y z); for k in ${!a[@]}; do echo "$k"; done'
[[ $rc != 0 && -z $out && -n $err ]]; chk 75.14
# 75.15 canonical @a splat still works (the replacement)
run_sash 'array a=(x y z); for w in @a; do echo "$w"; done'
[[ $rc = 0 && $out = $'x\ny\nz' && -z $err ]]; chk 75.15
# 75.16 indexed element access ${a[$i]} / ${a[1]} unaffected
run_sash 'array a=(x y z); int i=2; echo ${a[$i]}${a[1]}'
[[ $rc = 0 && $out = "zy" && -z $err ]]; chk 75.16

# DD#75 §5 — positional parameters are the implicit 0-indexed `args` array
# ($1..$9 ≡ ${args[0]}..${args[8]}; $# ≡ $(len args); $@ ≡ @args). Amended
# 2026-08-21: 0-indexed (was 1-indexed) + `shift` dropped. Each inline gets a
# uniquely-named args array, so nested/recursive calls never clobber positionals.
# 75.17 $1 is the first argument
run_sash 'fn f { echo $1; }
f hello'
[[ $rc = 0 && $out = "hello" && -z $err ]]; chk 75.17
# 75.18 $# is the argument count (= $(len args))
run_sash 'fn f { array _=(@args); echo $#; }
f a b c'
[[ $rc = 0 && $out = "3" && -z $err ]]; chk 75.18
# 75.19 a nested function call does NOT clobber the caller's positionals
run_sash 'fn g { echo $1; }
fn f { g Z; echo $1; }
f A'
[[ $rc = 0 && $out = $'Z\nA' && -z $err ]]; chk 75.19
# 75.20 user-written ${args[i]} reads the same array. DD#81: `: ${args[1]}`
# acknowledges the skipped middle param (fixed arity must read args in order).
run_sash 'fn f { _=${args[1]}; echo ${args[0]} ${args[2]}; }
f a b c'
[[ $rc = 0 && $out = "a c" && -z $err ]]; chk 75.20
# 75.21 @args splat iterates every argument
run_sash 'fn f { for x in @args; do echo "$x"; done; }
f a b'
[[ $rc = 0 && $out = $'a\nb' && -z $err ]]; chk 75.21
# 75.22 more than 9 args are reachable via ${args[N]} (the old scalar model
# capped at $9). DD#81: reaching a high index without the lower ones
# makes the function variadic — `: @args` marks it (takes any number).
run_sash 'fn f { array _=(@args); echo ${args[10]}; }
f a b c d e f g h i j k'
[[ $rc = 0 && $out = "k" && -z $err ]]; chk 75.22
# 75.23 `$(len args)` is the arg count (= $#), reading the implicit array — the
# intrinsic must resolve `args`.
run_sash 'fn f { array _=(@args); echo $(len args); }
f a b c'
[[ $rc = 0 && $out = "3" && -z $err ]]; chk 75.23
# 75.24 `$(join args SEP)` joins the implicit array.
run_sash 'fn f { echo $(join args ,); }
f a b c'
[[ $rc = 0 && $out = "a,b,c" && -z $err ]]; chk 75.24
# 75.25 `args` is function-local — a top-level `${args[0]}` reference is
# rejected (SB5024), like `$1`. Compile-time, mode-independent.
run_sash 'echo ${args[0]}'
[[ $rc != 0 && -z $out && $err == *SB5024* ]]; chk 75.25
# 75.26 top-level `@args` splat is rejected the same way
run_sash 'for x in @args; do echo "$x"; done'
[[ $rc != 0 && -z $out && $err == *SB5024* ]]; chk 75.26
# 75.27 DD#75 §2: `len <undefined>` is a compile error (SB5039), not a silent 0
run_sash 'echo $(len nope)'
[[ $rc != 0 && -z $out && $err == *SB5039* ]]; chk 75.27
# 75.28 no false positive: `strlen` of a declared scalar and `len` of an
#       array both compile
run_sash 's=hi; array a=(1 2 3); echo "$(strlen $s) $(len a)"'
[[ $rc = 0 && $out = "2 3" && -z $err ]]; chk 75.28
# 75.29 a loop variable is a valid len operand (the type_check-side gap this
# avoids: SB5031's scope machinery already tracks `for` variables)
run_sash 'array a=(hi bye); for e in @a; do echo $(strlen $e); done'
[[ $rc = 0 && $out = $'2\n3' && -z $err ]]; chk 75.29
# 75.30 `len <typo>` inside a function is also rejected
run_sash 'fn f { echo $(len bogus); }
f'
[[ $rc != 0 && -z $out && $err == *SB5039* ]]; chk 75.30

# ── SB5062: a collection/variable operand must be a plain NAME ──────────
# `len`/`join`/`keys` resolve their operand as a variable NAME, not a value.
# Any other spelling used to be stringified by a source-text formatter and
# then looked up as if it were a name, which silently found nothing (0 or
# empty) or crashed the compiler. Reject the spelling instead.
# 75.31 a quoted expansion is not a name — it silently read as 0
run_sash 's=hi; echo $(len "$s")'
[[ $rc != 0 && -z $out && $err == *SB5062* ]]; chk 75.31
# 75.32 a subscript cell is not a name — silently read as 0
run_sash 'array a=(x y); echo $(len ${a[0]})'
[[ $rc != 0 && -z $out && $err == *SB5062* ]]; chk 75.32
# 75.33 a quoted literal is not a name — silently read as 0. The advice
# also offered `len $a`, which SB5064 or SB4030 rejects (journal 705)
run_sash 'echo $(len "lit")'
[[ $rc != 0 && -z $out && $err == *SB5062* \
   && $err == *'Use a collection name (`len a`)'* && $err != *'len $a'* ]]; chk 75.33
# 75.34 `join $a` silently produced empty output (only bare `a`/`@a` resolve)
run_sash 'array a=(x y); echo $(join $a ",")'
[[ $rc != 0 && -z $out && $err == *SB5062* ]]; chk 75.34
# 75.35 a quoted operand to `join` was not even counted as a read of `a`
run_sash 'array a=(x y); echo $(len a); echo $(join "a" ",")'
[[ $rc != 0 && -z $out && $err == *SB5062* ]]; chk 75.35

# 75.36 `keys @m` ICEd the compiler — a splat is not a map reference
run_sash 'map m=([k]=v); for k in $(keys @m); do echo "$k"; done'
[[ $rc != 0 && -z $out && $err == *SB5062* ]]; chk 75.36
# 75.170 `len @a` — the other two thirds of the splat rule. DD#100 Part D
#        retired `@a` as a synonym for the bare name, but only `keys @m` was
#        ever pinned, so `type_check::join_operand_name` kept resolving a
#        splat to its name long after validate had stopped allowing one. That
#        arm is gone (its counterpart `collection_operand_name` lost the same
#        arm in 2026-10-06); these two are what hold the gate in place.
run_sash 'array a=(x y z); echo $(len @a)'
[[ $rc != 0 && -z $out && $err == *SB5062* && $err == *"not a splat"* ]]; chk 75.170
# 75.171 `join @a SEP` likewise
run_sash 'array a=(x y z); echo $(join @a ",")'
[[ $rc != 0 && -z $out && $err == *SB5062* && $err == *"not a splat"* ]]; chk 75.171
# 75.37 `keys $m` ICEd the same way. `$m` is no splat, and the advice now
# says what it is (journal 705)
run_sash 'map m=([k]=v); for k in $(keys $m); do echo "$k"; done'
[[ $rc != 0 && -z $out && $err == *SB5062* \
   && $err == *'(`keys m`) — `$m` expands to a value, which has no keys'* \
   && $err != *'a splat carries values'* ]]; chk 75.37
# 75.38 control: every spelling that survives still works. Three that used to
# be here no longer exist: `len s` / `len $s` are `strlen` now (a scalar is not
# a collection), and `len @a` / `join @a SEP` are gone with DD#100 Part D.
run_sash 's=hi; array a=(x y z); map m=([k]=v)
echo "$(strlen $s) $(len a) $(len m)"
echo "$(join a ",")"
for k in $(keys m); do echo "$k"; done'
[[ $rc = 0 && $out = $'2 3 1\nx,y,z\nk' && -z $err ]]; chk 75.38

# ── SB5064: `$a` on a collection is an error (DG 2026-09-11) ──
# It was neither rejected nor meaningful: every value context silently
# expanded to nothing, while the `len` operand slot resolved the same
# spelling as the collection NAME (`len $a` on a 3-element array gave 3).

# 75.39 scalar-sigil read of an array in a value context
run_sash 'array a=(x y z); echo $a'
[[ $rc != 0 && -z $out && $err == *SB5064* ]]; chk 75.39

# 75.40 same for a map
run_sash 'map m=([k]=v); echo $m'
[[ $rc != 0 && -z $out && $err == *SB5064* ]]; chk 75.40

# 75.41 assigning from it (silently produced an empty string)
run_sash 'array a=(x y z); str x=$a; echo $x'
[[ $rc != 0 && -z $out && $err == *SB5064* ]]; chk 75.41

# 75.42 the operand slot: `len $a` returned the ARRAY length for a spelling
# that is not the array
run_sash 'array a=(x y z); echo $(len $a)'
[[ $rc != 0 && -z $out && $err == *SB5064* ]]; chk 75.42

# 75.43 control: the correct spellings are unaffected.
run_sash 'array a=(x y z); str s=hi
echo "${a[1]} $(len a) $(join a ",") $s $(strlen $s)"'
[[ $rc = 0 && $out = "y 3 x,y,z hi 2" && -z $err ]]; chk 75.43

# 75.222 the braced spelling of 75.39 compiled, and on both backends printed
# a pointer's raw bytes
run_sash 'array a=(1 2)
/bin/echo ${a}'
[[ $rc != 0 && -z $out && $err == *SB5064* \
   && $err == *'`${a}` reads the collection `a`'* ]]; chk 75.222

# 75.223 an operator form read a map as an unset scalar and took the default
run_sash 'map m=([k]=v)
echo "${m:-d}"'
[[ $rc != 0 && -z $out && $err == *SB5064* \
   && $err == *'`${m…}` reads the collection `m`'* ]]; chk 75.223

# ── SB5064 must see AUTO-declared collections too (P0, 2026-09-28) ──
# `read`, `argv` and the 3-argument `match`/`matchall` auto-declare their
# target (DD#99, DD#60, DD#63) — but SB5064 consulted a collection set built
# only from explicit `array`/`map` declarations, so `$x` on an auto-declared
# target sailed straight past the guard written for exactly that spelling.
# What it sailed into was a memory disclosure: codegen stores the `SashTable*`
# in the SCALAR pointer slot with length 0, `sash_argv_guard` validates
# nothing at length 0, and `execve` then read that raw heap pointer to the
# first NUL — printing a live address. Identical on both backends.
# Was: bug-autodeclared-collection-scalar-read-leaks-pointer.

# 75.101 `argv` — the disclosure repro itself
run_sash 'argv x
attest e in x [[ -n $e ]]
/bin/echo $x'
[[ $rc != 0 && -z $out && $err == *SB5064* ]]; chk 75.101

# 75.102 `read` auto-declares the same way
run_sash 'read x
attest e in x [[ -n $e ]]
/bin/echo $x'
[[ $rc != 0 && -z $out && $err == *SB5064* ]]; chk 75.102

# 75.103 the 3-argument `match` captures into a collection
run_sash 'str s=abc
match "$s" "b" x
attest e in x [[ -n $e ]]
/bin/echo $x'
[[ $rc != 0 && -z $out && $err == *SB5064* ]]; chk 75.103

# 75.104 …and so does `matchall`
run_sash 'str s=abc
matchall "$s" "b" x
attest e in x [[ -n $e ]]
/bin/echo $x'
[[ $rc != 0 && -z $out && $err == *SB5064* ]]; chk 75.104

# 75.105 the assignment context is caught too — this is how the pointer got
# laundered into a second variable
run_sash 'argv x
attest e in x [[ -n $e ]]
str y=$x
echo "$y"'
[[ $rc != 0 && -z $out && $err == *SB5064* ]]; chk 75.105

# 75.106 control: `readline` binds a SCALAR (DD#99), so `$x` stays legal —
# the new set must not over-collect it
printf 'one\n' > t75.lines
run_sash 'readline x < t75.lines
attest x [[ -n $x ]]
echo "[$x]"'
[[ $rc = 0 && $out = "[one]" && -z $err ]]; chk 75.106

# 75.107 control: the correct spellings on an auto-declared collection still
# compile and run
run_sash 'argv x
attest e in x [[ -n $e ]]
echo "${x[1]} ${x[2]} $(len x)"' p q
[[ $rc = 0 && $out = "p q 3" && -z $err ]]; chk 75.107

# ── SB5068: a subscript on a scalar is an error (2026-09-12) ──
# The exact dual of SB5064. `${s[0]}` was neither supported nor rejected: it
# lowered to a table read, so the scalar's char* was dereferenced as a
# SashTable*. One type mistake, seven measured outcomes -- SEGFAULT in six
# spellings and a compiler ICE in the seventh.
# Was: bug-scalar-subscript-segfault.

# 75.44 read form -- segfaulted (rc 139)
run_sash 'str s=hello; echo "${s[0]}"'
[[ $rc != 0 && -z $out && $err == *SB5068* ]]; chk 75.44

# 75.45 dynamic index -- segfaulted
run_sash 'str s=hello; str k=x; echo "${s[$k]}"'
[[ $rc != 0 && -z $out && $err == *SB5068* ]]; chk 75.45

# 75.46 int subject -- ICEd the compiler at codegen/types.rs
run_sash 'int n=5; echo "${n[0]}"'
[[ $rc != 0 && -z $out && $err == *SB5068* ]]; chk 75.46

# 75.47 loop variable -- the face type_check could not have caught, because a
# for-variable is never declared into TypeEnv.vars
run_sash 'array a=(1 2 3); for x in @a; do echo "${x[0]}"; done'
[[ $rc != 0 && -z $out && $err == *SB5068* ]]; chk 75.47

# 75.48 write form -- segfaulted
run_sash 'str s=hello; s[0]=x; echo "$s"'
[[ $rc != 0 && -z $out && $err == *SB5068* ]]; chk 75.48

# 75.49 arithmetic operand -- segfaulted
run_sash 'str s=hello; echo $(( s[0] + 1 ))'
[[ $rc != 0 && -z $out && $err == *SB5068* ]]; chk 75.49

# 75.50 [[ ]] operand -- segfaulted
run_sash 'str s=hello; if [[ ${s[0]} == h ]]; then echo y; fi'
[[ $rc != 0 && -z $out && $err == *SB5068* ]]; chk 75.50

# 75.51 an undefined name stays SB5031 -- an unintroduced variable is a
# different mistake and keeps its own diagnostic
run_sash 'echo "${nope[0]}"'
[[ $rc != 0 && -z $out && $err == *SB5031* ]]; chk 75.51

# 75.52 control: a declared collection still subscripts, read and write
run_sash 'array a=(x y z); map m=([k]=v)
a[0]=w
echo "${a[0]} ${a[1]} ${m[k]}"'
[[ $rc = 0 && $out = "w y v" && -z $err ]]; chk 75.52

# 75.53 a bulk-fill target is subscriptable with no declaration at all --
# `argv g` introduces the collection, so SB5068 must not fire (taint still
# demands the attest, which is SB5020's job)
run_sash 'argv g; echo "${g[0]}"'
[[ $rc != 0 && -z $out && $err == *SB5020* && $err != *SB5068* ]]; chk 75.53

# 75.54 control: `args` is the other undeclared collection, and subscripts.
# (The DD#100 slots A..E are the third undeclared case; spec/collparam.sh
# covers them.)
run_sash 'f() { echo "${args[0]}"; }
f one'
[[ $rc = 0 && $out = "one" && -z $err ]]; chk 75.54

# SB5068 must see imported cells in arithmetic tests, not only bare subscripts.
run_sash 'str s=5
(( ${s[0]} > 0 )) && echo yes'
[[ $rc = 1 && -z $out && $err == *SB5068* && -z $rerr ]]; chk 75.230

run_sash 'str s=5
if (( ${s[0]} > 0 )) { echo yes }'
[[ $rc = 1 && -z $out && $err == *SB5068* && -z $rerr ]]; chk 75.231

run_sash 'int s=5
(( ${s[0]} > 0 )) && echo yes'
[[ $rc = 1 && -z $out && $err == *SB5068* && -z $rerr ]]; chk 75.232

run_sash 'str s=5
int i=0
while (( ${s[0]} > i )) { (( i += 1 )) }'
[[ $rc = 1 && -z $out && $err == *SB5068* && -z $rerr ]]; chk 75.233

run_sash 'str s=5
if (( ${s[0]:-0} > 0 )) { echo yes }'
[[ $rc = 1 && -z $out && $err == *SB5068* && -z $rerr ]]; chk 75.234

run_sash 'str s=5
if (( $s[0]:-0 > 0 )) { echo yes }'
[[ $rc = 1 && -z $out && $err == *SB5068* && -z $rerr ]]; chk 75.235

# The import can be inside a bare collection subscript's arithmetic index.
run_sash 'str s=0
int array a=(5)
if (( a[${s[0]:-0}] > 0 )) { echo yes }'
[[ $rc = 1 && -z $out && $err == *SB5068* && -z $rerr ]]; chk 75.236

# Statement recursion owns a capture's producer: report its one mistake once.
# 75.243 replaces 75.237, whose capture body declared `s` itself (DD#139).
run_sash 'fn f {
str s=5
value=$(/bin/echo $(( ${s[0]:-0} + 1 )))
attest value -n
echo "$value"
}
f'
[[ $rc = 1 && -z $out && -z $rerr && $err == *':3:19: error [SB5068]'* \
   && $(grep -cF '[SB5068]' <<< "$err") = 1 ]]; chk 75.243

# A string collection still owes conversion, rather than being called a scalar.
run_sash 'array s=(5)
(( ${s[0]} > 0 )) && echo yes'
[[ $rc = 1 && -z $out && $err == *SB4030* && $err == *'string cell'* \
   && $err != *SB5068* && -z $rerr ]]; chk 75.238

run_sash 'array s=(5)
if (( ${s[0]:-0} > 0 )) { echo yes }'
[[ $rc = 0 && $out = yes && -z $err && -z $rerr ]]; chk 75.239

# Dispositions keep their cell subject in ParameterExpansion, in every context.
run_sash 'str s=5
echo "${s[0]:-zero}"'
[[ $rc = 1 && -z $out && $err == *SB5068* && -z $rerr ]]; chk 75.240

run_sash 'int s=5
echo $(( ${s[0]:?missing} ))'
[[ $rc = 1 && -z $out && $err == *SB5068* && -z $rerr ]]; chk 75.241

run_sash 'str s=5
/bin/echo ${s[0]:!~}'
[[ $rc = 1 && -z $out && $err == *SB5068* && -z $rerr ]]; chk 75.242

# --- SB5068 per binding, and in an attest predicate (journal 701) ---
# The check's "introduced" set enumerated main, the handlers and function
# bodies -- never a capture's own locals or a predicate binder. Such a scalar
# was "introduced nowhere", so SB5068 stayed silent, and native read the
# scalar as a collection table. DD#139 retired capture bodies, and with them
# 75.172-75.176; 75.244 keeps their per-binding claim for functions.

# 75.244 sibling functions each own an `s`: the array one subscripts, the
# scalar one is SB5068 -- decided per binding, not per spelling
run_sash 'fn f { array s; s[0]=1; echo ${s[0]} }
fn g { s=abc; echo ${s[0]} }
x=$(f)
y=$(g)
echo "$x $y"'
[[ $rc != 0 && -z $out && $err == *':2:20: error [SB5068]'* \
   && $(grep -cE 'SB5068' <<< "$err") = 1 ]]; chk 75.244

# 75.177 an attest predicate's binder is a scalar element, not a collection
run_sash 'argv a
attest v in a [[ ${v[0]} == p ]]
echo ok'
[[ $rc != 0 && -z $out && $err == *SB5068* ]]; chk 75.177

# ── DD#75 §2 / DD#102: `strlen` names the byte-length question, of a VALUE ──
# `len` dispatched on the operand's TYPE — bytes for a scalar, elements for a
# collection — so two different questions shared one spelling with nothing at
# the call site to say which was being asked. `strlen` asks for bytes outright
# and does not dispatch. It is int-typed like `len`, so it is legal in `$( )`,
# as an `int` initialiser, and as an arith sexpr operand.
#
# DD#102: the operand is a VALUE, lowered exactly as `toupper`'s is. `strlen`
# was the only non-collection intrinsic that resolved a NAME, so the adjacent
# `toupper s` and `strlen s` asked about different things — the first about the
# one-character string "s", the second about the variable `s`.
run_sash 'str s = hello
echo $(strlen $s)'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk 75.55

# 75.56 int-typed: assigning to an `int` is not SB4030
run_sash 'str s = hello
int n = $(strlen $s)
echo $n'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk 75.56

# 75.57 empty scalar is 0 bytes, not an error
run_sash 'str s = ""
echo $(strlen $s)'
[[ $rc = 0 && $out = "0" && -z $err ]]; chk 75.57

# 75.58 `$s` and `s` are DIFFERENT operands, exactly as they are to `toupper`:
# the sigil is the whole difference between the variable and a literal word.
# Before DD#102 both spellings named the variable and this printed "5 5".
run_sash 'str s = hello
echo "$(strlen $s) $(strlen s)"'
[[ $rc = 0 && $out = "5 1" && -z $err ]]; chk 75.58

# 75.59 arith sexpr operand (DD#58).
run_sash 'str s = hello
int n = $(( (strlen $s) * 2 ))
echo $n'
[[ $rc = 0 && $out = "10" && -z $err ]]; chk 75.59

# 75.60 the sexpr operand keeps the same distinction. The rebuild that feeds
# an int intrinsic from sexpr args collapsed `Var` and `DollarVar` into one
# `Literal` — lossless while every int intrinsic resolved a name, and silently
# wrong the moment `strlen` took a value: `(strlen $s)` measured the name.
run_sash 'str s = hello
echo "$s" > /dev/null
int n = $(( (strlen s) * 2 ))
echo $n'
[[ $rc = 0 && $out = "2" && -z $err ]]; chk 75.60

# 75.166 ..and the two spellings of that operand must agree. `validate`'s read
# enumerator walked every sexpr argument as a variable read, which is the
# *pre*-DD#102 model in which every int intrinsic resolved a name. So the word
# form answered 6 while the sexpr form rejected the same operand with SB5031 —
# the diagnostic DD#102 retires outright: "an unknown bare word is a string
# literal, not a missing variable, so there is nothing to report". Asserting
# both in one program is what makes a future divergence impossible to miss.
run_sash 'echo "$(strlen nosuch) $(( (strlen nosuch) ))"'
[[ $rc = 0 && $out = "6 6" && -z $err ]]; chk 75.166

# 75.167 the same phantom read had a second, quieter direction. The read sink
# feeds SB5050 as well as SB5031, so crediting the bare word with a read hid a
# genuinely dead variable that the word form reports. `s` is written and never
# read here: `(strlen s)` measures the one-character string "s".
run_sash 'str s = hello
echo $(( (strlen s) ))'
[[ $rc != 0 && -z $out && $err == *SB5050* ]]; chk 75.167

# 75.168 `len` is unchanged and must stay so: its operand is a collection
# *name*, so a bare word there really is a read and an unknown one really is
# SB5031. This is the spec that fails if the fix is widened from the
# value-taking family to every sexpr callee.
run_sash 'echo $(( (len nosuch) ))'
[[ $rc != 0 && -z $out && $err == *SB5031* ]]; chk 75.168

# 75.169 and the `$` spelling is still a read for `strlen` too — only the bare
# word became a literal.
run_sash 'echo $(( (strlen $nosuch) ))'
[[ $rc != 0 && -z $out && $err == *SB5031* ]]; chk 75.169

# 75.61 a collection name is a word like any other — `strlen a` measures the
# one-character string "a", just as `toupper a` yields "A". This used to be
# SB4030 ("needs a scalar"), which only made sense while the operand was a
# name. `len` remains the way to count a collection.
run_sash 'array a = ( x y z )
echo "$(strlen a) $(len a)"'
[[ $rc = 0 && $out = "1 3" && -z $err ]]; chk 75.61

# 75.62-75.65 every spelling `len` cannot resolve as a name, `strlen` now
# takes as a value. All four were SB5062/SB5039 rejections under the name
# operand; under DD#102 each is an ordinary argument evaluation.
run_sash 'str s = hello
echo $(strlen "$s")'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk 75.62

# a bare word is its own text, not a missing variable
run_sash 'echo $(strlen hello)'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk 75.63

run_sash 'echo $(strlen $(echo hi))'
[[ $rc = 0 && $out = "2" && -z $err ]]; chk 75.64

# 75.65 the cell form, which the name operand could not express at all. A cell
# is a scalar, so `${a[0]}` was always a coherent question; it was rejected
# only because `a[0]` is not a name. DD#102 dissolves the question — a cell
# interpolates like any other value. (The converter needs this for bash's
# `${#a[i]}`.)
run_sash 'array a = ( hello xy )
echo $(strlen ${a[0]})'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk 75.65

# ── DD#77 `[[ i? EXPR ]]` — strict integer-validity test ──
# True iff the operand's value is a complete integer (sign + decimal digits, or
# a 0x/0o/0b prefix with valid digits; empty/unset → false). Lets an author
# validate/branch before converting.
# DD#93 Part C renamed this operator from `-i` to `i?` (hard, no alias).
# 77.1 literal integer → true
run_sash 'if [[ i? 42 ]]; then echo yes; else echo no; fi'
[[ $rc = 0 && $out = "yes" && -z $err ]]; chk 77.1
# 77.2 non-numeric → false
run_sash 'if [[ i? abc ]]; then echo yes; else echo no; fi'
[[ $rc = 0 && $out = "no" && -z $err ]]; chk 77.2
# 77.3 a set numeric string var → true
run_sash 's=42; if [[ i? $s ]]; then echo yes; else echo no; fi'
[[ $rc = 0 && $out = "yes" && -z $err ]]; chk 77.3
# 77.4 partial-numeric (trailing junk) → false (strict, no partial parse)
run_sash 's=42abc; if [[ i? $s ]]; then echo yes; else echo no; fi'
[[ $rc = 0 && $out = "no" && -z $err ]]; chk 77.4
# 77.5 negative and radix-prefixed → true
run_sash 's=-7; if [[ i? $s ]] && [[ i? 0xff ]]; then echo yes; else echo no; fi'
[[ $rc = 0 && $out = "yes" && -z $err ]]; chk 77.5
# 77.6 empty → false
run_sash 's=; if [[ i? $s ]]; then echo yes; else echo no; fi'
[[ $rc = 0 && $out = "no" && -z $err ]]; chk 77.6
# 77.7 DG's example: validate-or-sanitize, then use (composes with =~ s///g)
run_sash 's=42abc; [[ i? $s ]] || s =~ s/\D//g; echo $s'
[[ $rc = 0 && $out = "42" && -z $err ]]; chk 77.7
# 77.8 range-checked: i64::MAX is valid, MAX+1 is not (DD#77, DG). All backends.
run_sash 'if [[ i? 9223372036854775807 ]] && ! [[ i? 9223372036854775808 ]]; then echo ok; else echo no; fi'
[[ $rc = 0 && $out = "ok" && -z $err ]]; chk 77.8
# 77.9 a validated value converts safely; `i?` guarantees no overflow trap.
run_sash 's=100; [[ i? $s ]] && echo $(( ${s:-0} * 2 ))'
[[ $rc = 0 && $out = "200" && -z $err ]]; chk 77.9

# ── DD#77 conversion dispositions over the strict grammar ────────────
# 77.1-77.9 above cover the `i?` TEST (sash_is_int). These cover the
# CONVERSION — `${s:-N}` / `${s:?M}` in arithmetic, i.e. sash_atoi_or and
# sash_atoi_or_abort over parse_strict_i64. hint.2/hint.3 only ever passed
# a well-formed value, so every edge of the grammar was uncovered; the only
# tests of it were in sash-rt-tests/tests/unit_tests.rs, against the raw
# `sash_atoi`, whose lenient C-atoi behaviour no sash program can reach.
# 77.10 leading whitespace is not part of the grammar — `:-` takes the default
run_sash 's="  42"
int n=$(( ${s:-7} ))
echo $n'
[[ $rc = 0 && $out = "7" && -z $err ]]; chk 77.10

# 77.11 …and `:?` aborts with the given message rather than parsing it
run_sash 's="  42"
int n=$(( ${s:?not an int} ))
echo $n'
[[ $rc != 0 && $rerr == *"not an int"* ]]; chk 77.11

# 77.12 trailing junk is rejected whole — no partial parse to 42 (cf. 77.4)
run_sash 's="42abc"
int n=$(( ${s:-7} ))
echo $n'
[[ $rc = 0 && $out = "7" && -z $err ]]; chk 77.12

# 77.13 a leading `+` IS part of the grammar and converts
run_sash 's="+42"
int n=$(( ${s:-7} ))
echo $n'
[[ $rc = 0 && $out = "42" && -z $err ]]; chk 77.13

# 77.14 leading zeros are decimal, not octal — `007` is 7, not an error
run_sash 's="007"
int n=$(( ${s:-9} ))
echo $n'
[[ $rc = 0 && $out = "7" && -z $err ]]; chk 77.14

# 77.15 out-of-range input is a DISPOSITION concern, not an arithmetic
# overflow trap (DD#77): i64::MAX+1 is simply not a valid integer, so `:-`
# yields the default and the program exits 0. Contrast 25.8, where an
# operation overflows and the trap fires.
run_sash 's="9223372036854775808"
int n=$(( ${s:-7} ))
echo $n'
[[ $rc = 0 && $out = "7" && -z $err ]]; chk 77.15

# 77.16 …while i64::MIN itself is in range and converts exactly
run_sash 's="-9223372036854775808"
int n=$(( ${s:-7} ))
echo $n'
[[ $rc = 0 && $out = "-9223372036854775808" && -z $err ]]; chk 77.16

# ── DD#93 Part C: content-shape tests `p?` / `g?` ──
# Sibling shape tests to `i?`, spelled with the same `?` suffix (kept out of
# bash's saturated `-X` namespace). Each is "non-empty AND every byte in an
# ASCII class": `p?` printable (0x20–0x7E), `g?` graph (0x21–0x7E, printable
# non-space). General operators — valid anywhere a unary test is, not only in
# `attest`.
# 93.10 p? on printable text → true
run_sash 'if [[ p? hello ]]; then echo yes; else echo no; fi'
[[ $rc = 0 && $out = "yes" && -z $err ]]; chk 93.10
# 93.11 p? admits the space (0x20) — that is the whole difference from g?
run_sash 's="a b"; if [[ p? $s ]]; then echo yes; else echo no; fi'
[[ $rc = 0 && $out = "yes" && -z $err ]]; chk 93.11
# 93.12 p? on empty → false (non-empty is required, as for i?)
run_sash 's=; if [[ p? $s ]]; then echo yes; else echo no; fi'
[[ $rc = 0 && $out = "no" && -z $err ]]; chk 93.12
# 93.13 g? on printable non-space → true (punctuation/digits included)
run_sash 's=/usr/bin:42; if [[ g? $s ]]; then echo yes; else echo no; fi'
[[ $rc = 0 && $out = "yes" && -z $err ]]; chk 93.13
# 93.14 g? rejects an embedded space
run_sash 's="a b"; if [[ g? $s ]]; then echo yes; else echo no; fi'
[[ $rc = 0 && $out = "no" && -z $err ]]; chk 93.14
# 93.15 g? on empty → false
run_sash 's=; if [[ g? $s ]]; then echo yes; else echo no; fi'
[[ $rc = 0 && $out = "no" && -z $err ]]; chk 93.15
# 93.16 ASCII-only: high bytes (≥ 0x80) are rejected by both. A UTF-8-aware
# variant would get a distinct spelling (DD#93); ambiguous non-ASCII is part
# of what a shape test screens out.
run_sash 'if [[ p? café || g? café ]]; then echo yes; else echo no; fi'
[[ $rc = 0 && $out = "no" && -z $err ]]; chk 93.16
# 93.17 general operators: compose with ! and && like any unary test
run_sash 's=abc; if ! [[ i? $s ]] && [[ g? $s ]]; then echo ok; else echo no; fi'
[[ $rc = 0 && $out = "ok" && -z $err ]]; chk 93.17
# 93.18 …and drive a while loop (not attest-only)
run_sash 'n=3; while [[ i? $n ]]; do echo $n; n=; done'
[[ $rc = 0 && $out = "3" && -z $err ]]; chk 93.18
# 93.19 the `-i` → `i?` rename is hard: `-i` is no longer an operator, so it
# is a bare word and the test no longer parses (DD#93 Part C, no alias).
run_sash 'if [[ -i 42 ]]; then echo yes; else echo no; fi'
[[ $rc != 0 && -z $out && $err == *SB4014* ]]; chk 93.19


# ------------------------------------------- string operations on an int var
# Asking an int-typed slot for a string pointer panicked at codegen
# (`types.rs:29`, "expected string var, got int"). The comment there asserted
# the Int arm was "not user-reachable input"; it was. `${n#…}`/`${n^^}` are
# already rejected at parse (SB4034, DD#65 pruned operators), so the live
# cases were substring and a redirect target.

# ice.11 substring of an int variable is a type error, not a panic
run_sash 'int n=512; v=${n:1:2}; echo $v'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err != *ICE* ]]; chk ice.11

# ice.12 …in a command argument too
run_sash 'int n=512; echo ${n:1:2}'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err != *ICE* ]]; chk ice.12

# ice.13 an int variable as a redirect target is a type error, not a panic
run_sash 'int n=5; echo hi > $n'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err != *ICE* ]]; chk ice.13

# ── DD#75 §2 amendment + DD#100 Part D: one spelling per question ──
# `len` dispatched on the operand's TYPE — bytes for a scalar, elements for a
# collection — so two questions shared one spelling with nothing at the call
# site to say which was being asked. `len` is collection-only now and `strlen`
# asks for bytes. Separately, DD#100 Part D drops the splat operand: `len @a`
# and `join @a SEP` were exact synonyms of the bare-name forms.

# 75.66 `len <scalar>` names the replacement
run_sash 'str s = hello
echo $(len s)'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *'$(strlen $s)'* ]]; chk 75.66

# 75.67 a loop variable is a scalar too — this was the polymorphic case
run_sash 'array a=(hi bye); for e in @a; do echo $(len e); done'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 75.67

# 75.68 `len` still counts an array, and `strlen` still measures a string
run_sash 'array a=(x y z); str s=hello
echo "$(len a) $(strlen $s)"'
[[ $rc = 0 && $out = "3 5" && -z $err ]]; chk 75.68

# 75.69 DD#100 Part D: the splat operand is gone from `len`
run_sash 'array a=(x y z); echo $(len @a)'
[[ $rc != 0 && -z $out && $err == *SB5062* ]]; chk 75.69

# 75.70 …and from `join`
run_sash 'array a=(x y z); echo $(join @a ",")'
[[ $rc != 0 && -z $out && $err == *SB5062* ]]; chk 75.70

# 75.71 `for … in @a` is NOT affected — a splat is still a for-in source and a
# command argument; only the name-resolving builtins stopped taking one.
run_sash 'array a=(x y z); for e in @a; do echo $e; done'
[[ $rc = 0 && $out = $'x\ny\nz' && -z $err ]]; chk 75.71

# 75.72 SB5025 used to recommend the spelling DD#100 Part D removes
run_sash 'array a=(x y); x=@a; /bin/echo "$x"'
[[ $rc != 0 && $err == *SB5025* && $err == *'$(join a)'* && $err != *'$(join @a)'* ]]; chk 75.72

# 75.73 an undeclared name given a collection value reports THAT, not a
# misleading "`f` is a scalar" from the new `len` check running first
run_sash 'f=(a b c); echo $(len f)'
[[ $rc != 0 && -z $out && $err == *SB5055* ]]; chk 75.73

# 75.74 `join ARRAY SEP` joins with the separator in every backend.
run_sash 'array a=(x y z); echo $(join a ,)'
[[ $rc = 0 && $out = "x,y,z" && -z $err ]]; chk 75.74

# 75.75 the one-arg bare-name form likewise lowers in every backend.
run_sash 'array a=(one two three); echo $(join a)'
[[ $rc = 0 && $out = "one two three" && -z $err ]]; chk 75.75

# 75.76 the SB5062 advice no longer recommends the splat DD#100 Part D
# removed — telling the user to write a spelling the validator rejects
run_sash 'array a=(x y); echo $(join "a b" ,)'
[[ $rc != 0 && $err == *SB5062* && $err != *splat* ]]; chk 75.76

# ── `len` is collection-only for BOTH spellings of a name (DG 2026-09-12) ──
# DD#75 §2 made `len` answer only the element-count question, and `len s` was
# rejected. `len $s` was not: the type check resolved an operand name through
# `join_operand_name`, which returned "" for a `$`-sigilled expansion, so the
# guard never ran and the byte length came back — the exact dispatch-on-type
# behaviour DD#75 removed, reachable by adding one character.

# 75.77 the spelling that slipped through
run_sash 'str s=hello; echo $(len $s)'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 75.77

# 75.78 it reports the same thing as the bare spelling, naming the variable
run_sash 'str s=hello; echo $(len $s)'
[[ $err == *'`s` is a scalar'* && $err == *strlen* ]]; chk 75.78

# 75.79 an int scalar is equally not a collection through the `$` spelling
run_sash 'int n=42; echo $(len $n)'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 75.79

# 75.80 control: the guard still fires on the bare spelling, and neither
# spelling disturbs a real collection operand
run_sash 'array a=(x y z); map m=([k]=v); echo "$(len a) $(len m)"'
[[ $rc = 0 && $out = "3 1" && -z $err ]]; chk 75.80

# ── Diagnostic advice must be a form the compiler accepts ──
# A diagnostic's message is a string literal: nothing compiles it and nothing
# tests it. When the accepted surface moves, the rejection stays correct and
# the advice silently rots — leaving the worst failure mode there is, where
# the compiler tells you to write something and then rejects that too.
# Three instances found: SB4035 (`${a[i]}`), SB5030 (`$(join @a)`), and the
# string→int hint below. Each pins BOTH the message text and a RUN of the
# form it recommends; asserting text alone is how SB5030 survived being
# found, written down, and assigned.

# hint.1 the string→int hint used to read "use `$(($var))`", which is itself
#        SB4030 — "a string→int conversion must carry a disposition". It sent
#        the user from one SB4030 to another.
run_sash 's=5
int n=$s
echo $n'
[[ $rc != 0 && $err == *SB4030* && $err == *'must carry a disposition'* \
   && $err != *'use `$(($var))`'* ]]; chk hint.1

# hint.2 …and the `:-` form it now recommends compiles and runs
run_sash 's=5
int n=$(( ${s:-0} ))
echo $n'
[[ $rc = 0 && $out = 5 && -z $err ]]; chk hint.2

# hint.3 …as does the `:?` form
run_sash 's=7
int n=$(( ${s:?not an int} ))
echo $n'
[[ $rc = 0 && $out = 7 && -z $err ]]; chk hint.3

# hint.4 the int→string direction: the hint names quoting, and quoting works
run_sash 's=hi
int v=1
s=$v
echo "$s"'
[[ $rc != 0 && $err == *SB4030* && $err == *'quote it'* ]]; chk hint.4

# hint.5 …and the recommended form runs
run_sash 's=hi
int v=1
s="$v"
echo "$s"'
[[ $rc = 0 && $out = 1 && -z $err ]]; chk hint.5

# hint.6 neither hint may name a placeholder that reads as a real variable.
#        `$var` looked like the user's own variable; `VAR` cannot be mistaken
#        for one. (The right-hand side is an arbitrary expression here — the
#        hint is not given its spelling, so a placeholder is the honest form.)
run_sash 's=5
int n=$s
echo $n'
[[ $rc != 0 && $err == *'${VAR:-0}'* && $err != *'$var'* ]]; chk hint.6

# ── map growth past the initial table capacity ───────────────────────
# sash_table_new floors capacity at 4, so table_grow (sash-rt/src/lib.rs)
# only runs at the 5th key. The largest map literal anywhere else in this
# corpus has 3 keys, so the rehash path had no spec coverage at all — its
# only test was sash-rt-tests/tests/unit_tests.rs, which aborts before it.
# 35.10 a map of 8 keys rehashes and every key still reads back
run_sash 'map m=([a]=1 [b]=2 [c]=3 [d]=4 [e]=5 [f]=6 [g]=7 [h]=8)
echo "${m[a]}${m[e]}${m[h]}"
echo $(len m)'
[[ $rc = 0 && $out = "158
8" && -z $err ]]; chk 35.10

# 35.11 keys inserted one at a time across the growth boundary survive it
run_sash 'map m=([k1]=v1)
m[k2]=v2; m[k3]=v3; m[k4]=v4; m[k5]=v5; m[k6]=v6
echo $(len m)
echo "${m[k1]}${m[k6]}"'
[[ $rc = 0 && $out = "6
v1v6" && -z $err ]]; chk 35.11

# --- SB5079: splatting a non-collection (the SB5068 defect, one op over) ---
# `@name` lowers to a collection traversal, so a scalar subject made the
# generated code read a `char*` as a `SashTable*`. Three segfaults and two
# compiler ICEs, all compiling clean beforehand.

# 75.81 a string subject in a for-in splat -- segfaulted
run_sash 'str s=hi
for x in @s {
echo $x
}'
[[ $rc != 0 && -z $out && $err == *SB5079* ]]; chk 75.81

# 75.82 a string subject to strlen -- segfaulted
run_sash 'str s=hi
echo $(strlen @s)'
[[ $rc != 0 && -z $out && $err == *SB5079* ]]; chk 75.82

# 75.83 an int subject -- compiler ICE (codegen/types.rs), as in SB5068
run_sash 'int i=5
for x in @i {
echo $x
}'
[[ $rc != 0 && -z $out && $err == *SB5079* ]]; chk 75.83

# 75.84 a scalar splatted into a user function -- segfaulted
run_sash 'fn f {
echo $(len args)
}
str s=hi
f @s'
[[ $rc != 0 && -z $out && $err == *SB5079* ]]; chk 75.84

# 75.85 an unintroduced name. SB5031 enumerates scalar READS, and a splat is
# not one, so unlike the subscript case this was NOT already covered -- it
# ICE'd. Reported under SB5031 all the same: it is the same mistake.
run_sash 'for x in @nosuch {
echo $x
}'
[[ $rc != 0 && -z $out && $err == *SB5031* ]]; chk 75.85

# 75.86 an array splat still traverses -- guards against over-rejection
run_sash 'array a=(1 2)
for x in @a {
echo $x
}'
[[ $rc = 0 && $out == *"1"* && $out == *"2"* && -z $err ]]; chk 75.86

# 75.87 a map splat still traverses its values
run_sash 'map m=([k]=v [j]=w)
for x in @m {
echo $x
}'
[[ $rc = 0 && $out == *"v"* && $out == *"w"* && -z $err ]]; chk 75.87

# DD#139 retired 75.178 and 75.179 (SB5079 for a capture body's own scalar
# splat, journal 701) and their control 75.181: a capture owns no locals now.
# 75.180 and 75.184 keep the claim for function bodies.

# 75.180 a function body is visited once: both diagnostics were printed twice
run_sash 'fn f {
str s=abc
echo ${s[0]}
str t=hi
for v in @t {
echo $v
}
}
f'
[[ $rc != 0 && -z $out && $(grep -cE 'SB5068' <<< "$err") = 1 \
   && $(grep -cE 'SB5079' <<< "$err") = 1 ]]; chk 75.180

# 75.88 strlen of a collection splat is REJECTED (SB5070). DD#102 made strlen
# take a value like toupper, but SB5070's operand set -- written before that
# decision -- still classed it with the name-taking `len`/`join`, so `strlen @a`
# was the one silent join left in the language: it quietly meant
# `strlen "$(join a ' ')"`. DG: "strlen should only work on scalars, not
# collections."
run_sash 'array a=(12 345)
echo $(strlen @a)'
[[ $rc != 0 && -z $out && $err == *SB5070* ]]; chk 75.88

# 75.89 an array splatted into a user function still arrives as args
run_sash 'fn f {
array _=(@args)
echo $(len args)
}
array a=(1 2)
f @a'
[[ $rc = 0 && $out = "2" && -z $err ]]; chk 75.89

# --- SB5070 claims only COLLECTION splats ---
# Its message asserts "`@x` is an array splat" and advises `join x SEP`. For a
# scalar or an unintroduced subject both halves are false, and the remedy it
# names is itself rejected -- so it must defer to SB5079/SB5031.

# 75.90 a scalar subject in a scalar-operand intrinsic is SB5079, not SB5070
run_sash 'str s=hi
echo $(toupper @s)'
[[ $rc != 0 && -z $out && $err == *SB5079* && $err != *SB5070* ]]; chk 75.90

# 75.91 an unintroduced subject is SB5031, not SB5070
run_sash 'echo $(toupper @nosuch)'
[[ $rc != 0 && -z $out && $err == *SB5031* && $err != *SB5070* ]]; chk 75.91

# 75.184 ... even when another function has an array of the same spelling.
# SB5070 asked a program-wide union of spellings, so `f`'s array made `g`'s
# scalar an "array splat" and advised a `join` that is itself rejected; it now
# asks the bound program (journal 701).
run_sash 'fn f { array s=(1); /bin/echo @{s:-z} }
fn g { str s=x; /bin/echo $(toupper @s) }
f
g'
[[ $rc != 0 && -z $out && $err == *SB5079* && $err != *SB5070* ]]; chk 75.184

# 75.92 a DD#100 collection slot has no declaration in scope but IS a
# collection, so SB5070 still claims it
run_sash 'fn f {
echo $(toupper @A)
}
array a=(x)
f =a'
[[ $rc != 0 && -z $out && $err == *SB5070* ]]; chk 75.92

# 75.93 the form SB5070 advises actually works
run_sash 'array a=(12 345)
echo $(strlen "$(join a ,)")'
[[ $rc = 0 && $out = "6" && -z $err ]]; chk 75.93

# 75.94 `len args` counts the arguments of the enclosing function. `args` is
# the function-local argv collection, so DD#75's collection-only `len` takes
# it directly. Reached `check_len_operand`'s `name == "args"` arm, which no
# spec had exercised.
run_sash 'fn f {
array _=(@args)
echo $(len args)
}
f a b c'
[[ $rc = 0 && $out = "3" && -z $err ]]; chk 75.94

# 75.95 it agrees with $# for the same frame
run_sash 'fn f {
array _=(@args)
echo "$(len args) $#"
}
f x y'
[[ $rc = 0 && $out = "2 2" && -z $err ]]; chk 75.95

# 75.96 zero arguments is 0, not an error
run_sash 'fn f {
echo "$(len args) $#"
}
f'
[[ $rc = 0 && $out = "0 0" && -z $err ]]; chk 75.96

# 75.97 an empty string is an argument: counted, not skipped
run_sash 'fn f {
array _=(@args)
echo "$(len args) $#"
}
f "" ""'
[[ $rc = 0 && $out = "2 2" && -z $err ]]; chk 75.97

# 75.98 `args` is per-frame -- a nested call does not disturb the caller's
run_sash 'fn g {
array _=(@args)
echo "g=$(len args)"
}
fn f {
array _=(@args)
g x y z
echo "f=$(len args)"
}
f a b'
[[ $rc = 0 && $out = "g=3
f=2" && -z $err ]]; chk 75.98

# 75.100 `args` is indexed, not associative, so `keys` refuses it the same
# way it refuses any array
run_sash 'fn f {
for k in $(keys args) {
echo "$k"
}
}
f m n'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 75.100

# ---------------------------------------------------------------------------
# Substring operands must be decimal integers (SB4030).
#
# A substring is lowered as an integer CONSTANT, and the parse used to fall
# back to 0 on anything it could not read. So `${s:1x}` silently yielded the
# whole string, and `${s:1+1}` — which bash evaluates, printing `cdef` —
# yielded `abcdef` here. Unparseable now means reject.
# ---------------------------------------------------------------------------

# sub.1 the working forms are untouched: plain offset
run_sash 'str s="abcdef"
echo ${s:1}'
[[ $rc = 0 && $out = "bcdef" && -z $err ]]; chk sub.1

# sub.2 offset and length
run_sash 'str s="abcdef"
echo ${s:2:3}'
[[ $rc = 0 && $out = "cde" && -z $err ]]; chk sub.2

# sub.3 the parenthesised form is the ONLY way to write a negative offset —
# bare `${s:-2}` is the `:-` disposition, not a substring.
run_sash 'str s="abcdef"
echo ${s:(-2)}'
[[ $rc = 0 && $out = "ef" && -z $err ]]; chk sub.3

# sub.4 an omitted length is 0, as in bash
run_sash 'str s="abcdef"
echo "[${s:1:}]"'
[[ $rc = 0 && $out = "[]" && -z $err ]]; chk sub.4

# sub.5 trailing garbage in the offset
run_sash 'str s="abcdef"
echo ${s:1x}'
[[ $rc != 0 && $err == *SB4030* ]]; chk sub.5

# sub.6 trailing garbage in the length
run_sash 'str s="abcdef"
echo ${s:0:3x}'
[[ $rc != 0 && $err == *SB4030* ]]; chk sub.6

# sub.7 a space is not a separator — bash calls this a syntax error
run_sash 'str s="abcdef"
echo ${s:1 2}'
[[ $rc != 0 && $err == *SB4030* ]]; chk sub.7

# sub.8 no arithmetic is evaluated. bash prints `cdef`; this used to print the
# whole string, which is the divergence that made the silent 0 a bug.
run_sash 'str s="abcdef"
echo ${s:1+1}'
[[ $rc != 0 && $err == *SB4030* ]]; chk sub.8

# sub.9 ... including the parenthesised spelling, retained in the diagnostic.
run_sash 'str s="abcdef"
echo ${s:(1+1)}'
[[ $rc != 0 && $err == *SB4030* && $err == *'`(1+1)` is not'* ]]; chk sub.9

# sub.10 a third part was silently ignored
run_sash 'str s="abcdef"
echo ${s:1:2:3}'
[[ $rc != 0 && $err == *SB4030* ]]; chk sub.10

# ── decl.*  declaration initializer shape (SB4064) and `+=` (SB4065) ──
# Before 2026-09-22 NOTHING checked that a declaration's initializer matched
# the kind being declared, in either direction. A scalar into a collection
# slot compiled clean and SEGFAULTED on the first read (`len a` returned
# uninitialised memory rather than faulting); an array literal into a scalar
# silently produced "". bash reads `declare -a a=x` as `a[0]=x`, but sash has
# no implicit one-element promotion — DG chose to reject the mismatch.

# decl.1-decl.4 scalar value into a collection slot — every one segfaulted
run_sash 'array a=x; echo "${a[0]}"'
[[ $rc != 0 && -z $out && $err == *SB4064* ]]; chk decl.1
run_sash 'array a=""; echo "${a[0]}"'
[[ $rc != 0 && -z $out && $err == *SB4064* ]]; chk decl.2
run_sash 'map m=v; echo "${m[k]}"'
[[ $rc != 0 && -z $out && $err == *SB4064* ]]; chk decl.3
run_sash 'array a=$(echo x); echo "${a[0]}"'
[[ $rc != 0 && -z $out && $err == *SB4064* ]]; chk decl.4

# decl.5-decl.7 the mirror: a `( … )` literal into a scalar slot
run_sash 'str s=(x); echo "$s"'
[[ $rc != 0 && -z $out && $err == *SB4064* ]]; chk decl.5
run_sash 'int n=(1); echo "$n"'
[[ $rc != 0 && -z $out && $err == *SB4064* ]]; chk decl.6
run_sash 'const c=(1); echo "$c"'
[[ $rc != 0 && -z $out && $err == *SB4064* ]]; chk decl.7

# decl.8-decl.11 `+=` in a declaration: it creates, so there is nothing to
# append to. `array a+=(x)` was the worst of these -- the `=` branch checked
# for `(` and the `+=` branch did not, so `(x)` parsed as the STRING "(x)".
run_sash 'array a+=(x); echo "${a[0]}"'
[[ $rc != 0 && -z $out && $err == *SB4065* ]]; chk decl.8
run_sash 'array a+=x; echo "${a[0]}"'
[[ $rc != 0 && -z $out && $err == *SB4065* ]]; chk decl.9
run_sash 'str s+="a"; echo "$s"'
[[ $rc != 0 && -z $out && $err == *SB4065* ]]; chk decl.10
run_sash 'int n+=1; echo "$n"'
[[ $rc != 0 && -z $out && $err == *SB4065* ]]; chk decl.11

# decl.12-decl.17 the valid forms still work. decl.12/decl.15 matter most:
# a BARE declaration used to be an in-band `Literal("")`, indistinguishable
# from the explicit `array a=""` of decl.2 -- it is now `value: None`.
run_sash 'array a; a[0]=z; echo "${a[0]}"'
[[ $rc = 0 && $out = "z" && -z $err ]]; chk decl.12
run_sash 'array a=(); echo "$(len a)"'
[[ $rc = 0 && $out = "0" && -z $err ]]; chk decl.13
run_sash 'map m=(); echo "$(len m)"'
[[ $rc = 0 && $out = "0" && -z $err ]]; chk decl.14
run_sash 'map m; m[k]=v; echo "${m[k]}"'
[[ $rc = 0 && $out = "v" && -z $err ]]; chk decl.15
run_sash 'int n; echo "$n"'
[[ $rc = 0 && $out = "0" && -z $err ]]; chk decl.16
run_sash 'str s; echo "[$s]"'
[[ $rc = 0 && $out = "[]" && -z $err ]]; chk decl.17

# decl.18-decl.20 append is still fine as a STATEMENT, once declared
run_sash 'str s="a"; s+="b"; echo "$s"'
[[ $rc = 0 && $out = "ab" && -z $err ]]; chk decl.18
run_sash 'array a=(x); a+=(y); echo "${a[1]}"'
[[ $rc = 0 && $out = "y" && -z $err ]]; chk decl.19
run_sash 'int n=1; n+=2; echo "$n"'
[[ $rc = 0 && $out = "3" && -z $err ]]; chk decl.20

# ── SB4064 must not shadow SB5025 (DD#117 follow-up) ─────────────────
# `array a=$(argv …)` is a scalar into a collection, so DD#117's SB4064
# matched it — and SB4064 runs in an earlier phase that exits before
# SB5025's, which made the better diagnostic unreachable. SB4064's own
# advice ("write `a=(…)`") is wrong here: `array a=($(argv 1))` is
# rejected in turn. SB4064 defers to SB5025 for this one shape.

# decl.21 an argv splat in an array declaration keeps SB5025's advice
run_sash 'array a=$(argv 1); echo "${a[0]}"' x y z
[[ $rc != 0 && -z $out && $err == *SB5025* ]]; chk decl.21

# decl.22 likewise for a map declaration
run_sash 'map m=$(argv 1); echo "${m[k]}"' x y z
[[ $rc != 0 && -z $out && $err == *SB5025* ]]; chk decl.22

# decl.23 control: a NON-argv command substitution still gets SB4064
run_sash 'array a=$(echo x); echo "${a[0]}"' x y z
[[ $rc != 0 && -z $out && $err == *SB4064* ]]; chk decl.23

# decl.24-decl.28 the int→string mismatch on a DECLARATION.
# hint.4/hint.5 cover the same mismatch on an *assignment* (`s=$v`), which is a
# different renderer: an assignment goes through check_assign_type_match, which
# builds the message from type_name()/type_name(), while a declaration goes
# through check_scalar_assignment's hard-coded String←Int arm. The two produce
# byte-identical text, so hint.4 passing said nothing about this arm — it was
# reached by no spec at all until these.

# decl.24 declaring a str from an int variable
run_sash 'int n = 5; str s = $n; echo "$s"'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *'quote it'* ]]; chk decl.24

# decl.25 …from an arithmetic expansion
run_sash 'str s = $(( 1 + 2 )); echo "$s"'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk decl.25

# decl.26 …and from a capture of an `-> int` function
run_sash 'fn f -> int { return 7 }; str s = $(f); echo "$s"'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk decl.26

# decl.27 control: a bare numeric literal is NOT an int value — it still declares
run_sash 'str s = 5; echo "$s"'
[[ $rc = 0 && $out = 5 && -z $err ]]; chk decl.27

# decl.28 control: the form the hint recommends compiles and runs
run_sash 'int n = 5; str s = "$n"; echo "$s"'
[[ $rc = 0 && $out = 5 && -z $err ]]; chk decl.28

# 75.109 `check_scalar_splat` built its `introduced` set from a program-wide
# union of scopes, so a function-local array splatted at top level RAN and
# printed its elements. DD#86 makes a name first assigned in a function body
# local, and the `$y` / `$a[0]` spellings of that read both reject -- only the
# splat leaked. (75.108 and 75.110 pinned the same set for a capture's own
# body, which DD#139 retired.)
run_sash 'fn f { array a=(1 2); /bin/echo @{a:-z}; }
f
/bin/echo @{a:-z}'
[[ $rc != 0 && -z $out && $err == *SB5031* ]]; chk 75.109

# 75.111 a splat inside the function that declares the array still traverses --
# guards the scope-aware check against rejecting the in-scope case.
run_sash 'fn f { array a=(1 2); /bin/echo @{a:-z}; }
f'
[[ $rc = 0 && $out = "1 2" && -z $err ]]; chk 75.111

# --- SB5070 must be keyed on the COMMAND, not on `$( )` syntax ---
# `match` is legal in two positions: a `$( )` value and a DD#70 must-consume
# boolean statement. The operand scan ran only over the first, so a splat in
# statement position reached `lower_value` as a scalar and ICEd the compiler
# ("ArraySplat (@a) must be expanded by the argv builder"). `cd` is
# statement-only and so was never scanned at all.

# 75.112 a splat in the PATTERN operand of a statement-position `match`
run_sash 'array a=(b)
str s=abc
if match "$s" @a; then echo y; else echo n; fi'
[[ $rc != 0 && -z $out && $err == *SB5070* ]]; chk 75.112

# 75.113 ... and in the SUBJECT operand
run_sash 'array a=(b)
if match @a xyz; then echo y; else echo n; fi'
[[ $rc != 0 && -z $out && $err == *SB5070* ]]; chk 75.113

# 75.114 `cd` takes a scalar path; a splat there ICEd
run_sash 'array a=(/tmp)
cd @a
echo ok'
[[ $rc != 0 && -z $out && $err == *SB5070* ]]; chk 75.114

# 75.115 the statement scan must reach nested bodies and if-conditions --
# the structural recursion carries it into the function and the condition
run_sash 'array a=(b)
fn f {
str s=abc
if match "$s" @a; then echo y; fi
}
f'
[[ $rc != 0 && -z $out && $err == *SB5070* ]]; chk 75.115

# 75.116 the `$( )` half must still report EXACTLY once -- the statement walk
# leaves out the one value command that the `$( )` form reports
run_sash 'array a=(b)
str s=abc
str r=$(match "$s" @a)
echo "$r"'
[[ $rc != 0 && -z $out && $(grep -c SB5070 <<< "$err") = 1 ]]; chk 75.116

# DD#139 retired 75.182 and 75.183, statements in a capture body that the
# value-command scan skipped (journal 701); 75.115 pins the scan for function
# bodies and if-conditions.

# 75.185 a suppressed value command is still the value command: reported
#        once. (`match` has a status for `-` to discard; the old spelling,
#        `$(- toupper @a)`, is now SB4076, journal 741.)
run_sash 'array a=(p q)
x=$(- match abc @a)
echo "$x"'
[[ $rc != 0 && -z $out && $(grep -cE 'SB5070' <<< "$err") = 1 ]]; chk 75.185

# 75.252-253 SB5070's remedy rewrites the splat where it stands. It used to put
# the joined text at argument 0 and drop a `-`, so for a splat in a later
# operand it advised rewriting the wrong one (journal 743).
# 75.252 a later operand of a suppressed value command
run_sash 'array b=(p q)
str s=abc
x=$(- sub "$s" @b z)
echo "$x"'
[[ $rc != 0 && -z $out && $err == *SB5070* \
   && $err == *'write `$(- sub … "$(join b SEP)" …)`'* ]]; chk 75.252
# 75.253 the pattern operand of a statement-position `match`
run_sash 'array b=(p q)
if match abc @b; then echo y; else echo n; fi'
[[ $rc != 0 && -z $out && $err == *SB5070* \
   && $err == *'write `match … "$(join b SEP)"`'* ]]; chk 75.253

# 75.117-75.127 the bulk-fill TARGET TYPE. A fill writes the DD#33 raw-8-byte
# i64 keys 0, 1, 2 …; a map is string-keyed, so filling one wrote a key of
# eight NUL bytes — a DD#87 breach reachable from ordinary safe code, which
# surfaced far downstream as `argument contains a NUL byte` at exec. DD#99
# settles the rule ("maps are built by assignment, not by `read`"); nothing
# enforced it, because `register_collection_target` only guarded against a
# SCALAR target and a map is in `collections` too.
#
# All six spellings reach the one check, so the cohort is really pinning the
# DISPATCH: which commands fill, and at which arity.
# 75.117 `read ARRAY` — the stdin form, target is the only arg
run_sash 'map m
read m
echo "k=$(len m)"'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 75.117
# 75.118 `read SRC ARRAY` — the split form, target is the SECOND arg
run_sash 'map m
str ln="a b"
read $ln m
echo "k=$(len m)"'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 75.118
# 75.119 `argv ARRAY` (DD#60)
run_sash 'map m
argv m
echo "k=$(len m)"'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 75.119
# 75.120 `argv N ARRAY` — the two-arg spelling, target last
run_sash 'map m
argv 1 m
echo "k=$(len m)"'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 75.120
# 75.121 `matchall S P ARRAY` (DD#63) — only the 3-arg form fills
run_sash 'map m
str s="abc"
matchall "$s" "." m || :
echo "k=$(len m)"'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 75.121
# 75.122 `match S P ARRAY` — singular match fills too
run_sash 'map m
str s="abc"
match "$s" "." m || :
echo "k=$(len m)"'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 75.122
# 75.123 POSITIVE control — a declared ARRAY target is the whole point of the
# form and must not be caught by the new check.
run_sash 'array a
read a
echo "n=$(len a)"'
[[ $rc = 0 && $out = "n=0" && -z $err ]]; chk 75.123
# 75.124 POSITIVE control — an UNDECLARED target still auto-declares to an
# array (DG 2026-07-08), so the check must key on the map declaration, not on
# the absence of one.
run_sash 'read u
echo "n=$(len u)"'
[[ $rc = 0 && $out = "n=0" && -z $err ]]; chk 75.124
# 75.125 the mirror: `readline` fills a SCALAR, and given an array it compiled
# and silently discarded the line, leaving len=0.
run_sash 'array a
readline a
echo "k=$(len a)"'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 75.125
# 75.126 …and given a map.
run_sash 'map m
readline m
echo "k=$(len m)"'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 75.126
# 75.127 POSITIVE control — `readline` into a DECLARED scalar, the shape the
# new check must not catch. Attest the pipe read (DD#127) so the assertion
# remains about the target's type.
run_sash 'str s
echo hi | readline s
attest s [[ $s == hi ]]
echo "[$s]"'
[[ $rc = 0 && $out = "[hi]" && -z $err ]]; chk 75.127

# 75.128-75.131 `keys` on a non-map used to be answered by a TAINT rule before
# the type rule could speak. `check_collection_reader_taint` had a `keys` arm
# that said "keys of tainted map 'a'" — but DD#93 closed every route to a
# tainted map at construction, so the only collection that could reach it was a
# tainted ARRAY. It therefore called an indexed array a map, preempted SB4030,
# and advised an `attest k v in a` that is itself rejected. It also hid the
# SB4030 above, since the taint pass runs before type_check. The arm is gone;
# the `join` one stays, because arrays genuinely can be tainted (taint.sh
# 60.37-60.41 pin that half).
# 75.128 a TAINTED indexed array — the only shape the deleted arm could reach.
# The useful complaint is the type error, and SB5020 must not appear.
run_sash 'argv 1 a
for k in $(keys a) { echo "$k" }' x y
[[ $rc != 0 && -z $out && $(grep -c SB4030 <<< "$err") = 1 && $err != *SB5020* ]]; chk 75.128
# 75.129 a CLEAN indexed array — same answer, which is the point: `keys` on an
# array is a type error whatever its taint, so taint was never the right axis.
run_sash 'array a=(x)
for k in $(keys a) { echo "$k" }'
[[ $rc != 0 && -z $out && $(grep -c SB4030 <<< "$err") = 1 && $err != *SB5020* ]]; chk 75.129
# 75.130 the legitimate use is untouched: a clean map still iterates.
run_sash 'map m=([k1]=v1)
for k in $(keys m) { echo "$k" }'
[[ $rc = 0 && $out = "k1" && -z $err ]]; chk 75.130
# 75.131 control for the surviving arm in the same file, so deleting both at
# once cannot pass: `join` on a tainted array is still SB5020, not a type error.
run_sash 'argv 1 a
str j=$(join a)
echo "$j"' x y
[[ $rc != 0 && -z $out && $err == *SB5020* ]]; chk 75.131

# ── 75.132-75.147: DD#75 `keys m k`, the key snapshot ─────────────────────
# DD#75 §3 promised "or snapshotted into an array" and had no such form: the
# only legal position for `$(keys m)` was a for-in header. `keys m k` is that
# form (DG's option (b)), mirroring DD#60's `argv [N] a`.

MAPKV='map m
m[alpha]=1
m[beta]=2
m[gamma]=3'

# 75.132 the fill, and that its ORDER is the order the splat iterates — the
# snapshot and the live walk must not disagree about what "the keys" are.
run_sash "$MAPKV
array k
keys m k
for kk in \$(keys m) { echo \"live=\$kk\" }
for (( i=0; i < (len k); i++ )) { echo \"snap=\${k[\$i]}\" }"
[[ $rc = 0 && -z $err ]] && [[ $out == *"live=alpha"*"live=beta"*"live=gamma"* ]] &&
  [[ $out == *"snap=alpha"*"snap=beta"*"snap=gamma"* ]]; chk 75.132
# 75.133 an undeclared target auto-declares to an array, exactly as `argv a`
# does (there is no `array k` here).
run_sash "$MAPKV
keys m k
echo \"n=\$(len k) first=\${k[0]}\""
[[ $rc = 0 && $out = "n=3 first=alpha" && -z $err ]]; chk 75.133
# 75.134 the snapshot is CLEAN. This is the one place `keys` deliberately
# diverges from `argv a`, which is tainted (DD#61): argv's bytes come from
# outside the program, a map's keys were put there by it. The key here began
# as a tainted `$(getenv …)` and was attested, so no route to a tainted key
# survives (DD#93) — and `${k[0]}` needs no second attest.
run_sash 'map m
h=$(- getenv HOME)
attest h [[ -n "$h" ]]
m["$h"]="v"
array k
keys m k
echo "n=$(len k) hit=${m[${k[0]}]}"'
[[ $rc = 0 && $out = "n=1 hit=v" && -z $err ]]; chk 75.134
# 75.135 it is a SNAPSHOT, not a live view: deleting a key afterwards leaves
# the array alone. (`$(keys m)` walks the live map; this does not.)
run_sash "$MAPKV
array k
keys m k
unset m[alpha]
echo \"snap=\$(len k) live=\$(len m)\""
[[ $rc = 0 && $out = "snap=3 live=2" && -z $err ]]; chk 75.135
# 75.136 an empty map yields an empty array, not an error and not one empty
# element.
run_sash 'map m
array k
keys m k
echo "n=$(len k)"'
[[ $rc = 0 && $out = "n=0" && -z $err ]]; chk 75.136
# DD131: a snapshot appends after the prior three-element array.
run_sash 'map m
m[only]=1
echo "${m[only]}" > /dev/null
array k=(x y z)
keys m k
echo "n=$(len k) $(join k ,)"'
[[ $rc = 0 && $out = "n=4 x,y,z,only" && -z $err ]]; chk fillmig.18
# 75.138 DD#100: the source may be a collection-parameter slot, so a function
# can snapshot the keys of a map it was passed.
run_sash "$MAPKV
echo \"\${m[alpha]}\" > /dev/null
fn f {
  array k
  keys A k
  echo \"n=\$(len k)\"
}
f =m"
[[ $rc = 0 && $out = "n=3" && -z $err ]]; chk 75.138

# 75.139 the one-argument form is still not a statement — SB5073, as it was
# when `keys` was in VALUE_ONLY_INTRINSICS. It left that list (the list keys
# off the NAME, and `keys` now has a spelling that IS a statement), so this
# pins that the form check took the rule over rather than dropping it.
run_sash "$MAPKV
echo \"\${m[alpha]}\" > /dev/null
keys m"
[[ $rc != 0 && -z $out && $err == *SB5073* ]]; chk 75.139
# 75.140 ...and now names BOTH repairs, not just the for-in one. Before
# `keys m k` existed there was nothing else to suggest.
[[ $err == *'keys m k'* && $err == *'for k in $(keys m)'* ]]; chk 75.140
# 75.141 zero arguments is an arity error, not a value-position error.
run_sash 'keys'
[[ $rc != 0 && -z $out && $err == *SB4045* ]]; chk 75.141
# 75.142 three arguments likewise. (The two forms are told apart by arity
# alone, so a third argument belongs to neither.)
run_sash "$MAPKV
echo \"\${m[alpha]}\" > /dev/null
array k
keys m k j"
[[ $rc != 0 && -z $out && $err == *SB4045* ]]; chk 75.142
# 75.143 the fill inside `$( )` is rejected, and the message says why rather
# than reciting an arity: it produces no output, so the capture would be the
# empty string. `match` is the only other name needing this.
run_sash "$MAPKV
echo \"\${m[alpha]}\" > /dev/null
array k
for x in \$(keys m k) { echo \"\$x\" }"
[[ $rc != 0 && -z $out && $err == *SB4045* && $err == *'statement form'* ]]; chk 75.143
# 75.144 a map target is SB4030 — the fill writes DD#33 integer keys, so the
# same rule the other bulk fills get (75.117-75.122).
run_sash "$MAPKV
echo \"\${m[alpha]}\" > /dev/null
map k
keys m k"
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 75.144
# 75.145 an indexed-array SOURCE is still a type error: only maps have keys.
# The fill arity must not route around `check_keys_operand`.
run_sash 'array a=(x y)
echo "${a[0]}" > /dev/null
array k
keys a k'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 75.145
# 75.146 the target is a binding, so it is a bare name — the same SB5063 the
# other fills enforce. A quoted target named no array at all.
run_sash "$MAPKV
echo \"\${m[alpha]}\" > /dev/null
keys m \"k\""
[[ $rc != 0 && -z $out && $err == *SB5063* ]]; chk 75.146
# 75.147 `args` is immutable (DD#92) whatever the source of the bytes. Every
# other out-param form is rejected here; this one was accepted until the
# `keys` arm was added to `command_writes_args`.
run_sash 'fn f {
  map m
  m[a]=1
  echo "${m[a]}" > /dev/null
  keys m args
}
f'
[[ $rc != 0 && -z $out && $err == *SB5052* ]]; chk 75.147

# ── 75.186-75.197: a keys splat as a collection's value (journal 704) ─────
# `array k=$(keys m)` was SB4064, whose advice — write `k=(…)` — leads to
# `k=($(keys m))`, rejected in turn (SB5021/SB5025). It was deferred for
# `$(argv)` only; SB5025 now names the out-param fill for both, rendered
# against the declaration as written, with the repair its kind can take.
# 75.186 a string array is declared, then filled
run_sash "$MAPKV
array x=\$(keys m)"
[[ $rc != 0 && -z $out && $err == *SB5025* && $err == *'`array x; keys m x`'* && $err != *SB4064* ]]; chk 75.186
# 75.187 a scratch name is constructed by the fill itself; declaring it too
# is a second construction site (SB5103), so the advice omits the declaration
run_sash "$MAPKV
array _x=\$(keys m)"
[[ $rc != 0 && -z $out && $err == *SB5025* && $err == *'`keys m _x`'* && $err != *'array _x;'* && $err != *SB4064* ]]; chk 75.187
# 75.188 an int array cannot take the fill's string elements (SB4030), so it
# is not told to fill itself
run_sash "$MAPKV
int array x=\$(keys m)"
[[ $rc != 0 && -z $out && $err == *SB5025* && $err == *'`int array x=$(keys m)`'* && $err == *'fills a string array'* && $err != *'keys m x'* && $err != *SB4064* ]]; chk 75.188
# 75.189 a map takes no bulk fill (SB4030); a string map converts an indexed
# array pairwise (DD#99)
run_sash "$MAPKV
map y=\$(keys m)"
[[ $rc != 0 && -z $out && $err == *SB5025* && $err == *'`keys m k`'* && $err == *'`map y=@{k:-EXTRA}`'* && $err != *SB4064* ]]; chk 75.189
# 75.190 the argv sentence was fixed text quoting `array a=$(argv …)`
# whatever was written. Pairwise conversion yields strings, so an int map is
# pointed at pairs and cells instead.
run_sash 'int map y=$(argv)'
[[ $rc != 0 && -z $out && $err == *SB5025* && $err == *'`int map y=$(argv)`'* && $err == *'`y[key]=value`'* && $err != *'array a='* && $err != *'@{'* ]]; chk 75.190
# 75.191 an argv index is carried into the advised fill
run_sash 'array x=$(argv 2)'
[[ $rc != 0 && -z $out && $err == *SB5025* && $err == *'`array x; argv 2 x`'* ]]; chk 75.191
# 75.192 the statement form names both repairs, as SB5073 does (DD#75
# addendum 2026-10-02), and SB5090 no longer co-fires on the one mistake
run_sash "$MAPKV
array x=(o)
x=\$(keys m)
echo \"\${x[0]}\""
[[ $rc != 0 && -z $out && $err == *SB5025* && $err == *'`for k in $(keys m)`'* && $err == *'`keys m k`'* && $err != *SB5090* ]]; chk 75.192
# 75.193 a quoted operand is deferred too, so the more fundamental SB5062 is
# reachable instead of hidden behind the structural phase's SB4064
run_sash "$MAPKV
array x=\$(keys \"m\")"
[[ $rc != 0 && -z $out && $err == *SB5062* && $err != *SB4064* && $err != *SB5025* ]]; chk 75.193
# 75.194 a fill into an int map was pointed at the pairwise conversion, which
# yields strings and cannot build one
run_sash "$MAPKV
int map y
keys m y"
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *'`y[key]=value`'* && $err != *'@{a:-EXTRA}'* ]]; chk 75.194
# 75.195 the advice is a program: 75.186's spelling, run twice in a loop.
# Each pass starts empty, as the declaration did; a bare `keys m x` appends
# (DD131) and would print 3, then 6.
run_sash "$MAPKV
array x=\$(keys m)"
fix=$(sed -n 's/.*use the out-param form: `\(.*\)`$/\1/p' <<< "$err")
run_sash "$MAPKV
for i in 1 2 { $fix; echo \"\$i \$(len x)\" }"
[[ -n $fix && $rc = 0 && $out = $'1 3\n2 3' && -z $err ]]; chk 75.195
# 75.196 a literal that is no name at all is SB5062's alone — not SB4064's,
# which hid it, nor SB5025's, whose fill would quote `keys 1` back as advice
run_sash "$MAPKV
array x=\$(keys 1)"
[[ $rc != 0 && -z $out && $err == *SB5062* && $err != *SB5025* && $err != *SB4064* ]]; chk 75.196
# 75.197 ... and in argument position, where SB5025 advised
# `for k in $(keys m[alpha])`, a line SB5062 rejects
run_sash "$MAPKV
echo \$(keys m[alpha])"
[[ $rc != 0 && -z $out && $err == *SB5062* && $err != *SB5025* ]]; chk 75.197

# ── 75.198-75.221, 75.224-75.229: `keys` on an operand that is not a map (705) ──
# Every `keys` diagnostic offered the map repairs — `for k in $(keys a)`,
# `keys a k` — whatever the operand was; on an indexed array, a scalar or
# `args`, following them only reached SB4030. Each site now resolves the
# operand in the scope it is written in and says first that `keys` needs a
# map. The map repairs stay for a map, and for a slot, whose kind each call
# chooses.
# 75.198 SB5025: an indexed array in argument position
run_sash 'array s=(a b)
echo $(keys s)'
[[ $rc != 0 && -z $out && $err == *SB5025* \
   && $err == *'`s` is an indexed array — its keys are 0..len-1'* \
   && $err == *'`for (( i=0; i < (len s); i++ ))`'* \
   && $err != *'keys s k'* && $err != *'for k in $(keys s)'* ]]; chk 75.198
# 75.199 …and as a declaration's value
run_sash 'array s=(a b)
array x=$(keys s)'
[[ $rc != 0 && -z $out && $err == *SB5025* \
   && $err == *'`array x=$(keys s)` is not an array snapshot'* \
   && $err == *'`s` is an indexed array'* && $err != *'keys s x'* ]]; chk 75.199
# 75.200 a scalar has no keys at all
run_sash 's=abc
echo $(keys s)'
[[ $rc != 0 && -z $out && $err == *SB5025* \
   && $err == *'`s` is not a map — only maps have keys'* \
   && $err != *'keys s k'* ]]; chk 75.200
# 75.201 a slot keeps the map repairs, with the obligation they put on calls
run_sash "fn f { echo \$(keys A); }
$MAPKV
f =m"
[[ $rc != 0 && -z $out && $err == *SB5025* \
   && $err == *'`keys` needs a map, so each call must pass one as `A`'* ]]; chk 75.201
# 75.202 `args` is an indexed array
run_sash 'fn f { echo $(keys args); }
f'
[[ $rc != 0 && -z $out && $err == *SB5025* \
   && $err == *'`args` is an indexed array'* && $err == *'(len args)'* \
   && $err == *'${args[$i]}'* && $err != *'keys args k'* ]]; chk 75.202
# 75.203 the declaration advice is a program inside a function too. The
# semantic batch sees a local by its bound name, which begins `__`, so the
# advice took `x` for a scratch name and omitted its declaration; run that
# way, the fill appends (DD131) and prints `1 3`, then `2 6`.
run_sash "$MAPKV
fn f { array x=\$(keys m); echo \"\${x[0]}\"; }
f"
fix=$(sed -n 's/.*use the out-param form: `\(.*\)`$/\1/p' <<< "$err")
run_sash "$MAPKV
fn f { for i in 1 2 { $fix; echo \"\$i \$(len x)\" } }
f"
[[ $fix = 'array x; keys m x' && $rc = 0 && $out = $'1 3\n2 3' && -z $err ]]; chk 75.203
# 75.204 control: a local scratch name is still filled without a declaration,
# which would be a second construction site (SB5103)
run_sash "$MAPKV
fn f { array _x=\$(keys m); echo \"\${_x[0]}\"; }
f"
[[ $rc != 0 && -z $out && $err == *SB5025* && $err == *'`keys m _x`'* \
   && $err != *'array _x;'* ]]; chk 75.204
# 75.205 SB5073: a bare statement on an indexed array
run_sash 'array a=(x y)
keys a'
[[ $rc != 0 && -z $out && $err == *SB5073* \
   && $err == *'In any form, `keys` needs a map: `a` is an indexed array'* \
   && $err == *'(len a)'* && $err != *'keys a k'* ]]; chk 75.205
# 75.206 …on a scalar
run_sash 's=1
keys s'
[[ $rc != 0 && -z $out && $err == *SB5073* \
   && $err == *'`s` is not a map — only maps have keys'* \
   && $err != *'keys s k'* ]]; chk 75.206
# 75.207 …on a slot
run_sash 'fn f { keys A; }'
[[ $rc != 0 && -z $out && $err == *SB5073* && $err == *'`keys A k`'* \
   && $err == *'`keys` needs a map, so each call must pass one as `A`'* ]]; chk 75.207
# 75.208 …on `args`
run_sash 'fn f { keys args; }
f'
[[ $rc != 0 && -z $out && $err == *SB5073* \
   && $err == *'`args` is an indexed array'* && $err == *'(len args)'* \
   && $err != *'keys args k'* ]]; chk 75.208
# 75.209 the operand resolves in its own function: each sibling declares an
# `m`, one a map and one an indexed array, and each gets its own answer
# (both were told the map repairs)
run_sash 'fn f { map m=([a]=1); keys m; }
fn g { array m=(1); keys m; }
f
g'
[[ $rc != 0 && -z $out && $(grep -c SB5073 <<< "$err") = 2 \
   && $(grep -c '`keys m k`' <<< "$err") = 1 \
   && $(grep -c '`m` is an indexed array' <<< "$err") = 1 ]]; chk 75.209
# 75.210 a splat spelling still names the collection it splats
run_sash 'array a=(x y)
keys @a'
[[ $rc != 0 && -z $out && $err == *SB5073* \
   && $err == *'`a` is an indexed array'* && $err != *'keys m k'* ]]; chk 75.210
# 75.211 a literal names nothing, so the repairs use a template name rather
# than quote `keys 1 k` back
run_sash 'keys 1'
[[ $rc != 0 && -z $out && $err == *SB5073* && $err == *'`keys m k`'* \
   && $err != *'keys 1 k'* ]]; chk 75.211
# 75.212 one statement among several inside `$( … )` is the statement list
# SB5113 refuses (DD#139), not a `keys` repair
run_sash 's=1
x=$(keys s; true)'
[[ $rc != 0 && -z $out \
   && $err == *':2:3: error [SB5113] a capture holds one producer, not a statement list'* \
   && $err != *SB5073* ]]; chk 75.212
# 75.215 SB4030: the for-in source. The old advice iterated with
# `$(len a)`, which is no arithmetic operand (DD#72 rule 3, SB4035)
run_sash 'array s=(a b)
for k in $(keys s) { echo "$k" }'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'`keys` needs a map — `s` is an indexed array'* \
   && $err == *'`for (( i=0; i < (len s); i++ ))`'* && $err != *'$(len'* ]]; chk 75.215
# 75.216 …and a slot names itself (the old advice named `a`, whatever the
# operand was)
run_sash 'fn f { for k in $(keys A) { echo "$k" } }
array a=(x)
f =a'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'`A` is an indexed array'* && $err == *'(len A)'* \
   && $err == *'${A[$i]}'* && $err != *'$(len'* ]]; chk 75.216
# 75.217 …as does `args` in the out-param form
run_sash 'fn f { keys args k; echo "$(len k)"; }
f'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'`args` is an indexed array'* && $err == *'(len args)'* \
   && $err != *'$(len'* ]]; chk 75.217
# 75.218 SB5062: a splat operand was looked up by an empty name ("`` is
# not a map"); `keys` takes a variable name. The advice keeps the author's
# target
run_sash "$MAPKV
keys @m names"
[[ $rc != 0 && -z $out && $err == *SB5062* \
   && $err == *'Use a bare map name (`keys m names`) — a splat carries values, which have no keys'* \
   && $err != *SB4030* ]]; chk 75.218
# 75.219 …and so is a literal
run_sash 'keys 1 k'
[[ $rc != 0 && -z $out && $err == *SB5062* \
   && $err == *'Use a bare map name (`keys m k`)'* && $err != *SB4030* ]]; chk 75.219
# 75.220 …with a slot named for itself, and the condition its calls must meet
run_sash 'fn f { keys @A k; echo "$(len k)"; }'
[[ $rc != 0 && -z $out && $err == *SB5062* && $err == *'`keys A k`'* \
   && $err == *'. `keys` needs a map, so each call must pass one as `A`'* ]]; chk 75.220
# 75.224 …and a target that is no name either gets the template `k`: SB5063
# rejects the quoted target, so the advice must not echo it, quoted or not
run_sash "$MAPKV
keys @m \"x\""
[[ $rc != 0 && -z $out && $err == *SB5062* && $err == *SB5063* \
   && $err == *'Use a bare map name (`keys m k`)'* \
   && $err != *'keys m "x"'* && $err != *'keys m x'* ]]; chk 75.224
# 75.225 …but only a name with keys is quoted back. An indexed array's splat
# was told `keys q names`, which SB4030 rejects as written; it gets the reason
run_sash 'array q=(1 2)
keys @q names'
[[ $rc != 0 && -z $out && $err == *SB5062* \
   && $err == *'a splat carries values, which have no keys. In any form, `keys` needs a map: `q` is an indexed array'* \
   && $err != *'bare map name'* ]]; chk 75.225
# 75.226 …as a scalar's `$s` does: the capture form had the same false repair
run_sash 'str s=x
echo $(keys $s)'
[[ $rc != 0 && -z $out && $err == *SB5062* \
   && $err == *'`$s` expands to a value, which has no keys. In any form, `keys` needs a map: `s` is not a map'* \
   && $err != *'bare map name'* ]]; chk 75.226
# 75.227 …and a function's own argument array
run_sash 'fn f { keys @args names; echo "$(join names ,)"; }
f a'
[[ $rc != 0 && -z $out && $err == *SB5062* \
   && $err == *'`keys` needs a map: `args` is an indexed array'* \
   && $err != *'bare map name'* ]]; chk 75.227
# 75.228 …and a name introduced nowhere
run_sash 'keys @nosuch names'
[[ $rc != 0 && -z $out && $err == *SB5062* && $err == *SB5031* \
   && $err == *'`keys` needs a map: `nosuch` is not a map'* \
   && $err != *'bare map name'* ]]; chk 75.228
# 75.229 each function's `m` answers for its own binding: the local map gets
# the repair, and a same-spelled local array elsewhere gets the reason
run_sash 'fn f { map m=([a]=1); keys @m k; echo "$(join k ,)"; }
fn g { array m=(1); keys @m k; echo "$(join k ,)"; }
f
g'
[[ $rc != 0 && -z $out && $(grep -c SB5062 <<< "$err") = 2 \
   && $(grep -c 'Use a bare map name (`keys m k`)' <<< "$err") = 1 \
   && $(grep -c '`m` is an indexed array' <<< "$err") = 1 ]]; chk 75.229
# 75.221 an uncalled function's `keys A k` raises nothing before SB5116: no
# call has chosen the slot's kind, so there is nothing else to reject
run_sash 'fn f { keys A k; echo $(join k ,); }
echo hi'
[[ $rc != 0 && -z $out && $err == *'1:1: error [SB5116] function `f` is never called'* \
   && $(grep -oE 'SB[0-9]{4}' <<< "$err" | sort -u) = SB5116 ]]; chk 75.221

# ── 75.148-75.156: one diagnostic per error, and the hole that hid ────────
# `check_subscript_in_stmt` was a private fork of `check_command`'s operand
# -check tail that ALSO descended into `$( … )`. `check_stmt` already walks
# `cmdsub_bodies()` unconditionally and runs the full check on each inner
# statement, so every substitution in a command argument was checked twice and
# every operand error was reported twice. The fork is gone; its two unique
# checks moved into `check_command`.
# 75.148 the shape the defect was filed against — a for-in header.
run_sash 'array a=(x)
for k in $(keys a) { echo "$k" }'
[[ $rc != 0 && -z $out && $(grep -c SB4030 <<< "$err") = 1 ]]; chk 75.148
# 75.149 it was never specific to for-in: a plain command argument doubled too.
# `keys` only looked special because validate rejects it everywhere else.
run_sash 'str s="ab"
echo "$(join s X)"'
[[ $rc != 0 && -z $out && $(grep -c SB4030 <<< "$err") = 1 ]]; chk 75.149
# 75.150 two bad arguments are two errors, not four — the count must track the
# number of mistakes, not the number of walkers that found them.
run_sash 'str s="ab"
echo "$(join s X)" "$(join s X)"'
[[ $rc != 0 && -z $out && $(grep -c SB4030 <<< "$err") = 2 ]]; chk 75.150
# 75.151 a nested substitution is still reached (the inner `$( )` is a body of
# the outer one), and still reported once.
run_sash 'str s="ab"
echo "$(echo "$(join s X)")"'
[[ $rc != 0 && -z $out && $(grep -c SB4030 <<< "$err") = 1 ]]; chk 75.151
# 75.152 a user function argument — the same walk, a different command head.
run_sash 'str s="ab"
f() { echo "$1" }
f "$(join s X)"'
[[ $rc != 0 && -z $out && $(grep -c SB4030 <<< "$err") = 1 ]]; chk 75.152

# 75.153-75.156 the drift the fork was hiding. `check_len_operand` lived ONLY
# in the fork, so `len` on a scalar was caught in the positions the fork
# reached and nowhere else. `dd75-len-collection-only-strlen` is `done` and its
# gate reads "`len <scalar>` → compile error naming `strlen`"; in a declaration
# it compiled and returned the BYTE LENGTH, which is the exact overload the
# amendment removed.
# 75.153 the position that always worked.
run_sash 'str s="ab"
echo "$(len s)"'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *strlen* ]]; chk 75.153
# 75.154 a `str` declaration — accepted before, and `j` was "2".
run_sash 'str s="ab"
str j="$(len s)"
echo "$j"'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *strlen* ]]; chk 75.154
# 75.155 an `int` declaration — the same hole, and the one with no incidental
# type error to catch it by accident.
run_sash 'str s="ab"
int n=$(len s)
echo "$n"'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *strlen* ]]; chk 75.155
# 75.156 the control: `len` on a collection in that same declaration position
# is still perfectly legal. The fix must close the hole, not the door.
run_sash 'array a=(x y z)
int n=$(len a)
echo "n=$n"'
[[ $rc = 0 && $out = "n=3" && -z $err ]]; chk 75.156

# ── 75.157-75.165: an assignment's VALUE is an expression too ─────────────
# A command walks its arguments with `check_subscript_types`; an assignment
# and a declaration walked their TARGET's index and nothing else. So the very
# same expression was a clean SB4030 in `echo "${a[foo]}"` and an ICE in
# `str v="${a[foo]}"` — "non-integer literal `foo` reached int lowering;
# type_check (SB4030) should have rejected it", which is the compiler saying
# out loud that a pass it relies on never ran.
# 75.157 the declaration form.
run_sash 'array a=(x)
str v="${a[foo]}"
echo "$v"'
[[ $rc != 0 && -z $out && $(grep -c SB4030 <<< "$err") = 1 ]]; chk 75.157
# 75.158 the bare-assignment form — same expression, same single diagnostic.
run_sash 'array a=(x)
str v=""
v="${a[foo]}"
echo "$v"'
[[ $rc != 0 && -z $out && $(grep -c SB4030 <<< "$err") = 1 ]]; chk 75.158
# 75.159 the position that always worked, as the control for the message.
run_sash 'array a=(x)
echo "${a[foo]}"'
[[ $rc != 0 && -z $out && $(grep -c SB4030 <<< "$err") = 1 ]]; chk 75.159
# 75.160 a numeric index on an indexed array is still fine — the fix rejects
# the bare WORD, not the subscript.
run_sash 'array a=(x y)
str v="${a[1]}"
echo "$v"'
[[ $rc = 0 && $out = "y" && -z $err ]]; chk 75.160
# 75.161 a bare word on a MAP is its whole point (DD#75 §4) and must survive.
run_sash 'map m=([foo]=bar)
str v="${m[foo]}"
echo "$v"'
[[ $rc = 0 && $out = "bar" && -z $err ]]; chk 75.161
# 75.162 a collection literal's elements are values in a declaration too.
run_sash 'array a=(x y)
array b=( "${a[1]}" )
echo "${b[0]}"'
[[ $rc = 0 && $out = "y" && -z $err ]]; chk 75.162

# 75.163-75.165 DG, 2026-10-03: "I don't think arr[$(f)] is legal, but
# arr[$((f))] where f is an int returning fn seems fine." The capture form was
# accepted in a declaration and SB4030 everywhere else; walking the value is
# what makes the three positions agree. `functions.sh` lift.3/lift.3b/lift.3c
# pin the ruling itself — these pin that the DIAGNOSTIC names a form that
# works, which the generic index message did not.
# 75.163 the capture-specific message, not the generic "use `$(( … ))`" — that
# advice is a dead end here, because `${a[$(( $(f) ))]}` is SB4035 (a capture is
# not an arithmetic operand either).
run_sash 'f() { echo 1; }
array arr=(p q)
str z=${arr[$(f)]}
echo "[$z]"'
[[ $rc != 0 && -z $out && $err == *"capture as an index"* && $err == *"fn f -> int"* ]]; chk 75.163
# 75.164 the dead end the message avoids sending anyone to. Its own error is
# the nested capture: SB4041's "open arithmetic explicitly" would send the
# author back to the form they wrote, so an explicit index's own parse error
# wins (DD#80, 2026-10-24 addendum).
run_sash 'f() { echo 1; }
array arr=(p q)
echo "[${arr[$(( $(f) ))]}]"'
[[ $rc != 0 && -z $out && $err == *SB4035* && $err == *'is not an arithmetic operand'* && $err != *SB4041* ]]; chk 75.164
# 75.165 and the form it does name.
run_sash 'fn f -> int { return 1 }
array arr=(p q)
str z=${arr[$(( (f) ))]}
echo "[$z]"'
[[ $rc = 0 && $out = "[q]" && -z $err ]]; chk 75.165


# ── decl.29-decl.51  ASSIGNMENT value shape (SB5090/SB5091) ──────────
# DD#117 settled the *declaration* (`array a=x` is SB4064) and explicitly left
# append "available as a statement, once the name is declared" — but gave the
# statement no shape rule, and nothing else had one either. The same mistake
# one line later was still a segfault. Fifteen spellings were wrong: seven
# faulted, seven wrote nothing and said nothing, and `map m+=([k]=v)` reached
# codegen as an ICE. Every one survived because no spec had ever written it,
# which is exactly how DD#117's own cases survived.
#
# DG, 2026-10-08: `+=` on a map is rejected outright (SB5091) rather than given
# bash's merge semantics — clarity over compatibility. A map has no end to
# append to; `m[key]=value` says what the author means.

# decl.29-decl.32 a scalar into an array slot — all four SEGFAULTED
run_sash 'array a=(x); a=y; echo "${a[0]}"'
[[ $rc != 0 && -z $out && $err == *SB5090* ]]; chk decl.29
run_sash 'array a=(x); a+=y; echo "${a[0]}"'
[[ $rc != 0 && -z $out && $err == *SB5090* ]]; chk decl.30
run_sash 'array a=(x); a=$(echo hi); echo "${a[0]}"'
[[ $rc != 0 && -z $out && $err == *SB5090* ]]; chk decl.31
run_sash 'array a=(x); a+=$(echo hi); echo "${a[0]}"'
[[ $rc != 0 && -z $out && $err == *SB5090* ]]; chk decl.32

# decl.33-decl.34 map pairs into an array — `=` silently emptied it, `+=` faulted
run_sash 'array a=(x); a=([b]=2); echo "${a[0]}"'
[[ $rc != 0 && -z $out && $err == *SB5090* ]]; chk decl.33
run_sash 'array a=(x); a+=([b]=2); echo "${a[0]}"'
[[ $rc != 0 && -z $out && $err == *SB5090* ]]; chk decl.34

# decl.35-decl.36 into a map slot — the scalar faulted, the flat list emptied it
run_sash 'map m=([a]=1); m=y; echo "${m[a]}"'
[[ $rc != 0 && -z $out && $err == *SB5090* ]]; chk decl.35
run_sash 'map m=([a]=1); m=(y); echo "${m[a]}"'
[[ $rc != 0 && -z $out && $err == *SB5090* ]]; chk decl.36

# decl.37-decl.40 `+=` on a map is rejected whatever the value's shape.
# decl.37 is the one that ICEd the compiler: `ArrayAppend` carrying a whole
# AssocArray is assign-only to the SSA taint pass.
run_sash 'map m=([a]=1); m+=([b]=2); echo "${m[b]}"'
[[ $rc != 0 && -z $out && $err == *SB5091* ]]; chk decl.37
run_sash 'map m=([a]=1); m+=z; echo "${m[a]}"'
[[ $rc != 0 && -z $out && $err == *SB5091* ]]; chk decl.38
run_sash 'map m=([a]=1); m+=(y); echo "${m[a]}"'
[[ $rc != 0 && -z $out && $err == *SB5091* ]]; chk decl.39
run_sash 'str x=y; map m=([a]=1); m+=$x; echo "${m[a]}"'
[[ $rc != 0 && -z $out && $err == *SB5091* ]]; chk decl.40

# decl.41 the SB5091 message names the cell form the author should write
run_sash 'map m=([a]=1); m+=z; echo "${m[a]}"'
[[ $rc != 0 && $err == *'m[key]=value'* ]]; chk decl.41

# decl.42-decl.43 a map literal given to a scalar. SB5055 owns this (it names
# the missing declaration); its match covered `( … )` but not `([k]=v)`, so
# these two silently emptied `s` instead.
run_sash 'str s=a; s=([b]=2); echo "$s"'
[[ $rc != 0 && -z $out && $err == *SB5055* ]]; chk decl.42
run_sash 'str s=a; s+=([b]=2); echo "$s"'
[[ $rc != 0 && -z $out && $err == *SB5055* ]]; chk decl.43

# decl.44 the DECLARATION hole in DD#117's own rule: it classified both
# literals as "a collection", so array↔map cross-shape passed and emptied `a`.
run_sash 'array a=([b]=2); echo "${a[0]}"'
[[ $rc != 0 && -z $out && $err == *SB4064* ]]; chk decl.44

# decl.45-decl.46 SB5090 defers to the better diagnostic, as SB4064 does. For
# a whole-value splat that is SB5061's list form (journal 702); it was SB5025's
# "not a scalar", which is beside the point for an array.
run_sash 'array a=(x); a=@{b:-}; echo "${a[0]}"'
[[ $rc != 0 && -z $out && $err == *SB5061* && $err == *'`a=(@{b:-})`'* &&
   $err != *SB5090* && $err != *SB5025* ]]; chk decl.45
run_sash 'array a=(x); a=$(argv 1); echo "${a[0]}"' x y z
[[ $rc != 0 && -z $out && $err != *SB5090* ]]; chk decl.46

# decl.47-decl.51 controls: every shape-matched assignment still works
run_sash 'array a=(x); a=(y); echo "${a[0]}"'
[[ $rc = 0 && $out = "y" && -z $err ]]; chk decl.47
run_sash 'map m=([a]=1); m=([b]=2); echo "${m[b]}"'
[[ $rc = 0 && $out = "2" && -z $err ]]; chk decl.48
run_sash 'map m=([a]=1); m[b]=2; echo "${m[b]}"'
[[ $rc = 0 && $out = "2" && -z $err ]]; chk decl.49
run_sash 'array a=(x); a[0]=z; echo "${a[0]}"'
[[ $rc = 0 && $out = "z" && -z $err ]]; chk decl.50
run_sash 'array b=(p q); map m=@{b:-}; echo "${m[p]}"'
[[ $rc = 0 && $out = "q" && -z $err ]]; chk decl.51

# ══════════════════════════════════════════════════════════════════════
# An int intrinsic needs an explicit double-quote wrap to reach a `str`
# ══════════════════════════════════════════════════════════════════════
#
# DG (2026-10-10): "the aim is that int to string conversions must be
# unambiguously denoted, so `str s="$x"`, the double quotes are the
# expression of intent." The rule `int` *variables* already obeyed now
# covers every `ArithDenotation::Int` intrinsic uniformly: bare is SB4030,
# quoted converts.
#
# `epochseconds` used to be the exception in the *implementation* rather
# than the surface — its runtime returned a decimal string, so `str` took
# it unconverted while `int` context round-tripped it through `sash_atoi`.
# `sash_epochseconds()` now returns an i64 like its siblings, and den.21 /
# den.22 are the regression tests for that ABI change: a mis-declared
# extern would give a pointer where the timestamp should be.
#
# `$(wait)` belongs to this table but is already pinned by errors.sh
# csc.14 (bare is SB4030) and commands.sh 126.38 (quoted converts), so it
# is not repeated here.
#
# `$(getcwd)` is the one nullary intrinsic that is genuinely string-valued,
# and den.19 is what says so: it is the *only* name in the table that needs
# no quotes.

# den.1/den.2 argc
run_sash 'str s=$(argc)
echo $s'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk den.1
run_sash 'str s="$(argc)"
echo $s'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk den.2

# den.3/den.4 epochseconds
run_sash 'str s=$(epochseconds)
echo $s'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk den.3
run_sash 'str s="$(epochseconds)"
echo $(( (strlen $s) == 10 ))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk den.4

# den.5/den.6 random
run_sash 'str s=$(random)
echo $s'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk den.5
run_sash 'str s="$(random)"
echo $(( (strlen $s) > 0 ))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk den.6

# den.7/den.8 getpid
run_sash 'str s=$(getpid)
echo $s'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk den.7
run_sash 'str s="$(getpid)"
echo $(( (strlen $s) > 0 ))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk den.8

# den.9/den.10 getppid
run_sash 'str s=$(getppid)
echo $s'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk den.9
run_sash 'str s="$(getppid)"
echo $(( (strlen $s) > 0 ))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk den.10

# den.11/den.12 signum
run_sash 'str s=$(signum)
echo $s'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk den.11
run_sash 'str s="$(signum)"
echo $s'
[[ $rc = 0 && $out = "0" && -z $err ]]; chk den.12

# den.13/den.14 status — only a failure's handler can read it (SB5012
#                otherwise), so the type error is reached only inside one.
run_sash 'if /bin/false { echo wrong } else {
    str s=$(status)
    echo $s
}'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk den.13
run_sash 'if /bin/false { echo wrong } else {
    str s="$(status)"
    echo $s
}'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk den.14

# den.15/den.16 getcpid — needs a preceding `&`
run_sash 'sleep 0 &
str s=$(getcpid)
echo $s
- wait'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk den.15
run_sash 'sleep 0 &
str s="$(getcpid)"
echo $(( (strlen $s) > 0 ))
- wait'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk den.16

# den.17/den.18 waitstatus — needs the immediately preceding reap (SB5094)
run_sash 'sleep 0 &
- wait
str s=$(waitstatus)
echo $s'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk den.17
run_sash 'sleep 0 &
- wait
str s="$(waitstatus)"
echo $s'
[[ $rc = 0 && $out = "0" && -z $err ]]; chk den.18

# den.19/den.20 getcwd is the exception: genuinely string-valued, so the
#               bare form is the correct one and quoting changes nothing.
run_sash 'str s=$(getcwd)
echo $(( (strlen $s) > 0 ))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk den.19
run_sash 'str s="$(getcwd)"
echo $(( (strlen $s) > 0 ))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk den.20

# den.21 the int path yields a real timestamp, not a pointer. This is what
#        a wrong extern signature for `sash_epochseconds` would break.
run_sash 'int n=$(epochseconds)
echo $(( n > 1700000000 && n < 4000000000 ))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk den.21

# den.22 and both contexts agree on the value, which they cannot if one of
#        them is reading a pointer.
run_sash 'int n=$(epochseconds)
str s="$(epochseconds)"
int m=$(( (strlen $s) ))
echo $(( m == 10 && n > 0 ))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk den.22

# DD58: epochuseconds shares the integer/capture contract, at microsecond scale.
_epoch_before=${EPOCHREALTIME/./}
run_sash 'fn clock -> int { return $(epochuseconds) }
int seconds=$(epochseconds)
int direct=$(epochuseconds)
int sexpr=$(( (epochuseconds) ))
int bare=$(( epochuseconds ))
str quoted="$(epochuseconds)"
echo $seconds $direct $sexpr $bare $quoted $(clock)'
_epoch_after=${EPOCHREALTIME/./}
read -r _seconds _direct _sexpr _bare _quoted _function _extra <<< "$out"
_epoch_ok=1
[[ $rc = 0 && -z $err && -z $rerr && -z $_extra && $out != *$'\n'* ]] || _epoch_ok=0
[[ $_seconds =~ ^[0-9]+$ ]] &&
    (( _seconds >= _epoch_before / 1000000 && _seconds <= _epoch_after / 1000000 )) || _epoch_ok=0
for _value in "$_direct" "$_sexpr" "$_bare" "$_quoted" "$_function"; do
    [[ $_value =~ ^[0-9]+$ ]] &&
        (( _value >= _epoch_before && _value <= _epoch_after )) || _epoch_ok=0
done
[[ $_epoch_ok = 1 ]]; chk epochus.1

# Stage-local evaluation uses the same clean integer and string rendering.
_epoch_before=${EPOCHREALTIME/./}
run_sash 'echo "$(epochuseconds)" | /bin/cat'
_epoch_after=${EPOCHREALTIME/./}
[[ $rc = 0 && -z $err && -z $rerr && $out =~ ^[0-9]+$ ]] &&
    (( out >= _epoch_before && out <= _epoch_after )); chk epochus.2

# Repeated evaluations take live samples, not a cached or whole-second value.
run_sash 'int first=$(epochuseconds)
int later=$first
while (( later == first )) { (( later = epochuseconds )) }
echo $(( first % 1000000 != 0 || later % 1000000 != 0 ))'
[[ $rc = 0 && $out = 1 && -z $err && -z $rerr ]]; chk epochus.3

run_sash 'echo $(epochuseconds extra)'
[[ $rc != 0 && -z $out && $err == *SB4045* && $err == *epochuseconds* ]]; chk epochus.4

run_sash 'echo $(( (epochuseconds 1) ))'
[[ $rc != 0 && -z $out && $err == *SB4045* && $err == *epochuseconds* ]]; chk epochus.5

run_sash 'str stamp=$(epochuseconds); echo $stamp'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk epochus.6

run_sash 'epochuseconds'
[[ $rc != 0 && -z $out && $err == *SB5073* && $err == *epochuseconds* ]]; chk epochus.7

# Literal syntax and the runtime's signed-64-bit domain must both hold.
run_sash 'int low=-9223372036854775808
int high=9223372036854775807
echo $low $high'
[[ $rc = 0 && $out = '-9223372036854775808 9223372036854775807' \
   && -z $err && -z $rerr ]]; chk lit64.1

run_sash 'int n=--1; echo $n'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *'cannot assign string'* \
   && $err != *'panicked'* ]]; chk lit64.2

run_sash 'int n=1-2; echo $n'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *'cannot assign string'* \
   && $err != *'panicked'* ]]; chk lit64.3

run_sash 'int n=-; echo $n'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *'cannot assign string'* \
   && $err != *'panicked'* ]]; chk lit64.4

# An empty value binds the empty string (DD#71), exactly as `int n=""` does.
run_sash 'int n=; echo $n'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *'cannot assign string'* \
   && $err != *'panicked'* ]]; chk lit64.5

run_sash 'int n=9223372036854775808; echo $n'
[[ $rc != 0 && -z $out && $err == *SB4026* && $err == *'integer literal out of range'* ]]; chk lit64.6

run_sash 'int n=-9223372036854775809; echo $n'
[[ $rc != 0 && -z $out && $err == *SB4026* && $err == *'integer literal out of range'* ]]; chk lit64.7

run_sash 'int array a=(1-2); echo ${a[0]}'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err != *'panicked'* ]]; chk lit64.8

run_sash 'array a=(word); echo ${a[9223372036854775807]:-missing}'
[[ $rc = 0 && $out = missing && -z $err && -z $rerr ]]; chk lit64.9

run_sash 'array a=(word); echo ${a[9223372036854775808]}'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'non-integer index on indexed array'* && $err != *'panicked'* ]]; chk lit64.10

run_sash 'fn f { echo ${args[18446744073709551616]} }; f'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'non-integer index on indexed array'* && $err != *'panicked'* ]]; chk lit64.11

run_sash 'array a=(word); a[18446744073709551616]=other; echo ${a[0]}'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'non-integer index on indexed array'* && $err != *'panicked'* ]]; chk lit64.12

# A numeric map key still needs quotes even when it does not fit an int.
run_sash 'map m=([18446744073709551616]=word); echo ${m[18446744073709551616]}'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *'integer key on map'* ]]; chk lit64.13

run_sash 'map m=([18446744073709551616]=word); echo ${m["18446744073709551616"]}'
[[ $rc = 0 && $out = word && -z $err && -z $rerr ]]; chk lit64.14

# Strict parsing does not extend the existing minus-only literal spelling.
run_sash 'int n=+1; echo $n'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *'cannot assign string'* ]]; chk lit64.15

run_sash 'int n=0
readline n
echo "${n:!}"'
[[ $rc != 0 && -z $out && $err == *':2:1: error [SB4030]'* \
   && $err == *'cannot fill int variable `n` with `readline`'* ]]; chk gtype.1

# DD99: pairwise conversion also replaces an existing map.
run_sash 'map m
fn fill {
text=$(/bin/echo "ONE=one TWO=two")
- matchall $text:! "(\w+)=([^ ]+)" a
m=@a:~
}
fill
echo "${m[ONE]} ${m[TWO]} $(len m)"'
[[ $rc = 0 && $out = 'one two 2' && -z $err && -z $rerr ]]; chk mapassign.1

run_sash 'map m=([old]=stale)
array a=(key first key last odd)
m=@a:~
echo "${m[key]} ${m[old]:-gone} $(len m) $(len a)"
array empty=()
m=@empty:?unused
echo $(len m)'
[[ $rc = 0 && $out = $'last gone 1 5\n0' && -z $err && -z $rerr ]]; chk mapassign.2

run_sash 'map m=([old]=stale)
array a=(key value orphan)
m=@a:-tail
echo "$(len m) ${m[tail]} ${m[old]:-gone}"'
[[ $rc = 0 && $out = '2 orphan gone' && -z $err && -z $rerr ]]; chk mapassign.3

run_sash 'map m=([old]=kept)
array a=(new candidate odd)
m=@a:?odd-pairs
echo unexpected
ERR { - echo "$(len m):${m[old]:!}:${m[new]:!}" }'
[[ $rc = 1 && $out = '1:kept:' && -z $err && $rerr == *odd-pairs* ]]; chk mapassign.4

run_sash 'array a=(new candidate odd)
map m=@a:?odd-pairs
echo unexpected
ERR { - echo "$(len m):${m[new]:!}" }'
[[ $rc = 1 && $out = '0:' && -z $err && $rerr == *odd-pairs* ]]; chk mapassign.5

run_sash 'array a=(key value); map m; m=@a; echo $(len m)'
[[ $rc = 1 && $err == *SB5058* && $err == *'odd element count'* ]]; chk mapassign.6

run_sash 'array a=(key value); array b; b=@a:~; echo $(len b)'
[[ $rc = 1 && $err == *SB5061* && $err == *'`b=(@{a:~})`'* &&
   $err != *SB5025* ]]; chk mapassign.7

run_sash 'array a=(key value); map m; m[key]=@a:~; echo ${m[key]}'
[[ $rc = 1 && $err == *SB5025* ]]; chk mapassign.8

run_sash 'array a=(key value); map m; m+=@a:~; echo $(len m)'
[[ $rc = 1 && $err == *SB5091* ]]; chk mapassign.9

run_sash 'map a=([key]=value); map m=@a:~; echo $(len m)'
[[ $rc = 1 && $err == *SB4030* && $err == *'requires a string array source'* ]]; chk mapassign.10

run_sash 'int array a=(1 2); map m=@a:~; echo $(len m)'
[[ $rc = 1 && $err == *SB4030* && $err == *'requires a string array source'* ]]; chk mapassign.11

run_sash 'array a=(key 7); int map m=@a:~; echo $(len m)'
[[ $rc = 1 && $err == *SB4030* && $err == *'produces strings'* ]]; chk mapassign.12

run_sash 'int n=7; array a=($n); echo $(len a)'
[[ $rc = 1 && $err == *SB4030* && $err == *'cannot assign int value to string'* ]]; chk mapassign.13

run_sash 'argv 1 a; map m; m=@a:~; echo ${m[key]}' key value
[[ $rc = 1 && $err == *SB5020* ]]; chk mapassign.14

SASH_CFLAGS=--no-taint-cst run_sash 'argv 1 input
map m=@input:~
array a=(key replacement)
m=@a:~
echo ${m[key]}' key original
[[ $rc = 1 && $err == *'tainted array m[...]'* && $err == *'SSA taint backstop'* ]]; chk mapassign.15

run_sash 'argv 1 a; map m=([old]=stale); m=@a:!~; echo ${m[key]}' key value
[[ $rc = 0 && $out = value && -z $err && -z $rerr ]]; chk mapassign.16

SASH_CFLAGS=--no-taint-cst run_sash 'argv 1 a; map m; m=@a:~; echo ${m[key]}' key value
[[ $rc = 1 && $err == *'tainted array m[...]'* && $err == *'SSA taint backstop'* ]]; chk mapassign.17

run_sash 'array a=(key first)
for phase in good bad {
if [[ $phase == bad ]] { a=(key second odd) }
map _m=@a:?odd-pairs
echo ${_m[key]}
}
ERR { - echo "$(len _m):${_m[key]:!}" }'
[[ $rc = 1 && $out = $'first\n0:' && -z $err && $rerr == *odd-pairs* ]]; chk mapassign.18

# A direct replacement on the failed-attest path may resolve its subject.
SASH_CFLAGS=--no-taint-cst run_sash 'array clean=(key fallback)
argv 1 input
map m=@input:~
if ! attest k v in m [[ $k == key && $v == accepted ]] { m=@clean:~ }
echo ${m[key]}' key rejected
[[ $rc = 0 && $out = fallback && -z $err && -z $rerr ]]; chk mapassign.19

# A valid parenthesized offset must not hide the actually invalid length.
run_sash 's=abc; echo "${s:(-2):$(( 1 ))}"'
[[ $rc != 0 && $err == *SB4030* \
   && $err == *'substring offset/length'* && $err == *'`$(( 1 ))` is not'* ]]; chk diagmsg.1

run_sash 'array a=(1 2 3); echo "${a[-1]}"'
[[ $rc != 0 && $err == *SB4030* && $err == *'negative literal index'* \
   && $err == *'do not count from the end'* ]]; chk diagmsg.5
run_sash 'array a=(1 2 3); a[-1]=9; echo "${a[0]}"'
[[ $rc != 0 && $err == *SB4030* && $err == *'negative literal index'* ]]; chk diagmsg.6
run_sash 'array a=(1 2 3); unset a[-1]; echo "${a[0]}"'
[[ $rc != 0 && $err == *SB4030* && $err == *'negative literal index'* ]]; chk diagmsg.7

# Dynamic integer keys remain ordinary keys, and -1 is a legal map string key.
run_sash 'array a=(1 2 3)
int i=-1
a[$i]=9
map m=([k]=v)
m[-1]=nine
echo "${a[$i]} ${a[$(( 0 - 1 ))]} ${a[0]} ${a[1]} ${a[2]} ${m[-1]}"
unset a[$i] m[-1]
echo "${a[$i]:-empty} ${m[-1]:-empty}"'
[[ $rc = 0 && $out = $'9 9 1 2 3 nine\nempty empty' && -z $err && -z $rerr ]]; chk diagmsg.8

set -e
tally
