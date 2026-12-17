#!/bin/bash
# Build the augmentor's corpus from real programs: every source the native
# spec suite compiles successfully and the tour, plus C++ fixtures when present.
# Each program is exported to checked JSON IR with the given compiler. An
# earlier harvest's sources and IR are removed first, so none outlives the
# suite that produced it.
#
# usage: harvest.sh SASH CORPUS
# Runs the spec files standalone; serialize it with other spec campaigns.
set -euo pipefail
sash=$(realpath "$1")
corpus=$(realpath -m "$2")
root=$(cd "$(dirname "$0")/../.." && pwd)
rm -rf "$corpus/src" "$corpus/ir"
mkdir -p "$corpus/src" "$corpus/ir"

wrapper="$corpus/sash-harvest"
cat > "$wrapper" <<WRAP
#!/bin/bash
# Run the real compiler; on success keep any -c source.
"$sash" "\$@"
rc=\$?
if [ \$rc = 0 ]; then
    prev=
    for a in "\$@"; do
        if [ "\$prev" = -c ]; then
            h=\$(printf '%s' "\$a" | sha256sum | cut -c1-16)
            printf '%s' "\$a" > "$corpus/src/\$h.sb"
        fi
        prev=\$a
    done
fi
exit \$rc
WRAP
chmod +x "$wrapper"

release=$(dirname "$sash")
cd "$root/spec"
for f in *.sh; do
    case $f in common.sh|run.sh|convert.sh) continue ;; esac
    PATH="$release:$PATH" SASH="$wrapper" SASH_MODE=native \
        timeout 600 bash "$f" >/dev/null 2>&1 3>/dev/null || true
done
cp "$root"/docs/tour/*.sb "$corpus/src/"
if [ -e "$root/sash-cpp" ] || [ -L "$root/sash-cpp" ]; then
    cp "$root"/sash-cpp/tests/generated/*.sb "$corpus/src/"
fi

exported=0 skipped=0
for src in "$corpus"/src/*.sb; do
    ir="$corpus/ir/$(basename "$src" .sb).json"
    if "$sash" --emit-ir "$src" > "$ir" 2>/dev/null; then
        exported=$((exported + 1))
    else
        rm -f "$ir"; skipped=$((skipped + 1))
    fi
done
echo "corpus: $exported exported, $skipped need options the plain export does not supply"
