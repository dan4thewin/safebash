#!/bin/bash
# spec/errors.sh — error model tests (DD#21, DD#25, DD#55)
set -eu
. common.sh
setup errors
plan=911
echo "1..$plan" >&3

set +e

# --- DD#0 (implicit): bash control-flow constructs (elif, etc.)
# must apply compile-time analyses uniformly. Walker bugs that
# silently skip elif clauses caused either spurious diagnostics or
# silent acceptance of invalid code. Regressions for journal 057.

# Return completeness includes every elif branch and the unmatched path.
run_sash 'fn f -> int {
    if /bin/false; then
        return 0
    elif /bin/true; then
        return 5
    else
        return 9
    fi
}
int x=$((f))
echo "$x"'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk migrateb.1

# A bare integer return is missing a result, not constant-result ceremony.
run_sash 'fn f -> int {
    return
}
int x=$((f))
echo "$x"'
[[ $rc != 0 && -z $out && $err == *SB4037* && $err == *"integer result"* ]]; chk migrateb.2

# 0.6 scan_expr_positionals_stmt must walk elif branches when
# computing the highest positional read inside a function body.
# Without this, `$5` in an elif branch is invisible and the
# caller-argc check (SB4017-like) is bypassed.
run_sash 'fn f {
    if (($# == 0)); then
        :
    elif /bin/true; then
        /bin/echo $5
    fi
}
f a b c'
[[ $rc != 0 && -z $out && -n $err ]]; chk 0.6

# --- validator walk: each diagnostic exactly once ---------------------
#
# `validate_stmt_ctx` recurses into every nested statement AND used to run a
# *deep* expression walk over the whole statement, so an expression nested N
# levels deep was validated N+1 times and its diagnostic printed N+1 times.
# The per-statement walk is now `walk_own_exprs` (direct exprs only); the
# statement recursion supplies the rest. Journal 308.

# 0.7 baseline: a rejected env var at top level reports once.
run_sash 'echo $HOME'
n=$(grep -c SB5018 <<< "$err")
[[ $rc != 0 && -z $out && $n = 1 ]]; chk 0.7

# 0.8 one level of nesting (a function body) still reports once, not twice.
run_sash 'fn f { echo $HOME }
f'
n=$(grep -c SB5018 <<< "$err")
[[ $rc != 0 && -z $out && $n = 1 ]]; chk 0.8

# 0.9 two levels (function + if) still reports once, not three times.
run_sash 'fn f { if /bin/true; then echo $HOME; fi }
f'
n=$(grep -c SB5018 <<< "$err")
[[ $rc != 0 && -z $out && $n = 1 ]]; chk 0.9

# 0.10 the walk must not LOSE a diagnostic: a rejected name read only in a
# `for` word list is still caught. (A bare `$HOME` there is a scalar for-word,
# which SB5009 reports in the batch before the reads; the splat keeps the word
# list legal, so the read rule is what speaks.)
run_sash 'for x in @HOME; do /bin/echo "$x"; done'
n=$(grep -c SB5018 <<< "$err")
[[ $rc != 0 && -z $out && $n = 1 ]]; chk 0.10

# 0.11 the subject and an arm pattern of a `[[ ]]` dispatch (DD#66) are both
# direct exprs of the same statement; each is validated exactly once, so two
# distinct rejected vars give exactly two diagnostics.
run_sash '[[ $HOME == $USER { /bin/echo a } ]]'
n=$(grep -c SB5018 <<< "$err")
[[ $rc != 0 && -z $out && $n = 2 ]]; chk 0.11

# 21.1 - cmd suppresses exit status
run_sash '- /bin/false; echo ok'
[[ $rc = 0 && $out = "ok" && -z $err ]]; chk 21.1

# 21.2 per-segment pipeline suppression. The last stage reads its pipe: an
# `echo` there is SB4079 (pread.18-23), as every stage after the first must
# read its pipe (DD#122, 2026-12-15)
run_sash '- /bin/false | /bin/cat
echo ok'
[[ $rc = 0 && $out = "ok" && -z $err ]]; chk 21.2

# 21.3 unchecked pipeline segment flagged (pipefail always on)
run_sash '/bin/false | /bin/cat
echo ok'
[[ $rc != 0 && -z $out && -z $err \
   && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk 21.3

# 25.1 integer overflow traps at runtime.
run_sash 'int x=9223372036854775807; (( x += 1 )); echo $x'
[[ $rc != 0 && -z $err ]]; chk 25.1

# 55.1 external cmd nonzero aborts (+ DD#55 diagnostic to stderr in native)
run_sash '/bin/false
echo should_not_reach'
[[ $rc != 0 && $out != *"should_not_reach"* && -z $err ]] \
  && [[ $rerr == *"/bin/false: command failed (exit 1)"* ]]; chk 55.1

# 55.2 variable assignment no exit check
run_sash 'x=hello; echo $x'
[[ $rc = 0 && $out = "hello" && -z $err ]]; chk 55.2

# 55.3 arithmetic no exit check
run_sash 'int x=5; (( x += 0 )); echo $x'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk 55.3

# 55.4 - cmd suppresses exit check
run_sash '- /bin/false; echo ok'
[[ $rc = 0 && $out = "ok" && -z $err ]]; chk 55.4

# 55.5 $? after - cmd → compile error
run_sash '- /bin/false; echo $?'
[[ $rc != 0 && -z $out && -n $err ]]; chk 55.5

# 55.6 $? only in handling position
run_sash 'x=$?'
[[ $rc != 0 && -z $out && -n $err ]]; chk 55.6

# 55.7 x=$(cmd) checks exit status: a failing cmdsub aborts before the read
# (DD#86: `local` removed; x is read via attest so it isn't a dead variable)
run_sash 'fn f { x=$(/bin/false); attest x [[ -n $x ]]; echo $x }; f'
[[ $rc != 0 && -z $err ]]; chk 55.7

# 55.8 x=$(cmd) where cmd fails aborts (taint orthogonal — don't reference x)
run_sash 'x=$(/bin/false); attest x [[ -n $x ]]'
[[ $rc != 0 && -z $err ]] \
  && [[ $rerr == *"/bin/false: command failed (exit 1)"* ]]; chk 55.8

# 55.9 x=$(- cmd) captures output (discards exit). The output is external →
# tainted, so it must be attested before use. (Was a pre-existing taint hole:
# the `-` suppression wrapper hid the external from the first-stmt-only taint
# scan — closed 2026-08-19 by the multi-statement-cmdsub taint fix.)
run_sash 'x=$(- /bin/echo hello); attest x [[ -n $x ]]; echo $x'
[[ $rc = 0 && $out = "hello" && -z $err ]]; chk 55.9

# 55.9b x=$(- cmd) does NOT abort when the captured command FAILS (55.9 only
# tested a succeeding /bin/echo). DD#55: `-` discards the exit status, so a
# failed `$(- /bin/false)` yields empty output and continues — mirroring the
# statement-position `- /bin/false` (55.4).
run_sash 'x=$(- /bin/false); attest x [[ -z $x ]]; echo "survived[$x]"'
[[ $rc = 0 && $out = "survived[]" && -z $err ]]; chk 55.9b

# 55.10 pipefail always on
run_sash '/bin/false | /bin/true'
[[ $rc != 0 && -z $err ]] \
  && [[ $rerr == *"/bin/false: command failed (exit 1)"* ]]; chk 55.10

# 55.11 - cmd1 | cmd2 suppresses cmd1 but checks cmd2
run_sash '- /bin/false | /bin/true'
[[ $rc = 0 && -z $err ]]; chk 55.11

# --- DD#55 pipeline aggregate is context-independent (2026-07-24) ---

# 55.32 pipefail in a condition: a FIRST-segment failure counts (else branch).
# (Corrects the old stage-0 skip: `if false|true` used to take THEN.)
run_sash 'if /bin/false | /bin/true; then echo T; else echo E; fi'
[[ $rc = 0 && $out = "E" && -z $err ]]; chk 55.32

# 55.33 pipefail in a condition: last-segment failure also counts (else).
run_sash 'if /bin/true | /bin/false; then echo T; else echo E; fi'
[[ $rc = 0 && $out = "E" && -z $err ]]; chk 55.33

# 55.34 pipefail in a condition: all-succeed takes then.
run_sash 'if /bin/true | /bin/true; then echo T; else echo E; fi'
[[ $rc = 0 && $out = "T" && -z $err ]]; chk 55.34

# 55.35 leading `-` suppresses only the FIRST segment: a later-stage failure
# still aborts (AFTER must not run). Was a bug: `-` unchecked the whole pipe.
run_sash '- /bin/true | /bin/false
echo AFTER'
[[ $rc != 0 && $out != *"AFTER"* && -z $err ]] \
  && [[ $rerr == *"/bin/false: command failed (exit 1)"* ]]; chk 55.35

# 55.36 leading `-` on a first-segment failure does NOT abort; AFTER runs.
run_sash '- /bin/false | /bin/true
echo AFTER'
[[ $rc = 0 && $out = "AFTER" && -z $err ]]; chk 55.36

# 55.37 a non-first `-` segment still RUNS (only its status is suppressed):
# grep filters the input, so output is empty — the stage is not dropped.
run_sash 'echo hello | - /bin/grep nomatch
echo done'
[[ $rc = 0 && $out = "done" && -z $err ]]; chk 55.37

# 55.38 `pipeline && cmd` is rejected (SB4023) — ambiguous postfix; use `if`.
run_sash '/bin/false | /bin/true && echo foo'
[[ $rc != 0 && -z $out && -n $err ]]; chk 55.38

# 55.39 `pipeline || cmd` is likewise rejected (SB4023).
run_sash '/bin/false | /bin/true || echo foo'
[[ $rc != 0 && -z $out && -n $err ]]; chk 55.39

# 55.40 a pipeline as the CONSEQUENT of && stays legal (not a postfix).
run_sash '/bin/true && /bin/echo ok | /bin/cat'
[[ $rc = 0 && $out = "ok" && -z $err ]]; chk 55.40


# 55.12 Option C: `echo $(f)` on a -> int function prints its RETURN value
#       (`$(f)` ≡ `$((f))`). (Was a "cannot capture" error before the
#       $()/$(()) unification.)
run_sash 'fn f -> int { return 42; }
echo $(f)'
[[ $rc = 0 && $out = "42" && -z $err ]]; chk 55.12

# 55.13 bare call of non-void function → compile error (SB4016). Named the
# code 2026-10-14: `-n $err` alone is satisfied by ANY diagnostic, so this
# passed whether or not the rule it was filed for still existed.
run_sash 'fn f -> int { return 42; }
f'
[[ $rc != 0 && -z $out && $err == *SB4016* ]]; chk 55.13

# Explicit integer zero is a legal result.
run_sash 'fn f -> int { return 0; }; int n=$(f); echo "$n"'
[[ $rc = 0 && $out = 0 && -z $err ]]; chk migrateb.3

# 55.15 - cmd; return $? → compile error ($? unavailable after -)
run_sash 'fn f -> int { - /bin/false; return $?; }'
[[ $rc != 0 && -z $out && $err == *SB5012* && $err == *'explicitly discarded'* ]]; chk 55.15

# 55.16 is retired (journal 757). It pinned a vanished job command's two
# child reports, the exec errno and the wrapper's `command failed (exit
# 127)`. The job's child now execs the command itself, so only the errno is
# left: 55.211 pins it, with `$!` and the status the latch receives.

# 55.30 fg UNCAUGHT exec failure → child errno detail + parent uncaught
#       abort (both lines). DD#55: child owns exec errors; parent's
#       command-failed fires because it is uncaught.
run_sash_vanish 'SPEC_VANISH_CMD
echo unreached'
[[ $rc != 0 && -z $out \
   && $rerr == *": No such file or directory"* \
   && $rerr == *": command failed (exit 127)"* ]]; chk 55.30

# 55.31 CAUGHT exec failure (`|| …`) → only the child's errno detail; the
#       parent does NOT abort, so no command-failed line.
run_sash_vanish 'SPEC_VANISH_CMD || echo caught'
[[ $rc = 0 && $out = "caught" && -z $err \
   && $rerr == *": No such file or directory"* \
   && $rerr != *"command failed"* ]]; chk 55.31

# 55.17 $(status) only valid as first expression in handling branch
run_sash 'cmd || { s=$(status); echo $s; }'
[[ $rc != 0 && -z $out && -n $err ]]; chk 55.17a

# first-expression rule: $(status) after another command → error
run_sash '/bin/true || { /bin/echo x; s=$(status); }'
[[ $rc != 0 && -z $out && -n $err ]]; chk 55.17b

# $(status) as first expression → OK
run_sash '/bin/false || s=$(status); _=$s'
[[ $rc = 0 && -z $err ]]; chk 55.17c

# 55.18 $? is sugar for $(status)
run_sash '/bin/false || echo $?'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk 55.18

# 55.19 $! is sugar for $(getcpid)
run_sash '/bin/sleep 0 & p=$!; - wait $p; echo done'
[[ $rc = 0 && $out = "done" && -z $err ]]; chk 55.19

# ── DD#55 syscall-abort: internal builtins must thread real status ──
# Internal syscall wrappers (cd→chdir, redirect→open, echo→write) must
# (a) set their real exit status, visible to catching positions, and
# (b) abort on failure unless caught (if/||) — or, for a command's own
# verdict (cd / echo's write), suppressed by `-`. A redirect open(2) is
# the implicit `exec N>file` that runs FIRST, so `-` (which binds to the
# command) does NOT suppress it; and a failed open must never silently
# misroute output to the original fd.
# The c backend now implements the DD#55 cd + echo-write(2) syscall aborts
# with descriptive diagnostics (2026-08-20), and the harness captures c's
# runtime stderr into $rerr. Redirect open(2)-failure abort is still c-TODO
# (nested guard below).
# Abort cases emit a descriptive diagnostic to stderr (captured as
# $rerr), prefixed with the program name (argv[0], here ./test_bin):
#   <argv0>: cd: <path>: <reason>
#   <argv0>: <path>: <reason>              (redirect open)
#   <argv0>: echo: write error: <reason>   (echo write)
# where <reason> is the OS strerror text. Caught (if/||) and `-`
# suppressed failures do NOT abort, so they emit NO diagnostic.

# 55.20 bare cd to a bad dir aborts (failed chdir is a failed syscall)
run_sash 'echo a
cd /nonexistent_xyz_55
echo b'
[[ $rc != 0 && $out = "a" && -z $err \
   && $rerr == *"test_bin: cd: /nonexistent_xyz_55: No such file or directory"* ]]; chk 55.20

# 55.21 cd SUCCESS is visible to a condition (regression: was always "no")
run_sash 'if cd /tmp; then echo yes; else echo no; fi'
[[ $rc = 0 && $out = "yes" && -z $err && -z $rerr ]]; chk 55.21

# 55.22 cd failure in a condition is caught — no abort, no diagnostic
run_sash 'if cd /nonexistent_xyz_55; then echo yes; else echo no; fi'
[[ $rc = 0 && $out = "no" && -z $err && -z $rerr ]]; chk 55.22

# 55.23 - cd /bad suppresses the abort (and the diagnostic)
run_sash '- cd /nonexistent_xyz_55
echo after'
[[ $rc = 0 && $out = "after" && -z $err && -z $rerr ]]; chk 55.23

# --- DD#53: `cd` arity (SB4066). The environment is a separate namespace, so
# there is no $HOME for a bare `cd` to fall back on. Both backends used to
# answer the misuse silently: a bare `cd` set $? = 0 without moving (bash goes
# to $HOME) and a second argument was dropped without a word.

# cd.1 bare `cd` is rejected — it has nowhere to go
run_sash 'cd
echo after'
[[ $rc != 0 && -z $out && $err == *SB4066* ]]; chk cd.1

# cd.2 a second argument is rejected, not silently dropped
run_sash 'cd /tmp /var
echo after'
[[ $rc != 0 && -z $out && $err == *SB4066* ]]; chk cd.2

# cd.3 unlike `close`'s fd (SB4052), the directory need not be a literal —
# a path is not a runtime-chosen descriptor
run_sash 'str d=/tmp
cd $d
echo after'
[[ $rc = 0 && $out = "after" && -z $err && -z $rerr ]]; chk cd.3

# 55.27 bare echo write(2) failure aborts (/dev/full → ENOSPC) + diagnostic
run_sash 'echo hi > /dev/full
echo after'
[[ $rc != 0 && -z $out && -z $err \
   && $rerr == *"test_bin: echo: write error: No space left on device"* ]]; chk 55.27

# 55.28 echo write failure is catchable with || — no abort, no diagnostic
run_sash 'echo hi > /dev/full || echo caught'
[[ $rc = 0 && $out = "caught" && -z $err && -z $rerr ]]; chk 55.28

# 55.29 - echo write failure suppressed — no diagnostic
run_sash '- echo hi > /dev/full
echo after'
[[ $rc = 0 && $out = "after" && -z $err && -z $rerr ]]; chk 55.29

# ── DD#55 redirect-open(2): the open is a checked syscall that runs
# FIRST (the implicit `exec N>file`). On failure the command body is
# skipped (no misroute), and the abort is governed by CONTEXT: a bare
# command aborts; an enclosing condition (if/||) catches it via the
# failed final-command result; and DD#130 lets `-` discard it with the
# command's own verdict, replacing DD#70's rule that `-` never could.
# 55.24 bare redirect open failure aborts — no misroute + diagnostic
run_sash 'echo hi > /nonexistent_dir_55/f
echo after'
[[ $rc != 0 && -z $out && -z $err \
   && $rerr == *"test_bin: /nonexistent_dir_55/f: No such file or directory"* ]]; chk 55.24

# 55.25 open failure in an if-condition is caught: the failed final
# command makes the condition false → else branch (no misroute, no diag)
run_sash 'if echo hi > /nonexistent_dir_55/f; then echo yes; else echo no; fi'
[[ $rc = 0 && $out = "no" && -z $err && -z $rerr ]]; chk 55.25

# 55.26 `- echo > /bad` continues (DD#130): the open failure is part of
# echo's result, so `-` discards it; echo never runs, nothing reaches the
# original stdout, and there is no diagnostic
run_sash '- echo hi > /nonexistent_dir_55/f
echo after'
[[ $rc = 0 && $out = "after" && -z $err && -z $rerr ]]; chk 55.26

# 55.50 open failure is catchable with || too (symmetry with if), no diag
run_sash 'echo hi > /nonexistent_dir_55/f || echo caught'
[[ $rc = 0 && $out = "caught" && -z $err && -z $rerr ]]; chk 55.50

# --- DD#70: multiple redirects are performed left to right and processing
# STOPS at the first failed open(2). Both backends used to open every redirect
# eagerly and then OR-fold the failures, which cost two bash divergences: a
# later redirect still created/truncated its file, and the diagnostic named
# the FIRST open candidate rather than the one that actually failed.

# rd.1 the diagnostic names the redirect that actually failed, not the first
# one attempted (was: "rd1_ok.txt", a file that opened fine)
run_sash 'echo hi > rd1_ok.txt 2> /nonexistent_dir_55/f
echo after'
[[ $rc != 0 && -z $out && -z $err \
   && $rerr == *"test_bin: /nonexistent_dir_55/f: No such file or directory"* ]]; chk rd.1

# rd.2 a redirect AFTER a failed open does not run, so its file is never
# created (bash stops at the first failure; sash used to clobber it)
rm -f rd2_made.txt
run_sash 'echo hi > /nonexistent_dir_55/f 2> rd2_made.txt
echo after'
[[ $rc != 0 && ! -f rd2_made.txt \
   && $rerr == *"test_bin: /nonexistent_dir_55/f: No such file or directory"* ]]; chk rd.2

# rd.3 when the FIRST redirect is the one that fails, it is still the one
# reported — the ordering guard cuts both ways
run_sash 'echo hi > /nonexistent_dir_55/f 2> rd3_ok.txt
echo after'
[[ $rc != 0 && -z $out \
   && $rerr == *"test_bin: /nonexistent_dir_55/f: No such file or directory"* ]]; chk rd.3

# rd.4 two good redirects still both apply (the guard must not suppress a
# later open when nothing has failed)
rm -f rd4_a.txt rd4_b.txt
run_sash '/bin/sh -c "echo out; echo err 1>&2" > rd4_a.txt 2> rd4_b.txt
echo after'
[[ $rc = 0 && $out = "after" && -z $err \
   && "$(cat rd4_a.txt)" = "out" && "$(cat rd4_b.txt)" = "err" ]]; chk rd.4

# --- DD#120: the setup-failure diagnostic is the INVOKER's, so a redirect
# written on the command never captures it. A redirect establishes a channel
# for *that command's* output, and a command whose redirect could not be set
# up produced none.
#
# This is a deliberate divergence from bash, dash and busybox alike, all of
# which write the message through the redirects that already succeeded.
#
# Read the assertions carefully. `$rerr` holding the message is NOT on its own
# a discriminator: the pre-DD#120 code ALSO left `$rerr` empty only in the
# cases where the capture succeeded, so a half-right implementation can pass
# one half. Each check below pins BOTH sides — the message on the invoker's
# stderr AND the capture file present but EMPTY. Present-but-empty is the
# sharp edge: it proves the `2>` really was applied (so the message could have
# landed there) and that the diagnostic still did not go into it.

# rd.5 a succeeding `2>` before the failing open does NOT capture the
# diagnostic — it goes to the invoker's stderr
rm -f rd5_cap.txt
run_sash '/bin/echo hi 2> rd5_cap.txt > /nonexistent_dir_55/f
echo after'
[[ $rc != 0 && -z $out && -z $err    && $rerr == *"/nonexistent_dir_55/f: No such file or directory"*    && -f rd5_cap.txt && ! -s rd5_cap.txt ]]
chk rd.5

# rd.6 the control for rd.5: with the failing open FIRST the `2>` never runs
# (rd.2's ordering guard), so the message goes to the real stderr and the
# capture file is never created. Without this pair rd.5 could be satisfied by
# a compiler that simply always wrote to the last-named file.
rm -f rd6_cap.txt
run_sash '/bin/echo hi > /nonexistent_dir_55/f 2> rd6_cap.txt
echo after'
[[ $rc != 0 && ! -f rd6_cap.txt    && $rerr == *"/nonexistent_dir_55/f: No such file or directory"* ]]; chk rd.6

# rd.7 the same rule for a function redirect SCOPE, which is a different
# emitter in both backends (native emit_redirect_push / c emit_redirect_push).
rm -f rd7_cap.txt
run_sash 'f() { echo hi; }
f 2> rd7_cap.txt > /nonexistent_dir_55/f
echo after'
[[ $rc != 0 && -z $out && -z $err    && $rerr == *"/nonexistent_dir_55/f: No such file or directory"*    && -f rd7_cap.txt && ! -s rd7_cap.txt ]]
chk rd.7

# rd.8 a redirect that DUPS rather than opens is equally powerless to capture
# it: `2>&1 1> /bad` points fd 2 at the original stdout, which the harness
# reads as $out. Pins that the rule is about the invoker's channel, not about
# files specifically — $out must stay clean and the message must be on $rerr.
run_sash '/bin/echo hi 2>&1 1> /nonexistent_dir_55/f
echo after'
[[ $rc != 0 && -z $err && -z $out    && $rerr == *"/nonexistent_dir_55/f: No such file or directory"* ]]; chk rd.8

# rd.9 a dup AFTER a successful open — the everyday `> f 2>&1`. The open points
# fd 1 at the file, then `2>&1` points fd 2 at the same description, so both
# streams land in it. Every `2>&1` in the suite until now was the harness's own
# bash, never a compiled program, and the dup is emitted under the preceding
# open's failure guard (bash abandons a redirect list at the first failed open)
# — so this ordering was the one guarded-dup path nothing reached.
rm -f rd9.txt
run_sash '/bin/sh -c "echo out; echo err 1>&2" > rd9.txt 2>&1
echo after'
[[ $rc = 0 && $out = "after" && -z $err \
   && "$(cat rd9.txt)" = "out
err" ]]; chk rd.9

# rd.10 the ordering control for rd.9: with the dup FIRST, `2>&1` copies fd 1
# while it is still the invoker's stdout, so stderr goes there and only stdout
# is redirected into the file. Without this pair rd.9 is also satisfied by an
# implementation that merges the two streams whatever the order.
rm -f rd10.txt
run_sash '/bin/sh -c "echo out; echo err 1>&2" 2>&1 > rd10.txt
echo after'
[[ $rc = 0 && $out = "err
after" && -z $err && "$(cat rd10.txt)" = "out" ]]; chk rd.10

# --- DD#46 top-level positional rejection: directed error text (DD#60) ---

# e.dd46.t1 top-level $@ → SB5045 (sash has no $@/$*), directs to $(argv 1)
# (the user-arg slice; $(argv) would include the program name at index 0)
run_sash 'echo "$@"'
[[ $rc != 0 && -z $out && $err == *SB5045* && $err == *'argv 1'* ]]; chk e.dd46.t1

# e.dd46.t2 top-level $1 → directs to $(arg 1)
run_sash 'echo "$1"'
[[ $rc != 0 && -z $out && $err == *'use $(arg 1)'* ]]; chk e.dd46.t2

# e.dd46.t3 top-level $* → SB5045 (sash has no $@/$*), directs to $(argv 1)
run_sash 'echo "$*"'
[[ $rc != 0 && -z $out && $err == *SB5045* && $err == *'argv 1'* ]]; chk e.dd46.t3

# e.dd46.t4 top-level $# → directs to $(argc)
run_sash 'echo "$#"'
[[ $rc != 0 && -z $out && $err == *'use $(argc)'* ]]; chk e.dd46.t4

# e.dd46.t5 top-level $0 → directs to $(arg 0)
run_sash 'echo "$0"'
[[ $rc != 0 && -z $out && $err == *'use $(arg 0)'* ]]; chk e.dd46.t5

# e.dd46.t6 top-level braced ${@} is the same splat → SB5045 (was slipping)
run_sash 'echo "${@}"'
[[ $rc != 0 && -z $out && $err == *SB5045* ]]; chk e.dd46.t6

# e.dd46.t7 top-level $@ inside $(( )) → SB5045 (arith path)
run_sash 'echo $(( $@ ))'
[[ $rc != 0 && -z $out && $err == *SB5045* ]]; chk e.dd46.t7

# e.dd46.t8-t14 the same rejection wherever a positional is read: a map index
#   under a disposition, in arithmetic, and a slurped file path. These sat
#   outside the positional walk (journal 726). At top level `$1` PANICKED
#   both backends there and `$#` the native one, which the C backend
#   compiled into a table read through a string literal; `$(<$@)` compiled
#   clean. In a function the `$@` was invisible, so `f x` drew "takes
#   exactly 0 arguments" (SB5043).
# e.dd46.t8 a positional as a map index under a disposition
run_sash 'map m=([k]=v); echo "${m[$1]:-d}"'
[[ $rc != 0 && -z $out && $err == *SB5024* && $err == *'use $(arg 1)'* ]]; chk e.dd46.t8

# e.dd46.t9 …inside `$(( ))`
run_sash 'map m=([k]=5); echo $(( ${m[$1]:?bad} + 1 ))'
[[ $rc != 0 && -z $out && $err == *SB5024* && $err == *'use $(arg 1)'* ]]; chk e.dd46.t9

# e.dd46.t10 …inside `(( ))`
run_sash 'map m=([k]=5); (( ${m[$1]:?bad} > 1 )) && echo y'
[[ $rc != 0 && -z $out && $err == *SB5024* && $err == *'use $(arg 1)'* ]]; chk e.dd46.t10

# e.dd46.t11 a positional as a slurped file path
run_sash 'y=$(<$1); echo "${y:!}"'
[[ $rc != 0 && -z $out && $err == *SB5024* && $err == *'use $(arg 1)'* ]]; chk e.dd46.t11

# e.dd46.t12 …`$#` there too
run_sash 'y=$(<$#); echo "${y:!}"'
[[ $rc != 0 && -z $out && $err == *SB5024* && $err == *'use $(argc)'* ]]; chk e.dd46.t12

# e.dd46.t13 `$@` as a slurped file path, which compiled clean
run_sash 'y=$(<$@); echo "${y:!}"'
[[ $rc != 0 && -z $out && $err == *SB5045* && $err == *'argv 1'* ]]; chk e.dd46.t13

# e.dd46.t14 …and in a function body, where the advice is `@args`
run_sash 'fn f { y=$(<$@); echo "${y:!}"; }; f x'
[[ $rc != 0 && -z $out && $err == *SB5045* && $err == *'@args'* ]]; chk e.dd46.t14

# ── DD#70/#71 dual: a value binding used in a boolean context is rejected ──
# A boolean context (if/while/until cond, left of &&/||, operand of !) must
# consume a boolean or exit status; an assignment/declaration (a value
# binding, DD#71) there is a compile error (SB4025).
run_sash 'x=hi && echo $x'
[[ $rc != 0 && -z $out && $err == *'SB4025'* ]]; chk e.br1
run_sash 'if x=foo; then echo t; fi'
[[ $rc != 0 && -z $out && $err == *'SB4025'* ]]; chk e.br2
run_sash 'int n=0; while x=foo; do echo t; done'
[[ $rc != 0 && -z $out && $err == *'SB4025'* ]]; chk e.br3
run_sash 'x=foo || echo y'
[[ $rc != 0 && -z $out && $err == *'SB4025'* ]]; chk e.br4
run_sash '! x=foo'
[[ $rc != 0 && -z $out && $err == *'SB4025'* ]]; chk e.br5
# br6 a typed declaration is also a value binding
run_sash 'if int x=5; then echo t; fi'
[[ $rc != 0 && -z $out && $err == *'SB4025'* ]]; chk e.br6
# br7 (positive) a real status producer is still a valid condition
run_sash 'if true; then echo t; fi'
[[ $rc = 0 && $out = "t" && -z $err ]]; chk e.br7
# br8 (positive) a `[[ ]]` boolean test condition
run_sash 'x=a; if [[ $x == a ]]; then echo t; fi'
[[ $rc = 0 && $out = "t" && -z $err ]]; chk e.br8
# br9 (positive) an assignment as a plain statement (not a condition) is fine
run_sash 'x=foo; echo $x'
[[ $rc = 0 && $out = "foo" && -z $err ]]; chk e.br9
# br10 (positive) an assignment on the RIGHT of || (the consequent) is fine
run_sash 'false || x=set; _=$x; echo done'
[[ $rc = 0 && $out = "done" && -z $err ]]; chk e.br10

# ── 71.1-71.9: a typed declaration is a value binding too (DD#71) ─────────
# DD#71: "an assignment (and typed declaration) is a value binding, not a
# command", so it cannot be a `&&`/`||` operand, a pipeline stage or a
# background job. A declaration took every word to the end of the statement as
# an assignment, so `int n=1 && …` read `&&` as a name and said SB4014
# "expected variable name in declaration" on 71.1-71.4. It now stops at a list
# or pipe operator, as an untyped assignment does, and gets the same verdicts
# (batch-531 B28, journal 537).
# 71.1 a typed declaration as a `&&` operand gets e.br6's verdict
run_sash 'int n=1 && /bin/echo ok
echo "$n"'
[[ $rc != 0 && -z $out \
   && $err == *':1:1: error [SB4025] a declaration is a value binding, not a boolean or exit status'* ]]; chk 71.1
# 71.2 ... and as a `||` operand
run_sash 'int n=1 || /bin/echo ok
echo "$n"'
[[ $rc != 0 && -z $out \
   && $err == *':1:1: error [SB4025] a declaration is a value binding, not a boolean or exit status'* ]]; chk 71.2
# 71.3 as a pipeline stage it is SB4022: the binding would land in the
#      stage's child
run_sash 'int n=1 | /bin/cat
echo "$n"'
[[ $rc != 0 && -z $out \
   && $err == *':1:1: error [SB4022] a variable declaration isn'\''t allowed as a pipeline stage'* ]]; chk 71.3
# 71.4 under `&` it is SB4024, for the same reason
run_sash 'int n=1 &
echo "$n"'
[[ $rc != 0 && -z $out \
   && $err == *':1:1: error [SB4024] a variable declaration isn'\''t allowed in a background job'* ]]; chk 71.4
# 71.5 (positive) a `|` with no blank before it is still part of the value
#      word; only an operator token ends the declaration
run_sash 'str s=a|b
echo "$s"'
[[ $rc = 0 && $out = "a|b" && -z $rerr ]]; chk 71.5
# 71.6-71.8 (journal 537): in a control-flow header the `{` that opens the
# body also ends a declaration, as it ends a command's words there (DD#68).
# The declaration took the `{` as its next name and said SB4014 "expected
# variable name in declaration"; DD#88 makes a typed declaration in a
# condition SB4025, which the bash-style `if int n=$(cmd); then` already was.
# (71.9 pinned that the statement level kept SB4014; a `{` now ends a
# declaration there too, and opens a group SB4082 refuses — brace.sh bc.h21.)
# 71.6 an `if` declaration with a capture
run_sash 'if int n=$(/bin/echo 1) { echo "$n" }'
[[ $rc != 0 && -z $out \
   && $err == *':1:4: error [SB4025] a declaration captures a value, but a capture-condition needs a status or boolean'* ]]; chk 71.6
# 71.7 a `while` declaration without one
run_sash 'while int n=1 { break }'
[[ $rc != 0 && -z $out \
   && $err == *':1:7: error [SB4025] a declaration is a value binding, not a boolean or exit status'* ]]; chk 71.7
# 71.8 an `elif` header
run_sash 'if /bin/false { echo a } elif str s=$(/bin/echo 1) { echo "$s" }'
[[ $rc != 0 && -z $out \
   && $err == *':1:31: error [SB4025] a declaration captures a value, but a capture-condition needs a status or boolean'* ]]; chk 71.8

# ── 71.10-71.24: a binding list ends at `;`, a newline or a closer (DD#71) ──
# q-statement-form-residuals (journal 754). DD#71 rule 3: one binding or
# several, plain or declared, needs `;` or a newline before a following
# statement — SB4085 (binding needs a separator). DD#71 had let `a=foo bar`
# split after the binding; DG retired that (journal 599). Rule 4: a
# whole-statement closer (`}`, `fi`, EOF) supplies the boundary, but a value's
# own closing quote, expansion or initializer does not.
sb4085_env='; unlike bash, a binding is not the environment of a command after it — for an external command'\''s environment, write `/usr/bin/env NAME=VALUE CMD` (DD#53)'
# 71.10 d3: one binding before a command ran the command, then bound `s`
run_sash 's=x /bin/echo hi
echo "$s"'
[[ $rc != 0 && -z $out \
   && $err == *':1:5: error [SB4085] a binding needs `;` or a newline before the next statement — `/bin/echo` starts one here (DD#71)'"$sb4085_env"* ]]; chk 71.10
# 71.11 several bindings need the same separator; the column is the command's
run_sash 'a=one b=two /bin/echo hi'
[[ $rc != 0 && -z $out \
   && $err == *':1:13: error [SB4085] a binding needs `;` or a newline before the next statement — `/bin/echo` starts one here (DD#71)'"$sb4085_env"* ]]; chk 71.11
# 71.12 (positive) the separated twins bind in source order, each value
#       evaluated after the binding before it is written
run_sash 'p=1 q=$p; str u=x v=$u
int n=1 m=$((n+1))
s=x; /bin/echo "$p$q $u$v $n$m $s"'
[[ $rc = 0 && $out = "11 xx 12 x" && -z $rerr ]]; chk 71.12
# 71.13 a value's own closer is not a boundary: a closing quote, `$((…))`
#       and `$(…)` each leave the list open
run_sash 'a="x" /bin/echo hi'
bl_quote=$err
run_sash 'a=$((1+2)) /bin/echo hi'
bl_arith=$err
run_sash 'fn f { echo x }
a=$(f) /bin/echo hi'
[[ $rc != 0 && -z $out \
   && $bl_quote == *':1:7: error [SB4085] a binding needs `;` or a newline before the next statement — `/bin/echo` starts one here (DD#71)'"$sb4085_env"* \
   && $bl_arith == *':1:12: error [SB4085] a binding needs `;` or a newline before the next statement — `/bin/echo` starts one here (DD#71)'"$sb4085_env"* \
   && $err == *':2:8: error [SB4085] a binding needs `;` or a newline before the next statement — `/bin/echo` starts one here (DD#71)'"$sb4085_env"* ]]; chk 71.13
# 71.14 a keyword, test, declaration or `((` after a binding starts a
#       statement too; none is a command, so the environment advice is absent
run_sash 'a=1 if /bin/true { echo "$a" }'
bl_if=$err
run_sash 'a=1 [[ -n $a ]] && echo y'
bl_test=$err
run_sash 'a=1 str b=2'
bl_decl=$err
run_sash 'a=1 (( a++ ))'
bl_arith=$err
run_sash 'fn f { a=1 return }'
[[ $rc != 0 && -z $out \
   && $bl_if == *':1:5: error [SB4085] a binding needs `;` or a newline before the next statement — `if` starts one here (DD#71)'* \
   && $bl_test == *':1:5: error [SB4085] a binding needs `;` or a newline before the next statement — `[[` starts one here (DD#71)'* \
   && $bl_decl == *':1:5: error [SB4085] a binding needs `;` or a newline before the next statement — `str` starts one here (DD#71)'* \
   && $bl_arith == *':1:5: error [SB4085] a binding needs `;` or a newline before the next statement — `((` starts one here (DD#71)'* \
   && $err == *':1:12: error [SB4085] a binding needs `;` or a newline before the next statement — `return` starts one here (DD#71)'* \
   && "$bl_if$bl_test$bl_decl$bl_arith$err" != *'unlike bash'* ]]; chk 71.14
# 71.15 `a= x` has an empty value, so `x` starts a statement; the diagnostic
#       says so, which is what bash's `IFS= read line` means to a reader
run_sash 'a= x'
bl_empty=$err
run_sash 'IFS= read line'
[[ $rc != 0 && -z $out \
   && $bl_empty == *':1:4: error [SB4085] a binding needs `;` or a newline before the next statement — `x` starts one here, because `a=` with a space after it has an empty value (DD#71)'"$sb4085_env"* \
   && $err == *':1:6: error [SB4085] a binding needs `;` or a newline before the next statement — `read` starts one here, because `IFS=` with a space after it has an empty value (DD#71)'"$sb4085_env"* ]]; chk 71.15
# 71.16 (positive) an empty value glued to its `=` binds "" and a later
#       binding still follows it, in a plain list and in a declaration
run_sash 'a= b=1
str c= d=2
echo "[$a][$b][$c][$d]"'
[[ $rc = 0 && $out = "[][1][][2]" && -z $rerr ]]; chk 71.16
# 71.17 a `(` after an empty value cannot begin a collection literal
run_sash 'a= (x y)'
bl_paren=$err
run_sash 'array a= (x y)'
[[ $rc != 0 && -z $out \
   && $bl_paren == *':1:4: error [SB4085] `a=` with a space after it has an empty value, so this `(` cannot begin one — a collection literal touches the operator: `a=(…)` (DD#71)'* \
   && $err == *':1:10: error [SB4085] `a=` with a space after it has an empty value, so this `(` cannot begin one — a collection literal touches the operator: `a=(…)` (DD#71)'* ]]; chk 71.17
# 71.18 (positive) an enclosing closer ends an empty value's statement; each
#       was SB4014 (bad syntax), reading the closer as the value
run_sash 'str a=x
if /bin/true { a= }
fn f { str b= ; /bin/echo "[$b]" }
f
fn g { a=y; a= }
g
if /bin/true; then a= fi
/bin/echo "[$a]"'
[[ $rc = 0 && $out = $'[]\n[]' && -z $rerr ]]; chk 71.18
# 71.19 a list of bindings is not an operand of `&&`/`||`; the column is the
#       second binding, which the diagnostic names
run_sash '/bin/true && a=1 b=2'
bl_and=$err
run_sash '/bin/false || str c=1 d=2'
bl_or=$err
run_sash '/bin/true && str c=1
/bin/echo "$c"'
[[ $rc = 0 && $out = 1 && -z $rerr \
   && $bl_and == *':1:18: error [SB4085] a list of bindings can'\''t be an operand of `&&` (DD#71) — write `cmd && { …; … }` to make each binding conditional, or bind `b` in a statement of its own to bind it regardless'* \
   && $bl_or == *':1:23: error [SB4085] a list of bindings can'\''t be an operand of `||` (DD#71) — write `cmd || { …; … }` to make each binding conditional, or bind `d` in a statement of its own to bind it regardless'* ]]; chk 71.19
# 71.20 a declaration reads later words as names; a word that cannot be one
#       ends it and is SB4085, where it was SB4014 at the declaration
run_sash 'str a=1 "$a"'
bl_quoted=$err
run_sash 'str a=1 if /bin/true { echo hi }'
bl_kw=$err
run_sash 'str a=1 $b'
[[ $rc != 0 && -z $out \
   && $bl_quoted == *':1:9: error [SB4085] a declaration'\''s names run to `;` or a newline, and `"$a"` cannot be one — end the declaration with `;` or a newline before the next statement (DD#71)'* \
   && $bl_kw == *':1:9: error [SB4085] a declaration'\''s names run to `;` or a newline, and `if` cannot be one — end the declaration with `;` or a newline before the next statement (DD#71)'* \
   && $err == *':1:9: error [SB4085] a declaration'\''s names run to `;` or a newline, and `$b` cannot be one — end the declaration with `;` or a newline before the next statement (DD#71)'* ]]; chk 71.20
# 71.21 a word that could be a name is one, so a path is an invalid name
#       (SB4014), and the diagnostic says why it was read as one
run_sash 'int n=1 /bin/echo hi'
[[ $rc != 0 && -z $out \
   && $err == *':1:9: error [SB4014] invalid name `/bin/echo`; use [A-Za-z_][A-Za-z0-9_]* (ASCII letters, digits and `_`, not starting with a digit); a declaration reads each later word as a name until `;` or a newline — end it before a command that follows it'* ]]; chk 71.21
# 71.22 a later declarator named after a builtin is SB5092 (name shadows
#       builtin) with the same advice; a glued one keeps the plain message
run_sash 'int n=1 m=2 echo hi'
bl_bare=$err
run_sash 'int n=1 echo=2'
[[ $rc != 0 && -z $out \
   && $bl_bare == *':1:1: error [SB5092] `echo` is a name the compiler already understands, so it cannot also be a variable (DD#125).'*'Rename the variable; a declaration reads each later word as a name until `;` or a newline — end it before a command that follows it'* \
   && $err == *':1:1: error [SB5092] `echo` is a name the compiler already understands, so it cannot also be a variable (DD#125).'*'Rename the variable'* \
   && $err != *'a declaration reads each later word'* ]]; chk 71.22
# 71.23 ... and one named after a function is SB4019 (name collision), with it
run_sash 'fn g { echo g }
str a=1 g
g'
[[ $rc != 0 && -z $out \
   && $err == *":2:1: error [SB4019] variable 'g' collides with function 'g' — rename one; a declaration reads each later word as a name until \`;\` or a newline — end it before a command that follows it"* ]]; chk 71.23
# 71.24 (positive) a completed brace body, a function definition and a
#       mutating `(( ))` end their statements without a separator
run_sash 'if /bin/true { echo yes } echo done
fn f { echo in } f
int x=0
(( x=1 )) /bin/echo "x=$x"'
[[ $rc = 0 && $out = $'yes\ndone\nin\nx=1' && -z $rerr ]]; chk 71.24

# ── DD#70 (A)/(B) error-model contract ───────────────────────────────
# (B) must-consume booleans: `match` (regex.sh 63.1c-2f) and a bare
# `[[ … ]]`. A bare boolean is a compile error; if/&&/|| consume it;
# `|| :` and `-` both discard it (DD#70 addendum 2026-09-09 — `-` is an
# explicit discard, so it carries the same weight as `|| :`).
# SB4018 is a transform diagnostic and this file's SB4019 (`- !`) a parse
# one; --emit-c surfaces both, so these run in both modes.

# e.b70.tbare a bare `[[ … ]]` result is unused → SB4018
# e.b70.tdash `-` on a `[[ … ]]` discards the result — legal
run_sash 'v=a; [[ $v == a ]]'
[[ $rc != 0 && -z $out && $err == *SB4018* ]]; chk e.b70.tbare

run_sash 'v=a
- [[ $v == a ]]
echo after'
[[ $rc = 0 && $out = "after" && -z $err ]]; chk e.b70.tdash

# DD#70 (B) applies to `!` too, via a DIFFERENT function
# (`check_negation_must_consume`) than the `[[ ]]`/match cases above
# (`check_boolean_must_consume`). Every SB4018 spec covered the latter.

# e.b70.nbare a bare `! X` result is unused → SB4018
run_sash '! true
echo after'
[[ $rc != 0 && -z $out && $err == *SB4018* ]]; chk e.b70.nbare

# e.b70.nif a consuming position takes it
run_sash 'if ! true; then echo T; else echo F; fi'
[[ $rc = 0 && $out = "F" && -z $err ]]; chk e.b70.nif

# e.b70.ndash `- !` is SB4019: `-` and `!` don't combine on one stage, in
# either order (DD#70 2026-10-26 reverses the 2026-09-09 addendum that made
# it legal). SB4019 has several sites, so the message pins this one.
run_sash '- ! true
echo after'
[[ $rc != 0 && -z $out && $err == *SB4019* \
   && $err == *'`-` cannot suppress a `!`-negated command'* ]]; chk e.b70.ndash

# e.b70.tdisc `[[ … ]] || :` explicitly discards the boolean → ok
run_sash 'v=a; [[ $v == a ]] || :
echo done'
[[ $rc = 0 && $out = "done" && -z $err ]]; chk e.b70.tdisc

# e.b70.tand a `[[ … ]] && action` consumes it (runs on true)
run_sash 'v=a; [[ $v == a ]] && echo hit'
[[ $rc = 0 && $out = "hit" && -z $err ]]; chk e.b70.tand

# e.b70.tor a `[[ … ]] || action` consumes it (runs on false)
run_sash 'v=a; [[ $v == b ]] || echo miss'
[[ $rc = 0 && $out = "miss" && -z $err ]]; chk e.b70.tor

# A guard whose test is FALSE skips the action and leaves the test's own
# status behind, so a program ending in an unfired guard exits non-zero.
# `[[ ]]` publishes `$?` like every other status producer; the three forms
# below must agree. Provisional (DG 2026-09-15) — a case can be made for
# reserving non-zero exits for `exit` and aborts, which would flip all three
# together.
# e.b70.tandf an unfired `[[ … ]] &&` guard exits 1, not 0
run_sash 'v=a; [[ $v == b ]] && echo hit'
[[ $rc = 1 && -z $out && -z $err ]]; chk e.b70.tandf
# e.b70.tandfa `(( … )) &&` agrees
run_sash '(( 1 == 2 )) && echo hit'
[[ $rc = 1 && -z $out && -z $err ]]; chk e.b70.tandfa
# e.b70.tandfx an external command's guard agrees
run_sash 'grep -q zzz /dev/null && echo hit'
[[ $rc = 1 && -z $out && -z $err ]]; chk e.b70.tandfx
# e.b70.tandfi the same false test under `if` still exits 0 (no else)
run_sash 'v=a; if [[ $v == b ]]; then echo hit; fi'
[[ $rc = 0 && -z $out && -z $err ]]; chk e.b70.tandfi

# ── `!` precedence + pipeline + suppress (DG 2026-08-19). `!` binds its
# immediate unit (bash-consistent `(!X) && Y`); it cannot negate a pipeline
# (reviewability, SB4040). The parse-time rejects are all modes. ──
# bng.1 `! X && Y` reassociates to `(!X) && Y` (was wrongly SB4018)
run_sash 'if ! /bin/false && /bin/true; then echo Y; else echo N; fi'
[[ $rc = 0 && $out = "Y" && -z $rerr ]]; chk bng.1
# bng.2 `! X && action` runs the action when !X is true
run_sash '! /bin/false && /bin/echo ran'
[[ $rc = 0 && $out = "ran" && -z $rerr ]]; chk bng.2
# bng.3 `! X || action` runs the action when !X is false
run_sash '! /bin/true || /bin/echo ran'
[[ $rc = 0 && $out = "ran" && -z $rerr ]]; chk bng.3
# bng.6 escape hatch: a pipeline wrapped in a predicate function negates
run_sash 'f() { if /bin/false | /bin/cat; then return 0; fi; return 1 }
if ! f; then echo neg; fi'
[[ $rc = 0 && $out = "neg" && -z $rerr ]]; chk bng.6
# bng.4 `!` on a pipeline is rejected — reviewer can't see `!`'s scope (SB4040)
run_sash 'if ! /bin/true | /bin/cat; then echo x; fi'
[[ $rc != 0 && -z $out && $err == *SB4040* ]]; chk bng.4
# bng.5 `- !` is SB4019, the mirror of bng.11's `! -` (DD#70 2026-10-26).
# `!` inverts a status and `-` discards it, so asking for both is
# contradictory; a plain `- cmd` says what was meant.
run_sash '- ! /bin/false
echo after'
[[ $rc != 0 && -z $out && $err == *SB4019* \
   && $err == *'`-` cannot suppress a `!`-negated command'* ]]; chk bng.5

# ── DD#70 terminal-segment negation (DG 2026-08-31): `!` may negate the FINAL
# pipeline stage (`a | ! b`), which supplies the pipeline's result — the same
# `!` a standalone simple command allows. Its status is inverted (0↔nonzero)
# before the DD#55 worst-of. A `!` on a non-terminal stage is SB4040 (a
# plumbing status a reviewer can't trace). Both backends implement it. ──
# bng.7 `a | ! b` — b fails (no match) → `!` true → the branch is taken
run_sash 'if /bin/echo abc | ! /bin/grep -q z; then echo T; else echo F; fi'
[[ $rc = 0 && $out = "T" && -z $rerr ]]; chk bng.7
# bng.8 `a | ! b` — b matches → `!` false → the else branch
run_sash 'if /bin/echo xyz | ! /bin/grep -q y; then echo T; else echo F; fi'
[[ $rc = 0 && $out = "F" && -z $rerr ]]; chk bng.8
# bng.9 negation is on the TERMINAL stage of a 3-stage pipeline
run_sash 'if /bin/echo abc | /bin/cat | ! /bin/grep -q z; then echo T; else echo F; fi'
[[ $rc = 0 && $out = "T" && -z $rerr ]]; chk bng.9
# bng.10 `!` on a NON-terminal stage (`a | ! b | c`) is rejected — SB4040
run_sash '/bin/echo abc | ! /bin/grep abc | /bin/cat'
[[ $rc != 0 && -z $out && $err == *SB4040* ]]; chk bng.10
# bng.11 `! -` is rejected: `-` has already discarded the result, so `!` has
# nothing left to invert. A composition error, not a must-consume one; its
# mirror `- !` is SB4019 too (bng.5).
run_sash '/bin/echo abc | ! - /bin/grep -q z'
[[ $rc != 0 && -z $out && $err == *SB4019* ]]; chk bng.11
# bng.12 `return ! X | Y` — a non-terminal `!` in a return producer → SB4040
#        (was the confusing bare-`!` SB4014)
run_sash 'f() { return ! /bin/echo abc | /bin/grep -q z }
if f; then echo T; fi'
[[ $rc != 0 && -z $out && $err == *SB4040* ]]; chk bng.12
# bng.13-bng.26 (journal 537; DD#70 2026-10-26): `-` and `!` on one stage are
# SB4019 wherever they meet, an unconsumed terminal `!` is SB4018, and a `!` on
# a `{ }` group in a condition is still a group condition.
# bng.13 `! - a | b` is bng.11's `! -` at the head of a pipeline; it was
#        SB4018 (batch-531 n1)
run_sash '! - /bin/echo a | /bin/cat
echo after'
[[ $rc != 0 && -z $out \
   && $err == *':1:1: error [SB4019] `!` cannot negate a `-`-suppressed command'* ]]; chk bng.13
# bng.14 ... and in a condition, where it compiled (batch-531 n5)
run_sash 'if ! - /bin/echo a | /bin/false { echo y } else { echo n }
echo after'
[[ $rc != 0 && -z $out \
   && $err == *':1:4: error [SB4019] `!` cannot negate a `-`-suppressed command'* ]]; chk bng.14
# bng.15 `a | - ! b` is bng.5's `- !` on the final stage; it was the
#        compound-stage SB4022 (batch-531 n2)
run_sash '/bin/echo a | - ! /bin/cat
echo after'
[[ $rc != 0 && -z $out \
   && $err == *':1:15: error [SB4019] `-` cannot suppress a `!`-negated command'* ]]; chk bng.15
# bng.16 `- !` on a `{ }` group, which compiled
run_sash '- ! { /bin/true }
echo after'
[[ $rc != 0 && -z $out \
   && $err == *':1:1: error [SB4019] `-` cannot suppress a `!`-negated command'* ]]; chk bng.16
# bng.17 a terminal `!` that nothing consumes is SB4018, the verdict a
#        standalone `! cmd` gets (DD#70 2026-08-31: "the same `!` a
#        standalone simple command takes"). It aborted at run time with
#        "/bin/true: command failed (exit 1)". The advice no longer offers
#        `-` or `|| :`, which would discard the status `!` inverted
run_sash '/bin/true | ! /bin/true
echo after'
[[ $rc != 0 && -z $out \
   && $err == *':1:13: error [SB4018] `!` result is unused — consume it with if/`&&`/`||`, or write `- cmd` without the `!`'* ]]; chk bng.17
# bng.18 ... under `&` (was the compound-stage SB4022)
run_sash '/bin/true | ! /bin/true &
- wait
echo after'
[[ $rc != 0 && -z $out \
   && $err == *':1:13: error [SB4018] `!` result is unused — consume it with if/`&&`/`||`, or write `- cmd` without the `!`'* ]]; chk bng.18
# bng.19 ... as a capture's last statement, whose status is unchecked
#        (it compiled)
run_sash 'x=$(/bin/echo a | ! /bin/false)
echo "[${x:!}]"'
[[ $rc != 0 && -z $out \
   && $err == *':1:19: error [SB4018] `!` result is unused — consume it with if/`&&`/`||`, or write `- cmd` without the `!`'* ]]; chk bng.19
# bng.20 (positive) a return producer consumes a terminal `!`
run_sash 'fn p { return /bin/echo abc | ! /bin/grep -q z }
if p { echo t } else { echo f }'
[[ $rc = 0 && $out = "t" && -z $rerr ]]; chk bng.20
# bng.21 `if ! { … }` is a `{ }` group condition, which DD#68 bans; the
#        `!` hid it (it printed `n`)
run_sash 'if ! { /bin/true } { echo y } else { echo n }'
[[ $rc != 0 && -z $out \
   && $err == *':1:6: error [SB4027] a `{ }` group cannot be a condition'* ]]; chk bng.21
# bng.27 `! { … }` as a `&&` operand at statement level, once a positive
#        (bng.22): the group is retired (SB4082), and a function negates
run_sash '! { /bin/false } && echo y'
[[ $rc != 0 && -z $out && $err == *':1:3: error [SB4082]'* \
   && $err == *'make the commands a function and negate its call: `! name`'* ]]; chk bng.27
# bng.28 ... and as a return producer (once bng.23)
run_sash 'fn f { return ! { /bin/true } }
if f { echo y } else { echo n }'
[[ $rc != 0 && -z $out && $err == *':1:17: error [SB4082]'* \
   && $err == *'make the commands a function and negate its call: `! name`'* ]]; chk bng.28
# bng.24 ran a negated loop as a condition operand. It is retired (journal
#        750): a loop has no status for `!` to invert (DD#143), and slot.5
#        pins the refusal of its program.
# bng.25 pinned that `- until` parses like `- while` (it was SB4014
#        "expected expression" at its condition). It is retired, journal 741:
#        `-` before any compound is now refused (DD#55). bng.26 keeps the
#        parse honest, since only a parsed `until` reaches the refusal, whose
#        message names the loop.
run_sash 'int n=0
- until (( n >= 2 )) { n+=1 }
echo "$n"'
[[ $rc != 0 && -z $out \
   && $err == *':2:1: error [SB4014] `-` suppresses one command, and an `until` loop is a compound'* \
   && $err == *'`until … { - cmd }`'* ]]; chk bng.26

# e.b70.fndisc `f || :` does NOT discard a `-> int` function's return.
# DD#70 offered `|| :` as the discard for an `-> int` function, but by DD#74
# that is `f` as a `||` operand — a boolean context, and an int function's
# `return N` is a value, not a status. DG (2026-09-24) took the rejection:
# one consistent rule, and `- f` (DD#70 addendum) is both available and the
# spelling DG preferred anyway. `- f` is pinned by 74.48.
run_sash 'fn f -> int { return 3 }
f || :
echo done'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk e.b70.fndisc

# (A) abort channel: a CAUGHT failure prints NOTHING to stderr (the
# `<argv0>: …` diagnostic is only for an *uncaught* abort).
# e.a70.silent `if /bin/false` → else branch, no runtime diagnostic
run_sash 'if /bin/false; then echo y; else echo n; fi'
[[ $rc = 0 && $out = "n" && -z $rerr ]]; chk e.a70.silent

# Unchecked runtime patterns refuse before the consumer, even in a condition
# (DD132; replaces e.a70.regcomp's old runtime-error contract).
run_sash 'p="[bad"
if match hello "$p"; then echo y; else echo n; fi'
[[ $rc != 0 && $err == *SB5106* ]]; chk regexproof.82

# 55.41 an external command in a `while` condition is CAUGHT (a nonzero exit
#       ends the loop), like `if` — it must not abort. bash: `done`, rc 0.
#       Regression: the while-condition command was not marked unchecked
#       (only `if`/Branch conditions were), so it aborted on the terminating
#       false evaluation.
run_sash 'while /bin/false; do echo x; done; echo done'
[[ $rc = 0 && $out = "done" && -z $err && -z $rerr ]]; chk 55.41

# cmdvar.1 a variable used as a command name is a COMPILE error (a command
#          can't be resolved at runtime — DD#23). Was a runtime crash
#          ("bug: bare command passed to sash_exec"). const is no exception
#          yet (const-fold is a future task).
run_sash 'x=/usr/bin/echo; $x hi'
[[ $rc != 0 && -z $out && $err == *SB5011* ]]; chk cmdvar.1
run_sash 'const x=/usr/bin/echo; $x hi'
[[ $rc != 0 && -z $out && $err == *SB5011* ]]; chk cmdvar.2

# relpath.* DD#23: a relative external path (`./x`, `foo/bar`) is a COMPILE
# error (SB5051) — a resolved external head must be absolute so it can't bind
# to the runtime cwd ("no PATH injection, no search ambiguity"). Uniform across
# positions: a top-level head, inside `$( )`, a pipeline stage and an `exec`
# target. An absolute
# path still compiles+runs; a bare unknown name is still "not found" (SB5011),
# NOT a relative-path error (the two are distinct).
run_sash 'foo/bar baz'
[[ $rc != 0 && -z $out && $err == *SB5051* ]]; chk relpath.1
run_sash './tool -a'
[[ $rc != 0 && -z $out && $err == *SB5051* ]]; chk relpath.2
run_sash 'x=$(./tool -a); echo $x'
[[ $rc != 0 && -z $out && $err == *SB5051* ]]; chk relpath.3
run_sash '/bin/echo ok'
[[ $rc = 0 && $out = "ok" && -z $err ]]; chk relpath.4
run_sash 'nosuchcmd991 x'
[[ $rc != 0 && $err == *SB5011* && $err != *SB5051* ]]; chk relpath.5
run_sash './tool a | /bin/cat'
[[ $rc != 0 && -z $out && $err == *SB5051* ]]; chk relpath.6
# An `exec` target was told it was "not found", though nothing looked for it.
run_sash 'exec ./tool -a'
[[ $rc != 0 && -z $out && $err == *":1:6: error [SB5051] relative external path './tool' — DD#23 requires an absolute path (starting with '/')" ]]; chk relpath.7

# cmdpath.* DD#23/SB5095: an ABSOLUTE command head skips the PATH search, but
# the compiler still knows whether the program is there and whether it can be
# run. Until SB5095 that was the one spelling of "this program is not here"
# nobody checked — a bare name is SB5011 and a relative one SB5051, both at
# compile time, while the path the author was most explicit about compiled
# clean and became a runtime 127.
#
# "Not there" is only one of the faults. A directory, a FIFO and a
# regular file with no execute bit are all PRESENT, and none of them can be
# `exec`ed; the diagnostic names which, because "command not found" for a
# mode-0644 file sends the reader looking for the wrong thing.
run_sash '/nonexistent_cp991'
[[ $rc != 0 && -z $out && $err == *SB5095* && $err == *"no such file"* ]]; chk cmdpath.1
run_sash '/tmp'
[[ $rc != 0 && -z $out && $err == *SB5095* && $err == *"is a directory"* ]]; chk cmdpath.2
mkfifo cp991_fifo || exit 1
run_sash "$PWD/cp991_fifo"
[[ $rc != 0 && -z $out && $err == *SB5095* && $err == *"not a regular file"* ]]; chk cmdpath.3
rm -f cp991_noexec; printf 'not a program\n' > cp991_noexec; chmod 444 cp991_noexec
run_sash "$PWD/cp991_noexec"
[[ $rc != 0 && -z $out && $err == *SB5095* && $err == *"0444"* \
   && $err == *"no execute permission"* ]]; chk cmdpath.4

# Uniform across positions, exactly as SB5051 is: the rule is a property of a
# command head, not of the statement it sits in. `-` and `&` are the two that
# matter most — both are ways of saying "I am not handling this", and neither
# is a licence to name a program that cannot run.
run_sash '/bin/echo hi | /nonexistent_cp991'
[[ $rc != 0 && $err == *SB5095* ]]; chk cmdpath.5
run_sash 'x=$(/nonexistent_cp991)
echo "$x"'
[[ $rc != 0 && -z $out && $err == *SB5095* ]]; chk cmdpath.6
run_sash '- /nonexistent_cp991'
[[ $rc != 0 && $err == *SB5095* ]]; chk cmdpath.7
run_sash '/nonexistent_cp991 &
- wait'
[[ $rc != 0 && $err == *SB5095* ]]; chk cmdpath.8

# `exec` replaces the process image, so a target that cannot run is worse
# there than anywhere else — there is no process left to report it.
run_sash 'exec /nonexistent_cp991'
[[ $rc != 0 && $err == *SB5095* && $err == *"exec"* ]]; chk cmdpath.9
run_sash 'exec /tmp'
[[ $rc != 0 && $err == *SB5095* && $err == *"is a directory"* ]]; chk cmdpath.10

# The controls. Without these, a compiler that rejected every absolute head
# would pass cmdpath.1-10.
run_sash '/bin/echo ok'
[[ $rc = 0 && $out = "ok" && -z $err ]]; chk cmdpath.11
run_sash 'exec /bin/echo ok'
[[ $rc = 0 && $out = "ok" && -z $err ]]; chk cmdpath.12
# A symlink to a program IS a program: `metadata`, not `symlink_metadata`.
rm -f cp991_link; ln -s /bin/echo cp991_link
run_sash "$PWD/cp991_link ok"
[[ $rc = 0 && $out = "ok" && -z $err ]]; chk cmdpath.13
# DD#23 names `[[ -x PATH ]]` as the RUNTIME existence test that replaces
# `command -v`. It is a test, not a command head, so SB5095 must not touch it
# — rejecting this would delete the escape the DD prescribes.
run_sash 'if [[ -x /nonexistent_cp991 ]]; then echo y; else echo n; fi'
[[ $rc = 0 && $out = "n" && -z $err ]]; chk cmdpath.14
# The three diagnostics stay distinct: bare is SB5011, relative is SB5051.
run_sash 'nosuchcmd992 x'
[[ $rc != 0 && $err == *SB5011* && $err != *SB5095* ]]; chk cmdpath.15
run_sash './nosuchcmd992 x'
[[ $rc != 0 && $err == *SB5051* && $err != *SB5095* ]]; chk cmdpath.16

# cmdpath.17 the same rule applied to the PATH search itself: a candidate
# that is present but not executable does not win it. Before SB5095 the
# search tested `is_file()`, so an unreadable-as-a-program file early in PATH
# resolved, shadowing the real tool, and the failure arrived at `exec` time
# with the shadowing path baked into the binary.
rm -rf cp991_d1 cp991_d2; mkdir -p cp991_d1 cp991_d2
printf 'not a program\n' > cp991_d1/cptool991; chmod 444 cp991_d1/cptool991
printf '#!/bin/sh\necho second\n' > cp991_d2/cptool991; chmod 755 cp991_d2/cptool991
_cp991_path=$PATH
PATH="$PWD/cp991_d1:$PWD/cp991_d2:$PATH"
run_sash 'cptool991'
PATH=$_cp991_path
[[ $rc = 0 && $out = "second" && -z $err ]]; chk cmdpath.17
rm -rf cp991_d1 cp991_d2 cp991_noexec cp991_link

# cmdpath.18-23 SB5117 (journal 739, DD23 rule 8): an executed path is listed in the
# program's manifest, so it is written in its one spelling and reads as what
# it is. Spelling is a property of the text, so it is checked before the file
# is looked for: a path that names nothing is refused for its spelling alone.
spelling="a program's manifest lists each path it runs in one spelling"
legible="a program's manifest lists the paths it runs, so each must read as what it is; give the program a plain path, such as a symlink to it with a plain name"

# cmdpath.18 an empty component, a `.` component and a trailing `/` each give
#            a path a second spelling; the advice is the one.
ok=1
for head in /usr//bin/true /usr/./bin/true /usr/bin/true/ /usr/bin/true/. /nonexistent_cp991//x; do
    case $head in
        /usr//bin/true) why='holds an empty component (`//`)' fix=/usr/bin/true ;;
        /usr/./bin/true | /usr/bin/true/.) why='holds a `.` component' fix=/usr/bin/true ;;
        /usr/bin/true/) why='ends in `/`' fix=/usr/bin/true ;;
        /nonexistent_cp991//x) why='holds an empty component (`//`)' fix=/nonexistent_cp991/x ;;
    esac
    run_sash "$head"
    [[ $rc != 0 && -z $out && $err != *$'\n'* \
       && $err == *":1:1: error [SB5117] command path '$head' $why — $spelling; write '$fix'" ]] || ok=0
done
[[ $ok = 1 ]]; chk cmdpath.18

# cmdpath.19 a `..` component is refused, not resolved in the text: the
#            kernel takes it from where a symlink before it leads.
run_sash '/usr/bin/../bin/true'
[[ $rc != 0 && -z $out && $err != *$'\n'* \
   && $err == *":1:1: error [SB5117] command path '/usr/bin/../bin/true' holds a \`..\` component — the kernel takes \`..\` from wherever a symlink before it leads, not from the text; write the path without it" ]]; chk cmdpath.19

# cmdpath.20 a path must read as what it is: a trailing space, a whitespace
#            character other than space, a control character (ESC, and a
#            newline, which the message once printed raw) and an invisible
#            one are each refused, and shown escaped. The last three are
#            written with `$'…'`, since the source cannot hold them raw
#            (SB4081, srctext.*).
cp_heads=("'/usr/bin/true '" $'/usr/bin/true\xc2\xa0' "\$'/usr/bin/true\\x1b'" "\$'/usr/bin/true\\n'"
    "\$'/usr/bin/true\\u200b'")
cp_shown=('/usr/bin/true ' '/usr/bin/true\u00A0' '/usr/bin/true\u001B' '/usr/bin/true\u000A'
    '/usr/bin/true\u200B')
cp_whys=('ends in a space' 'holds U+00A0, a whitespace character other than space'
    'holds U+001B, a control character' 'holds U+000A, a control character'
    'holds U+200B, an invisible character')
ok=1
for i in "${!cp_heads[@]}"; do
    run_sash "${cp_heads[i]}"
    [[ $rc != 0 && -z $out && $err != *$'\n'* \
       && $err == *":1:1: error [SB5117] command path '${cp_shown[i]}' ${cp_whys[i]} — $legible" ]] || ok=0
done
[[ $ok = 1 ]]; chk cmdpath.20

# cmdpath.21 ...and a bare name likewise, before PATH is searched for it.
cp_heads=("'true '" $'tr\xc2\xa0ue' "\$'tr\\x1bue'" "\$'tr\\nue'" "\$'tr\\u200bue'")
cp_shown=('true ' 'tr\u00A0ue' 'tr\u001Bue' 'tr\u000Aue' 'tr\u200Bue')
ok=1
for i in "${!cp_heads[@]}"; do
    run_sash "${cp_heads[i]}"
    [[ $rc != 0 && -z $out && $err != *$'\n'* \
       && $err == *":1:1: error [SB5117] command '${cp_shown[i]}' ${cp_whys[i]} — $legible" ]] || ok=0
done
[[ $ok = 1 ]]; chk cmdpath.21

# cmdpath.22 an `exec` target is an executed path like any command head.
ok=1
run_sash 'exec /usr//bin/true'
[[ $rc != 0 && -z $out && $err != *$'\n'* \
   && $err == *":1:6: error [SB5117] \`exec\` target '/usr//bin/true' holds an empty component (\`//\`) — $spelling; write '/usr/bin/true'" ]] || ok=0
run_sash "exec 'true '"
[[ $rc != 0 && -z $out && $err != *$'\n'* \
   && $err == *":1:6: error [SB5117] \`exec\` target 'true ' ends in a space — $legible" ]] || ok=0
run_sash "exec \$'tr\\x1bue'"
[[ $rc != 0 && -z $out && $err != *$'\n'* \
   && $err == *":1:6: error [SB5117] \`exec\` target 'tr\\u001Bue' holds U+001B, a control character — $legible" ]] || ok=0
[[ $ok = 1 ]]; chk cmdpath.22

# cmdpath.23 the controls: a space inside a name reads as itself, so such a
#            path runs, and one that names nothing is refused for that
#            (SB5095), not for its spelling.
rm -rf 'cp991 dir'; mkdir 'cp991 dir' && cp /bin/echo 'cp991 dir/say'
run_sash "'$PWD/cp991 dir/say' hi"
ok=0; [[ $rc = 0 && $out = hi && -z $err ]] && ok=1
run_sash "'/usr/bin/tr ue'"
[[ $ok = 1 && $rc != 0 && -z $out && $err != *$'\n'* \
   && $err == *":1:1: error [SB5095] command path '/usr/bin/tr ue' is not an executable program — no such file" ]]; chk cmdpath.23
rm -rf 'cp991 dir'

# srctext.1-8 SB4081 (journal 739, DD142): a program's text holds only what a
# reader can see for what it is. TAB and LF are the only control characters
# it may hold, and it holds no invisible (default-ignorable) character, which
# could make the code read differently from how it runs. The rule reads the
# text before the lexer does, so it is the only error reported. A whitespace
# character other than space is left alone: it reads as a space, which is
# harmless in a string or comment, and SB5117 refuses it in an executed path.
# The line and paragraph separators are the exception (srctext.8).
controls="TAB and LF are the only ones a program's text may hold, because a reader cannot see the rest for what they are"
invisible="it can make the code read differently from how it runs"

# srctext.1 a carriage return is named, with the fix for the usual cause: a
#           file saved with CRLF line endings.
run_sash $'echo a\necho hi\r\necho c'
[[ $rc != 0 && -z $out && $err != *$'\n'* \
   && $err == *":2:8: error [SB4081] the source holds U+000D, a control character (a carriage return) — a line ends in LF alone; save the file with LF line endings" ]]; chk srctext.1

# srctext.2 ...and so is a byte-order mark that starts the source. sash does
#           not skip one, so it would be the first character of a word.
run_sash $'\xef\xbb\xbfecho hi'
[[ $rc != 0 && -z $out && $err != *$'\n'* \
   && $err == *":1:1: error [SB4081] the source starts with U+FEFF, an invisible character (a byte-order mark) — UTF-8 needs none, and sash does not skip one; save the file as UTF-8 without a BOM" ]]; chk srctext.2

# srctext.3 anywhere else U+FEFF is one more invisible character.
run_sash $'echo a\xef\xbb\xbf'
[[ $rc != 0 && -z $out && $err != *$'\n'* \
   && $err == *":1:7: error [SB4081] the source holds U+FEFF, an invisible character — $invisible; remove it, or write \`\$'\\uFEFF'\` to put one in a string" ]]; chk srctext.3

# srctext.4 every other control character is refused where it stands, in a
#           comment as in code (ESC, NEL, DEL, VT, FF), with the escape that
#           puts one in a string. It is reported alone: the last source's
#           parse error is never reached.
ok=1
for src in $'echo a\x1bb' $'# note\xc2\x85x\necho hi' $'echo a\x7f' $'echo a\x0bb' $'echo a\x0cb' \
    $'echo a\x1bb\nif then'; do
    case $src in
        *$'\x1b'*) point=001B ;;
        *$'\xc2\x85'*) point=0085 ;;
        *$'\x7f'*) point=007F ;;
        *$'\x0b'*) point=000B ;;
        *$'\x0c'*) point=000C ;;
    esac
    run_sash "$src"
    [[ $rc != 0 && -z $out && $err != *$'\n'* \
       && $err == *":1:7: error [SB4081] the source holds U+$point, a control character — $controls; remove it, or write \`\$'\\u$point'\` to put one in a string" ]] || ok=0
done
[[ $ok = 1 ]]; chk srctext.4

# srctext.5 an invisible character is refused where it stands: ZWSP, an RLO
#           in a comment, VS16 and ZWJ.
ok=1
for src in $'echo a\xe2\x80\x8bb' $'# note \xe2\x80\xae x\necho hi' $'echo a\xef\xb8\x8f' $'echo a\xe2\x80\x8db'; do
    case $src in
        *$'\xe2\x80\x8b'*) point=200B col=7 ;;
        *$'\xe2\x80\xae'*) point=202E col=8 ;;
        *$'\xef\xb8\x8f'*) point=FE0F col=7 ;;
        *$'\xe2\x80\x8d'*) point=200D col=7 ;;
    esac
    run_sash "$src"
    [[ $rc != 0 && -z $out && $err != *$'\n'* \
       && $err == *":1:$col: error [SB4081] the source holds U+$point, an invisible character — $invisible; remove it, or write \`\$'\\u$point'\` to put one in a string" ]] || ok=0
done
[[ $ok = 1 ]]; chk srctext.5

# srctext.6 a NUL is a control character like the rest. No argument can hold
#           one, so this source is a file.
printf 'echo a\0b\n' > srctext6.sash
timeout "${SPEC_COMPILE_TIMEOUT:-$SPEC_TIMEOUT}" "${SASH:-sash}" srctext6.sash -o srctext6-bin \
    </dev/null >srctext6.out 2>srctext6.err; rc=$?
[[ $rc = 1 && ! -s srctext6.out && ! -e srctext6-bin \
   && $(<srctext6.err) = "srctext6.sash:1:7: error [SB4081] the source holds U+0000, a control character — $controls; remove it, or write \`\$'\\u0000'\` to put one in a string" ]]; chk srctext.6
rm -f srctext6.sash srctext6.out srctext6.err

# srctext.7 the controls: a TAB, and a no-break space in a comment and in a
#           string, compile; and `$'\u200b'` puts an invisible character in a
#           string, as the advice says.
run_sash $'echo\ta\n# note\xc2\xa0x\necho "b\xc2\xa0c"\necho $\'\\u200b\''
[[ $rc = 0 && -z $err && $out = $'a\nb\xc2\xa0c\n\xe2\x80\x8b' ]]; chk srctext.7

# srctext.8 the line and paragraph separators are refused where they stand,
#           as a carriage return is: an editor may break the line at one, so
#           the end of a comment can show as a line of code while sash reads
#           on. `$'\u2028'` still puts one in a string.
ok=1
for src in $'# note\xe2\x80\xa8exit 1\necho hi' $'echo "a\xe2\x80\xa9b"'; do
    case $src in
        *$'\xe2\x80\xa8'*) point=2028 name="a line separator" col=7 ;;
        *$'\xe2\x80\xa9'*) point=2029 name="a paragraph separator" col=8 ;;
    esac
    run_sash "$src"
    [[ $rc != 0 && -z $out && $err != *$'\n'* \
       && $err == *":1:$col: error [SB4081] the source holds U+$point, a whitespace character other than space ($name) — a line ends in LF alone, and an editor may break the line here where sash does not; remove it, or write \`\$'\\u$point'\` to put one in a string" ]] || ok=0
done
run_sash $'echo $\'a\\u2028b\''
[[ $ok = 1 && $rc = 0 && -z $err && $out = $'a\xe2\x80\xa8b' ]]; chk srctext.8

# ── Compound-condition catch (DD#55; DG 2026-08-19). `&&`/`||` operands in a
# condition are caught (not aborted); an if-body's final command is bare → it
# aborts.
# cc.1 `&&` RHS failure is caught → else branch
run_sash 'if /bin/true && /bin/false; then echo Y; else echo N; fi'
[[ $rc = 0 && $out = "N" && -z $rerr ]]; chk cc.1
# cc.2 `||` both sides fail → condition false → else (the `||` $?-reset fix)
run_sash 'if /bin/false || /bin/false; then echo Y; else echo N; fi'
[[ $rc = 0 && $out = "N" && -z $rerr ]]; chk cc.2
# cc.3 pinned that `if a; b` aborted on the non-final `a`. It is retired
# (journal 750): a condition is one producer (DD#143), and slot.2 pins the
# refusal of its program.
# cc.4 a failing if-body final command aborts (bare-command-uncaught)
run_sash 'if /bin/true; then /bin/false; fi'
[[ $rc != 0 && -z $out ]]; chk cc.4

# ── cnd.1-cnd.26: what may stand as a condition (journal 537) ─────────────
# An empty condition compiled (cnd.1-4). A `{ }` group, which
# DD#68 bans as a condition, got in behind `&&`, `elif` or `-` (cnd.25, 6, 7;
# behind `&&` it is now the `if` shorthand, which has no status: cnd.25-26), and
# a dispatch form, which SB4028 bans, got in the same ways (cnd.8-10, cnd.19)
# and in the other boolean positions: a `return` producer and an `&&`/`||`
# operand (cnd.14-17, cnd.20, cnd.21). Behind `! -` it drew `-`'s SB4019
# instead (cnd.13). A group that was already rejected is now reported at its
# `{` (cnd.22-24).
# cnd.1 `if then`
run_sash 'if then echo y; fi
echo after'
[[ $rc != 0 && -z $out \
   && $err == *':1:4: error [SB4027] this header has no condition'* ]]; chk cnd.1
# cnd.2 `while do`
run_sash 'while do echo y; break; done
echo after'
[[ $rc != 0 && -z $out \
   && $err == *':1:7: error [SB4027] this header has no condition'* ]]; chk cnd.2
# cnd.3 `until do`
run_sash 'until do echo y; done
echo after'
[[ $rc != 0 && -z $out \
   && $err == *':1:7: error [SB4027] this header has no condition'* ]]; chk cnd.3
# cnd.4 `elif then`
run_sash 'if /bin/false; then echo n; elif then echo y; fi
echo after'
[[ $rc != 0 && -z $out \
   && $err == *':1:34: error [SB4027] this header has no condition'* ]]; chk cnd.4
# cnd.25 a braced `&&` operand in a condition once printed `y`, and was then
#        a group condition (cnd.5). It is now `cmd && { … }`, an `if`
#        statement, which has no status for a condition to test
run_sash 'if /bin/true && { /bin/true } { echo y }'
[[ $rc != 0 && -z $out \
   && $err == *':1:17: error [SB4027] `cmd && { … }` can'\''t stand in a condition — it is an `if` statement, which has no status to test'* ]]; chk cnd.25
# cnd.26 ... and the `||` spelling
run_sash 'if /bin/false || { /bin/true } { echo y }'
[[ $rc != 0 && -z $out \
   && $err == *':1:18: error [SB4027] `cmd || { … }` can'\''t stand in a condition — it is an `if` statement, which has no status to test'* ]]; chk cnd.26
# cnd.6 ... as an `elif` condition
run_sash 'if /bin/false; then echo n; elif { /bin/true; }; then echo y; fi'
[[ $rc != 0 && -z $out \
   && $err == *':1:34: error [SB4027] a `{ }` group cannot be a condition'* ]]; chk cnd.6
# cnd.7 ... behind a `-`; it printed `in clean` and `done` (batch-531
#       B112). The SB4072 that follows it is a known parse-error cascade
run_sash 'int n=0
while - { x=clean; (( n < 1 )) } { n+=1; echo "in $x" }
echo done'
[[ $rc != 0 && -z $out \
   && $err == *':2:9: error [SB4027] a `{ }` group cannot be a condition'* ]]; chk cnd.7
# cnd.8 the dispatch form composes only as a statement (DD#66), never as a
#       condition. Behind `-` it printed `d` and `y`, as cnd.9 and cnd.10 did
run_sash 'str x=a
if - [[ $x == a { echo d } ]] { echo y }'
[[ $rc != 0 && -z $out \
   && $err == *':2:6: error [SB4028] the `[[ ]]` dispatch form is a statement, not a boolean'* ]]; chk cnd.8
# cnd.9 ... as an `elif` condition
run_sash 'str x=a
if /bin/false { echo n } elif [[ $x == a { echo d } ]] { echo y }'
[[ $rc != 0 && -z $out \
   && $err == *':2:31: error [SB4028] the `[[ ]]` dispatch form is a statement, not a boolean'* ]]; chk cnd.9
# cnd.10 ... as a condition's `&&` operand
run_sash 'str x=a
if /bin/true && [[ $x == a { echo d } ]] { echo y }'
[[ $rc != 0 && -z $out \
   && $err == *':2:17: error [SB4028] the `[[ ]]` dispatch form is a statement, not a boolean'* ]]; chk cnd.10
# cnd.11 (positive) a comma list splits into several statements (DD#31),
#        which the parser holds as a group; that group is not a `{ }`
#        condition
run_sash 'int a=0
if (( a++, a > 0 )) { echo "y$a" } else { echo "n$a" }'
[[ $rc = 0 && $out = "y1" && -z $rerr ]]; chk cnd.11
# cnd.12 (positive) ... nor in a `while`
run_sash 'int a=0
while (( a++, a < 3 )) { echo "w$a" }'
[[ $rc = 0 && $out = $'w1\nw2' && -z $rerr ]]; chk cnd.12
# cnd.13 the dispatch is named behind `! -` too, not the `-`
run_sash 'str x=a
! - [[ $x == a { echo d } ]]'
[[ $rc != 0 && -z $out \
   && $err == *':2:1: error [SB4028] the `[[ ]]` dispatch form is a statement, not a boolean'* ]]; chk cnd.13
# cnd.14 a `return` producer supplies a status, so it is a boolean
#        position; it printed `d` and `y`
run_sash 'fn f { return [[ $1 == a { echo d } ]] }
if f a { echo y }'
[[ $rc != 0 && -z $out \
   && $err == *':1:15: error [SB4028] the `[[ ]]` dispatch form is a statement, not a boolean'* ]]; chk cnd.14
# cnd.15 ... and so is an `&&`/`||` operand at statement level; it printed `d`
run_sash 'str x=a
/bin/true && [[ $x == a { echo d } ]]'
[[ $rc != 0 && -z $out \
   && $err == *':2:14: error [SB4028] the `[[ ]]` dispatch form is a statement, not a boolean'* ]]; chk cnd.15
# cnd.16 ... behind a `-` (likewise)
run_sash 'str x=a
/bin/true && - [[ $x == a { echo d } ]]'
[[ $rc != 0 && -z $out \
   && $err == *':2:16: error [SB4028] the `[[ ]]` dispatch form is a statement, not a boolean'* ]]; chk cnd.16
# cnd.17 ... and inside a `return` producer's list; it printed `d` and `y`
run_sash 'fn f { return /bin/true && [[ $1 == a { echo d } ]] }
if f a { echo y }'
[[ $rc != 0 && -z $out \
   && $err == *':1:28: error [SB4028] the `[[ ]]` dispatch form is a statement, not a boolean'* ]]; chk cnd.17
# DD#139 retired cnd.18, a dispatch as a capture's whole body: a capture holds
# one producer, so that is SB5113 (misc.sh's cap.46), not a statement in a body.
# cnd.19 a dispatch in the keyword spelling of `elif` (cnd.9 is the brace
#        one); it printed `d` and `y`
run_sash 'str x=a
if /bin/false; then echo n; elif [[ $x == a { echo d } ]]; then echo y; fi'
[[ $rc != 0 && -z $out \
   && $err == *':2:34: error [SB4028] the `[[ ]]` dispatch form is a statement, not a boolean'* ]]; chk cnd.19
# cnd.20 ... as an `||` operand at statement level (cnd.15 is `&&`); it
#        printed `d`
run_sash 'str x=a
/bin/false || [[ $x == a { echo d } ]]'
[[ $rc != 0 && -z $out \
   && $err == *':2:15: error [SB4028] the `[[ ]]` dispatch form is a statement, not a boolean'* ]]; chk cnd.20
# cnd.21 ... and inside a `while` condition (cnd.10 is an `if`); it printed
#        `d` and `y`. The SB4072 that follows it is a known parse-error
#        cascade
run_sash 'str x=a
while /bin/false || [[ $x == a { echo d } ]] { echo y; break }'
[[ $rc != 0 && -z $out \
   && $err == *':2:21: error [SB4028] the `[[ ]]` dispatch form is a statement, not a boolean'* ]]; chk cnd.21
# cnd.22 a group condition is reported at its `{`, so a brace `elif`'s is
#        on the elif's line; it was reported at the `if` (1:1). The SB4072
#        that follows it is a known parse-error cascade
run_sash 'if /bin/true {
  echo a
} elif {
  echo b
}'
[[ $rc != 0 && -z $out \
   && $err == *':3:8: error [SB4027] a `{ }` group cannot be a condition'* ]]; chk cnd.22
# cnd.23 ... and an `if`'s, which was reported at the `if` (2:1)
run_sash 'echo x
if { /bin/true; }; then echo y; fi'
[[ $rc != 0 && -z $out \
   && $err == *':2:4: error [SB4027] a `{ }` group cannot be a condition'* ]]; chk cnd.23
# cnd.24 a header with no condition before its `{` is reported at that `{`;
#        it was reported at the `if` (2:1)
run_sash 'echo x
if {
  echo b
}'
[[ $rc != 0 && -z $out \
   && $err == *':2:4: error [SB4027] a `{ }` group cannot be a condition'* ]]; chk cnd.24

# --- SB4045: value-intrinsic wrong arity (was: fall-through to a bare command
# and a runtime "bug: bare command passed to sash_exec"). Front-end — all modes.
# 55.42 sub needs 3 args
run_sash 's=x; echo $(sub a)'
[[ $rc != 0 && -z $out && $err == *SB4045* ]]; chk 55.42
# 55.43 toupper needs 1 arg (0 given)
run_sash 'echo $(toupper)'
[[ $rc != 0 && -z $out && $err == *SB4045* ]]; chk 55.43
# 55.44 len is now strict too (was lenient — silently ignored extra args)
run_sash 'a=x; echo $(len a b)'
[[ $rc != 0 && -z $out && $err == *SB4045* ]]; chk 55.44
# 55.45 a correct-arity call still compiles + runs
run_sash 's=hello; echo $(strlen $s)'
[[ $rc = 0 && $out = 5 && -z $err ]]; chk 55.45

# ── via.*: every value intrinsic has an arity, and none is a statement ──
# The SB4045 table above covered only len/sub/toupper/…; the *other* value
# intrinsics (getenv, status, getpid, argc, dtoi, …) had no arity entry and no
# context check at all. Extra arguments were silently discarded, and a bare
# statement fell through to `sash_exec`, so an ACCEPTED program printed
# `sash: bug: bare command passed to sash_exec` at runtime. Front-end — all modes.

# via.1-5 wrong arity in `$( )` is SB4045, not a silent ignore
run_sash 'x=$(getenv); echo $x'
[[ $rc != 0 && -z $out && $err == *SB4045* ]]; chk via.1
run_sash 'x=$(getenv HOME fallback EXTRA); echo $x'
[[ $rc != 0 && -z $out && $err == *SB4045* ]]; chk lookup.57
run_sash 'x=$(getpid 7); echo $x'
[[ $rc != 0 && -z $out && $err == *SB4045* ]]; chk via.3
run_sash 'x=$(argc 7); echo $x'
[[ $rc != 0 && -z $out && $err == *SB4045* ]]; chk via.4
# match takes 2 (string, regex) — one arg is as wrong as three
run_sash 'x=$(match 2); echo $x'
[[ $rc != 0 && -z $out && $err == *SB4045* ]]; chk via.5

# via.6-9 a value intrinsic in STATEMENT position is SB5073, never an ICE
run_sash 'getenv HOME'
[[ $rc != 0 && -z $out && $err == *SB5073* && $err != *"sash: bug"* ]]; chk via.6
run_sash 'status'
[[ $rc != 0 && -z $out && $err == *SB5073* && $err != *"sash: bug"* ]]; chk via.7
run_sash 'getpid'
[[ $rc != 0 && -z $out && $err == *SB5073* && $err != *"sash: bug"* ]]; chk via.8
run_sash 'epochseconds'
[[ $rc != 0 && -z $out && $err == *SB5073* && $err != *"sash: bug"* ]]; chk via.9

# via.10-12 the legitimate forms are untouched
run_sash 'x=$(- getenv HOME)
attest x [[ -n $x ]]
echo ok'
[[ $rc = 0 && $out = "ok" && -z $err ]]; chk via.10
run_sash 'p=$(getpid); if (( p > 0 )); then echo ok; fi'
[[ $rc = 0 && $out = "ok" && -z $err ]]; chk via.11
# via.12 `argv` is NOT value-only — DD#60's out-param statement form stays legal
run_sash 'array a
argv a
n=$(len a)
echo "n=$n"'
[[ $rc = 0 && $out == n=* && -z $err ]]; chk via.12

# via.13-18 a value intrinsic in statement position is SB5073 **regardless of
# what is installed on the build host**. Before 2026-09-13 these names were in
# neither BUILTINS nor VALUE_ONLY_INTRINSICS, so statement position fell
# through to PATH resolution: join/basename/dirname have coreutils twins and
# were silently exec'd (a real external program, with the real taint
# consequences), while len/toupper/random "passed" only because no binary of
# that name happened to exist. The safe set was host-dependent.
#
# via.13-15 are the three names with a real PATH twin on this host.
run_sash 'basename /a/b'
[[ $rc != 0 && -z $out && $err == *SB5073* && $err != *"sash: bug"* ]]; chk via.13
run_sash 'dirname /a/b'
[[ $rc != 0 && -z $out && $err == *SB5073* && $err != *"sash: bug"* ]]; chk via.14
run_sash 'join a ","'
[[ $rc != 0 && -z $out && $err == *SB5073* && $err != *"sash: bug"* ]]; chk via.15
# via.16-18 are names with no twin — the control. They must reject for the same
# reason (being value-only), not because PATH lookup happened to miss.
run_sash 'random'
[[ $rc != 0 && -z $out && $err == *SB5073* && $err != *"sash: bug"* ]]; chk via.16
run_sash 'len m'
[[ $rc != 0 && -z $out && $err == *SB5073* && $err != *"sash: bug"* ]]; chk via.17
run_sash 'toupper x'
[[ $rc != 0 && -z $out && $err == *SB5073* && $err != *"sash: bug"* ]]; chk via.18

# via.19-20 the value-producing forms are untouched
run_sash 'str b=$(basename /a/b)
echo $b'
[[ $rc = 0 && $out = b && -z $err ]]; chk via.19
run_sash 'str d=$(dirname /a/b)
echo $d'
[[ $rc = 0 && $out = /a && -z $err ]]; chk via.20

# ── via.21-26: `match` is the one value intrinsic that is ALSO a statement ──
# The table above says "none is a statement". `match` is the exception:
# `$(- match S P)` captures text and discards the boolean; `match S P ARR` fills ARR and
# yields a status. They are one token apart and their results are INVERTED —
# migratea.96 (formerly via.23) gives `[b][]`, via.26 gives `[][b]`.
#
# SB4045's generic "exact arity" sentence denied the second form existed, and
# the repair a reader infers from it — consume the status with `|| :` — is
# precisely the spelling that captures nothing (via.26). `match` is the only
# name needing this: every other name in both tables (`sub`, `gsub`, `len`,
# `strlen`, `keys`) requires capture and draws SB5073 as a statement.
# Front-end — all modes.

# via.21 the bare 3-arg form stays rejected, but names the statement form
run_sash 'array m=()
s=abc
r=$(match "$s" b m)
echo "$r"
echo "${m[0]}"'
[[ $rc != 0 && -z $out && $err == *SB4045* && $err == *"statement form"* ]]; chk via.21
# via.22 ...and drops the sentence that denied that form exists, warning about
# the empty capture instead of inviting it
[[ $err != *"exact arity"* && $err == *"capture the empty string"* ]]; chk via.22

# Drop ARR, capture text and discard its boolean (formerly via.23).
run_sash 'array m=()
s=abc
r=$(- match "$s" b)
echo "[$r][${m[0]}]"'
[[ $rc = 0 && $out = "[b][]" && -z $err ]]; chk migratea.96

# via.24 the second: use the statement form outside `$( )`
run_sash 'array m=()
s=abc
if match "$s" b m; then echo "hit=${m[0]}"; fi'
[[ $rc = 0 && $out = "hit=b" && -z $err ]]; chk via.24

# via.25 any OTHER wrong arity for `match` keeps the generic sentence
run_sash 'r=$(match a b c d)
echo "$r"'
[[ $rc != 0 && -z $out && $err == *SB4045* && $err == *"exact arity"* ]]; chk via.25

# via.26 the `|| :` spelling the old text invited: it compiled, and captured
# the empty string while filling ARR — migratea.96 inverted. This was the
# footgun the new wording steers away from, pinned until it became an error.
# DD#139 made it one: a capture holds one producer, not a `||` list.
run_sash 'array m=()
s=abc
r=$(match "$s" b m || :)
echo "[$r][${m[0]}]"'
[[ $rc != 0 && -z $out \
   && $err == *':3:5: error [SB5113] a capture holds one producer, not a `||` list'* ]]; chk via.26

# ── via.27-30: SB5073 must not contradict SB5025 ──────────────────────────
# `keys` is the ONLY collection-valued name in VALUE_ONLY_INTRINSICS (`argv` is
# deliberately absent — it has the DD#60 out-param statement form, via.12). It
# inherited the generic value-intrinsic wording, which advises capturing to a
# scalar: "Capture it first (`x=$(keys m)`) and use `$x` here". That form is
# itself rejected, by SB5025, whose message says in as many words that
# `$(keys m)` "cannot be joined into a scalar". An author following SB5073
# landed on a rule that contradicted it.
#
# `$(keys m)` has exactly one legal position: the sole source of a for-in loop.
# Both SB5073 wordings must name that form. Front-end — all modes.
MAPH='map m
m[a]=1
m[b]=2
echo ${m[a]} ${m[b]}'

# via.27 statement position names the for-in form, not a scalar capture
run_sash "$MAPH
keys m"
[[ $rc != 0 && -z $out && $err == *SB5073* ]]; chk via.27
# via.28 ...and does not advise the spelling SB5025 forbids
[[ $err == *'for k in $(keys m)'* && $err != *'x=$(keys'* ]]; chk via.28

# via.29 one statement among several is a statement list (DD#139), refused
# before SB5073 could advise anything
run_sash "$MAPH
for k in \$(keys m; /bin/echo e) { echo \"\$k\" }"
[[ $rc != 0 && $err == *':5:10: error [SB5113] a capture holds one producer, not a statement list'* && $err != *SB5073* ]]; chk via.29

# via.30 the operand is named, so the suggestion is copy-pasteable
run_sash 'map tbl
tbl[a]=1
echo ${tbl[a]}
keys tbl'
[[ $rc != 0 && -z $out && $err == *'for k in $(keys tbl)'* ]]; chk via.30



# ── `join`'s separator is an ordinary string value (DD#106, amended) ──
# The separator was once a compile-time literal: its SSA operand was a String,
# so a non-literal separator had nothing to lower to, and the transform
# rendered the argument's *source text* — `$(join a "$sep")` joined with the
# four characters `"$sep"`. DD#106 first refused every expansion there; the
# separator is now a lowered value, exactly as `toupper`'s operand is, so the
# string-operand rules (taint, SB4030, SB5070) apply to it unchanged. An
# absent separator is a space; an explicitly empty one concatenates.

# jsep.1-3 a variable, quoted or not, and a clean capture
run_sash 'array a=(x y)
sep=-
echo $(join a $sep)'
[[ $rc = 0 && $out = "x-y" && -z $err ]]; chk jsep.1
run_sash 'array a=(x y)
sep=-
echo $(join a "$sep")'
[[ $rc = 0 && $out = "x-y" && -z $err ]]; chk jsep.2
run_sash 'array a=(x y)
echo $(join a "$(echo -)")'
[[ $rc = 0 && $out = "x-y" && -z $err ]]; chk jsep.3

# jsep.4-7 every literal spelling still works, including the empty separator
run_sash 'array a=(x y)
echo $(join a -)'
[[ $rc = 0 && $out = "x-y" && -z $err ]]; chk jsep.4
run_sash 'array a=(x y)
echo $(join a ", ")'
[[ $rc = 0 && $out = "x, y" && -z $err ]]; chk jsep.5
run_sash 'array a=(x y)
echo $(join a "")'
[[ $rc = 0 && $out = "xy" && -z $err ]]; chk jsep.6
run_sash 'array a=(x y)
echo $(join a)'
[[ $rc = 0 && $out = "x y" && -z $err ]]; chk jsep.7

# jsep.8 a concatenation is one string value
run_sash 'array a=(x y)
str sep=-
echo $(join a "${sep}tail")'
[[ $rc = 0 && $out = "x-taily" && -z $err ]]; chk jsep.8

# jsep.9 a function's output
run_sash 'array a=(x y)
fn f { write "+"; }
echo $(join a "$(f)")'
[[ $rc = 0 && $out = "x+y" && -z $err ]]; chk jsep.9

# jsep.10 an empty VALUE concatenates exactly as `""` does; only an absent
# separator is a space. One sentinel for both was DD#106's sibling bug.
run_sash 'array a=(x y)
str e=""
echo "[$(join a "$e")][$(join a "")][$(join a)]"'
[[ $rc = 0 && $out = "[xy][xy][x y]" && -z $err ]]; chk jsep.10

# jsep.11 a tainted separator is refused like any tainted operand, and only
# by the taint rule
run_sash 'array a=(x y)
t=$(- getenv JSEP)
echo $(join a "$t")'
[[ $rc != 0 && -z $out && $err == *'[SB5020] tainted variable $t used without attest'* \
   && $(grep -cE 'SB[0-9]{4}' <<< "$err") = 1 ]]; chk jsep.11

# jsep.12 ... and once attested, a separator chosen at run time is used
run_sash_under 'array a=(x y)
t=$(- getenv JSEP)
attest t [[ $t =~ ^[\-,]$ ]]
echo $(join a "$t")' env JSEP=,
[[ $rc = 0 && $out = "x,y" && -z $err && -z $rerr ]]; chk jsep.12

# jsep.13 a splat is one argument per element, not a separator (SB5070)
run_sash 'array a=(x y)
array b=(p q)
echo $(join a @b)'
[[ $rc != 0 && -z $out && $err == *SB5070* \
   && $err == *'write `$(join … "$(join b SEP)")`'* ]]; chk jsep.13

# jsep.14 an int is not implicitly text (SB4030)
run_sash 'array a=(x y)
int n=3
echo $(join a $n)'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'`join` is a string operation but `n` is an int variable'* \
   && $err == *'$(join a "${…}")'* ]]; chk jsep.14

# jsep.15-16 the collection is a name, read when `join` runs — after its
# separator, as a subscript reads its collection after its key
# (`${m[$(f)]}`) — so writes made by the separator's function are seen: a
# whole-array replacement and an element write alike
run_sash 'array a=(x y)
fn f { a=(y z); write "+"; }
echo $(join a "$(f)")'
[[ $rc = 0 && $out = "y+z" && -z $err ]]; chk jsep.15
run_sash 'array a=(p q)
fn f { a[0]=z; write "+"; }
echo $(join a "$(f)")'
[[ $rc = 0 && $out = "z+q" && -z $err ]]; chk jsep.16

# ── a string intrinsic on an int operand is a type error (SB4030) ──
# `$(toupper $n)` on an `int n=42` used to yield "42" — the implicit coercion
# the type system exists to prevent — and `$(strlen $n)` answered a question
# about a decimal rendering the source never asked for. `join`/`len` already
# rejected a mistyped operand; these did not. The test is the operand's TYPE,
# not its spelling. Front-end — all modes.

run_sash 'int n=42
echo $(toupper $n)'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk sint.1
run_sash 'int n=42
echo $(tolower $n)'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk sint.2
run_sash 'int n=42
echo $(strlen $n)'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk sint.3
run_sash 'int n=42
echo $(basename $n)'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk sint.4
run_sash 'int n=42
echo $(dirname $n)'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk sint.5

# sint.6-9 every string slot is checked, not just the subject
run_sash 'int n=42
echo $(match $n "4")'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk sint.6
run_sash 's=abc
int n=4
echo $(match $s $n)'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk sint.7
run_sash 'int n=42
echo $(sub $n "4" "9")'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk sint.8
run_sash 's=abc
int n=9
echo $(gsub $s "b" $n)'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk sint.9

# sint.10-12 int-ness is a type, not a spelling: arithmetic, an int-returning
# intrinsic and an `int array` element are all caught
run_sash 'echo $(strlen $(( 1 + 41 )))'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk sint.10
run_sash 'echo $(toupper $(getpid))'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk sint.11
run_sash 'int array a=(1 2 3)
echo $(strlen ${a[0]})'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk sint.12

# sint.13-16 strings are untouched, and double-quoting stays the sanctioned
# conversion (a bare numeric literal is a string in bash, and stays one here)
run_sash 'echo $(toupper abc)'
[[ $rc = 0 && $out = "ABC" && -z $err ]]; chk sint.13
run_sash 'echo $(strlen 42)'
[[ $rc = 0 && $out = "2" && -z $err ]]; chk sint.14
run_sash 'int n=42
echo $(strlen "$n")'
[[ $rc = 0 && $out = "2" && -z $err ]]; chk sint.15
run_sash 'array a=(abc d)
echo $(toupper ${a[0]})'
[[ $rc = 0 && $out = "ABC" && -z $err ]]; chk sint.16

# ── DD#95: mixing `&&` and `||` in one list is ambiguous ──
# The two contexts grouped the same text differently — inside `[[ ]]` `&&` binds
# tighter (as in C/Go/Rust/Python), outside they are equal-precedence and
# left-associative (as in POSIX shell). Rather than pick a winner, sash rejects
# the mixture, so no text means two things depending on where it sits. Pure
# chains are unaffected (they group the same either way). Ada does the same;
# C's own -Wall warns on the identical shape.
# 95.1 inside `[[ ]]`: mixed is rejected, and the advice is parentheses
run_sash 'a=x; b=; c=
if [[ -n $a || -n $b && -n $c ]]; then echo T; else echo F; fi'
[[ $rc != 0 && -z $out && $err == *SB4053* && $err == *parenthes* ]]; chk 95.1
# 95.2 …explicit grouping resolves it, both ways
run_sash 'a=x; b=; c=
if [[ ( -n $a || -n $b ) && -n $c ]]; then echo T; else echo F; fi'
[[ $rc = 0 && $out = "F" && -z $err ]]; chk 95.2
run_sash 'a=x; b=; c=
if [[ -n $a || ( -n $b && -n $c ) ]]; then echo T; else echo F; fi'
[[ $rc = 0 && $out = "T" && -z $err ]]; chk 95.3
# 95.4 outside `[[ ]]`: mixed is rejected, and the advice is `if` / dispatch
run_sash 'a=x; b=; c=
[[ -n $a ]] || [[ -n $b ]] && [[ -n $c ]]'
[[ $rc != 0 && -z $out && $err == *SB4053* && $err == *if* ]]; chk 95.4
# 95.5 …including in an `if` condition, which is still outside the brackets
run_sash 'a=x; b=; c=
if [[ -n $a ]] || [[ -n $b ]] && [[ -n $c ]]; then echo T; fi'
[[ $rc != 0 && -z $out && $err == *SB4053* ]]; chk 95.5
# 95.6 the classic ternary idiom is the motivating case
run_sash 'x=b
[[ $x =~ ^b$ ]] && echo Y || echo N'
[[ $rc != 0 && -z $out && $err == *SB4053* ]]; chk 95.6
# 95.7 …and both replacements work
run_sash 'x=b
if [[ $x =~ ^b$ ]] { echo Y } else { echo N }'
[[ $rc = 0 && $out = "Y" && -z $err ]]; chk 95.7
run_sash 'x=q
[[ $x =~ ^b$ { echo Y; } || { echo N; } ]]'
[[ $rc = 0 && $out = "N" && -z $err ]]; chk 95.8
# 95.9 PURE chains stay legal in both contexts — they group the same either way
run_sash 'a=x; b=x
if [[ -n $a && -n $b ]]; then echo T; fi
[[ -n $a ]] && [[ -n $b ]] && echo chain'
[[ $rc = 0 && $out = "T
chain" && -z $err ]]; chk 95.9
run_sash 'a=; b=
[[ -n $a ]] || [[ -n $b ]] || echo none'
[[ $rc = 0 && $out = "none" && -z $err ]]; chk 95.10
# 95.11 the error-handling idiom is untouched
run_sash 'true || echo unreached
false || echo handled'
[[ $rc = 0 && $out = "handled" && -z $err ]]; chk 95.11
# 95.12 `!` is unaffected — it is unary and binds tightest in both contexts
run_sash 'a=; b=x
if [[ ! -n $a && -n $b ]]; then echo T; else echo F; fi'
[[ $rc = 0 && $out = "T" && -z $err ]]; chk 95.12


# ── `$?` is sugar for `$(status)`, so they must agree EVERYWHERE ──────────
# `$(status)` -> `$?` is a parse-time rewrite that lived only on the unquoted
# `$( )` path. Inside a double-quoted string the substitution survived as a
# `Command { name: "status" }`, which no backend recognises as a builtin, so
# it was dispatched as an external — and the runtime's complaint was
# substituted INTO THE OUTPUT while the program exited 0. A silent wrong
# answer, and every compile-time check passed because `status` IS a builtin.

# 55.51 `$(status)` inside "…" reports the status
run_sash '/bin/false || { echo "s=$(status)"; }'
[[ $rc = 0 && $out = "s=1" && -z $rerr ]]; chk 55.51

# 55.52 …and agrees with the `$?` spelling, which always worked
run_sash '/bin/false || { echo "s=$?"; }'
[[ $rc = 0 && $out = "s=1" && -z $rerr ]]; chk 55.52

# 55.53 the unquoted spelling is unaffected
run_sash '/bin/false || { echo $(status); }'
[[ $rc = 0 && $out = "1" && -z $rerr ]]; chk 55.53

# 55.54 concatenated with other text in the same quoted word
run_sash '/bin/false || { echo "[$(status)][$(status)]"; }'
[[ $rc = 0 && $out = "[1][1]" && -z $rerr ]]; chk 55.54

# 55.55 `$(getcpid)` (sugar for `$!`) had the identical bug
run_sash '/bin/sleep 0 &
p="$(getcpid)"
[[ -n $p ]] || :
echo ok'
[[ $rc = 0 && $out = "ok" && -z $rerr ]]; chk 55.55

# 55.56 no spelling reaches sash_exec as a bare command name — the shape of
# the failure, pinned directly so a regression cannot be silent again
run_sash '/bin/false || { echo "s=$(status)"; }'
[[ $out = "s=1" && $out != *"bare command"* && $out != *"sash: bug"* ]]; chk 55.56

# ── a signal death is 128+signum, not a bare 128 (2026-09-12) ──
# `sash_wait` returned `128` for ANY signal, dropping the number, so every
# signal death reported the same status. DD#55 defines the pipeline aggregate
# as the worst exit status (pipefail), and bash's pipefail gives 128+signum;
# `emit_signal_exit_check` already used that convention for the program's own
# signal deaths, so the runtime was the odd one out. Found while tracking a
# 2.5% flake in commands.sh 14.33.
#
# `- cmd` would discard the status (DD#70), and `$(status)` is unavailable
# after it (SB5012), so these pin the program's own exit code -- the
# observable that actually diverged from bash. The diagnostic TEXT is asserted
# in native only, per the convention at 55.1/55.8/55.10: the c backend exits
# with the right status but emits no abort diagnostic.

# 55.57 SIGTERM -> 143, matching bash
run_sash '/usr/bin/timeout --preserve-status -s TERM 0.1 /bin/sleep 5'
[[ $rc = 143 ]] \
  && [[ $rerr == *"(exit 143)"* ]]; chk 55.57

# 55.58 SIGPIPE -> 141. DD#55 makes the abort itself deliberate ("SIGPIPE is
# the programmer's responsibility"); this pins the STATUS it aborts with.
run_sash '/usr/bin/timeout --preserve-status -s PIPE 0.1 /bin/sleep 5'
[[ $rc = 141 ]] \
  && [[ $rerr == *"(exit 141)"* ]]; chk 55.58

# 55.59 a normal exit code is unaffected by the 128+signum path
run_sash '/bin/sh -c "exit 42"'
[[ $rc = 42 ]] \
  && [[ $rerr == *"(exit 42)"* ]]; chk 55.59

# --- DD#55 + DD#99: the read family runs the same open(2) guard ---
# `read ARR < f` / `readline v < f` carry their own redirects (SsaInst::
# ReadArray/ReadLine), so a failed open aborts instead of silently yielding
# an empty array / empty line — a mistyped path used to be indistinguishable
# from an empty file. Context governs the abort exactly as for `echo > f`
# (55.24-55.26, 55.50).
# 55.60 bare `read ARR < nosuch` aborts — no empty array, + diagnostic
run_sash 'read a < /nonexistent_dir_55/f
echo "n=$(len a)"'
[[ $rc != 0 && -z $out && -z $err \
   && $rerr == *"/nonexistent_dir_55/f: No such file or directory"* ]]; chk 55.60

# 55.61 bare `readline v < nosuch` aborts — no empty line, + diagnostic
run_sash 'readline v < /nonexistent_dir_55/f
attest v [[ -n $v ]]
echo "v=$v"'
[[ $rc != 0 && -z $out && -z $err \
   && $rerr == *"/nonexistent_dir_55/f: No such file or directory"* ]]; chk 55.61

# 55.62 `- read ARR < nosuch` continues (DD#130, mirrors 55.26); the read
# never runs, so the array keeps its old element
run_sash 'array a=(old)
- read a < /nonexistent_dir_55/f
echo "n=$(len a)"'
[[ $rc = 0 && $out = "n=1" && -z $err && -z $rerr ]]; chk 55.62

# 55.63/55.64 are NOT fail-first gates — they passed before the guard
# existed too, because the unguarded read fell through to the harness's
# `</dev/null` stdin and returned empty. They pin the other half of the
# fix: now that the guard DOES fire, `in_condition` must catch it rather
# than abort (getting that wrong turns these red).
# 55.63 the failure is caught in an if-condition → else branch, no diag
run_sash 'if read a < /nonexistent_dir_55/f { echo yes } else { echo no }
echo "n=$(len a)"'
[[ $rc = 0 && $out = "no
n=0" && -z $err && -z $rerr ]]; chk 55.63

# 55.64 ... and with `||` too (symmetry with if, mirrors 55.50)
run_sash 'read a < /nonexistent_dir_55/f || echo caught
echo "n=$(len a)"'
[[ $rc = 0 && $out = "caught
n=0" && -z $err && -z $rerr ]]; chk 55.64

# 55.65/55.66 the guard does not disturb a redirect that opens fine.
  # DD#99 `read ARR` splits the whole stream on NUL, so two NUL-terminated
  # fields are two elements.
  printf 'alpha\0beta\0' > sash_spec_55_65.txt
  run_sash 'read a < sash_spec_55_65.txt
echo "n=$(len a)"'
  [[ $rc = 0 && $out = "n=2" && -z $err ]]; chk 55.65

  # 55.66 likewise for the scalar read (newline-delimited, so its own file)
  printf 'alpha beta\n' > sash_spec_55_66.txt
  run_sash 'readline v < sash_spec_55_66.txt
attest v [[ -n $v ]]
echo "v=$v"'
  [[ $rc = 0 && $out = "v=alpha beta" && -z $err ]]; chk 55.66

# --- DD#55 condition position: `while`/`until` and the operand of `!` ---
# DD#55 tabulates `cmd || action` / `if cmd` / `while cmd` together as
# explicit handling, and defines condition position as "if / while / until
# test, operand of `!`". A failed redirect open there is CAUGHT, silently
# (caught failures print no diagnostic — see abort-diagnostics-remaining).
# Both backends previously got two of these wrong: native treated only
# Branch-terminated blocks as conditions, so `while` aborted; and both took
# the DD#70 `__negate_test_result` sigil for the condition, so `!` aborted.
  # 55.67 failed open in a `while` condition ends the loop, body never runs
  run_sash 'int n = 0
while echo hi > /nonexistent_dir_55/f { n = $(( n + 1 )); if (( n > 2 )) { break } }
echo "done n=$n"'
  [[ $rc = 0 && $out = "done n=0" && -z $err && -z $rerr ]]; chk 55.67

  # 55.68 same for a read in a `while` condition (carries its own redirect).
  # `while read` is rejected outright (SB5069 — it consumes the whole stream),
  # so the loop form of the read family is `while readline`.
  run_sash 'int n = 0
while readline v < /nonexistent_dir_55/f { attest v [[ -n $v ]]; n = $(( n + 1 )); echo "got $v" }
echo "done n=$n"'
  [[ $rc = 0 && $out = "done n=0" && -z $err && -z $rerr ]]; chk 55.68

  # 55.69 `until` is condition position too, and terminates in a Loop just as
  # `while` does — the failed open is caught, so the condition is false and
  # the body DOES run (once, then break)
  run_sash 'int n = 0
until echo hi > /nonexistent_dir_55/f { n = $(( n + 1 )); break }
echo "done n=$n"'
  [[ $rc = 0 && $out = "done n=1" && -z $err && -z $rerr ]]; chk 55.69

  # 55.70 operand of `!`: the open fails, `!` negates the false condition,
  # so the then-branch runs. The sigil sits AFTER the command it negates
  # (DD#70), so a naive "last instruction" rule marks the wrong one.
  run_sash 'if ! echo hi > /nonexistent_dir_55/f { echo caught }
echo done'
  [[ $rc = 0 && $out = "caught
done" && -z $err && -z $rerr ]]; chk 55.70

  # 55.71 ... and with a read as the negated operand
  run_sash 'if ! read a < /nonexistent_dir_55/f { echo caught }
echo "n=$(len a)"'
  [[ $rc = 0 && $out = "caught
n=0" && -z $err && -z $rerr ]]; chk 55.71

  # 55.72 REGRESSION GUARD: widening condition position must not swallow an
  # uncaught failure. A bare redirect still aborts with its diagnostic.
  run_sash 'echo hi > /nonexistent_dir_55/f
echo done'
  [[ $rc != 0 && -z $out && -z $err \
 && $rerr == *"/nonexistent_dir_55/f: No such file or directory"* ]]; chk 55.72

  # 55.73-55.75 DD#55 suppression written with no space after the `-`.
  # The lexer emits `Tok::Dash` only when the byte after `-` is a terminator
  # (space, tab, newline, `;`, `|`, `&`, `)`, `}`, `#`). Any other word-break
  # byte sends it to `scan_word`, which yields `Tok::Word("-")` instead --
  # a separate arm in `parse_statement` that read 0 hits against 13,485 in
  # branch coverage (journal 312). It is reachable, just never written.

  # 55.73 bare `[[ … ]]` is SB4018 -- its result is unused
  run_sash '[[ -f /nonexistent_dir_55/f ]]
echo done'
  [[ $rc != 0 && -z $out && $err == *SB4018* ]]; chk 55.73

  # 55.74 ... and `-[[ … ]]`, no space, suppresses it: this only parses if
  # the `Tok::Word("-")` arm routes to `parse_suppressed`
  run_sash '-[[ -f /nonexistent_dir_55/f ]]
echo done'
  [[ $rc = 0 && $out = "done" && -z $err && -z $rerr ]]; chk 55.74

  # 55.75 the same arm on a true test -- suppression does not invert
  run_sash '-[[ -f /etc/passwd ]]
echo done'
  [[ $rc = 0 && $out = "done" && -z $err && -z $rerr ]]; chk 55.75

# --- 55.76-55.87: a body is not in condition position ---------------------
# DD#55's set -e comparison lists "functions called from `if` lose errexit
# for their entire body" among bash's blind spots and says sash has none of
# them; validate's own rule is that the condition context does not cross a
# function-body boundary. The transform disagreed: `in_condition` stayed
# raised while an inlined body was lowered, so every command in the body was
# lowered unchecked and its failure was silently swallowed (`after`, then
# `yes`). The same leak reached `-> int` bodies in an arithmetic condition,
# a captured function, and an anonymous `$( … )` body in a condition
# command's arguments. Each of these printed the swallowed output before the
# fix, in both backends. Journal 542.
  # 55.76 a function called as an `if` condition: its body is checked
  run_sash 'fn h { /bin/false | /bin/cat; echo after; return 0 }
if h { echo yes }
echo done'
  [[ $rc = 1 && -z $out && -z $err \
 && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk 55.76

  # 55.77 ... as the operand of `!`
  run_sash 'fn h { /bin/false | /bin/cat; echo after; return 0 }
! h || echo neg
echo done'
  [[ $rc = 1 && -z $out && -z $err \
 && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk 55.77

  # 55.78 ... where the failure is the tail of a list inside the body
  run_sash 'fn h { : && /bin/false; echo after; return 0 }
if h { echo yes }
echo done'
  [[ $rc = 1 && -z $out && -z $err \
 && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk 55.78

  # 55.79 ... as the left operand of `||`
  run_sash 'fn h { /bin/false | /bin/cat; echo after; return 0 }
h || echo caught
echo done'
  [[ $rc = 1 && -z $out && -z $err \
 && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk 55.79

  # 55.80 ... as a `while` condition
  run_sash 'fn h { /bin/false | /bin/cat; echo after; return 0 }
while h { echo body; break }
echo done'
  [[ $rc = 1 && -z $out && -z $err \
 && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk 55.80

  # 55.81 ... as the final stage of a condition pipeline. The stage child
  # aborts with the diagnostic, so the pipeline fails and the condition is
  # false; the parent carries on. (`h` drains its input so `/bin/echo` can
  # never take a SIGPIPE.)
  run_sash 'fn h { /bin/cat >/dev/null; /bin/false | /bin/cat; echo after; return 0 }
if /bin/echo y | h { echo yes }
echo done'
  [[ $rc = 0 && $out = done && -z $err \
 && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk 55.81

  # 55.82 a `-> int` body called from an arithmetic condition
  run_sash 'fn g -> int { /bin/false | /bin/cat; return 2 }
if (( g > 1 )) { echo yes }
echo done'
  [[ $rc = 1 && -z $out && -z $err \
 && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk 55.82

  # 55.83 a capture assignment inside a condition function's body
  SASH_CFLAGS=--no-taint run_sash 'fn h { x=$(/bin/false); echo "after[$x]"; return 0 }
if h { echo yes }
echo done'
  [[ $rc = 1 && -z $out && -z $err \
 && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk 55.83

  # 55.84 an anonymous `$( … )` body in an `if` command's argument: the
  # capture is an argument, not the condition
  SASH_CFLAGS=--no-taint run_sash 'if /bin/echo "[$(/bin/false | /bin/cat)]" >/dev/null { echo yes }
echo done'
  [[ $rc = 1 && -z $out && -z $err \
 && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk 55.84

  # 55.85 ... in a `while` command's argument
  SASH_CFLAGS=--no-taint run_sash 'while /bin/echo "[$(/bin/false | /bin/cat)]" >/dev/null { echo body; break }
echo done'
  [[ $rc = 1 && -z $out && -z $err \
 && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk 55.85

  # 55.86 ... in the argument of a negated condition command
  SASH_CFLAGS=--no-taint run_sash 'if ! /bin/echo "[$(/bin/false | /bin/cat)]" >/dev/null { echo neg }
echo done'
  [[ $rc = 1 && -z $out && -z $err \
 && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk 55.86

  # 55.87 a captured function in a `[[ ]]` condition operand
  SASH_CFLAGS=--no-taint run_sash 'fn h { /bin/false | /bin/cat; echo hi }
if [[ $(h) == hi ]] { echo yes }
echo done'
  [[ $rc = 1 && -z $out && -z $err \
 && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk 55.87

# --- 55.89-55.106: the condition is the LAST status-setting instruction -----
# DD#55 catches the status of the condition operand and nothing else: a
# command before it keeps its abort, and so does a capture inside a test
# operand, which is an argument rather than the condition. The transform's
# uncheck scan and the backends' redirect-guard scan each listed the
# instructions they recognised and passed over the rest, so a `[[ … ]]`, a
# `readline`, a `match`, an `attest … in` or a `return [[ … ]]` in condition
# position was skipped and the scan settled on the command before it. That
# command then failed silently, its redirect failure was "caught", and
# `while [[ $(cmd) … ]]` looped on a failing capture. Every shape from 55.89
# to 55.104 ran on to `done` before the fix, in both backends. Journal 536.
  # 55.89 a command before an `if [[ … ]]`
  run_sash 'x=a
/bin/sh -c "exit 3"
if [[ $x == a ]] { echo yes }
echo done'
  [[ $rc = 3 && -z $out && -z $err \
 && $rerr == *'/bin/sh: command failed (exit 3)'* ]]; chk 55.89

  # 55.90 a failed capture in the `[[ … ]]` operand itself
  SASH_CFLAGS=--no-taint run_sash 'if [[ $(/bin/false) == "" ]] { echo yes }
echo done'
  [[ $rc = 1 && -z $out && -z $err \
 && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk 55.90

  # 55.91 ... in a `while` condition, which looped on the failure
  SASH_CFLAGS=--no-taint run_sash 'while [[ $(/bin/false) == "" ]] { echo body; break }
echo done'
  [[ $rc = 1 && -z $out && -z $err \
 && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk 55.91

  # 55.92 a command before the `[[ … ]]` left operand of `&&`
  run_sash 'x=a
/bin/sh -c "exit 3"
[[ $x == a ]] && echo yes
echo done'
  [[ $rc = 3 && -z $out && -z $err \
 && $rerr == *'/bin/sh: command failed (exit 3)'* ]]; chk 55.92

  # 55.93 ... before `if ! [[ … ]]` (DD#70: the sigil follows its operand)
  run_sash 'x=a
/bin/sh -c "exit 3"
if ! [[ $x == b ]] { echo yes }
echo done'
  [[ $rc = 3 && -z $out && -z $err \
 && $rerr == *'/bin/sh: command failed (exit 3)'* ]]; chk 55.93

  # 55.94 ... before the dispatch form (DD#66)
  run_sash 'x=a
/bin/sh -c "exit 3"
[[ $x == a { echo a } || { echo other } ]]
echo done'
  [[ $rc = 3 && -z $out && -z $err \
 && $rerr == *'/bin/sh: command failed (exit 3)'* ]]; chk 55.94

  # 55.95 ... before `if readline`
  SASH_CFLAGS=--no-taint run_sash '/bin/sh -c "exit 3"
if readline x < /dev/null { echo "got $x" } else { echo eof }
echo done'
  [[ $rc = 3 && -z $out && -z $err \
 && $rerr == *'/bin/sh: command failed (exit 3)'* ]]; chk 55.95

  # 55.96 ... before `if match`
  run_sash 'x=ab
/bin/sh -c "exit 3"
if match $x "a(b)" m { echo "${m[1]}" }
echo done'
  [[ $rc = 3 && -z $out && -z $err \
 && $rerr == *'/bin/sh: command failed (exit 3)'* ]]; chk 55.96

  # 55.97 ... before `if attest … in` (DD#121)
  run_sash 'array a=(x y)
/bin/sh -c "exit 3"
if attest v in a [[ -n $v ]] { echo all } else { echo some }
echo done'
  [[ $rc = 3 && -z $out && -z $err \
 && $rerr == *'/bin/sh: command failed (exit 3)'* ]]; chk 55.97

  # 55.98 ... before `if read`, DD#99's array read
  SASH_CFLAGS=--no-taint run_sash '/bin/sh -c "exit 3"
if read a < /dev/null { echo "got ${a[0]:-none}" } else { echo eof }
echo done'
  [[ $rc = 3 && -z $out && -z $err \
 && $rerr == *'/bin/sh: command failed (exit 3)'* ]]; chk 55.98

  # 55.99 a failed capture whose target the next condition attests: the
  # capture is a statement of its own, not the condition
  run_sash 'y=$(/bin/sh -c "echo b; exit 3")
if attest y [[ -n $y ]] { echo "yes $y" } else { y=z }
echo "done $y"'
  [[ $rc = 3 && -z $out && -z $err \
 && $rerr == *'/bin/sh: command failed (exit 3)'* ]]; chk 55.99

  # 55.100 a command before `return [[ … ]]` in a condition function
  run_sash 'fn p { /bin/sh -c "exit 3"; return [[ $1 == a ]] }
if p a { echo yes } else { echo no }
echo done'
  [[ $rc = 3 && -z $out && -z $err \
 && $rerr == *'/bin/sh: command failed (exit 3)'* ]]; chk 55.100

  # 55.101 a failed capture in the operand of `return [[ … ]]`
  SASH_CFLAGS=--no-taint run_sash 'fn p { return [[ $(/bin/sh -c "echo a; exit 3") == a ]] }
if p { echo yes } else { echo no }
echo done'
  [[ $rc = 3 && -z $out && -z $err \
 && $rerr == *'/bin/sh: command failed (exit 3)'* ]]; chk 55.101

  # 55.102 ... in the `[[ … ]]` right operand of a caught `||`
  SASH_CFLAGS=--no-taint run_sash 'if /bin/false || [[ $(/bin/sh -c "echo a; exit 3") == a ]] { echo yes } else { echo no }
echo done'
  [[ $rc = 3 && -z $out && -z $err \
 && $rerr == *'/bin/sh: command failed (exit 3)'* ]]; chk 55.102

  # 55.103 a redirect failure before an `if [[ … ]]` is not the condition's
  run_sash 'x=a
/bin/echo hi > /nonexistent_dir_55/f
if [[ $x == a ]] { echo yes }
echo done'
  [[ $rc = 1 && -z $out && -z $err \
 && $rerr == *'/nonexistent_dir_55/f: No such file or directory'* ]]; chk 55.103

  # 55.104 pinned the abort of a non-final `if` list member. It is retired
  # (journal 750) with the list itself: a condition is one producer
  # (DD#143), and slot.1-slot.3 pin the refusal

  # 55.105-55.106 aborted before the fix too: the old scan unchecked a
  # pipeline and stopped at a redirect. No shape above reaches those two
  # arms of the shared classifier (ssa::sets_condition_status), so these
  # pin them.
  # 55.105 a command before an `if` whose condition is a pipeline
  run_sash '/bin/sh -c "exit 3"
if /bin/true | /bin/true { echo yes }
echo done'
  [[ $rc = 3 && -z $out && -z $err \
 && $rerr == *'/bin/sh: command failed (exit 3)'* ]]; chk 55.105

  # 55.106 a command before a redirected function call. The inlined call
  # ends the caller's block in a branch on the redirect, so the scan runs
  # there too, and the redirect is that branch's condition
  run_sash 'fn f { echo hi }
/bin/sh -c "exit 3"
f > /dev/null
echo done'
  [[ $rc = 3 && -z $out && -z $err \
 && $rerr == *'/bin/sh: command failed (exit 3)'* ]]; chk 55.106

# --- 55.107-55.144: what `-` can suppress, and what can run under `&` ------
# `-` suppresses a command's failure, so on anything that is not a command it is
# SB4014 (55.107-55.115). A background job runs in a forked child, so a
# control word, an assignment or a builtin that acts on this process would act
# on the child and be lost: SB4024 (DD#55 2026-10-26). A job has no status
# until it is reaped, so it cannot be a condition or a return producer either.
# A statement-level `-` takes its statement up to its `&`, and what follows the
# `&` is a new statement, as without the `-` (55.137-55.144). Every negative
# here compiled except 55.107-55.115, 55.135 and 55.136, which got the wrong
# diagnostic, and 55.139 and 55.140, which reached an ICE. Journal 537.
  # 55.107 `- attest` (was SB4014 "expected expression", at its predicate)
  run_sash 'str s=abc
- attest s [[ -n $s ]]
echo "[$s]"'
  [[ $rc != 0 && -z $out \
     && $err == *':2:1: error [SB4014] `-` cannot suppress an `attest`'* ]]; chk 55.107

  # 55.108 `- str` (was SB5011 "command '-' not found"); the advice points
  #        at `$(- cmd)`
  run_sash '- str y=$(/bin/false)
echo "[$y]"'
  [[ $rc != 0 && -z $out \
     && $err == *':1:1: error [SB4014] `-` suppresses a command, and a declaration is not one'* ]]; chk 55.108

  # 55.109 `- int` (was SB5011)
  run_sash '- int n=1
echo "$n"'
  [[ $rc != 0 && -z $out \
     && $err == *':1:1: error [SB4014] `-` suppresses a command, and a declaration is not one'* ]]; chk 55.109

  # 55.110 `- const` (was SB5011)
  run_sash '- const c=1
echo "$c"'
  [[ $rc != 0 && -z $out \
     && $err == *':1:1: error [SB4014] `-` suppresses a command, and a declaration is not one'* ]]; chk 55.110

  # 55.111 `- array` (was SB4014 "expected expression", at the value)
  run_sash '- array a=(x)
echo "${a[0]}"'
  [[ $rc != 0 && -z $out \
     && $err == *':1:1: error [SB4014] `-` suppresses a command, and a declaration is not one'* ]]; chk 55.111

  # 55.112 `- map` (likewise)
  run_sash '- map m=([k]=v)
echo "${m[k]}"'
  [[ $rc != 0 && -z $out \
     && $err == *':1:1: error [SB4014] `-` suppresses a command, and a declaration is not one'* ]]; chk 55.112

  # 55.113 `- fn` (was SB5011)
  run_sash '- fn f { echo hi }
f'
  [[ $rc != 0 && -z $out \
     && $err == *':1:1: error [SB4014] `-` suppresses a command, and a function definition is not one'* ]]; chk 55.113

  # 55.114 `- function` (was SB5011)
  run_sash '- function f { echo hi }
f'
  [[ $rc != 0 && -z $out \
     && $err == *':1:1: error [SB4014] `-` suppresses a command, and a function definition is not one'* ]]; chk 55.114

  # A handler is a declaration, not a suppressible command.
  run_sash 'echo hi
- EXIT { echo bye }'
  [[ $rc != 0 && -z $out \
     && $err == *':2:1: error [SB4014] `-` suppresses a command, and a terminal handler is not one'* ]]; chk h128.55.115

  # 55.116 `return N &`: the child returned into the caller's code, so
  #        `done` printed twice (batch-531 B11)
  run_sash 'fn g { return 3 & }
g
- wait
echo done'
  [[ $rc != 0 && -z $out \
     && $err == *':1:8: error [SB4024] `return` isn'\''t allowed in a background job'* ]]; chk 55.116

  # 55.117 `break &`: each child broke out of the loop and ran the rest of
  #        the program, so `after` printed three times (B11)
  run_sash 'for x in 1 2 { echo "$x"; break & }
echo after'
  [[ $rc != 0 && -z $out \
     && $err == *':1:27: error [SB4024] `break` isn'\''t allowed in a background job'* ]]; chk 55.117

  # 55.118 `continue &`: each child carried on with the loop, so `2` printed
  #        twice and `after` four times (B11)
  run_sash 'for x in 1 2 { echo "$x"; continue & }
echo after'
  [[ $rc != 0 && -z $out \
     && $err == *':1:27: error [SB4024] `continue` isn'\''t allowed in a background job'* ]]; chk 55.118

  # 55.119 a background job as a condition: it took the branch and then
  #        reported "/bin/false: command failed" (batch-531 B26)
  run_sash 'if /bin/false & { echo y } else { echo n }'
  [[ $rc != 0 && -z $out \
     && $err == *':1:4: error [SB4024] condition: a background job (`… &`) is not a status producer'* ]]; chk 55.119

  # 55.120 ... as a return producer; it printed `y` (batch-531 n4)
  run_sash 'fn f { return /bin/true & }
if f { echo y } else { echo n }'
  [[ $rc != 0 && -z $out \
     && $err == *':1:8: error [SB4024] return: a background job (`… &`) is not a status producer'* ]]; chk 55.120

  # 55.121 an assignment under `&` was lost: it printed `[a]`
  run_sash 'x=a; x=b &
- wait
echo "[$x]"'
  [[ $rc != 0 && -z $out \
     && $err == *':1:6: error [SB4024] a variable assignment isn'\''t allowed in a background job'* ]]; chk 55.121

  # 55.122 ... and an arithmetic one: it printed `0`
  run_sash 'int n=0; (( n = 1 )) &
- wait; echo $n'
  [[ $rc != 0 && -z $out \
     && $err == *':1:10: error [SB4024] a variable assignment isn'\''t allowed in a background job'* ]]; chk 55.122

  # 55.123 ... inside a backgrounded condition: it printed `x0`
  run_sash 'int a=0; if ! (( a++, a > 3 )) & { echo "x$a" }'
  [[ $rc != 0 && -z $out \
     && $err == *':1:15: error [SB4024] a variable assignment isn'\''t allowed in a background job'* ]]; chk 55.123

  # 55.124 `cd &` changed only the child's directory
  run_sash 'cd /tmp &
- wait
echo after'
  [[ $rc != 0 && -z $out \
     && $err == *':1:1: error [SB4024] `cd` isn'\''t allowed in a background job'* ]]; chk 55.124

  # 55.125 `exec >f &` rewired only the child's descriptors
  run_sash 'exec >/dev/null &
- wait
echo after'
  [[ $rc != 0 && -z $out \
     && $err == *':1:1: error [SB4024] `exec` without a command isn'\''t allowed in a background job'* ]]; chk 55.125

  # 55.126 `attest … &` gated only the child's copy of x, yet the parent's
  #        read compiled as attested: C printed the unattested value, native
  #        an empty one
  run_sash 'x=$(/bin/echo hi)
attest x [[ -n $x ]] &
- wait
echo "x=$x"'
  [[ $rc != 0 && -z $out \
     && $err == *':2:1: error [SB4024] `attest` isn'\''t allowed in a background job'* ]]; chk 55.126

  # 55.127 `argv ar &`: the native binary segfaulted, the C one printed a
  #        garbage length
  run_sash 'argv ar &
- wait
echo "n=$(len ar)"'
  [[ $rc != 0 && -z $out \
     && $err == *':1:1: error [SB4024] `argv` isn'\''t allowed in a background job'* ]]; chk 55.127

  # 55.128 is retired (journal 757). It pinned `exec cmd &` as legal, when
  #        `cmd &` ran the command as a second process. The job's child now
  #        execs a lone command itself, so that `exec` is SB4086 (55.218);
  #        55.219 keeps the `exec` forms that still do work in a job

  # 55.129 a `-` operand ended the parse of its list, so the `|| c` after it
  #        escaped SB4053 and the program printed `x` (batch-531 B24, DD#95)
  run_sash '/bin/true && - /bin/false || /bin/echo x
echo after'
  [[ $rc != 0 && -z $out \
     && $err == *':1:1: error [SB4053] `&&` and `||` in one list are ambiguous'* ]]; chk 55.129

  # 55.130 (positive) `a && - b &` stays legal
  run_sash '/bin/true && - /bin/false &
- wait
echo after'
  [[ $rc = 0 && $out = "after" && -z $rerr ]]; chk 55.130

  # 55.131 `a && - b &` backgrounds the whole list, as `a && b &` does. The
  #        `-` took `b &` alone, so the `cd` ran in this process and `pwd`
  #        printed /tmp; now the `cd` is in the job (55.124)
  run_sash 'cd /tmp && - /bin/true &
- wait
/bin/pwd'
  [[ $rc != 0 && -z $out \
     && $err == *':1:1: error [SB4024] `cd` isn'\''t allowed in a background job'* ]]; chk 55.131

  # 55.132 the check looks through `-`: the job changed only its own
  #        directory, and `pwd` printed the old one
  run_sash '/bin/true && - cd /tmp &
- wait
/bin/pwd'
  [[ $rc != 0 && -z $out \
     && $err == *':1:16: error [SB4024] `cd` isn'\''t allowed in a background job'* ]]; chk 55.132

  # 55.133 ... an assignment behind `-`: it printed `[a]`
  run_sash 'x=a
/bin/true && - x=$(/bin/echo b) &
- wait
echo "[${x:!}]"'
  [[ $rc != 0 && -z $out \
     && $err == *':2:16: error [SB4024] a variable assignment isn'\''t allowed in a background job'* ]]; chk 55.133

  # 55.134 ... an arithmetic one: it printed `0`
  run_sash 'int n=0
/bin/false || - (( n = 1 )) &
- wait
echo "$n"'
  [[ $rc != 0 && -z $out \
     && $err == *':2:17: error [SB4024] a variable assignment isn'\''t allowed in a background job'* ]]; chk 55.134

  # 55.135 ... a suppressed final reader (DD#122). It was SB4022, which
  #        called the stage a compound command. Were the check not to look
  #        through `-`, the job would compile and lose `y`
  run_sash '/bin/echo hi | - readline y &
- wait
echo "[${y:!}]"'
  [[ $rc != 0 && -z $out \
     && $err == *':1:18: error [SB4024] `readline` isn'\''t allowed in a background job'* ]]; chk 55.135

  # 55.136 ... `read` (likewise; that job would segfault natively and print
  #        a garbage length in C)
  run_sash '/bin/printf "a\0b\0" | - read ar &
- wait
echo "n=$(len ar)"'
  [[ $rc != 0 && -z $out \
     && $err == *':1:26: error [SB4024] `read` isn'\''t allowed in a background job'* ]]; chk 55.136

  # 55.137 a statement-level `-` takes its statement up to its `&`, and what
  #        follows the `&` is a new statement, as without the `-` (55.143).
  #        The parser folded the statement a second time, which joined
  #        `&& b` to the job: this ran `b`
  run_sash '- /bin/echo a & && /bin/echo b
- wait
echo done'
  [[ $rc != 0 && -z $out \
     && $err == *':1:17: error [SB4014] expected expression'* ]]; chk 55.137

  # 55.138 ... `|| b`: `b` never ran
  run_sash '- /bin/echo a & || /bin/echo b
- wait
echo done'
  [[ $rc != 0 && -z $out \
     && $err == *':1:17: error [SB4014] expected expression'* ]]; chk 55.138

  # 55.139 ... `| b`: the job became a pipeline stage (ICE)
  run_sash '- /bin/echo a & | /bin/cat
- wait
echo done'
  [[ $rc != 0 && -z $out \
     && $err == *':1:17: error [SB4014] expected expression'* ]]; chk 55.139

  # 55.140 ... a redirect after the `&` (ICE)
  run_sash '- /bin/echo a & >/dev/null
- wait
echo done'
  [[ $rc != 0 && -z $out \
     && $err == *':1:17: error [SB4014] expected expression'* ]]; chk 55.140

  # 55.141 ... a second `&`: a job that backgrounded the first job
  run_sash '- /bin/echo a & &
- wait
echo done'
  [[ $rc != 0 && -z $out \
     && $err == *':1:17: error [SB4014] expected expression'* ]]; chk 55.141

  # 55.142 ... in a block body as well: `b` never ran
  run_sash 'if /bin/true { - /bin/echo a & || /bin/echo b }
- wait
echo done'
  [[ $rc != 0 && -z $out \
     && $err == *':1:32: error [SB4014] expected expression'* ]]; chk 55.142

  # 55.143 (control) the same statement without the `-`, unchanged
  run_sash '/bin/echo a & && /bin/echo b
- wait
echo done'
  [[ $rc != 0 && -z $out \
     && $err == *':1:15: error [SB4014] expected expression'* ]]; chk 55.143

  # 55.144 (positive) a statement after the `&` on the same line runs
  run_sash '- /bin/true & echo b
- wait
echo done'
  [[ $rc = 0 && $out = $'b\ndone' && -z $rerr ]]; chk 55.144

# --- 95.13-95.20: SB4056, a list/pipeline operator with no right operand ----
# `parse_trailing_list_op` did `parse_list_operand(...).unwrap_or(true_cmd)`,
# so a missing right-hand side became an implicit `true`: `echo a &&` compiled
# and printed `a`. The pipeline loop had the same hole by a different route --
# with no stage after the `|` the `while` simply fell out and the pipeline was
# returned as its left side alone. bash rejects all three outright. Found by
# branch coverage: `parse_statement`'s at_eof guard had 0 hits against 19915,
# and the only caller that could reach it was the trailing-pipe path.
# Journal 311.

# 95.13 trailing `&&`
run_sash 'echo a &&'
[[ $rc != 0 && -z $out && $err == *SB4056* ]]; chk 95.13

# 95.14 trailing `||`
run_sash 'echo a ||'
[[ $rc != 0 && -z $out && $err == *SB4056* ]]; chk 95.14

# 95.15 trailing `|`
run_sash 'echo a |'
[[ $rc != 0 && -z $out && $err == *SB4056* ]]; chk 95.15

# 95.16 a trailing newline does not supply the operand — `skip_terminators`
#       runs before the operand is parsed, so this is the same error
run_sash 'echo a &&
'
[[ $rc != 0 && -z $out && $err == *SB4056* ]]; chk 95.16

# 95.17 control: a trailing `&` is NOT this error. Background genuinely has no
#       right operand, and `background_list_op` still synthesises the `true`.
#       bash accepts it too.
run_sash 'echo a &'
[[ $rc = 0 && $out = "a" && -z $err ]]; chk 95.17

# 95.18 control: a complete `&&` chain still folds left (DD#95)
run_sash 'true && echo x && echo y'
[[ $rc = 0 && $out = "x
y" && -z $err ]]; chk 95.18

# 95.19 control: a complete `||` still runs its right side
run_sash 'false || echo c'
[[ $rc = 0 && $out = "c" && -z $err ]]; chk 95.19

# 95.20 control: a multi-stage pipeline is unaffected
run_sash 'echo a | cat | cat'
[[ $rc = 0 && $out = "a" && -z $err ]]; chk 95.20

# --- 57u.1-57u.12: SB4057, a construct whose closer never arrives ----------
# Every scan-to-closer helper in the lexer ended with the same idiom:
#
#     if self.pos < self.source.len() { self.pos += 1; }   // skip closing X
#
# The guard *is* the run-off-the-end detection, and it silently did nothing.
# So `/bin/echo "hello` and `echo ${x` compiled clean and ran. Found from the
# branch-coverage asymmetry query via `scan_by_brace_depth`'s length guard
# (journal 313). bash rejects all of these with "unexpected EOF".
run_sash '/bin/echo "hello'
[[ $rc != 0 && -z $out && $err == *SB4057* ]]; chk 57u.1
run_sash "/bin/echo 'hello"
[[ $rc != 0 && -z $out && $err == *SB4057* ]]; chk 57u.2
run_sash 'str ux = "a"
/bin/echo ${ux'
[[ $rc != 0 && -z $out && $err == *SB4057* ]]; chk 57u.3
run_sash 'str ux = "a"
/bin/echo "${ux"'
[[ $rc != 0 && -z $out && $err == *SB4057* ]]; chk 57u.4
run_sash 'str ux = "a"
/bin/echo ${ux:-z'
[[ $rc != 0 && -z $out && $err == *SB4057* ]]; chk 57u.5
run_sash "/bin/echo \$'abc"
[[ $rc != 0 && -z $out && $err == *SB4057* ]]; chk 57u.6
# the diagnostic points at the opener, not at end-of-source
run_sash '/bin/echo "hello'
[[ $err == *:1:11:* ]]; chk 57u.7

# controls: the terminated spelling of each still compiles and runs
run_sash '/bin/echo "hello"'
[[ $rc = 0 && $out = "hello" && -z $err ]]; chk 57u.8
run_sash "/bin/echo 'hello'"
[[ $rc = 0 && $out = "hello" && -z $err ]]; chk 57u.9
run_sash 'str ux = "a"
/bin/echo ${ux}'
[[ $rc = 0 && $out = "a" && -z $err ]]; chk 57u.10
run_sash 'str ux = ""
/bin/echo ${ux:-z}'
[[ $rc = 0 && $out = "z" && -z $err ]]; chk 57u.11
# an empty string is terminated, not unterminated
run_sash '/bin/echo "" | cat'
[[ $rc = 0 && -z $err ]]; chk 57u.12

# --- 57u.13-57u.18: the same bug one layer up, in the parser ---------------
# 57u.1-57u.12 fixed every scan-to-closer helper in the *lexer*.
# `parse_command_substitution` had the identical hole and was missed:
# its loop did `if scanner.at_eof() { break; }` and then returned a
# well-formed `CommandSubstitution`, so an unclosed `$(` was silently
# discarded. `echo $(echo hi` compiled clean and printed `hi`; worse,
# `echo $(status` emitted a *bare* command name and the binary died at
# runtime with "sash: bug: bare command passed to sash_exec". The quoted
# spelling `"$(status` had always been SB4057 — only the unquoted path
# was blind. Found from the branch-coverage asymmetry in
# `parse_status_word`'s argument loop (journal 338).
run_sash 'echo $(echo hi'
[[ $rc != 0 && -z $out && $err == *SB4057* ]]; chk 57u.13
run_sash 'echo $(echo a
echo b'
[[ $rc != 0 && -z $out && $err == *SB4057* ]]; chk 57u.14
# the two that reached the runtime assertion rather than merely misparsing
run_sash 'echo $(status'
[[ $rc != 0 && -z $out && $err == *SB4057* && $err != *"sash: bug"* ]]; chk 57u.15
run_sash 'echo $(getcpid'
[[ $rc != 0 && -z $out && $err == *SB4057* ]]; chk 57u.16
# the diagnostic points at the `$(` opener, not at end-of-source
run_sash 'echo $(echo hi'
[[ $err == *:1:6:* ]]; chk 57u.17
# control: the terminated spelling still compiles and runs
run_sash 'echo $(echo hi)'
[[ $rc = 0 && $out = "hi" && -z $err ]]; chk 57u.18

# ── SB4046: a redirect on something that produces no output ──────────
# DG 2026-09-14: no meaningless redirects. bash creates and truncates the
# file and writes nothing into it; sash used to parse the redirect and then
# discard it in the transform, diverging silently (the file was never made).
# rdr.1 a bare arithmetic test
run_sash '(( 1 + 1 )) > sash_rdr_should_not_exist'
[[ $rc != 0 && $err == *SB4046* && $err == *"arithmetic test"* ]]; chk rdr.1
# rdr.2 suppressed with `-` — the suppression wraps the redirect, so the
# redirect still lands on the arithmetic test
run_sash '- (( 1 + 1 )) > sash_rdr_should_not_exist'
[[ $rc != 0 && $err == *SB4046* ]]; chk rdr.2
# rdr.3 as a return producer inside a function
run_sash 'fn g { return (( 1 + 1 )) > sash_rdr_should_not_exist
}
- g'
[[ $rc != 0 && $err == *SB4046* ]]; chk rdr.3
# rdr.4 as the right operand of `&&` — the redirect binds to the operand
run_sash 'str s = "y"
[[ $s == x ]] && (( 1 + 1 )) > sash_rdr_should_not_exist'
[[ $rc != 0 && $err == *SB4046* ]]; chk rdr.4
# rdr.5 a `[[ … ]]` test as a return producer
run_sash 'fn g { return [[ -f /etc/passwd ]] > sash_rdr_should_not_exist
}
- g'
[[ $rc != 0 && $err == *SB4046* && $err == *"test"* ]]; chk rdr.5
# rdr.6 a bare `[[ … ]]` with a redirect reports the redirect (SB4046), not
# the unused result (SB4018) — the redirect is caught at parse time
run_sash '[[ -f /etc/passwd ]] > sash_rdr_should_not_exist'
[[ $rc != 0 && $err == *SB4046* ]]; chk rdr.6
# rdr.7 without the redirect the same test is still SB4018 — SB4046 did not
# swallow the unused-result rule
run_sash '[[ -f /etc/passwd ]]'
[[ $rc != 0 && $err == *SB4018* ]]; chk rdr.7
# rdr.8 the file is never created, because the program never compiles
[[ ! -e sash_rdr_should_not_exist ]]; chk rdr.8
# rdr.9 control: a redirect on a real command still compiles and writes
run_sash '/bin/echo hi > sash_rdr_ok'
[[ $rc = 0 && -z $err ]]; chk rdr.9
# rdr.10 control: a redirect inside an if body is untouched
run_sash 'if [[ -f /etc/passwd ]] { /bin/echo y > sash_rdr_ok }'
[[ $rc = 0 && -z $err ]]; chk rdr.10
rm -f sash_rdr_ok

# ── SB4046 part 2: the no-output *builtins* ──────────────────────────
# DG 2026-10-11, extending the rule above from statement kinds to command
# names. Every one of these used to compile clean and SILENTLY DISCARD the
# redirect — the file was never opened and the filename never reached the
# binary. The drop had two independent causes, a `_ => {}` in
# `attach_redirects_to_last_inst` and codegen arms that took no `redirects`
# parameter at all, which is why the gate is a closed allow-list at parse
# (`BuiltinCmd::may_take_redirect`) rather than a patch at either site.
#
# The c backend already honoured several of these, so native and c disagreed
# on shapes no spec exercised — the differential oracle could not report a
# divergence nobody asked it about.
#
# rdr.11 `attest` is the one that did not merely drop the redirect: it
# PANICKED the compiler. `parse_attest` builds its command by hand and never
# routes through `parse_simple_command`, so the redirect survived to
# `redirect_reject_noun` — an ICE whose own doc said no source text could
# reach it. All three operators crashed.
run_sash 'str s = "x"
attest s [[ -n $s ]] > sash_rdr_should_not_exist
echo "$s"'
[[ $rc != 0 && -z $out && $err == *SB4046* && $err == *attest* \
   && $err != *ICE* && $err != *panic* ]]; chk rdr.11
run_sash 'str s = "x"
attest s [[ -n $s ]] 2> sash_rdr_should_not_exist
echo "$s"'
[[ $rc != 0 && $err == *SB4046* && $err != *panic* ]]; chk rdr.12
run_sash 'str s = "x"
attest s [[ -n $s ]] < sash_rdr_should_not_exist
echo "$s"'
[[ $rc != 0 && $err == *SB4046* && $err != *panic* ]]; chk rdr.13
# rdr.14 the DD#93 Part B shorthand reaches the same gate
run_sash 'str s = "x"
attest s -n > sash_rdr_should_not_exist
echo "$s"'
[[ $rc != 0 && $err == *SB4046* && $err != *panic* ]]; chk rdr.14
# rdr.15 `cd` — bash creates the file; sash rejects rather than copy the wart
run_sash 'cd /tmp > sash_rdr_should_not_exist
echo done'
[[ $rc != 0 && -z $out && $err == *SB4046* && $err == *cd* ]]; chk rdr.15
# rdr.16 `exit`
run_sash 'exit 0 > sash_rdr_should_not_exist'
[[ $rc != 0 && $err == *SB4046* && $err == *exit* ]]; chk rdr.16
# rdr.17 `close`
run_sash 'close 2 > sash_rdr_should_not_exist'
[[ $rc != 0 && $err == *SB4046* && $err == *close* ]]; chk rdr.17
# rdr.18 `unset`
run_sash 'map m
m[q]=1
echo "$(len m)"
unset m[q] > sash_rdr_should_not_exist'
[[ $rc != 0 && $err == *SB4046* && $err == *unset* ]]; chk rdr.18
# rdr.19 `return` inside a function
run_sash 'fn g { return 0 > sash_rdr_should_not_exist
}
- g'
[[ $rc != 0 && $err == *SB4046* && $err == *return* ]]; chk rdr.19
# rdr.20 `match` where its result IS used, so SB4018 cannot be what fires
run_sash 'str s = "ab"
if match "$s" /a/ > sash_rdr_should_not_exist { echo y }'
[[ $rc != 0 && -z $out && $err == *SB4046* && $err == *match* ]]; chk rdr.20
# rdr.21 a value-only intrinsic
run_sash 'str s = "ab"
strlen "$s" > sash_rdr_should_not_exist'
[[ $rc != 0 && $err == *SB4046* ]]; chk rdr.21
# rdr.22 none of the above ever created its file
[[ ! -e sash_rdr_should_not_exist ]]; chk rdr.22

# ── the allow-list: these must keep working ──────────────────────────
# rdr.23 `:` is DG's deliberate exception. It produces no output like the
# rest, but `: >f` is the universal truncate idiom, so it HONOURS its
# redirect instead of being rejected. It used to drop it silently.
rm -f sash_rdr_trunc
run_sash 'echo before
: > sash_rdr_trunc
echo after'
[[ $rc = 0 && $out = $'before\nafter' && -z $err && -e sash_rdr_trunc ]]; chk rdr.23
# rdr.24 and it truncates an existing file to empty, which is the whole point
printf 'CONTENT\n' > sash_rdr_trunc
run_sash ': > sash_rdr_trunc'
[[ $rc = 0 && -z $err && -e sash_rdr_trunc && ! -s sash_rdr_trunc ]]; chk rdr.24
rm -f sash_rdr_trunc
# rdr.25 `exec CMD >f` was the worst of the set: it produced WRONG OUTPUT
# rather than a missing side effect, printing to the terminal while the file
# was never made. `exec` replaces the process with one that does produce
# output, so it honours the redirect — bash's semantics.
rm -f sash_rdr_exec
run_sash 'exec /bin/echo hi > sash_rdr_exec'
[[ $rc = 0 && -z $out && -z $err && $(cat sash_rdr_exec) = "hi" ]]; chk rdr.25
rm -f sash_rdr_exec
# rdr.26 the no-argument `exec` fd-manipulation form is untouched
rm -f sash_rdr_exec
run_sash 'exec > sash_rdr_exec
echo hi'
[[ $rc = 0 && -z $out && $(cat sash_rdr_exec) = "hi" ]]; chk rdr.26
rm -f sash_rdr_exec
# rdr.27 `echo`/`write` and an external command are unaffected
rm -f sash_rdr_ok
run_sash 'echo hi > sash_rdr_ok'
[[ $rc = 0 && -z $err && $(cat sash_rdr_ok) = "hi" ]]; chk rdr.27
run_sash 'write hi > sash_rdr_ok'
[[ $rc = 0 && -z $err && $(cat sash_rdr_ok) = "hi" ]]; chk rdr.28
# rdr.29 `readline` consumes input, so it takes a redirect too
printf 'hello\n' > sash_rdr_in
run_sash 'str s = ""
readline s < sash_rdr_in
attest s [[ -n $s ]]
echo "got:$s"'
[[ $rc = 0 && $out = "got:hello" && -z $err ]]; chk rdr.29
rm -f sash_rdr_in sash_rdr_ok
# rdr.30 a user function is not a builtin, so it keeps its redirect
rm -f sash_rdr_ok
run_sash 'fn g { echo fromfn
}
g > sash_rdr_ok'
[[ $rc = 0 && -z $out && $(cat sash_rdr_ok) = "fromfn" ]]; chk rdr.30
rm -f sash_rdr_ok
# rdr.31 an expansion head is not judged here — its value is unknown at parse
# and it is an external command anyway, so it is left to SB5011
run_sash 'str c = "/bin/echo"
$c hi > sash_rdr_ok'
[[ $err != *SB4046* ]]; chk rdr.31
rm -f sash_rdr_ok
# rdr.32 EVERY value-producing intrinsic rejects a redirect, not just the
# `BuiltinCmd` ones. `BuiltinCmd::from_name` maps all twelve `resolve`
# intrinsics to `Other`, and `may_take_redirect` read `Other` as
# "external or user function — allow", so `$(getcwd 2>/dev/null)` escaped
# SB4046 and drew a false SB5073 while `$(len a 2>/dev/null)` was caught.
# The gate now asks `resolve::head_may_take_redirect`, which joins both
# tables. Looped so the whole set is pinned, not a sample of it.
_bad=""
for _n in getenv arg argc epochseconds random getpid getppid waitstatus getcwd signum; do
  run_sash "str s = \$($_n x 2>/dev/null)
echo \$s"
  [[ $err == *SB4046* ]] || _bad="$_bad $_n"
done
[[ -z $_bad ]]; chk rdr.32
# rdr.33 `status` and `getcpid` reached the same fault down a DIFFERENT road:
# `parse_status_word`/`parse_getcpid_word` claimed the word before
# `parse_command` ran, so the parser's redirect gate never saw them at all.
# `parse_getcpid_word` discarded the rest of the command without consuming
# it, so `2>/dev/null` became a second statement and SB5073's "not one
# statement among several" was SELF-FULFILLING; `parse_status_word` fed `2>`
# to `parse_expr` and got SB4014 "expected expression". Both now fall
# through to the ordinary parse unless the next token closes the capture.
run_sash '/bin/true
int x = $(status 2>/dev/null)
echo $x'
[[ $err == *SB4046* ]]; chk rdr.33
run_sash '/bin/sleep 0 &
int x = $(getcpid 2>/dev/null)
echo $x'
[[ $err == *SB4046* ]]; chk rdr.34
# rdr.35 the bare forms still parse — the shortcut claims exactly `$(status)`
# and `$(getcpid)` by looking ahead for the closing paren. Read in an `else`,
# where DD#21 makes a non-zero status available to be handled.
run_sash 'if /bin/sh -c "exit 7" {
echo no
} else {
int x = $(status)
echo "st=$x"
}'
[[ $rc = 0 && $out = "st=7" && -z $err ]]; chk rdr.35
# rdr.36 `$(getcpid x)` was the one name missing from `value_intrinsic_arity`,
# and nothing could see the gap while the parser was throwing the argument
# away. Routing it through the ordinary parse exposed it as an ICE in the
# int-context lowering. It is an arity error, like every sibling.
run_sash '/bin/sleep 0 &
int x = $(getcpid x)
echo $x'
[[ $err == *SB4045* && $err != *panic* ]]; chk rdr.36
# rdr.37 a SUPPRESSED capture honours its redirect. The parser nests this as
# `Suppressed(Redirected(Command))`, and `single_command_subst`'s guard
# tested the OUTERMOST kind for `Redirected` — which is `Suppressed` — so it
# missed, took the fast path, and built a `CmdSubst` carrying no redirects
# at all. The redirect was dropped in silence, in both backends. The guard
# was non-transitive while the peel beneath it was transitive.
rm -f sash_rdr_sup
run_sash 'str s = $(- /bin/sh -c "echo E >&2; echo OUT" 2>sash_rdr_sup)
attest s [[ -n $s ]]
echo "got:$s"'
[[ $rc = 0 && $out = "got:OUT" && -z $err && $(cat sash_rdr_sup) = "E" ]]; chk rdr.37
rm -f sash_rdr_sup
# rdr.38 and the same spelling aimed at /dev/null really does suppress — the
# tell for the dropped redirect was `E` arriving on the terminal
run_sash 'str s = $(- /bin/sh -c "echo E >&2; echo OUT" 2>/dev/null)
attest s [[ -n $s ]]
echo "got:$s"'
[[ $rc = 0 && $out = "got:OUT" && $rerr != *E* ]]; chk rdr.38
# rdr.39 `return CMD` derives its status from the command, so it is a command
# statement and takes a redirect (DD#74). `return N` names the status
# outright and has no output to redirect — DG: "return N >f is nonsense".
run_sash 'fn f {
return /bin/sh -c "echo E >&2; exit 3" 2>/dev/null
}
f || echo "rc=$?"'
[[ $rc = 0 && $out = "rc=3" && $rerr != *E* ]]; chk rdr.39
run_sash 'fn f {
return 3 > sash_rdr_rn
}
f'
[[ $err == *SB4046* && ! -e sash_rdr_rn ]]; chk rdr.40
# rdr.41 an APPENDING redirect on a pipeline stage accumulates across
# statements rather than truncating each time
rm -f sash_rdr_ap
run_sash '/bin/echo one >> sash_rdr_ap | /bin/cat
/bin/echo two >> sash_rdr_ap | /bin/cat
/bin/cat sash_rdr_ap'
[[ $rc = 0 && $out = $'one\ntwo' && -z $err ]]; chk rdr.41
rm -f sash_rdr_ap
# rdr.42 a redirect does not erase the exit status. SB5012's
# `leaf_status_after` asked `is_command_like`, which lists `Command` /
# `Pipeline` / `List` / `ArithTest` but not `Redirected`, so a redirected
# command left the status `Undefined` and the next `$?` was told there was
# "no preceding command" — naming the one thing that had just happened. Its
# two sibling predicates (`stmt_backgrounds_job`, `stmt_reaps_child`) both
# peel the wrapper already, and the first of those carries a doc recording
# this exact fault being fixed for `$!`. Only a failure has a status now
# (journal 751), so these read a redirected command's failure.
rm -f sash_rdr_st
run_sash 'if /bin/sh -c "exit 3" > sash_rdr_st { echo wrong } else {
int x = $(status)
echo "st=$x" }'
[[ $rc = 0 && $out = "st=3" && -z $err ]]; chk rdr.42
run_sash '/bin/sh -c "exit 3" > sash_rdr_st || echo $?'
[[ $rc = 0 && $out = "3" && -z $err ]]; chk rdr.43
# rdr.44 the status is still readable when the `$?` is itself inside the
# redirected statement
run_sash '/bin/false || /bin/echo $? > sash_rdr_st
/bin/cat sash_rdr_st'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk rdr.44
# rdr.45 suppression is NOT peeled, and must not be. DD#55: "`$?` is not
# available after `- cmd` — reading `$?` after `-` is a compile error. You
# said you don't care; you don't get to inspect it." 55.15 pins the
# `- cmd; return $?` spelling the DD names; these two are the top-level bare
# read and the redirected combination, and they are the control that keeps
# the fix above from becoming "peel every wrapper".
run_sash '- /bin/sh -c "exit 7"
echo $?'
[[ $err == *SB5012* ]]; chk rdr.45
run_sash '- /bin/echo hi > sash_rdr_st
echo $?'
[[ $err == *SB5012* ]]; chk rdr.46
rm -f sash_rdr_st
# rdr.47 a trailing redirect on a pipeline, which DD#55 names as legal
# alongside `cmd && a | b` and `a | b &`. It had no end-to-end spec at all —
# the only matches in the suite were sash-convert *rendering* assertions.
#
# Note what the parser does with it, because it is not what the surface
# suggests: `a | b > f` becomes `Pipeline[Command, Redirected(Command)]`, not
# `Redirected(Pipeline)`. The redirect binds to the FINAL STAGE (verified with
# --emit-ir), which is bash's semantics. The one spelling that would wrap a
# pipeline as a unit, `{ a | b } > f`, is rejected at parse — SB4082 since the
# `{ … }` group was retired (SB4021 before it) — so `Redirected(Pipeline)` is
# never constructed.
# These specs therefore do NOT reach `attach_redirects_to_last_inst`'s
# `SsaInst::Pipeline` arm; that arm is unreachable by construction. Measured,
# not assumed: the arm was replaced with a panic and this file still passed.
rm -f sash_rdr_pl
run_sash '/bin/echo hi | /bin/cat > sash_rdr_pl'
[[ $rc = 0 && -z $out && -z $err && $(cat sash_rdr_pl) = "hi" ]]; chk rdr.47
# rdr.48 appending, and accumulating across two pipelines rather than
# truncating — the stage-level spelling is rdr.41
rm -f sash_rdr_pl
run_sash '/bin/echo one | /bin/cat >> sash_rdr_pl
/bin/echo two | /bin/cat >> sash_rdr_pl
/bin/cat sash_rdr_pl'
[[ $rc = 0 && $out = $'one\ntwo' && -z $err ]]; chk rdr.48
# DD#122 retired rdr.49 (2026-12-15), an input redirect on a pipeline's final
# stage, which read the file and not the pipe: every stage after the first
# must read its pipe, and a redirect of fd 0 on the stage takes the pipe's
# place, so that is SB4078. rdr.58 is the same program; pipe_functions.sh's
# pread.16-17 pin the rule.
printf 'in1\nin2\n' > sash_rdr_in
run_sash '/bin/cat | /bin/cat < sash_rdr_in'
[[ $rc != 0 && -z $out \
   && $err == *':1:23: error [SB4078] this redirect takes the place of the pipe into its pipeline stage — every pipeline stage after the first must read its pipe (DD#122)'* ]]; chk rdr.58
rm -f sash_rdr_pl sash_rdr_in

# rdr.50-rdr.57 (journal 537): a redirect after a `!`-negated test, assignment,
# declaration or attest is SB4046, as it is without the `!`: none of them
# produces output. The `!` hid the operand from the check, and every one of
# these crashed the compiler (ICE).
# rdr.50 `if ! [[ … ]] >f`
run_sash 'if ! [[ -n x ]] >/dev/null { echo y } else { echo n }'
[[ $rc != 0 && -z $out \
   && $err == *':1:6: error [SB4046] a redirect cannot attach to a `[[ … ]]` test'* ]]; chk rdr.50
# rdr.51 `if ! (( … )) >f`
run_sash 'if ! (( 1 == 1 )) >/dev/null { echo y } else { echo n }'
[[ $rc != 0 && -z $out \
   && $err == *':1:6: error [SB4046] a redirect cannot attach to an arithmetic test'* ]]; chk rdr.51
# rdr.52 `if ! x=b >f`
run_sash 'x=a; if ! x=b >/dev/null { echo y } else { echo n }; echo "$x"'
[[ $rc != 0 && -z $out \
   && $err == *':1:11: error [SB4046] a redirect cannot attach to a variable assignment'* ]]; chk rdr.52
# rdr.53 `if ! str s=a >f`
run_sash 'if ! str s=a >/dev/null { echo "$s" }'
[[ $rc != 0 && -z $out \
   && $err == *':1:6: error [SB4046] a redirect cannot attach to a variable declaration'* ]]; chk rdr.53
# rdr.54 `return ! [[ … ]] >f`
run_sash 'fn f { return ! [[ -n x ]] >/dev/null }
if f { echo y } else { echo n }'
[[ $rc != 0 && -z $out \
   && $err == *':1:17: error [SB4046] a redirect cannot attach to a `[[ … ]]` test'* ]]; chk rdr.54
# rdr.55 `if ! attest … >f`
run_sash 'str s=$(/bin/echo a)
if ! attest s [[ -n $s ]] >/dev/null { echo y }'
[[ $rc != 0 && -z $out \
   && $err == *':2:6: error [SB4046] a redirect cannot attach to an `attest`'* ]]; chk rdr.55
# rdr.56 `a | ! [[ … ]] >f`, a negated final stage
run_sash 'if /bin/echo a | ! [[ -n x ]] >/dev/null { echo y }'
[[ $rc != 0 && -z $out \
   && $err == *':1:20: error [SB4046] a redirect cannot attach to a `[[ … ]]` test'* ]]; chk rdr.56
# rdr.57 `! [[ … ]] 2>f` as a statement
run_sash '! [[ -n x ]] 2>/dev/null
echo after'
[[ $rc != 0 && -z $out \
   && $err == *':1:3: error [SB4046] a redirect cannot attach to a `[[ … ]]` test'* ]]; chk rdr.57


# ── Suffixes on a compound command (SB4021 / 4022 / 4023 / 4024) ────
#
# One family, four codes, one message shape: "wrap the compound in a function".
# Only SB4022 (the pipe) had a live assertion — pf.16/pf.17. The other three
# were raised by the parser, named in comments here and in validate.rs, and
# asserted by NOTHING. The comment three blocks up even named the wrong code
# for the backgrounded case. Assert each separately: they are four distinct
# arms of `compound_suffix_fault` and a shared message would not tell them
# apart.

# (csfx.1, a redirect on a `{ }` group, retired with the group: SB4082,
# bc.h7. A redirect on a compound is csfx.13 and commands.sh 14.4/14.6.)

# csfx.2 `&&` / `||` on a compound
run_sash 'for x in a b; do /bin/echo "$x"; done && /bin/echo y'
[[ $rc != 0 && -z $out && $err == *SB4023* ]]; chk csfx.2

# csfx.3 `&` on a compound — the case the rdr.47 comment misnamed as SB4022
run_sash 'while false; do :; done &'
[[ $rc != 0 && -z $out && $err == *SB4024* && $err != *SB4022* ]]; chk csfx.3

# csfx.4-csfx.11 (journal 537): the same suffixes after a `!`-negated group,
# and on a comma list in a return producer. Either way the group was hidden
# from the suffix check: `&` ran it or drew another diagnostic, and a pipe or a
# redirect crashed the compiler (ICE). The `{ }` group is since retired
# (SB4082), so the `!`-negated specs carried an `if` or a loop instead: the
# contract was that the wrapper does not hide a compound, whichever it is.
# csfx.4-csfx.8 put `&` after one. They are retired (journal 750): an `if` or
# a loop has no status for `!` to invert (DD#143), which is refused before the
# `&` is read, so the `!` has nothing left to hide; slot.5 and slot.6 pin
# the refusal. A redirect is read with the compound, so csfx.10 and csfx.20
# still reach SB4021.

# csfx.25-csfx.28 move csfx.5-csfx.8's contracts onto the wrapper that is
# left: an `&&` list does not hide a compound from `&`, in a statement, a
# return producer, a capture and a condition. SB4024 is judged before
# DD#143's refusal of a compound as an operand (slot.20).
run_sash '/bin/true && if /bin/false { : } &
- wait
echo after'
[[ $rc != 0 && -z $out && $err != *SB4083* \
   && $err == *':1:14: error [SB4024] `&` on a compound command'* ]]; chk csfx.25
run_sash 'fn f { return /bin/true && if /bin/true { : } & }
if f { echo y } else { echo n }'
[[ $rc != 0 && -z $out && $err != *SB4083* \
   && $err == *':1:28: error [SB4024] `&` on a compound command'* ]]; chk csfx.26
run_sash 'x=$(/bin/true && if /bin/true { : } &)
echo "[$x]"'
[[ $rc != 0 && -z $out && $err != *SB4083* \
   && $err == *':1:18: error [SB4024] `&` on a compound command'* ]]; chk csfx.27
run_sash 'if /bin/true && while /bin/false { : } & { echo y }'
[[ $rc != 0 && -z $out && $err != *SB4083* \
   && $err == *':1:17: error [SB4024] `&` on a compound command'* ]]; chk csfx.28

# csfx.9 a comma list with a write is one arithmetic command (DD#31), held
#        as a group only because a part writes, so a pipe on one in a return
#        producer is the assignment's SB4022 (an ICE before journal 537)
run_sash 'int n=0
fn f { return (( n = 1, n > 0 )) | /bin/cat }
if f { echo "y$n" } else { echo "n$n" }'
[[ $rc != 0 && -z $out \
   && $err == *':2:15: error [SB4022] a variable assignment isn'\''t allowed as a pipeline stage'* ]]; chk csfx.9

# csfx.10 `! if … 2>f` (with a group, an ICE)
run_sash '! if /bin/true { : } 2>/dev/null
echo after'
[[ $rc != 0 && -z $out \
   && $err == *':1:3: error [SB4021] a redirect on a compound command'* ]]; chk csfx.10

# csfx.11 a redirect on a comma list with a write in a return producer is
#         the assignment's SB4046 (an ICE before journal 537)
run_sash 'int n=0
fn f { return (( n = 1, n > 0 )) >/dev/null }
if f { echo "y$n" } else { echo "n$n" }'
[[ $rc != 0 && -z $out \
   && $err == *':2:15: error [SB4046] a redirect cannot attach to a variable assignment'* ]]; chk csfx.11

# csfx.13-csfx.21 (journal 537): an fd-tagged redirect (`2>f`) on a compound
# gets the bare `>f`'s verdict, code and position, wherever the compound
# stands. The suffix check saw only operator tokens, so the `2` began a new
# statement: SB5011 "command '2' not found", SB4022 on a last stage, and a
# parser ICE after a `-`. These were written with `{ }` groups; since the
# group's retirement (SB4082) they carry an `if` or a loop. Retired with it:
# csfx.12 (a group at statement level, now csfx.13's `if`) and csfx.18 (a
# group after `return`, which was never a return producer: the old parser
# read `return` and then a separate group).
# csfx.13 on an `if`
run_sash 'if /bin/true { /bin/echo hi } 2>/dev/null'
[[ $rc != 0 && -z $out \
   && $err == *':1:1: error [SB4021] a redirect on a compound command'* ]]; chk csfx.13

# csfx.15 as a pipeline's first stage
run_sash 'if /bin/true { /bin/echo a } 2>/dev/null | /bin/cat'
[[ $rc != 0 && -z $out \
   && $err == *':1:1: error [SB4021] a redirect on a compound command'* ]]; chk csfx.15

# csfx.16 as its last stage (with a group, was SB4022)
run_sash '/bin/echo a | while readline l { /bin/echo $l } 2>/dev/null'
[[ $rc != 0 && -z $out \
   && $err == *':1:15: error [SB4021] a redirect on a compound command'* ]]; chk csfx.16

# csfx.17 after a `-` (with a group, an ICE)
run_sash '- if /bin/true { : } 2>/dev/null'
[[ $rc != 0 && -z $out \
   && $err == *':1:3: error [SB4021] a redirect on a compound command'* ]]; chk csfx.17

# csfx.19 (control) a digit word with a blank before the operator is not an
#         fd tag, so it is not the compound's redirect. A whole-statement
#         closer supplies the boundary (DD#71 rule 4), so the `2` starts a
#         command of its own and is a command name nothing resolves.
run_sash 'if /bin/true { /bin/echo hi } 2 >/dev/null'
[[ $rc != 0 && -z $out && $err != *SB4021* \
   && $err == *':1:31: error [SB5011]'* ]]; chk csfx.19

# csfx.20 csfx.10 without the fd tag, `! if … >f` (with a group, the same
#         parser ICE before journal 537): the `!` wrapper hid the compound
#         from the redirect check
run_sash '! if /bin/true { : } >/dev/null
echo after'
[[ $rc != 0 && -z $out \
   && $err == *':1:3: error [SB4021] a redirect on a compound command'* ]]; chk csfx.20

# csfx.21-csfx.24 the suffixes on `cmd && { … }` / `cmd || { … }`, which is an
# `if` statement: one diagnostic at the statement's start, naming it. csfx.21
# was csfx.14, when the block was a group and the diagnostic sat at its `{`.
# csfx.21 a redirect
run_sash '/bin/true && { /bin/echo a } 2>/dev/null'
[[ $rc != 0 && -z $out \
   && $err == *':1:1: error [SB4021] a redirect on `cmd && { … }` isn'\''t allowed — it is an `if` statement, a compound command; wrap it in a function and redirect the function'\''s call'* ]]; chk csfx.21

# csfx.22 a pipe
run_sash '/bin/true && { echo a } | /bin/cat'
[[ $rc != 0 && -z $out \
   && $err == *':1:1: error [SB4022] a pipe on `cmd && { … }` isn'\''t allowed — it is an `if` statement, a compound command; wrap it in a function and pipe the function'\''s call'* ]]; chk csfx.22

# csfx.23 `&&` / `||` after the block, here spelled `||`
run_sash '/bin/false || { echo a } || /bin/true'
[[ $rc != 0 && -z $out \
   && $err == *':1:1: error [SB4023] `&&` / `||` on `cmd || { … }` isn'\''t allowed — it is an `if` statement, a compound command; continue inside the braces, or write `if cmd { … } else { … }` for two branches'* ]]; chk csfx.23

# csfx.24 `&`
run_sash '/bin/true && { echo a } &'
[[ $rc != 0 && -z $out \
   && $err == *':1:1: error [SB4024] `&` on `cmd && { … }` isn'\''t allowed — it is an `if` statement, a compound command; wrap it in a function and background the function'\''s call'* ]]; chk csfx.24

# acm.1 a comma list with a write is one arithmetic command, not a compound
#       (DD#31): it is held as a group only because a part writes, so a pipe
#       on one is the assignment's SB4022, not the compound's advice to wrap
#       it in a function (that advice, before journal 537)
run_sash 'int a=0
(( a++, a<3 )) | /bin/cat
echo "a=$a"'
[[ $rc != 0 && -z $out \
   && $err == *':2:1: error [SB4022] a variable assignment isn'\''t allowed as a pipeline stage'* ]]; chk acm.1
# acm.2 ... as the last stage
run_sash 'int a=0
/bin/echo x | (( a++, a<3 ))
echo "a=$a"'
[[ $rc != 0 && -z $out \
   && $err == *':2:15: error [SB4022] a variable assignment isn'\''t allowed as a pipeline stage'* ]]; chk acm.2
# acm.3 ... as a middle stage
run_sash 'int a=0
/bin/echo x | (( a++, a<3 )) | /bin/cat
echo "a=$a"'
[[ $rc != 0 && -z $out \
   && $err == *':2:15: error [SB4022] a variable assignment isn'\''t allowed as a pipeline stage'* ]]; chk acm.3
# acm.4 ... and the write need not be the first part
run_sash 'int a=0
(( a<3, a++ )) | /bin/cat
echo "a=$a"'
[[ $rc != 0 && -z $out \
   && $err == *':2:1: error [SB4022] a variable assignment isn'\''t allowed as a pipeline stage'* ]]; chk acm.4
# acm.5 a redirect on one is the assignment's SB4046 (the compound's SB4021
#       before journal 537)
run_sash 'int a=0
(( a++, a<3 )) >/dev/null
echo "a=$a"'
[[ $rc != 0 && -z $out \
   && $err == *':2:1: error [SB4046] a redirect cannot attach to a variable assignment'* ]]; chk acm.5
# acm.6 ... before a list operator too
run_sash 'int a=0
(( a++, a<3 )) >/dev/null && echo y
echo "a=$a"'
[[ $rc != 0 && -z $out \
   && $err == *':2:1: error [SB4046] a redirect cannot attach to a variable assignment'* ]]; chk acm.6
# acm.7 ... and under `!`, whose operand reaches the redirect check apart
#       from a statement's
run_sash 'int a=0
! (( a++, a<3 )) >/dev/null
echo "a=$a"'
[[ $rc != 0 && -z $out \
   && $err == *':2:3: error [SB4046] a redirect cannot attach to a variable assignment'* ]]; chk acm.7
# acm.8 `&` on one is the assignment's SB4024 (the compound's before
#       journal 537)
run_sash 'int a=0
(( a++, a<3 )) &
echo "a=$a"'
[[ $rc != 0 && -z $out \
   && $err == *':2:1: error [SB4024] a variable assignment isn'\''t allowed in a background job'* ]]; chk acm.8
# acm.9 a `-` is peeled: a suppressed one is still an assignment as a stage
run_sash 'int a=0
- (( a++, a<3 )) | /bin/cat
echo "a=$a"'
[[ $rc != 0 && -z $out \
   && $err == *':2:3: error [SB4022] a variable assignment isn'\''t allowed as a pipeline stage'* ]]; chk acm.9
# acm.10 ... and under `&`
run_sash 'int a=0
- (( a++, a<3 )) &
echo "a=$a"'
[[ $rc != 0 && -z $out \
   && $err == *':2:3: error [SB4024] a variable assignment isn'\''t allowed in a background job'* ]]; chk acm.10
# acm.11 `&&` / `||` after one keeps the compound's SB4023 for now: whether
#        that operand is a condition is an open question (DD#31 addendum
#        2026-10-27)
run_sash 'int a=0
(( a++, a<3 )) && echo y
echo "a=$a"'
[[ $rc != 0 && -z $out \
   && $err == *':2:1: error [SB4023] `&&` / `||` on a compound command'* ]]; chk acm.11
# acm.12 ... and as a list's operand
run_sash 'int a=0
/bin/true && (( a++, a<3 )) && echo y
echo "a=$a"'
[[ $rc != 0 && -z $out \
   && $err == *':2:14: error [SB4023] `&&` / `||` on a compound command'* ]]; chk acm.12
# acm.13 a `-` on one has nothing to discard: it is one arithmetic statement
#        (DD#31), not the group it is held as, which is the text it drew
#        until the `{ }` group was retired
run_sash 'int a=0 b=0
- (( a++, b=2 ))
echo "$a $b"'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':2:1: error [SB4014] `-` has nothing to discard on an arithmetic statement — a write produces no result, and a comparison must be consumed by a condition (DD#31). Drop the `-`'* ]]; chk acm.13


# dspan.1 every "expected expression" pointed at 1:1 — `parts_to_expr` built
#         its diagnostic with a HARDCODED `Span { line: 1, col: 1 }`, so the
#         reader was sent to the first byte of the file no matter which line
#         the offending token was on. A stray `}` on line 2 must say line 2.
#         The code is now SB4072 (a stray `}` is diagnosed directly rather
#         than falling through to a bare "expected expression"); these three
#         are about the SPAN, which is what must not regress.
run_sash '/bin/echo hi
}'
[[ $rc != 0 && $err == *SB4072* && $err == *:2:1:* ]]; chk dspan.1

# dspan.2 the column matters too: `}` inside a command argument is at the
#         brace, not at the start of the line
run_sash '/bin/echo hi
/bin/echo a}b'
[[ $rc != 0 && $err == *SB4072* && $err == *:2:12:* ]]; chk dspan.2

# dspan.3 the form that exposed it: a trailing `}` after a splat disposition
run_sash 'array a=(p q)
/bin/echo @{a:-x}}'
[[ $rc != 0 && $err == *SB4072* && $err == *:2:18:* ]]; chk dspan.3

# dspan.4 keeps `parts_to_expr` itself guarded. dspan.1-3 used a stray `}`,
#         which SB4072 now intercepts before that code is reached — so
#         without this the hardcoded-1:1 regression would be unguarded. A
#         stray `)` still lands there, and must also name its own column.
run_sash '/bin/echo hi
/bin/echo a)b'
[[ $rc != 0 && $err == *SB4014* && $err == *:2:12:* ]]; chk dspan.4

# ── skw.1-skw.34: a block keyword or `}` that belongs to no block (journal 537)
# A keyword that can only close or continue a block (then, do, in, esac,
# else, elif, fi, done) fell to the ordinary-word path wherever a command
# could begin, so a stray `fi` was SB5011 "command 'fi' not found", whose
# advice to define it nobody can take (SB5092 forbids `fn fi`). Each is now
# SB4072, like a stray `}`, at a statement head and in every position a
# command may stand (skw.1-skw.17). SB4072's `}` text now says when a `}`
# does close a block (skw.18, skw.19). Brace clauses may cross only newlines
# and comments (clausenl.1 replaces the old same-line skw.20 contract). A
# block that runs into a closer it cannot take is reported at that closer,
# as bash does, where it was SB4014 or SB4027 at the `if` or `while`
# (skw.21-skw.25). An `elif` or `else` clause's
# errors name that clause, not its `if` (skw.26-skw.28). After a parse error,
# a keyword left over by the recovery is not reported again (skw.29). A
# stray inside a `$(` that is never closed is reported as that `$(`
# (skw.30-skw.33). A keyword that is an argument is still a plain word
# (skw.34).
skw_then='a `then` here continues nothing — a `then` may only follow a complete `if` or `elif` condition'
skw_do='a `do` here opens nothing — a `do` may only follow a complete `while`, `until` or `for` header'
skw_in='an `in` here continues nothing — an `in` may only follow the loop variable of a `for` (`for NAME in …`)'
skw_esac='an `esac` here closes nothing — sash has no `case`; use the `[[ ]]` dispatch form: `[[ $x == pat { … } other { … } || { … } ]]` (exact match) or `[[ $x =~ regex { … } || { … } ]]` (regex match)'
skw_fi='a `fi` here closes nothing — a `fi` ends the innermost open block only if that block is an `if … then` body (or its `elif … then` or `else` part), and only as a statement of its own'
skw_done='a `done` here closes nothing — a `done` ends the innermost open block only if that block is the `do` body of a `while`, `until` or `for`, and only as a statement of its own'
skw_else=$'an `else` here continues nothing — an `else` continues the innermost open block only if that block is an `if … then` or `elif … then` body, and only as a statement of its own; after a brace-form body it must follow that body\'s closing `}` with only whitespace or comments between them (no `;` or intervening statement)'
skw_elif=$'an `elif` here continues nothing — an `elif` continues the innermost open block only if that block is an `if … then` or `elif … then` body, and only as a statement of its own; after a brace-form body it must follow that body\'s closing `}` with only whitespace or comments between them (no `;` or intervening statement)'
skw_rb=$'a `}` here closes nothing — a `}` ends the innermost open block only if that block is a `{ … }` one, and never right after a `|`, `&&`, `||` or `!` that still needs a command. For a literal brace, quote it (`\'a}b\'`)'
skw_sub='unterminated `$(` — it is never closed before the end of the source, so everything after it was read as part of it'
# skw.1-skw.8 each keyword at a statement head; skw.7 and skw.8 close one
#             block too many
run_sash 'then /bin/echo a'
[[ $rc != 0 && -z $out && $err == *":1:1: error [SB4072] $skw_then"* ]]; chk skw.1
run_sash 'do /bin/echo a'
[[ $rc != 0 && -z $out && $err == *":1:1: error [SB4072] $skw_do"* ]]; chk skw.2
run_sash 'in a b'
[[ $rc != 0 && -z $out && $err == *":1:1: error [SB4072] $skw_in"* ]]; chk skw.3
run_sash 'esac'
[[ $rc != 0 && -z $out && $err == *":1:1: error [SB4072] $skw_esac"* ]]; chk skw.4
run_sash 'else /bin/echo a'
[[ $rc != 0 && -z $out && $err == *":1:1: error [SB4072] $skw_else"* ]]; chk skw.5
run_sash 'elif /bin/true; then /bin/echo a; fi'
[[ $rc != 0 && -z $out && $err == *":1:1: error [SB4072] $skw_elif"* ]]; chk skw.6
run_sash 'for x in a; do /bin/echo $x; done; done'
[[ $rc != 0 && -z $out && $err == *":1:36: error [SB4072] $skw_done"* ]]; chk skw.7
run_sash 'if /bin/true; then /bin/echo a; fi; fi'
[[ $rc != 0 && -z $out && $err == *":1:37: error [SB4072] $skw_fi"* ]]; chk skw.8
# skw.9-skw.15 ... after `|`, `&&` and `&`, behind `!`, `-` and `&& -`, and
#              as a `return` producer
run_sash '/bin/echo a | then'
[[ $rc != 0 && -z $out && $err == *":1:15: error [SB4072] $skw_then"* ]]; chk skw.9
run_sash '/bin/true && fi'
[[ $rc != 0 && -z $out && $err == *":1:14: error [SB4072] $skw_fi"* ]]; chk skw.10
run_sash '/bin/echo a & fi'
[[ $rc != 0 && -z $out && $err == *":1:15: error [SB4072] $skw_fi"* ]]; chk skw.11
run_sash '! fi'
[[ $rc != 0 && -z $out && $err == *":1:3: error [SB4072] $skw_fi"* ]]; chk skw.12
run_sash '- fi'
[[ $rc != 0 && -z $out && $err == *":1:3: error [SB4072] $skw_fi"* ]]; chk skw.13
run_sash '/bin/echo a && - fi'
[[ $rc != 0 && -z $out && $err == *":1:18: error [SB4072] $skw_fi"* ]]; chk skw.14
run_sash 'fn f { return ! fi }
f'
[[ $rc != 0 && -z $out && $err == *":1:17: error [SB4072] $skw_fi"* ]]; chk skw.15
# skw.16-skw.17 ... at the head of a capture body, unquoted and inside
#               "…" (where the position comes through the re-lex). The
#               capture is closed, so the keyword keeps SB4072
run_sash 'x=$(fi)
/bin/echo "$x"'
[[ $rc != 0 && -z $out && $err == *":1:5: error [SB4072] $skw_fi"* ]]; chk skw.16
run_sash 'x="$(fi)"
/bin/echo "$x"'
[[ $rc != 0 && -z $out && $err == *":1:6: error [SB4072] $skw_fi"* ]]; chk skw.17
# skw.18-skw.19 a `}` after a `|` or a `-` that still needs a command
run_sash '{ /bin/echo a | }'
[[ $rc != 0 && -z $out && $err == *":1:17: error [SB4072] $skw_rb"* ]]; chk skw.18
run_sash '- }'
[[ $rc != 0 && -z $out && $err == *":1:3: error [SB4072] $skw_rb"* ]]; chk skw.19
# DD68 permits a next-line clause. This is not an error-recovery test.
run_sash 'if /bin/true {
  /bin/echo a
}
else {
  /bin/echo b
}'
[[ $rc = 0 && $out = a && -z $err && -z $rerr ]]; chk clausenl.1
# skw.21-skw.25 a header with no `then` or `do` runs into a closer: an `if`
#               and a `while` header, an `elif` header, and an inner `if`
#               body cut short by its loop's `done`. skw.25 is a `fi` that
#               does not stand as a statement of its own
run_sash 'if /bin/true
  /bin/echo a
fi'
[[ $rc != 0 && -z $out && $err == *":3:1: error [SB4072] $skw_fi"* ]]; chk skw.21
run_sash 'while /bin/false
  /bin/echo a
done'
[[ $rc != 0 && -z $out && $err == *":3:1: error [SB4072] $skw_done"* ]]; chk skw.22
run_sash 'if /bin/false; then
  echo a
elif /bin/true
  echo b
fi'
[[ $rc != 0 && -z $out && $err == *":5:1: error [SB4072] $skw_fi"* ]]; chk skw.23
run_sash 'while /bin/false; do if /bin/true; then /bin/echo a; done'
[[ $rc != 0 && -z $out && $err == *":1:54: error [SB4072] $skw_done"* ]]; chk skw.24
run_sash 'if /bin/true; then
  /bin/echo a | fi'
[[ $rc != 0 && -z $out && $err == *":2:17: error [SB4072] $skw_fi"* ]]; chk skw.25
# skw.26-skw.28 with no closer to run into, the clause names itself
run_sash 'if /bin/false; then /bin/echo a; elif /bin/true'
[[ $rc != 0 && -z $out \
   && $err == *":1:34: error [SB4014] expected 'then' after elif"* ]]; chk skw.26
run_sash 'if /bin/false {
  echo a
} elif /bin/true
echo b'
[[ $rc != 0 && -z $out \
   && $err == *":3:3: error [SB4014] expected '{' block body"* ]]; chk skw.27
run_sash 'if /bin/false {
  echo a
} else {
  echo b'
[[ $rc != 0 && -z $out \
   && $err == *":3:3: error [SB4014] expected '}' to close the block body"* ]]; chk skw.28
# skw.29 the recovery from an error in a header skips to the `;`, so the
#        `then` and the `fi` that follow are left over; reporting them would
#        report the header's error two more times
run_sash 'if (( 1 + )); then
  /bin/echo a
fi'
[[ $rc != 0 && -z $out && $err == *':1:4: error [SB4020] '* \
   && $err != *SB4072* ]]; chk skw.29
# skw.30-skw.33 the `}` or `fi` was written to close the `if`, and is stray
#               only because the open `$(` took it in. A later `$( … )` or
#               `$(( … ))` does not close the open one (skw.32, skw.33)
run_sash 'if /bin/true {
  x=$(/bin/echo a
}
/bin/echo "$x"'
[[ $rc != 0 && -z $out && $err == *":2:5: error [SB4057] $skw_sub"* \
   && $err != *SB4072* ]]; chk skw.30
run_sash 'if /bin/true; then
  x=$(/bin/echo a
fi
/bin/echo "$x"'
[[ $rc != 0 && -z $out && $err == *":2:5: error [SB4057] $skw_sub"* \
   && $err != *SB4072* ]]; chk skw.31
run_sash 'if /bin/true {
  x=$(/bin/echo a
}
y=$(/bin/echo b)
/bin/echo "$x$y"'
[[ $rc != 0 && -z $out && $err == *":2:5: error [SB4057] $skw_sub"* \
   && $err != *SB4072* ]]; chk skw.32
run_sash 'if /bin/true {
  x=$(/bin/echo a
}
n=$(( 1 + 2 ))
/bin/echo "$x$n"'
[[ $rc != 0 && -z $out && $err == *":2:5: error [SB4057] $skw_sub"* \
   && $err != *SB4072* ]]; chk skw.33
# skw.34 (positive) as an argument, each keyword is an ordinary word
run_sash 'echo do done esac in then elif else fi'
[[ $rc = 0 && $out = 'do done esac in then elif else fi' && -z $rerr ]]; chk skw.34

# --- the operand checks reach every context, not just `echo $(…)` ---
# The string-intrinsic check ran from `check_stmt`, which only ever sees a
# statement-level command. A command substitution is an EXPRESSION, so
# `$(toupper $n)` was checked in `echo $(toupper $n)` and silently skipped on
# an assignment RHS — the only spelling that does anything with the result.
# Every sint.N spec above used the `echo` form, so the cohort was green over a
# check that was vacuous in its useful case. Front-end — all modes.

run_sash 'int n=42
str t=$(toupper $n)
echo $t'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk sint.20
# sint.21 is NOT a proof of this pass: neutering the pass leaves it green,
# because `strlen` on an int is also caught by check_int_string_ops. Kept as a
# true assertion, labelled so it is not mistaken for coverage of the traversal.
run_sash 'int n=42
str t=$(strlen $n)
echo $t'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk sint.21
run_sash 'int n=42
str t=$(basename $n)
echo $t'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk sint.22
# nested one level deeper: inside a double-quoted assignment RHS
run_sash 'int n=42
str t="$(tolower $n)"
echo $t'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk sint.23
# and inside a function body, where the enclosing statement is not top level
run_sash 'fn f { int n=42
str t=$(toupper $n)
echo $t }
f'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk sint.24
# the legitimate string operand still compiles in the same spelling — the
# widened reach must not reject what the `echo` form always accepted
run_sash 'str s=hi
str t=$(toupper $s)
echo $t'
[[ $rc = 0 && $out = "HI" && -z $err ]]; chk sint.25
# `$(join args)` / `$(keys M)` are scope-sensitive, not type-sensitive: they
# ask whether the operand is a known collection, and the implicit `args` is
# registered as check_stmt descends. Re-running them over the finished
# top-level env rejected these four. They stay on their own path.
run_sash 'fn f { echo $(join args ,) }
f a b c'
[[ $rc = 0 && $out = "a,b,c" && -z $err ]]; chk sint.26

# --- exit / wait / arg take an int, not a string (DG 2026-09-26) ---
# All three silently coerced a string operand through the runtime's atoi.
# `arg` was the worst: `$(arg $s)` on a string yielded argv[0] -- a wrong
# answer rather than a diagnostic. `exit $s` reported SUCCESS for a script
# that meant to fail. Front-end -- all modes.

run_sash 'exit 0'
[[ $rc = 0 && -z $err ]]; chk isink.1
# a signed decimal literal stays legal -- bash truncates to 255
run_sash 'exit -1'
[[ $rc = 255 && -z $err ]]; chk isink.2
# the empty operand is rejected (DG): it read as 0, i.e. success
run_sash "exit ''"
[[ $rc != 0 && $err == *SB4030* ]]; chk isink.3
# a QUOTED number is a string -- quoting is the int->string conversion
# everywhere else in sash, so it must not be the int spelling here
run_sash 'exit "1"'
[[ $rc != 0 && $err == *SB4030* ]]; chk isink.4
run_sash 'str s=0
exit $s'
[[ $rc != 0 && $err == *SB4030* ]]; chk isink.5
run_sash 'str s=1
wait $s'
[[ $rc != 0 && $err == *SB4030* ]]; chk isink.6
# `$(( ))` is the accountable conversion: a non-numeric value aborts
# rather than reading as 0
run_sash 'str s=3
exit $(( ${s:?bad} ))'
[[ $rc = 3 && -z $err ]]; chk isink.7
# `arg` -- the silent argv[0] case. This is only reached because the
# operand checks now walk expressions; on the old statement-only
# traversal an assignment RHS was never looked at.
run_sash 'str s=x
str t=$(- arg $s)
attest t [[ -n $t ]]
echo $t'
[[ $rc != 0 && $err == *SB4030* ]]; chk isink.8
run_sash 'int i=1
str t=$(- arg $i)
attest t [[ -n $t ]]
echo $t' alpha
[[ $rc = 0 && $out = "alpha" && -z $err ]]; chk isink.9
# slot 1 of `arg` is a string default and is NOT an int sink
run_sash 'str t=$(arg 9 fallback)
attest t [[ -n $t ]]
echo $t'
[[ $rc = 0 && $out = "fallback" && -z $err ]]; chk isink.10
# $! is sugar for $(getcpid), which is int-returning -- the punctuation
# form must type the same as the intrinsic, or `wait $!` fails a rule
# that `wait $(getcpid)` passes
run_sash '/bin/sleep 0 &
p=$!
- wait $p
echo done'
[[ $rc = 0 && $out = "done" && -z $err ]]; chk isink.11
run_sash 'int n=7
exit $n'
[[ $rc = 7 && -z $err ]]; chk isink.12

# DD#111: `$?` is sugar for `$(status)`, which is int-returning. These pin the
# int-ness at the sinks. Nothing caught it before: neutering `status` out of
# `is_int_returning_intrinsic` broke `int x=$?` / `exit $?` / `wait $?` with a
# FULLY GREEN sweep. A failing condition is the non-aborting way to reach a
# failure's status.
run_sash 'if /bin/false { echo wrong } else {
int n=$?
echo "[$n]" }'
[[ $rc = 0 && $out = "[1]" && -z $err ]]; chk isink.13

run_sash '/bin/false || exit $?'
[[ $rc = 1 && -z $err ]]; chk isink.14

# ...and the intrinsic spelling must type identically to the punctuation. This
# is the DD#111 invariant itself: after the desugar they are the same node, so
# a divergence here means a construction site was not routed through
# `magic_sugar_expansion`.
run_sash 'if /bin/false { echo wrong } else {
int n=$(status)
echo "[$n]" }'
[[ $rc = 0 && $out = "[1]" && -z $err ]]; chk isink.15

# --- DD#120: the invoker's channel -------------------------------------
# Every diagnostic sash emits is the INVOKER speaking about its own failure,
# so none of them can be captured by a redirect written on the command. The
# rd.5-rd.8 block above covers setup failure; these cover the other three
# emitters, the lockstep rule that makes `exec 2>` different from `cmd 2>`,
# and the terminal-handler consequence.
#
# The controls matter more than the checks here. "The file is empty" is
# satisfied by a compiler that never writes to redirects at all, so iv.3
# pins that a RUNNING command's own stderr still lands there, and iv.9 pins
# that a persistent `exec >` is still honoured by EXIT.

# iv.1 exec failure — emitted by the forked CHILD after execve fails, which
# is the case that only works because the scope fd is F_DUPFD_CLOEXEC: still
# open when execve fails, gone when it succeeds.
rm -f iv1_cap.txt
run_sash_vanish 'SPEC_VANISH_CMD 2> iv1_cap.txt
echo after'
[[ $rc = 127 && -z $out    && $rerr == *": No such file or directory"*    && -f iv1_cap.txt && ! -s iv1_cap.txt ]]; chk iv.1

# iv.2 the DD#55 implicit-check abort, emitted by the parent after wait
rm -f iv2_cap.txt
run_sash '/bin/false 2> iv2_cap.txt
echo after'
[[ $rc = 1 && -z $out    && $rerr == *"command failed (exit 1)"*    && -f iv2_cap.txt && ! -s iv2_cap.txt ]]; chk iv.2

# iv.3 CONTROL for iv.1/iv.2: a running command's own stderr is not a
# diagnostic and must still go through the redirect. Without this, a
# compiler that simply stopped writing to `2>` files would pass both above.
rm -f iv3_cap.txt
run_sash '/bin/sh -c "echo real 1>&2" 2> iv3_cap.txt'
[[ $rc = 0 && -z $out && -z $rerr && "$(cat iv3_cap.txt)" = "real" ]]; chk iv.3

# iv.4 lockstep: `exec 2>` rebinds the INVOKER's own stderr, so the channel
# follows it and the diagnostic DOES land in the file.
rm -f iv4_log.txt
run_sash 'exec 2> iv4_log.txt
/bin/false'
[[ $rc = 1 && -z $out && -z $rerr    && "$(cat iv4_log.txt)" == *"command failed (exit 1)"* ]]; chk iv.4

# iv.5 the paired control: the same diagnostic, the same fd, the same file —
# only the redirect's scope differs. iv.4 without iv.5 would pass a compiler
# that always wrote diagnostics to fd 2.
rm -f iv5_log.txt
run_sash '/bin/false 2> iv5_log.txt'
[[ $rc = 1 && -z $out && $rerr == *"command failed (exit 1)"*    && -f iv5_log.txt && ! -s iv5_log.txt ]]; chk iv.5

# iv.6 ERR is the invoker's code, so it runs on the invoker's fds. The abort
# terminates the block before the command's restore can run, so without
# sash_scope_restore() at handler entry `cleanup` is written INTO iv6_log.txt.
# Both backends had this wrong together, so the oracle could not see it.
rm -f iv6_log.txt
run_sash 'ERR { - echo cleanup }
/bin/false > iv6_log.txt'
[[ $rc = 1 && $out = "cleanup" && -f iv6_log.txt && ! -s iv6_log.txt ]]; chk h128.iv.6

# iv.7 the same leak by the exec-failure route, which aborts from a
# different place
rm -f iv7_log.txt
run_sash_vanish 'ERR { - echo cleanup }
SPEC_VANISH_CMD > iv7_log.txt'
[[ $rc = 127 && $out = "cleanup" && -f iv7_log.txt && ! -s iv7_log.txt ]]; chk h128.iv.7

# iv.8 and by the echo write-failure route — a third abort site, which is
# why the fix belongs at handler entry rather than at each of them
run_sash 'ERR { - echo cleanup }
echo hi > /dev/full'
[[ $rc = 1 && $out = "cleanup" && $rerr == *"write error"* ]]; chk h128.iv.8

# iv.9 CONTROL for iv.6-iv.8: restoring at handler entry must restore the
# invoker's CURRENT fds, not the ones it started with. A persistent
# `exec >` is the invoker rebinding its own stdout, so EXIT follows it —
# exactly as bash's EXIT trap does. A `sash_scope_restore` that reset to
# the startup fds would put "cleanup" on the terminal and fail here.
rm -f iv9_log.txt
run_sash 'EXIT { echo cleanup }
exec > iv9_log.txt
echo body'
[[ $rc = 0 && -z $out && "$(cat iv9_log.txt)" = "body
cleanup" ]]; chk h128.iv.9


# ── csc.1-csc.10: a `$( )` closer beats DD#71 absorb ────────────────
# `$(int x=1)` was reported as SB4057 "unterminated `$(`" with the `)`
# plainly there. DD#71 makes `)` an absorbable literal in an assignment
# value, so the value word ate the substitution's own terminator and the
# capture ran to end of input. DD#71 scopes absorb "to whitespace / closer",
# and `]]` already beats absorb for a `[[ ]]` operand (csc.9) — `)` inside
# a `$( )` is the same rule. Scanner now carries `cmd_sub_depth`,
# mirroring `arith_depth`.
#
# DD#139 refuses a declaration or an assignment as a capture's producer
# (SB5113). That refusal, located at the declaration, is now the witness: it
# is reported there only once the `)` has closed the capture.
run_sash 'echo $(int x=1)'
[[ $rc != 0 && -z $out && $err == *':1:8: error [SB5113] a capture holds one producer, not a declaration'* ]]; chk csc.1
# the spaced spelling took `)` as the next declarator name and reported
# SB4014 "expected variable name" on a declaration that was complete
run_sash 'echo $(int x=1 )'
[[ $rc != 0 && -z $out && $err == *':1:8: error [SB5113] a capture holds one producer, not a declaration'* ]]; chk csc.2
run_sash 'echo $(str s=a)'
[[ $rc != 0 && -z $out && $err == *':1:8: error [SB5113] a capture holds one producer, not a declaration'* ]]; chk csc.3
# the quoted spelling had the same fault (journal 422's convergence)
run_sash 'echo "$(int x=1)"'
[[ $rc != 0 && -z $out && $err == *':1:9: error [SB5113] a capture holds one producer, not a declaration'* ]]; chk csc.4
# a declaration that is NOT last always worked — the `;` stopped the
# declaration loop before the `)` was reached, so two statements parse
run_sash 'echo $(int x=1; echo $x)'
[[ $rc != 0 && -z $out && $err == *':1:6: error [SB5113] a capture holds one producer, not a statement list'* ]]; chk csc.5
# an array literal inside a capture still finds its own `)`
run_sash 'echo $(array a=(1 2); echo ${a[1]})'
[[ $rc != 0 && -z $out && $err == *':1:6: error [SB5113] a capture holds one producer, not a statement list'* ]]; chk csc.6
# and an assignment's value stops at the capture's `)` the same way
run_sash 'int x=1
echo $(x=2)
echo $x'
[[ $rc != 0 && -z $out && $err == *':2:8: error [SB5113] a capture holds one producer, not an assignment'* ]]; chk csc.7
# DD#71 absorb is UNCHANGED outside a body — `)` is still a literal there
run_sash 'str s=a)b
echo "[$s]"'
[[ $rc = 0 && $out = "[a)b]" && -z $err ]]; chk csc.8
# …and a `[[ ]]` operand still absorbs its parens, which is the precedent
# the cmd-sub rule is modelled on
run_sash 'str x=ab
if [[ $x =~ ^(a|b)+$ ]] { echo yes }'
[[ $rc = 0 && $out = "yes" && -z $err ]]; chk csc.9
# a genuinely unterminated `$(` is still SB4057 — the fix must not make
# the real diagnostic unreachable
run_sash 'echo $(echo hi'
[[ $rc != 0 && -z $out && $err == *SB4057* ]]; chk csc.10


# --- a capture's producer is checked like any statement ---------------
#
# Two bugs, one shape, from when a `$( … )` capture held a body (DD#86). A
# statement builtin as the sole body resolved to nothing, so the backend built
# an exec argv whose head was a bare builtin name and the program printed
# `sash: bug: bare command passed to sash_exec` into its own output with a
# successful exit. And the statement passes never entered a body at all — 42
# of the 45 walkers in validate.rs recursed `child_bodies()`, which did not
# yield one — so what should have been a diagnostic was a silent acceptance,
# or a compiler panic where `transform` had been promised a validated
# argument. DD#139 makes a capture hold one producer and refuses statement
# builtins there (SB5113, pinned once per builtin by misc.sh's cap.51-cap.70
# and cap.72).
# What remains here: the producers, and the checks that reach them. DD#139
# retired the specs whose capture body held a statement (csc.13,
# csc.15-csc.20, csc.22-csc.25, csc.28, csc.41) and the type pass's descent
# into bodies (csc.35-csc.40).

# csc.11 `:` as the whole capture captures nothing and does not ICE
run_sash 'str s=$(:)
attest s [[ -z $s ]]
echo "[$s]"'
[[ $rc = 0 && $out = "[]" && -z $err ]]; chk csc.11

# csc.12 `write` as the whole capture — it has no value lowering, so it is
#        the producer path that makes it work at all
run_sash 'str s=$(write hi)
attest s [[ -n $s ]]
echo "[$s]"'
[[ $rc = 0 && $out = "[hi]" && -z $err ]]; chk csc.12

# csc.14 `wait` is no longer a capture of a statement's stdout. DD#126 makes
#        it an int intrinsic yielding the reaped pid, so a `str` target is a
#        type error. This spec used to assert the empty capture.
run_sash 'str s=$(wait)
echo "[$s]"'
[[ $rc != 0 && $err == *SB4030* ]]; chk csc.14

# csc.21 SB5060: DD#99 retired `mapfile`. In a body it was a runtime ICE.
run_sash 'str s=$(mapfile -m q)
attest s [[ -z $s ]]
echo "[$s]"'
[[ $rc != 0 && -z $out && $err == *SB5060* ]]; chk csc.21

# csc.26 SB5080: `args` is reserved as a loop variable. The structural
#        checks raise it before `capture::check` runs, so it stops
#        compilation before SB5113 refuses the loop itself as a capture's
#        producer
run_sash 'str s=$(for args in a b; do /bin/echo $args; done)
attest s [[ -z $s ]]
echo "[$s]"'
[[ $rc != 0 && -z $out && $err == *SB5080* ]]; chk csc.26

# csc.27 SB5011: DD#23 command resolution reaches a capture's producer
run_sash 'str s=$(nosuchcmd)
attest s [[ -z $s ]]
echo "[$s]"'
[[ $rc != 0 && -z $out && $err == *SB5011* ]]; chk csc.27

# csc.29 control: a value intrinsic IS the right thing when it is the whole
#        substitution — the descent must not reject what it now walks into
run_sash 'if /bin/sh -c "exit 3" { echo wrong } else {
int n=$(status)
echo "[$n]" }'
[[ $rc = 0 && $out = "[3]" && -z $err ]]; chk csc.29

# csc.30 control: a value intrinsic among several statements is the statement
#        list SB5113 refuses (DD#139), not SB5073's statement-position sentence
#        ("only valid inside a command substitution"), which would be absurd here
run_sash 'str s=$(getenv HOME; /bin/true)
attest s [[ -z $s ]]
echo "[$s]"'
[[ $rc != 0 && -z $out && $err == *':1:7: error [SB5113] a capture holds one producer, not a statement list'* && $err != *SB5073* ]]; chk csc.30


# csc.31 `validate_expr` reaches a capture's producer, as it once reached a
#        capture's body. Pre-(c) it did, by accident: the
#        expression walker descended THROUGH the substitution node into the
#        body's statements. Moving bodies to the statement side took that away
#        and nothing in the suite noticed — `$RANDOM` inside a body compiled
#        clean for one build.
run_sash 'str s=$(/bin/echo $RANDOM)
attest s [[ -n $s ]]
echo "[$s]"'
[[ $rc != 0 && -z $out && $err == *SB5017* ]]; chk csc.31

# csc.32 the same for an environment variable (SB5018 → use `$(getenv NAME)`)
run_sash 'str s=$(/bin/echo $HOME)
attest s [[ -n $s ]]
echo "[$s]"'
[[ $rc != 0 && -z $out && $err == *SB5018* ]]; chk csc.32

# csc.34 the duplication guard: one read, one SB5017, however deep the
#        capture sits. Journal 308 is the precedent — a walk that reaches a
#        producer from two sides multiplies with nesting depth, so an `if`
#        inside a `while` is the cheapest shape that catches it. The read
#        pass also drops byte-identical repeats, so this pins what the author
#        sees, not the walk's shape. The `if` test is not vacuous, or SB5086
#        would report first.
run_sash 'while [[ -n $(- getenv HOME) ]]; do
    if [[ -n $(- getenv PATH) ]]; then
        str s=$(/bin/echo $RANDOM)
        echo "[$s]"
    fi
    break
done'
[[ $rc != 0 && -z $out && $(grep -c SB5017 <<< "$err") = 1 ]]; chk csc.34

# qhead.* A single-quoted command head denotes a literal command name, so a
# path containing a space can be run at all. Before this there was no spelling
# for one: bare broke the word, and a double-quoted head is SB5011 because
# interpolation makes it genuinely non-literal.
#
# The quoting is NOT a second spelling of an ordinary name (DG, 2026-10-10 —
# "should only be used when there is no unquoted way to say the command
# name"), so the rule is two-sided and both sides are pinned here. The test is
# shared with the lexer's own `word_ends_here`, cross-checked against the real
# Scanner by a unit test, so these specs pin the POLICY rather than restating
# the byte set.
rm -rf qh_dir; mkdir qh_dir; printf '#!/bin/sh\necho spaced\n' > 'qh_dir/qh tool'
chmod +x 'qh_dir/qh tool'

# qhead.1-3 superfluous quotes are rejected. A bare name, an absolute path and
# a name containing `*` all have bare spellings — `*` is not a word break, and
# per DD#39 not a glob in this position either.
run_sash "'echo' hi"
[[ $rc != 0 && -z $out && $err == *SB5096* && $err == *"without quotes"* ]]; chk qhead.1
run_sash "'/bin/echo' hi"
[[ $rc != 0 && -z $out && $err == *SB5096* ]]; chk qhead.2
run_sash "'ech*'"
[[ $rc != 0 && -z $out && $err == *SB5096* ]]; chk qhead.3

# qhead.4 the case the rule exists for: a path with a space runs.
run_sash "'$PWD/qh_dir/qh tool'"
[[ $rc = 0 && $out == spaced ]]; chk qhead.4

# qhead.5-6 double quotes are NOT the escape hatch. Both are rejected, but by
# whichever rule is actually true of them — that distinction is qhead.13-21.
# `"echo"` is a constant that needed no quotes at all (SB5096); the second has
# a real `$PWD` in it, so it is the SB5011 the message describes.
run_sash '"echo" hi'
[[ $rc != 0 && -z $out && $err == *SB5096* ]]; chk qhead.5
run_sash "\"\$PWD/qh_dir/qh tool\""
[[ $rc != 0 && -z $out && $err == *SB5011* ]]; chk qhead.6

# qhead.7-9 `*` in command position is an ordinary filename byte. The head
# used to be exempt from SB5095 on the assumption that a glob expands at
# runtime; DD#39 makes the glob star-only and DG scoped it to array context,
# so `ech*` names a program that does not exist. The exemption re-opened
# exactly the compile-time/runtime asymmetry SB5095 was built to close, and
# the bare arm silently fell through to the PATH search for `echo`.
run_sash '/bin/ech* hi'
[[ $rc != 0 && -z $out && $err == *SB5095* && $err == *"no such file"* ]]; chk qhead.7
run_sash 'ech* hi'
[[ $rc != 0 && -z $out && $err == *SB5011* ]]; chk qhead.8
# ...and the `exec` position reports it too, from the same authority.
run_sash 'exec /bin/ech*'
[[ $rc != 0 && -z $out && $err == *SB5095* ]]; chk qhead.9

# qhead.10-12 `''` is the degenerate case of that normalisation, and DG ruled
# it a *syntax* error (2026-10-11): "an empty name can neither name an
# intrinsic nor an external". So it is SB4074 at parse, not a resolution
# diagnostic. Quoting exists to say a name with no bare spelling; it is not a
# way to say the absence of a name.
#
# Rejecting it at parse is what keeps the case out of every later pass. It
# used to reach `validate` and, in the capture-condition position alone,
# produce a *pair* of diagnostics (SB4025 + SB5011) where every other
# unrunnable head gets exactly one — `$(/bin/nosuchcmd)` is SB5095 by itself.
# SB4025's text named a reason that was not true of `''` (an intrinsic, or a
# concatenation). All three spellings below now report SB4074 and nothing
# else; the three positions are kept so that none can smuggle an empty name
# past the gate.
run_sash "''"
[[ $rc != 0 && -z $out && $err == *SB4074* && $err == *"empty command name"* ]]; chk qhead.10

# qhead.11 the capture-condition position (DD#88) — the one that used to
# report two diagnostics.
run_sash "if y=\$('') { /bin/echo hi }"
[[ $rc != 0 && -z $out && $err == *SB4074* && $err != *SB4025* ]]; chk qhead.11

# qhead.12 ...and inside an ordinary capture.
run_sash "str z = \$('')
echo \"\$z\""
[[ $rc != 0 && -z $out && $err == *SB4074* && $err == *"empty command name"* ]]; chk qhead.12

# qhead.13-21 DG, 2026-10-11: judge every *quoted constant* head here, not
# only a wholly single-quoted one.
#
# Six shapes used to fall through to `validate`'s general SB5011, whose text
# explains the rejection as "a variable or expansion can't be resolved at
# compile time" — a cause none of them has. `bad_command_head_diag`'s own doc
# comment names that exact fault and special-cases it for `a-b=1`; these were
# the same fault, unfixed. The verdicts never changed (all were already
# rejected); what changed is that the reason given is now true of the input.
#
# qhead.13-14 `""` is an empty name, the same as `''` — the quote character
# was never the point. It used to get SB5011 purely because it took a
# different path through the parser.
run_sash '"" hi'
[[ $rc != 0 && -z $out && $err == *SB4074* && $err != *SB5011* ]]; chk qhead.13
run_sash 'if y=$("") { /bin/echo hi }'
[[ $rc != 0 && -z $out && $err == *SB4074* && $err != *SB5011* ]]; chk qhead.14

# qhead.15-18 a constant assembled from quoted pieces, or quoted with the
# wrong character, is still a constant with a bare spelling. All four name
# `echo` or `/bin/echo` and all four get SB5096's "write it bare". qhead.17 is
# the one that shows this was never only a double-quote problem: a *single*
# quoted piece inside a concatenation fell through too, because the old check
# matched a head that was wholly `SingleQuoted`.
run_sash '"ec"ho hi'
[[ $rc != 0 && -z $out && $err == *SB5096* && $err == *"without quotes"* ]]; chk qhead.15
run_sash 'ec"ho" hi'
[[ $rc != 0 && -z $out && $err == *SB5096* ]]; chk qhead.16
run_sash "'ec'ho hi"
[[ $rc != 0 && -z $out && $err == *SB5096* ]]; chk qhead.17
run_sash '"/bin/echo" hi'
[[ $rc != 0 && -z $out && $err == *SB5096* ]]; chk qhead.18

# qhead.19 a constant that genuinely needs quoting, said the wrong way. Same
# SB5096 — one rule ("one bare word, or one single-quoted word when it has no
# bare spelling") deserves one code — but the advice is the opposite one.
run_sash '"/qh dir/qh tool" hi'
[[ $rc != 0 && -z $out && $err == *SB5096* && $err == *"single-quoted word"* ]]; chk qhead.19

# qhead.20 the load-bearing non-capture. `a-b=1` is a `Concat` of *bare*
# literals, so a constancy test alone would capture it and replace its good
# diagnostic with a quoting one. It reads as an assignment whose target is not
# a name, so the parser leaves it to validate's assignment message, although
# it judges every other head that is not one bare word (journal 740).
run_sash 'a-b=1'
[[ $rc != 0 && -z $out && $err == *"is not a valid variable name"* && $err != *SB5096* ]]; chk qhead.20

# qhead.21 ...and the other side of it: a head that really does interpolate
# still gets SB5011, so that message's stated reason is true of every input
# that now receives it.
run_sash 'str x="echo"
"$x" hi'
[[ $rc != 0 && -z $out && $err == *SB5011* && $err == *"variable or expansion"* ]]; chk qhead.21

# Compiler-owned spellings are not external names needing quotes.
run_sash "if '[[' { echo accepted }"
[[ $rc != 0 && -z $out && $err == *SB5096* ]]; chk qhead.22
run_sash 'if "[[" { echo accepted }'
[[ $rc != 0 && -z $out && $err == *SB5096* ]]; chk qhead.23
run_sash "if '[''[' { echo accepted }"
[[ $rc != 0 && -z $out && $err == *SB5096* ]]; chk qhead.24
run_sash "- '[['"
[[ $rc != 0 && -z $out && $err == *SB5096* ]]; chk qhead.25
run_sash "str x=\$('[['); echo \$x"
[[ $rc != 0 && -z $out && $err == *SB5096* ]]; chk qhead.26
run_sash "f() { if '[[' { echo accepted } }; f"
[[ $rc != 0 && -z $out && $err == *SB5096* ]]; chk qhead.27
run_sash "if \$'[[' { echo accepted }"
[[ $rc != 0 && -z $out && $err == *SB5096* ]]; chk qhead.28

# ANSI-C decoding must not erase quote provenance at the head.
run_sash "\$'\\x65cho' hi"
[[ $rc != 0 && -z $out && $err == *SB5096* ]]; chk qhead.29
run_sash "\$''"
[[ $rc != 0 && -z $out && $err == *SB4074* && $err == *"empty command name"* ]]; chk qhead.30
run_sash "ec\$'ho' hi"
[[ $rc != 0 && -z $out && $err == *SB5096* ]]; chk qhead.31
run_sash "\$'$PWD/qh_dir/qh tool'"
[[ $rc = 0 && $out = spaced && -z $rerr ]]; chk qhead.32

# Lookahead may scan this comment, but its quotes do not belong to the head.
run_sash 'echo ok # "not a quoted head"'
[[ $rc = 0 && $out = ok && -z $rerr ]]; chk qhead.33

# qhead.34-35 no single-quoted word can hold a `'`, so a name holding one is
# advised as one `$'…'` word, with `'` and `\` escaped (DD#115) — and that
# advice, compiled exactly as written, runs the program. The advice used to be
# the single-quoted spelling, which cannot parse (journal 740).
printf '#!/bin/sh\necho quoted\n' > "qh_dir/it's\\b"
chmod +x "qh_dir/it's\\b"
run_sash "\"$PWD/qh_dir/it's\\b\" hi"
[[ $rc != 0 && -z $out && $err == *":1:1: error [SB5096] command name \`$PWD/qh_dir/it's\\b\` has no bare spelling, and no single-quoted word can hold its \`'\`, so it must be one \`\$'…'\` word — write \`\$'$PWD/qh_dir/it\\'s\\\\b'\`; double quotes in command position would make the name a runtime value, and a concatenation says in pieces what one quoted word says whole" ]]; chk qhead.34
qh_advice=${err#*write \`}
qh_advice=${qh_advice%%\`;*}
run_sash "$qh_advice hi"
[[ $rc = 0 && $out = quoted && -z $rerr ]]; chk qhead.35

# qhead.36-46 a head that is not one bare word is judged even unquoted
# (journal 740). Each of these used to reach validate's general SB5011, whose
# "a variable or expansion can't be resolved" none of them has, or else
# advice that changed the program. A `$\X` escape shows only in the spelling;
# a literal `$` (DD#64 rule 4) or a leading `=` shows in the pieces.
printf '#!/bin/sh\necho escaped\n' > 'qh_dir/e\cho'
chmod +x 'qh_dir/e\cho'
run_sash "$PWD/qh_dir/e\$\\\\cho hi"
[[ $rc != 0 && -z $out && $err == *":1:1: error [SB5096] command name \`$PWD/qh_dir/e\\cho\` is written with an escape but can be written without one — write \`$PWD/qh_dir/e\\cho\`, since a backslash outside \`\$'…'\` is literal; escape a command name only when it has no bare spelling" ]]; chk qhead.36
qh_advice=${err#*write \`}
qh_advice=${qh_advice%%\`*}
run_sash "$qh_advice hi"
[[ $rc = 0 && $out = escaped && -z $rerr ]]; chk qhead.37
run_sash '$\n hi'
[[ $rc != 0 && -z $out && $err == *":1:1: error [SB5117] command '\\u000A' holds U+000A, a control character — a program's manifest lists the paths it runs, so each must read as what it is; give the program a plain path, such as a symlink to it with a plain name" ]]; chk qhead.38
printf '#!/bin/sh\necho dollar\n' > 'qh_dir/a$'
chmod +x 'qh_dir/a$'
run_sash "$PWD/qh_dir/a\$ hi"
[[ $rc != 0 && -z $out && $err == *":1:1: error [SB5096] command name \`$PWD/qh_dir/a\$\` has no bare spelling, so it must be one single-quoted word — write \`'$PWD/qh_dir/a\$'\`; double quotes in command position would make the name a runtime value, and a concatenation says in pieces what one quoted word says whole" ]]; chk qhead.39
qh_advice=${err#*write \`}
qh_advice=${qh_advice%%\`*}
run_sash "$qh_advice hi"
[[ $rc = 0 && $out = dollar && -z $rerr ]]; chk qhead.40
run_sash '=1'
[[ $rc != 0 && -z $out && $err == *":1:1: error [SB5096] command name \`=1\` has no bare spelling, so it must be one single-quoted word — write \`'=1'\`; double quotes in command position would make the name a runtime value, and a concatenation says in pieces what one quoted word says whole" ]]; chk qhead.41

# qhead.42 a malformed assignment keeps the assignment message whatever its
# value's quoting, as `9x="$(argv 1)"` always did. The quoting rule would have
# told its author to write a command named `'9x=y'`.
run_sash '9x="y"'
[[ $rc != 0 && -z $out && $err == *":1:1: error [SB5011] \`9x\` is not a valid variable name, so this is neither an assignment nor a runnable command — a name is letters, digits and \`_\`, and cannot start with a digit" && $err != *SB5096* ]]; chk qhead.42

# qhead.43-44 a name ending in `\` has no bare spelling: a bare `t\` at the end
# of a line continues it. The quoted spelling is the advice, and it is
# accepted; it used to be told to write the bare continuation.
printf '#!/bin/sh\necho trailing\n' > 'qh_dir/t\'
chmod +x 'qh_dir/t\'
run_sash "$PWD/qh_dir/t\$\\\\"
[[ $rc != 0 && -z $out && $err == *":1:1: error [SB5096] command name \`$PWD/qh_dir/t\\\` has no bare spelling, so it must be one single-quoted word — write \`'$PWD/qh_dir/t\\'\`; double quotes in command position would make the name a runtime value, and a concatenation says in pieces what one quoted word says whole" ]]; chk qhead.43
qh_advice=${err#*write \`}
qh_advice=${qh_advice%%\`*}
run_sash "$qh_advice"
[[ $rc = 0 && $out = trailing && -z $rerr ]]; chk qhead.44

# qhead.45-46 an `exec` target is held to the same rules (DD#14).
run_sash "exec $PWD/qh_dir/e\$\\\\cho"
[[ $rc != 0 && -z $out && $err == *":1:6: error [SB5096] command name \`$PWD/qh_dir/e\\cho\` is written with an escape but can be written without one — write \`$PWD/qh_dir/e\\cho\`, since a backslash outside \`\$'…'\` is literal; escape a command name only when it has no bare spelling" ]]; chk qhead.45
run_sash 'exec $\n'
[[ $rc != 0 && -z $out && $err == *":1:6: error [SB5117] \`exec\` target '\\u000A' holds U+000A, a control character — a program's manifest lists the paths it runs, so each must read as what it is; give the program a plain path, such as a symlink to it with a plain name" ]]; chk qhead.46

# qhead.47-51 a bare word for a name with no bare spelling is judged too. A
# lone `$`, `=` or `==`, or `t\` before a separator, reads as the name it
# spells, so it compiled beside the quoted spelling and gave one name two
# (journal 740). Each is now told the one spelling, which runs.
mkdir -p qh_path
printf '#!/bin/sh\necho lone-dollar\n' > 'qh_path/$'
printf '#!/bin/sh\necho lone-equals\n' > 'qh_path/='
chmod +x 'qh_path/$' 'qh_path/='
PATH="$PWD/qh_path:$PATH" run_sash '$ hi'
[[ $rc != 0 && -z $out && $err == *":1:1: error [SB5096] command name \`\$\` has no bare spelling, so it must be one single-quoted word — write \`'\$'\`; double quotes in command position would make the name a runtime value, and a concatenation says in pieces what one quoted word says whole" ]]; chk qhead.47
qh_advice=${err#*write \`}
qh_advice=${qh_advice%%\`*}
PATH="$PWD/qh_path:$PATH" run_sash "$qh_advice hi"
[[ $rc = 0 && $out = lone-dollar && -z $rerr ]]; chk qhead.48
PATH="$PWD/qh_path:$PATH" run_sash '= hi'
qh_eq=$err
run_sash '== hi'
[[ $qh_eq == *":1:1: error [SB5096] command name \`=\` has no bare spelling, so it must be one single-quoted word — write \`'='\`; double quotes"* && $err == *":1:1: error [SB5096] command name \`==\` has no bare spelling, so it must be one single-quoted word — write \`'=='\`; double quotes"* ]]; chk qhead.49
run_sash "$PWD/qh_dir/t\\;"
[[ $rc != 0 && -z $out && $err == *":1:1: error [SB5096] command name \`$PWD/qh_dir/t\\\` has no bare spelling, so it must be one single-quoted word — write \`'$PWD/qh_dir/t\\'\`; double quotes in command position would make the name a runtime value, and a concatenation says in pieces what one quoted word says whole" ]]; chk qhead.50
run_sash "exec $PWD/qh_dir/t\\;"
[[ $rc != 0 && -z $out && $err == *":1:6: error [SB5096] command name \`$PWD/qh_dir/t\\\` has no bare spelling, so it must be one single-quoted word — write \`'$PWD/qh_dir/t\\'\`; double quotes"* ]]; chk qhead.51

# qhead.52 the spelling SB5096 gives is then searched for like any other
# name. A name holding `$` was never searched for, so `'$'` on PATH was
# "not found", as a command name and as an `exec` target (journal 740).
PATH="$PWD/qh_path:$PATH" run_sash "exec $qh_advice"
[[ $rc = 0 && $out = lone-dollar && -z $err && -z $rerr ]]; chk qhead.52

# These parser fallthroughs are reachable, not invariant failures.
run_sash '-'
[[ $rc != 0 && -z $out && $err == *SB5011* \
   && $err == *"command '-' not found"* ]]; chk pcold.1

run_sash 'for x in a'
[[ $rc != 0 && -z $out && $err == *SB4014* \
   && $err == *'expected a `{ }` body or `do`'* ]]; chk pcold.3

# A quoted segment in a brace-less default still owes its own closer.
run_sash "echo \$x:-\$(echo 'broken)"
[[ $rc != 0 && -z $out && $err == *':1:17: error [SB4057]'* \
   && $err == *"unterminated \`'\` string"* ]]; chk lexcold.2

# Multiple bad C-escapes preserve the first escape and its source position.
run_sash "echo \$'\\101\\cA'"
[[ $rc != 0 && -z $out && $err == *':1:8: error [SB4063]'* \
   && $err == *'octal escapes are not supported'* ]]; chk lexcold.3

# Outer missing closers must not replace the inner arithmetic opener.
run_sash 'echo "$(echo "$((1"'
[[ $rc != 0 && -z $out && $err == *':1:15: error [SB4057]'* \
   && $err == *'unterminated `$((`'* ]]; chk lexcold.4

run_sash "echo \"\$(echo \$'\\101\\cA')\""
[[ $rc != 0 && -z $out && $err == *':1:16: error [SB4063]'* \
   && $err == *'octal escapes are not supported'* ]]; chk lexcold.5

# supval.1-supval.22 were written when `-` reached into a call's body. On a
# user function `-` now discards only the value the function returns (DD#55
# 2026-10-29), so on a void function, or on a capture that binds an `-> int`
# function's int, it has nothing to discard: SB4076. The ids that spelled one
# of those now pin the rejection; the rest keep their programs.
run_sash 'fn speak { if : { /bin/false }; echo hello }
- speak
echo after'
[[ $rc != 0 && -z $out && $err == *':2:1: error [SB4076]'* \
   && $err == *"function 'speak' returns nothing, so \`-\` has nothing to discard"* ]]; chk supval.1

SASH_CFLAGS=--no-taint run_sash 'fn speak { echo hello; /bin/false }
str x=$(- speak)
echo "[$x]"'
[[ $rc != 0 && -z $out && $err == *':2:7: error [SB4076]'* \
   && $err == *"function 'speak' returns nothing"* ]]; chk supval.2

SASH_CFLAGS=--no-taint run_sash 'fn speak { echo hello; /bin/false }
echo "[$(- speak)]"'
[[ $rc != 0 && -z $out && $err == *':2:6: error [SB4076]'* \
   && $err == *"function 'speak' returns nothing"* ]]; chk supval.3

run_sash 'fn count -> int { /bin/false; return 7 }
int n=$(- count)
echo "$n"'
[[ $rc != 0 && -z $out && $err == *':2:7: error [SB4076]'* \
   && $err == *"\`\$(count)\` binds the int that function 'count' returns"* \
   && $err == *'capture it without `-`'* ]]; chk supval.4

run_sash 'fn count -> int { /bin/false; return 7 }
int n=$(- count)
echo $((n + 1))'
[[ $rc != 0 && -z $out && $err == *':2:7: error [SB4076]'* \
   && $err == *"binds the int that function 'count' returns"* ]]; chk supval.5

SASH_CFLAGS=--no-taint run_sash 'fn boom { echo token; /bin/false }
fn use { echo "$1" }
str x=$(- use $(boom))
echo "[$x]"'
[[ $rc != 0 && -z $out && $err == *':3:7: error [SB4076]'* \
   && $err == *"function 'use' returns nothing"* ]]; chk migratea.58

# `-` discards only its own command's status, never that of a capture lifted
# from the command's operands (DD#55 2026-10-30), so fail's /bin/false aborts.
# supval.7, .8 and .18-.21 printed fail's output before that.
# Bypass taint only to reach these status/lowering checks (DD#127).
# migratea.59, .61 and .62 spelled this with `toupper`, `basename` and
# `strlen`, which return only their value: `-` on such a capture is SB4076
# now (journal 741), so they are retired. regex.sh's regexresult.27 keeps
# the claim for an in-process head that has a status to discard.
SASH_CFLAGS=--no-taint run_sash 'fn boom { echo token; /bin/false }
str x=$(- echo $(boom))
echo "[$x]"'
[[ $rc = 1 && -z $out && -z $err && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk migratea.60

run_sash 'fn descend -> int {
int n=$((${1:?}))
if (( n == 0 )) { /bin/false; return 7 }
int next=$((n - 1))
return $(- descend $next)
}
echo $(descend 2)'
[[ $rc != 0 && -z $out && $err == *':5:8: error [SB4076]'* \
   && $err == *"\`\$(descend …)\` binds the int that function 'descend' returns"* ]]; chk supval.9

# These four pinned the old suppressed self-tail loop, which no program can
# reach now: each spelling of it is SB4076.
run_sash 'fn descend -> int {
int n=$((${1:?}))
/bin/false
if (( n == 0 )) { return 7 }
int next=$((n - 1))
return $(- descend $next)
}
echo $(descend 2)'
[[ $rc != 0 && -z $out && $err == *':6:8: error [SB4076]'* \
   && $err == *"binds the int that function 'descend' returns"* ]]; chk supval.10

run_sash 'fn descend -> int {
int n=$((${1:?}))
if (( n == 0 )) { /bin/false; return 7 }
int next=$((n - 1))
return $(- descend $next)
}
echo $(- descend 10000)'
[[ $rc != 0 && -z $out && $err == *':5:8: error [SB4076]'* \
   && $err == *':7:6: error [SB4076]'* ]]; chk supval.11

run_sash 'fn descend -> int {
int n=$((${1:?}))
if (( n == 1 )) { /bin/false }
if (( n == 0 )) { return 7 }
int next=$((n - 1))
return $(- descend $next)
}
echo $(descend 2)'
[[ $rc != 0 && -z $out && $err == *':6:8: error [SB4076]'* \
   && $err == *"binds the int that function 'descend' returns"* ]]; chk supval.12

run_sash 'fn descend -> int {
int n=$((${1:?}))
if (( n == 0 )) { /bin/false; return 7 }
int next=$((n - 1))
return $(descend $next)
}
echo $(descend 2)'
[[ $rc = 1 && -z $out && -z $err && $rerr == *'command failed (exit 1)'* ]]; chk supval.13

SASH_CFLAGS=--no-taint run_sash 'fn zero { echo 0; /bin/false }
fn descend -> int {
int n=$((${1:?}))
if (( n == 0 )) { return 7 }
return $(- descend $(zero))
}
echo $(descend 1)'
[[ $rc != 0 && -z $out && $err == *':5:8: error [SB4076]'* \
   && $err == *"binds the int that function 'descend' returns"* ]]; chk supval.14

# A later prefix must not uncheck blocks emitted by an earlier capture. `safe`
# returns a status, so `- safe` is legal and discards it.
run_sash 'fn count -> int { if : { /bin/false }; return 7 }
fn safe { echo hello; return 1 }
int n=$(count)
- safe
echo "$n"'
[[ $rc = 1 && -z $out && -z $err && $rerr == *'command failed (exit 1)'* ]]; chk supval.15

SASH_CFLAGS=--no-taint run_sash 'fn speak { if : { /bin/false }; echo token }
fn safe { echo hello; return 1 }
str x=$(speak)
- safe
echo "$x"'
[[ $rc = 1 && -z $out && -z $err && $rerr == *'command failed (exit 1)'* ]]; chk supval.16

run_sash 'fn speak { echo hello; /bin/false }
- speak
/bin/false
echo after'
[[ $rc != 0 && -z $out && $err == *':2:1: error [SB4076]'* \
   && $err == *"function 'speak' returns nothing"* ]]; chk supval.17

SASH_CFLAGS=--no-taint run_sash 'fn boom { echo token; /bin/false }
str x=$(- /bin/echo $(boom))
echo "[$x]"'
[[ $rc = 1 && -z $out && -z $err && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk migratea.63

SASH_CFLAGS=--no-taint run_sash 'fn boom { if : { /bin/false }; echo token }
- /bin/echo $(boom)
echo after'
[[ $rc = 1 && -z $out && -z $err && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk migratea.64

SASH_CFLAGS=--no-taint run_sash 'fn speak { if : { /bin/false }; echo token }
str x=$(- speak 2>&1)
echo "[$x]"'
[[ $rc != 0 && -z $out && $err == *':2:9: error [SB4076]'* \
   && $err == *"function 'speak' returns nothing"* ]]; chk supval.22

# Prefix peeling must retain the sole-value position and structural gates.
run_sash 'echo $(- strlen)'
[[ $rc != 0 && -z $out && $err == *SB4045* && $err == *'expects 1 argument but got 0'* ]]; chk supval.23

run_sash '- toupper token'
[[ $rc != 0 && -z $out && $err == *SB5073* && $err == *'A bare statement would discard the value'* ]]; chk supval.24

run_sash 'str x=$(- toupper token; echo trailing); echo "$x"'
[[ $rc != 0 && -z $out && $err == *':1:7: error [SB5113] a capture holds one producer, not a statement list'* && $err != *SB5073* ]]; chk supval.25

# errmig.42 is retired (journal 752): validate now refuses any discarded
# status as a capture condition, with SB4025's own text and site, before the
# producer's kind is weighed. errmig.59 pins that.
run_sash 'fn speak { echo token }
if x=$(- speak) { echo "$x" }'
[[ $rc != 0 && -z $out && $(grep -cE 'SB[0-9]{4}' <<< "$err") = 1 \
   && $err == *':2:4: error [SB4025] an assignment captures a value, but a capture-condition needs a status or boolean'* \
   && $err == *'not a typed declaration, discarded status, value-only intrinsic'* ]]; chk errmig.59

# DD#139 retired supval.27, an `int` capture of a statement list: SB5113
# refuses the list (supval.25) before its result kind could be weighed.
run_sash 'fn safe { echo hello; return 1 }
int choose=1
if (( choose != 0 )) {
if (( choose != 0 )) { /bin/false }
} else { - safe }
echo after'
[[ $rc = 1 && -z $out && -z $err && $rerr == *'command failed (exit 1)'* ]]; chk supval.28

SASH_CFLAGS=--no-taint run_sash 'echo $(- getpid extra)'
[[ $rc != 0 && -z $out && $err == *SB4045* && $err == *'expects 0 arguments but got 1'* ]]; chk supval.29

SASH_CFLAGS=--no-taint run_sash 'echo $(- wait 1 2)'
[[ $rc != 0 && -z $out && $err == *SB4045* && $err == *'got 2'* ]]; chk supval.30

# supval.31 and supval.33 meet SB4076 as well since journal 741 (`status`
# returns only its value); each still pins its own SB5012. supval.32, a
# handled `$(- status)` that compiled, is retired: supval.44 pins the
# inverted contract.
run_sash 'echo $(- status)'
[[ $rc != 0 && -z $out && $err == *SB5012* ]]; chk supval.31

run_sash '- /bin/false; echo $(- status)'
[[ $rc != 0 && -z $out && $err == *SB5012* ]]; chk supval.33

# supval.36-supval.47: a builtin that returns only its value gives `-` nothing
# to discard in a capture, because the capture consumes that value (DD#55
# rule 2; journal 741). Each refusal is the program's only diagnostic,
# and each control (the same program without `-`) compiles. A builtin with a
# status of its own keeps `-`: `match` and `sub` (DD#132), `mkdtemp`, a bare
# `getenv` or `arg` (DD#101). The defaulted lookups are lookup.25/.26, and
# arity is checked first (supval.23, .29, .30).
run_sash 'int n=$(- strlen abc)
echo "$n"'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':1:9: error [SB4076] `strlen` returns only its value, which the capture consumes, so `-` has nothing to discard — use `$(strlen …)` without `-`'* ]]; chk supval.36

run_sash 'echo "[$(- toupper b)]"'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':1:10: error [SB4076] `toupper` returns only its value'* \
   && $err == *'use `$(toupper …)` without `-`'* ]]; chk supval.37

# ... a builtin that takes no argument is advised without `…`
run_sash 'echo $(- epochseconds)'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':1:8: error [SB4076] `epochseconds` returns only its value'* \
   && $err == *'use `$(epochseconds)` without `-`'* ]]; chk supval.38

# ... a capture nested in a call's argument
run_sash 'fn f { echo "<$1>" }
str x=$(f "$(- basename /a/b)")
echo "$x"'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':2:14: error [SB4076] `basename` returns only its value'* ]]; chk supval.39

# ... `join args` in a body (81.54 made that function variadic)
run_sash 'fn f { str s=$(- join args); echo "[$s]" }
f a b c'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':1:16: error [SB4076] `join` returns only its value'* ]]; chk supval.40

# ... the splats a for-loop iterates (peel.8 and peel.6 iterated these)
run_sash 'int n=0
for a in $(- argv) { _="${a:!}"; (( n += 1 )) }
echo "$n"' p q
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':2:12: error [SB4076] `argv` returns only its value'* \
   && $err == *'use `$(argv)` without `-`'* ]]; chk supval.41

run_sash 'map m=([b]=2 [a]=1)
for k in $(- keys m) { echo "$k" }'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':2:12: error [SB4076] `keys` returns only its value'* ]]; chk supval.42

# ... `wait`, whose value is the reaped pid (DD#126), and `status`, whose
#     value is the status being handled; the capture binds either one
#     (misc.sh's cap.99 spelled `$(- wait)`; supval.32 compiled `$(- status)`)
run_sash 'int w=$(- wait)
echo "$w"'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':1:9: error [SB4076] `wait` returns only its value'* \
   && $err == *'use `$(wait)` without `-`'* ]]; chk supval.43

run_sash 'if /bin/false { : } else { echo $(- status) }'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':1:35: error [SB4076] `status` returns only its value'* ]]; chk supval.44

# ... an array-literal element, which --no-taint does not change
SASH_CFLAGS=--no-taint run_sash 'array a=("$(- tolower B)" c)
echo "${a[0]}${a[1]}"'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':1:13: error [SB4076] `tolower` returns only its value'* ]]; chk supval.45

# ... interpolated into a string
run_sash 'str s="pre$(- strlen abcd)post"
echo "$s"'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':1:13: error [SB4076] `strlen` returns only its value'* ]]; chk supval.46

# ... a `[[ ]]` operand
run_sash 'if [[ $(- toupper b) == B ]] { echo y }'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':1:9: error [SB4076] `toupper` returns only its value'* ]]; chk supval.47

# dashxfer.1-dashxfer.9: `-` before `return`, `exit`, `fail`, `break` or
# `continue` has nothing to discard (DD#55; journal 741). A return hands its
# status to the caller, which may discard it at the call; exit and fail end
# the program; a loop transfer has no failure of its own. Each refusal is the
# program's only diagnostic, and each control (the same program without `-`)
# compiles.
run_sash 'fn f { echo a; - return }
f'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':1:16: error [SB4076] `-` has nothing to discard on `return` — a `return` hands its status to the caller, which may discard it at the call (`- f`). Drop the `-`'* ]]; chk dashxfer.1

run_sash 'fn f { - return 3 }
f || echo "s $?"'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':1:8: error [SB4076] `-` has nothing to discard on `return`'* ]]; chk dashxfer.2

# ... a return that forwards a call's status
run_sash 'fn g { return 4 }
fn f { echo a
- return g }
f || echo "s $?"'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':3:1: error [SB4076] `-` has nothing to discard on `return`'* ]]; chk dashxfer.3

run_sash '- exit; echo resumed'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':1:1: error [SB4076] `-` has nothing to discard on `exit` — it ends the program, and no prefix makes it resumable. Drop the `-`'* ]]; chk dashxfer.4

run_sash 'fn f { echo a; - fail 2 }
f'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':1:16: error [SB4076] `-` has nothing to discard on `fail` — it ends the program'* ]]; chk dashxfer.5

run_sash 'for x in a b { echo "$x"; - break }'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':1:27: error [SB4076] `-` has nothing to discard on `break` — a loop transfer has no failure of its own. Drop the `-`'* ]]; chk dashxfer.6

run_sash 'for x in a b { for y in c d { echo "$x$y"; - continue 2 } }'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':1:44: error [SB4076] `-` has nothing to discard on `continue`'* ]]; chk dashxfer.7

# ... in a handler
run_sash 'EXIT { echo bye; - exit 11 }
echo main'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':1:18: error [SB4076] `-` has nothing to discard on `exit`'* ]]; chk dashxfer.8

SASH_CFLAGS=--no-taint run_sash 'int n=0
while (( n < 3 )) { n+=1; - break 1 }
echo "$n"'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':2:27: error [SB4076] `-` has nothing to discard on `break`'* ]]; chk dashxfer.9

# dashcmp.2-dashcmp.9: `-` suppresses one command, so before a compound (an
# `if`, a loop) or a `[[ ]]` dispatch it is refused, naming where the `-`
# belongs (DD#55; journal 741). bng.26, termination.sh and pipe_functions.sh
# pin the spellings that used to compile. When the `{ }` group was retired,
# the `if` text gained the `cmd && { … }` block (dashcmp.8, was dashcmp.1) and
# a `- { … }` became the group's own SB4082 (dashcmp.9, was dashcmp.5).
run_sash '- if /bin/true { echo y }'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':1:1: error [SB4014] `-` suppresses one command, and an `if` (including a `cmd && { … }` / `cmd || { … }` block) is a compound — put the `-` on each command inside whose failure you mean to discard: `if … { - cmd }`'* ]]; chk dashcmp.8

run_sash '- for x in a b { echo "$x" }'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':1:1: error [SB4014] `-` suppresses one command, and a `for` loop is a compound'* \
   && $err == *'`for … { - cmd }`'* ]]; chk dashcmp.2

run_sash 'str x=b
- [[ $x == a { echo A } b { echo B } ]]'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':2:1: error [SB4014] `-` suppresses one command, and a `[[ ]]` dispatch is a compound'* \
   && $err == *'`[[ $x == pat { - cmd } ]]`'* ]]; chk dashcmp.3

# ... nested in other compounds
run_sash 'for x in a b { if /bin/true { - while /bin/false { echo "$x" } } }'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':1:31: error [SB4014] `-` suppresses one command, and a `while` loop is a compound'* ]]; chk dashcmp.4

# ... in handlers
run_sash 'echo main
EXIT { - { echo bye } }'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':2:10: error [SB4082] a `{ … }` group isn'\''t a sash command'* \
   && $err == *'put the `-` on each command whose failure you mean to discard'* ]]; chk dashcmp.9

run_sash 'echo main
ERR { - for x in a { echo "$x" } }'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':2:7: error [SB4014] `-` suppresses one command, and a `for` loop is a compound'* ]]; chk dashcmp.6

# ... a pipeline's last stage
run_sash '/bin/printf "a\nb\n" | - until ! readline x { echo "got ${x:!}" }
echo after'
[[ $rc != 0 && -z $out && $(grep -c 'error \[SB' <<< "$err") = 1 \
   && $err == *':1:24: error [SB4014] `-` suppresses one command, and an `until` loop is a compound'* ]]; chk dashcmp.7

run_sash 'if /bin/true { echo branch; }; echo "$?"'
[[ $rc != 0 && -z $out && $err == *SB5012* && $err == *'handling scope has ended'* ]]; chk diagmsg.2
# diagmsg.3-4 (a second read was "already consumed") retired in journal 751:
# a read no longer consumes; the status is gone after its statement (st.9).

# st.1-st.16: only a failure has a status (journal 751, DD#55). It is read
# first in the branch that handles the failure, and holds the failing
# command's own code; anywhere else the read is SB5012, with the reason.
run_sash 'if /bin/sh -c "exit 3" { echo wrong } else { echo "else $?" }
if /bin/sh -c "exit 4" { echo wrong } elif (( $? == 4 )) { echo "elif 4" }
/bin/sh -c "exit 5" || echo "or $?"
/bin/sh -c "exit 6" || { echo "block $?" }'
[[ $rc = 0 && $out = $'else 3\nelif 4\nor 5\nblock 6' && -z $err ]]; chk st.1

# an until body handles its condition's failure, on every pass
run_sash 'int n=0
fn ready { if (( n >= 2 )) { return 0 } else { return 5 } }
until ready { echo "until $?"; n=$(( n + 1 )) }
echo "n=$n"'
[[ $rc = 0 && $out = $'until 5\nuntil 5\nn=2' && -z $err ]]; chk st.2

# a read does not consume: the first statement may read it again
run_sash 'if /bin/sh -c "exit 3" { echo wrong } else { echo "$? $?" }'
[[ $rc = 0 && $out = '3 3' && -z $err ]]; chk st.3

# a branch that runs on success has no status to read
run_sash 'if /bin/true { echo $? }'
[[ $rc != 0 && -z $out && $err == *':1:21: error [SB5012]'* \
   && $err == *'runs only when its condition succeeds'* ]]; chk st.4

run_sash '/bin/true && echo $?'
[[ $rc != 0 && -z $out && $err == *':1:19: error [SB5012]'* \
   && $err == *'runs only when its condition succeeds'* ]]; chk st.5

# a capture condition is no exception (88.4 read 0 here)
run_sash 'if x=$(/bin/echo hi) { echo "status $?" }
attest x [[ -n $x ]]; /bin/echo "$x"'
[[ $rc != 0 && -z $out && $err == *':1:29: error [SB5012]'* \
   && $err == *'runs only when its condition succeeds'* ]]; chk st.6

# nor is `!`, whose branch runs when the command fails (88.15 read 0 here)
run_sash 'if ! x=$(/bin/sh -c "/bin/echo o; exit 7") { /bin/echo "neg $?" }
attest x [[ -n $x ]]; /bin/echo "x=[$x]"'
[[ $rc != 0 && -z $out && $err == *':1:56: error [SB5012]'* \
   && $err == *'under `!`, the condition succeeds when the command fails'* ]]; chk st.7

# a builtin's failure reports no status of its own
run_sash 'str v=a
if [[ $v == b ]] { echo wrong } else { echo $? }'
[[ $rc != 0 && -z $out && $err == *':2:45: error [SB5012]'* \
   && $err == *'may report no status of its own'* ]]; chk st.8

# the status does not outlive the statement that first reads it
# (diagmsg.3-4 called the second read "already consumed")
run_sash 'if /bin/sh -c "exit 3" { echo wrong } else {
    echo first
    echo $?
}'
[[ $rc != 0 && -z $out && $err == *':3:10: error [SB5012]'* \
   && $err == *'does not carry past the statement that set it'* ]]; chk st.9

# nor does a success's (nonvoid.3 read it after an unhandled call)
run_sash '/bin/true
echo "st $?"'
[[ $rc != 0 && -z $out && $err == *':2:6: error [SB5012]'* \
   && $err == *'does not carry past the statement that set it'* ]]; chk st.10

# every command that can fail must report: here the `[[ ]]` side of `&&`
run_sash 'str v=a
if /bin/true && [[ $v == b ]] { echo wrong } else { echo $? }'
[[ $rc != 0 && -z $out && $err == *':2:58: error [SB5012]'* \
   && $err == *'may report no status of its own'* ]]; chk st.11

# `!` turns an external's success into the failure, which has no code
run_sash 'if ! /bin/true { echo wrong } else { echo $? }'
[[ $rc != 0 && -z $out && $err == *':1:43: error [SB5012]'* \
   && $err == *'may report no status of its own'* ]]; chk st.12

# a lookup is a builtin: its miss has no code either
run_sash 'if x=$(getenv SASH_SPEC_UNSET) { echo wrong } else { echo "$? [${x:!}]" }'
[[ $rc != 0 && -z $out && $err == *':1:59: error [SB5012]'* \
   && $err == *'may report no status of its own'* ]]; chk st.13

# a loop inside the handler repeats the read
run_sash 'if /bin/false { echo wrong } else {
    for x in a b { echo "$x $?" }
}'
[[ $rc != 0 && -z $out && $err == *':2:25: error [SB5012]'* \
   && $err == *'a loop repeats this position'* ]]; chk st.14

# a later read neither handles a lookup nor sees its status (lookup.55-56
# asserted SB4018 here: the read is refused on its own now)
run_sash 'x=$(getenv SASH_SPEC_SET); int code=$?; echo "${x:!}:$code"'
[[ $rc != 0 && -z $out && $err == *':1:37: error [SB5012]'* \
   && $err == *'does not carry past the statement that set it'* ]]; chk st.15

run_sash 'x=$(arg 1); int code=$?; echo "${x:!}:$code"' alpha
[[ $rc != 0 && -z $out && $err == *':1:22: error [SB5012]'* \
   && $err == *'does not carry past the statement that set it'* ]]; chk st.16

# DD101: lookup.27 now pins rejection of a consumed, source-discarded lookup.

# nonvoid.1-nonvoid.24: a non-void function's answer is handled or discarded
# (batch-531 B15; DD#55 2026-10-29 and 2026-10-30). A status function's call
# is handled by a condition or `||`, or discarded with `-`; as a bare
# statement, a list tail, a background job or a capture it is SB4016,
# wherever it appears. A function whose only exits are `return 0`, a bare
# `return`, falling off the end or a self-tail call is void, so `-` on it is
# SB4076. `return g` takes g's class, and the last definition of a name
# decides it, in any textual order.
run_sash 'fn f { return 3 }
f
echo after'
[[ $rc != 0 && -z $out && $err == *':2:1: error [SB4016]'* \
   && $err == *"function 'f' returns a status — handle it with"* ]]; chk nonvoid.1

# the tail of a list is not handled: its status is the statement's
run_sash 'fn f { return 3 }
/bin/true && f
echo after'
[[ $rc != 0 && -z $out && $err == *':2:14: error [SB4016]'* ]]; chk nonvoid.2

# nonvoid.3 (reading `$?` afterwards does not handle it) retired in journal
# 751: that read is refused on its own (st.10).

# inside a function body (g itself falls off the end, so it is void)
run_sash 'fn f { return 3 }
fn g { f }
g
echo after'
[[ $rc != 0 && -z $out && $err == *':2:8: error [SB4016]'* \
   && $err != *':3:1:'* ]]; chk nonvoid.4

run_sash 'fn s { return 3 }
EXIT { s }
echo after'
[[ $rc != 0 && -z $out && $err == *':2:8: error [SB4016]'* ]]; chk h128.nonvoid.5

run_sash 'fn f { return 3 }
f &
- wait
echo after'
[[ $rc != 0 && -z $out && $err == *':2:1: error [SB4016]'* ]]; chk nonvoid.6

# a tail call is status-transparent: b returns a's status
run_sash 'fn a { return 3 }
fn b { return a }
b || echo caught
b
echo after'
[[ $rc != 0 && -z $out && $err == *':4:1: error [SB4016]'* \
   && $err == *"function 'b' returns a status"* && $err != *':3:1:'* ]]; chk nonvoid.7

# A call after the duplicate does not turn it into a replacement.
run_sash 'fn f { echo one }
fn f { return 3 }
f
echo after'
[[ $rc != 0 && -z $out && $err == *':2:1: error [SB5109]'* &&
   $err == *'duplicate function definition `f`'* && $err != *SB4016* ]]; chk fnuniq.14

# b is defined after the body that calls it
run_sash 'fn a { b }
fn b -> int { return 7 }
echo after'
[[ $rc != 0 && -z $out && $err == *':1:8: error [SB4016]'* \
   && $err == *"function 'b' returns an int"* ]]; chk nonvoid.9

# a capture binds the output, so the status has nowhere to go
run_sash 'fn f { echo out; return 3 }
x=$(f)
echo "[$x]"'
[[ $rc != 0 && -z $out && $err == *':2:3: error [SB4016]'* \
   && $err == *"which a capture cannot handle — discard it with \`\$(- f)\`"* ]]; chk nonvoid.10

run_sash 'fn f { echo "$1 $2"; return 3 }
x=$(f one two)
echo "[$x]"'
[[ $rc != 0 && -z $out && $err == *':2:3: error [SB4016]'* \
   && $err == *"discard it with \`\$(- f …)\`"* ]]; chk nonvoid.11

# a statement's `-` does not reach a capture among its arguments
run_sash 'fn f { echo out; return 3 }
- /bin/echo $(f)
echo after'
[[ $rc != 0 && -z $out && $err == *':2:13: error [SB4016]'* ]]; chk nonvoid.12

run_sash 'fn f { echo out; return 3 }
if [[ $(f) == out ]] { echo eq }
echo after'
[[ $rc != 0 && -z $out && $err == *':2:7: error [SB4016]'* ]]; chk nonvoid.13

# a redirected capture body is a statement, and gets the statement's error
SASH_CFLAGS=--no-taint run_sash 'fn s { echo x; return 3 }
str y=$(s 2>&1)
echo "[$y]"'
[[ $rc != 0 && -z $out && $err == *':2:9: error [SB4016]'* ]]; chk nonvoid.14

# A predicate capture consumes the returned status, retaining false-path text.
run_sash 'fn f { echo out; return 3 }
if x=$(f) { echo "yes [$x]" } else { echo "no [$x]" }'
[[ $rc = 0 && $out = 'no [out]' && -z $err && -z $rerr ]]; chk errmig.43

# Void forwarding cannot supply an integer result.
run_sash 'fn g { echo g }
fn f -> int { return g }
int n=$(( f ))
echo "[$n]"'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *"return producer supplies void"* ]]; chk migrateb.4

# ... and makes a status function void
run_sash 'fn d { echo d }
fn c { return d }
- c
echo after'
[[ $rc != 0 && -z $out && $err == *':3:1: error [SB4076]'* \
   && $err == *"function 'c' returns nothing"* ]]; chk nonvoid.17

SASH_CFLAGS=--no-taint run_sash 'fn v { echo x }
str y=$(- v 2>&1)
echo "[$y]"'
[[ $rc != 0 && -z $out && $err == *':2:9: error [SB4076]'* \
   && $err == *"function 'v' returns nothing"* ]]; chk nonvoid.18

run_sash 'fn f { return 3 }
fn f { echo two }
f
echo after'
[[ $rc != 0 && -z $out && $err == *':2:1: error [SB5109]'* &&
   $err == *'duplicate function definition `f`'* ]]; chk fnuniq.15

# nonvoid.20-nonvoid.24 are accepted.
# `return 0` on one path and an int call on the other is an int function
run_sash 'str v=y
fn g -> int { return 7 }
fn f -> int {
    if [[ $v == x ]] { return 0 }
    return g
}
int n=$(( f ))
echo "after $n"'
[[ $rc = 0 && $out = 'after 7' && -z $err && -z $rerr ]]; chk nonvoid.20

run_sash 'fn f { return 3 }
f && echo yes
f || echo caught
echo after'
[[ $rc = 0 && $out = $'caught\nafter' && -z $err && -z $rerr ]]; chk nonvoid.21

run_sash 'fn f { echo out; return 3 }
x=$(- f)
echo "[$x]"'
[[ $rc = 0 && $out = '[out]' && -z $err && -z $rerr ]]; chk nonvoid.22

run_sash 'fn s { echo x; return 3 }
str y=$(- s 2>&1)
echo "[${y:!}]"'
[[ $rc = 0 && $out = '[x]' && -z $err && -z $rerr ]]; chk nonvoid.23

# a stage or a job is a process, whose own status `-` discards, void or not
run_sash 'fn v { echo v }
fn s { echo s; return 3 }
- v &
- wait
- s &
- wait
- v | /bin/cat
- s | /bin/cat
echo after'
[[ $rc = 0 && $out = $'v\ns\nv\ns\nafter' && -z $err && -z $rerr ]]; chk nonvoid.24

# DD86: duplicates reject before result-kind analysis can choose a definition.
run_sash 'fn f -> int { return 3 }
f
fn f { echo two }
echo after'
[[ $rc != 0 && -z $out && $err == *':3:1: error [SB5109]'* &&
   $err == *'duplicate function definition `f`'* && $err == *'first defined at 1:1'* &&
   $err != *SB4016* ]]; chk fnuniq.1

run_sash 'fn f -> int { return 3 }
fn g { f }
g
fn f { echo two }
echo after'
[[ $rc != 0 && -z $out && $err == *':4:1: error [SB5109]'* &&
   $err == *'duplicate function definition `f`'* && $err == *'first defined at 1:1'* &&
   $err != *SB4016* ]]; chk fnuniq.2

run_sash 'fn f { return 3 }
f
fn f { echo two }
echo after'
[[ $rc != 0 && -z $out && $err == *':3:1: error [SB5109]'* &&
   $err == *'duplicate function definition `f`'* && $err != *SB4016* ]]; chk fnuniq.3

run_sash 'fn f { echo one }
f
fn f -> int { return 3 }
echo after'
[[ $rc != 0 && -z $out && $err == *':3:1: error [SB5109]'* &&
   $err == *'duplicate function definition `f`'* ]]; chk fnuniq.4

run_sash 'fn f { echo one }
f
fn f { return 3 }
echo after'
[[ $rc != 0 && -z $out && $err == *':3:1: error [SB5109]'* &&
   $err == *'duplicate function definition `f`'* ]]; chk fnuniq.5

# noreach.1-noreach.17: `-` discards only the status of its own command or
# call (DD#55 2026-10-30). It does not reach into a user function's body,
# which is checked like any other body, or into a capture or call lifted from
# the command's operands, so each /bin/false below aborts; every one of them
# but noreach.17 printed and carried on before that. noreach.2 is the
# control: the status that f returns is still discarded. An external's output
# is tainted, so the ids that capture one directly compile with --no-taint.

# noreach.1 the called function's body
run_sash 'fn f { /bin/false; echo x; return 1 }
- f
echo done'
[[ $rc = 1 && -z $out && -z $err && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk noreach.1

# noreach.2 control: the returned status is what `-` discards
run_sash 'fn f { echo x; return 1 }
- f
echo done'
[[ $rc = 0 && $out = $'x\ndone' && -z $err && -z $rerr ]]; chk noreach.2

# noreach.3 an int function's body
run_sash 'fn f -> int { /bin/false; return 7 }
- f
echo done'
[[ $rc = 1 && -z $out && -z $err && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk noreach.3

# noreach.4 a background job's body: the child aborts, and waitstatus says so
run_sash 'fn f { echo x; /bin/false; echo y; return 1 }
- f &
- wait
int s=$(waitstatus)
echo "s=$s"'
[[ $rc = 0 && $out = $'x\ns=1' && -z $err && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk noreach.4

# noreach.5 a suppressed capture of a status function
run_sash 'fn f { /bin/false; echo tok; return 1 }
str x=$(- f)
echo "[${x:!}]"'
[[ $rc = 1 && -z $out && -z $err && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk noreach.5

# noreach.6 a function stage of a capture condition: the stage fails, so the
# condition is false
SASH_CFLAGS=--no-taint run_sash 'fn f { /bin/false; echo inf }
if x=$(f | /bin/cat) { echo "yes [$x]" } else { echo no }
echo done'
[[ $rc = 0 && $out = $'no\ndone' && -z $err && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk noreach.6

# noreach.7 an external command's operand capture
SASH_CFLAGS=--no-taint run_sash '- /bin/echo "$(/bin/false)"
echo done'
[[ $rc = 1 && -z $out && -z $err && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk noreach.7

# noreach.8 a builtin's operand capture
SASH_CFLAGS=--no-taint run_sash '- echo "$(/bin/false)"
echo done'
[[ $rc = 1 && -z $out && -z $err && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk noreach.8

# noreach.9 an operand capture of a suppressed capture's command
SASH_CFLAGS=--no-taint run_sash 'str x=$(- /bin/echo "$(/bin/false)")
echo "[$x] done"'
[[ $rc = 1 && -z $out && -z $err && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk noreach.9

# noreach.10 a function captured as an operand
SASH_CFLAGS=--no-taint run_sash 'fn g { /bin/false; echo x }
- echo $(g)
echo done'
[[ $rc = 1 && -z $out && -z $err && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk noreach.10

# noreach.11 a `[[ ]]` operand capture
SASH_CFLAGS=--no-taint run_sash '- [[ $(/bin/false) == x ]]
echo after'
[[ $rc = 1 && -z $out && -z $err && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk noreach.11

# noreach.12 an intrinsic's argument capture. (It was `$(- strlen …)`; since
#            journal 741 that `-` is SB4076, because `strlen` returns only
#            its value. A bare `getenv` has a presence status to discard,
#            DD#101.)
SASH_CFLAGS=--no-taint run_sash 'str x=$(- getenv "$(/bin/false)")
echo "[$x]"'
[[ $rc = 1 && -z $out && -z $err && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk noreach.12

# noreach.13 a stage's operand capture in a capture condition
SASH_CFLAGS=--no-taint run_sash 'if x=$(/bin/echo $(/bin/false) | /bin/cat) { echo "yes [$x]" } else { echo no }
echo done'
[[ $rc = 0 && $out = $'no\ndone' && -z $err && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk noreach.13

# noreach.14 is retired (journal 753). It pinned a capture in an arithmetic
# test's operand under a `-` that reached the test through its list, and its
# last vehicle, an assignment head's `-`, is SB4076 now (55.210). A `-` belongs
# to the command it stands before, so no route to that operand is left.

# noreach.15 an int call assigned in an arithmetic statement
run_sash 'fn h -> int { /bin/false; return 3 }
int n=0
(( n = (h) ))
echo "after $n"'
[[ $rc = 1 && -z $out && -z $err && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk noreach.15

# noreach.16 an int call as an arithmetic condition's operand
run_sash 'fn h -> int { /bin/false; return 3 }
if (( (h) != 0 )) { echo yes }
echo after'
[[ $rc = 1 && -z $out && -z $err && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk noreach.16

# noreach.17 a capture condition's operand capture, lifted out of a single
# command (batch-531 B76's shape): the condition consumes /bin/echo's status
# only. Unlike noreach.13's stage, the capture runs in the main process. A
# control: the port's base (1309385) aborted here too, while the batch-531
# branch's hunks H234/H235 (dropped) printed "yes [F]" and carried on.
SASH_CFLAGS=--no-taint run_sash 'fn f { /bin/false; echo F }
if x=$(/bin/echo $(f)) { echo "yes [$x]" } else { echo no }
echo done'
[[ $rc = 1 && -z $out && -z $err && $rerr == *'/bin/false: command failed (exit 1)'* ]]; chk noreach.17

# 55.145-55.147 are retired (journal 752). They pinned batch-531 B84: under a
# statement head's `-` over a `||` list, the right operand ran unchecked and
# `||`'s top-level reset to 0 hid its failure. A command head's list is SB4084
# now (55.189), since the `-` leaves `||` no status to test.
#
# 55.197-55.201: a `||` right side whose status is discarded still ends the
# program with that status, as a lone `- /bin/false` does (DD#126). On the
# operand route, `a || - b`, the reset ran after b and turned its discarded
# failure into 0; it now runs before b, so b's own status is the result and
# an operand that sets none (`- wait`) still clears the left failure. 55.200,
# B84's last route, an assignment head's `-` over the whole list, is retired
# (journal 753): that `-` is SB4076 now (55.210). 55.201 holds the controls.
#
# 55.197 an external right side's own status, not the left side's 1
run_sash '/bin/false || - /bin/sh -c "exit 3"'
[[ $rc = 3 && -z $out && -z $err && -z $rerr ]]; chk 55.197

# 55.198 a status function's returned 1 as the right side
run_sash 'fn f { /bin/echo in; return 1 }
/bin/false || - f'
[[ $rc = 1 && $out = in && -z $err && -z $rerr ]]; chk 55.198

# 55.199 the same list in a background job: `$(waitstatus)` read 0
run_sash '/bin/false || - /bin/sh -c "exit 3" &
- wait
int s=$(waitstatus)
echo "s=$s"'
[[ $rc = 0 && $out = s=3 && -z $err && -z $rerr ]]; chk 55.199

# 55.201 right sides that succeed, do not run, or set no status exit 0
bad=0
for source in '/bin/false || - /bin/true' '/bin/true || - /bin/false' \
    $'/bin/true &\n/bin/false || - wait'; do
    SASH_CFLAGS=--no-taint run_sash "$source"
    [[ $rc = 0 && -z $out && -z $err && -z $rerr ]] || bad=1
done
[[ $bad = 0 ]]; chk 55.201

# 55.148-55.150: a pipeline whose every stage is `-` leaves a discarded status,
# as a lone `- cmd` does (55.15), so a later `$?` is SB5012's discarded
# refusal. The aggregate covers only unsuppressed stages, and with none left
# the read compiled and saw a 0 nothing produced. 55.150 is the control: a
# partial pipeline keeps its aggregate, and an all-suppressed one stays legal.
#
# 55.148 at top level, including three stages and a redirected stage
bad=0
for flags in '' --no-taint --no-taint-cst; do
    for source in $'- /bin/sh -c "exit 4" | - /bin/cat\necho "st=$?"' \
        $'- /bin/echo a | - /bin/cat | - /bin/cat\necho "st=$?"' \
        $'- /bin/sh -c "exit 4" >/dev/null | - /bin/cat\necho "st=$?"'; do
        SASH_CFLAGS="$flags" run_sash "$source"
        [[ $rc != 0 && -z $out && $err == *':2:6: error [SB5012]'* \
            && $err == *'explicitly discarded'* ]] || bad=1
    done
done
[[ $bad = 0 ]]; chk 55.148

# 55.149 forwarded by `return $?` from a function body
bad=0
for flags in '' --no-taint --no-taint-cst; do
    SASH_CFLAGS="$flags" run_sash $'fn f { - /bin/false | - /bin/false; return $? }\n- f'
    [[ $rc != 0 && -z $out && $err == *':1:44: error [SB5012]'* \
        && $err == *'explicitly discarded'* ]] || bad=1
done
[[ $bad = 0 ]]; chk 55.149

# 55.150 the handled branch reads the unsuppressed stage's 3, not the
# suppressed stage's 4
bad=0
for flags in '' --no-taint --no-taint-cst; do
    SASH_CFLAGS="$flags" run_sash '- /bin/sh -c "exit 4" | /bin/cat
if - /bin/sh -c "exit 4" | /bin/sh -c "/bin/cat; exit 3" { echo yes } else { echo "st=$?" }
- /bin/echo a | - /bin/cat
echo done'
    [[ $rc = 0 && $out = $'st=3\na\ndone' && -z $err && -z $rerr ]] || bad=1
done
[[ $bad = 0 ]]; chk 55.150

# --- DD#130: an attached redirect's open failure is handled exactly when
# its instruction's own result is -- in a condition, under `-`, as a caught
# list's right side, as a capture-condition's producer, or forwarded by
# `return`. Each of these used to abort while the same command's ordinary
# failure was handled. The body never runs, nothing reaches the original
# stdout, and suppression still stops at a called body (55.163/55.164).

# 55.151 `-` on an external
run_sash '- /bin/echo hi > /nonexistent_dir_55/f
echo after'
[[ $rc = 0 && $out = "after" && -z $err && -z $rerr ]]; chk 55.151

# 55.152 `-` on readline: the read never runs, so the target keeps its value
run_sash 'str v=old
echo "$v" > /dev/null
- readline v < /nonexistent_dir_55/f
echo "after:[${v:!}]"'
[[ $rc = 0 && $out = "after:[old]" && -z $err && -z $rerr ]]; chk 55.152

# 55.153 `-` on a status function call
run_sash 'fn f { return /bin/true }
- f > /nonexistent_dir_55/f
echo after'
[[ $rc = 0 && $out = "after" && -z $err && -z $rerr ]]; chk 55.153

# 55.154 `-` on `:`
run_sash '- : > /nonexistent_dir_55/f
echo after'
[[ $rc = 0 && $out = "after" && -z $err && -z $rerr ]]; chk 55.154

# 55.155 the right side of a caught `&&` list, in `if` and in `while`
run_sash 'if /bin/true && /bin/true > /nonexistent_dir_55/f { echo y } else { echo n }
while /bin/true && /bin/true > /nonexistent_dir_55/f { echo body; break }
echo after'
[[ $rc = 0 && $out = $'n\nafter' && -z $err && -z $rerr ]]; chk 55.155

# 55.156 a capture-condition's external producer
run_sash 'if x=$(/bin/echo hi 2>/nonexistent_dir_55/f) { echo "y:${x:!}" } else { echo "n:$?" }
echo after'
[[ $rc = 0 && $out = $'n:1\nafter' && -z $err && -z $rerr ]]; chk 55.156

# 55.157 ... and a named predicate producer (DD#88): false with status 1, as
# `if pred 2>missing` is; this attempt's empty output replaces the old value
run_sash 'fn pred { echo hi; return /bin/true }
ERR { echo "ERR:$?"; exit 31 }
str target=old
echo "$target" > /dev/null
if target=$(pred 2>/nonexistent_dir_55/f) { echo "y:[${target:!}]" } else { echo "n:$?:[${target:!}]" }
echo done'
[[ $rc = 0 && $out = $'n:1:[]\ndone' && -z $err && -z $rerr ]]; chk 55.157

# 55.158 `-` inside a capture discards the producer's failure; its output is
# what it wrote, which is nothing
run_sash 'str x=$(- /bin/echo hi 2>/nonexistent_dir_55/f)
echo "x=[${x:!}]"'
[[ $rc = 0 && $out = "x=[]" && -z $err && -z $rerr ]]; chk 55.158

# 55.159 `return` forwards an external's setup failure as its status (DD#74)
run_sash 'fn forward { return /bin/echo wrong >/nonexistent_dir_55/f }
ERR { echo "ERR:$?"; exit 31 }
if forward { echo wrong } else { echo "forwarded:$?" }
echo done'
[[ $rc = 0 && $out = $'forwarded:1\ndone' && -z $err && -z $rerr ]]; chk 55.159

# 55.160 ... and `return exec`: the redirect fails before any replacement
run_sash 'fn forward { return exec /bin/echo wrong >/nonexistent_dir_55/f }
ERR { echo "ERR:$?"; exit 31 }
if forward { echo wrong } else { echo "forwarded:$?" }
echo done'
[[ $rc = 0 && $out = $'forwarded:1\ndone' && -z $err && -z $rerr ]]; chk 55.160

# 55.161 the forwarded failure meets negation, `||` and `-` like any status
run_sash 'fn forward { return exec /bin/echo wrong >/nonexistent_dir_55/f }
ERR { echo "ERR:$?"; exit 31 }
if ! forward { echo neg } else { echo wrong }
forward || echo "or:$?"
- forward
echo done'
[[ $rc = 0 && $out = $'neg\nor:1\ndone' && -z $err && -z $rerr ]]; chk 55.161

# 55.162 setup stops at the failure: the earlier target was created and
# stays, the later one is never opened, and stdout is restored
rm -f first_55_162 later_55_162
run_sash 'fn forward { return /bin/echo wrong >first_55_162 2>/nonexistent_dir_55/f 3>later_55_162 }
if forward { echo wrong } else { echo "forwarded:$?" }
echo done'
[[ $rc = 0 && $out = $'forwarded:1\ndone' && -z $err && -z $rerr \
   && -e first_55_162 && ! -s first_55_162 && ! -e later_55_162 ]]; chk 55.162

# 55.163 REGRESSION GUARD: `-` handles the call's own result, not a failure
# inside the called body
run_sash 'fn f { /bin/true > /nonexistent_dir_55/f; return /bin/true }
- f
echo after'
[[ $rc = 1 && -z $out && -z $err \
   && $rerr == *"test_bin: /nonexistent_dir_55/f: No such file or directory"* ]]; chk 55.163

# 55.164 REGRESSION GUARD: ... nor does a capture-condition
run_sash 'fn f { /bin/true > /nonexistent_dir_55/f; echo hi; return /bin/true }
if x=$(f) { echo "y:${x:!}" } else { echo "n:$?" }
echo after'
[[ $rc = 1 && -z $out && -z $err \
   && $rerr == *"test_bin: /nonexistent_dir_55/f: No such file or directory"* ]]; chk 55.164

# 55.165 REGRESSION GUARD: an unhandled list's right side still aborts
run_sash '/bin/false || /bin/true > /nonexistent_dir_55/f
echo after'
[[ $rc = 1 && -z $out && -z $err \
   && $rerr == *"test_bin: /nonexistent_dir_55/f: No such file or directory"* ]]; chk 55.165

# 55.166 REGRESSION GUARD: an unhandled capture still aborts before assignment
run_sash 'str x=$(/bin/echo hi 2>/nonexistent_dir_55/f)
echo "x=[${x:!}]"'
[[ $rc = 1 && -z $out && -z $err \
   && $rerr == *"test_bin: /nonexistent_dir_55/f: No such file or directory"* ]]; chk 55.166

# 55.167 REGRESSION GUARD: a forwarded target's own evaluation failure is not
# the producer's result, and is not forwarded
run_sash 'str e=""
fn forward { return /bin/echo hi > ${e:?emptytarget} }
ERR { echo "ERR:$?"; exit 31 }
if forward { echo wrong } else { echo "forwarded:$?" }
echo done'
[[ $rc = 31 && $out = "ERR:1" && -z $err && $rerr == *"test_bin: emptytarget" ]]; chk 55.167

# 55.168 REGRESSION GUARD: an actual replacement failure stays terminal under
# forwarding -- a failed execve is 127 ...
run_sash_vanish 'fn forward { return exec SPEC_VANISH_CMD >/dev/null }
ERR { echo "ERR:$?"; exit 31 }
if forward { echo wrong } else { echo "forwarded:$?" }
echo done'
[[ $rc = 31 && $out = "ERR:127" && -z $err \
   && $rerr == *": No such file or directory" ]]; chk 55.168

# 55.169 ... and an argv NUL is 1
run_sash 'str p=$(/usr/bin/printf "a\000b")
attest p [[ -n $p ]]
fn forward { return exec /bin/echo ${p:?e} >/dev/null }
ERR { echo "ERR:$?"; exit 31 }
if forward { echo wrong } else { echo "forwarded:$?" }
echo done'
[[ $rc = 31 && $out = "ERR:1" && -z $err \
   && $rerr == *"test_bin: argument contains a NUL byte and would be truncated at exec" ]]; chk 55.169

# --- Runtime path operands report their own errno. A path that cannot fit
# PATH_MAX and an empty cd operand reported "error 0"; an embedded NUL
# silently acted on the prefix before it.
long_55=$(printf 'a%.0s' {1..4100})

# 55.170 a too-long dynamic redirect target
run_sash "str p=/tmp/$long_55
/bin/true > \${p:?empty}
echo after"
[[ $rc = 1 && -z $out && -z $err && $rerr == *": File name too long" ]]; chk 55.170

# 55.171 a too-long cd operand
run_sash "cd /tmp/$long_55
echo after"
[[ $rc = 1 && -z $out && -z $err \
   && $rerr == *"test_bin: cd: /tmp/aaa"*"a: File name too long" ]]; chk 55.171

# 55.172 an empty cd operand is ENOENT, as chdir("") is
run_sash 'str d=""
cd "$d"
echo after'
[[ $rc = 1 && -z $out && -z $err \
   && $rerr = "./test_bin: cd: No such file or directory" ]]; chk 55.172

# 55.173 a NUL in a redirect target is EINVAL; its prefix is never created
rm -f nul_55_173
run_sash 'str p=$(/usr/bin/printf "nul_55_173\000y")
attest p [[ -n $p ]]
/bin/true > ${p:?empty}
echo after'
[[ $rc = 1 && -z $out && -z $err && $rerr == *": Invalid argument" \
   && ! -e nul_55_173 ]]; chk 55.173

# 55.174 a NUL in a cd operand is EINVAL; cd does not move to its prefix
run_sash 'str p=$(/usr/bin/printf "/\000y")
attest p [[ -n $p ]]
cd ${p:?empty}
/bin/pwd'
[[ $rc = 1 && -z $out && -z $err && $rerr == *": Invalid argument" ]]; chk 55.174

# 55.175 an inherited ignored SIGCHLD is reset at startup: the kernel would
# reap every child itself, and the wait used to report a fabricated 127
run_sash_under '/bin/sh -c "exit 3" || echo "st:$?"
echo done' bash -c 'trap "" CHLD; exec "$@"' _
[[ $rc = 0 && $out = $'st:3\ndone' && -z $err && -z $rerr ]]; chk 55.175

# 55.176 a failed wait is fatal, like a failed fork: the child's verdict is
# unknown, so `||` must not see one; ERR runs once with status 1
run_sash_under 'ERR { - echo "ERR:$(status)" }
/bin/true || echo "st:$?"
echo after' strace -qq -o fault.log -e inject=wait4:error=EINVAL:when=1
[[ $rc = 1 && $out = "ERR:1" && -z $err \
   && $rerr = './test_bin: wait: Invalid argument' ]] \
   && grep -q '^wait4(.*EINVAL.*INJECTED' fault.log; chk 55.176

# --- The same rule through a bracketed redirect scope: a target with an
# executable index opens after argument preparation, in its own scope, and
# `-` and capture-conditions handle that scope's failure too.
scope_55='array a=(/nonexistent_dir_55/f)
int i=0
'

# 55.177 `-` on an external
run_sash "$scope_55"'- /bin/echo hi > ${a[$((i))]:?e}
echo after'
[[ $rc = 0 && $out = "after" && -z $err && -z $rerr ]]; chk 55.177

# 55.178 `-` on echo
run_sash "$scope_55"'- echo hi > ${a[$((i))]:?e}
echo after'
[[ $rc = 0 && $out = "after" && -z $err && -z $rerr ]]; chk 55.178

# 55.179 `-` on read: the array keeps its old element
run_sash "$scope_55"'array b=(old)
- read b < ${a[$((i))]:?e}
echo "after:$(len b)"'
[[ $rc = 0 && $out = "after:1" && -z $err && -z $rerr ]]; chk 55.179

# 55.180 `-` on readline: the target keeps its value
run_sash "$scope_55"'str v=old
echo "$v" > /dev/null
- readline v < ${a[$((i))]:?e}
echo "after:[${v:!}]"'
[[ $rc = 0 && $out = "after:[old]" && -z $err && -z $rerr ]]; chk 55.180

# 55.181 `-` on an fd-only exec
run_sash "$scope_55"'- exec 3>${a[$((i))]:?e}
echo after'
[[ $rc = 0 && $out = "after" && -z $err && -z $rerr ]]; chk 55.181

# 55.182 a capture-condition's producer
run_sash "$scope_55"'if x=$(/bin/echo hi 2>${a[$((i))]:?e}) { echo "y:${x:!}" } else { echo "n:$?" }
echo after'
[[ $rc = 0 && $out = $'n:1\nafter' && -z $err && -z $rerr ]]; chk 55.182

# 55.183 `-` inside a capture
run_sash "$scope_55"'str x=$(- /bin/echo hi 2>${a[$((i))]:?e})
echo "x=[${x:!}]"'
[[ $rc = 0 && $out = "x=[]" && -z $err && -z $rerr ]]; chk 55.183

# 55.184 `-` on `:`
run_sash "$scope_55"'- : > ${a[$((i))]:?e}
echo after'
[[ $rc = 0 && $out = "after" && -z $err && -z $rerr ]]; chk 55.184

# 55.185 REGRESSION GUARD: a bare scoped open failure still aborts
run_sash "$scope_55"'/bin/echo hi > ${a[$((i))]:?e}
echo after'
[[ $rc = 1 && -z $out && -z $err \
   && $rerr == *"test_bin: /nonexistent_dir_55/f: No such file or directory"* ]]; chk 55.185

# relex.1-relex.11: text re-parsed out of a quoted capture, a subscript index
# or a sed field reports its real source position (batch-531 B3: each re-parse
# used to number from the start of its own substring), and a fatal its
# sub-scanner raises is reported rather than dropped (B61). The lexer's
# `Origin` carries the substring's position into the sub-scanner; see the
# DD#114 and DD#115 addenda. Each faulty construct sits below line 1, where a
# substring-relative position cannot coincide with the real one. relex.22 and
# relex.23 respell relex.2 and relex.4, whose two-line captures were statement
# lists: DD#139 refuses those, so a pipeline now spans the line break.

# relex.1 a quoted capture: `$HOME` is at 3:18, not the substring's 1:6
run_sash 'echo start
echo start
   echo "[$(echo $HOME)]"'
[[ $rc != 0 && -z $out && $err == *':3:18: error [SB5018]'* ]]; chk relex.1

# relex.22 the capture spans a line break: its second line is source line 3
run_sash 'echo start
echo "[$(echo a |
  /bin/echo $HOME)]"'
[[ $rc != 0 && -z $out && $err == *':3:13: error [SB5018]'* ]]; chk relex.22

# relex.3 a capture inside a subscript index, which is re-parsed on its own
run_sash 'map m=([k]=v)
echo "${m[k]}"
echo "${m[$(nosuchcmd)]}"'
[[ $rc != 0 && -z $out && $err == *':3:13: error [SB5011]'* ]]; chk relex.3

# relex.23 the same, with the index's capture spanning a line break
run_sash 'map m=([k]=v)
echo "${m[$(echo k |
  nosuchcmd)]}"'
[[ $rc != 0 && -z $out && $err == *':3:3: error [SB5011]'* ]]; chk relex.23

# relex.5 arithmetic one level inside an index's capture reports its own `$((`
# (the index expression itself keeps DD#114's re-anchor to its `${`)
run_sash 'map m=([k]=v)
echo "${m[k]}"
echo "${m[$(echo $((j+1)))]}"'
[[ $rc != 0 && -z $out && $err == *':3:18: error [SB5031]'* ]]; chk relex.5

# relex.6 a capture inside a sed field of an expansion
run_sash 'str x=abc
echo start
   echo "${x:s/$(echo $HOME)/b/}"'
[[ $rc != 0 && -z $out && $err == *':3:23: error [SB5018]'* ]]; chk relex.6

# relex.7 an unsupported `$'…'` escape in a sed field is SB4063 (DD#115); the
# dropped fatal used to compile it, printing `a101c`
run_sash "str x=abc
echo \"\${x:s/b/\$'\\101'/}\""
[[ $rc != 0 && -z $out && $err == *':2:17: error [SB4063]'* \
   && $err == *'octal escapes are not supported'* ]]; chk relex.7

# relex.8 an unterminated `$(` in a sed field; it used to print `babc`
run_sash 'x=abc
echo "${x:s/$(echo/b/}"'
[[ $rc != 0 && -z $out && $err == *':2:13: error [SB4057]'* \
   && $err == *'unterminated `$(`'* ]]; chk relex.8

# relex.9 a `#` glued to an operator inside a quoted capture is SB4058, not
# the SB5011 its swallowed rest of line used to produce
run_sash 'echo start
echo "$(echo a;# c)"'
[[ $rc != 0 && -z $out && $err == *':2:16: error [SB4058]'* \
   && $err != *SB5011* ]]; chk relex.9

# relex.10 an unsupported escape in a subscript index (it was SB4030)
run_sash "map m=([A]=x [101]=y)
echo \"\${m[\$'\\101']}\""
[[ $rc != 0 && -z $out && $err == *':2:13: error [SB4063]'* \
   && $err != *SB4030* ]]; chk relex.10

# relex.11 the statement form of a sed edit re-parses its fields the same way
run_sash "str x=abc
x =~ s/b/\$'\\101'/
echo \$x"
[[ $rc != 0 && -z $out && $err == *':2:12: error [SB4063]'* ]]; chk relex.11

# relex.12-relex.21: each spec pins one more place that hands a re-parsed
# substring its position, so that reverting any one of them turns a spec red.
# The ones above already pin the rest.

# relex.12 a brace-less cell read inside a string: its index starts after `$m`
run_sash 'map m=([k]=v)
echo "$m[k]"
echo "$m[$(nosuchcmd)]"'
[[ $rc != 0 && -z $out && $err == *':3:12: error [SB5011]'* ]]; chk relex.12

# relex.13 an unquoted `${…}`: its content starts two bytes past the `$`
run_sash 'map m=([k]=v)
echo "${m[k]}"
echo ${m[$(nosuchcmd)]}'
[[ $rc != 0 && -z $out && $err == *':3:12: error [SB5011]'* ]]; chk relex.13

# relex.14 an unquoted brace-less cell read: its content starts one byte past
run_sash 'map m=([k]=v)
echo "${m[k]}"
echo $m[$(nosuchcmd)]'
[[ $rc != 0 && -z $out && $err == *':3:11: error [SB5011]'* ]]; chk relex.14

# relex.15 a subscript on the positional splat: its index's own fatal is
# reported where it is, ahead of SB5031 for the subscript itself
run_sash "echo start
echo \"\${@[\$'\\101']}\""
[[ $rc != 0 && -z $out && $err == *':2:13: error [SB4063]'* ]]; chk relex.15

# relex.16 a sed edit on a cell: the RE starts after `]:s/`
run_sash 'map m=([k]=v)
echo start
echo "${m[k]:s/$(echo $HOME)/b/}"'
[[ $rc != 0 && -z $out && $err == *':3:23: error [SB5018]'* ]]; chk relex.16

# relex.17 blanks before an index are skipped, not counted out of it
run_sash 'map m=([k]=v)
echo "${m[k]}"
echo "${m[ $(nosuchcmd)]}"'
[[ $rc != 0 && -z $out && $err == *':3:14: error [SB5011]'* ]]; chk relex.17

# relex.18 the second edit of a chain starts after the first edit and its `,`
run_sash 'str x=abc
echo start
echo "${x:s/a/b/,s/$(echo $HOME)/c/}"'
[[ $rc != 0 && -z $out && $err == *':3:27: error [SB5018]'* ]]; chk relex.18

# relex.19 an expansion inside `$(( ))` reports the arithmetic's own position:
# the arithmetic lexer rebuilds the expansion's text, so nothing inside it
# maps back to a column (the `Within` origin)
run_sash 'str x=5
echo start
int n=$(( ${x:s/5/$(nosuchcmd)/} + 1 ))
echo $n'
[[ $rc != 0 && -z $out && $err == *':3:7: error [SB5011]'* ]]; chk relex.19

# relex.20 a dynamic index on an assignment's left-hand side
run_sash 'array a=(1 2)
echo start
a[$(nosuchcmd)]=x
echo "${a[0]}"'
[[ $rc != 0 && -z $out && $err == *':3:5: error [SB5011]'* ]]; chk relex.20

# relex.21 the statement form of a chain continued after its `,` onto the next
# line (DD#96): the second edit is on source line 3
run_sash 'str x=abc
x =~ s/a/b/,
  s/$(echo $HOME)/c/
echo $x'
[[ $rc != 0 && -z $out && $err == *':3:12: error [SB5018]'* ]]; chk relex.21

# tpos.1-tpos.5: a diagnostic raised while lowering a statement (call arity,
# recursion, a splat into a fixed-arity function) reports that statement's
# position, not 1:1 (batch-531 B54).

# tpos.1 an arity error inside a function body
run_sash 'fn f { echo hi }
fn g { f a }
g
g'
[[ $rc != 0 && -z $out && $err == *':2:8: error [SB5043]'* \
   && $err == *"function 'f' takes exactly 0 arguments but was called with 1"* ]]; chk tpos.1

# tpos.2 recursion that is not a self tail call
run_sash 'fn f {
  echo hi
  f
}
f'
[[ $rc != 0 && -z $out && $err == *':3:3: error [SB5037]'* \
   && $err == *"recursive call to 'f'"* ]]; chk tpos.2

# tpos.3 too few arguments to a captured call
run_sash 'fn f { echo $1 }
echo start
str x=$(f)
echo "$x"'
[[ $rc != 0 && -z $out && $err == *':3:1: error [SB5042]'* \
   && $err == *"function 'f' expects 1 argument but was called with 0"* ]]; chk tpos.3

# tpos.4 a splat into a function of fixed arity
run_sash 'fn f {
  echo "$1"
}
array a=(x y)
echo start
f @a'
[[ $rc != 0 && -z $out && $err == *':6:1: error [SB5087]'* ]]; chk tpos.4

# tpos.5 a call in an `elif` condition
run_sash 'fn f { return /bin/true }
int n=2
if (( n == 1 )) {
  echo a
} elif f x {
  echo b
}
echo done'
[[ $rc != 0 && -z $out && $err == *':5:8: error [SB5043]'* ]]; chk tpos.5

bad=0
for source in 'if /bin/true { echo a }; else { echo b }' \
    $'if /bin/true { echo a }\n;\nelse { echo b }' \
    $'if /bin/true { echo a }\necho between\nelse { echo b }' \
    $'fn f { if /bin/true { echo a }\n}\nelse { echo b }' \
    $'if /bin/true { echo a }\nelse { echo b }\nelse { echo c }' \
    $'if /bin/true { echo a }\nelse { echo b }\nelif /bin/true { echo c }'; do
    run_sash "$source"
    [[ $rc != 0 && -z $out && $err == *'SB4072'* \
        && $err == *'no `;` or intervening statement'* ]] || bad=1
done
[[ $bad = 0 ]]; chk clausenl.5

run_sash 'if /bin/false { echo a }
# Keep the actual elif location.

elif { echo b }'
[[ $rc != 0 && -z $out && $err == *':4:6: error [SB4027]'* \
    && $err == *'a `{ }` group cannot be a condition'* ]]; chk clausenl.6

run_sash 'if /bin/true { echo visible }
> /dev/null'
[[ $rc != 0 && -z $out && $err == *':2:1: error [SB4014]'* \
    && $err == *'expected expression'* ]]; chk clausenl.7

bad=0
for flags in '' --no-taint --no-taint-cst; do
    for source in 'for x { echo "$x" }' 'for x do echo "$x"; done'; do
        SASH_CFLAGS="$flags" run_sash "$source"
        [[ $rc != 0 && -z $out && $err == *':1:7: error [SB4014]'* \
            && $err == *'word-list `for` requires `in`'* ]] || bad=1
    done
done
[[ $bad = 0 ]]; chk forhead.1

bad=0
for flags in '' --no-taint --no-taint-cst; do
    for source in 'for x; in a b { echo "$x" }' \
        'for x; in a b; do echo "$x"; done' 'for x; do echo "$x"; done'; do
        SASH_CFLAGS="$flags" run_sash "$source"
        [[ $rc != 0 && -z $out && $err == *':1:6: error [SB4014]'* \
            && $err == *'a semicolon before `in` is not allowed'* ]] || bad=1
    done
done
[[ $bad = 0 ]]; chk forhead.2

bad=0
for flags in '' --no-taint --no-taint-cst; do
    for source in 'for x in { echo "$x" }' \
        'for x in { echo "$x" } >/dev/null' \
        'for x in; do echo "$x"; done' $'for x in\ndo echo "$x"; done'; do
        SASH_CFLAGS="$flags" run_sash "$source"
        [[ $rc != 0 && -z $out && $err == *':1:7: error [SB4014]'* \
            && $err == *'at least one source item after `in`'* ]] || bad=1
    done
done
[[ $bad = 0 ]]; chk forhead.3

# --- DD130 rule 3: exhausting descriptors or memory (EMFILE, ENFILE, ENOMEM)
# is fatal at every sash-owned operation. No condition, `-` or ERR attempt
# receives it as a status; ERR runs once with status 1. A forked stage's
# exhaustion ends only that child, whose status the parent receives. Each
# check pairs the exhaustion with a recoverable errno at the same site.

# exh.1 a redirect open: EMFILE under `if`, ENFILE under `-`; EACCES remains
# the command's failure
ok=1
run_sash_under 'ERR { - echo "ERR:$(status)" }
if echo hi > out.txt { echo then } else { echo else }
echo after' strace -qq -o fault.log -e inject=$SASH_OPEN_SYSCALL:error=EMFILE:when=1
[[ $rc = 1 && $out = ERR:1 && -z $err \
   && $rerr = './test_bin: out.txt: Too many open files' ]] \
   && grep -q '"out\.txt".*EMFILE.*INJECTED' fault.log || ok=0
run_sash_under 'ERR { - echo "ERR:$(status)" }
- echo hi > out.txt
echo after' strace -qq -o fault.log -e inject=$SASH_OPEN_SYSCALL:error=ENFILE:when=1
[[ $rc = 1 && $out = ERR:1 && -z $err \
   && $rerr = './test_bin: out.txt: Too many open files in system' ]] || ok=0
run_sash_under 'ERR { - echo "ERR:$(status)" }
if echo hi > out.txt { echo then } else { echo else }
echo after' strace -qq -o fault.log -e inject=$SASH_OPEN_SYSCALL:error=EACCES:when=1
[[ $rc = 0 && $out = $'else\nafter' && -z $err && -z $rerr ]] || ok=0
[[ $ok = 1 ]]; chk exh.1

# exh.2 a descriptor duplication: ENOMEM (growing the descriptor table) is
# fatal; EBADF remains the command's failure
ok=1
run_sash_under 'ERR { - echo "ERR:$(status)" }
if echo hi 99>&1 { echo then } else { echo else }
echo after' strace -qq -o fault.log -e inject=$SASH_DUP_SYSCALL:error=ENOMEM:when=1
[[ $rc = 1 && $out = ERR:1 && -z $err \
   && $rerr = './test_bin: 1: Cannot allocate memory' ]] \
   && grep -q "^$SASH_DUP_SYSCALL(1, 99.*ENOMEM.*INJECTED" fault.log || ok=0
run_sash_under 'ERR { - echo "ERR:$(status)" }
if echo hi 99>&1 { echo then } else { echo else }
echo after' strace -qq -o fault.log -e inject=$SASH_DUP_SYSCALL:error=EBADF:when=1
[[ $rc = 0 && $out = $'else\nafter' && -z $err && -z $rerr ]] || ok=0
[[ $ok = 1 ]]; chk exh.2

# exh.3 a pipe under a condition: ENFILE is fatal; EIO remains the
# pipeline's failure
ok=1
run_sash_under 'ERR { - echo "ERR:$(status)" }
if echo data | /bin/cat { echo then } else { echo else }
echo after' strace -qq -o fault.log -e inject=pipe2:error=ENFILE:when=1
[[ $rc = 1 && $out = ERR:1 && -z $err \
   && $rerr = './test_bin: pipe: Too many open files in system' ]] || ok=0
run_sash_under 'ERR { - echo "ERR:$(status)" }
if echo data | /bin/cat { echo then } else { echo else }
echo after' strace -qq -o fault.log -e inject=pipe2:error=EIO:when=1
[[ $rc = 0 && $out = $'else\nafter' && -z $err && -z $rerr ]] || ok=0
[[ $ok = 1 ]]; chk exh.3

# exh.4 cd: ENOMEM is fatal; ENOENT remains its failure
ok=1
run_sash_under 'ERR { - echo "ERR:$(status)" }
if cd /tmp { echo then } else { echo else }
echo after' strace -qq -o fault.log -e inject=chdir:error=ENOMEM:when=1
[[ $rc = 1 && $out = ERR:1 && -z $err \
   && $rerr = './test_bin: cd: /tmp: Cannot allocate memory' ]] || ok=0
run_sash_under 'ERR { - echo "ERR:$(status)" }
if cd /tmp { echo then } else { echo else }
echo after' strace -qq -o fault.log -e inject=chdir:error=ENOENT:when=1
[[ $rc = 0 && $out = $'else\nafter' && -z $err && -z $rerr ]] || ok=0
[[ $ok = 1 ]]; chk exh.4

# exh.5 a file test: ENOMEM is fatal, not false; EACCES is false
ok=1
run_sash_under 'ERR { - echo "ERR:$(status)" }
if [[ -f /etc/passwd ]] { echo then } else { echo else }
echo after' strace -qq -o fault.log -e inject=newfstatat:error=ENOMEM:when=1
[[ $rc = 1 && $out = ERR:1 && -z $err \
   && $rerr = './test_bin: [[: stat: /etc/passwd: Cannot allocate memory' ]] \
   && grep -q '"/etc/passwd".*ENOMEM.*INJECTED' fault.log || ok=0
run_sash_under 'ERR { - echo "ERR:$(status)" }
if [[ -f /etc/passwd ]] { echo then } else { echo else }
echo after' strace -qq -o fault.log -e inject=newfstatat:error=EACCES:when=1
[[ $rc = 0 && $out = $'else\nafter' && -z $err && -z $rerr ]] || ok=0
[[ $ok = 1 ]]; chk exh.5

# exh.6 glob and rglob directory opens: EMFILE and ENFILE are fatal; EACCES
# remains a failed match that leaves the target alone
ok=1
run_sash_under 'array a=(old)
ERR { - echo "ERR:$(status)" }
if glob a "/etc/pass*" { echo then } else { echo "else:${a[0]:!}" }
echo after' strace -qq -o fault.log -e inject=$SASH_OPEN_SYSCALL:error=EMFILE:when=1
[[ $rc = 1 && $out = ERR:1 && -z $err \
   && $rerr = './test_bin: glob: open: /etc: Too many open files' ]] || ok=0
run_sash_under 'array a=(old)
ERR { - echo "ERR:$(status)" }
if rglob a /etc "^passwd$" { echo then } else { echo "else:${a[0]:!}" }
echo after' strace -qq -o fault.log -e inject=$SASH_OPEN_SYSCALL:error=ENFILE:when=1
[[ $rc = 1 && $out = ERR:1 && -z $err \
   && $rerr = './test_bin: rglob: open: /etc: Too many open files in system' ]] || ok=0
run_sash_under 'array a=(old)
ERR { - echo "ERR:$(status)" }
if glob a "/etc/pass*" { echo then } else { echo "else:${a[0]:!}" }
echo after' strace -qq -o fault.log -e inject=$SASH_OPEN_SYSCALL:error=EACCES:when=1
[[ $rc = 0 && $out = $'else:old\nafter' && -z $err && -z $rerr ]] || ok=0
[[ $ok = 1 ]]; chk exh.6

# exh.7 mkdtemp: ENOMEM from the directory or the entropy is fatal and the
# target keeps its value; ENOSPC remains a handled failure
ok=1
for fault in mkdirat:error=ENOMEM getrandom:error=ENOMEM; do
    run_sash_under 'str p=old
ERR { - echo "ERR:[$p]" }
if p=$(mkdtemp) { echo wrong } else { echo "[$p]" }
echo after' strace -qq -o fault.log -e inject=$fault:when=1
    [[ $rc = 1 && $out = 'ERR:[old]' && -z $err \
       && $rerr = './test_bin: mkdtemp: /tmp: Cannot allocate memory' ]] || ok=0
done
run_sash_under 'str p=old
ERR { - echo "ERR:[$p]" }
if p=$(mkdtemp) { echo wrong } else { echo "[$p]" }
echo after' strace -qq -o fault.log -e inject=mkdirat:error=ENOSPC:when=1
[[ $rc = 0 && $out = $'[]\nafter' && -z $err && -z $rerr ]] || ok=0
[[ $ok = 1 ]]; chk exh.7

# exh.8 getcwd: ENOMEM is fatal and the target keeps its value; ENAMETOOLONG
# remains a handled failure
ok=1
run_sash_under 'str w=old
ERR { - echo "ERR:[$w]" }
if w=$(getcwd) { echo wrong } else { echo "else:[$w]" }
echo after' strace -qq -o fault.log -e inject=getcwd:error=ENOMEM:when=1
[[ $rc = 1 && $out = 'ERR:[old]' && -z $err \
   && $rerr = './test_bin: getcwd: Cannot allocate memory' ]] || ok=0
run_sash_under 'str w=old
ERR { - echo "ERR:[$w]" }
if w=$(getcwd) { echo wrong } else { echo "else:[$w]" }
echo after' strace -qq -o fault.log -e inject=getcwd:error=ENAMETOOLONG:when=1
[[ $rc = 0 && $out = $'else:[]\nafter' && -z $err && -z $rerr ]] || ok=0
[[ $ok = 1 ]]; chk exh.8

# exh.9 an echo write: `-` cannot discard ENOMEM; it still discards EIO
ok=1
run_sash_under 'ERR { - echo "ERR:$(status)" }
- echo hello
echo after' strace -qq -o fault.log -e inject=write:error=ENOMEM:when=1
[[ $rc = 1 && $out = ERR:1 && -z $err \
   && $rerr = './test_bin: echo: write error: Cannot allocate memory' ]] || ok=0
run_sash_under 'ERR { - echo "ERR:$(status)" }
- echo hello
echo after' strace -qq -o fault.log -e inject=write:error=EIO:when=1
[[ $rc = 0 && $out == *after && $out != *ERR* && -z $err ]] || ok=0
[[ $ok = 1 ]]; chk exh.9

# exh.10 readline: ENOMEM is fatal, not end of input
run_sash_under 'ERR { - echo "ERR:$(status)" }
if readline x { echo "got:${x:!}" } else { echo else }
echo after' strace -qq -o fault.log -e inject=read:error=ENOMEM:when=1
[[ $rc = 1 && $out = ERR:1 && -z $err \
   && $rerr = './test_bin: readline: Cannot allocate memory' ]] \
   && grep -q '^read(0,.*ENOMEM.*INJECTED' fault.log; chk exh.10

# exh.11 a forked stage's exhaustion ends only that child: the parent
# receives its status, and ERR does not run
run_sash_under 'ERR { - echo "ERR:$(status)" }
if echo hi 2>err.txt | readline x { echo "got:${x:!}" } else { echo else }
echo after' strace -f -qq -o fault.log \
    -e inject=$SASH_OPEN_SYSCALL:error=EMFILE:when=1
[[ $rc = 0 && $out = $'else\nafter' && -z $err \
   && $rerr = './test_bin: err.txt: Too many open files' ]] \
   && grep -q '"err\.txt".*EMFILE.*INJECTED' fault.log; chk exh.11

# exh.12 an ERR attempt does not recover exhaustion (DD136 rule 7): ERR
# ends with status 1; a missing directory is still recovered
ok=1
run_sash_under 'fn f { echo hi > out.txt }
ERR { : f; - echo after }
fail 3' strace -qq -o fault.log -e inject=$SASH_OPEN_SYSCALL:error=EMFILE:when=1
[[ $rc = 1 && -z $out && -z $err \
   && $rerr = './test_bin: out.txt: Too many open files' ]] || ok=0
run_sash_under 'fn f { echo hi > out.txt }
ERR { : f; - echo after }
fail 3' strace -qq -o fault.log -e inject=$SASH_OPEN_SYSCALL:error=ENOENT:when=1
[[ $rc = 3 && $out = after && -z $err && -z $rerr ]] || ok=0
[[ $ok = 1 ]]; chk exh.12

# 55.186 the argv NUL guard reports on the program's stderr even when the
# stage's own fd 2 is redirected. The body used to follow the redirect.
run_sash 'str p=$(/usr/bin/printf "a\000b")
attest p [[ -n $p ]]
ERR { - echo "ERR:$(status)" }
/bin/echo ${p:?e} 2>/dev/null
echo after'
[[ $rc = 1 && $out = ERR:1 && -z $err \
   && $rerr = './test_bin: argument contains a NUL byte and would be truncated at exec' ]]; chk 55.186

# ── DD#143: a status slot holds one producer (SB4083) ─────────────────────
# A condition, `!`'s operand, `return`'s producer and an `&&`/`||` operand
# each consume a status, so each holds one status producer. SB4083 has five
# raise sites — a list, a compound with no status, a pipeline ending in a
# loop, a control transfer, and a statement's last `&&`/`||` operand — so
# every refusal asserts its site's full text. The controls run each repair
# the advice names.
slot_list='a condition is one status producer, not a list of statements — join the tests with `&&`, or move the statements into a function and test its call'
slot_if='an `if` (including a `cmd && { … }` / `cmd || { … }` block)'
slot_move='move it into a function that `return`s one, and use the function'\''s call'
slot_reader='move the loop into a function and pipe into its call (the call runs in a forked child, so the loop'\''s assignments are lost)'
slot_stmt='run it as a statement of its own'

# slot.1-slot.3 a header's condition is not a list, in either spelling and
# in a loop's header; the error is at the second statement
run_sash 'if /bin/true; /bin/false { echo y } else { echo n }'
[[ $rc != 0 && -z $out && $err == *":1:15: error [SB4083] $slot_list"* ]]; chk slot.1
run_sash 'if /bin/false; /bin/true; then echo Y; else echo N; fi'
[[ $rc != 0 && -z $out && $err == *":1:16: error [SB4083] $slot_list"* ]]; chk slot.2
run_sash 'until /bin/false; /bin/true { : }'
[[ $rc != 0 && -z $out && $err == *":1:19: error [SB4083] $slot_list"* ]]; chk slot.3

# slot.4-slot.8 a compound has no status, as a condition, under `!` (also
# as a pipeline's last stage), and as `return`'s producer
run_sash 'if for x in a b { echo $x } { echo y }'
[[ $rc != 0 && -z $out \
   && $err == *":1:4: error [SB4083] a loop has no status for the condition to test — $slot_move"* ]]; chk slot.4
run_sash 'if ! for x in a b { echo $x } || /bin/true { echo y }'
[[ $rc != 0 && -z $out \
   && $err == *":1:6: error [SB4083] a loop has no status for \`!\` to invert — $slot_move"* ]]; chk slot.5
run_sash '! if /bin/false { : } && /bin/true
echo after'
[[ $rc != 0 && -z $out \
   && $err == *":1:3: error [SB4083] $slot_if has no status for \`!\` to invert — $slot_move"* ]]; chk slot.6
run_sash '/bin/echo a | ! until readline x { break }
echo after'
[[ $rc != 0 && -z $out \
   && $err == *":1:17: error [SB4083] a loop has no status for \`!\` to invert — $slot_move"* ]]; chk slot.7
run_sash 'fn f { return /bin/true && if /bin/true { : } }
if f { echo y }'
[[ $rc != 0 && -z $out \
   && $err == *":1:28: error [SB4083] $slot_if has no status for \`return\` to pass on — $slot_move"* ]]; chk slot.8

# slot.9-slot.10 a pipeline ending in a loop: the loop runs in this process
# and its status never joins the pipeline's (DD#122). slot.11 and slot.12
# run the advice: the loop in a function, piped into its call, as a
# condition and as `return`'s producer; the call forks, so `n` stays 0
run_sash 'if /bin/printf "a\nb\n" | while readline x { echo "got ${x:!}" } { echo t } else { echo f }'
[[ $rc != 0 && -z $out \
   && $err == *":1:4: error [SB4083] a pipeline ending in a loop has no status for the condition to test — $slot_reader"* ]]; chk slot.9
run_sash 'fn f { return /bin/echo a | while readline x { echo "${x:!}" } }
if f { echo y }'
[[ $rc != 0 && -z $out \
   && $err == *":1:15: error [SB4083] a pipeline ending in a loop has no status for \`return\` to pass on — $slot_reader"* ]]; chk slot.10
run_sash 'int n=0
fn consume {
  while readline v {
    attest v [[ -n $v ]]
    (( n++ ))
  }
  return 0
}
if /bin/sh -c "echo record; exit 7" | consume { echo bad } else { echo "else:$(status) n=$n" }'
[[ $rc = 0 && $out = 'else:7 n=0' && -z $err && -z $rerr ]]; chk slot.11
run_sash 'fn g {
  while readline v { attest v [[ -n $v ]] }
  return 0
}
fn f { return /bin/sh -c "echo a; exit 5" | g }
if f { echo y } else { echo "n:$(status)" }'
[[ $rc = 0 && $out = n:5 && -z $err && -z $rerr ]]; chk slot.12

# slot.13-slot.18 a control transfer leaves before it has a status, for each
# consumer. slot.13 was cf.n22's program; slot.14 is the transfer as a
# condition's last operand. slot.19: a statement's last operand is an action,
# not a test, so it may leave
run_sash 'for i in 1 2 {
  while break {
    echo "in $i"
  }
  echo "after while $i"
}
echo done'
[[ $rc != 0 && -z $out \
   && $err == *":2:9: error [SB4083] \`break\` leaves before it has a status for the condition to test — $slot_stmt"* ]]; chk slot.13
run_sash 'if /bin/false || exit 3 { echo y }'
[[ $rc != 0 && -z $out \
   && $err == *":1:18: error [SB4083] \`exit\` leaves before it has a status for the condition to test — $slot_stmt"* ]]; chk slot.14
run_sash '! exit 1
echo after'
[[ $rc != 0 && -z $out \
   && $err == *":1:3: error [SB4083] \`exit\` leaves before it has a status for \`!\` to invert — $slot_stmt"* ]]; chk slot.15
run_sash 'fn f -> int { return exit 7 }; - f; EXIT { echo exit }'
[[ $rc != 0 && -z $out \
   && $err == *":1:22: error [SB4083] \`exit\` leaves before it has a status for \`return\` to pass on — $slot_stmt"* ]]; chk slot.16
run_sash 'fail 7 || echo resumed; ERR { - echo err }'
[[ $rc != 0 && -z $out \
   && $err == *":1:1: error [SB4083] \`fail\` leaves before it has a status for \`||\` to test — $slot_stmt"* ]]; chk slot.17
run_sash 'exit 7 && echo resumed; EXIT { echo exit }'
[[ $rc != 0 && -z $out \
   && $err == *":1:1: error [SB4083] \`exit\` leaves before it has a status for \`&&\` to test — $slot_stmt"* ]]; chk slot.18
run_sash '/bin/false || exit 3
echo wrong'
[[ $rc = 3 && -z $out && -z $err && -z $rerr ]]; chk slot.19

# slot.20-slot.22 a statement's last `&&`/`||` operand may not be a compound;
# the block form says the same thing. slot.23 and slot.24 run it: in the
# block the reader pipeline is a statement, so the loop's writes land here
run_sash '/bin/true && for x in a b { echo $x }
echo after'
[[ $rc != 0 && -z $out \
   && $err == *":1:14: error [SB4083] a loop can't be an operand of \`&&\` — put it inside the block of \`cmd && { … }\`"* ]]; chk slot.20
run_sash '/bin/false || if /bin/true { echo y }
echo after'
[[ $rc != 0 && -z $out \
   && $err == *":1:15: error [SB4083] $slot_if can't be an operand of \`||\` — put it inside the block of \`cmd || { … }\`"* ]]; chk slot.21
run_sash 'int n=0
/bin/true && /bin/echo a | while readline x { attest x [[ -n $x ]]; (( n++ )) }
echo "n=$n"'
[[ $rc != 0 && -z $out \
   && $err == *":2:14: error [SB4083] a pipeline ending in a loop can't be an operand of \`&&\` — put it inside the block of \`cmd && { … }\`"* ]]; chk slot.22
run_sash '/bin/true && { for x in a b { echo $x } }
echo after'
[[ $rc = 0 && $out = $'a\nb\nafter' && -z $err && -z $rerr ]]; chk slot.23
run_sash 'int n=0
/bin/true && { /bin/echo a | while readline x { attest x [[ -n $x ]]; (( n++ )) } }
echo "n=$n"'
[[ $rc = 0 && $out = n=1 && -z $err && -z $rerr ]]; chk slot.24

# slot.25 SB4027's advice for a group condition no longer names a list
run_sash 'if { /bin/true; } { echo y }'
[[ $rc != 0 && -z $out \
   && $err == *':1:4: error [SB4027] a `{ }` group cannot be a condition — join the tests with `&&` (e.g. `if a && b { … }`), or move the commands into a function and test its call'* ]]; chk slot.25

# --- DD#55: a discarded status cannot be consumed (SB4084, journal 752). A
# `-` leaves no status, so nothing may test or pass on what it discarded: a
# condition head, a list operand that `&&`, `||` or the condition reads,
# `return`'s producer, a pipeline with every stage under `-`, `- wait`,
# whose discarded value is a pid, or an int call, whose int was never a
# status. Each program reports exactly one SB4084, naming the consumer; a
# `-` before a command with no status to lose keeps its own rule (55.204).
dsc_cmd='`-` discards this command'\''s status, leaving none for'
dsc_cmd_fix='— handle the status without the `-`'
dsc_wait='`- wait` discards the pid `wait` returns, and a pid is not a status for'
dsc_wait_fix='— test it with `(( (wait) > 0 ))`, and read the child'\''s outcome with `$(waitstatus)`'
dsc_pipe='every stage of this pipeline is under `-`, so it has no status for'
dsc_pipe_fix='— keep the `-` off a stage whose status should decide'
dsc_cond='the condition to test'
dsc_or='`||` to test'
dsc_and='`&&` to test'
dsc_ret='`return` to pass on'

# dsc POS KIND CONSUMER SOURCE: SOURCE reports one SB4084 at POS; else bad=1
dsc() {
    local text fix
    case $2 in
        cmd) text=$dsc_cmd fix=$dsc_cmd_fix ;;
        wait) text=$dsc_wait fix=$dsc_wait_fix ;;
        pipe) text=$dsc_pipe fix=$dsc_pipe_fix ;;
    esac
    run_sash "$4"
    [[ $rc != 0 && -z $out && $(grep -cE 'SB[0-9]{4}' <<< "$err") = 1 \
       && $err == *":$1: error [SB4084] $text $3 $fix"* ]] || bad=1
}

# dsi POS CALL NAME CONSUMER SOURCE: as dsc, for the int a call of NAME,
# spelled CALL, hands back
dsi() {
    run_sash "$5"
    [[ $rc != 0 && -z $out && $(grep -cE 'SB[0-9]{4}' <<< "$err") = 1 \
       && $err == *":$1: error [SB4084] \`- $2\` discards the int \`$3\` returns, and an int is not a status for $4 — test it with \`(( ($2) != 0 ))\`"* ]] || bad=1
}

# 55.187 a condition head: `if`, `elif`, `while`, `until`
bad=0
dsc 1:4 cmd "$dsc_cond" 'if - /bin/false { echo y } else { echo n }'
dsc 1:26 cmd "$dsc_cond" 'if /bin/false { : } elif - /bin/false { echo y }'
dsc 2:7 cmd "$dsc_cond" $'echo start\nwhile - /bin/false { break }'
dsc 1:7 cmd "$dsc_cond" 'until - /bin/true { break }'
[[ $bad = 0 ]]; chk 55.187

# 55.188 a condition list's operand, first, last or between
bad=0
dsc 1:4 cmd "$dsc_or" 'if - /bin/false || /bin/true { echo y }'
dsc 1:18 cmd "$dsc_cond" 'if /bin/false || - /bin/true { echo y }'
dsc 1:17 cmd "$dsc_and" 'if /bin/true && - /bin/false && /bin/true { echo y }'
[[ $bad = 0 ]]; chk 55.188

# 55.189 a statement list's tested operand, in main, a function, a block, a
# dispatch arm and EXIT, redirected, and in a background job
bad=0
dsc 1:1 cmd "$dsc_and" '- /bin/false && echo yes'
dsc 1:1 cmd "$dsc_or" '- /bin/false || echo no'
dsc 1:15 cmd "$dsc_or" '/bin/false || - /bin/false || echo z'
dsc 1:8 cmd "$dsc_or" $'fn f { - /bin/false || echo no }\nf'
dsc 1:16 cmd "$dsc_or" '/bin/true && { - /bin/false 2>/dev/null || echo no }'
dsc 2:14 cmd "$dsc_or" $'str s=a\n[[ $s == a { - /bin/false || echo no } ]]'
dsc 1:8 cmd "$dsc_or" 'EXIT { - /bin/false || echo no }'
dsc 1:1 cmd "$dsc_or" '- /bin/false || /bin/true &'
[[ $bad = 0 ]]; chk 55.189

# 55.190 `return`'s producer, alone or as the operand it passes on; an
# earlier operand reports its own list operator. The first replaces 74.52,
# which pinned SB4014's generic producer message for `return - cmd`
bad=0
dsc 1:15 cmd "$dsc_ret" $'fn f { return - /bin/echo hi }\nf || echo no'
dsc 1:28 cmd "$dsc_ret" $'fn f { return /bin/true && - /bin/false }\nf || echo no'
dsc 1:29 cmd "$dsc_or" $'fn f { return /bin/false || - /bin/false || /bin/true }\nf || echo no'
dsc 1:15 cmd "$dsc_and" $'fn f { return - /bin/false && /bin/true }\nf || echo no'
[[ $bad = 0 ]]; chk 55.190

# 55.191 a pipeline with every stage under `-`, reported at its first stage
bad=0
dsc 1:6 pipe "$dsc_cond" 'if - /bin/false | - /bin/cat { echo y }'
dsc 1:9 pipe "$dsc_cond" 'while - /bin/false | - /bin/cat { break }'
dsc 1:20 pipe "$dsc_cond" 'if /bin/false || - /bin/true | - /bin/cat { echo y }'
dsc 1:17 pipe "$dsc_ret" $'fn f { return - /bin/false | - /bin/cat }\nf || echo no'
[[ $bad = 0 ]]; chk 55.191

# 55.192 `- wait`, with or without a pid, wherever a status is read
bad=0
dsc 2:4 wait "$dsc_cond" $'/bin/true &\nif - wait { echo y }'
dsc 2:31 wait "$dsc_cond" $'/bin/true &\nif /bin/false { echo a } elif - wait { echo y }'
dsc 2:7 wait "$dsc_cond" $'/bin/true &\nwhile - wait { break }'
dsc 2:1 wait "$dsc_and" $'/bin/true &\n- wait && echo y'
dsc 2:1 wait "$dsc_or" $'/bin/true &\n- wait || echo z'
dsc 2:17 wait "$dsc_cond" $'/bin/true &\nif /bin/true && - wait { echo y }'
dsc 2:18 wait "$dsc_cond" $'/bin/true &\nif /bin/false || - wait { echo y }'
dsc 2:7 wait "$dsc_cond" $'/bin/true &\nuntil - wait { break }'
dsc 2:14 wait "$dsc_cond" $'/bin/true &\nint p=$!; if - wait $p { echo y }'
dsc 3:1 wait "$dsc_and" $'/bin/true &\nint p=$!\n- wait $p && echo y'
dsc 1:15 wait "$dsc_ret" $'fn f { return - wait }\n/bin/true &\nf || echo no'
[[ $bad = 0 ]]; chk 55.192

# 55.193 an int call and a `[[ ]]` test under `-` in a condition. Both
# compiled at base, and the test printed `y` as if no `-` were there
bad=0
dsi 1:30 f f "$dsc_cond" 'fn f -> int { return 3 }; if - f { echo y }'
dsc 1:13 cmd "$dsc_cond" 'str s=a; if - [[ $s == a ]] { echo y }'
[[ $bad = 0 ]]; chk 55.193

# 55.194 is retired (journal 753). It pinned SB4014 for `return - <assignment>`,
# which is SB4076 now, like any `-` before a binding: 55.209 has the capture
# whose status `return` would pass on, and 55.207 the binding with none.

# 55.195 `return` passes on a pipeline that keeps an unsuppressed stage: its
# aggregate is that stage's status. Base refused the leading `-` (SB4014)
run_sash 'fn r1 { return /bin/sh -c "exit 3" | - /bin/false }
fn r2 { return - /bin/false | /bin/sh -c "exit 4" }
r1 || echo "r1=$(status)"
r2 || echo "r2=$(status)"'
[[ $rc = 0 && $out = $'r1=3\nr2=4' && -z $err && -z $rerr ]]; chk 55.195

# 55.196 the control: a `-` whose status nothing reads stays legal, as the
# last operand of a list, a partial or whole pipeline, a background job and
# an untested `- wait`, with or without a pid
run_sash '/bin/true && - /bin/false
/bin/false || - /bin/false
if - /bin/false | /bin/true { echo p1 }
if /bin/true | - /bin/false { echo p2 }
- /bin/false | - /bin/cat
- /bin/false &
- wait
echo "s=$(waitstatus)"
/bin/true &
/bin/true && - wait
- /bin/sh -c "exit 5" &
int p=$!
- wait $p
echo "t=$(waitstatus)"
echo ok'
[[ $rc = 0 && $out = $'p1\np2\ns=1\nt=5\nok' && -z $err && -z $rerr ]]; chk 55.196

# 55.202 the refusals `- wait` already met keep their codes: `!` with `-`
# (SB4019), a capture condition (SB4025, with SB4076 for the capture's own
# `-`), a predicate that ends in `- wait` (SB4037) and a mixed list (SB4053)
# kept POS CODES TEXT SOURCE: SOURCE reports exactly CODES, and TEXT at POS
kept() {
    run_sash "$4"
    [[ $rc != 0 && -z $out \
       && $(grep -oE 'SB[0-9]{4}' <<< "$err" | sort | tr '\n' ' ') = "$2 " \
       && $err == *":$1: error [$3"* ]] || bad=1
}
bad=0
kept 2:4 SB4019 'SB4019] `!` cannot negate a `-`-suppressed command' \
    $'/bin/true &\nif ! - wait { echo y }'
kept 2:4 'SB4025 SB4076' 'SB4025] an assignment captures a value' \
    $'/bin/true &\nif x=$(- wait) { echo y }'
kept 2:8 'SB4025 SB4076' 'SB4076] `wait` returns only its value' \
    $'/bin/true &\nif x=$(- wait) { echo y }'
kept 1:1 SB4037 'SB4037] function `f` is used as a predicate' \
    $'fn f { - wait }\n/bin/true &\nif f { echo y }'
kept 2:3 SB4053 'SB4053] `&&` and `||` in one list are ambiguous' \
    $'/bin/true &\n- wait && echo a || echo b'
[[ $bad = 0 ]]; chk 55.202

# 55.203 a call under `-`, by what its function hands back, whatever the
# consumer and wherever the definition: an int was never a status, so it has
# its own text, and a status function's status is discarded. Base compiled
# the forward references and the int with arguments, reading nothing
bad=0
dsi 1:53 'f …' f "$dsc_cond" \
    'fn f -> int { return $(( ${1:-0} + ${2:-0} )) }; if - f 1 2 { echo y }'
dsi 2:1 f f "$dsc_and" $'fn f -> int { return 3 }\n- f && echo y'
dsi 2:15 g g "$dsc_ret" $'fn g -> int { return 3 }\nfn f { return - g }\nf || echo no'
dsi 1:11 g g "$dsc_cond" $'fn w { if - g { echo y } }\nfn g -> int { return 3 }\nw'
dsc 1:11 cmd "$dsc_cond" $'fn w { if - s { echo y } }\nfn s { return 0 }\nw'
[[ $bad = 0 ]]; chk 55.203

# 55.204 a `-` before a command with no status to lose keeps the rule that
# says why: a value intrinsic or the `keys m` splat (SB5073), an `argv` of
# no evident form (SB4045), a void function called, defined later or passed
# on (SB4076; base said SB4014 for `return`) or tested by a list (SB4037),
# an expansion head (SB5011), a refused name (SB4001) and `NB` (SB5111).
# slice.sh's slice.65 pins `slice` (SB4076)
bad=0
kept 1:6 SB5073 'SB5073] `random` is a value intrinsic' 'if - random { echo y }'
kept 2:3 SB5073 'SB5073] `keys` splats a collection' $'map m=([k]=v)\n- keys m && echo y'
kept 1:6 SB4045 'SB4045] `argv` takes `a` (every argument)' 'if - argv { echo y }'
kept 2:4 SB4076 "SB4076] function 'v' returns nothing, so" $'fn v { echo v }\nif - v { echo y }'
kept 1:11 SB4076 "SB4076] function 'v' returns nothing, so" \
    $'fn w { if - v { echo y } }\nfn v { echo v }\nw'
kept 2:15 SB4076 "SB4076] function 'v' returns nothing, so" \
    $'fn v { echo v }\nfn f { return - v }\nf || echo n'
kept 1:1 SB4037 'SB4037] function `v` is used as a predicate' $'fn v { echo v }\n- v && echo y'
kept 2:6 SB5011 'SB5011] a command name must be a literal path' $'str x=/bin/true\nif - $x { echo y }'
kept 1:6 SB4001 'SB4001] `eval` is rejected' 'if - eval /bin/true { echo y }'
kept 1:6 'SB5110 SB5111' 'SB5111] NB must be a statement of its own' 'if - NB hi { echo y }'
[[ $bad = 0 ]]; chk 55.204

# 55.205 a pipeline with every stage under `-` answers for its stages: one
# with no status of its own keeps its rule (SB5073, SB4030), while a void
# function's stage has its child's exit status, which the `-` discards.
# Base compiled the condition and refused `return`'s producer (SB4014)
bad=0
kept 2:6 SB5073 'SB5073] `toupper` is a value intrinsic' \
    $'str x=a\nif - toupper $x | - /bin/cat { echo y }'
kept 2:6 SB4030 'SB4030] int function `g` used as a pipeline stage' \
    $'fn g -> int { return 3 }\nif - g | - /bin/cat { echo y }'
dsc 2:6 pipe "$dsc_cond" $'fn v { echo v }\nif - v | - /bin/cat { echo y }'
dsc 2:17 pipe "$dsc_ret" $'fn v { echo v }\nfn f { return - v | - /bin/cat }\nf || echo n'
[[ $bad = 0 ]]; chk 55.205

# --- DD#55/DD#71: a binding has no status, so a `-` before one has nothing
# to discard (SB4076, journal 753). It used to discard the status of the
# captures in the value, running `- x=$(cmd)` as `x=$(- cmd)`. Each program
# reports one SB4076 at the `-`, whose advice says where a `-` could stand
# instead, if anywhere: on a captured command with a status that the
# capture's own `-` could discard, unless something takes that status.
dsb_cap='— put it on the command inside the capture (`x=$(- cmd)`)'
dsb_none='— a binding has none. Drop the `-`'
dsb_look='— put it inside a bare lookup capture (`x=$(- arg N)` or `x=$(- getenv NAME)`); a defaulted lookup has no status to discard'
dsb_here='here, where the status is for'
dsb_drop='— drop the `-`'

# dsb POS TAIL SOURCE: SOURCE reports one SB4076 at POS, ending in TAIL;
# else bad=1
dsb() {
    run_sash "$3"
    [[ $rc != 0 && -z $out && $(grep -cE 'SB[0-9]{4}' <<< "$err") = 1 \
       && $err == *":$1: error [SB4076] \`-\` cannot discard a binding's result $2"* ]] || bad=1
}

# 55.206 a captured command with a status: an external, in an append, an
# element, a subscript, a word or a list's last operand; a status function,
# a pipeline, a builtin, an operation or a match intrinsic, an isolated call
# and an expansion head (SB5011's once the `-` moves). One such capture in a
# word is enough
bad=0
dsb 1:1 "$dsb_cap" '- x=$(/bin/false)'
dsb 2:1 "$dsb_cap" $'str x=a\n- x+=$(/bin/false)'
dsb 2:1 "$dsb_cap" $'array a=()\n- a[0]=$(/bin/false)'
dsb 2:1 "$dsb_cap" $'map m\n- m[k]=$(/bin/false)'
dsb 2:1 "$dsb_cap" $'map m\n- m[$(/bin/echo k)]=v'
dsb 1:1 "$dsb_cap" '- x="p$(/bin/false)"'
dsb 1:14 "$dsb_cap" '/bin/true || - x=$(/bin/false)'
dsb 2:1 "$dsb_cap" $'fn s { return 1 }\n- x=$(s)'
dsb 1:1 "$dsb_cap" '- x=$(/bin/false | /bin/cat)'
dsb 1:1 "$dsb_cap" '- x=$(printf %s a)'
dsb 1:1 "$dsb_cap" '- x=$(mkdtemp)'
dsb 1:1 "$dsb_cap" '- x=$(sub a b aaa)'
dsb 2:1 "$dsb_cap" $'fn f { echo a }\n- x=$(exec f)'
dsb 2:1 "$dsb_cap" $'str c=/bin/false\n- x=$("$c")'
dsb 2:1 "$dsb_cap" $'str s=abc\n- x="$(strlen "$s")$(/bin/false)"'
[[ $bad = 0 ]]; chk 55.206

# 55.207 nothing to discard, whatever takes the status: a plain or an
# arithmetic value; a capture of a void or int function, of a value
# intrinsic, of a producer whose own `-` or `!` consumes its status, of a
# statement builtin, of a list or of a compound; a defaulted lookup and a
# file read. A `-` before several bindings stands before the first alone
bad=0
dsb 1:1 "$dsb_none" '- x=1'
dsb 1:1 "$dsb_none" '- x=1 y=$(/bin/false)'
dsb 1:1 "$dsb_none" '- x=$(( 1 + 2 ))'
dsb 3:1 "$dsb_none" $'fn h -> int { return 3 }\nint n=0\n- n=$(( (h) ))'
dsb 2:1 "$dsb_none" $'fn g { echo v }\n- x=$(g)'
dsb 2:1 "$dsb_none" $'fn h -> int { return 3 }\n- x=$(h)'
dsb 1:1 "$dsb_none" '- x=$(strlen abc)'
dsb 1:1 "$dsb_none" '- x=$(random)'
dsb 2:1 "$dsb_none" $'map m=([k]=v)\n- x=$(keys m)'
dsb 1:1 "$dsb_none" '- x=$(- /bin/false)'
dsb 1:1 "$dsb_none" '- x=$(! /bin/false)'
dsb 1:1 "$dsb_none" '- x=$(cd /)'
dsb 1:1 "$dsb_none" '- x=$(/bin/true; /bin/false)'
dsb 1:1 "$dsb_none" '- x=$(if /bin/true { echo a })'
dsb 1:1 "$dsb_none" '- x=$(</etc/hostname)'
dsb 1:4 "$dsb_none" 'if - x=1 { echo y }'
dsb 1:4 "$dsb_none" 'if - x=$(arg 1 d) { echo y }'
dsb 2:4 "$dsb_none" $'fn h -> int { return 3 }\nif - x=$(h) { echo y }'
dsb 2:15 "$dsb_none" $'str x\nfn f { return - x=1 && /bin/true }\nf || echo no'
[[ $bad = 0 ]]; chk 55.207

# 55.208 a lookup capture: the `-` belongs on a bare lookup inside, whose
# presence status it discards (DD#101). lookup.30 and lookup.31 pin only the
# code and the subject
bad=0
dsb 1:1 "$dsb_look" '- x=$(arg 1)'
dsb 1:1 "$dsb_look" '- x=$(getenv SASH_SPEC_UNSET)'
dsb 1:1 "$dsb_look" '- x=$(arg 1 d)'
[[ $bad = 0 ]]; chk 55.208

# 55.209 where something takes the status of a capture the `-` might have
# meant, the advice is to drop the `-`, naming the consumer: a condition,
# `||`, `&&` or `return`, for a list's head or an operand. Two such `-` are
# two errors
bad=0
dsb 1:4 "$dsb_here $dsc_cond $dsb_drop" 'if - x=$(/bin/false) { echo y }'
dsb 1:7 "$dsb_here $dsc_cond $dsb_drop" 'while - x=$(/bin/false) { break }'
dsb 1:31 "$dsb_here $dsc_cond $dsb_drop" \
    'if /bin/false { echo a } elif - x=$(/bin/false) { echo b }'
dsb 1:17 "$dsb_here $dsc_cond $dsb_drop" 'if /bin/true && - x=$(/bin/true) { echo y }'
dsb 1:20 "$dsb_here $dsc_cond $dsb_drop" 'if [[ a == a ]] && - x=$(/bin/true) { echo y }'
dsb 1:4 "$dsb_here $dsc_cond $dsb_drop" 'if - x=$(arg 1) { echo y }'
dsb 1:4 "$dsb_here $dsc_or $dsb_drop" 'if - x=$(/bin/true) || /bin/false { echo y }'
dsb 1:1 "$dsb_here $dsc_or $dsb_drop" '- x=$(/bin/false) || echo b'
dsb 1:1 "$dsb_here $dsc_and $dsb_drop" '- x=$(/bin/false) && echo b'
dsb 1:14 "$dsb_here $dsc_and $dsb_drop" '/bin/true && - x=$(/bin/true) && /bin/true'
dsb 2:15 "$dsb_here $dsc_ret $dsb_drop" \
    $'fn g { return /bin/false }\nfn f { return - x=$(g) }\nf || echo no'
for pos in 1:1 1:21; do
    kept $pos 'SB4076 SB4076' \
        "SB4076] \`-\` cannot discard a binding's result $dsb_here $dsc_and $dsb_drop" \
        '- x=$(/bin/true) && - y=$(/bin/true) && /bin/true'
done
[[ $bad = 0 ]]; chk 55.209

# 55.210 the refusal stands without the taint pass, and leaves no route into
# an operand: B84's list (55.200 was its last route), noreach.14's arithmetic
# test, and an arithmetic value and a parameter expansion whose subscripts
# capture. Base ran each `-` over those captures. The control: a capture's own
# `-` in such a subscript still discards its command's status
bad=0
SASH_CFLAGS=--no-taint dsb 1:1 "$dsb_here $dsc_or $dsb_drop" \
    '- x=$(/bin/false) || /bin/sh -c "exit 3" sh "$x"'
SASH_CFLAGS=--no-taint dsb 3:1 "$dsb_here $dsc_and $dsb_drop" \
    $'map m\nm[k]=1\n- x=$(/bin/echo a) && (( ${m[$(/bin/false)]:-0} != 0 )) && echo yes'
SASH_CFLAGS=--no-taint dsb 4:1 "$dsb_cap" \
    $'map m\nm[k]=1\nint n=0\n- n=$(( ${m[$(/bin/false)]:-0} + 1 ))'
SASH_CFLAGS=--no-taint dsb 3:1 "$dsb_cap" $'map m\nm[k]=1\n- x=${m[$(/bin/false)]:-0}'
SASH_CFLAGS=--no-taint run_sash 'map m
m[k]=1
int n=0
n=$(( ${m[$(- /bin/false)]:-0} + 1 ))
echo "n=$n"'
[[ $rc = 0 && $out = n=1 && -z $err && -z $rerr ]] || bad=1
[[ $bad = 0 ]]; chk 55.210

# ── A direct job is its command (DD#55, journal 757) ───────────────────
# A background job that is one external command, `-`-marked or redirected
# or not, execs that command in the job's child: no wrapper process waits on
# it. `$!` is the command's own pid, `wait` reaps the command, and
# `$(waitstatus)` is its status; as for any job (DD#126), the parent reports
# nothing for a nonzero one. A function, builtin, list or pipeline job keeps
# its wrapper. Base forked a wrapper for every job, which ran the command as
# a second process and reported its failure.

# djob_alive PID: PID becomes a live `sleep` within about five seconds (its
# exec may still be in flight), and is then killed. A pid that never shows
# `sleep` is left alone, since by then it may belong to anything.
djob_alive() {
    local pid=$1 comm="" i
    [[ $pid =~ ^[0-9]+$ ]] || return 1
    for (( i = 0; i < 100; i++ )); do
        comm=$(cat "/proc/$pid/comm" 2>/dev/null)
        [[ $comm = sleep ]] && break
        sleep 0.05
    done
    [[ $comm = sleep ]] || return 1
    kill "$pid" 2>/dev/null
}

# 55.211 a vanished command's job: the child reports the exec errno and
# exits 127, which `$(waitstatus)` receives for `$!`. Base's wrapper also
# reported `command failed (exit 127)` (55.16)
run_sash_vanish 'SPEC_VANISH_CMD &
int p=$!
int r=$(wait $p)
int s=$(waitstatus)
echo "same=$(( r == p )) s=$s"'
[[ $rc = 0 && $out = 'same=1 s=127' && -z $err \
   && $rerr = "./test_bin: ${TMPDIR:-/tmp}/sash_vanish_$$: No such file or directory" ]]; chk 55.211

# 55.212 a job's nonzero exit is its own status, reaped by a wait for any
# job, with nothing reported but what the command wrote. Base's wrapper
# reported `command failed (exit 3)`
run_sash '/bin/sh -c '\''echo "$1" >&2; exit 3'\'' sh own-words &
int p=$!
int r=$(wait)
int s=$(waitstatus)
echo "same=$(( r == p )) s=$s"
echo after'
[[ $rc = 0 && $out = $'same=1 s=3\nafter' && -z $err && $rerr = own-words ]]; chk 55.212

# 55.213 `$!` is the command: the pid it reports for itself (through the
# FIFO, which also holds the program until the job has started), and the
# pid a `kill` of `$!` ends. Base's `$!` was the wrapper, so the kill ended
# the wrapper and left the command running
rc=-1 out=
rm -f djob.fifo
mkfifo djob.fifo && run_sash '/bin/sh -c '\''echo $$ >djob.fifo; exec /bin/sleep 30'\'' &
int p=$!
str q=$(/bin/cat djob.fifo)
/bin/kill $p
int r=$(wait $p)
int s=$(waitstatus)
echo "q=${q:!} p=$p r=$r s=$s"'
ok=0
[[ $rc = 0 && -z $err && -z $rerr \
   && $out =~ ^q=([0-9]+)\ p=([0-9]+)\ r=([0-9]+)\ s=143$ ]] \
   && [[ ${BASH_REMATCH[1]} = "${BASH_REMATCH[2]}" \
         && ${BASH_REMATCH[2]} = "${BASH_REMATCH[3]}" ]] && ok=1
[[ $ok = 0 && $out =~ ^q=([0-9]+) ]] && djob_alive "${BASH_REMATCH[1]}"
rm -f djob.fifo
[[ $ok = 1 ]]; chk 55.213

# 55.214 one fork per direct job: the trace's only completed clone (a
# restarted one ends `(To be restarted)`) is the child that execs
# `/bin/echo`. Base cloned twice, the wrapper and then the command
run_sash_under '/bin/echo hi &
- wait
echo after' strace -f -qq -o djob.trace -e trace=clone,clone3,execve
launched=$(grep -cE '(clone3?\(|<\.\.\. clone3? resumed>).* = [0-9]+$' djob.trace)
child=$(grep -E '(clone3?\(|<\.\.\. clone3? resumed>).* = [0-9]+$' djob.trace | grep -oE '[0-9]+$')
[[ $rc = 0 && $out = $'hi\nafter' && -z $rerr && $launched = 1 ]] \
   && grep -qE "^$child execve\(\"/bin/echo\", \[\"/bin/echo\", \"hi\"\]" djob.trace; chk 55.214
rm -f djob.trace

# 55.215 a reader of a function's output sees its end when the function
# returns, though the function's job still runs: the job's own redirect
# leaves it no copy of the reader's pipe. Base's wrapper kept the displaced
# descriptor open until the job ended, so `f | /bin/cat` and `$(exec f)`
# waited out the sleep and the harness timed out
# (bug-job-redirect-holds-displaced-descriptor)
run_sash 'fn f {
  /bin/sleep 30 >/dev/null &
  echo $!
}
f | /bin/cat
str t=$(exec f)
echo "${t:!}"'
[[ $rc = 0 && -z $err && -z $rerr && $out =~ ^([0-9]+)$'\n'([0-9]+)$ ]] \
   && p1=${BASH_REMATCH[1]} p2=${BASH_REMATCH[2]} \
   && djob_alive "$p1" && djob_alive "$p2"; chk 55.215

# 55.216 the same for the program's own reader, the harness's `$( )`, which
# ends with the program while its job still sleeps. Base's wrapper held the
# program's stdout until the sleep ended
run_sash '/bin/sleep 30 >/dev/null &
echo $!'
[[ $rc = 0 && -z $err && -z $rerr ]] && djob_alive "$out"; chk 55.216

# 55.217 (control) a function job keeps its wrapper: `$!` is the wrapper,
# which `wait` reaps with the function's status, and the function's command
# runs as the wrapper's child with a pid of its own, failing uncaught there
run_sash 'fn g { /bin/sh -c '\''echo $$; exit 6'\'' }
g &
int p=$!
int r=$(wait $p)
int s=$(waitstatus)
echo "p=$p r=$r s=$s"
echo after'
[[ $rc = 0 && -z $err && $rerr = './test_bin: /bin/sh: command failed (exit 6)' \
   && $out =~ ^([0-9]+)$'\n'p=([0-9]+)\ r=([0-9]+)\ s=6$'\n'after$ ]] \
   && [[ ${BASH_REMATCH[1]} != "${BASH_REMATCH[2]}" \
         && ${BASH_REMATCH[2]} = "${BASH_REMATCH[3]}" ]]; chk 55.217

# 55.218 SB4086: an `exec` that is a background job's whole command is
# redundant, since the job's child already execs a lone command. One error,
# with taint checking and without: plain, with arguments and redirects,
# under a `-`, in a function body, and before a builtin's or a function's
# name, which the parser cannot tell from an external's. Base accepted each
# (55.128). In a multi-line body the error also cascades to SB4072 at the
# body's `}` (bug-parse-error-in-block-cascades-sb4072)
djob_redundant() {
    local loc=$1 src=$2 taint
    for taint in "" --no-taint; do
        SASH_CFLAGS=$taint run_sash "$src"
        [[ $rc != 0 && -z $out \
           && $err == *":$loc: error [SB4086] \`exec\` is redundant before a background job — the job's child already execs a single command, so \`\$!\` is that command; drop the \`exec\` and keep the \`&\` (\`cmd &\`)" \
           && $(grep -cE 'error \[SB[0-9]{4}\]' <<< "$err") = 1 ]] || return 1
    done
}
bad=0
djob_redundant 1:1 $'exec /bin/true &\n- wait' || bad=1
djob_redundant 1:1 $'exec /bin/echo hi >/dev/null 2>&1 &\n- wait' || bad=1
djob_redundant 1:3 $'- exec /bin/sh -c "exit 3" &\n- wait' || bad=1
djob_redundant 1:3 $'- exec /bin/echo hi >/dev/null &\n- wait' || bad=1
djob_redundant 1:1 $'exec echo hi &\n- wait' || bad=1
djob_redundant 2:1 $'fn f { /bin/true }\nexec f &\n- wait' || bad=1
djob_redundant 1:8 $'fn f { exec /bin/echo hi & }\nf\n- wait' || bad=1
djob_redundant 1:10 $'fn f { - exec /bin/echo hi >/dev/null & }\nf\n- wait' || bad=1
[[ $bad = 0 ]]; chk 55.218

# 55.219 (control) the `exec` forms that still do work in a job: a list's
# `exec` replaces the child that ran the list's left side, and a function
# job's child execs from inside the function, after a command or without one
run_sash 'fn r { exec /bin/echo two }
fn k { /bin/true; exec /bin/echo three }
/bin/true && exec /bin/echo one &
- wait
r &
- wait
k &
- wait
echo four'
[[ $rc = 0 && $out = $'one\ntwo\nthree\nfour' && -z $err && -z $rerr ]]; chk 55.219

# 55.220 direct jobs with arguments, redirects and a `-` mark: each
# command's own pid is `$!` and the pid `wait` reaps, and each status
# reaches `$(waitstatus)` unreported. The second target's subscript calls an
# integer function with a job of its own, which the job's child runs before
# it execs. Base's pids were the wrappers', and it reported the first job's
# exit 5
run_sash 'fn g -> int {
  /bin/true &
  - wait
  return 1
}
array a=(x.out djob.out)
/bin/sh -c '\''echo $$; exit "$1"'\'' sh 5 >djob.plain &
int p=$!
int r=$(wait $p)
int s=$(waitstatus)
- /bin/sh -c '\''echo $$; exit 4'\'' >${a[$(( (g) ))]:?missing} &
int q=$!
int t=$(wait $q)
int u=$(waitstatus)
echo "$p $r $s"
/bin/cat djob.plain
echo "$q $t $u"
/bin/cat djob.out'
[[ $rc = 0 && -z $err && -z $rerr \
   && $out =~ ^([0-9]+)\ ([0-9]+)\ 5$'\n'([0-9]+)$'\n'([0-9]+)\ ([0-9]+)\ 4$'\n'([0-9]+)$ ]] \
   && [[ ${BASH_REMATCH[1]} = "${BASH_REMATCH[2]}" && ${BASH_REMATCH[1]} = "${BASH_REMATCH[3]}" \
         && ${BASH_REMATCH[4]} = "${BASH_REMATCH[5]}" && ${BASH_REMATCH[4]} = "${BASH_REMATCH[6]}" ]]; chk 55.220
rm -f djob.plain djob.out

set -e
tally
