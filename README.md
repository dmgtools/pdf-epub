**Castellano** · [Català](README_ca.md) · [English](README_en.md)

[![Versión](https://img.shields.io/github/v/release/dmgtools/pdf-epub?label=versi%C3%B3n&color=blue)](https://github.com/dmgtools/pdf-epub/releases/latest)
[![Licencia: MIT](https://img.shields.io/badge/licencia-MIT-green)](LICENSE)
[![Plataformas: Windows, Linux y Android](https://img.shields.io/badge/plataformas-Windows%20%C2%B7%20Linux%20%C2%B7%20Android-lightgrey)](#-descargar)
[![Estado de la compilación](https://img.shields.io/github/actions/workflow/status/dmgtools/pdf-epub/compilar.yml?label=compilaci%C3%B3n)](https://github.com/dmgtools/pdf-epub/actions/workflows/compilar.yml)
[![Estado de las pruebas](https://img.shields.io/github/actions/workflow/status/dmgtools/pdf-epub/pruebas.yml?branch=main&label=pruebas)](https://github.com/dmgtools/pdf-epub/actions/workflows/pruebas.yml)

# <img src="ui/icono/pdf-epub.svg" alt="" width="48" height="48" align="center"> Conversor PDF a EPUB

Convierte tus PDF en libros electrónicos **EPUB** en tu propio equipo, **sin conexión** y sin preguntas: sueltas un PDF, varios o una carpeta, y cada EPUB aparece junto a su PDF, con el mismo nombre. Para **Windows, Linux y Android**, en castellano, catalán e inglés.

![Pantalla de inicio de Conversor PDF a EPUB](docs/capturas/es/escritorio-inicio.png)

## 📥 Descargar

<!--
  MANTENIMIENTO: los enlaces de descarga de esta tabla llevan la versión (v1.0.5 en la carpeta y 1.0.5 en el
  nombre de cada archivo). Al publicar cada versión nueva hay que cambiarlos aquí y en README_ca.md y README_en.md.
-->

| Sistema | Descarga | Para quién | Se actualiza sola |
|---|---|---|---|
| 🪟 **Windows**<br>10 y 11 | [![Descargar el instalador para Windows](https://img.shields.io/badge/Descargar-.exe-0078D6?logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCI%2BPHBhdGggZmlsbD0iI2ZmZiIgZD0iTTAgMGgxMXYxMUgwem0xMyAwaDExdjExSDEzek0wIDEzaDExdjExSDB6bTEzIDBoMTF2MTFIMTN6Ii8%2BPC9zdmc%2B)](https://github.com/dmgtools/pdf-epub/releases/download/v1.0.5/pdf-epub-1.0.5-windows-x64-instalador.exe) | **Instalador** (lo recomendado).<br>Sin permisos de administrador | ✅ |
| | [![Descargar la versión portable para Windows](https://img.shields.io/badge/Descargar-.zip-0078D6?logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCI%2BPHBhdGggZmlsbD0iI2ZmZiIgZD0iTTAgMGgxMXYxMUgwem0xMyAwaDExdjExSDEzek0wIDEzaDExdjExSDB6bTEzIDBoMTF2MTFIMTN6Ii8%2BPC9zdmc%2B)](https://github.com/dmgtools/pdf-epub/releases/download/v1.0.5/pdf-epub-1.0.5-windows-x64-portable.zip) | **Portable**: sin instalar,<br>descomprimir y abrir | ❌ Avisa |
| 🐧 **Linux**<br>64 bits | [![Descargar el paquete .deb](https://img.shields.io/badge/Descargar-.deb-A81D33?logo=debian&logoColor=white)](https://github.com/dmgtools/pdf-epub/releases/download/v1.0.5/pdf-epub_1.0.5_amd64.deb) | Ubuntu 22.04+,<br>Debian 12+, Linux Mint… | ✅ |
| | [![Descargar el paquete .rpm](https://img.shields.io/badge/Descargar-.rpm-51A2DA?logo=fedora&logoColor=white)](https://github.com/dmgtools/pdf-epub/releases/download/v1.0.5/pdf-epub-1.0.5-1.x86_64.rpm) | Fedora, AlmaLinux,<br>Rocky y RHEL 9+, openSUSE | ✅ |
| | [![Descargar el AppImage](https://img.shields.io/badge/Descargar-AppImage-2E7EBF?logo=appimage&logoColor=white)](https://github.com/dmgtools/pdf-epub/releases/download/v1.0.5/pdf-epub-1.0.5-x86_64.AppImage) | Cualquier distribución<br>con glibc 2.34+, sin instalar | ✅ |
| | [![Descargar el comprimido .tar.gz](https://img.shields.io/badge/Descargar-.tar.gz-FCC624?logo=linux&logoColor=white)](https://github.com/dmgtools/pdf-epub/releases/download/v1.0.5/pdf-epub-1.0.5-linux-x86_64.tar.gz) | Sin instalar:<br>descomprimir y abrir | ❌ Avisa |
| 🤖 **Android**<br>9 o posterior | [![Descargar el APK para Android](https://img.shields.io/badge/Descargar-APK-3DDC84?logo=android&logoColor=white)](https://github.com/dmgtools/pdf-epub/releases/download/v1.0.5/pdf-epub-1.0.5-android-arm64.apk) | Móviles y tabletas<br>(arm64) | ✅ |

> 💡 **Consejo**
>
> ¿No sabes cuál elegir? En Windows, el **instalador**; en Ubuntu o Linux Mint, el **.deb**; en el móvil, el **APK**.

Todos los archivos, con sus sumas, sus firmas y las instrucciones de instalación (`INSTALAR-<versión>.txt`), están en la [página de la última versión](https://github.com/dmgtools/pdf-epub/releases/latest).

## 🧩 Instalar

**🪟 Windows.** Abre el instalador y sigue los pasos. Usa el idioma de Windows y no pide permisos de administrador. Después, la app está en el menú Inicio como **«pdf→epub»**. La versión portable no se instala: descomprime el `.zip` y abre `pdf-epub-app.exe`.

> ⚠️ **Aviso**
>
> Windows SmartScreen puede avisar de que el instalador «no es de uso común», porque no lleva un certificado comercial de firma. Pulsa «Más información › Ejecutar de todas formas». Si quieres asegurarte antes, [comprueba la descarga](#-seguridad-y-privacidad).

**🐧 Linux.** En una terminal, en la carpeta donde está la descarga:

```bash
sudo apt install ./pdf-epub_*_amd64.deb              # Ubuntu, Debian, Linux Mint
sudo dnf install ./pdf-epub-*.x86_64.rpm             # Fedora, AlmaLinux, Rocky, RHEL
sudo zypper install --allow-unsigned-rpm ./pdf-epub-*.x86_64.rpm   # openSUSE
chmod +x pdf-epub-*-x86_64.AppImage && ./pdf-epub-*-x86_64.AppImage  # AppImage
```

La app aparece en el menú de aplicaciones como **«pdf->epub»**.

**🤖 Android.** Abre el APK desde el navegador o el gestor de archivos y permite «Instalar apps desconocidas» cuando lo pida. La primera vez, la app pide **«Acceso a todos los archivos»** para guardar cada EPUB junto a su PDF; si no lo das, los EPUB van a la carpeta `Download/pdf-epub/`.

## 🚀 Usar

1. Abre la app y **suelta** en la ventana PDF o carpetas, o pulsa «Elegir PDF…» o «Elegir carpeta…».
2. La conversión empieza sola. Si sueltas más PDF mientras tanto, se ponen en cola.
3. Al terminar, el resumen dice cómo ha ido cada archivo. Desde ahí puedes abrir cada EPUB o la carpeta.

**Sin abrir la app:** botón derecho en un PDF o una carpeta › **«pdf->epub»** (en Windows 11, dentro de «Mostrar más opciones»). En Android, al tocar un PDF, «Abrir con» o «Compartir» › **«pdf->epub»**.

| Convirtiendo | Resumen | Android |
|---|---|---|
| <img src="docs/capturas/es/escritorio-convirtiendo.png" width="300" alt="Pantalla Convirtiendo: cada archivo con su progreso y el total"> | <img src="docs/capturas/es/escritorio-resumen.png" width="300" alt="Pantalla de resumen en tema oscuro: tarjetas por estado y lista de EPUB creados"> | <img src="docs/capturas/es/android-inicio.png" width="140" alt="Pantalla de inicio en Android"> |

Lo que puede salir en el resumen:

| Estado | Qué significa |
|---|---|
| 🟢 Convertido | El EPUB está hecho |
| 🟢 Ya existía | Ya había un EPUB con ese nombre y no se ha tocado |
| 🟠 Con OCR, revisar | Era un escaneado y el reconocimiento de texto tiene dudas: el texto puede tener errores |
| 🟠 Como imágenes | Cada página va como una imagen (cómics, revistas, mapas) |
| 🔴 Protegido | El PDF pide contraseña para abrirse: no se convierte |
| 🔴 Error | El archivo está dañado, no es un PDF, supera los límites de cada PDF o no se puede escribir en la carpeta (el motivo sale en la fila) |

Atajos en Windows y Linux: `Ctrl+O` elegir PDF, `Ctrl+Mayús+O` elegir carpeta, `Ctrl+,` Configuración, `Esc` volver, `RePág` y `AvPág` desplazarse.

## ✨ Qué hace

- **Un EPUB como el de una tienda:** portada, índice navegable, capítulos, párrafos que fluyen, cursivas y negritas, imágenes en su sitio, notas al pie emergentes, y sin cabeceras, pies ni números de página.
- **Lee los PDF escaneados** con reconocimiento de texto (OCR), también sin conexión.
- **Cómics, revistas y mapas** se convierten página a página, como imágenes.
- **Libros en castellano, catalán e inglés:** detecta el idioma y lo usa para unir las palabras partidas y para los textos que añade al libro («Índice», «Portada»…).
- **Se actualiza sola** y solo instala una versión nueva si comprueba que es auténtica.

> ℹ️ **Nota**
>
> La app no traduce: el EPUB sale en el idioma del PDF. Tampoco abre los PDF que piden contraseña para abrirse; los que solo impiden imprimir o copiar sí se convierten.

## ⚙️ Configuración

Se abre con el engranaje de arriba a la derecha. Los cambios se guardan al momento y la app no pregunta nada mientras convierte. El idioma de la app sigue al del sistema (castellano, catalán o inglés; si es otro, inglés) y se cambia en **Configuración › Aplicación › Idioma**.

<details>
<summary>Todas las opciones</summary>

| Opción | Valores (el primero es el de fábrica, salvo que se diga) |
|---|---|
| Modo de conversión | Automático · Texto fluido (libro) · Páginas como imagen |
| OCR (reconocer texto) | Solo en páginas sin texto · Nunca · Siempre |
| Idioma de los libros | Automático · Castellano · Català · English |
| Incluir las imágenes | Sí · No |
| Calidad de las imágenes | Equilibrada (1200 px) · Alta (1600 px) · Ligera (800 px) · Original |
| Portada (la primera página del PDF) | Sí · No |
| Quitar cabeceras, pies y números de página | Sí · No |
| Notas al pie emergentes | Sí · No |
| Estilo del texto | Clásico (justificado) · Moderno (sin sangría) |
| Si el EPUB ya existe | Dejarlo como está · Sustituirlo · Crear «Libro (2).epub» |
| Incluir subcarpetas | Sí · No |
| Al terminar, abrir la carpeta | No · Sí |
| Límites de cada PDF (sección Seguridad) | Normales (hasta 2 GB, 10.000 páginas y 2 horas) · Estrictos (200 MB, 2.000 páginas y 20 minutos; para PDF de origen dudoso) · Sin límites |
| «pdf->epub» en el menú contextual | Sí con el instalador, el `.deb` y el `.rpm`; No en la portable, el [AppImage](https://github.com/AppImage/AppImageSpec) y el `.tar.gz` |
| Al usar «pdf->epub» desde fuera de la app | Mostrar la ventana · En segundo plano (solo un icono junto al reloj y un aviso al terminar) |
| Idioma (de la app) | El del sistema · Español · Català · English |
| Tema | El del sistema · Claro · Oscuro |
| Tamaño del texto | El del sistema · Personalizado (del 80 al 225 %) |
| Buscar actualizaciones al abrir | Sí · No |

</details>

## ❓ Preguntas frecuentes

| Pregunta | Respuesta |
|---|---|
| ¿Necesita internet? | No. Convertir no usa la red nunca; funciona igual en modo avión. |
| ¿Dónde queda el EPUB? | Junto al PDF, con el mismo nombre (`Mi libro.pdf` → `Mi libro.epub`). En Android sin «Acceso a todos los archivos», en `Download/pdf-epub/`. |
| ¿Toca mi PDF? | Nunca. Y si cancelas, no queda ningún EPUB a medias. |
| ¿Cómo se actualiza? | Te avisa de las versiones nuevas (busca como mucho una vez al día) y se actualiza al pulsar «Actualizar». La portable y el `.tar.gz` solo avisan. |
| ¿Por qué un EPUB sale «Con OCR, revisar»? | El PDF era un escaneado y el reconocimiento de texto no está seguro de bastantes palabras. Revisa el texto en tu lector. |

## 🔒 Seguridad y privacidad

- **Tus libros no salen de tu equipo.** La red solo se usa para buscar actualizaciones, sin enviar nada tuyo. Sin telemetría, cuentas ni anuncios.
- **El actualizador solo instala** si coinciden la suma SHA-256 y la firma [minisign](https://github.com/jedisct1/minisign) de la descarga.
- **Un PDF malicioso apenas puede hacer nada:** la app no ejecuta JavaScript, no abre los adjuntos, no copia los enlaces externos y el EPUB sale limpio (texto e imágenes nuevos). El único riesgo real es un PDF hecho para un fallo de [PDFium](https://pdfium.googlesource.com/pdfium/) aún sin corregir: mantén la app al día y, con PDF de origen dudoso, elige *Configuración › Seguridad › Límites de cada PDF › Estrictos*. Más detalles en [SECURITY.md](SECURITY.md#-pdf-maliciosos).

Para comprobar tú una descarga, con [minisign](https://github.com/jedisct1/minisign) y la [CLI de GitHub](https://github.com/cli/cli) (`SHA256SUMS.txt` y los `.minisig` están en la [Release](https://github.com/dmgtools/pdf-epub/releases/latest)):

```powershell
Get-FileHash .\<archivo> -Algorithm SHA256     # Windows: compárala con la de SHA256SUMS.txt
```

```bash
sha256sum -c SHA256SUMS.txt --ignore-missing   # Linux
minisign -Vm <archivo> -P RWTIG4cjyItNW6owK+28HE85a0Ej4ZCd+cjgwFufW9L8RUECMRi9ItGk
gh attestation verify <archivo> -R dmgtools/pdf-epub
gh attestation verify <archivo> --owner danimagan      # hasta la 1.0.4, publicadas en la cuenta anterior
```

Para avisar de un problema de seguridad, mira [SECURITY.md](SECURITY.md).

## 🛠️ Desarrollo

Escrito en [Rust](https://github.com/rust-lang/rust), con la interfaz en [Slint](https://github.com/slint-ui/slint). Incluye la orden de terminal `pdf-epub`, para usarla en scripts. Cómo compilar, la orden, la arquitectura y las pruebas: [notas técnicas](docs/NOTAS-TECNICAS.md). Los cambios de cada versión: [CHANGELOG.md](CHANGELOG.md).

## 🙏 Créditos

Lee los PDF con [PDFium](https://pdfium.googlesource.com/pdfium/) (compilado por [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries)), reconoce el texto con los modelos [PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR) de [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) sobre [ONNX Runtime](https://github.com/microsoft/onnxruntime), y dibuja la interfaz con [Slint](https://github.com/slint-ui/slint). La lista completa, con sus licencias, está en las [notas técnicas](docs/NOTAS-TECNICAS.md#-bibliotecas-y-herramientas) y en la pantalla «Acerca de» de la app.

## 📄 Licencia

[MIT](LICENSE) © 2026 dmgtools. Las bibliotecas de terceros mantienen sus propias licencias.
