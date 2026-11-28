#!/usr/bin/env bash
# Component ABI proof, not a target-language spec sweep. Downloads nothing.
set -euo pipefail
export LC_ALL=C
die() { printf 'aarch64-runtime-check: %s\n' "$*" >&2; exit 1; }
[[ $# == 7 ]] || die "usage: $0 SYSROOT KERNEL INITRD ARM_STRACE ARM_TIMEOUT RUNTIME_LIB NEW_OUTPUT_DIR"
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
sysroot=$(realpath -e -- "$1")
kernel=$(realpath -e -- "$2")
initrd=$(realpath -e -- "$3")
strace=$(realpath -e -- "$4")
guest_timeout=$(realpath -e -- "$5")
runtime=$(realpath -e -- "$6")
out=$(realpath -m -- "$7")
mkdir -m 700 -- "$out"
mkdir -p -- "$out/payload/usr/bin"
clang=${CLANG:-clang}
linker=${LD_LLD:-ld.lld}
{
    "$clang" --version
    "$linker" --version
    "${QEMU_AARCH64:-qemu-system-aarch64}" --version
} > "$out/tools.txt"
sha256sum -- "$kernel" "$initrd" "$strace" "$guest_timeout" "$runtime" \
    "$here/runtime-abi-test.c" "$here/runtime-abi-test.S" \
    "$here/runtime-abi-test.sh" "$here/qemu-aarch64-guest.sh" > "$out/inputs.sha256"
readelf -h "$runtime" > "$out/archive-elf.txt"
python3 - "$out/archive-elf.txt" <<'PY'
import pathlib, sys
text = pathlib.Path(sys.argv[1]).read_text()
fields = {}
for field in ("Machine", "Class", "Data", "Type"):
    fields[field] = [line.split(":", 1)[1].strip() for line in text.splitlines()
                     if line.lstrip().startswith(field + ":")]
count = len(fields["Machine"])
if (not count or any(len(values) != count for values in fields.values())
        or set(fields["Machine"]) != {"AArch64"} or set(fields["Class"]) != {"ELF64"}
        or any(not value.endswith("little endian") for value in fields["Data"])
        or any(not value.startswith("REL ") for value in fields["Type"])):
    raise SystemExit("runtime archive must contain only little-endian AArch64 ELF64 objects")
print(f"Runtime archive: {count} little-endian AArch64 ELF64 members")
PY
readelf -h "$strace" > "$out/strace-elf.txt"
grep -Eq 'Machine:[[:space:]]+AArch64' "$out/strace-elf.txt" || die "strace is not AArch64"
readelf -h "$guest_timeout" > "$out/timeout-elf.txt"
grep -Eq 'Machine:[[:space:]]+AArch64' "$out/timeout-elf.txt" || die "timeout is not AArch64"
"$clang" --target=aarch64-unknown-linux-gnu --sysroot="$sysroot" \
    -nostdlibinc -isystem "$sysroot/usr/include/aarch64-linux-gnu" \
    -isystem "$sysroot/usr/include" -O2 -Wall -Wextra -Werror \
    -ffreestanding -fno-stack-protector -fno-pie -H \
    -c "$here/runtime-abi-test.c" -o "$out/test-c.o" 2> "$out/headers.txt"
"$clang" --target=aarch64-unknown-linux-gnu \
    -c "$here/runtime-abi-test.S" -o "$out/test-s.o"
"$linker" -m aarch64elf -static --gc-sections -z noexecstack \
    -o "$out/payload/runtime-abi-test" "$out/test-c.o" "$out/test-s.o" "$runtime"
readelf -h -l "$out/payload/runtime-abi-test" > "$out/elf.txt"
grep -Eq 'Machine:[[:space:]]+AArch64' "$out/elf.txt" || die "wrong executable architecture"
grep -Eq 'Class:[[:space:]]+ELF64' "$out/elf.txt" || die "wrong executable class"
if grep -q INTERP "$out/elf.txt"; then die "runtime executable is not static"; fi
cp -- "$strace" "$out/payload/usr/bin/strace"
cp -- "$guest_timeout" "$out/payload/usr/bin/timeout"
cp -- "$here/runtime-abi-test.sh" "$out/payload/runtime-abi-test.sh"
cat > "$out/payload/runtime-init" <<'INIT'
#!/bin/sh
PATH=/usr/sbin:/usr/bin:/sbin:/bin
export PATH
finish() { /bin/busybox sync; /bin/busybox poweroff -f; exit 1; }
fail()
{
    echo "SAFEBASH_RUNTIME_FAIL: $*"
    [ ! -s /mmap.err ] || cat /mmap.err
    finish
}
mount -t proc proc /proc || fail "mount proc"
[ "$(uname -m)" = aarch64 ] || fail "wrong kernel architecture"
echo "SAFEBASH_RUNTIME_READY: $(uname -sr)"
probe=/runtime-abi-test
case " $(cat /proc/cmdline) " in
    *" sash-runtime-negative-control "*) probe=/bin/true ;;
esac
sh /runtime-abi-test.sh "$probe" || fail "component checks"
if strace -qq -e trace=mmap -e inject=mmap:error=ENOMEM:when=1 \
    -o /mmap.trace /runtime-abi-test 0 > /mmap.out 2> /mmap.err; then status=0; else status=$?; fi
[ "$status" = 1 ] || fail "heap mmap status=$status"
[ ! -s /mmap.out ] || fail "heap mmap produced stdout"
grep -q 'heap mmap' /mmap.err || fail "missing heap mmap diagnostic"
grep -Eq '^mmap\(.*= -1 ENOMEM .*[(]INJECTED[)]$' /mmap.trace || fail "missing target mmap injection"
cat /mmap.trace
echo "SAFEBASH_RUNTIME_FAULT_PASS: ARM heap mmap ENOMEM; status 1"
echo "SAFEBASH_RUNTIME_PASS: ABI, startup and regex"
finish
INIT
chmod 755 "$out/payload/runtime-init"
(
    cd "$out/payload"
    printf '%s\0' runtime-init runtime-abi-test runtime-abi-test.sh usr/bin/strace usr/bin/timeout |
        cpio --null --create --format=newc --owner=0:0 --quiet | gzip -n
) > "$out/payload.gz"
cat "$initrd" "$out/payload.gz" > "$out/initrd.gz"
run_guest()
{
    local name=$1 cpu=$2 extra=$3
    if ! bash "$here/qemu-aarch64-guest.sh" "$kernel" "$out/initrd.gz" \
        "console=ttyAMA0 loglevel=3 panic=-1 rdinit=/runtime-init $extra" \
        "$cpu" "$out/$name.log"; then
        cat "$out/$name.log" >&2
        die "QEMU $name did not finish successfully"
    fi
}
accepted()
{
    grep -Fq 'SAFEBASH_RUNTIME_READY:' "$1" &&
        grep -Fq 'SAFEBASH_RUNTIME_PASS: ABI, startup and regex' "$1" &&
        grep -Fq 'SAFEBASH_RUNTIME_FAULT_PASS: ARM heap mmap ENOMEM; status 1' "$1" &&
        ! grep -Fq 'SAFEBASH_RUNTIME_FAIL:' "$1"
}
for cpu in cortex-a57 max; do
    run_guest "$cpu" "$cpu" ''
    if ! accepted "$out/$cpu.log"; then
        cat "$out/$cpu.log" >&2
        die "$cpu guest checks failed"
    fi
done
run_guest negative cortex-a57 sash-runtime-negative-control
if accepted "$out/negative.log"; then die "negative control was accepted"; fi
grep -Fq 'runtime-abi-test: unexpected stdout' "$out/negative.log" ||
    die "negative control failed for the wrong reason"
grep -Fq 'SAFEBASH_RUNTIME_FAIL: component checks' "$out/negative.log" ||
    die "negative control did not reach the guest failure path"
printf 'AArch64 runtime passed on cortex-a57 and max; negative control rejected. Evidence: %s\n' "$out"
