#!/usr/bin/env bash
# Construye el APK de «pdf->epub» sin Gradle: cargo-ndk + aapt2 + javac + d8 + zipalign + apksigner, todo del SDK y
# el NDK oficiales de Android.
#
#   android/construir-apk.sh [--variante github|play] [--sin-firmar] [abi...]     (por defecto: github, arm64-v8a y x86_64)
#
# - github: la del APK que se instala a mano (pide «Acceso a todos los archivos»; tendrá el actualizador).
# - play: esqueleto de la de Google Play, sin ese permiso (allí no se aprueba para un conversor) ni actualizador.
#
# Antes: herramientas/recursos.sh android-arm64 (y android-x64 para el emulador), que dejan PDFium, ONNX Runtime y
# los modelos del OCR en recursos/.
#
# PDF_EPUB_FEATURES añade características de Cargo (solo para pruebas: pruebas-actualizacion).
#
# Firma: con --sin-firmar queda sin firmar (pdf-epub-<versión>-<variante>-sin-firmar.apk), para firmarlo aparte con
# android/firmar-apk.sh, como hace GitHub Actions. Si no, con PDF_EPUB_KEYSTORE (y PDF_EPUB_KEYSTORE_CLAVE) se firma con
# la clave de la app, que nunca está en el repositorio; sin ellas, con la clave de depuración de Android (~/.android/debug.keystore): vale
# para probar, pero un APK firmado así no se puede actualizar con uno firmado con la clave de verdad.
set -euo pipefail

RAIZ="$(cd "$(dirname "$0")/.." && pwd)"
cd "$RAIZ"
VARIANTE=github
FIRMAR=si
ABIS=()
while [ $# -gt 0 ]; do
  case "$1" in
    --variante) VARIANTE="$2"; shift 2 ;;
    --sin-firmar) FIRMAR=no; shift ;;
    arm64-v8a|x86_64) ABIS+=("$1"); shift ;;
    *) echo "No sé qué es «$1»" >&2; exit 2 ;;
  esac
done
[ ${#ABIS[@]} -eq 0 ] && ABIS=(arm64-v8a x86_64)
[ "$VARIANTE" = github ] || [ "$VARIANTE" = play ] || { echo "Variante: github o play" >&2; exit 2; }

export ANDROID_HOME=${ANDROID_HOME:-$HOME/Android/Sdk}
export ANDROID_NDK_HOME=${ANDROID_NDK_HOME:-$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1)}
export ANDROID_NDK_ROOT=$ANDROID_NDK_HOME
BT=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)
export ANDROID_JAR=$(ls -d "$ANDROID_HOME"/platforms/android-* | sort -V | tail -1)/android.jar
MIN_SDK=28        # Android 9
TARGET_SDK=36     # Android 16

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
IFS=. read -r MAYOR MENOR PARCHE <<<"$VERSION"
VERSION_CODIGO=$((MAYOR * 10000 + MENOR * 100 + PARCHE))

OUT="$RAIZ/android/build"
rm -rf "$OUT" && mkdir -p "$OUT"/{lib,assets/ocr,gen,classes,dex,res}

# 1. Rust → libpdfepub.so por arquitectura, con PDFium y ONNX Runtime al lado
for abi in "${ABIS[@]}"; do
  case $abi in
    arm64-v8a) triple=aarch64-linux-android; recursos=recursos/android-arm64 ;;
    x86_64)    triple=x86_64-linux-android;  recursos=recursos/android-x64 ;;
  esac
  [ -f "$recursos/libpdfium.so" ] || { echo "Falta $recursos: herramientas/recursos.sh ${recursos#recursos/}" >&2; exit 1; }
  CARACTERISTICAS=()
  [ "$VARIANTE" = play ] && CARACTERISTICAS=(--no-default-features --features play)
  # Solo para pruebas (herramientas/probar-actualizacion.sh): PDF_EPUB_FEATURES=pruebas-actualizacion
  [ -n "${PDF_EPUB_FEATURES:-}" ] && CARACTERISTICAS+=(--features "$PDF_EPUB_FEATURES")
  # --locked: con las versiones exactas de Cargo.lock, como Windows y Linux; si no cuadra, error en vez de cambiarlas
  cargo ndk -t "$abi" --platform "$MIN_SDK" rustc --locked -p pdf-epub-app --lib --profile android --crate-type cdylib \
    "${CARACTERISTICAS[@]}"
  mkdir -p "$OUT/lib/$abi"
  cp "target/$triple/android/libpdf_epub_app.so" "$OUT/lib/$abi/libpdfepub.so"
  cp "$recursos/libpdfium.so" "$recursos/libonnxruntime.so" "$OUT/lib/$abi/"
done
cp "${recursos}/ocr/"{det.onnx,rec.onnx,dict.txt} "$OUT/assets/ocr/"
python3 -I herramientas/licencias.py "${recursos#recursos/}"
cp "$recursos/LICENCIAS-DE-TERCEROS.txt" "$OUT/assets/"

# 2. Manifiesto de la variante y recursos (el icono de la app de ui/icono y el de las notificaciones)
sed -e "s/@@VERSION@@/$VERSION/" -e "s/@@VERSION_CODIGO@@/$VERSION_CODIGO/" android/AndroidManifest.xml \
  | if [ "$VARIANTE" = play ]; then grep -v "VARIANTE-GITHUB"; else cat; fi > "$OUT/AndroidManifest.xml"
"$BT/aapt2" compile --dir "$RAIZ/ui/icono/android/res" -o "$OUT/res/icono.zip"
"$BT/aapt2" compile --dir "$RAIZ/android/res" -o "$OUT/res/propios.zip"
"$BT/aapt2" link -o "$OUT/base.apk" --manifest "$OUT/AndroidManifest.xml" -I "$ANDROID_JAR" \
  --min-sdk-version "$MIN_SDK" --target-sdk-version "$TARGET_SDK" \
  --java "$OUT/gen" -A "$OUT/assets" -0 onnx \
  "$OUT/res/icono.zip" "$OUT/res/propios.zip"

# 3. Java → classes.dex
javac -source 17 -target 17 -Xlint:-options -Xlint:deprecation -classpath "$ANDROID_JAR" -d "$OUT/classes" \
  $(find android/java "$OUT/gen" -name '*.java')
"$BT/d8" --release --min-api "$MIN_SDK" --lib "$ANDROID_JAR" --output "$OUT/dex" $(find "$OUT/classes" -name '*.class')

# 4. classes.dex y las bibliotecas (sin comprimir, para cargarlas directamente desde el APK)
python3 -I - "$OUT" <<'PY'
import sys, zipfile, pathlib
out = pathlib.Path(sys.argv[1])
with zipfile.ZipFile(out / "base.apk", "a") as z:
    z.write(out / "dex/classes.dex", "classes.dex", compress_type=zipfile.ZIP_DEFLATED)
    for so in sorted((out / "lib").rglob("*.so")):
        z.write(so, "lib/" + so.relative_to(out / "lib").as_posix(), compress_type=zipfile.ZIP_STORED)
PY

# 5. Alinear a 16 KB (lo exige Android 15 y posteriores) y firmar
"$BT/zipalign" -P 16 -f 4 "$OUT/base.apk" "$OUT/alineado.apk"
APK="$OUT/pdf-epub-$VERSION-$VARIANTE.apk"
if [ "$FIRMAR" = no ]; then
  APK="${APK%.apk}-sin-firmar.apk"
  cp "$OUT/alineado.apk" "$APK"
elif [ -n "${PDF_EPUB_KEYSTORE:-}" ]; then
  android/firmar-apk.sh "$OUT/alineado.apk" "$APK"
else
  KS=$HOME/.android/debug.keystore
  [ -f "$KS" ] || { mkdir -p "$(dirname "$KS")"; keytool -genkeypair -keystore "$KS" -storepass android \
    -keypass android -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10000 \
    -dname "CN=Android Debug,O=Android,C=US" >/dev/null; }
  "$BT/apksigner" sign --ks "$KS" --ks-pass pass:android --out "$APK" "$OUT/alineado.apk"
  echo "⚠️  Firmado con la clave de depuración (solo para probar)"
fi
rm -f "$OUT/base.apk" "$OUT/alineado.apk"
ls -la "$APK"
