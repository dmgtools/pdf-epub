#!/usr/bin/env python3
"""Servidor que imita a GitHub para probar el actualizador (solo pruebas, solo en 127.0.0.1).

Uso: python3 -I herramientas/servidor-actualizaciones.py <carpeta> [puerto] [--manipular]

<carpeta>/v<versión>/ tiene los archivos de cada versión (el archivo de la app, su .minisig y SHA256SUMS.txt).
Responde como GitHub:
  /repos/dmgtools/pdf-epub/releases/latest                 la versión más alta, en JSON
  /dmgtools/pdf-epub/releases/download/v<versión>/<archivo>  el archivo
  /dmgtools/pdf-epub/releases/tag/v<versión>                 una página sencilla
Las direcciones del JSON usan el Host de la petición: valen igual desde este equipo (127.0.0.1) y desde el emulador
de Android (10.0.2.2). Con --manipular, cambia un byte en medio de cada archivo de la app (no de las firmas ni de
SHA256SUMS.txt): el actualizador tiene que rechazarlo.
"""
import http.server, json, pathlib, sys, urllib.parse

REPO = "dmgtools/pdf-epub"
CARPETA = pathlib.Path(sys.argv[1]).resolve()
PUERTO = int(next((a for a in sys.argv[2:] if a.isdigit()), "8765"))
MANIPULAR = "--manipular" in sys.argv


def version(nombre):
    try:
        return tuple(int(x) for x in nombre[1:].split("."))
    except ValueError:
        return None


class Servidor(http.server.BaseHTTPRequestHandler):
    def responder(self, codigo, tipo, datos):
        self.send_response(codigo)
        self.send_header("Content-Type", tipo)
        self.send_header("Content-Length", str(len(datos)))
        self.end_headers()
        self.wfile.write(datos)

    def do_GET(self):
        ruta = urllib.parse.unquote(urllib.parse.urlparse(self.path).path)
        base = f"http://{self.headers.get('Host', f'127.0.0.1:{PUERTO}')}"
        if ruta == f"/repos/{REPO}/releases/latest":
            versiones = sorted((d for d in CARPETA.iterdir() if d.is_dir() and version(d.name)), key=lambda d: version(d.name))
            if not versiones:
                return self.responder(404, "application/json", b'{"message": "Not Found"}')
            d = versiones[-1]
            datos = {
                "tag_name": d.name,
                "html_url": f"{base}/{REPO}/releases/tag/{d.name}",
                "body": "Versión de prueba",
                "assets": [
                    {"name": f.name, "size": f.stat().st_size,
                     "browser_download_url": f"{base}/{REPO}/releases/download/{d.name}/{f.name}"}
                    for f in sorted(d.iterdir()) if f.is_file()
                ],
            }
            return self.responder(200, "application/json", json.dumps(datos).encode())
        prefijo = f"/{REPO}/releases/download/"
        if ruta.startswith(prefijo):
            partes = ruta[len(prefijo):].split("/")
            if len(partes) == 2 and all(p and not p.startswith(".") for p in partes):
                f = CARPETA / partes[0] / partes[1]
                if f.is_file():
                    datos = bytearray(f.read_bytes())
                    if MANIPULAR and not f.name.endswith(".minisig") and f.name != "SHA256SUMS.txt" and datos:
                        datos[len(datos) // 2] ^= 0xFF
                    return self.responder(200, "application/octet-stream", bytes(datos))
        if ruta.startswith(f"/{REPO}/releases/tag/"):
            return self.responder(200, "text/html; charset=utf-8", "<h1>Versión de prueba</h1>".encode())
        self.responder(404, "text/plain", b"no existe")


print(f"Imitando a GitHub en http://127.0.0.1:{PUERTO} con {CARPETA}{' (archivos manipulados)' if MANIPULAR else ''}",
      flush=True)
http.server.ThreadingHTTPServer(("127.0.0.1", PUERTO), Servidor).serve_forever()
