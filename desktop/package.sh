#!/usr/bin/env bash
# Ship only the native Wayland editor and its user-level installer.
set -euo pipefail
cd "$(dirname "$0")"
if [[ "$(rustc -vV | awk '/^host:/ {print $2}')" != x86_64-unknown-linux-gnu ]]; then
    echo 'Linux x86_64에서 빌드해 주세요.' >&2
    exit 1
fi
out="${NEUZOT_DIAL_DIST:-$PWD/../build/dist}"
mkdir -p "$out"
stage=$(mktemp -d "$out/.stage.XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT

export CARGO_TARGET_DIR="$PWD/../build/dist-target"
export CARGO_PROFILE_RELEASE_STRIP=symbols
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=/builduser"$'\x1f'"--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"$'\x1f'"--remap-path-prefix=$PWD=/src/neuzot-dial-desktop"
cargo build --release --locked
exe="$CARGO_TARGET_DIR/release/neuzot-dial-desktop"
if grep -aFq -e "$HOME/" -e "$PWD/" -e '/home/' -e '/Users/' "$exe"; then
    echo '실행 파일에 개인 빌드 경로가 남아 있습니다.' >&2
    exit 1
fi
read -r app version < <("$exe" --version)
name="$app-$version-linux-x86_64"
dir="$stage/$name"
mkdir "$dir"
install -m755 "$exe" "$dir/"
install -m644 packaging/{install.py,vendor_rule.py,"$app.desktop.in","$app.svg"} "$dir/"
sed "s/@VERSION@/$version/g" packaging/README.md > "$dir/README.md"
python3 packaging/notices.py > "$dir/THIRD-PARTY-NOTICES.txt"
python3 packaging/test_install.py "$dir"
tar --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner -C "$stage" -cf - "$name" |
    gzip -n > "$stage/$name.tar.gz"
(cd "$stage" && sha256sum "$name.tar.gz" > SHA256SUMS)
mv "$stage/$name.tar.gz" "$stage/SHA256SUMS" "$out/"
echo "$out/$name.tar.gz"
