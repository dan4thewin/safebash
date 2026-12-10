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

compiler_root=${config[4]:-}
if [[ -n $compiler_root ]]; then
    # Keep compiler inputs resident without changing their guest pathnames.
    for path in compiler/target/release compiler/sash-rt/target/release \
        compiler/sash-rt/target/trace/release repo/sash-rt/target/release \
        repo/sash-rt/target/trace/release; do
        mkdir -p "/sash-spec-inputs/${path%/*}"
        cp -a "$work/$path" "/sash-spec-inputs/$path"
        mount --bind "/sash-spec-inputs/$path" "$work/$path"
        mount -o remount,bind,ro "$work/$path"
    done
    mkdir -p "$compiler_root/sash" "$compiler_root/sash-rt/target/release" \
        "$compiler_root/sash-rt/target/trace/release"
    ln -s "$work/compiler/sash-rt/target/release/libsash_rt.a" \
        "$compiler_root/sash-rt/target/release/libsash_rt.a"
    ln -s "$work/compiler/sash-rt/target/trace/release/libsash_rt.a" \
        "$compiler_root/sash-rt/target/trace/release/libsash_rt.a"
    if [[ ! -e /bin/ld ]]; then
        ln -s /usr/bin/ld /bin/ld
    fi
fi

setpriv --reuid "$uid" --regid "$gid" --groups "$groups" \
    env -i HOME="$work/home" USER=spec LOGNAME=spec SHELL=/bin/bash LC_ALL=C \
    PATH="$work/repo/target/release:/usr/bin:/bin:/usr/sbin:/sbin" \
    TMPDIR="$work/tmp" SASH="$work/repo/target/release/sash" \
    SASH_QEMU_WORK="$work" \
    python3 -B "$work/repo/contrib/qemu-spec-guest.py" </dev/null
