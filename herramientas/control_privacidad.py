#!/usr/bin/env python3
"""Impide publicar documentos o datos personales. No escribe nunca el dato encontrado, solo dónde está.

    control_privacidad.py indice     lo que va a entrar en el próximo commit (hook pre-commit)
    control_privacidad.py historial  todos los commits: archivos, mensajes y autores (hook pre-push y CI)
    control_privacidad.py probar     comprueba que el propio control detecta cada caso
    control_privacidad.py apuntar    añade a la lista los binarios nuevos del índice: antes hay que mirarlos uno a uno

Solo se admiten los archivos binarios (capturas, iconos y PDF de prueba inventados) que estén, por su suma, en
herramientas/binarios-permitidos.txt, y solo en sus carpetas.
"""
import hashlib
import re
import subprocess
import sys

LISTA = "herramientas/binarios-permitidos.txt"
CORPUS = "tests/corpus/"
CARPETAS = (CORPUS, "docs/capturas/", "ui/icono/")
AUTOR = "2649530+danimagan@users.noreply.github.com"
# Además del autor: GitHub (commits hechos en la web), la firma de coautoría y las cabeceras de los componentes de Slint
CORREOS = re.compile(r"(?i)@(?:users\.noreply\.github\.com|example\.(?:com|org))$|^noreply@(?:github|anthropic)\.com$|^info@slint\.dev$")
# Versiones antiguas ya publicadas de la demostración de la app, con una carpeta personal inventada: no son un dato de nadie
REVISADOS = set("""
e148d239f19e55f1bbb012464c312e69c699ae49
b70e3762b2d6e36a8bdbd140abab70b3521d6c74
eea6a4ea4415c6d11b0e4e18957caef2d88c283b
588e734d90a41aed7f9398b2e5eb6a0608b08069
0adfb2f356404e8c1dcb3ad4696a5df5525fce26
a6e2f7bc1a7a463a9345dd513426ced4ae4a99e2
""".split())

# Los datos inventados van con ceros (00000000T, X0000000T, ES00 0000…, 900 000 000) y las carpetas, de «ana» o «x»
REGLAS = {
    "ruta personal": r"(?i)/home/(?!(?:runner|ana|x)\b)[a-z]\w*|[a-z]:[\\/]+users[\\/]+(?!runner)\w+|/mnt/[a-z]/users/\w+",
    "DNI o NIE": r"\b(?!0{8})\d{8}[ -]?[A-HJ-NP-TV-Z]\b|\b[XYZ][ -]?(?!0{7})\d{7}[ -]?[A-HJ-NP-TV-Z]\b",
    "IBAN": r"\bES(?!00)\d{2}(?:[ -]?\d{4}){5}\b",
    "teléfono": r"(?<![\w.,+-])(?:\+34 ?)?[6789]\d{2}(?: \d{3} \d{3}| \d{2} \d{2} \d{2})(?![\w.,])(?<!900 000 000)",
    "clave o token": r"BEGIN [A-Z ]*PRIVATE KEY|\bgh[pousr]_\w{30}|github_pat_\w{20}|minisign encrypted secret ke[y]|\bsk-ant-\w",
}
REGLAS = {nombre: re.compile(r) for nombre, r in REGLAS.items()}
CORREO = re.compile(r"[\w.+-]+@[\w-]+(?:\.[\w-]+)*\.[A-Za-z]{2,}")


def git(*args, entrada=None):
    return subprocess.run(["git", *args], input=entrada, stdout=subprocess.PIPE, check=True).stdout


def revisar_texto(texto):
    """Pares (número de línea, qué se ha encontrado)."""
    for n, linea in enumerate(texto.splitlines(), 1):
        for nombre, regla in REGLAS.items():
            if regla.search(linea):
                yield n, nombre
        if any(not CORREOS.search(c) for c in CORREO.findall(linea)):
            yield n, "correo"


def revisar_archivo(ruta, datos, permitidos):
    pdf = ruta.lower().endswith(".pdf") or b"%PDF-" in datos[:1024]
    if pdf or b"\0" in datos:
        if not ruta.startswith(CORPUS if pdf else CARPETAS):
            yield f"{ruta}: {'PDF' if pdf else 'archivo binario'} fuera de su carpeta"
        elif hashlib.sha256(datos).hexdigest() not in permitidos:
            yield f"{ruta}: no está en {LISTA}"
        return
    for n, que in revisar_texto(ruta + "\n" + datos.decode("utf-8", "replace")):
        yield f"{ruta}:{max(n - 1, 1)}: {que}"


def sumas(datos):
    return {linea.split()[0] for linea in datos.decode().splitlines() if linea.strip() and linea[0] != "#"}


def indice():
    rutas = [r for r in git("ls-files", "-z").decode().split("\0") if r]
    permitidos = sumas(git("show", f":{LISTA}")) if LISTA in rutas else set()
    for ruta in rutas:
        yield from revisar_archivo(ruta, git("show", f":{ruta}"), permitidos)
    correo = git("config", "user.email").decode().strip()
    if correo != AUTOR:
        yield "git config user.email no es la dirección anónima"


def historial():
    permitidos = set()
    # Sin los commits que la borran
    for commit in git("log", "--all", "--diff-filter=d", "--format=%H", "--", LISTA).decode().split():
        permitidos |= sumas(git("show", f"{commit}:{LISTA}"))
    for linea in git("rev-list", "--objects", "--all").decode().splitlines():
        oid, _, ruta = linea.partition(" ")
        if ruta and oid not in REVISADOS and git("cat-file", "-t", oid).strip() == b"blob":
            for fallo in revisar_archivo(ruta, git("cat-file", "blob", oid), permitidos):
                yield f"{oid[:8]} {fallo}"
    for commit in git("rev-list", "--all").decode().split():
        *correos, mensaje = git("show", "-s", "--format=%ae%x00%ce%x00%B", commit).decode().split("\0", 2)
        if any(not CORREOS.search(c) for c in correos):
            yield f"{commit[:8]}: el autor no usa una dirección anónima"
        for _, que in revisar_texto(mensaje):
            yield f"{commit[:8]}: {que} en el mensaje"
    for etiqueta in git("for-each-ref", "--format=%(taggeremail)", "refs/tags").decode().split():
        if not CORREOS.search(etiqueta.strip("<>")):
            yield "una etiqueta no usa una dirección anónima"


def apuntar():
    rutas = [r for r in git("ls-files", "-z").decode().split("\0") if r]
    texto = git("show", f":{LISTA}").decode() if LISTA in rutas else ""
    for ruta in rutas:
        datos = git("show", f":{ruta}")
        suma = hashlib.sha256(datos).hexdigest()
        if b"\0" in datos and ruta.startswith(CARPETAS) and suma not in texto:
            texto += f"{suma}  {ruta}\n"
            print(f"apuntado: {ruta}")
    with open(git("rev-parse", "--show-toplevel").decode().strip() + "/" + LISTA, "w", encoding="utf-8") as f:
        f.write(texto)
    git("add", ":/" + LISTA)
    return []


def probar():
    # A trozos, para que este archivo no se detecte a sí mismo
    malos = ["/ho" + "me/pepe/x", "C:" + r"\Users\pepe", "/mnt/" + "c/Users/pepe", "1234" + "5678Z", "X123" + "4567L",
             "ES12 3456 " + "7890 1234 5678 9012", "612 " + "345 678", "pepe" + "@correo.es", "ghp_" + "a" * 36, "BEGIN " + "PRIVATE KEY"]
    buenos = ["/home/runner/x", "00000000T", "X0000000T", "ES00 0000 0000 0000 0000 0000", "900 000 000", "pruebas@example.com", AUTOR,
              "/home/ana/Libros", "info@slint.dev", "noreply@anthropic.com", "1.204 m³", "~/proyecto"]
    for t in malos:
        if not list(revisar_texto(t)):
            yield f"no detecta el caso {malos.index(t)}"
    for t in buenos:
        if list(revisar_texto(t)):
            yield f"falsa alarma con «{t}»"
    for ruta, datos in [("otro.pdf", b"%PDF-1.7"), (CORPUS + "otro.pdf", b"%PDF-1.7"), ("otro.txt", b"%PDF-1.7"), ("foto.jpg", b"\xff\xd8\0"),
                        ("otra.png", b"\x89PNG\0"), ("docs/capturas/otra.png", b"\x89PNG\0"), ("docs/capturas/otro.pdf", b"%PDF-1.7"),
                        ("libro.epub", b"PK\3\4\0")]:
        if not list(revisar_archivo(ruta, datos, set())):
            yield f"deja pasar {ruta}"


if __name__ == "__main__":
    modos = {"indice": indice, "historial": historial, "probar": probar, "apuntar": apuntar}
    if len(sys.argv) != 2 or sys.argv[1] not in modos:
        sys.exit(__doc__)
    fallos = list(modos[sys.argv[1]]())
    for f in fallos:
        print(f"❌ {f}")
    if fallos:
        sys.exit(1)
    print(f"✅ Control de privacidad ({sys.argv[1]}): nada que objetar")
