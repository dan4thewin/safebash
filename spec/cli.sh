#!/bin/bash
# spec/cli.sh — CLI-switch behaviors that the -c/--emit-c spec runner
# never reaches: --manifest (emit_manifest), --extract (dump_sash_source), and
# --sysroot= (set_sysroot + sysroot_file_exists). These are front-end/CLI and
# mode-independent, so each check runs identically under every SASH_MODE; the
# point is to exercise the switch handlers directly (they were never-run in the
# coverage grind — only Rust e2e touched them). Invokes ${SASH} with the flags
# rather than run_sash so the instrumented binary (under coverage) is exercised.
set -eu
. common.sh
ir_check=$PWD/ir-json.py
setup cli
set +e
plan=181
echo "1..$plan" >&3

SASH=$(command -v "${SASH:-sash}")

# cli.1 --manifest lists an external command dependency (emit_manifest → the
# allowlist collected at the resolution funnel: a resolved name containing '/').
printf '/bin/echo hi\n' > m.sash
out=$($SASH --manifest m.sash 2>/dev/null); rc=$?
[[ $rc = 0 && $out == *"/bin/echo"* ]]; chk cli.1

# cli.2 --manifest of an all-builtin program has no external deps → empty.
printf 'echo hi\n' > m2.sash
out=$($SASH --manifest m2.sash 2>/dev/null); rc=$?
[[ $rc = 0 && -z $out ]]; chk cli.2

# cli.3 --extract dumps the `.sash_source` section every native binary embeds
# (dump_sash_source; DD#45).
$SASH -c 'echo hello' -o mybin 2>/dev/null
out=$($SASH --extract mybin 2>/dev/null); rc=$?
[[ $rc = 0 && $out == *"echo hello"* ]]; chk cli.3

# cli.4 --extract on a file with no `.sash_source` section errors cleanly
# (not a silent success).
: > empty.bin
$SASH --extract empty.bin >/dev/null 2>err.txt; rc=$?
[[ $rc != 0 ]]; chk cli.4

# cli.5 control: a command that is not on PATH is unresolvable → SB5011
# (no --sysroot; the resolution funnel can't find it).
mkdir -p sr/bin; : > sr/bin/mytool; chmod +x sr/bin/mytool
PATH=/bin $SASH -c 'mytool' -o /dev/null 2>ns.err; rc=$?
[[ $rc != 0 ]] && grep -q SB5011 ns.err; chk cli.5

# cli.6 --sysroot= makes the same command resolve: set_sysroot records the
# root and sysroot_file_exists (dir branch) finds <sysroot>/<PATH-dir>/mytool.
PATH=/bin $SASH --sysroot="$PWD/sr" -c 'mytool' -o sysbin 2>ws.err; rc=$?
[[ $rc = 0 ]]; chk cli.6

# cli.7 the -o output name is passed as its own argument, not glued. `ld` uses
# getopt_long_only, so a glued `-ou` matched the single-dash long option
# `--out-implib` by unambiguous prefix and swallowed the object file as its
# argument — linking failed for any binary named `u` or `ut`, with the
# object silently unlinked ("undefined reference to `main'").
$SASH -c 'echo hi' -o ut >/dev/null 2>&1; rc=$?
out=$([[ -x ut ]] && ./ut 2>/dev/null)
[[ $rc = 0 && $out = "hi" ]]; chk cli.7

# ── Usage, --help, and unknown flags (cli-usage-and-unknown-flags) ──
# There used to be three different usage strings, no --help at all, and any
# unknown `--` token was collected and never looked at, so a typo silently
# produced a different artifact than the one requested.

printf 'echo hi\n' > u.sash

# cli.8 --help prints on STDOUT and exits 0. It used to be collected as an
# unknown flag, leave no positional input, and fall into the "no input"
# branch: usage on stderr, exit 1.
out=$($SASH --help 2>/dev/null); rc=$?
[[ $rc = 0 && $out == Usage:* ]]; chk cli.8

# cli.9 ...and nothing goes to stderr
err=$($SASH --help 2>&1 >/dev/null); rc=$?
[[ $rc = 0 && -z $err ]]; chk cli.9

# cli.10 -h is the same thing
out=$($SASH -h 2>/dev/null); rc=$?
[[ $rc = 0 && $out == Usage:* ]]; chk cli.10

# cli.11 one usage text: the no-argument error and --help agree verbatim.
# Previously these were two different strings advertising different flags.
help_text=$($SASH --help 2>/dev/null)
noarg_text=$($SASH 2>&1 >/dev/null)
[[ $help_text = "$noarg_text" ]]; chk cli.11

# cli.12 ...and the --extract misuse path prints it too (it had a third,
# one-line string of its own), after naming the missing operand the way a
# bare -o does (cli.18)
extract_text=$($SASH --extract 2>&1 >/dev/null)
[[ $(head -1 <<< "$extract_text") = "sash: '--extract' needs an operand" \
   && $(tail -n +2 <<< "$extract_text") = "$noarg_text" ]]; chk cli.12

# cli.13 the usage text covers every advertised flag
missing=""
for f in -c -o --emit-ir --emit-c --manifest --extract --no-taint --trace --sysroot= --heap-size= --target= --runtime-lib= --linker=; do
    [[ $help_text == *"$f"* ]] || missing="$missing $f"
done
[[ -z $missing ]]; chk cli.13

# cli.14 --no-taint-cst is a testing aid (DG, 2026-09-12) and stays OUT of
# the usage text, while remaining accepted
[[ $help_text != *"--no-taint-cst"* ]]; chk cli.14

# cli.15 ...still accepted
$SASH --no-taint-cst u.sash -o u1 >/dev/null 2>&1; rc=$?
[[ $rc = 0 ]]; chk cli.15

# cli.16 an unknown long flag is rejected. `--emit-C` (capital C) used to
# compile a native ELF and exit 0 — the user asked for C source.
err=$($SASH --emit-C u.sash 2>&1 >/dev/null); rc=$?
[[ $rc != 0 && $err == *"unrecognized option"* && $err == *"--emit-C"* ]]; chk cli.16

# cli.17 ...and no artifact is produced
[[ ! -e u.sash.out ]]; chk cli.17

# cli.18 a missing -o operand is an error. It used to be ignored, so the
# binary landed at the default path and sash exited 0.
err=$($SASH u.sash -o 2>&1 >/dev/null); rc=$?
[[ $rc != 0 && $err == *"needs an operand"* ]]; chk cli.18

# cli.19 the DD#57 converter flags keep their own directing diagnostic
# rather than degrading to a plain "unrecognized option"
err=$($SASH --annotate u.sash 2>&1 >/dev/null); rc=$?
[[ $rc != 0 && $err == *"sash-convert"* ]]; chk cli.19

# ── DD#107 --heap-size ────────────────────────────────────────────────
# The heap size is compiled in, never read from the environment: safebash
# goes out of its way to keep $PATH and friends from steering a running
# binary, and a $SASH_HEAP would be a way back in. So the *flag* is the
# whole surface, and a bad operand has to be caught here, at compile time.

# cli.20 a non-numeric size is rejected rather than parsed as 0 and
# silently producing a binary that cannot allocate anything
# The assertion names the size diagnostic specifically: every one of these
# operands is also rejected by the unknown-flag path when --heap-size is not
# recognised at all, so a bare "exited nonzero" would pass without the flag
# ever existing.
err=$($SASH --heap-size=abc u.sash -o h1 2>&1 >/dev/null); rc=$?
[[ $rc != 0 && $err == *"expected a positive size"* && ! -e h1 ]]; chk cli.20

# cli.21 ...as is a zero or overflowing size. Clamping would hand back a
# heap that differs from the one asked for, and the mismatch would only
# surface later as an unexplained out-of-memory.
err=$($SASH --heap-size=0 u.sash -o h2 2>&1 >/dev/null); rc=$?
[[ $rc != 0 && $err == *"expected a positive size"* && ! -e h2 ]]; chk cli.21
err=$($SASH --heap-size=99999999999999999999 u.sash -o h3 2>&1 >/dev/null); rc=$?
[[ $rc != 0 && $err == *"expected a positive size"* && ! -e h3 ]]; chk cli.22

# cli.23 a valid size compiles: the flag carries its value in the same
# token, so it must be prefix-matched and not read as an unknown flag
$SASH --heap-size=8M u.sash -o h4 >/dev/null 2>&1; rc=$?
[[ $rc = 0 && -e h4 ]]; chk cli.23

# cli.24 --manifest reports externals called from a user function's body,
# and does not leak the function's own name as a dependency.
printf 'fn g() { date +%%s; }\ng\n' > m3.sash
out=$($SASH --manifest m3.sash 2>/dev/null); rc=$?
[[ $rc = 0 && $out == *"/date"* && $out != *"g"$'\n'* ]]; chk cli.24

# cli.25 every stage of a pipeline is a dependency, not just the head.
printf 'date | cat\n' > m4.sash
out=$($SASH --manifest m4.sash 2>/dev/null); rc=$?
[[ $rc = 0 && $out == *"/date"* && $out == *"/cat"* ]]; chk cli.25

# cli.26 DD#55 externalized `true`, so a program of `echo`/`:`/`true` is no
# longer dependency-free: `true` resolves to a real binary and is listed.
# (cli.2 still holds — `echo` alone stays empty.)
printf 'echo hi\n:\ntrue\n' > m5.sash
out=$($SASH --manifest m5.sash 2>/dev/null); rc=$?
[[ $rc = 0 && $out == *"/true"* ]]; chk cli.26

# ── DD#109: every native compile embeds its source and manifest ───────────
# `--manifest` was a terminal stdout mode only; every native binary now
# carries its manifest beside its DD#45 source. Binaries embedded the IR too
# until it came to dominate their size (journal 731); `--emit-ir` recreates
# it from the extracted source (109.14).

# 109.3 the embedded manifest section equals what --manifest prints.
printf 'date | cat\n' > mf.sash
$SASH mf.sash -o mfbin >/dev/null 2>&1
flag_mf=$($SASH --manifest mf.sash 2>/dev/null)
sect_mf=$($SASH --extract mfbin manifest 2>/dev/null)
[[ $flag_mf = "$sect_mf" && $sect_mf == *"/date"* ]]; chk 109.3

# 109.4 a program with no external dependencies has an EMPTY manifest, not a
# missing one. A zero-length section does not survive into the linked ELF, so
# the absent section must read back as empty rather than as an error — this
# is the common case (an all-builtin program), and reporting it as a missing
# artifact would make it look broken.
$SASH -c 'echo hi' -o nodeps 2>/dev/null
out=$($SASH --extract nodeps manifest 2>/dev/null); rc=$?
[[ $rc = 0 && -z $out ]]; chk 109.4

# 109.5 the DD#45 spelling is unchanged: no section argument still means
# source, so --extract <binary> keeps its original meaning.
$SASH -c 'echo hello' -o srcbin 2>/dev/null
out=$($SASH --extract srcbin 2>/dev/null); rc=$?
[[ $rc = 0 && $out == *"echo hello"* ]]; chk 109.5

# 109.6 an unknown section name is rejected rather than silently treated as
# the default.
err=$($SASH --extract srcbin bogus 2>&1 >/dev/null); rc=$?
[[ $rc != 0 && $err == *"bogus"* ]]; chk 109.6

# 109.7 the empty-manifest fallback is scoped to sash binaries: a file with
# no .sash_source still errors rather than reporting an empty manifest.
: > notsash.bin
$SASH --extract notsash.bin manifest >/dev/null 2>&1; rc=$?
[[ $rc != 0 ]]; chk 109.7

# 109.8 empty source is still a real program, with an exactly empty source
# artifact through both the default and explicit extraction spellings.
timeout "${SPEC_COMPILE_TIMEOUT:-$SPEC_TIMEOUT}" "$SASH" -c '' -o emptyartifacts >/dev/null 2>art.err
compile_rc=$?
timeout "$SPEC_TIMEOUT" ./emptyartifacts >empty-run.out 2>empty-run.err; run_rc=$?
"$SASH" --extract emptyartifacts >empty-default.out 2>art.err; default_rc=$?
"$SASH" --extract emptyartifacts source >empty-explicit.out 2>art.err; explicit_rc=$?
[[ $compile_rc = 0 && $run_rc = 0 && $default_rc = 0 && $explicit_rc = 0 \
   && ! -s empty-run.out && ! -s empty-run.err \
   && ! -s empty-default.out && ! -s empty-explicit.out ]]; chk 109.8

# The same binary has no dependencies, so its manifest reads back empty too:
# both zero-length sections disappear at link time, and the artifact index
# (109.13) is what identifies the binary. --emit-ir renders the empty program.
"$SASH" --extract emptyartifacts manifest >empty-manifest.out 2>art.err; manifest_rc=$?
"$SASH" --emit-ir -c '' >empty-flag-ir.out 2>art.err; flag_rc=$?
[[ $manifest_rc = 0 && ! -s empty-manifest.out && $flag_rc = 0 ]] \
    && python3 "$ir_check" empty empty-flag-ir.out; chk jir.10

# 109.10 a valid ordinary ELF is not an empty sash program.
out=$("$SASH" --extract /bin/true source 2>art.err); source_rc=$?
err=$(<art.err)
out2=$("$SASH" --extract /bin/true manifest 2>art.err); manifest_rc=$?
err2=$(<art.err)
[[ $source_rc != 0 && $manifest_rc != 0 && -z $out && -z $out2 \
   && $err == *"no .sash_source section found"* \
   && $err2 == *"no .sash_manifest section found"* ]]; chk 109.10

timeout "${SPEC_COMPILE_TIMEOUT:-$SPEC_TIMEOUT}" "$SASH" -c '/bin/true' -o artifact-fixture >/dev/null 2>art.err
fixture_rc=$?
# Inspect or break a binary's `.sash_*` sections: `list BIN` prints their
# names, `kinds BIN` prints each name with its sh_type and sh_flags, `body
# BIN NAME` prints `.sash_NAME`, and `corrupt BIN NAME FAULT` writes
# artifact-broken with that section unreadable or not UTF-8.
artifact_tool() {
    python3 - "$@" <<'PY'
import struct
import sys
from pathlib import Path

mode, binary = sys.argv[1:3]
image = bytearray(Path(binary).read_bytes())
assert image[:6] == b"\x7fELF\x02\x01", "fixture must be little-endian ELF64"
shoff = struct.unpack_from("<Q", image, 40)[0]
shentsize, shnum, shstrndx = struct.unpack_from("<HHH", image, 58)
strings_header = shoff + shentsize * shstrndx
offset, size = struct.unpack_from("<QQ", image, strings_header + 24)
names = bytes(image[offset:offset + size])
headers = {}
for index in range(shnum):
    header = shoff + shentsize * index
    name_offset = struct.unpack_from("<I", image, header)[0]
    name = names[name_offset:].split(b"\0", 1)[0].decode()
    if name.startswith(".sash_"):
        headers[name] = header
if mode == "list":
    print(" ".join(sorted(headers)))
    sys.exit(0)
if mode == "kinds":
    for name in sorted(headers):
        sh_type, sh_flags = struct.unpack_from("<IQ", image, headers[name] + 4)
        print(name, sh_type, sh_flags)
    sys.exit(0)
section = sys.argv[3]
header = headers.get(".sash_" + section)
assert header is not None, "fixture is missing " + section
offset, size = struct.unpack_from("<QQ", image, header + 24)
if mode == "body":
    sys.stdout.write(image[offset:offset + size].decode())
    sys.exit(0)
assert mode == "corrupt" and size > 0, "fixture artifact must be nonempty"
fault = sys.argv[4]
if fault == "unreadable":
    struct.pack_into("<Q", image, header + 24, len(image) + 1)
elif fault == "utf8":
    image[offset] = 255
else:
    raise AssertionError("unknown fixture fault")
Path("artifact-broken").write_bytes(image)
PY
}

# A present but broken section is never an absent/empty artifact.
ok=1; checked=0
for section in source manifest; do
    artifact_tool corrupt artifact-fixture "$section" unreadable; patch_rc=$?
    out=$("$SASH" --extract artifact-broken "$section" 2>art.err); rc=$?
    err=$(<art.err)
    [[ $fixture_rc = 0 && $patch_rc = 0 && $rc != 0 && -z $out \
       && $err == *".sash_$section: unreadable:"* ]] || ok=0
    checked=$((checked + 1))
done
[[ $ok = 1 && $checked = 2 ]]; chk 109.11

ok=1; checked=0
for section in source manifest; do
    artifact_tool corrupt artifact-fixture "$section" utf8; patch_rc=$?
    out=$("$SASH" --extract artifact-broken "$section" 2>art.err); rc=$?
    err=$(<art.err)
    [[ $fixture_rc = 0 && $patch_rc = 0 && $rc != 0 && -z $out \
       && $err == *".sash_$section: invalid UTF-8:"* ]] || ok=0
    checked=$((checked + 1))
done
[[ $ok = 1 && $checked = 2 ]]; chk 109.12

# 109.13 a binary embeds its source and manifest plus the index naming them,
# and no IR, which came to dominate its size (journal 731). The empty
# program's binary keeps only the index: it is what lets 109.8 and jir.10
# read that binary's two absent sections as empty.
layout=$(artifact_tool list artifact-fixture); layout_rc=$?
named=$(artifact_tool body artifact-fixture artifacts); named_rc=$?
empty_layout=$(artifact_tool list emptyartifacts); empty_rc=$?
empty_named=$(artifact_tool body emptyartifacts artifacts); empty_named_rc=$?
[[ $fixture_rc = 0 && $layout_rc = 0 && $named_rc = 0 && $empty_rc = 0 \
   && $empty_named_rc = 0 \
   && $layout = ".sash_artifacts .sash_manifest .sash_source" \
   && $named = $'source\nmanifest' \
   && $empty_layout = .sash_artifacts && $empty_named = "$named" ]]; chk 109.13

# 109.14 extracting the IR is refused with the recipe in its place:
# --emit-ir on the extracted source, which recreates the IR byte for byte.
# (A --trace binary's source keeps its notes, which --emit-ir refuses.)
printf 'int n=3\nif (( n > 2 )) { echo big }\n' > ir.sash
"$SASH" ir.sash -o irbin >/dev/null 2>&1
out=$("$SASH" --extract irbin ir 2>art.err); ir_rc=$?
err=$(<art.err)
"$SASH" --emit-ir ir.sash >flag-ir.json 2>art.err; flag_rc=$?
"$SASH" --extract irbin source >ir.sash 2>>art.err; source_rc=$?
"$SASH" --emit-ir ir.sash >recreated-ir.json 2>>art.err; recreated_rc=$?
[[ $ir_rc != 0 && -z $out && $err == *"binaries do not embed IR"* \
   && $err == *"sash --emit-ir"* && $flag_rc = 0 && $source_rc = 0 \
   && $recreated_rc = 0 && ! -s art.err ]] \
    && cmp -s flag-ir.json recreated-ir.json; chk 109.14

# 109.15 a broken index is reported, never read as naming no artifact, so
# the empty program's two absent sections become errors rather than empty.
artifact_tool corrupt emptyartifacts artifacts unreadable; patch_rc=$?
ok=1; checked=0
for section in source manifest; do
    out=$("$SASH" --extract artifact-broken "$section" 2>art.err); rc=$?
    err=$(<art.err)
    [[ $rc != 0 && -z $out && $err == *".sash_artifacts: unreadable:"* ]] || ok=0
    checked=$((checked + 1))
done
[[ $patch_rc = 0 && $ok = 1 && $checked = 2 ]]; chk 109.15

# 109.16 each artifact is ordinary unallocated data, SHT_PROGBITS (1) with no
# flags, which readelf -p reads. As SHT_NOTE (7) without note headers, they
# read as corrupt notes to readelf -n and llvm-readelf --notes (journal 735).
kinds=$(artifact_tool kinds artifact-fixture); kinds_rc=$?
empty_kinds=$(artifact_tool kinds emptyartifacts); empty_kinds_rc=$?
[[ $fixture_rc = 0 && $kinds_rc = 0 && $empty_kinds_rc = 0 \
   && $kinds = $'.sash_artifacts 1 0\n.sash_manifest 1 0\n.sash_source 1 0' \
   && $empty_kinds = ".sash_artifacts 1 0" ]]; chk 109.16

# cli.27-29 `native_output_path`: with no `-o`, the binary is named from the
# input. The spec runner always passes `-o`, so all three branches here were
# never-run. `.sh` and `.bash` are stripped; anything else gains `.out`.
printf 'echo hi\n' > op1.sh
$SASH op1.sh >/dev/null 2>op.err; rc=$?
out=$([[ -x op1 ]] && ./op1)
[[ $rc = 0 && $out = "hi" && ! -e op1.sh.out ]]; chk cli.27

printf 'echo bee\n' > op2.bash
$SASH op2.bash >/dev/null 2>op.err; rc=$?
out=$([[ -x op2 ]] && ./op2)
[[ $rc = 0 && $out = "bee" ]]; chk cli.28

# no recognised suffix → `<input>.out`, so the input is never overwritten
printf 'echo enn\n' > op3
$SASH op3 >/dev/null 2>op.err; rc=$?
out=$([[ -x op3.out ]] && ./op3.out)
[[ $rc = 0 && $out = "enn" ]]; chk cli.29

# cli.30 the inline form with no `-o` is the `is_inline` branch → `a.out`
rm -f a.out
$SASH -c 'echo inline-out' >/dev/null 2>op.err; rc=$?
out=$([[ -x a.out ]] && ./a.out)
[[ $rc = 0 && $out = "inline-out" ]]; chk cli.30

# cli.31-32 an unreadable `--sysroot` image is a USAGE error, not a language
# one, and compilation does not start (DG, 2026-10-10). These used to assert
# one SB5011 per command head: an absent image yielded an empty listing, so
# every head in the program reported "not found" and the single real fault —
# a bad compiler argument — was buried under a diagnostic per line of the
# user's source, each blaming the wrong thing.
#
# These two prove nothing about the listing PARSER; they never did. The sq.*
# block below resolves against a real image, which is what covers it — and
# which now also exercises the cache priming this check performs.
#
# The five `grep -cE 'SB[0-9]{4}'` below used to spell the pattern as a bare
# `SB`, which made them nondeterministic: every one of these messages echoes
# the `--sysroot` path, the path is under this file's `mktemp -d`, and a
# mktemp suffix is ten random alphanumerics. On 2026-10-14 one came back as
# `/tmp/tmp.nkqYLkSBp3` and all five failed at once in c mode only — the
# count matched the DIRECTORY NAME, not a diagnostic. Roughly a 0.2% chance
# per sweep (9 positions x 1/62^2), and it is indistinguishable from a real
# regression. Match the full code shape; never a bare `SB`.
PATH=/bin $SASH --sysroot="$PWD/nosuch.squashfs" -c 'toolA
toolB' -o sq1 >/dev/null 2>sq.err; rc=$?
sr_err=$(cat sq.err)
[[ $rc != 0 && $(grep -cE 'SB[0-9]{4}' sq.err) = 0 && $sr_err == "sash: --sysroot="* && $sr_err == *nosuch.squashfs* ]]; chk cli.31

# A directory sysroot that is not there has the identical failure shape, so
# it reports the same way rather than SB5011 per head.
PATH=/bin $SASH --sysroot="$PWD/nosuchdir" -c 'toolA' -o sq2 >/dev/null 2>sq2.err; rc=$?
sr_err=$(cat sq2.err)
[[ $rc != 0 && $(grep -cE 'SB[0-9]{4}' sq2.err) = 0 && $sr_err == "sash: --sysroot="* && $sr_err == *nosuchdir* ]]; chk cli.32

# cli.40 a sysroot that EXISTS but is not a directory. Distinct from cli.32:
# `metadata` succeeds, so the fault is the kind rather than the lookup.
: > sr_plain_file
$SASH --sysroot="$PWD/sr_plain_file" -c 'toolA' -o sq3 >/dev/null 2>sq3.err; rc=$?
sr_err=$(cat sq3.err)
[[ $rc != 0 && $(grep -cE 'SB[0-9]{4}' sq3.err) = 0 && $sr_err == *"not a directory"* ]]; chk cli.40

# cli.41 the image reader needs `unsquashfs`, and its absence is reported as
# the missing tool rather than as an unreadable image — the two faults send a
# reader to different places. `Command::new` returns NotFound before the image
# is ever opened, so this does not depend on the path existing.
PATH=/nonexistent $SASH --sysroot="$PWD/absent.squashfs" -c 'toolA' -o sq4 >/dev/null 2>sq4.err; rc=$?
sr_err=$(cat sq4.err)
[[ $rc != 0 && $(grep -cE 'SB[0-9]{4}' sq4.err) = 0 && $sr_err == *"unsquashfs is not installed"* ]]; chk cli.41

# cli.42 the hazard case, and the reason this is a usage error at all: an
# image that is PRESENT but unreadable. An absent one is obvious; a corrupt
# one used to yield an empty listing, which answered every path lookup with a
# confident "not there" and buried the real fault under one SB5095 per
# command head. `unsquashfs` exits nonzero and its own words are reported.
: > corrupt.squashfs
$SASH --sysroot="$PWD/corrupt.squashfs" -c 'toolA' -o sq5 >/dev/null 2>sq5.err; rc=$?
sr_err=$(cat sq5.err)
[[ $rc != 0 && $(grep -cE 'SB[0-9]{4}' sq5.err) = 0 && $sr_err == "sash: --sysroot="*corrupt.squashfs* ]]; chk cli.42

# sq.1-15 the squashfs sysroot resolved against a REAL image.
#
# Every line of the `unsquashfs -lln` parser and the symlink follower was cold
# until this block existed — cli.31-32 exercise the switch, never the parse.
# Several checks below are the only record in the tree of a fact about
# `unsquashfs -lln` output format, so each one names which fact it holds.
#
# Do NOT add `PATH=/bin` to these: the compiler resolves `unsquashfs` through
# PATH, and restricting it makes every check pass for the wrong reason (an
# unreadable image, not a resolved one). Absolute heads do not consult PATH,
# so leaving it alone costs nothing.
#
# The fixture needs no root — mksquashfs's pseudo-file syntax supplies the
# device node, and chmod supplies every mode case.
mkdir -p sqtree/bin sqtree/usr/bin sqtree/usr/lib
cp /bin/true sqtree/bin/tool
cp /bin/true sqtree/usr/lib/libtool
ln -s bin/tool sqtree/rel
ln -s /bin/tool sqtree/abs
ln -s ../lib/libtool sqtree/usr/bin/updown
ln -s ../nowhere/gone sqtree/usr/bin/dangle
ln -s loop2 sqtree/loop1
ln -s loop1 sqtree/loop2
cp /bin/true sqtree/noexec && chmod 444 sqtree/noexec
cp /bin/true sqtree/setuid && chmod 4644 sqtree/setuid
cp /bin/true sqtree/setuid_exec && chmod 4755 sqtree/setuid_exec
cp /bin/true sqtree/sticky_exec && chmod 1755 sqtree/sticky_exec
cp /bin/true sqtree/setgid && chmod 2644 sqtree/setgid
cp /bin/true sqtree/setgid_exec && chmod 2755 sqtree/setgid_exec
cp /bin/true sqtree/sticky && chmod 1644 sqtree/sticky
printf 'dev d 755 0 0\ndev/zero c 666 0 0 1 5\n' > sq.pf
mksquashfs sqtree img.squashfs -no-progress -quiet -pf sq.pf >/dev/null 2>&1
SQ="$PWD/img.squashfs"

# sq.1 a plain regular executable inside the image resolves. This is the
#      check that proves the listing was parsed at all.
$SASH --sysroot="$SQ" -c '/bin/tool' -o sqa >/dev/null 2>sqa.err; rc=$?
[[ $rc = 0 && ! -s sqa.err ]]; chk sq.1

# sq.2 a relative symlink is followed, read against the link's own directory.
$SASH --sysroot="$SQ" -c '/rel' -o sqb >/dev/null 2>sqb.err; rc=$?
[[ $rc = 0 && ! -s sqb.err ]]; chk sq.2

# sq.3 an absolute symlink target is read from the image root, not the host's.
$SASH --sysroot="$SQ" -c '/abs' -o sqc >/dev/null 2>sqc.err; rc=$?
[[ $rc = 0 && ! -s sqc.err ]]; chk sq.3

# sq.4 `..` in a target is resolved before lookup. A squashfs listing holds
#      no `..` in any key, so an unnormalised join misses and reports the
#      program absent — a FALSE REJECT, and `../lib/x` is how real images
#      spell most cross-directory links. This check is that bug's gravestone.
$SASH --sysroot="$SQ" -c '/usr/bin/updown' -o sqd >/dev/null 2>sqd.err; rc=$?
[[ $rc = 0 && ! -s sqd.err ]]; chk sq.4

# sq.5 ...and normalising is not the same as accepting: a `..` target that
#      genuinely leads nowhere is still rejected. Without this, sq.4 would
#      also pass if the follower simply stopped checking.
$SASH --sysroot="$SQ" -c '/usr/bin/dangle' -o sqe >/dev/null 2>sqe.err; rc=$?
[[ $rc != 0 && $(<sqe.err) == *"SB5095"*"no such file"* ]]; chk sq.5

# sq.6 a symlink cycle is named as one. The hop limit is what keeps it from
#      hanging the compiler, and `PathMiss::LinkLoop` is why it does not
#      report "no such file" — the end of a loop is not an empty directory.
$SASH --sysroot="$SQ" -c '/loop1' -o sqf >/dev/null 2>sqf.err; rc=$?
[[ $rc != 0 && $(<sqf.err) == *"SB5095"*"its symlinks loop or chain past the kernel's 40-link limit"* ]]; chk sq.6

# sq.7 a directory is named as one.
$SASH --sysroot="$SQ" -c '/bin' -o sqg >/dev/null 2>sqg.err; rc=$?
[[ $rc != 0 && $(<sqg.err) == *"SB5095"*"it is a directory"* ]]; chk sq.7

# sq.8 a device node is rejected as not-a-regular-file — and its listing line
#      is the format fact that breaks naive parsing: the size column reads
#      `1,  5`, two whitespace-separated tokens where every other line has
#      one. A column-counting parser gets the path wrong for this line.
$SASH --sysroot="$SQ" -c '/dev/zero' -o sqh >/dev/null 2>sqh.err; rc=$?
[[ $rc != 0 && $(<sqh.err) == *"SB5095"*"it is not a regular file"* ]]; chk sq.8

# sq.9 a regular file with no execute bit is rejected, and the message quotes
#      the mode so the reader can see why.
$SASH --sysroot="$SQ" -c '/noexec' -o sqi >/dev/null 2>sqi.err; rc=$?
[[ $rc != 0 && $(<sqi.err) == *"SB5095"*"mode 0444 grants no execute"* ]]; chk sq.9

# sq.10 `-rwSr--r--`: an UPPERCASE S is setuid WITHOUT execute. The mode must
#       come out 4644, not 4744 — reading the character as an execute bit
#       here would wave through a file nothing can run. The setuid bit stays
#       in the mode the message quotes, as `ls` and `stat` would show it.
$SASH --sysroot="$SQ" -c '/setuid' -o sqj >/dev/null 2>sqj.err; rc=$?
[[ $rc != 0 && $(<sqj.err) == *"SB5095"*"mode 4644 grants no execute"* ]]; chk sq.10

# sq.11 `-rwsr-xr-x`: a LOWERCASE s is setuid WITH execute, so this resolves.
#       The pair sq.10/sq.11 is the whole reason `PERMISSIONS` reads the
#       character instead of testing it for `x`; testing for `x` would reject
#       every setuid binary in a real image.
$SASH --sysroot="$SQ" -c '/setuid_exec' -o sqk >/dev/null 2>sqk.err; rc=$?
[[ $rc = 0 && ! -s sqk.err ]]; chk sq.11

# sq.12 `-rwxr-xr-t`: a lowercase t is sticky WITH execute. Same rule, other
#       character, so a fix that special-cased only `s` would fail here.
$SASH --sysroot="$SQ" -c '/sticky_exec' -o sql >/dev/null 2>sql.err; rc=$?
[[ $rc = 0 && ! -s sql.err ]]; chk sq.12

# sq.13 a path simply not in the image.
$SASH --sysroot="$SQ" -c '/nosuch' -o sqm >/dev/null 2>sqm.err; rc=$?
[[ $rc != 0 && $(<sqm.err) == *"SB5095"*"no such file"* ]]; chk sq.13

# sq.14 two in-image commands in one compile. cli.31 makes this claim against
#       an EMPTY listing, where a broken cache would be invisible; here the
#       second lookup has to find something.
$SASH --sysroot="$SQ" -c '/bin/tool
/rel' -o sqn >/dev/null 2>sqn.err; rc=$?
[[ $rc = 0 && ! -s sqn.err ]]; chk sq.14

# sq.15 the manifest reports in-image paths. SB5095 exists so the manifest
#       cannot assert a dependency the compiler knows is unmeetable; this is
#       the other half — what it does assert comes from the image.
printf '/bin/tool\n/usr/bin/updown\n' > sqman.sash
out=$($SASH --sysroot="$SQ" --manifest sqman.sash 2>/dev/null); rc=$?
[[ $rc = 0 && $out == *"/bin/tool"* && $out == *"/usr/bin/updown"* ]]; chk sq.15

# sq.16-21 what a listing may hold (journal 739). The listing is parsed
# strictly: a line that is not an entry exactly as `unsquashfs -lln` prints
# one refuses the whole image, because a name or a symlink target holding a
# newline spells lines of its own. Names are found by position, so they may
# hold anything else. Each refusal refuses its image outright, so each gets
# an image of its own.

# sq.16 a name holding a newline refuses the image. The first tree's directory
#       path spells a whole entry line; the old parser listed `/fake` from it,
#       a program the image does not hold. The second name is innocent and is
#       refused all the same: no text after a name's newline is trusted.
mkdir -p "sqforge/x"$'\n'"-rwxr-xr-x 0/0 10 2024-01-01 00:00 squashfs-root/fake"
mkdir sqnlname && cp /bin/true sqnlname/$'a\nb'
ok=1
for img in sqforge sqnlname; do
    case $img in
        sqforge) rest='-rwxr-xr-x 0' ;;
        sqnlname) rest='b' ;;
    esac
    mksquashfs $img $img.squashfs -no-progress -quiet >/dev/null
    $SASH --sysroot="$PWD/$img.squashfs" -c '/fake' -o sqp >/dev/null 2>sqp.err; rc=$?
    [[ $rc != 0 && ! -e sqp && $(<sqp.err) = "sash: --sysroot=$PWD/$img.squashfs: line 3 of its listing is not an entry as \`unsquashfs -lln\` prints one — a name holding a newline splits its entry across lines: '$rest'" ]] || ok=0
done
[[ $ok = 1 ]]; chk sq.16

# sq.17 a symlink's target is found by its length, the size column, so a
#       newline in the target leaves its line shorter than the listing says.
mkdir sqnltarget && cp /bin/true sqnltarget/tool && ln -s $'tool\nx' sqnltarget/lnk
mksquashfs sqnltarget sqnltarget.squashfs -no-progress -quiet >/dev/null
$SASH --sysroot="$PWD/sqnltarget.squashfs" -c '/tool' -o sqq >/dev/null 2>sqq.err; rc=$?
[[ $rc != 0 && ! -e sqq && $(<sqq.err) == "sash: --sysroot=$PWD/sqnltarget.squashfs: line 2 of its listing is a symlink whose target is not the length the listing gives it — a name or target holding a newline or NUL: 'lrwxrwxrwx "*" squashfs-root/lnk -> tool'" ]]; chk sq.17

# sq.18 ...and a target holding `->` refuses it too: fitting a newline's
#       shorter line to the length could otherwise put the true ` -> ` inside
#       the target.
mkdir sqarrow && cp /bin/true sqarrow/tool && ln -s 'tool -> x' sqarrow/lnk
mksquashfs sqarrow sqarrow.squashfs -no-progress -quiet >/dev/null
$SASH --sysroot="$PWD/sqarrow.squashfs" -c '/tool' -o sqr >/dev/null 2>sqr.err; rc=$?
[[ $rc != 0 && ! -e sqr && $(<sqr.err) == "sash: --sysroot=$PWD/sqarrow.squashfs: line 2 of its listing is a symlink whose target holds \`->\`, which a listing cannot tell apart from a name holding a newline: 'lrwxrwxrwx "*" squashfs-root/lnk -> tool -> x'" ]]; chk sq.18

# sq.19 a name may hold a space or ` -> `: a symlink's name is what precedes
#       its target's length, not what precedes the first arrow. A symlink
#       NAMED `tool2 -> nothing` used to read as a link from `tool2`, which
#       replaced the real program's entry, so neither resolved.
mkdir -p sqnames/bin
cp /bin/true sqnames/bin/tool2
ln -s tool2 'sqnames/bin/tool2 -> nothing'
cp /bin/true 'sqnames/bin/a -> b'
cp /bin/true 'sqnames/bin/my tool'
mksquashfs sqnames sqnames.squashfs -no-progress -quiet >/dev/null
printf '%s\n' /bin/tool2 "'/bin/tool2 -> nothing'" "'/bin/a -> b'" "'/bin/my tool'" > sqnames.sash
out=$($SASH --sysroot="$PWD/sqnames.squashfs" --manifest sqnames.sash 2>sqs.err); rc=$?
[[ $rc = 0 && ! -s sqs.err \
   && $out = $'/bin/a -> b\n/bin/my tool\n/bin/tool2\n/bin/tool2 -> nothing' ]]; chk sq.19

# sq.20 every other node type a listing prints parses, and none is a program:
#       block devices, one with a three-digit major that widens its size
#       column, a FIFO, and a socket whose mode grants execute (sq.8 is the
#       character device).
mkdir sqnodes
printf '%s\n' 'dev d 755 0 0' 'dev/blk b 660 0 6 8 0' 'dev/big b 660 0 6 259 0' \
    'dev/fifo i 644 0 0 f' 'dev/sock i 755 0 0 s' > sqnodes.pf
mksquashfs sqnodes sqnodes.squashfs -no-progress -quiet -pf sqnodes.pf >/dev/null
printf '%s\n' /dev/blk /dev/big /dev/fifo /dev/sock > sqnodes.sash
$SASH --sysroot="$PWD/sqnodes.squashfs" --manifest sqnodes.sash >sqt.out 2>sqt.err; rc=$?
expected=() n=0
for node in blk big fifo sock; do
    expected+=("sqnodes.sash:$((++n)):1: error [SB5095] command path '/dev/$node' is not an executable program — it is not a regular file")
done
[[ $rc != 0 && ! -s sqt.out && $(<sqt.err) = "$(printf '%s\n' "${expected[@]}")" ]]; chk sq.20

# sq.21 the group and other positions read their special bits as sq.10-12
#       read the owner's: `S` (setgid without execute) and `T` (sticky
#       without execute) refuse, and `s` resolves.
$SASH --sysroot="$SQ" -c '/setgid
/setgid_exec
/sticky' -o squ >/dev/null 2>squ.err; rc=$?
[[ $rc != 0 && ! -e squ && $(<squ.err) = "-c:1:1: error [SB5095] command path '/setgid' is not an executable program — mode 2644 grants no execute permission
-c:3:1: error [SB5095] command path '/sticky' is not an executable program — mode 1644 grants no execute permission" ]]; chk sq.21

# sq.22-29 one resolver for an image and a directory sysroot, and it is the
# kernel's (journal 739): a symlink is followed inside the root, an absolute
# target names the root's own path, `..` is taken physically and stops at the
# root, and a chain may be 40 links long (MAXSYMLINKS). Each check runs
# against both roots, built from one tree. The old resolvers disagreed with
# each other and with the kernel.
mkdir -p sq2tree/usr/bin sq2tree/usr/sbin sq2tree/a/b/c sq2tree/esc \
    sq2tree/bad$'\xff' sq2host
cp /bin/true sq2tree/usr/bin/onlyhere
cp /bin/true sq2tree/usr/sbin/onlysbin
ln -s usr/bin sq2tree/bin
ln -s /usr/sbin sq2tree/sbin
ln -s /usr/bin/onlyhere sq2tree/usr/bin/final
ln -s ../../../../usr/bin/onlyhere sq2tree/usr/bin/up
cp /bin/true sq2tree/a/b/tool
printf 'decoy\n' > sq2tree/tool
ln -s a/b/c sq2tree/lnk
ln -s lnk/../tool sq2tree/phys
ln -s usr/bin/ sq2tree/ub
ln -s /usr/bin/ sq2tree/uba
ln -s usr/bin// sq2tree/ub2
cp /bin/true sq2tree/usr/bin/tool2
ln -s tool2/ sq2tree/usr/bin/slashed
cp /bin/true sq2tree/bad$'\xff'/tool
ln -s /bad$'\xff'/tool sq2tree/usr/bin/viabad
cp /bin/true sq2host/tool
cp /bin/true sq2host/sq24tool
ln -s "$PWD/sq2host/tool" sq2tree/esc/hostlink
ln -s "$PWD/sq2host" sq2tree/hostbin
cp /bin/true sq2tree/c0
for ((i = 1; i <= 41; i++)); do ln -s c$((i - 1)) sq2tree/c$i; done
mksquashfs sq2tree sq2.squashfs -no-progress -quiet >/dev/null
sq2roots=("$PWD/sq2.squashfs" "$PWD/sq2tree")

# sq.22 a link leads within the root, relative or absolute, to a directory or
#       to the program itself. The image resolver lost both links to a
#       directory, and a directory sysroot followed each absolute one onto
#       the host.
printf '%s\n' /bin/onlyhere /sbin/onlysbin /usr/bin/final > sq22.sash
ok=1
for root in "${sq2roots[@]}"; do
    out=$($SASH --sysroot="$root" --manifest sq22.sash 2>sqv.err); rc=$?
    [[ $rc = 0 && ! -s sqv.err && $out = $'/bin/onlyhere\n/sbin/onlysbin\n/usr/bin/final' ]] || ok=0
done
[[ $ok = 1 ]]; chk sq.22

# sq.23 a PATH search in a root takes the first PATH directory holding the
#       program, through the root's own links, and lists the program there.
#       The image resolver could not see through `/bin`, and listed a later
#       PATH directory's `/usr/bin/onlyhere`.
ok=1
for root in "${sq2roots[@]}"; do
    out=$(PATH="/bin:$PATH" $SASH --sysroot="$root" -c 'onlyhere' --manifest 2>sqw.err); rc=$?
    [[ $rc = 0 && ! -s sqw.err && $out = /bin/onlyhere ]] || ok=0
done
[[ $ok = 1 ]]; chk sq.23

# sq.24 nothing leads out of the root: a link to a host path, and a PATH
#       directory that is one, are read inside it, where neither program is.
#       A directory sysroot used to follow both onto the host and list a
#       program the target does not have.
ok=1
for root in "${sq2roots[@]}"; do
    $SASH --sysroot="$root" -c '/esc/hostlink' --manifest >sqx.out 2>sqx.err; rc=$?
    [[ $rc != 0 && ! -s sqx.out && $(<sqx.err) = "-c:1:1: error [SB5095] command path '/esc/hostlink' is not an executable program — no such file" ]] || ok=0
    PATH="/hostbin:$PATH" $SASH --sysroot="$root" -c 'sq24tool' --manifest >sqx.out 2>sqx.err; rc=$?
    [[ $rc != 0 && ! -s sqx.out && $(<sqx.err) = "-c:1:1: error [SB5011] command 'sq24tool' not found — use an absolute path or a command on PATH, or define it as a function" ]] || ok=0
done
[[ $ok = 1 ]]; chk sq.24

# sq.25 `..` stops at the root, as at a chroot's: a target climbing past it
#       continues from the root's own top. A directory sysroot used to climb
#       out onto the host.
ok=1
for root in "${sq2roots[@]}"; do
    out=$($SASH --sysroot="$root" -c '/usr/bin/up' --manifest 2>sqy.err); rc=$?
    [[ $rc = 0 && ! -s sqy.err && $out = /usr/bin/up ]] || ok=0
done
[[ $ok = 1 ]]; chk sq.25

# sq.26 `..` after a link is taken from where the link leads, not from the
#       text: `/phys` is `lnk/../tool` and `lnk` is `a/b/c`, so it names
#       `/a/b/tool`. Read as text it names `/tool`, a decoy nothing can run,
#       which is what the image resolver refused it as.
ok=1
for root in "${sq2roots[@]}"; do
    out=$($SASH --sysroot="$root" -c '/phys' --manifest 2>sqz.err); rc=$?
    [[ $rc = 0 && ! -s sqz.err && $out = /phys ]] || ok=0
done
[[ $ok = 1 ]]; chk sq.26

# sq.27 a target ending in `/` names a directory: a link to one resolves
#       however its slashes fall, and a link to a program written with one
#       does not, since a program is not a directory. The image resolver
#       looked the slash up as part of a name and lost all three directories;
#       a directory sysroot followed the absolute one onto the host. "no such
#       file" is how every root reports the kernel's ENOTDIR.
printf '%s\n' /ub/onlyhere /uba/onlyhere /ub2/onlyhere > sq27.sash
ok=1
for root in "${sq2roots[@]}"; do
    out=$($SASH --sysroot="$root" --manifest sq27.sash 2>sqaa.err); rc=$?
    [[ $rc = 0 && ! -s sqaa.err && $out = $'/ub/onlyhere\n/ub2/onlyhere\n/uba/onlyhere' ]] || ok=0
    $SASH --sysroot="$root" -c '/usr/bin/slashed' --manifest >sqaa.out 2>sqaa.err; rc=$?
    [[ $rc != 0 && ! -s sqaa.out && $(<sqaa.err) = "-c:1:1: error [SB5095] command path '/usr/bin/slashed' is not an executable program — no such file" ]] || ok=0
done
[[ $ok = 1 ]]; chk sq.27

# sq.28 a chain of 40 links resolves and one of 41 does not, in an image, a
#       directory sysroot and on the host alike: the kernel's MAXSYMLINKS.
#       The image resolver stopped short of 40. A 41-link chain ends, so the
#       refusal must not say it does not; the kernel's ELOOP cannot tell it
#       from a loop, and the clause is true of both.
ok=1
for root in "${sq2roots[@]}" host; do
    case $root in
        host) at=$(pwd -P)/sq2tree sysroot=() ;;
        *) at= sysroot=(--sysroot="$root") ;;
    esac
    $SASH "${sysroot[@]}" -c "$at/c40
$at/c41" --manifest >sqab.out 2>sqab.err; rc=$?
    [[ $rc != 0 && ! -s sqab.out && $(<sqab.err) = "-c:2:1: error [SB5095] command path '$at/c41' is not an executable program — its symlinks loop or chain past the kernel's 40-link limit" ]] || ok=0
done
[[ $ok = 1 ]]; chk sq.28

# sq.29 a name that is not UTF-8 is listed and followed like any other: a
#       link through the directory `/bad\xff` resolves, and the manifest lists
#       the path the program runs. A directory sysroot used to follow the
#       absolute link onto the host.
ok=1
for root in "${sq2roots[@]}"; do
    out=$($SASH --sysroot="$root" -c '/usr/bin/viabad' --manifest 2>sqac.err); rc=$?
    [[ $rc = 0 && ! -s sqac.err && $out = /usr/bin/viabad ]] || ok=0
done
[[ $ok = 1 ]]; chk sq.29

# sq.30 a relative image operand may start with `-`. `unsquashfs` reads every
#       argument before the image as an option, and used to refuse this one
#       as a syntax error.
cp sq2.squashfs ./-sq2.squashfs
out=$($SASH --sysroot=-sq2.squashfs -c '/bin/onlyhere' --manifest 2>sqad.err); rc=$?
[[ $rc = 0 && ! -s sqad.err && $out = /bin/onlyhere ]]; chk sq.30

# cli.33-36 the `K` and `G` multipliers. cli.23 covers `M`, which is the only
# suffix any spec had ever spelled. Accepting the suffix is not the claim
# worth making — that a stuck multiplier of 1 would also satisfy — so each
# size is paired with an operand that overflows `usize` *only after* scaling:
# the bare number compiles, the suffixed one is rejected. That is the
# multiplication itself, observed.
$SASH --heap-size=4K u.sash -o h5 >/dev/null 2>&1; rc=$?
[[ $rc = 0 && -e h5 ]]; chk cli.33
$SASH --heap-size=99999999999999999 u.sash -o h6 >/dev/null 2>&1; rc=$?
err=$($SASH --heap-size=99999999999999999K u.sash -o h7 2>&1 >/dev/null); rc2=$?
[[ $rc = 0 && $rc2 != 0 && $err == *"expected a positive size"* && ! -e h7 ]]; chk cli.34

$SASH --heap-size=1G u.sash -o h8 >/dev/null 2>&1; rc=$?
[[ $rc = 0 && -e h8 ]]; chk cli.35
$SASH --heap-size=99999999999 u.sash -o h9 >/dev/null 2>&1; rc=$?
err=$($SASH --heap-size=99999999999G u.sash -o h10 2>&1 >/dev/null); rc2=$?
[[ $rc = 0 && $rc2 != 0 && $err == *"expected a positive size"* && ! -e h10 ]]; chk cli.36

# cli.37 --extract of a path that cannot be read at all. cli.4 covers a file
# that exists but carries no section; this is the earlier failure, where the
# read itself fails, and it has to name the path and the OS reason rather
# than report the file as sectionless.
err=$($SASH --extract ./no-such-binary source 2>&1 >/dev/null); rc=$?
[[ $rc != 0 && $err == *"./no-such-binary"* && $err == *"No such file"* ]]; chk cli.37

# cli.38 a flag with neither a script operand nor `-c` is a usage error.
# cli.11-12 cover the no-argument and --extract-misuse spellings; this is the
# third caller of USAGE, reached only when flags parsed cleanly and left
# nothing to compile.
err=$($SASH --no-taint 2>&1 >/dev/null); rc=$?
[[ $rc != 0 && $err == *"Usage: sash"* ]]; chk cli.38

# cli.39 a named script that cannot be read. The diagnostic is the compiler's
# own, not a panic: an unreadable input is an ordinary user mistake and has to
# name the path and the reason.
err=$($SASH ./no-such-script.sash -o ns.out 2>&1 >/dev/null); rc=$?
[[ $rc != 0 && $err == *"./no-such-script.sash"* && $err == *"No such file"* && ! -e ns.out ]]; chk cli.39

# Integer arithmetic conditions must not stringify their result to test it.
out=$("$SASH" --emit-c -c 'int x=1
if (( x+=10, x>0 )) { echo yes }' 2>c.err); rc=$?
err=$(<c.err)
c_body=${out#*'int main('}
[[ $rc = 0 && -z $err && $out == *'int main('* \
   && $c_body != *'sash_itoa('* && $c_body != *'sash_atoi('* ]]; chk arithslot.1

# Real boundaries still convert: attest parses captured text, echo formats x.
out=$("$SASH" --emit-c -c 's=$(/bin/echo 12)
attest s ((x=s))
if (( x+=10, x>0 )) { echo yes }
echo $x' 2>c.err); rc=$?
err=$(<c.err)
c_body=${out#*'int main('}
itoa_calls=$(grep -o 'sash_itoa(' <<< "$c_body" | wc -l)
atoi_calls=$(grep -o 'sash_atoi(' <<< "$c_body" | wc -l)
[[ $rc = 0 && -z $err && $out == *'int main('* \
   && $itoa_calls = 1 && $atoi_calls = 1 ]]; chk arithslot.2

out=$("$SASH" --emit-c -c 'array a=(red blue)
for x in @a { echo $x }' 2>c.err); rc=$?
err=$(<c.err)
c_body=${out#*'int main('}
[[ $rc = 0 && -z $err && $out == *'int main('* \
   && $c_body == *'i64 __ai'* && $c_body != *'sash_itoa('* \
   && $c_body != *'sash_atoi('* ]]; chk loopint.6

out=$("$SASH" --emit-c -c 'map m=([k]=red [j]=blue)
for x in @m { echo $x }
for k in $(keys m) { echo $k }' 2>c.err); rc=$?
err=$(<c.err)
c_body=${out#*'int main('}
[[ $rc = 0 && -z $err && $out == *'int main('* \
   && $c_body == *'i64 __ai'* && $c_body != *'sash_itoa('* \
   && $c_body != *'sash_atoi('* ]]; chk loopint.7

out=$("$SASH" --emit-c -c 'for x in $(argv 1) {
    attest x [[ -n $x ]]
    echo $x
}' 2>c.err); rc=$?
err=$(<c.err)
c_body=${out#*'int main('}
[[ $rc = 0 && -z $err && $out == *'int main('* \
   && $c_body == *'i64 __fi'* && $c_body == *'i64 __argc'* \
   && $c_body != *'sash_itoa('* && $c_body != *'sash_atoi('* ]]; chk loopint.8

# The shared C intrinsic emitter formats only at a string boundary.
out=$("$SASH" --emit-c -c 'int reaped=$(wait)
int ws=$(waitstatus)
int p=$(getpid)
int pp=$(getppid)
int es=$(epochseconds)
int r=$(random)
int ac=$(argc)
int sn=$(signum)
if (( p > 0 && pp > 0 && es > 0 && r >= 0 && ac > 0 && sn == 0 && reaped <= 0 && ws != 0 )) { : }' 2>c.err); rc=$?
err=$(<c.err)
c_body=${out#*'int main('}
[[ $rc = 0 && -z $err && $out == *'int main('* \
   && $c_body != *'sash_itoa('* && $c_body != *'sash_atoi('* ]]; chk loopint.9

# A present but non-executable reader is not a missing installation.
mkdir denied-reader
: > denied-reader/unsquashfs
chmod 644 denied-reader/unsquashfs
PATH="$PWD/denied-reader" $SASH --sysroot="$PWD/denied.squashfs" -c 'echo yes' \
    >denied.out 2>denied.err; rc=$?
sr_err=$(<denied.err)
[[ $rc != 0 && ! -s denied.out \
   && $sr_err == *'could not run unsquashfs: Permission denied'* \
   && $sr_err != *SB[0-9][0-9][0-9][0-9]* ]]; chk cli.43

# Host metadata must distinguish a symlink loop just as the image reader does.
ln -s host-loop-b host-loop-a
ln -s host-loop-a host-loop-b
$SASH -c "$PWD/host-loop-a" >host-loop.out 2>host-loop.err; rc=$?
sr_err=$(<host-loop.err)
[[ $rc != 0 && ! -s host-loop.out && $sr_err == *SB5095* \
   && $sr_err == *"its symlinks loop or chain past the kernel's 40-link limit"* ]]; chk cli.44

# Native target, archive and linker selection; filenames remain single operands.
native_host=$(uname -m)
case $native_host in
    x86_64) native_other=aarch64; foreign_machine=183 ;;
    aarch64) native_other=x86_64; foreign_machine=62 ;;
    *) echo "unsupported compiler host: $native_host" >&3; exit 1 ;;
esac
mkdir 'native tools' 'native lib' 'native output'
cp "$SASH_RT_LIB" 'native lib/runtime.a'
cat > 'native tools/linker' <<'SH'
#!/bin/sh
printf '%s\n' "$@" > native.argv
cp "$3" native-input.o || exit
exec ld "$@"
SH
chmod +x 'native tools/linker'
"$SASH" --target="$native_host" --runtime-lib='native lib/runtime.a' \
    --linker="$PWD/native tools/linker" -c 'echo selected' -o 'native output/program' \
    >native.out 2>native.err; rc=$?
native_args=()
[[ ! -f native.argv ]] || mapfile -t native_args < native.argv
out=$('native output/program' 2>/dev/null)
[[ $rc = 0 && $out = selected && ! -s native.err \
   && ${#native_args[@]} = 9 && ${native_args[0]} = -o \
   && ${native_args[1]} = 'native output/program' \
   && ${native_args[3]} = "$(realpath 'native lib/runtime.a')" \
   && ${native_args[4]} = -static && ${native_args[5]} = --gc-sections \
   && ${native_args[6]} = -z && ${native_args[7]} = noexecstack \
   && ${native_args[8]} = --strip-debug \
   && ! -e ${native_args[2]} \
   && $("$SASH" --extract 'native output/program') = 'echo selected' ]]; chk cli.46

ok=1
for target in arm x86 aarch64-unknown-linux-gnu bogus; do
    "$SASH" --target="$target" -c 'echo no' -o unsupported >native.out 2>native.err; rc=$?
    [[ $rc = 1 && ! -s native.out && ! -e unsupported \
       && $(<native.err) == *"unsupported target (expected aarch64 or x86_64)"* ]] || ok=0
done
[[ $ok = 1 ]]; chk cli.47

"$SASH" --target="$native_other" -c 'echo no' -o missing-runtime >native.out 2>native.err; rc=$?
[[ $rc = 1 && ! -s native.out && ! -e missing-runtime \
   && $(<native.err) == *'cross-compilation requires --runtime-lib=FILE'* ]]; chk cli.48

"$SASH" --target="$native_other" --runtime-lib="$SASH_RT_LIB" -c 'echo no' \
    -o missing-linker >native.out 2>native.err; rc=$?
[[ $rc = 1 && ! -s native.out && ! -e missing-linker \
   && $(<native.err) == *'cross-compilation requires --linker=PROGRAM'* ]]; chk cli.49

ok=1
for option in --target= --runtime-lib= --linker=; do
    "$SASH" "$option" -c 'echo no' -o empty-option >native.out 2>native.err; rc=$?
    [[ $rc = 1 && ! -s native.out && ! -e empty-option \
       && $(<native.err) == *"$option needs a nonempty value"* ]] || ok=0
done
[[ $ok = 1 ]]; chk cli.50

ok=1
for option in "--target=$native_host" "--runtime-lib=$SASH_RT_LIB" --linker=ld; do
    "$SASH" "$option" "$option" -c 'echo no' -o duplicate-option >native.out 2>native.err; rc=$?
    [[ $rc = 1 && ! -s native.out && ! -e duplicate-option \
       && $(<native.err) == *'may only be supplied once'* ]] || ok=0
done
[[ $ok = 1 ]]; chk cli.51

ok=1
for option in "--target=$native_host" "--runtime-lib=$SASH_RT_LIB" --linker=ld; do
    for mode in --emit-c --emit-ir --manifest; do
        "$SASH" "$mode" "$option" -c 'echo no' >native.out 2>native.err; rc=$?
        [[ $rc = 1 && ! -s native.out \
           && $(<native.err) == *"$option is native-only and cannot be used with $mode"* ]] || ok=0
    done
    "$SASH" --extract mybin source "$option" >native.out 2>native.err; rc=$?
    [[ $rc = 1 && ! -s native.out \
       && $(<native.err) == *"$option is native-only and cannot be used with --extract"* ]] || ok=0
done
[[ $ok = 1 ]]; chk cli.52

# An option-looking output or extraction filename is not a native option:
# an option's operand is the next argument, taken verbatim.
"$SASH" --emit-ir -o --target=aarch64 -c 'echo operand' >native.out 2>native.err; rc=$?
ok=0
[[ $rc = 0 && $(<native.out) = 'sash: -c -> --target=aarch64 (JSON IR)' \
   && ! -s native.err && $(head -c1 ./--target=aarch64) = '{' ]] && ok=1
rm -f ./--target=aarch64
"$SASH" --extract mybin source -o --target=aarch64 >native.out 2>native.err; rc=$?
[[ $rc = 0 && $(<native.out) = 'sash: mybin -> --target=aarch64 (embedded source)' \
   && ! -s native.err && $(<./--target=aarch64) = 'echo hello' ]] || ok=0
cp mybin ./--target=aarch64
"$SASH" --extract --target=aarch64 source >native.out 2>native.err; rc=$?
[[ $ok = 1 && $rc = 0 && $(<native.out) = 'echo hello' && ! -s native.err ]]; chk cli.53

# cli.82-cli.89 one invocation takes one output mode, one input and at most
# one of each operand or value option (DG, 2026-12-25). A second mode used to
# lose to a fixed precedence, a repeated -o, -c, --sysroot= or --heap-size=
# kept one value silently, and anything after `--extract BINARY [SECTION]`
# was dropped.

# cli.82 a second output mode is refused in either order, naming the second
ok=1
for first in --emit-c --emit-ir --manifest; do
    for second in --emit-c --emit-ir --manifest; do
        [[ $first = "$second" ]] && continue
        "$SASH" "$first" "$second" -c 'echo no' >mode.out 2>mode.err; rc=$?
        [[ $rc = 1 && ! -s mode.out \
           && $(<mode.err) = "sash: $second cannot be used with $first" ]] || ok=0
    done
done
[[ $ok = 1 ]]; chk cli.82

# cli.83 ...and so is the same mode twice
ok=1
for mode in --emit-c --emit-ir --manifest; do
    "$SASH" "$mode" "$mode" -c 'echo no' >mode.out 2>mode.err; rc=$?
    [[ $rc = 1 && ! -s mode.out \
       && $(<mode.err) = "sash: $mode may only be supplied once" ]] || ok=0
done
[[ $ok = 1 ]]; chk cli.83

# cli.84 extraction is one of the modes: it takes no compile mode, a compile
# mode takes no misplaced --extract, and --extract is not given twice
ok=1
for mode in --emit-c --emit-ir --manifest; do
    "$SASH" --extract mybin "$mode" >mode.out 2>mode.err; rc=$?
    [[ $rc = 1 && ! -s mode.out \
       && $(<mode.err) = "sash: $mode cannot be used with --extract" ]] || ok=0
    "$SASH" "$mode" --extract -c 'echo no' >mode.out 2>mode.err; rc=$?
    [[ $rc = 1 && ! -s mode.out \
       && $(<mode.err) = "sash: --extract cannot be used with $mode" ]] || ok=0
done
"$SASH" --extract mybin source --extract >mode.out 2>mode.err; rc=$?
[[ $ok = 1 && $rc = 1 && ! -s mode.out \
   && $(<mode.err) = 'sash: --extract may only be supplied once' ]]; chk cli.84

# cli.85 a compile option after the section is refused, not ignored (-o
# applies to extraction too: cli.91)
ok=1
for spelling in --no-taint --no-taint-cst --sysroot=/ --heap-size=1M -c; do
    case $spelling in
        -c) extra=(-c 'echo no') ;;
        *) extra=("$spelling") ;;
    esac
    "$SASH" --extract mybin source "${extra[@]}" >ex.out 2>ex.err; rc=$?
    [[ $rc = 1 && ! -s ex.out \
       && $(<ex.err) = "sash: $spelling cannot be used with --extract" ]] || ok=0
done
[[ $ok = 1 ]]; chk cli.85

# cli.86 ...an unknown option there is unrecognized, as anywhere else, and a
# second operand is refused rather than dropped
"$SASH" --extract mybin source --bogus >ex.out 2>ex.err; rc=$?
ok=0
[[ $rc = 1 && ! -s ex.out \
   && $(head -1 ex.err) = "sash: unrecognized option '--bogus'" ]] && ok=1
"$SASH" --extract mybin source extra >ex.out 2>ex.err; rc=$?
[[ $ok = 1 && $rc = 1 && ! -s ex.out \
   && $(head -1 ex.err) = "sash: --extract: unexpected operand 'extra'" ]]; chk cli.86

# cli.87 -o and -c are each given at most once; the last used to win
"$SASH" -c 'echo no' -o first-out -o second-out >op.out 2>op.err; rc=$?
ok=0
[[ $rc = 1 && ! -s op.out && ! -e first-out && ! -e second-out \
   && $(<op.err) = 'sash: -o may only be supplied once' ]] && ok=1
"$SASH" -c 'echo no' -c 'echo yes' -o twice-c >op.out 2>op.err; rc=$?
[[ $ok = 1 && $rc = 1 && ! -s op.out && ! -e twice-c \
   && $(<op.err) = 'sash: -c may only be supplied once' ]]; chk cli.87

# cli.88 exactly one input: a second script, or a script beside -c, is
# refused. Beside -c the inline text used to compile under the file's name,
# so its diagnostics blamed a file that was never read.
printf 'echo one\n' > one.sash
"$SASH" one.sash extra.sash -o two-inputs >op.out 2>op.err; rc=$?
ok=0
[[ $rc = 1 && ! -s op.out && ! -e two-inputs \
   && $(head -1 op.err) = "sash: unexpected operand 'extra.sash'" ]] && ok=1
"$SASH" -c 'x=$HOME' one.sash -o inline-and-file >op.out 2>op.err; rc=$?
[[ $ok = 1 && $rc = 1 && ! -s op.out && ! -e inline-and-file \
   && $(head -1 op.err) = "sash: unexpected operand 'one.sash'" \
   && $(grep -cE 'SB[0-9]{4}' op.err) = 0 ]]; chk cli.88

# cli.89 a value option is given at most once. --sysroot= was checked at its
# first value and applied at its last, so a bad root surfaced as a command
# missing from the source; --heap-size= kept its last value silently.
ok=1
for roots in '/ /nonexistent' '/nonexistent /'; do
    read -r first second <<< "$roots"
    "$SASH" --sysroot="$first" --sysroot="$second" -c '/bin/true' -o two-roots \
        >op.out 2>op.err; rc=$?
    [[ $rc = 1 && ! -s op.out && ! -e two-roots \
       && $(<op.err) = 'sash: --sysroot= may only be supplied once' ]] || ok=0
done
"$SASH" --heap-size=1K --heap-size=64M -c 'echo no' -o two-heaps >op.out 2>op.err; rc=$?
[[ $ok = 1 && $rc = 1 && ! -s op.out && ! -e two-heaps \
   && $(<op.err) = 'sash: --heap-size= may only be supplied once' ]]; chk cli.89

# cli.90-cli.114 every argument is used as written or refused by name, never
# silently ignored (DG, 2026-12-25), and standard output follows DD133. Text
# -o used to be accepted and dropped, `-` and `--` were not understood, an
# output could overwrite its own input, and a failed write panicked.

# cli.90 a text mode honours -o: the file holds exactly what standard output
# would have, and standard output carries only the completion line. `-o -`
# names standard output itself.
ok=1
for mode in --emit-ir --emit-c --manifest; do
    case $mode in
        --emit-ir) kind='JSON IR' ;;
        --emit-c) kind='C source' ;;
        --manifest) kind=manifest ;;
    esac
    "$SASH" "$mode" -c '/bin/echo hi' >text.want 2>text.err || ok=0
    rm -f text.got
    "$SASH" "$mode" -c '/bin/echo hi' -o text.got >text.out 2>text.err; rc=$?
    [[ $rc = 0 && ! -s text.err && $(<text.out) = "sash: -c -> text.got ($kind)" \
       && -s text.want ]] && cmp -s text.want text.got || ok=0
    "$SASH" "$mode" -c '/bin/echo hi' -o - >text.dash 2>text.err; rc=$?
    [[ $rc = 0 && ! -s text.err ]] && cmp -s text.want text.dash || ok=0
done
[[ $ok = 1 ]]; chk cli.90

# cli.91 extraction honours -o the same way, for either section and from
# standard input; it used to refuse -o outright
ok=1
"$SASH" --extract mybin -o ex.src >ex.out 2>ex.err; rc=$?
[[ $rc = 0 && ! -s ex.err && $(<ex.out) = 'sash: mybin -> ex.src (embedded source)' \
   && $(<ex.src) = 'echo hello' ]] || ok=0
"$SASH" --extract mybin manifest -o ex.man >ex.out 2>ex.err; rc=$?
[[ $rc = 0 && ! -s ex.err \
   && $(<ex.out) = 'sash: mybin -> ex.man (embedded manifest)' && -f ex.man ]] || ok=0
"$SASH" --extract mybin -o - >ex.out 2>ex.err; rc=$?
[[ $rc = 0 && ! -s ex.err && $(<ex.out) = 'echo hello' ]] || ok=0
"$SASH" --extract - -o ex.stdin <mybin >ex.out 2>ex.err; rc=$?
[[ $ok = 1 && $rc = 0 && ! -s ex.err \
   && $(<ex.out) = 'sash: - -> ex.stdin (embedded source)' \
   && $(<ex.stdin) = 'echo hello' ]]; chk cli.91

# cli.92 a native binary is never written to standard output; `-o -` used to
# link a file named `-`
"$SASH" -c 'echo no' -o - >nat.out 2>nat.err; rc=$?
[[ $rc = 1 && ! -s nat.out && ! -e ./- \
   && $(<nat.err) = 'sash: -o -: a native binary cannot be written to standard output' ]]; chk cli.92

# cli.93 a text -o replaces its output as a native one does (DD129): a file
# is replaced, a symlink by a regular file with its target untouched, and a
# directory, FIFO or device is refused rather than written through
printf 'old\n' > text.old
"$SASH" --emit-ir -c 'echo hi' -o text.old >text.out 2>text.err; rc=$?
ok=0
[[ $rc = 0 && ! -s text.err && $(head -c1 text.old) = '{' ]] && ok=1
printf 'target\n' > text.target; ln -sf text.target text.link
"$SASH" --emit-ir -c 'echo hi' -o text.link >text.out 2>text.err; rc=$?
[[ $rc = 0 && ! -s text.err && ! -L text.link && $(head -c1 text.link) = '{' \
   && $(<text.target) = target ]] || ok=0
mkdir text.dir; mkfifo text.fifo
for output in text.dir text.fifo /dev/null; do
    timeout "${SPEC_COMPILE_TIMEOUT:-$SPEC_TIMEOUT}" "$SASH" --emit-ir -c 'echo hi' -o "$output" \
        >text.out 2>text.err; rc=$?
    [[ $rc = 1 && ! -s text.out \
       && $(<text.err) = "sash: cannot remove previous output $output: not a regular file or symlink" ]] || ok=0
done
[[ $ok = 1 && -d text.dir && -p text.fifo && -c /dev/null ]]; chk cli.93

# cli.94 a failed write removes the partial output instead of leaving a
# truncated artifact under the requested name. Standard error goes to the
# pipe, which the file-size limit cannot truncate; redirecting the exec'd
# command itself keeps the subshell's xtrace out of the capture.
err=$( (trap '' XFSZ
        exec prlimit --fsize=64 "$SASH" --emit-ir -c 'echo x' -o big.json 2>&1 >/dev/null) ); rc=$?
[[ $rc = 1 && ! -e big.json \
   && $err = 'sash: cannot write output big.json: File too large (os error 27)' ]]; chk cli.94

# cli.95 `-` reads the script from standard input in every mode, and names
# it `-` in diagnostics; it used to be opened as a file named `-`
printf 'echo from-stdin\n' > in.sash
ok=1
"$SASH" - -o stdin-bin <in.sash >in.out 2>in.err; rc=$?
[[ $rc = 0 && ! -s in.err && $(<in.out) = 'sash: - -> stdin-bin (static binary)' \
   && $(./stdin-bin) = from-stdin ]] || ok=0
"$SASH" --emit-ir - <in.sash >in.out 2>in.err; rc=$?
[[ $rc = 0 && ! -s in.err && $(head -c1 in.out) = '{' ]] || ok=0
"$SASH" --extract - <stdin-bin >in.out 2>in.err; rc=$?
[[ $rc = 0 && ! -s in.err && $(<in.out) = 'echo from-stdin' ]] || ok=0
printf 'x=$HOME\n' | "$SASH" - -o stdin-bad >in.out 2>in.err; rc=$?
[[ $ok = 1 && $rc = 1 && ! -s in.out && ! -e stdin-bad \
   && $(<in.err) == '-:1:3: error [SB5018] '* ]]; chk cli.95

# cli.96 `--` ends the options, so a script named like an option compiles,
# and after it even --help is a file name; `--` used to be unrecognized
printf 'echo dashed\n' > ./-dashed.sash
"$SASH" -o dashed-bin -- -dashed.sash >dd.out 2>dd.err; rc=$?
ok=0
[[ $rc = 0 && ! -s dd.err && $(<dd.out) = 'sash: -dashed.sash -> dashed-bin (static binary)' \
   && $(./dashed-bin) = dashed ]] && ok=1
"$SASH" -- --help >dd.out 2>dd.err; rc=$?
[[ $ok = 1 && $rc = 1 && ! -s dd.out \
   && $(<dd.err) = 'sash: --help: No such file or directory (os error 2)' ]]; chk cli.96

# cli.97 a near-miss spelling names the form that would have been accepted
ok=1
while IFS='|' read -r token hint; do
    "$SASH" "$token" -c 'echo no' -o hint-out >hint.out 2>hint.err; rc=$?
    [[ $rc = 1 && ! -s hint.out && ! -e hint-out \
       && $(sed -n 1p hint.err) = "sash: unrecognized option '$token'" \
       && $(sed -n 2p hint.err) = "sash: $hint" \
       && $(tail -n +3 hint.err) = "$noarg_text" ]] || ok=0
done <<'EOF'
--sysroot|--sysroot takes its value in the same argument, as --sysroot=VALUE
-oout|-o takes its operand as the next argument
--emit-c=x|--emit-c takes no value
--extract=mybin|--extract takes its operand as the next argument
EOF
[[ $ok = 1 ]]; chk cli.97

# cli.98 a switch is given at most once, like a mode or a value option; a
# repeat used to be accepted silently
ok=1
for args in '--no-taint --no-taint' '--no-taint-cst --no-taint-cst' '--trace --trace' \
            '--emit-ir --skip-regex-validation --skip-regex-validation'; do
    read -ra argv <<< "$args"
    "$SASH" "${argv[@]}" -c 'echo no' -o repeat-out >rep.out 2>rep.err; rc=$?
    [[ $rc = 1 && ! -s rep.out && ! -e repeat-out \
       && $(<rep.err) = "sash: ${argv[-1]} may only be supplied once" ]] || ok=0
done
[[ $ok = 1 ]]; chk cli.98

# cli.99 --no-taint and --no-taint-cst are alternatives: together they are
# refused in either order, naming the second
ok=1
for pair in '--no-taint --no-taint-cst' '--no-taint-cst --no-taint'; do
    read -r first second <<< "$pair"
    "$SASH" "$first" "$second" -c 'echo no' -o pair-out >pair.out 2>pair.err; rc=$?
    [[ $rc = 1 && ! -s pair.out && ! -e pair-out \
       && $(<pair.err) = "sash: $second cannot be used with $first" ]] || ok=0
done
[[ $ok = 1 ]]; chk cli.99

# cli.100 --heap-size= sizes the heap of a native or C program and is refused
# by the modes that produce none (cli.85 has --extract); --emit-ir and
# --manifest used to accept it silently. The mode is checked before the value.
ok=1
for args in '--emit-ir --heap-size=1M' '--manifest --heap-size=1M' '--emit-ir --heap-size=abc'; do
    read -r mode heap <<< "$args"
    "$SASH" "$mode" "$heap" -c 'echo no' >heap.out 2>heap.err; rc=$?
    [[ $rc = 1 && ! -s heap.out \
       && $(<heap.err) = "sash: $heap cannot be used with $mode" ]] || ok=0
done
"$SASH" --emit-c --heap-size=1M -c 'echo yes' >heap.out 2>heap.err; rc=$?
[[ $ok = 1 && $rc = 0 && ! -s heap.err ]] && grep -q 1048576 heap.out; chk cli.100

# cli.101 an empty operand or value is refused by name rather than taken as a
# file name or a default (the native-only values: cli.50)
ok=1
"$SASH" -c 'echo no' -o '' >empty.out 2>empty.err; rc=$?
[[ $rc = 1 && ! -s empty.out && $(<empty.err) = "sash: '-o' needs a nonempty operand" ]] || ok=0
"$SASH" --extract '' >empty.out 2>empty.err; rc=$?
[[ $rc = 1 && ! -s empty.out \
   && $(<empty.err) = "sash: '--extract' needs a nonempty operand" ]] || ok=0
for value in --sysroot= --heap-size=; do
    "$SASH" "$value" -c 'echo no' -o empty-value >empty.out 2>empty.err; rc=$?
    [[ $rc = 1 && ! -s empty.out && ! -e empty-value \
       && $(<empty.err) = "sash: $value needs a nonempty value" ]] || ok=0
done
"$SASH" '' -o empty-input >empty.out 2>empty.err; rc=$?
[[ $ok = 1 && $rc = 1 && ! -s empty.out && ! -e empty-input \
   && $(<empty.err) = 'sash: the input file name is empty' ]]; chk cli.101

# cli.102 options and operands come in any order: a mode after the script,
# and extraction's section before --extract BINARY
printf 'echo ordered\n' > ord.sash
"$SASH" --emit-ir ord.sash >ord.want 2>ord.err; rc=$?
"$SASH" ord.sash --emit-ir >ord.got 2>>ord.err; rc2=$?
ok=0
[[ $rc = 0 && $rc2 = 0 && ! -s ord.err && -s ord.want ]] && cmp -s ord.want ord.got && ok=1
"$SASH" --extract mybin source >ord.want 2>ord.err; rc=$?
"$SASH" source --extract mybin >ord.got 2>>ord.err; rc2=$?
[[ $ok = 1 && $rc = 0 && $rc2 = 0 && ! -s ord.err && -s ord.want ]] \
    && cmp -s ord.want ord.got; chk cli.102

# cli.103 an output that is an input file, by any name, is refused before
# anything is written; the script used to be replaced by its own binary, and
# the runtime archive by the program linked from it
printf 'echo same\n' > same.sash
cp same.sash same.keep
ln -sf same.sash same.link
ln -f same.sash same.hard
ok=1
for args in 'same.sash same.sash' '--emit-ir same.sash same.sash' \
            'same.sash same.link' 'same.sash same.hard'; do
    read -ra argv <<< "$args"
    output=${argv[-1]}; unset 'argv[-1]'
    "$SASH" "${argv[@]}" -o "$output" >same.out 2>same.err; rc=$?
    [[ $rc = 1 && ! -s same.out \
       && $(<same.err) = "sash: output $output is the same file as the source file same.sash" ]] \
        && cmp -s same.sash same.keep || ok=0
done
"$SASH" - -o same.sash <same.sash >same.out 2>same.err; rc=$?
[[ $rc = 1 && ! -s same.out \
   && $(<same.err) = 'sash: output same.sash is the same file as standard input' ]] \
    && cmp -s same.sash same.keep && [[ -L same.link ]] || ok=0
cp mybin same.bin
"$SASH" --extract same.bin -o same.bin >same.out 2>same.err; rc=$?
[[ $rc = 1 && ! -s same.out \
   && $(<same.err) = 'sash: output same.bin is the same file as the binary same.bin' ]] \
    && cmp -s same.bin mybin || ok=0
cp "$SASH_RT_LIB" same-rt.a
"$SASH" --runtime-lib=same-rt.a -c 'echo no' -o same-rt.a >same.out 2>same.err; rc=$?
[[ $ok = 1 && $rc = 1 && ! -s same.out \
   && $(<same.err) = 'sash: output same-rt.a is the same file as the runtime archive same-rt.a' ]] \
    && cmp -s same-rt.a "$SASH_RT_LIB"; chk cli.103

# cli.104 a failed write to standard output is reported with status 1
# (DD133 rule 2); every mode used to panic with status 101
ok=1
for args in '--help' '--emit-ir' '--emit-c' '--manifest' '--extract mybin'; do
    read -ra argv <<< "$args"
    [[ $args = --extract* ]] || argv+=(-c '/bin/echo hi')
    "$SASH" "${argv[@]}" >/dev/full 2>full.err; rc=$?
    [[ $rc = 1 \
       && $(<full.err) = 'sash: standard output: No space left on device (os error 28)' ]] || ok=0
done
[[ $ok = 1 ]]; chk cli.104

# cli.105 when only a native build's completion line fails, the status is 1
# and the finished binary stays (DD133 rule 4): reported for a full device,
# quiet for a closed pipe (rule 2)
"$SASH" -c 'echo full' -o full-bin >/dev/full 2>full.err; rc=$?
ok=0
[[ $rc = 1 && $(./full-bin) = full \
   && $(<full.err) = 'sash: standard output: No space left on device (os error 28)' ]] && ok=1
mkfifo pipe.fifo
exec 8<>pipe.fifo 9>pipe.fifo 8<&-
"$SASH" -c 'echo piped' -o pipe-bin >&9 2>pipe.err; rc=$?
exec 9>&-
[[ $ok = 1 && $rc = 1 && ! -s pipe.err && $(./pipe-bin) = piped ]]; chk cli.105

# cli.106 a closed pipe ends any other output quietly with status 1; it used
# to panic, and --extract exited 0 as though it had delivered
exec 8<>pipe.fifo 9>pipe.fifo 8<&-
ok=1
for args in '--help' '--emit-ir' '--emit-c' '--manifest' '--extract mybin' \
            '--emit-ir -o pipe.json'; do
    read -ra argv <<< "$args"
    [[ $args = --extract* || $args = --help ]] || argv+=(-c '/bin/echo hi')
    "$SASH" "${argv[@]}" >&9 2>pipe.err; rc=$?
    [[ $rc = 1 && ! -s pipe.err ]] || ok=0
done
exec 9>&-
[[ $ok = 1 && $(head -c1 pipe.json) = '{' ]]; chk cli.106

# cli.107 an unwritable standard error does not turn a refusal, or a failed
# write to standard output, into a panic: the status stays 1 (DD133 rule 2)
ok=1
for args in '--bogus' '-c x=$HOME -o stderr-full'; do
    read -ra argv <<< "$args"
    "$SASH" "${argv[@]}" >/dev/null 2>/dev/full; rc=$?
    [[ $rc = 1 ]] || ok=0
done
"$SASH" --emit-ir -c 'echo x' >/dev/full 2>/dev/full; rc=$?
[[ $ok = 1 && $rc = 1 && ! -e stderr-full ]]; chk cli.107

# cli.108 a standard stream opened the wrong way is an error, not lost data:
# output to a read-only stdout used to exit 0 with nothing written
: > bad.sink
ok=1
"$SASH" --emit-ir -c 'echo x' 1<bad.sink 2>bad.err; rc=$?
[[ $rc = 1 && ! -s bad.sink \
   && $(<bad.err) = 'sash: standard output: Bad file descriptor (os error 9)' ]] || ok=0
for args in '- -o bad-in' '--extract -'; do
    read -ra argv <<< "$args"
    "$SASH" "${argv[@]}" 0>>bad.sink >bad.out 2>bad.err; rc=$?
    [[ $rc = 1 && ! -s bad.out \
       && $(<bad.err) = 'sash: standard input: Bad file descriptor (os error 9)' ]] || ok=0
done
[[ $ok = 1 && ! -e bad-in ]]; chk cli.108

# cli.109 an inherited closed stdout is an explicit discard, not a failure
# (DD133 rule 3); a compile error still fails. Unchanged: a preservation pin.
"$SASH" --emit-ir -c 'echo x' >&- 2>closed.err; rc=$?
ok=0
[[ $rc = 0 && ! -s closed.err ]] && ok=1
"$SASH" -c 'x=$HOME' -o closed-bin >&- 2>closed.err; rc=$?
[[ $ok = 1 && $rc = 1 && ! -e closed-bin && $(<closed.err) == *'[SB5018]'* ]]; chk cli.109

# cli.110 a file name is bytes and need not be UTF-8, but the script text
# must be: input and output names that are not UTF-8 compile, shown with
# U+FFFD (journal 737 refused them, and they panicked before that), and text
# that is not UTF-8 is refused by its source, -c, file and stdin alike
fffd=$'\xef\xbf\xbd'
printf 'echo bytes\n' > $'\xff.sh'
"$SASH" $'\xff.sh' >nonutf8.out 2>nonutf8.err; rc=$?
ok=0
[[ $rc = 0 && ! -s nonutf8.err \
   && $(<nonutf8.out) = "sash: $fffd.sh -> $fffd (static binary)" \
   && $(./$'\xff') = bytes ]] && ok=1
"$SASH" -c 'echo out' -o $'\xfe' >nonutf8.out 2>nonutf8.err; rc=$?
[[ $rc = 0 && ! -s nonutf8.err && $(./$'\xfe') = out ]] || ok=0
printf 'echo \xff\n' > nonutf8-text.sh
for source in inline file stdin; do
    case $source in
        inline) shown=-c; argv=(-c $'echo \xff') ;;
        file) shown=nonutf8-text.sh; argv=(nonutf8-text.sh) ;;
        stdin) shown='standard input'; argv=(-) ;;
    esac
    "$SASH" "${argv[@]}" -o nonutf8-bin <nonutf8-text.sh >nonutf8.out 2>nonutf8.err; rc=$?
    [[ $rc = 1 && ! -s nonutf8.out \
       && $(<nonutf8.err) = "sash: $shown: the script is not valid UTF-8" ]] || ok=0
done
[[ $ok = 1 && ! -e nonutf8-bin ]]; chk cli.110

# cli.111 a help token wins over anything else on the line, an argument that
# is not UTF-8 included, but an option's operand is taken verbatim even when
# it reads --help
"$SASH" --bogus --emit-c --emit-ir --help >help.out 2>help.err; rc=$?
ok=0
[[ $rc = 0 && ! -s help.err && $(<help.out) = "$help_text" ]] && ok=1
"$SASH" $'\xff' --help >help.out 2>help.err; rc=$?
[[ $rc = 0 && ! -s help.err && $(<help.out) = "$help_text" ]] || ok=0
"$SASH" --emit-ir -o --help -c 'echo x' >help.out 2>help.err; rc=$?
[[ $ok = 1 && $rc = 0 && ! -s help.err && $(<help.out) = 'sash: -c -> --help (JSON IR)' \
   && $(head -c1 ./--help) = '{' ]]; chk cli.111
rm -f ./--help

# cli.112 a script named only by the suffix keeps it in the default output
# name instead of stripping the name to nothing; linking used to fail
mkdir suffix
printf 'echo suffix\n' > .sh
printf 'echo nested\n' > suffix/.sh
"$SASH" .sh >suffix.out 2>suffix.err; rc=$?
ok=0
[[ $rc = 0 && ! -s suffix.err && $(<suffix.out) = 'sash: .sh -> .sh.out (static binary)' \
   && $(./.sh.out) = suffix ]] && ok=1
"$SASH" suffix/.sh >suffix.out 2>suffix.err; rc=$?
[[ $ok = 1 && $rc = 0 && ! -s suffix.err \
   && $(<suffix.out) = 'sash: suffix/.sh -> suffix/.sh.out (static binary)' \
   && $(./suffix/.sh.out) = nested ]]; chk cli.112

# cli.113 options without an input say what is missing before the usage;
# only the bare usage used to be printed
"$SASH" --no-taint >noin.out 2>noin.err; rc=$?
[[ $rc = 1 && ! -s noin.out && $(head -1 noin.err) = 'sash: no input script' \
   && $(tail -n +2 noin.err) = "$noarg_text" ]]; chk cli.113

# cli.114 a --heap-size= value ending in a multibyte character is refused
# like any other malformed size; it used to panic, because the last byte was
# cut off as a suffix before the suffix was checked
ok=1
for value in 5é é; do
    "$SASH" --heap-size="$value" -c 'echo no' -o heap-utf8 >heap.out 2>heap.err; rc=$?
    [[ $rc = 1 && ! -s heap.out && ! -e heap-utf8 \
       && $(<heap.err) = "sash: --heap-size=$value: expected a positive size like 512K, 64M, or 2G" ]] || ok=0
done
[[ $ok = 1 ]]; chk cli.114

# cli.115 a PATH directory whose name is not UTF-8 no longer hides the rest
# of PATH: every command used to be unresolvable (SB5011), because the whole
# of PATH was read as text (journal 738)
mkdir pathgood pathbad$'\xff'
printf '#!/bin/sh\necho hello\n' > pathgood/cli115tool
chmod +x pathgood/cli115tool
cp pathgood/cli115tool pathbad$'\xff'/cli115tool
PATH="$PWD/pathnone"$'\xff'":$PWD/pathgood:$PATH" \
    "$SASH" -c 'cli115tool' -o path-bin >path.out 2>path.err; rc=$?
[[ $rc = 0 && ! -s path.err && $(./path-bin) = hello ]]; chk cli.115

# cli.116 a command whose first match on PATH has a path that is not UTF-8
# is refused by that path (SB5011), command and `exec` target alike, since a
# program's manifest lists the paths it runs and each must read as what it
# is (journal 739); a directory with a UTF-8 name earlier in PATH resolves it
# (journal 738)
shown="$PWD/pathbad$fffd/cli115tool"
advice="which is not valid UTF-8 — a program's manifest lists the paths it runs, so each must read as what it is; put a directory with a plain path that holds it earlier in PATH"
ok=1
for form in command exec; do
    case $form in
        command) src=cli115tool; what="-c:1:1: error [SB5011] command 'cli115tool'" ;;
        exec) src='exec cli115tool'; what="-c:1:6: error [SB5011] \`exec\` target 'cli115tool'" ;;
    esac
    PATH="$PWD/pathbad"$'\xff'":$PWD/pathgood:$PATH" \
        "$SASH" -c "$src" -o pathbad-bin >path.out 2>path.err; rc=$?
    [[ $rc = 1 && ! -s path.out \
       && $(<path.err) = "$what is found at '$shown', $advice" ]] || ok=0
done
PATH="$PWD/pathgood:$PWD/pathbad"$'\xff'":$PATH" \
    "$SASH" -c 'exec cli115tool' -o pathgood-bin >path.out 2>path.err; rc=$?
[[ $ok = 1 && $rc = 0 && ! -s path.err && ! -e pathbad-bin \
   && $(./pathgood-bin) = hello ]]; chk cli.116

# cli.117 every path value is bytes: a --sysroot, --runtime-lib or --linker
# whose name is not UTF-8 is used as given; journal 737 refused each
mkdir -p sysroot$'\xff'/bin linker$'\xff'
: > sysroot$'\xff'/bin/cli117tool
chmod +x sysroot$'\xff'/bin/cli117tool
PATH=/bin "$SASH" --sysroot="$PWD/sysroot"$'\xff' -c 'cli117tool' -o bytes-sysroot \
    >bytes.out 2>bytes.err; rc=$?
ok=0
[[ $rc = 0 && ! -s bytes.err \
   && $(<bytes.out) = 'sash: -c -> bytes-sysroot (static binary)' ]] && ok=1
cp "$SASH_RT_LIB" runtime$'\xff'.a
cp 'native tools/linker' linker$'\xff'/linker
rm -f native.argv
"$SASH" --runtime-lib=runtime$'\xff'.a --linker="$PWD/linker"$'\xff'/linker \
    -c 'echo bytes' -o bytes-native >bytes.out 2>bytes.err; rc=$?
native_args=()
[[ ! -f native.argv ]] || mapfile -t native_args < native.argv
[[ $ok = 1 && $rc = 0 && ! -s bytes.err && $(./bytes-native) = bytes \
   && ${native_args[3]} = "$(realpath runtime$'\xff'.a)" ]]; chk cli.117

# cli.118 a standard input already closed at startup reads as /dev/null
# would (DD133 rule 5): `sash -` compiles an empty program, and
# `--extract -` reports that the empty input is no object file. Unchanged
# behaviour, decided in journal 738: a preservation pin.
ok=1
for stdin in closed null; do
    case $stdin in
        closed) "$SASH" - -o empty-$stdin 0<&- >empty.out 2>empty.err ;;
        null) "$SASH" - -o empty-$stdin </dev/null >empty.out 2>empty.err ;;
    esac; rc=$?
    [[ $rc = 0 && ! -s empty.err \
       && $(<empty.out) = "sash: - -> empty-$stdin (static binary)" ]] || ok=0
    out=$(./empty-$stdin 2>&1); [[ $? = 0 && -z $out ]] || ok=0
    case $stdin in
        closed) "$SASH" --extract - 0<&- >empty.out 2>empty.err ;;
        null) "$SASH" --extract - </dev/null >empty.out 2>empty.err ;;
    esac; rc=$?
    [[ $rc = 1 && ! -s empty.out \
       && $(<empty.err) == 'sash: standard input: not a valid object file: '* ]] || ok=0
done
[[ $ok = 1 ]]; chk cli.118

# cli.119-121 a command found on PATH is listed by the path the program will
# run, so that path is held to the rules for every executed path (journal
# 739): it is listed in its one spelling, and one the kernel reads otherwise
# than its text says, or that does not read as what it is, refuses the
# command. A directory with a plain path earlier in PATH resolves it.

# cli.119 a PATH directory spelled with a trailing `/`, a `.` component or
#         doubled slashes lists the command at the one spelling of its path.
mkdir -p pd/bin pd/up
printf '#!/bin/sh\necho hello\n' > pd/bin/cli119tool
chmod +x pd/bin/cli119tool
ok=1
for dir in "$PWD/pd/bin/" "$PWD/pd/./bin" "$PWD//pd//bin"; do
    out=$(PATH="$dir:$PATH" "$SASH" -c 'cli119tool' --manifest 2>pd.err); rc=$?
    [[ $rc = 0 && ! -s pd.err && $out = "$PWD/pd/bin/cli119tool" ]] || ok=0
done
[[ $ok = 1 ]]; chk cli.119

# cli.120 a PATH directory holding a `..` component refuses the command,
#         command and `exec` target alike: the kernel takes `..` from where a
#         symlink before it leads, so the text cannot say which program runs.
ok=1
for form in command exec; do
    case $form in
        command) src=cli119tool; what="-c:1:1: error [SB5011] command 'cli119tool'" ;;
        exec) src='exec cli119tool'; what="-c:1:6: error [SB5011] \`exec\` target 'cli119tool'" ;;
    esac
    PATH="$PWD/pd/up/../bin:$PATH" "$SASH" -c "$src" --manifest >pd.out 2>pd.err; rc=$?
    [[ $rc = 1 && ! -s pd.out \
       && $(<pd.err) = "$what is found at '$PWD/pd/up/../bin/cli119tool', which holds a \`..\` component — the kernel takes \`..\` from wherever a symlink before it leads, not from the text; put a directory with a plain path that holds it earlier in PATH" ]] || ok=0
done
[[ $ok = 1 ]]; chk cli.120

# cli.121 a PATH directory holding a control, invisible or non-space
#         whitespace character refuses a command found in it, shown escaped.
#         A newline is one such control: before journal 739 it split the
#         manifest's entry for the command in two. After the directory that
#         holds the command it is never consulted, so it is harmless there.
advice="a program's manifest lists the paths it runs, so each must read as what it is; put a directory with a plain path that holds it earlier in PATH"
ok=1
for dir in esc nl nbsp zwsp; do
    case $dir in
        esc) raw=pathesc$'\x1b' shown='pathesc\u001B' what='U+001B, a control character' ;;
        nl) raw=pathnl$'\n' shown='pathnl\u000A' what='U+000A, a control character' ;;
        nbsp) raw=pathnbsp$'\xc2\xa0' shown='pathnbsp\u00A0' what='U+00A0, a whitespace character other than space' ;;
        zwsp) raw=pathzwsp$'\xe2\x80\x8b' shown='pathzwsp\u200B' what='U+200B, an invisible character' ;;
    esac
    mkdir "$raw" && cp pd/bin/cli119tool "$raw"/
    PATH="$PWD/$raw:$PATH" "$SASH" -c 'cli119tool' --manifest >pd.out 2>pd.err; rc=$?
    [[ $rc = 1 && ! -s pd.out \
       && $(<pd.err) = "-c:1:1: error [SB5011] command 'cli119tool' is found at '$PWD/$shown/cli119tool', which holds $what — $advice" ]] || ok=0
done
PATH="$PWD/pd/bin:$PWD/pathesc"$'\x1b'":$PATH" "$SASH" -c 'cli119tool' -o pd-bin >pd.out 2>pd.err; rc=$?
[[ $ok = 1 && $rc = 0 && ! -s pd.err && $(./pd-bin) = hello ]]; chk cli.121

"$SASH" '--linker=ld --version' -c 'echo no' -o linker-string >native.out 2>native.err; rc=$?
[[ $rc = 1 && ! -s native.out && ! -e linker-string \
   && $(<native.err) == *'cannot run linker ld --version:'* ]]; chk cli.54

LD=/no/such/ld CC=/no/such/cc SASH_RT_LIB=/no/such/runtime \
    "$SASH" -c 'echo defaults' -o native-default >native.out 2>native.err; rc=$?
out=$(./native-default 2>/dev/null)
[[ $rc = 0 && $out = defaults && ! -s native.err ]]; chk cli.55

mkdir runtime-directory
printf 'not an archive\n' > invalid-runtime
printf '!<arch>\n' > empty-runtime.a
ok=1
for file in nonexistent-runtime runtime-directory invalid-runtime empty-runtime.a; do
    "$SASH" --runtime-lib="$file" -c 'echo no' -o bad-runtime >native.out 2>native.err; rc=$?
    [[ $rc = 1 && ! -s native.out && ! -e bad-runtime \
       && $(<native.err) == *"$file"* \
       && $(<native.err) != *'panicked'* \
       && $(grep -c '^sash:' native.err) = 1 ]] || ok=0
done
[[ $ok = 1 ]]; chk cli.56

# Even an unused incompatible archive member must be rejected before linking.
printf 'int unused(void) { return 0; }\n' > archive-input.c
gcc -c archive-input.c -o archive-input.o
cp archive-input.o foreign.o
python3 - "$foreign_machine" <<'PY'
import struct
import sys
with open("foreign.o", "r+b") as f:
    f.seek(18)
    f.write(struct.pack("<H", int(sys.argv[1])))
PY
cp "$SASH_RT_LIB" mixed-runtime.a
ar q mixed-runtime.a foreign.o
rm -f native.argv
"$SASH" --runtime-lib=mixed-runtime.a --linker="$PWD/native tools/linker" \
    -c 'echo no' -o mixed-runtime-output >native.out 2>native.err; rc=$?
[[ $rc = 1 && ! -s native.out && ! -e mixed-runtime-output && ! -e native.argv \
   && $(<native.err) == *'member "foreign.o": expected little-endian 64-bit'* ]]; chk cli.57

ar qc executable-runtime.a mybin
"$SASH" --runtime-lib=executable-runtime.a -c 'echo no' -o executable-runtime-output \
    >native.out 2>native.err; rc=$?
[[ $rc = 1 && ! -s native.out && ! -e executable-runtime-output \
   && $(<native.err) == *'Relocatable ELF'* ]]; chk cli.58

ar qcT thin-runtime.a archive-input.o
"$SASH" --runtime-lib=thin-runtime.a -c 'echo no' -o thin-runtime-output \
    >native.out 2>native.err; rc=$?
[[ $rc = 1 && ! -s native.out && ! -e thin-runtime-output \
   && $(<native.err) == *'runtime archive must contain its objects, not thin references'* ]]; chk cli.59

mkdir spawn-failure
printf '#!/bin/sh\nexit 0\n' > 'native tools/not-executable'
ok=1
for linker in "$PWD/native tools/missing" "$PWD/native tools/not-executable"; do
    "$SASH" --linker="$linker" -c 'echo no' -o spawn-failure/program \
        >native.out 2>native.err; rc=$?
    [[ $rc = 1 && ! -s native.out && $(<native.err) == *"cannot run linker $linker:"* \
       && $(grep -c '^sash:' native.err) = 1 \
       && -z $(find spawn-failure -mindepth 1 -maxdepth 1) ]] || ok=0
done
[[ $ok = 1 ]]; chk cli.60

mkdir failed-link
"$SASH" --linker=/bin/false -c 'echo no' -o failed-link/program >native.out 2>native.err; rc=$?
[[ $rc = 1 && ! -s native.out && $(<native.err) == *'sash: linking failed: /bin/false'* \
   && -z $(find failed-link -mindepth 1 -maxdepth 1) ]]; chk cli.61

mkdir missing-link-output
"$SASH" --linker=/bin/true -c 'echo no' -o missing-link-output/program \
    >native.out 2>native.err; rc=$?
[[ $rc = 1 && ! -s native.out && $(<native.err) == *'missing-link-output/program:'* \
   && -z $(find missing-link-output -mindepth 1 -maxdepth 1) ]]; chk cli.62

cp mybin foreign-executable
python3 - "$foreign_machine" <<'PY'
import struct
import sys
with open("foreign-executable", "r+b") as f:
    f.seek(18)
    f.write(struct.pack("<H", int(sys.argv[1])))
PY
cat > 'native tools/copy-linker' <<'SH'
#!/bin/sh
cp foreign-executable "$2"
SH
chmod +x 'native tools/copy-linker'
"$SASH" --linker="$PWD/native tools/copy-linker" -c 'echo no' -o wrong-isa \
    >native.out 2>native.err; rc=$?
[[ $rc = 1 && ! -s native.out \
   && ! -e wrong-isa \
   && $(<native.err) == *'linker output wrong-isa: expected little-endian 64-bit'* ]]; chk cli.63

printf 'int main(void) { return 0; }\n' > dynamic.c
gcc -no-pie dynamic.c -o foreign-executable
"$SASH" --linker="$PWD/native tools/copy-linker" -c 'echo no' -o dynamic-output \
    >native.out 2>native.err; rc=$?
[[ $rc = 1 && ! -s native.out \
   && ! -e dynamic-output \
   && $(<native.err) == *'linker output dynamic-output is not static'* ]]; chk cli.64

# Object ownership is independent of the requested executable's basename.
mkdir object-neighbor
printf 'keep this object\n' > object-neighbor/program.o
"$SASH" -c 'echo safe' -o object-neighbor/program >native.out 2>native.err; rc=$?
[[ $rc = 0 && ! -s native.err && $(object-neighbor/program) = safe \
   && $(<object-neighbor/program.o) = 'keep this object' \
   && $(find object-neighbor -mindepth 1 -maxdepth 1 | sort) \
      = $'object-neighbor/program\nobject-neighbor/program.o' ]]; chk cli.65

mkdir object-symlink
printf 'keep the target\n' > object-symlink/target
ln -s target object-symlink/program.o
"$SASH" -c 'echo safe' -o object-symlink/program >native.out 2>native.err; rc=$?
[[ $rc = 0 && ! -s native.err && $(object-symlink/program) = safe \
   && -L object-symlink/program.o && $(readlink object-symlink/program.o) = target \
   && $(<object-symlink/target) = 'keep the target' \
   && $(find object-symlink -mindepth 1 -maxdepth 1 | wc -l) = 3 ]]; chk cli.66

mkdir -p object-directory/program.o
"$SASH" -c 'echo safe' -o object-directory/program >native.out 2>native.err; rc=$?
[[ $rc = 0 && ! -s native.err && $(object-directory/program) = safe \
   && -d object-directory/program.o \
   && $(find object-directory -mindepth 1 -maxdepth 1 | wc -l) = 2 ]]; chk cli.67

printf 'parent file\n' > object-parent-file
ok=1
for parent in object-missing-directory object-parent-file; do
    "$SASH" -c 'echo no' -o "$parent/program" >native.out 2>native.err; rc=$?
    [[ $rc = 1 && ! -s native.out \
       && $(<native.err) == *"cannot create temporary object in $parent:"* \
       && $(grep -c '^sash:' native.err) = 1 \
       && $(grep -cE 'SB[0-9]{4}|panicked' native.err) = 0 ]] || ok=0
done
[[ $ok = 1 && $(<object-parent-file) = 'parent file' \
   && ! -e object-missing-directory ]]; chk cli.68

mkdir object-write-failure
(trap '' XFSZ; exec prlimit --fsize=512 "$SASH" -c 'echo no' -o object-write-failure/program) \
    >native.out 2>native.err; rc=$?
[[ $rc = 1 && ! -s native.out \
   && $(<native.err) == *'cannot write temporary object'* \
   && $(<native.err) == *'File too large'* \
   && $(grep -c '^sash:' native.err) = 1 \
   && -z $(find object-write-failure -mindepth 1 -maxdepth 1) ]]; chk cli.69

# Default linker spawn failures need the same non-panicking cleanup.
mkdir default-spawn-failure empty-tool-path blocked-tool-path
printf '#!/bin/sh\nexit 0\n' > blocked-tool-path/ld
ok=1
for tools in empty-tool-path blocked-tool-path; do
    PATH="$PWD/$tools" "$SASH" -c 'echo no' -o default-spawn-failure/program \
        >native.out 2>native.err; rc=$?
    [[ $rc = 1 && ! -s native.out && $(<native.err) == *'cannot run linker ld:'* \
       && $(grep -c '^sash:' native.err) = 1 \
       && -z $(find default-spawn-failure -mindepth 1 -maxdepth 1) ]] || ok=0
done
[[ $ok = 1 ]]; chk cli.70

# A source operand that starts like an option still reaches source validation.
"$SASH" --emit-ir -c '--target=aarch64' >native.out 2>native.err; rc=$?
[[ $rc = 1 && ! -s native.out && $(<native.err) == *SB5011* \
   && $(<native.err) != *'native-only'* && $(<native.err) != *'unrecognized option'* ]]; chk cli.71

# A successful no-op linker must not validate yesterday's executable.
mkdir stale-output
cp mybin stale-output/program
"$SASH" --linker=/bin/true -c 'echo new' -o stale-output/program \
    >native.out 2>native.err; rc=$?
[[ $rc = 1 && ! -s native.out && $(<native.err) == *'stale-output/program:'* \
   && -z $(find stale-output -mindepth 1 -maxdepth 1) ]]; chk cli.72

# Once linking starts, neither old nor partially linked output may remain.
cat > 'native tools/partial-linker' <<'SH'
#!/bin/sh
cp mybin "$2" || exit
exit 7
SH
chmod +x 'native tools/partial-linker'
mkdir output-failure
ok=1
for linker in partial-linker missing not-executable; do
    cp mybin output-failure/program
    "$SASH" --linker="$PWD/native tools/$linker" -c 'echo new' -o output-failure/program \
        >native.out 2>native.err; rc=$?
    [[ $rc = 1 && ! -s native.out && $(<native.err) == *"$linker"* \
       && $(grep -c '^sash:' native.err) = 1 \
       && -z $(find output-failure -mindepth 1 -maxdepth 1) ]] || ok=0
done
[[ $ok = 1 ]]; chk cli.73

# Source, type, runtime and object-write errors precede output removal.
mkdir early-failure
ok=1
for failure in source type runtime object; do
    cp mybin early-failure/program
    case $failure in
        source)
            "$SASH" -c 'if' -o early-failure/program >native.out 2>native.err; rc=$?
            expected=SB4027 ;;
        type)
            "$SASH" -c 'int n=bad; echo "$n"' -o early-failure/program \
                >native.out 2>native.err; rc=$?
            expected=SB4030 ;;
        runtime)
            "$SASH" --runtime-lib=nonexistent-runtime -c 'echo new' -o early-failure/program \
                >native.out 2>native.err; rc=$?
            expected='runtime archive nonexistent-runtime:' ;;
        object)
            (trap '' XFSZ; exec prlimit --fsize=512 "$SASH" -c 'echo new' -o early-failure/program) \
                >native.out 2>native.err; rc=$?
            expected='cannot write temporary object' ;;
    esac
    [[ $rc = 1 && ! -s native.out && $(<native.err) == *"$expected"* \
       && $(find early-failure -mindepth 1 -maxdepth 1) = early-failure/program ]] || ok=0
    cmp -s mybin early-failure/program || ok=0
done
[[ $ok = 1 ]]; chk cli.74

# Replacing an output link must never write through to its other name.
mkdir linked-output
ok=1
for kind in symbolic hard; do
    cp mybin "linked-output/$kind-target"
    if [[ $kind = symbolic ]]; then
        ln -s "$kind-target" "linked-output/$kind"
    else
        ln "linked-output/$kind-target" "linked-output/$kind"
    fi
    "$SASH" -c 'echo new' -o "linked-output/$kind" >native.out 2>native.err; rc=$?
    [[ $rc = 0 && ! -s native.err && ! -L linked-output/$kind \
       && $("linked-output/$kind") = new ]] || ok=0
    cmp -s mybin "linked-output/$kind-target" || ok=0
done
[[ $ok = 1 ]]; chk cli.75

# A linker cannot substitute a symlink to an existing executable.
cat > 'native tools/symlink-linker' <<'SH'
#!/bin/sh
ln -s ../mybin "$2"
SH
chmod +x 'native tools/symlink-linker'
mkdir symlink-result
cp mybin original-bin
"$SASH" --linker="$PWD/native tools/symlink-linker" -c 'echo new' -o symlink-result/program \
    >native.out 2>native.err; rc=$?
[[ $rc = 1 && ! -s native.out && $(<native.err) == *'not a regular file'* \
   && -z $(find symlink-result -mindepth 1 -maxdepth 1) \
   && $(./mybin) = hello ]] && cmp -s mybin original-bin; chk cli.76

# Refuse non-file destinations without deleting them or invoking the linker.
mkdir blocked-link-output
mkfifo fifo-link-output
rm -f native.argv
ok=1
for output in blocked-link-output fifo-link-output; do
    timeout "${SPEC_COMPILE_TIMEOUT:-$SPEC_TIMEOUT}" "$SASH" --linker="$PWD/native tools/linker" -c 'echo new' -o "$output" \
        >native.out 2>native.err; rc=$?
    [[ $rc = 1 && ! -s native.out && ! -e native.argv \
       && $(<native.err) == *"cannot remove previous output $output: not a regular file or symlink"* ]] || ok=0
done
[[ $ok = 1 && -d blocked-link-output && -p fifo-link-output ]]; chk cli.77

# Cleanup failures are reported alongside the primary link failure.
cat > 'native tools/failed-cleanup-linker' <<'SH'
#!/bin/sh
rm "$3" || exit
mkdir "$3" "$2" || exit
exit 7
SH
chmod +x 'native tools/failed-cleanup-linker'
mkdir failed-cleanup
"$SASH" --linker="$PWD/native tools/failed-cleanup-linker" -c 'echo new' -o failed-cleanup/program \
    >native.out 2>native.err; rc=$?
[[ $rc = 1 && ! -s native.out && $(grep -c '^sash:' native.err) = 1 \
   && $(<native.err) == *'linking failed:'* \
   && $(<native.err) == *'cannot remove failed linker output failed-cleanup/program:'* \
   && $(<native.err) == *'cannot remove temporary object '* \
   && -d failed-cleanup/program \
   && $(find failed-cleanup -mindepth 1 -maxdepth 1 -type d | wc -l) = 2 ]]; chk cli.78

# A real unlink error must stop before the linker can overwrite old output.
mkdir denied-output
cp mybin denied-output/program
rm -f native.argv
strace -qq -e trace="$SASH_UNLINK_SYSCALL" \
    -e inject="$SASH_UNLINK_SYSCALL":error=EACCES:when=1 -o unlink.trace \
    "$SASH" --linker="$PWD/native tools/linker" -c 'echo new' -o denied-output/program \
    >native.out 2>native.err; rc=$?
[[ $rc = 1 && ! -s native.out && ! -e native.argv \
   && $(<native.err) == *'cannot remove previous output denied-output/program: Permission denied'* \
   && $(find denied-output -mindepth 1 -maxdepth 1) = denied-output/program ]] \
    && cmp -s mybin denied-output/program \
    && grep -Eq "^$SASH_UNLINK_SYSCALL\(.*\"denied-output/program\".*EACCES.*\(INJECTED\)" unlink.trace; chk cli.79

# A valid but incomplete runtime reaches a real GNU ld failure (formerly cli.45).
printf 'extern int main(void); void _start(void) { (void) main(); }\n' > incomplete-start.c
gcc -c incomplete-start.c -o incomplete-start.o
ar qc incomplete-runtime.a incomplete-start.o
mkdir incomplete-link
rm -f native.argv
"$SASH" --runtime-lib=incomplete-runtime.a --linker="$PWD/native tools/linker" \
    -c 'echo new' -o incomplete-link/program >native.out 2>native.err; rc=$?
[[ $rc = 1 && ! -s native.out && -s native.argv \
   && $(<native.err) == *'undefined reference'* && $(<native.err) == *'sash: linking failed:'* \
   && -z $(find incomplete-link -mindepth 1 -maxdepth 1) ]]; chk cli.80

# GNU ld can succeed after discarding everything when the archive lacks _start.
ar qc missing-entry-runtime.a archive-input.o
mkdir missing-entry
"$SASH" --runtime-lib=missing-entry-runtime.a -c 'echo new' -o missing-entry/program \
    >native.out 2>native.err; rc=$?
[[ $rc = 1 && ! -s native.out \
   && $(<native.err) == *'linker output missing-entry/program has no entry point'* \
   && -z $(find missing-entry -mindepth 1 -maxdepth 1) ]]; chk cli.81
# Deferring syntax is an IR-only route, never a native/C admission bypass.
ok=1
for mode in native c manifest; do
    flags=()
    case $mode in
        c) flags=(--emit-c) ;;
        manifest) flags=(--manifest) ;;
    esac
    "$SASH" --skip-regex-validation "${flags[@]}" -c 'echo unused' \
        >regex-ir.out 2>regex-ir.err; rc=$?
    [[ $rc = 1 && ! -s regex-ir.out &&
       $(<regex-ir.err) = 'sash: --skip-regex-validation requires --emit-ir' ]] || ok=0
done
[[ $ok = 1 ]]; chk irregex.1

# Every direct static-pattern position defers syntax, not the surrounding checks.
ok=1
for source in \
    'str x=x; if [[ $x =~ "[" ]] { echo yes }' \
    'if match x "[" { echo yes }' \
    'if matchall x "[" _hits { echo "$(len _hits)" }' \
    'if text=$(sub x "[" y) { echo "$text" }' \
    'if text=$(gsub x "[" y) { echo "$text" }' \
    'str x=x; x =~ s/[/y/; echo "$x"' \
    'str x=x; [[ $x =~ "[" { echo yes } ]]' \
    'rglob _paths . "["; echo "$(len _paths)"'
do
    "$SASH" --emit-ir -c "$source" >regex-ir.out 2>regex-ir.err; rc=$?
    [[ $rc = 1 && ! -s regex-ir.out && $(<regex-ir.err) == *SB5023* ]] || ok=0
    "$SASH" --emit-ir --skip-regex-validation -c "$source" \
        >regex-ir.out 2>regex-ir.err; rc=$?
    [[ $rc = 0 && ! -s regex-ir.err ]] &&
        python3 "$ir_check" envelope regex-ir.out || ok=0
done
[[ $ok = 1 ]]; chk irregex.2

# Literal argument bytes are not a regex certificate, even with taint bypassed.
ok=1
for source in \
    'fn f { if [[ abc =~ $1 ]] { echo yes } }; f "^a"' \
    'fn f { if [[ abc =~ $1 ]] { echo yes } }; f "["'
do
    for mode in checked --no-taint --no-taint-cst; do
        flags=()
        [[ $mode = checked ]] || flags=("$mode")
        "$SASH" --emit-ir --skip-regex-validation "${flags[@]}" -c "$source" \
            >regex-ir.out 2>regex-ir.err; rc=$?
        [[ $rc = 1 && ! -s regex-ir.out && $(<regex-ir.err) == *SB5106* ]] || ok=0
    done
done
[[ $ok = 1 ]]; chk irregex.3

"$SASH" --emit-ir --skip-regex-validation -c '
fn f {
    if [[ r? $1 ]] { if [[ abc =~ $1 ]] { echo yes } }
    else { echo invalid }
}
f "^a"; f "["
' >regex-ir.out 2>regex-ir.err; rc=$?
[[ $rc = 0 && ! -s regex-ir.err ]] &&
    python3 "$ir_check" envelope regex-ir.out; chk irregex.4

"$SASH" --emit-ir --skip-regex-validation -c 'fn print { echo "$1" }; print "["' \
    >regex-ir.out 2>regex-ir.err; rc=$?
[[ $rc = 0 && ! -s regex-ir.err ]] &&
    python3 "$ir_check" envelope regex-ir.out; chk irregex.5

# Real proof survives unchanged aliases and argument forwarding.
"$SASH" --emit-ir --skip-regex-validation -c '
fn f { if [[ abc =~ $1 ]] { echo yes } }
fn relay { f "$1" }
const pattern="^a"
if [[ r? $pattern ]] { const alias=$pattern; relay "$alias" }
' >regex-ir.out 2>regex-ir.err; rc=$?
[[ $rc = 0 && ! -s regex-ir.err ]] &&
    python3 "$ir_check" envelope regex-ir.out; chk irregex.6

ok=1
for source in \
    'const p="^a"; if [[ r? $p ]] { if [[ abc =~ "x$p" ]] { echo yes } }' \
    'const p="^a"; if [[ r? $p ]] { echo yes } else { if [[ abc =~ $p ]] { echo no } }' \
    'str p="^a"; if [[ r? $p ]] { if [[ abc =~ $p ]] { echo yes } }'
do
    "$SASH" --emit-ir --skip-regex-validation -c "$source" \
        >regex-ir.out 2>regex-ir.err; rc=$?
    [[ $rc = 1 && ! -s regex-ir.out && $(<regex-ir.err) == *SB5106* ]] || ok=0
done
[[ $ok = 1 ]]; chk irregex.7

"$SASH" --emit-ir --skip-regex-validation --no-taint -c \
    'const p="^a"; if [[ abc =~ ${p:!} ]] { echo yes }' \
    >regex-ir.out 2>regex-ir.err; rc=$?
[[ $rc = 1 && ! -s regex-ir.out && $(<regex-ir.err) == *SB5105* ]]; chk irregex.8

"$SASH" --emit-ir --skip-regex-validation -c \
    'const p=$(- getenv PATTERN); if [[ r? $p ]] { if [[ abc =~ $p ]] { echo yes } }' \
    >regex-ir.out 2>regex-ir.err; rc=$?
[[ $rc = 1 && ! -s regex-ir.out && $(<regex-ir.err) == *SB5020* ]]; chk irregex.9

"$SASH" --emit-ir --skip-regex-validation -c \
    'if text=$(sub x x "\q") { echo "$text" }' \
    >regex-ir.out 2>regex-ir.err; rc=$?
[[ $rc = 1 && ! -s regex-ir.out && $(<regex-ir.err) == *SB4033* ]]; chk irregex.10

# A retained operand's literal splat default is a direct pattern word too, so
# its syntax defers; a source array's literal element still needs proof.
ok=1
for pattern in "'^a'" "'['"; do
    source="array _p=(); rglob _paths . @{_p:-$pattern}; echo \"\$(len _paths)\""
    "$SASH" --emit-ir -c "$source" >regex-ir.out 2>regex-ir.err; rc=$?
    case $pattern in
        "'^a'") [[ $rc = 0 && ! -s regex-ir.err ]] || ok=0 ;;
        *) [[ $rc = 1 && ! -s regex-ir.out && $(<regex-ir.err) == *SB5023* ]] || ok=0 ;;
    esac
    "$SASH" --emit-ir --skip-regex-validation -c "$source" \
        >regex-ir.out 2>regex-ir.err; rc=$?
    [[ $rc = 0 && ! -s regex-ir.err ]] &&
        python3 "$ir_check" envelope regex-ir.out || ok=0
done
"$SASH" --emit-ir --skip-regex-validation \
    -c "array _p=(a); rglob _paths . @{_p:-'^a'}; echo \"\$(len _paths)\"" \
    >regex-ir.out 2>regex-ir.err; rc=$?
[[ $rc = 1 && ! -s regex-ir.out && $(<regex-ir.err) == *SB5106* ]] || ok=0
[[ $ok = 1 ]]; chk irregex.11
set -e
tally
