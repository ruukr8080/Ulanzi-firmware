#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export PATH="${JAVA_HOME:-$PWD/.tools/jdk}/bin:$PATH"
bash zxing.sh
ip=${1:?Usage: ./pair.sh PC_LAN_IP}
key=${2:-$HOME/.config/neuzot-dial/phone.key}
mkdir -p build/qr
javac -cp .tools/zxing.jar -d build/qr android/{Pairing,Wire}.java pc/ShowQR.java
exec java -cp build/qr:.tools/zxing.jar org.neuzot.dial.ShowQR "$ip" "$key"
