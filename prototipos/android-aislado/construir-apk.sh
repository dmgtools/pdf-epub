#!/usr/bin/env bash
# Construye el APK del prototipo para el emulador (x86_64), sin Gradle, como android/construir-apk.sh.
set -euo pipefail
cd "$(dirname "$0")"
RECURSOS=../../recursos/android-x64
export ANDROID_HOME=${ANDROID_HOME:-$HOME/Android/Sdk}
export ANDROID_NDK_HOME=${ANDROID_NDK_HOME:-$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1)}
export ANDROID_NDK_ROOT=$ANDROID_NDK_HOME
BT=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)
JAR=$(ls -d "$ANDROID_HOME"/platforms/android-* | sort -V | tail -1)/android.jar
export ANDROID_JAR=$JAR
OUT=build
rm -rf "$OUT" && mkdir -p "$OUT"/{lib/x86_64,classes,dex}
cargo ndk -t x86_64 --platform 28 build --release
cp target/x86_64-linux-android/release/libprotoaislado.so "$RECURSOS/libpdfium.so" "$RECURSOS/libonnxruntime.so" "$OUT/lib/x86_64/"
javac -source 17 -target 17 -Xlint:-options -classpath "$JAR" -d "$OUT/classes" $(find android/java -name '*.java')
"$BT/d8" --min-api 28 --lib "$JAR" --output "$OUT/dex" $(find "$OUT/classes" -name '*.class')
"$BT/aapt2" link -o "$OUT/base.apk" --manifest android/AndroidManifest.xml -I "$JAR" --min-sdk-version 28 --target-sdk-version 36
python3 -I - "$OUT" <<'PY'
import sys, zipfile, pathlib
out = pathlib.Path(sys.argv[1])
with zipfile.ZipFile(out / "base.apk", "a") as z:
    z.write(out / "dex/classes.dex", "classes.dex", compress_type=zipfile.ZIP_DEFLATED)
    for so in sorted((out / "lib").rglob("*.so")):
        z.write(so, "lib/" + so.relative_to(out / "lib").as_posix(), compress_type=zipfile.ZIP_STORED)
PY
"$BT/zipalign" -P 16 -f 4 "$OUT/base.apk" "$OUT/alineado.apk"
"$BT/apksigner" sign --ks "$HOME/.android/debug.keystore" --ks-pass pass:android --out "$OUT/prototipo-aislado.apk" "$OUT/alineado.apk"
ls -la "$OUT/prototipo-aislado.apk"
