#!/usr/bin/env bash
# Empaqueta la app ya compilada para Linux x86_64: .deb, .rpm, AppImage y .tar.gz, en dist/.
#
#   packaging/linux/empaquetar.sh [carpeta de los ejecutables]     (por defecto, target/release)
#
# PAQUETES="deb rpm appimage targz" (por defecto, todos) elige cuáles se hacen.
#
# Necesita los ejecutables `pdf-epub-app` y `pdf-epub` (cargo build --release), los recursos de linux-x64
# (herramientas/recursos.sh linux-x64), cargo y python3 (herramientas/licencias.py), mksquashfs (squashfs-tools) y curl. Descarga nfpm (goreleaser/nfpm, hace el
# .deb y el .rpm) y el arranque de AppImage (AppImage/type2-runtime, revisado el 09/12/2026: sin red, firmado con
# GPG y 0/70 en VirusTotal) solo si coinciden con su SHA-256 fijada.
#
# Para que valga en todos los Linux con glibc 2.34 o posterior (Ubuntu 22.04, Debian 12, AlmaLinux 9…), GitHub
# Actions compila en AlmaLinux 9. Compilado en un sistema más nuevo, solo vale para ese y los posteriores.
#
# Cada paquete deja junto al ejecutable el archivo `instalacion` (deb, rpm o tar.gz): así la app sabe cómo
# actualizarse y si el menú contextual viene activado (crates/app/src/paquete.rs). El AppImage no lo necesita.
set -euo pipefail

RAIZ="$(cd "$(dirname "$0")/../.." && pwd)"
BIN="$(readlink -f "${1:-$RAIZ/target/release}")"
RECURSOS="$RAIZ/recursos/linux-x64"
DIST="$RAIZ/dist"
OBRA="$DIST/obra-linux"
HERRAMIENTAS="$RAIZ/recursos/.descargas"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$RAIZ/Cargo.toml" | head -1)"
DESTINO=/usr/lib/pdf-epub
PAQUETES="${PAQUETES:-deb rpm appimage targz}"
hacer() { [[ " $PAQUETES " == *" $1 "* ]]; }

NFPM_URL="https://github.com/goreleaser/nfpm/releases/download/v2.49.0/nfpm_2.49.0_Linux_x86_64.tar.gz"
NFPM_SUMA="2afaa5ffb5e3493402e31e7c67a5a1fb42133e3f66fc315ca0051934125561c7"
RUNTIME_URL="https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64"
RUNTIME_SUMA="2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d"

paso() { printf '\n== %s\n' "$*"; }
fallo() { echo "❌ $*" >&2; exit 1; }

# Descarga $1 en $3 si no está, y comprueba su SHA-256 ($2).
descargar() {
    if [ ! -f "$3" ]; then
        curl -fsSL --retry 3 -o "$3.part" "$1"
        mv "$3.part" "$3"
    fi
    echo "$2  $3" | sha256sum -c --quiet - || { rm -f "$3"; fallo "la suma SHA-256 de $(basename "$3") no coincide: se borra"; }
}

for f in "$BIN/pdf-epub-app" "$BIN/pdf-epub" "$RECURSOS/libpdfium.so" "$RECURSOS/ocr/libonnxruntime.so" \
         "$RECURSOS/ocr/det.onnx" "$RECURSOS/ocr/rec.onnx" "$RECURSOS/ocr/dict.txt"; do
    [ -f "$f" ] || fallo "falta $f"
done
command -v mksquashfs > /dev/null || fallo "falta mksquashfs (paquete squashfs-tools)"
[ -n "$VERSION" ] || fallo "no se encuentra la versión en Cargo.toml"
glibc="$(objdump -T "$BIN/pdf-epub-app" 2> /dev/null | grep -oE 'GLIBC_[0-9.]+' | sort -Vu | tail -1 || true)"
echo "pdf-epub $VERSION · necesita ${glibc:-?}"
case "$glibc" in GLIBC_2.3[5-9]|GLIBC_2.[4-9]*) echo "⚠️  Compilado con una glibc más nueva que la 2.34: no vale para AlmaLinux 9 ni Ubuntu 22.04" ;; esac

rm -rf "$OBRA"
mkdir -p "$OBRA" "$HERRAMIENTAS" "$DIST"
rm -f "$DIST"/pdf-epub_*_amd64.deb "$DIST"/pdf-epub-*.x86_64.rpm "$DIST"/pdf-epub-*-x86_64.AppImage \
      "$DIST"/pdf-epub-*-linux-x86_64.tar.gz

paso "La app con sus bibliotecas"
APP="$OBRA/pdf-epub"
mkdir -p "$APP/ocr"
install -m 755 "$BIN/pdf-epub-app" "$BIN/pdf-epub" "$APP/"
install -m 644 "$RECURSOS/libpdfium.so" "$APP/"
install -m 644 "$RECURSOS/ocr/libonnxruntime.so" "$RECURSOS/ocr/det.onnx" "$RECURSOS/ocr/rec.onnx" \
    "$RECURSOS/ocr/dict.txt" "$APP/ocr/"
python3 -I "$RAIZ/herramientas/licencias.py" linux-x64
install -m 644 "$RAIZ/LICENSE" "$RECURSOS/LICENCIAS-DE-TERCEROS.txt" "$APP/"
"$APP/pdf-epub-app" --version
"$APP/pdf-epub" --version

if hacer deb || hacer rpm; then
paso ".deb y .rpm (nfpm)"
descargar "$NFPM_URL" "$NFPM_SUMA" "$HERRAMIENTAS/nfpm.tar.gz"
tar xzf "$HERRAMIENTAS/nfpm.tar.gz" -C "$OBRA" nfpm
echo deb > "$OBRA/instalacion-deb"
echo rpm > "$OBRA/instalacion-rpm"
"$APP/pdf-epub-app" --lanzador /usr/bin/pdf-epub-app > "$OBRA/pdf-epub.desktop"
iconos=""
for png in "$RAIZ"/ui/icono/png/pdf-epub-*.png; do
    lado="$(basename "$png" .png)"; lado="${lado#pdf-epub-}"
    iconos+="  - src: $png
    dst: /usr/share/icons/hicolor/${lado}x${lado}/apps/pdf-epub.png
    file_info: {mode: 0644}
"
done
cat > "$OBRA/nfpm.yaml" << FIN
name: pdf-epub
arch: amd64
platform: linux
version: $VERSION
release: 1
section: text
priority: optional
maintainer: dmgtools <2649530+danimagan@users.noreply.github.com>
description: |
  Conversor PDF a EPUB: convierte libros en PDF a EPUB sin conexión.
  Converteix llibres en PDF a EPUB sense connexió. Converts PDF books to EPUB offline.
vendor: dmgtools
homepage: https://github.com/dmgtools/pdf-epub
license: MIT
contents:
  - src: $APP
    dst: $DESTINO
    type: tree
  - src: $OBRA/instalacion-deb
    dst: $DESTINO/instalacion
    packager: deb
    file_info: {mode: 0644}
  - src: $OBRA/instalacion-rpm
    dst: $DESTINO/instalacion
    packager: rpm
    file_info: {mode: 0644}
  - src: $DESTINO/pdf-epub-app
    dst: /usr/bin/pdf-epub-app
    type: symlink
  - src: $DESTINO/pdf-epub
    dst: /usr/bin/pdf-epub
    type: symlink
  - src: $OBRA/pdf-epub.desktop
    dst: /usr/share/applications/pdf-epub.desktop
    file_info: {mode: 0644}
  - src: $RAIZ/ui/icono/pdf-epub.svg
    dst: /usr/share/icons/hicolor/scalable/apps/pdf-epub.svg
    file_info: {mode: 0644}
$iconos
scripts:
  postinstall: $RAIZ/packaging/linux/despues.sh
  preremove: $RAIZ/packaging/linux/antes-de-quitar.sh
  postremove: $RAIZ/packaging/linux/despues.sh
overrides:
  deb:
    depends:
      - libc6 (>= 2.34)
      - libgcc-s1
      - libstdc++6
      - libfontconfig1
      - libxkbcommon0
      - libxkbcommon-x11-0
      - libegl1
      - libwayland-client0
      - libwayland-cursor0
      - libwayland-egl1
      - libx11-6
      - libx11-xcb1
      - libxcb1
      - libxcursor1
      - libxi6
      - libxrandr2
    recommends:
      - xdg-desktop-portal
      - pkexec | policykit-1
  rpm:
    depends:
      - libc.so.6(GLIBC_2.34)(64bit)
      - libgcc_s.so.1()(64bit)
      - libstdc++.so.6()(64bit)
      - libfontconfig.so.1()(64bit)
      - libxkbcommon.so.0()(64bit)
      - libxkbcommon-x11.so.0()(64bit)
      - libEGL.so.1()(64bit)
      - libwayland-client.so.0()(64bit)
      - libwayland-cursor.so.0()(64bit)
      - libwayland-egl.so.1()(64bit)
      - libX11.so.6()(64bit)
      - libX11-xcb.so.1()(64bit)
      - libxcb.so.1()(64bit)
      - libXcursor.so.1()(64bit)
      - libXi.so.6()(64bit)
      - libXrandr.so.2()(64bit)
    recommends:
      - xdg-desktop-portal
      - /usr/bin/pkexec
rpm:
  group: Applications/Publishing
  summary: Conversor PDF a EPUB
FIN
if hacer deb; then "$OBRA/nfpm" package -f "$OBRA/nfpm.yaml" -p deb -t "$DIST/pdf-epub_${VERSION}_amd64.deb"; fi
if hacer rpm; then "$OBRA/nfpm" package -f "$OBRA/nfpm.yaml" -p rpm -t "$DIST/pdf-epub-${VERSION}-1.x86_64.rpm"; fi
fi

if hacer appimage; then
paso "AppImage"
descargar "$RUNTIME_URL" "$RUNTIME_SUMA" "$HERRAMIENTAS/runtime-x86_64"
APPDIR="$OBRA/AppDir"
mkdir -p "$APPDIR/usr/lib"
cp -a "$APP" "$APPDIR/usr/lib/pdf-epub"
install -m 755 "$RAIZ/packaging/linux/AppRun" "$APPDIR/AppRun"
# El .desktop y el icono de la raíz los usan las herramientas que integran AppImages (AppImageLauncher, Gear Lever…)
"$APP/pdf-epub-app" --lanzador pdf-epub-app > "$APPDIR/pdf-epub.desktop"
install -m 644 "$RAIZ/ui/icono/png/pdf-epub-256.png" "$APPDIR/pdf-epub.png"
ln -s pdf-epub.png "$APPDIR/.DirIcon"
mksquashfs "$APPDIR" "$OBRA/AppDir.squashfs" -comp zstd -root-owned -noappend -no-xattrs -no-progress -quiet
APPIMAGE="$DIST/pdf-epub-${VERSION}-x86_64.AppImage"
cat "$HERRAMIENTAS/runtime-x86_64" "$OBRA/AppDir.squashfs" > "$APPIMAGE"
chmod 755 "$APPIMAGE"
fi

if hacer targz; then
paso ".tar.gz"
echo tar.gz > "$APP/instalacion"
tar -C "$OBRA" --owner=0 --group=0 --numeric-owner -czf "$DIST/pdf-epub-${VERSION}-linux-x86_64.tar.gz" pdf-epub
rm "$APP/instalacion"
fi

paso "Hecho"
ls -l "$DIST"/pdf-epub_*_amd64.deb "$DIST"/pdf-epub-*.x86_64.rpm "$DIST"/pdf-epub-*-x86_64.AppImage \
      "$DIST"/pdf-epub-*-linux-x86_64.tar.gz 2> /dev/null || true
