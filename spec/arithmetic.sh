#!/bin/bash
# spec/arithmetic.sh — arithmetic context tests (DD#31)
set -eu
. common.sh
setup arithmetic
plan=616
echo "1..$plan" >&3

set +e

# 31.1 statement (( )) accepts mutation operators
run_sash 'int x=0; (( x = 5 )); echo $x'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk 31.1a

run_sash 'int x=5; (( x += 3 )); echo $x'
[[ $rc = 0 && $out = "8" && -z $err ]]; chk 31.1b

# 31.1d-h compound-assign ops other than += (regression:
# bug-compound-assign-non-plus — the shell lexer split `-=`/`*=`/`/=`/`%=`
# into `- =` etc., so they parsed as a comparison `(op x 0)` and never
# wrote back; only += worked). All operands must apply and write back.
run_sash 'int x=12; (( x -= 3 )); echo $x'
[[ $rc = 0 && $out = "9" && -z $err ]]; chk 31.1d

run_sash 'int x=12; (( x *= 3 )); echo $x'
[[ $rc = 0 && $out = "36" && -z $err ]]; chk 31.1e

run_sash 'int x=12; (( x /= 4 )); echo $x'
[[ $rc = 0 && $out = "3" && -z $err ]]; chk 31.1f

run_sash 'int x=13; (( x %= 5 )); echo $x'
[[ $rc = 0 && $out = "3" && -z $err ]]; chk 31.1g

# bitwise compound-assigns + chaining
run_sash 'int x=12; (( x &= 10 )); (( x |= 1 )); (( x ^= 2 )); echo $x'
[[ $rc = 0 && $out = "11" && -z $err ]]; chk 31.1h

# 31.1i chained mixed compound-assigns (was: only the first += survived)
run_sash 'int x=10; (( x += 5 )); (( x -= 3 )); (( x *= 2 )); echo $x'
[[ $rc = 0 && $out = "24" && -z $err ]]; chk 31.1i

run_sash 'int x=5; (( x++ )); echo $x'
[[ $rc = 0 && $out = "6" && -z $err ]]; chk 31.1c

# 31.1j-l left-shift `<<` / `<<=` (regression: the shell lexer scanned
# `<<` as a heredoc sentinel, so `x << n` lost the operator and gave the
# wrong result; `>>` was unaffected). bug-arith-left-shift-heredoc.
run_sash 'int x=3; (( y = x << 2 )); echo $y'
[[ $rc = 0 && $out = "12" && -z $err ]]; chk 31.1j

run_sash 'int x=3; echo $(( x << 4 ))'
[[ $rc = 0 && $out = "48" && -z $err ]]; chk 31.1k

run_sash 'int x=3; (( x <<= 2 )); echo $x'
[[ $rc = 0 && $out = "12" && -z $err ]]; chk 31.1l

# 31.1m `>>` right-shift unaffected (regression guard)
run_sash 'int x=48; (( x >>= 2 )); echo $x'
[[ $rc = 0 && $out = "12" && -z $err ]]; chk 31.1m

# 31.2 statement (( )) rejects comparisons
run_sash 'int x=5; (( x > 0 ))'
[[ $rc != 0 && -z $out && -n $err ]]; chk 31.2

# 31.3 if (( )) accepts comparisons
run_sash 'int x=5; if (( x > 0 )); then echo yes; fi'
[[ $rc = 0 && $out = "yes" && -z $err ]]; chk 31.3a

run_sash 'int x=5; if (( x == 5 )); then echo eq; fi'
[[ $rc = 0 && $out = "eq" && -z $err ]]; chk 31.3b

run_sash 'int x=5; if (( x != 3 )); then echo neq; fi'
[[ $rc = 0 && $out = "neq" && -z $err ]]; chk 31.3c

# 31.4 if (( )) rejects mutations
run_sash 'int x=5; if (( x = 3 )); then echo yes; fi'
[[ $rc != 0 && -z $out && -n $err ]]; chk 31.4a

run_sash 'int x=5; if (( x += 3 )); then echo yes; fi'
[[ $rc != 0 && -z $out && -n $err ]]; chk 31.4b

run_sash 'int x=5; if (( x++ )); then echo yes; fi'
[[ $rc != 0 && -z $out && -n $err ]]; chk 31.4c

# 31.5 $(( )) rejects mutations
run_sash 'int x=5; echo $(( x = 3 ))'
[[ $rc != 0 && -z $out && -n $err ]]; chk 31.5

# 31.6 prefix ++x/--x rejected
run_sash 'int x=5; (( ++x ))'
[[ $rc != 0 && -z $out && -n $err ]]; chk 31.6

# 31.7 postfix only valid as statement
run_sash 'int x=5; (( x++ ))'
[[ $rc = 0 && -z $err ]]; chk 31.7

# 31.8 (( x = y++ )) rejected — increment inside expression
run_sash 'int x=0; int y=5; (( x = y++ ))'
[[ $rc != 0 && -z $out && -n $err ]]; chk 31.8

# 31.9 if (( x++ )) rejected — mutation in condition
run_sash 'int x=5; if (( x++ )); then echo yes; fi'
[[ $rc != 0 && -z $out && -n $err ]]; chk 31.9

# 31.10 comma operator: non-final are mutations
run_sash 'int x=0; int y=0; (( x=1, y=2 )); echo $x $y'
[[ $rc = 0 && $out = "1 2" && -z $err ]]; chk 31.10

# 31.11 comma in condition: final expr is comparison
run_sash 'int x=0; if (( x=1, x > 0 )); then echo yes; fi'
[[ $rc = 0 && $out = "yes" && -z $err ]]; chk 31.11

# 31.196 an arithmetic write's status does not carry to the next statement,
# like any other success (DD#55) — 31.13 read it there and is retired
run_sash 'int x=0; (( x = 0 )); echo $?'
[[ $rc != 0 && -z $out && $err == *SB5012*'does not carry past the statement'* ]]; chk 31.196

# 31.14 bare (( x > 0 )) as statement is compile error
run_sash 'int x=5; (( x > 0 ))'
[[ $rc != 0 && -z $out && -n $err ]]; chk 31.14

# --- DD#25 overflow ---
# bug-runtime-arith-overflow-wraps: runtime (non-const) overflow must TRAP,
# not silently wrap. 25.2/25.3 are the const path; 25.4-25.6 are the genuine
# runtime path (fn-arg operands, not const-foldable) for *, +, -. 25.7 guards
# the itoa(i64::MIN) fix (echo of MIN must not panic). 25.8 asserts the
# descriptive diagnostic (native).

# 25.2 overflow aborts even with - suppress prefix
run_sash 'int x=9223372036854775807; (( x += 1 )); echo $x'
[[ $rc != 0 && -z $out ]]; chk 25.2

# 25.3 overflow aborts with nonzero exit
run_sash 'int x=9223372036854775807; (( x = x + 1 )); echo $x'
[[ $rc != 0 && -z $out ]]; chk 25.3

# 25.4 runtime MUL overflow (fn-arg operands) traps — the real DD#25 case.
# `-z $err` matters: with bare `$1` the program is SB4030 at compile time
# (strict positionals), and `rc != 0` alone would pass without the trap.
run_sash 'fn mul { int a=$((${1:?})); int b=$((${2:?})); (( c = a * b )); echo $c; }
mul 3037000500 3037000500'
[[ $rc = 2 && -z $out && -z $err && $rerr == *"arithmetic overflow"* ]]; chk 25.4

# 25.5 runtime ADD overflow traps
run_sash 'fn add { int a=$((${1:?})); int b=$((${2:?})); (( c = a + b )); echo $c; }
add 9000000000000000000 1000000000000000000'
[[ $rc = 2 && -z $out && -z $err && $rerr == *"arithmetic overflow"* ]]; chk 25.5

# 25.6 runtime SUB overflow (underflow) traps. The function is `subtract`,
# not `sub`: `sub` is a value intrinsic, so `sub a b` as a statement was
# SB5073 at COMPILE time and this spec passed on `rc != 0` without ever
# reaching the trap it names. DD#125 now rejects the definition outright.
run_sash 'fn subtract { int a=$((${1:?})); int b=$((${2:?})); (( c = a - b )); echo $c; }
subtract -9000000000000000000 1000000000000000000'
[[ $rc != 0 && -z $out && -z $err ]]; chk 25.6

# 25.7 i64::MIN echoes correctly — itoa must not panic on negation
run_sash 'int x=-9223372036854775808; echo $x'
[[ $rc = 0 && $out = "-9223372036854775808" ]]; chk 25.7

# The attest gate and its conversion must agree at the signed lower bound.
run_sash 'for source in -9223372036854775808 -0x8000000000000000 {
    attest source (( number = source ))
    echo "$number"
}'
[[ $rc = 0 && $out = $'-9223372036854775808\n-9223372036854775808' && -z $err && -z $rerr ]]; chk aconv.1

run_sash 'for source in -0o1000000000000000000000 -0b1000000000000000000000000000000000000000000000000000000000000000 {
    attest source (( number = source ))
    echo "$number"
}'
[[ $rc = 0 && $out = $'-9223372036854775808\n-9223372036854775808' && -z $err && -z $rerr ]]; chk aconv.2

run_sash 'for source in -9223372036854775808 -9223372036854775809 {
    if attest source (( number = source )) {
        echo "valid:$number"
    } else {
        echo "invalid:$number"
    }
}'
[[ $rc = 0 && $out = $'valid:-9223372036854775808\ninvalid:0' && -z $err && -z $rerr ]]; chk aconv.3

run_sash 'str source=3 other=bad
attest source (( number = source + other ))
echo "$number"'
[[ $rc = 1 && $err == *SB4030* && $err == *'bare string `other`'* ]]; chk aconv.4

run_sash 'fn convert {
    str source=$1 other=bad
    attest source (( number = $source + $other ))
    echo "$number"
}
convert 3'
[[ $rc = 1 && $err == *SB4030* && $err == *'bare string `other`'* ]]; chk aconv.5

run_sash 'str other=4
attest other (( previous = other ))
str source=3
attest source (( number = ${source} + ${other} ))
echo "$previous:$number"'
[[ $rc = 1 && $err == *SB4030* && $err == *'bare string `other`'* ]]; chk aconv.6

# 25.9 Pow overflow traps (was: saturated to i64::MAX silently)
run_sash 'fn p { int a=$((${1:?})); int b=$((${2:?})); (( c = a ** b )); echo $c; }
p 2 70'
[[ $rc = 2 && -z $out && -z $err && $rerr == *"arithmetic overflow"* ]]; chk 25.9

# 25.10 Div i64::MIN / -1 traps cleanly (was: SIGFPE core dump, rc 136).
# Assert the clean trap exit (sash_arith_overflow exits 2), not a crash.
run_sash 'int x=-9223372036854775808; int y=-1; (( c = x / y )); echo $c'
[[ $rc = 2 && -z $out ]]; chk 25.10

# 25.11 unary Neg of i64::MIN traps (regression: -x → 0 - x → ssub_overflow)
run_sash 'int x=-9223372036854775808; (( c = -x )); echo $c'
[[ $rc != 0 && -z $out ]]; chk 25.11

# 25.12 Mod i64::MIN % -1 is 0 (NOT an overflow — srem doesn't trap)
run_sash 'int x=-9223372036854775808; int y=-1; (( c = x % y )); echo $c'
[[ $rc = 0 && $out = "0" ]]; chk 25.12

# 25.13-25.17 DD#25 amended (DG 2026-09-20): shifts take an UNBOUNDED,
# NON-NEGATIVE count. The hardware masks the count to 6 bits, which is a
# property of the register width rather than of the arithmetic — it made
# `1 << 64` yield `1` and `8 >> -64` yield `8`, wrong answers that look right,
# the same silent-wrong class DD#25 already rejects for overflow. These
# DIVERGE from bash deliberately; the ordinary-count cases (25.16) do not.
# 25.13 a count >= 64 shifts every bit out: `<<` is 0, not a masked re-shift
run_sash 'int x=1; echo $(( x << 63 )); echo $(( x << 64 )); echo $(( x << 200 ))'
[[ $rc = 0 && $out = "-9223372036854775808
0
0" && -z $err ]]; chk 25.13
# 25.14 `>>` fills with the SIGN, so a count >= 64 saturates rather than
# zeroing: 0 for a non-negative value, -1 for a negative one
run_sash 'int a=8; int b=-1; echo $(( a >> 64 )); echo $(( b >> 64 )); echo $(( b >> 200 ))'
[[ $rc = 0 && $out = "0
-1
-1" && -z $err ]]; chk 25.14
# 25.15 a NEGATIVE count aborts. Under masking `8 >> -64` was `8` — an
# identity — and `8 >> -1` was 0; both are meaningless in any model. The count
# here is a VARIABLE, so the folder cannot prove it and this is the runtime
# trap; a count it can prove is SB5084 at compile time instead (25.18-25.21).
run_sash 'int x=8; int n=-1; (( c = x >> n )); echo $c'
[[ $rc = 2 && -z $out && $rerr == *"negative shift count"* ]]; chk 25.15
# 25.16 ordinary counts are UNCHANGED and still match bash, including the
# sign fill on `>>`: -8>>1 is -4 (= floor(-8/2)), not a huge positive number.
# A zero fill here would be the MORE representation-dependent choice on a
# signed type, so `>>` deliberately keeps filling with the sign.
run_sash 'int a=1; int b=-8; int c=-9; echo $(( a << 3 )); echo $(( b >> 1 )); echo $(( c >> 1 ))'
[[ $rc = 0 && $out = "8
-4
-5" && -z $err ]]; chk 25.16
# 25.17 the constant folder agrees with the runtime. A literal `1 << 64` must
# fold to the same 0 the variable path computes.
run_sash 'echo $(( 1 << 64 )); echo $(( -1 >> 70 ))'
[[ $rc = 0 && $out = "0
-1" && -z $err ]]; chk 25.17
# 25.18-25.21 DD#25 amended (DG 2026-09-21): a negative shift count the FOLDER
# can PROVE is a compile-time error (SB5084), not a runtime abort — exactly the
# SB5077 rule for a proven zero divisor, and for the same reason: the compiler
# already knows the program cannot run, so it says so before emitting a binary.
# 25.18 a literal negative count, both directions
run_sash 'echo $(( 8 >> -1 ))'
[[ $rc != 0 && -z $out && $err == *SB5084* ]]; chk 25.18
run_sash 'echo $(( 8 << -1 ))'
[[ $rc != 0 && -z $out && $err == *SB5084* ]]; chk 25.19
# 25.20 reach is what the folder proves: operators over literals, through
# parens — and a COMPOUND assignment, which the parser desugars to an ordinary
# BinOp (`x <<= -1` becomes `x = x << -1`), so it needs no rule of its own.
run_sash 'int x=8; (( x >>= (1 - 2) )); echo $x'
[[ $rc != 0 && -z $out && $err == *SB5084* ]]; chk 25.20
# 25.21 the fault is a property of the expression AS WRITTEN, not reachability:
# a proven negative count in a ternary branch that is never taken is still an
# error. This is inherited from SB5077 (same walk), not chosen separately --
# `(( x ? 1 : 5 / 0 ))` has always been rejected the same way.
run_sash 'int x=1; echo $(( x ? 1 : 8 >> -1 ))'
[[ $rc != 0 && -z $out && $err == *SB5084* ]]; chk 25.21

# 25.8 overflow prints `<argv0>: arithmetic overflow` to stderr, which the
# harness now captures as $rerr.
run_sash 'fn mul { int a=$((${1:?})); int b=$((${2:?})); (( c = a * b )); echo $c; }
mul 3037000500 3037000500'
[[ $rc != 0 && $rerr == *"arithmetic overflow"* ]]; chk 25.8

# --- DD#31 comparison operators (regression: <= / >= were mis-lexed) ---

# 31.15 <= is true when equal (the bash lexer splits `<=` into `<`+`=`;
# collect_arith_content must keep them adjacent so the arith lexer recombines)
run_sash 'int x=5; if (( x <= 5 )); then echo y; else echo n; fi'
[[ $rc = 0 && $out = "y" && -z $err ]]; chk 31.15

# 31.16 <= is true when strictly less
run_sash 'if (( 3 <= 7 )); then echo y; else echo n; fi'
[[ $rc = 0 && $out = "y" && -z $err ]]; chk 31.16

# 31.17 <= is false when greater. 31.18 >= mixed. The false case exercises
# the else/skip branch.
run_sash 'if (( 7 <= 3 )); then echo n; else echo y; fi'
[[ $rc = 0 && $out = "y" && -z $err ]]; chk 31.17
run_sash 'int x=5
if (( x >= 5 )); then echo a; fi
if (( x >= 4 )); then echo b; fi
if (( x >= 6 )); then echo BAD; fi'
[[ $rc = 0 && $out = $'a\nb' && -z $err ]]; chk 31.18

# --- 26 integer literal range & bit-patterns (bug-arith-literal-out-of-range) ---
# Policy A (DG 2026-06-27, bash-faithful): a DECIMAL literal whose magnitude
# exceeds i64::MAX is a COMPILE ERROR (SB4026); hex/octal literals are 64-bit
# BIT-PATTERNS — reinterpreted u64->i64 at scan time, so
# 0xFFFFFFFFFFFFFFFF == -1 — and only error when wider than 64 bits; i64::MIN
# is expressible as an arith literal via the unary-neg peephole. Compile-error
# cases are front-end; the i64::MAX/MIN value cases check runtime lowering.
# NB: based literals (base#digits) are excluded here — they are separately
# broken (the `#` is eaten as a comment before the scanner), see
# bug-arith-based-literal-hash-comment.

# 26.1 decimal i64::MAX+1 -> compile error (was: silent 0)
run_sash 'echo $(( 9223372036854775808 ))'
[[ $rc != 0 && -z $out && -n $err ]]; chk 26.1

# 26.2 decimal far out of range -> compile error
run_sash 'echo $(( 99999999999999999999999 ))'
[[ $rc != 0 && -z $out && -n $err ]]; chk 26.2

# 26.3 non-arith int literal out of range -> compile error (was: silent 0)
run_sash 'int x=99999999999999999999999
echo $x'
[[ $rc != 0 && -z $out && -n $err ]]; chk 26.3

# 26.4 non-arith negative out of range -> compile error
run_sash 'int x=-99999999999999999999999
echo $x'
[[ $rc != 0 && -z $out && -n $err ]]; chk 26.4

# 26.5 hex wider than 64 bits -> compile error
run_sash 'echo $(( 0x1FFFFFFFFFFFFFFFF ))'
[[ $rc != 0 && -z $out && -n $err ]]; chk 26.5

# 26.6 hex all-ones is the bit-pattern -1 (bash parity); all modes
run_sash 'echo $(( 0xFFFFFFFFFFFFFFFF ))'
[[ $rc = 0 && $out = "-1" && -z $err ]]; chk 26.6

# 26.7 DD#72: C-octal `017` dropped — leading-zero rejects (SB4035); the
# modern `0o17` octal prefix is the replacement and still yields 15.
run_sash 'echo $(( 017 ))'
[[ $rc != 0 && -z $out && $err == *SB4035* ]]; chk 26.7
# 26.7b the 0o octal prefix works (regression guard)
run_sash 'echo $(( 0o17 ))'
[[ $rc = 0 && $out = "15" && -z $err ]]; chk 26.7b

# 26.8-26.10 i64::MAX / i64::MIN magnitudes
# 26.8 decimal i64::MAX is in range
run_sash 'echo $(( 9223372036854775807 ))'
[[ $rc = 0 && $out = "9223372036854775807" && -z $err ]]; chk 26.8

# 26.9 arith i64::MIN via unary-neg peephole (was: silent 0)
run_sash 'echo $(( -9223372036854775808 ))'
[[ $rc = 0 && $out = "-9223372036854775808" && -z $err ]]; chk 26.9

# 26.10 hex sign-bit pattern == i64::MIN (bash parity)
run_sash 'echo $(( 0x8000000000000000 ))'
[[ $rc = 0 && $out = "-9223372036854775808" && -z $err ]]; chk 26.10

# --- DD#58/#75: int-returning intrinsics evaluate in $(( )) sexpr calls ---
# DG demo: `$(( (len a) + 1 ))` must yield count+1 (was len→0 → 1).
# 58.10 (len a) in arith yields the element count
run_sash 'array a=(x y z); int n=$(( (len a) + 1 )); echo $n'
[[ $rc = 0 && $out = "4" && -z $err ]]; chk 58.10
# 58.11 bare (len a) in arith (no +1)
run_sash 'array a=(a b c d); echo $(( (len a) ))'
[[ $rc = 0 && $out = "4" && -z $err ]]; chk 58.11
# 58.12 byte length in arith is `(strlen $s)`. This used to read `(len s)`,
# pinning the polymorphic `len` that DD#75 stage 2 retired — the command form
# `$(len s)` had reported SB4030 since then, but the sexpr operand slot was
# never type-checked, so the two spellings disagreed. See 58.14-58.16.
run_sash 's=hello; int n=$(( (strlen $s) * 2 )); echo $n'
[[ $rc = 0 && $out = "10" && -z $err ]]; chk 58.12
# 58.13 (len m) on a map in arith → entry count
run_sash 'map m=([a]=1 [b]=2 [c]=3); echo $(( (len m) ))'
[[ $rc = 0 && $out = "3" && -z $err ]]; chk 58.13
# DD#75 §4 (amended): the `${#x}` braced-length sugar is retired; the
# canonical arithmetic length is the `(len x)` sexpr (58.11-58.13 above).
# 58.14-58.16 were byte-identical restatements of 58.10/58.12/58.13. Repurposed
# (DG 2026-09-21) to pin the rules the sexpr operand slot did not enforce: the
# transform reconstructs a `Command` for `(len …)` and reuses the ordinary
# intrinsic builder, but that runs AFTER type_check, so every operand rule the
# `$(len …)` form applies was absent inside `$(( … ))`.
# 58.14 `(len <scalar>)` is SB4030, exactly as `$(len s)` is (DD#75 stage 2).
# It used to return the byte length — the polymorphic `len` that stage 2 retired.
run_sash 'str s=hello; int n=$(( (len s) * 2 )); echo $n'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 58.14
# 58.15 `(strlen $<collection>)` is SB5064. It used to answer **0** silently —
# verbatim the defect the len/strlen split was made to remove.
run_sash 'array a=(x y z); echo $(( (strlen $a) ))'
[[ $rc != 0 && -z $out && $err == *SB5064* ]]; chk 58.15
# 58.16 `(len <int>)` was an ICE ("expected string var, got int") in the native
# backend and uncompilable C in the other — a crash, not a diagnostic.
run_sash 'int n=42; echo $(( (len n) ))'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 58.16

# DD#24/DD#31 — the clean special vars ($$ pid, $? status, $# argc) are valid
# `$(( ))` operands, including inside a *compound* expression (not just
# standalone). Native regression: `$$`/`$?` read 0 as a compound-arith operand
# because the int-lowering path missed the getpid / exit-status specials that
# the string path already handles ($# worked — it is a materialized slot).
# 31.20 $$ (pid) as a comparison operand — a pid is always positive
run_sash 'echo $(( $$ > 0 ))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk 31.20
# 31.21 $$ inside a compound arithmetic operand (pid*2 is positive)
run_sash 'echo $(( $$ * 2 > 0 ))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk 31.21
# 31.22 $? (=1 after /bin/false) as a compound operand → 1 + 7 = 8
run_sash '/bin/false || echo $(( $? + 7 ))'
[[ $rc = 0 && $out = "8" && -z $err ]]; chk 31.22
# 31.23 ...and a status other than 1 (sh's exit 3) → 3 + 7 = 10
run_sash '/bin/sh -c "exit 3" || echo $(( $? + 7 ))'
[[ $rc = 0 && $out = "10" && -z $err ]]; chk 31.23
# 31.24 $# (arg count) as a compound operand (already worked — pin it)
run_sash 'f() { array _=(@args); echo $(( $# * 2 )); }; f a b c'
[[ $rc = 0 && $out = "6" && -z $err ]]; chk 31.24

# ── DD#58/Option C — sash-native intrinsics in an arithmetic sexpr $(( (f) )) ──
# An int producer (user `-> int` fn OR int intrinsic) works in BOTH $(f) capture
# and the $(( (f) )) sexpr. Previously ONLY `len` worked in the sexpr; every
# other intrinsic silently evaluated to 0. See bug-arith-sexpr-intrinsics-zero.

# Category A — int intrinsics compute (not silent 0).
# sx.1 argc in a sexpr (C argc = 1: program name only, no extra args)
run_sash 'echo $(( (argc) ))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk sx.1
# sx.2 getpid in a sexpr — a pid is positive
run_sash 'echo $(( (getpid) > 0 ))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk sx.2
# sx.3 getppid in a sexpr — positive
run_sash 'echo $(( (getppid) > 0 ))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk sx.3
# sx.4 epochseconds in a sexpr — unix time is large/positive
run_sash 'echo $(( (epochseconds) > 0 ))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk sx.4
# sx.5 status in a sexpr — the handled failure's status 1
run_sash '/bin/false || echo $(( (status) ))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk sx.5
# sx.6 int intrinsic composes in a larger arith expression
run_sash 'echo $(( (argc) + 10 ))'
[[ $rc = 0 && $out = "11" && -z $err ]]; chk sx.6
# sx.8 random in a sexpr, captured to int — two draws differ (buggy → 0,0)
run_sash 'int a=$(( (random) )); int b=$(( (random) )); echo $(( a != b ))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk sx.8
# sx.24 getcpid in a sexpr — it was the one name left out of the DD#58 fix,
# and because `validate` exempts every intrinsic name from the SB5031 typo
# check the omission did not read as "unknown name": it fell through to the
# variable branch, read an unset slot, and was a silent 0.
run_sash '/bin/sleep 0 & echo $(( (getcpid) > 0 ))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk sx.24
# sx.25 …and the sexpr agrees with the `$!` punctuation sugar, which always
# worked here — the two spellings disagreeing is what made it silent
run_sash '/bin/sleep 0 & echo $(( (getcpid) == $! ))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk sx.25
# sx.7 signum — read the sash_signum global.
# signum with no signal received → 0 (pins it computes in a sexpr)
run_sash 'echo $(( (signum) ))'
[[ $rc = 0 && $out = "0" && -z $err ]]; chk sx.7

# Grouping — `(x)` on a plain variable is arithmetic grouping, not a nullary
# call. The arith parser emits FuncCall for every `(name)` and defers the
# decision; a name that is neither an intrinsic nor a known function is a
# variable. Regression: `$(( (x) ))` silently returned 0.
# sx.9 grouped int variable
run_sash 'int x=5; echo $(( (x) ))'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk sx.9
# sx.10 grouped variable composes with an operator
run_sash 'int x=5; echo $(( (x) + 1 ))'
[[ $rc = 0 && $out = "6" && -z $err ]]; chk sx.10
# sx.11 Q3: random is int-typed — int n=$(random) captures (was SB4030)
run_sash 'int n=$(random); _=$n; echo ok'
[[ $rc = 0 && $out = "ok" && -z $err ]]; chk sx.11

# Category B — a STRING producer in a sexpr is a type error (SB4030), not silent
# 0: it sits in int-producer position; capture it first with $(). Compile-time →
# all backends. sx.14 also closes the getenv validator-bypass ($(( (getenv X) ))
# silently compiled to 0, sidestepping the word form's SB5020 taint reject).
# sx.12 toupper (string) in a sexpr → reject
run_sash 's=hi; echo $(( (toupper s) ))'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk sx.12
# sx.13 join (string) in a sexpr → reject
run_sash 'array a=(x y); echo $(( (join a) ))'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk sx.13
# sx.14 getenv (tainted string) in a sexpr → reject (was a validator bypass)
run_sash 'echo $(( (getenv HOME) ))'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk sx.14
# sx.15 keys (splat) in a sexpr → reject
run_sash 'map m=([a]=1); echo $(( (keys m) ))'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk sx.15
# sx.16 a user string function in a sexpr → reject (also stops side-effect run)
run_sash 'fn g { echo hi; }; echo $(( (g) ))'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk sx.16

# ── an unrecognized symbol in arithmetic context is an error (DG 2026-09-13) ──
# The only exception is an assignment target: `(( x = 5 ))` introduces x. Every
# read spelling of an undefined name already reported SB5031 — `$(( zz ))`,
# `$zz`, `${zz}`, `zz[0]`, `a[zz]` — but the DD#58 sexpr node `(name …)` was a
# hole: validate blanket-skipped the name (it *might* be an intrinsic) while the
# transform resolved it as a variable read or an empty int-func, both yielding a
# silent 0. Found 2026-09-13 while retiring dtoi/itod, which had been masking the
# with-args half behind SB4030.
#
# The rule, applied at that one node, for a name that is neither an intrinsic
# nor a function (a user function is callable with or without arguments):
#   nullary   → a variable read → SB5031 if undefined
#   with args → not callable at all → SB5011
# SB5011 has many raise sites, so sx.19/sx.20/sx.23 assert this site's text.
# sx.17 an undefined name, parenthesised, is still an undefined read
run_sash 'int n=$(( (zz) )); echo $n'
[[ $rc != 0 && -z $out && $err == *SB5031* ]]; chk sx.17
# sx.18 ... and in a bare `(( ))` statement, not only in `$(( ))`
run_sash 'int n=0; (( n = (zz) ))'
[[ $rc != 0 && -z $out && $err == *SB5031* ]]; chk sx.18
# sx.19 arguments make it unambiguously a call — an unknown callee is SB5011
run_sash 'int n=$(( (nosuchfn 1) )); echo $n'
[[ $rc != 0 && -z $out && $err == *SB5011* \
   && $err == *"'nosuchfn' is neither a sash intrinsic nor a function"* ]]; chk sx.19
# sx.20 a *defined* variable is still not callable
run_sash 'int zz=4
int n=$(( (zz 1) )); echo $n'
[[ $rc != 0 && -z $out && $err == *SB5011* \
   && $err == *"'zz' is neither a sash intrinsic nor a function"* ]]; chk sx.20
# sx.21 no false positive: `(x)` on a defined variable is arithmetic grouping
run_sash 'int x=7
int n=$(( (x) + 1 )); echo $n'
[[ $rc = 0 && $out = 8 && -z $err ]]; chk sx.21
# sx.22 no false positive: a nullary user int function is a legal sexpr callee
run_sash 'fn g -> int { return 7; }
int n=$(( (g) )); echo $n'
[[ $rc = 0 && $out = 7 && -z $err ]]; chk sx.22
# sx.23 retired dtoi/itod take the ordinary unknown-callee path, not SB4030
run_sash 'echo $(( (itod 2 5) ))'
[[ $rc != 0 && -z $out && $err == *SB5011* \
   && $err == *"'itod' is neither a sash intrinsic nor a function"* ]]; chk sx.23

# ── sexpr intrinsic operands and arity (silent 0 before) ──
# sx.26 a cell operand: SB4035 recommended `${a[i]}` and SB4020 then rejected
# it inside `(strlen …)`, so this spelling had nowhere to go.
run_sash 'array a=(10 200 3)
echo $(( (strlen ${a[1]}) ))'
[[ $rc = 0 && $out = 3 && -z $err ]]; chk sx.26
# sx.27 an operand of `strlen` is one word (DD#58 rule 9), so a parenthesized
#       one is refused rather than unwrapped
run_sash 's=abcde
echo $(( (strlen ($s)) ))'
[[ $rc != 0 && -z $out \
   && $err == *':2:6: error [SB4045] `strlen` operand isn'"'"'t a name or a value in an arithmetic call.'* ]]; chk sx.27
# sx.28 `(len a)` on a cell-bearing array still counts elements
run_sash 'array a=(10 200 3)
echo $(( (len a) + (strlen ${a[1]}) ))'
[[ $rc = 0 && $out = 6 && -z $err ]]; chk sx.28
# sx.29 wrong arity is SB4045 — the same code `$(strlen a b)` reports, not a
# different one for the sexpr spelling
run_sash 's=abcde
echo $(( (strlen $s $s) ))'
[[ $rc != 0 && -z $out && $err == *SB4045* ]]; chk sx.29
# sx.30 …and zero args
run_sash 'echo $(( (strlen) ))'
[[ $rc != 0 && -z $out && $err == *SB4045* ]]; chk sx.30
# sx.31 an operand the transform cannot rebuild is rejected, not silently 0
run_sash 'echo $(( (strlen (getpid)) ))'
[[ $rc != 0 && -z $out && $err == *SB4045* ]]; chk sx.31
# sx.32-sx.35 the remaining sexpr operand rules, each the exact answer the
# `$(…)` command spelling gives. Before these the slot was unchecked and the
# two spellings disagreed on every row.
# sx.32 `(len $<collection>)` — the collection read through the scalar sigil
run_sash 'array a=(p q r); echo $(( (len $a) ))'
[[ $rc != 0 && -z $out && $err == *SB5064* ]]; chk sx.32
# sx.33 `(strlen $<int>)` — measuring an int's decimal rendering. The advice
#       once said to double-quote the operand, which an arithmetic call cannot
#       do; it now names the conversion stored first.
run_sash 'int n=42; echo $(( (strlen $n) ))'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'`strlen` is a string operation but `n` is an int variable — an int is not implicitly text, and an arithmetic call cannot quote its operand. Convert explicitly by storing the double-quoted operand first, e.g. `text="${…}"` then `(strlen $text)`'* ]]; chk sx.33
# sx.64 …and the spelling that advice names compiles and measures it
run_sash 'int n=42; text="$n"; echo $(( (strlen $text) ))'
[[ $rc = 0 && $out = 2 && -z $err ]]; chk sx.64
# sx.70 …while the `$( … )` spelling keeps the advice to quote in place, which
#       a command argument can do. The advice is chosen by spelling, so this
#       pins the other half of sx.33's split (green on the pre-split binary).
run_sash 'int n=42; s=$(strlen $n); echo "$s"'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'`strlen` is a string operation but `n` is an int variable — an int is not implicitly text. Convert explicitly by double-quoting the operand, e.g. `$(strlen "${…}" …)`'* \
   && $err != *'cannot quote'* ]]; chk sx.70
# sx.34 the rule is not limited to intrinsics: a USER int function's sexpr
# argument is an operand slot too, and `(f $a)` ran the call rather than
# reporting what `$(f $a)` reports.
run_sash 'array a=(1 2 3)
fn f -> int { return 7; }
echo $(( (f $a) ))'
[[ $rc != 0 && -z $out && $err == *SB5064* ]]; chk sx.34
# sx.35 the valid spellings are untouched: a cell operand and a `$`-scalar
run_sash 'array a=(10 200 3)
str s=abcde
echo $(( (strlen ${a[1]}) + (strlen $s) + (len a) ))'
[[ $rc = 0 && $out = 11 && -z $err ]]; chk sx.35
# sx.36-sx.40 (B73, DD#58) a sexpr under an arithmetic SUBSCRIPT INDEX is
#   checked like any other. type_check had a private call walker whose
#   `_ => {}` skipped Subscript/SubscriptAssign, so a string-yielding callee,
#   a bad `len`/`strlen` operand or a slot function's collection count went
#   unseen there and the program compiled. All of type_check and validate now
#   share `ir::walk_arith_funccalls`, which descends through the total
#   `ArithExpr::children`.
# sx.36 a user function that yields a string (printed `abc`, then `1`)
run_sash 'fn s { echo abc }
int array a=(1 2 3)
echo $(( a[(s)] ))'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *"\`s\` can't be called in an arithmetic sexpr"* ]]; chk sx.36
# sx.37 `len` of a scalar (printed `0`)
run_sash 'str q=abc
int array a=(1 2 3 4)
echo $(( a[(len q)] ))'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *"\`len\` needs an array or map — \`q\` is a scalar"* ]]; chk sx.37
# A missing-slot arithmetic call rejects at the arity gate, even when another
# call supplies the collection. This replaces sx.38's later SB4030 assertion.
run_sash 'fn f -> int { int n=$(len A); return $n }
array x=(1 2)
int k=$(f =x)
int array a=(5 6 7)
echo $(( a[(f)] )) $k'
[[ $rc = 1 && -z $out && $err == *SB5066* \
   && $err == *'`f` uses collection slot `A`'* \
   && $err == *'capture the call with its collection arguments'* ]]; chk callslot.9
# sx.39 `strlen` of an int (printed `2`)
run_sash 'int n=5
int array a=(1 2 3)
echo $(( a[(strlen $n)] ))'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *"\`strlen\` is a string operation but \`n\` is an int"* ]]; chk sx.39
# sx.40 the `(( … ))` test reaches the same walker (printed `y`)
run_sash 'int array a=(1 2 3)
if (( a[(toupper x)] > 0 )) { echo y }'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *"\`toupper\` can't be called in an arithmetic sexpr"* ]]; chk sx.40

# sx.41-sx.50 (journal 705) a collection, or a parenthesized string, as an
#   arithmetic operand. A slot holding ints, `args`, an array as its own
#   index, a `for (( ))` bound and a sexpr argument each read as 0; a slot
#   holding strings and a map were told to take a string's disposition; and
#   `(s)` and `(g s)` converted a string without the one DD#77 D1 asks.
# sx.41 a slot holding strings was told to take a string's disposition; one
# of its elements owes that disposition
run_sash 'fn f { echo $(( A + 1 )); }
array a=(5)
f =a'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'`A` is an array, not a number — use one element (`${A[i]:-N}`) or its length (`(len A)`)'* ]]; chk sx.41
# sx.50 a slot holding ints (printed 1); an int element owes none
run_sash 'fn f { echo $(( A + 1 )); }
int array a=(5)
f =a'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'`A` is an array, not a number — use one element (`${A[i]}`) or its length (`(len A)`)'* ]]; chk sx.50
# sx.42 an array as its own subscript (printed 5)
run_sash 'int array q=(5)
echo $(( q[q] ))'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'`q` is an array, not a number'* ]]; chk sx.42
# sx.43 a `for (( ))` bound (ran no iterations)
run_sash 'int array q=(5)
for (( i=0; i < q; i++ )) { echo $i }
echo done'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'`q` is an array, not a number'* ]]; chk sx.43
# sx.44 `args` (printed 1)
run_sash 'fn f { echo $(( args + 1 )); }
f'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'use one element (`${args[i]:-N}`) or its length (`(len args)`)'* ]]; chk sx.44
# sx.45 a map was told to take a string's disposition
run_sash 'map m=([a]=1)
echo $(( m + 1 ))'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'`m` is a map, not a number — use one value (`${m[KEY]:-N}`) or its size (`(len m)`)'* \
   && $err != *'bare string'* ]]; chk sx.45
# sx.46 a sexpr argument (printed 1)
run_sash 'fn g -> int { return $(( ${1:?} + 1 )); }
int array q=(5)
echo $(( (g q) ))'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'`q` is an array, not a number'* ]]; chk sx.46
# sx.47 a parenthesized string owes the disposition a bare one does (printed 8)
run_sash 'str s=7
echo $(( (s) + 1 ))'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'bare string `s` in arithmetic'* ]]; chk sx.47
# sx.48 a user function's argument is an int operand too (printed 8)
run_sash 'fn g -> int { return $(( ${1:?} + 1 )); }
str s=7
echo $(( (g s) ))'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'bare string `s` in arithmetic'* ]]; chk sx.48
# sx.49 …and so is `wait`'s, which its own condition descends (printed -1)
run_sash 'int array q=(5)
echo $(( (wait q) ))'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'`q` is an array, not a number'* ]]; chk sx.49
# sx.51-sx.56 `len` takes a collection NAME. Any other operand is SB5062 with
#       that advice, in every arithmetic context. Each was an ICE: in
#       literal_name_of (sx.51/53/56), "no codegen slot" (sx.52) or
#       "undefined arrlen" (sx.54/55).
LENMSG='`len` resolves its operand as a variable name, and does not resolve this spelling. Use a collection name (`len a`)'
# sx.51 an argument
run_sash 'fn f { echo $(( (len $1) )); }
f x'
[[ $rc != 0 && -z $out && $err == *SB5062* && $err == *"$LENMSG"* && $err != *ICE* ]]; chk sx.51
# sx.52 a number
run_sash 'echo $(( (len 3) ))'
[[ $rc != 0 && -z $out && $err == *SB5062* && $err == *"$LENMSG"* && $err != *ICE* ]]; chk sx.52
# sx.53 a cell
run_sash 'array a=(1 2)
echo $(( (len ${a[0]}) ))'
[[ $rc != 0 && -z $out && $err == *SB5062* && $err == *"$LENMSG"* && $err != *ICE* ]]; chk sx.53
# sx.54 the right-hand side of an assignment in `(( ))`
run_sash 'int x=0
(( x = (len 3) ))
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5062* && $err == *"$LENMSG"* && $err != *ICE* ]]; chk sx.54
# sx.55 an `if (( ))` condition
run_sash 'if (( (len 3) > 0 )); then echo y; fi'
[[ $rc != 0 && -z $out && $err == *SB5062* && $err == *"$LENMSG"* && $err != *ICE* ]]; chk sx.55
# sx.56 a `for (( ))` bound
run_sash 'fn f { for (( i = 0; i < (len $1); i++ )); do echo $i; done; }
f x'
[[ $rc != 0 && -z $out && $err == *SB5062* && $err == *"$LENMSG"* && $err != *ICE* ]]; chk sx.56
# sx.57-sx.60 a value intrinsic's arity is SB4045 in the condition and
#       statement contexts too. Each panicked: "argument count 2 is outside
#       1..=1 after validation".
# sx.57 an `if (( ))` condition
run_sash 'if (( (strlen a b) > 0 )); then echo y; fi'
[[ $rc != 0 && -z $out && $err == *'[SB4045] `strlen` expects 1 argument but got 2 — a value intrinsic must be called with its exact arity'* && $err != *ICE* ]]; chk sx.57
# sx.58 a `while (( ))` condition, with no argument at all
run_sash 'while (( (strlen) > 5 )); do echo y; done'
[[ $rc != 0 && -z $out && $err == *'[SB4045] `strlen` expects 1 argument but got 0 — a value intrinsic must be called with its exact arity'* && $err != *ICE* ]]; chk sx.58
# sx.59 a `for (( ))` bound
run_sash 'for (( i = 0; i < (strlen a b); i++ )); do echo $i; done'
[[ $rc != 0 && -z $out && $err == *'[SB4045] `strlen` expects 1 argument but got 2'* && $err != *ICE* ]]; chk sx.59
# sx.60 a bare `(( ))` statement
run_sash '(( (strlen a b) ))'
[[ $rc != 0 && -z $out && $err == *'[SB4045] `strlen` expects 1 argument but got 2'* && $err != *ICE* ]]; chk sx.60
# sx.61-sx.63 the operand advice names only spellings the intrinsic accepts.
#       It once offered `len` a variable, a cell and `t=$(( … ))`, and offered
#       `strlen` that same `t=$(( … ))`, which infers an int (sx.33's SB4030).
# sx.61 `len` takes a collection name
run_sash 'array a=(1 2)
echo $(( (len a+1) ))'
[[ $rc != 0 && -z $out && $err == *'[SB4045] `len` operand isn'"'"'t a name in an arithmetic call. Use a collection name (`len a`).'* ]]; chk sx.61
# sx.62 `strlen` takes a value, so computed text is stored as text first
run_sash 's=hello
echo $(( (strlen s+1) ))'
[[ $rc != 0 && -z $out && $err == *'[SB4045] `strlen` operand isn'"'"'t a name or a value in an arithmetic call. Use a variable (`strlen $x`), a cell (`strlen ${a[i]}`), or store the computed text first: `t=$( … )` or `t="$(( … ))"`, then `(strlen $t)`.'* ]]; chk sx.62
# sx.63 …and the quoted spelling sx.62 names works
run_sash 't="$(( 1 + 20 ))"
echo $(( (strlen $t) ))'
[[ $rc = 0 && $out = 2 && -z $err ]]; chk sx.63
# sx.65-sx.69 a malformed operand in an arithmetic call reports its own fault.
#       Each was SB4020's generic "expected `)` in arithmetic expression".
# sx.65 a nested capture
run_sash 'echo $(( (strlen $(echo abc)) ))'
[[ $rc != 0 && -z $out && $err == *'[SB4035] a nested `$( … )` or `$(( … ))` is not an arithmetic operand'* && $err != *SB4020* ]]; chk sx.65
# sx.66 a leading-zero literal
run_sash 'fn g -> int { return 3; }
echo $(( (g 010) ))'
[[ $rc != 0 && -z $out && $err == *"[SB4035] invalid numeric literal '010'"* && $err != *SB4020* ]]; chk sx.66
# sx.67 a stray `$`
run_sash 'fn g -> int { return 3; }
echo $(( (g $) ))'
[[ $rc != 0 && -z $out && $err == *'[SB4035] stray `$` in arithmetic'* && $err != *SB4020* ]]; chk sx.67
# sx.68 an out-of-range literal
run_sash 'fn g -> int { return 3; }
echo $(( (g 99999999999999999999) ))'
[[ $rc != 0 && -z $out && $err == *'[SB4026] integer literal out of range: 99999999999999999999'* && $err != *SB4020* ]]; chk sx.68
# sx.69 a stray `]`
run_sash 'fn g -> int { return 3; }
echo $(( (g ]) ))'
[[ $rc != 0 && -z $out && $err == *'[SB4035] stray `]` in arithmetic'* && $err != *SB4020* ]]; chk sx.69

# ── DD#58 rule 9: a call's first token decides it; an argument is one value ──
# A group that starts with the name of a function or an intrinsic is a call,
# whatever follows the name; a group that starts with any other name is
# grouping. Arguments are separated by whitespace, line breaks included, and
# each is one value: a number (with its `-` written against it), a variable, a
# cell or a parenthesized expression. Before this, `(three -5)` was silently
# `three() - 5` and `(f a -5)` silently passed `a - 5` (journal 728).
# sx.71 a number's sign is part of the argument, in any position; after a
#       variable's name the same `-1` is still subtraction
run_sash 'fn f(int n) -> int { return $(( n )) }
fn g(int a, int b) -> int { return $(( a * b )) }
int x=3
echo $(( (f -1) )) $(( (g 3 -5) )) $(( (x -1) ))'
[[ $rc = 0 && $out = "-1 -15 2" && -z $err ]]; chk sx.71
# sx.72 …including the one number whose magnitude is out of range alone
run_sash 'fn f(int n) -> int { return $(( n )) }
echo $(( (f -9223372036854775808) ))'
[[ $rc = 0 && $out = "-9223372036854775808" && -z $err ]]; chk sx.72
# sx.73 a line break separates arguments as a space does, and may open the call
run_sash 'fn g(int a, int b) -> int { return $(( a * b )) }
echo $(( (
  g 2
    5) ))'
[[ $rc = 0 && $out = 10 && -z $err ]]; chk sx.73
# sx.74 a function defined after the call is a callee too: the parser learns
#       every function the program defines before it reads any arithmetic
run_sash 'fn a -> int { return $(( (b -2) )) }
fn b(int n) -> int { return $(( n * 10 )) }
echo $(( (a) ))'
[[ $rc = 0 && $out = -20 && -z $err ]]; chk sx.74
# sx.75 the spellings the diagnostics below recommend for using a call's
#       result in an expression (green on the pre-rule binary)
run_sash 'fn three -> int { return 3 }
str s=abc
echo $(( ((three) - 1) )) $(( ((random) % 6) >= 0 )) $(( ((strlen $s) + 1) ))'
[[ $rc = 0 && $out = "2 1 4" && -z $err ]]; chk sx.75
# sx.76 a signed number after a function's name is an argument, so a call
#       that meant `three() - 5` is an arity error rather than -2
run_sash 'fn three -> int { return 3 }
echo $(( (three -5) ))'
[[ $rc != 0 && -z $out \
   && $err == *"[SB5043] function 'three' takes exactly 0 arguments but was called with 1"* ]]; chk sx.76
# sx.77 …and `(f a -5)` passes two arguments, not `a - 5`
run_sash 'fn f(int n) -> int { return $(( n )) }
int a=9
echo $(( (f a -5) ))'
[[ $rc != 0 && -z $out \
   && $err == *"[SB5043] function 'f' takes exactly 1 argument but was called with 2"* ]]; chk sx.77
# sx.78 an operator where the first argument belongs is refused, with the
#       spelling that uses the call's result
run_sash 'fn three -> int { return 3 }
echo $(( (three - 1) ))'
[[ $rc != 0 && -z $out \
   && $err == *'[SB4020] expected an argument for `three`, found `-` — an argument is a number, a variable or a parenthesized expression; to use the result of `three`, write `((three) - …)`'* ]]; chk sx.78
# sx.79 …and after an argument, without that hint
run_sash 'fn g(int a, int b) -> int { return $(( a * b )) }
echo $(( (g 1 - 2) ))'
[[ $rc != 0 && -z $out \
   && $err == *'[SB4020] expected an argument for `g`, found `-` — an argument is a number, a variable or a parenthesized expression'* \
   && $err != *'to use the result'* ]]; chk sx.79
# sx.80 after an intrinsic that takes no more arguments, an operator was meant
#       for its result
run_sash 'echo $(( (random % 6) ))'
[[ $rc != 0 && -z $out \
   && $err == *'[SB4020] `random` takes 0 arguments, so `%` cannot follow `random` in the call — to use its result, write `((random) % …)`'* ]]; chk sx.80
# sx.81 …quoting the call as written, across a line break
run_sash 'str s=abc
echo $(( (strlen $s
  + 1) ))'
[[ $rc != 0 && -z $out \
   && $err == *'[SB4020] `strlen` takes 1 argument, so `+` cannot follow `strlen $s` in the call — to use its result, write `((strlen $s) + …)`'* ]]; chk sx.81
# sx.82 an operator in `len`'s operand position is an operand fault (SB4045),
#       not an arity one
run_sash 'array a=(p q r)
echo $(( (len + 1) ))'
[[ $rc != 0 && -z $out \
   && $err == *'[SB4045] `len` operand isn'"'"'t a name in an arithmetic call. Use a collection name (`len a`).'* ]]; chk sx.82
# sx.83 a sign written against anything but a number starts an expression,
#       which is parenthesized
run_sash 'fn f(int n) -> int { return $(( n )) }
int x=3
echo $(( (f -x) ))'
[[ $rc != 0 && -z $out \
   && $err == *'[SB4020] call argument `-x` is not a single value — wrap an expression in parentheses: `(-x)`'* ]]; chk sx.83
# sx.84 an expression argument is quoted whole, through its own parentheses
#       and up to the `,`
run_sash 'fn g(int a, int b) -> int { return $(( a * b )) }
int n=3
echo $(( (g n*(n-1), 2) ))'
[[ $rc != 0 && -z $out \
   && $err == *'[SB4020] call argument `n*(n-1)` is not a single value — wrap an expression in parentheses: `(n*(n-1))`'* ]]; chk sx.84
# sx.85 two values written together are missing a space; this once passed
#       `x` and `$x` as two arguments
run_sash 'fn g(int a, int b) -> int { return $(( a * b )) }
int x=3
echo $(( (g x$x) ))'
[[ $rc != 0 && -z $out \
   && $err == *'[SB4020] call argument `x$x` is not a single value — separate arguments with spaces'* ]]; chk sx.85
# sx.86 an assignment cannot supply an argument
run_sash 'fn f(int n) -> int { return $(( n )) }
int x=3
echo $(( (f x=1) ))'
[[ $rc != 0 && -z $out \
   && $err == *'[SB4020] call argument `x=1` is not a single value — an assignment or `++`/`--` cannot supply an argument'* ]]; chk sx.86
# sx.87 a function's name written against what follows it
run_sash 'fn f(int n) -> int { return $(( n )) }
echo $(( (f-1) ))'
[[ $rc != 0 && -z $out \
   && $err == *'[SB4020] in a call, the function name is followed by a space or `)`, but `f` is followed by `-` — write `(f ARG …)` to call it, or `((f) …)` to use its result'* ]]; chk sx.87
# sx.88 `;` does not separate arguments; it once did
run_sash 'fn g(int a, int b) -> int { return $(( a * b )) }
echo $(( (g 1; 2) ))'
[[ $rc != 0 && -z $out \
   && $err == *'[SB4020] `;` cannot separate call arguments — separate them with spaces: `(g ARG ARG …)`'* ]]; chk sx.88
# sx.89 nor does `,`
run_sash 'fn g(int a, int b) -> int { return $(( a * b )) }
echo $(( (g 1, 2) ))'
[[ $rc != 0 && -z $out \
   && $err == *'[SB4020] call arguments are separated by spaces, not `,` — write `(g ARG ARG …)`'* ]]; chk sx.89
# sx.90 a group owes its content, so a terminator before the name is DD#94
# trivia, `;` as much as sx.73's line break; between arguments `;` is refused
# (sx.88)
run_sash 'fn g(int a, int b) -> int { return $(( a * b )) }
echo $(( (; g 2 5) ))'
[[ $rc = 0 && $out = 10 && -z $err ]]; chk sx.90

# ── array/map subscripts as an rvalue in arithmetic (`${…}` value-import) ──
# BUG: `${a[i]}` in `(( ))` read a bogus variable named "a[i]" → 0. `${…}` is a
# normal-parse rvalue value-import into arith; fixes the silent-0.
# The collections here are `int`-valued on purpose: a STRING cell imported into
# arithmetic owes a disposition like any string variable (DD#77 D1 — see the
# `icx.*` block below), so an untyped `array a=(10 20 30)` would reject.
# asx.1 ${a[0]} literal index read
run_sash 'int array a=(10 20 30); echo $(( ${a[0]} + 1 ))'
[[ $rc = 0 && $out = "11" && -z $err ]]; chk asx.1
# wordkey.16 ${a[$i]} uses an integer-typed dynamic index.
run_sash 'int array a=(10 20 30); int i=1; echo $(( ${a[$i]} + 1 ))'
[[ $rc = 0 && $out = "21" && -z $err ]]; chk wordkey.16
# asx.3 ${m[k]} map read (string key)
run_sash 'int map m=([k]=5); echo $(( ${m[k]} + 1 ))'
[[ $rc = 0 && $out = "6" && -z $err ]]; chk asx.3
# asx.4 subscript rvalue in a (( )) statement
run_sash 'int array a=(10 20 30); (( x = ${a[1]} + 5 )); echo $x'
[[ $rc = 0 && $out = "25" && -z $err ]]; chk asx.4
# asx.6 map arith-mutation via the statement form (${m[k]} read + m[k]= write);
# the cell is string-typed so the read carries a DD#77 disposition and the int
# result needs DD#30 `"…"` conversion.
run_sash 'map m=([k]=5); m[k]="$(( ${m[k]:-0} + 1 ))"; echo ${m[k]}'
[[ $rc = 0 && $out = "6" && -z $err ]]; chk asx.6
# asx.5 subscript rvalue in a condition
run_sash 'int array a=(10 20 30); if (( ${a[0]} > 5 )); then echo yes; else echo no; fi'
[[ $rc = 0 && $out = "yes" && -z $err ]]; chk asx.5

# ── arith-subscript model B Stage 2: BARE `a[i]` (int-array cell, rvalue +
# lvalue). ──
# bsx.1 bare a[i] read, literal index
run_sash 'int array a=(7 13 21); int x=$(( a[1] + 1 )); echo $x'
[[ $rc = 0 && $out = "14" && -z $err ]]; chk bsx.1
# bsx.2 bare a[i] read, index is a full arith expr
run_sash 'int array a=(7 13 21); int i=1; int x=$(( a[i+1] )); echo $x'
[[ $rc = 0 && $out = "21" && -z $err ]]; chk bsx.2
# bsx.3 bare a[i]++ lvalue (the DG line, with a declared index)
run_sash 'int array a=(7 13 21); int i=0; (( a[i]++ )); echo $a[$i]'
[[ $rc = 0 && $out = "8" && -z $err ]]; chk bsx.3
# bsx.4 bare a[i] += lvalue
run_sash 'int array a=(7 13 21); (( a[2] += 5 )); echo $a[2]'
[[ $rc = 0 && $out = "26" && -z $err ]]; chk bsx.4
# bsx.5 bare a[i] = lvalue
run_sash 'int array a=(7 13 21); (( a[0] = 99 )); echo $a[0]'
[[ $rc = 0 && $out = "99" && -z $err ]]; chk bsx.5
# The implicit args array holds strings too (DD#77). Previously the auxiliary
# type pass entered function bodies without installing the args environment.
run_sash 'f() { echo $(( args[0] + 1 )); }; f 5'
[[ $rc != 0 && $err == *SB4030* && $err == *'string cell `args'* ]]; chk bsx.8
run_sash 'f() { echo $(( args[0] + args[1] )); }; f 3 4'
[[ $rc != 0 && $err == *SB4030* && $err == *'string cell `args'* ]]; chk bsx.9
# bsx.6 an arithmetic key on a MAP is not implicitly stringified. Literal index so the
# error is the map rejection (SB4030), not a B2 undeclared-index one.
# Mode-independent.
run_sash 'int map m=([k]=5); int x=$(( m[0] + 1 ))'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk bsx.6
# bsx.7 bare `m[0]++` mutation on a map → compile error
run_sash 'int map m=([k]=5); (( m[0]++ ))'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk bsx.7
# bsx.10 bare `args[i]` in arith at TOP LEVEL (not in a function) stays rejected
# — positionals are function-only. SB5024 names the function-local array; it
# used to be SB5031's "assigned nowhere — assign it first", advice that cannot
# be taken because `args` is write-protected (journal 705). Mode-independent.
run_sash 'echo $(( args[0] ))'
[[ $rc != 0 && -z $out && $err == *SB5024* \
   && $err == *'function-local argument array'* ]]; chk bsx.10

# bsx.11-bsx.13 a bad cell nested INSIDE a subscript-assignment is still a bad
# cell. `walk_arith_subscripts` recurses from `SubscriptAssign` into both the
# index and the assigned value, and that arm had never run: every `(( a[i] = …
# ))` in the suite assigns a plain literal to an int array, and a *bad* subject
# in assign position is caught earlier by the DD#105 int-key rule (bsx.7). So
# the recursion — the part that reaches a second cell — was carrying the whole
# of `(( b[0] = m[0] ))` unexercised. A missing recursion is silent: the
# offending read compiles with an unquoted arithmetic key instead of a string.
# bsx.11 a bare map cell as the assigned VALUE
run_sash 'int map m=([k]=5); int array b=(1 2); (( b[0] = m[0] ))'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *"is a map"* ]]; chk bsx.11
# bsx.12 a string-array cell as the assigned value owes a disposition (DD#77 D1)
# exactly as it would on its own
run_sash 'array s=(x y); int array b=(1 2); (( b[0] = s[0] ))'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *"string cell"* ]]; chk bsx.12
# bsx.13 the INDEX is walked too, not just the value
run_sash 'int map m=([k]=5); int array b=(1 2); (( b[m[0]] = 9 ))'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *"is a map"* ]]; chk bsx.13

# ── `$a[i]` (dollar, non-brace) IS a subscript read in arith (DG, 2026-10-04).
# It did not used to be: the `$(( ))` body is rebuilt token→string→re-lexed, and
# while `$a` and `[i]` were separate tokens the index came back re-spaced and
# silently read `a[0]`, so the whole spelling rejected. The braceless desugar
# fuses the subscript into one token, so the index survives verbatim and every
# spelling lands on the braced grammar — including its rejects. ──
# dsx.1 literal index reads the cell
run_sash 'int array a=(7 13 21); echo $(( $a[1] ))'
[[ $rc = 0 && $out = "13" && -z $err ]]; chk dsx.1
# dsx.2 variable index reads the cell — the case that used to silently read a[0]
run_sash 'int array a=(7 13 21); int i=2; echo $(( $a[$i] ))'
[[ $rc = 0 && $out = "21" && -z $err ]]; chk dsx.2
# dsx.3 a stray bracket still rejects, and names all three spellings
run_sash 'int array a=(7 13 21); echo $(( $a[1 ))'
[[ $rc != 0 && -z $out && $err == *SB4035* && $err == *'${a[i]}'* ]]; chk dsx.3
# wordkey.10 the braceless spelling inherits the braced key grammar exactly:
# `i+1` is a string word, not an integer index, just as in `${a[i+1]}`.
run_sash 'int array a=(7 13 21); echo $(( $a[i+1] ))'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *"non-integer index on indexed array 'a'"* ]]; chk wordkey.10
# dsx.5 `${…}` is never an lvalue (model B), and `$a[i]` is not either
run_sash 'int array a=(7 13 21); (( $a[0] = 5 )); echo $a[0]'
[[ $rc != 0 && -z $out && -n $err ]]; chk dsx.5

# ── arith-bare-subscript-followups edge 2: a bare nested cell read `a[a[0]]`
# ends in `]]`; the lexer now tracks subscript depth so that `]]` closes two
# subscripts rather than breaking as a `[[ ]]` dispatch delimiter. ──
# nsx.1 nested rvalue read: a[0]=2 → a[a[0]] = a[2] = 9
run_sash 'int array a=(2 0 9); echo $(( a[a[0]] ))'
[[ $rc = 0 && $out = "9" && -z $err ]]; chk nsx.1
# nsx.2 nested lvalue write: a[0]=1 → a[1] = 5
run_sash 'int array a=(1 0 9); (( a[a[0]] = 5 )); echo $a[1]'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk nsx.2
# nsx.3 triple nesting: a=(1 2 0 5); a[0]=1 → a[1]=2 → a[2]=0
run_sash 'int array a=(1 2 0 5); echo $(( a[a[a[0]]] ))'
[[ $rc = 0 && $out = "0" && -z $err ]]; chk nsx.3

# ── B2 (SB5031 extended into arithmetic): a bare name *read* in arith that is
# assigned nowhere is a typo — the same rule as `$x` outside arith. Anything you
# assign (`(( f++ ))`, `for (( i=0;… ))`) is fine. Mode-independent (compile). ──
# b2a.1 undeclared rvalue operand → SB5031
run_sash 'echo $(( y + 1 ))'
[[ $rc != 0 && -z $out && $err == *SB5031* ]]; chk b2a.1
# b2a.2 undeclared subscript index → SB5031 (`i` assigned nowhere)
run_sash 'int array a=(7 13 21); (( a[i]++ ))'
[[ $rc != 0 && -z $out && $err == *SB5031* ]]; chk b2a.2
# b2a.3 a name assigned by the arith itself (`(( f++ )`) is in scope → no
# SB5031. The sash compile is correct in all modes.
run_sash '(( f++ )); echo $f'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk b2a.3

# ── DD#77 D1 for string-array cells: a bare string cell / string index in arith
# is the same string→int crossing as a bare string scalar → SB4030, needing a
# disposition (`${a[i]:-N}` / `${a[i]:?msg}`). int-array cells (int) are fine.
# The reject checks are compile-time; the disposition escape hatch runs. ──
# scx.1 bare string-array cell operand → SB4030
run_sash 'array a=(hi 13 21); int x=$(( a[0] + 1 ))'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk scx.1
# scx.2 read-modify of a string cell (`a[0]++` reads it) → SB4030
run_sash 'array a=(7 13 21); (( a[0]++ ))'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk scx.2
# scx.3 a bare STRING scalar used as an int index → SB4030 (same crossing)
run_sash 'int array a=(7 13 21); s=hi; int x=$(( a[s] ))'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk scx.3
# scx.4 escape hatch — extract the cell to a scalar, then dispose: default
# fires for a non-numeric cell
run_sash 'array a=(hi 13 21); v=$a[0]; int x=$(( ${v:-99} )); echo $x'
[[ $rc = 0 && $out = "99" && -z $err ]]; chk scx.4
# scx.5 extract-to-scalar: a numeric cell passes through
run_sash 'array a=(hi 13 21); v=$a[1]; int x=$(( ${v:-99} )); echo $x'
[[ $rc = 0 && $out = "13" && -z $err ]]; chk scx.5
# scx.6 extract-to-scalar with `:?` aborts on a non-numeric cell
run_sash 'array a=(hi 13 21); v=$a[0]; int x=$(( ${v:?nan} )); echo $x'
[[ $rc != 0 && -z $out ]]; chk scx.6
# ── Direct-form cell dispositions (DG: a string cell behaves like a string
# variable). scx.7-11 WORD context; scx.12-14 ARITH context, the DD#77
# strict-int gate applies to the cell string; scx.15-16 operator parity. ──
# scx.7 `:-` returns the cell when set
run_sash 'array a=(hi 13 21); echo ${a[0]:-DEF}'
[[ $rc = 0 && $out = "hi" && -z $err ]]; chk scx.7
# scx.8 `:-` defaults on an out-of-range cell
run_sash 'array a=(hi 13 21); echo ${a[9]:-DEF}'
[[ $rc = 0 && $out = "DEF" && -z $err ]]; chk scx.8
# scx.9 `:?` aborts on an out-of-range cell (runtime abort → rc≠0, no stdout)
run_sash 'array a=(hi 13 21); echo ${a[9]:?boom}'
[[ $rc != 0 && -z $out ]]; chk scx.9
# scx.10 map cell `:-` hit
run_sash 'map m=([k]=v); echo ${m[k]:-DEF}'
[[ $rc = 0 && $out = "v" && -z $err ]]; chk scx.10
# scx.11 map cell `:-` miss → default
run_sash 'map m=([k]=v); echo ${m[x]:-DEF}'
[[ $rc = 0 && $out = "DEF" && -z $err ]]; chk scx.11
# scx.12 arith: a numeric cell string passes the strict-int gate
run_sash 'array a=(hi 13 21); echo $(( ${a[1]:-0} + 1 ))'
[[ $rc = 0 && $out = "14" && -z $err ]]; chk scx.12
# scx.13 arith: a non-numeric cell string takes the `:-` default (0)
run_sash 'array a=(hi 13 21); echo $(( ${a[0]:-0} + 1 ))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk scx.13
# scx.14 arith: a non-numeric cell string with `:?` aborts (strict-int)
run_sash 'array a=(hi 13 21); echo $(( ${a[0]:?nan} + 1 ))'
[[ $rc != 0 && -z $out ]]; chk scx.14
# scx.15 a pruned modifier on a cell rejects exactly like a scalar (SB4034)
run_sash 'array a=(hi 13 21); echo ${a[0]#h}'
[[ $rc != 0 && -z $out && $err == *SB4034* ]]; chk scx.15
# scx.16 substring on a cell now lowers (edge 4) — a cell behaves like a
# string variable; ${a[0]:1} of "hi" → "i" (SsaValue::Substring reads the cell)
run_sash 'array a=(hi 13 21); echo ${a[0]:1}'
[[ $rc = 0 && $out = "i" && -z $err ]]; chk scx.16
# scx.17 substring off:len on a MAP cell: ${m[k]:1:3} of "hello" → "ell"
run_sash 'map m=([k]=hello); echo ${m[k]:1:3}'
[[ $rc = 0 && $out = "ell" && -z $err ]]; chk scx.17
# scx.18 sed on a cell: ${a[0]:s/h/H/} of "hi" → "Hi" (desugars to
# $(sub "${a[0]}" h H))
run_sash 'array a=(hi 13 21); echo ${a[0]:s/h/H/}'
[[ $rc = 0 && $out = "Hi" && -z $err ]]; chk scx.18
# scx.19 gsub on a cell: ${a[0]:s/l/L/g} of "hello" → "heLLo"
run_sash 'array a=(hello 13 21); echo ${a[0]:s/l/L/g}'
[[ $rc = 0 && $out = "heLLo" && -z $err ]]; chk scx.19
# scx.20 sed on a MAP cell
run_sash 'map m=([k]=hello); echo ${m[k]:s/l/L/g}'
[[ $rc = 0 && $out = "heLLo" && -z $err ]]; chk scx.20
# scx.21 malformed sed on a cell → SB4032 (mode-independent, shared with scalar)
run_sash 'array a=(hi 13 21); echo ${a[0]:s/h}'
[[ $rc != 0 && -z $out && $err == *SB4032* ]]; chk scx.21
# scx.22 a dropped `:`-op (`:+`) still rejects, without falsely claiming
# substring and sed on cells are unsupported.
run_sash 'array a=(hi 13 21); echo ${a[0]:+x}'
[[ $rc != 0 && -z $out && $err == *SB4039* \
   && $err == *"unsupported parameter operator on an array cell"* ]]; chk scx.22

# ── DD#77 D1, the IMPORTED half: a string cell reaching arithmetic through the
# `${…}` value-import owes the same disposition a bare one does — "a string
# cell behaves like a string variable" (DG, 2026-10-04). It did not, for six
# weeks: `walk_arith_subscripts` yields only BARE cells, so `$(( ${s[0]} ))`
# silently evaluated to 0 while `s[0]` and `$s` both rejected. A map is only
# ever read this way (model B), so this is the sole place a string map cell can
# be caught at all. Compile-time, so mode-independent. ──
# icx.1 imported string-array cell → SB4030
run_sash 'array s=(hi); echo $(( ${s[0]} ))'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk icx.1
# icx.2 the same through the braceless spelling — all paths agree
run_sash 'array s=(hi); echo $(( $s[0] ))'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk icx.2
# icx.3 a string MAP cell, the spelling that has no bare form
run_sash 'map m=([k]=5); echo $(( ${m[k]} + 1 ))'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk icx.3
# icx.4 a numeric-looking string cell rejects too — the crossing is the type,
# not the contents (this is what asx.1 used to assert the other way)
run_sash 'array a=(10 20 30); echo $(( ${a[0]} + 1 ))'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk icx.4
# icx.5 escape hatch: the disposition parses as a ParameterExpansion, not a
# Subscript, so it is never flagged — and it defaults a non-numeric cell
run_sash 'array s=(hi); echo $(( ${s[0]:-7} ))'
[[ $rc = 0 && $out = "7" && -z $err ]]; chk icx.5
# icx.6 escape hatch on a string map cell
run_sash 'map m=([k]=hi); echo $(( ${m[k]:-7} ))'
[[ $rc = 0 && $out = "7" && -z $err ]]; chk icx.6
# icx.7 an int collection is unaffected — it is not a string cell
run_sash 'int array n=(5); echo $(( ${n[0]} + 1 ))'
[[ $rc = 0 && $out = "6" && -z $err ]]; chk icx.7
# icx.8 a cell passed to a string-taking sexpr is NOT an int operand and must
# not be flagged — the false positive this check had on first implementation
run_sash 'array a=(hello); echo $(( (strlen ${a[0]}) ))'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk icx.8
# icx.9 the bare-map hint names the disposition for a STRING map, so the
# author is not sent to a spelling that rejects in turn
run_sash 'map m=([k]=5); int k=0; echo $(( m[k] )); echo $k'
[[ $rc != 0 && -z $out && $err == *'${m[k]:-N}'* ]]; chk icx.9
# icx.10 …and keeps the plain read hint for an INT map, where it is correct
run_sash 'int map m=([k]=5); int k=0; echo $(( m[k] )); echo $k'
[[ $rc != 0 && -z $out && $err == *'${m[k]}'* && $err != *':-N'* ]]; chk icx.10

# ── DD#76 int-valued collections (`int array` / `int map`) ──
# An int collection stores each element as an int cell (val_len double-duty);
# `${a[i]}` types Int (feeds `int x=${a[i]}` and arithmetic with no atoi),
# renders as decimal in string context. Compile-rejects (ivc.9, ivc.10) are
# backend-independent and run in every mode.
# ivc.1 int array element read in string context → decimal
run_sash 'int array a=(10 20 30); echo ${a[0]}'
[[ $rc = 0 && $out = "10" && -z $err ]]; chk ivc.1
# ivc.2 int array element read in arithmetic (raw i64, no atoi)
run_sash 'int array a=(10 20 30); echo $(( ${a[0]} + 5 ))'
[[ $rc = 0 && $out = "15" && -z $err ]]; chk ivc.2
# ivc.3 int array element assign (arith RHS, no DD#30 quotes)
run_sash 'int array a=(10 20 30); a[1]=$(( 99 )); echo ${a[1]}'
[[ $rc = 0 && $out = "99" && -z $err ]]; chk ivc.3
# ivc.4 int map read (two string keys)
run_sash 'int map m=([k]=5 [j]=7); echo ${m[k]}${m[j]}'
[[ $rc = 0 && $out = "57" && -z $err ]]; chk ivc.4
# ivc.5 int map element read in arithmetic
run_sash 'int map m=([k]=5); echo $(( ${m[k]} * 2 ))'
[[ $rc = 0 && $out = "10" && -z $err ]]; chk ivc.5
# ivc.6 int x=${a[i]} — an int cell feeds an int decl (no SB4030)
run_sash 'int array a=(10 20 30); int x=${a[0]}; echo $x'
[[ $rc = 0 && $out = "10" && -z $err ]]; chk ivc.6
# ivc.7 int map arith-mutation without DD#30 quotes (cell is int)
run_sash 'int map m=([k]=1); m[k]=$(( ${m[k]} + 4 )); echo ${m[k]}'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk ivc.7
# ivc.11 int-cell arith RHS reads another int cell via ${…}
run_sash 'int array a=(10 20 30); a[1]=$(( ${a[0]} * 2 )); echo ${a[1]}'
[[ $rc = 0 && $out = "20" && -z $err ]]; chk ivc.11
# ivc.8 axis stacking: `int array` inside a function (DD#86: `local` retired).
run_sash 'fn f { int array a=(7 8); echo ${a[1]}; }; f'
[[ $rc = 0 && $out = "8" && -z $err ]]; chk ivc.8
# ivc.9 a non-numeric element in an int collection → SB4030 (compile-reject)
run_sash 'int array a=(hi 2); echo ${a[0]}'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk ivc.9
# ivc.10 bare `a[i]=99` (numeric literal) on an int collection stores the int
# cell — DD#77/DD#30-refine: a bare numeric literal to a known-int LHS aligns
# with `int x=5` (see types.sh 30.5/30.8).
run_sash 'int array a=(10 20 30); a[1]=99; echo ${a[1]}'
[[ $rc = 0 && $out = "99" && -z $err ]]; chk ivc.10

# ivc.12-17 int cells reaching a POSITIONAL (generic) cell read. DD#76 stores
# an int cell as {val_ptr: null, val_len: <the i64>}; keyed reads (`${a[0]}`,
# arithmetic) go through sash_table_get where codegen knows the static type and
# itoa's. Splat / join / for-in go through sash_table_value, which has no type
# to consult and handed the null pointer straight out — `for x in @a` faulted
# (EFAULT) and `$(join a)` SEGFAULTED, with no compile diagnostic. The runtime
# now renders a null cell as itoa(val_len) at that one accessor.
# ivc.12 splat an int array into a for-in
run_sash 'int array a=(1 2); for x in @a; do echo $x; done'
[[ $rc = 0 && $out = "1
2" && -z $err ]]; chk ivc.12
# ivc.13 join an int array
run_sash 'int array a=(1 2); echo $(join a)'
[[ $rc = 0 && $out = "1 2" && -z $err ]]; chk ivc.13
# ivc.14 the same two for an int MAP (values are the int cells)
run_sash 'int map m=([k]=5); for x in @m; do echo $x; done'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk ivc.14
# ivc.15 join an int map
run_sash 'int map m=([k]=5); echo $(join m)'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk ivc.15
# ivc.16 an int cell holding ZERO — val_len 0 is a real value here, not the
# "absent" reading the same accessor uses for an out-of-range index.
run_sash 'int array a=(0 5); echo $(join a)'
[[ $rc = 0 && $out = "0 5" && -z $err ]]; chk ivc.16
# ivc.17 an EMPTY STRING element is ("", 0) — a real pointer — so it must stay
# empty and not render as "0". This is what makes null an unambiguous
# int-cell discriminator.
run_sash 'array b=("" q); echo "[$(join b)]"'
[[ $rc = 0 && $out = "[ q]" && -z $err ]]; chk ivc.17

# ivc.18-22 `a[i] += n` on an int collection. The read-modify-write arm that
# builds these (`IntCell(ArithBinOp{current, Add, rhs})`) had no spec at all:
# every ivc case above uses plain `=`. It is an ARITHMETIC add for an int cell
# and a string concat otherwise, so the two must be pinned together or the
# wrong one is silently correct-looking on single-digit values (1+2 vs "12").
# ivc.18 int array element +=
run_sash 'int array a=(10 20 30); a[1]+=5; echo ${a[1]}'
[[ $rc = 0 && $out = "25" && -z $err ]]; chk ivc.18
# ivc.19 int map element +=
run_sash 'int map m=([k]=5); m[k]+=3; echo ${m[k]}'
[[ $rc = 0 && $out = "8" && -z $err ]]; chk ivc.19
# ivc.20 CONTRAST: a non-int collection concatenates, it does not add
run_sash 'array a=(1 2); a[0]+=3; echo ${a[0]}'
[[ $rc = 0 && $out = "13" && -z $err ]]; chk ivc.20
# ivc.21 the += RHS may read another int cell
run_sash 'int array a=(10 20); a[0]+=${a[1]}; echo ${a[0]}'
[[ $rc = 0 && $out = "30" && -z $err ]]; chk ivc.21
# ivc.22 a negative addend subtracts (the arith path, not a concat of "-3")
run_sash 'int array a=(10); a[0]+=-3; echo ${a[0]}'
[[ $rc = 0 && $out = "7" && -z $err ]]; chk ivc.22

# ivc.23-38 an int collection's splat fills an int collection literal
# (journal 703). The splat typed as a string, so `int array x=(@s)` -- the
# form SB5061 advises (af.17) -- was SB4030 "non-numeric element in int
# collection". The copy keeps each source cell an int cell, with no text
# round trip, so the positive cases read through `$(( ))` as well as `${x[i]}`.
# ivc.23 a declaration copies the integers
run_sash 'int array s=(10 20)
int array x=(@s)
echo "$(len x) ${x[1]} $(( x[0] + x[1] ))"'
[[ $rc = 0 && $out = "2 20 30" && -z $err ]]; chk ivc.23
# ivc.24 …as do an assignment and an append, beside a literal element
run_sash 'int array s=(10 20)
int array x=(1)
x=(@s)
x+=(@s 5)
echo "$(len x) $(( x[0] + x[3] + x[4] ))"'
[[ $rc = 0 && $out = "5 35" && -z $err ]]; chk ivc.24
# ivc.25 the copy is an int collection a further splat copies, itself included
run_sash 'int array s=(10 20)
int array x=(@s)
int array y=(@x 3)
y+=(@y)
echo "$(len y) $(( y[1] * y[2] + y[5] ))"'
[[ $rc = 0 && $out = "6 63" && -z $err ]]; chk ivc.25
# ivc.26 an int map's splat contributes its values
run_sash 'int map m=([a]=1 [b]=2)
int array x=(@m)
echo "$(len x) $(( x[0] + x[1] ))"'
[[ $rc = 0 && $out = "2 3" && -z $err ]]; chk ivc.26
# ivc.27 a removed cell is skipped, and the rest keep their order
run_sash 'int array s=(1 2 3)
unset s[1]
int array x=(@s)
echo "$(len x) $(( x[0] * 10 + x[1] ))"'
[[ $rc = 0 && $out = "2 13" && -z $err ]]; chk ivc.27
# ivc.28 zero and negative cells copy as values, not as absent cells
run_sash 'int array s=(0 -5)
int array x=(@s 3)
echo "$(len x) [${x[0]}] $(( x[1] * x[2] ))"'
[[ $rc = 0 && $out = "3 [0] -15" && -z $err ]]; chk ivc.28
# ivc.29 `:~` elides an empty source and copies a full one
run_sash 'int array s=(10 20)
int array e
int array x=(@{s:~} 7 @{e:~})
echo "$(len x) $(( x[0] + x[2] ))"'
[[ $rc = 0 && $out = "3 17" && -z $err ]]; chk ivc.29
# ivc.30 an empty source's `:-` default is one int cell, `0x10` read as 16
run_sash 'int array e
int array x=(@{e:-0x10} 7)
echo "$(len x) ${x[0]} $(( x[0] + x[1] ))"'
[[ $rc = 0 && $out = "2 16 23" && -z $err ]]; chk ivc.30
# ivc.31 …and a full source contributes its cells instead of the default
run_sash 'int array s=(1 2)
int array e
int array x=(@{s:-5} @{e:-5})
echo "$(len x) $(( x[0] + x[1] + x[2] ))"'
[[ $rc = 0 && $out = "3 8" && -z $err ]]; chk ivc.31
# ivc.32 in an int literal the default must be an integer: an empty one is not
run_sash 'int array e
int array x=(@{e:-} 7)
echo "$(len x)"'
[[ $rc != 0 && -z $out && $err == *SB4030* &&
   $err == *'default for `@{e:-…}` in int collection `x` must be an integer literal'* ]]; chk ivc.32
# ivc.33 …nor is a string
run_sash 'int array e
int array x=(@{e:-x} 7)
echo "$(len x)"'
[[ $rc != 0 && -z $out && $err == *SB4030* &&
   $err == *'default for `@{e:-…}` in int collection `x` must be an integer literal'* ]]; chk ivc.33
# ivc.34 the message keeps an attest spelling in its form and its example
run_sash 'int array e
int array x=(@{e:!-x} 7)
echo "$(len x)"'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *'default for `@{e:!-…}`'* &&
   $err == *'e.g. `@{e:!-0}`'* ]]; chk ivc.34
# ivc.35 control: a string array's splat is still a non-numeric element
run_sash 'array s=(a b)
int array x=(@s)
echo "$(len x)"'
[[ $rc != 0 && -z $out && $err == *SB4030* &&
   $err == *'non-numeric element in int collection `x`'* ]]; chk ivc.35
# ivc.36 collection slots bound to int arrays copy the same way
run_sash 'fn f {
  A=(@B)
  A+=(@B 7)
}
int array a=(1)
int array b=(10 20)
f =a =b
echo "$(len a) $(( a[0] + a[3] + a[4] ))"'
[[ $rc = 0 && $out = "5 37" && -z $err ]]; chk ivc.36
# ivc.37 …and an empty slot's default is an int cell too
run_sash 'fn f { A=(@{B:-7} 1) }
int array a=(0)
int array b
f =a =b
echo "$(( a[0] * a[1] * 2 ))"'
[[ $rc = 0 && $out = "14" && -z $err ]]; chk ivc.37
# ivc.38 `:?` on an empty source aborts with its message before the read
run_sash 'int array e
int array x=(@{e:?no cells})
echo "reached ${x[0]}"'
[[ $rc != 0 && -z $out && $rerr == *'no cells'* ]]; chk ivc.38

# ── DD#77 A: ${var:OP…} routed through the real param-expansion parser ──
# BUG (bug-arith-param-expansion-operator-zero): `${s:-N}`/`${s:?…}`/etc inside
# `(( ))`/`$(( ))` swallowed the operator into a bogus var name → silent 0. Now
# the body goes through parse_parameter_expansion. These assert the fix with
# stable cases (a valid-int read + an unset default — unchanged by DD#77 C).
# pex.1 ${s:-N} reads a set valid-int operand (was silently 0)
run_sash 's=5; echo $(( ${s:-9} ))'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk pex.1
# pex.2 ${s:-N} default fires on unset
run_sash 'echo $(( ${s:-9} ))'
[[ $rc = 0 && $out = "9" && -z $err ]]; chk pex.2
# pex.3 composes with an operator (was 1 via bogus-var 0)
run_sash 's=5; echo $(( ${s:-9} + 1 ))'
[[ $rc = 0 && $out = "6" && -z $err ]]; chk pex.3
# pex.4 in a (( )) condition (was reading 0 → wrong branch)
run_sash 's=5; if (( ${s:-9} > 3 )); then echo yes; else echo no; fi'
[[ $rc = 0 && $out = "yes" && -z $err ]]; chk pex.4
# pex.5 a DD#65-pruned operator embedded in arith must still SB4034-reject (not
# ICE) — Stage A routed ${…} through the real parser, which surfaced these; the
# walk must descend arith so the reject fires. (`:?` is now DD#77 — un-pruned;
# `##` stays pruned.) All arith positions.
run_sash 'echo $(( ${s##x} ))'
[[ $rc != 0 && -z $out && $err == *SB4034* ]]; chk pex.5
# pex.6 same in a condition position (the (( )) ArithTest walk)
run_sash 's=x; if (( ${s:+1} > 0 )); then echo y; fi'
[[ $rc != 0 && -z $out && $err == *SB4034* ]]; chk pex.6
# pex.7 DD#77: an out-of-range input string (numeric-looking but exceeds i64)
# is "not a valid integer", so a `:?` disposition catches it and aborts
# CLEANLY (`<prog>: msg`), not a Rust panic (was "sash: panic", rc 99). Bare
# `$(( s ))` is now a compile error (SB4030, D1) — the disposition is the
# sanctioned string operand. This is the out-of-range companion to dsp.4
# (non-numeric); it exercises parse_strict_i64's range check. The message is
# checked only in native mode because the c harness does not expose $rerr here.
run_sash 's=9223372036854775808; echo $(( ${s:?not a number} + 0 ))'
[[ $rc != 0 && -z $out ]] \
  && { ! in_modes native || [[ $rerr == *": not a number"* ]]; }; chk pex.7
# pex.8 DD#77: out-of-range input via `:-N` yields the default (treated as
# not-a-valid-integer), not an overflow trap — the out-of-range companion to
# dsp.1 (non-numeric).
run_sash 's=9223372036854775808; echo $(( ${s:-0} + 0 ))'
[[ $rc = 0 && $out = "0" && -z $err ]]; chk pex.8

# ── DD#77 C2: arith strict-disposition semantics for :- / :? ──
# In arithmetic the trigger is "not a valid integer" (unset/empty/non-numeric/
# out-of-range), gated by sash_is_int: `${s:-N}` → is_int(s)?s:N ; `${s:?M}` →
# is_int(s)?s:abort(M).
# dsp.1 :- default fires on a non-numeric value (was lenient atoi → 0)
run_sash 's=hello; echo $(( ${s:-9} + 0 ))'
[[ $rc = 0 && $out = "9" && -z $err ]]; chk dsp.1
# dsp.2 :- passes a valid int through
run_sash 's=5; echo $(( ${s:-9} + 0 ))'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk dsp.2
# dsp.3 :? passes a valid int through
run_sash 's=5; echo $(( ${s:?bad} + 0 ))'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk dsp.3
# dsp.4 :? aborts on a non-numeric value (message native-only)
run_sash 's=hello; echo $(( ${s:?not a number} + 0 ))'
[[ $rc != 0 && -z $out ]] \
  && { ! in_modes native || [[ $rerr == *": not a number"* ]]; }; chk dsp.4
# dsp.5 the primary conversion idiom: int n=$(( ${s:?M} )) validates + converts
run_sash 's=42; int n=$(( ${s:?bad} )); echo $n'
[[ $rc = 0 && $out = "42" && -z $err ]]; chk dsp.5

# ── DD#77: an argument is a string operand in arithmetic (journal 726) ──
# A positional always holds a string, so a bare `$N` in arithmetic owes the
# disposition a string variable does (SB4030), in every arithmetic context.
# `$1` used to convert silently while `${args[0]}` was already refused.
# posar.1 the advice names both dispositions (printed x=0)
run_sash 'fn f { x=$(( $1 + 0 )); echo "x=$x"; }
f abc'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'positional `$1` in arithmetic — an argument is a string, so (like a string variable, DD#77) the string→int conversion must carry a disposition: `${1:-N}` (default N if not an integer) or `${1:?msg}` (abort if not an integer).'* ]]; chk posar.1
# posar.2 the braced `${1}` is the same read (printed 4)
run_sash 'fn f -> int { return $(( ${1} + 1 )); }
echo $(( (f 3) ))'
[[ $rc != 0 && -z $out && $err == *'[SB4030] positional `$1` in arithmetic'* ]]; chk posar.2
# posar.3 a condition (printed big)
run_sash 'fn f { if (( $1 > 2 )) { echo big; } }
f 3'
[[ $rc != 0 && -z $out && $err == *'[SB4030] positional `$1` in arithmetic'* ]]; chk posar.3
# posar.4 an assignment inside `(( ))` (printed x=7)
run_sash 'fn f { (( x = $1 )); echo "x=$x"; }
f 7'
[[ $rc != 0 && -z $out && $err == *'[SB4030] positional `$1` in arithmetic'* ]]; chk posar.4
# posar.5 a `for (( ))` initializer (printed 1 2)
run_sash 'fn f { for (( i = $1; i < 3; i++ )) { echo $i; } }
f 1'
[[ $rc != 0 && -z $out && $err == *'[SB4030] positional `$1` in arithmetic'* ]]; chk posar.5
# posar.6 an argument of an arithmetic call (printed 6)
run_sash 'fn g -> int { return $(( ${1:-0} * 2 )); }
fn f -> int { return $(( (g $1) )); }
echo $(( (f 3) ))'
[[ $rc != 0 && -z $out && $err == *'[SB4030] positional `$1` in arithmetic'* ]]; chk posar.6
# posar.7 an int-array index (printed 20)
run_sash 'int array a=(10 20 30)
fn f { echo $(( a[$1] )); }
f 1'
[[ $rc != 0 && -z $out && $err == *'[SB4030] positional `$1` in arithmetic'* ]]; chk posar.7
# posar.8 a string-context index on an indexed array: the advice calls the
#       argument the string it is. It once offered to declare `int 1=…`.
run_sash 'array a=(10 20 30)
fn f { echo "${a[$1]}"; }
f 1'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'`$1` is an argument (always a string), and an int-indexed array is indexed by number (DD#80)'* \
   && $err == *'Declare `map a` for string keys'* && $err != *'int 1='* ]]; chk posar.8
# posar.9 `${1:-0}` converts an integer argument and defaults anything else
run_sash 'fn f { echo $(( ${1:-0} + 1 )); }
f 7
f abc'
[[ $rc = 0 && $out = $'8\n1' && -z $err ]]; chk posar.9
# posar.10 `${1:?M}` converts an integer argument and aborts with M otherwise
run_sash 'fn f { echo $(( ${1:?not a number} + 1 )); }
f 7
f abc'
[[ $rc != 0 && $out = 8 && -z $err && $rerr == *": not a number"* ]]; chk posar.10
# posar.11 the string intrinsics still read `$1` as the text it is
run_sash 'fn f { echo $(strlen $1) $(( (strlen $1) )); }
f abcd'
[[ $rc = 0 && $out = "4 4" && -z $err ]]; chk posar.11

# ── DD#77 D4 / arith-disposition-hex-octal-default: the `:-` default in
# arithmetic must be a DD#72 INTEGER LITERAL (decimal or `0x`/`0o`/`0b`).
# A non-literal (interpolation, `base#digits`, leading-zero octal) still rejects
# at compile time (SB4030, mode-independent) — it would silently atoi to 0. The
# literal is lowered as its integer value. ──
# d4.1 a non-numeric default rejects (was a silent 0)
run_sash 's=x; echo $(( ${s:-hello} + 0 ))'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk d4.1
# d4.2 a hex default is now ACCEPTED (was rejected) — compiles in every mode
run_sash 's=x; echo $(( ${s:-0xff} + 0 ))'
[[ $rc = 0 && -z $err ]]; chk d4.2
# d4.3 a decimal (incl. negative) literal default is accepted + lowered.
run_sash 's=x; echo $(( ${s:--7} + 0 ))'
[[ $rc = 0 && $out = "-7" && -z $err ]]; chk d4.3
# d4.4 hex default lowers to its value (255).
run_sash 's=x; echo $(( ${s:-0xff} + 0 ))'
[[ $rc = 0 && $out = "255" && -z $err ]]; chk d4.4
# d4.5 octal default lowers to its value (0o17 = 15).
run_sash 's=x; echo $(( ${s:-0o17} + 0 ))'
[[ $rc = 0 && $out = "15" && -z $err ]]; chk d4.5
# d4.6 binary default lowers to its value (0b101 = 5).
run_sash 's=x; echo $(( ${s:-0b101} + 0 ))'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk d4.6
# d4.7 leading-zero octal (`010`) and `base#digits` are NOT DD#72 literals → reject
run_sash 's=x; echo $(( ${s:-010} + 0 ))'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk d4.7
run_sash 's=x; echo $(( ${s:-16#ff} + 0 ))'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk d4.7b

# ── d4.8-d4.13: the check must reach a default nested in a SUBSCRIPT index ──
# `check_arith_default_literals` walked the arith tree with a private copy of
# `walk_arith_expansions` whose `_ => {}` dropped `Subscript` and
# `SubscriptAssign`. So `${n:-abc}` was checked as a plain operand (d4.1) but
# NOT as a subscript index — `abc` reached int lowering, which is an ICE
# natively ("non-integer literal `abc` reached int lowering; type_check
# (SB4030) should have rejected it") and `sash_atoi("abc")` in the C backend:
# the two backends disagreed, silently, on a program neither should accept.
# The fix deletes the copy and calls the canonical `ir::walk_arith_expansion_roots`,
# which is total and already handled both variants. Front-end — all modes.

# d4.8 subscript index, read position — was an ICE
run_sash 'int n=1
int array a=(1 2 3)
y=$(( a[${n:-abc}] + 1 ))
echo "$y"'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err != *panicked* ]]; chk d4.8
# d4.9 the same index inside an `(( … ))` CONDITION (StmtKind::ArithTest)
run_sash 'int n=1
int array a=(1 2 3)
if (( a[${n:-abc}] > 2 )); then echo y; fi'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err != *panicked* ]]; chk d4.9
# d4.10 SubscriptAssign — index and value are both arith subtrees
run_sash 'int n=1
int array a=(1 2 3)
(( a[${n:-abc}] = 5 ))
echo "${a[0]}"'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err != *panicked* ]]; chk d4.10
# d4.11 a LEGAL literal default in the same position still compiles and runs
run_sash 'int n=1
int array a=(7 8 9)
y=$(( a[${n:-0}] + 1 ))
echo "$y"'
[[ $rc = 0 && $out = "9" && -z $err ]]; chk d4.11
# d4.12 one diagnostic per offending default, not one per walker that sees it
run_sash 'int n=1
int array a=(1 2 3)
y=$(( a[${n:-abc}] + ${n:-xyz} ))
echo "$y"'
[[ $rc != 0 && $(printf '%s' "$err" | grep -c SB4030) = 2 ]]; chk d4.12
# d4.13 the plain-operand case d4.1 covers, but with an int array in scope —
# pins that deleting the private walker did not narrow the original coverage
run_sash 'int n=1
int array a=(1 2 3)
y=$(( a[0] + ${n:-abc} ))
echo "$y"'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk d4.13

# d4.14-d4.15 — the quoting model for an arith default is DD#65's, not bash's.
# `parse_disposition_literal` strips a fully single-quoted operand and leaves
# every other byte literal, so `'7'` reaches the arith checker as `7` and
# `"7"` reaches it as the three bytes `"7"` — the opposite of bash on both.
# DD#65 accepts that divergence explicitly. These pin it, because the arith
# default checker was simplified on the strength of it: there is no
# `DoubleQuoted` operand to inspect, by construction.
run_sash "s=5; echo \$(( \${s:-'7'} ))"
[[ $rc = 0 && $out = "5" && -z $err ]]; chk d4.14
run_sash 's=5; echo $(( ${s:-"7"} ))'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk d4.15



# --- DD#31 rule 4: parentheses do not give a mutation a result ---
# A write at the top of a `(( … ))` statement, parenthesised or not, is an
# assignment statement: it applies, and its status is 0. Used as an operand --
# of an operator, a call, a subscript or another write -- it supplies no value,
# which is SB4020 "cannot supply a value". In an `if`/`while` condition it is
# SB5007, a condition being a pure test. Bug #3 was `(( (a=2) ))` silently
# dropping its store. Its first fix hoisted operand writes in front of the
# test; journal 729 replaced the hoist with this rule.

# 31.25 a paren-wrapped assignment applies (statement (( )))
run_sash 'int a=0; (( (a=2) )); echo $a'
[[ $rc = 0 && $out = "2" && -z $err ]]; chk 31.25

# 31.28 a comma element that is a paren-wrapped assignment applies
run_sash 'int a=0; int b=0; (( a=2, (b=3) )); echo "$a-$b"'
[[ $rc = 0 && $out = "2-3" && -z $err ]]; chk 31.28

# 31.29 a paren-wrapped assignment in an `if (( … ))` CONDITION is rejected --
# a condition is a pure test (DD#31), like `if (( x=5 ))` / `if (( x++ ))`.
# The store belongs in a `(( … ))` statement (31.25, 31.28 above).
run_sash 'int a=0; if (( (a=2) )); then echo yes; fi'
[[ $rc != 0 && -z $out && $err == *SB5007* ]]; chk 31.29

# 31.30 a paren-wrapped compound assignment applies
run_sash 'int a=1; (( (a+=5) )); echo $a'
[[ $rc = 0 && $out = "6" && -z $err ]]; chk 31.30

# 31.32 an embedded assignment in a `while (( … ))` CONDITION is rejected
# (pure-test rule); mutate in the loop body or use the DD#31 comma form.
run_sash 'int i=0; while (( (i=i+1) <= 3 )); do echo $i; done'
[[ $rc != 0 && -z $out && $err == *SB5007* ]]; chk 31.32

# 31.33 doubly-parenthesized assignment applies
run_sash 'int a=0; (( ((a=7)) )); echo $a'
[[ $rc = 0 && $out = "7" && -z $err ]]; chk 31.33

# 31.34 an assignment inside a `$(( … ))` VALUE can't take effect → SB4020
# (was silent: x=3 but a stayed 0).
run_sash 'int a=0; int x=$(( (a=2) + 1 )); echo "$x $a"'
[[ $rc != 0 && -z $out && $err == *SB4020* ]]; chk 31.34

# 31.35 an unparenthesised `x++` operand supplies no value either → SB4020
run_sash 'int a=0; (( 1 + a++ ))'
[[ $rc != 0 && -z $out && $err == *SB4020*"mutation of a cannot supply a value"* ]]; chk 31.35

# 31.36 nor does a write in a `?:` arm → SB4020
run_sash 'int a=1; int b=0; (( a ? (b=2) : 0 ))'
[[ $rc != 0 && -z $out && $err == *SB4020*"mutation of b cannot supply a value"* ]]; chk 31.36

# 31.178-185 a write used as an operand is SB4020, in one sentence wherever it
# stands. Each was once something else: 31.178-181 compiled through the hoist,
# 31.182-183 were ICEs (the write reached the value lowering), 31.184 named a
# `$(( … ))` its author never wrote, and 31.185 advised "use (( )) statement
# instead" from inside one (bug-sb4020-advice-for-nested-mutation).
run_sash 'int a=0; (( 1 + (a=2) )); echo $a'
[[ $rc != 0 && -z $out && $err == *SB4020*"mutation of a cannot supply a value — perform it as its own"*"statement"* && $err != *" first"* ]]; chk 31.178
run_sash 'int a=1; (( 10 + (a+=5) )); echo $a'
[[ $rc != 0 && -z $out && $err == *SB4020*"mutation of a cannot supply a value"* ]]; chk 31.179
run_sash 'int a=0; (( !(a=1) )); echo $a'
[[ $rc != 0 && -z $out && $err == *SB4020*"mutation of a cannot supply a value"* ]]; chk 31.180
run_sash 'int a=1; int b=0; (( (b=2) ? a : 0 )); echo $b'
[[ $rc != 0 && -z $out && $err == *SB4020*"mutation of b cannot supply a value"* ]]; chk 31.181
run_sash 'fn f(x) -> int { return $(( x + 1 )) }
int a=0; (( (f (a+=1)) )); echo $a'
[[ $rc != 0 && -z $out && $err == *SB4020*"mutation of a cannot supply a value"* ]]; chk 31.182
run_sash 'int array v=(1 2 3); int i=0; (( v[(i=1)] )); echo $i'
[[ $rc != 0 && -z $out && $err == *SB4020*"mutation of i cannot supply a value"* ]]; chk 31.183
run_sash 'int array v=(1 2 3); int i=0; (( v[i++] = 9 )); echo $i'
[[ $rc != 0 && -z $out && $err == *SB4020*"mutation of i cannot supply a value"* ]]; chk 31.184
run_sash 'int a=0; int b=0; (( b = (a += 2) )); echo "$a $b"'
[[ $rc != 0 && -z $out && $err == *SB4020*"mutation of a cannot supply a value"* ]]; chk 31.185

# 31.186-190 a parenthesised write is the bare write: status 0, legal for `++`
# and for a cell, legal in a `for` loop's init and step, and refused in the
# background with the bare write's SB4024. Before, `(( (a=0) ))` was a test of
# the value (status 1), and `(( (a=1) )) &` compiled and lost its write in the
# child.
run_sash 'int a=1; (( (a=0) )); echo "$a"'
[[ $rc = 0 && $out = "0" && -z $err && -z $rerr ]]; chk 31.186
run_sash 'int a=1; (( (a++) )); echo $a'
[[ $rc = 0 && $out = "2" && -z $err ]]; chk 31.187
run_sash 'int array v=(1 2 3); (( (v[0]+=1) )); echo ${v[0]}'
[[ $rc = 0 && $out = "2" && -z $err ]]; chk 31.188
run_sash 'int i=0; for (( (i=0); i<3; (i++) )) { echo $i }'
[[ $rc = 0 && $out = $'0\n1\n2' && -z $err ]]; chk 31.189
run_sash 'int a=0; (( (a=1) )) &
- wait; echo $a'
[[ $rc != 0 && -z $out && $err == *SB4024*"a variable assignment"*"background job"* ]]; chk 31.190

# 31.191-194 conditions and comparisons see through parentheses too: a
# condition comma's parenthesised write is DD#31's non-final mutation (31.191);
# an operand write in a condition is one SB5007, not SB5007 and SB4020
# (31.192); and a parenthesised comparison standing as a statement is the bare
# one's SB5007 (31.193-194). All four used to differ from the bare spelling.
run_sash 'int a=0; if (( (a++), a > 0 )) { echo "y $a" }'
[[ $rc = 0 && $out = "y 1" && -z $err ]]; chk 31.191
run_sash 'int a=0; while (( (a++) < 3 )) { echo $a }'
[[ $rc != 0 && -z $out && $err == *SB5007*"mutation of a not allowed"* && $err != *SB4020* ]]; chk 31.192
run_sash 'int a=1; (( (a > 0) )); echo $a'
[[ $rc != 0 && -z $out && $err == *SB5007*"as bare statement has no effect"* ]]; chk 31.193
run_sash 'int a=0; (( (a=1), a > 0 )); echo $a'
[[ $rc != 0 && -z $out && $err == *SB5007*"comparison a > 0 as bare statement"* ]]; chk 31.194

# 31.195 a parenthesised assignment is still an assignment, so a write in its
# value is an operand: `(( (b = (a += 2)) ))` gets 31.185's SB4020 from the
# parser. Journal 728's compiler did not look inside the parentheses; it
# accepted the program and printed `2 2`.
run_sash 'int a=0; int b=0; (( (b = (a += 2)) )); echo "$a $b"'
[[ $rc != 0 && -z $out && $err == *SB4020*"mutation of a cannot supply a value — perform it as its own"* ]]; chk 31.195

# ── DD#94: newlines / `;` / comments inside `(( ))` ──
# Package A (DG 2026-09-07): a standalone `(( ))` is a sequence block — newline
# and `;` sequence exactly like `,` (value = last). A newline is a separator
# only after a COMPLETE sub-expression; with an operator pending it stays a
# continuation. Whitespace-preceded `#…EOL` is a comment. Deliberate divergence
# from bash, which rejects all three.
# 94.1 newline sequences like a comma
run_sash 'int a; int b
(( a = 1
   b = 2 ))
echo "$a$b"'
[[ $rc = 0 && $out = "12" && -z $err ]]; chk 94.1
# 94.2 …and a later line may use a name bound on an earlier one
run_sash 'int a; int b; int c
(( a = 2
   b = a * 3
   c = b + 1 ))
echo "$a $b $c"'
[[ $rc = 0 && $out = "2 6 7" && -z $err ]]; chk 94.2
# 94.3 the continuation rule is preserved: a pending binary operator means the
# newline continues the expression rather than separating (this is 3, not 1).
run_sash 'x=$(( 1 +
2 ))
echo $x'
[[ $rc = 0 && $out = "3" && -z $err ]]; chk 94.3
# 94.4 `;` sequences too, equal to `,`
run_sash 'int a; int b
(( a = 1; b = 2 ))
echo "$a$b"'
[[ $rc = 0 && $out = "12" && -z $err ]]; chk 94.4
# 94.5 mixed separators in one block
run_sash 'int a; int b; int c
(( a = 1, b = 2; c = 3 ))
echo "$a$b$c"'
[[ $rc = 0 && $out = "123" && -z $err ]]; chk 94.5
# 94.6 leading/trailing separators are harmless
run_sash 'int a
((
   a = 5
))
echo $a'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk 94.6
# 94.7 an end-of-line comment inside a spanned `(( ))`
run_sash 'int a; int b
(( a = 1   # first
   b = a + 1  # second
))
echo "$a$b"'
[[ $rc = 0 && $out = "12" && -z $err ]]; chk 94.7
# 94.8 …and inside a `$(( ))` value
run_sash 'x=$(( 1 + 2   # sum
))
echo $x'
[[ $rc = 0 && $out = "3" && -z $err ]]; chk 94.8
# 94.9 a `#` immediately after an alnum is STILL the DD#72 base-literal reject —
# `16#ff` must stay a loud error, never a silently truncated 16.
run_sash 'echo $(( 16#ff ))'
[[ $rc != 0 && -z $out && $err == *SB4035* ]]; chk 94.9
# 94.10 the C-style for-header is unaffected: `;` still delimits its three
# slots, and `,` sequences within a slot.
run_sash 'for (( i = 0, j = 10; i < 3; i++ )); do echo $i$j; done'
[[ $rc = 0 && $out = "010
110
210" && -z $err ]]; chk 94.10

# ── 31.40–31.52 malformed arithmetic is an error, never a silent value ──
#
# Two defects, one family. The Pratt parser's operand position recovered
# silently to `0` (`parse_prefix_atom`), and the double-quoted-string path
# then threw away whatever diagnostic did survive
# (`emit_string_part` ... `.unwrap_or(ArithExpr::Literal(0))`). Together they
# made `"$(( 1 + ))"` print 1 and `"$(( 1 +* 2 ))"` print 0 — wrong answers
# from input bash rejects outright. The identical expression OUTSIDE quotes
# was already a hard error, so the two positions disagreed.

# 31.40 a dangling binary operator → SB4020, not the LHS
run_sash 'int x=$(( 1 + )); echo "$x"'
[[ $rc != 0 && -z $out && $err == *SB4020* ]]; chk 31.40

# 31.41 ... and identically inside a double-quoted string (used to print 1)
run_sash 'echo "$(( 1 + ))"'
[[ $rc != 0 && -z $out && $err == *SB4020* ]]; chk 31.41

# 31.42 an operator where an operand is owed → SB4020 (used to print 0)
run_sash 'echo "$(( 1 +* 2 ))"'
[[ $rc != 0 && -z $out && $err == *SB4020* ]]; chk 31.42

# 31.43 the diagnostic names the offending token rather than being generic
run_sash 'echo "$(( 1 +* 2 ))"'
[[ $rc != 0 && $err == *"operand"* ]]; chk 31.43

# 31.44 a garbage operand in a string → SB4035, the same code as unquoted
run_sash 'echo "$(( @@@ ))"'
[[ $rc != 0 && -z $out && $err == *SB4035* ]]; chk 31.44

# 31.45 quoted and unquoted positions agree on the diagnostic code
run_sash 'int x=$(( @@@ )); echo "$x"'
[[ $rc != 0 && -z $out && $err == *SB4035* ]]; chk 31.45

# 31.46 `$( )` inside `$(( ))` is rejected in a string too. Bash evaluates a
# nested command substitution here; sash rejects it in every other position,
# and this one used to be a silent 0 instead of joining them. The `$` that
# opens it starts no variable (DD#72); the message names the nested
# substitution and the routes that do get a command's value into arithmetic.
run_sash 'echo "$(( $(getpid) > 0 ))"'
[[ $rc != 0 && -z $out && $err == *SB4035* && $err == *'is not an arithmetic operand'* ]]; chk 31.46
# 31.47 a malformed arith inside a `${var:-WORD}` default no longer reaches the
# arithmetic parser at all: the default is a literal, so SB4070 fires first.
# The direct spelling still covers SB4020.
run_sash 'x=abc; echo "${x:-$(( 1 + ))}"'
[[ $rc != 0 && -z $out && $err == *SB4070* ]]; chk 31.47

# 31.48 ... and inside a `${var:s/RE/SUB/}` replacement word
run_sash 'x=abcd; echo "${x:s/b/$(( 1 + ))/}"'
[[ $rc != 0 && -z $out && $err == *SB4020* ]]; chk 31.48

# ── the gate the above must not break: valid arithmetic still compiles ──

# 31.49 a well-formed expansion in a string is unaffected
run_sash 'echo "$(( 1 + 2 ))"'
[[ $rc = 0 && $out = "3" && -z $err ]]; chk 31.49

# 31.50 an empty `$(( ))` is 0, as in bash — the empty-expression early return
# is what lets an EOF in *operand* position be an error
run_sash 'echo "$(( ))"'
[[ $rc = 0 && $out = "0" && -z $err ]]; chk 31.50

# 31.51 `for (( ;; ))` splits into three *empty* slots, so each one takes the
# empty-expression early return above — it must stay a legitimately empty
# expression, not an owed operand. (A slot that is non-empty but all
# separators is a different arm; cov.362 covers that one.)
run_sash 'for (( ;; )); do echo hi; break; done'
[[ $rc = 0 && $out = "hi" && -z $err ]]; chk 31.51

# 31.52 the other empty C-style `for` segments keep working
run_sash 'int i=0; for (( ; i<2; i++ )); do echo "$i"; done'
[[ $rc = 0 && $out = "0
1" && -z $err ]]; chk 31.52

# ── DD#31 comma condition: all four condition contexts ─────────
# "The comma in `(( ))` is syntactic sugar that splits one `(( ))` into
# multiple statements. Each non-final expression must be a mutation. In
# condition position the final expression must be a comparison."
#
# The C-style `for` header's test slot is a condition position like any
# other. It used to be the one of four that refused the form, because
# `lower_c_style_for` called `lower_arith_test_structured` directly and so
# skipped the `Comma` → `Group` decomposition — the mutation stayed embedded
# in one `ArithTest` and `check_arith_test_placement` (since removed, journal
# 729) rejected it (SB4020).
# Bash compiles all four. Pin the whole matrix, not just the one that broke.

# 31.53 `while` — the spelling DD#31 gives as its example
run_sash 'int k=0; while (( k++, k<3 )); do echo "$k"; done'
[[ $rc = 0 && $out = "1
2" && -z $err ]]; chk 31.53

# 31.54 `if`
run_sash 'int k=0; if (( k++, k<3 )); then echo "$k"; fi'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk 31.54

# 31.55 `until`
run_sash 'int k=0; until (( k++, k>2 )); do echo "$k"; done'
[[ $rc = 0 && $out = "1
2" && -z $err ]]; chk 31.55

# 31.56 the C-style `for` header test slot — the divergence
run_sash 'int k=0; for (( ; k++, k<3; )); do echo "$k"; done'
[[ $rc = 0 && $out = "1
2" && -z $err ]]; chk 31.56

# 31.57 the mutation must not be final — a comma condition ending in one is
# still SB5007, now via the same shared check `while` has always used
run_sash 'int k=0; for (( ; k<3, k++; )); do echo "$k"; done'
[[ $rc != 0 && $err == *SB5007*'mutation of k not allowed in condition'* ]]; chk 31.57

# 31.58 a comma condition with no mutation anywhere is still SB5007 — this is
# the half of the DD#31 comma rule that no other path enforces
run_sash 'int k=0; for (( ; k<3, k>0; k++ )); do echo "$k"; done'
[[ $rc != 0 && $err == *"must be a mutation"* ]]; chk 31.58

# ── DD#31 comma parts, in every position (journal 751) ────────────
# A non-final part runs only for its effect, so it must be a mutation wherever
# the comma stands: a statement, a background job or a condition. Before
# journal 751 the check saw only a comma left whole in a condition, so each of
# 31.197-206 compiled and dropped or misread its part, and 31.207 drew the
# bare-statement advice inside an `if`. A statement comma's final part is a
# statement too (31.208-209): an unused value there is the bare one's SB5007.
run_sash 'int a=0
(( a<3, a>1 ))
echo "a=$a"'
[[ $rc != 0 && -z $out && $err == *SB5007*'non-final comma expression a < 3 must be a mutation'* ]]; chk 31.197
run_sash 'int a=0
(( a<3, a>1 )) &
- wait
echo "a=$a"'
[[ $rc != 0 && -z $out && $err == *SB5007*'non-final comma expression a < 3 must be a mutation'* ]]; chk 31.198
run_sash 'int a=0
(( a, a ))
echo "a=$a"'
[[ $rc != 0 && -z $out && $err == *SB5007*'non-final comma expression a must be a mutation'* ]]; chk 31.199
run_sash 'int a=0
(( a>1, a<3 ))
echo "a=$a"'
[[ $rc != 0 && -z $out && $err == *SB5007*'non-final comma expression a > 1 must be a mutation'* ]]; chk 31.200
run_sash 'int a=0
(( a, a++ ))
echo "a=$a"'
[[ $rc != 0 && -z $out && $err == *SB5007*'non-final comma expression a must be a mutation'* ]]; chk 31.201
run_sash 'int a=0
(( a + 1, a++ ))
echo "a=$a"'
[[ $rc != 0 && -z $out && $err == *SB5007*'non-final comma expression a + 1 must be a mutation'* ]]; chk 31.202
run_sash 'int a=0
if (( a, a++, a<3 )) { echo y }
echo "a=$a"'
[[ $rc != 0 && -z $out && $err == *SB5007*'non-final comma expression a must be a mutation'* ]]; chk 31.203
run_sash 'int a=0
if (( a + 1, a++, a<3 )) { echo y }
echo "a=$a"'
[[ $rc != 0 && -z $out && $err == *SB5007*'non-final comma expression a + 1 must be a mutation'* ]]; chk 31.204
run_sash 'int a=0
while (( a, a++, a<3 )) { echo "w$a" }
echo "a=$a"'
[[ $rc != 0 && -z $out && $err == *SB5007*'non-final comma expression a must be a mutation'* ]]; chk 31.205
run_sash 'int a=0
if (( a++, a, a<3 )) { echo y }
echo "a=$a"'
[[ $rc != 0 && -z $out && $err == *SB5007*'non-final comma expression a must be a mutation'* ]]; chk 31.206
run_sash 'int a=0
if (( a<3, a++, a<3 )) { echo y }
echo "a=$a"'
[[ $rc != 0 && -z $out && $err == *SB5007*'non-final comma expression a < 3 must be a mutation'* \
   && $err != *'bare statement'* ]]; chk 31.207
run_sash 'int a=0
(( a++, a ))
echo "a=$a"'
[[ $rc != 0 && -z $out && $err == *SB5007*'value a as bare statement has no effect — write a variable (`(( n += 1 ))`) or compare it in a condition (`if (( n != 0 ))`)'* ]]; chk 31.208
run_sash 'int a=1; (( (a+=2), 1 )); echo $a'
[[ $rc != 0 && -z $out && $err == *SB5007*'value 1 as bare statement has no effect'* ]]; chk 31.209

# ── DD#31 rule 6: an arithmetic condition is a truth value (journal 751) ──
# A comparison, or `&&`, `||` and `!` over comparisons; a ternary's selector
# and branches and a comma's final part likewise. Bash reads `(( n ))` as
# `n != 0`; sash asks for the comparison and spells a constant condition `:`
# or `! :`. Each position that takes a condition is checked (31.210-220), with
# the advice for each spelling. All of these compiled before.
run_sash 'int n=1; if (( n )) { echo y }'
[[ $rc != 0 && -z $out && $err == *SB5007*'an arithmetic condition must be a comparison'*'compare an integer explicitly: `(( n != 0 ))`, not `(( n ))`'* ]]; chk 31.210
run_sash 'int n=0; if /bin/false { echo wrong } elif (( !n )) { echo y }'
[[ $rc != 0 && -z $out && $err == *SB5007*'`(( n == 0 ))`, not `(( !n ))`'* ]]; chk 31.211
run_sash 'int n=0; while (( 1 )) { (( n += 1 )); if (( n > 2 )) { break } }; echo $n'
[[ $rc != 0 && -z $out && $err == *SB5007*'a condition that is always true is `:`'* ]]; chk 31.212
run_sash 'int n=0; until (( 0 )) { (( n += 1 )); if (( n > 2 )) { break } }; echo $n'
[[ $rc != 0 && -z $out && $err == *SB5007*'a condition that is never true is `! :`'* ]]; chk 31.213
run_sash 'for (( i=0; i; i++ )) { echo $i }'
[[ $rc != 0 && -z $out && $err == *SB5007*'not `(( n ))`'* ]]; chk 31.214
run_sash 'int n=1; (( n )) && echo y'
[[ $rc != 0 && -z $out && $err == *SB5007*'not `(( n ))`'* ]]; chk 31.215
run_sash 'int n=1; if ! (( n )) { echo y } else { echo z }'
[[ $rc != 0 && -z $out && $err == *SB5007*'not `(( n ))`'* ]]; chk 31.216
run_sash 'fn f { int n=1; return (( n )) }
if f { echo y }'
[[ $rc != 0 && -z $out && $err == *SB5007*'not `(( n ))`'* ]]; chk 31.217
run_sash 'int n=1 a=1 b=1; if (( n ? a > 0 : b > 0 )) { echo y }'
[[ $rc != 0 && -z $out && $err == *SB5007*'not `(( n ))`'* ]]; chk 31.218
run_sash 'int n=1; if (( n > 0 ? n : 0 == 1 )) { echo y }'
[[ $rc != 0 && -z $out && $err == *SB5007*'not `(( n ))`'* ]]; chk 31.219
run_sash 'int a=0; if (( a += 1, a )) { echo y }'
[[ $rc != 0 && -z $out && $err == *SB5007*'not `(( n ))`'* ]]; chk 31.220
# 31.221 truth values compose: `&&`, `||`, `!` and a ternary over comparisons
run_sash 'int n=1 m=2; if (( n != 0 && !(m == 0) && (n > 0 ? m > 1 : m < 1) || n < 0 )) { echo y }'
[[ $rc = 0 && $out = y && -z $err ]]; chk 31.221
# 31.222 a `-` has nothing to discard on a write: it has no result and no
#        status (acm.13 pins the comma statement)
run_sash 'int n=0
- (( n += 1 ))
echo $n'
[[ $rc != 0 && -z $out && $(grep -cE 'error \[SB[0-9]{4}\]' <<< "$err") = 1 \
   && $err == *':2:1: error [SB4014] `-` has nothing to discard on an arithmetic statement'* ]]; chk 31.222
# 31.223 nor on a comparison, which only a condition may consume
run_sash 'int n=0
- (( n > 0 ))'
[[ $rc != 0 && -z $out && $(grep -cE 'error \[SB[0-9]{4}\]' <<< "$err") = 1 \
   && $err == *':2:1: error [SB4014] `-` has nothing to discard on an arithmetic statement'* ]]; chk 31.223
# 31.224 a bare test has no effect (DD31 rule 3); it compiled and tested `a`
#        before. 31.208 pins the same message on a comma's final part
run_sash 'int a=0
(( a ))
echo "a=$a"'
[[ $rc != 0 && -z $out && $err == *':2:1: error [SB5007] value a as bare statement has no effect'* ]]; chk 31.224
# 31.225 nor has a bare calculation
run_sash 'int a=0
(( a + 1 ))
echo "a=$a"'
[[ $rc != 0 && -z $out && $err == *':2:1: error [SB5007] value a + 1 as bare statement has no effect'* ]]; chk 31.225

# 31.59-31.63 pin the TEXT of the SB5007 briefs, not just the code. Found by
# coverage: `arith_brief`'s `==` / `!=` / `>=` operator arms were cold while
# `>` / `<` / `<=` beside them were hot — the existing SB5007 specs simply
# never spell those three.
# 31.59 a top-level mutation in a condition names its TARGET and claims no
# operator. MEASURED: this text comes from `validate_assignment_stmt`
# (validate.rs:1048), NOT from `arith_brief` — a mutation condition is
# decomposed before it could reach the latter. Said plainly because the obvious
# reading of the message is wrong, and a spec that names the wrong producer
# sends the next reader to the wrong file.
#
# It used to render `mutation x = ...` here, which was true only for this one
# spelling; see 31.90-31.94.
run_sash 'int x=0
if (( x = 5 )) { echo a }
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"mutation of x"* ]]; chk 31.59
# 31.60 `==` as a bare statement
run_sash 'int a=1
int b=2
(( a == b ))
echo $a $b'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"comparison a == b"* ]]; chk 31.60
# 31.61 `!=` as a bare statement
run_sash 'int a=1
int b=2
(( a != b ))
echo $a $b'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"comparison a != b"* ]]; chk 31.61
# 31.62 `>=` as a bare statement
run_sash 'int a=1
int b=2
(( a >= b ))
echo $a $b'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"comparison a >= b"* ]]; chk 31.62
# 31.63 a mutation diagnostic names its TARGET (DG, 2026-09-23). This spec has
# recorded three answers to the same program. It first read `mutation y ? ...`
# — the renderer knew six of nineteen operators and printed the rest as `?`.
# Made total, it read `mutation y + ...`: true, but it elided the parenthesised
# `x *= 2`, which is the entire thing being rejected. Naming the target ends
# both failure modes — there is no operator to get wrong and nothing to elide.
run_sash 'int x=1
int y=1
if (( y + (x *= 2) )) { echo a }
echo $x $y'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"mutation of x"* ]]; chk 31.63

# 31.64-31.68 DD#116: `tok_to_text` is a total renderer. It used to end in
# `_ => String::new()`, which deleted 35 of the 59 token kinds from the
# collected arithmetic text before the re-lexer ever saw them, so trailing
# garbage vanished and the expression compiled. bash reports a syntax error
# for every one of these.
# 31.64 a keyword after a complete expression, statement form
run_sash 'int x=1
(( x = 1 done ))
echo $x'
[[ $rc != 0 && -z $out && $err == *SB4020* ]]; chk 31.64
# 31.65 the same, expansion form
run_sash 'int x=$(( 1 esac ))
echo $x'
[[ $rc != 0 && -z $out && $err == *SB4020* ]]; chk 31.65
# 31.66 a redirect operator is not arithmetic either
run_sash 'int x=1
(( x = 1 <<< ))
echo $x'
[[ $rc != 0 && -z $out && $err == *SB4020* ]]; chk 31.66
# 31.67 an ANSI-C quote now reaches the re-lexer instead of vanishing. Its `$`
# opens no variable, so it is a stray byte (DD#72), not a generic "unexpected
# token after arithmetic expression".
run_sash "int x=1
(( x = 1 \$'a' ))
echo \$x"
[[ $rc != 0 && -z $out && $err == *SB4035* && $err == *'stray `$` in arithmetic'* ]]; chk 31.67
# 31.68 the regression shield for the one token that legitimately reaches the
# renderer as a separator: `for (( ;; ))` collects as `;;` and must stay a
# legitimately empty expression, not a parse error.
run_sash 'for (( ;; )); do echo hi; break; done'
[[ $rc == 0 && $out == hi ]]; chk 31.68

# ---------------------------------------------------------------------------
# 31.69-31.74 `arith_brief`'s mutation arms are LIVE, and these are what reach
# them. Twice they were measured "provably dead" — by panic instrumentation
# plus the full sweep plus fourteen hand-written probes — because every probe
# put the mutation either at top level (decomposed into statements before
# validation, so the message comes from `validate_assignment_stmt`) or inside
# parens (wrapped in `ArithExpr::Paren`, so it falls to the `_` arm).
#
# The shape that reaches them is a mutation as the unparenthesised RIGHT
# operand of a binary operator. Nobody writes it: bash binds `=` loosest and
# rejects `1 > x = 2` as an assignment to a non-variable, while sash's parser
# groups it as `1 > (x = 2)`. Every context still refuses the program, so the
# precedence difference is not observable — but these arms run.
#
# They reach it through the **non-final comma** site. These used to use a plain
# `if (( … ))`, which stopped working the moment the mutation-in-condition
# message began naming its target instead of quoting the expression — a third
# measurement of the same arms, and the same answer each time: live, but only
# from the one caller that still quotes. `arith_brief` now has exactly two
# callers and both ask about a **non**-mutation, so a mutation reaches it only
# as an operand of the thing being quoted.
# ---------------------------------------------------------------------------

# 31.69 reaches the `Assign` arm
run_sash 'int x=0
if (( 1 > x = 2, x > 0 )) { echo a }
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"non-final comma expression 1 > x = ..."* ]]; chk 31.69

# 31.70 reaches the `CompoundAssign` arm
run_sash 'int x=0
if (( 1 > x += 2, x > 0 )) { echo a }
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"non-final comma expression 1 > x += ..."* ]]; chk 31.70

# 31.71 a compound operator outside the old two-arm set. This read `x ?=`
# before the renderer was made total — `?=` is not a spelling sash has.
run_sash 'int x=1
if (( 1 > x *= 2, x > 0 )) { echo a }
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"non-final comma expression 1 > x *= ..."* ]]; chk 31.71

# 31.72 reaches the `PostIncDec` arm, `++` direction.
run_sash 'int x=0
if (( x++ > 0, x > 0 )) { echo a }
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"non-final comma expression x++ > 0"* ]]; chk 31.72

# 31.73 the $(( )) site once rendered BOTH kinds of mutation as `x = ...`, so a
# compound assignment was reported with an operator the author never wrote.
# It now names the target, so there is no operator to get wrong — and the
# second clause is the actual assertion: the `*=` must not reappear.
run_sash 'int x=1
echo $(( x *= 2 ))
echo $x'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *"mutation of x"* && $err != *"x *="* ]]; chk 31.73

# 31.74 ... and a shifted one, which had no dedicated arm anywhere
run_sash 'int x=1
echo $(( x <<= 1 ))
echo $x'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *"mutation of x"* && $err != *"x <<="* ]]; chk 31.74

# ── tok_to_text: no token is silently dropped from collected `(( ))` ──
# The raw collector re-renders every token it consumes. It once ended in
# `_ => String::new()`, which DELETED 35 of 59 token kinds: `(( x = 1 done ))`
# collapsed to `x = 1` and compiled clean, where bash reports a syntax error.
# Each of the following reaches one arm of that match; the shield is that the
# token survives into the re-lexed text and produces a hard error rather than
# vanishing. (Measured: these eleven are the arms the suite never reached.)

# 31.75 `{` survives collection
run_sash 'int x=1
(( x = 1 + { ))
echo $x'
[[ $rc != 0 && -z $out && $err == *SB4035* ]]; chk 31.75

# 31.76 `}` survives collection
run_sash 'int x=1
(( x = 1 } 2 ))
echo $x'
[[ $rc != 0 && -z $out && $err == *SB4035* ]]; chk 31.76

# 31.77 `[[` survives collection
run_sash 'int x=1
(( x = 1 [[ 2 ))
echo $x'
[[ $rc != 0 && -z $out && $err == *SB4035* ]]; chk 31.77

# 31.78 `]]` survives collection
run_sash 'int x=1
(( x = 1 ]] 2 ))
echo $x'
[[ $rc != 0 && -z $out && $err == *SB4035* ]]; chk 31.78

# 31.79 `>&` survives collection
run_sash 'int x=1
(( x = 1 >& 2 ))
echo $x'
[[ $rc != 0 && -z $out && $err == *SB4020* ]]; chk 31.79

# 31.80 `<&` survives collection
run_sash 'int x=1
(( x = 1 <& 2 ))
echo $x'
[[ $rc != 0 && -z $out && $err == *SB4020* ]]; chk 31.80

# 31.81 `<>` survives collection
run_sash 'int x=1
(( x = 1 <> 2 ))
echo $x'
[[ $rc != 0 && -z $out && $err == *SB4020* ]]; chk 31.81

# 31.82 `&>` survives collection
run_sash 'int x=1
(( x = 1 &> 2 ))
echo $x'
[[ $rc != 0 && -z $out && $err == *SB4020* ]]; chk 31.82

# 31.83 a single-quoted operand survives collection
run_sash 'int x=1
(( x = '\''abc'\'' + 1 ))
echo $x'
[[ $rc != 0 && -z $out && $err == *SB4035* ]]; chk 31.83

# 31.84 a double-quoted operand survives collection. It is rendered as the
# placeholder `"..."`, which is lossy but always invalid, so the reject is
# guaranteed and SB4035 still names the real `"` the user typed.
run_sash 'int x=1
(( x = "abc" + 1 ))
echo $x'
[[ $rc != 0 && -z $out && $err == *SB4035* ]]; chk 31.84

# 31.85 `$(` survives collection, and is named as a nested substitution rather
# than a generic "unexpected token after arithmetic expression".
run_sash 'int x=1
(( x = $(echo 2) + 1 ))
echo $x'
[[ $rc != 0 && -z $out && $err == *SB4035* && $err == *'is not an arithmetic operand'* ]]; chk 31.85

# ── arith diagnostics name the source text, never a Rust variant ──
# SB4020 used to format the token with `{:?}`, so `>&` reported
# `found Amp` — an internal enum name for a character the user typed as `&`.
# `atok_to_text` is the single spelling list; the `!= *Amp*` half is the real
# shield, since a regression to `{:?}` would still contain "found".

# 31.86 the operand complaint shows `&`, not `Amp`
run_sash 'int x=1
(( x = 1 >& 2 ))
echo $x'
[[ $rc != 0 && $err == *SB4020* && $err == *'found `&`'* && $err != *Amp* ]]; chk 31.86

# 31.87 the expect() complaint shows `:`, not `Colon`
run_sash 'int x
x=$(( 1 ? 2 ))
echo $x'
[[ $rc != 0 && $err == *SB4020* && $err == *'expected `:`'* && $err != *Colon* ]]; chk 31.87

# 31.88 a keyword used as an identifier still takes its spelling from
# `keyword_to_str`, not from the variant's Debug name (`In`) -- the parse
# succeeds and DD#125 rejects it afterwards, so the diagnostic naming the
# loop variable is what proves which spelling the parser produced
run_sash 'for in in a b
do
  echo $in
done'
[[ $rc != 0 && -z $out && $err == *SB5092* && $err == *'`in`'* ]]; chk 31.88

# 31.89 control: parens are intercepted by step_arith_collect before
# tok_to_text (whose paren arms are unreachable, DD#116), so grouping and
# nesting must still evaluate normally
run_sash 'int x=$(( (1 + 2) * 3 ))
echo $x'
[[ $rc = 0 && $out = "9" && -z $err ]]; chk 31.89


# ── DD#94: the closing delimiter must not share a commented line ──
# "a comment runs to end of line, so a `))` on a commented line is part of the
# comment. `(( a = 1 # x ))` is therefore *unterminated*" (DD#94). The prose in
# journal 391 originally wrote these examples inline and claimed they ran;
# DG corrected it. These pin the rule so the next reader cannot repeat it.

# 94.11 DD#94's own worked example: inline `))` after a comment is unterminated
run_sash 'int a=0
(( a = 1 # x ))
echo $a'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *"part of the comment"* ]]; chk 94.11

# 94.12 …and in an `$(( ))` rvalue. DD#94 records that `$((5 # 3))` used to
# print 5 — a silent truncation of the delimiter, the exact DD#72 failure.
run_sash 'echo $(( 5 # 3 ))'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *"part of the comment"* ]]; chk 94.12

# 94.13 control: with `))` on its own line the same comment is fine
run_sash 'int a=0
(( a = 1 # x
))
echo $a'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk 94.13


# ── 31.90-31.94: the decomposed SB5007 names the TARGET, not a spelling ──
# `lower_arith_mutation_structured` collapses all four mutation spellings into
# `Assignment { op: Set, value: BinOp }` on purpose, so by the time
# `validate_assignment_stmt` builds this message the operator is gone. It used
# to call `assign_brief` regardless and quote `x = ...` for every one of them —
# an assignment the author never wrote for `x++`, and for `a[0] -= 2` it named
# the whole array. Reconstructing the operator from the BinOp is not possible
# either: `(( x = x - 2 ))` decomposes identically to `(( x -= 2 ))`.
# So it names the target and claims no operator. Each spelling gets a spec
# because each is a separate way in.

# 31.90 compound assignment: no `=` claimed
run_sash 'int x=4
if (( x -= 2 )); then echo y; fi
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"mutation of x"* ]]; chk 31.90

# 31.91 post-increment is not an assignment at all
run_sash 'int x=4
if (( x++ )); then echo y; fi
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"mutation of x"* ]]; chk 31.91

# 31.92 …and the decrement half
run_sash 'int x=4
if (( x-- )); then echo y; fi
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"mutation of x"* ]]; chk 31.92

# 31.93 a cell mutation names the CELL. This reported `mutation a = ...` —
# the whole array — which reads as a different program than the one written.
# The index is elided as `a[…]`, matching how every other diagnostic names a
# cell (bare_string_cell_error, scalar_subscript_diag, SB5006).
run_sash 'array a=(4 5)
if (( a[0] -= 2 )); then echo y; fi
echo ${a[0]}'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"mutation of a[…]"* ]]; chk 31.93

# 31.94 `while` reaches the same site as `if`
run_sash 'int x=4
while (( x /= 2 )); do echo y; done
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"mutation of x"* ]]; chk 31.94

# ── 31.95-31.104: arith_op_str renders every operator the author wrote ──
# A mutation nested under a binary operator keeps its shape, so `arith_brief`
# answers instead of the decomposed site and the operator survives into the
# message. `arith_op_str` is total over `IrArithOp` precisely so none of these
# can come back as `?` (31.63 records the regression that motivated it), but
# ten of the nineteen arms had never been rendered by any test. One spec per
# arm, because one spec per arm is what proves the arm.
#
# The non-final comma part is the shape that reaches it for EVERY operator.
# The bare-statement site reaches only the comparison-classified ones — a
# plain `(( 1 - x = 2 ))` is a legitimate hoisted store and compiles — so
# using it here would have silently covered four arms out of ten.

# 31.95 `-`
run_sash 'int x=4
if (( 1 - x = 2, x > 0 )); then echo y; fi
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"non-final comma expression 1 - x = ..."* ]]; chk 31.95

# 31.96 `/`
run_sash 'int x=4
if (( 1 / x = 2, x > 0 )); then echo y; fi
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"non-final comma expression 1 / x = ..."* ]]; chk 31.96

# 31.97 `%`
run_sash 'int x=4
if (( 1 % x = 2, x > 0 )); then echo y; fi
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"non-final comma expression 1 % x = ..."* ]]; chk 31.97

# 31.98 `**`
run_sash 'int x=4
if (( 1 ** x = 2, x > 0 )); then echo y; fi
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"non-final comma expression 1 ** x = ..."* ]]; chk 31.98

# 31.99 `&&`
run_sash 'int x=4
if (( 1 && x = 2, x > 0 )); then echo y; fi
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"non-final comma expression 1 && x = ..."* ]]; chk 31.99

# 31.100 `||`
run_sash 'int x=4
if (( 1 || x = 2, x > 0 )); then echo y; fi
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"non-final comma expression 1 || x = ..."* ]]; chk 31.100

# 31.101 `>>`
run_sash 'int x=4
if (( 1 >> x = 2, x > 0 )); then echo y; fi
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"non-final comma expression 1 >> x = ..."* ]]; chk 31.101

# 31.102 `&`
run_sash 'int x=4
if (( 1 & x = 2, x > 0 )); then echo y; fi
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"non-final comma expression 1 & x = ..."* ]]; chk 31.102

# 31.103 `|`
run_sash 'int x=4
if (( 1 | x = 2, x > 0 )); then echo y; fi
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"non-final comma expression 1 | x = ..."* ]]; chk 31.103

# 31.104 `^`
run_sash 'int x=4
if (( 1 ^ x = 2, x > 0 )); then echo y; fi
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"non-final comma expression 1 ^ x = ..."* ]]; chk 31.104

# ── 31.105-31.106: the other two mutation-brief sites ──
# There were three renderers and they did not agree. Both of these used to
# quote the expression; both now name the target, which is what made the
# disagreement unrepresentable rather than merely fixed.

# 31.105 the $(( )) site, inc/dec spelling. 31.73 and 31.74 do the compound
# spellings; all three now produce the same sentence, which is the point.
run_sash 'int x=4
echo $(( x++ ))'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *"mutation of x"* ]]; chk 31.105

# 31.106 the nested-mutation site, PARENTHESISED. This said `mutation ...` —
# the renderer it used had no `CompoundAssign` arm and fell through to the
# elision, naming nothing at all. It must now agree exactly with 31.117, the
# same program without the parens: a paren changes the tree, not the culprit.
run_sash 'int x=4
int y=9
(( x = (y -= 2) ))
echo $x $y'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *"mutation of y"* ]]; chk 31.106


# ── 31.107-31.117: `++x` is rejected in EVERY position, not most of them ──
# `PREFIX_INCDEC_INVARIANT` promises no pass after the parser can receive a
# `PreIncDec`, and every downstream arm is an `unreachable!()` on that basis.
# The promise was false. `reject_prefix_incdec` recursed through `BinOp`,
# `Assign`, `CompoundAssign`, `Comma` and `Paren` and ended in `_ => Ok(())`,
# so a prefix form inside a ternary branch, a unary operand, or the value of a
# subscript assignment sailed past and hit one of those ICEs — a compiler
# crash for a form the language plainly forbids. Found by consolidating the
# three mutation-brief renderers: the unified one has a `PreIncDec` arm, and
# it fired. Ten shapes, ten specs; the walk now delegates to
# `ArithExpr::children()`, which is total.

# 31.107 ternary, true slot, statement context
run_sash 'int x=1
(( 1 ? ++x : 0 ))
echo $x'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *"prefix ++x is not allowed"* ]]; chk 31.107

# 31.108 ternary, condition slot
run_sash 'int x=1
int y=0
(( y = ++x ? 1 : 0 ))
echo $x $y'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *"prefix ++x is not allowed"* ]]; chk 31.108

# 31.109 ternary, false slot
run_sash 'int x=1
int y=0
(( y = 0 ? 1 : ++x ))
echo $x $y'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *"prefix ++x is not allowed"* ]]; chk 31.109

# 31.110 …and in a `$(( ))` value, which is a different entry point
run_sash 'int x=1
echo $(( 1 ? ++x : 0 ))'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *"prefix ++x is not allowed"* ]]; chk 31.110

# 31.111 …and in a condition
run_sash 'int x=1
if (( 1 ? ++x : 0 )); then echo y; fi
echo $x'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *"prefix ++x is not allowed"* ]]; chk 31.111

# 31.112 unary minus operand
run_sash 'int x=1
int y=0
(( y = -(++x) ))
echo $x $y'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *"prefix ++x is not allowed"* ]]; chk 31.112

# 31.113 logical-not operand
run_sash 'int x=1
int y=0
(( y = !++x ))
echo $x $y'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *"prefix ++x is not allowed"* ]]; chk 31.113

# 31.114 bitwise-not operand
run_sash 'int x=1
int y=0
(( y = ~++x ))
echo $x $y'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *"prefix ++x is not allowed"* ]]; chk 31.114

# 31.115 the VALUE of a subscript assignment. The index half was already
# rejected — it is re-parsed through `parse_arith_str` on its own — so only
# this side was exposed, which is exactly the kind of asymmetry a partial
# hand-rolled walk produces.
run_sash 'array a=(1 2 3)
int i=0
(( a[0] = ++i ))
echo ${a[0]} $i'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *"prefix ++i is not allowed"* ]]; chk 31.115

# 31.116 the decrement half takes the same path and gets its own advice
run_sash 'int x=1
int y=0
(( y = 0 ? 1 : --x ))
echo $x $y'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *"prefix --x is not allowed"* ]]; chk 31.116

# 31.117 the rival consolidation itself: `reject_nested_mutation` used a
# renderer with no `CompoundAssign` arm, so this said `mutation ...`, naming
# nothing. It now names `y`, and 31.106 — the same program with the mutation
# parenthesised — must produce the identical sentence.
run_sash 'int x=4
int y=9
(( x = y -= 2 ))
echo $x $y'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *"mutation of y"* ]]; chk 31.117


# ── 31.118-31.128: DG's rule — a mutation diagnostic names its target ──
# Five sites reported a mutation and four of them quoted the surrounding
# expression instead of naming what was mutated. Quoting is what let two of
# them print an operator the author never wrote, and what made `mutation ...`
# — naming nothing — an acceptable answer. They all say `mutation of <target>`
# now, so the same program reports the same sentence wherever it is caught.

# 31.118 the `--` direction of the inc/dec arm. cov.150/cov.151 used to be the
# `++`/`--` pair here; under target naming those two report identically, so the
# direction is only observable at the site that still quotes.
run_sash 'int x=0
if (( x-- > 0, x > 0 )) { echo a }
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"non-final comma expression x-- > 0"* ]]; chk 31.118

# 31.119 BUG (fixed 2026-09-23): `(( a[0] = y++ ))` was told to look inside a
# `$(( … ))` that does not appear anywhere in the program. `reject_nested_mutation`
# dispatches on the nodes that evaluate a sub-expression as an rvalue and its
# list omitted `SubscriptAssign`, so the statement fell past that gate to
# `check_arith_value_mutation` — which exists for the `$(( … ))` value path and
# says so. The scalar form one line below always answered correctly; two halves
# of one construct disagreeing is the tell. The negative clause is the actual
# shield: "inside" appears only in the borrowed `$(( … ))` message.
run_sash 'int array a=(1)
int y=2
(( a[0] = y++ ))
echo $a[0] $y'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *"mutation of y"* && $err != *"inside"* ]]; chk 31.119

# 31.120 the control: same shape, scalar target. This is what 31.119 had to
# match and did not. The advice makes no ordering claim: `y++` would supply
# y's old value, so "perform it as its own statement first" would change x
# (journal 729).
run_sash 'int x=1
int y=2
(( x = y++ ))
echo $x $y'
[[ $rc != 0 && -z $out && $err == *SB4020*"mutation of y cannot supply a value — perform it as its own"* && $err != *" first"* ]]; chk 31.120

# 31.121 the compound spelling of 31.119.
run_sash 'int array a=(1)
int y=2
(( a[0] += y++ ))
echo $a[0] $y'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *"mutation of y"* ]]; chk 31.121

# 31.122 a cell as the *culprit* rather than the target — `b[…]`, eliding the
# index, which is how six other diagnostics name a cell.
run_sash 'int array a=(1)
int array b=(1 2)
(( a[0] = b[1] = 3 ))
echo $a[0] $b[1]'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *"mutation of b[…]"* ]]; chk 31.122

# 31.123 the regression shield for 31.119: a cell assignment whose value is
# clean is a legitimate statement and must still compile and run.
run_sash 'int array a=(1)
int y=2
(( a[0] = y ))
echo $a[0]'
[[ $rc == 0 && $out == 2 ]]; chk 31.123

# 31.124 ... and the message 31.119 was wrongly borrowing still belongs to the
# construct that earned it: a real `$(( … ))` value. Deleting a wrong caller
# must not delete the message.
run_sash 'int array a=(1)
int z=$(( a[0] = 1 ))
echo $z'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *"can't take effect"* ]]; chk 31.124

# 31.125 the nested condition site names a cell too.
run_sash 'int array a=(1 2)
if (( (a[0] = 3) )) { echo y }
echo $a[0]'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"mutation of a[…]"* ]]; chk 31.125

# 31.126 a mutation in a ternary branch of a condition. Under expression
# quoting this was `mutation ...` — the elision covered the one sub-expression
# that mattered.
run_sash 'int x=1
if (( 1 ? (x = 2) : 0 )) { echo y }
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"mutation of x"* ]]; chk 31.126

# 31.127 the loop-increment idiom, the one shape a person actually writes.
# It reported `mutation ...` for years.
run_sash 'int i=0
while (( (i = i + 1) < 3 )); do echo $i; done'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"mutation of i"* ]]; chk 31.127

# 31.128 the decomposed and nested paths agree on one program. `if (( x = 5 ))`
# is split into statements before validation and answered by
# `validate_assignment_stmt`; `if (( (x = 5) ))` stays an expression and is
# answered by `validate_arith_in_condition`. Two sites, one sentence.
run_sash 'int x=1
if (( (x = 5) )) { echo a }
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5007* && $err == *"mutation of x not allowed in condition"* ]]; chk 31.128


# ── DD#94 revised: `,` separates, `;`/newline terminate ──
# DG (2026-09-24): DD#94's "`,`, `;` and newline are interchangeable" overreached.
# A terminator says "that one is done", so repeating it terminates nothing twice
# and a run of them is trivia; a separator asserts an expression on EACH side, so
# an empty side is a contradiction. Letting `,` inherit the terminator privileges
# (run-collapsing, and being swallowed by a pending operator) made malformed
# arithmetic a *wrong answer*: `$(( 1 + , 2 ))` silently dropped the comma and
# printed 3. Found while chasing atok_to_text's cold arms (journal 398).
# 94.31 the wrong-answer case: this printed 3 before the fix.
run_sash 'echo "$(( 1 + , 2 ))"'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *'found `,`'* ]]; chk 94.31
# 94.32 a leading comma is an empty element, not trivia (printed 1 before).
run_sash 'echo "$(( , 1 ))"'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *'found `,`'* ]]; chk 94.32
# 94.33 an interior empty element (printed 2 before — the run collapsed).
run_sash 'echo "$(( 1 ,, 2 ))"'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *'found `,`'* ]]; chk 94.33
# 94.34 all-commas took the "a run of nothing but separators is a legitimately
# empty expression" escape and printed 0. That escape is for `;;` in a C-style
# for-header — terminators — so it no longer admits a comma.
run_sash 'echo "$(( ,, ))"'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *'found `,`'* ]]; chk 94.34
# 94.35 a trailing comma still owes an operand, where a trailing newline (94.6)
# simply ends the block.
run_sash 'echo "$(( 1, ))"'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *"ends where an operand is expected"* ]]; chk 94.35
# 94.36 the block form answers the same way — one rule, both sites.
run_sash 'int x=0
(( x = 1 + , 2 ))
echo $x'
[[ $rc != 0 && -z $out && $err == *SB4020* && $err == *'found `,`'* ]]; chk 94.36
# 94.37 a comma with real expressions on both sides still sequences (value=last).
run_sash 'echo "$(( 1, 2 ))"'
[[ $rc = 0 && $out = "2" && -z $err ]]; chk 94.37
# 94.38 a newline before the comma is trivia, and both sides of the comma are
# real — so this is accepted, not an empty element.
run_sash 'int a; int b
(( a = 1
   , b = 2 ))
echo "$a$b"'
[[ $rc = 0 && $out = "12" && -z $err ]]; chk 94.38
# 94.39 …and the natural formatting, comma then newline.
run_sash 'int a; int b
(( a = 1,
   b = 2 ))
echo "$a$b"'
[[ $rc = 0 && $out = "12" && -z $err ]]; chk 94.39
# 94.40 the for-header's empty slots are `;`-delimited, so they are untouched —
# this is what the all-terminators escape is actually for.
run_sash 'int n=0
for ((;;)); do n=$((n+1)); if (( n > 2 )); then break; fi; done
echo $n'
[[ $rc = 0 && $out = "3" && -z $err ]]; chk 94.40

# ── DD#77: a lone disposition is still ARITHMETIC (journal 400) ──
# `arith_leaf_to_ssa` hands a `${…}` import back as the string it is, and every
# other position forced the conversion afterwards — an operator lowers its
# operands as ints, an int assignment types the destination. A lone leaf in
# *value* position had neither, so the string reached the sink verbatim: the
# conversion silently did not happen. Found while gating the taint bypass these
# same expansions were slipping through (spec/taint.sh atint.*).
# adisp.1 `${x:-N}` alone: a non-integer takes the default, it does not pass
# through. This printed `abc`.
run_sash 'x=abc; echo "$(( ${x:-7} ))"'
[[ $rc = 0 && $out = "7" && -z $err ]]; chk adisp.1
# adisp.2 redundant grouping is the same lone leaf — `(${x:-7})` printed `abc`
# too, so a fix that only looked at the top node would have missed it.
run_sash 'x=abc; echo "$(( (${x:-7}) ))"'
[[ $rc = 0 && $out = "7" && -z $err ]]; chk adisp.2
# adisp.3 an integer is unaffected — the default is a default, not a coercion.
run_sash 'x=5; echo "$(( ${x:-7} ))"'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk adisp.3
# adisp.4 `${x:?msg}` is defined to ABORT on a non-integer. Passing the string
# through meant the one disposition whose whole job is to fail, didn't.
run_sash 'x=abc; echo "$(( ${x:?not an int} ))"'
[[ $rc != 0 && -z $out && $rerr == *"not an int"* ]]; chk adisp.4
# adisp.5 the same lone leaf as a command argument, not just inside echo.
run_sash 'x=abc; /bin/echo "$(( ${x:-7} ))"'
[[ $rc = 0 && $out = "7" && -z $err ]]; chk adisp.5
# adisp.6 an operator always forced the conversion — the shape that worked,
# kept so a regression that re-breaks only the lone leaf is still visible here.
run_sash 'x=abc; echo "$(( ${x:-7} + 0 ))"'
[[ $rc = 0 && $out = "7" && -z $err ]]; chk adisp.6

# ── Lazy `&&` / `||` inside (( )) — bash short-circuits, so the right operand
# and ITS guards (div/mod-by-zero, overflow trap) must not run when the left
# already decides the result. The same eager-evaluation class as the ternary
# bug fixed in journal 193; missed for years because `emit_logical_and_or`
# ran exactly once in the whole suite, always with `&&`.
# `(argc)` keeps the operand runtime-valued so nothing folds it away.

# 31.129 the classic divide-guard: with d=0 the division must never happen
run_sash 'int d=$(( (argc) - 1 ))
echo $(( d != 0 && 10 / d > 1 ))'
[[ $rc = 0 && $out = 0 && -z $rerr ]]; chk 31.129
# 31.130 the `||` mirror: a true left operand skips the divide
run_sash 'int d=$(( (argc) - 1 ))
echo $(( d == 0 || 10 / d > 1 ))'
[[ $rc = 0 && $out = 1 && -z $rerr ]]; chk 31.130
# 31.131 modulo guard — `%` carries the same zero check as `/`
run_sash 'int d=$(( (argc) - 1 ))
echo $(( d != 0 && 10 % d ))'
[[ $rc = 0 && $out = 0 && -z $rerr ]]; chk 31.131
# 31.132 statement form `(( ))` as an if-condition, not just `$(( ))`
run_sash 'int d=$(( (argc) - 1 ))
if (( d != 0 && 10 / d > 1 )); then echo yes; else echo no; fi'
[[ $rc = 0 && $out = no && -z $rerr ]]; chk 31.132
# 31.133 the guard still EVALUATES the right operand when the left permits it
# (a lazy implementation that never ran the RHS would also pass 31.129-31.132)
run_sash 'int d=$(( (argc) - 1 ))
echo $(( d != 0 && 10 / d > 1 ))' 5
[[ $rc = 0 && $out = 1 && -z $rerr ]]; chk 31.133
# 31.134 and short-circuit on `||` does not suppress a needed RHS
run_sash 'int d=$(( (argc) - 1 ))
echo $(( d == 0 || 10 / d > 1 ))' 5
[[ $rc = 0 && $out = 1 && -z $rerr ]]; chk 31.134
# 31.135 truth table, both operands runtime-valued: bash yields 1/0
run_sash 'int n=$(( (argc) - 1 ))
echo "$(( n && 1 )) $(( n && 0 )) $(( n || 0 )) $(( n || 1 ))"' x
[[ $rc = 0 && $out = "1 0 1 1" && -z $rerr ]]; chk 31.135
# 31.136 same truth table with a false left operand
run_sash 'int n=$(( (argc) - 1 ))
echo "$(( n && 1 )) $(( n && 0 )) $(( n || 0 )) $(( n || 1 ))"'
[[ $rc = 0 && $out = "0 0 0 1" && -z $rerr ]]; chk 31.136

# ── SB5012 reaches into arithmetic (DD#111) ──────────────────────────────
# The status-availability state machine walks `Expr` nodes, but an arithmetic
# `(status)` is an `ArithExpr::FuncCall` — a different type, structurally
# invisible to an `Expr` walk however thorough. So `$(( $? ))` and
# `$(( (status) ))` with no preceding command were ACCEPTED (yielding 0) while
# the exact same read spelled `"$?"` or `"$(status)"` was correctly rejected.
# The diagnostic is carried by the enclosing `$(( … ))`, since the arithmetic
# tree has no per-node span.
# as.1 the punctuation sugar inside arithmetic, no preceding command
run_sash 'echo $(( $? ))'
[[ $rc != 0 && $err == *SB5012* ]]; chk as.1
# as.2 the DD#58 sexpr spelling of the same read
run_sash 'echo $(( (status) ))'
[[ $rc != 0 && $err == *SB5012* ]]; chk as.2
# as.3 an assignment rvalue is the same read in a different statement kind
run_sash 'int n=$(( (status) ))
echo $n'
[[ $rc != 0 && $err == *SB5012* ]]; chk as.3
# as.4 REGRESSION GUARD for the walker wildcard. A subscript INDEX carries
#      `ArithExpr` children that validate's call walker used to drop on its
#      `_ => {}` arm, so this one stayed blind even after the `Expr`-level
#      half was fixed. Descent now goes through the shared
#      `ir::walk_arith_funccalls`, which delegates to the total
#      `ArithExpr::children` (type_check's half is sx.36-sx.40, B73).
run_sash 'int array a=(2 0 9)
echo $(( a[(status)] ))'
[[ $rc != 0 && $err == *SB5012* ]]; chk as.4
# as.5 one `$(( … ))` holding two reads reports ONE diagnostic, not the same
#      span twice — the enclosing expansion is the unit, not the read
run_sash 'echo $(( (status) + (status) ))'
[[ $rc != 0 && $(grep -c SB5012 <<< "$err") = 1 ]]; chk as.5
# as.6 the availability rule is the same as outside arithmetic: a failure the
#      branch handles makes the arithmetic read legal
run_sash 'if /bin/false { echo wrong } else { echo $(( $? )) }'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk as.6
# as.7 …and the sexpr spelling agrees with the sugar
run_sash 'if /bin/false { echo wrong } else { echo $(( (status) )) }'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk as.7
# as.8 the spellings of the same read agree on the same value
run_sash 'if /bin/false { echo wrong } else { echo "$(( $? )) $(( (status) ))" }'
[[ $rc = 0 && $out = "1 1" && -z $err ]]; chk as.8

# ── Reads are checked in evaluation order (journal 751) ─────────────────────
# Operands run left to right and an operation after its operands; a ternary
# alternative starts from the state after its condition; an indexed write
# evaluates its index before its value, in `(( ))` and as a statement alike.
# A call that may run before a read can replace the status (or the latch) it
# reads, so the same two operands are legal in one order and SB5012 in the
# other. An unordered check, applying every effect in the expression before
# checking any read, would refuse the legal order too (keyeval.6 is one).
# as.9 a read before a call is the handled failure's status: 3 + 10
run_sash 'fn f -> int { return 10 }
/bin/sh -c "exit 3" || echo $(( (status) + (f) ))'
[[ $rc = 0 && $out = "13" && -z $err ]]; chk as.9
# as.10 …and after it, the call may have replaced it
run_sash 'fn f -> int { return 10 }
/bin/sh -c "exit 3" || echo $(( (f) + (status) ))'
[[ $rc != 0 && -z $out && $err == *SB5012*'a capture or call that may run before this read'* ]]; chk as.10
# as.11 a ternary alternative starts after the condition, not after the other
#       alternative
run_sash 'fn f -> int { return 10 }
int n=0
/bin/sh -c "exit 3" || echo $(( n ? (f) : (status) ))'
[[ $rc = 0 && $out = "3" && -z $err ]]; chk as.11
# as.12 an indexed `(( ))` write evaluates its index first
run_sash 'fn f -> int { return 10 }
int array a=(0 0 0 0 0)
/bin/sh -c "exit 3" || (( a[(status)] = (f) ))
echo "${a[3]} ${a[0]}"'
[[ $rc = 0 && $out = "10 0" && -z $err ]]; chk as.12
# as.13 …so a read in its value follows a call in its index
run_sash 'fn f -> int { return 10 }
int array a=(0 0 0 0 0 0 0 0 0 0 0 0)
/bin/sh -c "exit 3" || (( a[(f)] = (status) ))'
[[ $rc != 0 && -z $out && $err == *SB5012*'a capture or call that may run before this read'* ]]; chk as.13
# as.14 the statement form agrees: the index is read before the capture runs
run_sash 'fn t { echo 10 }
array a=(x x x x x x x x x x x x)
/bin/sh -c "exit 3" || a[$?]=$(t)
echo "${a[3]} ${a[0]} ${a[10]}"'
[[ $rc = 0 && $out = "10 x x" && -z $err ]]; chk as.14
# as.15 the wait latch follows the same order (DD#126): read, then call
run_sash 'fn f -> int { return 1 }
- /bin/sh -c "exit 5" &
- wait
echo $(( (waitstatus) + (f) ))'
[[ $rc = 0 && $out = "6" && -z $err ]]; chk as.15
# as.16 …and a call before the read may wait, so it is SB5094. The old check
#       saw only the latch the statement started with, and printed this call's
#       answer.
run_sash 'fn f -> int { return 1 }
- /bin/sh -c "exit 5" &
- wait
echo $(( (f) + (waitstatus) ))'
[[ $rc != 0 && -z $out && $err == *SB5094* ]]; chk as.16
# as.17 argument words follow the same order: a capture in an earlier word may
#       replace the status a later word reads (q-capture-hoisting-order)
run_sash 'fn t { echo tt; return 4 }
/bin/sh -c "exit 3" || echo "$(- t)" "$?"'
[[ $rc != 0 && -z $out && $err == *':2:38: error [SB5012]'*'a capture or call that may run before this read'* ]]; chk as.17


# ── SB4020 names the token the user WROTE (atok_to_text) ────────────────────
# 31.43 above asserts only that the message says "operand"; it would pass just
# as happily on `found Amp`, which is the bug atok_to_text was written to fix
# (an internal variant name shown for a character the user typed). These pin
# the rendering itself, one spelling per arm, end to end through the real
# diagnostic — a unit test on the renderer cannot, because it would still pass
# if the call site went back to formatting the token with `{:?}`.
# 31.141 the operand diagnostic spells `**` as written
run_sash 'echo "$(( ** 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `**`'* ]]; chk 31.141
# 31.142 the operand diagnostic spells `<<` as written
run_sash 'echo "$(( << 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `<<`'* ]]; chk 31.142
# 31.143 the operand diagnostic spells `>>` as written
run_sash 'echo "$(( >> 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `>>`'* ]]; chk 31.143
# 31.144 the operand diagnostic spells `<=` as written
run_sash 'echo "$(( <= 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `<=`'* ]]; chk 31.144
# 31.145 the operand diagnostic spells `>=` as written
run_sash 'echo "$(( >= 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `>=`'* ]]; chk 31.145
# 31.146 the operand diagnostic spells `==` as written
run_sash 'echo "$(( == 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `==`'* ]]; chk 31.146
# 31.147 the operand diagnostic spells `!=` as written
run_sash 'echo "$(( != 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `!=`'* ]]; chk 31.147
# 31.148 the operand diagnostic spells `&&` as written
run_sash 'echo "$(( && 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `&&`'* ]]; chk 31.148
# 31.149 the operand diagnostic spells `||` as written
run_sash 'echo "$(( || 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `||`'* ]]; chk 31.149
# 31.150 the operand diagnostic spells `+=` as written
run_sash 'echo "$(( += 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `+=`'* ]]; chk 31.150
# 31.151 the operand diagnostic spells `-=` as written
run_sash 'echo "$(( -= 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `-=`'* ]]; chk 31.151
# 31.152 the operand diagnostic spells `*=` as written
run_sash 'echo "$(( *= 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `*=`'* ]]; chk 31.152
# 31.153 the operand diagnostic spells `/=` as written
run_sash 'echo "$(( /= 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `/=`'* ]]; chk 31.153
# 31.154 the operand diagnostic spells `%=` as written
run_sash 'echo "$(( %= 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `%=`'* ]]; chk 31.154
# 31.155 the operand diagnostic spells `&=` as written
run_sash 'echo "$(( &= 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `&=`'* ]]; chk 31.155
# 31.156 the operand diagnostic spells `|=` as written
run_sash 'echo "$(( |= 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `|=`'* ]]; chk 31.156
# 31.157 the operand diagnostic spells `^=` as written
run_sash 'echo "$(( ^= 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `^=`'* ]]; chk 31.157
# 31.158 the operand diagnostic spells `<<=` as written
run_sash 'echo "$(( <<= 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `<<=`'* ]]; chk 31.158
# 31.159 the operand diagnostic spells `>>=` as written
run_sash 'echo "$(( >>= 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `>>=`'* ]]; chk 31.159
# 31.160 the operand diagnostic spells `*` as written
run_sash 'echo "$(( * 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `*`'* ]]; chk 31.160
# 31.161 the operand diagnostic spells `/` as written
run_sash 'echo "$(( / 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `/`'* ]]; chk 31.161
# 31.162 the operand diagnostic spells `%` as written
run_sash 'echo "$(( % 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `%`'* ]]; chk 31.162
# 31.163 the operand diagnostic spells `<` as written
run_sash 'echo "$(( < 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `<`'* ]]; chk 31.163
# 31.164 the operand diagnostic spells `>` as written
run_sash 'echo "$(( > 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `>`'* ]]; chk 31.164
# 31.165 the operand diagnostic spells `&` as written
run_sash 'echo "$(( & 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `&`'* ]]; chk 31.165
# 31.166 the operand diagnostic spells `|` as written
run_sash 'echo "$(( | 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `|`'* ]]; chk 31.166
# 31.167 the operand diagnostic spells `^` as written
run_sash 'echo "$(( ^ 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `^`'* ]]; chk 31.167
# 31.168 the operand diagnostic spells `=` as written
run_sash 'echo "$(( = 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `=`'* ]]; chk 31.168
# 31.169 the operand diagnostic spells `?` as written
run_sash 'echo "$(( ? 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `?`'* ]]; chk 31.169
# 31.170 the operand diagnostic spells `:` as written
run_sash 'echo "$(( : 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `:`'* ]]; chk 31.170
# 31.171 the operand diagnostic spells `,` as written
run_sash 'echo "$(( , 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `,`'* ]]; chk 31.171
# 31.172 the operand diagnostic spells `)` as written
run_sash 'echo "$(( ) 1 ))"'
[[ $rc != 0 && -z $out && $err == *'found `)`'* ]]; chk 31.172

# ── a `$` that starts no variable (DD#72, 2026-10-24 addendum) ──
#
# The arithmetic scanner read every `$` as the start of a variable and scanned
# the name after it. A `$` followed by a byte that cannot start a name scanned
# an EMPTY name, a read of the variable called `` — so `$(( $ + 1 ))` printed
# 1 and `$(( $- + 1 ))` printed -1, with no diagnostic. That `$` is now a stray
# byte, SB4035 like any other byte that is no token. (`$(` gets its own message,
# pinned by 31.46, 31.85 and cov.356.) An empty braced name inside arithmetic is
# the word rule (DD#65, 2026-10-24 addendum; vm.nn*): it read the same variable.

# 31.173 a bare `$` before an operator
run_sash 'echo $(( $ + 1 ))'
[[ $rc != 0 && -z $out && $err == *SB4035* && $err == *'stray `$` in arithmetic'* ]]; chk 31.173
# 31.174 `$-` is no variable in sash, so its `$` opens nothing either
run_sash 'echo $(( $- + 1 ))'
[[ $rc != 0 && -z $out && $err == *SB4035* && $err == *'stray `$` in arithmetic'* ]]; chk 31.174
# 31.175 the `(( … ))` statement scans the same way
run_sash 'int x=0
(( x = $ ))
echo "$x"'
[[ $rc != 0 && -z $out && $err == *SB4035* && $err == *'stray `$` in arithmetic'* ]]; chk 31.175
# 31.176 `${}` names no variable in arithmetic, as in a word
run_sash 'echo $(( ${} + 1 ))'
[[ $rc != 0 && -z $out && $err == *SB4047* && $err == *'`${}` names no variable'* ]]; chk 31.176
# 31.177 …and with an operator, where the `1` used to be the default of ``
run_sash 'echo $(( ${:-1} ))'
[[ $rc != 0 && -z $out && $err == *SB4047* && $err == *'`${:-1}` names no variable'* ]]; chk 31.177

# ── DD#58 arith sexpr: the callee must denote a value (2026-10-09) ──
#
# The sexpr callee rule was allow-by-default. `is_sexpr_string_producer` held a
# hand-written list of twelve string intrinsics and treated every *other*
# compiler-owned name as a valid int producer, so nineteen names lowered to a
# read of an unset variable: `$(( (echo) ))` was a silent 0, and so were `(cd)`,
# `(read)`, `(break)`, `(argv)` and the rest. Five of the nineteen were
# `BuiltinCmd` variants added after the list was written. Nothing in the suite
# touched any of them — the first sweep after the fix reported zero flips.
#
# The fix keys the classification on the `BuiltinCmd` *enum*, so a new builtin
# does not compile until it is classified. These specs pin the behaviour; the
# totality is what keeps it.

# 58.36 the headline: `echo` is a command, so it is not an arithmetic operand.
run_sash 'echo $(( (echo) ))'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *"is a command, not a value"* ]]; chk 58.36
# 58.37 with arguments too — a sexpr that carries args is unambiguously a call,
# and the callee is still not callable. (The operand is not read-checked: a
# compiler-owned callee that yields no int makes the form SB4030's, and its
# bare word is not an arithmetic variable, so an undefined one is no SB5031.)
run_sash 'int n=1
echo $(( (echo n) ))'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *"\`echo\`"* ]]; chk 58.37
# 58.38 `cd` — a statement whose `$( )` form is separately rejected (SB4066),
# so the sexpr was the only surface that accepted it at all.
run_sash 'echo $(( (cd) ))'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *"\`cd\`"* ]]; chk 58.38
# 58.39 `read` — an out-parameter binder has no value.
run_sash 'echo $(( (read) ))'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *"\`read\`"* ]]; chk 58.39
# 58.40 `break` — control flow.
run_sash 'echo $(( (break) ))'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *"\`break\`"* ]]; chk 58.40
# 58.41 `unset` — a mutation.
run_sash 'echo $(( (unset) ))'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *"\`unset\`"* ]]; chk 58.41
# 58.42 `argv` — it was listed in `resolve::INTRINSICS` *and* recognized by
# `BuiltinCmd::from_name`, the duplication that made a per-name denotation
# something two tables could disagree about.
run_sash 'echo $(( (argv) ))'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *"\`argv\`"* ]]; chk 58.42
# 58.43 `matchall` — its siblings `match`/`sub`/`gsub` were on the string
# deny-list and it was not, so it slipped through by a different route.
run_sash 'str s=abc
str p=b
echo $(( (matchall s p) ))'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *"\`matchall\`"* ]]; chk 58.43
# 58.44-58.47 the four `BuiltinCmd` variants added *after* the deny-list was
# written. A deny-list cannot cover a name that does not exist yet; this is the
# cohort that proves the direction was wrong, not the contents.
run_sash 'echo $(( (write) ))'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *"\`write\`"* ]]; chk 58.44
run_sash 'echo $(( (readline) ))'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *"\`readline\`"* ]]; chk 58.45
run_sash 'echo $(( (mapfile) ))'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *"\`mapfile\`"* ]]; chk 58.46
run_sash 'echo $(( (attest) ))'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *"\`attest\`"* ]]; chk 58.47
# 58.48 the rule applies to a bare `(( … ))` statement, not just
# `$(( … ))` — two entry points into the same walker.
run_sash 'int x=1
(( x = (exit) ))'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *"\`exit\`"* ]]; chk 58.48
# 58.49 ...and to a `(( … ))` condition.
run_sash 'int x=1
if (( (cd) != 0 )) { echo y; }'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *"\`cd\`"* ]]; chk 58.49
# 58.50 a *string* callee keeps its own message: there the advice is to capture
# first, which is advice a command has no use for. The two faults stay distinct.
run_sash 'str s=ab
echo $(( (toupper s) ))'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *"yields a"* && $err == *"\$(toupper"* ]]; chk 58.50
# 58.51 a user string function is still a string callee, not a command.
run_sash 'fn g { echo hi; }
echo $(( (g) + 1 ))'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *"yields a"* ]]; chk 58.51
# 58.52 the legal side is untouched: an int intrinsic still computes.
run_sash 'int p=$(( (getpid) ))
if (( p > 0 )) { echo yes; }'
[[ $rc = 0 && $out = "yes" && -z $err ]]; chk 58.52
# 58.53 `(x)` on a plain variable is still arithmetic GROUPING, not a call —
# the name is not the compiler's, so it never reaches the denotation rule.
run_sash 'int x=7
echo $(( (x) + 1 ))'
[[ $rc = 0 && $out = "8" && -z $err ]]; chk 58.53

# --- DD#125: a bare word in arithmetic is a nullary call (DG 2026-10-09) ---
#
# `$(( f ))` already called a nullary `-> int` user function; the intrinsics
# did not, and every one of them reported SB5031 "assign it first" — advice
# SB5092 forbids the author from taking. The parser now desugars a bare
# compiler-owned word into the very `FuncCall` node the sexpr form builds,
# so the two spellings cannot drift apart.

# 58.54 the motivating case
run_sash 'echo $(( getpid > 0 ))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk 58.54

# 58.55 the bare word and the `$( )` capture name the same intrinsic
run_sash 'int a=$(getpid)
echo $(( a == getpid ))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk 58.55

# 58.56 / 58.57 / 58.58 the rest of the stateless int intrinsics
run_sash 'echo $(( signum ))'
[[ $rc = 0 && $out = "0" && -z $err ]]; chk 58.56
run_sash 'echo $(( epochseconds > 1700000000 ))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk 58.57
run_sash 'echo $(( getppid > 0 ))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk 58.58

# 58.59 a stateful one: the bare word reads the `?` slot, like `$(status)`
run_sash '/bin/false || echo $(( status ))'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk 58.59

# 58.60 bare and sexpr are ONE node, not two code paths that agree today
run_sash 'echo $(( (argc) - argc ))'
[[ $rc = 0 && $out = "0" && -z $err ]]; chk 58.60

# 58.61 a bare word in a `(( ))` condition
run_sash 'int x=0
if (( getpid > 0 )) { x=1 }
echo $x'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk 58.61

# 58.62 an int intrinsic that needs an argument is still an arity error --
#       the desugar must not turn `len` into a nullary call that yields 0
run_sash 'echo $(( len ))'
[[ $rc != 0 && -z $out && $err == *SB4045* ]]; chk 58.62

# 58.63 a statement builtin denotes no value, bare exactly as in `(echo)`
run_sash 'echo $(( echo ))'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 58.63

# 58.64 and a string intrinsic belongs in a capture, not in `$(( ))`
run_sash 'echo $(( getcwd ))'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 58.64

# 58.65 / 58.66 the lookahead: an assignment target and a `++` operand are
#       NOT reads, so they stay `ArithExpr::Var` and reach SB5092 (DD#125)
#       rather than a parse error about a stray `=`
run_sash '(( getpid = 5 ))'
[[ $rc != 0 && -z $out && $err == *SB5092* ]]; chk 58.65
run_sash '(( getpid++ ))'
[[ $rc != 0 && -z $out && $err == *SB5092* ]]; chk 58.66

# 58.67 inside a VALUE `$(( ))` the mutation rule answers first
run_sash 'echo $(( getpid = 5 ))'
[[ $rc != 0 && -z $out && $err == *SB4020* ]]; chk 58.67

# A group/call close may be adjacent to the outer `))` without joining it.
run_sash 'echo $(((1+2)))'
[[ $rc = 0 && $out = "3" && -z $err ]]; chk aclose.1
run_sash 'echo "$(((1+2)))"'
[[ $rc = 0 && $out = "3" && -z $err ]]; chk aclose.2
run_sash 'echo $(( ((1+2))))'
[[ $rc = 0 && $out = "3" && -z $err ]]; chk aclose.3
run_sash 'echo "$(( ((1+2))))"'
[[ $rc = 0 && $out = "3" && -z $err ]]; chk aclose.4
run_sash 'int array a=(2 4); echo $(((len a)))'
[[ $rc = 0 && $out = "2" && -z $err ]]; chk aclose.5
run_sash 'echo $(echo $(((1+2))))'
[[ $rc = 0 && $out = "3" && -z $err ]]; chk aclose.6
run_sash 'echo "$(echo $(((1+2))))suffix"'
[[ $rc = 0 && $out = "3suffix" && -z $err ]]; chk aclose.7
run_sash 'int x=0; (( x=(1+2))); echo $x'
[[ $rc = 0 && $out = "3" && -z $err ]]; chk aclose.8
run_sash 'int x=1; if (( (x>0))) { echo yes }'
[[ $rc = 0 && $out = "yes" && -z $err ]]; chk aclose.9
run_sash 'int i=0; while (( (i<2))) { echo $i; (( i++ )) }'
[[ $rc = 0 && $out = $'0\n1' && -z $err ]]; chk aclose.10
run_sash 'int i=0; for ((i=0;i<2;(i+=1))) { echo $i }'
[[ $rc = 0 && $out = $'0\n1' && -z $err ]]; chk aclose.11

# DD#94 applies inside quotes too; comment punctuation cannot close arithmetic.
run_sash 'echo "$(( 1 + # ) ignored
2 ))"'
[[ $rc = 0 && $out = "3" && -z $err ]]; chk aclose.12
run_sash 'echo "$(( 1 + # ( )) " $'"'"' ${ ignored
2 ))"'
[[ $rc = 0 && $out = "3" && -z $err ]]; chk aclose.13
run_sash 'echo "$((16#ff))"'
[[ $rc != 0 && -z $out && $err == *"invalid numeric literal"* ]]; chk aclose.14

# The outer delimiter is still adjacent `))`, not two separated closes.
run_sash 'echo $((1) )'
[[ $rc != 0 && -z $out && $err == *"unterminated arithmetic"* ]]; chk aclose.15
run_sash 'echo "$((1) )"'
[[ $rc != 0 && -z $out && $err == *"unterminated"* ]]; chk aclose.16
run_sash 'echo $((1)'
[[ $rc != 0 && -z $out && $err == *"unterminated arithmetic"* ]]; chk aclose.17
run_sash 'echo "$((1)"'
[[ $rc != 0 && -z $out && $err == *"unterminated"* ]]; chk aclose.18
run_sash 'echo $(((1+2))))'
[[ $rc != 0 && -z $out && -n $err ]]; chk aclose.19
run_sash 'echo "x$(((1+2)))y"'
[[ $rc = 0 && $out = "x3y" && -z $err ]]; chk aclose.20

# Arithmetic re-lexing must not turn an unclosed `${` into a valid read.
run_sash 'int x=5; echo "$(( ${x ))"'
[[ $rc != 0 && -z $out && $err == *SB4057* && $err == *'`${`'* ]]; chk arithcold.1
run_sash 'int x=5; echo "$(( ${x:-${x} ))"'
[[ $rc != 0 && -z $out && $err == *SB4057* && $err == *'`${`'* ]]; chk arithcold.2

run_sash 'str s=12; echo $(( ${s:-0x} ))'
[[ $rc != 0 && -z $out && $err == *"arithmetic default for"* && $err == *"must be an integer literal"* ]]; chk arithcold.3
run_sash 'str s=12; echo $(( ${s:-0b2} ))'
[[ $rc != 0 && -z $out && $err == *"arithmetic default for"* && $err == *"must be an integer literal"* ]]; chk arithcold.4
run_sash 'int array a=(7); echo $(( a[0 ))'
[[ $rc != 0 && -z $out && $err == *'stray `[` in arithmetic'* ]]; chk arithcold.5
run_sash '(( 1++ ))'
[[ $rc != 0 && -z $out && $err == *"unexpected token after arithmetic expression"* ]]; chk arithcold.6
run_sash '(( (1)-- ))'
[[ $rc != 0 && -z $out && $err == *"unexpected token after arithmetic expression"* ]]; chk arithcold.7
run_sash 'echo $(( -9223372036854775809 ))'
[[ $rc != 0 && -z $out && $err == *"integer literal out of range: 9223372036854775809"* ]]; chk arithcold.8

run_sash 'echo $((1!=0)) $((1!=1))'
[[ $rc = 0 && $out = "1 0" && -z $err ]]; chk arithadj.1
run_sash 'int p=1; if ((p!=0)) { echo yes }'
[[ $rc = 0 && $out = yes && -z $err ]]; chk arithadj.2
run_sash 'int p=1; echo "$((p!=0))"'
[[ $rc = 0 && $out = 1 && -z $err ]]; chk arithadj.3
run_sash 'int i=0; for ((i=0;i!=2;i++)) { echo $i }'
[[ $rc = 0 && $out = $'0\n1' && -z $err ]]; chk arithadj.4

# Whitespace must not manufacture a compound operator either.
run_sash 'int p=1; if ((p! =0)) { : }'
[[ $rc != 0 && -z $out && $err == *"unexpected token after arithmetic expression"* ]]; chk arithadj.5
run_sash 'int p=1; ((p- =2)); echo $p'
[[ $rc != 0 && -z $out && $err == *"expected an operand in arithmetic expression, found \`=\`"* ]]; chk arithadj.6

# The non-mutation being diagnosed can contain an intentionally elided node.
run_sash 'int x=1
if (( (x + 1), x > 0 )) { echo yes }
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5007* \
   && $err == *'non-final comma expression ... must be a mutation'* ]]; chk irbrief.1

run_sash 'int x=1
(( (x + 1) == 2 ))
echo $x'
[[ $rc != 0 && -z $out && $err == *SB5007* \
   && $err == *'comparison ... == 2 as bare statement has no effect'* ]]; chk irbrief.2

set -e
tally
