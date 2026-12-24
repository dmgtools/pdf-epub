#!/usr/bin/env bash
# Escribe las notas de la Release de una versión: los cambios (su sección de CHANGELOG.md) y, debajo, las descargas
# ordenadas en tablas como en el README. GitHub muestra la lista de archivos («Assets») por orden alfabético, sin
# forma de cambiarlo, así que las tablas son la forma ordenada de encontrar cada archivo.
#
#   herramientas/notas-release.sh <versión> <propietario/repositorio>    (desde la raíz del repositorio)
#
# Lo usa el workflow al crear la Release; también sirve para rehacer las notas de una ya publicada:
#   herramientas/notas-release.sh 1.0.1 dmgtools/pdf-epub > notas.md && gh release edit v1.0.1 --notes-file notas.md
#
# Los botones de descarga son los mismos del README (README.md, tabla «Descargar»): si cambian allí, cambiarlos aquí.
set -euo pipefail

v=${1:?Uso: $0 <versión> <propietario/repositorio>}
repo=${2:?Uso: $0 <versión> <propietario/repositorio>}
etiqueta="v$v"
d="https://github.com/$repo/releases/download/$etiqueta"
raiz="https://github.com/$repo/blob/$etiqueta/"

# --- Los cambios: la sección «## [x.y.z] …» de CHANGELOG.md, sin su título (ya lo lleva la Release) ---
# Los enlaces relativos (README.md, SECURITY.md…) no funcionan en la página de la Release: van a los del repositorio
if [ -f CHANGELOG.md ]; then
  awk -v v="$v" '$0 ~ "^## .*\\[" v "\\]" {s=1; next} /^## / {s=0} s' CHANGELOG.md \
    | sed -E "s#\]\(([^):#]+\.md)#](${raiz}\1#g"
fi

# El logotipo de Windows (cuatro cuadrados blancos): Simple Icons ya no tiene el de Microsoft
windows='logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCI%2BPHBhdGggZmlsbD0iI2ZmZiIgZD0iTTAgMGgxMXYxMUgwem0xMyAwaDExdjExSDEzek0wIDEzaDExdjExSDB6bTEzIDBoMTF2MTFIMTN6Ii8%2BPC9zdmc%2B'
boton() {   # boton <texto alternativo> <tipo> <color> <logotipo> <archivo>
  printf '[![%s](https://img.shields.io/badge/Descargar-%s-%s?%s)](%s/%s)' "$1" "$2" "$3" "$4" "$d" "$5"
}

exe="pdf-epub-$v-windows-x64-instalador.exe"
zip="pdf-epub-$v-windows-x64-portable.zip"
deb="pdf-epub_${v}_amd64.deb"
rpm="pdf-epub-$v-1.x86_64.rpm"
appimage="pdf-epub-$v-x86_64.AppImage"
targz="pdf-epub-$v-linux-x86_64.tar.gz"
apk="pdf-epub-$v-android-arm64.apk"

cat <<EOF

## 📥 Descargas

| Sistema | Descarga | Para quién | Se actualiza sola |
|---|---|---|---|
| 🪟 **Windows**<br>10 (1703+) y 11 | $(boton "Descargar el instalador para Windows" .exe 0078D6 "$windows" "$exe") | **Instalador** (lo recomendado).<br>Sin permisos de administrador | ✅ |
| | $(boton "Descargar la versión portable para Windows" .zip 0078D6 "$windows" "$zip") | **Portable**: sin instalar,<br>descomprimir y abrir | ❌ Avisa |
| 🐧 **Linux**<br>64 bits | $(boton "Descargar el paquete .deb" .deb A81D33 "logo=debian&logoColor=white" "$deb") | Ubuntu 22.04+,<br>Debian 12+, Linux Mint… | ✅ |
| | $(boton "Descargar el paquete .rpm" .rpm 51A2DA "logo=fedora&logoColor=white" "$rpm") | Fedora, AlmaLinux,<br>Rocky y RHEL 9+, openSUSE | ✅ |
| | $(boton "Descargar el AppImage" AppImage 2E7EBF "logo=appimage&logoColor=white" "$appimage") | Cualquier distribución<br>con glibc 2.34+, sin instalar | ✅ |
| | $(boton "Descargar el comprimido .tar.gz" .tar.gz FCC624 "logo=linux&logoColor=white" "$targz") | Sin instalar:<br>descomprimir y abrir | ❌ Avisa |
| 🤖 **Android**<br>9 o posterior | $(boton "Descargar el APK para Android" APK 3DDC84 "logo=android&logoColor=white" "$apk") | Móviles y tabletas<br>(arm64) | ✅ |

### 🧩 Instrucciones de instalar

| Idioma | Texto (Bloc de notas) | Markdown |
|---|---|---|
| Castellano | [INSTALAR-$v.txt]($d/INSTALAR-$v.txt) | [INSTALAR-$v.md]($d/INSTALAR-$v.md) |
| Català | [INSTALAR-${v}_ca.txt]($d/INSTALAR-${v}_ca.txt) | [INSTALAR-${v}_ca.md]($d/INSTALAR-${v}_ca.md) |
| English | [INSTALAR-${v}_en.txt]($d/INSTALAR-${v}_en.txt) | [INSTALAR-${v}_en.md]($d/INSTALAR-${v}_en.md) |

### 🔒 Comprobar las descargas

[\`SHA256SUMS.txt\`]($d/SHA256SUMS.txt) tiene la suma SHA-256 de todos los archivos ([firma]($d/SHA256SUMS.txt.minisig)). Cada archivo lleva además su firma [minisign](https://github.com/jedisct1/minisign) y una atestación de procedencia de GitHub. Cómo comprobarlas: [README › Seguridad y privacidad](https://github.com/$repo#-seguridad-y-privacidad).

| Archivo | Firma minisign |
|---|---|
EOF
for f in "$exe" "$zip" "$deb" "$rpm" "$appimage" "$targz" "$apk" \
         "INSTALAR-$v.txt" "INSTALAR-$v.md" "INSTALAR-${v}_ca.txt" "INSTALAR-${v}_ca.md" \
         "INSTALAR-${v}_en.txt" "INSTALAR-${v}_en.md"; do
  printf '| [%s](%s/%s) | [.minisig](%s/%s.minisig) |\n' "$f" "$d" "$f" "$d" "$f"
done
