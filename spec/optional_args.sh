#!/bin/bash
# spec/optional_args.sh — DD#84 optional trailing args (`:-`/`:~`) and the
# scalar elision operator `:~`. Positive behavior pins optional arity and
# elision. The parse (SB4051) and validate (SB5046) rejects are
# backend-independent.
set -eu
. common.sh
setup optional_args
set +e
plan=105
echo "1..$plan" >&3

# ── Optional trailing args via `:-` (a trailing `${args[i]:-D}` is optional) ──
# 84.1 called with 0 args → the default fires (arity [0,1])
run_sash 'fn greet { /bin/echo Hi ${args[0]:-world} }
greet'
[[ $rc = 0 && $out = "Hi world" && -z $err ]]; chk 84.1

# 84.2 called with 1 arg → the arg
run_sash 'fn greet { /bin/echo Hi ${args[0]:-world} }
greet Sam'
[[ $rc = 0 && $out = "Hi Sam" && -z $err ]]; chk 84.2

# 84.3 too many args → SB5043 (arity max is 1)
run_sash 'fn greet { /bin/echo Hi ${args[0]:-world} }
greet a b'
[[ $rc != 0 && $err == *SB5043* ]]; chk 84.3

# 84.4 a required arg followed by an optional one — arity [1,2]
run_sash 'fn f { /bin/echo ${args[0]} ${args[1]:-D} }
f one'
[[ $rc = 0 && $out = "one D" && -z $err ]]; chk 84.4

# 84.5 the same fn, too few (needs >= 1) → SB5042
run_sash 'fn f { /bin/echo ${args[0]} ${args[1]:-D} }
f'
[[ $rc != 0 && $err == *SB5042* ]]; chk 84.5

# ── The elide operator `:~` — the token disappears when identity/absent ──
# 84.6 absent optional arg → elided (ls report, not ls "" report)
run_sash 'fn foo { /bin/echo ls ${args[0]:~} report }
foo'
[[ $rc = 0 && $out = "ls report" && -z $err ]]; chk 84.6

# 84.7 present arg → kept
run_sash 'fn foo { /bin/echo ls ${args[0]:~} report }
foo -l'
[[ $rc = 0 && $out = "ls -l report" && -z $err ]]; chk 84.7

# 84.8 passed empty string → elided (empty = identity)
run_sash 'fn foo { /bin/echo ls ${args[0]:~} report }
foo ""'
[[ $rc = 0 && $out = "ls report" && -z $err ]]; chk 84.8

# 84.9 runtime empty scalar in an arg list → elided
run_sash 'x=; /bin/echo a ${x:~} b'
[[ $rc = 0 && $out = "a b" && -z $err ]]; chk 84.9

# 84.10 runtime non-empty scalar → kept
run_sash 'x=MID; /bin/echo a ${x:~} b'
[[ $rc = 0 && $out = "a MID b" && -z $err ]]; chk 84.10

# 84.11 array literal: an empty `${…:~}` element is elided, indices compact
run_sash 'y=; array c=(x ${y:~} z); /bin/echo $(len c) : $(join c)'
[[ $rc = 0 && $out = "2 : x z" && -z $err ]]; chk 84.11

# 84.12 array literal: a non-empty element is kept
run_sash 'y=MID; array c=(x ${y:~} z); /bin/echo $(len c) : $(join c)'
[[ $rc = 0 && $out = "3 : x MID z" && -z $err ]]; chk 84.12

# ── Rejects: parse (SB4051) + validate (SB5046) are backend-independent ──
# 84.13 `:~` takes no word → SB4051 (all modes: parse)
run_sash 'echo ${x:~foo}'
[[ $rc != 0 && $err == *SB4051* ]]; chk 84.13

# 84.14 `:~` in a scalar assignment RHS (value required) → SB5046
run_sash 'x=hi; n=${x:~}; echo $n'
[[ $rc != 0 && $err == *SB5046* ]]; chk 84.14

# 84.15 `:~` in a `[[ ]]` operand (value required) → SB5046
run_sash 'x=hi; [[ ${x:~} == y ]] && echo z'
[[ $rc != 0 && $err == *SB5046* ]]; chk 84.15

# 84.16 `:~` nested inside a concatenation (not a standalone token) → SB5046
run_sash 'x=hi; /bin/echo foo${x:~}'
[[ $rc != 0 && $err == *SB5046* ]]; chk 84.16

# 84.88 `:~` as a slurped file path (value required) → SB5046. The elide check
#       never reached the path, and both backends PANICKED (journal 726)
run_sash 'str x=v; y=$(<${x:~}); echo "${y:!}"'
[[ $rc != 0 && -z $out && $err == *SB5046* ]]; chk 84.88

# 84.89 `:~` as a map index inside `(( ))` is reported ONCE. The arithmetic
#       walk descended into the index and so did the check's own recursion,
#       so the nested `${x:~}` drew two SB5046 (journal 726)
run_sash 'str x=v; map m=([p]=5); (( ${m[${x:~}]:-0} > 1 )) && echo y'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB5046\]' <<<"$err") = 1 ]]; chk 84.89

# 84.90 …and inside `$(( ))`
run_sash 'str x=v; map m=([p]=5); echo $(( ${m[${x:~}]:-0} + 1 ))'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB5046\]' <<<"$err") = 1 ]]; chk 84.90

# ── Rejects: arity structural (transform) ──
# 84.17 an index read both bare and via a disposition → SB5047 (mixing)
run_sash 'fn f { /bin/echo ${args[0]} ${args[0]:-x} }
f a'
[[ $rc != 0 && $err == *SB5047* ]]; chk 84.17

# 84.18 a required arg after an optional one → SB5048 (optional must be trailing)
run_sash 'fn f { /bin/echo ${args[0]:-x} ${args[1]} }
f a b'
[[ $rc != 0 && $err == *SB5048* ]]; chk 84.18

# ── Positional `${N:OP}` == `${args[N-1]:OP}` (regression: `${N:~}`/`${N:-}`
# were mis-analyzed as REQUIRED, giving a spurious SB5042, and lowered as a
# scalar var "N" so they always elided/defaulted even when $N was present). ──

# 84.19 `${2:~}`, called with 1 arg → $2 elided, NO spurious SB5042 (the bug)
run_sash 'fn f { /bin/echo A $1 ${2:~} B }
f one'
[[ $rc = 0 && $out = "A one B" && -z $err ]]; chk 84.19

# 84.20 `${2:~}`, called with 2 args → $2 KEPT (value actually read)
run_sash 'fn f { /bin/echo A $1 ${2:~} B }
f one two'
[[ $rc = 0 && $out = "A one two B" && -z $err ]]; chk 84.20

# 84.21 `${2:-D}`, called with 1 arg → the default fires
run_sash 'fn f { /bin/echo A $1 ${2:-D} B }
f one'
[[ $rc = 0 && $out = "A one D B" && -z $err ]]; chk 84.21

# 84.22 `${2:-D}`, called with 2 args → $2 read (not the default)
run_sash 'fn f { /bin/echo A $1 ${2:-D} B }
f one two'
[[ $rc = 0 && $out = "A one two B" && -z $err ]]; chk 84.22

# 84.23 positional `${2:?}` is REQUIRED (like `${args[1]:?}`): too few → SB5042
run_sash 'fn f { /bin/echo $1 ${2:?need} }
f one'
[[ $rc != 0 && $err == *SB5042* ]]; chk 84.23

# 84.24 positional mixing: bare `$2` AND `${2:~}` → SB5047 (one or the other)
run_sash 'fn f { /bin/echo $1 $2 ${2:~} }
f a b'
[[ $rc != 0 && $err == *SB5047* ]]; chk 84.24

# 84.25-30 DD#92 addendum: the `args` array is IMMUTABLE + always clean — a
# tainted value can never be passed as an argument (passing is a read → SB5020),
# so `args` is unconditionally clean, and writing it is rejected (SB5052). The
# write forms: assignment, subscript-assign, read -a / argv / mapfile fill,
# declaration, and the (now meaningless) `attest … in args`. Compile-time, all
# backends.
run_sash 'fn f { args[0]=x; /bin/echo y }; f'
[[ $rc != 0 && -z $out && $err == *SB5052* ]]; chk 84.25
run_sash 'fn f { echo hi | read args; /bin/echo x }; f'
[[ $rc != 0 && -z $out && $err == *SB5052* ]]; chk 84.26
run_sash 'fn f { argv 1 args; /bin/echo x }; f'
[[ $rc != 0 && -z $out && $err == *SB5052* ]]; chk 84.27
# 84.28 `matchall … args` — every BULK FILL must reject the reserved array,
# not just the read family. This one was a real hole: `matchall` was added to
# the collection-target list but not to the immutability list, and SB5050
# ("dead variable") fired first and masked it. `args` is now exempt from
# SB5050 precisely because a write to it is illegal whether or not it is read,
# so the accurate rule gets to speak.
run_sash 'fn f { - matchall "a b" "[a-z]" args; /bin/echo x }; f'
[[ $rc != 0 && -z $out && $err == *SB5052* ]]; chk 84.28

# 84.31 …and the `|| :` spelling of the same discard is equally rejected —
# the hole was in the target check, not in how the result was consumed
run_sash 'fn f { matchall "a b" "[a-z]" args || :; /bin/echo x }; f'
[[ $rc != 0 && -z $out && $err == *SB5052* ]]; chk 84.31

# 84.32 a NORMAL bulk-fill target in a function is unaffected (control) —
# an unread one is still an ordinary dead variable
run_sash 'fn f { - matchall "a b" "[a-z]" ok; /bin/echo x }; f'
[[ $rc != 0 && -z $out && $err == *SB5050* ]]; chk 84.32
run_sash 'fn f { attest w in args [[ -n $w ]]; /bin/echo z }; f'
[[ $rc != 0 && -z $out && $err == *SB5052* ]]; chk 84.29
# 84.30 control: a differently-named local array is fine (only `args` is
# reserved) — reading `@args` is never a write, so it stays valid.
run_sash 'fn f { echo hi | read norm; attest v in norm [[ -n $v ]]; /bin/echo @{norm:?} }; f'
[[ $rc = 0 && $out = "hi" && -z $err ]]; chk 84.30

# ── DD#91 addendum: SB5046 keys on the ELIDE, and must say so accurately ──
# `!` is a modifier, not a disposition, so `${x:!~}` combines elision and a forced read.
# The diagnostic used to render only `pe.operator`, quoting `${x:~}` back at
# an author who wrote `${x:!~}` and advising `${x:-DEFAULT}` — which drops the
# taint override, so following it traded SB5046 for SB5020.

# 84.33 `:!~` in a value position is SB5046, quoted as written
run_sash 'str x=a
str y=${x:!~}
echo $y'
[[ $rc != 0 && $err == *SB5046* && $err == *'`${x:!~}`'* ]]; chk 84.33

# 84.34 the advice keeps the `!` — `${x:!-DEFAULT}`, not `${x:-DEFAULT}`
run_sash 'str x=a
str y=${x:!~}
echo $y'
[[ $rc != 0 && $err == *'`${x:!-DEFAULT}`'* && $err != *'`${x:-DEFAULT}`'* ]]; chk 84.34

# 84.35 and the advised form actually compiles on a TAINTED subject, which is
#       the case the old advice broke
run_sash 'str x=$(- getenv HOME)
str y=${x:!-D}
if [[ -n $y ]]; then echo done; fi'
[[ $rc = 0 && $out = "done" && -z $err ]]; chk 84.35

# 84.36 plain `:~` is unchanged — no `!` leaks into its message or advice
run_sash 'str x=a
str y=${x:~}
echo $y'
[[ $rc != 0 && $err == *SB5046* && $err == *'`${x:~}`'* && $err != *':!'* ]]; chk 84.36


# ── Which COMMANDS take an elidable argument list ─────────────────────────
# DD#84 names three elidable positions: an external / command argument list,
# a sash-VARARGS builtin arg list (`echo ${x:~}`), and an array literal
# element. A fixed-arity builtin is none of them — its arguments are values
# in fixed ROLES, so eliding one does not shorten a list, it shifts the rest
# into the wrong slots.
#
# The check enforcing this was an allow-by-default denylist naming exactly
# the two exceptions that had been reported (`read`, `readline`), each added
# after it panicked codegen. The list had already been patched twice — see
# ice.7-ice.10 (arithmetic) and nr.18/nr.20 (read) — and eleven commands were
# still open, every one of them an ICE rather than a diagnostic. It is now an
# allowlist over `BuiltinCmd`, total, so a new builtin is non-elidable until
# someone decides otherwise.

# 84.37 `cd` — a path is a value, not one of a list
run_sash 'str p=""
cd ${p:~}'
[[ $rc != 0 && $err == *SB5046* && $err != *ICE* ]]; chk 84.37

# 84.38 `match` in statement position (DD#70). The pattern slot is a role:
# eliding it would make `match "$s"` a one-argument match, not a shorter one.
run_sash 'str s=abc
str p=""
if match "$s" ${p:~} { echo y }'
[[ $rc != 0 && $err == *SB5046* && $err != *ICE* ]]; chk 84.38

# 84.39 `sub` — three fixed roles (subject, pattern, replacement)
run_sash 'str s=abc
str p=""
str r=$(sub "$s" ${p:~} X)
echo "$r"'
[[ $rc != 0 && $err == *SB5046* && $err != *ICE* ]]; chk 84.39

# 84.40 `gsub` — same shape as sub
run_sash 'str s=abc
str p=""
str r=$(gsub "$s" ${p:~} X)
echo "$r"'
[[ $rc != 0 && $err == *SB5046* && $err != *ICE* ]]; chk 84.40

# 84.41 `toupper` — unary
run_sash 'str p=""
str r=$(toupper ${p:~})
echo "$r"'
[[ $rc != 0 && $err == *SB5046* && $err != *ICE* ]]; chk 84.41

# 84.42 `tolower` — unary
run_sash 'str p=""
str r=$(tolower ${p:~})
echo "$r"'
[[ $rc != 0 && $err == *SB5046* && $err != *ICE* ]]; chk 84.42

# 84.43 `strlen` — unary
run_sash 'str p=""
int r=$(strlen ${p:~})
echo "$r"'
[[ $rc != 0 && $err == *SB5046* && $err != *ICE* ]]; chk 84.43

# 84.44 `basename` — unary
run_sash 'str p=""
str r=$(basename ${p:~})
echo "$r"'
[[ $rc != 0 && $err == *SB5046* && $err != *ICE* ]]; chk 84.44

# 84.45 `dirname` — unary
run_sash 'str p=""
str r=$(dirname ${p:~})
echo "$r"'
[[ $rc != 0 && $err == *SB5046* && $err != *ICE* ]]; chk 84.45

# 84.46 `return` — an exit status is a value
run_sash 'fn f {
  str p=""
  return ${p:~}
}
f'
[[ $rc != 0 && $err == *SB5046* && $err != *ICE* ]]; chk 84.46

# ── …and which ones DO. None of these had any coverage before. ────────────

# 84.47 builtin `echo` is DD#84's own worked example: empty elides
run_sash 'str p=""
echo A ${p:~} B'
[[ $rc = 0 && $out = "A B" && -z $err ]]; chk 84.47

# 84.48 …and non-empty is kept
run_sash 'str p=Q
echo A ${p:~} B'
[[ $rc = 0 && $out = "A Q B" && -z $err ]]; chk 84.48

# 84.49 `write` IS `echo` minus the newline (DD#99), so it elides identically
run_sash 'str p=""
write A ${p:~} B
echo ""'
[[ $rc = 0 && $out = "A B" && -z $err ]]; chk 84.49

# 84.50 a user function call is a command argument list: argc really drops
run_sash 'fn f {
  array _=(@args)
  int n=$(len args)
  echo "argc=$n"
}
str p=""
f A ${p:~} B'
[[ $rc = 0 && $out = "argc=2" && -z $err ]]; chk 84.50

# 84.51 …and does not drop when the value is non-empty
run_sash 'fn f {
  array _=(@args)
  int n=$(len args)
  echo "argc=$n"
}
str p=Q
f A ${p:~} B'
[[ $rc = 0 && $out = "argc=3" && -z $err ]]; chk 84.51

# 84.52 an external command's argument list (the DD's first bullet)
run_sash 'str p=""
/bin/echo A ${p:~} B'
[[ $rc = 0 && $out = "A B" && -z $err ]]; chk 84.52

# ── DD#84 (DG, 2026-09-28): a runtime-variable argument count is meaningful
# only where the callee accepts any number. A splat and a `:~` elide each
# expand to 0..n tokens at run time, so a FIXED-arity callee — whose argc must
# be known at compile time — cannot be called with one, and a VARIADIC callee
# cannot have its floor starved by an empty one. SB5087.
#
# Before this rule both directions were wrong: an elide silently
# under-delivered into a fixed callee, and a splat was counted as the constant
# 1, so a 3-element array was rejected as "called with 1".

# 84.53 a `:~` elide into a fixed-arity callee (was: silent under-delivery)
run_sash 'fn f { str a=${args[0]}; str b=${args[1]}; echo "a=[$a] b=[$b]" }
str x=""
f one ${x:~}'
[[ $rc != 0 && $err == *SB5087* ]]; chk 84.53

# 84.54 a bare splat into a fixed-arity callee (was: false "called with 1")
run_sash 'fn f { str a=${args[0]}; str b=${args[1]}; echo "[$a][$b]" }
array q=(p d)
f @q'
[[ $rc != 0 && $err == *SB5087* ]]; chk 84.54

# 84.55 …and a splat that provably yields one is still an unknown count
run_sash 'fn f { str a=${args[0]}; str b=${args[1]}; echo "[$a][$b]" }
array q=(p d)
f @{q:-}'
[[ $rc != 0 && $err == *SB5087* ]]; chk 84.55

# 84.56 the count is not "1": a three-element array is rejected the same way
run_sash 'fn f { str a=${args[0]}; str b=${args[1]}; echo "[$a][$b]" }
array q=(p d x)
f @q'
[[ $rc != 0 && $err == *SB5087* ]]; chk 84.56

# 84.57 an empty bare splat cannot satisfy a variadic callee's floor
run_sash 'fn f { array _=(@args); str a=${args[0]}; echo "a=[$a]" }
array q=()
f @{q:~}'
[[ $rc != 0 && $err == *SB5087* ]]; chk 84.57

# 84.58 …nor can a `:~` elide
run_sash 'fn f { array _=(@args); str a=${args[0]}; echo "a=[$a]" }
str x=""
f ${x:~}'
[[ $rc != 0 && $err == *SB5087* ]]; chk 84.58

# 84.59 `@{a:-}` guarantees one element (2026-09-04 addendum), so it satisfies
run_sash 'fn f { array _=(@args); str a=${args[0]}; echo "a=[$a]" }
array q=()
f @{q:-}'
[[ $rc = 0 && $out = "a=[]" && -z $err ]]; chk 84.59

# 84.60 `@{a:?}` aborts on empty, so any path that continues delivers one
run_sash 'fn f { array _=(@args); str a=${args[0]}; echo "a=[$a]" }
array q=(z)
f @{q:?empty}'
[[ $rc = 0 && $out = "a=[z]" && -z $err ]]; chk 84.60

# 84.61 a fixed argument ahead of the splat satisfies the floor on its own
run_sash 'fn f { array _=(@args); str a=${args[0]}; echo "a=[$a]" }
array q=(z)
f one @{q:~}'
[[ $rc = 0 && $out = "a=[one]" && -z $err ]]; chk 84.61

# 84.62 floor 0 (no required index) accepts an empty splat — zero arguments
run_sash 'fn f { for y in @args; do echo "<$y>"; done }
array q=()
f @{q:~}'
[[ $rc = 0 && -z $out && -z $err ]]; chk 84.62

# 84.63 the rule is about USER functions: an external still elides
run_sash 'str x=""
/usr/bin/printf "[%s]" ${x:~}
echo ""'
[[ $rc = 0 && $out = "[]" && -z $err ]]; chk 84.63

# 84.64 …a varargs builtin still elides
run_sash 'str x=""
echo A ${x:~} B'
[[ $rc = 0 && $out = "A B" && -z $err ]]; chk 84.64

# 84.65 …and an array literal element still elides
run_sash 'str x=""
array b=(p ${x:~} q)
echo "n=$(len b)"'
[[ $rc = 0 && $out = "n=2" && -z $err ]]; chk 84.65

# 84.66 `: @args` must not promote a DD#84 optional index back to required —
# the same body without it accepts a zero-argument call, so this must too
run_sash 'fn f { array _=(@args); echo "[${args[0]:-}]" }
f'
[[ $rc = 0 && $out = "[]" && -z $err ]]; chk 84.66

# 84.67 …and the optional index still reads when it IS supplied
run_sash 'fn f { array _=(@args); echo "[${args[0]:-}]" }
f hi'
[[ $rc = 0 && $out = "[hi]" && -z $err ]]; chk 84.67

# ── The fixed portion is POSITIONAL (DG, 2026-09-28) ───────────────
# "a function can have both a fixed portion and a variadic one with the fixed
# met by discrete arguments as though there were no variadic component."
# Summing per-argument minimums is not enough: it accepts `f @e x` because
# 0 + 1 reaches a floor of 1, and then `${args[0]}` is `x` on an empty array
# and `e[0]` otherwise — a fixed read silently taking a different variable's
# value depending on an array length.

# 84.68 a splat BEFORE a fixed position is rejected, however many elements it
# has — nothing after a run-time length lands at a position you can count on
run_sash 'fn f { array _=(@args); echo "first=[${args[0]}]" }
array e=(q r)
f @e x'
[[ $rc != 0 && $err == *SB5087* ]]; chk 84.68

# 84.69 …and a `:~` elide before one, for the same reason
run_sash 'fn f { array _=(@args); echo "first=[${args[0]}]" }
str m=""
f ${m:~} x'
[[ $rc != 0 && $err == *SB5087* ]]; chk 84.69

# 84.70 a guaranteed splat covers only the positions its MINIMUM guarantees:
# `@{e:-W}` fixes position 0, so a floor of 2 is still unmet
run_sash 'fn f { array _=(@args); echo "[${args[0]}][${args[1]}]" }
array e=()
f @{e:-fallback} y'
[[ $rc != 0 && $err == *SB5087* ]]; chk 84.70

# 84.71 …and discrete arguments ahead of the splat satisfy the whole fixed
# portion, which then reads correctly whatever the array holds
run_sash 'fn f { array _=(@args); echo "[${args[0]}][${args[1]}] n=$(len args)" }
array e=(q r)
f a b @e'
[[ $rc = 0 && $out = "[a][b] n=4" && -z $err ]]; chk 84.71

# 84.72 a floor of 0 reads no fixed position, so order is irrelevant
run_sash 'fn f { array _=(@args); for v in @args; do echo "<$v>"; done }
array e=(q)
f @e x'
[[ $rc = 0 && $out = $'<q>\n<x>' && -z $err ]]; chk 84.72

# A skipped argument must not reserve a separator. Keep these values dynamic
# so constant folding cannot remove the elision before either backend sees it.
export SASH_ECHO_EMPTY="" SASH_ECHO_KEPT=kept SASH_ECHO_ZERO=0

run_sash 'str x=$(- getenv SASH_ECHO_EMPTY)
echo ${x:!~} tail'
[[ $rc = 0 && $out = tail && -z $err && -z $rerr ]]; chk 84.73

run_sash 'str x=$(- getenv SASH_ECHO_KEPT)
echo ${x:!~} tail'
[[ $rc = 0 && $out = "kept tail" && -z $err && -z $rerr ]]; chk 84.74

run_sash 'str x=$(- getenv SASH_ECHO_EMPTY)
echo ${x:!~} ${x:!~} tail'
[[ $rc = 0 && $out = tail && -z $err && -z $rerr ]]; chk 84.75

run_sash 'str x=$(- getenv SASH_ECHO_EMPTY)
str y=$(- getenv SASH_ECHO_KEPT)
echo ${x:!~} ${y:!~} tail'
[[ $rc = 0 && $out = "kept tail" && -z $err && -z $rerr ]]; chk 84.76

run_sash 'str x=$(- getenv SASH_ECHO_EMPTY)
echo ${x:!~} ${x:!~} >echo-empty'
bytes=$(od -An -tx1 echo-empty | tr -d ' \n')
[[ $rc = 0 && $bytes = 0a && -z $err && -z $rerr ]]; chk 84.77

run_sash 'str x=$(- getenv SASH_ECHO_EMPTY)
echo ${x:!~} ${x:!} tail'
[[ $rc = 0 && $out = " tail" && -z $err && -z $rerr ]]; chk 84.78

run_sash 'str x=$(- getenv SASH_ECHO_EMPTY)
echo ${x:!} ${x:!~} tail'
[[ $rc = 0 && $out = " tail" && -z $err && -z $rerr ]]; chk 84.79

run_sash 'str x=$(- getenv SASH_ECHO_ZERO)
echo ${x:!~} tail'
[[ $rc = 0 && $out = "0 tail" && -z $err && -z $rerr ]]; chk 84.80

run_sash_under 'str x=$(- getenv SASH_ECHO_EMPTY)
echo ${x:!~} tail | /bin/cat' \
    strace -qq -o echo-pipeline.log -e trace=process
[[ $rc = 0 && $out = tail && -z $err && -z $rerr ]] \
    && grep -Eq '(clone3?|fork|vfork)\(.*= [1-9][0-9]*$' echo-pipeline.log; chk 84.81

run_sash_under 'str x=$(- getenv SASH_ECHO_EMPTY)
str y=$(echo ${x:!~} tail)
echo "<$y>"' strace -qq -o echo-capture.log -e trace=process
[[ $rc = 0 && $out = "<tail>" && -z $err && -z $rerr ]] \
    && grep -q '^execve(' echo-capture.log \
    && ! grep -Eq '(clone3?|fork|vfork)\(' echo-capture.log; chk 84.82

# Fail only the first write, then let later writes succeed: neither join edge
# may erase the earlier failure, and a failed token still owns its separator.
run_sash_under 'str x=$(- getenv SASH_ECHO_EMPTY)
if echo before ${x:!~} tail { echo missed } else { echo caught }' \
    strace -qq -o echo-write.log -e trace=write -e inject=write:error=EIO:when=1
[[ $rc = 0 && $out = $' tail\ncaught' && -z $err && -z $rerr ]] \
    && grep -Eq '^write\(1, "before", 6\).*EIO.*INJECTED' echo-write.log; chk 84.83

run_sash_under 'str x=$(- getenv SASH_ECHO_KEPT)
if echo before ${x:!~} tail { echo missed } else { echo caught }' \
    strace -qq -o echo-write.log -e trace=write -e inject=write:error=EIO:when=1
[[ $rc = 0 && $out = $' kept tail\ncaught' && -z $err && -z $rerr ]] \
    && grep -Eq '^write\(1, "before", 6\).*EIO.*INJECTED' echo-write.log; chk 84.84

run_sash 'str x=$(- getenv SASH_ECHO_KEPT)
str y=$(echo ${x:!~} tail)
echo "<$y>"'
[[ $rc = 0 && $out = "<kept tail>" && -z $err && -z $rerr ]]; chk 84.85

# 84.87 replaces 84.86, whose `:;` forced the statement-list capture route
# (journal 521): a capture holds one producer (DD#139), so the echo producer
# is the one route left, and 84.85 and 84.87 pin its kept and skipped values.
run_sash 'str x=$(- getenv SASH_ECHO_EMPTY)
str y=$(echo ${x:!~} tail)
echo "<$y>"'
[[ $rc = 0 && $out = "<tail>" && -z $err && -z $rerr ]]; chk 84.87

# rq.* DD#77 rule 3 / DD#65 rule 3: an omitted or empty `:?` message
# generates one naming the source-level subject and the actual failure
# (task default-require-diagnostics). Each asserts the whole runtime stderr
# line after the program prefix, so a bare prefix or wrong reason fails.
run_sash 'str s=""; echo "${s:?}"'
[[ $rc = 1 && -z $out && -z $err && $rerr == *': s: required value is empty' && $rerr != *$'\n'* ]]; chk rq.1

run_sash "str s=\"\"; echo \"\${s:?''}\""
[[ $rc = 1 && -z $out && -z $err && $rerr == *': s: required value is empty' ]]; chk rq.2

run_sash 'str s=""; echo "${s:?custom text}"'
[[ $rc = 1 && -z $err && $rerr == *': custom text' && $rerr != *required* ]]; chk rq.3

run_sash 'array a=(x ""); echo "${a[1]:?}"'
[[ $rc = 1 && -z $err && $rerr == *': a[1]: required cell is empty or missing' ]]; chk rq.4

# A computed index is not evaluated again just to name the cell.
run_sash 'map m=(); str k=key; echo "${m[$k]:?}"'
[[ $rc = 1 && -z $err && $rerr == *': m[…]: required cell is empty or missing' ]]; chk rq.5

run_sash 'array a=(); /bin/echo @{a:?}'
[[ $rc = 1 && -z $out && -z $err && $rerr == *': a: required array is empty' ]]; chk rq.6

run_sash "array a=(); /bin/echo @{a:?''}"
[[ $rc = 1 && -z $err && $rerr == *': a: required array is empty' ]]; chk rq.7

run_sash 'array a=(k); map m=@{a:?}; echo "$(len m)"'
[[ $rc = 1 && -z $out && -z $err && $rerr == *': a: odd number of elements for map pairs' ]]; chk rq.8

run_sash 'str s=""; echo $(( ${s:?} + 1 ))'
[[ $rc = 1 && -z $out && -z $err && $rerr == *': s: required integer is empty' ]]; chk rq.9

# Non-numeric and out-of-range input is not described as empty.
run_sash 'array a=(x "12x"); echo $(( ${a[1]:?} + 1 ))'
[[ $rc = 1 && -z $err && $rerr == *': a[1]: value is not a valid integer' ]]; chk rq.10

run_sash "str s=\"-0x8000000000000001\"; echo \$(( \${s:?''} + 0 ))"
[[ $rc = 1 && -z $err && $rerr == *': s: value is out of the 64-bit integer range' ]]; chk rq.11

run_sash 'str s="42abc"; echo $(( ${s:?bad count} + 1 ))'
[[ $rc = 1 && -z $err && $rerr == *': bad count' && $rerr != *integer* ]]; chk rq.12

# The named conversion still accepts the whole DD#72 grammar, including MIN.
run_sash 'str s="-0x8000000000000000"; str t="0x10"; echo $(( ${s:?} + 0 )) $(( ${t:?} + 1 ))'
[[ $rc = 0 && $out = "-9223372036854775808 17" && -z $err && -z $rerr ]]; chk rq.13

run_sash 'function f { echo $(( ${1:?} + 1 )) }; f z'
[[ $rc = 1 && -z $err && $rerr == *': $1: value is not a valid integer' ]]; chk rq.14

# A function local is named as written, not by its compiler binding.
run_sash 'function f { str v=""; echo "${v:?}" }; f'
[[ $rc = 1 && -z $err && $rerr == *': v: required value is empty' ]]; chk rq.15

# DD128 routing is unchanged: ERR runs, then the diagnostic, status 1.
run_sash 'str s=""
ERR { - echo "err:$?" }
echo "${s:?}"'
[[ $rc = 1 && $out = "err:1" && -z $err && $rerr == *': s: required value is empty' ]]; chk rq.16

set -e
tally
