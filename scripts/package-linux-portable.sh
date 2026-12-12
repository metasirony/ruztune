#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
release="${CARGO_TARGET_DIR:-target}/release"
out="$release/bundle/portable"
mkdir -p "$out"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
dir="$stage/RuzTune"
mkdir "$dir"
install -m755 "$release/ruztune" "$dir/ruztune"
install -m644 src-tauri/ruztune.desktop "$dir/"
install -m644 src-tauri/icons/128x128@2x.png "$dir/ruztune.png"
cat > "$dir/run.sh" <<'LAUNCH'
#!/bin/sh
set -eu
cd "$(dirname "$(readlink -f "$0")")"
mkdir -p data
exec ./ruztune "$@"
LAUNCH
chmod +x "$dir/run.sh"
archive="$out/RuzTune-linux-$(uname -m).tar.gz"
tar -C "$stage" -czf "$archive" RuzTune
echo "$archive"
