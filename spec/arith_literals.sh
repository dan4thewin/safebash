#!/bin/bash
# spec/arith_literals.sh — DD#72 numeric literals in $(( )).
# Constants: decimal + 0x/0o/0b; leading-zero (010/08/0377) and bash base#
# (16#ff) reject (SB4035). Runtime string coercion: honors 0x/0o/0b, otherwise
# decimal with leading zeros ignored.
set -eu
. common.sh
setup arith_literals
plan=42
echo "1..$plan" >&3

set +e

# ── Constants: accepted forms (value check) ──────────────────────────
run_sash 'echo $((42))'
[[ $rc = 0 && $out = "42" && -z $err ]]; chk nl.d1
run_sash 'echo $((0))'
[[ $rc = 0 && $out = "0" && -z $err ]]; chk nl.d2
# hex
run_sash 'echo $((0xff))'
[[ $rc = 0 && $out = "255" && -z $err ]]; chk nl.x1
run_sash 'echo $((0XFF))'
[[ $rc = 0 && $out = "255" && -z $err ]]; chk nl.x2
# octal (modern 0o prefix)
run_sash 'echo $((0o377))'
[[ $rc = 0 && $out = "255" && -z $err ]]; chk nl.o1
run_sash 'echo $((0O10))'
[[ $rc = 0 && $out = "8" && -z $err ]]; chk nl.o2
# binary
run_sash 'echo $((0b1010))'
[[ $rc = 0 && $out = "10" && -z $err ]]; chk nl.b1
run_sash 'echo $((0B1111))'
[[ $rc = 0 && $out = "15" && -z $err ]]; chk nl.b2
# in expressions / mixed bases
run_sash 'echo $((0xff + 0b1))'
[[ $rc = 0 && $out = "256" && -z $err ]]; chk nl.m1
run_sash 'echo $((0o17 * 2))'
[[ $rc = 0 && $out = "30" && -z $err ]]; chk nl.m2
# negatives (unary minus + prefixed literal)
run_sash 'echo $((-0xff))'
[[ $rc = 0 && $out = "-255" && -z $err ]]; chk nl.n1
run_sash 'echo $((-0o10))'
[[ $rc = 0 && $out = "-8" && -z $err ]]; chk nl.n2

# ── Constants: rejected forms (SB4035, parse-time → all modes) ───────
# leading-zero integers (C-octal creep): use 0o… or drop the zero
run_sash 'echo $((010))'
[[ $rc != 0 && -z $out && $err == *SB4035* ]]; chk nl.r1
run_sash 'echo $((08))'
[[ $rc != 0 && -z $out && $err == *SB4035* ]]; chk nl.r2
run_sash 'echo $((0377))'
[[ $rc != 0 && -z $out && $err == *SB4035* ]]; chk nl.r3
# bash arbitrary base# (dropped)
run_sash 'echo $((16#ff))'
[[ $rc != 0 && -z $out && $err == *SB4035* ]]; chk nl.r4
run_sash 'echo $((2#1010))'
[[ $rc != 0 && -z $out && $err == *SB4035* ]]; chk nl.r5
run_sash 'echo $((10#42))'
[[ $rc != 0 && -z $out && $err == *SB4035* ]]; chk nl.r6
# invalid digits for the prefix
run_sash 'echo $((0o8))'
[[ $rc != 0 && -z $out && $err == *SB4035* ]]; chk nl.r7
run_sash 'echo $((0b2))'
[[ $rc != 0 && -z $out && $err == *SB4035* ]]; chk nl.r8
# empty prefix (no digits)
run_sash 'echo $((0x))'
[[ $rc != 0 && -z $out && $err == *SB4035* ]]; chk nl.r9
# a bare stray '#' in arith is a clean error, not a silent skip. Since DD#94 a
# whitespace-preceded `#` is a COMMENT inside arithmetic, so this one eats the
# closing `))` and the error is the unterminated-arithmetic one.
run_sash 'echo $((5 # 3))'
[[ $rc != 0 && -z $out && -n $err ]]; chk nl.r10

# ── Runtime string→int coercion (data path) ─────────────────────────
# DD#72 numeric-literal data coercion in arithmetic — under DD#77 D1 a bare
# string operand in arith is a compile error, so the conversion carries a `:?`
# disposition (`${x:?…}` validates + converts via the strict grammar, which
# still honors 0x/0o/0b and leading-zero-decimals; DD#72's bare-coercion is
# superseded).
# honors 0x/0o/0b prefixes
run_sash 'x=0xff; echo $(( ${x:?nan} + 0 ))'
[[ $rc = 0 && $out = "255" && -z $err ]]; chk nl.s1
run_sash 'x=0o10; echo $(( ${x:?nan} + 0 ))'
[[ $rc = 0 && $out = "8" && -z $err ]]; chk nl.s2
run_sash 'x=0b101; echo $(( ${x:?nan} + 0 ))'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk nl.s3
# leading zeros ignored (decimal, NOT octal) — the anti-footgun
run_sash 'x=010; echo $(( ${x:?nan} + 0 ))'
[[ $rc = 0 && $out = "10" && -z $err ]]; chk nl.s4
run_sash 'x=08; echo $(( ${x:?nan} + 0 ))'
[[ $rc = 0 && $out = "8" && -z $err ]]; chk nl.s5
run_sash 'x=0377; echo $(( ${x:?nan} + 0 ))'
[[ $rc = 0 && $out = "377" && -z $err ]]; chk nl.s6
# plain decimal data
run_sash 'x=42; echo $(( ${x:?nan} + 0 ))'
[[ $rc = 0 && $out = "42" && -z $err ]]; chk nl.s7
# negative prefixed data
run_sash 'x=-0xff; echo $(( ${x:?nan} + 0 ))'
[[ $rc = 0 && $out = "-255" && -z $err ]]; chk nl.s8
# zero
run_sash 'x=0; echo $(( ${x:?nan} + 0 ))'
[[ $rc = 0 && $out = "0" && -z $err ]]; chk nl.s10

# Constant unary plus and numeric value operands in an intrinsic sexpr.
run_sash 'echo "$(( +17 ))" "$(( +(0xff) ))" "$(( +(-9) ))"'
[[ $rc = 0 && $out = "17 255 -9" && -z $err && -z $rerr ]]; chk exprcv.1
run_sash 'echo "$(( (strlen 12345) ))" "$(( (strlen 0) ))"'
[[ $rc = 0 && $out = "5 1" && -z $err && -z $rerr ]]; chk exprcv.2

# DD102 literal operands and DD58 grouped reads retain their lexical meaning.
run_sash 'fn show { str token=abcd; echo "$(( (strlen token) )) $(( (strlen $token) ))" }; show'
[[ $rc = 0 && $out = "5 4" && -z $err && -z $rerr ]]; chk bindref.1
run_sash 'str result=$(str token=abcd; echo "$(( (strlen token) )) $(( (strlen ($token)) ))"); echo "$result"'
[[ $rc = 0 && $out = "5 4" && -z $err && -z $rerr ]]; chk bindref.2
run_sash 'fn show { int count=7; echo "$(( (count) )) $(( count ))" }; show'
[[ $rc = 0 && $out = "7 7" && -z $err && -z $rerr ]]; chk bindref.3
run_sash 'str result=$(int count=7; echo "$(( (count) ))"); echo "$result"'
[[ $rc = 0 && $out = "7" && -z $err && -z $rerr ]]; chk bindref.4

# Minimum values in slots, statuses, arithmetic and substring operands.
minimum_source='fn minimum_status { return -9223372036854775808; }
int n=-9223372036854775808
echo "[$n]"
minimum_status || echo "status=[$?]"
int x=$(argc)
(( x += -9223372036854775808 ))
echo "[$x]"
int y=$(argc)
y=$(( y * -9223372036854775808 ))
echo "[$y]"
s=abc
echo "[${s:(-9223372036854775808)}] [${s:0:-9223372036854775808}]"'
run_sash "$minimum_source"
[[ $rc = 0 && -z $err && -z $rerr \
   && $out = $'[-9223372036854775808]\nstatus=[-9223372036854775808]\n[-9223372036854775807]\n[-9223372036854775808]\n[abc] []' ]]
minimum_runtime=$?
printf '%s\n' "$minimum_source" > minimum.sb
timeout "${SPEC_COMPILE_TIMEOUT:-$SPEC_TIMEOUT}" "${SASH:-sash}" --emit-c minimum.sb > minimum.c 2>minimum-emit.err \
    && LC_ALL=C timeout "${SPEC_COMPILE_TIMEOUT:-30}" gcc -std=c11 -Wall -c minimum.c -o minimum.o 2>minimum-gcc.err \
    && minimum_gcc_warnings=$(<minimum-gcc.err) \
    && [[ $minimum_gcc_warnings != *'integer constant'* ]] \
    && [[ $minimum_runtime = 0 && ! -s minimum-emit.err ]]; chk cmin.1

# DD72 signed decimal defaults include the minimum, without widening the range.
run_sash 'fn show { int value=${A[0]:--9223372036854775808}; echo "$value" }
int zero=0
int scalar=${zero:--9223372036854775808}
int array values=(0)
int map named=([key]=0)
int cell=${named[key]:--9223372036854775808}
echo "$scalar $cell"
show =values'
[[ $rc = 0 && $out = $'-9223372036854775808 -9223372036854775808\n-9223372036854775808' \
   && -z $err && -z $rerr ]]; chk mindef.1
run_sash 'str invalid=word valid=5 empty=""
echo "$(( ${invalid:--9223372036854775808} ))" "$(( ${valid:--9223372036854775808} ))" \
     "$(( (strlen ${empty:--9223372036854775808}) ))"'
[[ $rc = 0 && $out = "-9223372036854775808 5 20" \
   && -z $err && -z $rerr ]]; chk mindef.2
run_sash 'int zero=0; echo "${zero:--9223372036854775809}"'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'default for int `zero` must be an integer literal'* ]]; chk mindef.3

# Numeric word defaults use DD72 too; String words retain their literal bytes.
run_sash 'fn show {
    int first=${A[0]:-0b10}
    int second=${B[key]:-0x20}
    echo "$first $second"
}
int zero=0 kept=7
int value=${zero:-0b11}
int retained=${kept:-0o10}
int array numbers=(0)
int map named=([key]=0)
show =numbers =named
echo "$value $retained" "${zero:!-0o11}" "${zero:--0xff}" \
     "${zero:-0xffffffffffffffff}" "$(( ${zero:-0x8000000000000000} ))"
str empty=""
echo "${empty:-0xff}" "$(( (strlen ${empty:-0xff}) ))"'
[[ $rc = 0 && $out = $'2 32\n3 7 9 -255 -1 -9223372036854775808\n0xff 4' \
   && -z $err && -z $rerr ]]; chk mindef.4

set -e
tally
