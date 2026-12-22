#!/bin/bash
# spec/scope.sh — DD#86 variable scope model. Phase 1: the `str` keyword
# (declares a string, meaningful-zero "", parallel to `int`), so a string
# global can be declared at top level without `=""`. Later phases (structural
# scope, no-shadowing, dead-variable rejection) extend this file.
set -eu
. common.sh
setup scope
set +e
plan=130
echo "1..$plan" >&3

# 86.1 `str s` with no initializer declares a string, meaningful-zero ""
run_sash 'str s
/bin/echo "[$s]"'
[[ $rc = 0 && $out = "[]" && -z $err ]]; chk 86.1

# 86.2 `str s = v` initializes
run_sash 'str s = hello
/bin/echo "$s"'
[[ $rc = 0 && $out = "hello" && -z $err ]]; chk 86.2

# 86.3 a `str` global is written frictionlessly from a function
run_sash 'str msg
fn set_msg { msg = hi }
set_msg
/bin/echo "$msg"'
[[ $rc = 0 && $out = "hi" && -z $err ]]; chk 86.3

# 86.4 a `str` global declared-then-appended
run_sash 'str s = ab
s += cd
/bin/echo "$s"'
[[ $rc = 0 && $out = "abcd" && -z $err ]]; chk 86.4

# 86.5 `str` parallels `int` — both declare without assignment (0 / "")
run_sash 'int n
str s
/bin/echo "n=$n s=[$s]"'
[[ $rc = 0 && $out = "n=0 s=[]" && -z $err ]]; chk 86.5

# 86.6 a str global read in one function, written in another (method pattern)
run_sash 'str state = start
fn advance { state = done }
fn show { /bin/echo "$state" }
show
advance
show'
[[ $rc = 0 && $out = $'start\ndone' && -z $err ]]; chk 86.6

# ── Phase 3: no shadowing (SB5049) ───────────────────────────────
# A typed re-declaration inside a function of a top-level global is a
# redeclaration error — a bare assignment writes the global instead.

# 86.7 `int` re-declaration of a global inside a function → SB5049
run_sash 'int x = 1
fn f { int x = 9; /bin/echo $x }
f'
[[ $rc != 0 && -z $out && $err == *SB5049* ]]; chk 86.7

# 86.8 `str` re-declaration of a global inside a function → SB5049
run_sash 'str s = hi
fn f { str s = bye; /bin/echo $s }
f'
[[ $rc != 0 && -z $out && $err == *SB5049* ]]; chk 86.8

# 86.9 `const` re-declaration of a global inside a function → SB5049
run_sash 'int g = 5
fn f { const int g = 9; /bin/echo $g }
f'
[[ $rc != 0 && -z $out && $err == *SB5049* ]]; chk 86.9

# 86.10 a bare assignment to a global inside a function is NOT a shadow
run_sash 'int n = 0
fn bump { n = $((n + 1)) }
bump
bump
/bin/echo "n=$n"'
[[ $rc = 0 && $out = "n=2" && -z $err ]]; chk 86.10

# 86.11 a typed declaration of a NEW (non-global) name inside a function is a
# fresh function-local — not a shadow
run_sash 'fn f { int y = 9; /bin/echo "y=$y" }
f'
[[ $rc = 0 && $out = "y=9" && -z $err ]]; chk 86.11

# 86.12 shadowing also caught for a collection type (`array`)
run_sash 'array a = (1 2)
fn f { array a = (3 4); /bin/echo ${a[0]} }
f'
[[ $rc != 0 && -z $out && $err == *SB5049* ]]; chk 86.12

# ── Phase 4: dead-variable rejection (SB5050) ────────────────────
# The dual of SB5031: a variable assigned but never read is an error.

# 86.13 a global assigned but never read → SB5050
run_sash 'int n = 5
/bin/echo hi'
[[ $rc != 0 && -z $out && $err == *SB5050* ]]; chk 86.13

# 86.14 a misspelled write target is caught from the write side (the DD#86
# `coutn` example): the typo'd local is assigned but never read
run_sash 'str count = "0"
fn inc { coutn = count }
inc
/bin/echo "$count"'
[[ $rc != 0 && -z $out && $err == *SB5050* ]]; chk 86.14

# 86.15 a read makes the variable live (no SB5050)
run_sash 'int n = 5
/bin/echo "n=$n"'
[[ $rc = 0 && $out = "n=5" && -z $err ]]; chk 86.15

# 86.16 `: $v` acknowledges a deliberately-unused write (DD#81 idiom) — a read
run_sash 'int n = 5
_=$n
/bin/echo ok'
[[ $rc = 0 && $out = "ok" && -z $err ]]; chk 86.16

# 86.17 an unused `for` loop variable is dead (DG: for-vars are ordinary vars)
run_sash 'for i in 1 2 3; do /bin/echo hi; done'
[[ $rc != 0 && $err == *SB5050* ]]; chk 86.17

# 86.18 a read `for` loop variable is live
run_sash 'for i in 1 2 3; do /bin/echo "$i"; done'
[[ $rc = 0 && $out = $'1\n2\n3' && -z $err ]]; chk 86.18

# 86.19 a global written in one function and read in another is live (the
# method pattern — a program-wide read counts)
run_sash 'str state = ""
fn set_it { state = hi }
fn show { /bin/echo "$state" }
set_it
show'
[[ $rc = 0 && $out = "hi" && -z $err ]]; chk 86.19

# 86.20 dead-var yields to a more-specific error: a tainted unread copy still
# reports the taint (SB5020), not SB5050 (DG: more-specific error wins)
run_sash 'y = $(- getenv HOME)
z = $y'
[[ $rc != 0 && -z $out && $err == *SB5020* ]]; chk 86.20

# ── DD#86: every function is called (SB5116) ─────────────────────
# DG, 2026-12-20: "uncalled functions should simply be rejected like unused
# variables"; 2026-12-22, reachability. A function must be reached by calls
# from the top level, EXIT or ERR. Reachability follows call sites, not
# control flow, so a call that never runs still counts; there is no escape
# hatch.

# 86.87 a function nothing calls → SB5116 at its `fn`, naming it
run_sash 'echo hi
fn f { echo f }'
[[ $rc != 0 && -z $out \
   && $err == *'2:1: error [SB5116] function `f` is never called'*'Call `f`, or remove it'* \
   && $(grep -oE 'SB[0-9]{4}' <<< "$err" | sort -u) = SB5116 ]]; chk 86.87

# 86.88 a self tail call does not reach the function that makes it
run_sash 'fn countdown { if (( ${1:-0} > 0 )) { return countdown $(( ${1:-0} - 1 )) } }
echo hi'
[[ $rc != 0 && -z $out \
   && $err == *'1:1: error [SB5116] function `countdown` is never called except by itself'* \
   && $(grep -oE 'SB[0-9]{4}' <<< "$err" | sort -u) = SB5116 ]]; chk 86.88

# 86.89 a call from an unreached function reaches nothing: both are refused,
# and the callee's message names the caller that would have reached it
run_sash 'fn helper { echo help }
fn caller { helper }
echo hi'
[[ $rc != 0 && -z $out \
   && $err == *'1:1: error [SB5116] function `helper` is called only by `caller`, which is never reached itself'*'Call `helper` from a reached function, or remove it'*'2:1: error [SB5116] function `caller` is never called'* \
   && $(grep -c SB5116 <<< "$err") = 2 \
   && $(grep -oE 'SB[0-9]{4}' <<< "$err" | sort -u) = SB5116 ]]; chk 86.89

# 86.90 every unreached caller is named, and each function is refused once
run_sash 'fn shared { echo s }
fn first { shared }
fn second { shared }
echo hi'
[[ $rc != 0 && -z $out \
   && $err == *'1:1: error [SB5116] function `shared` is called only by `first`, `second`, which are never reached themselves'* \
   && $err == *'2:1: error [SB5116] function `first` is never called'*'3:1: error [SB5116] function `second` is never called'* \
   && $(grep -c SB5116 <<< "$err") = 3 \
   && $(grep -oE 'SB[0-9]{4}' <<< "$err" | sort -u) = SB5116 ]]; chk 86.90

# 86.91 a word that merely spells a function's name is not a call: an argument
# to echo, or an intrinsic's data operand
run_sash 'fn f { echo f }
fn need -> int { return 1 }
echo f
echo $(( (strlen need) ))'
[[ $rc != 0 && -z $out \
   && $err == *'1:1: error [SB5116] function `f` is never called'*'2:1: error [SB5116] function `need` is never called'* \
   && $(grep -c SB5116 <<< "$err") = 2 \
   && $(grep -oE 'SB[0-9]{4}' <<< "$err" | sort -u) = SB5116 ]]; chk 86.91

# 86.92 EXIT and ERR bodies are roots: a call there reaches its function, even
# when the handler (here ERR) never runs
run_sash 'fn greet { echo hi }
fn farewell { echo bye }
fn oops { echo oops }
EXIT { farewell }
ERR { oops }
greet'
[[ $rc = 0 && $out = $'hi\nbye' && -z $err && -z $rerr ]]; chk 86.92

# 86.93 reachability follows call sites, not control flow: a call under
# `if false`, or after `exit`, still counts
run_sash 'fn never { echo never }
fn late { echo late }
if false { never }
echo early
exit 0
late'
[[ $rc = 0 && $out = early && -z $err && -z $rerr ]]; chk 86.93

# 86.94 value forms call: a bare int function or a paren group in arithmetic,
# a capture, and an isolating `$(exec f)`
run_sash 'fn three -> int { return 3 }
fn four -> int { return 4 }
fn word { echo word }
fn iso { echo iso }
int n=$(( three + (four) ))
str w=$(word)
str s=$(exec iso)
echo "$n $w ${s:!}"'
[[ $rc = 0 && $out = "7 word iso" && -z $err && -z $rerr ]]; chk 86.94

# 86.95 statement forms call: background, pipeline stage, `-` discard, `if`
# condition, and a `return` tail call from a reached function
run_sash 'fn worker { echo worker }
fn stage { echo stage }
fn fails { return 1 }
fn probe { return 0 }
fn inner { return 0 }
fn outer { return inner }
worker &
- wait
stage | /bin/cat
- fails
if probe { echo probed }
- outer
echo done'
[[ $rc = 0 && $out = $'worker\nstage\nprobed\ndone' && -z $err && -z $rerr ]]; chk 86.95


# ═══════════════ DD#98: `_` is the don't-care binder ═══════════════
# Discarding a value used to require satisfying two rules at once — DD#86's
# dead-variable gate (SB5050: every variable must be read) and DD#24 taint (a
# read target is tainted, so any use needs attest). The documented escape
# hatch `: $v` is itself a *use*, so on a standalone `read` it hit the SSA
# taint backstop; the only thing that compiled was `attest a p?` — asserting a
# property of a value you are explicitly throwing away.
# `_` is write-only: exempt from SB5050, unobservable (so taint-safe by
# construction), repeatable, and reading it in ANY form is SB5056.

# dc.1 a `_` read target needs no acknowledgment and no attest. (DD#99 stage 6
# removed multi-target read, so the binder list this used is gone; `_` is
# unchanged and still valid wherever a binder appears.)
run_sash '/usr/bin/printf "xx\n" | read _
echo "ok"'
[[ $rc = 0 && $out = "ok" && -z $err ]]; chk dc.1

# dc.2 `_` still BINDS — the array is filled and discarded, not skipped
run_sash 'echo "aa bb cc" | read _
echo "ok"'
[[ $rc = 0 && $out = "ok" && -z $err ]]; chk dc.2

# dc.3 `_` may repeat — two binders in one program, each independently bound
# and discarded. (It used to repeat within a single multi-target read binder
# list; DD#99 stage 6 removed that form, so repetition is shown across
# binders instead.)
run_sash 'array a=(p q)
for _ in @a { echo tick }
for _ in @a { echo tock }
echo "ok"'
[[ $rc = 0 && $out = $'tick\ntick\ntock\ntock\nok' && -z $err ]]; chk dc.3

# dc.4 reading `$_` is an error — this is what makes the taint exemption safe
# rather than a laundering hole (`read _ x; y=$_` must not work)
run_sash 'echo "aa bb" | read _
echo "$_"'
[[ $rc != 0 && -z $out && $err == *SB5056* ]]; chk dc.4

# dc.5 …in the braced form too
run_sash 'echo "aa bb" | read _
echo "${_}"'
[[ $rc != 0 && -z $out && $err == *SB5056* ]]; chk dc.5

# dc.6 …as a subscript cell
run_sash 'echo "aa" | readline _
echo "${_[0]}"'
[[ $rc != 0 && -z $out && $err == *SB5056* ]]; chk dc.6

# dc.7 …and as a splat
run_sash 'array _=(a b)
/bin/echo @_'
[[ $rc != 0 && -z $out && $err == *SB5056* ]]; chk dc.7

# dc.8 an unused `for` variable named `_` is not dead
run_sash 'for _ in a b { echo hi }'
[[ $rc = 0 && $out = "hi
hi" && -z $err ]]; chk dc.8

# dc.9 a plain assignment to `_` discards a tainted capture, no attest needed
run_sash '_=$(/usr/bin/printf "secret")
echo done'
[[ $rc = 0 && $out = "done" && -z $err ]]; chk dc.9

# dc.10 an `_` attest-all binder is exempt from "validate BOTH key and value" —
# discarding the key is the point
run_sash 'map m=([A]=1 [B]=2)
attest _ v in m [[ -n $v ]]
echo ${m[A]}'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk dc.10

# dc.11 an ordinary `_`-PREFIXED name is unaffected — still a real variable,
# still subject to SB5050
run_sash 'int _n = 5
/bin/echo ok'
[[ $rc != 0 && $err == *SB5050* ]]; chk dc.11

# dc.12 …and reads normally when it is read
run_sash 'int _n = 5
/bin/echo "n=$_n"'
[[ $rc = 0 && $out = "n=5" && -z $err ]]; chk dc.12

# dc.13 the SB5056 message names the binder and says why
run_sash 'echo "a" | readline _
echo "$_"'
[[ $rc != 0 && $err == *SB5056* && $err == *"cannot be read"* && $err == *"care binder"* ]]; chk dc.13

# dc.14 a BARE `_` in arithmetic is a read too. It is an `ArithExpr::Var`, not
# an expansion, so the expression walkers never surfaced it — it was caught
# only by the taint backstop, with no SB code and no explanation.
run_sash 'echo "1 2" | read _ x
attest x p?
(( y = _ ))
echo "$y $x"'
[[ $rc != 0 && -z $out && $err == *SB5056* ]]; chk dc.14

# dc.15 …and in a value-position `$(( … ))`
run_sash 'echo "1 2" | read _ x
attest x p?
y=$(( _ + 1 ))
echo "$y $x"'
[[ $rc != 0 && -z $out && $err == *SB5056* ]]; chk dc.15

# 86.21 `=`-leading word after a command is an argument, not an assignment.
# `=` binds as assignment only glued-both (`x=5`) or spaced-both (`msg = hi`);
# spaced-left/glued-right is a plain word, as in bash.
run_sash 'echo =a'
[[ $rc = 0 && $out = "=a" && -z $err ]]; chk 86.21

# 86.22 glued assignment still binds
run_sash 'int x=5
echo $x'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk 86.22

# 86.23 DD#100 supersedes the old reading here: at a *user-function* call a
# `=`-leading word is a collection argument, not a plain word. `nums` is not a
# collection, so it is SB5066. (86.21's `echo =a` is a builtin and still a
# plain word; `f "=nums"` still passes the literal — see collparam.sh 100.21.)
run_sash 'fn f { echo ${args[0]} }
f =nums'
[[ $rc != 0 && -z $out && $err == *SB5066* ]]; chk 86.23

# 86.24 spaced-both at command position is still the DD#86 write -- which is
# what the diagnostic proves: the target is `echo`, and DD#125 reserves it, so
# this is SB5092 rather than the SB5011 an ordinary command would get
run_sash 'echo = a'
[[ $rc != 0 && -z $out && $err == *SB5092* && $err == *'`echo`'* ]]; chk 86.24

# ── DD#86 (2026-09-11): `const` in a loop body, and `fn` placement ──────────

# 86.25 SB5072: DD#86 rejected loop-variable auto-scoping, so a loop body
# introduces no scope. A `const` there is one binding re-executed — a const
# reassigned. It was already rejected, but only by the spanless SSA backstop
# (reported at 1:1); this pins the deliberate, spanned rejection.
run_sash 'int n=0
while (( n < 2 )) {
  (( n = n + 1 ))
  const r="x"
  echo "$r"
}'
[[ $rc != 0 && -z $out && $err == *SB5072* ]]; chk 86.25

# 86.26 same for `for` — the static form unrolls, so the repeated binding is
# literal there
run_sash 'for i in 1 2 { const r="x"; echo "$r" }'
[[ $rc != 0 && -z $out && $err == *SB5072* ]]; chk 86.26

# 86.27 the diagnostic is spanned — not the 1:1 backstop it used to be
run_sash 'for i in 1 2 { const limit="x"; echo "$limit" }'
[[ $rc != 0 && $err != *:1:1:* && $err == *SB5072* ]]; chk 86.27

# 86.28 control: declaring the const BEFORE the loop is the fix, and works
run_sash 'const r="x"
for i in 1 2 { echo "$r$i" }'
[[ $rc = 0 && $out = "x1
x2" && -z $err ]]; chk 86.28

# 86.29 control: a non-const binding in a loop body is unaffected
run_sash 'for i in 1 2 { str r = "x"; echo "$r$i" }'
[[ $rc = 0 && $out = "x1
x2" && -z $err ]]; chk 86.29

# 86.30 control: a `const` inside a *function* body is still fine — a function
# body is entered once per call, not re-executed in place. (This is the case
# DD#86 phase 2 had to fix when `readonly_vars` leaked across the two-pass
# function lowering; it must stay fixed.)
run_sash 'fn f { const r="x"; echo "$r" }
f'
[[ $rc = 0 && $out = "x" && -z $err ]]; chk 86.30

# --- 86.31-86.38: SB5049 same-scope redeclaration -----------------------
# DD#86 gives one name one declaration per scope. SB5049 used to enforce only
# the CROSS-scope half (a typed declaration inside a function of a top-level
# global), so at top level a name could be declared twice, have its type
# changed, or silently acquire `const`. Journal 310.

# 86.31 the same declaration twice in one scope
run_sash 'str x="a"
str x="b"
echo "$x"'
[[ $rc != 0 && -z $out && $err == *SB5049* ]]; chk 86.31

# 86.32 a redeclaration that CHANGES the type. This was the worst of the
#       accepted cases: the variable's contract changed with no diagnostic.
run_sash 'str x="a"
int x=1
echo "$x"'
[[ $rc != 0 && -z $out && $err == *SB5049* ]]; chk 86.32

# 86.33 a redeclaration that ACQUIRES const — a mutable variable becoming
#       immutable partway down the file, silently.
run_sash 'str x="a"
const x="b"
echo "$x"'
[[ $rc != 0 && -z $out && $err == *SB5049* ]]; chk 86.33

# 86.34 control: two SIBLING functions may each declare the same name. These
#       are genuinely different scopes; forbidding redeclaration "regardless
#       of scope" would have broken this.
run_sash 'fn f { str x="a"; echo "$x" }
fn g { str x="b"; echo "$x" }
f
g'
[[ $rc = 0 && $out = "a
b" && -z $err ]]; chk 86.34

# 86.35 control: a `for` variable is not a declaration, so repeating one is
#       untouched by the rule.
run_sash 'for x in 1 2 { echo "$x" }
for x in 3 4 { echo "$x" }'
[[ $rc = 0 && $out = "1
2
3
4" && -z $err ]]; chk 86.35

# 86.36 control: one declaration introducing two DISTINCT names is not a
#       redeclaration (the check is per name, not per statement).
run_sash 'str a="1" b="2"
echo "$a$b"'
[[ $rc = 0 && $out = "12" && -z $err ]]; chk 86.36

# The top level and terminal handlers are ONE scope — handler declarations
#       are globals — so a name declared in both is declared twice.
run_sash 'str x="a"
echo "$x"
EXIT { str x="b" }'
[[ $rc != 0 && -z $out && $err == *SB5049* ]]; chk h128.86.37

# 86.38 control flow has no scope of its own (DD#86), so two branches each
#       declaring the same name are two declarations of one global, not two
#       locals. Declare once above the `if` and assign in the branches.
run_sash 'str c="y"
if [[ $c == y ]] { str x="a" } else { str x="b" }
echo "$x"'
[[ $rc != 0 && -z $out && $err == *SB5049* ]]; chk 86.38

# ── DD#86: a binding fixes a variable's type ──────────────────────────────
# A `for` header BINDS its variable exactly as an assignment does, and a
# variable does not change type. Both rules were unenforced: `for` was never
# type-checked at all, and a declaration was collected program-wide so it
# reached BACKWARDS and retyped reads above it.

# 86.39 the bug: a loop over string words into an `int` variable was accepted
#       and silently bound 0 each iteration, while the equivalent bare
#       assignment `x=hello` was SB4030.
run_sash 'int x=5
for x in a b {
  echo "$x"
}'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 86.39

# 86.40 same through a splat: the items come from a string array. Since
#       DD#134 a collection loop binds each element as `x=${a[K]}` does, and
#       its diagnostic says so (134.11 is the other direction).
run_sash 'int x=5
array a=(p q)
for x in @a {
  echo "$x"
}'
[[ $rc != 0 && -z $out && $err == *'3:10: error [SB4030] cannot bind string elements of `a` to int loop variable `x` — a collection loop binds each element as `x=${a[K]}` does'* ]]; chk 86.40

# 86.41 and inside a function, where the declaration is a local.
run_sash 'fn f {
  int n=5
  for n in a b {
    echo "$n"
  }
}
f'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 86.41

# 86.42 DG: "if I declare a variable and then use that in the for loop, it
#       should work using the existing variable." Types agree, so it does —
#       and the binding survives the loop.
run_sash 'str t="z"
for t in a b {
  echo "$t"
}
echo "after=$t"'
[[ $rc = 0 && $out == "a
b
after=b" && -z $err ]]; chk 86.42

# 86.43 an `int` loop variable over numeric literals is a type match.
run_sash 'int x=5
for x in 1 2 {
  echo "$x"
}'
[[ $rc = 0 && $out == "1
2" && -z $err ]]; chk 86.43

# 86.44 the common case — an undeclared loop variable — is introduced by the
#       header as a string, because a word list binds words.
run_sash 'for i in a b {
  echo "$i"
}'
[[ $rc = 0 && $out == "a
b" && -z $err ]]; chk 86.44

# 86.45 a `str` loop variable takes numeric words: storing "1" in a string is
#       not a type change, exactly as `s=42` on a `str` is not.
run_sash 'str s="q"
for s in 1 a {
  echo "$s"
}'
[[ $rc = 0 && $out == "1
a" && -z $err ]]; chk 86.45

# 86.46 DG: "if another loop uses a variable from the prior loop, it should
#       work." Untyped loop variables are strings, so differing item shapes
#       are not a type change.
run_sash 'for y in 1 2 {
  echo "$y"
}
for y in a b {
  echo "$y"
}'
[[ $rc = 0 && $out == "1
2
a
b" && -z $err ]]; chk 86.46

# 86.47 the retroactive-retype bug (SB5082). This printed `0` then `7`: the
#       declaration below reached back and retyped the read above it, so the
#       program reported a value it never wrote.
run_sash 'x=hello
echo "$x"
int x=7
echo "$x"'
[[ $rc != 0 && -z $out && $err == *SB5082* ]]; chk 86.47

# 86.48 the same with a numerically-valid value, which is why it hid: this
#       printed `5` then `7` and looked correct.
run_sash 'x=5
echo "$x"
int x=7
echo "$x"'
[[ $rc != 0 && -z $out && $err == *SB5082* ]]; chk 86.48

# 86.49 `(( x = 7 ))` introduces an int by assignment, so a later `str`
#       declaration is the same retype. This printed `7` then `0`.
run_sash '(( x = 7 ))
echo "$x"
str x="a"
echo "$x"'
[[ $rc != 0 && -z $out && $err == *SB5082* ]]; chk 86.49

# 86.50 a `for` header binds, so it introduces the name too.
run_sash 'for z in 1 2 {
  echo "$z"
}
int z=7
echo "$z"'
[[ $rc != 0 && -z $out && $err == *SB5082* ]]; chk 86.50

# 86.51 the legal order is unaffected: declare, then assign.
run_sash 'int x=5
x=7
echo "$x"'
[[ $rc = 0 && $out = "7" && -z $err ]]; chk 86.51

# 86.52 a name introduced by assignment and never declared stays legal — a
#       variable may still be instantiated by assignment.
run_sash 'x=hello
echo "$x"'
[[ $rc = 0 && $out = "hello" && -z $err ]]; chk 86.52

# 86.53 `(( x = 7 ))` yields a genuine int, usable in arithmetic. This is the
#       way to introduce an int without a declaration.
run_sash '(( x = 7 ))
echo "$(( x + 1 ))"'
[[ $rc = 0 && $out = "8" && -z $err ]]; chk 86.53

# 86.54 a bare assignment instantiates a STRING, which is why a later `int`
#       declaration is a type change: arithmetic on it is SB4030.
run_sash 'x=5
echo "$(( x + 1 ))"'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 86.54

# 86.55 scope still bounds the rule — an assignment in one function does not
#       stop another function declaring that name.
run_sash 'fn f {
  y=1
  echo "$y"
}
fn g {
  int y=2
  echo "$y"
}
f
g'
[[ $rc = 0 && $out == "1
2" && -z $err ]]; chk 86.55

# 86.56 a word-list loop variable is a STRING, so using it bare in arithmetic
#       is SB4030 exactly as `x=10; (( sum += x ))` is. This was accepted
#       before only because such a variable had no type at all — cf.f5 relied
#       on it, and was rewritten to the arithmetic header (DG, 2026-09-17).
run_sash 'int sum=0
for x in 10 20 30 {
  (( sum += x ))
}
echo "$sum"'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 86.56

# 86.57 the escape hatch SB4030 names works here like anywhere else: a
#       string→int conversion carrying a disposition is legal.
run_sash 'int sum=0
for x in 10 20 30 {
  (( sum += ${x:-0} ))
}
echo "$sum"'
[[ $rc = 0 && $out = "60" && -z $err ]]; chk 86.57

# 86.58 and the arithmetic header binds a genuine int, needing no disposition.
#       Nothing is lost: the word-list header is for words, this one is for
#       numbers.
run_sash 'int sum=0
for (( i = 10; i < 40; i += 10 )) {
  (( sum += i ))
}
echo "$sum"'
[[ $rc = 0 && $out = "60" && -z $err ]]; chk 86.58

# ── A name does not change type, and the bulk binders are bound by that ──
# DD#86: "a name's type is fixed at its first introduction, whether that is a
# declaration or a binding." `read`/`argv`/3-arg `match`|`matchall` introduce
# a collection, so pointing one at a name already bound as a scalar is a
# rebinding and must be refused. It used to be accepted, which is how a
# `SashTable*` ended up in a scalar slot (see types.sh 75.101); over an `int`
# target it was a compiler ICE.

# 86.59 a declared `str` cannot be refilled as a collection
run_sash 'str x=hi
/bin/echo $x
read x'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 86.59

# 86.60 an `int` target — this one ICEd ("expected string var, got int")
run_sash 'int x=1
/bin/echo $x
read x'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err != *ICE* ]]; chk 86.60

# 86.61 a bare assignment binds the type just as a declaration does
run_sash 'x=hi
/bin/echo $x
argv x'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 86.61

# 86.62 so does a `for` header (the third non-declaring binder)
run_sash 'for x in a b { /bin/echo $x }
read x'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 86.62

# 86.63 the 3-argument `match` capture target is bound by the same rule
run_sash 'str x=hi
/bin/echo $x
match "abc" "b" x'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 86.63

# Filling a declared collection preserves its type and appends after its data.
run_sash 'array x=(a)
argv x
attest e in x [[ -n $e ]]
echo "${x[2]}"' p q
[[ $rc = 0 && $out = "p" && -z $err ]]; chk fillmig.19

# 86.65 control: two bulk binders on one name agree on the type. Each fill is
# attested before the next appends (DD#128 rule 9).
run_sash 'argv x
attest e in x [[ -n $e ]]
argv x
attest e in x [[ -n $e ]]
echo "${x[1]}"' p q
[[ $rc = 0 && $out = "p" && -z $err ]]; chk 86.65

# ── A capture is not a subshell: `$(f)`'s writes persist ──
# DG, 2026-09-28: "sash doesn't have subshells - so changes to globals, for
# example, survive unless a fork is required". The compiler once synthesised a
# save/restore around a capture body. That contradicted DD#86 (a global is
# frictionlessly writable from anywhere) and contradicted `$(f)`, where `f`'s
# write to a global always survived; the save set was not total either, so a
# subscript write escaped it anyway. 86.66-86.70 pinned the anonymous-function
# body that replaced it, which DD#139 retired in turn: a capture holds one
# producer and has exactly that producer's effects (rule 4). `$(f)` runs `f` in
# this process, so its writes persist (rule 5); `$(exec f)` is the explicit
# fork (rule 6). These are deliberate bash divergences.

# 86.85 a captured function's write to an existing global persists
run_sash 'str x=one
fn f { x=two; echo hi }
str s=$(f)
echo "$s $x"'
[[ $rc = 0 && $out = "hi two" && -z $err ]]; chk 86.85

# 86.86 so does its subscript write to a global collection
run_sash 'array a=(one)
fn f { a[0]=two; echo hi }
str s=$(f)
echo "$s ${a[0]}"'
[[ $rc = 0 && $out = "hi two" && -z $err ]]; chk 86.86

# ── One binding, one introduction: the validator sees the resolver's scope ──
# The resolver binds names position-independently: a global is every name main
# introduces by ANY binder (DD#86 rule 1).
# SB5049 and SB5082 each kept a private, narrower idea of the same scope, so
# the type checker was handed two introductions of one binding. Where their
# types differed it panicked ("checked binding cannot change type"); where they
# agreed it silently merged a "local" into the enclosing variable. 86.74-86.82
# pinned the same for a capture body's own scope, which DD#139 retired: a
# capture binds nothing. Hoisted into a function, their declarations of a
# global are SB5049, as in 86.71-86.73.

# 86.71 a global introduced by a fill. The old global list held only
#       declarations and assignments, so this function's `array a` WAS the
#       global: it replaced main's `argv` elements, and main printed 1.
run_sash 'fn f {
  array a=(x)
  echo "f:$(len a)"
}
argv a
f
echo "main:$(len a)"' p q
[[ $rc != 0 && -z $out && $err == *SB5049* \
   && $err == *'cannot redeclare global `a` inside a function'* ]]; chk 86.71

# 86.72 a global introduced by a reader target: the function's `int` met the
#       collection, and the type checker panicked.
run_sash 'fn f {
  int n=7
}
f
/usr/bin/printf "%s\n" 5 | read n
echo "$(len n)"'
[[ $rc != 0 && -z $out && $err == *SB5049* \
   && $err == *'cannot redeclare global `n` inside a function'* ]]; chk 86.72

# 86.73 a global introduced by a `for` header: the function overwrote the
#       loop variable, printing `f:x m:x` twice.
run_sash 'fn f {
  str i=x
  echo "f:$i"
}
for i in 1 2 {
  f
  echo "m:$i"
}'
[[ $rc != 0 && -z $out && $err == *SB5049* \
   && $err == *'cannot redeclare global `i` inside a function'* ]]; chk 86.73

# 86.83 every binder is an introduction for SB5082, not only an attest
#       conversion: a `readline` target followed by `int` was an ICE under
#       --no-taint (SB5020 first with taint on) ...
printf 'l1\n' > 86.lines
run_sash 'readline s < 86.lines
echo "$s"
int s=3
echo "$s"'
[[ $rc != 0 && -z $out && $err == *SB5082* \
   && $err == *'earlier binding (line 1)'* ]]; chk 86.83

# 86.84 ... and a fill followed by a declaration silently reset the filled
#       array, printing 3 (the program name, p and q) and then 1.
run_sash 'argv a
echo "$(len a)"
array a=(z)
echo "$(len a)"' p q
[[ $rc != 0 && -z $out && $err == *SB5082* \
   && $err == *'earlier binding (line 1)'* ]]; chk 86.84

# ---- DD#125: a name the compiler already understands is not the user's ----
# The reserved set is keywords + BuiltinCmd names + INTRINSICS. Three groups,
# three spellings of the same error, so each group gets both a variable and a
# non-variable binding form.

# 125.1 a keyword as a variable. `in` is contextual -- it lexes as an ordinary
# word outside a `for`, so this used to compile.
run_sash 'int in=5; echo $(( in ))'
[[ $rc != 0 && -z $out && $err == *SB5092* && $err == *'`in`'* ]]; chk 125.1

# 125.2 the other contextual keyword
run_sash 'int do=5; echo $(( do ))'
[[ $rc != 0 && -z $out && $err == *SB5092* ]]; chk 125.2

# 125.3 a statement builtin as a variable
run_sash 'int cd=5; echo $(( cd ))'
[[ $rc != 0 && -z $out && $err == *SB5092* && $err == *'`cd`'* ]]; chk 125.3

# 125.4 a value intrinsic as a variable -- the case that motivated the rule:
# `$(( (status) ))` gave the intrinsic while `$status` gave the variable
run_sash 'int status=5; echo $(( status ))'
[[ $rc != 0 && -z $out && $err == *SB5092* ]]; chk 125.4

# 125.5 a value intrinsic as a function name. Before DD#125 this program had
# two answers for `getpid` depending on which call syntax was used.
run_sash 'fn getpid -> int { return 42 }
int n=$(getpid)
echo $n'
[[ $rc != 0 && -z $out && $err == *SB5092* && $err == *'`getpid`'* ]]; chk 125.5

# 125.6 a value builtin as a function name
run_sash 'fn sub { : }
echo hi'
[[ $rc != 0 && -z $out && $err == *SB5092* ]]; chk 125.6

# 125.7 a `for` variable
run_sash 'array a=(1 2)
for len in @a { echo $len }'
[[ $rc != 0 && -z $out && $err == *SB5092* && $err == *'`len`'* ]]; chk 125.7

# 125.8 a read target binds a name, so it is covered too
run_sash 'readline echo
echo $echo'
[[ $rc != 0 && -z $out && $err == *SB5092* && $err == *'`echo`'* ]]; chk 125.8

# 125.9 a collection declaration
run_sash 'array keys=(1 2); echo $(len keys)'
[[ $rc != 0 && -z $out && $err == *SB5092* && $err == *'`keys`'* ]]; chk 125.9

# 125.10 a map declaration
run_sash 'map join=([k]=v); echo ${join[k]}'
[[ $rc != 0 && -z $out && $err == *SB5092* ]]; chk 125.10

# 125.11 a bare assignment, not just a typed declaration
run_sash 'random=5
echo $random'
[[ $rc != 0 && -z $out && $err == *SB5092* ]]; chk 125.11

# 125.12 the reservation reaches inside a function body, not just the top level
run_sash 'fn f { int argc=3; echo $(( argc )) }
f'
[[ $rc != 0 && -z $out && $err == *SB5092* && $err == *'`argc`'* ]]; chk 125.12

# 125.13 SB5092 must not MASK a better diagnostic. `read -a arr -d :` is a
# four-argument `read` (DD#99 gave the family no flags), so SB5057 owns it;
# the target extractor hands SB5092 the `-d` flag's argument `:`. Reported
# from the earlier batch, SB5092 suppressed the arity error and asked the
# user to rename a delimiter.
run_sash 'array arr=(); read -a arr -d :'
[[ $rc != 0 && -z $out && $err == *SB5057* ]]; chk 125.13

# 125.14 an ordinary name that merely CONTAINS a reserved one is unaffected --
# the check is whole-name, not substring
run_sash 'int status_code=5; int cdx=2; echo $(( status_code + cdx ))'
[[ $rc = 0 && $out = "7" && -z $err ]]; chk 125.14

# 125.15 and a reserved name is still usable as a plain word argument -- the
# rule is about BINDING a name, not mentioning one
run_sash 'echo status len wait cd'
[[ $rc = 0 && $out = "status len wait cd" && -z $err ]]; chk 125.15

# --- SB5093: reading a reserved name (DG 2026-10-09) ---
#
# DD#125 created a dead end the day it landed. SB5031's advice is "assign it
# first, or write ${x:-DEFAULT}", and SB5092 rejects the assignment *because*
# the compiler owns the name — a rule satisfiable only by breaking another
# rule. The read side now answers for itself, and the advice differs by what
# the name denotes.

# 125.16 an int intrinsic names the capture AND the bare arithmetic word
run_sash 'echo $getpid'
[[ $rc != 0 && -z $out && $err == *SB5093* && $err == *"is a sash intrinsic"* ]]; chk 125.16

# 125.17 a keyword is not a variable either -- `in` and `do` lex as words
run_sash 'echo $do'
[[ $rc != 0 && -z $out && $err == *SB5093* && $err == *"sash keyword"* ]]; chk 125.17

# 125.18 the `${x:-…}` opt-out does NOT apply: this is not an intentional
#        default, it is a read of a name that can never be bound, and it
#        quietly produced the default
run_sash 'echo ${getpid:-5}'
[[ $rc != 0 && -z $out && $err == *SB5093* ]]; chk 125.18

# 125.19 a statement builtin denotes no value at all
run_sash 'echo $echo'
[[ $rc != 0 && -z $out && $err == *SB5093* && $err == *"sash command"* ]]; chk 125.19

# 125.20 a string intrinsic is advised to its capture form, not to `$(( ))`
run_sash 'echo $getcwd'
[[ $rc != 0 && -z $out && $err == *SB5093* && $err == *"capture it with"* ]]; chk 125.20

# 125.21 the splat read has the same dead end -- `array keys=(…)` is SB5092
run_sash 'for x in @keys { echo $x }'
[[ $rc != 0 && -z $out && $err == *SB5093* ]]; chk 125.21

# 125.22 the BINDING half of SB5092 is the first gate in the compiler, so a
#        clash reports its cause alone. Bind `status` and the DD#125 desugar
#        reads a bare `status` as the intrinsic, whose SB5012 availability
#        error is an artifact of the clash rather than a second fault. This
#        pins the ordering: before the split, SB5012 masked SB5092 entirely.
run_sash 'int status=5
echo $(( status ))'
[[ $rc != 0 && -z $out && $err == *SB5092* && $err != *SB5012* ]]; chk 125.22

# 125.23 a DD#61 attest predicate binder binds a name too. It compiled, and
#        the predicate's `$getpid` read the binder.
run_sash 'array a=(1 2)
attest getpid in a [[ -n $getpid ]]'
[[ $rc != 0 && -z $out && $err == *':2:1: error [SB5092]'* \
   && $err == *'cannot also be a predicate binder (DD#125)'* ]]; chk 125.23

# 125.24 `unset` names the owner instead of advising `status=""` (SB5092)
run_sash 'unset status'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *"\`status\` is the compiler's name (DD#125), not a variable"* \
   && $err != *'status=""'* ]]; chk 125.24

# --- the collection operands: a third read sink ---
#
# `len`/`join NAME`, `attest … in NAME` and `=NAME` each had a positional
# rule whose advice was to declare the name -- SB5092 again. They now get
# SB5093, as `$getpid` (125.16) and `@keys` (125.21) do.

# 125.25 `len`'s operand: SB5039 said "Declare it"
run_sash 'int n=$(len getpid)'
[[ $rc != 0 && -z $out && $err == *':1:13: error [SB5093]'* \
   && $err == *'`getpid` is a sash intrinsic'* && $err != *SB5039* ]]; chk 125.25

# 125.26 `join`'s operand: SB4030 said "declare it with `array`/`map`"
run_sash 'str s=$(join getpid)'
[[ $rc != 0 && -z $out && $err == *':1:14: error [SB5093]'* \
   && $err != *SB4030* ]]; chk 125.26

# 125.27 an attest-all's map: SB4030 said "declare it"
run_sash 'attest k v in status [[ -n $k && -n $v ]]'
[[ $rc != 0 && -z $out && $err == *':1:1: error [SB5093]'* \
   && $err != *SB4030* ]]; chk 125.27

# 125.28 a passed collection: SB5066 said "declare it `array getpid=(…)`"
run_sash 'fn g { echo $(len A); }
g =getpid'
[[ $rc != 0 && -z $out && $err == *':2:3: error [SB5093]'* \
   && $err != *SB5066* ]]; chk 125.28

bad=0
for keyword in str int const; do
    for name in a-b /bin/x 9z x+y é; do
        run_sash "$keyword $name=1"
        [[ $rc != 0 && $err == *SB4014* && $err == *"invalid name \`$name\`"* &&
           $err == *'[A-Za-z_][A-Za-z0-9_]*'* && $err != *SB5050* ]] || ((bad++))
    done
done
for source in 'str 9z=1; echo "${9z}"' 'int 9z=1; echo "$(( ${9z} + 1 ))"'; do
    run_sash "$source"
    [[ $rc != 0 && -z $out && $err == *SB4014* &&
       $err == *'invalid name `9z`'* ]] || ((bad++))
done
[[ $bad = 0 ]]; chk declident.1

bad=0
for source in 'array /x=(1)' 'map a-b=([key]=value)' \
              'str s=1 /x=2; echo "$s"' 'int n=1 /bin/echo hi; echo "$n"'; do
    run_sash "$source"
    [[ $rc != 0 && $err == *SB4014* && $err == *'invalid name `'* &&
       $err == *'[A-Za-z_][A-Za-z0-9_]*'* && $err != *SB5050* ]] || ((bad++))
done
[[ $bad = 0 ]]; chk declident.2

bad=0
for source in 'array a=(1 2); int a[0]=5; echo "${a[0]}"' \
              'map m=(); str m[k]=v; echo "${m[k]}"'; do
    run_sash "$source"
    [[ $rc != 0 && $err == *SB4014* && $err == *'invalid name `'* &&
       $err == *'[A-Za-z_][A-Za-z0-9_]*'* && $err != *SB5050* ]] || ((bad++))
done
[[ $bad = 0 ]]; chk declident.3

bad=0
for name in a-b 'a[0]' 9z /x é; do
    run_sash "for $name in x { echo hi }"
    [[ $rc != 0 && $err == *':1:5: error [SB4014]'* &&
       $err == *"invalid name \`$name\`"* && $err != *SB5050* ]] || ((bad++))
done
[[ $bad = 0 ]]; chk declident.4

run_sash 'int n=1 m=2 c
c=3
str _x1=ok
str x="a"b=1
echo "$n$m$c:$_x1:$x"
for row_2 in aa bb { echo "$row_2" }'
[[ $rc = 0 && $out = $'123:ok:ab=1\naa\nbb' && -z $err && -z $rerr ]]; chk declident.5

# These are keyword tokens admitted by expect_word, not context-sensitive lexing.
bad=0
for keyword in in do done then fi else elif esac; do
    run_sash "int $keyword=5"
    [[ $rc != 0 && $err == *SB5092* && $err != *'invalid name'* ]] || ((bad++))
done
for keyword in if while fn; do
    run_sash "int $keyword=5"
    [[ $rc != 0 && $err == *SB4014* &&
       $err == *'expected variable name in declaration'* ]] || ((bad++))
done
[[ $bad = 0 ]]; chk declident.6

set -e
tally
