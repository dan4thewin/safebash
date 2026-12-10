#!/bin/sh
# The same component assertions run locally and inside the ARM Linux guest.
set -eu
fail() { printf 'runtime-abi-test: %s\n' "$*" >&2; exit 1; }
[ "$#" = 1 ] || fail "usage: $0 EXECUTABLE"
exe=$1
dir=$(mktemp -d)
trap 'rm -f "$dir/out" "$dir/err" "$dir/expected" "$dir/trace"; rmdir "$dir"' EXIT
printf 'runtime-abi: ok\n' > "$dir/expected"
# The executable links the trace runtime (trial DD#138): its startup selects
# fd 99, so a note written by the test proves that startup step ran.
for note in 1 0; do
    if timeout 30 "$exe" "$note" > "$dir/out" 2> "$dir/err" 99> "$dir/trace"; then
        status=0
    else
        status=$?
        cat "$dir/err" >&2
        fail "register/regex/startup control: note=$note status=$status"
    fi
    cmp -s "$dir/expected" "$dir/out" || fail "unexpected stdout"
    [ ! -s "$dir/err" ] || { cat "$dir/err" >&2; fail "unexpected stderr"; }
    notes=$(grep -Ec '^[0-9]+\.[0-9]{6} [0-9]+ NB abi$' "$dir/trace" || :)
    [ "$notes" = "$note" ] || { cat "$dir/trace" >&2; fail "trace startup: note=$note records=$notes"; }
    grep -Eq '^[0-9]+\.[0-9]{6} [0-9]+ exit 0$' "$dir/trace" || fail "trace exit record missing"
done
timeout 30 env -i "$exe" 0 > "$dir/out" 2> "$dir/err" 99> "$dir/trace" ||
    { cat "$dir/err" >&2; fail "empty initial environment"; }
cmp -s "$dir/expected" "$dir/out" || fail "unexpected stdout with empty environment"
[ ! -s "$dir/err" ] || { cat "$dir/err" >&2; fail "unexpected stderr with empty environment"; }
for mode in oom regex-oom; do
    if timeout 30 "$exe" "$mode" > "$dir/out" 2> "$dir/err" 99> /dev/null; then status=0; else status=$?; fi
    [ "$status" = 1 ] || fail "$mode status=$status expected=1"
    [ ! -s "$dir/out" ] || fail "$mode produced stdout"
    grep -q '^sash: out of memory (requested [0-9][0-9]* bytes)$' "$dir/err" ||
        { cat "$dir/err" >&2; fail "$mode missing fatal diagnostic"; }
    if [ "$mode" = regex-oom ]; then
        grep -qx 'runtime-abi: regex allocation follows' "$dir/err" ||
            fail "regex allocation was not reached"
    fi
done
printf 'Runtime ABI, startup and regex component controls passed.\n'
