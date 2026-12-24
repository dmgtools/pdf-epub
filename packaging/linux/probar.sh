#!/usr/bin/env bash
# Pruebas de los paquetes de Linux, como root en un contenedor de cada distribución (GitHub Actions y, en local,
# packaging/linux/probar-en-contenedores.sh). Se ejecuta desde la raíz del repositorio, con los paquetes en dist/.
#
#   probar.sh preparar              instala lo que necesitan las pruebas: Xvfb, Mesa (OpenGL por software) y weston
#                                   si la distribución lo tiene; en Arch, además, las bibliotecas de un escritorio
#   probar.sh paquete deb|rpm       instala el paquete con apt, dnf o zypper y prueba lo instalado: la orden
#                                   pdf-epub, la app (convierte en una pantalla virtual y se cierra sola), que no
#                                   falte ninguna biblioteca, el lanzador, los iconos y el menú contextual (activado)
#   probar.sh desinstalar deb|rpm   lo desinstala: no queda nada, ni el menú contextual del usuario de prueba
#   probar.sh appimage              lo mismo con el AppImage (sin FUSE: se extrae y se ejecuta); menú desactivado
#   probar.sh targz                 lo mismo con el .tar.gz descomprimido; menú desactivado
#   probar.sh wayland ORDEN...      la app en Wayland (weston sin pantalla), si weston está
#
# La pantalla virtual es Xvfb (si no está, solo se prueba la orden pdf-epub y las bibliotecas).
set -euo pipefail

RAIZ="$(pwd)"
TMP="$(mktemp -d)"
USUARIO=prueba-pdf-epub
trap 'kill $(jobs -p) 2> /dev/null || true; rm -rf "$TMP"' EXIT

fallo() { echo "❌ FALLO: $*" >&2; exit 1; }
bien() { echo "✅ $*"; }

# Una carpeta con los dos PDF de prueba (uno con texto y otro escaneado).
libros() {
    local d="$TMP/libros-$1"
    mkdir -p "$d"
    cp "$RAIZ/tests/corpus/quijote.pdf" "$RAIZ/tests/corpus/quijote-escaneado.pdf" "$d/"
    echo "$d"
}

# Los dos EPUB tienen que estar en la carpeta $1 (y ningún .part).
epubs() {
    local d="$1"
    for n in quijote quijote-escaneado; do
        [ -s "$d/$n.epub" ] || { ls -la "$d"; fallo "no se ha creado $n.epub ($2)"; }
        [ "$(head -c 4 "$d/$n.epub" | od -An -c | tr -d ' ')" = 'PK003004' ] || fallo "$n.epub no es un ZIP ($2)"
    done
    ! ls "$d"/*.part > /dev/null 2>&1 || fallo "ha quedado un .part ($2)"
}

# La orden de terminal: convierte los dos libros (el escaneado, con OCR).
cli() {
    local d
    d="$(libros cli-$RANDOM)"
    timeout 300 "$@" "$d" || fallo "la orden pdf-epub ha fallado"
    epubs "$d" "orden pdf-epub"
    bien "Orden pdf-epub: convierte los dos libros (uno con OCR)"
}

# Cada archivo ELF de la carpeta, con sus bibliotecas resueltas: no puede faltar ninguna.
librerias() {
    local carpeta="$1" faltan=""
    while IFS= read -r -d '' f; do
        [ "$(head -c 4 "$f" | od -An -c | tr -d ' ')" = '177ELF' ] || continue
        local r
        r="$(LD_LIBRARY_PATH="$carpeta:$carpeta/ocr" ldd "$f" 2> /dev/null | grep 'not found' || true)"
        [ -z "$r" ] || faltan+="${f#"$carpeta"/}:"$'\n'"$r"$'\n'
    done < <(find "$carpeta" -type f -print0)
    [ -z "$faltan" ] || { echo "$faltan"; fallo "faltan bibliotecas del sistema"; }
    bien "Bibliotecas: no falta ninguna"
}

# Los textos de las licencias de terceros van en la carpeta de la app ($1).
licencias() {
    grep -q PDFium "$1/LICENCIAS-DE-TERCEROS.txt" || fallo "faltan las licencias de terceros"
    bien "Lleva las licencias de terceros"
}

xvfb() {
    command -v Xvfb > /dev/null || return 1
    if [ -z "${DISPLAY:-}" ]; then
        Xvfb :99 -screen 0 1280x800x24 -nolisten tcp > "$TMP/xvfb.log" 2>&1 &
        export DISPLAY=:99
        sleep 3
    fi
}

# La app: con PDF_EPUB_AUTOPRUEBA convierte lo que se le pasa, hace capturas, guarda el resumen y se cierra.
# $1: «si» o «no», si el menú contextual tiene que quedar puesto (depende de cómo esté instalada).
ventana() {
    local menu="$1"; shift
    local d prueba="$TMP/autoprueba-$RANDOM"
    d="$(libros app-$RANDOM)"
    export XDG_CONFIG_HOME="$TMP/config-$RANDOM" XDG_DATA_HOME="$TMP/datos-$RANDOM"
    PDF_EPUB_AUTOPRUEBA="$prueba" timeout 300 "$@" "$d" > "$TMP/app.log" 2>&1 \
        || { cat "$TMP/app.log"; fallo "la app no ha terminado bien ($*)"; }
    [ -s "$prueba/resumen.txt" ] || { cat "$TMP/app.log"; fallo "la app no ha llegado al resumen"; }
    cat "$prueba/resumen.txt"
    ls "$prueba"/*-resumen.png > /dev/null 2>&1 || fallo "falta la captura de la ventana con el resumen"
    epubs "$d" "app"
    bien "App: se abre, convierte los dos libros y llega al resumen ($(ls "$prueba"/*.png | wc -l) capturas)"
    local nautilus="$XDG_DATA_HOME/nautilus/scripts/pdf->epub"
    if [ "$menu" = si ]; then
        [ -d "$nautilus" ] && [ -f "$XDG_DATA_HOME/kio/servicemenus/pdf-epub.desktop" ] \
            && [ -f "$XDG_DATA_HOME/nemo/actions/pdf-epub-pdf.nemo_action" ] || fallo "no se ha puesto el menú contextual"
        bien "Menú contextual de Nautilus, Nemo y Dolphin puesto"
    else
        [ ! -e "$nautilus" ] || fallo "se ha puesto el menú contextual sin pedirlo"
        bien "Menú contextual sin poner (viene desactivado)"
    fi
    unset XDG_CONFIG_HOME XDG_DATA_HOME
}

instalar() {
    if command -v apt-get > /dev/null; then apt-get install -y -q --no-install-recommends "$RAIZ"/dist/pdf-epub_*_amd64.deb
    elif command -v zypper > /dev/null; then zypper -n install -y --allow-unsigned-rpm "$RAIZ"/dist/pdf-epub-*.x86_64.rpm
    else dnf install -y -q "$RAIZ"/dist/pdf-epub-*.x86_64.rpm; fi
}

desinstalar() {
    if command -v apt-get > /dev/null; then apt-get purge -y -q pdf-epub
    elif command -v zypper > /dev/null; then zypper -n remove -y pdf-epub
    else dnf remove -y -q pdf-epub; fi
}

# Ejecuta algo con los permisos del usuario de prueba (setpriv o runuser, de util-linux).
como_usuario() {
    if command -v setpriv > /dev/null; then
        env -i PATH=/usr/bin:/bin HOME="/home/$USUARIO" setpriv --reuid=1500 --regid=1500 --clear-groups "$@"
    else
        env -i PATH=/usr/bin:/bin HOME="/home/$USUARIO" runuser -u "$USUARIO" -- "$@"
    fi
}

# Un usuario normal con el menú contextual puesto por la app (como al abrirla él): al desinstalar se le quita.
usuario_con_menu() {
    getent passwd "$USUARIO" > /dev/null || useradd -m -u 1500 "$USUARIO" 2> /dev/null \
        || { echo "$USUARIO:x:1500:1500::/home/$USUARIO:/bin/sh" >> /etc/passwd; echo "$USUARIO:x:1500:" >> /etc/group;
             mkdir -p "/home/$USUARIO"; chown 1500:1500 "/home/$USUARIO"; }
    como_usuario /usr/bin/pdf-epub-app --integrar || fallo "--integrar ha fallado"
    [ -d "/home/$USUARIO/.local/share/nautilus/scripts/pdf->epub" ] || fallo "--integrar no ha puesto el menú"
    bien "El usuario de prueba tiene el menú contextual"
}

# Reintenta una orden (los repositorios de algunas distribuciones fallan a veces).
reintentar() { for i in 1 2 3 4; do "$@" && return 0; [ $i = 4 ] || sleep 20; done; return 1; }

orden="$1"; shift
case "$orden" in
    preparar)
        if command -v apt-get > /dev/null; then
            export DEBIAN_FRONTEND=noninteractive
            reintentar apt-get update -q
            reintentar apt-get install -y -q --no-install-recommends xvfb libgl1-mesa-dri libegl-mesa0 xauth passwd
            apt-get install -y -q --no-install-recommends weston 2> /dev/null || true
        elif command -v zypper > /dev/null; then
            reintentar zypper -n -q install -y xorg-x11-server-Xvfb Mesa-dri Mesa-libEGL1 shadow util-linux findutils
        elif command -v pacman > /dev/null; then
            pacman -Syu --noconfirm --needed -q findutils xorg-server-xvfb mesa fontconfig libxkbcommon libxkbcommon-x11 \
                wayland libx11 libxcb libxcursor libxi libxrandr gcc-libs weston > /dev/null
        else
            dnf install -y -q findutils shadow-utils util-linux mesa-dri-drivers mesa-libEGL
            dnf install -y -q xorg-x11-server-Xvfb 2> /dev/null \
                || { dnf install -y -q epel-release && dnf install -y -q weston; } || true
        fi ;;
    paquete)
        instalar
        [ "$(cat /usr/lib/pdf-epub/instalacion)" = "$1" ] || fallo "la marca de instalación no es «$1»"
        [ -f /usr/share/applications/pdf-epub.desktop ] || fallo "falta el lanzador"
        grep -q '^Exec="/usr/bin/pdf-epub-app" %F$' /usr/share/applications/pdf-epub.desktop || fallo "lanzador raro"
        [ -f /usr/share/icons/hicolor/256x256/apps/pdf-epub.png ] && [ -f /usr/share/icons/hicolor/scalable/apps/pdf-epub.svg ] \
            || fallo "faltan los iconos"
        bien "Instalado: marca «$1», lanzador e iconos"
        pdf-epub --version; pdf-epub-app --version
        librerias /usr/lib/pdf-epub
        licencias /usr/lib/pdf-epub
        cli pdf-epub
        if xvfb; then ventana si pdf-epub-app; else echo "⚪ Sin Xvfb: la ventana no se prueba"; fi
        usuario_con_menu ;;
    desinstalar)
        desinstalar
        quedan=""
        for r in /usr/lib/pdf-epub /usr/bin/pdf-epub /usr/bin/pdf-epub-app /usr/share/applications/pdf-epub.desktop; do
            if [ -e "$r" ] || [ -L "$r" ]; then quedan+=" $r"; fi
        done
        quedan+="$(find /usr/share/icons/hicolor -name 'pdf-epub.*' -printf ' %p' 2> /dev/null || true)"
        if getent passwd "$USUARIO" > /dev/null; then
            quedan+="$(find "/home/$USUARIO/.local/share" -name '*pdf-epub*' -printf ' %p' 2> /dev/null || true)"
            [ ! -e "/home/$USUARIO/.local/share/nautilus/scripts/pdf->epub" ] || quedan+=" (menú de Nautilus del usuario)"
        fi
        [ -z "$quedan" ] || fallo "la desinstalación ha dejado:$quedan"
        bien "Desinstalación limpia (también el menú contextual del usuario)" ;;
    appimage)
        archivo="$(readlink -f "$RAIZ"/dist/pdf-epub-*-x86_64.AppImage)"
        [ -x "$archivo" ] || chmod +x "$archivo"     # como hace quien lo descarga (los artefactos de Actions pierden el permiso)
        export APPIMAGE_EXTRACT_AND_RUN=1
        "$archivo" --version
        (cd "$TMP" && "$archivo" --appimage-extract > /dev/null)
        librerias "$TMP/squashfs-root/usr/lib/pdf-epub"
        licencias "$TMP/squashfs-root/usr/lib/pdf-epub"
        cli "$archivo" pdf-epub
        if xvfb; then ventana no "$archivo"; else echo "⚪ Sin Xvfb: la ventana no se prueba"; fi ;;
    targz)
        tar xzf "$RAIZ"/dist/pdf-epub-*-linux-x86_64.tar.gz -C "$TMP"
        [ "$(cat "$TMP/pdf-epub/instalacion")" = tar.gz ] || fallo "la marca de instalación no es «tar.gz»"
        librerias "$TMP/pdf-epub"
        licencias "$TMP/pdf-epub"
        cli "$TMP/pdf-epub/pdf-epub"
        if xvfb; then ventana no "$TMP/pdf-epub/pdf-epub-app"; else echo "⚪ Sin Xvfb: la ventana no se prueba"; fi ;;
    wayland)
        command -v weston > /dev/null || { echo "⚪ Sin weston: Wayland no se prueba"; exit 0; }
        export XDG_RUNTIME_DIR="$TMP/run"
        mkdir -m 700 "$XDG_RUNTIME_DIR"
        # Weston 10 o anterior (Ubuntu 22.04, Debian 12): el backend se llama por su biblioteca
        backend=headless
        [ "$(weston --version 2> /dev/null | sed -n 's/^weston \([0-9]*\).*/\1/p')" -ge 11 ] 2> /dev/null \
            || backend=headless-backend.so
        weston --backend="$backend" --socket=wayland-prueba --idle-time=0 > "$TMP/weston.log" 2>&1 &
        for _ in $(seq 30); do [ -S "$XDG_RUNTIME_DIR/wayland-prueba" ] && break; sleep 1; done
        [ -S "$XDG_RUNTIME_DIR/wayland-prueba" ] || { cat "$TMP/weston.log"; fallo "weston no ha arrancado"; }
        unset DISPLAY
        export WAYLAND_DISPLAY=wayland-prueba
        ventana "${MENU:-si}" "$@"
        bien "Wayland correcto" ;;
    *)
        sed -n '2,14p' "$0"; exit 1 ;;
esac
