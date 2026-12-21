#!/usr/bin/env bash
# Keep the path recorded by the user's systemd service stable across builds.
set -euo pipefail
cd "$(dirname "$0")"
cargo build --locked --release
target=$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
mkdir -p ../build
temp=$(mktemp ../build/dial-desktop.XXXXXX)
trap 'rm -f "$temp"' EXIT
install -m 0755 "$target/release/neuzot-dial-desktop" "$temp"
mv -f "$temp" ../build/neuzot-dial-desktop
realpath ../build/neuzot-dial-desktop
