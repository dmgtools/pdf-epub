**Castellano** · [Català](README_ca.md) · [English](README_en.md)

[![Versión](https://img.shields.io/github/v/release/dmgtools/pdf-epub?label=versi%C3%B3n&color=blue)](https://github.com/dmgtools/pdf-epub/releases/latest)
[![Licencia: MIT](https://img.shields.io/badge/licencia-MIT-green)](LICENSE)
[![Plataformas: Windows, Linux y Android](https://img.shields.io/badge/plataformas-Windows%20%C2%B7%20Linux%20%C2%B7%20Android-lightgrey)](#-descargar)
[![Estado de la compilación](https://img.shields.io/github/actions/workflow/status/dmgtools/pdf-epub/compilar.yml?label=compilaci%C3%B3n)](https://github.com/dmgtools/pdf-epub/actions/workflows/compilar.yml)
[![Estado de las pruebas](https://img.shields.io/github/actions/workflow/status/dmgtools/pdf-epub/pruebas.yml?branch=main&label=pruebas)](https://github.com/dmgtools/pdf-epub/actions/workflows/pruebas.yml)

# <img src="ui/icono/pdf-epub.svg" alt="" width="48" height="48" align="center"> Conversor PDF a EPUB

> ⚠️ **Aviso: úsalo bajo tu propia responsabilidad**
>
> Este proyecto se ofrece «tal cual», sin garantías de ningún tipo. Si lo clonas, lo descargas o lo usas, la
> responsabilidad es solo tuya: en la medida en que lo permita la ley, el autor no responde de los daños, las pérdidas
> de datos ni otros problemas que pueda causar.

Convierte tus PDF en libros electrónicos **EPUB** en tu propio equipo y **sin conexión**: sueltas un PDF, varios o una carpeta, miras la lista, pulsas «Convertir» y cada EPUB aparece junto a su PDF, con el mismo nombre. Para **Windows, Linux y Android**, en castellano, catalán e inglés.

![Lista de PDF para convertir: páginas, tamaño e idioma de cada uno, los que piden contraseña y el botón Convertir](docs/capturas/es/escritorio-lista.png)

## 📥 Descargar

<!--
  MANTENIMIENTO: los enlaces de descarga de esta tabla llevan la versión (v1.1.2 en la carpeta y 1.1.2 en el
  nombre de cada archivo). Al publicar cada versión nueva hay que cambiarlos aquí y en README_ca.md y README_en.md.
-->

| Sistema | Descarga | Para quién | Se actualiza sola |
|---|---|---|---|
| 🪟 **Windows**<br>10 (1703+) y 11 | [![Descargar el instalador para Windows](https://img.shields.io/badge/Descargar-.exe-0078D6?logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCI%2BPHBhdGggZmlsbD0iI2ZmZiIgZD0iTTAgMGgxMXYxMUgwem0xMyAwaDExdjExSDEzek0wIDEzaDExdjExSDB6bTEzIDBoMTF2MTFIMTN6Ii8%2BPC9zdmc%2B)](https://github.com/dmgtools/pdf-epub/releases/download/v1.1.2/pdf-epub-1.1.2-windows-x64-instalador.exe) | **Instalador** (lo recomendado).<br>Sin permisos de administrador | ✅ |
| | [![Descargar la versión portable para Windows](https://img.shields.io/badge/Descargar-.zip-0078D6?logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCI%2BPHBhdGggZmlsbD0iI2ZmZiIgZD0iTTAgMGgxMXYxMUgwem0xMyAwaDExdjExSDEzek0wIDEzaDExdjExSDB6bTEzIDBoMTF2MTFIMTN6Ii8%2BPC9zdmc%2B)](https://github.com/dmgtools/pdf-epub/releases/download/v1.1.2/pdf-epub-1.1.2-windows-x64-portable.zip) | **Portable**: sin instalar,<br>descomprimir y abrir | ❌ Avisa |
| 🐧 **Linux**<br>64 bits | [![Descargar el paquete .deb](https://img.shields.io/badge/Descargar-.deb-A81D33?logo=debian&logoColor=white)](https://github.com/dmgtools/pdf-epub/releases/download/v1.1.2/pdf-epub_1.1.2_amd64.deb) | Ubuntu 22.04+,<br>Debian 12+, Linux Mint… | ✅ |
| | [![Descargar el paquete .rpm](https://img.shields.io/badge/Descargar-.rpm-51A2DA?logo=fedora&logoColor=white)](https://github.com/dmgtools/pdf-epub/releases/download/v1.1.2/pdf-epub-1.1.2-1.x86_64.rpm) | Fedora, AlmaLinux,<br>Rocky y RHEL 9+, openSUSE | ✅ |
| | [![Descargar el AppImage](https://img.shields.io/badge/Descargar-AppImage-2E7EBF?logo=appimage&logoColor=white)](https://github.com/dmgtools/pdf-epub/releases/download/v1.1.2/pdf-epub-1.1.2-x86_64.AppImage) | Cualquier distribución<br>con glibc 2.34+, sin instalar | ✅ |
| | [![Descargar el comprimido .tar.gz](https://img.shields.io/badge/Descargar-.tar.gz-FCC624?logo=linux&logoColor=white)](https://github.com/dmgtools/pdf-epub/releases/download/v1.1.2/pdf-epub-1.1.2-linux-x86_64.tar.gz) | Sin instalar:<br>descomprimir y abrir | ❌ Avisa |
| 🤖 **Android**<br>9 o posterior | [![Descargar el APK para Android](https://img.shields.io/badge/Descargar-APK-3DDC84?logo=android&logoColor=white)](https://github.com/dmgtools/pdf-epub/releases/download/v1.1.2/pdf-epub-1.1.2-android-arm64.apk) | Móviles y tabletas<br>(arm64) | ✅ |

> 💡 **Consejo**
>
> ¿No sabes cuál elegir? En Windows, el **instalador**; en Ubuntu o Linux Mint, el **.deb**; en el móvil, el **APK**.

Todos los archivos, con sus sumas, sus firmas y las instrucciones de instalación (`INSTALAR-<versión>.txt`), están en la [página de la última versión](https://github.com/dmgtools/pdf-epub/releases/latest).

## 🧩 Instalar

**🪟 Windows.** Hace falta Windows 11 o Windows 10 versión 1703 o posterior. Abre el instalador y sigue los pasos. Usa el idioma de Windows y no pide permisos de administrador. Después, la app está en el menú Inicio como **«pdf→epub»**. La versión portable no se instala: descomprime el `.zip` y abre `pdf-epub-app.exe`.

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
2. **Mira la lista.** La app revisa cada PDF y dice cómo saldrá, pero todavía no convierte nada. Puedes añadir más o quitar los que no quieras.
3. Pulsa **«Convertir»**. Si sueltas más PDF mientras convierte, esperan a que termine.
4. Al terminar, el resumen dice cómo ha ido cada archivo, y **«Abrir carpeta»** te lleva a los EPUB.

En la pantalla de inicio, «Ya convertidos» guarda los EPUB hechos desde que abriste la app.

**Desde fuera de la app:** botón derecho en un PDF o una carpeta › **«pdf->epub»** (en Windows 11, dentro de «Mostrar más opciones»). En Android, al tocar un PDF, «Abrir con» o «Compartir» › **«pdf->epub»**. Se abre la app con esos PDF en la lista.

| Convirtiendo | Resumen | Android |
|---|---|---|
| <img src="docs/capturas/es/escritorio-convirtiendo.png" width="300" alt="Pantalla Convirtiendo: cada archivo con su progreso y el total"> | <img src="docs/capturas/es/escritorio-resumen.png" width="300" alt="Pantalla de resumen en tema oscuro: aviso verde con el botón Abrir carpeta, tarjetas por estado y lista de EPUB creados"> | <img src="docs/capturas/es/android-lista.png" width="140" alt="Lista de PDF para convertir en Android"> |

### 📋 Lo que dice la lista

| En la lista | Qué significa | ¿Se convierte? |
|---|---|---|
| 🔵 Páginas, tamaño e idioma | El PDF tiene texto | ✅ |
| 🔵 Con OCR | Tiene páginas escaneadas: la app reconoce su texto | ✅ |
| 🟠 Cada página como imagen | Es un cómic, una revista…: cada página va como una imagen | ✅ |
| 🔴 Pide contraseña para abrirse | Pulsa «Contraseña…» y escríbela | 🔑 Con la contraseña |
| 🟠 Supera el límite de… | Es demasiado grande o tiene demasiadas páginas | Solo si pulsas «Convertir igualmente» |
| 🟢 Ya tiene su EPUB: se deja como está | Ya hay un EPUB con ese nombre. Se puede sustituir: *Configuración › Si el EPUB ya existe* | ❌ |
| 🔴 Un error, con el motivo | Está dañado, no es un PDF… | ❌ |

También avisa si el PDF está firmado, o si lleva JavaScript o adjuntos. Se convierte igual, pero nada de eso pasa al EPUB.

### 🔑 PDF con contraseña

Pulsa «Contraseña…» en su fila y escríbela. Si hay varios con la misma, marca «Probar también en los demás PDF protegidos». La app no guarda la contraseña en ningún sitio: la olvida al terminar.

> ⚠️ **Aviso**
>
> El EPUB sale **sin contraseña**: lo puede leer cualquiera que tenga el archivo.

### 🏁 Lo que dice el resumen

| Estado | Qué significa |
|---|---|
| 🟢 Convertido | El EPUB está hecho |
| 🟢 Ya existía | Mientras tanto ha aparecido un EPUB con ese nombre, y no se ha tocado |
| 🟠 Con OCR, revisar | Era un escaneado y el reconocimiento de texto tiene dudas: el texto puede tener errores |
| 🟠 Como imágenes | Cada página va como una imagen (cómics, revistas, mapas) |
| 🔴 Protegido | El PDF ha cambiado y ahora pide una contraseña: no se ha convertido |
| 🔴 Error | El archivo está dañado, tarda más de lo que permiten los límites o no se puede escribir en la carpeta (el motivo sale en la fila) |

Atajos en Windows y Linux: `Ctrl+O` elegir PDF, `Ctrl+Mayús+O` elegir carpeta, `Ctrl+Intro` convertir la lista, `Ctrl+,` Configuración, `Esc` volver, `RePág` y `AvPág` desplazarse.

## ✨ Qué hace

- **Un EPUB como el de una tienda:** portada, índice navegable, capítulos, párrafos que fluyen, cursivas y negritas, imágenes en su sitio, notas al pie emergentes, y sin cabeceras, pies ni números de página.
- **Lee los PDF escaneados** con reconocimiento de texto (OCR), también sin conexión.
- **Cómics, revistas y mapas** se convierten página a página, como imágenes.
- **PDF con contraseña:** se convierten si la escribes.
- **Libros en castellano, catalán e inglés:** detecta el idioma y lo usa para unir las palabras partidas y para los textos que añade al libro («Índice», «Portada»…).
- **Se actualiza sola** y solo instala una versión nueva si comprueba que es auténtica.

> ℹ️ **Nota**
>
> La app no traduce: el EPUB sale en el idioma del PDF. Los PDF que se abren sin contraseña pero no dejan imprimir o copiar se convierten como los demás.

## ⚙️ Configuración

Se abre con el engranaje de arriba a la derecha. Los cambios se guardan al momento y valen también para los PDF que ya están en la lista. El idioma de la app sigue al del sistema (castellano, catalán o inglés; si es otro, inglés) y se cambia en **Configuración › Aplicación › Idioma**.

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
- **Cada PDF se lee en un proceso protegido:** sin internet, sin acceso a tus archivos y sin poder abrir programas. Si un PDF malicioso aprovechara un fallo de [PDFium](https://pdfium.googlesource.com/pdfium/), no saldría de ahí. Está siempre activo: si no se puede crear, el PDF no se abre. En un Linux anterior al 5.13, ese proceso sí podría leer tus archivos; la app lo avisa en «Acerca de».
- **El EPUB sale limpio:** sin JavaScript, adjuntos ni enlaces externos del PDF, y la app lo repasa antes de guardarlo.
- **¿Un PDF de origen dudoso?** Elige *Configuración › Seguridad › Límites de cada PDF › Estrictos*. Más detalles en [SECURITY.md](SECURITY.md#-pdf-maliciosos).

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
