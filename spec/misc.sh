#!/bin/bash
# spec/misc.sh — miscellaneous compiler tests (DD#5, DD#6, DD#15, DD#20, DD#32, DD#37, DD#38, DD#52)
set -eu
. common.sh
ir_check=$PWD/ir-json.py
setup misc
plan=229
echo "1..$plan" >&3

set +e

# 5.1 $(cmd) inside heredoc → compile error
run_sash 'cat <<EOF
today is $(date)
EOF'
[[ $rc != 0 && -z $out && -n $err ]]; chk 5.1

# 6.1 ${!var} indirect expansion → compile error
run_sash 'x=HOME; echo ${!x}'
[[ $rc != 0 && -z $out && -n $err ]]; chk 6.1

# ── DD#104: --emit-ir, the structural IR capture ──────────────────────────
# Inert JSON with linked checked facts. Parse it rather than matching layout.
run_sash_emit_ir() {
    local source=$1
    shift
    rc=-1 out="" err=""
    printf '%s\n' "$source" > .input.sash
    timeout "${SPEC_COMPILE_TIMEOUT:-$SPEC_TIMEOUT}" "${SASH:-sash}" --emit-ir "$@" .input.sash \
        </dev/null > ir.json 2> err
    rc=$?
    out=$(<ir.json)
    err=$(<err)
    rm -f .input.sash err
}

# --- 104.x: --emit-ir capture ---
# native-only, and NOT a c-backend gap: the helper above runs `sash --emit-ir`
# directly, a backend-independent CLI surface that terminates before any
# codegen. c mode would re-run identical commands. Audited 2026-09-13.

# Schema and both absent handlers are explicit.
if in_modes native; then
    run_sash_emit_ir 'echo hello'
    [[ $rc = 0 && -z $err ]] && python3 "$ir_check" envelope ir.json; chk jir.1
else
    skip_chk jir.1
fi

# The structural command and its resolved meaning stay separate and linked.
if in_modes native; then
    run_sash_emit_ir 'echo hello'
    [[ $rc = 0 && -z $err ]] && python3 "$ir_check" command ir.json; chk jir.2
else
    skip_chk jir.2
fi

# Arithmetic and loops retain their source structure.
if in_modes native; then
    run_sash_emit_ir 'int n=3
while (( n > 0 )); do
  n=$(( n - 1 ))
done'
    [[ $rc = 0 && -z $err ]] && python3 "$ir_check" arithmetic_loop ir.json; chk jir.3
else
    skip_chk jir.3
fi

# Handlers are distinct roots; explicit discard and an ERR attempt differ.
if in_modes native; then
    run_sash_emit_ir 'fn cleanup { echo cleanup }
echo hi
EXIT {
echo bye
}
ERR { - echo failed; : cleanup }'
    [[ $rc = 0 && -z $err ]] && python3 "$ir_check" handlers ir.json; chk jir.4
else
    skip_chk jir.4
fi

# 104.6-104.8 the capture never holds an arithmetic `++`/`--` or `a[i]`
# mutation node. `emit_ir` renders the post-validate AST, and by then every
# such form has been lowered away by `parse::lower_arith_command` (a top-level
# mutation, and a C-style `for` header) or rejected by validate (SB4020) —
# `ir::ARITH_IR_MUTATION_INVARIANT`. A probe over the whole sweep confirmed
# the two emitters were never reached, so they are gone and the arms ICE;
# these pin the lowering that keeps that true. A regression would surface as
# an ICE here rather than as a silently different capture.

# 104.6 `(( a++ ))` is captured as an assignment of `a + 1`, not an incdec node
if in_modes native; then
    run_sash_emit_ir 'int a=1; (( a++ )); echo $a'
    [[ $rc = 0 && -z $err ]] && python3 "$ir_check" increment ir.json; chk jir.5
else
    skip_chk jir.5
fi

# A compound cell assignment retains its operator and one index expression;
# its RHS no longer contains a second copy of the cell read.
if in_modes native; then
    run_sash_emit_ir 'fn key -> int { return 0 }
int array v=(1 2)
(( v[(key)] += 5 ))
echo $v[0]'
    [[ $rc = 0 && -z $err ]] && python3 "$ir_check" cell ir.json; chk jir.6
else
    skip_chk jir.6
fi

# C-for retains four source sections, including omission. Header mutation
# still uses the shared arithmetic normalization instead of an incdec node.
if in_modes native; then
    run_sash_emit_ir 'int i=0; for (( i=0; i<2; i++ )); do echo $i; done'
    full_ok=0
    [[ $rc = 0 && -z $err ]] && cp ir.json full-loop.json && full_ok=1
    run_sash_emit_ir 'for (( ;; )) { echo hi; break }'
    [[ $full_ok = 1 && $rc = 0 && -z $err ]] \
        && python3 "$ir_check" c_for ir.json full-loop.json; chk jir.7
else
    skip_chk jir.7
fi

# 104.4 a literal containing a quote and a backslash is escaped for the data
#       reader rather than terminating the string early.
#       The source must carry the quote in a single-quoted string: under DD#64
#       there is no `\\"` inside `"…"`, so the old spelling `x="a\\"b"` closed the
#       string at the backslash and left a third, unterminated `"` running to
#       end-of-source. That used to compile silently; it is SB4057 now.
if in_modes native; then
    run_sash_emit_ir "x='a\\\"b'; echo \$x"
    [[ $rc = 0 && -z $err ]] && python3 "$ir_check" escaping ir.json; chk jir.8
else
    skip_chk jir.8
fi

# These are producer checks too, not measurements of the C backend.
if in_modes native; then
    run_sash_emit_ir "int big=\$((9007199254740993)) low=\$((-9223372036854775808))
str empty='' nul=\$'\\@' unicode=\$'\\u00e9' digits=00042
echo \"\$big\" \"\$low\" \"\$empty\" \"\$nul\" \"\$unicode\" \"\$digits\""
    [[ $rc = 0 && -z $err ]] && python3 "$ir_check" exact_values ir.json; chk jir.12
else
    skip_chk jir.12
fi

if in_modes native; then
    collection_source='fn fill { A+=($1) }
fn relay { fill $1 =A }
fn sizes { echo $(len A) $(len B) $(len C) $(len D) }
fn head { echo "${A[0]}" }
fn relay_head { head =A }
fn optional { echo "$1" "${2:-fallback}" }
fn variadic { /bin/echo "$1" @args }
fn three -> int { return 3 }
array words=(first)
int array nums=(2)
map names=([k]=v)
int map counts=([k]=3)
sizes =words =nums =names =counts
relay next =words
relay_head =nums
optional one
variadic one two
(( n = (three) + 1 ))
echo $n
for word in @words { echo "$word" }'
    run_sash_emit_ir "$collection_source"
    [[ $rc = 0 && -z $err ]] && python3 "$ir_check" collections ir.json; chk jir.13
    cp ir.json first.json
    deterministic=1
    for attempt in 1 2 3; do
        run_sash_emit_ir "$collection_source"
        [[ $rc = 0 && -z $err ]] && cmp -s ir.json first.json || deterministic=0
    done
    [[ $deterministic = 1 ]] &&
        python3 "$ir_check" envelope first.json; chk jir.14
else
    skip_chk jir.13
    skip_chk jir.14
fi

if in_modes native; then
    run_sash_emit_ir 'fn number -> int { return 7 }
fn predicate { return [[ $1 == yes ]] }
fn write_text { echo text }
int n=$(number) m=$((number))
str upper=$(toupper abc) text=$(write_text)
str fallback=$(getenv IR_JSON_ABSENT fallback)
attest fallback [[ -n $fallback ]]
str raw=$(- getenv IR_JSON_ABSENT)
attest raw [[ $raw == "" ]]
if predicate yes { echo "$n" "$m" "$upper" "$text" "$fallback" "$raw" }'
    [[ $rc = 0 && -z $err ]] && python3 "$ir_check" capture_results ir.json; chk jir.15
else
    skip_chk jir.15
fi

if in_modes native; then
    run_sash_emit_ir 'fn read_row { if readline row { attest row [[ -n $row ]]; echo "$row" } }
str kernel=$(/bin/echo input)
attest kernel [[ $kernel == input ]]
str buffered=$(echo text)
str reader=$(read_row)
echo "$kernel" "$buffered" "$reader"'
    [[ $rc = 0 && -z $err ]] && python3 "$ir_check" observations ir.json; chk jir.16
else
    skip_chk jir.16
fi

if in_modes native; then
    run_sash_emit_ir 'echo hello' --no-taint-cst
    [[ $rc = 0 && -z $err ]] \
        && python3 "$ir_check" provenance ir.json bypassed enforced; chk jir.17
else
    skip_chk jir.17
fi

if in_modes native; then
    unsafe_source='str input=$(- getenv IR_JSON_ABSENT); echo "$input"'
    run_sash_emit_ir "$unsafe_source" --no-taint-cst
    refused=0
    [[ $rc != 0 && $err == *'SSA taint backstop'* && ! -s ir.json ]] && refused=1
    timeout 10 "${SASH:-sash}" --manifest --no-taint-cst -c "$unsafe_source" >manifest.out 2>manifest.err
    manifest_rc=$?
    run_sash_emit_ir "$unsafe_source" --no-taint
    [[ $refused = 1 && $manifest_rc = 0 && ! -s manifest.err && $rc = 0 && -z $err ]] \
        && python3 "$ir_check" provenance ir.json bypassed bypassed; chk jir.18
else
    skip_chk jir.18
fi

if in_modes native; then
    run_sash_emit_ir 'const fixed=yes
    fn private { str item=local; echo "$fixed" "$item" }
    fn second { int item=2; echo "$fixed" "$item" }
    fn third { str item=capture; echo "$fixed" "$item" }
    str captured=$(third)
array _fresh=(one)
private 7>/dev/null 9>&7
    second
    echo "$fixed" "$captured" "$(join _fresh)"
EXIT {}
ERR {}'
    # jir.21 replaces jir.19, whose capture owned an `item`: a capture has no
    # scope under DD139, so `third` owns it
    [[ $rc = 0 && -z $err ]] && python3 "$ir_check" storage ir.json; chk jir.21
else
    skip_chk jir.21
fi

if in_modes native; then
    run_sash_emit_ir 'str empty="" text=abc
array letters=(a b)
echo "${empty:-}" "${text:?needed}" "${text:1:2}" "${text:!}" ${empty:~}
/bin/echo @{letters:-} @{letters:~} @{letters:?} @{letters:!~}'
    [[ $rc = 0 && -z $err ]] && python3 "$ir_check" modifiers ir.json; chk jir.20
else
    skip_chk jir.20
fi

# DD#141: a named parameter is a source node. The facts link it to its
# binding, its place in the signature and the type the calls decide.
if in_modes native; then
    run_sash_emit_ir 'fn add(x, y) -> int { return $(( x + y )) }
fn greet(str who, int n) { echo "$who $n ${args[0]:-none}" }
fn literal(p) { echo "$p" }
fn pos { echo "$1" }
(( i = (add 3 4) ))
greet bob $i extra
literal word
pos z'
    [[ $rc = 0 && -z $err ]] && python3 "$ir_check" parameters ir.json; chk jir.22
else
    skip_chk jir.22
fi

# 20.30 lastpipe always on
run_sash 'echo hello | readline x; attest x [[ $x == hello ]]; echo $x'
[[ $rc = 0 && $out = "hello" && -z $err ]]; chk 20.30

# 20.31 `case` is removed (DD#66) — rejected as a reserved word (this also
#      subsumes the old extglob `@()` reject, which lived inside a case arm)
run_sash 'case x in @(a|b)) echo yes;; esac'
[[ $rc != 0 && -z $out && -n $err ]]; chk 20.31

# 20.32 globstar ** rejected
run_sash 'for f in **/*.sh; do echo $f; done'
[[ $rc != 0 && -z $out && -n $err ]]; chk 20.32

# 20.33 pipefail always on
run_sash '/bin/false | /bin/true'
[[ $rc != 0 && -z $err ]]; chk 20.33

# --- 32.x: embedded source section ---
# native-only by construction, NOT a suppressed defect: the section lives in
# the ELF that Cranelift links. c mode produces a gcc-linked binary with no
# .sash_source at all, so there is nothing to assert. Audited 2026-09-13.

# 32.1 binary contains .sash_source section (native ELF only)
if in_modes native; then
    echo 'echo hello' > .input.sash
    sash .input.sash -o .binary 2>err
    rc=$?; err=$(<err)
    objdump -h .binary 2>/dev/null | grep -q sash_source
    [[ $? = 0 && $rc = 0 && -z $err ]]; chk 32.1
else
    skip_chk 32.1
fi

# 32.2 sash --extract dumps embedded source (native ELF only)
if in_modes native; then
    sash --extract .binary > out 2>err
    rc=$?; out=$(<out); err=$(<err)
    [[ $rc = 0 && $out == *"echo hello"* && -z $err ]]; chk 32.2
else
    skip_chk 32.2
fi

# 37.1 <(cmd) process substitution rejected
run_sash 'diff <(echo a) <(echo b)'
[[ $rc != 0 && -z $out && -n $err ]]; chk 37.1

# 37.2 >(cmd) process substitution rejected
run_sash 'echo hello > >(cat)'
[[ $rc != 0 && -z $out && -n $err ]]; chk 37.2

# 38.1 ( cmd ) subshell → compile error
run_sash '( echo hello )'
[[ $rc != 0 && -z $out && -n $err ]]; chk 38.1

# 38.4 background with &
run_sash 'echo bg &
- wait'
[[ $rc = 0 && -z $err ]]; chk 38.4

# 38.5 $! stores last bg pid
run_sash '/bin/sleep 0 &
echo $!'
[[ $rc = 0 && -n $out && -z $err ]]; chk 38.5

# 52.1 ${var@U} rejected
run_sash 'x=hello; echo ${x@U}'
[[ $rc != 0 && -z $out && -n $err ]]; chk 52.1

# 52.2 ${var@u} rejected
run_sash 'x=hello; echo ${x@u}'
[[ $rc != 0 && -z $out && -n $err ]]; chk 52.2

# 52.3 ${var@L} rejected
run_sash 'x=hello; echo ${x@L}'
[[ $rc != 0 && -z $out && -n $err ]]; chk 52.3

# 52.4 ${var@Q} rejected
run_sash 'x=hello; echo ${x@Q}'
[[ $rc != 0 && -z $out && -n $err ]]; chk 52.4

# 52.5 ${var@E} rejected
run_sash 'x=hello; echo ${x@E}'
[[ $rc != 0 && -z $out && -n $err ]]; chk 52.5

# 52.6a ${var^^} dropped (DD#65) — use $(toupper); rejects SB4034
run_sash 'x=hello; echo ${x^^}'
[[ $rc != 0 && -z $out && $err == *SB4034* ]]; chk 52.6a

# 52.6b ${var,,} dropped (DD#65) — use $(tolower); rejects SB4034
run_sash 'x=HELLO; echo ${x,,}'
[[ $rc != 0 && -z $out && $err == *SB4034* ]]; chk 52.6b

# --- DD#54 sash-expand pipeline ---

# 54.1 sash-expand output parsed into a config map (DD#99: `mapfile -m` is
# replaced by `matchall` + array->map, which also splits on the FIRST `=`
# only, so a value may contain one).
printf 'NAME=Alice\nGREETING="Hello ${NAME}"\n' > sash_test_config.conf
EXPAND=$(which sash-expand)
run_sash "s=\$($EXPAND sash_test_config.conf); attest s [[ -n \$s ]]; - matchall \$s \"([^=\\x0a]*)=([^\\x0a]*)\" p; map config = @{p:~}; echo \${config[GREETING]}"
[[ $rc = 0 && $out = "Hello Alice" && -z $err ]]; chk 54.1

# --- DD#75 §1: punctuation specials are sugar for the keyword forms ---
# Both spellings compile to the same node/behaviour: $$ ≡ $(getpid),
# $? ≡ $(status), $! ≡ $(getcpid). The keyword form is canonical (docs,
# diagnostics, sash-convert); the punctuation form is accepted input sugar.
# spv.1 $$ and $(getpid) are the same value (this process's pid)
run_sash 'p=$$; q=$(getpid); (( p == q )) && echo Y'
[[ $rc = 0 && $out = "Y" && -z $err ]]; chk spv.1
# spv.2 $? sugar reads a failure's status (/bin/false → 1)
run_sash '/bin/false || echo $?'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk spv.2
# spv.3 $(status) keyword reads the same status
run_sash '/bin/false || echo $(status)'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk spv.3
# spv.4 $! and $(getcpid) are the same value. Both have to be read in the
# one statement after the `&` — DD#126 makes the child-pid latch readable
# only there. This spec used to assert they agreed *with no background job
# at all*, which they did: both were empty. That agreement was the bug
# `bug-bg-pid-slot-unavailable` names, not a property worth pinning.
run_sash '/bin/sleep 0 &
[[ "$!" == "$(getcpid)" ]] && echo Y'
[[ $rc = 0 && $out = "Y" && -z $err ]]; chk spv.4

# spv.5-spv.8 DD#111: the sugar is desugared in the FRONT END, so `$$` and
# `$(getpid)` are one node downstream and cannot disagree about type. They
# used to: `$(getpid)` was Int while `$$` was a String SimpleExpansion, so
# `int b=$$` was SB4030 "cannot assign string value to int variable" for a
# value that is a number. Same fault `$!` had before a875d58.
# spv.5 `int b=$$` compiles — this was the bug
run_sash 'int b=$$; echo "[$b]"'
[[ $rc = 0 && $out =~ ^\[[0-9]+\]$ && -z $err ]]; chk spv.5
# spv.6 and the converse now holds too: `$$` is int, so a string sink needs
# the quote conversion, exactly as for any other int.
run_sash 'str c=$$; echo "[$c]"'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk spv.6
# spv.7 quoting is that conversion. NOTE: this one does NOT prove the desugar
# — it passes with `magic_sugar_expansion` neutered too, because a String
# SimpleExpansion inside "..." is a string either way. It is a regression guard
# on the conversion, not evidence for DD#111. spv.5/6/8 are the proof (all
# three fail under that neuter).
run_sash 'str d="$$"; echo "[$d]"'
[[ $rc = 0 && $out =~ ^\[[0-9]+\]$ && -z $err ]]; chk spv.7
# spv.8 both spellings agree in an int context (spv.1 pins the string context)
run_sash 'int e=$(getpid); int f=$$; if (( e == f )) { echo Y }'
[[ $rc = 0 && $out = "Y" && -z $err ]]; chk spv.8

# ── Heap exhaustion and slurp limits (bug-heap-exhaustion-silent-segv) ──
# The runtime heap is a fixed region and heap_4 returns NULL when it is
# exhausted. Nothing checked, so the next write dereferenced NULL and the
# program died with SIGSEGV, silently. These pin "fail loudly"; DD#107
# settles the capacity question (256 MB default, `--heap-size` to change it).
#
# hp.1-hp.3 compile with a deliberately tiny heap. Exhaustion is then a
# property of the *stated* ceiling rather than of whatever the default
# happens to be, so raising the default cannot silently stop testing the
# failure path — which is exactly what the old, capacity-dependent form
# would have done when DD#107 landed.
  /usr/bin/printf 'a\0%.0s' $(seq 1 20000) > hp_big.nul
  /usr/bin/printf 'x%.0s' $(seq 1 70000) > hp_wide.nul
  /usr/bin/printf '\0' >> hp_wide.nul
  /usr/bin/printf 'y%.0s' $(seq 1 30000) >> hp_wide.nul

  export SASH_CFLAGS=--heap-size=1M

  # hp.1 exceeding the heap is a clean diagnostic, not a segfault. 139 is
  # SIGSEGV; the point of the test is that the status is NOT 139.
  run_sash 'array a=()
int i=0
while (( i < 30000 )) {
  a[$i]="xxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"
  i=$(( i + 1 ))
}
echo $(len a)'
  [[ $rc != 0 && $rc != 139 && $rerr == *"out of memory"* ]]; chk hp.1

  # hp.2 ...and nothing reaches stdout, so a partial result is never
  # mistaken for a complete one
  [[ -z $out ]]; chk hp.2

  # hp.3 a bulk `read` past the heap goes the same way rather than segfaulting
  run_sash 'array a=()
read a < hp_big.nul
echo $(len a)'
  [[ $rc != 0 && $rc != 139 && $rerr == *"out of memory"* ]]; chk hp.3

  unset SASH_CFLAGS

  # hp.4 `sash_read_all` used to stop at a fixed 64 KiB, silently handing
  # back a prefix. A 100 KB stream with one separator must yield BOTH
  # elements — under the cap the tail was simply gone.
  run_sash 'array a=()
read a < hp_wide.nul
attest x in a [[ -n $x ]]
str e="${a[1]}"
echo "$(len a) $(strlen $e)"'
  [[ $rc = 0 && $out = "2 30000" && -z $err ]]; chk hp.4

  # hp.5 ...and the first element is its full 70000 bytes, not 65536
  run_sash 'array a=()
read a < hp_wide.nul
attest x in a [[ -n $x ]]
str e="${a[0]}"
echo $(strlen $e)'
  [[ $rc = 0 && $out = "70000" && -z $err ]]; chk hp.5

  # hp.6 DD#107: the default reservation absorbs 50k elements. The same
  # program is an out-of-memory abort under hp.1's 1 MB heap, so this pins
  # the raised default and not merely "some allocation succeeded".
  run_sash 'array a=()
int i=0
while (( i < 50000 )) {
  a[$i]="xxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"
  i=$(( i + 1 ))
}
echo $(len a)'
  [[ $rc = 0 && $out = "50000" && -z $rerr ]]; chk hp.6

  # hp.7 ...and `--heap-size` moves that ceiling: 30000 elements abort under
  # 1 MB (hp.1) and succeed under 16 MB. The flag is compiled in, so this
  # also pins that the emitted strong `sash_heap_size` displaces the weak
  # default in heap4.c at link time, in whichever backend is under test.
  SASH_CFLAGS=--heap-size=16M run_sash 'array a=()
int i=0
while (( i < 30000 )) {
  a[$i]="xxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"
  i=$(( i + 1 ))
}
echo $(len a)'
  [[ $rc = 0 && $out = "30000" && -z $rerr ]]; chk hp.7

# ── Command-substitution capture (sash_capture_drain) ──────────────────
# Three runtime functions and one inline codegen path each had their own
# copy of "drain the pipe and apply bash's $( ) rule", and the copies had
# drifted apart and away from bash. They now share `sash_capture_drain`.
  /usr/bin/printf 'x%.0s' $(seq 1 100000) > cap_big.txt

  # cap.1 a capture larger than the 64 KiB pipe buffer returns all of it.
  # The old fixed 64 KiB reader stopped there, so this did not truncate
  # quietly — the reader went away, the child took SIGPIPE, and the whole
  # program died with exit 141.
  run_sash 'str x=$(/bin/cat cap_big.txt)
attest x [[ -n $x ]]
echo $(strlen $x)'
  [[ $rc = 0 && $out = "100000" && -z $rerr ]]; chk cap.1

  # cap.2 ...and specifically not the SIGPIPE status
  [[ $rc != 141 ]]; chk cap.2

  # cap.3 bash strips EVERY trailing newline from $( ), not just one.
  # `$(printf 'a\n\n\n')` is "a" in bash; this returned "a\n\n" (len 3).
  run_sash 'str x=$(/bin/printf "a\n\n\n")
attest x [[ -n $x ]]
echo $(strlen $x)'
  [[ $rc = 0 && $out = "1" && -z $rerr ]]; chk cap.3

  # cap.4 output that is nothing but newlines strips to the empty string
  # rather than keeping the ones past the first
  run_sash 'str x=$(/bin/printf "\n\n\n")
attest x [[ -z $x ]]
echo "[$x]"'
  [[ $rc = 0 && $out = "[]" && -z $rerr ]]; chk cap.4

  # cap.5 interior newlines are untouched — only *trailing* ones go
  run_sash 'str x=$(/bin/printf "a\nb\n\n")
attest x [[ -n $x ]]
echo $(strlen $x)'
  [[ $rc = 0 && $out = "3" && -z $rerr ]]; chk cap.5

  # Single-echo captures must complete like every other stdout body.
  run_sash 'str text=$(echo $'"'"'a\n\n'"'"')
echo "[$text]"'
  [[ $rc = 0 && $out = "[a]" && -z $rerr ]]; chk captrim.1

  run_sash 'str input=$'"'"'a\@b\r\n\n'"'"'
str text=$(echo prefix "$input")
if [[ $text == $'"'"'prefix a\@b\r'"'"' ]] { echo "exact:$(strlen $text)" }'
  [[ $rc = 0 && $out = "exact:11" && -z $rerr ]]; chk captrim.2

  run_sash 'str only=$'"'"'\n\n'"'"'
str empty=$(echo "$only")
str interior=$(echo "$only" suffix)
echo "empty:[$empty]:$(strlen $interior)"'
  [[ $rc = 0 && $out = "empty:[]:9" && -z $rerr ]]; chk captrim.3

  run_sash 'str input=$'"'"'word\n\n'"'"'
echo "operand:[$(echo "$input")]"'
  [[ $rc = 0 && $out = "operand:[word]" && -z $rerr ]]; chk captrim.4

  # cap.6 capturing a user function's stdout goes through a different
  # runtime entry point (sash_capture_end). A NON-REGRESSION guard, not a
  # fixed bug: that path already stripped newlines correctly, and it
  # passes on both sides of the fix. It guards the reroute onto the shared
  # drain. The 64 KiB half of that path is cap.7/cap.8 below, which only
  # became reachable once the deadlock was gone.
  run_sash 'fn emit {
  /bin/printf "hello\n\n\n"
}
str x=$(emit)
attest x [[ -n $x ]]
echo $(strlen $x)'
  [[ $rc = 0 && $out = "5" && -z $rerr ]]; chk cap.6

  # A captured function body runs *in-process*: sash_capture_start points
  # fd 1 at a sink, the body runs, and sash_capture_end reads afterwards.
  # Nothing drains while the body writes. With a pipe as the sink that is a
  # deadlock, not a truncation — past the 64 KiB pipe buffer the writer
  # blocks forever waiting for a reader that cannot start until it returns.
  # The sink is a memfd for exactly this reason: an ordinary file never
  # blocks, but is still an fd, so redirects and forked children still work.
  # Pre-fix these three hit the hang guard (rc 124), not a wrong answer.

  # cap.7 in-process writes past the pipe buffer: ~450 KB from echo alone.
  # This body is *pure*, so it also exercises userspace buffer growth from
  # the 256-byte initial allocation up to ~500 KB.
  run_sash 'fn emit {
  int i=0
  while (( i < 20000 )); do
    echo "line-of-text-number-$i"
    (( i++ ))
  done
}
str x=$(emit)
attest x [[ -n $x ]]
echo $(strlen $x)'
  [[ $rc = 0 && $out = "508889" && -z $rerr ]]; chk cap.7

  # cap.8 the same wall via an *external* command inside the body. The
  # original filing named only in-process writes; a forked child inherits
  # fd 1 and blocks on the same buffer, so this hung too.
  run_sash 'fn emit {
  /bin/cat cap_big.txt
}
str x=$(emit)
attest x [[ -n $x ]]
echo $(strlen $x)'
  [[ $rc = 0 && $out = "100000" && -z $rerr ]]; chk cap.8

  # cap.9 ...and not by silently swallowing the hang guard
  [[ $rc != 124 ]]; chk cap.9

  # cap.10 a redirect *inside* a captured body still reaches the file, and
  # its output stays out of the capture. A NON-REGRESSION guard: it passes
  # on both sides of the fix. It pins why the sink stays an fd rather than
  # becoming a userspace buffer — a buffer keyed on "fd == 1" would swallow
  # the redirected write and lose the file, and nothing else would notice.
  run_sash 'fn emit {
  echo hidden > cap_redir.txt
  echo visible
}
str x=$(emit)
attest x [[ -n $x ]]
str f=$(/bin/cat cap_redir.txt)
attest f [[ -n $f ]]
echo "[$x][$f]"'
  [[ $rc = 0 && $out = "[visible][hidden]" && -z $rerr ]]; chk cap.10

  # cap.11 in-process and forked writes interleave in issue order. Also a
  # NON-REGRESSION guard — a pipe ordered these correctly too. It pins the
  # property the memfd has to preserve: fd 1 and the capture handle share
  # one file description, so a child's writes advance the same offset the
  # parent's do. Two independent handles would silently overwrite.
  run_sash 'fn emit {
  echo one
  /bin/echo two
  echo three
}
str x=$(emit)
attest x [[ -n $x ]]
echo "[$x]"'
  [[ $rc = 0 && $out = "[one
two
three]" && -z $rerr ]]; chk cap.11

  # cap.12 / cap.17 are a PAIR. They pin a split that is deliberately
  # OBSERVABLE: what a captured body sees when it probes its own stdout
  # depends on which capture path the compiler chose for it.
  #
  # A *pure* body — one that provably never forks onto this capture's
  # stdout and never rebinds fd 1 — is collected in a userspace buffer.
  # Nothing is redirected at all; `sash_write` diverts at the fd-1
  # boundary. So fd 1 is still the caller's real stdout, and the body sees
  # whatever the caller had. An *impure* body still points fd 1 at a memfd,
  # and sees a regular file.
  #
  # The tempting alternative was to hide this by disqualifying any body
  # that mentions /dev/stdout or uses -t, so the optimization would be
  # unobservable. DG rejected that: the two paths genuinely differ, and a
  # rule that only conceals the difference where someone might look is a
  # taboo, not a design. Pin both halves instead, out loud.
  #
  # cap.12 pure body: fd 1 is the caller's stdout. Under the spec harness
  # that is a pipe, so this prints PIPE — which is also what bash prints.
  # (Agreeing with bash is a side effect here, not the goal.)
  run_sash 'fn emit {
  if [[ -p /dev/stdout ]]; then
    echo PIPE
  else
    echo NOTPIPE
  fi
}
str x=$(emit)
attest x [[ -n $x ]]
echo "[$x]"'
  [[ $rc = 0 && $out = "[PIPE]" && -z $rerr ]]; chk cap.12

  # cap.17 the other half: the SAME probe in a body disqualified from the
  # buffer by a bare external. fd 1 is a memfd, so the probe sees a regular
  # file and prints NOTPIPE where bash prints PIPE. Adding or removing the
  # external is what moves this answer — that is the split, stated.
  # This half passes on both sides of the fast path (it is the behaviour
  # every capture had before); cap.12 is the one that moved.
  run_sash 'fn emit {
  /bin/true
  if [[ -p /dev/stdout ]]; then
    echo PIPE
  else
    echo NOTPIPE
  fi
}
str x=$(emit)
attest x [[ -n $x ]]
echo "[$x]"'
  [[ $rc = 0 && $out = "[NOTPIPE]" && -z $rerr ]]; chk cap.17

  # Nested capture: `o=$(h)` where `h` itself contains `i=$(g)`. Both
  # backends held the capture handles in ONE pair of slots, so the inner
  # CaptureStart overwrote the outer's and the outer CaptureEnd restored an
  # already-closed fd — `sash: read failed`, rc 1. Each capture site now
  # owns its own slot pair. Depth is always static: sash inlines functions
  # and rejects recursion (SB5037), so no runtime stack is needed.

  # cap.13 two deep
  run_sash 'fn g {
  echo inner
}
fn h {
  str i=$(g)
  attest i [[ -n $i ]]
  echo "outer-$i"
}
str o=$(h)
attest o [[ -n $o ]]
echo "[$o]"'
  [[ $rc = 0 && $out = "[outer-inner]" && -z $rerr ]]; chk cap.13

  # cap.14 three deep — one level would pass with a save/restore hack that
  # still only has one slot pair; this needs genuinely distinct slots
  run_sash 'fn a {
  echo A
}
fn b {
  str x=$(a)
  attest x [[ -n $x ]]
  echo "B-$x"
}
fn c {
  str y=$(b)
  attest y [[ -n $y ]]
  echo "C-$y"
}
str z=$(c)
attest z [[ -n $z ]]
echo "[$z]"'
  [[ $rc = 0 && $out = "[C-B-A]" && -z $rerr ]]; chk cap.14

  # cap.15 an inner capture of an EXTERNAL inside an outer function capture.
  # A NON-REGRESSION guard: it passes on both sides, because `$(cmd)` on an
  # external does not use CaptureStart/CaptureEnd at all — it forks and
  # drains (emit_cmdsub_exec), so it never consumed a capture site and could
  # not collide. Kept because that asymmetry is easy to forget, and because
  # it is exactly the shape the buffer fast path has to reason about: the
  # outer body yields its value with echo, the external output arrives via
  # an inner capture, so the outer never has a fork on its own stdout.
  run_sash 'fn wrap {
  str t=$(/bin/printf "ext")
  attest t [[ -n $t ]]
  echo "got-$t"
}
str o=$(wrap)
attest o [[ -n $o ]]
echo "[$o]"'
  [[ $rc = 0 && $out = "[got-ext]" && -z $rerr ]]; chk cap.15

  # cap.16 two sibling (non-nested) captures in sequence. Also a guard —
  # sequential reuse of one slot pair was always fine. It pins that
  # per-site numbering did not break the common case.
  run_sash 'fn p {
  echo one
}
fn q {
  echo two
}
str a=$(p)
str b=$(q)
attest a [[ -n $a ]]
attest b [[ -n $b ]]
echo "[$a][$b]"'
  [[ $rc = 0 && $out = "[one][two]" && -z $rerr ]]; chk cap.16

  # cap.18 an IMPURE capture nested inside a PURE one, where the inner body
  # also writes IN-PROCESS. This is the case the runtime capture stack
  # exists for, and the in-process write is the whole point of it.
  #
  # The outer site is buffered, so `sash_write` is diverting fd-1 writes
  # into memory. The inner site then genuinely redirects fd 1 to a memfd —
  # so for its duration the diversion must stop, or the inner `echo` lands
  # in the OUTER string and the inner capture comes back empty.
  # `sash_capture_start` pushes a transparent frame to suspend it, and
  # `sash_capture_end` pops.
  #
  # The `/bin/true` is load-bearing: it is what disqualifies `deep` from
  # the buffer. The `echo` is equally load-bearing, and this test was
  # VACUOUS without it — an earlier draft used `/bin/cat` as the whole
  # inner body and passed with the suspend deleted, because an external's
  # writes go straight to fd 1 from a forked child and never pass through
  # `sash_write` at all. Only an in-process write can be mis-diverted.
  run_sash 'fn deep {
  /bin/true
  echo inner-payload
}
fn outer {
  str d=$(deep)
  attest d [[ -n $d ]]
  echo "outer-$d"
}
str o=$(outer)
attest o [[ -n $o ]]
echo "[$o]"'
  [[ $rc = 0 && $out = "[outer-inner-payload]" && -z $rerr ]]; chk cap.18

  # cap.19 a capture of a function that BARE-CALLS another function. The
  # purity walk has to recurse through `outer`'s body into `inner`'s to
  # decide, and it can: the capture path looks the callee's body up and
  # hands it to the analysis UNLOWERED, before inlining has flattened it.
  # `inner` writes in-process, so the site is buffered.
  #
  # No spec reached that recursion before these three — the walk sat at 0
  # executions in a full sweep, and the comment on it read "this lookup
  # never succeeds", which is a true statement about the suite and a
  # misleading one about the code.
  run_sash 'fn inner {
  echo hi
}
fn outer {
  inner
}
str t=$(outer)
echo "[$t]"'
  [[ $rc = 0 && $out = "[hi]" && -z $rerr ]]; chk cap.19

  # cap.20 the same shape, disqualified — and the load-bearing one, because
  # cap.19 passes whichever way the analysis answers. Here `inner` wraps an
  # EXTERNAL, whose child inherits our stdout, so the buffer cannot see its
  # bytes. If the walk stopped at `outer`'s body instead of recursing, the
  # site would be judged pure, `/bin/echo`'s output would leak straight to
  # the real fd 1, and `$t` would come back empty.
  #
  # Verified rather than assumed: hand-patching the emitted C onto the
  # buffered path prints "hi\n[]" where this prints "[hi]".
  #
  # The bracketed form is what makes that visible. With a bare `echo "$t"`
  # the wrong answer prints "hi\n\n" and the harness's $( ) strips both
  # trailing newlines back to "hi" — a vacuous pass. (cap.18 documents the
  # same trap from the other direction.)
  run_sash 'fn inner {
  /bin/echo hi
}
fn outer {
  inner
}
str t=$(outer)
echo "[${t:!}]"'
  [[ $rc = 0 && $out = "[hi]" && -z $rerr ]]; chk cap.20

  # cap.21 the module doc's headline case, reached through a bare call: a
  # body that CONSUMES external output and yields it with `echo` stays pure,
  # because the inner $( ) hands its child a pipe of its own and nothing but
  # our own `echo` ever reaches our stdout. Nested captures disqualify
  # nothing in either direction.
  run_sash 'fn wrap {
  str u=$(/bin/echo inner)
  attest u [[ -n $u ]]
  echo "got-$u"
}
fn outer {
  wrap
}
str t=$(outer)
echo "[$t]"'
  [[ $rc = 0 && $out = "[got-inner]" && -z $rerr ]]; chk cap.21

  # cap.24-28 (B71, journal 545) the purity walk must also see VALUE CALLS.
  # An `-> int` function called with value syntax — `$(count)`, `$(( (count)
  # ))`, a bare `count` in arithmetic — is inlined where the statement runs
  # (DD#58 Option C), so its body writes wherever the statement's output
  # goes. Inside a capture that is the capture. The walk judged the body only
  # by its own command shapes, so a value call that runs an external left the
  # site buffered, and the external's child wrote past the buffer to the real
  # fd 1: each printed "ext" then "[7]". Four positions: a named body, a
  # sexpr, an `(( ))` test, and a quoted word. DD#139 retired cap.25's
  # anonymous body, since a capture now holds one producer; a value call in a
  # producer's operands is cap.29-32's.
  # `--no-taint` because the capture now carries unattested external output,
  # which the stdout taint rule (W2) will reject; these pin where the bytes go.
  SASH_CFLAGS=--no-taint run_sash 'fn count -> int { /bin/echo ext; return 7 }
fn outer { int n=$(count); echo "$n" }
str s=$(outer)
echo "[$s]"'
  [[ $rc = 0 && $out = "[ext
7]" && -z $rerr ]]; chk cap.24

  SASH_CFLAGS=--no-taint run_sash 'fn count -> int { /bin/echo ext; return 7 }
fn outer { int n=$(( (count) )); echo "$n" }
str s=$(outer)
echo "[$s]"'
  [[ $rc = 0 && $out = "[ext
7]" && -z $rerr ]]; chk cap.26

  SASH_CFLAGS=--no-taint run_sash 'fn count -> int { /bin/echo ext; return 7 }
fn outer { if (( (count) > 0 )) { echo y } }
str s=$(outer)
echo "[$s]"'
  [[ $rc = 0 && $out = "[ext
y]" && -z $rerr ]]; chk cap.27

  SASH_CFLAGS=--no-taint run_sash 'fn count -> int { /bin/echo ext; return 7 }
fn outer { echo "v=$(count)" }
str s=$(outer)
echo "[$s]"'
  [[ $rc = 0 && $out = "[ext
v=7]" && -z $rerr ]]; chk cap.28

  # cap.34 the fifth position: a BARE `count` in arithmetic is a value call
  # too (the transform's var_to_ssa calls the function), with no `( )`.
  SASH_CFLAGS=--no-taint run_sash 'fn count -> int { /bin/echo ext; return 7 }
fn outer { int n=$(( count + 1 )); echo "$n" }
str s=$(outer)
echo "[$s]"'
  [[ $rc = 0 && $out = "[ext
8]" && -z $rerr ]]; chk cap.34

  # cap.29-31 (B74, journal 545) a capture evaluates its ARGUMENTS inside
  # itself. `$(h …)` of a string function, or `$(echo …)`, took the value
  # fast path, which evaluates arguments first, where the capture stands; a
  # value call there wrote "G" past the capture, printing "G" then "[h:1]".
  # The redirected twin `$(h $(( (g) )) 2>/dev/null)` was already a body and
  # always kept it. `g` writes in-process, so this is not about purity.
  run_sash 'fn g -> int { echo G; return 1 }
fn h { echo "h:$1" }
str s=$(h $(( (g) )))
echo "[$s]"'
  [[ $rc = 0 && $out = "[G
h:1]" && -z $rerr ]]; chk cap.29

  run_sash 'fn g -> int { echo G; return 1 }
fn h { echo "h:$1" }
str s=$(h $(g))
echo "[$s]"'
  [[ $rc = 0 && $out = "[G
h:1]" && -z $rerr ]]; chk cap.30

  run_sash 'fn g -> int { echo G; return 1 }
str s=$(echo $(( (g) )))
echo "[$s]"'
  [[ $rc = 0 && $out = "[G
1]" && -z $rerr ]]; chk cap.31

  # cap.32 both at once: the argument's value call runs an external, so the
  # body path must ALSO judge the site impure (B71), or "G" leaks again by
  # the other route.
  SASH_CFLAGS=--no-taint run_sash 'fn g -> int { /bin/echo G; return 1 }
fn h { echo "h:$1" }
str s=$(h $(( (g) )))
echo "[$s]"'
  [[ $rc = 0 && $out = "[G
h:1]" && -z $rerr ]]; chk cap.32

  # cap.33 the boundary of cap.29-31, a control: a VALUE call evaluates its
  # arguments where it stands, so `$(k $(g))` keeps the value path and `v` is
  # k's return value, not its stdout. Inside this capture both writes land in
  # the capture anyway, in order.
  run_sash 'fn g -> int { echo G; return 1 }
fn k -> int { echo "K$1"; return 2 }
fn f { echo x; int v=$(k $(g)); echo "$v"; }
str s=$(f)
echo "[$s]"'
  [[ $rc = 0 && $out = "[x
G
K1
2]" && -z $rerr ]]; chk cap.33

  # cap.37 (journal 546) `exec CMD` in a capture is not pure. The purity
  # walk took the bare builtin for an in-process write, but CMD replaces this
  # process and writes fd 1 itself, so a buffered site sent `hi` to the REAL
  # stdout, while a body made impure by an unrelated `/bin/true` first kept it
  # in the capture. DD#86 and DD#139 rule 7 since reject `exec PROGRAM` there
  # (B34). cap.37 replaces cap.35, whose capture held the exec itself: rule 7
  # refuses an `exec`-headed capture whose operand is not a user function.
  # The transitive refusal in a captured function is SB5118's, cap.105-109
  # and cap.115 (which replaces cap.104, the spec that retired cap.36: it
  # pinned only that the program ended at the exec).
  run_sash 'echo before
str x=$(exec /bin/echo hi)
echo "after [${x:!}]"'
  [[ $rc != 0 && -z $out \
     && $err == *':2:9: error [SB5113] `$(exec …)` isolates a user-function call; `/bin/echo` is not a function — capture the command directly'* \
     && $(grep -cE 'error \[SB[0-9]{4}\]' <<< "$err") = 1 ]]; chk cap.37

# ── DD#139's refusal matrix: cap.38-76, cap.100-102 ────────────────────
# A capture holds one producer. Every other shape DD#139 rule 2 lists, and
# every builtin rule 3 refuses, is pinned here once, as one located SB5113
# naming the repair. The rule is structural, so each row must hold in this
# mode's backend and in `--emit-ir`, with taint checking on and off (the
# IR half runs in native mode only, like the jir.* specs above). The last
# rows pin what is not SB5113: a lone fill keeps SB4045, a retired builtin
# SB5060, a `{ … }` group SB4082, a `!` or `-` at the head is judged by its
# own rules, and a write in a producer's operands keeps its own code.
cap_hoist=' — move this into a function; capture `$(f)` to share its effects or `$(exec f)` to isolate them'

# cap_refused WANT SRC...: each SRC fails to compile with exactly one error,
# and WANT is in its text.
cap_refused() {
    local want=$1 src taint
    shift
    for src; do
        for taint in "" --no-taint; do
            SASH_CFLAGS=$taint run_sash "$src"
            [[ $rc != 0 && -z $out && $err == *"$want"* \
               && $(grep -cE 'error \[SB[0-9]{4}\]' <<< "$err") = 1 ]] || return 1
            in_modes native || continue
            run_sash_emit_ir "$src" $taint
            [[ $rc != 0 && -z $out && $err == *"$want"* \
               && $(grep -cE 'error \[SB[0-9]{4}\]' <<< "$err") = 1 ]] || return 1
        done
    done
}

# cap_hoisted AT WHAT SRC...: rule 2's refusal of a compound or a list.
cap_hoisted() {
    local at=$1 what=$2
    shift 2
    cap_refused ":$at: error [SB5113] a capture holds one producer, not $what$cap_hoist" "$@"
}

# cap_statement AT NAME SRC...: rule 3's refusal of a statement builtin.
cap_statement() {
    local at=$1 name=$2
    shift 2
    cap_refused ":$at: error [SB5113] \`$name\` produces no captured value; run it as a statement" "$@"
}

# cap.38-50 and cap.100-101 rule 2. A list and an empty capture are reported
# at the `$(`; a lone compound at itself, including a loop that is a
# pipeline's last stage, the one in-process stage SB4022 leaves for this
# check. (A `{ … }` group, once a row here, is no command at all: cap.102.)
cap_hoisted 1:7 'a statement list' 'str x=$(echo a; echo b)'; chk cap.38
cap_hoisted 1:9 'a declaration' 'str x=$(str y=a)'; chk cap.40
cap_hoisted 2:9 'an assignment' 'str y=a
str x=$(y=b)'; chk cap.41
cap_hoisted 1:9 'a `&&` list' 'str x=$(/bin/true && echo a)'; chk cap.42
cap_hoisted 1:9 'a `||` list' 'str x=$(/bin/false || echo a)'; chk cap.43
cap_hoisted 1:9 'a background job' 'str x=$(/bin/sleep 0 &)'; chk cap.44
cap_if='an `if` (including a `cmd && { … }` / `cmd || { … }` block)'
cap_hoisted 1:9 "$cap_if" 'str x=$(if /bin/true { echo a })'; chk cap.100
cap_hoisted 1:9 "$cap_if" 'str x=$(/bin/true && { echo a })' \
    'str x=$(/bin/false || { echo a })'; chk cap.101
cap_hoisted 2:9 'a `[[ … { … } ]]` dispatch' 'str v=a
str x=$([[ $v == a { echo a; } || { echo b; } ]])'; chk cap.46
cap_hoisted 1:9 'a loop' 'str x=$(while /bin/false { echo a })' \
    'str x=$(for i in a b { echo "$i" })' \
    'str x=$(for ((i = 0; i < 2; i++)) { echo a })'; chk cap.47
cap_hoisted 1:23 'a loop' 'str x=$(/bin/echo a | while readline l { echo "$l" })'; chk cap.48
cap_hoisted 1:9 'a function definition' 'str x=$(fn g { echo a })'; chk cap.49
cap_refused ':1:7: error [SB5113] an empty capture produces no value — write `""`' \
    'str x=$()'; chk cap.50

# cap.51-70 rule 3, one row per refused builtin. `return` covers the bare,
# status and DD#74 producer forms; `read` and `readline` also as a
# pipeline's last stage, which compiled to an empty capture before DD#139.
cap_statement 1:9 exit 'str x=$(exit 3)'; chk cap.51
cap_statement 1:9 fail 'str x=$(fail 0)'; chk cap.52
cap_statement 1:16 return 'fn f { str x=$(return); echo "$x" }
f' 'fn f { str x=$(return 1); echo "$x" }
f' 'fn f { str x=$(return /bin/true); echo "$x" }
f'; chk cap.53
cap_statement 1:22 break 'for i in a { str x=$(break); echo "$x" }'; chk cap.54
cap_statement 1:22 continue 'for i in a { str x=$(continue); echo "$x" }'; chk cap.55
cap_statement 1:9 cd 'str x=$(cd /)'; chk cap.56
cap_statement 1:9 close 'str x=$(close 8)'; chk cap.57
cap_statement 2:9 unset 'str y=a
str x=$(unset y)'; chk cap.58
cap_statement 1:9 signal 'str x=$(signal TERM IGN)'; chk cap.59
cap_statement 2:9 read 'array a=()
str x=$(read a)' && cap_statement 1:23 read 'str x=$(/bin/echo x | read q)'; chk cap.60
cap_statement 2:9 readline 'str l=""
str x=$(readline l)' 'str l=""
str x=$(readline l < /dev/null)' \
    && cap_statement 1:23 readline 'str x=$(/bin/echo x | readline q)'; chk cap.61
cap_statement 1:9 glob 'str x=$(glob g "*")'; chk cap.62
cap_statement 1:9 rglob 'str x=$(rglob r . "^x$")'; chk cap.63
cap_statement 2:9 slice 'array a=(1 2)
str x=$(slice a 0 1 b)'; chk cap.64
cap_statement 1:9 matchall 'str x=$(matchall abc "b" hits)'; chk cap.65
cap_statement 2:9 attest 'str y=a
str x=$(attest y [[ -n $y ]])'; chk cap.66
cap_statement 2:9 '[[ ]]' 'str y=a
str x=$([[ -n $y ]])'; chk cap.67
cap_statement 1:9 NB 'str x=$(NB a note)'; chk cap.68
cap_statement 2:10 '(( ))' 'int i=0
str x=$( ((i)) )' 'int i=0 j=0
str x=$( ((i = 1, j = 2)) )'; chk cap.69
cap_statement 1:9 exec 'str x=$(exec)'; chk cap.70
# cap.71 rule 7: an `exec` head isolates a user function, never a program
cap_refused ':1:9: error [SB5113] `$(exec …)` isolates a user-function call; `/bin/echo` is not a function — capture the command directly' \
    'str x=$(exec /bin/echo hi)' \
    && cap_refused ":2:9: error [SB5113] \`\$(exec …)\` isolates a user-function call, so its operand must be a function's name — capture the command directly" \
    'str c=/bin/echo
str x=$(exec "$c" hi)'; chk cap.71
# cap.72 rule 3 again: `argv` with a target fills it rather than producing
cap_refused ':1:9: error [SB5113] `argv` with a target produces no captured value; run it as a statement' \
    'str x=$(argv a)' 'str x=$(argv 1 a)'; chk cap.72

# cap.73 a lone `keys` or `match` fill keeps SB4045, whose text names the
# statement form
cap_refused ':2:9: error [SB4045] `keys` in `$( )` is the splat form' 'map m=([a]=1)
str x=$(keys m k)' \
    && cap_refused ':1:9: error [SB4045] `match` in `$( )` is the capturing form' \
    'str x=$(match abc "(b)" grp)'; chk cap.73

# cap.74 a retired builtin keeps SB5060 in a capture as everywhere
cap_refused ':1:9: error [SB5060] `mapfile` is retired (DD#99)' 'str x=$(mapfile a)' \
    && cap_refused ':1:9: error [SB5060] `readarray` is retired (DD#99)' \
    'str x=$(readarray a)'; chk cap.74

# cap.102 a `{ … }` group is SB4082 in a capture as everywhere, with advice
# that names the capture's repair
cap_refused ':1:9: error [SB4082] a `{ … }` group isn'\''t a sash command' \
    'str x=$({ echo a })' \
    && cap_refused 'a capture holds one producer, so make the commands a function (`fn name { … }`) and capture its call: `$(name)`' \
    'str x=$({ echo a })'; chk cap.102

# cap.75 `! :` is sash's `false` (DD#69), but a capture of it has no legal
# use, because its `!` keeps its meaning at the head of a capture: an unused
# `!` is SB4018, `-` does not combine with it (SB4019), a builtin is no
# DD#88 capture condition (SB4025), and the one-stage `!` pipeline forks, so
# its text is tainted.
cap_refused ':1:9: error [SB4018] `!` result is unused' 'str x=$(! :)
attest x [[ -z $x ]]
echo "[$x]"' \
    && cap_refused ':1:9: error [SB4019] `-` cannot suppress a `!`-negated command' \
    'str x=$(- ! :)' \
    && cap_refused ':1:4: error [SB4025] an assignment captures a value, but a capture-condition needs a status or boolean' \
    'if x=$(! :) { echo yes }' \
    && run_sash 'str x=$(! :)
echo "[$x]"' \
    && [[ $rc != 0 && -z $out && $err == *':2:6: error [SB5020] tainted variable $x used without attest'* \
          && $(grep -cE 'error \[SB[0-9]{4}\]' <<< "$err") = 1 ]]; chk cap.75

# cap.76 no write hides in a capture (bug-sb5050-capture-writes): a
# producer's operands hold no write spelling, `${x:=…}` is SB4034 and an
# arithmetic mutation SB4020, while a declaration moved into a function, the
# repair, keeps SB5050
cap_refused ':2:14: error [SB4034] the `:=` parameter operator' 'str x=""
str y=$(echo ${x:=v})
echo "$x $y"' \
    && cap_refused ':2:14: error [SB4020] mutation of i not allowed in $(( )) expression context' \
    'int i=0
str y=$(echo $((i++)))
echo "$i $y"' 'int i=0
str y=$(echo $((i += 1)))
echo "$i $y"' \
    && cap_refused ':3:11: error [SB4020] mutation of i not allowed in $(( )) expression context' \
    'fn g { echo "$1" }
int i=0
str y=$(g $((i = 2)))
echo "$i $y"' \
    && cap_refused ':1:8: error [SB5050] variable `x` is assigned but never read' \
    'fn f { int x=1 }
f'; chk cap.76

# ── DD#139 rule 6: `$(exec f)` isolates one call: cap.77-99 ─────────────
# A forked child evaluates the operands and runs `f` with stdout on the
# capture. Only the text and the exit status come back. The text is tainted
# and never buffered; the status behaves as an external command's: it is
# implicitly checked, `-` discards the check, and it is a DD#88 capture
# condition, whose else branch reads it. Before capture-exec-fork every `$(exec f)`
# here was SB5011, an `exec` target that is not on PATH.

# cap_runs WANT SRC: SRC compiles in this mode's backend and prints exactly
# WANT, with nothing on stderr.
cap_runs() {
    run_sash "$2"
    [[ $rc = 0 && $out = "$1" && -z $rerr ]]
}

# cap.77 The text comes back. The operands are ordinary words. (A void
# call's status of 0 is no longer readable after the statement: journal 751.)
cap_runs '[hello world two 2]' 'fn greet { echo "hello $1 ${args[1]} $#" }
str w=world
t=$(exec greet "$w" two)
echo "[${t:!}]"'; chk cap.77

# cap.78 A failing status is implicitly checked: the abort names the call
# with the child's status, as it would an external command.
run_sash 'fn bad { echo partial; return 3 }
echo before
str t=$(exec bad)
echo "unreached ${t:!}"'
[[ $rc = 3 && $out = before && $rerr == *": bad: command failed (exit 3)" ]]; chk cap.78

# cap.79 `-` discards the check, and the program goes on with the text. For
# a void call too, with no SB4076: the child's exit status is a result to
# discard. (The status no longer stays in `$?` afterwards: cap.103.)
cap_runs '[partial]
[ok]' 'fn bad { echo partial; return 3 }
fn fine { echo ok }
t=$(- exec bad)
echo "[${t:!}]"
u=$(- exec fine)
echo "[${u:!}]"'; chk cap.79
# cap.103 Only a failure has a status (journal 751): a discarded one does not
# carry past its statement. The child's status is read in a capture
# condition's else branch instead (cap.83).
run_sash 'fn bad { echo partial; return 3 }
t=$(- exec bad)
echo "$? [${t:!}]"'
[[ $rc != 0 && -z $out \
   && $err == *':3:6: error [SB5012] $(status) is not available here — status does not carry past the statement that set it'* ]]; chk cap.103

# cap.80 The isolated call is a capture condition. The else branch reads
# the status and the partial text.
cap_runs 'then [ok]
else 3 [partial]' 'fn fine { echo ok }
fn bad { echo partial; return 3 }
if x=$(exec fine) { echo "then [${x:!}]" } else { echo else }
if y=$(exec bad) { echo then } else { echo "else $? [${y:!}]" }'; chk cap.80

# cap.81 ...but not under its own `-` or `!`, which consume the status the
# condition would test: SB4025, as for `$(- f)` and `$(! f)`.
cap_refused ':2:4: error [SB4025] an assignment captures a value, but a capture-condition needs a status or boolean' \
    'fn fine { echo ok }
if x=$(- exec fine) { echo then } else { echo else }' \
    'fn bad { echo partial; return 3 }
if x=$(! exec bad) { echo then } else { echo else }'; chk cap.81

# cap.82 No write crosses back: not a global, an array cell, a cell of a
# collection passed by identity, nor the working directory.
run_sash 'str s=one
array a=(x)
array xs=(p q)
fn f { s=two; a[0]=y; A[1]=changed; cd /; str w=$(getcwd); echo "$s ${a[0]} ${A[1]} ${w:!}" }
str t=$(exec f =xs)
str here=$(getcwd)
echo "[${t:!}] $s ${a[0]} ${xs[1]} ${here:!}"'
[[ $rc = 0 && $out == "[two y changed /] one x q /"?* && -z $rerr ]]; chk cap.82

# cap.83 `exit` and `fail` end only the child, whose status comes back.
# EXIT and ERR never run there: EXIT runs once, in the parent, at its end.
run_sash 'EXIT { echo "EXIT ran" >&2 }
ERR { echo "ERR ran" >&2 }
fn quits { echo partial; exit 4 }
fn fails { echo part; fail 6 }
if t=$(exec quits) { echo wrong } else { echo "$? [${t:!}]" }
if u=$(exec fails) { echo wrong } else { echo "$? [${u:!}]" }'
[[ $rc = 0 && $out = "4 [partial]
6 [part]" && $rerr = "EXIT ran" ]]; chk cap.83

# cap.84 An abort inside the call is the child's. The parent's implicit
# check then aborts the parent, whose ERR runs once.
run_sash 'EXIT { echo "EXIT ran" >&2 }
ERR { echo "ERR ran" >&2 }
fn f { echo part; /bin/false; echo never }
str t=$(exec f)
echo "unreached ${t:!}"'
[[ $rc = 1 && -z $out && $rerr == *": /bin/false: command failed (exit 1)
"*": f: command failed (exit 1)
ERR ran" && $(grep -c ' ran$' <<< "$rerr") = 1 ]]; chk cap.84

# cap.85 A redirect on the producer applies in the child.
cap_runs '[out]' 'fn noisy { echo out; echo err >&2 }
str t=$(exec noisy 2>/dev/null)
echo "[${t:!}]"'; chk cap.85

# cap.86 In the forked child, `f` may `exec` a program (rule 7's
# exception): it replaces only the child, and the parent collects the
# output. The text is what the child wrote before the replacement followed
# by the program's, and the status is the program's. The in-process `$(f)`
# this does not apply to is refused (SB5118, cap.115).
cap_runs '[before
from-exec] after' 'fn f { echo before; exec /bin/echo from-exec }
str t=$(exec f)
echo "[${t:!}] after"' \
    && cap_runs '4 [a
b]' 'fn f { echo a; exec /bin/sh -c "echo b; exit 4" }
if t=$(exec f) { echo wrong } else { echo "$? [${t:!}]" }'; chk cap.86

# cap.87 An integer function is rejected: its value is not a process
# status. The advice names the wrapper.
cap_refused 'error [SB4030] int function `n` cannot run isolated in `$(exec n)` — integer values are not process statuses; capture its output through a void wrapper, `fn out { - n }`, then `$(exec out)`' \
    'fn n -> int { return 3 }
v=$(exec n)
echo "${v:!}"' \
    'fn n -> int { return 3 }
str v=$(exec n)
echo "${v:!}"'; chk cap.87

# cap.88 The text is a kernel read, tainted even where `$(f)` would be a
# clean buffer. One site may attest it.
run_sash 'fn f { echo hi }
echo "$(exec f)"'
[[ $rc != 0 && $err == *':2:6: error [SB5020] tainted command substitution used without attest'* \
   && $(grep -cE 'error \[SB[0-9]{4}\]' <<< "$err") = 1 ]] \
    && cap_runs hi 'fn f { echo hi }
str t=$(exec f)
attest t [[ $t == hi ]]
echo "$t"'; chk cap.88

# cap.89 Each isolated capture is an acquisition site, so two make `f`
# shared (SB5100). A buffered `$(f)` acquires nothing from the kernel.
run_sash 'fn f { echo hi }
str a=$(exec f)
attest a [[ $a == hi ]]
str b=$(exec f)
attest b [[ $b == hi ]]
echo "$a $b"'
[[ $rc != 0 && $err == *":3:1: error [SB5100] attest of 'a' here is outside its shared output producer: \`f\` is shared (its output reaches the acquisitions at 2:7, 4:7)"* \
   && $(grep -cE 'error \[SB[0-9]{4}\]' <<< "$err") = 2 ]] \
    && cap_runs 'hi hi' 'fn f { echo hi }
str a=$(exec f)
attest a [[ $a == hi ]]
str b=$(f)
echo "$a $b"'; chk cap.89

# cap.90 The call is a call to every check that resolves one: recursion
# through it is SB5037 (it would otherwise fork without bound), and a use
# before the definition is SB5041.
cap_refused ":1:8: error [SB5037] recursive call to 'f' is not supported" \
    'fn f { str x=$(exec f); echo "${x:!}" }
f' \
    && cap_refused ":3:1: error [SB5041] 'later' is used as a command before this definition" \
    'str t=$(exec later)
echo "[${t:!}]"
fn later { echo late }'; chk cap.90

# cap.91 An isolated call inside a buffered capture. The forked child
# drops the capture frames it inherits, so `h` writes to its own pipe,
# not to a copy of `g`'s buffer that dies with the child.
cap_runs 'outer[inner]' 'fn h { echo inner }
fn g { str i=$(exec h); echo "outer[${i:!}]" }
str o=$(g)
echo "$o"'; chk cap.91

# cap.92 A background job disqualified a buffered capture. Before that
# change `$(g)` was buffered, and the job wrote `hi` into its own copy of
# the buffer, so the capture lost it and printed `[after]`. A job that holds
# an in-process capture is now refused, even one its function waits for
# (SB5119, cap.110), and `$(exec g)` collects the same text through its pipe.
cap_refused ':3:3: error [SB5119] this background job is reached from the capture at 7:3 — ' \
    'fn f { echo hi }
fn g {
  f &
  - wait
  echo after
}
x=$(g)
echo "[${x:!}]"' \
    && cap_runs '[hi
after]' 'fn f { echo hi }
fn g {
  f &
  - wait
  echo after
}
x=$(exec g)
echo "[${x:!}]"'; chk cap.92

# cap.93 The parent drains the pipe before it reaps the child, so output
# larger than a pipe buffer cannot deadlock. The capture strips the final
# newline.
cap_runs 'len 98889' 'fn big { int i=0; while (( i < 10000 )) { echo "line $i"; i=$(( i + 1 )) } }
str t=$(exec big)
int n=$(strlen "${t:!}")
echo "len $n"'; chk cap.93

# cap.94 The child is reaped privately: `wait` returns the parent's own job
# even though it finished first. The operands are evaluated in the child.
cap_runs 't=[child-done] same=1' 'fn slow { /bin/sleep 0.2; echo child-done }
/bin/true &
int job=$!
str t=$(exec slow)
int w=$(wait)
echo "t=[${t:!}] same=$(( w == job ))"' \
    && cap_runs 'differs=1' 'fn f { echo "$1" }
int me=$(getpid)
str t=$(exec f "$(getpid)")
attest t [[ $t =~ ^[0-9]+$ ]]
int child=$(( ${t:?not a pid} ))
echo "differs=$(( child != me ))"'; chk cap.94

# cap.95 `--emit-ir` writes the producer as authored and names it in
# `isolated_captures`. Facts keyed by its command describe the call, and its
# output is a pipe acquisition, never a buffer (native only, like jir.*).
if in_modes native; then
    run_sash_emit_ir 'fn f { A[0]=changed; echo "$1 ${A[1]}" }
fn g { echo g }
array xs=(a b)
str t=$(exec f one =xs)
str u=$(g)
echo "${t:!} $u ${xs[0]}"'
    [[ $rc = 0 && -z $err ]] && python3 "$ir_check" isolated ir.json; chk cap.95
else
    skip_chk cap.95
fi

# cap.96 The parent's check of the child's status is an abort point of the
# parent's own; the child's aborts stay in the child. In ERR, a `: g`
# attempt resumes after a failed isolated capture in `g` (DD#136), even
# though `g` otherwise always exits, so ERR's later read of `G` is live and
# must be checked. Without that abort, only the SSA backstop saw the read.
run_sash 'ERR {
  : g
  echo "after $G" >&2
}
fn f { /bin/false }
fn g { str t=$(exec f); _=${t:!}; exit 3 }
G=$(/bin/echo x)
attest G [[ $G == y ]]
echo unreached'
[[ $rc != 0 && $err == *':3:8: error [SB5020] ERR incoming `G` may be tainted by acquisition at 7:1; inherited data requires `:!`: tainted variable $G used without attest'* \
   && $(grep -cE 'error \[SB[0-9]{4}\]' <<< "$err") = 1 ]] \
    && { run_sash 'ERR {
  : g
  echo "after ${G:!}" >&2
}
fn f { /bin/false }
fn g { str t=$(exec f); _=${t:!}; exit 3 }
G=$(/bin/echo x)
attest G [[ $G == y ]]
echo unreached'
    [[ $rc = 1 && -z $out && $rerr == *"attest: G = 'x' failed the gate
"*": /bin/false: command failed (exit 1)
after x" ]]; }; chk cap.96

# cap.97 A descriptor change made in the child stays there. `quiet`'s
# fd-only `exec` silences only the child's stderr, so ls's error still
# reaches the parent's. The in-process `$(quiet)` keeps the redirect
# (DD#139 rule 5) and silences it, so the two outcomes are distinguishable.
run_sash 'fn quiet { exec 2>/dev/null; echo hi }
str t=$(exec quiet)
- /bin/ls /nonexistent-zz
echo "[${t:!}]"'
[[ $rc = 0 && $out = "[hi]" && $rerr == *nonexistent-zz* ]] \
    && cap_runs '[hi]' 'fn quiet { exec 2>/dev/null; echo hi }
str t=$(quiet)
- /bin/ls /nonexistent-zz
echo "[${t:!}]"'; chk cap.97

# cap.98 So does a signal disposition. `f` ignores SIGUSR1 in the child
# only, so the parent, still at the default, dies of it. The in-process
# `$(f)` keeps the disposition and survives.
run_sash 'fn f { signal 10 IGN; echo hi }
str t=$(exec f)
echo "[${t:!}]"
/bin/kill -USR1 $$
echo survived'
[[ $rc = 138 && $out = "[hi]" && -z $rerr ]] \
    && cap_runs '[hi]
survived' 'fn f { signal 10 IGN; echo hi }
str t=$(f)
echo "[${t:!}]"
/bin/kill -USR1 $$
echo survived'; chk cap.98

# cap.99 A job the child starts belongs to the child, so the parent's
# `wait` finds none. The in-process `$(f)` starts the job in the parent,
# whose `wait` reaps it; that job is redirected away from the capture, as
# SB5119 requires (cap.110). Whether the child waits for its jobs before it
# exits is not pinned: the job here writes nothing.
cap_runs '[hi] w=-1' 'fn f {
  /bin/true &
  echo hi
}
str t=$(exec f)
int w=$(wait)
echo "[${t:!}] w=$w"' \
    && cap_runs '[hi] w=1' 'fn f {
  /bin/true >/dev/null &
  echo hi
}
str t=$(f)
int w=$(wait)
echo "[${t:!}] w=$(( w > 0 ))"'; chk cap.99

# ── SB5118: no process-replacing `exec` where a capture or an integer
# function reaches (DD#139 rule 7, DD#58; journal 755) ─────────────────
# `exec PROGRAM` replaces the running process. Run in process for a capture,
# it would end the process collecting the capture, so the capture never
# completes; run for an integer function, the integer could never be
# returned. The rule is structural: a call counts wherever it is written,
# even where it forks and the `exec` would replace only a child, so the
# refusal names what reaches the `exec` rather than what it would replace.
# `$(exec f …)`'s call is the one exemption, because what it replaces is its
# own forked child (cap.86). fd-only `exec` stays legal (cap.97).

# cap_reached G: a program whose `$(g)` reaches `f`'s `exec` through G, a
# one-line definition of `g`.
cap_reached() {
    printf '%s\n' 'fn f { exec /bin/echo hi }' "$1" 'str x=$(g)' 'echo "[${x:!}]"'
}

# cap.115 A captured function may not replace its process. This replaces
# cap.104 (journal 757), which replaced cap.36: that pinned only that the
# program ended at the exec, with `before` printed and `hi` left in the
# capture that never completed. cap.104 also pinned `exec CMD &`, which is
# SB4086 now (cap.116). An `exec` a background list runs is still reached,
# though it would replace only the job's child: here in an integer
# function, since in a captured one the list also holds the capture
# (SB5119, cap.116). The advice isolates the call, keeping the producer's
# own `-`.
cap_refused ':1:8: error [SB5118] this `exec` is reached from the capture at 3:7 — no function a capture reaches may replace its process (DD#139). Remove `exec` to run the command as a child, or isolate the call as `$(exec f …)`' \
    'fn f { exec /bin/echo hi }
echo before
str x=$(f)
echo "after [${x:!}]"' \
    && cap_refused ':2:3: error [SB5118] this `exec` is reached from the capture at 5:7 — no function a capture reaches may replace its process (DD#139). Remove `exec` to run the command as a child, or isolate the call as `$(- exec f …)`' \
    'fn f {
  exec /bin/echo hi
  return 3
}
str x=$(- f 2>/dev/null)
echo "[${x:!}]"' \
    && cap_refused ':2:16: error [SB5118] this `exec` is in integer function `g` — neither an integer function nor any function it reaches may replace its process (DD#58). Remove `exec` to run the command as a child' \
    'fn g -> int {
  /bin/true && exec /bin/echo hi &
  return 1
}
int n=$(g)
echo "$n"'; chk cap.115

# cap.105 Nor may any function it reaches, by a call written anywhere:
# plainly, as a pipeline stage, as a background job (redirected, or SB5119
# would refuse the job itself), under a redirect, in a loop or in a branch.
# The chain names the calls, and the advice isolates the captured one.
cap_refused ':1:8: error [SB5118] this `exec` is reached from the capture at 3:7 (`g` → `f`) — no function a capture reaches may replace its process (DD#139). Remove `exec` to run the command as a child, or isolate the call as `$(exec g …)`' \
    "$(cap_reached 'fn g { f }')" \
    "$(cap_reached 'fn g { f | /bin/cat }')" \
    "$(cap_reached 'fn g { f >&2 & - wait }')" \
    "$(cap_reached 'fn g { f > /dev/null }')" \
    "$(cap_reached 'fn g { for w in a b { echo "$w"; f } }')" \
    "$(cap_reached 'fn g { if /bin/true { f } }')"; chk cap.105

# cap.106 A pipeline producer reaches through every stage, first or later,
# and no one stage can be isolated, so the advice only removes the `exec`.
cap_refused ':1:8: error [SB5118] this `exec` is reached from the capture at 4:7 (`k` → `g` → `f`) — no function a capture reaches may replace its process (DD#139). Remove `exec` to run the command as a child' \
    'fn f { exec /bin/echo hi }
fn g { f }
fn k { g }
str x=$(/bin/echo a | k)
echo "[${x:!}]"' \
    'fn f { exec /bin/echo hi }
fn g { f }
fn k { g }
str x=$(k | /bin/cat)
echo "[${x:!}]"' \
    && [[ $err == *'as a child' ]]; chk cap.106

# cap.107 An integer function may not replace its process, nor may any
# function it reaches, or the integer could never be returned; that holds
# for a value call and for a capture of its integer alike. No advice
# isolates it: `$(exec h)` of an integer function is SB4030 (cap.87).
cap_refused ':2:3: error [SB5118] this `exec` is in integer function `h` — neither an integer function nor any function it reaches may replace its process (DD#58). Remove `exec` to run the command as a child' \
    'fn h -> int {
  exec /bin/echo hi
  return 1
}
int n=$(( (h) ))
echo "$n"' \
    'fn h -> int {
  exec /bin/echo hi
  return 1
}
int n=$(h)
echo "$n"' \
    && [[ $err == *'as a child' ]] \
    && cap_refused ':1:8: error [SB5118] this `exec` is reached from integer function `h` (`h` → `g` → `f`) — neither an integer function nor any function it reaches may replace its process (DD#58). Remove `exec` to run the command as a child' \
    'fn f { exec /bin/echo hi }
fn g { f & - wait }
fn h -> int {
  g
  return 1
}
int n=$(( (h) ))
echo "$n"'; chk cap.107

# cap.108 The refusal names the capture that reaches the `exec`: one in a
# handler or in a function, one beside an isolated call of the same
# function, and one among an isolated call's words, which are not the
# isolated call. Under taint checking that last program also has an SB5020
# fault (an inline unattested capture), which SB5118 masks today; it runs
# without taint so that the `exec` is its only fault.
cap_refused ':1:8: error [SB5118] this `exec` is reached from the capture at 3:9 — no function a capture reaches may replace its process (DD#139). Remove `exec` to run the command as a child, or isolate the call as `$(exec f …)`' \
    'fn f { exec /bin/echo hi }
EXIT {
  str x=$(f)
  echo "[${x:!}]"
}
echo main' \
    'fn f { exec /bin/echo hi }
fn g {
  str x=$(f)
  echo "[${x:!}]"
}
g' \
    && cap_refused ':1:8: error [SB5118] this `exec` is reached from the capture at 3:7 — no function a capture reaches may replace its process (DD#139). Remove `exec` to run the command as a child, or isolate the call as `$(exec f …)`' \
    'fn f { exec /bin/echo hi }
str x=$(exec f)
str y=$(f)
echo "[${x:!}] [${y:!}]"' \
    && { SASH_CFLAGS=--no-taint run_sash 'fn f { exec /bin/echo hi }
fn g { echo "<$1>" }
str x=$(exec g $(f))
echo "[${x:!}]"'
    [[ $rc != 0 && -z $out \
       && $err == *':1:8: error [SB5118] this `exec` is reached from the capture at 3:16 — no function a capture reaches may replace its process (DD#139). Remove `exec` to run the command as a child, or isolate the call as `$(exec f …)`'* \
       && $(grep -cE 'error \[SB[0-9]{4}\]' <<< "$err") = 1 ]]; }; chk cap.108

# cap.109 What stays legal. `$(exec g …)`'s child may replace itself through
# any call, a background job's included, and an integer function may isolate
# such a call, since only the child is replaced. A function no capture or
# integer function reaches may replace the process, in the foreground or as
# a job.
cap_runs '[a
hi] [a
hi]' 'fn f { echo a; exec /bin/echo hi }
fn g { f }
fn k { f & - wait }
str x=$(exec g)
str y=$(exec k)
echo "[${x:!}] [${y:!}]"' \
    && cap_runs 'hi
1' 'fn f { exec /bin/echo hi }
fn g { f }
fn h -> int {
  str x=$(exec g)
  echo "${x:!}"
  return 1
}
int n=$(( (h) ))
echo "$n"' \
    && cap_runs 'hi
between
hi' 'fn f { exec /bin/echo hi }
f & - wait
echo between
f
echo unreached'; chk cap.109

# ── SB5119: no job holding the capture in a function a capture reaches
# (DD#139 rule 8; journal 756) ─────────────────────────────────────────
# An in-process `$(f)` reads its text when `f` returns, without waiting for
# a job `f` started, so what the job wrote to the capture after that was
# lost, and which text came back depended on scheduling. A job is refused in
# any function a capture reaches, by SB5118's structural reach, unless its
# redirects leave it no descriptor that holds the capture, judged as SB4075
# judges a producer. A `wait` does not excuse it (cap.92). `$(exec f …)`
# collects the text, because its pipe stays open until the job closes it.

# job_lost: the reason and the first advice, common to every refusal.
job_lost=" — a capture reads its text when its producer finishes, without waiting for the job, so what the job writes after that is lost (DD#139). Redirect the job's output away from the capture (\`>FILE\`, \`>&2\`)"

# job_in F [DEF]: a program whose `$(f)` runs F, a one-line definition of
# `f`, with DEF after it.
job_in() {
    printf '%s\n' "$1" 'str x=$(f)' 'echo "[${x:!}]"' "${@:2}"
}

# job_reached G: a program whose `$(g)` reaches `f`'s job through G, a
# one-line definition of `g`.
job_reached() {
    printf '%s\n' 'fn f { /bin/echo hi & }' "$1" 'str x=$(g)' 'echo "[${x:!}]"'
}

# cap.110 A captured function may not start a job that holds the capture:
# an external, a function, a builtin or a list. A pipeline's job is judged
# by its last stage, and its descriptors in the order they are written, so
# stderr joined to the capture before stdout leaves still holds it. The
# advice isolates the call.
cap_refused ":1:8: error [SB5119] this background job is reached from the capture at 2:7$job_lost, or isolate the call as \`\$(exec f …)\`, which collects it" \
    "$(job_in 'fn f { /bin/echo hi & }')" \
    "$(job_in 'fn f { e & }' 'fn e { echo hi }')" \
    "$(job_in 'fn f { echo hi & }')" \
    "$(job_in 'fn f { /bin/true && /bin/echo hi & }')" \
    "$(job_in 'fn f { /bin/echo hi >/dev/null | /bin/cat & }')" \
    "$(job_in 'fn f { /bin/echo hi 2>&1 >/dev/null & }')"; chk cap.110

# cap.111 Nor may any function it reaches start one, by a call written
# anywhere: plainly, as a pipeline stage, in a branch or in a loop. The
# chain names the calls, and the advice isolates the captured one. A
# pipeline producer's stages cannot be isolated one at a time, so it has
# no such advice.
cap_refused ":1:8: error [SB5119] this background job is reached from the capture at 3:7 (\`g\` → \`f\`)$job_lost, or isolate the call as \`\$(exec g …)\`, which collects it" \
    "$(job_reached 'fn g { f }')" \
    "$(job_reached 'fn g { /bin/true | f }')" \
    "$(job_reached 'fn g { if /bin/true { f } }')" \
    "$(job_reached 'fn g { for w in a b { echo "$w"; f } }')" \
    && cap_refused ":1:8: error [SB5119] this background job is reached from the capture at 3:7 (\`g\` → \`f\`)$job_lost" \
    'fn f { /bin/echo hi & }
fn g { f }
str x=$(/bin/echo a | g)
echo "[${x:!}]"' \
    && [[ $err == *'(`>FILE`, `>&2`)' ]]; chk cap.111

# cap.112 An integer function counts where a capture reaches it: called by
# a captured function, by value or in arithmetic, or in the capture's own
# words, which run in process.
cap_refused ":2:3: error [SB5119] this background job is reached from the capture at 9:7 (\`f\` → \`g\`)$job_lost, or isolate the call as \`\$(exec f …)\`, which collects it" \
    'fn g -> int {
  /bin/echo x &
  return 1
}
fn f {
  int n=$(( (g) ))
  echo "$n"
}
str x=$(f)
echo "[${x:!}]"' \
    'fn g -> int {
  /bin/echo x &
  return 1
}
fn f {
  int n=$(g)
  echo "$n"
}
str x=$(f)
echo "[${x:!}]"' \
    && cap_refused ":2:3: error [SB5119] this background job is reached from the capture at 6:7$job_lost" \
    'fn g -> int {
  /bin/echo x &
  return 1
}
fn f { echo "<$1>" }
str x=$(f $(( (g) )))
echo "[${x:!}]"'; chk cap.112

# cap.113 What stays legal in a captured function: a job whose redirects
# leave it no descriptor holding the capture, sent to a file or
# `/dev/null`, onto stderr, or through a pipeline whose last stage is
# redirected. Text sent to a file comes back once the function waits for
# the job and reads the file.
cap_runs '[hi]' 'fn f {
  /bin/echo hi >j.log &
  - wait
  /bin/cat j.log
}
str x=$(f)
echo "[${x:!}]"' \
    && { run_sash 'fn f {
  /bin/echo one >/dev/null &
  /bin/echo two >&2 &
  /bin/echo three >/dev/null 2>&1 &
  /bin/echo four | /bin/cat >/dev/null &
  while (( (wait) > 0 )) { : }
  echo ok
}
str x=$(f)
echo "[${x:!}]"'
    [[ $rc = 0 && $out = '[ok]' && $rerr = two ]]; }; chk cap.113

# cap.114 An integer function no capture reaches may start a job, which
# writes where the program does. `$(exec f …)`'s child may start one that
# holds its pipe: the pipe stays open until the job closes it, so what the
# job writes after `f` returns is collected, and so is what a job started
# by a value call among the call's words writes, since those run in the
# child too.
cap_runs 'x
1' 'fn g -> int {
  /bin/echo x &
  - wait
  return 1
}
int n=$(g)
echo "$n"' \
    && cap_runs '[early
late]' 'fn f {
  echo early
  g &
}
fn g {
  /bin/sleep 0.2
  echo late
}
str x=$(exec f)
echo "[${x:!}]"' \
    && cap_runs '[x
<1>]' 'fn g -> int {
  /bin/echo x &
  - wait
  return 1
}
fn f { echo "<$1>" }
str x=$(exec f $(( (g) )))
echo "[${x:!}]"'; chk cap.114

# cap.116 A lone `exec CMD &` in a captured function is SB4086 alone,
# redirected or not: the parser refuses the redundant `exec` (journal 757)
# before SB5118 and SB5119 judge the function. A list's `exec` meets both
# of them: the list job holds the capture, and the `exec` is reached.
cap_refused ':1:8: error [SB4086] `exec` is redundant before a background job — the job'\''s child already execs a single command, so `$!` is that command; drop the `exec` and keep the `&` (`cmd &`)' \
    'fn f { exec /bin/echo hi & }
echo before
str x=$(f)
echo "after [${x:!}]"' \
    'fn f { exec /bin/echo hi >/dev/null & }
echo before
str x=$(f)
echo "after [${x:!}]"' \
    && { both=1
    for taint in "" --no-taint; do
        SASH_CFLAGS=$taint run_sash 'fn f { /bin/true && exec /bin/echo hi >/dev/null & }
echo before
str x=$(f)
echo "after [${x:!}]"'
        [[ $rc != 0 && -z $out \
           && $err == *":1:8: error [SB5119] this background job is reached from the capture at 3:7$job_lost, or isolate the call as \`\$(exec f …)\`, which collects it"* \
           && $err == *':1:21: error [SB5118] this `exec` is reached from the capture at 3:7 — no function a capture reaches may replace its process (DD#139). Remove `exec` to run the command as a child, or isolate the call as `$(exec f …)`'* \
           && $(grep -cE 'error \[SB[0-9]{4}\]' <<< "$err") = 2 ]] || both=0
    done
    [[ $both = 1 ]]; }; chk cap.116

# cap.22 A MALFORMED `$( )` BODY INSIDE DOUBLE QUOTES IS A DIAGNOSTIC. The
# quoted path's parser was declared `-> Vec<Statement>`, so it had no way to
# carry one: `parse_statement` DID report the error and the caller answered
# `Err(_) => break` and returned the statements it already had. The recursion
# was never at fault — the error channel was severed at the caller. The
# identical unquoted text was SB4014 the whole time.
run_sash 'echo "[$(if)]"'
[[ $rc != 0 && $err == *"SB4014"* ]]; chk cap.22

# cap.23 ...and the sharper face of the same break: a body that starts well
# and then goes wrong was silently TRUNCATED at the error. This one compiled
# clean, exited 0, and printed `[a]` — half the program discarded without a
# word. A parse error that costs you statements and says nothing is worse
# than one that costs you the build.
run_sash 'echo "[$(echo a; if)]"'
[[ $rc != 0 && $err == *"SB4014"* ]]; chk cap.23
# ── `$(<file)` — the slurp form (DD-less; see dollar-lt-file-forks) ──
# It used to be desugared at PARSE time into `$(cat file)`, so a supposedly
# self-contained static binary acquired a runtime dependency on /usr/bin/cat
# and forked a process. The whole reason the spelling exists in bash is that
# it does NOT fork.

printf 'one\ntwo\n' > sf.txt

# sl.1 the value is unchanged by the rewrite: contents with every trailing
# newline stripped, exactly as a `$( )` capture strips them.
run_sash 's=$(<sf.txt)
attest s [[ -n $s ]]
echo "[$s]"'
[[ $rc = 0 && $out = "[one
two]" && -z $err ]]; chk sl.1

# sl.2 THE point of the change, asserted through behaviour the harness can
# see in both modes: a failed slurp reports the FILE, and never `cat` or the
# DD#55 "command failed" wording. Both of those can only appear if an external
# command was forked, so their absence is the no-fork property. (Grepping the
# binary for `/usr/bin/cat` would be more direct, but the harness deletes
# test_bin before the assertion runs, and the C path builds it under a
# different name.)
run_sash 's=$(</nonexistent/sash/slurp)
attest s [[ -n $s ]]
echo "[$s]"'
[[ $rc != 0 && $rerr != *cat* && $rerr != *"command failed"* ]]; chk sl.2

# sl.3 strips EVERY trailing newline, not one — shared with the capture path
# (`sash_capture_drain`) rather than reimplemented, so the two cannot drift.
printf 'x\n\n\n' > sn.txt
run_sash 's=$(<sn.txt)
attest s [[ -n $s ]]
echo "len=$(strlen $s)"'
[[ $rc = 0 && $out = "len=1" && -z $err ]]; chk sl.3

# sl.4 a file with no trailing newline at all is not truncated.
printf 'no-newline' > sw.txt
run_sash 's=$(<sw.txt)
attest s [[ -n $s ]]
echo "len=$(strlen $s)"'
[[ $rc = 0 && $out = "len=10" && -z $err ]]; chk sl.4

# sl.5 an empty file yields the empty string (and `${s:!}` is the sanctioned
# way to use a value that is legitimately empty).
: > se.txt
run_sash 's=$(<se.txt)
echo "len=$(strlen ${s:!})"'
[[ $rc = 0 && $out = "len=0" && -z $err ]]; chk sl.5

# sl.6 the path may be an expansion, not just a literal.
run_sash 'f=sf.txt
s=$(<$f)
attest s [[ -n $s ]]
echo "[$s]"'
[[ $rc = 0 && $out = "[one
two]" && -z $err ]]; chk sl.6

# sl.7 THE TAINT GATE. File contents are external input. While the form
# desugared to `$(cat …)` this was inherited for free from being an external
# capture; a direct read leaves that path, so taint must be re-asserted. A
# regression here is a hole straight through the taint model, not a cosmetic
# slip.
run_sash 's=$(<sf.txt)
echo "$s"'
[[ $rc != 0 && $err == *"SB5020"* ]]; chk sl.7

# sl.8 ...and in a `[[ ]]` operand too, which is a read position. This one
# regressed during the rewrite (the taint dispatcher has a `_` fall-through,
# so the new node was silently LEGAL there) and is the reason the test exists.
run_sash 'if [[ $(<sf.txt) == "one" ]]; then echo y; else echo n; fi'
[[ $rc != 0 && $err == *"SB5020"* ]]; chk sl.8

# sl.9 a missing file ABORTS rather than yielding an empty string. bash warns
# and continues with ""; sash will not hand the program a value it did not
# read. The diagnostic names the FILE (it used to name /usr/bin/cat).
run_sash 's=$(</nonexistent/sash/slurp)
attest s [[ -n $s ]]
echo "[$s]"'
[[ $rc = 1 && $rerr == *"/nonexistent/sash/slurp"* && $rerr == *"No such file"* ]]; chk sl.9

# sl.10 a directory also aborts with the path named. `open` SUCCEEDS on a
# directory (it is `read` that fails EISDIR), so without an explicit check
# this fell through to a generic "read failed" naming nothing.
mkdir -p sdir
run_sash 's=$(<sdir)
attest s [[ -n $s ]]
echo "[$s]"'
[[ $rc = 1 && $rerr == *"sdir"* && $rerr == *"Is a directory"* ]]; chk sl.10

# sl.11 A FILE WHOSE NAME LOOKS LIKE AN OPTION. This is the sharpest
# discriminator, and a third bug the desugar caused: `$(<-n)` became
# `cat -n`, so `-n` was parsed as a FLAG, cat read stdin instead, and the
# slurp yielded nothing. bash reads the file. Any filename reaching a real
# argv is an argument-injection surface; a direct open has no argv at all.
printf 'SECRET\n' > ./-n
run_sash 's=$(<-n)
attest s [[ -n $s ]]
echo "[$s]"'
[[ $rc = 0 && $out = "[SECRET]" && -z $err ]]; chk sl.11

# sl.12 THE SAME SLURP, INSIDE DOUBLE QUOTES. `"$(<f)"` is the spelling most
# people actually write, and it was not a slurp at all: the double-quoted
# string carried its OWN command-substitution parser, which had no `<` probe,
# so the node became a CommandSubstitution with an EMPTY body. `echo "$(<f)"`
# printed nothing where bash prints the file. The value asserted here is
# byte-identical to sl.1's, because there is now one parser and one answer.
run_sash 's="$(<sf.txt)"
attest s [[ -n $s ]]
echo "[$s]"'
[[ $rc = 0 && $out = "[one
two]" && -z $err ]]; chk sl.12

# sl.13 ...and the taint gate reaches it, which is why sl.12 is more than a
# cosmetic fix. With an empty body there was nothing to taint, so
# `s="$(<f)"` laundered file contents into a clean-looking variable while the
# identical UNQUOTED spelling was SB5020 (sl.7). That is a hole straight
# through the taint model, opened by adding two quote characters.
run_sash 's="$(<sf.txt)"
echo "$s"'
[[ $rc != 0 && $err == *"SB5020"* ]]; chk sl.13

# sl.14 the slurp form's closing paren is checked, and the check had never
# run. `expect_rparen` is `parse_slurp_form`'s only caller, and its line was
# cold in the union coverage at f91e1ae -- nothing in the suite had ever
# written a malformed `$(<...)`.
#
# The message text is the assertion, not the code. SB4014 is raised at TEN
# places in `parse/`, so `$err == *SB4014*` would pass if any of them fired
# and would not pin this one; "expected ')'" is unique to this site.
run_sash 'x=$(< a b)
echo "$x"'
[[ $rc != 0 && $err == *"SB4014"* && $err == *"expected ')'"* ]]; chk sl.14

# Counted filenames must not select the prefix before an interior NUL.
printf 'wrong-file\n' > slurp-nul
run_sash 'str text=old
text=$(<$'"'"'slurp-nul\@suffix'"'"')
attest text -n
echo unexpected
ERR { - echo "ERR:$?:${text:!}" }'
[[ $rc = 1 && $out = ERR:1:old && -z $err &&
   $rerr == *"cannot read file"*"Invalid argument"* ]]; chk sl.15

printf 'slurp-nul\0suffix\n' > slurp-nul-name
run_sash 'str text=old
if readline path <slurp-nul-name {
    attest path -n
    text=$(<$path)
    attest text -n
    echo unexpected
}
ERR { - echo "ERR:$?:${text:!}" }'
[[ $rc = 1 && $out = ERR:1:old && -z $err &&
   $rerr == *"cannot read file"*"Invalid argument"* ]]; chk sl.16

# ---- non-ASCII source bytes round-trip (mojibake bug) ----------------------
# Every byte-at-a-time literal scanner built its String with
# `push(byte as char)`, which reads a byte as a Latin-1 code point and
# re-encodes it: 0xC3 became U+00C3 = C3 83. So `caf<C3><A9>` in the source
# became `caf<C3><83><C2><A9>` in the binary -- every non-ASCII literal
# outside single quotes was double-encoded. It survived because the
# corruption is self-consistent: two corrupted strings still compare equal,
# so only output bytes (or a byte length) reveal it.

# utf8.1 unquoted word
run_sash 'echo café'
[[ $rc = 0 && $out = "café" && -z $err ]]; chk utf8.1
# utf8.2 double-quoted
run_sash 'echo "café"'
[[ $rc = 0 && $out = "café" && -z $err ]]; chk utf8.2
# utf8.3 single-quoted -- the one path that was already correct (it slices the
# source range and decodes once). Pinned so a future refactor keeps it.
run_sash "echo 'café'"
[[ $rc = 0 && $out = "café" && -z $err ]]; chk utf8.3
# utf8.4 through an assignment and an expansion
run_sash 'v=café
echo $v'
[[ $rc = 0 && $out = "café" && -z $err ]]; chk utf8.4
# utf8.5 embedded in a longer double-quoted string with an expansion
run_sash 'v=café
echo "x $v y"'
[[ $rc = 0 && $out = "x café y" && -z $err ]]; chk utf8.5
# utf8.6 byte length, not character count: strlen is documented as the BYTE
# length. This reported 7 for a 5-byte string.
run_sash 'v=café
echo $(strlen $v)'
[[ $rc = 0 && $out = "5" && -z $err ]]; chk utf8.6
# utf8.7 a 3-byte sequence (CJK) and a 4-byte one (emoji)
run_sash 'echo 日🎉'
[[ $rc = 0 && $out = "日🎉" && -z $err ]]; chk utf8.7
# utf8.8 a non-ASCII character in $'...' is written `\uHHHH`, and must be
# emitted as its UTF-8 encoding -- two bytes here, not four. This used to be
# spelled `$'caf\xc3\xa9'`; `\xNN` is now capped at `\x7f` (journal 371) and
# `\u` is the way to name a character above ASCII.
run_sash "echo \$'caf\\u00e9'"
[[ $rc = 0 && $out = "café" && -z $err ]]; chk utf8.8
# utf8.9 $'...' ASCII escapes still work alongside the byte path
run_sash "echo \$'a\\tb'"
[[ $rc = 0 && $out = "$(printf 'a\tb')" && -z $err ]]; chk utf8.9
# utf8.10 equality still holds -- it did even while both sides were corrupt,
# which is exactly why this went unnoticed
run_sash 'v=café
if [[ $v == café ]]; then echo ok; else echo no; fi'
[[ $rc = 0 && $out = "ok" && -z $err ]]; chk utf8.10
# utf8.11 the regex engine is BYTE-oriented (lib9.h's chartorune is an
# ASCII-only stub), so `.` matches one byte, not one character. bash in a
# UTF-8 locale matches one character. A real divergence, and now a coherent
# one: it used to disagree with BOTH models because the subject was
# double-encoded.
run_sash 'v=é
if [[ $v =~ ^..$ ]]; then echo two-bytes; else echo no; fi'
[[ $rc = 0 && $out = "two-bytes" && -z $err ]]; chk utf8.11

# --- esc.1-esc.18: the $'...' escape set (DD#115) --------------------------
# `simple_escape` was a near-entirely cold table; probing it found `$'\xff'`
# emitting U+FFFD, and five more silent divergences from bash. The set is now
# DD#72-shaped: a clean modern spelling is kept, archaic bash creep is a clean
# SB4063, and anything bash does not read as an escape still passes through.

# esc.1 the named escapes below 0x80 are kept and match bash exactly.
run_sash "printf '%s' \$'a\\nb\\tc'"
[[ $rc = 0 && $out = "$(printf 'a\nb\tc')" && -z $err ]]; chk esc.1
# esc.2 the rarer named escapes -- \a \b \e \f \v \r -- are kept too.
run_sash "printf '%s' \$'\\a\\b\\e\\f\\v\\r' | /usr/bin/od -An -tx1"
[[ $rc = 0 && $out = " 07 08 1b 0c 0b 0d" && -z $err ]]; chk esc.2
# esc.3 the three self-escapes. `\'` is the only way to get a quote inside.
run_sash "printf '%s' \$'x\\\\y\\'z\\\"w'"
[[ $rc = 0 && $out = 'x\y'"'"'z"w' && -z $err ]]; chk esc.3
# esc.4 `\xNN` names a BYTE. One or two hex digits.
run_sash "printf '%s' \$'\\x41\\x7a'"
[[ $rc = 0 && $out = "Az" && -z $err ]]; chk esc.4
# esc.5 `\x7f` is the cap, and is accepted -- the boundary is inclusive.
run_sash "printf '%s' \$'\\x7f' | /usr/bin/od -An -tx1"
[[ $rc = 0 && $out = " 7f" && -z $err ]]; chk esc.5
# esc.6 `\uHHHH` reads UP TO four hex digits, matching bash -- `\u41` is `A`.
run_sash "printf '%s' \$'\\u41'"
[[ $rc = 0 && $out = "A" && -z $err ]]; chk esc.6
# esc.7 ...and stops at four, so the rest is literal text: `\u0041BC` = "ABC".
run_sash "printf '%s' \$'\\u0041BC'"
[[ $rc = 0 && $out = "ABC" && -z $err ]]; chk esc.7
# esc.8 `\UHHHHHHHH` reads up to eight, reaching beyond the BMP.
run_sash "printf '%s' \$'\\U0001F600'"
[[ $rc = 0 && $out = "😀" && -z $err ]]; chk esc.8
# esc.9 a character above ASCII emits its UTF-8 encoding, not one byte each.
run_sash "printf '%s' \$'\\u00e9' | /usr/bin/od -An -tx1"
[[ $rc = 0 && $out = " c3 a9" && -z $err ]]; chk esc.9
# esc.10 what bash does not read as an escape stays literal, byte for byte.
# No divergence to fix, so no reason to reject.
run_sash "printf '%s' \$'\\q\\z9'"
[[ $rc = 0 && $out = '\q\z9' && -z $err ]]; chk esc.10
# esc.11 bare octal `\101` is REJECTED. sash never read it as bash does (bash
# takes 1-3 digits total); `\x41` says it exactly.
run_sash "echo \$'\\101'"
[[ $rc != 0 && -z $out && $err == *SB4063* ]]; chk esc.11
# esc.12 `\0101` likewise. This is the `010`/`16#ff` of DD#72 all over again:
# bash reads `\010` then `1`, sash read all four digits. Ambiguous by nature.
run_sash "echo \$'\\0101'"
[[ $rc != 0 && -z $out && $err == *SB4063* ]]; chk esc.12
# esc.19 `$'\0'` -- the NUL escape, and the most-used member of the octal
# family -- is rejected too. `\0` IS the octal form, so carving it out would
# contradict the rule; `\x00` says it exactly and is an exact replacement.
# Ten spec sites migrated (journal 371).
run_sash "echo \$'\\0'"
[[ $rc != 0 && -z $out && $err == *SB4063* ]]; chk esc.19
# esc.20 ...and `$'\x00'` is that replacement: it still builds the interior
# NUL, so the DD#55 argv abort still fires rather than truncating.
run_sash 'nul=$'"'"'\x00'"'"'
s="abc${nul}HID"
/usr/bin/printf "[%s]" $s'
[[ $rc != 0 && -z $out && $rerr == *NUL* ]]; chk esc.20
# esc.13 `\cX` control notation is REJECTED -- `\x01` says it better.
run_sash "echo \$'\\cA'"
[[ $rc != 0 && -z $out && $err == *SB4063* ]]; chk esc.13
# esc.14 `\x80` -- one past the cap. A lone byte above ASCII is not UTF-8
# text. This used to emit U+FFFD, silently.
run_sash "echo \$'\\x80'"
[[ $rc != 0 && -z $out && $err == *SB4063* ]]; chk esc.14
# esc.15 `\xff` -- the case that started this. DD#64 promised "any byte via
# \xNN"; it delivered `ef bf bd`. Now it is a diagnostic. DD#115 amends DD#64.
run_sash "echo \$'\\xff'"
[[ $rc != 0 && -z $out && $err == *SB4063* ]]; chk esc.15
# esc.16 a prefix with no hex digits is REJECTED, as DD#72 rejects a bare
# `0x`. bash passes `\x` through literally; a loud error beats a silent one.
run_sash "echo \$'\\x'"
[[ $rc != 0 && -z $out && $err == *SB4063* ]]; chk esc.16
# esc.17 a surrogate is not a character. bash encodes `\ud800` anyway and
# emits `ed a0 80` -- invalid UTF-8 that no conforming reader accepts.
run_sash "echo \$'\\ud800'"
[[ $rc != 0 && -z $out && $err == *SB4063* ]]; chk esc.17
# esc.18 above U+10FFFF is not a character either; bash emits `f4 90 80 80`.
run_sash "echo \$'\\U00110000'"
[[ $rc != 0 && -z $out && $err == *SB4063* ]]; chk esc.18

# Named NUL is counted data in both cstring contexts, not a terminator.
run_sash "$(cat <<'EOF'
str a=$'\@'
str b="a$'\@'b"
echo $a$b | /usr/bin/od -An -tx1
/usr/bin/printf '%s' $a
EOF
)"
[[ $rc != 0 && $out = ' 00 61 00 62 0a' && -z $err && $rerr == *NUL* ]]; chk esc.21

# Every fixed-width escape shares the quoted form's byte meanings.
run_sash "$(cat <<'EOF'
str s=$\@$\n$\t$\r$\a$\b$\e$\E$\f$\v$\\$\'$\"
echo $s | /usr/bin/od -An -tx1
EOF
)"
[[ $rc = 0 && $out = ' 00 0a 09 0d 07 08 1b 1b 0c 0b 5c 27 22 0a' && -z $err && -z $rerr ]]; chk esc.22

run_sash "$(cat <<'EOF'
str s="a$\@$\n$\t$\r$\a$\b$\e$\E$\f$\v$\\$\'$\"b"
echo $s | /usr/bin/od -An -tx1
EOF
)"
[[ $rc = 0 && $out = ' 61 00 0a 09 0d 07 08 1b 1b 0c 0b 5c 27 22 62 0a' && -z $err && -z $rerr ]]; chk esc.23

run_sash "$(cat <<'EOF'
echo pre$\nfoo$\tpost
echo '$\n' "\n" $'\x2f\u00e9'
EOF
)"
[[ $rc = 0 && $out = $'pre\nfoo\tpost\n$\\n \\n /\u00e9' && -z $err && -z $rerr ]]; chk esc.24

# Captured source must not mistake either escaped quote for a boundary.
run_sash "$(cat <<'EOF'
str a=$(echo $\')
str b="$(echo $\")"
echo "$a$b"
EOF
)"
[[ $rc = 0 && $out = "'\"" && -z $err && -z $rerr ]]; chk esc.25

run_sash "$(cat <<'EOF'
map m=()
m[$\']=one
m[$\"]=two
echo ${m[$\']} $m[$\"] "${m[$\']}" "$m[$\"]"
EOF
)"
[[ $rc = 0 && $out = 'one two one two' && -z $err && -z $rerr ]]; chk esc.26

run_sash "$(cat <<'EOF'
str s=ab
s =~ s/a/$\'/
echo "${s:s/b/$\"/}" | /usr/bin/od -An -tx1
EOF
)"
[[ $rc = 0 && $out = ' 27 22 0a' && -z $err && -z $rerr ]]; chk esc.27

run_sash 'echo $\x2f'
[[ $rc != 0 && -z $out && $err == *SB4063* && $err == *'cstring shorthand requires one named escape'* ]]; chk esc.28

run_sash 'echo "$\u00e9"'
[[ $rc != 0 && -z $out && $err == *SB4063* && $err == *'cstring shorthand requires one named escape'* ]]; chk esc.29

run_sash 'echo "$(echo $\U00000041)"'
[[ $rc != 0 && -z $out && $err == *SB4063* && $err == *'cstring shorthand requires one named escape'* ]]; chk esc.30

run_sash 'map m=(); echo ${m[$\q]}'
[[ $rc != 0 && -z $out && $err == *SB4063* && $err == *'cstring shorthand requires one named escape'* ]]; chk esc.31

run_sash 'echo $\0'
[[ $rc != 0 && -z $out && $err == *SB4063* && $err == *'cstring shorthand requires one named escape'* ]]; chk esc.32

run_sash 'echo $\'
[[ $rc != 0 && -z $out && $err == *SB4063* && $err == *'cstring shorthand requires one named escape'* ]]; chk esc.33

run_sash 'str s=a; echo ${s:s/a/$\x41/}'
[[ $rc != 0 && -z $out && $err == *SB4063* && $err == *'cstring shorthand requires one named escape'* ]]; chk esc.34


set -e
tally
