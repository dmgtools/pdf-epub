**Castellano** · [Català](SECURITY_ca.md) · [English](SECURITY_en.md)

# 🔒 Política de seguridad

Para **Conversor PDF a EPUB** (**pdf->epub**): la app de Windows, Linux y Android, la orden `pdf-epub` y los archivos de las [Releases](https://github.com/dmgtools/pdf-epub/releases).

## 📌 Versiones con soporte

| Versión | Soporte |
|---|---|
| La última publicada | ✅ Se corrige |
| Las anteriores | ❌ Actualiza antes de informar |

## 📣 Cómo informar de una vulnerabilidad

Usa el **[informe privado de GitHub](https://github.com/dmgtools/pdf-epub/security/advisories/new)** (pestaña *Security › Report a vulnerability*). Es el único canal: no hay correo para esto. Cuenta qué pasa, con qué versión y sistema, y cómo reproducirlo. Si hace falta un PDF, describe cómo generarlo; no adjuntes libros con derechos de autor ni documentos personales.

> 🛑 **Cuidado**
>
> No publiques los detalles en una *issue*, un comentario o una discusión hasta que esté corregido.

Cuando se corrija, saldrá una versión nueva y, si procede, un aviso de seguridad en GitHub.

## 🧱 Cómo protege la app

- **Convertir no usa la red.** El núcleo de conversión no tiene código de red. La red solo la usa el actualizador: consulta la API de GitHub como mucho una vez al día y descarga solo cuando pulsas «Actualizar».
- **Cada PDF se lee en un proceso aislado**, sin red, sin acceso a tus archivos y sin poder abrir programas. Está siempre activo y no se puede desactivar. Los detalles, en [El proceso aislado](#-el-proceso-aislado).
- **Los PDF se tratan como entrada no fiable.** Se leen con [PDFium](https://pdfium.googlesource.com/pdfium/), en la compilación de [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) sin JavaScript ni XFA; se comprueba la firma `%PDF-` del archivo; el texto que pasa al EPUB se escapa como XML; y cada PDF tiene límites de tamaño, páginas, tiempo y memoria. Más abajo: [qué pasa con un PDF malicioso](#-pdf-maliciosos).
- **Las contraseñas no se guardan.** La de un PDF protegido solo está en la memoria de la app y del proceso que lo lee, no sale en ningún mensaje y se olvida al convertir o al descartar la lista. En la terminal se lee de la entrada estándar, no de la línea de órdenes, que otros programas pueden ver. El EPUB sale sin contraseña.
- **El PDF no se modifica nunca.** El EPUB se escribe en `<nombre>.epub.part` y se renombra al terminar; si se cancela o falla, se borra.
- **Una sola ventana:** las instancias de la app se hablan por `127.0.0.1` con una clave aleatoria que solo puede leer tu usuario; un mensaje sin ella se ignora.

**El actualizador solo instala lo auténtico**, y nunca sin que pulses «Actualizar»:

| Comprobación | Qué evita |
|---|---|
| Solo descarga de `https://github.com/dmgtools/pdf-epub/releases/download/`, por HTTPS, con nombres sin rutas y como mucho 5 redirecciones | Descargas de otro sitio o escritura fuera de su carpeta |
| Límites de tamaño (respuesta de GitHub, sumas, firma y archivo) | Llenar la memoria o el disco |
| La suma SHA-256 tiene que coincidir con `SHA256SUMS.txt` | Descargas corruptas o cambiadas |
| La firma [minisign](https://github.com/jedisct1/minisign) tiene que ser válida con la clave pública que lleva la app (comprobada con [minisign-verify](https://github.com/jedisct1/rust-minisign-verify)) | Una Release manipulada, aunque también se cambien las sumas |
| El comentario firmado tiene que nombrar ese archivo (`file:<nombre>`) | Hacer pasar un archivo auténtico de otra versión o de otro sistema |

Si algo no coincide, borra la descarga y no instala nada. En Linux, el `.deb` y el `.rpm` se instalan con [polkit](https://github.com/polkit-org/polkit) (`pkexec`): la contraseña la pide el sistema y la app no la ve. La versión portable de Windows y el `.tar.gz` no se actualizan solos.

## 📦 El proceso aislado

La app nunca abre un PDF en su propio proceso, ni para convertirlo ni para revisarlo en la lista: crea uno nuevo para cada PDF y lo cierra al terminar. Ese proceso recibe el PDF ya abierto, solo para leerlo. **Si no se puede crear, el PDF no se abre:** no hay un modo sin aislar. La orden `pdf-epub` hace lo mismo.

| | 🪟 Windows | 🐧 Linux | 🤖 Android |
|---|---|---|---|
| **Cómo se aísla** | AppContainer estricto (LPAC), dentro de un *job* | seccomp, Landlock y límites del sistema | Servicio `isolatedProcess` (otro usuario, sin permisos) y seccomp |
| **Usar la red** | 🟢 No puede | 🟢 No puede | 🟢 No puede |
| **Leer tus archivos** | 🟢 No puede | 🟢 No puede · 🟠 Sí, si falta Landlock | 🟢 No puede |
| **Crear, cambiar o borrar archivos** | 🟢 Solo en su propia carpeta | 🟢 No puede | 🟢 No puede |
| **Abrir programas** | 🟢 No puede | 🟢 No puede | 🟢 No puede |
| **Tocar otros procesos** | 🟢 No puede | 🟢 No puede | 🟢 No puede |
| **Memoria** | Entre 3 y 6 GB, según los núcleos | Entre 7 y 16 GB de memoria virtual, según los núcleos | La que le deja Android |

- **Windows.** Su único permiso es leer el registro de Windows, que necesita [ONNX Runtime](https://github.com/microsoft/onnxruntime) y no da acceso a archivos ni a la red. Tampoco puede usar el portapapeles.
- **Linux sin Landlock.** Landlock llegó con Linux 5.13 y alguna distribución lo trae desactivado. Sin él, el proceso sigue sin red y sin poder escribir archivos ni abrir programas, pero **sí podría leer tus archivos**. La pantalla «Acerca de» dice si es tu caso.
- **Cancelar y el límite de tiempo** cierran el proceso al momento, aunque esté a mitad de una página.

**Lo que devuelve tampoco es de fiar.** La app lo repasa en tres pasos y, si algo no cuadra, no guarda el EPUB:

1. **Imágenes:** llegan como simples puntos de color, sin formato, y es la app quien hace con ellos los JPEG y PNG.
2. **Libro:** los capítulos, las notas, los enlaces internos y las imágenes tienen que existir y ser como los que hace la app.
3. **EPUB terminado:** antes de darle su nombre definitivo, la app comprueba que solo lleva los archivos que ella escribe, sin scripts ni enlaces hacia fuera del libro.

## 🦠 PDF maliciosos

Un PDF no es un programa ni «contagia» otros archivos. Un PDF malicioso puede atacar por cuatro vías:

| Vía | Qué hace la app |
|---|---|
| JavaScript o formularios XFA | 🟢 No funciona: el [PDFium](https://pdfium.googlesource.com/pdfium/) de la app está compilado sin JavaScript ([V8](https://github.com/v8/v8)) ni XFA |
| Archivos adjuntos (`.exe`, documentos con macros) o acciones que abren programas (`/Launch`) | 🟢 La app nunca extrae ni abre adjuntos. Si los hay, la lista lo avisa |
| Enlaces trampa (*phishing*, descargas) | 🟢 No pasan al EPUB: la app solo crea enlaces internos (índice, notas); los enlaces externos del PDF no se copian |
| Un PDF hecho a medida para un fallo de [PDFium](https://pdfium.googlesource.com/pdfium/) o del OCR (al leer fuentes o imágenes) | 🟢 El código malicioso se queda en el proceso aislado |

**El riesgo que queda.** Convertir es leer el PDF entero con [PDFium](https://pdfium.googlesource.com/pdfium/), igual que abrirlo en un lector, aunque no se vea. Para llegar a tus archivos, un PDF tendría que aprovechar un fallo aún sin corregir de [PDFium](https://pdfium.googlesource.com/pdfium/) o del OCR y, además, otro del sistema operativo que le dejara salir del proceso aislado. Lo más probable con un PDF así es que salga un error («El PDF ha cerrado el proceso protegido en el que se leía: puede estar dañado o ser malicioso») y que la app siga con los demás.

**Qué más hace la app para reducir el riesgo:**

- **Lleva su propio [PDFium](https://pdfium.googlesource.com/pdfium/) y lo mantiene al día.** El flujo [`pdfium.yml`](.github/workflows/pdfium.yml) avisa cada semana si [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) publica una versión nueva. En Windows y Linux la app nunca usa un [PDFium](https://pdfium.googlesource.com/pdfium/) del sistema, que podría ser antiguo y sin arreglos.
- **Límites de cada PDF** (*Configuración › Seguridad*): tamaño, páginas y tiempo. «Normales» (por defecto): 2 GB, 10.000 páginas y 2 horas; «Estrictos»: 200 MB, 2.000 páginas y 20 minutos; o «Sin límites». En la lista, «Convertir igualmente» quita para ese PDF el de tamaño y el de páginas, no el de tiempo. El de memoria no se puede quitar.

> 💡 **Consejo**
>
> Mantén al día la app y el sistema y, con PDF de origen dudoso, elige los límites **Estrictos**.

## 📸 Límite conocido: copiar la pantalla

**Solo en Windows.** [PDFium](https://pdfium.googlesource.com/pdfium/) necesita las funciones gráficas de Windows, así que no se le pueden quitar al proceso aislado. Un PDF que aprovechara un fallo podría copiar con ellas lo que hay en la pantalla en ese momento. No puede enviarlo a ningún sitio: solo dejarlo en su propia carpeta o dentro del EPUB, por ejemplo como una imagen.

> 🛑 **Cuidado**
>
> No envíes a nadie el EPUB de un PDF sospechoso sin haberlo mirado antes.

## 🧹 Qué deja en tu equipo

Las contraseñas y la lista de «Ya convertidos» no se guardan. Esto sí queda en Windows y Linux:

| Qué | Dónde | Cómo se quita |
|---|---|---|
| Tu configuración y la fecha de la última búsqueda de versiones | Windows: `%APPDATA%\pdf-epub` · Linux: `~/.config/pdf-epub` | A mano, borrando la carpeta: desinstalar no la quita |
| Actualizaciones descargadas | Windows: `%LOCALAPPDATA%\pdf-epub\actualizacion` · Linux: `~/.cache/pdf-epub/actualizacion` | La app la vacía al abrirse. Después de desinstalar, a mano |
| Menú contextual y «Abrir con» | Windows: registro de tu usuario · Linux: `~/.local/share` | Al desinstalar, o con `--quitar-integracion` |
| Identidad del proceso aislado y su carpeta | Solo Windows: `%LOCALAPPDATA%\Packages\dmgtools.pdf-epub.aislado` | Al desinstalar, o con `--quitar-integracion` |
| Copia de [PDFium](https://pdfium.googlesource.com/pdfium/) y del OCR, solo si la app está en una unidad de red o en un USB que no admite permisos | Solo Windows: `%LOCALAPPDATA%\pdf-epub\aislado` | Al desinstalar, o con `--quitar-integracion` |

La portable, el [AppImage](https://github.com/AppImage/AppImageSpec) y el `.tar.gz` no tienen desinstalador: cierra la app, ejecútala una vez con `--quitar-integracion` y borra el archivo o la carpeta. En Android, todo se va al desinstalar la app. Los EPUB que has convertido no se borran nunca.

## ✅ Comprobar una descarga

Cada Release lleva `SHA256SUMS.txt`, un `<archivo>.minisig` por archivo y una atestación de procedencia. Mejor usar más de un método:

| Método | Qué demuestra | Orden |
|---|---|---|
| Suma SHA-256 | Que el archivo llegó entero y sin cambios | Windows: `Get-FileHash .\<archivo> -Algorithm SHA256` · Linux: `sha256sum -c SHA256SUMS.txt --ignore-missing` |
| Firma [minisign](https://github.com/jedisct1/minisign) | Que lo firmó la clave del proyecto | `minisign -Vm <archivo> -P RWTIG4cjyItNW6owK+28HE85a0Ej4ZCd+cjgwFufW9L8RUECMRi9ItGk` |
| Atestación de procedencia, con la [CLI de GitHub](https://github.com/cli/cli) | Que lo compiló el flujo de GitHub Actions de este repositorio | `gh attestation verify <archivo> -R dmgtools/pdf-epub` |

Clave pública de [minisign](https://github.com/jedisct1/minisign): `RWTIG4cjyItNW6owK+28HE85a0Ej4ZCd+cjgwFufW9L8RUECMRi9ItGk`

**APK de Android.** La huella SHA-256 del certificado, que muestra `apksigner verify --print-certs` ([apksigner](https://android.googlesource.com/platform/tools/apksig)), tiene que ser:

```text
58:13:33:21:8E:A0:86:78:11:EB:9E:93:C7:CA:6B:DF:3F:74:C6:60:7F:8F:C9:F1:15:3D:B0:37:7E:38:BA:55
```

## 🔑 Publicación y claves

- Las Releases las crea el flujo [`compilar.yml`](.github/workflows/compilar.yml) al subir una etiqueta `vX.Y.Z`, y solo si antes pasan las pruebas de cada paquete en Windows, Linux y un emulador de Android.
- **La firma va en un trabajo aparte.** `firmar` es el único que recibe las claves, y no tiene permiso para escribir en el repositorio: firma el APK, calcula las sumas y firma cada archivo con [minisign](https://github.com/jedisct1/minisign), comprobando cada firma con la clave pública de la app. `publicar`, el que crea la Release, no recibe ninguna clave: vuelve a comprobar las sumas y hace la atestación con [actions/attest-build-provenance](https://github.com/actions/attest-build-provenance).
- La clave secreta de [minisign](https://github.com/jedisct1/minisign) y el almacén de claves del APK están en *secrets* de GitHub Actions y en una copia del autor fuera del repositorio. **Ninguna clave secreta está en el repositorio.**
- **Nada cambia sin que se vea.** Las acciones de GitHub van fijadas por su SHA, no por una etiqueta que se pueda mover; [Inno Setup](https://github.com/jrsoftware/issrc), por versión y suma SHA-256; y lo que se publica se compila entero, sin caché.
- Lo externo que va dentro de los paquetes o se usa para hacerlos tiene la versión y la suma SHA-256 fijadas en los scripts, y se rechaza si no coincide: [PDFium](https://pdfium.googlesource.com/pdfium/) ([pdfium-binaries](https://github.com/bblanchon/pdfium-binaries)), [ONNX Runtime](https://github.com/microsoft/onnxruntime) (el paquete oficial de Microsoft), los modelos [PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR) de [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR), [nfpm](https://github.com/goreleaser/nfpm), el arranque [type2-runtime](https://github.com/AppImage/type2-runtime) del [AppImage](https://github.com/AppImage/AppImageSpec) y [EPUBCheck](https://github.com/w3c/epubcheck).
- `Cargo.lock` está en el repositorio, y Windows y Linux se compilan con `--locked`; [ort](https://github.com/pykeio/ort) está fijado a un *commit* revisado.

## ⚠️ Lo que no cubre

- **El instalador de Windows no lleva firma de código comercial:** SmartScreen avisa de que «no es de uso común». Comprueba la descarga antes de abrirlo.
- **Los `.rpm` no llevan firma de `rpm`:** su autenticidad la dan la suma, la firma [minisign](https://github.com/jedisct1/minisign) y la atestación. Por eso en openSUSE se instalan con `--allow-unsigned-rpm`.
- **En Android** hay que permitir «Instalar apps desconocidas» y, para guardar el EPUB junto al PDF, «Acceso a todos los archivos». La app solo usa ese permiso para leer los PDF que le das y escribir los EPUB.
