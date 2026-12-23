#!/bin/bash
# spec/trace.sh — DD#138: `--trace` debug runtime and `NB` notes.
#
# `sash --trace` links the debug variant of the runtime. It records fork,
# exec (argv), exec failure, child reaping, directory changes, exit and `NB`
# notes, one line per record, to fd 99: the caller's descriptor when one is
# open at launch, otherwise a private /tmp/sash-trace.PROGRAM.PID.XXXXXX.
# `NB` evaluates its words like `:` but leaves status untouched and writes
# only to that sink. Without native `--trace` a note is refused.
#
# The DD#32 branch trace (`tr.1`-`tr.5`, SASH_TRACE) is retired.
#
# Native-only: the C backend has no debug runtime, so this suite exits there
# (like convert.sh) and its plan is counted in native alone.
set -eu
. common.sh
setup trace
[[ ${SASH_MODE:-native} != native ]] && exit 0
plan=24
echo "1..$plan" >&3

set +e

# Compile $1 with --trace and run it with fd 99 on $PWD/trace.log. Sets rc,
# out, rerr (runtime stderr), err (compiler stderr) and tl: the records with
# the time and pid columns removed.
nb_run() {
    local src=$1
    rm -f nb_bin trace.log
    err=$(${SASH:-sash} --trace -c "$src" -o ./nb_bin 2>&1 >/dev/null)
    rc=$?
    out="" rerr="" tl=""
    (( rc == 0 )) || return
    out=$(timeout "$SPEC_TIMEOUT" ./nb_bin </dev/null 2>rt.err 99>trace.log)
    rc=$?
    rerr=$(<rt.err)
    tl=$(cut -d' ' -f3- trace.log)
}

# Compile only; sets rc and err.
nb_compile() {
    err=$(${SASH:-sash} "$@" 2>&1 >/dev/null)
    rc=$?
}

# ── Admission ───────────────────────────────────────────────────────────

# nb.1 a note without --trace is refused, naming the rule
printf 'NB note\necho hi\n' > n1.sb
nb_compile n1.sb -o n1
[[ $rc != 0 && $err == *SB5110* && ! -e n1 ]]; chk nb.1

# nb.2 ...and in IR export, whose output never contains a note
nb_compile --emit-ir n1.sb
[[ $rc != 0 && $err == *SB5110* ]]; chk nb.2

# nb.3 --trace is native-only
printf 'echo hi\n' > n3.sb
nb_compile --trace --emit-c n3.sb
[[ $rc != 0 && $err == *"--trace is native-only"* ]]; chk nb.3

# nb.4 a note must be a statement of its own
nb_run '/bin/true && NB note'
[[ $rc != 0 && $err == *SB5111* ]]; chk nb.4

# nb.5 under --trace fd 99 belongs to the runtime; without it, it is ordinary
printf 'echo hi 99>f\n/bin/cat f\n' > n5.sb
nb_compile --trace n5.sb -o n5t; t=$rc terr=$err
nb_compile n5.sb -o n5
[[ $t != 0 && $terr == *SB5112* && $rc = 0 ]]; chk nb.5

# nb.6 a note cannot separate a capture from its attest
nb_run 'str v=$(/bin/echo x)
NB between
attest v [[ $v == x ]]
echo $v'
[[ $rc != 0 && $err == *SB5088* ]]; chk nb.6

# nb.7 a note's reads are ordinary checked reads
nb_run 'NB "$(getenv HOME)"'
[[ $rc != 0 && $err == *SB5020* ]]; chk nb.7

# nb.8 a variable read only by a note is not dead under --trace
nb_run 'str v=kept
NB "v=$v"
echo done'
[[ $rc = 0 && $out = done && $tl == *"NB v=kept"* ]]; chk nb.8

# ── Notes are invisible to the program ──────────────────────────────────

# nb.9 stdout and capture contents are unchanged; the note goes to the sink
nb_run 'fn f {
    NB inside-f
    echo body
}
str v=$(f)
NB "got [$v]"
echo "[$v]"'
[[ $rc = 0 && $out = '[body]' && -z $rerr && $tl == *"NB inside-f"* \
   && $tl == *"NB got [body]"* ]]; chk nb.9

# nb.10 status is untouched: a handling branch may read $? after notes
nb_run '/bin/sh -c "exit 4" || {
    NB first
    NB second
    echo "s=$?"
}'
[[ $rc = 0 && $out = s=4 ]]; chk nb.10

# nb.11 the job-PID latch survives a note
nb_run '/bin/true &
NB spawned
int p=$!
- wait
echo $(( p > 0 ))'
[[ $rc = 0 && $out = 1 ]]; chk nb.11

# nb.12 an explicit exit after a note keeps its status, and is recorded
nb_run 'NB before-exit
exit 6'
[[ $rc = 6 && $tl = $'NB before-exit\nexit 6' ]]; chk nb.12

# ── Runtime records ─────────────────────────────────────────────────────

# nb.13 fork, exec with exact argv, reap with exit status, cd, exit
nb_run 'cd /tmp
/bin/echo "a b" c >/dev/null
- /bin/false
exit 2'
shapes=$(sed -E 's/^(fork|reap) [0-9]+/\1 PID/' <<< "$tl")
# Either child may exec before its parent records the successful fork.
shapes=${shapes/$'exec /bin/echo a\\x20b c\nfork PID'/$'fork PID\nexec /bin/echo a\\x20b c'}
shapes=${shapes/$'exec /bin/false\nfork PID'/$'fork PID\nexec /bin/false'}
expected='cd /tmp
fork PID
exec /bin/echo a\x20b c
reap PID exit=0
fork PID
exec /bin/false
reap PID exit=1
exit 2'
[[ $rc = 2 && $shapes = "$expected" ]]; chk nb.13

# nb.14 the exec record comes from the child, the fork and reap from the parent
nb_run '/bin/true'
parent=$(awk '$3 == "fork" { print $2 }' trace.log)
child=$(awk '$3 == "fork" { print $4 }' trace.log)
[[ $rc = 0 && -n $parent && $(awk '$3 == "exec" { print $2 }' trace.log) = "$child" \
   && $(awk '$3 == "reap" { print $2 " " $4 }' trace.log) = "$parent $child" ]]; chk nb.14

# nb.15 a signal death is reported as the signal
nb_run "/bin/sh -c 'kill -TERM \$\$' || :"
[[ $rc = 0 && $tl == *"reap "*" signal=15"* ]]; chk nb.15

# nb.16 an exec failure reports the path and errno
victim=$PWD/vanish
cp /bin/true "$victim"
cat > n16.sb <<EOF
- $victim
EOF
nb_compile --trace n16.sb -o n16; c16=$rc
rm -f "$victim"
./n16 </dev/null 99>n16.log >/dev/null 2>&1
[[ $c16 = 0 && $(cut -d' ' -f3- n16.log) == *"exec-failed $victim errno=2"* ]]; chk nb.16

# nb.17 an over-long note is cut at the buffer and marked
nb_run 'str big=x
int i
for (( i = 0; i < 12; i++ )) { big="$big$big" }
NB "$big"'
line=$(grep ' NB ' trace.log)
[[ $rc = 0 && ${#line} = 4095 && $line == *... ]]; chk nb.17

# ── The sink ────────────────────────────────────────────────────────────

# nb.18 with fd 99 closed, records go to a private file in /tmp
printf 'NB fallback\n/bin/true\n' > n18.sb
nb_compile --trace n18.sb -o nb18prog
before=$(ls /tmp/sash-trace.nb18prog.* 2>/dev/null)
./nb18prog </dev/null 99>&- >/dev/null 2>&1; r18=$?
made=$(ls /tmp/sash-trace.nb18prog.* 2>/dev/null | grep -vxF "$before")
mode=$(stat -c %a "$made" 2>/dev/null)
[[ $r18 = 0 && $(wc -l <<< "$made") = 1 && $mode = 600 \
   && $(cat "$made") == *" NB fallback"* && $(cat "$made") == *" exec /bin/true"* ]]; chk nb.18
rm -f $made

# nb.19 external programs do not inherit the trace descriptor
nb_run '/bin/sh -c "if test -e /dev/fd/99; then echo leaked; else echo closed; fi"'
[[ $rc = 0 && $out = closed ]]; chk nb.19

# nb.20 the embedded source is the program as written, notes included
nb_run 'NB embedded
echo hi'
src=$(${SASH:-sash} --extract nb_bin source)
[[ $rc = 0 && $src == *"NB embedded"* ]]; chk nb.20

# nb.21 a note's call is a call: a function only a note calls is reached
# (SB5116, DD#86)
nb_run 'fn head { echo "${A[0]}" }
fn relay_head { head =A }
fn greet(who) { echo "hi $who" }
array words=(first)
str name=bob
NB "$(relay_head =words) $(greet $name)"
echo done'
[[ $rc = 0 && $out = done && $tl == *"NB first hi bob"* ]]; chk nb.21

# A note's reads and calls are ordinary checked ones (rule 5), so a note can
# decide a type or dispose of an acquisition. The binary's program is checked
# once, as written; nothing re-checks it with its notes removed.

# nb.23 a DD#141 parameter typed only by a note's call
nb_run 'fn f(x) { int y=$x; echo $y }
int n=3
NB "$(f $n)"
echo hi'
[[ $rc = 0 && $out = hi && -z $err && $tl == *"NB 3"* ]]; chk nb.23

# nb.24 a DD#100 slot typed only by a note's call
nb_run 'fn f { int k=${A[0]}; echo $k }
int array a=(4)
NB "$(f =a)"
echo hi'
[[ $rc = 0 && $out = hi && -z $err && $tl == *"NB 4"* ]]; chk nb.24

# nb.25 an acquisition disposed of only by a note's forced read (DD#128
# rule 9), so the next write is legal
printf '%s\n' 'str x' 'readline x' 'NB "${x:!}"' 'x=foo' 'echo "${x:!}"' > nbacq.sb
rm -f nbacq acq.log
nb_compile --trace nbacq.sb -o nbacq
out="" notes=""
if (( rc == 0 )); then
    out=$(timeout "$SPEC_TIMEOUT" ./nbacq <<< input 2>/dev/null 99>acq.log)
    rc=$?
    notes=$(cut -d' ' -f3- acq.log)
fi
[[ $rc = 0 && $out = foo && -z $err && $notes == *"NB input"* ]]; chk nb.25

set -e
tally
