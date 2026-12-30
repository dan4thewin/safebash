#!/bin/bash
# spec/capture_cond.sh — DD#88 capture-condition: `if x=$(cmd)` / `while x=$(cmd)`.
# A single status-producing capture supplies both the condition and its text.
# Kernel-backed output remains tainted; handling the status does not attest it.
set -eu
. common.sh
setup capture_cond
set +e
plan=125
echo "1..$plan" >&3

# 88.1 non-negated success: the then-branch runs, stdout captured into x
run_sash 'if x=$(/bin/echo hi) { attest x [[ -n $x ]]; /bin/echo "ok [$x]" } else { /bin/echo no }'
[[ $rc = 0 && $out = "ok [hi]" && -z $err ]]; chk 88.1

# 88.2 non-negated failure: else runs; `$?` in else is the REAL exit code (3),
# as the first action in the handling branch (DD#55 handling-position rule)
run_sash 'if x=$(/bin/sh -c "exit 3") { attest x [[ -n $x ]]; /bin/echo "[$x]" } else { /bin/echo "failed $?" }'
[[ $rc = 0 && $out = "failed 3" && -z $err ]]; chk 88.2

# 88.3 negated `if ! x=$(cmd)`: the branch is taken on FAILURE; x is used after
run_sash 'if ! x=$(/bin/echo hi) { /bin/echo bang }
attest x [[ -n $x ]]; /bin/echo "got [$x]"'
[[ $rc = 0 && $out = "got [hi]" && -z $err ]]; chk 88.3

# 88.4 (a then-branch read was 0) retired in journal 751: a branch that runs
# on success has no status to read (errors.sh st.6).

# 88.5 the captured command actually FAILS → else branch (no abort)
run_sash 'if x=$(/bin/false) { attest x [[ -n $x ]]; /bin/echo "[$x]" } else { /bin/echo caught }'
[[ $rc = 0 && $out = "caught" && -z $err ]]; chk 88.5

# 88.6 pipeline RHS `$(a | b)`: stdout captured, condition = pipeline status
run_sash 'if x=$(/bin/echo hi | /bin/cat) { attest x [[ -n $x ]]; /bin/echo "ok [$x]" } else { /bin/echo no }'
[[ $rc = 0 && $out = "ok [hi]" && -z $err ]]; chk 88.6

# 88.7 pipeline failure (pipefail) → else; `$?` is the aggregate status (1)
run_sash 'if x=$(/bin/false | /bin/cat) { attest x [[ -n $x ]]; /bin/echo ok } else { /bin/echo "failed $?" }'
[[ $rc = 0 && $out = "failed 1" && -z $err ]]; chk 88.7

# 88.8 `while x=$(cmd)`: same capture-condition form in a loop
run_sash 'while x=$(/bin/echo one) { attest x [[ -n $x ]]; /bin/echo "[$x]"; break }'
[[ $rc = 0 && $out = "[one]" && -z $err ]]; chk 88.8

# ── `!` vs `else` (DD#88): a failing capture's status is read in `else`.
# Under `!` the branch runs when the condition succeeds, so it has no status
# to read (SB5012, DD#55) — the same as `if ! cmd`. 88.15 (that branch
# read 0) retired in journal 751 (errors.sh st.7). ──

# 88.16 the `else` branch reads the failing command's REAL exit code (7).
run_sash 'if x=$(/bin/sh -c "/bin/echo o; exit 7") { attest x [[ -n $x ]]; /bin/echo "ok [$x]" } else { /bin/echo "else $?" }'
[[ $rc = 0 && $out = "else 7" && -z $err ]]; chk 88.16

# 88.17 a BARE external command name (`printf`, not `/usr/bin/printf`) is a
# capture-condition too — the external test must not require a `/`. (Regression:
# `validate` runs before command resolution, so the head is still bare; the
# external test excludes intrinsics/builtins/functions, not "no slash".)
run_sash 'if out=$(printf foo) { attest out [[ -n $out ]]; /bin/echo "y $out" }'
[[ $rc = 0 && $out = "y foo" && -z $err ]]; chk 88.17

# ── Taint + rejects (backend-independent: validate / taint) ──

# 88.9 the captured target is TAINTED (external output) — using it unattested is
# SB5020 (attest required)
run_sash 'if x=$(/bin/echo hi) { /bin/echo $x }'
[[ $rc != 0 && -z $out && $err == *SB5020* ]]; chk 88.9

# 88.10 a truly-unused captured target is a dead variable (SB5050): if you do
# not need the stdout, use the non-capturing `if ! cmd` form
run_sash 'if x=$(/bin/echo hi) { /bin/echo unrelated }'
[[ $rc != 0 && -z $out && $err == *SB5050* ]]; chk 88.10

# A named predicate capture consumes its status and retains its stdout.
run_sash 'fn f { echo bound; return 0 }; if x=$(f) { echo $x }'
[[ $rc = 0 && $out = bound && -z $err && -z $rerr ]]; chk errmig.35

run_sash 'int calls=0
array observed
fn sample {
    (( calls+=1 ))
    observed+=(kept)
    echo scoped >&2
    echo candidate
    if [[ $1 == stop ]] { return 256 }
    return 0
}
fn relay { return sample "$1" }
if text=$(relay stop 2>predicate.err) { echo wrong } else {
    echo "code:$?:${text:!}"
}
echo "effects:$calls:$(join observed ,)"
/bin/echo outside >&2'
[[ $rc = 0 && $out = $'code:256:candidate\neffects:1:kept' &&
   -z $err && $rerr = outside && $(<predicate.err) = scoped ]]; chk predcap.1

# Empty output can be true, nonempty output false; each visit replaces text.
run_sash 'int calls=0
fn again {
    (( calls+=1 ))
    if (( calls == 1 )) { return 0 }
    echo stopped
    return 256
}
fn ready {
    (( calls+=1 ))
    if (( calls == 1 )) { echo waiting; return 7 }
    echo ""
    return 0
}
str text=old
while text=$(again) {
    echo "while:[$text]"
    if (( calls > 1 )) { break }
}
echo "end:[$text]:$calls"
calls=0
until text=$(ready) {
    echo "until:[$text]"
    if (( calls > 1 )) { break }
}
echo "end:[$text]:$calls"'
[[ $rc = 0 && $out = $'while:[]\nend:[stopped]:2\nuntil:[waiting]\nend:[]:2' &&
   -z $err && -z $rerr ]]; chk predcap.2

run_sash 'fn full { echo candidate; return 256 }
fn empty { echo ""; return 0 }
str first=no
if [[ $first == yes ]] { echo wrong } elif ! text=$(full) {
    echo "neg:$text"
} else { echo wrong }
text=$(full) || echo "or:$?:$text"
text=$(empty) && echo "and:[$text]"'
[[ $rc = 0 && $out = $'neg:candidate\nor:256:candidate\nand:[]' &&
   -z $err && -z $rerr ]]; chk predcap.3

run_sash 'str text=old
fn sample { /bin/false; echo lost; return 0 }
ERR { echo "terminal:$?:${text:!}" }
if text=$(sample) { echo "wrong:${text:!}" } else { echo wrong }
echo after'
[[ $rc = 1 && $out = terminal:1:old && -z $err &&
   $rerr == *": /bin/false: command failed (exit 1)" ]]; chk predcap.4

run_sash 'fn number -> int { fail 7; return 2 }
fn sample { echo "$1"; return 0 }
ERR { echo "terminal:$?" }
if text=$(sample "$(number)") { echo "$text" } else { echo wrong }
echo after'
[[ $rc = 7 && $out = terminal:7 && -z $err && -z $rerr ]]; chk predcap.5

run_sash 'fn sample { /bin/echo candidate; return 7 }
if text=$(sample) { : } else { echo "$text" }'
[[ $err == *SB5020* ]]; chk predcap.6

run_sash 'fn sample {
    /bin/echo candidate
    if [[ $1 == yes ]] { return 0 }
    return 7
}
for answer in yes no {
    if [[ $answer == unused ]] { echo wrong } elif text=$(sample "$answer") {
        attest text [[ $text == candidate ]]
        echo "yes:$text"
    } else {
        attest text [[ $text == candidate ]]
        echo "no:$text"
    }
}'
[[ $rc = 0 && $out = $'yes:candidate\nno:candidate' &&
   -z $err && -z $rerr ]]; chk predcap.7

# 88.12 exclusion: a concatenation RHS (`foo$(cmd)`) has no single status → SB4025
# with the DD#88 Group-B message (a capture-condition needs a single external cmd)
run_sash 'if x=foo$(/bin/echo bar) { /bin/echo $x }'
[[ $rc != 0 && -z $out && $err == *SB4025* && $err == *"single external"* ]]; chk 88.12

# 88.13 DD#101 carve-out: `$(getenv NAME)` IS a capture-condition. This spec
# previously pinned the opposite (SB4025) — DD#101 overturned it, because the
# getenv lookup is the one intrinsic result that can legitimately fail.
run_sash 'if x=$(getenv HOME) { attest x [[ -n $x ]]; /bin/echo "got [$x]" }'
[[ $rc = 0 && $out == "got ["*"]" && -z $err ]]; chk 88.13

# 88.14 a plain literal RHS in a condition is a value binding → SB4025 with the
# "sequence it" advice (Group A — no capture involved, so NOT the Group-B text)
run_sash 'if x=hi { /bin/echo $x }'
[[ $rc != 0 && -z $out && $err == *SB4025* && $err == *"sequence it"* ]]; chk 88.14

# 88.18 exclusion: a builtin capture `$(echo …)` (echo can't fail) → SB4025 with
# the Group-B message. Pins the DD#88 message: capture-conditions are external-only.
run_sash 'if x=$(echo hi) { /bin/echo $x }'
[[ $rc != 0 && -z $out && $err == *SB4025* && $err == *"single external"* ]]; chk 88.18
# ── DD#101: $(getenv NAME) reports a lookup status ──────────────────
# Unset is a failed lookup; set — INCLUDING set to the empty string — is a
# successful one. Present-but-empty succeeding is the entire point: without
# it, unset and set-to-empty stay indistinguishable, which no amount of
# validation can recover.

export SASH_SPEC_SET=/spec/value
export SASH_SPEC_EMPTY=""
unset SASH_SPEC_UNSET 2>/dev/null || true

# dd101.1 the shape DG asked for: `h=$(getenv NAME) || h=DEFAULT`. A present
# name succeeds, so the fallback does not run.
run_sash 'str h=""
h=$(getenv SASH_SPEC_SET) || h=/fallback
attest h [[ -n $h ]]; /bin/echo "[$h]"'
[[ $rc = 0 && $out = "[/spec/value]" && -z $err ]]; chk dd101.1

# dd101.2 an unset name is a FAILED lookup → the fallback runs
run_sash 'str h=""
h=$(getenv SASH_SPEC_UNSET) || h=/fallback
attest h [[ -n $h ]]; /bin/echo "[$h]"'
[[ $rc = 0 && $out = "[/fallback]" && -z $err ]]; chk dd101.2

# dd101.3 set-to-EMPTY is a SUCCESSFUL lookup (POSIX getenv: the variable
# exists). The fallback must NOT fire, and h must be the empty string. This is
# the one check that pins unset-vs-empty apart; the runtime distinguishes them
# by the returned POINTER, since the length is 0 either way.
run_sash 'str h="seed"
h=$(getenv SASH_SPEC_EMPTY) || h=/fallback
attest h [[ $h != /fallback ]]; /bin/echo "[$h]"'
[[ $rc = 0 && $out = "[]" && -z $err ]]; chk dd101.3

# dd101.4 the DD#88 negated capture-condition form over getenv
run_sash 'str h="seed"
if ! h=$(getenv SASH_SPEC_UNSET) { /bin/echo absent }
attest h [[ -z $h ]]; /bin/echo "[$h]"'
[[ $rc = 0 && $out = $'absent\n[]' && -z $err ]]; chk dd101.4

# dd101.5 non-negated: a present name takes the then-branch and captures
run_sash 'str h="seed"
if h=$(getenv SASH_SPEC_SET) { attest h [[ -n $h ]]; /bin/echo "hit [$h]" } else { /bin/echo miss }'
[[ $rc = 0 && $out = "hit [/spec/value]" && -z $err ]]; chk dd101.5

# dd101.6 ...and an unset name takes the else-branch (a lookup's failure has no
# status of its own to read there, DD#55)
run_sash 'str h="seed"
if h=$(getenv SASH_SPEC_UNSET) { attest h [[ -n $h ]]; /bin/echo "hit [$h]" } else { /bin/echo miss }'
[[ $rc = 0 && $out = "miss" && -z $err ]]; chk dd101.6

# dd101.7 a failed lookup does NOT abort — DD#101 rules abort out by
# construction, since `||` branches on a status and an abort would tear the
# program down before the fallback could run
run_sash 'str h="seed"
h=$(getenv SASH_SPEC_UNSET) || h=/fallback
attest h [[ -n $h ]]; /bin/echo done'
[[ $rc = 0 && $out = "done" && -z $rerr ]]; chk dd101.7

# dd101.8 taint survives the join: the `||` fallback binds a clean literal,
# but the conservative join keeps h tainted, so a use without attest is still
# SB5020. (validate — all modes.)
run_sash 'str h=""
h=$(getenv SASH_SPEC_SET) || h=/fallback
/bin/echo "$h"'
[[ $rc != 0 && -z $out && $err == *SB5020* ]]; chk dd101.8

# dd101.9 a separate result is required, not just an intrinsic spelling —
# `$(len a)` is a pure function of its argument and stays SB4025
run_sash 'array a=(x y)
if n=$(len a) { /bin/echo "$n" }'
[[ $rc != 0 && -z $out && $err == *SB4025* ]]; chk dd101.9

# dd101.10 ...and neither is `$(status)`, which genuinely cannot fail
run_sash 'if s=$(status) { /bin/echo "$s" }'
[[ $rc != 0 && -z $out && $err == *SB4025* ]]; chk dd101.10

# dd101.11 the carve-out does not weaken arity: `$(getenv)` in condition
# position is still SB4045, not a silently-admitted condition
run_sash 'str h=""
if h=$(getenv) { /bin/echo "$h" }'
[[ $rc != 0 && -z $out && $err == *SB4045* ]]; chk dd101.11

# A literal default resolves absence, so this value-only form is no condition.
run_sash 'str h=""
if h=$(getenv HOME X) { /bin/echo "$h" }'
[[ $rc != 0 && -z $out && $err == *SB4025* && $err == *value-only* && $err != *SB4045* ]]; chk lookup.1

# ── Redirects in a capture (DD#88 addendum, DG 2026-10-12) ─────────────
# A redirect on a captured command is fine SO LONG AS the capture pipe still
# has a writer. `ir::redirects_preserve_capture` simulates the list left to
# right; SB4075 rejects the cases that abandon the pipe. The rule is scoped to
# every `$( … )`, not just a condition — see cap4075.* below.

# 88.19 a redirect that leaves fd 1 alone: the capture still reads stdout
run_sash 'if x=$(/bin/sh -c "echo OUT; echo ERR >&2" 2>/dev/null) { attest x [[ -n $x ]]; /bin/echo "ok [$x]" }'
[[ $rc = 0 && $out = "ok [OUT]" && -z $err && $rerr != *ERR* ]]; chk 88.19

# 88.20 the `2>&1 >file` idiom — fd 2 takes the pipe, then fd 1 goes to the
# file, so the capture reads STDERR and the file gets stdout. This is the
# spelling DG named when settling the rule. The real exit code still reaches
# `$?` as the first action of the handling branch.
rm -f sash_cc_sw
run_sash 'if x=$(/bin/sh -c "echo OUT; echo ERR >&2; exit 3" 2>&1 >sash_cc_sw) {
  /bin/echo no
} else {
  /bin/echo "st=$?"
  /bin/echo "cap=[${x:!}]"
}'
[[ $rc = 0 && $out = $'st=3\ncap=[ERR]' && -z $err ]]; chk 88.20
[[ $(cat sash_cc_sw) = OUT ]]; chk 88.21
rm -f sash_cc_sw

# 88.22 a redirect on fd 0 cannot touch the capture
rm -f sash_cc_in
printf 'from-stdin\n' > sash_cc_in
run_sash 'if x=$(/bin/cat <sash_cc_in) { attest x [[ -n $x ]]; /bin/echo "ok [$x]" }'
[[ $rc = 0 && $out = "ok [from-stdin]" && -z $err ]]; chk 88.22
rm -f sash_cc_in

# 88.23 a dup onto an unrelated fd keeps the pipe reachable, so it is allowed
run_sash 'if x=$(/bin/echo hi 3>&1) { attest x [[ -n $x ]]; /bin/echo "ok [$x]" }'
[[ $rc = 0 && $out = "ok [hi]" && -z $err ]]; chk 88.23

# 88.24 is retired (journal 752). It ran `if x=$(- cmd 2>/dev/null)`, testing
# the status the `-` discards; SB4025 refuses that condition now (88.32).

# 88.25 `while` takes the same form
run_sash 'int n = 0
while x=$(/bin/sh -c "echo t; exit $n" 2>/dev/null) {
  attest x [[ -n $x ]]
  /bin/echo "[$x]"
  n = 1
}'
[[ $rc = 0 && $out = "[t]" && -z $err ]]; chk 88.25

# 88.26 a pipeline stage may carry a redirect that spares the capture. Before
# this, `stmt_is_external_command` peeled `-`/`!` but NOT `Redirected`, so it
# disagreed with its own caller (which peels one on a bare command) and this
# drew a false SB4025.
run_sash 'if x=$(/bin/echo hi | /bin/sh -c "cat; echo E >&2" 2>/dev/null) { attest x [[ -n $x ]]; /bin/echo "ok [$x]" }'
[[ $rc = 0 && $out = "ok [hi]" && -z $err ]]; chk 88.26

# 88.27 an EARLIER stage's `>file` steals its own stdout from the next pipe,
# not from the capture — the last stage still feeds it
rm -f sash_cc_st
run_sash 'if x=$(/bin/echo a >sash_cc_st | /bin/echo b) { attest x [[ -n $x ]]; /bin/echo "ok [$x]" }'
[[ $rc = 0 && $out = "ok [b]" && -z $err && $(cat sash_cc_st) = a ]]; chk 88.27
rm -f sash_cc_st

# A redirect cannot invent a status for a void function.
run_sash 'fn f {
  /bin/echo hi
}
if x=$(f 2>/dev/null) { /bin/echo "${x:!}" }'
[[ $rc != 0 && -z $out && $err == *SB4025* &&
   $err == *"a named function must return a status"* ]]; chk errmig.36

# ── SB4075: an abandoned capture, anywhere ─────────────────────────────
# Scoped to every `$( … )`, because `a=$(cmd >f)` is the same mistake as
# `if a=$(cmd >f)`: the capture can only ever produce "".

# cap4075.1 the condition case that started it. It used to draw the DD#88
# message — "capturing a function's output is not a condition" — with no
# function anywhere in the program, because `try_capture_condition` fell to
# `_ => None` and the caller had only one explanation for None.
rm -f sash_cc_x
run_sash 'if x=$(/bin/echo hi >sash_cc_x) { /bin/echo "$x" }'
[[ $rc != 0 && -z $out && $err == *SB4075* && $err != *"function's output"* ]]; chk cap4075.1

# cap4075.2 ...and a PLAIN assignment is the same fault
run_sash 'str a = $(/bin/echo hi >sash_cc_x)
/bin/echo "${a:!}"'
[[ $rc != 0 && -z $out && $err == *SB4075* ]]; chk cap4075.2

# cap4075.3 ...as is a capture in argument position, with no assignment at all
run_sash '/bin/echo "[$(/bin/echo hi >sash_cc_x)]"'
[[ $rc != 0 && -z $out && $err == *SB4075* ]]; chk cap4075.3

# cap4075.4 the OTHER order of the pair: `>file 2>&1` sends fd 2 to the file,
# not to the pipe, so unlike 88.20 nothing is left writing the capture
run_sash 'str a = $(/bin/echo hi >sash_cc_x 2>&1)
/bin/echo "${a:!}"'
[[ $rc != 0 && -z $out && $err == *SB4075* ]]; chk cap4075.4

# cap4075.5 `&>file` desugars to a plain `>file` (the parser builds one Write
# on fd 1), so it is caught by the same simulation
run_sash 'str a = $(/bin/echo hi &>sash_cc_x)
/bin/echo "${a:!}"'
[[ $rc != 0 && -z $out && $err == *SB4075* ]]; chk cap4075.5

# cap4075.6 a dup can abandon the pipe too — `1>&2` hands fd 1 to stderr
run_sash 'str a = $(/bin/echo hi 1>&2)
/bin/echo "${a:!}"'
[[ $rc != 0 && -z $out && $err == *SB4075* ]]; chk cap4075.6

# cap4075.7 a pipeline whose LAST stage abandons the pipe
run_sash 'str a = $(/bin/echo hi | /bin/cat >sash_cc_x)
/bin/echo "${a:!}"'
[[ $rc != 0 && -z $out && $err == *SB4075* ]]; chk cap4075.7

# DD#139 retired cap4075.8, whose statement list fed the capture from its
# second statement after the first abandoned it: the one producer is now the
# only writer a capture can have. An earlier pipeline stage's `>file` still
# leaves the last stage feeding it (88.27).

rm -f sash_cc_x
# ── 88.29-88.31: the three body shapes `validate` rejects before the transform
# ever sees them. A capture holds one producer (DD#139), so SB5113 refuses a
# statement list or a compound first. `is_capture_condition_rhs` then fixes the
# producer's shape — a multi-stage pipeline of externals or a command with an
# external-looking head — and `run_semantic_checks` exits on its diagnostics
# *before* `ir_to_ssa`, so the transform's own capture-condition classifier
# cannot be reached with any of them.
#
# They are pinned HERE, on the gates that actually own the question, rather
# than defended a second time downstream: a re-test of the same AST in a later
# pass is a second copy of a classifier, not a backstop, and copies in this
# file have historically drifted away from the original rather than catching it.

# 88.29 a MULTI-STATEMENT body is not a single status: SB5113 refuses it in the
# condition position too, before SB4025 could
run_sash 'if x=$(/bin/echo a; /bin/echo b) { echo "got $x" }'
[[ $rc != 0 && -z $out \
   && $err == *':1:6: error [SB5113] a capture holds one producer, not a statement list'* \
   && $err != *SB4025* ]]; chk 88.29

# 88.30 a COMPOUND body (not a command or a pipeline), refused at the compound
run_sash 'if x=$(if true { /bin/echo y }) { echo "got $x" }'
[[ $rc != 0 && -z $out \
   && $err == *':1:8: error [SB5113] a capture holds one producer, not an `if`'* \
   && $err != *SB4025* ]]; chk 88.30

# 88.31 a NON-LITERAL command head — unresolvable at compile time, so it is
#       not an external-looking head either
run_sash 'str c=/bin/echo
if x=$(${c} hi 2>&1) { echo "got $x" }'
[[ $rc != 0 && -z $out && $err == *SB4025* ]]; chk 88.31

# ── 88.32-88.34: a discarded status is no capture condition (journal 752). A
# `-` inside the capture leaves the assignment no status for the condition, a
# list operator or a loop to test, so SB4025 refuses it like any other
# value-only capture. Out of a condition the same capture stays legal (88.34).
cc_value='error [SB4025] an assignment captures a value, but a capture-condition needs a status or boolean'
cc_kinds='not a typed declaration, discarded status, value-only intrinsic'

# 88.32 a suppressed external with a surviving redirect (88.24's program)
run_sash 'if x=$(- /bin/sh -c "echo OUT; echo ERR >&2" 2>/dev/null) { attest x [[ -n $x ]]; /bin/echo "ok [$x]" }'
[[ $rc != 0 && -z $out && $(grep -cE 'SB[0-9]{4}' <<< "$err") = 1 \
   && $err == *":1:4: $cc_value"* && $err == *"$cc_kinds"* ]]; chk 88.32

# 88.33 tested by `&&`, `||` and `while`, a suppressed status function, and
# a pipeline with every stage under `-`
bad=0
for pair in '1:1|x=$(- /bin/false) && echo yes' '1:1|x=$(- /bin/false) || echo no' \
    '1:7|while x=$(- /bin/false) { break }' \
    '1:32|fn f { return /bin/false }; if x=$(- f) { echo y }' \
    '1:4|if x=$(- /bin/false | - /bin/cat) { echo y }'; do
    run_sash "${pair#*|}"
    [[ $rc != 0 && -z $out && $(grep -cE 'SB[0-9]{4}' <<< "$err") = 1 \
       && $err == *":${pair%%|*}: $cc_value"* && $err == *"$cc_kinds"* ]] || bad=1
done
[[ $bad = 0 ]]; chk 88.33

# 88.34 the control: a pipeline that keeps an unsuppressed stage still tests
# its status, and a discarded capture whose status nothing tests stays legal
run_sash 'if x=$(- /bin/false | /bin/cat) { echo "t[${x:!}]" } else { echo f }
/bin/true && y=$(- /bin/false)
echo "[${y:!}]"
str z=$(- /bin/sh -c "echo Z; exit 3")
echo "[${z:!}]"'
[[ $rc = 0 && $out = $'t[]\n[]\n[Z]' && -z $err && -z $rerr ]]; chk 88.34


# DD101: bare lookups must handle presence independently of their tainted text.
run_sash 'x=$(getenv SASH_SPEC_SET); attest x [[ -n $x ]]; echo "$x"'
[[ $rc != 0 && $err == *SB4018* && $err == *"lookup status"* && $err != *SB5020* ]]; chk lookup.3

run_sash 'x=$(arg 1); attest x [[ -n $x ]]; echo "$x"' alpha
[[ $rc != 0 && $err == *SB4018* && $err == *"lookup status"* && $err != *SB5020* ]]; chk lookup.4

SASH_CFLAGS=--no-taint-cst run_sash 'str x=$(getenv SASH_SPEC_SET); echo "${x:!}"'
[[ $rc != 0 && $err == *":1:7:"* && $err == *SB4018* && $err == *"lookup status"* ]]; chk lookup.5

SASH_CFLAGS=--no-taint run_sash 'str x=$(arg 1); echo "${x:!}"' alpha
[[ $rc != 0 && $err == *":1:7:"* && $err == *SB4018* && $err == *"lookup status"* ]]; chk lookup.6

SASH_CFLAGS=--no-taint run_sash 'echo "prefix$(getenv SASH_SPEC_SET)"'
[[ $rc != 0 && $err == *SB4018* && $err == *"lookup status"* ]]; chk lookup.7

SASH_CFLAGS=--no-taint run_sash '/bin/echo $(arg 1)' alpha
[[ $rc != 0 && $err == *SB4018* && $err == *"lookup status"* ]]; chk lookup.8

SASH_CFLAGS=--no-taint run_sash 'if x=$(/bin/echo "$(getenv SASH_SPEC_SET)") { echo "$x" }'
[[ $rc != 0 && $err == *SB4018* && $err == *"lookup status"* ]]; chk lookup.9

run_sash 'fn f { x=$(arg 1); attest x [[ -n $x ]]; echo "$x"; return 0 }
if f { echo yes }' alpha
[[ $rc != 0 && $err == *SB4018* && $err == *"lookup status"* ]]; chk lookup.10

run_sash 'fn f { x=$(getenv SASH_SPEC_SET); attest x [[ -n $x ]]; echo "$x"; return 0 }
- f'
[[ $rc != 0 && $err == *SB4018* && $err == *"lookup status"* ]]; chk lookup.11

# DD#139 retired lookup.12, a bare lookup inside an anonymous capture body: a
# capture holds one producer, and lookup.10 and lookup.11 pin the rule in the
# function body that replaces it.

# Presence, not length, selects the branch. Failure binds this attempt's empty text.
run_sash 'if x=$(arg 1) { echo "[${x:!}]" } else { echo absent }' alpha
[[ $rc = 0 && $out = '[alpha]' && -z $err && -z $rerr ]]; chk lookup.13

run_sash 'if x=$(arg 1) { echo "[${x:!}]" } else { echo absent }' ''
[[ $rc = 0 && $out = '[]' && -z $err && -z $rerr ]]; chk lookup.14

run_sash 'str x=old
if x=$(arg 1) { echo present } else { echo "[${x:!}]" }'
[[ $rc = 0 && $out = '[]' && -z $err && -z $rerr ]]; chk lookup.15

# Missing text remains a string even when copied into collection storage.
run_sash 'x=$(- getenv SASH_SPEC_UNSET)
array a=("${x:!}")
echo "[$(join a)]"'
[[ $rc = 0 && $out = '[]' && -z $err && -z $rerr ]]; chk lookup.16

run_sash 'x=$(- arg 1)
array a=("${x:!}")
echo "[$(join a)]"'
[[ $rc = 0 && $out = '[]' && -z $err && -z $rerr ]]; chk lookup.17

# Default selection is symmetric and never replaces a present empty value.
run_sash 'a=$(getenv SASH_SPEC_SET fallback)
b=$(getenv SASH_SPEC_EMPTY fallback)
c=$(getenv SASH_SPEC_UNSET fallback)
echo "[${a:!}] [${b:!}] [${c:!}]"'
[[ $rc = 0 && $out = '[/spec/value] [] [fallback]' && -z $err ]]; chk lookup.18

run_sash 'a=$(arg 1 fallback)
b=$(arg 2 fallback)
c=$(arg 3 fallback)
echo "[${a:!}] [${b:!}] [${c:!}]"' alpha ''
[[ $rc = 0 && $out = '[alpha] [] [fallback]' && -z $err ]]; chk lookup.19

run_sash 'a=$(arg 1 "")
b=$(getenv SASH_SPEC_UNSET "")
echo "[${a:!}][${b:!}]"'
[[ $rc = 0 && $out = '[][]' && -z $err ]]; chk lookup.20

run_sash "a=\$(arg 1 'costs \$5')
b=\$(getenv SASH_SPEC_UNSET 'costs \$5')
echo \"[\${a:!}][\${b:!}]\""
[[ $rc = 0 && $out = '[costs $5][costs $5]' && -z $err ]]; chk lookup.21

# Computed defaults retain the same absence-only, value-only contract.
run_sash 'str d="fallback text"
a=$(getenv SASH_SPEC_SET $d)
b=$(getenv SASH_SPEC_EMPTY "$d")
c=$(getenv SASH_SPEC_UNSET $d)
x=$(arg 1 $d)
y=$(arg 2 "$d")
z=$(arg 3 $d)
echo "[${a:!}][${b:!}][${c:!}][${x:!}][${y:!}][${z:!}]"' alpha ''
[[ $rc = 0 && $out = '[/spec/value][][fallback text][alpha][][fallback text]' &&
   -z $err && -z $rerr ]]; chk lookup.68

# Components keep source order, including collection cells and nested calls.
run_sash 'str word=old
array pieces=(x)
map by=([k]=y)
fn change_word { word=new; echo M }
x=$(getenv SASH_SPEC_UNSET "$word$(change_word)$word-${pieces[0]}-${by[k]}-$(( 1 + 1 ))")
y=$(arg 9 "$(toupper $word)")
echo "[${x:!}][${y:!}]"'
[[ $rc = 0 && $out = '[oldMnew-x-y-2][NEW]' && -z $err && -z $rerr ]]; chk lookup.69

# Evaluate each default exactly once, even for present and present-empty input.
# An integer call returns its value without capturing its stdout side effect.
run_sash 'int calls=0
fn tick -> int { (( calls += 1 )); echo tick; return $calls }
a=$(getenv SASH_SPEC_SET "$(tick)")
b=$(getenv SASH_SPEC_EMPTY "$(tick)")
c=$(getenv SASH_SPEC_UNSET "$(tick)")
x=$(arg 1 "$(tick)")
y=$(arg 2 "$(tick)")
z=$(arg 3 "$(tick)")
echo "[${a:!}][${b:!}][${c:!}][${x:!}][${y:!}][${z:!}]:$calls"' alpha ''
[[ $rc = 0 && $out = $'tick\ntick\ntick\ntick\ntick\ntick\n[/spec/value][][3][alpha][][6]:6' &&
   -z $err && -z $rerr ]]; chk lookup.70

# Source discard is not the lowering flag used by a legitimate consumer.
run_sash 'x=$(- getenv SASH_SPEC_UNSET fallback); echo "${x:!}"'
[[ $rc != 0 && $err == *SB4076* && $err == *"defaulted"* ]]; chk lookup.25

run_sash 'x=$(- arg 1 ""); echo "${x:!}"'
[[ $rc != 0 && $err == *SB4076* && $err == *"defaulted"* ]]; chk lookup.26

run_sash 'if x=$(- getenv SASH_SPEC_SET) { echo "${x:!}" }'
[[ $rc != 0 && $err == *SB4025* && $err == *"discarded status"* ]]; chk lookup.27

run_sash 'x=$(- arg 1) || echo absent; echo "${x:!}"' alpha
[[ $rc != 0 && $err == *SB4025* && $err == *"discarded status"* ]]; chk lookup.28

run_sash 'if x=$(arg 1 fallback) { echo "${x:!}" }'
[[ $rc != 0 && $err == *SB4025* && $err == *"value-only"* ]]; chk lookup.29

run_sash '- x=$(getenv SASH_SPEC_SET); echo "${x:!}"'
[[ $rc != 0 && $err == *SB4076* && $err == *"binding's result"* ]]; chk lookup.30

run_sash 'if - x=$(arg 1) { echo "${x:!}" }' alpha
[[ $rc != 0 && $err == *SB4076* && $err == *"binding's result"* ]]; chk lookup.31

# Neither a default nor discarded presence grants a new status-read permission.
run_sash 'x=$(getenv SASH_SPEC_UNSET fallback); int code=$?; echo "$code [${x:!}]"'
[[ $rc != 0 && $err == *SB5012* ]]; chk lookup.32

run_sash 'x=$(arg 1 fallback); int code=$(status); echo "$code [${x:!}]"'
[[ $rc != 0 && $err == *SB5012* ]]; chk lookup.33

run_sash 'x=$(- getenv SASH_SPEC_SET); int code=$?; echo "$code [${x:!}]"'
[[ $rc != 0 && $err == *SB5012* ]]; chk lookup.34

run_sash 'x=$(- arg 1); int code=$(status); echo "$code [${x:!}]"' alpha
[[ $rc != 0 && $err == *SB5012* ]]; chk lookup.35

SASH_CFLAGS=--no-taint run_sash 'if /bin/sh -c "exit 7" { echo wrong } else {
  echo "$(getenv SASH_SPEC_UNSET fallback) $(arg 99 fallback) $?"
}'
[[ $rc = 0 && $out = 'fallback fallback 7' && -z $err && -z $rerr ]]; chk lookup.36

# The same direct result works in loops, elif/negation, and logical lists.
run_sash 'int n=1
until x=$(arg $n) { echo "missing [${x:!}]"; break }
echo done'
[[ $rc = 0 && $out = $'missing []\ndone' && -z $err && -z $rerr ]]; chk lookup.37

run_sash 'str key=SASH_SPEC_SET
while x=$(getenv $key) { echo "[${x:!}]"; key=SASH_SPEC_UNSET }
echo "[${x:!}]"'
[[ $rc = 0 && $out = $'[/spec/value]\n[]' && -z $err ]]; chk lookup.38

run_sash 'if false { echo wrong } elif ! x=$(arg 1) { echo "absent [${x:!}]" }'
[[ $rc = 0 && $out = 'absent []' && -z $err && -z $rerr ]]; chk lookup.39

run_sash 'x=$(arg 1) || fail 4
attest x [[ -n $x ]]
echo "$x"' alpha
[[ $rc = 0 && $out = 'alpha' && -z $err && -z $rerr ]]; chk lookup.40

# Resolving absence does not declassify text.
run_sash 'x=$(getenv SASH_SPEC_UNSET fallback); echo "$x"'
[[ $rc != 0 && $err == *SB5020* && $err != *SB4018* ]]; chk lookup.41

run_sash 'if x=$(arg 1) { echo "$x" }' alpha
[[ $rc != 0 && $err == *SB5020* && $err != *SB4018* && $err != *SB4025* ]]; chk lookup.42

# Discard/default never changes the index domain or catches a fatal index error.
run_sash 'x=$(- arg -1); echo "${x:!}"'
[[ $rc != 0 && $err == *SB5038* ]]; chk lookup.43

run_sash 'x=$(- arg 1x); echo "${x:!}"' alpha
[[ $rc != 0 && $err == *SB5078* ]]; chk lookup.44

run_sash 'ERR { - echo invalid }
int n=-1
x=$(arg $n) || echo absent
echo "${x:!}"'
[[ $rc = 1 && $out = invalid && -z $err && $rerr == *"out of range"* ]]; chk lookup.45

run_sash 'ERR { - echo invalid }
int n=-1
x=$(arg $n fallback)
echo "${x:!}"'
[[ $rc = 1 && $out = invalid && -z $err && $rerr == *"out of range"* ]]; chk lookup.46

# Each operand is evaluated once; its same-process effects are not replayed.
run_sash 'int hits=0
fn index -> int { (( hits += 1 )); return 1 }
if x=$(arg $(index)) { echo "$hits [${x:!}]" } else { echo absent }' alpha
[[ $rc = 0 && $out = '1 [alpha]' && -z $err && -z $rerr ]]; chk lookup.47

run_sash 'int hits=0
fn key { (( hits += 1 )); echo SASH_SPEC_SET }
if x=$(getenv $(key)) { echo "$hits [${x:!}]" } else { echo absent }'
[[ $rc = 0 && $out = '1 [/spec/value]' && -z $err && -z $rerr ]]; chk lookup.48

SASH_CFLAGS=--no-taint run_sash 'if x=$(getenv $(arg 1)) { echo "$x" }' SASH_SPEC_SET
[[ $rc != 0 && $err == *SB4018* && $err == *'`arg`'* && $err == *"lookup status"* ]]; chk lookup.49

# Handler roots use the same lookup contract and retain their routing/status.
run_sash 'EXIT { x=$(- arg 99); attest x [[ -z $x ]]; echo "exit [$x]" }
echo main'
[[ $rc = 0 && $out = $'main\nexit []' && -z $err && -z $rerr ]]; chk lookup.50

run_sash 'ERR {
  x=$(getenv SASH_SPEC_UNSET fallback)
  attest x [[ $x == fallback ]] || x=fallback
  - echo "err [$x]"
}
fail 3'
[[ $rc = 3 && $out = 'err [fallback]' && -z $err && -z $rerr ]]; chk lookup.51

# Literal defaults still meet the runtime argv boundary.
SASH_CFLAGS=--no-taint run_sash "fail 1; ERR {
  v=\$(getenv SASH_SPEC_UNSET \$'x\\x00y')
  - /bin/echo \"\$v\"
}"
[[ $rc = 1 && -z $err && -z $out &&
   $rerr == *"argument contains a NUL byte"* ]]; chk errmig.37

run_sash 'fail 1; ERR {
  int index=-1
  v=$(arg $index fallback)
  - echo "${v:!}"
}'
[[ $rc = 1 && -z $err && -z $out &&
   $rerr == *"argv index out of range (requested -1,"* ]]; chk errmig.38

run_sash "v=\$(getenv SASH_SPEC_UNSET \$'x\\x00y')
echo \"\${v:!}\" | /usr/bin/od -An -tx1"
[[ $rc = 0 && ${out// /} = 7800790a && -z $err && -z $rerr ]]; chk lookup.54

# lookup.55-56 (a later `$?` read did not handle the lookup: SB4018) retired
# in journal 751: that read is refused on its own now (errors.sh st.15-16).

# Converter value projections remain executable with ordinary taint checks.
run_convert 'echo ~ "$HOME" "$1"'
if [[ $rc = 0 ]]; then
    HOME=/lookup-home run_sash "$out" alpha
fi
[[ $rc = 0 && $out = '/lookup-home /lookup-home alpha' && -z $err && -z $rerr ]]; chk lookup.61

run_sash 'fail 1; ERR {
  int index=999
  v=$(arg $index fallback)
  w=$(arg $((999)) fallback)
  - echo "${v:!} ${w:!}"
}'
[[ $rc = 1 && $out = 'fallback fallback' && -z $err && -z $rerr ]]; chk lookup.62

# A computed default does not create a separate status for source discard.
run_sash 'str d=fallback; x=$(- arg 1 "$d"); echo "${x:!}"' alpha
[[ $rc != 0 && $err == *SB4076* && $err == *"defaulted"* &&
   $err != *SB4070* ]]; chk lookup.71

run_sash '- x="$(arg 99 fallback)"; echo "${x:!}"'
[[ $rc != 0 && $err == *SB4076* && $err == *"binding's result"* ]]; chk lookup.64

run_sash '- x=prefix$(getenv SASH_SPEC_UNSET fallback); echo "${x:!}"'
[[ $rc != 0 && $err == *SB4076* && $err == *"binding's result"* ]]; chk lookup.65

# Retain the name/index before a default capture mutates its source storage.
run_sash 'str key=SASH_SPEC_SET
int index=1
fn change { key=SASH_SPEC_UNSET; index=9; echo fallback }
a=$(getenv $key "$(change)")
index=1
b=$(arg $index "$(change)")
echo "[${a:!}][${b:!}]:$key:$index"' alpha
[[ $rc = 0 && $out = '[/spec/value][alpha]:SASH_SPEC_UNSET:9' &&
   -z $err && -z $rerr ]]; chk lookup.72

# Discarding the enclosing output status cannot suppress a default's body failure.
SASH_CFLAGS=--no-taint run_sash 'fn broken -> int { /bin/false; return 1 }
- echo "$(arg 1 "$(broken)")"
echo after' alpha
[[ $rc = 1 && -z $out && -z $err &&
   $rerr == *"/bin/false: command failed"* ]]; chk lookup.73

run_sash 'str empty
x=$(getenv SASH_SPEC_SET "${empty:?default-required}")
echo "${x:!}"'
[[ $rc = 1 && -z $out && -z $err &&
   $rerr == *default-required* ]]; chk lookup.74

# All operands precede the lookup, including its invalid-index check.
run_sash 'int index=-1
str empty
x=$(arg $index "${empty:?default-before-lookup}")
echo "${x:!}"'
[[ $rc = 1 && -z $out && -z $err &&
   $rerr == *default-before-lookup* && $rerr != *"argv index"* ]]; chk lookup.75

# The mixed arg signature is integer index, string default; cells obey their type.
run_sash 'int n=7; x=$(arg 1 $n); echo "${x:!}"' alpha
[[ $rc != 0 && $err == *SB4030* && $err == *"int variable"* &&
   $err == *'$(arg N "${…}")'* && $err != *SB4070* ]]; chk lookup.76

run_sash 'int array numbers=(7)
x=$(getenv SASH_SPEC_SET ${numbers[0]})
echo "${x:!}"'
[[ $rc != 0 && $err == *SB4030* && $err == *"int-typed"* &&
   $err != *SB4070* ]]; chk lookup.77

# A default is still a read, even if a present value will be selected.
run_sash 'd=$(- getenv SASH_SPEC_SET)
x=$(getenv SASH_SPEC_SET $d)
echo "${x:!}"'
[[ $rc != 0 && $err == *"SB5020] tainted variable \$d"* &&
   $err != *SB4070* ]]; chk lookup.78

# Materializing ordinary defaults must not launder the lookup's result.
SASH_CFLAGS=--no-taint-cst run_sash 'str d=fallback
x=$(arg 1 $d); echo "$x"'
[[ $rc != 0 && $err == *"tainted variable"* && $err != *SB4070* ]]; chk lookup.79

SASH_CFLAGS=--no-taint-cst run_sash 'str d=fallback
x=$(getenv SASH_SPEC_UNSET $d); echo "$x"'
[[ $rc != 0 && $err == *"tainted variable"* && $err != *SB4070* ]]; chk lookup.80

run_sash "str d=\$'x\\x00y'
x=\$(arg 9 \"\$d\")
y=\$(getenv SASH_SPEC_UNSET \"\$d\")
echo \"\${x:!}:\${y:!}\" | /usr/bin/od -An -tx1"
[[ $rc = 0 && ${out// /} = 7800793a7800790a &&
   -z $err && -z $rerr ]]; chk lookup.81

# Complete the lookup before moving to the next command argument.
SASH_CFLAGS=--no-taint run_sash 'int index=-1
str d=fallback
fn later -> int { echo later >&2; return 9 }
- echo $(arg $index $d) $(later)'
[[ $rc = 1 && -z $out && -z $err &&
   $rerr == *"argv index out of range"* && $rerr != *later* ]]; chk lookup.82

# A stage needs the same ordered lowering even without nested captures.
SASH_CFLAGS=--no-taint run_sash 'int index=-1
str empty
echo "$(arg $index "${empty:?stage-default-before-lookup}")" | /bin/cat'
[[ $rc = 1 && -z $out && -z $err &&
   $rerr == *stage-default-before-lookup* && $rerr != *"argv index"* ]]; chk lookup.83

set -e
tally
