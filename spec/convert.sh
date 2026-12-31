#!/bin/bash
# spec/convert.sh — acceptance tests for sash-convert (DD#57)
set -eu
. common.sh
# sash-convert is a separate tool, independent of sash backend.
# Run only in native mode to avoid 3× redundancy.
[[ ${SASH_MODE:-native} != native ]] && exit 0
setup convert
plan=438
echo "1..$plan" >&3

set +e

# --- DD#57: Mechanical conversions ---

# 57.1 declare -i → int
run_convert '#!/bin/bash
declare -i x=5
echo $x'
[[ $rc = 0 && $out == *'int x=5'* && $out != *'declare'* && -z $err ]]; chk 57.1

# 57.2 declare -a → array
run_convert '#!/bin/bash
declare -a arr=(1 2 3)'
[[ $rc = 0 && $out == *'array arr=(1 2 3)'* && $out != *'declare'* && -z $err ]]; chk 57.2

# 57.3 declare -A → map
run_convert '#!/bin/bash
declare -A m=([a]=1)'
[[ $rc = 0 && $out == *'map m=([a]=1)'* && $out != *'declare'* && -z $err ]]; chk 57.3

# 57.4a declare -r → const
run_convert '#!/bin/bash
declare -r x=5'
[[ $rc = 0 && $out == *'const x=5'* && $out != *'declare'* && -z $err ]]; chk 57.4a

# 57.4b readonly → const
run_convert '#!/bin/bash
readonly msg=hello'
[[ $rc = 0 && $out == *'const msg=hello'* && $out != *'readonly'* && -z $err ]]; chk 57.4b

# 57.4c declare -ri → const int
run_convert '#!/bin/bash
declare -ri MAX=100'
[[ $rc = 0 && $out == *'const int MAX=100'* && $out != *'declare'* && -z $err ]]; chk 57.4c

# 57.5 backtick → $()
run_convert '#!/bin/bash
x=`date`'
[[ $rc = 0 && $out == *'$(date)'* && $out != *'`'* && -z $err ]]; chk 57.5

# 57.6a [ ] → [[ ]]
run_convert '#!/bin/bash
if [ "$x" -gt 0 ]; then echo yes; fi'
[[ $rc = 0 && $out == *'[['* && $out == *']]'* && $out != *'[ "'* && -z $err ]]; chk 57.6a

# 57.6b complex numeric comparison gets MANUAL annotation
run_convert '#!/bin/bash
if [[ "$x" -gt 0 ]]; then echo yes; fi'
[[ $rc = 0 && $out == *'MANUAL'* && $out == *'-gt'* && -z $err ]]; chk 57.6b

# 57.7a ${var-x} → ${var:-x}
run_convert '#!/bin/bash
echo ${HOME-default}'
[[ $rc = 0 && $out == *'${HOME:-default}'* && -z $err ]]; chk 57.7a

# 57.7b ${var:-x} unchanged
run_convert '#!/bin/bash
echo ${HOME:-default}'
[[ $rc = 0 && $out == *'${HOME:-default}'* && -z $err ]]; chk 57.7b

# 57.8 let → (( ))
run_convert '#!/bin/bash
let "x=3+4"'
[[ $rc = 0 && $out == *'(( x=3+4 ))'* && $out != *'let'* && -z $err ]]; chk 57.8

# 57.9 typeset → bare assignment
run_convert '#!/bin/bash
typeset y=10'
[[ $rc = 0 && $out == *'y=10'* && $out != *'typeset'* && -z $err ]]; chk 57.9

# 57.15 output is valid sash-native (convert then compile)
cat > .input.sh << 'SH'
#!/bin/bash
declare -i x=5
echo $x
SH
sash-convert .input.sh -o .converted.sash 2>err
rc=$?; err=$(<err)
[[ $rc = 0 && -z $err ]]; chk 57.15a
sash .converted.sash -o .binary 2>err
rc=$?; err=$(<err)
[[ $rc = 0 && -z $err ]]; chk 57.15b

# 57.16 --annotate adds "# was: ..." comments
run_convert_annotate '#!/bin/bash
declare -i x=5'
[[ $rc = 0 && $out == *'# was: declare -i x=5'* && -z $err ]]; chk 57.16a

run_convert_annotate '#!/bin/bash
echo hello'
[[ $rc = 0 && $out != *'# was:'* && -z $err ]]; chk 57.16b

# --- DD#57: Arithmetic side-effect extraction ---

# 57.10 $((x=10)) → ((x=10))
run_convert '#!/bin/bash
y=$((x=10))'
[[ $rc = 0 && $out == *'(( x=10 ))'* && -z $err ]]; chk 57.10

# --- DD#57: Subshell conversion ---

# 57.11 subshell with assignments → synthetic function or MANUAL
run_convert '#!/bin/bash
(x=5; echo $x)'
[[ $rc = 0 && ( $out != *'(x=5'* || $out == *'MANUAL'* ) && -z $err ]]; chk 57.11

# 57.12 subshell with cd → save/restore or MANUAL
run_convert '#!/bin/bash
(cd /tmp; ls)'
[[ $rc = 0 && ( $out != *'(cd /tmp'* || $out == *'MANUAL'* ) && -z $err ]]; chk 57.12

# --- DD#57: Shellcheck integration ---

# 57.31 shellcheck consumed internally — CHECK hint appears for SC2086
run_convert '#!/bin/bash
x=hello
echo $x'
[[ $rc = 0 && $out == *'# CHECK:'*'SC2086'* && -z $err ]]; chk 57.31a

# 57.31b SC2248 also triggers CHECK hint (optional check, stricter quoting)
run_convert '#!/bin/bash
x=hello
cmd $x'
[[ $rc = 0 && $out == *'# CHECK:'* && -z $err ]]; chk 57.31b

# 57.32 shellcheck-unclean input still converts successfully
run_convert '#!/bin/bash
x=hello
echo $x'
[[ $rc = 0 && $out == *'echo $x'* && -z $err ]]; chk 57.32

# --- DD#57: Format consistency ---

# 57.38 convert output matches --extract from compiled binary
cat > .input.sh << 'SH'
#!/bin/bash
declare -i x=5
echo $x
SH
sash-convert .input.sh -o .converted.sash 2>err
sash .converted.sash -o .binary 2>>err
sash --extract .binary > .extracted.sash 2>>err
err=$(<err)
diff -q .converted.sash .extracted.sash > /dev/null 2>&1
[[ $? = 0 && -z $err ]]; chk 57.38

# --- DD#57 / DD#60: Positional conversion ---

# 57.13 top-level $1 → a hoisted `arg1=$(- arg 1)` + placeholder attest.
# `$(- arg 1)` is tainted (DD#60), so the inline substitution this spec used to
# assert could never compile — every use raised SB5020.
run_convert '#!/bin/bash
echo $1'
[[ $rc = 0 && $out == *'arg1=$(- arg 1); attest arg1 [[ -n $arg1 ]]'* \
   && $out == *'MANUAL'* && $out == *'echo $arg1'* && -z $err ]]; chk 57.13a

# 57.13b ${1} → the same hoist, ${@} → $(argv 1), ${#} → $(( (argc) - 1 ))
run_convert '#!/bin/bash
echo ${1} ; for x in ${@}; do echo $x; done ; echo ${#}'
[[ $rc = 0 && $out == *'arg1=$(- arg 1)'* && $out == *'$(argv 1)'* \
   && $out == *'$(( (argc) - 1 ))'* && -z $err ]]; chk 57.13b

# 57.13c ${#x} length sugar (DD#75 §4). This spec used to assert the bug: it
# required `${#arr}` AND `${#s}` to become `$(len …)`, which conflated the
# element count with a byte length and — after DD#75 made `len` collection-only
# — emitted a program that did not compile. The subscript says which question
# is being asked; see 57.74–57.78. `${#}` (arg count) is unaffected.
run_convert '#!/bin/bash
arr=(a b c); echo ${#arr}; s=hi; echo ${#s}; echo ${#arr[@]}'
[[ $rc = 0 && $out == *'$(strlen ${arr[0]})'* && $out == *'$(strlen $s)'* && $out == *'$(len arr)'* && $out != *'${#'* && -z $err ]]; chk 57.13c

# conv.f1 $@ inside a function is NOT preserved — the DD#46 amendment of
# 2026-08-26 rejects `$@`/`$*` universally, so a function body needs the
# `args` forms too. This spec used to pin the unconverted gap. `echo` joins,
# so the target here is `$(join args)` and not the `@args` splat (SB5030).
run_convert '#!/bin/bash
greet() { echo "$@"; }'
[[ $rc = 0 && $out == *'echo "$(join args)"'* && $out != *'"$@"'* && $out != *'argv'* && -z $err ]]; chk conv.f1

# conv.f2 $1 inside a function is preserved
run_convert '#!/bin/bash
one() { echo "$1"; }'
[[ $rc = 0 && $out == *'"$1"'* && $out != *'arg 1'* && -z $err ]]; chk conv.f2

# conv.f3 $# inside a function is preserved
run_convert '#!/bin/bash
n() { echo "$#"; }'
[[ $rc = 0 && $out == *'"$#"'* && $out != *'argc'* && -z $err ]]; chk conv.f3

# conv.q1 top-level for-in over "$@" → bare $(argv 1) (quotes dropped, DD#22)
#
# `$(argv 1)`, not `$(argv)`: DD#60 says `$(argv)` includes argv[0], the
# program name, while bash's "$@" is argv[1:]. The old output iterated one
# extra time with the program's own path as the first value. The body gains a
# leading attest because the loop variable is tainted per-iteration.
run_convert '#!/bin/bash
for x in "$@"; do echo "$x"; done'
[[ $rc = 0 && $out == *'for x in $(argv 1)'* && $out != *'for x in $(argv)'* \
   && $out == *'do attest x [[ -n $x ]];'* && $out == *'MANUAL'* && -z $err ]]; chk conv.q1

# --- DD#57: Trap conversion ---

# 57.14 moved to spec/signals.sh (57.14a, 57.14b)

# --- DD#57: MANUAL annotations ---

# 57.20 eval
run_convert '#!/bin/bash
eval "echo hello"'
[[ $rc = 0 && $out == *'# MANUAL:'*'eval'* && $out == *'eval "echo hello"'* && -z $err ]]; chk 57.17

# 57.21a source
run_convert '#!/bin/bash
source helper.sh'
[[ $rc = 0 && $out == *'# MANUAL:'*'source'* && $out == *'source helper.sh'* && -z $err ]]; chk 57.18a

# 57.21b dot command
run_convert '#!/bin/bash
. helper.sh'
[[ $rc = 0 && $out == *'# MANUAL:'* && $out == *'. helper.sh'* && -z $err ]]; chk 57.18b

# 57.22 ${!var} indirect expansion
run_convert '#!/bin/bash
x=HOME
echo ${!x}'
[[ $rc = 0 && $out == *'# MANUAL:'*'indirect'* && $out == *'${!x}'* && -z $err ]]; chk 57.19

# 57.23 nameref
run_convert '#!/bin/bash
declare -n ref=x'
[[ $rc = 0 && $out == *'# MANUAL:'*'nameref'* && $out == *'declare -n ref=x'* && -z $err ]]; chk 57.20

# 57.24 process substitution
run_convert '#!/bin/bash
diff <(echo a) <(echo b)'
[[ $rc = 0 && $out == *'# MANUAL:'*'process substitution'* && $out == *'diff'* && -z $err ]]; chk 57.21

# 57.25 ${var@X} parameter transformation
run_convert '#!/bin/bash
x=hello
echo ${x@U}'
[[ $rc = 0 && $out == *'# MANUAL:'*'parameter transformation'* && $out == *'${x@U}'* && -z $err ]]; chk 57.22

# 57.26 heredoc command substitution
run_convert '#!/bin/bash
cat <<EOF
today is $(date)
EOF'
[[ $rc = 0 && $out == *'# MANUAL:'*'heredoc'* && -z $err ]]; chk 57.23

# 57.27 export
run_convert '#!/bin/bash
export PATH="/usr/bin"'
[[ $rc = 0 && $out == *'# MANUAL:'*'export'* && $out == *'export PATH='* && -z $err ]]; chk 57.24

# 57.28 select
run_convert '#!/bin/bash
select opt in a b c; do echo $opt; break; done'
[[ $rc = 0 && $out == *'# MANUAL:'*'select'* && $out == *'select opt'* && -z $err ]]; chk 57.25

# 57.29 coproc
run_convert '#!/bin/bash
coproc cat'
[[ $rc = 0 && $out == *'# MANUAL:'*'coproc'* && $out == *'coproc cat'* && -z $err ]]; chk 57.26

# 57.30a set -e
run_convert '#!/bin/bash
set -e'
[[ $rc = 0 && $out == *'# MANUAL:'*'set'* && $out == *'set -e'* && -z $err ]]; chk 57.27a

# 57.30b set -u
run_convert '#!/bin/bash
set -u'
[[ $rc = 0 && $out == *'# MANUAL:'*'set'* && $out == *'set -u'* && -z $err ]]; chk 57.27b

# 57.30c shopt
run_convert '#!/bin/bash
shopt -s nullglob'
[[ $rc = 0 && $out == *'# MANUAL:'*'shopt'* && $out == *'shopt -s nullglob'* && -z $err ]]; chk 57.27c

# 57.31 alias
run_convert '#!/bin/bash
alias ll="ls -la"'
[[ $rc = 0 && $out == *'# MANUAL:'*'alias'* && $out == *'alias ll='* && -z $err ]]; chk 57.28

# 57.32 unconvertible subshell
run_convert '#!/bin/bash
(echo hello; echo world)'
[[ $rc = 0 && $out == *'# MANUAL:'*'subshell'* && $out == *'echo hello'* && -z $err ]]; chk 57.29

# 57.33 unconvertible lines pass through unchanged
run_convert '#!/bin/bash
eval "echo hello"'
[[ $rc = 0 && $out == *'eval "echo hello"'* && $out == *'# MANUAL:'* && -z $err ]]; chk 57.30

# --- DD#57: CHECK annotations ---

# 57.40 SC2086 → CHECK hint
run_convert '#!/bin/bash
x=hello
echo $x'
[[ $rc = 0 && $out == *'# CHECK:'*'SC2086'* && $out == *'echo $x'* && -z $err ]]; chk 57.33

# 57.42 unquoted vars not altered, only annotated
run_convert '#!/bin/bash
x=hello
echo $x'
[[ $rc = 0 && $out == *'echo $x'* && $out != *'echo "$x"'* && -z $err ]]; chk 57.34

# --- DD#57: ATTEST annotations ---

# 57.50a known external → attest line
run_convert '#!/bin/bash
today=$(date +%Y-%m-%d)'
[[ $rc = 0 && $out == *'attest today'* && $out == *'today=$(date +%Y-%m-%d)'* && -z $err ]]; chk 57.35a

# 57.50b known external → attest line
run_convert '#!/bin/bash
host=$(hostname)'
[[ $rc = 0 && $out == *'attest host'* && $out == *'host=$(hostname)'* && -z $err ]]; chk 57.35b

# 57.51 unknown external → ATTEST hint
run_convert '#!/bin/bash
result=$(some_unknown_command arg1)'
[[ $rc = 0 && $out == *'# ATTEST:'*'some_unknown_command'* && $out == *'result=$(some_unknown_command arg1)'* && -z $err ]]; chk 57.36

# 57.52 read -r VAR → readline VAR (DD#99)
run_convert '#!/bin/bash
read -r line'
[[ $rc = 0 && $out == *'readline line'* && $out != *'read -r line'* && -z $err ]]; chk 57.37

# --- DD#57: I/O ---

# 57.60a file argument
cat > .input.sh << 'SH'
#!/bin/bash
declare -i x=5
SH
rc=-1 out="" err=""
sash-convert .input.sh > out 2> err
rc=$?; out=$(<out); err=$(<err)
[[ $rc = 0 && $out == *'int x=5'* && -z $err ]]; chk 57.39a

# 57.60b stdin
rc=-1 out="" err=""
sash-convert < .input.sh > out 2> err
rc=$?; out=$(<out); err=$(<err)
[[ $rc = 0 && $out == *'int x=5'* && -z $err ]]; chk 57.39b

# 57.61 -o file
rc=-1 err=""
sash-convert .input.sh -o .output.sash 2> err
rc=$?; err=$(<err)
[[ $rc = 0 && $(<.output.sash) == *'int x=5'* && -z $err ]]; chk 57.40

# 57.65 convert | compile → working binary
cat > .input.sh << 'SH'
#!/bin/bash
declare -i x=5
echo $x
SH
rc=-1 out="" err=""
sash-convert .input.sh -o .converted.sash 2>err
sash .converted.sash -o .binary 2>>err
./.binary > out 2>>err
rc=$?; out=$(<out); err=$(<err)
[[ $rc = 0 && $out = "5" && -z $err ]]; chk 57.41


# --- DD#30 numeric comparison conversion ---

# 30.5 convert [[ $x -gt N ]] to (( x > N )). Here x is a string — it is
# never declared int — so its read takes the abort disposition, as any string
# read in arithmetic must (DD#77); 57.246 runs the result.
run_convert '#!/bin/bash
if [[ $x -gt 5 ]]; then echo yes; fi'
[[ $rc = 0 && $out == *'(( ${x:?x is not an integer} > 5 ))'* && -z $err ]]; chk 30.5a

run_convert '#!/bin/bash
if [[ $x -le 10 ]]; then echo yes; fi'
[[ $rc = 0 && $out == *'(( ${x:?x is not an integer} <= 10 ))'* && -z $err ]]; chk 30.5b

run_convert '#!/bin/bash
if [[ $x -eq 0 ]]; then echo yes; fi'
[[ $rc = 0 && $out == *'(( ${x:?x is not an integer} == 0 ))'* && -z $err ]]; chk 30.5c


# --- DD#30 unset scalar conversion ---

# 30.30 convert unset var (scalar) to var=""
run_convert '#!/bin/bash
x=hello
unset x'
[[ $rc = 0 && $out == *'x=""'* && -z $err ]]; chk 30.30


# --- DD#53 tilde expansion (~, ~/path) — converter side (compiler side: taint.sh 53.x) ---

# 57.47 bare ~ → hoisted $(- getenv HOME) + attest, use $home
run_convert '#!/bin/bash
echo ~'
[[ $rc = 0 && $out == *'home=$(- getenv HOME)'* && $out == *'attest home'* && $out == *'echo $home'* && -z $err ]]; chk 57.47

# 57.48 ~/path → $home/path
run_convert '#!/bin/bash
echo ~/foo'
[[ $rc = 0 && $out == *'echo $home/foo'* && $out == *'home=$(- getenv HOME)'* && -z $err ]]; chk 57.48

# 57.49 tilde in assignment value → $home/p
run_convert '#!/bin/bash
x=~/p'
[[ $rc = 0 && $out == *'x=$home/p'* && $out == *'home=$(- getenv HOME)'* && -z $err ]]; chk 57.49

# 57.50 ~/$x concatenation composes as $home/$x
run_convert '#!/bin/bash
echo ~/$x'
[[ $rc = 0 && $out == *'echo $home/$x'* && -z $err ]]; chk 57.50

# 57.51 quoted ~ is a literal — untouched, no getenv hoist
run_convert "#!/bin/bash
echo '~'"
[[ $rc = 0 && $out == *"echo '~'"* && $out != *'getenv HOME'* && -z $err ]]; chk 57.51

# 57.52 embedded tilde (a~b) is a literal — untouched
run_convert '#!/bin/bash
echo a~b'
[[ $rc = 0 && $out == *'echo a~b'* && $out != *'getenv HOME'* && -z $err ]]; chk 57.52

# 57.53 ~user not mechanically resolvable → MANUAL, untouched
run_convert '#!/bin/bash
echo ~root'
[[ $rc = 0 && $out == *'# MANUAL:'*'tilde'* && $out == *'echo ~root'* && -z $err ]]; chk 57.53

# 57.54 multi-tilde word (~/a:~/b) → MANUAL, no partial rewrite
run_convert '#!/bin/bash
PATH=~/bin:~/lib'
[[ $rc = 0 && $out == *'# MANUAL:'*'tilde'* && $out == *'PATH=~/bin:~/lib'* && $out != *'$home'* && -z $err ]]; chk 57.54

# 57.55 tilde in command position → MANUAL, untouched
run_convert '#!/bin/bash
~/bin/prog foo'
[[ $rc = 0 && $out == *'# MANUAL:'*'command position'* && $out == *'~/bin/prog foo'* && -z $err ]]; chk 57.55

# --- DD#99: the read family ---

# 57.56 plain `read VAR` (no -r) also becomes readline
run_convert '#!/bin/bash
read line'
[[ $rc = 0 && $out == *'readline line'* && -z $err ]]; chk 57.56

# 57.57 the trim difference gets a CHECK — readline keeps the line verbatim
run_convert '#!/bin/bash
read -r line'
[[ $rc = 0 && $out == *'# CHECK:'*'IFS whitespace'* && -z $err ]]; chk 57.57

# 57.58 `IFS= read -r` is the exact equivalent — no CHECK, and IFS= is dropped
run_convert '#!/bin/bash
IFS= read -r line'
[[ $rc = 0 && $out == *'readline line'* && $out != *'IFS='* && $out != *'# CHECK:'* && -z $err ]]; chk 57.58

# 57.59 `while IFS= read -r x` converts in place (do/done is accepted sugar)
run_convert '#!/bin/bash
while IFS= read -r x; do
  echo "$x"
done'
[[ $rc = 0 && $out == *'while readline x; do'* && -z $err ]]; chk 57.59

# 57.61 multi-target read has no equivalent → MANUAL, left alone
run_convert '#!/bin/bash
read a b c'
[[ $rc = 0 && $out == *'# MANUAL:'*'multi-target'* && $out == *'read a b c'* && -z $err ]]; chk 57.61

# 57.62 read -a splits on IFS, sash read splits on NUL → MANUAL, never a guess
run_convert '#!/bin/bash
read -a arr'
[[ $rc = 0 && $out == *'# MANUAL:'*'read -a'*'NUL'* && $out == *'read -a arr'* && -z $err ]]; chk 57.62

# 57.63 a combined flag carrying -a is caught too
run_convert '#!/bin/bash
read -ra arr'
[[ $rc = 0 && $out == *'# MANUAL:'*'read -a'* && -z $err ]]; chk 57.63

# 57.64 any other read flag → MANUAL naming it
run_convert '#!/bin/bash
read -p "name? " ans'
[[ $rc = 0 && $out == *'# MANUAL:'*'read -p'* && $out == *'read -p'* && -z $err ]]; chk 57.64

# 57.65 bare read fills $REPLY, which sash does not have → MANUAL
run_convert '#!/bin/bash
read'
[[ $rc = 0 && $out == *'# MANUAL:'*'REPLY'* && -z $err ]]; chk 57.65

# 57.66 mapfile -t A < f → tr | read, with the redirect moved onto tr
run_convert '#!/bin/bash
mapfile -t names < f'
[[ $rc = 0 && $out == *'/usr/bin/tr "\n" "\0" < f | read names'* && $out != *'mapfile'* && -z $err ]]; chk 57.66

# 57.67 readarray is the same builtin
run_convert '#!/bin/bash
readarray -t L'
[[ $rc = 0 && $out == *'/usr/bin/tr "\n" "\0" | read L'* && $out != *'readarray'* && -z $err ]]; chk 57.67

# 57.68 mapfile as a pipeline stage keeps the upstream producer
run_convert '#!/bin/bash
cat z | mapfile -t P'
[[ $rc = 0 && $out == *'cat z | /usr/bin/tr "\n" "\0" | read P'* && -z $err ]]; chk 57.68

# 57.69 without -t bash keeps the trailing newline — no sash equivalent
run_convert '#!/bin/bash
mapfile lines < f'
[[ $rc = 0 && $out == *'# MANUAL:'*'without -t'* && $out == *'mapfile lines < f'* && -z $err ]]; chk 57.69

# 57.70 the ATTEST hint names the collection form for a bulk target
run_convert '#!/bin/bash
mapfile -t names < f'
[[ $rc = 0 && $out == *'# ATTEST: names'*'attest x in names'* && -z $err ]]; chk 57.70

# 57.71 and the scalar form for readline
run_convert '#!/bin/bash
read -r line'
[[ $rc = 0 && $out == *'# ATTEST: line'*'attest line [['* && -z $err ]]; chk 57.71

# 57.72 an after-hint sorts before the next line's before-hint, so a MANUAL
# note never reads as belonging to the preceding command
run_convert '#!/bin/bash
read -r x
read a b c'
[[ $rc = 0 && $out == *'# ATTEST: x'*'# MANUAL:'*'multi-target'* && -z $err ]]; chk 57.72

# 57.73 converted read output compiles and runs
cat > .input.sh << 'SH'
#!/bin/bash
while IFS= read -r line; do
  echo "[$line]"
done
SH
rc=-1 out="" err=""
sash-convert .input.sh 2>err \
  | sed 's|^# ATTEST: line.*|attest line [[ $line =~ ^.*$ ]]|' > .converted.sash
sash .converted.sash -o .binary 2>>err
printf 'aa\nbb\n' | ./.binary > out 2>>err
rc=$?; out=$(<out); err=$(<err)
[[ $rc = 0 && $out == '[aa]
[bb]' && -z $err ]]; chk 57.73

# --- DD#75 §4 + DD#97: the four `${#…}` questions, and the keyword ---

# bash collapses four different questions into one spelling family, and the
# converter used to collapse them further by stripping the subscript: `${#a}`
# (bash: 1) and `${#a[@]}` (bash: 3) both became `$(len a)`. `${#s}` on a
# scalar became `$(len s)`, which since DD#75 does not even compile.

# 57.74 `${#a[@]}` / `${#a[*]}` — element count
run_convert '#!/bin/bash
a=(x y z)
echo "${#a[@]}"
echo "${#a[*]}"'
[[ $rc = 0 && $out == *'$(len a)'* && $out != *'strlen'* && -z $err ]]; chk 57.74

# 57.75 bare `${#a}` on an array — byte length of ELEMENT 0, not the count
run_convert '#!/bin/bash
a=(x y z)
echo "${#a}"'
[[ $rc = 0 && $out == *'$(strlen ${a[0]})'* && $out != *'$(len a)'* && -z $err ]]; chk 57.75

# 57.76 bare `${#s}` on a scalar — byte length of the scalar
run_convert '#!/bin/bash
s=hello
echo "${#s}"'
[[ $rc = 0 && $out == *'$(strlen $s)'* && $out != *'len s'* && -z $err ]]; chk 57.76

# 57.77 `${#a[i]}` — byte length of one element
run_convert '#!/bin/bash
a=(x yy zzz)
echo "${#a[1]}"'
[[ $rc = 0 && $out == *'$(strlen ${a[1]})'* && $out != *'$(len a)'* && -z $err ]]; chk 57.77

# 57.78 the two spellings no longer convert to the same thing
run_convert '#!/bin/bash
a=(x y z)
echo "${#a}"
echo "${#a[@]}"'
[[ $rc = 0 && $out == *'$(strlen ${a[0]})'* && $out == *'$(len a)'* && -z $err ]]; chk 57.78

# 57.79 `${##…}` is a prefix strip, not a length.
run_convert '#!/bin/bash
p=aabb
echo "${p##a}"'
[[ $rc = 0 && $out == *'$(- sub "$p"'* && $out != *'strlen'* && $out != *'len '* && -z $err ]]; chk 57.79

# 57.80 DD#97: bash declares an array implicitly; the keyword is introduced
run_convert '#!/bin/bash
a=(x y z)'
[[ $rc = 0 && $out == *'array a=(x y z)'* && -z $err ]]; chk 57.80

# 57.81 a subscripted assignment cannot take the keyword inline
run_convert '#!/bin/bash
a[0]=x'
[[ $rc = 0 && $out == *'array a'* && $out == *'a[0]=x'* && -z $err ]]; chk 57.81

# 57.82 an already-declared name does not get a second keyword
run_convert '#!/bin/bash
declare -A m
m[k]=v'
[[ $rc = 0 && $out == *'map m'* && $out != *'array m'* && -z $err ]]; chk 57.82

# 57.83 mapfile fills an array, so its target needs declaring too
run_convert '#!/bin/bash
mapfile -t c < f'
[[ $rc = 0 && $out == *'array c'* && -z $err ]]; chk 57.83

# 57.84 ROUND TRIP: all four rows compile and agree with bash (1 3 3 1 5)
rc=-1 out="" err=""
cat > .input.sh <<'SH'
#!/bin/bash
a=(x y z)
s=hello
echo "${#a}"
echo "${#a[@]}"
echo "${#a[*]}"
echo "${#a[1]}"
echo "${#s}"
SH
sash-convert .input.sh 2>err > .converted.sash
sash .converted.sash -o .binary 2>>err
./.binary > out 2>>err
rc=$?; out=$(<out); err=$(<err)
[[ $rc = 0 && $out == $'1\n3\n3\n1\n5' && -z $err ]]; chk 57.84

# 57.85 ROUND TRIP: a subscripted assignment compiles and runs
rc=-1 out="" err=""
cat > .input.sh <<'SH'
#!/bin/bash
a[0]=x
a[1]=y
echo "${a[1]}"
SH
sash-convert .input.sh 2>err > .converted.sash
sash .converted.sash -o .binary 2>>err
./.binary > out 2>>err
rc=$?; out=$(<out); err=$(<err)
[[ $rc = 0 && $out = "y" && -z $err ]]; chk 57.85


# ── conv.x1-x9 DD#60 positionals: converted output runs, and agrees with bash ──
#
# The gate on `converter-positional-use-needs-bless` is "output either compiles
# or carries a MANUAL marker". These go further and round-trip it: convert,
# compile the conversion, run it with `a b c`, and compare against what bash
# printed for the same script. A substring assertion on converted text cannot
# catch a conversion that compiles and prints the wrong thing — and three of
# these did exactly that.

# conv.x1 a hoisted positional round-trips
run_convert '#!/bin/bash
echo "$1"'
converted=$out
run_sash "$converted" a b c
[[ $rc = 0 && $out = "a" && -z $err ]]; chk conv.x1

# conv.x2 two expansions in one string keep the separator between them.
#
# Stock tree-sitter-bash 0.25 gives the SECOND simple_expansion inside a
# string a span that includes the preceding whitespace ("$1 $1" → the second
# node is " $1"), so rewriting that span silently deleted the space: this
# printed "aa". Every expansion family the converter rewrites was affected.
run_convert '#!/bin/bash
echo "$1 $2"'
converted=$out
run_sash "$converted" a b c
[[ $rc = 0 && $out = "a b" && -z $err ]]; chk conv.x2

# conv.x3 the same source twice — separator kept, and the hoist is emitted once
run_convert '#!/bin/bash
echo "$1 $1"'
converted=$out
[[ $(grep -c 'arg1=\$(- arg 1)' <<<"$converted") = 1 ]]; chk conv.x3a
run_sash "$converted" a b c
[[ $rc = 0 && $out = "a a" && -z $err ]]; chk conv.x3b

# conv.x4 $# is the user-arg count, not -1.
#
# The converter emitted `$(($(argc) - 1))`. A command substitution is not an
# arithmetic operand: it parsed as literal 0, so this printed **-1** — a
# wrong answer, silently, since the argv trio landed. `(argc)` is the DD#58
# arithmetic sexpr spelling.
run_convert '#!/bin/bash
echo "$#"'
converted=$out
run_sash "$converted" a b c
[[ $rc = 0 && $out = "3" && -z $err ]]; chk conv.x4

# conv.x5 for-in over "$@" iterates the USER arguments only.
#
# `$(argv)` includes argv[0] (DD#60), so the old output ran one extra
# iteration with the program's own path as the first value. Bash's "$@" is
# argv[1:] — that is `$(argv 1)`.
run_convert '#!/bin/bash
for x in "$@"; do echo "$x"; done'
converted=$out
run_sash "$converted" a b c
[[ $rc = 0 && $out = "a
b
c" && -z $err ]]; chk conv.x5

# conv.x6 the same, written across lines and braced, with an empty arg list
run_convert '#!/bin/bash
for x in "${@}"; do
  echo "[$x]"
done'
converted=$out
run_sash "$converted"
[[ $rc = 0 && -z $out && -z $err ]]; chk conv.x6

# conv.x7: keep manual migration, but describe all three existing empty cases.
run_convert '#!/bin/bash
/bin/echo "$@"'
[[ $rc = 0 && $out == *'MANUAL'* && $out == *'SB5032'* &&
   $out == *'@{a:~}'*'zero arguments'* && $out == *'@{a:-}'*'one empty argument'* &&
   $out == *'@{a:?WORD}'*'abort'* && $out == *'/bin/echo "$@"'* && -z $err ]]; chk conv.x7

# conv.x8 function-local positionals still pass through untouched (DD#46)
run_convert '#!/bin/bash
one() { echo "$1 $#"; }'
[[ $rc = 0 && $out == *'echo "$1 $#"'* && $out != *'arg1='* && -z $err ]]; chk conv.x8

# conv.x9 a known env var twice in one string also keeps its separator
run_convert '#!/bin/bash
echo "$HOME $HOME"'
[[ $rc = 0 && $out == *'echo "$home $home"'* && -z $err ]]; chk conv.x9

# ── DD#80 subscripts ─────────────────────────────────────────
# bash evaluates every subscript arithmetically; sash takes a direct key. The
# bash idioms convert to sash that does not compile unless the subscript is
# rewritten (SB4030 for a bare name, SB4041 for an expression).

# 57.86 a bare name subscript on an array is a variable read → $i
run_convert '#!/bin/bash
declare -a a=(10 20 30)
i=1
echo "${a[i]}"'
[[ $rc = 0 && $out == *'echo "${a[$i]}"'* && -z $err ]]; chk 57.86

# 57.87 an expression subscript becomes explicit arithmetic, and the read
#       inside it carries the abort disposition like any other (DG 2026-09-14).
#       bash parses the index as one opaque `word`, so there are no operand
#       nodes to patch — `arith_text_dispositions` does it on the raw text.
run_convert '#!/bin/bash
declare -a a=(10 20 30)
i=1
echo "${a[i+1]}"'
[[ $rc = 0 && $out == *'${a[$(( ${i:?i is not an integer}+1 ))]}'* && -z $err ]]; chk 57.87

# 57.88 a nested subscript is an expression like any other: it opens
# arithmetic, where the inner cell's read takes its disposition. As an
# expansion, `${a[0]}` of a string array would be a string index (SB4030).
# tree-sitter-bash cannot parse this form at all — it yields an ERROR node —
# so the rewrite runs off the raw text. 57.248 runs the result.
run_convert '#!/bin/bash
declare -a a=(10 20 30)
echo "${a[a[0]]}"'
[[ $rc = 0 && $out == *'${a[$(( ${a[0]:?a is not an integer} ))]}'* && -z $err ]]; chk 57.88

# 57.89 an integer literal is already a direct key — untouched
run_convert '#!/bin/bash
declare -a a=(10 20 30)
echo "${a[5]}"'
[[ $rc = 0 && $out == *'echo "${a[5]}"'* && -z $err ]]; chk 57.89

# 57.90 a bareword key on a map is already direct — untouched
run_convert '#!/bin/bash
declare -A m
m[foo]=1
echo "${m[foo]}"'
[[ $rc = 0 && $out == *'echo "${m[foo]}"'* && $out != *'${m[$foo]}'* && -z $err ]]; chk 57.90

# 57.91 an already-direct $var subscript is left alone (not double-dollared)
run_convert '#!/bin/bash
declare -a a=(10 20 30)
i=1
echo "${a[$i]}"'
[[ $rc = 0 && $out == *'echo "${a[$i]}"'* && $out != *'$$'* && -z $err ]]; chk 57.91

# 57.92 `@` in a subscript is a splat, not a ${var@X} transformation — it must
# not draw the MANUAL note (it did before the subscript work)
run_convert '#!/bin/bash
declare -a a=(1 2)
echo "${a[@]}"'
[[ $rc = 0 && $out != *'parameter transformation'* && -z $err ]]; chk 57.92

# ── DD#75 retired bracket forms ──────────────────────────────
# `${a[@]}` / `${a[*]}` / `${!a[@]}` are rejected by the compiler (SB4038).
# What replaces one depends on context: `@a` is a splat, legal as a for-in
# source or an array-literal element, `$(join a)` is a scalar, and `$(keys m)`
# is a splat that cannot be joined at all (SB5025).

# 57.93 a for-in source becomes the bare splat, quotes and all
run_convert '#!/bin/bash
declare -a a=(1 2 3)
for v in "${a[@]}"; do echo "$v"; done'
[[ $rc = 0 && $out == *'for v in @a;'* && $out != *'[@]'* && -z $err ]]; chk 57.93

# 57.94 a value context becomes the join
run_convert '#!/bin/bash
declare -a a=(1 2 3)
x="${a[@]}"'
[[ $rc = 0 && $out == *'x=$(join a)'* && -z $err ]]; chk 57.94

# 57.95 `echo` takes the join — it rejects a splat outright (SB5030), and the
# join is what bash'"'"'s quoted form produces anyway
run_convert '#!/bin/bash
declare -a a=(1 2 3)
echo "${a[@]}"'
[[ $rc = 0 && $out == *'echo $(join a)'* && -z $err ]]; chk 57.95

# 57.96 `[*]` is the joined string everywhere
run_convert '#!/bin/bash
declare -a a=(1 2 3)
echo "${a[*]}"'
[[ $rc = 0 && $out == *'echo $(join a)'* && -z $err ]]; chk 57.96

# 57.97 spliced into a larger string, only the expansion is replaced
run_convert '#!/bin/bash
declare -a a=(1 2 3)
echo "pre${a[@]}post"'
[[ $rc = 0 && $out == *'"pre$(join a)post"'* && -z $err ]]; chk 57.97

# 57.98 a map'"'"'s keys in a for-in header become $(keys m)
run_convert '#!/bin/bash
declare -A m=([x]=1)
for k in "${!m[@]}"; do echo "$k"; done'
[[ $rc = 0 && $out == *'for k in $(keys m);'* && -z $err ]]; chk 57.98

# 57.99 an indexed array'"'"'s "keys" are indices, and sash has no index-range
# sugar — say so rather than invent a loop shape
run_convert '#!/bin/bash
declare -a a=(1 2 3)
for i in "${!a[@]}"; do echo "$i"; done'
[[ $rc = 0 && $out == *'MANUAL'* && $out == *'index-range'* \
   && $out != *'indirect expansion'* && -z $err ]]; chk 57.99

# 57.100 a splat into an external command has no faithful mechanical answer —
# an empty array would run it with too few arguments (SB5032)
run_convert '#!/bin/bash
declare -a a=(1 2 3)
/bin/grep foo "${a[@]}"'
[[ $rc = 0 && $out == *'MANUAL'* && $out == *'SB5032'* && -z $err ]]; chk 57.100

# 57.101 `${#a[@]}` already reached the length path — still $(len a)
run_convert '#!/bin/bash
declare -a a=(1 2 3)
echo "${#a[@]}"'
[[ $rc = 0 && $out == *'$(len a)'* && -z $err ]]; chk 57.101

# ── here-strings: `consumer <<< WORD` → `producer | consumer` (DD#83) ──

# 57.102 the plain form — `<<<` is exactly a pipe in sash
run_convert '#!/bin/bash
x=hello
cat <<< "$x"'
[[ $rc = 0 && $out == *'echo "$x" | cat'* && $out != *'<<<'* && -z $err ]]; chk 57.102

# 57.103 the consumer keeps its own arguments, and they stay on the right
run_convert '#!/bin/bash
x=hello
grep -c foo <<< "$x"'
[[ $rc = 0 && $out == *'echo "$x" | grep -c foo'* && -z $err ]]; chk 57.103

# 57.104 a `$(…)` word pipes the command directly — `echo $(cmd)` does not
# compile (SB5020, tainted substitution inline), so there is no other form
run_convert '#!/bin/bash
grep foo <<< "$(ls)"'
[[ $rc = 0 && $out == *'ls | grep foo'* && $out != *'echo'* && -z $err ]]; chk 57.104

# 57.105 …and that swap is a real divergence: `$(…)` collapses trailing
# newlines, the pipe does not
run_convert '#!/bin/bash
grep foo <<< "$(ls)"'
[[ $rc = 0 && $out == *'CHECK'* && $out == *'trailing newline'* ]]; chk 57.105

# 57.106 the common idiom — a compound consumer is a `redirected_statement`,
# so the producer goes in front of the whole loop
run_convert '#!/bin/bash
while read -r l; do echo "$l"; done <<< "$(printf "a\nb\n")"'
# (the CHECK note quotes `<<<`, so pin the absence of the *redirect*)
[[ $rc = 0 && $out == *'| while readline l'* && $out != *'done <<<'* && -z $err ]]; chk 57.106

# 57.107 `read v <<< "$x"` converts — the here-string is a redirect, not a
# computed target (it used to draw the DD#99 "not a plain name" MANUAL)
run_convert '#!/bin/bash
x=hello
read v <<< "$x"'
[[ $rc = 0 && $out == *'echo "$x" | readline v'* \
   && $out != *'not a plain name'* && -z $err ]]; chk 57.107

# 57.108 a literal word needs no quoting — sash `echo` never word-splits
run_convert '#!/bin/bash
cat <<< literal'
[[ $rc = 0 && $out == *'echo literal | cat'* && -z $err ]]; chk 57.108

# 57.109 except `-n`, which both bash and sash read as the retired
# no-newline flag (SB5059) rather than as text
run_convert '#!/bin/bash
cat <<< -n'
[[ $rc = 0 && $out == *'printf "%s\n" -n | cat'* && $out != *'echo -n'* && -z $err ]]; chk 57.109

# 57.110 another redirect on the same statement still binds the consumer
run_convert '#!/bin/bash
x=hello
cat <<< "$x" > out'
[[ $rc = 0 && $out == *'echo "$x" | cat  > out'* || $out == *'echo "$x" | cat > out'* ]]; chk 57.110

# ── DD#75 §1: the keyword specials are canonical, the punctuation is sugar ──

# 57.111 $? → $(status)
run_convert '#!/bin/bash
/bin/true
echo "$?"'
[[ $rc = 0 && $out == *'echo "$(status)"'* && -z $err ]]; chk 57.111

# 57.112 $$ → $(getpid), spliced inside a string
run_convert '#!/bin/bash
echo "pid-$$"'
[[ $rc = 0 && $out == *'echo "pid-$(getpid)"'* && -z $err ]]; chk 57.112

# 57.113 $! → $(getcpid)
run_convert '#!/bin/bash
/bin/sleep 0 &
echo $!'
[[ $rc = 0 && $out == *'echo $(getcpid)'* && -z $err ]]; chk 57.113

# 57.114 in arithmetic the canonical spelling is the DD#58 sexpr — the
# command-substitution form is not an arith operand (SB4020), the same trap
# `$#` → `$(( (argc) - 1 ))` already had
run_convert '#!/bin/bash
n=$(( $? + $$ ))'
[[ $rc = 0 && $out == *'$(( (status) + (getpid) ))'* && -z $err ]]; chk 57.114

# 57.115 …and these three are process-wide, so unlike $@/$*/$# they convert
# inside a function body too
run_convert '#!/bin/bash
f() { /bin/true; echo $?; }'
[[ $rc = 0 && $out == *'echo $(status)'* && -z $err ]]; chk 57.115

# ── whole-node rewrites must compose with patches inside the node ──
# A `[ … ]` replacement and a patch inside it cannot both be applied: the
# inner one re-emits source the outer one already consumed. The output was
# silently corrupt, not an error.

# 57.116 `[ "$HOME" = x ]` — was `if [[ $HOME == x ]]$home" = x ]`
run_convert '#!/bin/bash
if [ "$HOME" = x ]; then echo y; fi'
[[ $rc = 0 && $out == *'if [[ $home == x ]]; then echo y; fi'* && -z $err ]]; chk 57.116

# 57.117 …and the hoisted getenv+attest survives the splice
run_convert '#!/bin/bash
if [ "$HOME" = x ]; then echo y; fi'
[[ $rc = 0 && $out == *'home=$(- getenv HOME)'* && $out == *'attest home'* ]]; chk 57.117

# 57.118 `[ "$1" = x ]` — the commonest shape of the bug
run_convert '#!/bin/bash
if [ "$1" = x ]; then echo y; fi'
[[ $rc = 0 && $out == *'if [[ $arg1 == x ]]; then echo y; fi'* && -z $err ]]; chk 57.118

# 57.119 `${#s}` inside a test converts to $(strlen …) exactly once
run_convert '#!/bin/bash
s=abc
if [ "${#s}" -gt 0 ]; then echo y; fi'
[[ $rc = 0 && $out == *'$(strlen $s)'* && $out != *'${#s}'* && -z $err ]]; chk 57.119

# 57.120 a test with nothing to splice folds with visible review guidance
run_convert '#!/bin/bash
if [ x = y ]; then echo y; fi'
[[ $rc = 0 && $out == *'folded literal test `[ x = y ]` -> `! :`'* &&
   $out == *'if ! :; then echo y; fi'* && -z $err ]]; chk 57.120

# ── Every other whole-node replacement, audited after 57.116 (DD#83 note) ──
# A handler that replaces its whole node must splice its children's patches
# itself. These four were all corrupting output the same way.

# 57.121 `declare -i n=$?` — was `int n=$?$(status)`
run_convert '#!/bin/bash
declare -i n=$?
echo $n'
[[ $rc = 0 && $out == *'int n=$(status)'* && $out != *'n=$?$'* && -z $err ]]; chk 57.121

# 57.122 a declaration value holding a known env var
run_convert '#!/bin/bash
declare -a a=("$HOME")
echo "${a[0]}"'
[[ $rc = 0 && $out == *'array a=("$home")'* && $out == *'home=$(- getenv HOME)'* ]]; chk 57.122

# 57.123 `let` — was `(( x = $? ))$(status)"`
run_convert '#!/bin/bash
true
let "x = $?"
echo $x'
[[ $rc = 0 && $out == *'(( x = (status) ))'* && $out != *'))$'* && -z $err ]]; chk 57.123

# 57.124 `let` is an arithmetic context, so the operand takes the sexpr form
run_convert '#!/bin/bash
s=abc
let "y = ${#s}"
echo $y'
[[ $rc = 0 && $out == *'(( y = (strlen $s) ))'* && $out != *'${#s}'* ]]; chk 57.124

# 57.125 a mapfile redirect carries onto `tr` in its *converted* form
run_convert '#!/bin/bash
mapfile -t b < "$HOME"
echo "${b[0]}"'
[[ $rc = 0 && $out == *'< "$home"'* && $out != *'< "$HOME"'* ]]; chk 57.125

# 57.126 `${#s}` in arithmetic — `$(strlen …)` there is SB4020, a command
# substitution is not an arithmetic operand.
run_convert '#!/bin/bash
s=abc
echo $(( ${#s} + 1 ))'
[[ $rc = 0 && $out == *'$(( (strlen $s) + 1 ))'* && $out != *'$(strlen'* ]]; chk 57.126

# 57.127 …and the collection count
run_convert '#!/bin/bash
a=(1 2 3)
echo $(( ${#a[@]} + 1 ))'
[[ $rc = 0 && $out == *'$(( (len a) + 1 ))'* && $out != *'$(len'* ]]; chk 57.127

# 57.128 outside arithmetic the command-substitution spelling is still right
run_convert '#!/bin/bash
s=abc
echo "${#s}"'
[[ $rc = 0 && $out == *'$(strlen $s)'* && $out != *'(( '* ]]; chk 57.128

# ── DD#75 §5 / DD#81: in-function $@ / $* / $# → the `args` array ──
# Top-level positionals go to $(argv)/$(arg N)/$(argc); inside a function they
# are the caller's arguments, which sash exposes as `args`.

# 57.129 `$#` needs NO conversion — DD#46 keeps it function-local *and*
# sash-native (it is scalar, so the `$` sigil is consistent). The braced
# spelling is the only one that moves: `${#}` is SB4034, because `#` inside
# `${…}` reads as the length operator. (This task was filed claiming the
# target was `${#args}`; that is SB4038, retired by DD#75 §4. It is neither.)
run_convert '#!/bin/bash
f() { echo $#; echo ${#}; }
f a b'
[[ $rc = 0 && $out == *'echo $#'* && $out == *'echo $#'* \
   && $out != *'len args'* && $out != *'${#'* ]]; chk 57.129

# 57.130 …including inside arithmetic, where it is left exactly as written
run_convert '#!/bin/bash
f() { n=$(( $# + 1 )); echo $n; }
f a'
[[ $rc = 0 && $out == *'$(( $# + 1 ))'* && $out != *'len args'* ]]; chk 57.130

# 57.131 `$*` is always the joined string
run_convert '#!/bin/bash
f() { echo "$*"; }
f a b'
[[ $rc = 0 && $out == *'echo "$(join args)"'* ]]; chk 57.131

# 57.132 a for-in source takes the splat, and the quotes must go: sash reads
# a quoted "@args" as the plain literal.
run_convert '#!/bin/bash
f() { for x in "$@"; do echo "$x"; done; }
f a b'
[[ $rc = 0 && $out == *'for x in @args;'* && $out != *'"@args"'* ]]; chk 57.132

# 57.133 a command argument takes the splat too
run_convert '#!/bin/bash
g() { echo "$1"; }
f() { g "$@"; }
f a'
[[ $rc = 0 && $out == *'g @args'* && $out != *'"@args"'* ]]; chk 57.133

# 57.134 …except echo, which joins its arguments: a splat there is SB5030
run_convert '#!/bin/bash
f() { echo "$@"; }
f a b'
[[ $rc = 0 && $out == *'echo "$(join args)"'* && $out != *'echo @args'* ]]; chk 57.134

# 57.135 an assignment right-hand side is a value, not an argument list
run_convert '#!/bin/bash
f() { j="$@"; echo "$j"; }
f a b'
[[ $rc = 0 && $out == *'j="$(join args)"'* && $out != *'@args'* ]]; chk 57.135

# 57.136 `$@` inside a larger string has no sash form — MANUAL, not a silent
# `"@args"` literal
run_convert '#!/bin/bash
g() { echo "$1"; }
f() { g "pre $@ post"; }
f a'
[[ $rc = 0 && $out == *'# MANUAL:'* && $out == *'g "pre $@ post"'* ]]; chk 57.136

# 57.137 unquoted `$@` converts, with a CHECK: bash re-splits on IFS
run_convert '#!/bin/bash
g() { echo "$1"; }
f() { g $@; }
f a'
[[ $rc = 0 && $out == *'g @args'* && $out == *'# CHECK: unquoted `$@`'* ]]; chk 57.137

# 57.138 the braced `${@}`/`${*}` take the same treatment as the bare ones
run_convert '#!/bin/bash
f() { echo "${*}"; g "${@}"; }
g() { echo "$1"; }
f a b'
[[ $rc = 0 && $out == *'echo "$(join args)"'* && $out == *'g @args'* ]]; chk 57.138

# 57.139 control: at top level the argv trio is still what is emitted
run_convert '#!/bin/bash
for x in "$@"; do echo "$x"; done'
[[ $rc = 0 && $out == *'$(argv 1)'* && $out != *'@args'* ]]; chk 57.139

# 57.140 a function body mixing all three converts to something that compiles
run_convert '#!/bin/bash
g() { echo "g:$1"; }
f() {
  echo $#
  for x in "$@"; do echo "$x"; done
  echo "$*"
  g "$@"
}
f a b'
[[ $rc = 0 && $out != *'$@'* && $out != *'$*'* && $out == *'echo $#'* && -z $err ]]; chk 57.140

# ── DD#69 addendum / DD#23: `true` and `false` are externalized ──
# They resolve to /usr/bin/true|false, not inline non-forking builtins. What
# that costs depends on whether anything reads the status, so the hint says
# one thing or the other rather than both.

# 57.141 a bare `false` ABORTS (DD#55) where bash only sets $? — the serious
# case, and the only one that gets the abort wording.
run_convert '#!/bin/bash
false
echo after'
[[ $rc = 0 && $out == *'ABORTS the program (DD#55)'* && $out == *'! :'* ]]; chk 57.141

# 57.142 a bare `true` cannot abort — it is a no-op that now costs a fork, so
# it takes the fork wording, NOT a warning about an exit that cannot happen.
run_convert '#!/bin/bash
true
echo after'
[[ $rc = 0 && $out == *'forks and execs'* && $out != *'ABORTS'* ]]; chk 57.142

# 57.143 a condition consumes the status: bash semantics, but a fork per pass
run_convert '#!/bin/bash
while true; do break; done'
[[ $rc = 0 && $out == *'forks and execs'* && $out != *'ABORTS'* ]]; chk 57.143

# 57.144 …so does a `&&`/`||` list — `false || …` does not abort
run_convert '#!/bin/bash
false || echo fallback'
[[ $rc = 0 && $out == *'forks and execs'* && $out != *'ABORTS'* ]]; chk 57.144

# 57.145 …and a negation
run_convert '#!/bin/bash
if ! true; then echo n; fi'
[[ $rc = 0 && $out == *'forks and execs'* && $out != *'ABORTS'* ]]; chk 57.145

# 57.146: a true capture still needs only the fork-cost hint.
run_convert '#!/bin/bash
x=$(true)
echo "$x"'
[[ $rc = 0 && $out == *'forks and execs'* && $out != *'ABORTS'* ]]; chk 57.146

# 57.147 the word `true` inside a string, or in a comment, is not a command
run_convert '#!/bin/bash
echo "true is a word here"
# a comment mentioning false
echo ok'
[[ $rc = 0 && $out != *'externalized, DD#23'* ]]; chk 57.147

# ── DD#57 string→int disposition (DG, 2026-09-14) ──────────────────
# Bash has one scalar type, so `i=1` is a string that arithmetic silently
# coerces; sash requires the coercion to be spelled (SB4030). The converter
# cannot derive the answer from the source, so DG chose **abort**: emit
# `${i:?msg}`. It keeps "bad input is an error" rather than inventing a zero,
# and diverges from bash only on input bash would have silently read as 0.

# 57.148 a bare read in $(( )) gets the abort disposition
run_convert '#!/bin/bash
i=1
echo $(( i + 1 ))'
[[ $rc = 0 && $out == *'$(( ${i:?i is not an integer} + 1 ))'* && -z $err ]]; chk 57.148

# 57.149 `$i` is the same read, same disposition
run_convert '#!/bin/bash
i=1
echo $(( $i + 1 ))'
[[ $rc = 0 && $out == *'${i:?i is not an integer}'* && $out != *'$i '* && -z $err ]]; chk 57.149

# 57.150 `${i}` likewise
run_convert '#!/bin/bash
i=1
echo $(( ${i} + 1 ))'
[[ $rc = 0 && $out == *'${i:?i is not an integer}'* && -z $err ]]; chk 57.150

# 57.151 `declare -i` converts to sash `int`, which needs no disposition —
#        adding one would be noise on a name that is already well-typed.
run_convert '#!/bin/bash
declare -i j=2
echo $(( j + 1 ))'
[[ $rc = 0 && $out == *'int j=2'* && $out == *'$(( j + 1 ))'* && $out != *':?'* ]]; chk 57.151

# 57.152 an assignment TARGET is written, not read. `${c:?…} = …` is both
#        wrong and unparseable, so the left side of `=` is left alone.
run_convert '#!/bin/bash
i=1
(( c = i + 1 ))
echo $c'
[[ $rc = 0 && $out == *'(( c = ${i:?i is not an integer} + 1 ))'* ]]; chk 57.152

# 57.153 `k++` is a write too
run_convert '#!/bin/bash
k=0
(( k++ ))
echo $k'
[[ $rc = 0 && $out == *'(( k++ ))'* && $out != *'k:?'* ]]; chk 57.153

# 57.154 `${#s}` is a length operator, not a plain read. An earlier cut of
#        this feature matched it on child count alone and replaced the whole
#        expansion, silently dropping the `#` — the converted program then
#        computed something else entirely.
run_convert '#!/bin/bash
s="hello"
echo $(( ${#s} + 1 ))'
[[ $rc = 0 && $out == *'$(( (strlen $s) + 1 ))'* && $out != *'s:?'* ]]; chk 57.154

# 57.155 a bare (non-arithmetic) read is untouched — the disposition is
#        required by arithmetic, not by every use of a string.
run_convert '#!/bin/bash
i=1
echo $i'
[[ $rc = 0 && $out == *'echo $i'* && $out != *':?'* ]]; chk 57.155

# ── DD#31 prefix ++/-- (convert-prefix-incdec) ──────────────────
# Bash has both prefix and postfix; sash has only postfix. The converter
# rewrites where the value is discarded (the rewrite is then exact) and
# annotates where it is read (there is no equivalent spelling).

# 57.156 a bare `(( ++j ))` statement discards the value — `j++` is exact
run_convert '#!/bin/bash
declare -i j=0
(( ++j ))
echo $j'
[[ $rc = 0 && $out == *'(( j++ ))'* && $out != *'CHECK: prefix'* ]]; chk 57.156

# 57.157 `--` takes the same path
run_convert '#!/bin/bash
declare -i m=5
(( --m ))
echo $m'
[[ $rc = 0 && $out == *'(( m-- ))'* && $out != *'CHECK: prefix'* ]]; chk 57.157

# 57.158 a comma element of a `(( ))` statement is still a discarded value
run_convert '#!/bin/bash
declare -i x=0 k=0
(( x++, ++k ))
echo $k'
[[ $rc = 0 && $out == *'(( x++, k++ ))'* && $out != *'CHECK: prefix'* ]]; chk 57.158

# 57.159 the `for` header update slot. tree-sitter hands back the operand as
#        a bare `word` here, not a `variable_name` as it does inside (( )) —
#        an earlier cut looked for `variable_name` only and silently emitted
#        the prefix form verbatim.
run_convert '#!/bin/bash
for (( i=0; i < 3; ++i )); do echo $i; done'
[[ $rc = 0 && $out == *'for (( i=0; i < 3; i++ ))'* && $out != *'CHECK: prefix'* ]]; chk 57.159

# 57.160 the `for` header initializer slot
run_convert '#!/bin/bash
for (( ++i; i < 3; i++ )); do echo $i; done'
[[ $rc = 0 && $out == *'for (( i++; i < 3; i++ ))'* && $out != *'CHECK: prefix'* ]]; chk 57.160

# 57.161 the `for` header CONDITION is read — annotate, never rewrite
run_convert '#!/bin/bash
for (( ; ++i < 3; )); do echo $i; done'
[[ $rc = 0 && $out == *'CHECK: prefix'* && $out == *'++i < 3'* ]]; chk 57.161

# 57.162 a value context: `$(( ++i ))` yields the post-increment value, and
#        `i++` does not. No rewrite is sound, so it gets a CHECK.
run_convert '#!/bin/bash
declare -i i=0
y=$(( ++i ))
echo $y'
[[ $rc = 0 && $out == *'CHECK: prefix'* && $out == *'$(( ++i ))'* ]]; chk 57.162

# 57.163 `(( ++i ))` as an `if` condition is the same compound_statement node
#        as the bare statement form — only the parent field distinguishes them.
#        The prefix stays; only the DD#31 comparison is added.
run_convert '#!/bin/bash
declare -i i=0
if (( ++i )); then echo hi; fi'
[[ $rc = 0 && $out == *'CHECK: prefix'* && $out == *'(( ++i != 0 ))'* ]]; chk 57.163

# ---- DD#118: the converter must emit the explicit test spellings ----

# 57.164 bash's single `=` becomes `==` on the way through [ ] → [[ ]]
run_convert 'x=a
if [ "$x" = y ]; then echo m; fi'
[[ $rc = 0 && $out == *'[[ $x == y ]]'* ]]; chk 57.164

# 57.165 …and in input that was already [[ ]], which skips the bracket rewrite
run_convert 'x=a
if [[ $x = y ]]; then echo m; fi'
[[ $rc = 0 && $out == *'[[ $x == y ]]'* ]]; chk 57.165

# 57.166 bash's implicit `-n` is made explicit
run_convert 'x=a
if [ "$x" ]; then echo m; fi'
[[ $rc = 0 && $out == *'[[ -n $x ]]'* ]]; chk 57.166

# 57.167 …including the already-[[ ]] form
run_convert 'x=a
if [[ $x ]]; then echo m; fi'
[[ $rc = 0 && $out == *'[[ -n $x ]]'* ]]; chk 57.167

# 57.168 a negated bare word keeps the `!` and gains the `-n`
run_convert 'x=a
if [ ! "$x" ]; then echo m; fi'
[[ $rc = 0 && $out == *'[[ ! -n $x ]]'* ]]; chk 57.168

# 57.169 every conjunct is rewritten, and the connectors survive verbatim
run_convert 'x=a
y=b
if [[ $x = a && $y = b ]]; then echo m; fi'
[[ $rc = 0 && $out == *'[[ $x == a && $y == b ]]'* ]]; chk 57.169

# 57.170 an operator that was already right is left alone (no double-rewrite)
run_convert 'x=a
if [[ $x == y ]]; then echo m; fi'
[[ $rc = 0 && $out == *'[[ $x == y ]]'* && $out != *'==='* ]]; chk 57.170

# 57.171 a two-operand file test is not a bare word
run_convert 'if [ -f /etc/passwd ]; then echo m; fi'
[[ $rc = 0 && $out == *'[[ -f /etc/passwd ]]'* ]]; chk 57.171

# 57.172 `=~` is untouched — its RHS is a pattern, not an operand
run_convert 'x=a
if [[ $x =~ [a-z] ]]; then echo m; fi'
[[ $rc = 0 && $out == *'=~ [a-z]'* ]]; chk 57.172

# ── An ERROR the converter does not recognise is now DISCLOSED ──────────
# tree-sitter-bash 0.25 cannot parse a glued `=` inside single brackets:
# `[ a=b ]` reads as an assignment prefix plus a command named `]`, so no
# `test_command` node exists and `convert_test_command` never runs. The text
# was emitted verbatim and then COMPILED, with DD#23 resolving `[` to the
# external /usr/bin/[ — a bash test silently became a forked coreutils
# invocation. Nothing unsound (the manifest discloses the external), but a
# downgrade the user did not ask for and was not told about.

# 57.173 the unparseable test is reported, and still passed through
run_convert '#!/bin/bash
[ a=b ]'
[[ $rc = 0 && $out == *'# MANUAL: could not parse'*'[ a=b ]'*    && $out == *'[ a=b ]'* && -z $err ]]; chk 57.173

# 57.174 CONTROL for 57.173: the same test WITHOUT the glued `=` parses, so
# it converts and must NOT be reported. Without this pair 57.173 is satisfied
# by a converter that flags every line it sees.
run_convert '#!/bin/bash
[ a = b ]'
[[ $rc = 0 && $out == *'folded literal test `[ a = b ]` -> `! :`'* &&
   $out == *$'\n! :' && $out != *'# MANUAL: could not parse'* &&
   -z $err ]]; chk 57.174

# 57.175 only the OUTERMOST ERROR is reported. tree-sitter fragments a bad
# region into nested ERROR nodes — this input also yields one for the stray
# `; then` — and those are artefacts of the failed parse, not separate
# things to fix. Counting is the whole check: asserting mere presence passes
# with the duplicates still there.
run_convert '#!/bin/bash
if [ a=b ]; then echo hi; fi'
n=$(printf '%s\n' "$out" | grep -c '# MANUAL: could not parse')
[[ $rc = 0 && $n = 1 && -z $err ]]; chk 57.175

# 57.176 CONTROL for the recognised-ERROR arm: `${a[a[0]]}` is also an ERROR
# node (DD#80, a different grammar hole) but IS handled, so it must convert
# and stay unreported. Pins that the generic note did not swallow the
# specific handler that runs before it.
run_convert '#!/bin/bash
declare -a a
echo ${a[a[0]]}'
[[ $rc = 0 && $out == *'${a[$(( ${a[0]:?a is not an integer} ))]}'* && $out != *'# MANUAL: could not parse'*    && -z $err ]]; chk 57.176

# 57.177 a long span is truncated to one bounded line — the note has to stay
# a single comment, and the span can be arbitrarily long
run_convert '#!/bin/bash
[ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa=b ]'
[[ $rc = 0 && $out == *'# MANUAL: could not parse'*'…'* && -z $err ]]; chk 57.177

# ── An int operand of a string test is quoted (DD#30) ──────────────────
# sash's `[[ ]]` compares strings and an int is never converted implicitly,
# so a whole int operand is SB4030; `"$n"` is the explicit conversion. The
# converter quotes every whole expansion that holds an int in sash. Which
# names do is a name-based superset — `declare -i`/`local -i`, arithmetic
# writes, `let`, and copies of an int expansion — because over-quoting a
# whole expansion never changes a `[[ ]]` meaning, while a missed name is a
# loud SB4030, never a silent change. Before this, every converted test on
# an int failed to compile.

# 57.178 an int variable is quoted
run_convert '#!/bin/bash
declare -i n=3
if [[ $n == 3 ]]; then echo yes; fi'
[[ $rc = 0 && $out == *'[[ "$n" == 3 ]]'* && -z $err ]]; chk 57.178

# 57.179 CONTROL for 57.178: a string variable keeps the bare form. Without
# it, 57.178 is satisfied by a converter that quotes every operand.
run_convert '#!/bin/bash
s=abc
if [[ $s == abc ]]; then echo m; fi'
[[ $rc = 0 && $out == *'[[ $s == abc ]]'* && $out != *'"$s"'* && -z $err ]]; chk 57.179

# 57.180 `$?` converts to `$(status)`, an int, so it is quoted too
run_convert '#!/bin/bash
/bin/true
if [[ $? == 0 ]]; then echo ok; fi'
[[ $rc = 0 && $out == *'[[ "$(status)" == 0 ]]'* && -z $err ]]; chk 57.180

# 57.181 an arithmetic expansion is an int
run_convert '#!/bin/bash
declare -i n=1
if [[ $(( n - 1 )) == 0 ]]; then echo zero; fi'
[[ $rc = 0 && $out == *'[[ "$(( n - 1 ))" == 0 ]]'* && -z $err ]]; chk 57.181

# 57.182 the quote-stripping pass keeps an int operand's quotes. `[ ]` →
# `[[ ]]` strips quotes it no longer needs, and these it does.
run_convert '#!/bin/bash
declare -i n=3
if [ "$n" = 3 ]; then echo eq; fi'
[[ $rc = 0 && $out == *'[[ "$n" == 3 ]]'* && -z $err ]]; chk 57.182

# 57.183 a name assigned in arithmetic holds an int
run_convert '#!/bin/bash
(( z = 5 ))
if [[ $z == 5 ]]; then echo five; fi'
[[ $rc = 0 && $out == *'[[ "$z" == 5 ]]'* && -z $err ]]; chk 57.183

# 57.184 so does a copy of an int expansion
run_convert '#!/bin/bash
declare -i n=3
m=$n
if [[ $m == 3 ]]; then echo three; fi'
[[ $rc = 0 && $out == *'[[ "$m" == 3 ]]'* && -z $err ]]; chk 57.184

# 57.185 and every name a `let` writes. tree-sitter parses `let`'s arguments
# as words and strings, not arithmetic, so they are found as text.
run_convert '#!/bin/bash
let "j = 2" k=7
if [[ $j == 2 && $k == 7 ]]; then echo let; fi'
[[ $rc = 0 && $out == *'[[ "$j" == 2 && "$k" == 7 ]]'* && -z $err ]]; chk 57.185

# 57.186 a C-style `for` body is not arithmetic — only its header is. The
# body was treated as arithmetic, so `$?` became the sexpr `(status)` and a
# read gained an arithmetic abort disposition, both inside a `[[ ]]`.
run_convert '#!/bin/bash
for (( i=0; i<1; i++ )); do
  /bin/true
  if [[ $? == 0 && $i == 0 ]]; then echo body; fi
done'
[[ $rc = 0 && $out == *'[[ "$(status)" == 0 && "$i" == 0 ]]'* \
   && $out != *'(status) =='* && $out != *'${i:?'* && -z $err ]]; chk 57.186

# 57.187 --annotate never puts its comment inside the added quotes. There
# it would become part of the operand, and the test would compare against
# the comment's text. (A mid-line comment still comments out the rest of
# its line; that is notes/tasks/bug-convert-annotate-midline.md.)
run_convert_annotate '#!/bin/bash
/bin/true
if [[ $? == 0 ]]; then echo ok; fi'
[[ $rc = 0 && $out == *'"$(status)"'* && $out != *'"$(status)  # was'* && -z $err ]]; chk 57.187

# 57.188 round trip: the conversions above compile and print what bash does
# (the `$?` read sits in an elif since journal 751)
run_convert '#!/bin/bash
declare -i n=3
if [[ $n == 3 ]]; then echo yes; fi
for (( i=0; i<1; i++ )); do
  if /bin/false; then echo wrong
  elif [[ $? == 1 && $i == 0 ]]; then echo body; fi
done'
converted=$out
run_sash "$converted"
[[ $rc = 0 && $out = $'yes\nbody' && -z $err ]]; chk 57.188

# 57.189 nothing inside a command substitution is arithmetic, wherever the
# substitution sits: its body is statements. Before, a `$?` there became the
# sexpr `(status)` and a string read gained an integer disposition, both
# inside a `[[ ]]`. (sash rejects a capture as an arithmetic operand, SB4035,
# so this pins the text.)
run_convert '#!/bin/bash
s=abc
/bin/true
echo $(( $( [[ $? == 0 && $s == abc ]] && echo 1 ) + 1 ))'
[[ $rc = 0 && $out == *'[[ "$(status)" == 0 && $s == abc ]]'* \
   && $out != *'(status) =='* && $out != *'${s:?'* && -z $err ]]; chk 57.189

# 57.190 the other int forms are quoted too: a length, a braced read, `$$`, a
# unary operand, a parenthesised test, a single-bracket test, and a name
# written by `++`. The round trip prints what bash does.
run_convert '#!/bin/bash
s=abc
declare -i n=3
(( ++q ))
if [[ ${#s} == 3 && ${n} == 3 && -n $n && ( $q == 1 ) ]]; then echo forms; fi
if [ $n = 3 ] && [[ $$ != 0 ]]; then echo more; fi'
converted=$out
run_sash "$converted"
[[ $converted == *'[[ "$(strlen $s)" == 3 && "${n}" == 3 && -n "$n" && ( "$q" == 1 ) ]]'* \
   && $converted == *'[[ "$n" == 3 ]] && [[ "$(getpid)" != 0 ]]'* \
   && $rc = 0 && $out = $'forms\nmore' && -z $err ]]; chk 57.190

# 57.191 CONTROL: an operand of the `-eq` family is not quoted. The converter
# rewrites those tests to `(( ))`, where an int is already an int.
run_convert '#!/bin/bash
declare -i n=3
if [[ $n -eq 3 ]] && [ $n -lt 4 ]; then echo num; fi'
converted=$out
run_sash "$converted"
[[ $converted == *'(( n == 3 )) && (( n < 4 ))'* && $converted != *'"$n"'* \
   && $rc = 0 && $out = num && -z $err ]]; chk 57.191

# DD136: ordinary colon operands become write-only value sinks. Exercise
# both annotation settings against the real compiler, not just converted text.
discard_roundtrip() {
    local source=$1 expected=$2 expected_rc=${3:-0} expected_error=${4:-}
    local expect_sink=${5:-yes} annotated converted bad=0
    for annotated in no yes; do
        if [[ $annotated = yes ]]; then
            run_convert_annotate "$source"
        else
            run_convert "$source"
        fi
        converted=$out
        [[ $rc = 0 && -z $err && $converted != *'# MANUAL:'* &&
           ( $expect_sink = no || $converted == *'array _='* ) ]] || ((bad++))
        run_sash "$converted"
        [[ $rc = "$expected_rc" && $out = "$expected" && -z $err &&
           ( $expected_rc != 0 || -z $rerr ) &&
           $rerr == *"$expected_error"* ]] || ((bad++))
    done
    [[ $bad = 0 ]]
}

discard_roundtrip 'x=""
: "${x:?x must be set}"
echo after' '' 1 ': x must be set'; chk convdiscard.1

discard_roundtrip 'declare -i n=0
f() {
  (( n+=1 ))
  echo ignored
}
: "$(f)" $((n+2)) "literal" "$(f)"
echo "$n"' 2; chk convdiscard.2

discard_roundtrip 'a=()
: "${a[@]}"
a=("one two" three)
: "${a[@]}" "${a[*]}"
echo kept' kept; chk convdiscard.3

discard_roundtrip 'consume() {
  : "$@"
  echo kept
}
consume
consume one two' $'kept\nkept'; chk convdiscard.4

discard_roundtrip 'trap : INT
:
: >empty
echo ok' ok 0 '' no && [[ -f empty ]]; chk convdiscard.5

bad=0
for source in \
    'if : literal; then echo yes; fi' \
    ': literal && echo yes' \
    ': literal >empty' \
    ': literal &' \
    'x=value : literal' \
    ': literal | /bin/cat' \
    'x=$(: literal)'; do
    run_convert "$source"
    code=$(printf '%s\n' "$out" | grep -v '^[[:space:]]*#')
    [[ $rc = 0 && -z $err && $out == *"MANUAL: ':' operands are value disposal"* &&
       $code = "$source" ]] || ((bad++))
    run_convert_annotate "$source"
    code=$(printf '%s\n' "$out" | grep -v '^[[:space:]]*#')
    [[ $rc = 0 && -z $err && $out == *"MANUAL: ':' operands are value disposal"* &&
       $code = "$source" ]] || ((bad++))
done
[[ $bad = 0 ]]; chk convdiscard.6

# List-only intrinsics still need an explicit target rather than an array
# initializer; their existing manual boundary must not disappear in a sink.
bad=0
for source in ': "$@"' $'declare -A a=([one]=two)\n: "${!a[@]}"'; do
    run_convert "$source"
    [[ $rc = 0 && -z $err && $out == *'# MANUAL:'* ]] || ((bad++))
    run_convert_annotate "$source"
    [[ $rc = 0 && -z $err && $out == *'# MANUAL:'* ]] || ((bad++))
done
[[ $bad = 0 ]]; chk convdiscard.7

discard_roundtrip 'declare -i n=7
text=abc
declare -ia nums=(4 5)
: $n ${n} ${#text} $$ ${nums[0]} ${#nums[@]}
: ${nums[@]} ${nums[*]} "${nums[@]}" "${nums[*]}"
echo kept' kept; chk convdiscard.8

# DD30/DD76: whole integers need stringification at string-collection
# literals, but not at integer collections or inside an already-string word.
discard_roundtrip 'declare -i n=7
text=word
a=($n $((n+1)) "$n" pre$n)
echo "${a[0]} ${a[1]} ${a[2]} ${a[3]}"
a=(${n} ${#text})
a+=($((n+2)))
echo "${a[0]} ${a[1]} ${a[2]}"
declare -ia nums=($n $((n+1)))
echo "${nums[0]} ${nums[1]}"' $'7 8 7 pre7\n7 4 9\n7 8' 0 '' no; chk convctype.1

discard_roundtrip 'declare -i n=7
text=word
declare -A m=([first]=$n [next]=$((n+1)) [quoted]="$n" [text]=pre$n)
echo "${m[first]} ${m[next]} ${m[quoted]} ${m[text]}"
m=([value]=${n} [size]=${#text})
echo "${m[value]} ${m[size]}"
declare -iA nums=([first]=$n [next]=$((n+1)))
echo "${nums[first]} ${nums[next]}"' $'7 8 7 pre7\n7 4\n7 8' 0 '' no; chk convctype.2

run_convert '#!/bin/bash
trap "echo cleanup" EXIT'
[[ $rc = 0 && $out == *'MANUAL: trap body'* &&
   $out == *'checked EXIT { ... }'* && $out == *'ERR { ... } with explicit failure handling'* &&
   $out != *'END {'* && -z $err ]]; chk 57.193

run_convert 'read-file() { echo dash; }
read_file() { echo underscore; }
read-file
read_file'
converted=$out
[[ $rc = 0 && -z $err && $converted == *'# MANUAL: function name `read-file`'* &&
   $converted == *'[A-Za-z_][A-Za-z0-9_]*'* &&
   $converted == *'read-file() { echo dash; }'*'read_file() { echo underscore; }'* &&
   $converted == *$'\nread-file\nread_file'* ]]
convert_ok=$?
run_sash "$converted"
[[ $convert_ok = 0 && $rc != 0 && $err == *'invalid name `read-file`'* ]]; chk convname.1

bad=0
for source in 'function a.b { echo dot; }; a.b' \
              '/bin/true() { echo path; }; /bin/true' \
              'é() { echo unicode; }; é'; do
    run_convert_annotate "$source"
    [[ $rc = 0 && -z $err && $out == *'# MANUAL: function name `'* &&
       $out == *'rename the definition and every call consistently'* &&
       $out == *"$source"* ]] || ((bad++))
done
[[ $bad = 0 ]]; chk convname.2

run_convert '__helper2() { echo fine; }
# read-file() { echo comment; }
echo "read-file() { echo literal; }"
__helper2'
[[ $rc = 0 && -z $err && $out != *'# MANUAL: function name'* &&
   $out == *'__helper2() { echo fine; }'* &&
   $out == *'echo "read-file() { echo literal; }"'* ]]; chk convname.3

bad=0
for source in 'for x; do echo "[$x]"; done' \
    $'for x\ndo echo "[$x]"; done' 'for x do echo "[$x]"; done'; do
    for annotation in '' --annotate; do
        if [[ -n $annotation ]]; then run_convert_annotate "$source"; else run_convert "$source"; fi
        [[ $rc = 0 && $out == *'in $(argv 1)'* \
            && $out == *'tighten the attest predicate on `x`'* \
            && $out != *'could not parse'* && -z $err ]] || bad=1
        converted=$out
        for mode in native c; do
            SASH_MODE=$mode run_sash "$converted" a 'b c'
            [[ $rc = 0 && $out = $'[a]\n[b c]' && -z $err && -z $rerr ]] || bad=1
            SASH_MODE=$mode run_sash "$converted"
            [[ $rc = 0 && -z $out && -z $err && -z $rerr ]] || bad=1
        done
    done
done
[[ $bad = 0 ]]; chk convfor.1

bad=0
for header in 'for x;' $'for x\n' 'for x'; do
    run_convert "f() { $header do echo \"[\$x]\"; done; }
f a 'b c' ''
f"
    converted=$out
    [[ $rc = 0 && $out == *'in @args'* && $out != *'$(argv 1)'* \
        && $out != *'attest x'* && $out != *'could not parse'* && -z $err ]] || bad=1
    for mode in native c; do
        SASH_MODE=$mode run_sash "$converted"
        [[ $rc = 0 && $out = $'[a]\n[b c]\n[]' && -z $err && -z $rerr ]] || bad=1
    done
done
[[ $bad = 0 ]]; chk convfor.2

bad=0
for source in 'for x in; do echo "[$x]"; done' \
    $'for x in\ndo echo "[$x]"; done'; do
    run_convert "$source"
    [[ $rc = 0 && $out == *'for x in'* && $out == *'echo "[$x]"'* \
        && $out != *'$(argv 1)'* && $out != *'@args'* && -z $err ]] || bad=1
done
[[ $bad = 0 ]]; chk convfor.3

run_convert 'echo "for x do" '\''for y do'\''
# for z do
for x in a; do echo "$x"; done'
converted=$out
run_sash "$converted"
[[ $rc = 0 && $out = $'for x do for y do\na' && -z $err && -z $rerr ]]; chk convfor.4

run_convert_annotate 'f() { for x do for y do echo "$x:$y"; done; done; }
f a b'
converted=$out
bad=0
[[ $rc = 0 && $converted == *'for x in @args'*'for y in @args'* \
    && $converted != *'could not parse'* && -z $err ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && $out = $'a:a\na:b\nb:a\nb:b' && -z $err && -z $rerr ]] || bad=1
done
[[ $bad = 0 ]]; chk convfor.5

bad=0
for source in 'echo $- "${-}" "x$-y"' \
    'f() { echo ${-}; }; f' \
    $'echo "prefix\n$- ${-}\nsuffix"' \
    'if [[ $- == *i* ]]; then echo interactive; fi'; do
    for annotation in '' --annotate; do
        if [[ -n $annotation ]]; then run_convert_annotate "$source"; else run_convert "$source"; fi
        code=$(printf '%s\n' "$out" | grep -v '^[[:space:]]*#')
        [[ $rc = 0 && -z $err && $out == '# MANUAL: Bash option-flags expansion'* &&
           $code = "$source" ]] || bad=1
    done
done
[[ $bad = 0 ]]; chk convflags.1

source=$'echo \'$-\' \'${-}\' $\'$-\' "\\$-" "\\${-}"\n# $- and ${-} are literal here'
run_convert_annotate "$source"
[[ $rc = 0 && -z $err && $out != *'# MANUAL: Bash option-flags expansion'* &&
   $out = "$source" ]]; chk convflags.2

bad=0
for annotation in '' --annotate; do
    source=$'a=(one two)\n/bin/echo "${a[@]}"'
    if [[ -n $annotation ]]; then run_convert_annotate "$source"; else run_convert "$source"; fi
    [[ $rc = 0 && -z $err && $out == *'@{a:~}'*'zero arguments'* &&
       $out == *'@{a:-}'*'one empty argument'* && $out == *'@{a:?WORD}'*'abort'* &&
       $out == *'/bin/echo "${a[@]}"'* && $out == *'SB5032'* ]] || bad=1
done
[[ $bad = 0 ]]; chk convsplat.1

run_convert 'a=(one two)
echo "$@" "${a[*]}" '\''${a[@]}'\''
for x in "${a[@]}"; do echo "$x"; done'
[[ $rc = 0 && -z $err && $out == *'$(join a)'* &&
   $out == *'for x in @a;'* && $out == *"'"\$\{a\[@\]\}"'"* &&
   $out != *'`${a[@]}` as a command argument'* ]]; chk convsplat.2

capture_hint='# CHECK: conditional test does not handle failures in capture operands'
bad=0
for source in \
    'if [[ -n "$(/bin/grep needle file)" ]]; then echo yes; fi' \
    'if /bin/echo before; [[ -n "$(/bin/grep needle file)" ]]; then echo yes; fi' \
    'if /bin/true; then echo yes; elif [[ -n "$(/bin/grep needle file)" ]]; then echo other; fi' \
    'while [[ -n "$(/bin/grep needle file)" ]]; do break; done' \
    'until [[ -n "$(/bin/grep needle file)" ]]; do break; done' \
    '[[ -n "$(/bin/grep needle file)" ]] && echo yes' \
    '[[ -n "$(/bin/grep needle file)" ]] || echo no'; do
    for annotation in '' --annotate; do
        if [[ -n $annotation ]]; then run_convert_annotate "$source"; else run_convert "$source"; fi
        code=$(printf '%s\n' "$out" | grep -v '^[[:space:]]*#')
        [[ $rc = 0 && -z $err && $out == *"$capture_hint"* &&
           $code = "$source" && $out != *'$(- '* ]] || bad=1
    done
done
[[ $bad = 0 ]]; chk convcapture.1

bad=0
for source in 'if [ -n "$(/bin/grep needle file)" ]; then echo yes; fi' \
    'if test -n "$(/bin/grep needle file)"; then echo yes; fi' \
    'if [[ -n "`/bin/grep needle file`" ]]; then echo yes; fi'; do
    run_convert "$source"
    [[ $rc = 0 && -z $err && $out == *"$capture_hint"* &&
       $out == *'$(/bin/grep needle file)'* && $out != *'$(- '* ]] || bad=1
    printf '%s\n' "$out" > conditional.bash
    bash -n conditional.bash || bad=1
done
for source in 'if (( $(/bin/echo 1) > 0 )); then :; fi' \
    'if [[ -n $(<file) ]]; then :; fi'; do
    run_convert "$source"
    [[ $rc = 0 && -z $err && $out == *"$capture_hint"* ]] || bad=1
done
[[ $bad = 0 ]]; chk convcapture.2

source='if ! [[ "pre$(/bin/echo "$(/bin/false)" || :)post" == value ]]; then echo no; fi'
run_convert_annotate "$source"
code=$(printf '%s\n' "$out" | grep -v '^[[:space:]]*#')
[[ $rc = 0 && -z $err && $out == *"$capture_hint"* && $code = "$source" ]]; chk convcapture.3

bad=0
for source in 'echo '\''$(/bin/false)'\''' \
    'if /bin/grep needle file; then echo yes; fi' \
    'if text=$(/bin/grep needle file); then echo yes; fi' \
    'if /bin/true; then [[ -n "$(/bin/grep needle file)" ]]; fi' \
    'if [[ -n $(/bin/false || :) ]]; then echo yes; fi' \
    'if [[ -n $(if /bin/false; then :; fi) ]]; then echo yes; fi' \
    'if [[ -n $(/bin/false | /bin/cat || :) ]]; then echo yes; fi'; do
    run_convert "$source"
    [[ $rc = 0 && -z $err && $out != *"$capture_hint"* ]] || bad=1
done
[[ $bad = 0 ]]; chk convcapture.4

bad=0
for source in 'echo "prefix
$(if [[ -n "$(/bin/grep needle file)" ]]; then echo yes; fi)
suffix"' 'echo "prefix
$(if [[ -n "$(false)" ]]; then echo yes; fi)
suffix"'; do
    run_convert "$source"
    code=$out
    while [[ $code == '# '* && $code == *$'\n'* ]]; do code=${code#*$'\n'}; done
    [[ $rc = 0 && -z $err && $out == "$capture_hint"* && $code = "$source" ]] || bad=1
done
[[ $bad = 0 ]]; chk convcapture.5

run_convert 'if [[ -n $(false) ]]; then echo yes; fi'
bad=0
[[ $rc = 0 && -z $err && $out == *"$capture_hint"* &&
   $out == *'ABORTS the program (DD#55)'* ]] || bad=1
run_convert 'if [[ -n $(false || :) ]]; then echo yes; fi'
[[ $rc = 0 && -z $err && $out != *"$capture_hint"* &&
   $out == *'forks and execs'* && $out != *'ABORTS'* ]] || bad=1
run_convert 'if text=$(false); then echo yes; fi'
[[ $rc = 0 && -z $err && $out != *"$capture_hint"* &&
   $out == *'forks and execs'* && $out != *'ABORTS'* ]] || bad=1
run_convert 'if text=$(false; echo data); then echo yes; fi'
[[ $rc = 0 && -z $err && $out != *"$capture_hint"* &&
   $out == *'ABORTS the program (DD#55)'* ]] || bad=1
[[ $bad = 0 ]]; chk convcapture.6

bad=0
for annotation in '' --annotate; do
    source='echo "$10 $1x" $10 $1x'
    if [[ -n $annotation ]]; then run_convert_annotate "$source"; else run_convert "$source"; fi
    converted=$out
    [[ $rc = 0 && -z $err && $converted == *'${arg1}0 ${arg1}x'* &&
       $converted != *'arg10='* ]] || bad=1
    for mode in native c; do
        SASH_MODE=$mode run_sash "$converted" a b c d e f g h i j
        [[ $rc = 0 && -z $err && -z $rerr && $out = 'a0 ax a0 ax' ]] || bad=1
    done
done
[[ $bad = 0 ]]; chk convpos.1

run_convert 'echo $01 "$01 $0"'
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *'${arg0}1'* &&
   $converted != *'arg01='* ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted" a
    [[ $rc = 0 && -z $err && -z $rerr &&
       $out = './test_bin1 ./test_bin1 ./test_bin' ]] || bad=1
done
[[ $bad = 0 ]]; chk convpos.2

run_convert 'f() { echo "$10 $1x"; }
f k
echo ${10} $10 ${01} $01'
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *'f() { echo "$10 $1x"; }'* &&
   $converted == *'arg10=$(- arg 10)'* && $converted == *'arg01=$(- arg 01)'* ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted" a b c d e f g h i j
    [[ $rc = 0 && -z $err && -z $rerr &&
       $out = $'k0 kx\nj a0 a ./test_bin1' ]] || bad=1
done
[[ $bad = 0 ]]; chk convpos.3

run_convert "$(cat <<'EOF'
printf '%s' $'\@' $'\\@' $'\\\@' '$\n'
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted != *MANUAL* ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = '\@\@\\@$\n' ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.194

run_convert 'printf "%s" "$\n|$\@|$\x2f|$\u00e9"'
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted != *MANUAL* ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = '$\n|$\@|$\x2f|$\u00e9' ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.195

run_convert 'printf "%s" "$\\|$\"|$\$|$\`"'
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted != *MANUAL* ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = '$\|$"|$$|$`' ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.196

run_convert "$(cat <<'EOF'
printf '%s|' $\n $\@ $\x2f $\\ $\'
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted != *MANUAL* ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = '$n|$@|$x2f|$\|$'"'"'|' ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.197

run_convert "$(cat <<'EOF'
x=value
printf '%s|' "$\n$x" "$\
" $\
 tail
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted != *MANUAL* ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = '$\nvalue|$|$|tail|' ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.198

# ── 57.199-57.208 DD#97 keywords per DD#86 scope ──
#
# bash makes an array global unless a function declares it `local`, and runs
# a capture in a subshell; a sash keyword makes it local to the scope it sits
# in, and a capture shares the bindings around it. So each name's keyword is
# decided over all its mentions. A name only captures write is each capture's
# own. A main program whose first write replaces the whole value introduces
# the global there, and functions write it bare. Otherwise the first mention
# carries the keyword, and a function or capture that replaces a name it does
# not otherwise see takes its own. A repeated declaration in one scope
# converts without its keyword (SB5049). Where no placement keeps what bash
# computes, the conversion fails loudly (57.205, 57.207, 57.219-57.222).
# Each spec that compiles round-trips the conversion in both backends.

# 57.199 an array value declares an array without -a: declare and local
run_convert "$(cat <<'EOF'
declare a=(x y)
f() {
  local b=(p q r)
  echo "${#b[@]}"
}
echo "${#a[@]}"
f
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *'array a=(x y)'* \
   && $converted == *'  array b=(p q r)'* ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = $'2\n3' ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.199

# 57.200 two functions that each own a name each take the keyword
run_convert "$(cat <<'EOF'
f() {
  a=(x y)
  echo "${#a[@]}"
}
g() {
  a=(z)
  echo "${#a[@]}"
}
f
g
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *'  array a=(x y)'* \
   && $converted == *'  array a=(z)'* ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = $'2\n1' ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.200

# 57.201 a global whose first write in the main program replaces the whole
# value takes its keyword there, though a function writes it earlier in the
# text
run_convert "$(cat <<'EOF'
f() {
  a=(x y)
}
a=(1 2 3)
f
echo "${#a[@]}"
echo "${a[1]}"
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *$'f() {\n  a=(x y)\n}'* \
   && $converted == *$'\narray a=(1 2 3)'* ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = $'2\ny' ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.201

# 57.202 a declaration repeating an introduction converts as an assignment
run_convert "$(cat <<'EOF'
a=(1)
declare a=(x y)
echo "${#a[@]}"
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *$'array a=(1)\na=(x y)'* ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = 2 ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.202

# 57.203 a repeated bare declaration converts to nothing
run_convert "$(cat <<'EOF'
declare -a a
a[0]=x
declare -a a
echo "${#a[@]}"
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted != *declare* \
   && $(grep -c 'array a' <<<"$converted") = 1 ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = 1 ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.203

# 57.204 an append cannot carry the keyword (SB4065), so it gets a line
run_convert "$(cat <<'EOF'
a+=(z)
a+=(w)
echo "${#a[@]}"
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *$'array a\na+=(z)\na+=(w)'* ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = 2 ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.204

# 57.205 an append that would introduce a name in a multi-line function keeps
# its keyword inline (SB4065): `array a` in the body would empty the array on
# every call, where bash's global accumulates
run_convert "$(cat <<'EOF'
f() {
  a+=(x y)
  echo "${#a[@]}"
}
f
f
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *$'f() {\n  array a+=(x y)\n'* ]] || bad=1
run_sash "$converted"
[[ $rc != 0 && $err == *'[SB4065]'* ]] || bad=1
[[ $bad = 0 ]]; chk 57.205

# 57.206 a one-line function's keyword line lands in the main program, so the
# name is a global there and the other function writes it bare
run_convert "$(cat <<'EOF'
f() { a[0]=x; echo "${a[0]}"; }
g() {
  a[0]=y
  echo "${a[0]}"
}
f
g
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *$'array a\nf() {'* \
   && $(grep -c 'array a' <<<"$converted") = 1 ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = $'x\ny' ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.206

# 57.207 a capture keeps its own name's keyword, and keeps it for a name the
# main program writes too: written bare, the capture's write would persist,
# where bash's subshell discarded it (DD#86). sash refuses each converted
# statement-list capture (DD#139's SB5113, which replaced SB5049's refusal)
# until convert-capture-hoisting hoists the body into a function
run_convert "$(cat <<'EOF'
x=$(b=(p q); echo "${b[1]}")
y=$(a=(s t); echo "${a[0]}")
a=(r)
echo "$x $y ${a[0]}"
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *'x=$(array b=(p q);'* \
   && $converted == *'y=$(array a=(s t);'* && $converted == *$'\na=(r)\n'* ]] || bad=1
run_sash "$converted"
[[ $rc != 0 && -z $out \
   && $err == *':1:3: error [SB5113] a capture holds one producer, not a statement list'* \
   && $err == *':3:3: error [SB5113] a capture holds one producer, not a statement list'* \
   && $err != *SB5049* ]] || bad=1
[[ $bad = 0 ]]; chk 57.207

# 57.208 one-line functions each take the keyword inline
run_convert "$(cat <<'EOF'
f() { a=(x y); echo "${a[1]}"; }
g() { a=(z); echo "${a[0]}"; }
f
g
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *'f() { array a=(x y);'* \
   && $converted == *'g() { array a=(z);'* ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = $'y\nz' ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.208

# --- where an accumulating or filled array's keyword lands ---

# `a+=(…)`, `a[i]=v` and a fill all need `array a` before the first write,
# and the declaration resets the array each time it runs. An accumulating
# write keeps its batches across loop passes and continuation lines, so its
# keyword goes once, before the outermost statement around the write.
# Converted mapfile appends (DD#131), so a fill keeps its keyword right
# before it to reset on every pass, as bash's mapfile does.

# 57.209 an accumulating write inside a top-level loop declares once,
# before the loop, so every pass keeps its element
run_convert "$(cat <<'EOF'
for i in 1 2; do
  a+=($i)
done
for i in 1 2; do
  if [ "$i" != 0 ]; then
    b+=(x)
  fi
done
for ((j = 0; j < 2; j++)); do
  c[$j]=v
done
echo "a=${#a[@]} b=${#b[@]} c=${#c[@]}"
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *$'array a\nfor i in 1 2; do\n  a+=('* \
   && $converted == *$'array b\nfor i in 1 2; do\n  if '* \
   && $converted == *$'array c\nfor ((j = 0;'* \
   && $(grep -c '^ *array [abc]$' <<<"$converted") = 3 ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = 'a=2 b=2 c=2' ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.209

# 57.210 in a multi-line function the keyword stays in the body, indented,
# before the loop
run_convert "$(cat <<'EOF'
f() {
  for ((i = 0; i < 2; i++)); do
    a[$i]=v
  done
  echo "${#a[@]}"
}
f
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *$'f() {\n  array a\n  for ((i = 0;'* \
   && $(grep -c 'array a' <<<"$converted") = 1 ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = 2 ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.210

# 57.211 a write on a continuation line of an `&&` list keeps the list whole:
# the keyword goes before the list, so the write still waits for `false`
run_convert "$(cat <<'EOF'
false &&
  a+=(x)
false &&
  b[0]=x
echo "a=${#a[@]} b=${#b[@]}"
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *$'false &&\n  a+=(x)'* \
   && $converted == *$'false &&\n  b[0]=x'* \
   && $(grep -c '^array [ab]$' <<<"$converted") = 2 ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = 'a=0 b=0' ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.211

# 57.212 captures on one line each declare their own array, as each bash
# subshell starts from its own empty copy. sash refuses both statement-list
# captures (DD#139) until convert-capture-hoisting hoists them
run_convert "$(cat <<'EOF'
x=$(a+=(q); echo "${a[0]}"); y=$(a+=(r); echo "${a[0]}")
echo "$x $y"
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *'x=$(array a; a+=(q);'* \
   && $converted == *'y=$(array a; a+=(r);'* \
   && $(grep -c '^array a' <<<"$converted") = 0 ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc != 0 && -z $out && $err == *':1:3: error [SB5113] a capture holds one producer, not a statement list'* \
       && $err == *':1:41: error [SB5113] a capture holds one producer, not a statement list'* ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.212

# 57.213 a fill in a one-line loop body resets on every pass, from a file or
# from a here-string
printf 'l1\nl2\n' > f.txt
run_convert "$(cat <<'EOF'
for i in 1 2; do mapfile -t a < f.txt; echo "${#a[@]} $i"; done
for i in 1 2; do mapfile -t b <<< "x"; echo "${#b[@]} $i"; done
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *'do array a; /usr/bin/tr "\n" "\0" < f.txt | read a;'* \
   && $converted == *'do array b; echo "x" | /usr/bin/tr "\n" "\0" | read b;'* ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = $'2 1\n2 2\n1 1\n1 2' ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.213

# 57.214 a fill in an `if` or `elif` condition, or in an `&&` list, takes its
# keyword before the whole statement: a declaration cannot be a condition
# (SB4025) and must not split the list
run_convert "$(cat <<'EOF'
for i in 1 2; do if mapfile -t c < f.txt; then echo "${#c[@]} $i"; fi; done
for i in 1 2; do true && mapfile -t d <<< "x"; echo "${#d[@]} $i"; done
for i in 1 2; do if false; then :; elif mapfile -t e < f.txt; then echo "${#e[@]} $i"; fi; done
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *'do array c; if /usr/bin/tr'* \
   && $converted == *'do array d; true && echo "x" |'* \
   && $converted == *'do array e; if false; then :; elif /usr/bin/tr'* ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = $'2 1\n2 2\n1 1\n1 2\n2 1\n2 2' ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.214

# 57.215 a fill in an `if` or `elif` body keeps its keyword in the body, so a
# pass that skips the body keeps what the last fill read
run_convert "$(cat <<'EOF'
for i in 1 2; do if [ "$i" = 1 ]; then mapfile -t a < f.txt; fi; echo "${#a[@]} $i"; done
for i in 1 2; do if false; then :; elif [ "$i" = 1 ]; then mapfile -t b < f.txt; fi; echo "${#b[@]} $i"; done
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *'then array a; /usr/bin/tr'* \
   && $converted == *'then array b; /usr/bin/tr'* ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = $'2 1\n2 2\n2 1\n2 2' ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.215

# 57.216 a fill in a `while` or `until` condition takes its keyword before the
# loop, so the only diagnostic is the real one -- `read` cannot drive a loop
# (SB5069) -- not SB4025 for a declaration the converter put in the condition
run_convert "$(cat <<'EOF'
for i in 1 2; do while mapfile -t a < f.txt; do echo "${#a[@]} $i"; break; done; done
for i in 1 2; do until mapfile -t b <<< "x"; do :; done; echo "${#b[@]} $i"; done
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *'do array a; while /usr/bin/tr'* \
   && $converted == *'do array b; until echo "x" |'* ]] || bad=1
run_sash "$converted"
[[ $rc != 0 && $(grep -cF '[SB5069]' <<<"$err") = 2 && $err != *'[SB4025]'* ]] || bad=1
[[ $bad = 0 ]]; chk 57.216

# 57.217 a negated fill takes its keyword before the negation -- here before
# the whole `if` -- so the only diagnostic is the real one, `!` over a
# multi-stage pipeline (SB4040), not SB4025 for `! array e`
run_convert "$(cat <<'EOF'
for i in 1 2; do if ! mapfile -t e <<< "x"; then echo no; fi; echo "${#e[@]} $i"; done
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *'do array e; if ! echo "x" |'* ]] || bad=1
run_sash "$converted"
[[ $rc != 0 && $err == *'[SB4040]'* && $err != *'[SB4025]'* ]] || bad=1
[[ $bad = 0 ]]; chk 57.217

# --- an append that introduces a name ---
#
# `array a` cannot carry `+=` (SB4065), so an append that introduces a name
# takes its keyword on a statement of its own, which resets the array every
# time it runs. That keeps what bash computes only for a main-program global
# with no fill or capture write beside it: a converted fill appends where
# mapfile replaced (DD#131), and a capture's write persists where bash's
# subshell discarded it (DD#86). Anywhere else the append keeps its keyword
# inline, so the conversion fails (SB4065) rather than computing something
# else. A fill or capture write likewise stops a main program's replacement
# from introducing the global, since functions would then write it bare.

# 57.218 a one-line function's append declares the global in front of the
# definition, so it accumulates across calls as bash's does
run_convert "$(cat <<'EOF'
f() { a+=(x y); echo "${#a[@]}"; }
f
f
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *$'array a\nf() { a+=(x y);'* \
   && $(grep -c 'array a' <<<"$converted") = 1 ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = $'2\n4' ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.218

# 57.219 the same append beside a fill keeps its keyword inline (SB4065): the
# fill would append to what the function wrote
run_convert "$(cat <<'EOF'
f() { a+=(x); }
f
mapfile -t a < f.txt
echo "${#a[@]}"
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *'f() { array a+=(x); }'* ]] || bad=1
run_sash "$converted"
[[ $rc != 0 && $err == *'[SB4065]'* ]] || bad=1
[[ $bad = 0 ]]; chk 57.219

# 57.220 so does a main-program append beside a capture write, which would
# persist
run_convert "$(cat <<'EOF'
a+=(r)
x=$(a+=(q); echo "${#a[@]}")
n=${#a[@]}
echo "$x $n"
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *$'array a+=(r)\n'* ]] || bad=1
run_sash "$converted"
[[ $rc != 0 && $err == *'[SB4065]'* ]] || bad=1
[[ $bad = 0 ]]; chk 57.220

# 57.221 a main program's replacement beside a fill leaves the keyword to the
# first mention, here a function's append, which keeps it inline (SB4065)
run_convert "$(cat <<'EOF'
f() {
  a+=(x)
}
a=(r)
f
mapfile -t a < f.txt
echo "${#a[@]}"
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *$'f() {\n  array a+=(x)\n}\na=(r)\n'* ]] || bad=1
run_sash "$converted"
[[ $rc != 0 && $err == *'[SB4065]'* ]] || bad=1
[[ $bad = 0 ]]; chk 57.221

# 57.222 and so does one beside a capture write
run_convert "$(cat <<'EOF'
f() {
  a+=(x)
}
a=(r)
x=$(a+=(q); echo "${#a[@]}")
n=${#a[@]}
echo "$x $n"
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *$'f() {\n  array a+=(x)\n}\na=(r)\n'* ]] || bad=1
run_sash "$converted"
[[ $rc != 0 && $err == *'[SB4065]'* ]] || bad=1
[[ $bad = 0 ]]; chk 57.222

# 57.223 a function that replaces a global writes it bare, whether the main
# program writes the global or a one-line function's keyword made it one
run_convert "$(cat <<'EOF'
a+=(z)
f() { b+=(x); }
g() {
  a=(w)
  b=(y)
}
f
g
f
echo "a=${#a[@]} b=${#b[@]}"
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *$'array a\na+=(z)\narray b\nf() { b+=(x); }'* \
   && $converted == *$'g() {\n  a=(w)\n  b=(y)\n}'* \
   && $(grep -c 'array [ab]' <<<"$converted") = 2 ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = 'a=1 b=2' ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.223

# 57.224 a capture that replaces a name its function binds writes it bare: its
# own keyword would shadow the function's (SB5049). sash refuses the
# statement-list capture (DD#139) until convert-capture-hoisting hoists it
run_convert "$(cat <<'EOF'
f() {
  a=(x)
  y=$(a=(z); echo "${a[0]}")
  echo "$y"
}
f
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *$'  array a=(x)\n  y=$(a=(z);'* \
   && $(grep -c 'array a' <<<"$converted") = 1 ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc != 0 && -z $out \
       && $err == *':3:5: error [SB5113] a capture holds one producer, not a statement list'* ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.224

# 57.225 and so does a capture inside a capture that binds it. sash refuses
# both statement-list captures (DD#139) until convert-capture-hoisting hoists
# them
run_convert "$(cat <<'EOF'
x=$(a=(p); y=$(a=(q); echo "${a[0]}"); echo "$y")
echo "$x"
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *'x=$(array a=(p); y=$(a=(q);'* \
   && $(grep -c 'array a' <<<"$converted") = 1 ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc != 0 && -z $out && $err == *':1:3: error [SB5113] a capture holds one producer, not a statement list'* \
       && $err == *':1:20: error [SB5113] a capture holds one producer, not a statement list'* ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.225


# ── Blanks the grammar folds into an expansion ───────────────
# Stock tree-sitter-bash starts an expansion inside a double-quoted string on
# the blank before it, when that blank follows the opening quote or another
# expansion. Replacing that span deleted the blank, and testing its text
# missed the construct, which then passed through unconverted (journal 699).

# 57.226 a backtick substitution after a folded blank still becomes `$( )`,
# and the blank survives
run_convert "$(cat <<'EOF'
echo " `echo y`"
s=a; echo "$s `echo y`"
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *'echo " $(echo y)"'* \
   && $converted == *'echo "$s $(echo y)"'* ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = $' y\na y' ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.226

# 57.227 so do braced and special expansions, which were left unconverted
# for the compiler to reject
run_convert "$(cat <<'EOF'
f() { echo "$1 ${#}"; }
f a
s=ab; echo "$s ${#s}"
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *'echo "$1 $#"'* \
   && $converted == *'echo "$s $(strlen $s)"'* ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = $'a 1\nab 2' ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.227

# 57.228 a bash `$\` escape after a folded blank keeps the blank
run_convert "$(cat <<'EOF'
echo " $\a"
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *'echo " $'*'\x24\x5c\x61'* ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = ' $\a' ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.228

# 57.229 bash's deprecated `$[ … ]` is `$(( … ))` under an older spelling, and
# sash printed it as literal text. Only the delimiters change, so what is
# inside is still converted; a folded blank survives
run_convert "$(cat <<'EOF'
echo $[1+2]
echo " $[1+2]"
i=1; echo "$[i+1] $[i+2]"
echo "$[i+1]x"
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *'echo $((1+2))'* \
   && $converted == *'echo " $((1+2))"'* && $converted != *'$['* ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = $'3\n 3\n2 3\n2x' ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.229

# ── A retired bracket splat in a list ────────────────────────
# Bash makes one word per element of `"${a[@]}"`, and of an unquoted
# `${a[@]}` or `${a[*]}`, in every list — a for-in header, an array literal,
# a command's arguments. Only a quoted `"${a[*]}"` is one joined word.

# 57.230 an array-literal element becomes the splat — it was joined into one
# element. A map entry's value is a single word, and keeps the join
run_convert "$(cat <<'EOF'
a=(p q); e=()
b=("${a[@]}"); c=(x "${a[@]}" y); d=("${e[@]}")
declare -A m=([k]="x ${a[@]}")
echo "${#b[@]} ${#c[@]} ${c[3]} ${#d[@]} ${m[k]}"
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *'array b=(@a); array c=(x @a y); array d=(@e)'* \
   && $converted == *'map m=([k]="x $(join a)")'* ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = '2 4 y 0 x p q' ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.230

# 57.231 a quoted `"${a[*]}"` is one joined word even spliced into a larger
# for-in word — it was emitted as a literal `@a`. Sash then rejects the
# one-iteration loop, as it would a hand-written one (SB5009)
run_convert "$(cat <<'EOF'
a=(p q); for v in "x ${a[*]}"; do echo "[$v]"; done
EOF
)"
bad=0
[[ $rc = 0 && -z $err && $out == *'for v in "x $(join a)";'* ]] || bad=1
SASH_MODE=native run_sash "$out"
[[ $bad = 0 && $rc != 0 && $err == *SB5009* ]]; chk 57.231

# 57.232 spliced into a larger word, a splat makes one word per element, the
# surrounding text joined to the first and last. Sash has no such form, so
# each stays behind a MANUAL rather than become a join, which changed how
# many words the list held — the folded blank of `" ${a[@]}"` included
run_convert "$(cat <<'EOF'
a=(p q)
printf '%s\n' "x ${a[@]}"
printf '%s\n' " ${a[@]}"
for v in "x ${a[@]}"; do echo "[$v]"; done
b=("x${a[@]}")
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err \
   && $(grep -c '^# MANUAL: .* inside a larger word' <<<"$converted") = 4 \
   && $(grep -v '^#' <<<"$converted" | grep -cF '${a[@]}') = 4 ]] || bad=1
SASH_MODE=native run_sash "$converted"
[[ $bad = 0 && $rc != 0 && $err == *SB4038* ]]; chk 57.232

# 57.233 an unquoted `${a[*]}` command argument is one word per element, as
# `"${a[@]}"` is, and needs the same explicit empty case (SB5032) — it was
# joined into one argument
run_convert "$(cat <<'EOF'
a=(p q); printf '%s\n' ${a[*]}
EOF
)"
[[ $rc = 0 && -z $err && $out == *'# MANUAL: `${a[*]}` as a command argument'*SB5032* \
   && $out != *"'%s\\n' \$(join a)"* ]]; chk 57.233

# 57.234 an unquoted splat in a for-in header or an array literal becomes the
# splat with a CHECK: bash goes on to split and glob each element
run_convert "$(cat <<'EOF'
a=(p q); for v in ${a[@]}; do echo "[$v]"; done
b=(${a[*]}); echo "${#b[@]}"
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err \
   && $(grep -c '^# CHECK: unquoted .* re-splits each element' <<<"$converted") = 2 \
   && $converted == *'for v in @a;'* && $converted == *'array b=(@a);'* ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc = 0 && -z $err && -z $rerr && $out = $'[p]\n[q]\n2' ]] || bad=1
done
[[ $bad = 0 ]]; chk 57.234

# 57.235 a splat beside other words in a for-in list: a sash splat must be the
# header's sole source (DD#69), so the conversion says so — `for v in x @a`
# compiled, and ran the splat as one joined word
run_convert "$(cat <<'EOF'
a=(p q)
for v in x "${a[@]}"; do echo "[$v]"; done
for v in "${a[@]}" "${a[@]}"; do echo "[$v]"; done
EOF
)"
converted=$out
bad=0
[[ $rc = 0 && -z $err \
   && $(grep -c '^# MANUAL: .* beside other words in a for-in list' <<<"$converted") = 2 \
   && $converted != *'in x @a'* && $converted != *'in @a @a'* ]] || bad=1
SASH_MODE=native run_sash "$converted"
[[ $bad = 0 && $rc != 0 && $err == *SB4038* ]]; chk 57.235

# Journal 713: compare actual converted execution in both backends and with
# annotations enabled, so comments cannot silently become data or eat code.
cv713_roundtrip() {
    local source=$1 expected=$2 annotation mode converted bad=0
    shift 2
    local bash_out bash_rc
    bash_out=$(bash -c "$source" bash "$@")
    bash_rc=$?
    [[ $bash_rc = 0 && $bash_out = "$expected" ]] || bad=1
    for annotation in no yes; do
        if [[ $annotation = yes ]]; then
            run_convert_annotate "$source"
        else
            run_convert "$source"
        fi
        converted=$out
        [[ $rc = 0 && -z $err ]] || bad=1
        for mode in native c; do
            SASH_MODE=$mode run_sash "$converted" "$@"
            [[ $rc = 0 && -z $err && -z $rerr && $out = "$expected" ]] || bad=1
        done
    done
    [[ $bad = 0 ]]
}

# DD139 refuses these bodies until convert-capture-hoisting lands. Keep
# the conversion assertions: an earlier refusal must not hide lost patches.
cv713_capture_refusal() {
    local source=$1 expected=$2 count=$3 annotation mode converted fragment bad=0
    shift 3
    local bash_out bash_rc
    bash_out=$(bash -c "$source")
    bash_rc=$?
    [[ $bash_rc = 0 && $bash_out = "$expected" ]] || bad=1
    for annotation in no yes; do
        if [[ $annotation = yes ]]; then
            run_convert_annotate "$source"
        else
            run_convert "$source"
        fi
        converted=$out
        [[ $rc = 0 && -z $err ]] || bad=1
        for fragment; do
            [[ $converted = *"$fragment"* ]] || bad=1
        done
        for mode in native c; do
            SASH_MODE=$mode run_sash "$converted"
            [[ $rc != 0 && -z $out &&
               $(grep -c 'error \[SB5113\] a capture holds one producer, not a statement list' <<<"$err") = "$count" ]] || bad=1
        done
    done
    [[ $bad = 0 ]]
}

cv713_roundtrip 'f() { printf "<%s>" "a
b" $@; echo; }; f p q' $'<a\nb><p><q>'; chk cv713.1

cv713_roundtrip 'x=1; echo "a
b" $x' $'a\nb 1'; chk cv713.2

cv713_roundtrip 'trap "" INT TERM
x=1
echo "a
b"
echo $x' $'a\nb\n1'; chk cv713.3

cv713_roundtrip 'echo "a
$HOME" | wc -l' 2; chk cv713.4

# cv713.5-9 and cv713.53 read a failure's status: since journal 751 only a
# failure has one, and only its handler may read it.
cv713_roundtrip 'if /bin/false; then echo wrong; else
echo "rc=$?"; fi' rc=1; chk cv713.5

cv713_roundtrip '/bin/false || x=$?; echo "first x=$x"
echo "again x=$x"' $'first x=1\nagain x=1'; chk cv713.6

cv713_roundtrip 'if /bin/false; then echo wrong
elif [ $? = 1 ]; then echo yes2; fi' yes2; chk cv713.7

cv713_roundtrip 'if /bin/false; then echo wrong; else
[[ $? == 1 ]] && echo ok; fi' ok; chk cv713.8

cv713_roundtrip 'if /bin/false; then echo wrong; else
x=$?; echo "after x=$x"; fi' 'after x=1'; chk cv713.9

cv713_capture_refusal 'x="p
q$(a[0]=1; echo ${a[0]})"
echo "$x"' $'p\nq1' 1 $'x="p\nq$(array a; a[0]=1; echo ${a[0]})"'
bad=$?
converted=$(printf '%s' 'x=$(id -u)' |
    timeout "${SPEC_COMPILE_TIMEOUT:-$SPEC_TIMEOUT}" sash-convert 2>err)
[[ $bad = 0 && $? = 0 && ! -s err &&
   $converted == 'x=$(id -u)'$'\nattest x '* ]]; chk cv713.10

# These bashisms remain rejected, but their guidance must precede the
# complete literal/heredoc rather than being embedded in its data.
bad=0
for source in 'x=y; y=1; echo "a
${!x}"' 'f() { printf "<%s>" "a
$@"; echo; }; f p q' 'cat <<EOF
ab
$(echo hi)
EOF'; do
    run_convert "$source"
    [[ $rc = 0 && -z $err && $out == '# MANUAL:'* ]] || bad=1
    converted=$out
    for mode in native c; do
        SASH_MODE=$mode run_sash "$converted"
        [[ $rc != 0 && $err == *SB40* || $rc != 0 && $err == *SB50* ]] || bad=1
    done
done
[[ $bad = 0 ]]; chk cv713.11

# A multi-line rewrite contracts the source; a later hint must not drift.
run_convert '[ \
  1 = 1 ] && echo y
x=1
echo $x "a
b"'
[[ $rc = 0 && -z $err && $out == *$'# CHECK:'* &&
   $out != *$'"a\n# CHECK:'* ]]; chk cv713.12

cv713_roundtrip 'declare -a a=(
one two
)
x=1
echo "a
b" $x
echo "${#a[@]}"' $'a\nb 1\n2'; chk cv713.13

cv713_roundtrip 'printf "<%s>" "a
b" "$HOME" | wc -c' "$(printf '<%s>' $'a\nb' "$HOME" | wc -c)"; chk cv713.14

cv713_capture_refusal 'declare x=$(
  n=1
  echo $n
)
echo "$x"' 1 1 $'x=$(\n  n=1' $'\n  echo $n\n)'; chk cv713.15

cv713_roundtrip 'printf "%s\n" "$HOME" |
grep "$HOME"' "$HOME"; chk cv713.16

cv713_roundtrip 'x="  a"
[[ "$x" == "  a" ]] && echo lead2' lead2; chk cv713.17

cv713_roundtrip 'x="a && b"
[ "$x" = "a && b" ] && echo same' same; chk cv713.18

cv713_roundtrip '[ "a b" ] && echo nonempty' nonempty
bad=$?
run_convert '[ "a b" ] && echo nonempty'
[[ $bad = 0 && $rc = 0 && -z $err &&
   $out == *'# CHECK: folded literal test `[ "a b" ]` -> `:`'* &&
   $out == *'original may be an unintended error'* &&
   $out == *$'\n: && echo nonempty' ]]; chk cv713.19

cv713_roundtrip $'x="a\tb"\n[ "$x" = "a\tb" ] && echo tab\nx="a\nb"\n[[ $x == "a\nb" ]] && echo nl' \
    $'tab\nnl'; chk cv713.20

cv713_roundtrip 'x="a  b"
[[ $x == "a  b" ]] && echo double
if [ "$x" = "a  b" ]; then echo single; fi
x=" a"
[ "$x" = " a" ] && echo blank
x="a = b"
[ "$x" = "a = b" ] && echo equal' $'double\nsingle\nblank\nequal'; chk cv713.21

cv713_roundtrip 'x="a || b"
[ "$x" = "a || b" ] && echo or
x="!"
[[ "$x" = "!" ]] && echo bang' $'or\nbang'; chk cv713.22

cv713_capture_refusal '[ "$(a[0]=1; echo ${a[0]})" = 1 ] && echo y' y 1 \
    '$(array a; a[0]=1; echo ${a[0]})'; chk cv713.23

cv713_capture_refusal 'if [ -z "$(a[0]=1; echo ${a[0]})" ]; then echo empty; else echo set; fi
while [ -z "$(b[0]=1; echo ${b[0]})" ]; do echo loop; done
echo out' $'set\nout' 2 '$(array a; a[0]=1; echo ${a[0]})' \
    '$(array b; b[0]=1; echo ${b[0]})'; chk cv713.24

cv713_capture_refusal '[[ "$(a[0]=1; echo ${a[0]})" = 1 ]] && echo y' y 1 \
    '$(array a; a[0]=1; echo ${a[0]})'; chk cv713.25

cv713_capture_refusal '[[ "$(a[0]=1; echo ${a[0]})" =~ [-1] ]] && echo y
x="[-1]"
[[ "$(b[0]=1; echo ${b[0]})" =~ [-1] && "$x" = "[-1]" ]] && echo preserved' \
    $'y\npreserved' 2 '$(array a; a[0]=1; echo ${a[0]})' \
    '$(array b; b[0]=1; echo ${b[0]})' '"$x" == "[-1]"'; chk cv713.26

run_convert '[ "$(a[0]=1; echo ${a[0]})" -eq 1 ] && echo y'
converted=$out
bad=0
[[ $rc = 0 && -z $err && $out == *'$(array a; '* &&
   $out == *'# MANUAL: numeric comparison'* ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc != 0 && -z $out &&
       $err == *'error [SB5113] a capture holds one producer, not a statement list'* ]] || bad=1
done
[[ $bad = 0 ]]; chk cv713.27

cv713_capture_refusal 'x=$(a[0]=1; echo ${a[0]})
echo "$x"
[[ "$(b[0]=1; echo ${b[0]})" == 1 ]] && echo double
test "$(c[0]=1; echo ${c[0]})" = 1 && echo command' $'1\ndouble\ncommand' 3 \
    '$(array a; a[0]=1; echo ${a[0]})' '$(array b; b[0]=1; echo ${b[0]})' \
    '$(array c; c[0]=1; echo ${c[0]})'; chk cv713.28

cv713_roundtrip '[ "" ] || echo empty
[ ! "a b" ] || echo negated
[[ -z "" ]] && echo zero
[[ ( "a b" && ! "" ) || "" ]] && echo grouped' $'empty\nnegated\nzero\ngrouped'; chk cv713.29

cv713_roundtrip '[[ "a
b" == "a
b" ]] && echo same
[[ one != one ]] || echo different' $'same\ndifferent'; chk cv713.30

cv713_roundtrip 'x=""
[ "$x" ] || echo empty
[[ -n "$(echo hi)" ]] && echo captured' $'empty\ncaptured'; chk cv713.31

cv713_roundtrip 'x="a && b"
[ "$(echo "$x")" = "$x" ] && echo nested
x="a  b"
[[ ${x:-"a || b"} == "a  b" ]] && echo braced' $'nested\nbraced'; chk cv713.32

cv713_roundtrip '[ "=" ] && echo equal
[[ "!" ]] && echo bang
[ "a\" b" ] && echo escaped' $'equal\nbang\nescaped'; chk cv713.33

# Exact untouched operand bytes survive even when no rewrite was needed.
source=$'x="a\t b"\n[[ "$x" == "a\t b" ]] && echo exact'
run_convert "$source"
[[ $rc = 0 && -z $err && $out = "$source" ]]; chk cv713.34

cv713_roundtrip 'for i in 1 2; do
  declare -a a
  a+=(x)
  echo "${#a[@]} $i"
done' $'1 1\n2 2'; chk cv713.35

cv713_roundtrip 'f() {
  for i in 1 2; do
    local -a a
    a+=(x)
    echo "${#a[@]} $i"
  done
}
f
f' $'1 1\n2 2\n1 1\n2 2'; chk cv713.36

cv713_roundtrip 'for i in 1 2; do
  for j in 1 2; do
    declare -a a
    a+=(x)
    echo "${#a[@]} $i$j"
  done
done' $'1 11\n2 12\n3 21\n4 22'; chk cv713.37

cv713_roundtrip 'for i in 1 2; do
  declare -a a=()
  a+=(x)
  declare -A m=()
  m[$i]=x
  echo "${#a[@]} ${#m[@]} $i"
done' $'1 1 1\n1 1 2'; chk cv713.38

cv713_roundtrip 'for i in 1 2; do
  a+=(x)
  echo "${#a[@]} $i"
done
for i in 1 2; do
  for j in 1 2; do
    b+=(x)
    echo "${#b[@]} $i$j"
  done
done' $'1 1\n2 2\n1 11\n2 12\n3 21\n4 22'; chk cv713.39

# dl8 must not become a fresh private array on every call.
run_convert 'f() {
  for i in 1 2; do
    for j in 1 2; do
      a+=(x)
      echo "${#a[@]} $i$j"
    done
  done
}
f
f'
converted=$out
bad=0
[[ $rc = 0 && -z $err && $converted == *'array a+=(x)'* ]] || bad=1
for mode in native c; do
    SASH_MODE=$mode run_sash "$converted"
    [[ $rc != 0 && $err == *SB4065* ]] || bad=1
done
[[ $bad = 0 ]]; chk cv713.40

cv713_roundtrip 'f() { for i in 1 2; do local -a a; a+=(x); echo "${#a[@]} $i"; done; }
f
f' $'1 1\n2 2\n1 1\n2 2'; chk cv713.41

cv713_roundtrip 'a=(before)
for i in 1 2; do
  declare -a a
  a+=(x)
  echo "${#a[@]} $i"
done' $'2 1\n3 2'; chk cv713.42

cv713_roundtrip 'for i in 1 2; do
  declare -A m
  declare -ia n
  m[$i]=x
  n+=(7)
  echo "${#m[@]} ${#n[@]} $i"
done' $'1 1 1\n2 2 2'; chk cv713.43

cv713_roundtrip 'declare -i i=0
while (( i < 2 )); do
  declare -a a
  a+=(x)
  echo "${#a[@]}"
  (( i+=1 ))
done' $'1\n2'; chk cv713.44

cv713_roundtrip 'x=value
printf "%s|" "$\
x" $\
x "$\
"' 'value|value|$|'; chk cv713.45

cv713_roundtrip 'x=value
printf "%s|" "$\
{x}" "$x"' 'value|value|'; chk cv713.46

cv713_roundtrip 'x=value
printf "%s|" $\
{x} "$x"' 'value|value|'; chk cv713.47

cv713_roundtrip 'x=value
printf "%s|" "pre$\
{x}post" pre$\
{x}post "$\
x-tail" $\
x-tail' 'prevaluepost|prevaluepost|value-tail|value-tail|'; chk cv713.48

cv713_roundtrip 'x=value
printf "%s|" "$\
\
x" $\
\
{x} "$\
\
"' 'value|value|$|'; chk cv713.49

cv713_roundtrip 'xy=joined
printf "%s|" "$\
x\
y" $\
x\
y' 'joined|joined|'; chk cv713.50

cv713_roundtrip 'printf "<%s>|" "before
$\
HOME" "$\
{HOME}"' "<before
$HOME>|<$HOME>|"; chk cv713.51

cv713_roundtrip 'printf "%s|" "$\
1" "$\
{1}"' 'arg|arg|' arg; chk cv713.52

cv713_roundtrip '/bin/false || printf "%s|" "$\
?"' '1|'; chk cv713.53

cv713_roundtrip 'x=value
printf "%s|" "$\
(echo "$x")"' 'value|'; chk cv713.54

cv713_roundtrip "$(cat <<'EOF'
printf "%s|" '$\
x' '$\
{x}'
EOF
)" $'$\\\nx|$\\\n{x}|'; chk cv713.55

cv713_roundtrip 'printf "%s|" "$\
:" "$\
." "$\
 " "$\
\
" $\
 tail' '$:|$.|$ |$|$|tail|'; chk cv713.56

cv713_roundtrip 'x=b
case $x in a) echo a;; b) echo b;; esac' b; chk cv713.57

cv713_roundtrip 'x=c
case "$x" in (a|b|c) echo alt;; *) echo other;; esac' alt; chk cv713.58

cv713_roundtrip 'x=z
case $x in a) echo a;; *) echo default;; esac' default; chk cv713.59

cv713_roundtrip 'x=z
case $x in a) echo a;; esac
echo after' after; chk cv713.60

cv713_roundtrip 'declare -i n=2
case $n in 1) echo one;; 2) echo two;; esac
case $(( n + 1 )) in 3) echo three;; esac' $'two\nthree'; chk cv713.61

cv713_roundtrip 'x=a
case $x in a)
  declare -a a=(one two)
  case "${a[0]}" in one) echo "${#a[@]} $HOME";; esac
;; esac' "2 $HOME"; chk cv713.62

cv713_roundtrip 'f() { case "$1" in "*") echo star;; "a b"|"x|y") echo quoted;; esac; }
f "*"
f "a b"
f "x|y"' $'star\nquoted\nquoted'; chk cv713.63

cv713_roundtrip 'x=""
case "$x" in "") ;; *) echo wrong;; esac
echo empty' empty; chk cv713.64

cv713_roundtrip 'x=z
case "$x" in *) echo only;; esac' only; chk cv713.65

cv713_roundtrip 'x=z
case "$x" in *) echo first;; z) echo unreachable;; esac' first; chk cv713.66

cv713_case_review() {
    local source=$1 needle=$2 annotation mode converted bad=0
    local original_case="case ${1#*case }"
    for annotation in no yes; do
        if [[ $annotation = yes ]]; then
            run_convert_annotate "$source"
        else
            run_convert "$source"
        fi
        converted=$out
        [[ $rc = 0 && -z $err && $converted == *"$original_case"* &&
           $converted == *'# sash-convert: review'* &&
           $converted == *"$needle"* && $converted != *'# MANUAL:'* ]] || bad=1
        for mode in native c; do
            SASH_MODE=$mode run_sash "$converted"
            [[ $rc != 0 && $err == *SB4029* ]] || bad=1
        done
    done
    [[ $bad = 0 ]]
}

cv713_case_review 'x=a.sh
case $x in *.sh) echo shell;; esac' '^.*\.sh$'; chk cv713.67

cv713_case_review 'x=b.log
case $x in a|b) echo exact;; *.log) echo log;; *) :;; esac' '^(a|b)$'; chk cv713.68

cv713_case_review 'x=a
case $x in a) echo a;& b) echo b;; esac' 'fall-through'; chk cv713.69

cv713_case_review 'x=a
case $x in a) echo a;;& b) echo b;; esac' 'fall-through'; chk cv713.70

cv713_case_review 'x=a
p="a*"
case $x in $p) echo expanded;; esac' 'expanded pattern'; chk cv713.71

run_convert 'case x in a) echo a'
[[ $rc = 0 && -z $err && $out == *'# MANUAL:'* ]]; chk cv713.72

cv713_roundtrip 'x=unused
case "$x" in esac
echo after' after; chk cv713.73

cv713_roundtrip "$(cat <<'EOF'
x="can't"
case "$x" in "can't") echo apostrophe;; esac
x='a
b'
case "$x" in 'a
b') echo newline;; esac
EOF
)" $'apostrophe\nnewline'; chk cv713.74

cv713_roundtrip "$(cat <<'EOF'
x='(a)'
case "$x" in "(a)") echo parens;; esac
x='a b'
case "$x" in $'a\x20b') echo cstring;; esac
EOF
)" $'parens\ncstring'; chk cv713.75

cv713_case_review 'x=a
if case $x in a) true;; esac; then echo yes; fi' 'statement/status context'; chk cv713.76

cv713_case_review 'x="a*x"
case $x in "a*"?) echo mixed;; [!a-c-]) echo class;; esac' '^a\*.$'; chk cv713.77

cv713_roundtrip 'x=AbC; echo "${x^^}:${x,,}"' ABC:abc; chk cv713.78
cv713_roundtrip 'x="a b"; echo "before ${x^^} after"' 'before A B after'; chk cv713.79
cv713_roundtrip 'x=prepreword; echo "${x#pre}:${x##pre}"' preword:preword; chk cv713.80
cv713_roundtrip 'x=wordpostpost; echo "${x%post}:${x%%post}"' wordpost:wordpost; chk cv713.81
cv713_roundtrip 'x="a.b[a]"; echo "${x#"a."}:${x%"[a]"}"' 'b[a]:a.b'; chk cv713.82
cv713_roundtrip 'x=ababa; echo "${x/a/X}:${x//a/X}"' Xbaba:XbXbX; chk cv713.83
cv713_roundtrip 'x=ababa; echo "${x/#a/X}:${x/%a/X}"' Xbaba:ababX; chk cv713.84
cv713_roundtrip 'x=ababa; echo "${x/a}:${x//a}"' baba:bb; chk cv713.85
cv713_roundtrip "x=aba; echo \"\${x/a/'\\z'}\"" '\zba'; chk cv713.86
cv713_roundtrip 'x=""; x=${x:=word}; echo "$x"; x=${x:=other}; echo "$x"' $'word\nword'; chk cv713.87
cv713_roundtrip 'x=abc; echo "${x:-fallback}:${x:?required}:${x:1:2}"' abc:abc:bc; chk cv713.88

cv713_modifier_review() {
    local source=$1 original=$2 code=$3 annotation mode converted bad=0
    for annotation in no yes; do
        if [[ $annotation = yes ]]; then
            run_convert_annotate "$source"
        else
            run_convert "$source"
        fi
        converted=$out
        [[ $rc = 0 && -z $err && $converted = *'# MANUAL: parameter modifier:'* \
           && $converted = *"$original"* ]] || bad=1
        for mode in native c; do
            SASH_MODE=$mode run_sash "$converted"
            [[ $rc != 0 && $err = *"$code"* ]] || bad=1
        done
    done
    [[ $bad = 0 ]]
}

cv713_modifier_review 'x=abc; echo "${x^}"' '${x^}' SB4034; chk cv713.89
cv713_modifier_review 'x=a/b; echo "${x##*/}"' '${x##*/}' SB4034; chk cv713.90
cv713_modifier_review 'x=abc; echo "${x/a*/z}"' '${x/a*/z}' SB4034; chk cv713.91
cv713_modifier_review 'x=abc; p=a; echo "${x/$p/z}"' '${x/$p/z}' SB4034; chk cv713.92
cv713_modifier_review 'x=abc; r=z; echo "${x/a/$r}"' '${x/a/$r}' SB4034; chk cv713.93
cv713_modifier_review 'x=""; echo "${x:=word}"' '${x:=word}' SB4034; chk cv713.94
cv713_modifier_review 'x=abc; echo "${x:+yes}"' '${x:+yes}' SB4034; chk cv713.95
cv713_modifier_review 'a=(abc); echo "${a[@]^^}"' '${a[@]^^}' SB4034; chk cv713.96
cv713_modifier_review 'a=(abc); echo "${a[0]^^}"' '${a[0]^^}' SB4034; chk cv713.97
cv713_modifier_review 'z=dflt; y=${x:-$z}; echo "$y"' '${x:-$z}' SB4070; chk cv713.98
cv713_modifier_review 'z=message; x=abc; echo "${x:?$z}"' '${x:?$z}' SB4070; chk cv713.99
cv713_modifier_review 'echo "${HOME^^}"' '${HOME^^}' SB4034; chk cv713.100
cv713_modifier_review 'x=abc; echo "${x^^[ab]}"' '${x^^[ab]}' SB4034; chk cv713.101
cv713_modifier_review 'declare -i x=0; x=${x:=4}; echo "$x"' '${x:=4}' SB4034; chk cv713.102
run_convert 'x=abc; echo "${x@U}"'
[[ $out = *'use toupper/tolower for case'* && $out != *'use ${var^^}'* ]]; chk cv713.103
cv713_roundtrip 'declare -i n=12; echo "${n^^}"' 12; chk cv713.104

# ── Positionals and cells in arithmetic take a disposition (journal 726) ──
# A positional is a string, and sash refuses a bare `$N` in arithmetic
# (SB4030), so the converter gives every read there the abort disposition
# DD#77 asks of a string: `${N:?argument N is not an integer}` in a function,
# and at top level the hoisted `${argN:?argN is not an integer}`. A string
# cell is read the same way; an int cell stays bare. Each case runs the
# converted program in both backends against bash's output.

# 57.236 a positional in a function's arithmetic
cv713_roundtrip 'f() { echo $(( $1 + 1 )); }; f 4' 5; chk 57.236

# 57.237 a top-level positional reads through the hoisted, attested argN
cv713_roundtrip 'echo $(( $1 * 2 ))' 42 21; chk 57.237

# 57.238 a non-integer positional aborts at run time and names the argument;
#        bash would read `abc` as an unset variable, 0
bad=0
for source in 'f() { echo $(( $1 + 1 )); }; f abc' 'echo $(( $1 + 1 ))'; do
    run_convert "$source"
    [[ $rc = 0 && -z $err ]] || bad=1
    converted=$out
    case $source in
        f*) message='argument 1 is not an integer' ;;
        *)  message='arg1 is not an integer' ;;
    esac
    for mode in native c; do
        SASH_MODE=$mode run_sash "$converted" abc
        [[ $rc != 0 && -z $out && $rerr == *"$message"* ]] || bad=1
    done
done
[[ $bad = 0 ]]; chk 57.238

# 57.239 a positional index on an array is arithmetic (DD#80), so it takes
#        the disposition there: `a[$(( ${1:?…} ))]=x`
cv713_roundtrip 'f() { a=(10 20 30); a[$1]=x; echo "${a[@]}"; }; f 1' '10 x 30'; chk 57.239

# 57.240 the same for a read, `${a[$(( ${1:?…} ))]}`
cv713_roundtrip 'f() { a=(10 20 30); echo "${a[$1]}"; }; f 2' 30; chk 57.240

# 57.241 a string array's cell in arithmetic: `${a[1]:?a is not an integer}`
cv713_roundtrip 'a=(3 4); echo $(( a[1] * 2 ))' 8; chk 57.241

# 57.242 an int array's cell is already an integer, and stays bare
cv713_roundtrip 'declare -ai b=(3 4); echo $(( b[1] * 2 ))' 8 &&
    run_convert 'declare -ai b=(3 4); echo $(( b[1] * 2 ))' &&
    [[ $out == *'echo $(( b[1] * 2 ))'* ]]; chk 57.242

# 57.243 a map key is the string bash used, never arithmetic: `foo-bar` is
#        not a subtraction of two reads
cv713_roundtrip 'declare -A m; m[foo-bar]=5; echo "${m[foo-bar]}"' 5; chk 57.243

# 57.244 a string map's cell in arithmetic takes the disposition
cv713_roundtrip 'declare -A m=([k]=5); echo $(( m[k] + 1 ))' 6; chk 57.244

# 57.245 an int map's cell stays bare, with its key quoted: `m["k"]`
cv713_roundtrip 'declare -Ai m=([k]=5); echo $(( m[k] + 1 ))' 6; chk 57.245

# 57.246 a numeric test on a string variable (30.5a-c)
cv713_roundtrip 'x=7; if [[ $x -gt 5 ]]; then echo yes; fi' yes; chk 57.246

# 57.247 a string variable under unary minus: `-${x:?…}`
cv713_roundtrip 'x=3; y=$(( -x )); echo $y' -3; chk 57.247

# 57.248 a nested cell (57.88) runs
cv713_roundtrip 'a=(1 2 3); echo ${a[a[0]]}' 2; chk 57.248

# 57.249 a nested cell indexed by a positional takes both dispositions
cv713_roundtrip 'f() { a=(1 2 3); echo ${a[a[$1]]}; }; f 1' 3; chk 57.249

# 57.250 a positional that already has a disposition is left as written
cv713_roundtrip 'f() { echo $(( ${1:?need n} + 1 )); }; f 4' 5 &&
    run_convert 'f() { echo $(( ${1:?need n} + 1 )); }; f 4' &&
    [[ $out == *'$(( ${1:?need n} + 1 ))'* && $out != *'is not an integer'* ]]; chk 57.250

# 57.251 a positional in an arithmetic command
cv713_roundtrip 'f() { (( $1 > 2 )) && echo big; }; f 4' big; chk 57.251

# 57.252 tree-sitter merges two nested-subscript expansions on one line into
#        one ERROR node. Its text is not one `${…}` — the first `[` does not
#        close at the last `]` — so it is reported and passed through rather
#        than rewritten as though it were.
run_convert 'declare -ai b=(1 2); declare -i i=0; a=(x y z); echo ${a[b[i]]} ${a[b[$i]]}'
[[ $rc = 0 && -z $err &&
   $out == *'# MANUAL: could not parse `${a[b[i]]} ${a[b[$i]]}` — passed through unconverted'* &&
   $out == *'echo ${a[b[i]]} ${a[b[$i]]}' ]]; chk 57.252

# 57.253 nor is a subscript followed by an operator whose word ends in `]`
cv713_roundtrip 'a=(x y); echo "${a[5]:-]}"' ']'; chk 57.253

# 57.254 a hex index stays one literal. The old key rewrite read the `x1` of
#        `0x1` as a variable and wrote `0${x1:?…}` (SB4020).
cv713_roundtrip 'a=(3 4); echo "${a[0x1]}"' 4; chk 57.254

# 57.255 `==` is a comparison, not an assignment. The side-effect extraction
#        (57.10) took its second `=` for one and hoisted a bare `(( x == 2 ))`,
#        which is SB5007.
cv713_roundtrip 'x=1; y=$(( x == 2 )); echo "$y"' 0; chk 57.255

# 57.256 nor is the `==` of a test inside a capture: m9 of
#        bug-convert-output-fails-to-compile became two statements, the
#        capture copied into the hoist. The capture is still SB4035, so only
#        the conversion is checked.
run_convert '/bin/true
x=$(( $( [[ $? == 0 ]] && echo 1 ) + 1 ))'
[[ $rc = 0 && -z $err && $out == *'x=$(( $( [['* &&
   $(grep -c 'echo 1' <<< "$out") = 1 ]]; chk 57.256

# 57.257 The converter keeps walking inside a span it could not parse, so a
#        construct in it that does parse is still converted. In one quoted
#        word the first expansion parses and the second does not, so the line
#        under the note is no longer the span it quotes, and the note says so
#        rather than claiming the span passed through unconverted (57.252 is
#        the case where it did).
run_convert 'declare -ai b=(1 2); declare -i i=0; a=(x y z); echo "${a[b[i]]} ${a[b[$i]]}"'
[[ $rc = 0 && -z $err &&
   $out == *'# MANUAL: could not parse `"${a[b[i]]} ${a[b[$i]]}"` — passed through; the parts inside it that did parse were converted'* &&
   $out == *'echo "${a[$(( b[i] ))]} ${a[b[$i]]}"' &&
   $out != *'unconverted'* ]]; chk 57.257

# 57.258 a nested cell indexed by a plain variable: the index is arithmetic,
#        where the inner cell and `i` each take a disposition. The base
#        rewrote the inner cell as an expansion, `${a[${b[i]}]}`, whose string
#        index `i` is SB4030.
cv713_roundtrip 'a=(3 4 5); b=(1 2); i=0; echo "${a[b[i]]}"' 4; chk 57.258

# 57.259 a positional operand of a numeric `[ … -gt … ]` takes the
#        disposition too: `(( ${1:?…} > 2 ))`. Rendered as the bare digit, it
#        became `(( 1 > 2 ))`, which reads no argument at all. Function-only:
#        at top level the positional is already the hoisted `$arg1`.
cv713_roundtrip 'f() { if [ $1 -gt 2 ]; then echo big; else echo small; fi; }; f 4; f 1' 'big
small'; chk 57.259

# 57.260 a positional map key in arithmetic is a string read of the hoisted
#        argument, `${m[${arg1}]:?…}`. A top-level `$1` left there is SB5024.
cv713_roundtrip 'declare -A m=([k]=5); echo $(( m[$1] + 1 ))' 6 k; chk 57.260

# 57.261 a nested cell keyed by a positional still requests the top-level
#        hoist: without `arg1=…`, the converted program compiles and then
#        aborts on the unset `arg1`.
cv713_roundtrip 'a=(1 2 3); echo ${a[a[$1]]}' 3 1; chk 57.261

# 57.262-263 DD#142 refuses a raw control anywhere in sash source, and the
#        converter copies the characters it is given rather than rewriting
#        them (DG, journal 740: option A of q-convert-unseen-source-chars). The
#        conversion succeeds with the byte intact, and sash refuses the result,
#        naming the character where the bash file holds it.
run_convert $'echo hi\r'
converted=$out bad=0
[[ $rc = 0 && -z $err && $converted = $'echo hi\r' ]] || bad=1
SASH_MODE=native run_sash "$converted"
[[ $bad = 0 && $rc != 0 && -z $out && $err = "-c:1:8: error [SB4081] the source holds U+000D, a control character (a carriage return) — a line ends in LF alone; save the file with LF line endings" ]]; chk 57.262
run_convert $'echo "a\eb"'
converted=$out bad=0
[[ $rc = 0 && -z $err && $converted = $'echo "a\eb"' ]] || bad=1
SASH_MODE=native run_sash "$converted"
[[ $bad = 0 && $rc != 0 && -z $out && $err = "-c:1:8: error [SB4081] the source holds U+001B, a control character — TAB and LF are the only ones a program's text may hold, because a reader cannot see the rest for what they are; remove it, or write \`\$'\\u001B'\` to put one in a string" ]]; chk 57.263


# cv751.1-11: DD#31 makes an arithmetic condition a truth value, so the
# converter adds the comparison bash leaves implicit (journal 751). Each row
# pins the converted text, then round-trips it through bash and both backends.
cv751_roundtrip() {
    local source=$1 expected=$2 fragment bad=0
    shift 2
    run_convert "$source"
    for fragment in "$@"; do
        [[ $out == *"$fragment"* ]] || bad=1
    done
    cv713_roundtrip "$source" "$expected" || bad=1
    [[ $bad = 0 ]]
}

# a constant condition becomes the in-process `:` (sash's own advice)
cv751_roundtrip 'if (( 1 )); then echo one; fi
if (( 0 )); then echo wrong; else echo zero; fi' $'one\nzero' \
    'if :; then echo one' 'if ! :; then echo wrong'; chk cv751.1

cv751_roundtrip 'declare -i n=2
if (( n )); then echo nonzero; fi
if (( !n )); then echo wrong; else echo notzero; fi' $'nonzero\nnotzero' \
    '(( n != 0 ))' '(( n == 0 ))'; chk cv751.2

# `&&` and `||` pass the rule to each side; a comparison is left alone
cv751_roundtrip 'declare -i a=1 b=2
if (( a && b > 1 )); then echo both; fi
if (( !a || b )); then echo either; fi' $'both\neither' \
    '(( a != 0 && b > 1 ))' '(( a == 0 || b != 0 ))'; chk cv751.3

# an operator binding looser than `!=` is parenthesized; a tighter one is not
cv751_roundtrip 'declare -i a=6 b=3
if (( a & b )); then echo bits; fi
if (( a - b )); then echo differ; fi
if (( a ? b : 0 )); then echo tern; fi' $'bits\ndiffer\ntern' \
    '(( (a & b) != 0 ))' '(( a - b != 0 ))' '(( (a ? b : 0) != 0 ))'; chk cv751.4

cv751_roundtrip 'declare -i x=4
if (( x << 1 )); then echo shift; fi
if (( x % 2 )); then echo wrong; else echo even; fi' $'shift\neven' \
    '(( x << 1 != 0 ))' '(( x % 2 != 0 ))'; chk cv751.5

cv751_roundtrip 'declare -i n=0
if (( (n) )); then echo wrong; else echo paren; fi
if (( (!n) )); then echo negparen; fi' $'paren\nnegparen' \
    '(( (n) != 0 ))' '(( (n == 0) ))'; chk cv751.6

cv751_roundtrip 'declare -i n=3
while (( n )); do n=$(( n - 1 )); done
echo "n=$n"
until (( !n )); do echo never; done' 'n=0' \
    'while (( n != 0 ))' 'until (( n == 0 ))'; chk cv751.7

cv751_roundtrip 'for (( i = 3; i; i-- )); do echo "i=$i"; done' $'i=3\ni=2\ni=1' \
    'for (( i = 3; i != 0; i-- ))'; chk cv751.8

# an `&&`/`||` operand's status is read too
cv751_roundtrip 'declare -i n=2
(( n )) && echo and
(( !n )) || echo or' $'and\nor' \
    '(( n != 0 )) && echo and' '(( n == 0 )) || echo or'; chk cv751.9

# only a comma list's last element is the truth value
cv751_roundtrip 'declare -i n=0
if (( n++, n )); then echo "comma $n"; fi' 'comma 1' \
    '(( n++, n != 0 ))'; chk cv751.10

# the comparison wraps an assignment whole; sash then refuses the mutation in
# a condition, but the text a reader takes away keeps bash's meaning
run_convert 'declare -i a=5 c=0
if (( c = a - 5 )); then echo wrong; else echo "assign $c"; fi'
converted=$out
SASH_MODE=native run_sash "$converted"
[[ $converted == *'(( (c = a - 5) != 0 ))'* && $rc != 0 \
   && $err == *'error [SB5007] mutation of c not allowed in condition'* ]]; chk cv751.11

# ── DD#53: a binding prefix becomes `/usr/bin/env` (journal 754) ──
# sash has no per-command environment: a binding before a command is a
# statement of its own (DD#71). The converter keeps bash's meaning by giving
# an external command its prefix through `/usr/bin/env`.
# 57.264 the coercion round-trips: several entries, an empty value, a pipeline
#        stage, a redirect before the entries, a herestring stage, and a
#        prefix inside a capture, which keeps the capture's own attest
cv751_roundtrip 'FOO=bar printenv FOO
X=1 Y=2 printenv Y
E= printenv E
printf "b\na\n" | LC_ALL=C sort | head -1
2>/dev/null FOO=2 printenv FOO
FOO=3 cat <<< "hello"
v=$(LC_ALL=C uname -s)
echo "v=$v"' $'bar\n2\n\na\n2\nhello\nv=Linux' \
    $'/usr/bin/env FOO=bar printenv FOO\n/usr/bin/env X=1 Y=2 printenv Y\n/usr/bin/env E= printenv E\n' \
    '| /usr/bin/env LC_ALL=C sort |' \
    '/usr/bin/env 2>/dev/null FOO=2 printenv FOO' \
    'echo "hello" | /usr/bin/env FOO=3 cat' \
    $'v=$(/usr/bin/env LC_ALL=C uname -s)\nattest v [[ $v =~ ^[a-zA-Z]+$ ]]  # auto: kernel name'; chk 57.264

# 57.265 a prefix `/usr/bin/env` cannot carry gets a MANUAL note naming why,
#        and the line is left as it was: a function, a bash builtin, a
#        computed command, an append, an array literal and a subscript
run_convert 'f() { echo "$FOO"; }
FOO=1 f
FOO=2 cd /
cmd=printenv
FOO=3 $cmd FOO
FOO+=x printenv FOO
A=(1 2) printenv A
B[1]=z printenv B'
[[ $rc = 0 && -z $err \
   && $out == *'# MANUAL: `FOO=… f` gives function `f` a temporary environment — sash has no per-call environment (DD#53)'*$'\nFOO=1 f\n'* \
   && $out == *'# MANUAL: `FOO=… cd` gives the bash builtin `cd` a temporary environment'*$'\nFOO=2 cd /\n'* \
   && $out == *'# MANUAL: `FOO=… $cmd` gives a computed command a temporary environment'*$'\nFOO=3 $cmd FOO\n'* \
   && $out == *'# MANUAL: `FOO+=x` is not a plain NAME=VALUE entry, so it has no `/usr/bin/env` spelling (DD#53)'*$'\nFOO+=x printenv FOO\n'* \
   && $out == *'# MANUAL: `A=(1 2)` is not a plain NAME=VALUE entry'* \
   && $out == *'# MANUAL: `B[1]=z` is not a plain NAME=VALUE entry'*$'\nB[1]=z printenv B'* \
   && $out != '/usr/bin/env'* && $out != *$'\n/usr/bin/env'* ]]; chk 57.265

# 57.266 an entry is not a binding, so a capture in one gets no attest hint;
#        a binding's capture keeps its own
run_convert 'FOO=$(whoami) printenv FOO
x=$(whoami)
echo "$x"'
[[ $rc = 0 && -z $err \
   && $out == *$'/usr/bin/env FOO=$(whoami) printenv FOO\nx=$(whoami)\nattest x [['* \
   && $out != *'attest FOO'* ]]; chk 57.266

# 57.267 a line of bindings ends at its newline. tree-sitter-bash reads two
#        or more bindings and a newline as the next command's environment;
#        that converted `e=5 f=6` and `let x=1` into one `(( ))`
cv751_roundtrip 'a=1 b=2
echo "$a$b"
c=3 d=4
FOO=bar printenv FOO
e=5 f=6
let x=1
echo "$x$c$d$e$f"' $'12\nbar\n13456' \
    $'a=1 b=2\necho "$a$b"\nc=3 d=4\n/usr/bin/env FOO=bar printenv FOO\ne=5 f=6\n(( x=1 ))\n'; chk 57.267

# 57.268 (DD#121) only a list's last binding can be attested, so a capture
#        before another binding gets a MANUAL note instead of an attest that
#        cannot compile; as the last binding it keeps its attest
run_convert 'a=$(uname -s) b=clean
echo "$a$b"'
cv_mid=$out cv_mid_rc=$rc cv_mid_err=$err
run_convert 'b=clean a=$(uname -s)
echo "$a$b"'
[[ $cv_mid_rc = 0 && -z $cv_mid_err \
   && $cv_mid == *$'# MANUAL: `a=…` is not the last binding of its list, so no attest can follow it (DD#121) — end the list after it and attest `a` there\na=$(uname -s) b=clean\n'* \
   && $rc = 0 && -z $err \
   && $out == *$'b=clean a=$(uname -s)\nattest a [['* \
   && $out != *'not the last binding'* ]]; chk 57.268

set -e
tally
