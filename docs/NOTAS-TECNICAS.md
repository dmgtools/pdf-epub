**Castellano** · [Català](NOTAS-TECNICAS_ca.md) · [English](NOTAS-TECNICAS_en.md)

# 🧩 Notas técnicas

Cómo está hecho **Conversor PDF a EPUB** (**pdf->epub**) por dentro, cómo se compila, se prueba y se publica. Para usar la app basta el [README](../README.md). Si algo de aquí no coincide con el código, manda el código (los nombres y comentarios del código están en castellano).

## 🧭 Arquitectura

*Workspace* de [Cargo](https://github.com/rust-lang/cargo) en [Rust](https://github.com/rust-lang/rust) (edición 2024) con tres crates:

| Crate | Qué es |
|---|---|
| `crates/nucleo` | La conversión: PDF → modelo de libro → EPUB. **Sin interfaz ni red.** Recibe `Opciones`, avisa del progreso con `Evento` y devuelve un `Estado`; cancelar es un `AtomicBool` que mira entre páginas |
| `crates/cli` | La orden `pdf-epub` (solo depende de `nucleo`) |
| `crates/app` | La app con [Slint](https://github.com/slint-ui/slint), la misma en Windows, Linux y Android (en Android, la biblioteca `libpdfepub.so`) |

| Dónde | Qué hay |
|---|---|
| `crates/nucleo/src` | `lib.rs` (convertir, lotes, escritura segura), `pdf.rs` (lectura con [PDFium](https://pdfium.googlesource.com/pdfium/)), `maqueta.rs` (párrafos, títulos, notas, capítulos), `ocr.rs`, `idioma.rs`, `libro.rs` (modelo intermedio), `epub.rs` y `fijo.rs` (EPUB de texto y de maquetación fija) |
| `crates/app/src` | `escritorio.rs` y `android.rs` (arranque), `comun.rs` y `trabajo.rs` (cola y conversión), `instancia.rs` (una sola ventana), `bandeja.rs` (segundo plano), `integracion.rs` (menú contextual y «Abrir con»), `paquete.rs` (cómo está instalada), `sistema.rs` (idioma, tamaño del texto, abrir archivos), `ajustes.rs` (`config.toml`), `actualizador.rs` y `actualizaciones.rs`, `soltar_wayland.rs` |
| `ui/` | Pantallas en `.slint`, estilos `fluent/` (Windows y Linux) y `material/` (Android), traducciones `.po` e icono |
| `android/` | La capa mínima de [Java](https://github.com/openjdk/jdk) (`MainActivity`, `ServicioConversion`, `ProveedorArchivos`), el manifiesto y los scripts del APK |
| `packaging/` | Windows ([Inno Setup](https://github.com/jrsoftware/issrc)), Linux y la plantilla `instalar/INSTALAR*.md` |
| `herramientas/` | `recursos.sh`, `validar-epub.sh`, `probar-actualizacion.sh`, `traducciones.py`… |

Características de [Cargo](https://github.com/rust-lang/cargo): `ocr` en `nucleo` (por defecto); `actualizador` en la app (por defecto); `pruebas-actualizacion` (solo para probar el actualizador, nunca en versiones publicadas); `play` (esqueleto de una variante para Google Play, sin publicar).

## 🔄 Cómo se convierte un PDF

1. **Validar:** firma `%PDF-` al principio del archivo; si el `.epub` ya existe, se deja, se sustituye o se numera; límites de tamaño y de páginas (`Limites`, en `Opciones`: normales, estrictos o ninguno). El límite de tiempo se mira entre página y página, como la cancelación; superar cualquiera de los tres da `Error::Limite`.
2. **Elegir el modo:** con 50 o más caracteres por página (en una muestra), texto fluido. Con menos, se pasan por el OCR unas páginas: si sale prosa (unas 600 letras por página), es un libro escaneado; si no, páginas como imagen.
3. **Leer** con [PDFium](https://pdfium.googlesource.com/pdfium/): líneas con tamaño, negrita y cursiva; imágenes renderizadas de su zona (respetan giros y transparencias); dibujos vectoriales como imagen; marcadores y metadatos.
4. **Maquetar** (heurísticas): cuerpo y títulos por tamaño de letra; fuera cabeceras, pies y números de página; párrafos por sangría y huecos, también entre páginas; unión de palabras con guion (y la ela geminada catalana); notas al pie; índices impresos enlazados.
5. **Idioma:** se detecta contando palabras funcionales; decide los guiones y los textos que se añaden al EPUB, en el idioma del libro.
6. **Escribir** el EPUB 3 a mano (ZIP y XML propios): `nav.xhtml`, `toc.ncx`, *page-list*, portada, metadatos de accesibilidad. Se escribe en `<nombre>.epub.part` y se renombra al terminar. El mismo PDF da siempre el mismo EPUB.

**OCR.** Modelos [PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR) tiny de [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) en [ONNX](https://github.com/onnx/onnx), ejecutados con [ONNX Runtime](https://github.com/microsoft/onnxruntime) a través de [ort](https://github.com/pykeio/ort) en modo `load-dynamic`: la biblioteca y los modelos se cargan solo si hay páginas escaneadas. Se limita a los caracteres de castellano, catalán e inglés y se corrigen la `¡` inicial y la `l·l`. Varios motores en paralelo según los núcleos. Con confianza media por debajo de 0,90, el estado es «Con OCR, revisar».

## ⌨️ La orden `pdf-epub`

El mismo núcleo, sin ventana: `pdf-epub [opciones] <archivo.pdf | carpeta>...`. Cada EPUB va junto a su PDF.

| Opción | Qué hace |
|---|---|
| `--modo <auto\|texto\|paginas>` | Texto adaptable o páginas como imagen (por defecto, según el PDF) |
| `--sustituir` · `--numerar` | Si el `.epub` existe: lo sustituye, o crea `nombre (2).epub` (por defecto se deja) |
| `--sin-subcarpetas` · `--sin-imagenes` · `--sin-portada` · `--con-cabeceras` | Lo que dice su nombre |
| `--imagenes-px <n>` | Lado mayor de las imágenes (1200; `0` = original) |
| `--estilo <clasico\|moderno>` · `--idioma <es\|ca\|en>` | Estilo del texto e idioma de los libros (por defecto se detecta) |
| `--sin-ocr` · `--ocr-todas` | Sin OCR, o OCR en todas las páginas |
| `--notas-al-final` | Notas como enlaces normales, sin ventanita |
| `--limites <normal\|estricto\|ninguno>` | Límites de cada PDF: normal (2 GB, 10.000 páginas y 2 horas; por defecto), estricto (200 MB, 2.000 páginas y 20 minutos) o ninguno |
| `--max-mb <n>` · `--max-paginas <n>` · `--max-minutos <n>` | Cambia un solo límite (`0` = sin límite). Se aplican en orden: `--limites estricto --max-paginas 500` deja 200 MB, 500 páginas y 20 minutos |
| `--ocr <carpeta>` · `--pdfium <carpeta>` | Dónde están el OCR y [PDFium](https://pdfium.googlesource.com/pdfium/) (por defecto, junto al ejecutable) |
| `--simulacion` | Dice qué haría, sin escribir nada |
| `-h` · `-V` | Ayuda y versión |

Sale con 0 si todo va bien, 1 si falla algún archivo y 2 si las opciones no son válidas. Está en el `PATH` con el `.deb` y el `.rpm`; en Windows, en la carpeta de instalación (`pdf-epub.exe`); en el [AppImage](https://github.com/AppImage/AppImageSpec), con `./pdf-epub-<versión>-x86_64.AppImage pdf-epub libro.pdf`.

## 🔨 Compilar

`herramientas/recursos.sh <linux-x64|win-x64|android-arm64|android-x64>` descarga lo que la app lleva dentro y comprueba su SHA-256, fijada en el script (si un archivo de la caché, `recursos/.descargas`, no coincide porque es de otra versión, lo vuelve a descargar):

| Qué | De dónde | Versión |
|---|---|---|
| [PDFium](https://pdfium.googlesource.com/pdfium/) | Compilaciones de [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries), sin [V8](https://github.com/v8/v8) ni XFA | `chromium/8206` |
| [ONNX Runtime](https://github.com/microsoft/onnxruntime) | Paquete oficial de Microsoft publicado en nuget.org | 1.32.0 |
| Modelos del OCR | [PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR) tiny oficiales (`det.onnx`, `rec.onnx`); el diccionario está en `recursos/ocr/` | — |

Para no quedarse atrás, [`pdfium.yml`](../.github/workflows/pdfium.yml) («PDFium al día») mira cada lunes si [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) ha publicado un [PDFium](https://pdfium.googlesource.com/pdfium/) más nuevo que el de `recursos.sh` y, si lo hay, abre una *issue* (una por versión) con los pasos para actualizarlo.

```bash
herramientas/recursos.sh linux-x64
PDF_EPUB_COPIAR=1 herramientas/recursos.sh linux-x64   # además los copia a target/release
cargo build --release -p pdf-epub-app -p pdf-epub
```

| Plataforma | Cómo se construye |
|---|---|
| 🪟 Windows | En GitHub Actions (Windows Server 2025). `packaging/windows/empaquetar.ps1` hace el `.zip` y el instalador de [Inno Setup](https://github.com/jrsoftware/issrc) (`instalador.iss`): por usuario, en el idioma de Windows, sin preguntar |
| 🐧 Linux | `packaging/linux/compilar-almalinux.sh`, dentro de AlmaLinux 9 (glibc 2.34) para que valga en cualquier distribución posterior. `empaquetar.sh` hace el `.deb` y el `.rpm` con [nfpm](https://github.com/goreleaser/nfpm), el [AppImage](https://github.com/AppImage/AppImageSpec) (imagen [squashfs](https://github.com/plougher/squashfs-tools) con el arranque [type2-runtime](https://github.com/AppImage/type2-runtime), sin `libfuse2`) y el `.tar.gz` |
| 🤖 Android | `android/construir-apk.sh`, sin [Gradle](https://github.com/gradle/gradle): [cargo-ndk](https://github.com/bbqsrc/cargo-ndk), `aapt2`, `javac`, `d8`, `zipalign` y [apksigner](https://android.googlesource.com/platform/tools/apksig). Mínimo Android 9 (SDK 28), objetivo SDK 36 |

## 🚀 Publicar una versión

1. Sube la versión en `Cargo.toml` (`[workspace.package] version`). Es el único sitio: el instalador, el APK (`versionCode`) y la app la toman de ahí.
2. Añade arriba en `CHANGELOG.md` una sección `## [x.y.z] - AAAA-MM-DD`, con títulos `###` dentro, y su enlace al final. El CHANGELOG solo se escribe en castellano (no hay `_ca` ni `_en`). La CI toma de él las notas de la Release: desde la línea `## ` que contiene la versión hasta la siguiente `## `. [`herramientas/notas-release.sh`](../herramientas/notas-release.sh) les añade debajo las tablas de descargas, las instrucciones de instalar y las firmas.
3. En `README.md`, `README_ca.md` y `README_en.md`, cambia la versión de los siete enlaces de la tabla de descargas: `v<versión>` en la carpeta y `<versión>` en el nombre de cada archivo.
4. Sube la etiqueta `vx.y.z`. [`compilar.yml`](../.github/workflows/compilar.yml) compila, prueba cada paquete, comprueba que la etiqueta coincide con `Cargo.toml`, genera `INSTALAR-<versión>` (`.md` y `.txt`, tres idiomas), `SHA256SUMS.txt`, la atestación y las firmas [minisign](https://github.com/jedisct1/minisign), y publica la Release.

Necesita los *secrets* `MINISIGN_SECRET_KEY`, `MINISIGN_PASSWORD`, `ANDROID_KEYSTORE` y `ANDROID_KEYSTORE_PASSWORD`.

## 🔁 El actualizador

1. `paquete.rs` sabe cómo está instalada la app por el archivo `instalacion` junto al ejecutable (`instalador`, `portable`, `deb`, `rpm`, `tar.gz`), por `$APPIMAGE` o por ser Android.
2. Al abrirse (como mucho cada 24 horas, si está activado) o con «Buscar ahora», pide `https://api.github.com/repos/dmgtools/pdf-epub/releases/latest`.
3. Al pulsar «Actualizar», descarga `SHA256SUMS.txt`, la firma y el archivo de su sistema, y solo sigue si coinciden la suma, la firma (clave pública en `CLAVE_PUBLICA`, `actualizador.rs`) y el nombre firmado.
4. Instala: Windows, el instalador en silencio con `/REABRIR=1` (conserva el idioma de la app); `.deb` y `.rpm`, el gestor de paquetes con `pkexec`; [AppImage](https://github.com/AppImage/AppImageSpec), sustituyendo el archivo; Android, el instalador del sistema. La portable y el `.tar.gz` solo avisan.

## 🖥️ Detalles de cada sistema

- **Idioma de la interfaz** (`sistema.rs`, `idioma_de_locale`): castellano, catalán o inglés según el idioma del sistema; con cualquier otro, inglés. El instalador de Windows usa la misma regla (`LanguageDetectionMethod=uilanguage`, inglés el primero de `[Languages]`) y, al instalar o reinstalar, ejecuta `pdf-epub-app --integrar sistema`, que deja la app en «El del sistema»; al actualizar desde la app pasa `conservar`.
- **Arrastrar y soltar:** [winit](https://github.com/rust-windowing/winit) solo entrega los archivos soltados en Windows y [X11](https://gitlab.freedesktop.org/xorg/lib/libx11). En [Wayland](https://gitlab.freedesktop.org/wayland/wayland), `soltar_wayland.rs` escucha `wl_data_device` con [wayland-client](https://github.com/Smithay/wayland-rs), en una cola propia sobre la conexión de la ventana y en otro hilo; acepta `text/uri-list` y pasa las rutas `file://` a la ventana.
- **WSL:** no se puede arrastrar desde el Explorador de Windows a una app de Linux en WSL. Es una limitación de WSL, no de la app; usa «Elegir PDF…» o la versión de Windows.
- **`RePág` y `AvPág`** (escritorio): `app.slint` las recoge y cada pantalla con desplazamiento mueve su vista con `Desplazar.pagina` (`tema.slint`), un 90 % de lo visible, sin pasarse de los extremos.
- **Dónde busca [PDFium](https://pdfium.googlesource.com/pdfium/)** (`pdf.rs`, `cargar_pdfium`): por este orden, la carpeta de `--pdfium` (solo en la orden), la variable `PDF_EPUB_PDFIUM`, y la `lib/` y la carpeta del ejecutable. En Windows y Linux nunca usa la del sistema, que podría ser antigua y sin arreglos de seguridad; si no la encuentra, da `Error::SinPdfium`. En Android sí, porque allí «la del sistema» es la que va dentro del APK.
- **Una sola ventana:** la primera instancia escucha en `127.0.0.1` con una clave aleatoria; las demás le pasan sus archivos y se cierran.

## 🧪 Pruebas

| Qué | Dónde |
|---|---|
| `cargo clippy` (avisos como errores) y `cargo test --workspace`; convierte los dos PDF de `tests/corpus` y los valida con [EPUBCheck](https://github.com/w3c/epubcheck) 5.4.0 | [`pruebas.yml`](../.github/workflows/pruebas.yml), en cada *push* |
| Windows: instalar, menú contextual, convertir, actualizar, desinstalar y portable, en Windows Server 2022 y 2025 | `packaging/windows/probar.ps1` |
| Linux: instalar, convertir, abrir la ventana ([X11](https://gitlab.freedesktop.org/xorg/lib/libx11) y [Wayland](https://gitlab.freedesktop.org/wayland/wayland)) y desinstalar en Ubuntu, Debian, AlmaLinux, Fedora, openSUSE y Arch | `packaging/linux/probar.sh` y `probar-en-contenedores.sh` ([podman](https://github.com/containers/podman)) |
| Android: «Abrir con» un PDF con texto y otro escaneado en un emulador de Android 15 | `android/probar-emulador.sh` |
| Actualizador de punta a punta, con un servidor que imita a GitHub (`--manipular` comprueba que rechaza un archivo cambiado) | `herramientas/probar-actualizacion.sh` |

Las pruebas de los paquetes corren en [`compilar.yml`](../.github/workflows/compilar.yml) y la Release solo se publica si pasan.

## 🧠 Decisiones de diseño

| Decisión | Por qué |
|---|---|
| [Rust](https://github.com/rust-lang/rust) y [Slint](https://github.com/slint-ui/slint) | Un ejecutable nativo y ligero, con el mismo núcleo y la misma interfaz en las tres plataformas |
| [PDFium](https://pdfium.googlesource.com/pdfium/) | Da el texto con posición y estilo, imágenes, marcadores y metadatos, con licencia BSD y binarios para las tres plataformas |
| EPUB escrito a mano | Control total de portada, índice, *page-list*, notas y CSS, sin dependencias |
| OCR propio sobre [ort](https://github.com/pykeio/ort) | Misma precisión que una biblioteca de OCR completa con muchas menos dependencias; usa el [ONNX Runtime](https://github.com/microsoft/onnxruntime) oficial de Microsoft |
| OCR siempre dentro del paquete | Funciona sin conexión desde el primer momento; solo se carga si hace falta |
| `.epub.part` y renombrado | Cancelar o fallar nunca deja un EPUB a medias |
| Sin preguntas durante una conversión | Todo sale de la configuración: igual desde la ventana, el menú contextual o «Abrir con» |
| [minisign](https://github.com/jedisct1/minisign) además de SHA-256 | La suma va en la misma Release; la firma, con la clave fuera de GitHub, no se puede falsificar |
| Compilar Linux en AlmaLinux 9 | Con glibc 2.34, un solo paquete vale desde Ubuntu 22.04 y Debian 12 |
| Fluent en Linux, no el estilo de [Qt](https://code.qt.io/cgit/qt/qtbase.git/) | El estilo `qt` de [Slint](https://github.com/slint-ui/slint) necesita las bibliotecas de [Qt](https://code.qt.io/cgit/qt/qtbase.git/) al ejecutar; Fluent funciona igual en cualquier escritorio y paquete |

## 📚 Bibliotecas y herramientas

| Componente | Para qué | Licencia |
|---|---|---|
| [PDFium](https://pdfium.googlesource.com/pdfium/) ([pdfium-binaries](https://github.com/bblanchon/pdfium-binaries)) y [pdfium-render](https://github.com/ajrcarey/pdfium-render) | Leer los PDF | BSD-3-Clause; MIT o Apache-2.0 |
| [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) (modelos [PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR) tiny) | Reconocer el texto escaneado | Apache-2.0 |
| [ONNX Runtime](https://github.com/microsoft/onnxruntime) y [ort](https://github.com/pykeio/ort) | Ejecutar los modelos del OCR | MIT; MIT o Apache-2.0 |
| [Slint](https://github.com/slint-ui/slint), con [winit](https://github.com/rust-windowing/winit) y [FemtoVG](https://github.com/femtovg/femtovg) | Interfaz (con `AboutSlint` en «Acerca de») | *Royalty-free* de [Slint](https://github.com/slint-ui/slint); Apache-2.0; MIT o Apache-2.0 |
| [Fluent System Icons](https://github.com/microsoft/fluentui-system-icons) y [Material Symbols](https://github.com/google/material-design-icons) | Iconos (escritorio y Android) | MIT; Apache-2.0 |
| [image](https://github.com/image-rs/image) y [zip](https://github.com/zip-rs/zip2) | Imágenes y archivo ZIP del EPUB | MIT o Apache-2.0; MIT |
| [ureq](https://github.com/algesten/ureq), [rustls](https://github.com/rustls/rustls), [ring](https://github.com/briansmith/ring) y [webpki-roots](https://github.com/rustls/webpki-roots) | HTTPS para buscar actualizaciones | MIT o Apache-2.0; Apache-2.0, ISC o MIT; ISC y Apache-2.0; CDLA-Permissive-2.0 |
| [sha2](https://github.com/RustCrypto/hashes), [minisign-verify](https://github.com/jedisct1/rust-minisign-verify) y [serde_json](https://github.com/serde-rs/json) | Comprobar suma y firma; leer la respuesta de GitHub | MIT o Apache-2.0; MIT; MIT o Apache-2.0 |
| [rfd](https://github.com/PolyMeilex/rfd), [arboard](https://github.com/1Password/arboard) y [sys-locale](https://github.com/1Password/sys-locale) | Diálogos de archivos, portapapeles e idioma del sistema | MIT; MIT o Apache-2.0; MIT o Apache-2.0 |
| [zbus](https://github.com/z-galaxy/zbus) y [wayland-client](https://github.com/Smithay/wayland-rs) | Avisos del sistema y arrastrar y soltar en [Wayland](https://gitlab.freedesktop.org/wayland/wayland) (Linux) | MIT |
| [windows-sys](https://github.com/microsoft/windows-rs) | Registro, asociaciones de archivos y avisos en Windows | MIT o Apache-2.0 |
| [jni](https://github.com/jni-rs/jni-rs) | Hablar con la parte en [Java](https://github.com/openjdk/jdk) de Android | MIT o Apache-2.0 |
| [Inno Setup](https://github.com/jrsoftware/issrc), [nfpm](https://github.com/goreleaser/nfpm), [type2-runtime](https://github.com/AppImage/type2-runtime), [cargo-ndk](https://github.com/bbqsrc/cargo-ndk), [EPUBCheck](https://github.com/w3c/epubcheck) y [minisign](https://github.com/jedisct1/minisign) | Empaquetar, probar y firmar (no van dentro de la app) | — |

La app es [MIT](../LICENSE).
