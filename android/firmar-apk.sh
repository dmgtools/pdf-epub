#!/usr/bin/env bash
# Firma un APK con la clave de la app y comprueba que ha quedado firmado con ella y bien alineado:
#
#   PDF_EPUB_KEYSTORE=… PDF_EPUB_KEYSTORE_CLAVE=… android/firmar-apk.sh <sin firmar.apk> <firmado.apk>
#
# La clave nunca está en el repositorio. Lo usan android/construir-apk.sh y, en GitHub Actions, el trabajo «firmar».
set -euo pipefail

ENTRADA="$1" SALIDA="$2"
# El certificado de la app en los móviles donde ya está instalada: con otro, Android no la actualizaría
HUELLA=581333218ea0867811eb9e93c7ca6bdf3f74c6607f8fc9f1153db0377e38ba55
BT=$(ls -d "${ANDROID_HOME:-$HOME/Android/Sdk}"/build-tools/* | sort -V | tail -1)

"$BT/apksigner" sign --ks "$PDF_EPUB_KEYSTORE" --ks-pass env:PDF_EPUB_KEYSTORE_CLAVE \
  --ks-key-alias "${PDF_EPUB_KEYSTORE_ALIAS:-pdf-epub}" --v4-signing-enabled false --out "$SALIDA" "$ENTRADA"
certificado="$("$BT/apksigner" verify --print-certs "$SALIDA")"
echo "$certificado"
if ! grep -q "SHA-256 digest: $HUELLA" <<< "$certificado"; then
  rm -f "$SALIDA"
  echo "❌ El APK no está firmado con la clave de pdf-epub: se borra" >&2; exit 1
fi
"$BT/zipalign" -c -P 16 4 "$SALIDA" || { echo "❌ El APK firmado no está alineado a 16 KB" >&2; exit 1; }
echo "✅ $SALIDA"
