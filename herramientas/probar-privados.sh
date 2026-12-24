#!/usr/bin/env bash
# Convierte los PDF privados (privado/pdfs y privado/pdfs_dificiles) y devuelve SOLO números: cada documento es doc-01,
# doc-02… Nunca salen textos, títulos, nombres de archivo ni mensajes de error. Es la única forma en que un agente de IA
# puede usar esos documentos (ver CLAUDE.md). Los EPUB quedan en privado/salida, para mirarlos a mano.
#
#   herramientas/probar-privados.sh [opciones de pdf-epub, p. ej. --modo texto]
set -euo pipefail
RAIZ="$(cd "$(dirname "$0")/.." && pwd)"
RECURSOS="$RAIZ/recursos/linux-x64"
SALIDA="$RAIZ/privado/salida"
JAR="$RAIZ/recursos/.descargas/epubcheck-5.4.0/epubcheck.jar"
cargo build --profile medir --quiet --manifest-path "$RAIZ/Cargo.toml" -p pdf-epub

# Una carpeta nueva con enlaces duros: el PDF original ni se copia ni se toca
rm -rf "$SALIDA" && mkdir -p "$SALIDA"
n=0
while IFS= read -r -d '' pdf; do
  n=$((n + 1))
  ln "$pdf" "$SALIDA/$(printf 'doc-%02d' "$n").pdf"
done < <(find "$RAIZ/privado/pdfs" "$RAIZ/privado/pdfs_dificiles" -type f -iname '*.pdf' -print0 | sort -z)

uno() {
  local doc="$1"; shift
  local r epubcheck=- estado=fallo fijo=no
  r=$("$RAIZ/target/medir/pdf-epub" --pdfium "$RECURSOS" --ocr "$RECURSOS/ocr" --sustituir "$@" "$SALIDA/$doc.pdf" 2>/dev/null || true)
  # El número que acompaña a cada palabra, o `-` si no está
  num() { local v; v=$(grep -oP "$1" <<< "$r" | head -1) || true; echo "${v:--}"; }
  if grep -q '✅' <<< "$r"; then estado=bien; elif grep -q '🟠' <<< "$r"; then estado=revisar; fi
  if grep -q 'como imagen' <<< "$r"; then fijo=si; fi
  if [ -f "$SALIDA/$doc.epub" ] && [ -f "$JAR" ]; then
    epubcheck=$(java -jar "$JAR" -q "$SALIDA/$doc.epub" 2>&1 | grep -cE '^(ERROR|FATAL|WARNING)' || true)
  fi
  echo "$doc estado=$estado paginas=$(num '\d+(?= págs\.)') fijo=$fijo capitulos=$(num '\d+(?= capítulos)')" \
    "imagenes=$(num '\d+(?= imágenes)') ocr=$(num '(?<=OCR en )\d+') confianza=$(num '(?<=confianza )\d+')" \
    "segundos=$(num '[\d.]+(?= s\))') epubcheck=$epubcheck"
}
export -f uno; export RAIZ RECURSOS SALIDA JAR

# De tres en tres (el OCR gasta mucha memoria). Segunda barrera: solo pasan líneas «doc-NN clave=valor…»
seq -f 'doc-%02g' "$n" | xargs -P 3 -I{} bash -c 'uno "$@"' _ {} "$@" 2>/dev/null \
  | grep -E '^doc-[0-9]{2,3}( [a-z]+=[a-z0-9.-]{1,12})+$' | sort | tee "$SALIDA/resultado.txt"
awk '{ for (i = 2; i <= NF; i++) { split($i, c, "="); if (c[1] == "estado") e[c[2]]++; if (c[1] == "epubcheck") v += c[2]; if (c[1] == "segundos") s += c[2] } }
  END { printf "total docs=%d bien=%d revisar=%d fallo=%d epubcheck=%d segundos=%d\n", NR, e["bien"], e["revisar"], e["fallo"], v, s }' "$SALIDA/resultado.txt"
