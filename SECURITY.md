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
- **Los PDF se tratan como entrada no fiable.** Se leen con [PDFium](https://pdfium.googlesource.com/pdfium/), en la compilación de [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) sin JavaScript ni XFA; se comprueba la firma `%PDF-` del archivo; el texto que pasa al EPUB se escapa como XML; un PDF con contraseña de apertura no se abre; y cada PDF tiene límites de tamaño, páginas y tiempo. Más abajo: [qué pasa con un PDF malicioso](#-pdf-maliciosos).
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

## 🦠 PDF maliciosos

Un PDF no es un programa ni «contagia» otros archivos. Un PDF malicioso puede atacar por cuatro vías:

| Vía | Qué hace la app |
|---|---|
| JavaScript o formularios XFA | 🟢 No funciona: el [PDFium](https://pdfium.googlesource.com/pdfium/) de la app está compilado sin JavaScript ([V8](https://github.com/v8/v8)) ni XFA |
| Archivos adjuntos (`.exe`, documentos con macros) o acciones que abren programas (`/Launch`) | 🟢 La app nunca extrae ni abre adjuntos |
| Enlaces trampa (*phishing*, descargas) | 🟢 No pasan al EPUB: la app solo crea enlaces internos (índice, notas); los enlaces externos del PDF no se copian |
| Un PDF hecho a medida para un fallo de [PDFium](https://pdfium.googlesource.com/pdfium/) (al leer fuentes o imágenes) | 🟠 El único riesgo real |

**El riesgo que queda.** Convertir es leer el PDF entero con [PDFium](https://pdfium.googlesource.com/pdfium/), igual que abrirlo en un lector, aunque no se vea. Si un PDF aprovechara un fallo de [PDFium](https://pdfium.googlesource.com/pdfium/) aún sin corregir en la versión que lleva la app, podría ejecutar código con tus permisos, porque [PDFium](https://pdfium.googlesource.com/pdfium/) no se ejecuta aislado (*sandbox*). Es poco probable: casi todo el malware en PDF va contra Adobe Acrobat o Foxit, o engaña con adjuntos y enlaces; los ataques contra [PDFium](https://pdfium.googlesource.com/pdfium/) apuntan a Chrome y casi siempre necesitan JavaScript, que aquí no hay. Lo más probable con un PDF así es que la conversión acabe en error («El PDF está dañado y no se puede abrir») o que la app se cierre.

**El EPUB sale limpio.** El texto se copia como texto (escapado como XML) y las imágenes no se copian tal cual: se vuelven a dibujar y se guardan como JPEG o PNG nuevos. Nada del PDF original pasa al EPUB.

**Qué hace la app para reducir el riesgo:**

- **Lleva su propio [PDFium](https://pdfium.googlesource.com/pdfium/) y lo mantiene al día.** El flujo [`pdfium.yml`](.github/workflows/pdfium.yml) avisa cada semana si [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) publica una versión nueva. En Windows y Linux la app nunca usa un [PDFium](https://pdfium.googlesource.com/pdfium/) del sistema, que podría ser antiguo y sin arreglos.
- **Límites de cada PDF** (*Configuración › Seguridad*): tamaño, páginas y tiempo. «Normales» (por defecto): 2 GB, 10.000 páginas y 2 horas; «Estrictos»: 200 MB, 2.000 páginas y 20 minutos; o «Sin límites». Un PDF que supera un límite no se convierte y sale como error con el motivo.

> 💡 **Consejo**
>
> Mantén la app actualizada y, con PDF de origen dudoso, elige los límites **Estrictos**.

> ℹ️ **Nota**
>
> El tamaño y las páginas se comprueban antes de convertir; el tiempo, entre página y página, así que una sola página que no termina nunca no se corta. La memoria no se limita: para eso habría que aislar [PDFium](https://pdfium.googlesource.com/pdfium/) en otro proceso, y hoy no lo está.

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

- Las Releases las crea el flujo [`compilar.yml`](.github/workflows/compilar.yml) al subir una etiqueta `vX.Y.Z`, y solo si antes pasan las pruebas de cada paquete en Windows, Linux y un emulador de Android. Calcula las sumas, hace la atestación con [actions/attest-build-provenance](https://github.com/actions/attest-build-provenance) y firma cada archivo con [minisign](https://github.com/jedisct1/minisign), comprobando cada firma con la clave pública de la app.
- La clave secreta de [minisign](https://github.com/jedisct1/minisign) y el almacén de claves del APK están en *secrets* de GitHub Actions y en una copia del autor fuera del repositorio. **Ninguna clave secreta está en el repositorio.**
- Lo externo que va dentro de los paquetes o se usa para hacerlos tiene la versión y la suma SHA-256 fijadas en los scripts, y se rechaza si no coincide: [PDFium](https://pdfium.googlesource.com/pdfium/) ([pdfium-binaries](https://github.com/bblanchon/pdfium-binaries)), [ONNX Runtime](https://github.com/microsoft/onnxruntime) (el paquete oficial de Microsoft), los modelos [PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR) de [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR), [nfpm](https://github.com/goreleaser/nfpm), el arranque [type2-runtime](https://github.com/AppImage/type2-runtime) del [AppImage](https://github.com/AppImage/AppImageSpec) y [EPUBCheck](https://github.com/w3c/epubcheck).
- `Cargo.lock` está en el repositorio, y Windows y Linux se compilan con `--locked`; [ort](https://github.com/pykeio/ort) está fijado a un *commit* revisado.

## ⚠️ Lo que no cubre

- **El instalador de Windows no lleva firma de código comercial:** SmartScreen avisa de que «no es de uso común». Comprueba la descarga antes de abrirlo.
- **Los `.rpm` no llevan firma de `rpm`:** su autenticidad la dan la suma, la firma [minisign](https://github.com/jedisct1/minisign) y la atestación. Por eso en openSUSE se instalan con `--allow-unsigned-rpm`.
- **En Android** hay que permitir «Instalar apps desconocidas» y, para guardar el EPUB junto al PDF, «Acceso a todos los archivos». La app solo usa ese permiso para leer los PDF que le das y escribir los EPUB.
