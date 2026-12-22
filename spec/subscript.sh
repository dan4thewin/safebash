#!/bin/bash
# spec/subscript.sh — DD#80 braced subscript key/index discipline.
#
# Direct cell keys are operand words, including mixed words and nested reads.
# Array keys remain integers; map keys remain strings. Only bare array cells
# in arithmetic implicitly parse arithmetic indices (DD#79); bare map cells
# there take wholly quoted string keys.
set -eu
. common.sh
setup subscript
plan=229
echo "1..$plan" >&3

set +e

# Direct words do not implicitly become arithmetic.

run_sash 'int array a=(2 0 9); echo ${a[a[0]]}'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *"non-integer index on indexed array 'a'"* ]]; chk wordkey.1

run_sash 'map m; m["a[0]"]=value; echo ${m[a[0]]}'
[[ $rc = 0 && $out = value && -z $err && -z $rerr ]]; chk wordkey.2

run_sash 'int array a=(2 0 9); echo ${a[i+1]}'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *"non-integer index on indexed array 'a'"* ]]; chk wordkey.3

run_sash 'int array a=(2 0 9); i=0; echo ${a[$i+1]}'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *"non-integer index on indexed array 'a'"* ]]; chk wordkey.4

run_sash 'int array a=(2 0 9); int array b=(2); echo ${a[$b[0]]}'
[[ $rc = 0 && $out = 9 && -z $err && -z $rerr ]]; chk wordkey.5

# ── B. string key on an int-indexed array → SB4030 (type-check, string→int) ──

# 80.6 a clean bareword is a string key — invalid for an int array
run_sash 'int array a=(2 0 9); echo ${a[foo]}'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 80.6

# 80.7 bare `i` is the literal key "i", NOT the variable i → SB4030 (use $i)
run_sash 'int array a=(2 0 9); echo ${a[i]}'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 80.7

# 80.8 a quoted numeric is a string literal, not an int literal → use ${a[5]}
run_sash 'int array a=(2 0 9); echo ${a["5"]}'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 80.8

# ── C. explicit array indices accepted ──

# 80.9 integer literal
run_sash 'int array a=(2 0 9); echo ${a[2]}'
[[ $rc = 0 && $out = "9" && -z $err ]]; chk 80.9
# 80.10 a `$var` index
run_sash 'int array a=(2 0 9); int i=2; echo ${a[$i]}'
[[ $rc = 0 && $out = "9" && -z $err ]]; chk 80.10
# 80.11 an EXPLICIT arithmetic index (the sanctioned computed form)
run_sash 'int array a=(2 0 9); int i=1; echo ${a[$(( i + 1 ))]}'
[[ $rc = 0 && $out = "9" && -z $err ]]; chk 80.11
# 80.12 an explicit nested expansion index: a[0]=2 → a[${a[0]}] = a[2] = 9
run_sash 'int array a=(2 0 9); echo ${a[${a[0]}]}'
[[ $rc = 0 && $out = "9" && -z $err ]]; chk 80.12

# ── D. map keys accepted (bareword / $var / quoted / integer / expansion) ──

# 80.13 a clean bareword literal key
run_sash 'map m=([foo]=hi [bar]=bye); echo ${m[foo]}'
[[ $rc = 0 && $out = "hi" && -z $err ]]; chk 80.13

# 80.14 a `$var` dynamic key
run_sash 'map m=([foo]=hi); k=foo; echo ${m[$k]}'
[[ $rc = 0 && $out = "hi" && -z $err ]]; chk 80.14

# 80.15 a quoted string parses as a literal key even with brackets (absent key →
# empty, but crucially NOT SB4041 — the quotes disambiguate)
run_sash 'map m=([foo]=hi); echo ${m["a[0]"]}'
[[ $rc = 0 && -z $out && -z $err ]]; chk 80.15

# 80.16 a numeric-looking map key must be quoted for the READ — DD#33 rejects a
# bare integer key `${m[5]}` (it looks like an array index); `${m["5"]}` reads it
run_sash 'map m=([5]=five); echo ${m["5"]}'
[[ $rc = 0 && $out = "five" && -z $err ]]; chk 80.16

# 80.17 a computed (expansion) key from another collection read: src[k]=2 →
# m[${src[k]}] = m["2"]
run_sash 'map src=([k]=2); map m=([2]=two); echo ${m[${src[k]}]}'
[[ $rc = 0 && $out = "two" && -z $err ]]; chk 80.17

# ── E. nesting unrolls ──

# 80.18 a map key that is itself a map read: inner[k]=foo → outer[foo]=win
run_sash 'map inner=([k]=foo); map outer=([foo]=win); echo ${outer[${inner[k]}]}'
[[ $rc = 0 && $out = "win" && -z $err ]]; chk 80.18
# 80.19 a double-quoted key interpolates (string-building, not arithmetic)
run_sash 'map m=([pX]=hit); s=X; echo ${m["p$s"]}'
[[ $rc = 0 && $out = "hit" && -z $err ]]; chk 80.19

# ── F. the positional splat `$@` / `$*` isn't subscriptable (was a codegen ICE
# `undefined array: @`; now a clean reject). Mode-independent (validate). ──

# 80.20 `$@[i]` rejects → use `$1`..`$N` / `${args[i]}`
run_sash 'fn f { echo $@[0]; }; f a b c'
[[ $rc != 0 && -z $out && $err == *SB5031* ]]; chk 80.20

# 80.21 `$*[i]` likewise
run_sash 'fn f { echo $*[0]; }; f a b c'
[[ $rc != 0 && -z $out && $err == *SB5031* ]]; chk 80.21

# ── G. reading a key after `unset m[K]`. The open-addressed table marks a
# removed slot with a DELETED sentinel distinct from EMPTY, and the probe
# returns the first DELETED slot it crossed when the key is absent. Both
# `sash_table_get` and `sash_table_set` tested only for EMPTY, so the -2
# sentinel was used as a live entry index: get dereferenced
# `entries.add(-2 as usize)` (garbage ptr/len → EFAULT on the next write) and
# set *wrote* through it (heap corruption → SIGSEGV under churn). Runtime, so
# both backends were affected identically. ──

# 80.22 a deleted key reads as the empty string, like bash
run_sash 'map m=([a]=1 [b]=2)
unset m[a]
echo "[${m[a]}]"'
[[ $rc = 0 && $out = '[]' && -z $err ]]; chk 80.22

# 80.23 re-setting a deleted key reclaims the slot: new value, live count
# back to 2. Before the fix `set` took the update branch on the sentinel and
# live_count stayed 1.
run_sash 'map m=([a]=1 [b]=2)
unset m[a]
m[a]=9
echo "[${m[a]}] n=$(( (len m) ))"'
[[ $rc = 0 && $out = '[9] n=2' && -z $err ]]; chk 80.23

# 80.24 deleting every key then adding a fresh one — the new key is readable
# and an absent key still reads empty (the probe crosses two DELETED slots)
run_sash 'map m=([a]=1 [b]=2)
unset m[a]
unset m[b]
m[c]=3
echo "n=$(( (len m) )) c=${m[c]} a=[${m[a]}]"'
[[ $rc = 0 && $out = 'n=1 c=3 a=[]' && -z $err ]]; chk 80.24

# 80.25 set/unset the same key in a loop. Repeated slot reclamation; before
# the fix this returned the last-written value from the dead entry.
run_sash 'map m=()
int i=0
while (( i < 40 )); do
  m[k]="$i"
  unset m[k]
  (( i = i + 1 ))
done
echo "n=$(( (len m) )) k=[${m[k]}]"'
[[ $rc = 0 && $out = 'n=0 k=[]' && -z $err ]]; chk 80.25

# 80.26 churn with a live neighbour, enough iterations to force table_grow
# compaction. This is the case that segfaulted on the wild write.
run_sash 'map m=()
int i=0
while (( i < 30 )); do
  m[x]="$i"
  m[y]="$i"
  unset m[x]
  (( i = i + 1 ))
done
echo "n=$(( (len m) )) y=${m[y]} x=[${m[x]}]"'
[[ $rc = 0 && $out = 'n=1 y=29 x=[]' && -z $err ]]; chk 80.26

# 80.27 `keys` and `len` agree with the reads after a delete (the c backend
# emitted no `__table_delete` at all, so `unset m[K]` was a silent no-op there
# and this reported n=3 with all three keys)
run_sash 'map m=([a]=1 [b]=2 [c]=3)
unset m[b]
echo "n=$(( (len m) ))"
for k in $(keys m); do echo "k=$k"; done'
[[ $rc = 0 && $out = $'n=2\nk=a\nk=c' && -z $err ]]; chk 80.27

# 80.28 multiple subscripted targets in one `unset`. The args were joined
# into a single string, so `unset a[0] a[1]` became one target named `a` with
# the key `0]a[1` — every target after the first was silently discarded.
run_sash 'array a=(x y z)
unset a[0] a[1]
echo "n=$(( (len a) )) 2=${a[2]}"'
[[ $rc = 0 && $out = 'n=1 2=z' && -z $err ]]; chk 80.28

# 80.29 the same for a map, where the joined key matched nothing at all and
# the whole statement was a no-op
run_sash 'map m=([a]=1 [b]=2 [c]=3)
unset m[a] m[b]
echo "n=$(( (len m) )) c=${m[c]}"'
[[ $rc = 0 && $out = 'n=1 c=3' && -z $err ]]; chk 80.29

# 80.30 targets of different collection kinds in one `unset` — each is keyed
# by its own encoding (i64 bytes for the array, the string for the map)
run_sash 'array a=(x y z)
map m=([k]=v [j]=w)
unset a[0] m[k]
echo "na=$(( (len a) )) nm=$(( (len m) ))"'
[[ $rc = 0 && $out = 'na=2 nm=1' && -z $err ]]; chk 80.30

# ── F. dynamic `$var` indices the identifier fast path cannot take ──

# 80.31 a positional as the index. The braced-index reader shortcuts an index
# spelled like an identifier and otherwise falls to the general expansion
# path; `$1` starts with a digit, so it takes the long way. A positional is a
# string with no declared type, so it needs the same conversion any other
# string index needs — and `:?` is the honest one, since an argument that is
# not a number is a caller error rather than something to default away.
run_sash 'fn f { array arr=(p q r); echo ${arr[$(( ${1:?not a number} ))]} }
f 2'
[[ $rc = 0 && $out = r && -z $err ]]; chk 80.31

# 80.32 `$#` as the index — the same fall-through, a first byte that is
# neither a letter nor `_`.
run_sash 'fn f { array _=(@args); array arr=(p q r); echo ${arr[$#]} }
f a b'
[[ $rc = 0 && $out = r && -z $err ]]; chk 80.32

# ── G. the non-brace `$a[$i]` read (decision B, journal 115) ──
#
# `$a[$i]` deliberately reads as `${a[$i]}` rather than bash's `${a[0]}` then
# literal `[$i]`. The lexer desugars the brace-less spelling to the braced one
# (DG 2026-10-03, "all paths must agree"), so there is one index grammar and
# the only way to decline is for the brackets not to balance.

# 80.33 the subscript must close. `$arr[foo` never does, so no subscript is
# recognised and `$arr` is left as a plain scalar read → SB5064. Bash would
# print `p[foo`. This is the ONE decline that remains.
run_sash 'array arr=(p q r)
echo $arr[foo'
[[ $rc != 0 && -z $out && $err == *SB5064* ]]; chk 80.33

# 80.34 an index that is not identifier-spelled is no longer a decline: the
# old token-level gather required `[`,`$ident`,`]` exactly, so `$arr[$1]` fell
# out as SB5064 while `${arr[$1]}` reported the real problem. Both spellings
# now reach the same rule (a positional is a string — see 80.31 for the fix).
run_sash 'fn f { array arr=(p q r); echo $arr[$1] }
f 2'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'`$1` is an argument (always a string)'* && $err != *'int 1='* ]]; chk 80.34
# 80.34b the braced twin, same diagnostic — the pair is the agreement itself.
run_sash 'fn f { array arr=(p q r); echo ${arr[$1]} }
f 2'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *'`$1` is an argument (always a string)'* && $err != *'int 1='* ]]; chk 80.34b

# ─── H. `name[` as a bare word: the early-outs of the dynamic-subscript
#        sniffer. `looks_like_dynamic_subscript_assign` only commits to a
#        `name[…]=` parse once the *shape* is confirmed; these are the
#        inputs where it backs out and the word stays an ordinary command
#        name.

# 80.35 `a[ x ]=5` IS a subscript assignment now. It did not used to be: the
#       sniffer required the index to be a single `$`-token, so a bareword
#       index made `a[` an ordinary command name and the error was SB5011
#       ("command not found"). The LHS index is now parsed by the same
#       `parse_subscript_index` the read side uses, which trims, so the
#       whitespace is immaterial and the real fault is reported instead:
#       `x` is a string key on an array.
run_sash 'array a=(1 2 3)
a[ x ]=5'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 80.35

# 80.36 `a[$i` with nothing after it: the token where `]` would go is the end
#       of input, so the sniffer backs out rather than reading past the end.
run_sash 'array a=(1 2 3)
int i=0
a[$i'
[[ $rc != 0 && -z $out && $err == *SB5011* ]]; chk 80.36

# 80.37 …and the same with a statement separator where `]` belongs.
run_sash 'array a=(1 2 3)
int i=0
a[$i; echo hi'
[[ $rc != 0 && -z $out && $err == *SB5011* ]]; chk 80.37

# ── an assignment-LHS subscript index accepts what the read side accepts ──
# The LHS used to be a strictly narrower surface: the lexer splits `m[$k]=`
# into `m[`, `$k`, `]`, `=`, and the parser accepted only that single
# `$var`/`${var}` token, so every richer index was SB4014 — including
# `$(( … ))`, the conversion DD#80 itself names. Both surfaces now route
# through `parse_subscript_index`, so neither can drift from the other.

# 80.38 a disposition in the index is honoured, not rejected: `k` is set, so
#       the default is not taken and the key is `x`.
run_sash 'map m
str k="x"
m[${k:-z}]=1
echo "$(len m) ${m[x]}"'
[[ $rc = 0 && $out = "1 1" && -z $err ]]; chk 80.38

# 80.39 a retired construct in the index reports what it *is* (SB4038, the
#       `${#…}` retirement) rather than the blanket SB4014 the LHS used to
#       give — the same diagnostic the read side gives for the same text.
run_sash 'map m
str k="x"
m[${#k}]=1
echo $(len m)'
[[ $rc != 0 && $err == *SB4038* ]]; chk 80.39

# 80.40 the plain forms both still work and index the same cell
run_sash 'map m
str k="x"
m[$k]=1
m[${k}]=2
echo "$(len m) ${m[x]}"'
[[ $rc = 0 && $out = "1 2" && -z $err ]]; chk 80.40

# ── G. a `str`-declared scalar as an array index (DD#80 type-aware + DD#77) ──
# `var_type` ends in `unwrap_or(String)`, so "declared a string" and "never
# recorded" are one answer. Only the *declared* case is rejected; see 80.47.

# 80.41 read: a str scalar does not index an int array
run_sash 'int array a=(10 20 30)
str s=abc
echo "${a[$s]}"'
[[ $rc != 0 && -z $out && $err == *"string-typed"* ]]; chk 80.41

# 80.42 …braced `${s}` is the same expansion, same answer
run_sash 'int array a=(10 20 30)
str s=abc
echo "${a[${s}]}"'
[[ $rc != 0 && -z $out && $err == *"string-typed"* ]]; chk 80.42

# 80.43 write: enforced on assignment as on read (the surfaces share the check)
run_sash 'int array a=(10 20 30)
str s=abc
a[$s]=99'
[[ $rc != 0 && -z $out && $err == *"string-typed"* ]]; chk 80.43

# 80.44 append `a[$s]+=` is the same write surface
run_sash 'array a=(x y)
str s=abc
a[$s]+=z'
[[ $rc != 0 && -z $out && $err == *"string-typed"* ]]; chk 80.44

# 80.45 a string *array* is still int-indexed — element type is not the point
run_sash 'array a=(x y z)
str s=abc
echo "${a[$s]}"'
[[ $rc != 0 && -z $out && $err == *"string-typed"* ]]; chk 80.45

# 80.46 a BARE disposition is not the way through. It defaults, but it does
# not convert: `${s:-2}` keeps its subject's type (DD#77), so the result is
# still a string and an array index must be a number. The disposition has to
# sit inside `$(( … ))`, which is what actually crosses.
run_sash 'int array a=(10 20 30)
str s=abc
echo "${a[${s:-2}]}"'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 80.46

# 80.47 an *undeclared* `i=1` is rejected, and this is the spec that reversed.
# It used to pass, on the ground that `i=1` records String exactly like
# `str s=abc` so the two could not be told apart. That was an argument about a
# *negative* test. The rule now asks whether the index is Int, which `i=1` is
# not — sash types a bare numeric literal as a string, per bash — so the
# ambiguity stops mattering and the fix is to say `int i=1`.
run_sash 'int array a=(10 20 30)
i=1
echo "${a[$i]}"'
[[ $rc != 0 && -z $out && $err == *"not int-typed"* ]]; chk 80.47

# 80.48 a declared str is still a perfectly good *map* key (DD#80: any string)
run_sash 'map m=([abc]=1)
str s=abc
echo "${m[$s]}"'
[[ $rc = 0 && $out = "1" && -z $err ]]; chk 80.48

# 80.49 the write diagnostic is now the SAME sentence as the read one, because
# the LHS accepts the conversion it recommends. It used to have to say
# something different — an assignment index took only a bare `$var`, so the
# read path's `$(( ${s:?m} ))` advice would have sent the author from SB4030
# straight into SB4014. This pins the parity: same input, same message.
run_sash 'int array a=(10 20 30)
str s=abc
a[$s]=99'
w_err=${err#*SB4030}
run_sash 'int array a=(10 20 30)
str s=abc
echo "${a[$s]}"'
r_err=${err#*SB4030}
[[ -n $w_err && $w_err = "$r_err" && $r_err == *'$(( ${s:?'* ]]; chk 80.49

# 80.50 …and the route it does name compiles: convert first, then index.
run_sash 'int array a=(10 20 30)
str s=abc
int i=$(( ${s:-2} ))
a[$i]=99
echo "${a[2]}"'
[[ $rc = 0 && $out = "99" && -z $err ]]; chk 80.50

# ─── J. assignment-LHS / read parity (the surfaces accept the same index) ──
# Before this, the LHS took only a bare `$var`/`${var}` token. Everything
# below read fine inside `${a[…]}` and was a parse error on the left of an
# `=`, which left DD#80's own remedy — convert the string with `$(( … ))` —
# unusable at exactly the point an author needs it.

# 80.51 `$(( … ))` as an assignment index. This was SB5011: the sniffer never
#       recognised the statement as an assignment at all, so `a[` became a
#       command name and the message named neither the array nor the index.
run_sash 'int array a=(10 20 30)
a[$((1+1))]=99
echo "${a[0]} ${a[1]} ${a[2]}"'
[[ $rc = 0 && $out = "10 20 99" && -z $err ]]; chk 80.51

# 80.52 …carrying a disposition, which is the whole point: a string that has
#       been converted is a legal index on both sides. `s` is unset, so the
#       default is taken.
run_sash 'int array a=(10 20 30)
str s
a[$(( ${s:-2} ))]=99
echo "${a[2]}"'
[[ $rc = 0 && $out = "99" && -z $err ]]; chk 80.52

# 80.53 …and brace-less inside the parens, which the read side also takes.
run_sash 'int array a=(10 20 30)
str s
a[$(( $s:-2 ))]=99
echo "${a[2]}"'
[[ $rc = 0 && $out = "99" && -z $err ]]; chk 80.53

# 80.54 a quoted map key on the LHS. This was SB4014 — `m["$i"]=v` could not
#       be written even though `${m["$i"]}` could be read.
run_sash 'map m
int i=7
m["$i"]=v
echo "$(len m) ${m["7"]}"'
[[ $rc = 0 && $out = "1 v" && -z $err ]]; chk 80.54

# 80.55 a bare disposition is rejected on the LHS exactly as on the read side
# (80.46) — the parity has to hold for the rejections too, not just for what
# is accepted.
run_sash 'int array a=(10 20 30)
str s
a[${s:-2}]=99'
[[ $rc != 0 && $err == *SB4030* ]]; chk 80.55

# 80.56 `+=` takes the widened index too — the sniffer accepts both operators,
#       so the parity is not accidentally `=`-only.
run_sash 'array a=(x y z)
a[$((1+1))]+=Q
echo "${a[2]}"'
[[ $rc = 0 && $out = "zQ" && -z $err ]]; chk 80.56

# 80.57 whitespace inside the brackets is immaterial on the LHS, as it already
#       was on the read side: `parse_subscript_index` trims.
run_sash 'array a=(p q r)
a[ 1 ]=Z
echo "${a[1]}"'
[[ $rc = 0 && $out = "Z" && -z $err ]]; chk 80.57

# 80.58 the look-ahead is bounded, and an unclosed index is still not an
#       assignment: `a[` stays a command name rather than swallowing the file.
run_sash 'array a=(1 2 3)
int i=0
a[$i=5
echo done'
[[ $rc != 0 && -z $out && $err == *SB5011* ]]; chk 80.58


# ─── K. the key's TYPE, not its spelling (DG: array indexes must be
#        integers, maps must have strings; both surfaces alike) ───────────

# 80.59 a bare int variable is not a map key. A map is keyed by string and
#       int→string does not happen silently (DD#105) — the same rule that
#       makes `$(strlen $n)` an error on an int.
run_sash 'map m=([7]=v)
int i=7
echo "${m[$i]}"'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 80.59

# 80.60 …and quoting it is the conversion, exactly as the message says.
run_sash 'map m=([7]=v)
int i=7
echo "${m["$i"]}"'
[[ $rc = 0 && $out = "v" && -z $err ]]; chk 80.60

# 80.61 the map rule is about the key's type, not about it being a variable:
#       an arithmetic key is int-typed too, and would otherwise cross in
#       silence while `${m[$i]}` was told to quote.
run_sash 'map m=([2]=v)
echo "${m[$((1+1))]}"'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 80.61

# 80.62 …and the same quoting works for it, so the rule leaves no form
#       without a remedy.
run_sash 'map m=([2]=v)
echo "${m["$(( 1+1 ))"]}"'
[[ $rc = 0 && $out = "v" && -z $err ]]; chk 80.62

# 80.63 a cell of an `int array` is int-typed (DD#76), so it is an array index
#       — this is the nested form DD#80 blesses, and a whitelist that named
#       only literals, `$var` and `$(( … ))` would have lost it.
run_sash 'int array a=(2 0 9)
echo "${a[${a[0]}]}"'
[[ $rc = 0 && $out = "9" && -z $err ]]; chk 80.63

# 80.64 …while a cell of a *string* array is not. Same spelling, different
#       element type, different answer.
run_sash 'array a=(2 0 9)
echo "${a[${a[0]}]}"'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 80.64

# 80.65 a disposition keeps its subject's type, so on an int subject it is
#       still an index. This is why the array rule can reject a bare
#       disposition (80.46) without rejecting dispositions as such.
run_sash 'int array a=(10 20 30)
int i=2
echo "${a[${i:-0}]}"'
[[ $rc = 0 && $out = "30" && -z $err ]]; chk 80.65

# 80.66 the map write surface takes an int key no more than the read one does.
run_sash 'map m
int i=7
m[$i]=v'
[[ $rc != 0 && $err == *SB4030* ]]; chk 80.66

# ─── N. ALL THREE SPELLINGS AGREE (DG, 2026-10-03) ───────────────────────
#
# A subscript can be written three ways: braced `${a[K]}`, brace-less
# `$a[K]` (DD#33 decision B), and interpolated `"$a[K]"`. Each used to be a
# separate parse path with its own idea of what `K` may be, and they did not
# agree: the braced one took the full DD#80 grammar, the brace-less one took
# a fixed three-token shape (`[`, `$ident`, `]`), and the in-string one was
# narrower still — only an integer literal. So `echo $a[$i]` printed an
# element while `echo "$a[$i]"` was SB5064, and `$a[$(( i ))]` was SB5064
# where `${a[$(( i ))]}` worked.
#
# DG ruled all paths must agree. The lexer now desugars the brace-less and
# interpolated spellings into the braced one, so there is exactly ONE index
# grammar and the spellings cannot drift apart again. These specs are that
# agreement: each index form is pinned in the two spellings that used to
# diverge (the braced column is sections A–M above).

# 80.70/80.71 an integer literal — the one form every path already took.
run_sash 'int array a=(10 20 30)
echo $a[1]'
[[ $rc = 0 && $out = "20" && -z $err ]]; chk 80.70
run_sash 'int array a=(10 20 30)
echo "$a[1]"'
[[ $rc = 0 && $out = "20" && -z $err ]]; chk 80.71

# 80.72/80.73 a `$var` index. The brace-less spelling took this one; the
# interpolated spelling did NOT, and was SB5064.
run_sash 'int array a=(10 20 30)
int i=1
echo $a[$i]'
[[ $rc = 0 && $out = "20" && -z $err ]]; chk 80.72
run_sash 'int array a=(10 20 30)
int i=1
echo "$a[$i]"'
[[ $rc = 0 && $out = "20" && -z $err ]]; chk 80.73

# 80.74/80.75 a `${var}` index — same story.
run_sash 'int array a=(10 20 30)
int i=1
echo $a[${i}]'
[[ $rc = 0 && $out = "20" && -z $err ]]; chk 80.74
run_sash 'int array a=(10 20 30)
int i=1
echo "$a[${i}]"'
[[ $rc = 0 && $out = "20" && -z $err ]]; chk 80.75

# 80.76/80.77 an arithmetic index. Neither spelling took this before — the
# three-token gather saw `$((` and declined, so both were SB5064 while the
# braced form (80.9) computed the index.
run_sash 'int array a=(10 20 30)
int i=1
echo $a[$(( i ))]'
[[ $rc = 0 && $out = "20" && -z $err ]]; chk 80.76
run_sash 'int array a=(10 20 30)
int i=1
echo "$a[$(( i ))]"'
[[ $rc = 0 && $out = "20" && -z $err ]]; chk 80.77

# 80.78/80.79 a DD#58 sexpr call inside the arithmetic index. This is the
# deepest nesting the grammar allows, and it reaches the brace-less spelling
# intact — the desugar hands the whole balanced `[…]` over verbatim.
run_sash 'int array a=(10 20 30)
fn g -> int { return 2 }
echo $a[$(( (g) ))]'
[[ $rc = 0 && $out = "30" && -z $err ]]; chk 80.78
run_sash 'int array a=(10 20 30)
fn g -> int { return 2 }
echo "$a[$(( (g) ))]"'
[[ $rc = 0 && $out = "30" && -z $err ]]; chk 80.79

# 80.80/80.81 a nested subscript as the index. Balanced brackets inside the
# index are what the old byte-level gather could not do at all.
run_sash 'int array a=(10 20 30)
int array b=(2 0)
echo $a[${b[0]}]'
[[ $rc = 0 && $out = "30" && -z $err ]]; chk 80.80
run_sash 'int array a=(10 20 30)
int array b=(2 0)
echo "$a[${b[0]}]"'
[[ $rc = 0 && $out = "30" && -z $err ]]; chk 80.81

# 80.82/80.83 a map read with a `$var` key, both spellings.
run_sash 'map m=([k]=v [kk]=w)
str s=kk
echo $m[$s]'
[[ $rc = 0 && $out = "w" && -z $err ]]; chk 80.82
run_sash 'map m=([k]=v [kk]=w)
str s=kk
echo "$m[$s]"'
[[ $rc = 0 && $out = "w" && -z $err ]]; chk 80.83

# ── the agreement has to hold for REJECTS too, or a spelling becomes an
#    escape hatch from a rule the other spellings enforce. ──

# 80.84/80.85 a capture as an index is SB4030 (DD#80) — not SB5064, which is
# what both spellings reported when they declined to see a subscript at all.
run_sash 'int array a=(10 20 30)
echo $a[$( echo 1 )]'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 80.84
run_sash 'int array a=(10 20 30)
echo "$a[$( echo 1 )]"'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 80.85

# 80.86/80.87 a quoted string index on an int array is the string→int
# discipline, in every spelling.
run_sash 'int array a=(10 20 30)
echo $a["1"]'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 80.86
run_sash 'int array a=(10 20 30)
echo "$a["1"]"'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk 80.87

# 80.88 a subscript on a SCALAR is SB5068 — the diagnostic added after
# `${s[0]}` segfaulted. The brace-less spelling was a hole in exactly that
# fix: it only reached SB5068 for the index forms its gather understood, so
# `$s[$(( 0 ))]` compiled and printed `z[0]`.
run_sash 'str s=z
echo $s[$(( 0 ))]'
[[ $rc != 0 && -z $out && $err == *SB5068* ]]; chk 80.88
run_sash 'str s=z
echo "$s[$(( 0 ))]"'
[[ $rc != 0 && -z $out && $err == *SB5068* ]]; chk 80.89

# 80.90 the BRACED splat subscript. `$@[0]` / `$*[0]` are SB5031 (80.20,
# 80.21); the braced twins must say the same thing, since the desugar routes
# the brace-less spelling through this very path.
run_sash 'fn f { array _=(@args); echo ${@[0]} }
f a'
[[ $rc != 0 && -z $out && $err == *SB5031* ]]; chk 80.90
run_sash 'fn f { array _=(@args); echo ${*[0]} }
f a'
[[ $rc != 0 && -z $out && $err == *SB5031* ]]; chk 80.91

# ── O. subscripting a special parameter: five ICEs, closed by construction ──
#
# `$#[0]`, `$?[0]`, `$$[0]`, `$![0]` and `$1[0]` each built a subscript on a
# collection named `#`/`?`/`$`/`!`/`1`, which no pass rejected and codegen
# then panicked on ("ICE: undefined array"). Every braced counterpart was
# already a clean diagnostic — the brace-less path simply never reached it.
# SB5031 (80.20/80.21) was a point-fix for the `@`/`*` members of this same
# family; these are the rest of it.

# 80.92 `$#` — the retired length sugar. The advice once offered `$(len )`,
#       with no operand to count.
run_sash 'fn f { array _=(@args); echo $#[0] }
f a'
[[ $rc != 0 && -z $out && $err == *SB4038* \
   && $err == *'(`${#[0]}`) is retired'* && $err != *'(len )'* ]]; chk 80.92

# 80.93 `$?` — the status parameter is not a collection.
run_sash 'echo $?[0]'
[[ $rc != 0 && -z $out && $err == *SB4034* ]]; chk 80.93

# 80.94 `$$` — unrecognized content, same as `${$[0]}`.
run_sash 'echo $$[0]'
[[ $rc != 0 && -z $out && $err == *SB4047* ]]; chk 80.94

# 80.95 `$!` — reads as indirect expansion, which sash rejects outright.
run_sash 'echo $![0]'
[[ $rc != 0 && -z $out && $err == *SB4003* ]]; chk 80.95

# 80.96 `$1` — a positional is a scalar, so there is nothing to subscript.
run_sash 'fn f { echo $1[0] }
f a'
[[ $rc != 0 && -z $out && $err == *SB4047* ]]; chk 80.96

# ── P. writes also require one operand word ──
#
# DD#80's "all paths must agree" applies to `a[K]=v` too. Reads and writes
# require one operand word. Historically the validator missed write indices:
# `Assignment.index` holds a bare `Expr`, not a `Subscript` node.
#
# This was not merely a missing error. `m[ $s x ]=9` stored the UNEXPANDED
# text `$s x` as the key (80.99), and `m[$s ] x ]=9` silently discarded the
# ` x ` entirely (now wordkey.18): the shape probe committed to the parse on a `]`
# followed by `=`, the LHS parser closed on the FIRST `]`, and the leftover
# ` x ` was then consumed as if it were the `=`.

# 80.97 whitespace in a bare write index — the canonical form
run_sash 'map m=( ); m[ a b ]="z"; echo ${m["a b"]}'
[[ $rc != 0 && -z $out && $err == *SB4041* ]]; chk 80.97

# 80.98 ... and its read twin, which has always rejected. They must agree.
run_sash 'map m=( ); m["a b"]="z"; echo ${m[ a b ]}'
[[ $rc != 0 && -z $out && $err == *SB4041* ]]; chk 80.98

# 80.99 a `$var` mixed with a bareword — this used to store the literal
# text `$s x` as the key, with no expansion and no diagnostic.
run_sash 'map m=( ); s="k"; m[ $s x ]="z"; echo ${m["$s x"]}'
[[ $rc != 0 && -z $out && $err == *SB4041* ]]; chk 80.99

# Punctuation is literal in a direct key word.
run_sash 'map m=( ); m[a-b]="z"; echo ${m["a-b"]}'
[[ $rc = 0 && $out = z && -z $err && -z $rerr ]]; chk wordkey.6

run_sash 'map m=( ); m[a.b]="z"; echo ${m["a.b"]}'
[[ $rc = 0 && $out = z && -z $err && -z $rerr ]]; chk wordkey.7

run_sash 'map m=( ); m["a-b"]="z"; echo ${m[a-b]}'
[[ $rc = 0 && $out = z && -z $err && -z $rerr ]]; chk wordkey.8

# A later `]=` cannot turn a completed bracket word into an assignment.
# These are malformed command names, not assignment keys containing `]`.
run_sash 'map m=( ); s="k"; m[$s ] x ]="z"; echo ${m[$s]}'
[[ $rc != 0 && -z $out && $err == *SB5011* \
   && $err == *"a command name must be a literal path"* ]]; chk wordkey.18

run_sash 'map m=( ); m[ ] ]="z"; echo ${m["]"]}'
[[ $rc != 0 && -z $out && $err == *SB5011* && $err == *"command 'm[' not found"* ]]; chk wordkey.19

run_sash 'map m=( ); m[ ] x ]="z"; echo ${m["]"]}'
[[ $rc != 0 && -z $out && $err == *SB5011* && $err == *"command 'm[' not found"* ]]; chk wordkey.20

# 80.106 the check recurses into nested bodies, not just top-level statements
run_sash 'array a=( p q ); fn f { a[ x y ]="z" }; f; echo ${a[0]}'
[[ $rc != 0 && -z $out && $err == *SB4041* ]]; chk 80.106

# ── Q. the legal write forms are untouched ──
#
# Computed keys remain legal when expressed explicitly and correctly typed.

# 80.107 an integer literal
run_sash 'array a=( p q ); a[0]="z"; echo ${a[0]}'
[[ $rc == 0 && $out == "z" ]]; chk 80.107

# 80.108 a plain `$var`
run_sash 'array a=( p q ); int i=1; a[$i]="z"; echo ${a[$i]}'
[[ $rc == 0 && $out == "z" ]]; chk 80.108

# 80.109 explicit arithmetic — the escape hatch the diagnostic advises
run_sash 'array a=( p q r ); int i=1; a[$(( i + 1 ))]="z"; echo ${a[2]}'
[[ $rc == 0 && $out == "z" ]]; chk 80.109

# 80.110 a clean-identifier bareword key on a map
run_sash 'map m=( ); m[key]="z"; echo ${m[key]}'
[[ $rc == 0 && $out == "z" ]]; chk 80.110

# 80.111 a quoted key — the other escape hatch, and the one that makes the
# whitespace of 80.97 expressible
run_sash 'map m=( ); m["a b"]="z"; echo ${m["a b"]}'
[[ $rc == 0 && $out == "z" ]]; chk 80.111

# 80.112 `$var` and `${var}` key a map identically
run_sash 'map m=( ); s="k"; m[$s]="1"; m[${s}]="2"; echo ${m[$s]}'
[[ $rc == 0 && $out == "2" ]]; chk 80.112

# 80.113 append through a subscript still parses its index the same way
run_sash 'array a=( p q ); a[0]+="z"; echo ${a[0]}'
[[ $rc == 0 && $out == "pz" ]]; chk 80.113

# ── R. a cell takes a brace-less disposition (DD#90 scope, DG 2026-10-04) ──
# "A string cell behaves like a string variable" settles every operator, so the
# DD#90 scope list (scalar, positional, splat) takes a fourth entry rather than
# a cell-shaped exception. Before this, `$a[9]:?m` silently was NOT a guard —
# it read empty, concatenated `:?m` as literal bytes, and continued with a
# truthy string. No new legibility limit was needed: the `:` must be tight
# against the `]` exactly as it must be tight against a scalar's name, and the
# operand ends at the same word boundary.

# 80.114 `:-` on a present cell yields the cell
run_sash 'array a=( p q ); echo $a[0]:-z'
[[ $rc == 0 && $out == "p" ]]; chk 80.114

# 80.115 `:-` on an absent cell yields the default (was `:-z` literal)
run_sash 'array a=( p q ); echo $a[9]:-z'
[[ $rc == 0 && $out == "z" ]]; chk 80.115

# 80.116 `:?` is a GUARD — the row that made this a correctness fix, not an
# ergonomic one. It used to print `:?m` and exit 0.
run_sash 'array a=( p q ); echo $a[9]:?m; echo reached'
[[ $rc != 0 && $out != *reached* ]]; chk 80.116

# 80.117 `:~` elides the argument rather than passing a literal `:~`
run_sash 'array a=( p q ); echo x $a[9]:~ y'
[[ $rc == 0 && $out == "x y" ]]; chk 80.117

# 80.118 a map cell disposes the same way
run_sash 'map m=( [k]=v ); echo $m[no]:-z'
[[ $rc == 0 && $out == "z" ]]; chk 80.118

# 80.119 brace-less and braced agree — the whole point of the desugar
run_sash 'array a=( p q ); echo $a[9]:-z ${a[9]:-z}'
[[ $rc == 0 && $out == "z z" ]]; chk 80.119

# 80.120 interpolation still requires braces (DG: "err on the side of
# clarity"), so inside `"…"` the tail stays literal
run_sash 'array a=( p q ); echo "$a[9]:-z"'
[[ $rc == 0 && $out == ":-z" ]]; chk 80.120

# 80.121 a non-disposition `:X` after a cell is still literal concatenation,
# exactly as after a scalar — only `:-`, `:?`, `:~` open a disposition
run_sash 'array a=( p q ); echo $a[0]:/bin'
[[ $rc == 0 && $out == "p:/bin" ]]; chk 80.121

# 80.122 the `:` must be tight: a space makes it a separate word, so the
# "where would the braces go" question never arises
run_sash 'array a=( p q ); echo $a[0] :-z'
[[ $rc == 0 && $out == "p :-z" ]]; chk 80.122

# ── Section R. a `${ … }` index reads the same in every spelling ──────────
# The arithmetic lexer used to end a braced body at the *first* `}`, so a
# nested `${ … }` index truncated (`${a[${i}]}` -> `a[${i`) and the trailing
# `]` lexed as a stray: SB4035. The three spellings that did not route
# through that scanner accepted it, so one read had two answers.

# 80.123 braced cell, braced index, in arithmetic
run_sash 'int array a=(2 0 9); int i=1; echo $(( ${a[${i}]} ))'
[[ $rc == 0 && $out == "0" ]]; chk 80.123

# 80.124 sigil cell, braced index, in arithmetic (the lexer desugars this to
# the 80.123 spelling, so it used to fail the same way)
run_sash 'int array a=(2 0 9); int i=1; echo $(( $a[${i}] ))'
[[ $rc == 0 && $out == "0" ]]; chk 80.124

# 80.125 bare cell, braced index — this one always worked, and is the reason
# the divergence was a bug rather than a restriction
run_sash 'int array a=(2 0 9); int i=1; echo $(( a[${i}] ))'
[[ $rc == 0 && $out == "0" ]]; chk 80.125

# 80.126 the same index outside arithmetic
run_sash 'int array a=(2 0 9); int i=1; echo ${a[${i}]}'
[[ $rc == 0 && $out == "0" ]]; chk 80.126

# 80.127 all four spellings in one program agree
run_sash 'int array a=(2 0 9); int i=2; echo $(( ${a[${i}]} )) $(( $a[${i}] )) $(( a[${i}] )) ${a[${i}]}'
[[ $rc == 0 && $out == "9 9 9 9" ]]; chk 80.127

# Arithmetic imports use the real expansion parser: this is a positional read.
run_sash 'int array a=(2 0 9); echo $(( ${a[${1}]} ))'
[[ $rc != 0 && $err == *SB5024* && $err == *"function-local"* ]]; chk wordkey.9

# 80.129 a map's string key reads the same through a braced index in both
# contexts — the arithmetic one is the spelling that used to truncate
run_sash 'int map m=([a]=5); str k=a; echo $(( ${m[${k}]} + 1 )) ${m[${k}]}'
[[ $rc == 0 && $out == "6 5" ]]; chk 80.129

# 80.130 an unbalanced `${` inside arithmetic is still reported, not scanned
# to the end of the program in silence
run_sash 'int i=1; echo $(( ${i ))'
[[ $rc != 0 ]]; chk 80.130

# ── an explicit index that fails to parse reports its own error (DD#80,
# 2026-10-24 addendum) ──
#
# A failed nested parse must not fall back to literal key text. That fallback
# once told `${a[$(( 1 + ))]}` to open arithmetic explicitly. The nested form's
# own error now wins; SB4041 is for an empty key or multiple operand words.

# 80.131 the headline: an arithmetic index with a missing operand
run_sash 'array a=(1 2)
echo "${a[$(( 1 + ))]}"'
[[ $rc != 0 && -z $out && $err == *SB4020* \
   && $err == *'ends where an operand is expected'* && $err != *SB4041* ]]; chk 80.131
# 80.132 a write index shares the reader
run_sash 'array a=(1 2)
a[$(( 1 + ))]=x
echo "${a[0]}"'
[[ $rc != 0 && -z $out && $err == *SB4020* \
   && $err == *'ends where an operand is expected'* && $err != *SB4041* ]]; chk 80.132
# 80.133 a quoted key is an explicit form too
run_sash 'array a=(1 2)
echo "${a["$(( 1 + ))"]}"'
[[ $rc != 0 && -z $out && $err == *SB4020* \
   && $err == *'ends where an operand is expected'* && $err != *SB4041* ]]; chk 80.133
# 80.134 a stray `$` in the index's arithmetic (DD#72, 2026-10-24 addendum).
# It used to read `a[0]` natively and emit C that gcc rejects.
run_sash 'array a=(p q)
echo "${a[$(( $ ))]}"'
[[ $rc != 0 && -z $out && $err == *SB4035* && $err == *'stray `$` in arithmetic'* ]]; chk 80.134
# 80.135 an empty `${}` as the index names no variable (DD#65, 2026-10-24
# addendum); it used to be SB4030 advice to convert a variable called `$`
run_sash 'array a=(p q)
echo "${a[${}]}"'
[[ $rc != 0 && -z $out && $err == *SB4047* && $err == *'`${}` names no variable'* ]]; chk 80.135

# DD62 meaningful zero also applies before a global collection's declaration runs.
run_sash 'if [[ "$(argc)" == 99 ]] { array a=(old) }
echo "[${a[0]}] $(len a) [$(join a ,)]"'
[[ $rc = 0 && -z $err && -z $rerr && $out = '[] 0 []' ]]; chk gzero.1

run_sash 'if [[ "$(argc)" == 99 ]] { map m=([old]=value) }
unset m[missing]
echo "[${m[missing]}] $(len m)"
for key in a b c d e f g h i { m[$key]=$key }
unset m[b]
echo "${m[a]}/${m[i]} $(len m)"'
[[ $rc = 0 && -z $err && -z $rerr && $out = $'[] 0\na/i 8' ]]; chk gzero.2

run_sash 'if [[ "$(argc)" == 99 ]] { int array a=(5); int map m=([k]=6) }
echo "${a[1]} ${m[k]}"
a[1]=7
m[k]=9
echo "${a[1]} ${m[k]}"'
[[ $rc = 0 && -z $err && -z $rerr && $out = $'0 0\n7 9' ]]; chk gzero.3

run_sash 'if [[ "$(argc)" == 99 ]] { array a=(old); array b=(other) }
fn fill { A[0]=x; echo "[${B[0]}]" }
fill =a =b
echo "[$(join a ,)] [$(join b ,)]"'
[[ $rc = 0 && -z $err && -z $rerr && $out = $'[]\n[x] []' ]]; chk gzero.4

# Splitting into an empty global clears its zero table without dereferencing backing.
run_sash 'if [[ "$(argc)" == 99 ]] { array a=(old) }
str empty=""
read $empty a
echo $(len a)'
[[ $rc = 0 && -z $err && -z $rerr && $out = 0 ]]; chk gzero.5

run_sash 'if [[ "$(argc)" == 99 ]] { map m=([k]=old) }
fn fill { m[k]=child; echo "${m[k]}" }
fill &
- wait
echo "parent[${m[k]}] $(len m)"'
[[ $rc = 0 && -z $err && -z $rerr && $out = $'child\nparent[] 0' ]]; chk gzero.6

run_sash 'if [[ "$(argc)" == 99 ]] { str s=old }
array a=("$s")
echo "[$(join a ,)]"'
[[ $rc = 0 && -z $err && -z $rerr && $out = '[]' ]]; chk gzero.7

run_sash 'str s=prior
if readline s { echo wrong }
array a=("${s:!}")
echo "[$(join a ,)]"'
[[ $rc = 0 && -z $err && -z $rerr && $out = '[]' ]]; chk gzero.8

# A read-modify-write selects one cell, even when evaluating the key has effects.
run_sash 'int calls=0
int array a=(10 20 30)
fn key -> int { int selected=$calls; (( calls++ )); return $selected }
(( a[(key)] += 5 ))
echo $calls $a[0] $a[1]'
[[ $rc = 0 && -z $err && -z $rerr && $out = '1 15 20' ]]; chk subonce.1

run_sash 'int calls=0
int array a=(10 20 30 40)
fn key -> int { int selected=$calls; (( calls++ )); return $selected }
(( a[(key)]++ ))
(( a[(key)]-- ))
echo $calls $a[0] $a[1] $a[2] $a[3]'
[[ $rc = 0 && -z $err && -z $rerr && $out = '2 11 19 30 40' ]]; chk subonce.2

run_sash 'int calls=0
int array a=(16)
fn key -> int { (( calls++ )); return 0 }
(( a[(key)] += 3 ))
(( a[(key)] -= 1 ))
(( a[(key)] *= 2 ))
(( a[(key)] /= 3 ))
(( a[(key)] %= 5 ))
(( a[(key)] |= 8 ))
(( a[(key)] &= 14 ))
(( a[(key)] ^= 3 ))
(( a[(key)] <<= 1 ))
(( a[(key)] >>= 1 ))
echo $calls $a[0]'
[[ $rc = 0 && -z $err && -z $rerr && $out = '10 9' ]]; chk subonce.3

# Ordinary indexed += uses the same selected key for its read and write.
run_sash 'int calls=0
int array a=(10 20 30)
fn key -> int { int selected=$calls; (( calls++ )); return $selected }
a[$(( (key) ))]+=5
echo $calls $a[0] $a[1]'
[[ $rc = 0 && -z $err && -z $rerr && $out = '1 15 20' ]]; chk subonce.4

run_sash 'int calls=0
map m=([first]=A [second]=B)
fn key {
  (( calls++ ))
  if (( calls == 1 )) { write first } else { write second }
}
m[$(key)]+=x
echo $calls $m[first] $m[second]'
[[ $rc = 0 && -z $err && -z $rerr && $out = '1 Ax B' ]]; chk subonce.5

# The RHS may mutate both the key variable and the previously selected cell.
run_sash 'int idx=0
int array a=(10 20)
fn rhs -> int { idx=1; a[0]=100; return 5 }
(( a[idx] += (rhs) ))
echo $idx $a[0] $a[1]'
[[ $rc = 0 && -z $err && -z $rerr && $out = '1 15 20' ]]; chk subonce.6

run_sash 'int idx=0
int array a=(10 20)
fn rhs -> int { idx=1; a[0]=100; return 5 }
a[$idx]=$(rhs)
echo $idx $a[0] $a[1]'
[[ $rc = 0 && -z $err && -z $rerr && $out = '1 5 20' ]]; chk subonce.7

run_sash 'key=first
map m=([first]=A [second]=B)
fn rhs { key=second; m[first]=changed; write x }
m[$key]+=$(rhs)
echo $key $m[first] $m[second]'
[[ $rc = 0 && -z $err && -z $rerr && $out = 'second Ax B' ]]; chk subonce.8

# DD79 still rejects arithmetic map mutation, without duplicating its diagnostic.
run_sash 'int map m
(( m[0]++ ))'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $(grep -cF 'is a map' <<< "$err") = 1 ]]; chk subonce.9

run_sash 'array a=(word)
(( a[0] += 1 ))
echo $a[0]'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk subonce.10

# Retaining the operation must not erase the implicit read from semantic checks.
run_sash 'int array a=(3)
(( a[0]++ ))'
[[ $rc = 0 && -z $err && -z $rerr && -z $out ]]; chk subonce.11

# The key remains a checked read even though it is no longer copied into the RHS.
run_sash 'int array a=(3)
str key=$(- getenv SUBSCRIPT_INDEX)
(( a[${key:-0}] += 1 ))
echo $a[0]'
[[ $rc != 0 && -z $out && $(grep -cF '[SB5020]' <<< "$err") = 1 ]]; chk subonce.12

# DD75: direct key loops snapshot once, independently of later map mutations.
run_sash 'map m=([alpha]=A [beta]=B [gamma]=C)
for k in $(keys m) {
  echo $k
  if [[ $k == alpha ]] { unset m[alpha] }
  if [[ $k == gamma ]] { unset m[beta] }
}
echo survivors
for k in $(keys m) { echo $k }'
[[ $rc = 0 && -z $err && -z $rerr && $out = $'alpha\nbeta\ngamma\nsurvivors\ngamma' ]]; chk iterdel.1

run_sash 'map m=([alpha]=A [beta]=B [gamma]=C)
for k in $(keys m) {
  if [[ $k == alpha ]] { unset m[beta]; m[gamma]=changed }
  echo "$k=${m[$k]}"
  if [[ $k == beta ]] { unset m }
}
echo remaining=$(len m)'
[[ $rc = 0 && -z $err && -z $rerr && $out = $'alpha=A\nbeta=\ngamma=\nremaining=0' ]]; chk iterdel.2

run_sash 'map m=([alpha]=A [beta]=B [gamma]=C)
for k in $(keys m) {
  echo $k
  if [[ $k == alpha ]] {
    unset m[alpha]
    m[alpha]=reinserted
    for added in d e f g h i j k l m n o p q r s { m[$added]=new }
  }
}
echo $m[alpha]'
[[ $rc = 0 && -z $err && -z $rerr && $out = $'alpha\nbeta\ngamma\nreinserted' ]]; chk iterdel.3

run_sash '__forkeys=kept
fn walk {
  for k in $(keys A) {
    echo outer=$k
    for j in $(keys A) {
      echo inner=$j
      unset A
      break
    }
    continue
  }
}
int map m=([alpha]=1 [beta]=2 [gamma]=3)
walk =m
echo $__forkeys'
[[ $rc = 0 && -z $err && -z $rerr && $out = $'outer=alpha\ninner=alpha\nouter=beta\nouter=gamma\nkept' ]]; chk iterdel.4

run_sash 'map m=([alpha]=A [beta]=B)
for round in first second {
  echo $round
  for k in $(keys m) { echo $k; unset m }
  m=([gamma]=C)
}
echo $m[gamma]'
[[ $rc = 0 && -z $err && -z $rerr && $out = $'first\nalpha\nbeta\nsecond\ngamma\nC' ]]; chk iterdel.5

# Values stay live even when whole-map replacement changes the captured keys.
run_sash 'int map m=([alpha]=1 [beta]=2 [gamma]=3)
for k in $(keys m) {
  if [[ $k == alpha ]] { m[beta]=20 }
  echo "$k=${m[$k]}"
  if [[ $k == beta ]] { m=([delta]=4) }
}
for k in $(keys m) { echo "$k=${m[$k]}" }'
[[ $rc = 0 && -z $err && -z $rerr && $out = $'alpha=1\nbeta=20\ngamma=0\ndelta=4' ]]; chk iterdel.6

# Runtime unset keys retain a static collection identity and ordinary index rules.
run_sash 'map m=([alpha]=A [beta]=B [gamma]=C)
str key=alpha
unset m[$key] m[missing]
for k in $(keys m) { unset m[$k] }
echo $(len m)'
[[ $rc = 0 && -z $err && -z $rerr && $out = 0 ]]; chk unsetkey.1

run_sash 'array a=(a b c)
int array n=(10 20 30)
int index=1
unset a[$index] n[$(( index + 1 ))]
echo $(join a ,) $(join n ,)'
[[ $rc = 0 && -z $err && -z $rerr && $out = 'a,c 10,20' ]]; chk unsetkey.2

run_sash 'map m=([alpha]=A [beta]=B [gamma]=C)
int array a=(10 20)
str key=alpha
int index=0
fn later { key=beta; index=1; write gamma }
unset m[$key] a[$index] m[$(later)]
echo $key $(len m) $m[beta] $(len a) $a[1]'
[[ $rc = 0 && -z $err && -z $rerr && $out = 'beta 1 B 1 20' ]]; chk unsetkey.3

# Even a whole clear waits until the last operand has been evaluated.
run_sash 'map m=([alpha]=A [beta]=B)
str observed
fn later { observed=$m[alpha]; write beta }
unset m m[$(later)]
echo $observed $(len m)'
[[ $rc = 0 && -z $err && -z $rerr && $out = 'A 0' ]]; chk unsetkey.4

run_sash 'int calls=0
int array a=(10 20 30)
fn index -> int { (( calls++ )); return $calls }
unset a[$(index)] a[$(( (index) ))]
echo $calls $(len a) $a[0]'
[[ $rc = 0 && -z $err && -z $rerr && $out = '2 1 10' ]]; chk unsetkey.5

run_sash 'map aliases=([first]=alpha)
map m=([prealpha]=A)
str selected=first
unset m["pre${aliases[$selected]}"]
str key=$'"'"'nul\x00key'"'"'
m[$key]=binary
unset m[$key]
echo $(len m)'
[[ $rc = 0 && -z $err && -z $rerr && $out = 0 ]]; chk unsetkey.6

run_sash 'fn key { write "a]b" }
map m
m["a]b"]=data
unset m[
  "$(key)"
]
echo $(len m)'
[[ $rc = 0 && -z $err && -z $rerr && $out = 0 ]]; chk unsetkey.7

run_sash 'fn words {
  map cells=([alpha]=A)
  str key=alpha
  unset cells[$key]
  echo $(len cells)
}
fn numbers {
  int array cells=(10 20)
  int key=1
  unset cells[$key]
  echo $(len cells) $cells[0]
}
words
numbers'
[[ $rc = 0 && -z $err && -z $rerr && $out = $'0\n1 10' ]]; chk unsetkey.8

run_sash 'fn inner { str key=$1; unset A[$key] }
fn relay { inner $1 =A }
int map m=([alpha]=1 [beta]=2)
relay alpha =m
echo $(len m) $m[beta]'
[[ $rc = 0 && -z $err && -z $rerr && $out = '1 2' ]]; chk unsetkey.9

# A key-producing call can replace the target before deletion takes effect.
run_sash 'map m=([alpha]=A)
fn key { m=([beta]=B); write beta }
unset m[$(key)]
echo $(len m)'
[[ $rc = 0 && -z $err && -z $rerr && $out = 0 ]]; chk unsetkey.10

run_sash 'int array a=(10 20)
fn index -> int { fail 7 }
ERR { echo $(len a) }
unset a[0] a[$(index)]'
[[ $rc = 7 && -z $err && -z $rerr && $out = 2 ]]; chk unsetkey.11

# Deletion reads the index, not the tainted contents of the target.
# Counting disposes of the acquisition without resolving it, so the
# deletion is a legal write and `a` stays tainted (DD#128 rule 9).
run_sash '/bin/printf "one\0two\0" | read a
int index=$(len a)
(( index-- ))
unset a[$index]
echo ${a[0]:!}'
[[ $rc = 0 && -z $err && -z $rerr && $out = one ]]; chk unsetkey.12

run_sash 'map m=([alpha]=A)
str key=$(/bin/echo alpha)
unset m[$key]
echo $(len m)'
[[ $rc != 0 && -z $out && $err == *SB5020* && $err != *SB5063* ]]; chk unsetkey.13

run_sash 'map m=([alpha]=A)
unset m[$(/bin/echo alpha)]
echo $(len m)'
[[ $rc != 0 && -z $out && $err == *SB5020* && $err != *SB5063* ]]; chk unsetkey.14

run_sash 'int index=0
/bin/printf "bad\0unchecked\0" | read a
if attest value in a [[ $value == good ]] {
  echo accepted
} else {
  unset a[$index]
}
echo $a[1]'
[[ $rc != 0 && -z $out && $err == *SB5020* && $err != *SB5063* ]]; chk unsetkey.15

run_sash 'array a=(word)
str key=0
unset a[$key]
echo $(len a)'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk unsetkey.16

run_sash 'map m
int key=0
unset m[$key]
echo $(len m)'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk unsetkey.17

run_sash 'int array a=(10 20 30)
unset a[1 + 1]
echo $(len a)'
[[ $rc != 0 && -z $out && $err == *SB4041* ]]; chk unsetkey.18

run_sash 'fn unused {
  array a=(word)
  str key=0
  unset a[$key]
  echo $(len a)
}'
[[ $rc != 0 && -z $out && $err == *SB4030* ]]; chk unsetkey.19

run_sash 'map m=([alpha]=A)
fn remove { str key=alpha; unset m[$key]; echo $(len A) }
remove =m'
[[ $rc != 0 && -z $out && $err == *SB5099* ]]; chk unsetkey.20

run_sash 'map m=([alpha]=beta [beta]=B)
fn remove { unset A[${m[alpha]}]; echo $(len A) }
remove =m'
[[ $rc != 0 && -z $out && $err == *SB5099* ]]; chk unsetkey.21

run_sash 'fn unused {
map _m=([alpha]=A)
str key=alpha
unset _m[$key]
echo $(len _m)
}'
[[ $rc != 0 && -z $out && $err == *SB5103* &&
   $err == *'introduce it with a whole-value construction instead'* ]]; chk unsetkey.22

run_sash 'fn remove { str key=$1; unset A[$key] }
map _m=([alpha]=A)
remove alpha =_m
echo $(len _m)'
[[ $rc != 0 && -z $out && $err == *SB5103* ]]; chk unsetkey.23

run_sash 'fn remove {
  unset args
  int index=0
  unset args[$index]
  echo "$#"
}
remove word'
[[ $rc != 0 && -z $out && $(grep -cF '[SB5052]' <<< "$err") = 2 ]]; chk unsetkey.24

run_sash 'map m=([alpha]=A)
unset m[$missing]
echo $(len m)'
[[ $rc != 0 && -z $out && $err == *SB5031* ]]; chk unsetkey.25

run_sash 'map m=([alpha]=A)
map other=([beta]=B)
str key=alpha
unset m[$key]other
echo $(len m) $(len other)'
[[ $rc != 0 && -z $out && $err == *SB5063* \
   && $err == *'an unset target must be a bare collection name or name[INDEX]'* ]]; chk unsetkey.26

# The former noalias.18 refusal is now a legal, still-checked body.
run_sash 'map choices=([part]=keep)
fn filter {
keys choices parts
for pre in @parts { unset choices[$pre] }
}
filter
echo $(len choices)'
[[ $rc = 0 && $out = 0 && -z $err && -z $rerr ]]; chk unsetkey.27

run_sash 'map m=([alpha]=A)
ERR { str key=alpha; unset m[$key] }
fail 3'
[[ $rc != 0 && -z $out && $err == *SB5102* ]]; chk unsetkey.28

run_sash 'map m=([alphatail]=A [betatail]=B)
str key=alpha
fn later { key=beta; write tail }
unset m["$key$(later)"]
echo $(len m) $m[betatail]'
[[ $rc = 0 && -z $err && -z $rerr && $out = '1 B' ]]; chk unsetkey.29

run_sash 'int array a=(1)
unset a[$(( 1+ ))]'
[[ $rc != 0 && -z $out \
   && $err == *':2:9: error [SB4020] arithmetic expression ends where an operand is expected'* ]]; chk unsetkey.30

# Operand words are shared by reads, writes and runtime-key unset.
run_sash 'map m
str prefix=node
m[$prefix:foo]=hit
echo $m[$prefix:foo] ${m[$prefix:foo]}
unset m[$prefix:foo]
echo $(len m)'
[[ $rc = 0 && $out = $'hit hit\n0' && -z $err && -z $rerr ]]; chk wordkey.11

run_sash 'map m
m[a|b]=pipe
m[(a+b)]=parens
m[x!y]=bang
m["x"y]=joined
echo $m[a|b] ${m[(a+b)]} $m[x!y] $m[xy]'
[[ $rc = 0 && $out = 'pipe parens bang joined' && -z $err && -z $rerr ]]; chk wordkey.12

run_sash 'map inner=([k]=foo)
map outer=([foo]=yes)
echo $outer[$inner[k]] ${outer[$inner[k]]}'
[[ $rc = 0 && $out = 'yes yes' && -z $err && -z $rerr ]]; chk wordkey.13

run_sash 'map m
str prefix=alpha
int calls=0
fn suffix { prefix=beta; (( calls++ )); write :tail }
m[$prefix$(suffix)]=yes
echo $m[alpha:tail] $prefix $calls'
[[ $rc = 0 && $out = 'yes beta 1' && -z $err && -z $rerr ]]; chk wordkey.14

run_sash 'map m=([foo:tail]=yes)
str key=$(arg 1 foo)
echo ${m[$key:tail]:!}'
[[ $rc != 0 && -z $out && $err == *SB5020* && $err != *SB4041* ]]; chk wordkey.15

# Dollar-prefixed arithmetic cells import the same word-keyed value.
run_sash 'int map m=([foo]=7 [node:foo]=11)
str prefix=node
echo $(( $m["foo"] + 1 )) $(( ${m["$prefix:foo"]} + 1 ))'
[[ $rc = 0 && $out = '8 12' && -z $err && -z $rerr ]]; chk maparith.1

run_sash "$(cat <<'SASH'
int map m=([foo]=7)
str key=""
echo $(( ${m['foo']} )) $(( $m[$'f\x6fo'] )) $(( ${m["${key:-foo}"]} ))
SASH
)"
[[ $rc = 0 && $out = '7 7 7' && -z $err && -z $rerr ]]; chk maparith.2

run_sash 'int map m=([node:foo]=11)
map inner=([key]=node:foo)
str prefix=node
echo $(( $m[$prefix:foo] )) $(( ${m[$prefix:foo]} )) $(( ${m[$inner[key]]} ))'
[[ $rc = 0 && $out = '11 11 11' && -z $err && -z $rerr ]]; chk maparith.3

run_sash 'int map m=([foo]=7 [node:foo]=11)
m["two words"]=13
m[""]=3
str prefix=node
str key=""
echo $(( m["foo"] )) $(( m["$prefix:foo"] )) $(( m["two words"] )) $(( m[""] )) $(( m["${key:-foo}"] )) $(( m["absent"] ))'
[[ $rc = 0 && $out = '7 11 13 3 7 0' && -z $err && -z $rerr ]]; chk maparith.4

run_sash "$(cat <<'SASH'
int map m=([foo]=7)
m["x]y"]=9
echo $(( m['x]y'] )) $(( m[$'f\x6fo'] ))
SASH
)"
[[ $rc = 0 && $out = '9 7' && -z $err && -z $rerr ]]; chk maparith.5

run_sash 'int map m
(( m["x"]=3; m["x"]+=4; m["x"]--; m["x"]*=2 ))
echo $m[x]'
[[ $rc = 0 && $out = 12 && -z $err && -z $rerr ]]; chk maparith.6

run_sash 'int map m=([k]=5)
str key=k
int calls=0
fn keytext { (( calls++ )); write $key }
fn rhs -> int { m[k]=100; key=other; return 2 }
(( m["$(keytext)"] += (rhs) ))
echo $m[k] $key $calls'
[[ $rc = 0 && $out = '7 other 1' && -z $err && -z $rerr ]]; chk maparith.7

run_sash 'int array a=(10 20)
int map m=([pick]=1)
echo $(( a[m["pick"]] ))'
[[ $rc = 0 && $out = 20 && -z $err && -z $rerr ]]; chk maparith.8

run_sash 'fn bump { (( A["$1"] += 2 )); echo $(( A["$1"] )) }
fn forward { bump $1 =A }
int map m=([foo]=7)
forward foo =m
echo $m[foo]'
[[ $rc = 0 && $out = $'9\n9' && -z $err && -z $rerr ]]; chk maparith.9

run_sash 'int map m=([a]=1)
int calls=0
fn key { (( calls++ )); write a }
int n=0
if (( n != 0 && m["$(key)"] > 0 )) { echo wrong }
echo $calls'
[[ $rc = 0 && $out = 0 && -z $err && -z $rerr ]]; chk maparith.10

run_sash 'map m=([foo]=7); echo $(( m["foo"] + 1 ))'
[[ $rc != 0 && -z $out && $err == *SB4030* && $err == *'string cell `m'* ]]; chk maparith.11

run_sash 'int array a=(7); echo $(( a["0"] ))'
[[ $rc != 0 && -z $out && $err == *SB4030* \
   && $err == *"non-integer index on indexed array 'a'"* ]]; chk maparith.12

run_sash 'int map m=([foox]=7); echo $(( m["foo"x] ))'
[[ $rc != 0 && -z $out && $err == *SB4041* && $err == *'one wholly quoted string key'* ]]; chk maparith.13

run_sash 'int map m=([foo]=7); (( ${m["foo"]} = 10 )); echo $m[foo]'
[[ $rc != 0 && -z $out && $err == *SB4020* ]]; chk maparith.14

run_sash 'int map m=([foo]=7)
str key=$(arg 1 foo)
echo $(( m["$key"] ))'
[[ $rc != 0 && -z $out && $err == *SB5020* ]]; chk maparith.15

run_sash 'int map m=([foo]=7)
str key=$(arg 1 foo)
echo $(( m["${key:!}"] ))'
[[ $rc = 0 && $out = 7 && -z $err && -z $rerr ]]; chk maparith.16

run_sash 'int map _m=([foo]=7); (( _m["foo"]++ )); echo $_m[foo]'
[[ $rc != 0 && -z $out && $err == *SB5103* ]]; chk maparith.17

# Key typing follows all expression positions, without duplicate diagnostics.
run_sash 'array a=(10 20)
echo ${a[foo]:-d}
str v=${a[foo]:-d}
echo $v $(( ${a[foo]:-0} + 1 ))
int array b=(10 20)
echo $(( ${b[foo]} + 1 ))
int x=${b[foo]:-0}
echo $x'
[[ $rc != 0 && -z $out && $(grep -cF '[SB4030]' <<< "$err") = 5 \
   && $(grep -cF 'non-integer index on indexed array' <<< "$err") = 5 ]]; chk keytype.1

run_sash 'array a=(x)
str value=x
attest value [[ $value == ${a[foo]} ]]
[[ ${a[foo]} == x ]] && echo t
if [[ -n ${a[foo]} ]] { echo t }
[[ $value == ${a[foo]} ]] && echo eq
[[ ${a[foo]} == x { echo isx } ]]'
[[ $rc != 0 && -z $out && $(grep -cF '[SB4030]' <<< "$err") = 5 \
   && $(grep -cF "non-integer index on indexed array 'a'" <<< "$err") = 5 ]]; chk keytype.2

run_sash 'array a=(x)
array b=(${a[foo]})
map m=([k]=${a[foo]})
str v=$(<${a[foo]})
echo $(join b) ${m[k]} "${v:!}"'
[[ $rc != 0 && -z $out && $(grep -cF '[SB4030]' <<< "$err") = 3 \
   && $(grep -cF "non-integer index on indexed array 'a'" <<< "$err") = 3 ]]; chk keytype.3

run_sash 'array a=(10 20)
echo ${a[$(echo 1)]:-d}
v=${a[$(echo 1)]:-d}
echo ${a[$(echo 1)]:?bad}
echo ${a[$(echo 1)]:0:1}
echo "${a[$(echo 1)]:-d}"
[[ ${a[$(echo 1)]} == 20 ]] && echo eq
echo $v $(( ${a[$(echo 1)]:-0} + 1 ))
int n=$(( ${a[$(echo 1)]:?bad} + 1 ))
echo $n
(( ${a[$(echo 1)]:-0} > 5 )) && echo big'
[[ $rc != 0 && -z $out && $(grep -cF '[SB4030]' <<< "$err") = 9 \
   && $(grep -cF "capture as an index on indexed array 'a'" <<< "$err") = 9 ]]; chk keytype.4

run_sash 'array a=(x y)
str s=1
echo ${a[$s]:-d}
int array nums=(10 20)
echo $(( ${nums[$s]} + 1 ))
array b=(${a[$s]})
echo $(join b)
map m=([1]=value)
int i=1
echo ${m[$i]:-d}'
[[ $rc != 0 && -z $out && $(grep -cF '[SB4030]' <<< "$err") = 4 \
   && $(grep -cF 'is string-typed' <<< "$err") = 3 \
   && $err == *"as a key on map 'm'"* ]]; chk keytype.5

run_sash 'array a=(10 20)
str key=x
echo $(( ${a[${key:s/x/1/}]:-0} + 1 ))'
[[ $rc != 0 && -z $out && $(grep -cF '[SB4030]' <<< "$err") = 1 \
   && $err == *"capture as an index on indexed array 'a'"* ]]; chk keytype.6

run_sash 'array source=(k)
map target=([k]=v)
target[${source[foo]:-k}]=z
unset target[${source[foo]:-k}]
echo ${target[k]}'
[[ $rc != 0 && -z $out && $(grep -cF '[SB4030]' <<< "$err") = 2 \
   && $(grep -cF "non-integer index on indexed array 'source'" <<< "$err") = 2 ]]; chk keytype.7

run_sash 'fn readcell { echo ${A[foo]:-d} }
fn forward { readcell =A }
array a=(value)
forward =a'
[[ $rc != 0 && -z $out && $(grep -cF '[SB4030]' <<< "$err") = 1 \
   && $err == *"non-integer index on indexed array 'A'"* ]]; chk keytype.8

run_sash 'array a=(x)
str v=$(echo $(echo ${a[foo]:-d}))
EXIT { echo ${a[foo]:-d} }
echo $v $(echo ${a[foo]})'
[[ $rc != 0 && -z $out && $(grep -cF '[SB4030]' <<< "$err") = 3 \
   && $(grep -cF "non-integer index on indexed array 'a'" <<< "$err") = 3 ]]; chk keytype.9

run_sash 'fn index -> int { return 1 }
array a=(p q)
echo ${a[$(index)]:-missing}
int map m=([1]=7)
int i=1
echo ${m["$i"]}'
[[ $rc = 0 && $out = $'q\n7' && -z $err && -z $rerr ]]; chk keytype.10

# Assignment recognition shares the raw bracket extent, not a token limit.
_pieces=$(printf '"x"%.0s' {1..40})
_key=$(printf 'x%.0s' {1..40})
run_sash 'map m
str prefix=node
m[pre$prefix:foo]=one
m[pre"$prefix":foo]+=two
m['"$_pieces"']=long
echo $m[prenode:foo] $m['"$_key"']'
[[ $rc = 0 && $out = "onetwo long" && -z $err && -z $rerr ]]; chk wordkey.17

# Lazy arithmetic must not lift a key call onto an untaken path.
run_sash 'int array a=(1)
int calls=0
fn index -> int { (( calls++ )); return 0 }
int n=0
if (( n != 0 && a[(index)] > 0 )) { echo wrong }
n=1
if (( n != 0 || a[(index)] > 0 )) { echo taken }
echo $calls'
[[ $rc = 0 && $out = $'taken\n0' && -z $err && -z $rerr ]]; chk keyeval.1

run_sash 'int array a=(4)
int calls=0
int decisions=0
int n=1
fn index -> int { (( calls++ )); return 0 }
fn choose -> int { (( decisions++ )); return $n }
echo $(( (choose) ? a[(index)] : a[(index)] ))
n=0
echo $(( (choose) ? a[(index)] : a[(index)] ))
echo $calls $decisions'
[[ $rc = 0 && $out = $'4\n4\n2 2' && -z $err && -z $rerr ]]; chk keyeval.2

run_sash 'int map m=([a]=3)
int calls=0
fn key { (( calls++ )); write a }
echo ${m[$(key)]:-7}
m[a]=0
echo ${m[$(key)]:-7}
echo $(( ${m[$(key)]:-0x7} ))
echo $calls'
[[ $rc = 0 && $out = $'3\n7\n7\n3' && -z $err && -z $rerr ]]; chk keyeval.3

run_sash 'int array a=(3)
fn change -> int { a[0]=9; return 1 }
echo $(( a[0] + (change) ))
echo ${a[0]}'
[[ $rc = 0 && $out = $'4\n9' && -z $err && -z $rerr ]]; chk keyeval.4

# Laziness also protects checked operands that need no call lifting.
run_sash 'int map m=([ok]=5)
str key=""
int n=0
echo $(( n && m["${key:?unreached}"] ))
n=1
echo $(( n || m["${key:?unreached}"] ))
echo $(( n ? 9 : m["${key:?unreached}"] ))'
[[ $rc = 0 && $out = $'0\n1\n9' && -z $err && -z $rerr ]]; chk keyeval.5

# Compiler-internal arithmetic branches must leave the caller's status alone.
run_sash 'int map m=([7:a]=5)
fn key { write a }
int n=0
/bin/sh -c "exit 7" || echo $(( n || m["$?:$(key)"] ))'
[[ $rc = 0 && $out = 1 && -z $err && -z $rerr ]]; chk keyeval.6

# Private int collections retain table storage through branch merges and calls.
run_sash 'fn sizes {
    int array numbers
    int map counts
    int scalar=5
    if [[ $1 == set ]] {
        numbers=(7 8)
        counts=([key]=9)
    } else { scalar=6 }
    echo "$(len numbers):$(join numbers ,):$(len counts):$(join counts ,):${scalar:?bad}"
}
sizes set
sizes empty'
[[ $rc = 0 && $out = $'2:7,8:1:9:5\n0::0::6' && -z $err && -z $rerr ]]; chk cstore.1

set -e
tally
