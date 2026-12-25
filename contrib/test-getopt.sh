#!/bin/bash
# contrib/test-getopt.sh — sash-getopt (vendored util-linux getopt) smoke test.
#
# sash-getopt canonicalizes options like getopt(1) but emits NUL-separated,
# unquoted fields (no trailing newline) — so a NUL-delimited read splits them
# unambiguously with no shell-quoting to parse. Run from the repo root with
# target/release on PATH (see `mk sash-getopt-test`).
#
# Comparison renders each NUL as `|` so a space-bearing field stays visible.
set -u

GETOPT=${GETOPT:-target/release/sash-getopt}
fail=0
n=0

# check <name> <expected> -- <getopt args...>   (NUL rendered as `|`)
check() {
    local name=$1 want=$2; shift 2
    [[ $1 == -- ]] && shift
    (( n++ ))
    local got
    got=$("$GETOPT" "$@" | tr '\0' '|')
    if [[ "$got" == "$want" ]]; then
        echo "ok $n - $name"
    else
        echo "not ok $n - $name"
        echo "    want: [$want]"
        echo "    got:  [$got]"
        fail=1
    fi
}

# Fields are NUL-separated (shown `|`), unquoted, no trailing newline.
check "short opts + arg"                '-a|-b|val|--|arg|'     -- -o ab: -- -a -b val arg
# A space-bearing argument stays ONE field (no quoting, split only on NUL).
check "space-bearing arg is one field"  '-a|--|has space|'      -- -o a -- -a 'has space'
check "long option"                     '--alpha|--|'           -- -o '' -l alpha -- --alpha
check "short opt value"                 '-b|v|--|'              -- -o b: -- -b v
# Trailing non-option args after --.
check "positional args preserved"       '--|one|two three|'     -- -o '' -- one 'two three'

# stream <name> <status> <stderr> <command running "$GETOPT">
stream() {
    local name=$1 want_rc=$2 want_err=$3 command=$4
    (( n++ ))
    local err rc
    err=$(GETOPT=$GETOPT bash -c "$command" 2>&1); rc=$?
    if [[ $rc == "$want_rc" && "$err" == "$want_err" ]]; then
        echo "ok $n - $name"
    else
        echo "not ok $n - $name"
        echo "    want: [$want_rc] [$want_err]"
        echo "    got:  [$rc] [$err]"
        fail=1
    fi
}

# Output that never reached stdout is status 3, as util-linux's closestream
# has it (journal 737). A closed stdout is a deliberate discard and a reader
# that went away is quiet, as DD#133 has the compiler tools do.
fifo_dir=$(mktemp -d)
trap 'rm -rf "$fifo_dir"' EXIT
mkfifo "$fifo_dir/fifo"
# Fd 9 writes to a FIFO whose only reader is then closed: every write is EPIPE.
exec 8<>"$fifo_dir/fifo" 9>"$fifo_dir/fifo"
exec 8<&-
full='sash-getopt: write error: No space left on device'
stream "help to a full device"   3 "$full" '"$GETOPT" --help >/dev/full'
stream "fields to a full device" 3 "$full" '"$GETOPT" -o a -- -a >/dev/full'
stream "read-only stdout"        3 'sash-getopt: write error: Bad file descriptor' \
                                           '"$GETOPT" -o a -- -a 1</dev/null'
stream "closed stdout discards"  0 ''      '"$GETOPT" -o a -- -a >&-'
stream "closed pipe is quiet"    3 ''      'trap "" PIPE; exec "$GETOPT" -o a -- -a >&9'
exec 9>&-

if (( fail )); then
    echo "FAILED sash-getopt smoke test"
    exit 1
fi
echo "PASSED ($n sash-getopt checks)"
