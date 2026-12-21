#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export JAVA_HOME="${JAVA_HOME:-$PWD/.tools/jdk}"
export PATH="$JAVA_HOME/bin:$PATH"
tools="${BUILD_TOOLS:-$PWD/.tools/sdk/build-tools_r35_linux/android-15}"
jarfile="${ANDROID_JAR:-$PWD/.tools/sdk/platform-35_r02/android-35/android.jar}"
mkdir -p build .tools
bash zxing.sh
out=$(mktemp -d "$PWD/build/tmp.XXXXXX")
trap 'rm -rf "$out"' EXIT
mkdir "$out/classes"
javac -classpath .tools/zxing.jar -encoding UTF-8 -source 8 -target 8 -bootclasspath "$jarfile:$tools/core-lambda-stubs.jar" -d "$out/classes" android/*.java
"$tools/d8" --min-api 29 --lib "$jarfile" --output "$out" "$out"/classes/org/neuzot/dial/*.class .tools/zxing.jar
"$tools/aapt2" compile --dir android/res -o "$out/resources.zip"
"$tools/aapt2" link "$out/resources.zip" -A licenses -I "$jarfile" --manifest android/AndroidManifest.xml -o "$out/base.apk"
(cd "$out"; jar uf base.apk classes.dex)
"$tools/zipalign" -f 4 "$out/base.apk" "$out/aligned.apk"
if [[ ! -f .tools/debug.jks ]]; then
  keytool -genkeypair -alias debug -keystore .tools/debug.jks -storepass android -keypass android -keyalg RSA -validity 3650 -dname CN=NeuzotDialTest
fi
apk=build/neuzot-dial-debug.apk
"$tools/apksigner" sign --ks .tools/debug.jks --ks-pass pass:android --out "$apk" "$out/aligned.apk"
"$tools/apksigner" verify --verbose "$apk"
sha256sum "$apk"
