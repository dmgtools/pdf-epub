# Conversor PDF a EPUB (pdf->epub): reglas del proyecto

App en **Rust** para Windows, Linux y Android que convierte PDF a EPUB sin conexión. El plan por fases no se
sube al repositorio: está en `privado/pdf-epub-plan.md`. Al terminar cada fase, su resultado se anota
en la tabla de estado de ese plan.

## Nombres

- Nombre largo: **«Conversor PDF a EPUB»**: dentro de la app, en el título del README y donde quepa.
- Nombre corto: **«pdf->epub»** en el menú contextual, en Linux y en Android (etiqueta de «Abrir con» y nombre
  bajo el icono). En los **accesos directos de Windows** es **«pdf→epub»** (con la flecha U+2192), porque los
  nombres de archivo de Windows no admiten `>`.
- Repositorio `dmgtools/pdf-epub`; orden de terminal y ejecutable `pdf-epub`.

## Tres idiomas: castellano (principal), catalán e inglés

1. **Interfaz:** todos los textos visibles pasan por `@tr()` (Slint) o el sistema de traducciones; nunca texto
   fijo en el código. Los tres idiomas se actualizan a la vez.
2. **Libros:** el núcleo trata PDF en castellano, catalán e inglés (detección del idioma, reglas de guiones,
   OCR). Los textos que la app añade al EPUB (Índice, Portada, Notas, Página…) van en el idioma **del libro**,
   no en el de la interfaz.
3. **Documentación:** cada documento existe en tres archivos: `NOMBRE.md` (castellano), `NOMBRE_ca.md` y
   `NOMBRE_en.md` (p. ej. `README.md`, `README_ca.md`, `README_en.md`; también `SECURITY`,
   `docs/NOTAS-TECNICAS`, `INSTALAR-<versión>`). Arriba de cada uno, enlaces a los otros dos. Un cambio de
   documentación no está terminado hasta que está en los tres. **Excepción:** el `CHANGELOG.md` va solo en
   castellano (de él salen las notas de cada Release, con `herramientas/notas-release.sh`).
4. **Enlaces:** cada biblioteca, herramienta o modelo externo nombrado en la documentación enlaza a su
   repositorio oficial, siempre (regla global de `~/.claude/rules/documentacion.md`).

## Proceso aislado (`crates/aislado`)

- **Los PDF se leen siempre en el proceso aislado:** en Windows, Linux y Android, la app y la orden de terminal usan
  `aislado::Taller::leer` con `nucleo::convertir_con`, nunca `nucleo::convertir`, `leer_libro` ni `cargar_pdfium`
  directamente. `nucleo::convertir` es solo para las pruebas y los ejemplos. No hay modo sin
  aislar: si no se puede crear, el PDF no se abre (`Error::SinAislar`).
- **El ejecutable es también el proceso aislado:** cada `main` empieza por `aislado::si_soy_el_aislado()`.
- **La lista previa también va aislada:** antes de convertir, cada PDF se analiza con `aislado::Taller::analizar`
  (`Orden::Analizar`, que da un `nucleo::Diagnostico`), en un proceso nuevo, unos pocos a la vez. Lo usan la app
  (`trabajo.rs`) y `pdf-epub --analizar`. Las contraseñas solo viven en memoria (`Encargo.clave`, que llega al
  proceso aislado) y se olvidan al convertir o descartar la lista; nunca se guardan ni salen en mensajes.
- **Lo que devuelve no es de fiar:** el libro llega por partes y se repasa en tres pasos. 1) Cada imagen sale **sin
  codificar** en cuanto se tiene (`nucleo::pdf::sacar_imagenes`) y la app la codifica (`Pixeles::codificar`): no se
  lee ningún formato de imagen que venga de él. 2) `Leido::comprobar`: anclas, notas, capítulos e imágenes que
  existen (las anclas van tal cual en un atributo: solo `t<n>` y `pag<n>`). 3) `epub::revisar`, antes de renombrar
  el `.part`: solo los archivos que escribe la app, sin `<script>`, atributos `on…` ni enlaces fuera del libro. Si
  algo falla, `Error::Rechazado` y no se guarda. Pruebas: `crates/nucleo/tests/repaso.rs` y las de `proceso.rs`.
  Al cambiar el escritor del EPUB, que siga pasando `revisar` (si no, no se guarda ningún libro).
- **Windows:** AppContainer estricto (LPAC) con un solo permiso, `registryRead`, sin el que no carga ONNX Runtime.
  Memoria: 2 GB más 1 GB por motor del OCR.
- **Linux:** el proceso se encierra a sí mismo (`linux.rs`) antes de abrir el PDF: `no_new_privs`, memoria virtual
  de 4 GB más 3 por motor del OCR, sin volcados, Landlock (solo lee PDFium, el OCR, `/usr`, `/lib`… y lo suyo de
  `/proc` y `/sys`) y seccomp (sin red, sin escribir archivos, sin abrir programas ni tocar otros procesos). Entorno
  vacío y sin salida de errores (salvo con `PDF_EPUB_DEPURAR`). Sin Landlock sigue, y «Acerca de» lo dice. Solo x86-64.
- **Android:** un servicio `isolatedProcess` (`Aislado.java`), uno nuevo por PDF (`bindIsolatedService`), que lanza
  y suelta la actividad (`lanzarAislado`, `soltarAislado`) por el `Lanzador` que la app da a `aislado` al arrancar.
  Recibe abiertos un socket, el PDF y los modelos del OCR (los lee a memoria: `nucleo::ocr::usar_modelos`), y se
  encierra con el mismo seccomp de `linux.rs` (a todos los hilos; sin Landlock ni límite de memoria). Es lo único de
  Java que llama a Rust (`Java_io_github_danimagan_pdfepub_Aislado_leer`). x86-64 y ARM de 64 bits.
- **La prueba** es `crates/aislado/tests/aislamiento.rs`: intenta desde dentro leer, escribir, conectarse, abrir
  programas, tocar otros procesos y pasarse de memoria, y que Cancelar lo cierre. En Linux, `cargo test -p aislado`.
  En Windows se compila con `AR_x86_64_pc_windows_msvc=llvm-ar-21 cargo xwin test --no-run --target
  x86_64-pc-windows-msvc -p aislado --test aislamiento` y se ejecuta en una carpeta de `C:` con `PDF_EPUB_PDFIUM`
  apuntando a la carpeta de `pdfium.dll` y `ocr/`.
- **La prueba de la ventana** es `crates/app/tests/lista.rs`: sin pantalla, de soltar los PDF a «Ya convertidos»
  (contraseña mala, buena y compartida, configuración que cambia, lo que espera), con procesos aislados de verdad.
  Necesita `herramientas/recursos.sh linux-x64`. El PDF protegido del corpus (`tests/corpus/quijote-protegido.pdf`,
  contraseña «inventada») sale de `herramientas/pdf-de-prueba.py --clave inventada`.
- **Tipos que pasan de un proceso a otro** (`Encargo`, `Leido`, `Error`, el libro): las variantes nuevas, al final
  del `enum`.

## Forma de trabajar

- La conversión no usa la red nunca. La red solo se usa para buscar actualizaciones.
- Sin preguntas durante una conversión: todo sale de la configuración guardada.
- El EPUB se escribe en `<nombre>.epub.part` y se renombra al terminar. El PDF no se modifica nunca.
- Commits como `danimagan <2649530+danimagan@users.noreply.github.com>`.
- `privado/` no se sube nunca (notas, PDF personales de prueba).
- Releases: `SHA256SUMS.txt`, firmas minisign `.minisig` y atestación de procedencia. El actualizador solo
  instala si coinciden la suma y la firma.
- Las claves (minisign, keystore del APK) nunca entran en el repositorio.
- **Workflows:** las acciones van fijadas por su SHA, con la versión en un comentario, e Inno Setup, por versión
  y suma. En `compilar.yml` nada usa caché: lo que se publica sale entero del código. La caché
  solo va en `pruebas.yml`.
- **Licencias de terceros:** `herramientas/licencias.py <plataforma>` (después de `recursos.sh`) reúne en
  `LICENCIAS-DE-TERCEROS.txt` las de todo lo que va dentro, y cada paquete lo lleva junto a la app (en Android, en los
  *assets* del APK). Falla si a una biblioteca le falta el texto: se añade en `packaging/licencias/`. Al meter en la app
  algo que no sea una biblioteca de Rust (iconos, modelos, binarios), hay que añadirlo a su lista.
- Interfaz con Slint, con el estilo nativo de cada sistema (Fluent en Windows y Linux, Material en Android), y
  licencia *royalty-free* de Slint: el diálogo «Acerca de» incluye `AboutSlint`.
