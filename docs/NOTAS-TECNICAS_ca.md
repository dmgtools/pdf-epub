[Castellano](NOTAS-TECNICAS.md) · **Català** · [English](NOTAS-TECNICAS_en.md)

# 🧩 Notes tècniques

Com està fet per dins el **Conversor PDF a EPUB** (**pdf->epub**), com es compila, es prova i es publica. Per fer servir l'app n'hi ha prou amb el [README](../README_ca.md). Si alguna cosa d'aquí no coincideix amb el codi, mana el codi (els noms i els comentaris del codi són en castellà).

## 🧭 Arquitectura

*Workspace* de [Cargo](https://github.com/rust-lang/cargo) en [Rust](https://github.com/rust-lang/rust) (edició 2024) amb tres crates:

| Crate | Què és |
|---|---|
| `crates/nucleo` | La conversió: PDF → model de llibre → EPUB. **Sense interfície ni xarxa.** Rep `Opciones`, avisa del progrés amb `Evento` i retorna un `Estado`; cancel·lar és un `AtomicBool` que mira entre pàgines |
| `crates/cli` | L'ordre `pdf-epub` (només depèn de `nucleo`) |
| `crates/app` | L'app amb [Slint](https://github.com/slint-ui/slint), la mateixa a Windows, Linux i Android (a Android, la biblioteca `libpdfepub.so`) |

| On | Què hi ha |
|---|---|
| `crates/nucleo/src` | `lib.rs` (convertir, lots, escriptura segura), `pdf.rs` (lectura amb [PDFium](https://pdfium.googlesource.com/pdfium/)), `maqueta.rs` (paràgrafs, títols, notes, capítols), `ocr.rs`, `idioma.rs`, `libro.rs` (model intermedi), `epub.rs` i `fijo.rs` (EPUB de text i de maquetació fixa) |
| `crates/app/src` | `escritorio.rs` i `android.rs` (arrencada), `comun.rs` i `trabajo.rs` (cua i conversió), `instancia.rs` (una sola finestra), `bandeja.rs` (segon pla), `integracion.rs` (menú contextual i «Obre amb»), `paquete.rs` (com està instal·lada), `sistema.rs` (idioma, mida del text, obrir fitxers), `ajustes.rs` (`config.toml`), `actualizador.rs` i `actualizaciones.rs`, `soltar_wayland.rs` |
| `ui/` | Pantalles en `.slint`, estils `fluent/` (Windows i Linux) i `material/` (Android), traduccions `.po` i icona |
| `android/` | La capa mínima de [Java](https://github.com/openjdk/jdk) (`MainActivity`, `ServicioConversion`, `ProveedorArchivos`), el manifest i els scripts de l'APK |
| `packaging/` | Windows ([Inno Setup](https://github.com/jrsoftware/issrc)), Linux i la plantilla `instalar/INSTALAR*.md` |
| `herramientas/` | `recursos.sh`, `validar-epub.sh`, `probar-actualizacion.sh`, `traducciones.py`… |

Característiques de [Cargo](https://github.com/rust-lang/cargo): `ocr` a `nucleo` (per defecte); `actualizador` a l'app (per defecte); `pruebas-actualizacion` (només per provar l'actualitzador, mai en versions publicades); `play` (esquelet d'una variant per a Google Play, sense publicar).

## 🔄 Com es converteix un PDF

1. **Validar:** signatura `%PDF-` al començament del fitxer; si el `.epub` ja existeix, es deixa, se substitueix o es numera; límits de mida i de pàgines (`Limites`, a `Opciones`: normals, estrictes o cap). El límit de temps es mira entre pàgina i pàgina, com la cancel·lació; superar qualsevol dels tres dona `Error::Limite`.
2. **Triar el mode:** amb 50 caràcters o més per pàgina (en una mostra), text fluid. Amb menys, es passen unes pàgines per l'OCR: si en surt prosa (unes 600 lletres per pàgina), és un llibre escanejat; si no, pàgines com a imatge.
3. **Llegir** amb [PDFium](https://pdfium.googlesource.com/pdfium/): línies amb mida, negreta i cursiva; imatges renderitzades de la seva zona (respecten girs i transparències); dibuixos vectorials com a imatge; marcadors i metadades.
4. **Maquetar** (heurístiques): cos i títols per la mida de lletra; fora capçaleres, peus i números de pàgina; paràgrafs per sagnat i espais, també entre pàgines; unió de paraules amb guionet (i la ela geminada); notes al peu; índexs impresos enllaçats.
5. **Idioma:** es detecta comptant paraules funcionals; decideix els guionets i els textos que s'afegeixen a l'EPUB, en l'idioma del llibre.
6. **Escriure** l'EPUB 3 a mà (ZIP i XML propis): `nav.xhtml`, `toc.ncx`, *page-list*, portada, metadades d'accessibilitat. S'escriu a `<nom>.epub.part` i es reanomena en acabar. El mateix PDF dona sempre el mateix EPUB.

**OCR.** Models [PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR) tiny de [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) en [ONNX](https://github.com/onnx/onnx), executats amb [ONNX Runtime](https://github.com/microsoft/onnxruntime) a través d'[ort](https://github.com/pykeio/ort) en mode `load-dynamic`: la biblioteca i els models només es carreguen si hi ha pàgines escanejades. Es limita als caràcters del castellà, el català i l'anglès i es corregeixen la `¡` inicial i la `l·l`. Diversos motors en paral·lel segons els nuclis. Amb una confiança mitjana per sota de 0,90, l'estat és «Amb OCR, cal revisar».

## ⌨️ L'ordre `pdf-epub`

El mateix nucli, sense finestra: `pdf-epub [opcions] <fitxer.pdf | carpeta>...`. Cada EPUB va al costat del seu PDF.

| Opció | Què fa |
|---|---|
| `--modo <auto\|texto\|paginas>` | Text adaptable o pàgines com a imatge (per defecte, segons el PDF) |
| `--sustituir` · `--numerar` | Si el `.epub` existeix: el substitueix, o crea `nom (2).epub` (per defecte es deixa) |
| `--sin-subcarpetas` · `--sin-imagenes` · `--sin-portada` · `--con-cabeceras` | Sense subcarpetes, sense imatges, sense portada, sense treure capçaleres |
| `--imagenes-px <n>` | Costat més gran de les imatges (1200; `0` = original) |
| `--estilo <clasico\|moderno>` · `--idioma <es\|ca\|en>` | Estil del text i idioma dels llibres (per defecte es detecta) |
| `--sin-ocr` · `--ocr-todas` | Sense OCR, o OCR a totes les pàgines |
| `--notas-al-final` | Notes com a enllaços normals, sense finestreta |
| `--limites <normal\|estricto\|ninguno>` | Límits de cada PDF: normal (2 GB, 10.000 pàgines i 2 hores; per defecte), estricte (200 MB, 2.000 pàgines i 20 minuts) o cap |
| `--max-mb <n>` · `--max-paginas <n>` · `--max-minutos <n>` | Canvia un sol límit (`0` = sense límit). S'apliquen en ordre: `--limites estricto --max-paginas 500` deixa 200 MB, 500 pàgines i 20 minuts |
| `--ocr <carpeta>` · `--pdfium <carpeta>` | On són l'OCR i [PDFium](https://pdfium.googlesource.com/pdfium/) (per defecte, al costat de l'executable) |
| `--simulacion` | Diu què faria, sense escriure res |
| `-h` · `-V` | Ajuda i versió |

Surt amb 0 si tot va bé, 1 si falla algun fitxer i 2 si les opcions no són vàlides. És al `PATH` amb el `.deb` i el `.rpm`; a Windows, a la carpeta d'instal·lació (`pdf-epub.exe`); a l'[AppImage](https://github.com/AppImage/AppImageSpec), amb `./pdf-epub-<versió>-x86_64.AppImage pdf-epub llibre.pdf`.

## 🔨 Compilar

`herramientas/recursos.sh <linux-x64|win-x64|android-arm64|android-x64>` baixa el que l'app porta a dins i en comprova la SHA-256, fixada a l'script (si un fitxer de la memòria cau, `recursos/.descargas`, no coincideix perquè és d'una altra versió, el torna a baixar):

| Què | D'on | Versió |
|---|---|---|
| [PDFium](https://pdfium.googlesource.com/pdfium/) | Compilacions de [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries), sense [V8](https://github.com/v8/v8) ni XFA | `chromium/8206` |
| [ONNX Runtime](https://github.com/microsoft/onnxruntime) | Paquet oficial de Microsoft publicat a nuget.org | 1.32.0 |
| Models de l'OCR | [PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR) tiny oficials (`det.onnx`, `rec.onnx`); el diccionari és a `recursos/ocr/` | — |

Per no quedar-se enrere, [`pdfium.yml`](../.github/workflows/pdfium.yml) («PDFium al día») mira cada dilluns si [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) ha publicat un [PDFium](https://pdfium.googlesource.com/pdfium/) més nou que el de `recursos.sh` i, si n'hi ha, obre una *issue* (una per versió) amb els passos per actualitzar-lo.

```bash
herramientas/recursos.sh linux-x64
PDF_EPUB_COPIAR=1 herramientas/recursos.sh linux-x64   # a més, els copia a target/release
cargo build --release -p pdf-epub-app -p pdf-epub
```

| Plataforma | Com es construeix |
|---|---|
| 🪟 Windows | A GitHub Actions (Windows Server 2025). `packaging/windows/empaquetar.ps1` fa el `.zip` i l'instal·lador d'[Inno Setup](https://github.com/jrsoftware/issrc) (`instalador.iss`): per usuari, en l'idioma de Windows, sense preguntar |
| 🐧 Linux | `packaging/linux/compilar-almalinux.sh`, dins d'AlmaLinux 9 (glibc 2.34) perquè valgui a qualsevol distribució posterior. `empaquetar.sh` fa el `.deb` i el `.rpm` amb [nfpm](https://github.com/goreleaser/nfpm), l'[AppImage](https://github.com/AppImage/AppImageSpec) (imatge [squashfs](https://github.com/plougher/squashfs-tools) amb l'arrencada [type2-runtime](https://github.com/AppImage/type2-runtime), sense `libfuse2`) i el `.tar.gz` |
| 🤖 Android | `android/construir-apk.sh`, sense [Gradle](https://github.com/gradle/gradle): [cargo-ndk](https://github.com/bbqsrc/cargo-ndk), `aapt2`, `javac`, `d8`, `zipalign` i [apksigner](https://android.googlesource.com/platform/tools/apksig). Mínim Android 9 (SDK 28), objectiu SDK 36 |

## 🚀 Publicar una versió

1. Puja la versió a `Cargo.toml` (`[workspace.package] version`). És l'únic lloc: l'instal·lador, l'APK (`versionCode`) i l'app la prenen d'allà.
2. Afegeix a dalt de `CHANGELOG.md` una secció `## [x.y.z] - AAAA-MM-DD`, amb títols `###` a dins, i el seu enllaç al final. El CHANGELOG només s'escriu en castellà (no hi ha `_ca` ni `_en`). La CI en pren les notes de la Release: des de la línia `## ` que conté la versió fins a la següent `## `. [`herramientas/notas-release.sh`](../herramientas/notas-release.sh) hi afegeix a sota les taules de baixades, les instruccions d'instal·lació i les signatures.
3. A `README.md`, `README_ca.md` i `README_en.md`, canvia la versió dels set enllaços de la taula de baixades: `v<versió>` a la carpeta i `<versió>` al nom de cada fitxer.
4. Puja l'etiqueta `vx.y.z`. [`compilar.yml`](../.github/workflows/compilar.yml) compila, prova cada paquet, comprova que l'etiqueta coincideix amb `Cargo.toml`, genera `INSTALAR-<versió>` (`.md` i `.txt`, tres idiomes), `SHA256SUMS.txt`, l'atestació i les signatures [minisign](https://github.com/jedisct1/minisign), i publica la Release.

Necessita els *secrets* `MINISIGN_SECRET_KEY`, `MINISIGN_PASSWORD`, `ANDROID_KEYSTORE` i `ANDROID_KEYSTORE_PASSWORD`.

## 🔁 L'actualitzador

1. `paquete.rs` sap com està instal·lada l'app pel fitxer `instalacion` al costat de l'executable (`instalador`, `portable`, `deb`, `rpm`, `tar.gz`), per `$APPIMAGE` o per ser Android.
2. En obrir-se (com a molt cada 24 hores, si està activat) o amb «Busca ara», demana `https://api.github.com/repos/dmgtools/pdf-epub/releases/latest`.
3. En prémer «Actualitza», baixa `SHA256SUMS.txt`, la signatura i el fitxer del seu sistema, i només continua si coincideixen la suma, la signatura (clau pública a `CLAVE_PUBLICA`, `actualizador.rs`) i el nom signat.
4. Instal·la: Windows, l'instal·lador en silenci amb `/REABRIR=1` (conserva l'idioma de l'app); `.deb` i `.rpm`, el gestor de paquets amb `pkexec`; [AppImage](https://github.com/AppImage/AppImageSpec), substituint el fitxer; Android, l'instal·lador del sistema. La portable i el `.tar.gz` només avisen.

## 🖥️ Detalls de cada sistema

- **Idioma de la interfície** (`sistema.rs`, `idioma_de_locale`): castellà, català o anglès segons l'idioma del sistema; amb qualsevol altre, anglès. L'instal·lador de Windows fa servir la mateixa regla (`LanguageDetectionMethod=uilanguage`, anglès el primer de `[Languages]`) i, en instal·lar o reinstal·lar, executa `pdf-epub-app --integrar sistema`, que deixa l'app a «El del sistema»; en actualitzar des de l'app passa `conservar`.
- **Arrossegar i deixar anar:** [winit](https://github.com/rust-windowing/winit) només lliura els fitxers deixats anar a Windows i a [X11](https://gitlab.freedesktop.org/xorg/lib/libx11). A [Wayland](https://gitlab.freedesktop.org/wayland/wayland), `soltar_wayland.rs` escolta `wl_data_device` amb [wayland-client](https://github.com/Smithay/wayland-rs), en una cua pròpia sobre la connexió de la finestra i en un altre fil; accepta `text/uri-list` i passa els camins `file://` a la finestra.
- **WSL:** no es pot arrossegar des de l'Explorador de Windows a una app de Linux a WSL. És una limitació de WSL, no de l'app; fes servir «Tria PDF…» o la versió de Windows.
- **`RePàg` i `AvPàg`** (escriptori): `app.slint` les recull i cada pantalla amb desplaçament mou la vista amb `Desplazar.pagina` (`tema.slint`), un 90 % del que es veu, sense passar-se dels extrems.
- **On busca [PDFium](https://pdfium.googlesource.com/pdfium/)** (`pdf.rs`, `cargar_pdfium`): per aquest ordre, la carpeta de `--pdfium` (només a l'ordre), la variable `PDF_EPUB_PDFIUM`, i la `lib/` i la carpeta de l'executable. A Windows i Linux mai no fa servir la del sistema, que podria ser antiga i sense correccions de seguretat; si no la troba, dona `Error::SinPdfium`. A Android sí, perquè allà «la del sistema» és la que va dins de l'APK.
- **Una sola finestra:** la primera instància escolta a `127.0.0.1` amb una clau aleatòria; les altres li passen els seus fitxers i es tanquen.

## 🧪 Proves

| Què | On |
|---|---|
| `cargo clippy` (avisos com a errors) i `cargo test --workspace`; converteix els dos PDF de `tests/corpus` i els valida amb [EPUBCheck](https://github.com/w3c/epubcheck) 5.4.0 | [`pruebas.yml`](../.github/workflows/pruebas.yml), a cada *push* |
| Windows: instal·lar, menú contextual, convertir, actualitzar, desinstal·lar i portable, a Windows Server 2022 i 2025 | `packaging/windows/probar.ps1` |
| Linux: instal·lar, convertir, obrir la finestra ([X11](https://gitlab.freedesktop.org/xorg/lib/libx11) i [Wayland](https://gitlab.freedesktop.org/wayland/wayland)) i desinstal·lar a Ubuntu, Debian, AlmaLinux, Fedora, openSUSE i Arch | `packaging/linux/probar.sh` i `probar-en-contenedores.sh` ([podman](https://github.com/containers/podman)) |
| Android: «Obre amb» un PDF amb text i un altre d'escanejat en un emulador d'Android 15 | `android/probar-emulador.sh` |
| Actualitzador de punta a punta, amb un servidor que imita GitHub (`--manipular` comprova que rebutja un fitxer canviat) | `herramientas/probar-actualizacion.sh` |

Les proves dels paquets es fan a [`compilar.yml`](../.github/workflows/compilar.yml) i la Release només es publica si passen.

## 🧠 Decisions de disseny

| Decisió | Per què |
|---|---|
| [Rust](https://github.com/rust-lang/rust) i [Slint](https://github.com/slint-ui/slint) | Un executable natiu i lleuger, amb el mateix nucli i la mateixa interfície a les tres plataformes |
| [PDFium](https://pdfium.googlesource.com/pdfium/) | Dona el text amb posició i estil, imatges, marcadors i metadades, amb llicència BSD i binaris per a les tres plataformes |
| EPUB escrit a mà | Control total de la portada, l'índex, la *page-list*, les notes i el CSS, sense dependències |
| OCR propi sobre [ort](https://github.com/pykeio/ort) | La mateixa precisió que una biblioteca d'OCR completa amb moltes menys dependències; fa servir l'[ONNX Runtime](https://github.com/microsoft/onnxruntime) oficial de Microsoft |
| OCR sempre dins del paquet | Funciona sense connexió des del primer moment; només es carrega si cal |
| `.epub.part` i reanomenat | Cancel·lar o fallar no deixa mai un EPUB a mitges |
| Sense preguntes durant una conversió | Tot surt de la configuració: igual des de la finestra, el menú contextual o «Obre amb» |
| [minisign](https://github.com/jedisct1/minisign) a més de SHA-256 | La suma va a la mateixa Release; la signatura, amb la clau fora de GitHub, no es pot falsificar |
| Compilar Linux a AlmaLinux 9 | Amb glibc 2.34, un sol paquet val des d'Ubuntu 22.04 i Debian 12 |
| Fluent a Linux, no l'estil de [Qt](https://code.qt.io/cgit/qt/qtbase.git/) | L'estil `qt` de [Slint](https://github.com/slint-ui/slint) necessita les biblioteques de [Qt](https://code.qt.io/cgit/qt/qtbase.git/) en executar; Fluent funciona igual a qualsevol escriptori i paquet |

## 📚 Biblioteques i eines

| Component | Per a què | Llicència |
|---|---|---|
| [PDFium](https://pdfium.googlesource.com/pdfium/) ([pdfium-binaries](https://github.com/bblanchon/pdfium-binaries)) i [pdfium-render](https://github.com/ajrcarey/pdfium-render) | Llegir els PDF | BSD-3-Clause; MIT o Apache-2.0 |
| [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) (models [PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR) tiny) | Reconèixer el text escanejat | Apache-2.0 |
| [ONNX Runtime](https://github.com/microsoft/onnxruntime) i [ort](https://github.com/pykeio/ort) | Executar els models de l'OCR | MIT; MIT o Apache-2.0 |
| [Slint](https://github.com/slint-ui/slint), amb [winit](https://github.com/rust-windowing/winit) i [FemtoVG](https://github.com/femtovg/femtovg) | Interfície (amb `AboutSlint` a «Quant a») | *Royalty-free* de [Slint](https://github.com/slint-ui/slint); Apache-2.0; MIT o Apache-2.0 |
| [Fluent System Icons](https://github.com/microsoft/fluentui-system-icons) i [Material Symbols](https://github.com/google/material-design-icons) | Icones (escriptori i Android) | MIT; Apache-2.0 |
| [image](https://github.com/image-rs/image) i [zip](https://github.com/zip-rs/zip2) | Imatges i fitxer ZIP de l'EPUB | MIT o Apache-2.0; MIT |
| [ureq](https://github.com/algesten/ureq), [rustls](https://github.com/rustls/rustls), [ring](https://github.com/briansmith/ring) i [webpki-roots](https://github.com/rustls/webpki-roots) | HTTPS per cercar actualitzacions | MIT o Apache-2.0; Apache-2.0, ISC o MIT; ISC i Apache-2.0; CDLA-Permissive-2.0 |
| [sha2](https://github.com/RustCrypto/hashes), [minisign-verify](https://github.com/jedisct1/rust-minisign-verify) i [serde_json](https://github.com/serde-rs/json) | Comprovar la suma i la signatura; llegir la resposta de GitHub | MIT o Apache-2.0; MIT; MIT o Apache-2.0 |
| [rfd](https://github.com/PolyMeilex/rfd), [arboard](https://github.com/1Password/arboard) i [sys-locale](https://github.com/1Password/sys-locale) | Diàlegs de fitxers, porta-retalls i idioma del sistema | MIT; MIT o Apache-2.0; MIT o Apache-2.0 |
| [zbus](https://github.com/z-galaxy/zbus) i [wayland-client](https://github.com/Smithay/wayland-rs) | Avisos del sistema i arrossegar i deixar anar a [Wayland](https://gitlab.freedesktop.org/wayland/wayland) (Linux) | MIT |
| [windows-sys](https://github.com/microsoft/windows-rs) | Registre, associacions de fitxers i avisos a Windows | MIT o Apache-2.0 |
| [jni](https://github.com/jni-rs/jni-rs) | Parlar amb la part en [Java](https://github.com/openjdk/jdk) d'Android | MIT o Apache-2.0 |
| [Inno Setup](https://github.com/jrsoftware/issrc), [nfpm](https://github.com/goreleaser/nfpm), [type2-runtime](https://github.com/AppImage/type2-runtime), [cargo-ndk](https://github.com/bbqsrc/cargo-ndk), [EPUBCheck](https://github.com/w3c/epubcheck) i [minisign](https://github.com/jedisct1/minisign) | Empaquetar, provar i signar (no van dins de l'app) | — |

L'app és [MIT](../LICENSE).
