#!/bin/bash
set -eu
export PATH=/usr/sbin:/usr/bin:/sbin:/bin LC_ALL=C
trap 'printf "SASH_SPEC_GUEST_EXIT=%s\n" "$?"; /bin/busybox sync; /bin/busybox poweroff -f' EXIT

mount -t proc proc /proc
mount -t sysfs sysfs /sys
mount -t devtmpfs devtmpfs /dev
mkdir -p /dev/shm
mount -t tmpfs -o nosuid,nodev,mode=1777 tmpfs /dev/shm
while IFS= read -r module; do
    /bin/busybox insmod "/$module"
done </sash-spec-modules
mapfile -d '' -t config </sash-spec-config
work=${config[0]}
uid=${config[1]}
gid=${config[2]}
groups=${config[3]}
mkdir -p "$work"
mount -t 9p -o trans=virtio,version=9p2000.L,cache=none safebash "$work"

mount --bind "$work/tmp" /tmp
ln -s /proc/self/fd /dev/fd
ln -s /proc/self/fd/0 /dev/stdin
ln -s /proc/self/fd/1 /dev/stdout
ln -s /proc/self/fd/2 /dev/stderr
printf 'root:x:0:0:root:/root:/bin/bash\nspec:x:%s:%s:spec:%s/home:/bin/bash\n' \
    "$uid" "$gid" "$work" >/etc/passwd
printf 'root:x:0:\nspec:x:%s:\n' "$gid" >/etc/group
printf 'sash-spec\n' >/etc/hostname

setpriv --reuid "$uid" --regid "$gid" --groups "$groups" \
    env -i HOME="$work/home" USER=spec LOGNAME=spec SHELL=/bin/bash LC_ALL=C \
    PATH="$work/repo/target/release:/usr/bin:/bin:/usr/sbin:/sbin" \
    TMPDIR="$work/tmp" SASH="$work/repo/target/release/sash" \
    SASH_QEMU_WORK="$work" \
    python3 "$work/repo/contrib/qemu-spec-guest.py" </dev/null
