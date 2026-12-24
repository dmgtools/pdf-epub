#!/usr/bin/env python3
"""Reúne en recursos/<plataforma>/LICENCIAS-DE-TERCEROS.txt las licencias de todo lo que va dentro de la app: las
bibliotecas de Rust de ese sistema, PDFium, ONNX Runtime, los modelos de PaddleOCR, los iconos y, en Linux, el arranque
del AppImage.

  python3 -I herramientas/licencias.py linux-x64|win-x64|android-arm64|android-x64

Antes, herramientas/recursos.sh con la misma plataforma: deja en su carpeta «licencias» las de PDFium y ONNX Runtime. Las
bibliotecas que no traen el texto de su licencia usan el de packaging/licencias. Si a alguna le falta, es un error: hay
que añadir ahí su texto.
"""
import html
import json
import pathlib
import re
import subprocess
import sys

RAIZ = pathlib.Path(__file__).resolve().parent.parent
FIJAS = RAIZ / "packaging/licencias"
SISTEMAS = {"linux-x64": "x86_64-unknown-linux-gnu", "win-x64": "x86_64-pc-windows-msvc",
            "android-arm64": "aarch64-linux-android", "android-x64": "x86_64-linux-android"}
ES_LICENCIA = re.compile(r"(?i)^(licen[cs]e|copying|copyright|notice|unlicense)")
CABECERA = """\
Conversor PDF a EPUB usa estas bibliotecas, cada una con su licencia. Los textos van detrás de la lista.
Conversor PDF a EPUB fa servir aquestes biblioteques, cadascuna amb la seva llicència. Els textos van darrere de la llista.
Conversor PDF a EPUB uses these libraries, each under its own license. The texts come after the list.

"""


def leer(f):
    return f.read_text("utf-8", "replace").removeprefix("\ufeff").replace("\r\n", "\n").strip()


def leer_html(f):
    """Una página de licencias como texto: la de la biblioteca estándar de Rust, que va dentro de PDFium. Repite cientos
    de veces las mismas licencias: cada una sale entera la primera vez, y las demás dicen dónde está."""
    def texto(trozo):
        trozo = html.unescape(re.sub(r"<[^>]*>", "", trozo))
        return re.sub(r"\n\s*\n", "\n\n", re.sub(r"(?m)^[ \t]+|[ \t]+$", "", trozo)).strip()

    vistos, partes, biblioteca = {}, [], ""
    # Los <pre> quedan en los trozos impares: su texto no se toca, solo se le quitan los códigos del HTML
    for i, trozo in enumerate(re.split(r"(?s)<pre[^>]*>(.*?)</pre>", leer(f))):
        if i % 2 == 0:
            partes.append(texto(re.sub(r"(?s)<head>.*?</head>", "", trozo)))
            titulos = re.findall(r"(?s)<h3[^>]*>(.*?)</h3>", trozo)
            biblioteca = texto(titulos[-1]) if titulos else biblioteca
        else:
            licencia = html.unescape(trozo).strip("\n").rstrip()
            donde = f"{biblioteca}, {partes[-1].splitlines()[-1]}"
            primera = vistos.setdefault(licencia, donde)
            partes.append(licencia if primera == donde else f"(Same text as in {primera}, above.)")
    return "\n\n".join(filter(None, partes))


def bibliotecas(sistema):
    """Las que acaban dentro de los ejecutables, sin las que solo sirven para compilar o probar."""
    def cargo(*args):
        return subprocess.run(["cargo", *args, "--locked"], cwd=RAIZ, stdout=subprocess.PIPE, check=True,
                              encoding="utf-8").stdout

    # En Android solo va la app, sin la orden de terminal
    paquetes = ["-p", "pdf-epub-app"] + ([] if "android" in sistema else ["-p", "pdf-epub"])
    arbol = cargo("tree", "--target", sistema, "--edges", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}",
                  *paquetes)
    dentro = {tuple(linea.split()[:2]) for linea in arbol.splitlines() if linea.strip()}
    todas = json.loads(cargo("metadata", "--format-version", "1", "--filter-platform", sistema))["packages"]
    return sorted((p for p in todas if p["source"] and (p["name"], "v" + p["version"]) in dentro),
                  key=lambda p: (p["name"], p["version"]))


def textos(p):
    """Los textos de licencia de una biblioteca de Rust."""
    carpeta, licencia = pathlib.Path(p["manifest_path"]).parent, p["license"] or ""
    suyos = [leer(f) for f in sorted(carpeta.iterdir()) if f.is_file() and ES_LICENCIA.match(f.name)]
    if not suyos and (carpeta / "LICENSES").is_dir():
        # Slint se puede usar con tres licencias; la app usa la «Royalty-free»
        varias = sorted((carpeta / "LICENSES").iterdir())
        suyos = [leer(f) for f in varias if "Royalty-free" in f.name] or [leer(f) for f in varias if f.stem in licencia]
    if not suyos:
        for id_ in ("Apache-2.0", "BSL-1.0"):
            if id_ in licencia:
                return [leer(FIJAS / f"{id_}.txt")]
        if licencia == "MIT":
            autores = ", ".join(re.sub(r"\s*<[^>]*>", "", a) for a in p["authors"]) or f"{p['name']} contributors"
            return [leer(FIJAS / "MIT.txt").replace("{AUTORES}", autores)]
    return suyos


def main():
    # En Windows, Python escribe en cp1252, que no tiene el ✅, y con -I no hace caso de PYTHONUTF8
    sys.stdout.reconfigure(encoding="utf-8")
    if len(sys.argv) != 2 or sys.argv[1] not in SISTEMAS:
        sys.exit(f"Uso: licencias.py {'|'.join(SISTEMAS)}")
    recursos = RAIZ / "recursos" / sys.argv[1]
    pdfium, onnx = recursos / "licencias/pdfium", recursos / "licencias/onnxruntime"
    apache = leer(FIJAS / "Apache-2.0.txt")
    rust = bibliotecas(SISTEMAS[sys.argv[1]])
    cuales = [
        ("PDFium (BSD-3-Clause)", "https://pdfium.googlesource.com/pdfium/",
         [leer(pdfium / "LICENSE"), *(f"{f.stem}\n\n{(leer_html if f.suffix == '.html' else leer)(f)}"
                                      for f in sorted((pdfium / "licenses").iterdir()))]),
        ("ONNX Runtime (MIT)", "https://github.com/microsoft/onnxruntime",
         [leer(onnx / "LICENSE"), leer(onnx / "ThirdPartyNotices.txt")]),
        ("PaddleOCR, modelos PP-OCRv6 (Apache-2.0)", "https://github.com/PaddlePaddle/PaddleOCR",
         [leer(FIJAS / "PaddleOCR.txt")]),
        ("Material Symbols (Apache-2.0)", "https://github.com/google/material-design-icons", [apache])
        if "android" in sys.argv[1] else
        ("Fluent System Icons (MIT)", "https://github.com/microsoft/fluentui-system-icons",
         [leer(FIJAS / "Fluent-System-Icons.txt")]),
        ("Rust, biblioteca estándar (MIT OR Apache-2.0)", "https://github.com/rust-lang/rust", [apache])]
    if sys.argv[1] == "linux-x64":
        cuales.append(("type2-runtime, solo en el AppImage (MIT)", "https://github.com/AppImage/type2-runtime",
                       [leer(FIJAS / "AppImage-type2-runtime.txt")]))
    if any(p["name"] == "skia-bindings" for p in rust):
        cuales.append(("Skia (BSD-3-Clause)", "https://github.com/google/skia", [leer(FIJAS / "Skia.txt")]))
    for p in rust:
        web = p["repository"] or p["homepage"] or f"https://crates.io/crates/{p['name']}"
        cuales.append((f"{p['name']} {p['version']} ({p['license'] or 'licencia propia'})", web, textos(p)))
    sin_texto = [n for n, _, t in cuales if not any(t)]
    if sin_texto:
        sys.exit("Sin el texto de su licencia (añádelo en packaging/licencias): " + ", ".join(sin_texto))

    # Muchas comparten el mismo texto: se escribe una vez, con la lista de las que lo usan
    por_texto = {}
    for nombre, _, suyos in cuales:
        for t in filter(None, suyos):
            por_texto.setdefault(t, []).append(nombre)
    raya = "\n\n" + "=" * 100 + "\n\n"
    todo = raya.join([CABECERA + "\n".join(f"- {n}: {w}" for n, w, _ in cuales),
                      *(", ".join(quienes) + "\n\n" + t for t, quienes in por_texto.items())]) + "\n"
    if sys.argv[1] == "win-x64":
        todo = todo.replace("\n", "\r\n")
    # Con la marca UTF-8 (BOM): sin ella, algunos programas adivinan otra codificación y salen mal las tildes
    destino = recursos / "LICENCIAS-DE-TERCEROS.txt"
    destino.write_bytes(("\ufeff" + todo).encode())
    print(f"✅ {destino.relative_to(RAIZ)}: {len(cuales)} bibliotecas, {len(por_texto)} textos, {len(todo) // 1024} KB")


if __name__ == "__main__":
    main()
