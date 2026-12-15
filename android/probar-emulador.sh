#!/usr/bin/env bash
# Prueba un APK en el emulador (o móvil) conectado por adb, como hace GitHub Actions:
#
#   android/probar-emulador.sh <archivo.apk> [carpeta para las capturas]
#
# Instala el APK (quitando antes la app, si estaba), le da «Acceso a todos los archivos», copia los dos PDF de prueba
# (tests/corpus: uno con texto y otro escaneado) a Download/ y los abre con «Abrir con», uno detrás de otro, como
# desde un gestor de archivos: cada uno va a la lista previa, donde se convierte con Ctrl+Intro. Cada uno tiene que
# dar su EPUB (junto al PDF o en Download/pdf-epub/). Deja capturas de la pantalla. Se ejecuta desde la raíz del repositorio.
set -euo pipefail

APK="$1"
CAPTURAS="${2:-$(mktemp -d)}"
PAQUETE=io.github.danimagan.pdfepub
CARPETA=/sdcard/Download/prueba-pdf-epub
mkdir -p "$CAPTURAS"

fallo() { echo "❌ FALLO: $*" >&2; adb exec-out screencap -p > "$CAPTURAS/fallo.png" 2> /dev/null || true; exit 1; }
bien() { echo "✅ $*"; }
captura() { adb exec-out screencap -p > "$CAPTURAS/$1.png"; }

adb get-state > /dev/null || fallo "no hay ningún emulador ni móvil conectado"
echo "Android $(adb shell getprop ro.build.version.release | tr -d '\r') · $(adb shell getprop ro.product.cpu.abi | tr -d '\r')"
adb uninstall "$PAQUETE" > /dev/null 2>&1 || true
adb install "$APK" > /dev/null || fallo "no se ha podido instalar $APK"
adb shell pm grant "$PAQUETE" android.permission.POST_NOTIFICATIONS 2> /dev/null || true
adb shell appops set "$PAQUETE" MANAGE_EXTERNAL_STORAGE allow
bien "Instalado: $(adb shell dumpsys package "$PAQUETE" | sed -n 's/.*versionName=//p' | head -1 | tr -d '\r')"

adb shell rm -rf "$CARPETA" /sdcard/Download/pdf-epub
adb shell mkdir -p "$CARPETA"
adb push tests/corpus/quijote.pdf tests/corpus/quijote-escaneado.pdf "$CARPETA/" > /dev/null
sleep 3

# El EPUB de $1, junto al PDF o en la carpeta de reserva de la app.
epub() {
    adb shell "ls $CARPETA/$1.epub /sdcard/Download/pdf-epub/$1.epub 2> /dev/null" | tr -d '\r' | head -1
}

for n in quijote quijote-escaneado; do
    # El PDF, como lo da un gestor de archivos: content:// de MediaStore (Android lo indexa al copiarlo)
    id=""
    for _ in $(seq 15); do
        id="$(adb shell "content query --uri content://media/external/file --projection _id \
                --where \"_data LIKE '%/prueba-pdf-epub/$n.pdf'\"" | sed -n 's/.*_id=\([0-9]*\).*/\1/p' | head -1)"
        [ -n "$id" ] && break
        sleep 2
    done
    [ -n "$id" ] || fallo "Android no ha indexado $n.pdf"
    adb shell am start -a android.intent.action.VIEW -t application/pdf -d "content://media/external/file/$id" \
        -n "$PAQUETE/.MainActivity" > /dev/null
    # Se abre la lista previa: en cuanto está revisado, Ctrl+Intro es «Convertir» (antes no hace nada)
    for i in $(seq 90); do
        [ -n "$(epub "$n")" ] && break
        [ "$i" = 3 ] && captura "$n-lista"
        adb shell input keycombination KEYCODE_CTRL_LEFT KEYCODE_ENTER
        sleep 2
    done
    [ -n "$(epub "$n")" ] || fallo "no ha aparecido $n.epub"
    sleep 2
    captura "$n-terminado"
    bien "Abrir con: $n.pdf → $(epub "$n")"
done

# El EPUB tiene que ser un ZIP de verdad
adb exec-out cat "$(epub quijote-escaneado)" > "$CAPTURAS/quijote-escaneado.epub"
[ "$(head -c 4 "$CAPTURAS/quijote-escaneado.epub" | od -An -c | tr -d ' ')" = 'PK003004' ] || fallo "el EPUB no es un ZIP"
bien "El EPUB del escaneado es correcto (capturas en $CAPTURAS)"
