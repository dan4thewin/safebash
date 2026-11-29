#!/usr/bin/env bash
# A bounded diskless guest; its caller owns the payload and result assertions.
set -euo pipefail
set -C
if [[ $# != 5 && $# != 6 ]]; then
    printf 'usage: %s KERNEL INITRD CMDLINE CPU NEW_LOG [SCRATCH]\n' "$0" >&2
    exit 1
fi
share=()
if [[ $# = 6 ]]; then
    [[ $6 = /* && $6 != / && $6 != *,* && -d $6 ]] || {
        echo 'guest scratch must be an absolute, non-root directory without commas' >&2
        exit 1
    }
    share=(-fsdev "local,id=spec,path=$6,security_model=passthrough"
           -device "virtio-9p-device,fsdev=spec,mount_tag=safebash")
fi
duration=${QEMU_GUEST_TIMEOUT:-180}
memory=${QEMU_GUEST_MEMORY:-512M}
[[ $duration =~ ^[1-9][0-9]*$ && $memory =~ ^[1-9][0-9]*[MG]$ ]] || {
    echo 'invalid guest timeout or memory size' >&2
    exit 1
}
exec timeout --kill-after=10 "$duration" "${QEMU_AARCH64:-qemu-system-aarch64}" \
    -no-user-config -nodefaults -machine virt -cpu "$4" -accel tcg \
    -m "$memory" -smp 1 -display none -monitor none -serial stdio \
    -no-reboot -net none -kernel "$1" -initrd "$2" -append "$3" \
    "${share[@]}" > "$5" 2>&1
