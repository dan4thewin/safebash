#!/bin/bash
# DD#141 named function parameters. `fn NAME(a, b)` (or `NAME(a, b) { … }`)
# binds the leading scalar actuals to named parameters that are immutable,
# clean and private; `args` holds the rest. The calls decide an unannotated
# parameter's type (rule 5), body uses are checked against that type and never
# decide it (rule 6), and a sexpr call binds ints without a string round trip
# (rule 7). Runtime positives 141.1-141.27; parameter-list syntax
# 141.28-141.34 and 141.65; naming 141.35-141.42; positionals 141.43-141.46;
# binding and arity 141.47-141.52; types 141.53-141.62; taint and privacy
# 141.63-141.64. 141.22 (`()` stays positional) also passes on a pre-DD141
# compiler.
. common.sh
plan=65
setup named_params
set +e

# --- runtime positives -------------------------------------------------------

run_sash 'fn add(x, y) -> int { return $(( x + y )) }
(( i = (add 3 4) ))
echo $i'
[[ $rc == 0 && $out == 7 ]]; chk 141.1

run_sash 'fn twice(x) -> int { return $(( x * 2 )) }
(( i = (twice 4611686018427387903) ))
echo $i
(( j = (twice (-5)) ))
echo $j'
[[ $rc == 0 && $out == $'9223372036854775806\n-10' ]]; chk 141.2

run_sash 'fn show(v) { echo "[$v]" }
show "label"
int n=42
show "$n"'
[[ $rc == 0 && $out == $'[label]\n[42]' ]]; chk 141.3

run_sash 'fn p(int x) { echo $(( x * 3 )) }
p 5
int k=7
p $k'
[[ $rc == 0 && $out == $'15\n21' ]]; chk 141.4

run_sash 'fn hdr(name) { echo "$name: $(len args) ${args[0]} ${args[1]}" }
hdr "T" a b
hdr "U" c d'
[[ $rc == 0 && $out == $'T: 2 a b\nU: 2 c d' ]]; chk 141.5

run_sash 'fn swap(a, b, n) {
  if (( n == 0 )) { echo "$a $b"; return 0 }
  return swap "$b" "$a" $(( n - 1 ))
}
- swap "x" "y" 3
- swap "x" "y" 4
fn rot(a, b, c, n) {
  if (( n == 0 )) { echo "$a$b$c ${args[0]}"; return 0 }
  return rot "$b" "$c" "$a" $(( n - 1 )) "${args[0]}$n"
}
- rot "1" "2" "3" 2 "z"'
[[ $rc == 0 && $out == $'y x\nx y\n312 z21' ]]; chk 141.6

run_sash 'fn fact(int n, int acc) -> int {
  if (( n <= 1 )) { return $(( acc )) }
  return $(( (fact (n-1) (n*acc)) ))
}
(( r = (fact 20 1) ))
echo $r'
[[ $rc == 0 && $out == 2432902008176640000 ]]; chk 141.7

run_sash 'fn tag(prefix) { while readline v { attest v [[ $v =~ ^.*$ ]]; echo "$prefix$v" } }
fn two { echo a; echo b }
two | tag "> "'
[[ $rc == 0 && $out == $'> a\n> b' ]]; chk 141.8

run_sash 'fn greet(who) { echo "hi $who" }
str s=$(greet "bob")
echo "$s"
str t=$(exec greet "amy")
attest t [[ $t =~ ^hi ]]
echo "$t"'
[[ $rc == 0 && $out == $'hi bob\nhi amy' ]]; chk 141.9

run_sash 'fn add(x, y) -> int { return $(( x + y )) }
(( r = (add (add 1 2) 3) ))
echo $r
int s=$(add 10 20)
echo $s'
[[ $rc == 0 && $out == $'6\n30' ]]; chk 141.10

run_sash 'fn second(_, b) { echo "$b" }
second "x" "y"
fn none(_, _) { echo hi }
none 1 2'
[[ $rc == 0 && $out == $'y\nhi' ]]; chk 141.11

run_sash 'fn never(a, b) { echo "$a $b" }
echo done'
[[ $rc != 0 && -z $out && $err == *'1:1: error [SB5116] function `never` is never called'* \
   && $(grep -oE 'SB[0-9]{4}' <<< "$err" | sort -u) = SB5116 ]]; chk 141.12

run_sash 'fn m(s, pat) { if [[ $s =~ $pat ]] { echo match } else { echo nomatch } }
const p="^a"
if [[ r? $p ]] { m "abc" "$p"; m "xbc" "$p" }'
[[ $rc == 0 && $out == $'match\nnomatch' ]]; chk 141.13

run_sash 'fn wrap(int n) -> int { return $(( n + 100 )) }
int a=5
(( b = (wrap a) ))
echo $b
int c=$(( (wrap (wrap a)) ))
echo $c'
[[ $rc == 0 && $out == $'105\n205' ]]; chk 141.14

run_sash 'fn save(p) { if [[ -n $p ]] { echo hi > $p } }
save "out141.txt"
/bin/cat out141.txt'
[[ $rc == 0 && $out == hi ]]; chk 141.15

run_sash 'fn zero(int n, str tag) { if (( n == 0 )) { fail 0 }; echo "$tag $n"; return 0 }
ERR {
    if zero 0 "a" { echo wrong } else { echo "abnormal:$?" }
    if zero 3 "b" { echo "normal:$?" } else { echo wrong }
}
fail 9'
[[ $rc == 9 && $out == $'abnormal:0\nb 3\nnormal:0' ]]; chk 141.16

run_sash 'fn f(int x) { echo $(( x + 1 )) }
f 007
f -0'
[[ $rc == 0 && $out == $'8\n1' ]]; chk 141.17

run_sash 'fn f(x) { echo "[$x]" }
int k=4
f $k'
[[ $rc == 0 && $out == '[4]' ]]; chk 141.18

run_sash 'fn f(str s) { echo "[$s]" }
int k=4
f "$k"'
[[ $rc == 0 && $out == '[4]' ]]; chk 141.19

run_sash 'fn g -> int { return 5 }
fn f(x) { echo $(( x * 2 )) }
array a=(p q r)
int array c=(4 5)
f $(g)
f $(len a)
f $(( 2 + 3 ))
f ${c[1]}'
[[ $rc == 0 && $out == $'10\n6\n10\n10' ]]; chk 141.20

run_sash 'add(x, y) { echo $(( x + y )) }
int k=3
add $k $k'
[[ $rc == 0 && $out == 6 ]]; chk 141.21

run_sash 'fn f() { echo "$1" }
f a'
[[ $rc == 0 && $out == a ]]; chk 141.22

run_sash 'fn f(a) { array _=(@args); echo "$a $(len args)" }
array x=(m n)
f q @x
f q
f q r s'
[[ $rc == 0 && $out == $'q 2\nq 0\nq 2' ]]; chk 141.23

run_sash 'fn f(a) { echo "$a ${A[1]}" }
array x=(m n)
f q =x'
[[ $rc == 0 && $out == 'q n' ]]; chk 141.24

run_sash 'fn inner(int n) -> int { return $(( n * 10 )) }
fn outer(int n) -> int { return $(( (inner n) + 1 )) }
echo $(( (outer 4) ))'
[[ $rc == 0 && $out == 41 ]]; chk 141.25

run_sash 'fn f(str s) { echo "<$s>" }
f 42'
[[ $rc == 0 && $out == '<42>' ]]; chk 141.26

run_sash 'fn mul(int a, int b) -> int { return $(( a * b )) }
int r=$(( (mul 6 7) ))
echo $r'
[[ $rc == 0 && $out == 42 ]]; chk 141.27

# --- parameter-list syntax (rules 1, 2 and 9) ---------------------------------

run_sash 'fn f(int a, b) { echo "$a $b" }
f 1 x'
[[ $rc != 0 && -z $out && $err == *'[SB4080]'* \
   && $err == *'annotate every parameter or none: `b` has no type, but `a` is `int` (DD#141 rule 2)'* ]]; chk 141.28

run_sash 'fn f(a=1) { echo "$a" }
f x'
[[ $rc != 0 && -z $out && $err == *'[SB4080]'* \
   && $err == *'a parameter has no default value; every call supplies each named parameter (DD#141 rule 9)'* ]]; chk 141.29

run_sash 'fn f(a,) { echo "$a" }
f x'
[[ $rc != 0 && -z $out && $err == *'[SB4080]'* \
   && $err == *'a parameter list has no empty entries; remove the stray `,`'* ]]; chk 141.30

run_sash 'fn f(int a b) { echo "$a $b" }
f 1 2'
[[ $rc != 0 && -z $out && $err == *'[SB4080]'* \
   && $err == *'missing `,` between parameters `a` and `b`'* ]]; chk 141.31

run_sash 'fn f(int) { echo hi }
f 1'
[[ $rc != 0 && -z $out && $err == *'[SB4080]'* \
   && $err == *'`int` needs a parameter name after it'* ]]; chk 141.32

run_sash 'fn f(a, b { echo hi }
f 1 2'
[[ $rc != 0 && -z $out && $err == *'[SB4080]'* \
   && $err == *'a parameter is a bare name, after `int` or `str` when the list is annotated'* ]]; chk 141.33

run_sash 'fn f(1a) { echo hi }
f 1'
[[ $rc != 0 && -z $out && $err == *'[SB4014]'* && $err == *'invalid name `1a`'* ]]; chk 141.34

run_sash 'fn f(a,
  b) { echo "$a $b" }
f x y'
[[ $rc != 0 && -z $out && $err == *'[SB4080]'* \
   && $err == *'a parameter list must close with `)` on the line where it opens'* ]]; chk 141.65

# --- naming (rule 8) -----------------------------------------------------------

run_sash 'fn f(a, a) { echo "$a" }
f x y'
[[ $rc != 0 && -z $out && $err == *'[SB5049]'* \
   && $err == *'parameter `a` appears twice in `f`'* && $err == *'(DD#86, DD#141 rule 8)'* ]]; chk 141.35

run_sash 'str g=1
fn f(g) { echo "$g" }
f x
echo "$g"'
[[ $rc != 0 && -z $out && $err == *'[SB5049]'* \
   && $err == *'parameter `g` would shadow the global `g`'* ]]; chk 141.36

run_sash 'fn f(a) { str a=x; echo "$a" }
f y'
[[ $rc != 0 && -z $out && $err == *'[SB5049]'* \
   && $err == *'`a` is a parameter of this function (line 1)'* ]]; chk 141.37

run_sash 'fn f(a, b) { echo "$a" }
f x y'
[[ $rc != 0 && -z $out && $err == *'[SB5050]'* && $err == *'parameter `b` is never read'* \
   && $err == *'name the parameter `_` to discard its actual'* ]]; chk 141.38

run_sash 'fn f(a) { a=2; echo "$a" }
f x'
[[ $rc != 0 && -z $out && $err == *'[SB4044]'* \
   && $err == *'parameter `a` cannot be written — a named parameter is immutable (DD#141 rule 8)'* ]]; chk 141.39

run_sash 'fn f(args) { echo hi }
f x'
[[ $rc != 0 && -z $out && $err == *'[SB5080]'* \
   && $err == *'`args` is the reserved function-argument array (DD#92) and cannot be a parameter'* ]]; chk 141.40

run_sash 'fn f(A) { echo hi }
f x'
[[ $rc != 0 && -z $out && $err == *'[SB5080]'* \
   && $err == *'`A` is a reserved collection-slot name (DD#100) and cannot be a parameter'* ]]; chk 141.41

run_sash 'fn g { echo g }
fn f(g) { echo "$g" }
g
f x'
[[ $rc != 0 && -z $out && $err == *'[SB4019]'* \
   && $err == *"parameter 'g' collides with function 'g'"* ]]; chk 141.42

# --- no positionals in a named function (rule 4) -------------------------------

run_sash 'fn f(a) { echo "$a $1" }
f x'
[[ $rc != 0 && -z $out && $err == *'[SB5115]'* && $err == *"'f' names its parameters (DD#141 rule 4)"* \
   && $err == *'that actual is the parameter `a`; read it by name'* ]]; chk 141.43

run_sash 'fn f(a) { echo "$a $2" }
f x y'
[[ $rc != 0 && -z $out && $err == *'[SB5115]'* && $err == *'that actual is `${args[0]}`'* ]]; chk 141.44

run_sash 'fn f(a) { echo "$a $#" }
f x'
[[ $rc != 0 && -z $out && $err == *'[SB5115]'* \
   && $err == *'`$(len args)` counts the actuals after the named parameters'* ]]; chk 141.45

run_sash 'fn f(_) { echo "$1" }
f x'
[[ $rc != 0 && -z $out && $err == *'[SB5115]'* \
   && $err == *'its `_` parameter discards that actual; name the parameter to read it'* ]]; chk 141.46

# --- binding and arity (rule 3; DD#81) -----------------------------------------

run_sash 'fn f(a) { echo "$a" }
array x=(m)
f @x'
[[ $rc != 0 && -z $out && $err == *'[SB5087]'* \
   && $err == *"parameter \`a\` of function 'f' takes exactly one actual"* ]]; chk 141.47

run_sash 'fn f(a) { echo "$a" }
str s=""
f ${s:~}'
[[ $rc != 0 && -z $out && $err == *'[SB5087]'* \
   && $err == *"parameter \`a\` of function 'f' takes exactly one actual"* ]]; chk 141.48

run_sash 'fn f(a) { echo "$a ${A[0]}" }
array arr=(m)
f =arr x'
[[ $rc != 0 && -z $out && $err == *'[SB5066]'* \
   && $err == *'a scalar argument follows the collection argument `=arr`'* ]]; chk 141.49

run_sash 'fn f(a, b) { echo "$a $b" }
f x'
[[ $rc != 0 && -z $out && $err == *'[SB5042]'* \
   && $err == *"function 'f' expects 2 arguments but was called with 1"* ]]; chk 141.50

run_sash 'fn f(a) { echo "$a" }
f q r'
[[ $rc != 0 && -z $out && $err == *'[SB5043]'* \
   && $err == *"function 'f' takes exactly 1 argument but was called with 2"* ]]; chk 141.51

run_sash 'fn f(a) { echo "$a" }
array x=(m)
f q @x'
[[ $rc != 0 && -z $out && $err == *'[SB5087]'* && $err == *"function 'f' takes exactly 1 argument"* \
   && $err == *'accept a variable number with `array _=(@args)` (DD#81 rule 4)'* ]]; chk 141.52

# --- types (rules 5, 6 and 7) --------------------------------------------------

run_sash 'fn f(x) { echo "$x" }
int k=1
f $k
f "s"'
[[ $rc != 0 && -z $out && $err == *'[SB4030]'* \
   && $err == *'passes a string to parameter `x` of `f`, which the call at 3:1 made an int'* \
   && $err == *'(DD#141 rule 5)'* ]]; chk 141.53

run_sash 'fn f(int n) { echo $(( n + 1 )) }
f "abc"'
[[ $rc != 0 && -z $out && $err == *'[SB4030]'* \
   && $err == *'parameter `n` of `f`, which is declared `int`'* ]]; chk 141.54

run_sash 'fn f(int n) { echo $(( n + 1 )) }
f +5'
[[ $rc != 0 && -z $out && $err == *'[SB4030]'* \
   && $err == *'parameter `n` of `f`, which is declared `int`'* ]]; chk 141.55

run_sash 'fn f(int n) { echo $(( n + 1 )) }
f 0x10'
[[ $rc != 0 && -z $out && $err == *'[SB4030]'* \
   && $err == *'parameter `n` of `f`, which is declared `int`'* ]]; chk 141.56

run_sash 'fn f(str s) { echo "$s" }
int k=4
f $k'
[[ $rc != 0 && -z $out && $err == *'[SB4030]'* \
   && $err == *'passes an int to parameter `s` of `f`, which is declared `str` — quote it to convert int to string'* ]]; chk 141.57

run_sash 'fn f(str s) -> int { if [[ $s == x ]] { return 1 }; return 0 }
(( r = (f 1) ))
echo $r'
[[ $rc != 0 && -z $out && $err == *'[SB4030]'* \
   && $err == *'passes an int to parameter `s`, which is declared `str`'* \
   && $err == *'cannot feed a string parameter (DD#141 rule 7)'* ]]; chk 141.58

run_sash 'fn add(x, y) -> int { return $(( x + y )) }
int r=$(add 3 4)
echo $r'
[[ $rc != 0 && -z $out && $err == *'[SB4030]'* \
   && $err == *'its calls pass only bare literals, which decide nothing (DD#141 rule 5)'* ]]; chk 141.59

run_sash 'fn f(x) { echo $(( x + 1 )) }
f "a"'
[[ $rc != 0 && -z $out && $err == *'[SB4030]'* \
   && $err == *'`x` is a string because the call at 2:1 passes one (DD#141 rule 5)'* ]]; chk 141.60

run_sash 'fn f(x) { echo ${x:0:1} }
int k=45
f $k'
[[ $rc != 0 && -z $out && $err == *'[SB4030]'* && $err == *'substring of int variable `x`'* \
   && $err == *'`x` is an int because the call at 3:1 passes one (DD#141 rule 5)'* ]]; chk 141.61

run_sash 'fn f(x) { int y=$x; echo $y }
echo hi'
[[ $rc != 0 && -z $out && $err == *'[SB4030]'* \
   && $err == *'No call passes `x` a typed value yet (DD#141 rule 5)'* ]]; chk 141.62

# --- taint and privacy (rule 8) ------------------------------------------------

run_sash 'fn f(x) { echo "$x" }
str h=$(getenv HOME)
f "$h"'
[[ $rc != 0 && -z $out && $err == *'[SB5020] tainted variable $h used without attest'* ]]; chk 141.63

run_sash 'fn f(a) { echo "$a" }
f x
echo "$a"'
[[ $rc != 0 && -z $out && $err == *":3:6: error [SB5031] '\$a' is assigned nowhere"* ]]; chk 141.64

set -e
tally
