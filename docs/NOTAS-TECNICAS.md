**Castellano** · [Català](NOTAS-TECNICAS_ca.md) · [English](NOTAS-TECNICAS_en.md)

# 🧩 Notas técnicas

Cómo está hecho **Conversor PDF a EPUB** (**pdf->epub**) por dentro, cómo se compila, se prueba y se publica. Para usar la app basta el [README](../README.md). Si algo de aquí no coincide con el código, manda el código (los nombres y comentarios del código están en castellano).

## 🧭 Arquitectura

*Workspace* de [Cargo](https://github.com/rust-lang/cargo) en [Rust](https://github.com/rust-lang/rust) (edición 2024) con cuatro crates:

| Crate | Qué es |
|---|---|
| `crates/nucleo` | La conversión: PDF → modelo de libro → EPUB. **Sin interfaz ni red.** Recibe `Opciones`, avisa del progreso con `Evento` y devuelve un `Estado`; cancelar es un `AtomicBool`. La parte que lee el PDF va aparte: `convertir_con` recibe la función que lo hace |
| `crates/aislado` | El [proceso aislado](#-el-proceso-aislado) en el que se leen los PDF, en Windows, Linux y Android. Su `Taller` lee (`leer`) o revisa (`analizar`) un PDF |
| `crates/cli` | La orden `pdf-epub` (depende de `nucleo` y de `aislado`) |
| `crates/app` | La app con [Slint](https://github.com/slint-ui/slint), la misma en Windows, Linux y Android (en Android, la biblioteca `libpdfepub.so`) |

| Dónde | Qué hay |
|---|---|
| `crates/nucleo/src` | `lib.rs` (convertir, lotes, escritura segura), `pdf.rs` (lectura con [PDFium](https://pdfium.googlesource.com/pdfium/)), `maqueta.rs` (párrafos, títulos, notas, capítulos), `ocr.rs`, `idioma.rs`, `libro.rs` (modelo intermedio), `epub.rs` y `fijo.rs` (EPUB de texto y de maquetación fija) |
| `crates/aislado/src` | `proceso.rs` (visto desde la app: lanzarlo, hablar con él y cerrarlo), `hijo.rs` (visto desde dentro), `mensajes.rs` (lo que se dicen), `windows.rs`, `linux.rs` (cómo se encierra, también en Android), `unix.rs` (cómo se lanza en Linux) y `android.rs` |
| `crates/app/src` | `escritorio.rs` y `android.rs` (arranque), `comun.rs` y `trabajo.rs` (lista, contraseñas y conversión), `instancia.rs` (una sola ventana), `integracion.rs` (menú contextual y «Abrir con»), `paquete.rs` (cómo está instalada), `sistema.rs` (idioma, tamaño del texto, abrir archivos), `ajustes.rs` (`config.toml`), `actualizador.rs` y `actualizaciones.rs`, `soltar_wayland.rs`, `demo.rs` (datos de ejemplo y capturas) |
| `ui/` | Pantallas en `.slint`, estilos `fluent/` (Windows y Linux) y `material/` (Android), traducciones `.po` e icono |
| `android/` | La capa mínima de [Java](https://github.com/openjdk/jdk) (`MainActivity`, `Aislado`, `ServicioConversion`, `ProveedorArchivos`), el manifiesto y los scripts del APK |
| `packaging/` | Windows ([Inno Setup](https://github.com/jrsoftware/issrc)), Linux, la plantilla `instalar/INSTALAR*.md` y los textos de `licencias/` |
| `herramientas/` | `recursos.sh`, `validar-epub.sh`, `probar-actualizacion.sh`, `licencias.py`, `traducciones.py`… |

Características de [Cargo](https://github.com/rust-lang/cargo): `ocr` en `nucleo` (por defecto); `actualizador` en la app (por defecto); `pruebas-actualizacion` (solo para probar el actualizador, nunca en versiones publicadas); `play` (esqueleto de una variante para Google Play, sin publicar).

## 🔄 Cómo se convierte un PDF

1. **Validar:** firma `%PDF-` al principio del archivo; si el `.epub` ya existe, se deja, se sustituye o se numera; límites de tamaño y de páginas (`Limites`, en `Opciones`: normales, estrictos o ninguno). Cancelar y el límite de tiempo cierran el proceso aislado, aunque esté a mitad de una página; superar cualquiera de los tres límites da `Error::Limite`.
2. **Elegir el modo:** con 50 o más caracteres por página (en una muestra), texto fluido. Con menos, se pasan por el OCR unas páginas: si sale prosa (unas 600 letras por página), es un libro escaneado; si no, páginas como imagen.
3. **Leer**, en el proceso aislado, con [PDFium](https://pdfium.googlesource.com/pdfium/): líneas con tamaño, negrita y cursiva; imágenes renderizadas de su zona (respetan giros y transparencias); dibujos vectoriales como imagen; marcadores y metadatos.
4. **Maquetar** (heurísticas): cuerpo y títulos por tamaño de letra; fuera cabeceras, pies y números de página; párrafos por sangría y huecos, también entre páginas; unión de palabras con guion (y la ela geminada catalana); notas al pie; índices impresos enlazados.
5. **Idioma:** se detecta contando palabras funcionales; decide los guiones y los textos que se añaden al EPUB, en el idioma del libro.
6. **Escribir** el EPUB 3 a mano (ZIP y XML propios): `nav.xhtml`, `toc.ncx`, *page-list*, portada, metadatos de accesibilidad. Se escribe en `<nombre>.epub.part`, se repasa (`epub::revisar`) y se renombra. El mismo PDF da siempre el mismo EPUB.

**OCR.** Modelos [PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR) tiny de [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) en [ONNX](https://github.com/onnx/onnx), ejecutados con [ONNX Runtime](https://github.com/microsoft/onnxruntime) a través de [ort](https://github.com/pykeio/ort) en modo `load-dynamic`: la biblioteca y los modelos se cargan solo si hay páginas escaneadas. Se limita a los caracteres de castellano, catalán e inglés y se corrigen la `¡` inicial y la `l·l`. Varios motores en paralelo según los núcleos. Con confianza media por debajo de 0,90, el estado es «Con OCR, revisar».

## 🧱 El proceso aislado

Los PDF se leen siempre en otro proceso, sin permisos, uno nuevo para cada PDF. La app y la orden usan `aislado::Taller::leer` con `nucleo::convertir_con`; `nucleo::convertir`, que lee sin aislar, es solo para las pruebas y los ejemplos. Qué puede hacer y qué no en cada sistema: [SECURITY](../SECURITY.md#-el-proceso-aislado).

1. **Lanzarlo.** En Windows y Linux es el mismo ejecutable con `--aislado`: por eso cada `main` empieza por `aislado::si_soy_el_aislado()`. En Android es el servicio `Aislado.java` (`isolatedProcess`). Si no se puede crear, `Error::SinAislar`.
2. **Encerrarlo.** En Windows nace ya encerrado (AppContainer LPAC y *job*). En Linux se encierra él mismo antes de abrir el PDF, con [landlock](https://github.com/landlock-lsm/rust-landlock) y [seccompiler](https://github.com/rust-vmm/seccompiler). En Android, el sistema le quita los permisos y él añade seccomp.
3. **Pedirle el trabajo.** Recibe el PDF abierto solo para leer y un `Encargo` (modo, idioma, OCR, contraseña…), con `Orden::Leer` o `Orden::Analizar`. Los mensajes van con [serde](https://github.com/serde-rs/serde) y [postcard](https://github.com/jamesmunns/postcard).
4. **Recoger el libro.** Manda el progreso, cada imagen como píxeles sin codificar, los capítulos y, al final, el resto (`Leido`). Con `Orden::Analizar` devuelve un `Diagnostico`, que es lo que enseña la lista.
5. **No fiarse.** La app codifica las imágenes (`Pixeles::codificar`), comprueba el libro (`Leido::comprobar`) y repasa el EPUB (`epub::revisar`). Si algo falla, `Error::Rechazado` y no se guarda. Hay topes para lo que puede mandar: 64 MB por mensaje y 256 MB por imagen.

La app mira cada 50 ms si hay que parar. La lista revisa hasta tres PDF a la vez (dos en Android) y deja cada uno a los 10 minutos.

> ❗ **Importante**
>
> Si cambias lo que escribe `epub.rs` o `fijo.rs`, comprueba que sigue pasando `epub::revisar`: si no, no se guarda ningún libro. Las variantes nuevas de los tipos que viajan entre los procesos (`Encargo`, `Leido`, `Error`) van al final de su `enum`.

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
| `--analizar` | No convierte: dice de cada PDF sus páginas (con texto y escaneadas), cómo saldría, su idioma, si está firmado o lleva JavaScript o adjuntos, y si pasa un límite o ya tiene su EPUB |
| `--clave` | Lee de la entrada estándar (una línea) la contraseña de los PDF que la pidan: `echo <contraseña> \| pdf-epub --clave libro.pdf`. El EPUB sale sin ella |
| `--simulacion` | Dice qué haría, sin escribir nada |
| `-h` · `-V` | Ayuda y versión |

Sale con 0 si todo va bien, 1 si falla algún archivo y 2 si las opciones no son válidas. Está en el `PATH` con el `.deb` y el `.rpm`; en Windows, en la carpeta de instalación (`pdf-epub.exe`); en el [AppImage](https://github.com/AppImage/AppImageSpec), con `./pdf-epub-<versión>-x86_64.AppImage pdf-epub libro.pdf`.

## 🔨 Compilar

`herramientas/recursos.sh <linux-x64|win-x64|android-arm64|android-x64>` descarga lo que la app lleva dentro y comprueba su SHA-256, fijada en el script (si un archivo de la caché, `recursos/.descargas`, no coincide porque es de otra versión, lo vuelve a descargar):

| Qué | De dónde | Versión |
|---|---|---|
| [PDFium](https://pdfium.googlesource.com/pdfium/) | Compilaciones de [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries), sin [V8](https://github.com/v8/v8) ni XFA | `chromium/8230` |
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

### ⚖️ Licencias de terceros

Cada paquete lleva junto a la app `LICENCIAS-DE-TERCEROS.txt` (en Android, dentro del APK), con las licencias de todo lo que va dentro: bibliotecas de [Rust](https://github.com/rust-lang/rust), [PDFium](https://pdfium.googlesource.com/pdfium/), [ONNX Runtime](https://github.com/microsoft/onnxruntime), modelos del OCR, iconos y, en Linux, el arranque del [AppImage](https://github.com/AppImage/AppImageSpec). Lo hace `licencias.py`, después de `recursos.sh` y con la misma plataforma:

```bash
herramientas/recursos.sh linux-x64
python3 -I herramientas/licencias.py linux-x64
```

Falla si a una biblioteca le falta el texto de su licencia: se añade en `packaging/licencias/`.

### 📸 Capturas de la documentación

Salen de la propia app, con datos de ejemplo y sin convertir nada. `PDF_EPUB_IDIOMA` es `es`, `ca` o `en`:

```bash
PDF_EPUB_IDIOMA=es cargo run -p pdf-epub-app -- --capturas <carpeta>                             # Windows y Linux
PDF_EPUB_IDIOMA=es PDF_EPUB_ESTILO=material cargo run -p pdf-epub-app -- --capturas <carpeta>    # Android
```

Guarda cada pantalla, en claro y en oscuro, en `<carpeta>/fluent/` o `<carpeta>/material/`, y todas juntas en `maqueta-<estilo>.png`. Las que usa el README se copian a `docs/capturas/<idioma>/`.

## 🚀 Publicar una versión

1. Sube la versión en `Cargo.toml` (`[workspace.package] version`). Es el único sitio: el instalador, el APK (`versionCode`) y la app la toman de ahí.
2. Añade arriba en `CHANGELOG.md` una sección `## [x.y.z] - AAAA-MM-DD`, con títulos `###` dentro, y su enlace al final. El CHANGELOG solo se escribe en castellano (no hay `_ca` ni `_en`). La CI toma de él las notas de la Release: desde la línea `## ` que contiene la versión hasta la siguiente `## `. [`herramientas/notas-release.sh`](../herramientas/notas-release.sh) les añade debajo las tablas de descargas, las instrucciones de instalar y las firmas.
3. En `README.md`, `README_ca.md` y `README_en.md`, cambia la versión de los siete enlaces de la tabla de descargas: `v<versión>` en la carpeta y `<versión>` en el nombre de cada archivo.
4. Sube la etiqueta `vx.y.z`. [`compilar.yml`](../.github/workflows/compilar.yml) hace el resto.

Los trabajos de [`compilar.yml`](../.github/workflows/compilar.yml):

| Trabajo | Qué hace |
|---|---|
| `windows` · `linux` · `android` | Compilan cada paquete, con sus licencias. El APK sale sin firmar |
| `windows-pruebas` · `linux-pruebas` · `android-pruebas` | Instalan, usan y desinstalan los paquetes ([Pruebas](#-pruebas)) |
| `firmar` | Solo si pasan las pruebas. Comprueba que la etiqueta coincide con `Cargo.toml`, firma el APK, genera `INSTALAR-<versión>` (`.md` y `.txt`, tres idiomas) y `SHA256SUMS.txt`, y firma cada archivo con [minisign](https://github.com/jedisct1/minisign). Es el único con las claves y no puede escribir en el repositorio |
| `publicar` | Solo con una etiqueta `v*`. Sin claves: comprueba las sumas, hace la atestación con [actions/attest-build-provenance](https://github.com/actions/attest-build-provenance) y crea la Release |

`firmar` necesita los *secrets* `MINISIGN_SECRET_KEY`, `MINISIGN_PASSWORD`, `ANDROID_KEYSTORE` y `ANDROID_KEYSTORE_PASSWORD`. Van en el *Environment* `firma` de GitHub, que solo admite `main` y las etiquetas `v*` y espera a que el autor apruebe cada firma. Lanzado a mano, el flujo hace todo menos publicar: sirve de ensayo. Desde otra rama, se queda sin firmar.

Las acciones van fijadas por su SHA, con la versión en un comentario, e [Inno Setup](https://github.com/jrsoftware/issrc), por versión y suma. [`compilar.yml`](../.github/workflows/compilar.yml) no usa caché: lo que se publica sale entero del código. La caché solo está en [`pruebas.yml`](../.github/workflows/pruebas.yml).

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
- **Una sola ventana:** la primera instancia escucha en `127.0.0.1` con una clave aleatoria; las demás (las que abren el menú contextual o «Abrir con») le pasan sus archivos, que van a la lista, y se cierran.
- **Quitar lo que pone en el sistema:** `pdf-epub-app --quitar-integracion` quita el menú contextual, «Abrir con» y, en Windows, la identidad del proceso aislado. Lo usan el desinstalador de Windows, el `.deb` y el `.rpm`.

## 🧪 Pruebas

| Qué | Dónde |
|---|---|
| `cargo clippy` (avisos como errores) y `cargo test --workspace`, en Linux y en Windows; en Linux, además, convierte los tres PDF de `tests/corpus` (uno, con contraseña) y los valida con [EPUBCheck](https://github.com/w3c/epubcheck) 5.4.0 | [`pruebas.yml`](../.github/workflows/pruebas.yml), en cada *push* |
| Privacidad: ningún documento, dato personal ni archivo binario sin revisar en ningún *commit*. Con `git config core.hooksPath herramientas/git-hooks`, también antes de cada *commit* y de cada *push* | `herramientas/control_privacidad.py`, en [`pruebas.yml`](../.github/workflows/pruebas.yml) |
| PDF deformados: estropea PDF inventados de muchas formas, siempre las mismas; ninguno puede cerrar el programa ni tardar más de 20 segundos. `SEMILLA` y `DEFORMADOS` hacen tandas más largas | `crates/nucleo/tests/deformados.rs` |
| El aislamiento: desde dentro intenta leer, escribir, conectarse, abrir programas, tocar otros procesos y pasarse de memoria, y comprueba que Cancelar lo cierra (Windows y Linux) | `crates/aislado/tests/aislamiento.rs` |
| La ventana, sin pantalla: de soltar los PDF a «Ya convertidos», con contraseñas y procesos aislados de verdad. Necesita `recursos.sh linux-x64` | `crates/app/tests/lista.rs` |
| El repaso: lo que mandaría un proceso aislado malicioso y EPUB manipulados, que se tienen que rechazar | `crates/nucleo/tests/repaso.rs` |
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
| Cada PDF, en un proceso aislado | Los fallos de quien lee el PDF no llegan a los archivos del usuario. Sin modo alternativo: si no se puede aislar, no se abre |
| Lista previa, y sin preguntas durante la conversión | Lo que hay que decidir (contraseñas, límites) se ve antes de empezar; después todo sale de la configuración |
| [minisign](https://github.com/jedisct1/minisign) además de SHA-256 | La suma va en la misma Release; la firma solo la puede hacer quien tiene la clave |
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
| [serde](https://github.com/serde-rs/serde) y [postcard](https://github.com/jamesmunns/postcard) | Mensajes entre la app y el proceso aislado | MIT o Apache-2.0 |
| [landlock](https://github.com/landlock-lsm/rust-landlock), [seccompiler](https://github.com/rust-vmm/seccompiler) y [libc](https://github.com/rust-lang/libc) | Encerrar el proceso aislado en Linux y Android | MIT o Apache-2.0; Apache-2.0 o BSD-3-Clause; MIT o Apache-2.0 |
| [wayland-client](https://github.com/Smithay/wayland-rs) | Arrastrar y soltar en [Wayland](https://gitlab.freedesktop.org/wayland/wayland) (Linux) | MIT |
| [windows-sys](https://github.com/microsoft/windows-rs) | Proceso aislado, registro y asociaciones de archivos en Windows | MIT o Apache-2.0 |
| [jni](https://github.com/jni-rs/jni-rs) | Hablar con la parte en [Java](https://github.com/openjdk/jdk) de Android | MIT o Apache-2.0 |
| [Inno Setup](https://github.com/jrsoftware/issrc), [nfpm](https://github.com/goreleaser/nfpm), [type2-runtime](https://github.com/AppImage/type2-runtime), [cargo-ndk](https://github.com/bbqsrc/cargo-ndk), [EPUBCheck](https://github.com/w3c/epubcheck) y [minisign](https://github.com/jedisct1/minisign) | Empaquetar, probar y firmar (no van dentro de la app) | — |

La app es [MIT](../LICENSE).
