# 📝 Registro de cambios

Los cambios de cada versión de **Conversor PDF a EPUB** (**pdf->epub**). El formato sigue [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/) y las versiones, [Versionado Semántico](https://semver.org/lang/es/).

## [1.1.2] - 2026-12-24

### 🔒 Seguridad

- **[PDFium](https://pdfium.googlesource.com/pdfium/) actualizado** a `chromium/8230` (compilaciones de [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries), con su atestación comprobada). Trae comprobaciones nuevas frente a imágenes y fuentes dañadas o maliciosas.

### 🔄 Cambios

- **Licencias:** `LICENCIAS-DE-TERCEROS.txt` incluye las de la biblioteca estándar de [Rust](https://github.com/rust-lang/rust) que ahora lleva dentro PDFium.

## [1.1.1] - 2026-12-24

### 🐛 Correcciones

- **PDF con una página dañada:** el EPUB perdía esa página y todas las siguientes sin avisar, o la app se negaba a guardarlo diciendo que el PDF podía ser malicioso. Ahora solo sale en blanco la dañada.
- **PDF que dicen tener más páginas de las que tienen:** ya no cuentan las que no existen, ni para el límite de páginas ni en la lista.

## [1.1.0] - 2026-12-24

> ❗ **Importante**
>
> En Windows 10 hace falta la **versión 1703 o posterior**. La necesita la protección nueva al leer los PDF.

### 🔒 Seguridad

- **Cada PDF se lee en un proceso protegido**, en Windows, Linux y Android: sin internet, sin acceso a tus archivos y sin poder abrir programas. Si un PDF malicioso aprovechara un fallo de [PDFium](https://pdfium.googlesource.com/pdfium/) o del OCR, no saldría de ahí. Está siempre activo: si no se puede crear, el PDF no se abre. En Linux, impedirle leer tus archivos necesita Landlock (Linux 5.13 o posterior); «Acerca de» avisa si falta. Detalles en [SECURITY](SECURITY.md#-el-proceso-aislado).
- **La app repasa cada EPUB antes de guardarlo:** si lleva algo que ella no ha puesto, no lo guarda.
- **Memoria limitada** en Windows y Linux: un PDF malicioso no puede gastarla sin límite.
- **Publicación más protegida:** los archivos se firman en un paso aparte, el único que tiene las claves, y lo que se publica se compila siempre desde cero.

### ✨ Novedades

- **Lista previa:** antes de convertir ves cada PDF con sus páginas, su idioma y cómo saldrá (con texto, con OCR o como imágenes). Puedes añadir, quitar y, si uno supera un límite, «Convertir igualmente». Nada se convierte hasta que pulsas «Convertir» (`Ctrl+Intro`).
- **PDF con contraseña:** ya se pueden convertir, escribiéndola en la lista. No se guarda en ningún sitio, y el EPUB sale sin contraseña.
- **«Abrir carpeta»** en el resumen, en un aviso que dice cuántos EPUB se han guardado y dónde.
- **«Ya convertidos»**, en la pantalla de inicio: los EPUB hechos desde que abriste la app.
- **Orden `pdf-epub`:** `--analizar` dice cómo saldría cada PDF sin convertirlo, y `--clave` lee la contraseña de la entrada estándar.
- **Licencias:** cada paquete lleva `LICENCIAS-DE-TERCEROS.txt`, con las de todo lo que va dentro.

### 🔄 Cambios

- **Ya no se convierte nada más soltar los PDF:** van primero a la lista. Lo que añades mientras convierte espera a que termine.
- **Menú contextual y «Abrir con»:** abren siempre la ventana, con los PDF en la lista. Desaparece el modo en segundo plano, con su icono junto al reloj y su opción en Configuración. En Android sigue la notificación con el progreso.
- **Cancelar y el límite de tiempo** actúan al momento, aunque el PDF esté a mitad de una página.
- **Instalador de Windows:** ya no pregunta la carpeta; la app va siempre a la de tu usuario.

### 🐛 Correcciones

- **Windows:** el menú contextual no funcionaba en la raíz de una unidad (por ejemplo, `C:\` o un USB).
- **Configuración:** la lista desplegable de «Límites de cada PDF» tapaba parte de su explicación.
- **PDF escaneados largos:** el OCR gasta menos memoria.

## [1.0.5] - 2026-12-22

> ❗ **Importante**
>
> **Esta versión hay que instalarla a mano:** descárgala e instálala encima de la que tienes. Solo hace falta una vez: la configuración se conserva y las siguientes vuelven a instalarse desde la app.

### 🔄 Cambios

- **El proyecto cambia de dirección en GitHub:** ahora está en [`dmgtools/pdf-epub`](https://github.com/dmgtools/pdf-epub), y ahí busca la app sus actualizaciones. La 1.0.4 y las anteriores solo aceptan descargas de la dirección antigua, así que no pueden actualizarse solas a esta.
- **Procedencia de las versiones anteriores:** la 1.0.4 y las anteriores se comprueban con `gh attestation verify <archivo> --owner danimagan`.
- Por lo demás, la app funciona igual que la 1.0.4.

## [1.0.4] - 2026-12-10

### 🐛 Correcciones

- **Instrucciones de instalar en `.txt`:** en castellano y en catalán, algunos programas las abrían con otra codificación (la china GBK) y las letras con tilde y los símbolos salían como caracteres chinos (`路`, `脿`, `馃摜`…). Ahora los `.txt` empiezan con la marca UTF-8 (BOM), así que el Bloc de notas, los navegadores y los editores los leen bien. Los `.md` no cambian.

## [1.0.3] - 2026-12-10

### 🔒 Seguridad

- **[PDFium](https://pdfium.googlesource.com/pdfium/) actualizado** a `chromium/8206` (compilaciones de [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries), con su atestación comprobada).
- **Windows y Linux ya no usan nunca un [PDFium](https://pdfium.googlesource.com/pdfium/) del sistema:** la app solo carga el que lleva dentro (o el de la carpeta indicada con `--pdfium` o `PDF_EPUB_PDFIUM`). Antes, si no lo encontraba, cargaba el del sistema, que podía ser una versión antigua sin arreglos de seguridad. En Android no cambia nada: allí el «del sistema» es el que va dentro del APK.
- **Aviso semanal de [PDFium](https://pdfium.googlesource.com/pdfium/) nuevo:** un flujo de GitHub Actions mira cada lunes si [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) ha publicado una versión más nueva y, si la hay, abre una *issue* para actualizarla.
- **[SECURITY](SECURITY.md#-pdf-maliciosos), sección nueva «PDF maliciosos»:** explica, en resumen, qué puede pasar si se convierte un PDF infectado y qué hace la app en cada caso.

### ✨ Novedades

- **Límites de cada PDF** (*Configuración › Seguridad*, en Windows, Linux y Android): «Normales» (por defecto: hasta 2 GB, 10.000 páginas y 2 horas), «Estrictos» (200 MB, 2.000 páginas y 20 minutos, para PDF de origen dudoso) o «Sin límites». Un PDF que supera un límite no se convierte y sale como error con el motivo. El tamaño y las páginas se comprueban antes de convertir; el tiempo, entre página y página.
- **Orden `pdf-epub`:** las mismas opciones con `--limites <normal|estricto|ninguno>`, y cada límite por separado con `--max-mb`, `--max-paginas` y `--max-minutos` (`0` = sin límite). Detalles en las [notas técnicas](docs/NOTAS-TECNICAS.md).

### 🔄 Cambios

- **Windows y Linux:** la tuerca de Configuración y la flecha de Volver de la barra superior son más grandes (24 px en vez de 18) y crecen con el tamaño del texto.
- **README:** sale la sección «Mejoras previstas».

## [1.0.2] - 2026-12-10

### 🔄 Cambios

- **Notas de cada versión en GitHub:** llevan tablas de descargas ordenadas por sistema, como las del [README](README.md), con las instrucciones de instalar y las firmas de cada archivo. Así es más fácil encontrar cada archivo, porque GitHub muestra la lista de archivos por orden alfabético.
- **Documentación:** los avisos llevan el título en castellano y en catalán; en el [README](README.md), los botones de descarga salen todos del mismo tamaño y hay una sección nueva, «Mejoras previstas» (retirada en la 1.0.3). Este registro de cambios se escribe solo en castellano.

### ✨ Novedades

- **Actualizar desde Configuración** (Windows, Linux y Android): cuando «Buscar ahora» encuentra una versión nueva, el botón «Actualizar» aparece a la izquierda de «Buscar ahora», en la misma fila «Versión», sin tener que volver a la pantalla de inicio. Si la instalación no se actualiza sola (la portable y el `.tar.gz`), el botón es «Descargar». Si la actualización falla, en el mismo sitio sale «Reintentar» (o «Descargar», si lo que falla es la instalación). En el móvil, los botones van debajo del texto.

## [1.0.1] - 2026-12-10

### 🔄 Cambios

- **Idioma:** el instalador de Windows ya no pregunta el idioma: usa el de Windows (castellano, catalán o inglés; con cualquier otro, inglés). La app sigue al sistema con la misma regla en Windows, Linux y Android: con un idioma que no sea ninguno de los tres, ahora sale en inglés (antes, en castellano). El idioma de la app se cambia solo en *Configuración › Aplicación › Idioma*.
- **Windows:** al instalar o reinstalar (también encima de una versión anterior), la app vuelve al idioma del sistema, aunque antes se hubiera elegido otro en Configuración. Al actualizarse desde la propia app, conserva el idioma elegido.

### ✨ Novedades

- **Windows y Linux:** las teclas `RePág` y `AvPág` desplazan una página las pantallas largas (Configuración, Acerca de y las listas de Convirtiendo y del resumen), además de la rueda del ratón y la barra de desplazamiento.

### 🐛 Correcciones

- **Linux:** arrastrar y soltar archivos y carpetas en la ventana funciona también en [Wayland](https://gitlab.freedesktop.org/wayland/wayland), la sesión por defecto de GNOME y KDE Plasma en Ubuntu, Fedora, AlmaLinux, Debian… Antes solo funcionaba en [X11](https://gitlab.freedesktop.org/xorg/lib/libx11). Vale para todos los paquetes de Linux (`.deb`, `.rpm`, [AppImage](https://github.com/AppImage/AppImageSpec) y `.tar.gz`).
- **Windows:** en la última página del instalador, el botón «Finalizar» queda en la esquina inferior derecha (antes quedaba desplazado, con un hueco a su derecha).

## [1.0.0] - 2026-12-09

Primera versión pública: convierte PDF a EPUB 3 sin conexión en Windows, Linux y Android.

### ✨ Novedades

- **Conversión sin preguntas y sin red:** un PDF, varios o una carpeta (con o sin subcarpetas). El EPUB se guarda junto al PDF y con su nombre; si ya existe, se deja, se sustituye o se crea `Libro (2).epub`. El PDF no se modifica nunca y cancelar no deja archivos a medias.
- **EPUB 3** con portada, índice navegable, capítulos, párrafos que fluyen entre páginas, cursivas y negritas, imágenes, notas al pie emergentes y números de página del original; sin cabeceras, pies ni números de página. Los EPUB de las pruebas pasan [EPUBCheck](https://github.com/w3c/epubcheck) sin errores ni avisos.
- **OCR sin conexión** de las páginas escaneadas, con los modelos [PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR) tiny de [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) sobre [ONNX Runtime](https://github.com/microsoft/onnxruntime). Si tiene dudas, el resumen marca el libro como «Con OCR, revisar».
- **Páginas como imagen** para cómics, revistas y mapas, a mano o en automático.
- **Libros en castellano, catalán e inglés:** el idioma decide los guiones (en catalán, también la ela geminada) y los textos que se añaden al EPUB.
- **App** con [Slint](https://github.com/slint-ui/slint) en castellano, catalán e inglés, con tema claro u oscuro: arrastrar y soltar, cola, progreso, Cancelar y resumen con tarjetas; menú contextual y «Abrir con» en Windows y Linux; «Abrir con» y «Compartir» en Android; modo en segundo plano; y la orden de terminal `pdf-epub`.
- **Actualizaciones:** la app busca versiones nuevas como mucho una vez al día y solo instala una si coinciden su suma SHA-256 y su firma [minisign](https://github.com/jedisct1/minisign).
- **Paquetes:** instalador de Windows ([Inno Setup](https://github.com/jrsoftware/issrc), sin administrador) y `.zip` portable; `.deb`, `.rpm`, [AppImage](https://github.com/AppImage/AppImageSpec) y `.tar.gz` para Linux con glibc 2.34+; APK para Android 9+ (arm64). Cada Release lleva `SHA256SUMS.txt`, una firma [minisign](https://github.com/jedisct1/minisign) de cada archivo y la atestación de procedencia.

[1.1.2]: https://github.com/dmgtools/pdf-epub/releases/tag/v1.1.2
[1.1.1]: https://github.com/dmgtools/pdf-epub/releases/tag/v1.1.1
[1.1.0]: https://github.com/dmgtools/pdf-epub/releases/tag/v1.1.0
[1.0.5]: https://github.com/dmgtools/pdf-epub/releases/tag/v1.0.5
[1.0.4]: https://github.com/dmgtools/pdf-epub/releases/tag/v1.0.4
[1.0.3]: https://github.com/danimagan/pdf-epub/releases/tag/v1.0.3
[1.0.2]: https://github.com/danimagan/pdf-epub/releases/tag/v1.0.2
[1.0.1]: https://github.com/danimagan/pdf-epub/releases/tag/v1.0.1
[1.0.0]: https://github.com/danimagan/pdf-epub/releases/tag/v1.0.0
