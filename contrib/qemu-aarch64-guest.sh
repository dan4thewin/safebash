#!/usr/bin/env bash
# A bounded diskless guest; its caller owns the payload and result assertions.
set -euo pipefail
set -C
if [[ $# != 5 ]]; then
    printf 'usage: %s KERNEL INITRD CMDLINE CPU NEW_LOG\n' "$0" >&2
    exit 1
fi
exec timeout 180 "${QEMU_AARCH64:-qemu-system-aarch64}" \
    -no-user-config -nodefaults -machine virt -cpu "$4" -accel tcg \
    -m 512M -smp 1 -display none -monitor none -serial stdio \
    -no-reboot -net none -kernel "$1" -initrd "$2" -append "$3" > "$5" 2>&1
