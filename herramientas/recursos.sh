#!/usr/bin/env bash
# Descarga las bibliotecas y los modelos que la app lleva dentro, de sus fuentes oficiales, y comprueba la
# SHA-256 de cada archivo. Nada de esto entra en el repositorio (ver .gitignore).
#
#   herramientas/recursos.sh [linux-x64|win-x64|android-arm64|android-x64]   (por defecto: linux-x64)
#
# Deja en recursos/<plataforma>/: PDFium, ONNX Runtime y los modelos de OCR (carpeta ocr/), listos para ir
# junto al ejecutable. Con PDF_EPUB_COPIAR=1 también los copia a target/release/ (para desarrollar).
# También las licencias de PDFium y ONNX Runtime (carpeta licencias/), para herramientas/licencias.py.
# En Android, android/construir-apk.sh mete las bibliotecas en lib/<abi>/ del APK y los modelos en sus assets.
set -euo pipefail

PLATAFORMA="${1:-linux-x64}"
RAIZ="$(cd "$(dirname "$0")/.." && pwd)"
DESTINO="$RAIZ/recursos/$PLATAFORMA"
CACHE="$RAIZ/recursos/.descargas"
mkdir -p "$DESTINO/ocr" "$CACHE"

# Versiones fijadas (revisadas el 07/12/2026; PDFium, el 24/12/2026)
PDFIUM_VERSION="chromium%2F8230"   # bblanchon/pdfium-binaries, atestación verificada (24/12/2026)
ORT_VERSION="1.32.0"               # Microsoft.ML.OnnxRuntime (NuGet oficial, firmado por Microsoft)
MODELOS="https://huggingface.co/PaddlePaddle"  # PP-OCRv6 tiny oficiales (Apache-2.0)

declare -A SUMA=(
  [pdfium-linux-x64.tgz]=c6574db9540041abed514ec5ab51a764a281b9c36bee764b81397ac39ead63a8
  [pdfium-win-x64.tgz]=87e9e231c61305fb571cd18e2fa19f9d95a2f3604bd2214a82153da9bfaebdfa
  [pdfium-android-arm64.tgz]=ed3c3ea004f2ebba30b1f9f3866a6fdf16895cf2be135a7d276441e10d07cae8
  [pdfium-android-x64.tgz]=922abf8b534ad141235f4b8ae42281782b48d7d9d17fc6f91bd290949bc4f1a1
  [onnxruntime-$ORT_VERSION.nupkg]=a9150bc2992cbbb6722070da9910e1ffa989a8bfc67bdd5bb8e745ca755641db
  [det.onnx]=193bab7a04fca699a6c82e6abb5b81bdb28177f0abd4062552b04908dafb19f8
  [rec.onnx]=9ef676d6ed3c88256a2d92c640c44f25b0c40947e111b14b8be8f594091563e6
)

# sacar <zip> <archivo de dentro> <carpeta>: lo extrae sin su ruta (unzip -j). Sin unzip (Git Bash de los runners de
# Windows), con Python
sacar() {
  if command -v unzip > /dev/null; then
    unzip -o -q -j "$1" "$2" -d "$3"
  else
    local py; py="$(command -v python3 || command -v python)"
    "$py" -I -c 'import os, sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as z, open(os.path.join(sys.argv[3], os.path.basename(sys.argv[2])), "wb") as f:
    f.write(z.read(sys.argv[2]))' "$1" "$2" "$3"
  fi
}

bajar() { # bajar <nombre> <url>
  local f="$CACHE/$1"
  local esperada="${SUMA[$1]:-}"
  if [ -z "$esperada" ]; then
    echo "❌ $1 no tiene suma SHA-256 fijada en este script" >&2; exit 1
  fi
  # Lo que hay en la caché de una versión anterior (otra suma) se descarta y se vuelve a bajar
  if [ -f "$f" ] && ! echo "$esperada  $f" | sha256sum -c --quiet - > /dev/null 2>&1; then
    echo "↻ $1 es de otra versión: se vuelve a descargar"
    rm -f "$f"
  fi
  if [ ! -f "$f" ]; then
    echo "↓ $1"
    curl -sfL --retry 3 -o "$f.part" "$2"
    mv "$f.part" "$f"
  fi
  if ! echo "$esperada  $f" | sha256sum -c --quiet -; then
    echo "❌ La suma SHA-256 de $1 no coincide: se borra" >&2; rm -f "$f"; exit 1
  fi
}

# Las licencias que traen PDFium y ONNX Runtime
licencias() {
  rm -rf "$DESTINO/licencias"
  mkdir -p "$DESTINO/licencias/pdfium" "$DESTINO/licencias/onnxruntime"
  # Sin conservar el dueño: como root en un contenedor (compilar-almalinux.sh), luego no se podrían borrar
  tar xzf "$CACHE/pdfium-$PLATAFORMA.tgz" --no-same-owner -C "$DESTINO/licencias/pdfium" LICENSE licenses
  for f in LICENSE ThirdPartyNotices.txt; do
    sacar "$CACHE/onnxruntime-$ORT_VERSION.nupkg" "$f" "$DESTINO/licencias/onnxruntime"
  done
}

case "$PLATAFORMA" in
  linux-x64)
    bajar pdfium-linux-x64.tgz "https://github.com/bblanchon/pdfium-binaries/releases/download/$PDFIUM_VERSION/pdfium-linux-x64.tgz"
    tar xzf "$CACHE/pdfium-linux-x64.tgz" -C "$CACHE" lib/libpdfium.so
    cp "$CACHE/lib/libpdfium.so" "$DESTINO/"
    ORT_LIB=libonnxruntime.so
    PDFIUM_LIB=libpdfium.so
    ;;
  win-x64)
    bajar pdfium-win-x64.tgz "https://github.com/bblanchon/pdfium-binaries/releases/download/$PDFIUM_VERSION/pdfium-win-x64.tgz"
    tar xzf "$CACHE/pdfium-win-x64.tgz" -C "$CACHE" bin/pdfium.dll
    cp "$CACHE/bin/pdfium.dll" "$DESTINO/"
    ORT_LIB=onnxruntime.dll   # solo el motor de CPU; onnxruntime_providers_shared.dll es para GPU
    PDFIUM_LIB=pdfium.dll
    ;;
  android-arm64|android-x64)
    # PDFium: atestación de bblanchon/pdfium-binaries verificada el 24/12/2026 (gh attestation verify)
    bajar "pdfium-$PLATAFORMA.tgz" "https://github.com/bblanchon/pdfium-binaries/releases/download/$PDFIUM_VERSION/pdfium-$PLATAFORMA.tgz"
    rm -rf "$CACHE/lib"
    tar xzf "$CACHE/pdfium-$PLATAFORMA.tgz" -C "$CACHE" lib/libpdfium.so
    cp "$CACHE/lib/libpdfium.so" "$DESTINO/"
    # ONNX Runtime para Android: el que trae el paquete NuGet oficial de Microsoft (runtimes/android/native/
    # onnxruntime.aar), el mismo paquete firmado que el de escritorio. El AAR de Maven Central está firmado con una
    # clave PGP que los servidores de claves dan por revocada, así que no se usa.
    case "$PLATAFORMA" in android-arm64) ABI=arm64-v8a ;; *) ABI=x86_64 ;; esac
    bajar "onnxruntime-$ORT_VERSION.nupkg" "https://api.nuget.org/v3-flatcontainer/microsoft.ml.onnxruntime/$ORT_VERSION/microsoft.ml.onnxruntime.$ORT_VERSION.nupkg"
    sacar "$CACHE/onnxruntime-$ORT_VERSION.nupkg" runtimes/android/native/onnxruntime.aar "$CACHE"
    sacar "$CACHE/onnxruntime.aar" "jni/$ABI/libonnxruntime.so" "$DESTINO/"
    bajar det.onnx "$MODELOS/PP-OCRv6_tiny_det_onnx/resolve/main/inference.onnx"
    bajar rec.onnx "$MODELOS/PP-OCRv6_tiny_rec_onnx/resolve/main/inference.onnx"
    cp "$CACHE/det.onnx" "$CACHE/rec.onnx" "$RAIZ/recursos/ocr/dict.txt" "$DESTINO/ocr/"
    licencias
    echo "✅ recursos/$PLATAFORMA listo"
    exit 0
    ;;
  *)
    echo "Plataforma aún no preparada: $PLATAFORMA (se añadirá en su fase)" >&2; exit 2 ;;
esac

bajar "onnxruntime-$ORT_VERSION.nupkg" "https://api.nuget.org/v3-flatcontainer/microsoft.ml.onnxruntime/$ORT_VERSION/microsoft.ml.onnxruntime.$ORT_VERSION.nupkg"
sacar "$CACHE/onnxruntime-$ORT_VERSION.nupkg" "runtimes/$PLATAFORMA/native/$ORT_LIB" "$DESTINO/ocr/"

bajar det.onnx "$MODELOS/PP-OCRv6_tiny_det_onnx/resolve/main/inference.onnx"
bajar rec.onnx "$MODELOS/PP-OCRv6_tiny_rec_onnx/resolve/main/inference.onnx"
cp "$CACHE/det.onnx" "$CACHE/rec.onnx" "$RAIZ/recursos/ocr/dict.txt" "$DESTINO/ocr/"
licencias

if [ "${PDF_EPUB_COPIAR:-0}" = 1 ]; then
  case "$PLATAFORMA" in
    win-x64) DIRS=("$RAIZ/target/x86_64-pc-windows-msvc/release") ;;
    *)       DIRS=("$RAIZ/target/release" "$RAIZ/target/release/examples") ;;
  esac
  for d in "${DIRS[@]}"; do
    mkdir -p "$d"; cp "$DESTINO/$PDFIUM_LIB" "$d/"; mkdir -p "$d/ocr"; cp "$DESTINO"/ocr/* "$d/ocr/"
  done
fi
echo "✅ Recursos de $PLATAFORMA en $DESTINO"
