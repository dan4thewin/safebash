#!/bin/sh
# The same component assertions run locally and inside the ARM Linux guest.
set -eu
fail() { printf 'runtime-abi-test: %s\n' "$*" >&2; exit 1; }
[ "$#" = 1 ] || fail "usage: $0 EXECUTABLE"
exe=$1
dir=$(mktemp -d)
trap 'rm -f "$dir/out" "$dir/err" "$dir/expected"; rmdir "$dir"' EXIT
printf 'runtime-abi: ok\n' > "$dir/expected"
for trace in 1 0 ''; do
    if SASH_TRACE=$trace timeout 30 "$exe" "${trace:-0}" > "$dir/out" 2> "$dir/err"; then
        status=0
    else
        status=$?
        cat "$dir/err" >&2
        fail "register/regex/startup control: trace=$trace status=$status"
    fi
    cmp -s "$dir/expected" "$dir/out" || fail "unexpected stdout"
    [ ! -s "$dir/err" ] || { cat "$dir/err" >&2; fail "unexpected stderr"; }
done
timeout 30 env -i "$exe" 0 > "$dir/out" 2> "$dir/err" ||
    { cat "$dir/err" >&2; fail "empty initial environment"; }
cmp -s "$dir/expected" "$dir/out" || fail "unexpected stdout with empty environment"
[ ! -s "$dir/err" ] || { cat "$dir/err" >&2; fail "unexpected stderr with empty environment"; }
for mode in oom regex-oom; do
    if timeout 30 "$exe" "$mode" > "$dir/out" 2> "$dir/err"; then status=0; else status=$?; fi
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
