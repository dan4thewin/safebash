#!/usr/bin/env bash
# Independent LLVM/Rust toolchain and guest-kernel check, not a sash spec sweep.
set -euo pipefail

die() { printf 'aarch64-qemu-check: %s\n' "$*" >&2; exit 1; }
[[ $# == 5 ]] || die "usage: $0 SYSROOT KERNEL INITRD ARM_STRACE NEW_OUTPUT_DIR"
sysroot=$(realpath -e -- "$1")
kernel=$(realpath -e -- "$2")
initrd=$(realpath -e -- "$3")
strace=$(realpath -e -- "$4")
out=$(realpath -m -- "$5")
mkdir -m 700 -- "$out"
mkdir -p -- "$out/payload/usr/bin"

clang=${CLANG:-clang}
rustc=${RUSTC:-rustc}
linker=${LD_LLD:-ld.lld}
qemu=${QEMU_AARCH64:-qemu-system-aarch64}
{
    "$clang" --version
    "$rustc" -vV
    "$linker" --version
    "$qemu" --version
} > "$out/tools.txt"
sha256sum -- "$kernel" "$initrd" "$strace" > "$out/inputs.sha256"

cat > "$out/probe.c" <<'C'
#include <setjmp.h>
#include <stdint.h>
#if !defined(__aarch64__) || !defined(__linux__)
#error This probe requires AArch64 Linux.
#endif
_Static_assert(sizeof(void *) == 8, "64-bit pointers required");
_Static_assert(sizeof(jmp_buf) >= 176, "target jump buffer required");
_Static_assert(_Alignof(jmp_buf) >= 8, "aligned target jump buffer required");
int probe_from_c(uintptr_t argc) { return argc == 1 ? 0 : 7; }
C
cat > "$out/probe.rs" <<'RUST'
#![no_std]
unsafe extern "C" {
    fn probe_from_c(argc: usize) -> i32;
}
#[unsafe(no_mangle)]
pub extern "C" fn probe_from_rust(argc: usize) -> i32 {
    unsafe { probe_from_c(argc) }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    loop { core::hint::spin_loop(); }
}
RUST
cat > "$out/start.S" <<'ASM'
.text
.global _start
.type _start, %function
_start:
    ldr x0, [sp]
    bl probe_from_rust
    mov x19, x0
    mov x0, #1
    adr x1, message
    mov x2, #18
    mov x8, #64
    svc #0
    cmp x0, #18
    mov x0, #99
    csel x0, x19, x0, eq
    mov x8, #94
    svc #0
    brk #0
.size _start, .-_start
message:
    .ascii "aarch64-toolchain\n"
.section .note.GNU-stack,"",%progbits
ASM

"$rustc" --edition=2024 --crate-type=lib --emit=obj \
    --target=aarch64-unknown-linux-gnu -C panic=abort -C opt-level=2 \
    "$out/probe.rs" -o "$out/rust.o"
"$clang" --target=aarch64-unknown-linux-gnu --sysroot="$sysroot" \
    -nostdlibinc -isystem "$sysroot/usr/include/aarch64-linux-gnu" \
    -isystem "$sysroot/usr/include" -ffreestanding -O2 -H \
    -c "$out/probe.c" -o "$out/c.o" 2> "$out/headers.txt"
"$clang" --target=aarch64-unknown-linux-gnu -c "$out/start.S" -o "$out/start.o"
"$linker" -m aarch64elf -static --gc-sections -z noexecstack \
    -o "$out/payload/sash-probe" "$out/start.o" "$out/rust.o" "$out/c.o"
readelf -h -l "$out/payload/sash-probe" > "$out/elf.txt"
grep -Eq 'Machine:[[:space:]]+AArch64' "$out/elf.txt" || die "wrong output architecture"
grep -Eq 'Class:[[:space:]]+ELF64' "$out/elf.txt" || die "wrong output ELF class"
if grep -q INTERP "$out/elf.txt"; then die "probe is not static"; fi
readelf -h "$strace" > "$out/strace-elf.txt"
grep -Eq 'Machine:[[:space:]]+AArch64' "$out/strace-elf.txt" || die "strace is not AArch64"
cp -- "$strace" "$out/payload/usr/bin/strace"
printf 'aarch64-toolchain\n' > "$out/payload/sash-probe-expected"

cat > "$out/payload/sash-probe-init" <<'INIT'
#!/bin/sh
PATH=/usr/sbin:/usr/bin:/sbin:/bin
export PATH
finish() { /bin/busybox sync; /bin/busybox poweroff -f; exit 1; }
fail()
{
    echo "SAFEBASH_TOOLCHAIN_FAIL: $*"
    for file in /probe-success.err /probe-nonzero.err /probe-fault.err; do
        [ ! -s "$file" ] || cat "$file"
    done
    finish
}
mount -t proc proc /proc || fail "mount proc"
[ "$(uname -m)" = aarch64 ] || fail "wrong kernel architecture"
echo "SAFEBASH_TOOLCHAIN_READY: $(uname -sr)"
if /sash-probe > /probe-success.out 2> /probe-success.err; then status=0; else status=$?; fi
[ "$status" = 0 ] || fail "success status=$status"
cmp -s /sash-probe-expected /probe-success.out || fail "success stdout"
[ ! -s /probe-success.err ] || fail "success stderr"
if /sash-probe nonzero > /probe-nonzero.out 2> /probe-nonzero.err; then status=0; else status=$?; fi
expected=7
case " $(cat /proc/cmdline) " in
    *" sash-probe-negative-control "*) expected=8 ;;
esac
[ "$status" = "$expected" ] || fail "nonzero status=$status expected=$expected"
cmp -s /sash-probe-expected /probe-nonzero.out || fail "nonzero stdout"
[ ! -s /probe-nonzero.err ] || fail "nonzero stderr"
if strace -qq -e trace=write -e inject=write:error=EIO:when=1 \
    -o /probe-fault.trace /sash-probe > /probe-fault.out 2> /probe-fault.err; then
    status=0
else
    status=$?
fi
[ "$status" = 99 ] || fail "injected write status=$status"
[ ! -s /probe-fault.out ] || fail "injected write produced stdout"
[ ! -s /probe-fault.err ] || fail "injected write stderr"
grep -Eq '^write\(1, "aarch64-toolchain\\n", 18\)[[:space:]]*= -1 EIO .*[(]INJECTED[)]$' \
    /probe-fault.trace || fail "missing target write injection"
cat /probe-fault.trace
echo "SAFEBASH_GUEST_FAULT_PASS: ARM write EIO; status 99"
echo "SAFEBASH_TOOLCHAIN_PASS: stdout exact; statuses 0 and 7"
finish
INIT
chmod 755 "$out/payload/sash-probe-init"
(
    cd "$out/payload"
    printf '%s\0' sash-probe-init sash-probe sash-probe-expected usr/bin/strace |
        cpio --null --create --format=newc --owner=0:0 --quiet | gzip -n
) > "$out/payload.gz"
cat "$initrd" "$out/payload.gz" > "$out/initrd.gz"

run_guest()
{
    local name=$1 extra=$2
    if ! timeout 180 "$qemu" -no-user-config -nodefaults -machine virt \
        -cpu cortex-a57 -accel tcg -m 512M -smp 1 -display none -monitor none \
        -serial stdio -no-reboot -net none -kernel "$kernel" -initrd "$out/initrd.gz" \
        -append "console=ttyAMA0 loglevel=3 panic=-1 rdinit=/sash-probe-init $extra" \
        > "$out/$name.log" 2>&1; then
        cat "$out/$name.log" >&2
        die "QEMU $name did not finish successfully"
    fi
}
accepted()
{
    grep -Fq 'SAFEBASH_TOOLCHAIN_READY:' "$1" &&
        grep -Fq 'SAFEBASH_TOOLCHAIN_PASS: stdout exact; statuses 0 and 7' "$1" &&
        grep -Fq 'SAFEBASH_GUEST_FAULT_PASS: ARM write EIO; status 99' "$1" &&
        ! grep -Fq 'SAFEBASH_TOOLCHAIN_FAIL:' "$1"
}
run_guest positive ''
if ! accepted "$out/positive.log"; then
    cat "$out/positive.log" >&2
    die "guest checks failed"
fi
run_guest negative sash-probe-negative-control
if accepted "$out/negative.log"; then die "negative control was accepted"; fi
grep -Fq 'SAFEBASH_TOOLCHAIN_FAIL: nonzero status=7 expected=8' "$out/negative.log" ||
    die "negative control failed for the wrong reason"
cat "$out/positive.log"
printf 'AArch64 toolchain/QEMU check passed; negative control rejected. Evidence: %s\n' "$out"
